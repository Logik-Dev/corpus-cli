use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "corpus-mcp-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let fixture = Fixture { dir };
        fixture.write(
            "projects/nixos-config/project.md",
            "---\nprojet: nixos-config\nrepos: [nixos-config]\nresume: Configuration Nix de l'homelab\n---\n\n# Nixos\n\nProjet principal.\n",
        );
        fixture.write(
            "docs/shared/conventions.md",
            "---\nprojet: shared\nresume: Conventions du corpus\n---\n\n# Conventions\n\nCORPS-DE-DOC-EXCLU\n",
        );
        fixture.write(
            "docs/projects/nixos-config/guide.md",
            "---\nprojet: nixos-config\nresume: Guide du projet\n---\n\n# Guide\n\nCORPS-GUIDE-EXCLU\n",
        );
        fixture.write(
            "ideas/2026-12-13-hub.md",
            "---\nid: I-0001\ntitre: Hub d'idées\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n---\n\ncorps idée\n",
        );
        std::fs::create_dir_all(fixture.dir.join("projects/nixos-config/specs")).unwrap();
        std::fs::create_dir_all(fixture.dir.join("projects/nixos-config/domains")).unwrap();
        fixture
    }

    fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn mcp_lists_read_only_tools_and_returns_context() {
    let f = Fixture::new();
    let mut child = Command::new(env!("CARGO_BIN_EXE_corpus"))
        .arg("mcp")
        .current_dir(&f.dir)
        .env("CORPUS_HOME", &f.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("corpus mcp should spawn");
    let mut stdin = child.stdin.take().unwrap();
    let requests = [
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "0.1" }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "context",
                "arguments": { "target": "nixos-config" }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "search",
                "arguments": { "query": "hub" }
            }
        }),
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "show",
                "arguments": { "id": "I-0001" }
            }
        }),
    ];
    for request in &requests {
        writeln!(stdin, "{request}").unwrap();
    }
    drop(stdin);

    let mut responses = Vec::new();
    let stdout = child.stdout.take().unwrap();
    for line in BufReader::new(stdout).lines() {
        let line = line.unwrap();
        let value: serde_json::Value = serde_json::from_str(&line)
            .unwrap_or_else(|err| panic!("JSON invalide {line:?}: {err}"));
        assert_eq!(value["jsonrpc"], "2.0");
        responses.push(value);
    }
    let stderr = {
        let mut buf = String::new();
        use std::io::Read;
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut buf)
            .unwrap();
        buf
    };
    let status = child.wait().unwrap();
    assert!(status.success(), "stderr: {stderr}");
    assert_eq!(responses.len(), 5, "responses: {responses:?}");

    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "corpus");

    assert_eq!(responses[1]["id"], 2);
    let tools = responses[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 3, "tools: {tools:?}");
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"context"));
    assert!(names.contains(&"search"));
    assert!(names.contains(&"show"));

    assert_eq!(responses[2]["id"], 3);
    assert!(
        responses[2]["result"].get("isError").is_none(),
        "result: {}",
        responses[2]
    );
    let context_text = responses[2]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        context_text.contains("projects/nixos-config/project.md"),
        "text: {context_text}"
    );
    assert!(
        context_text.contains("docs/shared/conventions.md"),
        "text: {context_text}"
    );
    assert!(
        context_text.contains("docs/projects/nixos-config/guide.md"),
        "text: {context_text}"
    );
    assert!(
        !context_text.contains("CORPS-DE-DOC-EXCLU"),
        "text: {context_text}"
    );
    assert!(
        !context_text.contains("CORPS-GUIDE-EXCLU"),
        "text: {context_text}"
    );

    assert_eq!(responses[3]["id"], 4);
    let search_text = responses[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        search_text.contains("ideas/2026-12-13-hub.md"),
        "text: {search_text}"
    );

    assert_eq!(responses[4]["id"], 5);
    let show_text = responses[4]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(show_text.contains("corps idée"), "text: {show_text}");
}
