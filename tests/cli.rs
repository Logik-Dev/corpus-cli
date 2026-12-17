use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(dir: &Path, cmd: &str, args: &[&str]) -> Output {
    let out = Command::new(cmd)
        .current_dir(dir)
        .args(args)
        .env("HOME", dir)
        .output()
        .unwrap_or_else(|err| panic!("{cmd} not runnable: {err}"));
    assert!(
        out.status.success(),
        "{cmd} {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

const PROJECT: &str = "nixos-config";

const PROJECT_MD: &str = "---\nprojet: nixos-config\nrepos: [nixos-config]\nresume: Configuration Nix de l'homelab\n---\n\n# Nixos\n\nProjet principal.\n";
const DOC_INDEX: &str = "---\nprojet: shared\nresume: Accueil de la documentation\n---\n\n# Documentation\n\nVoir [les conventions](shared/conventions.md).\n";
const DOC_CONVENTIONS: &str = "---\nprojet: shared\nresume: Conventions de rédaction du corpus\n---\n\n# Conventions\n\nContenu.\n";
const MKDOCS: &str =
    "site_name: Test\nnav:\n  - Accueil: index.md\n  - Conventions: shared/conventions.md\n";

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(kind: &str) -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "corpus-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let fixture = Fixture { dir };
        for sub in [
            "ideas",
            "projects/nixos-config/specs",
            "projects/nixos-config/domains",
        ] {
            std::fs::create_dir_all(fixture.dir.join(sub)).unwrap();
        }
        fixture.write("projects/nixos-config/project.md", PROJECT_MD);
        fixture.write("docs/index.md", DOC_INDEX);
        fixture.write("docs/shared/conventions.md", DOC_CONVENTIONS);
        fixture.write("mkdocs.yml", MKDOCS);
        match kind {
            "git" => {
                run(&fixture.dir, "git", &["init", "-q"]);
                run(
                    &fixture.dir,
                    "git",
                    &["config", "user.email", "test@example.com"],
                );
                run(&fixture.dir, "git", &["config", "user.name", "Test"]);
                run(&fixture.dir, "git", &["add", "."]);
                run(&fixture.dir, "git", &["commit", "-qm", "init"]);
            }
            "bare" => {}
            other => panic!("unknown fixture kind: {other}"),
        }
        fixture
    }

    fn corpus(&self, args: &[&str]) -> Output {
        self.corpus_in(&self.dir, args)
    }

    fn corpus_in(&self, cwd: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_corpus"))
            .current_dir(cwd)
            .args(args)
            .env("HOME", &self.dir)
            .env("CORPUS_TODAY", "2026-12-13")
            .output()
            .expect("corpus should run")
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel))
            .unwrap_or_else(|err| panic!("lecture de {rel}: {err}"))
    }

    fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    fn commit_all(&self) {
        run(&self.dir, "git", &["add", "."]);
        run(&self.dir, "git", &["commit", "-qm", "docs"]);
    }

    fn git_log(&self) -> String {
        String::from_utf8_lossy(&run(&self.dir, "git", &["log", "--format=%s"]).stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn write_mkdocs(f: &Fixture, docs: &[&str]) {
    let mut nav = String::new();
    for (i, doc) in docs.iter().enumerate() {
        nav.push_str(&format!("  - Page {i}: {doc}\n"));
    }
    f.write("mkdocs.yml", &format!("site_name: Test\nnav:\n{nav}"));
}

fn seed_idea(f: &Fixture, statut: &str) {
    f.write(
        "ideas/2026-12-13-hub.md",
        &format!(
            "---\nid: I-0001\ntitre: Hub d'idées\nstatut: {statut}\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n---\n\ncorps\n"
        ),
    );
    f.commit_all();
}

fn seed_docs(f: &Fixture) {
    f.write(
        "ideas/2026-12-13-hub.md",
        "---\nid: I-0001\ntitre: Hub d'idées\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: [workflow]\n---\n\ncorps idée\n",
    );
    f.write(
        "ideas/2026-12-13-autre.md",
        "---\nid: I-0002\ntitre: Autre idée\nstatut: mure\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: [divers]\n---\n\nautre corps\n",
    );
    f.write(
        "projects/nixos-config/specs/2026-12-13-hub.md",
        "---\nid: S-0001\ntitre: Hub d'idées\nstatut: brouillon\nprojet: nixos-config\nidee: ideas/2026-12-13-hub.md\nresume: Spec du hub d'idées\ndate: 2026-12-13\nmaj: 2026-12-13\norigine: session\ndomaines: []\n---\n\ncorps spec\n",
    );
    f.commit_all();
}

fn valid_idea(id: &str, statut: &str, extra: &str) -> String {
    format!(
        "---\nid: {id}\ntitre: Hub d'idées\nstatut: {statut}\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n{extra}---\n\ncorps idée\n"
    )
}

fn valid_spec(id: &str, statut: &str, extra: &str) -> String {
    format!(
        "---\nid: {id}\ntitre: Hub d'idées\nstatut: {statut}\nprojet: nixos-config\nidee: ideas/2026-12-13-hub.md\nresume: Spec du hub d'idées\ndate: 2026-12-13\nmaj: 2026-12-13\norigine: session\n{extra}---\n\ncorps spec\n"
    )
}

fn valid_domain(app: &str) -> String {
    format!(
        "---\napp: {app}\nprojet: nixos-config\nmaj: 2026-12-13\n---\n\n## Contexte et objectif\n\ncorps\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n| Idée | graine de travail | un ticket |\n\n## Contextes délimités\n\n- **Hub** — tient les fiches.\n\n## Invariants\n\n- Un id est stable — test : `check_rejects_duplicates`.\n"
    )
}

fn write_domain_file(f: &Fixture, name: &str, content: &str) {
    f.write(&format!("projects/{PROJECT}/domains/{name}.md"), content);
}

fn write_domain(f: &Fixture, app: &str, maj: &str) {
    f.write(
        &format!("projects/{PROJECT}/domains/{app}.md"),
        &format!(
            "---\napp: {app}\nprojet: {PROJECT}\nmaj: {maj}\n---\n\n## Contexte et objectif\n\ncorps {app}\n"
        ),
    );
}

fn check_output(f: &Fixture) -> (bool, String) {
    let out = f.corpus(&["check"]);
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn help_lists_corpus_commands() {
    let out = Command::new(env!("CARGO_BIN_EXE_corpus"))
        .arg("--help")
        .output()
        .expect("corpus should run");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    for cmd in [
        "new", "promote", "domain", "context", "search", "check", "mcp",
    ] {
        assert!(stdout.contains(cmd), "missing `{cmd}` in help: {stdout}");
    }
    assert!(!stdout.contains("ticket"), "unexpected ticket: {stdout}");
}

#[test]
fn version_is_printed() {
    let out = Command::new(env!("CARGO_BIN_EXE_corpus"))
        .arg("--version")
        .output()
        .expect("corpus should run");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("corpus 0.1.0"));
}

#[test]
fn new_creates_idea_and_commits() {
    let f = Fixture::new("git");
    let out = f.corpus(&["new", "Hub d'idées", "--note", "phrase brute"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"), "stdout: {stdout}");
    let idea = f.read("ideas/2026-12-13-hub-d-idees.md");
    assert!(idea.contains("statut: graine"), "idea: {idea}");
    assert!(idea.contains("phrase brute"));
    assert!(f.git_log().contains("idea(I-0001): Hub d'idées"));
}

#[test]
fn new_refuses_dirty_worktree() {
    let f = Fixture::new("git");
    std::fs::write(f.dir.join("dirty.txt"), "dirty\n").unwrap();
    let out = f.corpus(&["new", "Sale"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("working copy"), "stderr: {stderr}");
}

#[test]
fn new_allow_dirty_commits_everything() {
    let f = Fixture::new("git");
    std::fs::write(f.dir.join("dirty.txt"), "dirty\n").unwrap();
    let out = f.corpus(&["new", "Sale", "--allow-dirty"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tracked = String::from_utf8_lossy(&run(&f.dir, "git", &["ls-files"]).stdout).into_owned();
    assert!(tracked.contains("dirty.txt"), "tracked: {tracked}");
}

#[test]
fn new_disambiguates_same_title_same_day() {
    let f = Fixture::new("git");
    let first = f.corpus(&["new", "Même titre"]);
    let second = f.corpus(&["new", "Même titre"]);
    assert!(first.status.success());
    assert!(
        second.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(String::from_utf8_lossy(&second.stdout).contains("I-0002"));
    assert!(f.dir.join("ideas/2026-12-13-meme-titre.md").exists());
    assert!(f.dir.join("ideas/2026-12-13-meme-titre-2.md").exists());
}

#[test]
fn new_without_vcs_fails_cleanly() {
    let f = Fixture::new("bare");
    let out = f.corpus(&["new", "Sans VCS"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("git repository"), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}

#[test]
fn root_resolves_from_env_and_walk_up() {
    let f = Fixture::new("git");
    let sub = f.dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let out = f.corpus_in(&sub, &["new", "Depuis sous-dossier"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let outside = std::env::temp_dir().join(format!("corpus-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_corpus"))
        .current_dir(&outside)
        .args(["new", "Depuis env"])
        .env("CORPUS_TODAY", "2026-12-13")
        .env("CORPUS_HOME", &f.dir)
        .env("HOME", &f.dir)
        .output()
        .expect("corpus should run");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn new_records_project() {
    let f = Fixture::new("git");
    let out = f.corpus(&["new", "Avec projet", "--projet", PROJECT]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let idea = f.read("ideas/2026-12-13-avec-projet.md");
    assert!(idea.contains(&format!("projet: {PROJECT}")), "idea: {idea}");

    let bad = f.corpus(&["new", "Projet inconnu", "--projet", "absent"]);
    assert!(!bad.status.success());
}

#[test]
fn new_records_suite_de_link() {
    let f = Fixture::new("git");
    let first = f.corpus(&["new", "Besoin initial"]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let out = f.corpus(&["new", "Besoin changé", "--suite-de", "I-0001"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let idea = f.read("ideas/2026-12-13-besoin-change.md");
    assert!(idea.contains("suite_de: I-0001"), "idea: {idea}");
    assert!(idea.contains("statut: graine"), "idea: {idea}");
}

#[test]
fn new_refuses_unknown_suite_de() {
    let f = Fixture::new("git");
    let out = f.corpus(&["new", "Orpheline", "--suite-de", "I-9999"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("suite_de"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!f.dir.join("ideas/2026-12-13-orpheline.md").exists());
    assert_eq!(f.git_log().lines().count(), 1, "log: {}", f.git_log());
}

#[test]
fn list_prints_all_docs_sorted() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.corpus(&["list"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "stdout: {stdout}");
    assert!(lines[0].starts_with("I-0001\tgraine\tHub d'idées"));
    assert!(lines[1].starts_with("I-0002\tmure\tAutre idée"));
    assert!(lines[2].starts_with("S-0001\tbrouillon\tHub d'idées"));

    let json = f.corpus(&["list", "--json"]);
    assert!(json.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("json valide pour list");
    assert_eq!(value.as_array().map(Vec::len), Some(3));
}

#[test]
fn list_filters_by_status_and_tag() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.corpus(&["list", "--statut", "graine"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"));
    assert!(!stdout.contains("I-0002"));

    let out = f.corpus(&["list", "--tag", "workflow"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"));
    assert!(!stdout.contains("I-0002"));

    let out = f.corpus(&["list", "--projet", PROJECT]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("S-0001"));
    assert!(!stdout.contains("I-0001"));
}

#[test]
fn show_resolves_id_and_filename_stem() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let by_id = f.corpus(&["show", "I-0001"]);
    assert!(by_id.status.success());
    let stdout = String::from_utf8_lossy(&by_id.stdout);
    assert!(stdout.contains("2026-12-13-hub.md"));
    assert!(stdout.contains("corps idée"));

    let by_stem = f.corpus(&["show", "2026-12-13-hub"]);
    assert!(by_stem.status.success());

    let json = f.corpus(&["show", "I-0001", "--json"]);
    assert!(json.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("json valide pour show");
    assert_eq!(value["id"], "I-0001");
    assert_eq!(value["titre"], "Hub d'idées");
}

#[test]
fn show_unknown_id_fails() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.corpus(&["show", "I-9999"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("introuvable"));
}

#[test]
fn promote_places_spec_under_project() {
    let f = Fixture::new("git");
    seed_idea(&f, "mure");
    let out = f.corpus(&["promote", "I-0001", "--projet", PROJECT]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("S-0001"), "stdout: {stdout}");
    let spec_path = format!("projects/{PROJECT}/specs/2026-12-13-hub.md");
    assert!(stdout.contains(&spec_path), "stdout: {stdout}");
    let spec = f.read(&spec_path);
    assert!(spec.contains("id: S-0001"), "spec: {spec}");
    assert!(spec.contains("projet: nixos-config"), "spec: {spec}");
    assert!(spec.contains("statut: brouillon"));
    assert!(spec.contains("idee: ideas/2026-12-13-hub.md"));
    assert!(spec.contains("resume:"), "spec: {spec}");
    assert!(spec.contains("## Domaine"), "spec: {spec}");
    assert!(spec.contains("## Découpage"));
    let idea = f.read("ideas/2026-12-13-hub.md");
    assert!(idea.contains("statut: promue"), "idea: {idea}");
    assert!(idea.contains("projet: nixos-config"), "idea: {idea}");
    assert!(idea.contains(&format!("spec: {spec_path}")), "idea: {idea}");
    assert!(f.git_log().contains("spec(S-0001): Hub d'idées"));
}

#[test]
fn promote_refuses_graine() {
    let f = Fixture::new("git");
    seed_idea(&f, "graine");
    let out = f.corpus(&["promote", "I-0001", "--projet", PROJECT]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("mure"));
}

#[test]
fn status_updates_statut_and_maj_and_commits() {
    let f = Fixture::new("git");
    f.write(
        &format!("projects/{PROJECT}/specs/2026-12-13-hub.md"),
        &valid_spec("S-0001", "brouillon", "").replace("maj: 2026-12-13", "maj: 2026-12-01"),
    );
    f.write(
        "ideas/2026-12-13-hub.md",
        &valid_idea("I-0001", "graine", ""),
    );
    f.commit_all();
    let out = f.corpus(&["status", "S-0001", "validee"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read(&format!("projects/{PROJECT}/specs/2026-12-13-hub.md"));
    assert!(spec.contains("statut: validee"), "spec: {spec}");
    assert!(spec.contains("maj: 2026-12-13"), "spec: {spec}");
    assert!(f.git_log().contains("status(S-0001): brouillon -> validee"));
}

#[test]
fn status_refuses_invalid_transition() {
    let f = Fixture::new("git");
    seed_idea(&f, "graine");
    let out = f.corpus(&["status", "I-0001", "livree"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("refusée"));
}

#[test]
fn status_refuses_promue_without_spec() {
    let f = Fixture::new("git");
    seed_idea(&f, "mure");
    let out = f.corpus(&["status", "I-0001", "promue"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("promote"));
}

#[test]
fn status_spec_accepts_livree_transition() {
    let f = Fixture::new("git");
    f.write(
        "ideas/2026-12-13-hub.md",
        &valid_idea(
            "I-0001",
            "mure",
            "projet: nixos-config\nspec: projects/nixos-config/specs/2026-12-13-hub.md\n",
        ),
    );
    f.write(
        &format!("projects/{PROJECT}/specs/2026-12-13-hub.md"),
        &valid_spec("S-0001", "en-cours", ""),
    );
    f.commit_all();
    let out = f.corpus(&["status", "S-0001", "livree"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read(&format!("projects/{PROJECT}/specs/2026-12-13-hub.md"));
    assert!(spec.contains("statut: livree"), "spec: {spec}");
}

#[test]
fn domain_new_creates_under_project() {
    let f = Fixture::new("git");
    let out = f.corpus(&["domain", "new", "Semis Hub", "--projet", PROJECT]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let path = format!("projects/{PROJECT}/domains/semis-hub.md");
    assert!(stdout.contains(&path), "stdout: {stdout}");
    let fiche = f.read(&path);
    assert!(fiche.contains("app: semis-hub"), "fiche: {fiche}");
    assert!(fiche.contains("projet: nixos-config"), "fiche: {fiche}");
    assert!(fiche.contains("maj: 2026-12-13"), "fiche: {fiche}");
    for heading in [
        "## Contexte et objectif",
        "## Langage ubiquitaire",
        "## Contextes délimités",
        "## Invariants",
    ] {
        assert!(fiche.contains(heading), "titre {heading} absent: {fiche}");
    }
    assert!(f.git_log().contains("domain(semis-hub): init"));
}

#[test]
fn domain_new_refuses_existing_fiche() {
    let f = Fixture::new("git");
    assert!(
        f.corpus(&["domain", "new", "Semis", "--projet", PROJECT])
            .status
            .success()
    );
    let out = f.corpus(&["domain", "new", "Semis", "--projet", PROJECT]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("existe"), "stderr: {stderr}");
}

#[test]
fn domain_new_refuses_dirty_worktree() {
    let f = Fixture::new("git");
    std::fs::write(f.dir.join("dirty.txt"), "dirty\n").unwrap();
    let out = f.corpus(&["domain", "new", "Sale", "--projet", PROJECT]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("working copy"), "stderr: {stderr}");
}

#[test]
fn domain_new_refuses_empty_name() {
    let f = Fixture::new("git");
    let out = f.corpus(&["domain", "new", "!!!", "--projet", PROJECT]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("nom"), "stderr: {stderr}");
}

#[test]
fn domain_list_prints_sorted_fiches() {
    let f = Fixture::new("git");
    write_domain(&f, "semis", "2026-12-13");
    write_domain(&f, "alpha", "2026-12-01");
    f.commit_all();
    let out = f.corpus(&["domain", "list"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "stdout: {stdout}");
    assert!(
        lines[0].starts_with("alpha\tnixos-config\t2026-12-01"),
        "stdout: {stdout}"
    );
    assert!(
        lines[1].starts_with("semis\tnixos-config\t2026-12-13"),
        "stdout: {stdout}"
    );
}

#[test]
fn domain_show_prints_path_and_body() {
    let f = Fixture::new("git");
    write_domain(&f, "semis", "2026-12-13");
    f.commit_all();
    let out = f.corpus(&["domain", "show", "semis"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("projects/nixos-config/domains/semis.md"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("corps semis"), "stdout: {stdout}");

    let unknown = f.corpus(&["domain", "show", "inconnue"]);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("introuvable"));
}

#[test]
fn check_accepts_valid_project_corpus() {
    let f = Fixture::new("bare");
    f.write(
        "ideas/2026-12-13-hub.md",
        &valid_idea(
            "I-0001",
            "promue",
            "projet: nixos-config\nspec: projects/nixos-config/specs/2026-12-13-hub.md\n",
        ),
    );
    f.write(
        "projects/nixos-config/specs/2026-12-13-hub.md",
        &format!(
            "{}\nVoir [les règles](../../../docs/shared/conventions.md).\n",
            valid_spec("S-0001", "validee", "").trim_end()
        ),
    );
    write_domain_file(&f, "hub", &valid_domain("hub"));
    f.write(
        "docs/projects/nixos-config/guide.md",
        "---\nprojet: nixos-config\nresume: Guide du projet\n---\n\n# Guide\n\nVoir [les conventions](../../shared/conventions.md).\n",
    );
    write_mkdocs(
        &f,
        &[
            "index.md",
            "shared/conventions.md",
            "projects/nixos-config/guide.md",
        ],
    );
    let (ok, output) = check_output(&f);
    assert!(ok, "sortie: {output}");
    assert!(output.contains("0 erreurs"), "sortie: {output}");
}

#[test]
fn check_rejects_missing_resume() {
    let f = Fixture::new("bare");
    f.write(
        "docs/shared/conventions.md",
        "---\nprojet: shared\n---\n\n# Conventions\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("resume"), "sortie: {output}");

    let f = Fixture::new("bare");
    f.write(
        "ideas/2026-12-13-hub.md",
        &valid_idea("I-0001", "mure", "projet: nixos-config\n"),
    );
    f.write(
        "projects/nixos-config/specs/2026-12-13-hub.md",
        "---\nid: S-0001\ntitre: Hub\nstatut: brouillon\nprojet: nixos-config\nidee: ideas/2026-12-13-hub.md\ndate: 2026-12-13\nmaj: 2026-12-13\norigine: session\n---\n\ncorps\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("resume"), "sortie: {output}");
}

#[test]
fn check_rejects_broken_relative_link() {
    let f = Fixture::new("bare");
    f.write(
        "docs/shared/broken.md",
        "---\nprojet: shared\nresume: Doc avec lien cassé\n---\n\n# Cassé\n\nVoir [absent](absent.md).\n",
    );
    write_mkdocs(
        &f,
        &["index.md", "shared/conventions.md", "shared/broken.md"],
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("absent.md"), "sortie: {output}");
}

#[test]
fn check_rejects_doc_not_in_mkdocs_nav() {
    let f = Fixture::new("bare");
    f.write(
        "docs/shared/orphelin.md",
        "---\nprojet: shared\nresume: Doc absente de la nav\n---\n\n# Orphelin\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("orphelin.md"), "sortie: {output}");
    assert!(output.contains("nav"), "sortie: {output}");
}

#[test]
fn check_rejects_missing_project_file() {
    let f = Fixture::new("bare");
    std::fs::remove_file(f.dir.join("projects/nixos-config/project.md")).unwrap();
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("project.md"), "sortie: {output}");
}

#[test]
fn check_reports_json() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "hub", &valid_domain("autre"));
    let out = f.corpus(&["check", "--json"]);
    assert!(!out.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("json valide pour check");
    assert!(
        value["errors"].as_array().is_some_and(|e| !e.is_empty()),
        "json: {value}"
    );
}

#[test]
fn check_accepts_valid_domain() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "hub", &valid_domain("hub"));
    let (ok, output) = check_output(&f);
    assert!(ok, "sortie: {output}");
    assert!(output.contains("0 erreurs"), "sortie: {output}");
}

#[test]
fn check_reports_app_mismatch() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "hub", &valid_domain("autre"));
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("domains/hub.md"), "sortie: {output}");
    assert!(output.contains("app"), "sortie: {output}");
}

#[test]
fn check_reports_missing_section() {
    let f = Fixture::new("bare");
    let body = valid_domain("hub").replace("## Contextes délimités", "## Autre section");
    write_domain_file(&f, "hub", &body);
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("Contextes délimités"), "sortie: {output}");
}

#[test]
fn check_reports_misordered_sections() {
    let f = Fixture::new("bare");
    let body = "---\napp: hub\nprojet: nixos-config\nmaj: 2026-12-13\n---\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n| Idée | graine | ticket |\n\n## Contexte et objectif\n\ncorps\n\n## Contextes délimités\n\n- **Hub** — tient.\n\n## Invariants\n\n- r — test : `t`.\n";
    write_domain_file(&f, "hub", body);
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("ordre"), "sortie: {output}");
}

#[test]
fn check_reports_empty_glossary() {
    let f = Fixture::new("bare");
    let body = "---\napp: hub\nprojet: nixos-config\nmaj: 2026-12-13\n---\n\n## Contexte et objectif\n\ncorps\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n\n## Contextes délimités\n\n- **Hub** — tient.\n\n## Invariants\n\n- r — test : `t`.\n";
    write_domain_file(&f, "hub", body);
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("vide"), "sortie: {output}");
}

#[test]
fn check_reports_duplicate_term() {
    let f = Fixture::new("bare");
    let body = valid_domain("hub").replace(
        "| Idée | graine de travail | un ticket |",
        "| Idée | graine de travail | un ticket |\n| Idée | doublon | rien |",
    );
    write_domain_file(&f, "hub", &body);
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("dupliqué"), "sortie: {output}");
}

#[test]
fn check_reports_short_glossary_row() {
    let f = Fixture::new("bare");
    let body = valid_domain("hub").replace(
        "| Idée | graine de travail | un ticket |",
        "| Orpheline | | |",
    );
    write_domain_file(&f, "hub", &body);
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("cellules"), "sortie: {output}");
}

#[test]
fn check_warns_invariant_without_test() {
    let f = Fixture::new("bare");
    let body = valid_domain("hub").replace(
        "- Un id est stable — test : `check_rejects_duplicates`.",
        "- Une règle sans test.",
    );
    write_domain_file(&f, "hub", &body);
    let out = f.corpus(&["check"]);
    assert!(
        out.status.success(),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("W:"), "sortie: {stdout}");
    assert!(stdout.contains("domains/hub.md"), "sortie: {stdout}");
    assert!(stdout.contains("test"), "sortie: {stdout}");
}

#[test]
fn check_ignores_underscore_domain_files() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "_gabarit", "pas un frontmatter\n");
    let (ok, output) = check_output(&f);
    assert!(ok, "sortie: {output}");
}

#[test]
fn check_accepts_wrapped_invariant_with_test() {
    let f = Fixture::new("bare");
    let body = valid_domain("hub").replace(
        "- Un id est stable — test : `check_rejects_duplicates`.",
        "- Un id est stable et unique\n  — test : `check_rejects_duplicates`.",
    );
    write_domain_file(&f, "hub", &body);
    let out = f.corpus(&["check"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stdout: {stdout}");
    assert!(!stdout.contains("invariant sans test"), "sortie: {stdout}");
}

#[test]
fn check_detects_duplicate_ids() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", &valid_idea("I-0001", "graine", ""));
    f.write("ideas/b.md", &valid_idea("I-0001", "graine", ""));
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("dupliqué"), "sortie: {output}");
}

#[test]
fn check_detects_dangling_spec_link() {
    let f = Fixture::new("bare");
    f.write(
        "ideas/2026-12-13-hub.md",
        &valid_idea(
            "I-0001",
            "promue",
            "projet: nixos-config\nspec: projects/nixos-config/specs/absente.md\n",
        ),
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("absente.md"), "sortie: {output}");
}

#[test]
fn check_rejects_dangling_suite_de() {
    let f = Fixture::new("bare");
    f.write(
        "ideas/2026-12-13-suite.md",
        &valid_idea("I-0002", "graine", "suite_de: I-9999\n"),
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("suite_de"), "sortie: {output}");
}

#[test]
fn check_rejects_self_suite_de() {
    let f = Fixture::new("bare");
    f.write(
        "ideas/2026-12-13-suite.md",
        &valid_idea("I-0002", "graine", "suite_de: I-0002\n"),
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("elle-même"), "sortie: {output}");
}

#[test]
fn new_fetches_before_checking_behind() {
    let f = Fixture::new("git");
    let base = f.dir.parent().unwrap().to_path_buf();
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let pid = std::process::id();
    let origin = base.join(format!("corpus-origin-{pid}-{n}.git"));
    let other = base.join(format!("corpus-other-{pid}-{n}"));
    run(&base, "git", &["init", "--bare", origin.to_str().unwrap()]);
    run(
        &f.dir,
        "git",
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    run(&f.dir, "git", &["push", "-q", "-u", "origin", "HEAD"]);
    run(
        &base,
        "git",
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    run(&other, "git", &["config", "user.email", "test@example.com"]);
    run(&other, "git", &["config", "user.name", "Test"]);
    std::fs::write(other.join("ahead.txt"), "ahead\n").unwrap();
    run(&other, "git", &["add", "."]);
    run(&other, "git", &["commit", "-qm", "ahead"]);
    run(&other, "git", &["push", "-q"]);

    // Hors ligne : le fetch est sauté, la référence distante connue est encore
    // l'ancienne, donc la capture passe.
    let out = f.corpus(&["new", "Hors ligne", "--offline"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // En ligne : le préflight fetche et voit le commit distant.
    let out = f.corpus(&["new", "En retard"]);
    assert!(
        !out.status.success(),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("behind"));

    let _ = std::fs::remove_dir_all(&origin);
    let _ = std::fs::remove_dir_all(&other);
}

fn set_origin(f: &Fixture, url: &str) {
    run(&f.dir, "git", &["remote", "add", "origin", url]);
}

#[test]
fn context_here_excludes_doc_bodies() {
    let f = Fixture::new("git");
    set_origin(&f, "git@github.com:Logik-Dev/nixos-config.git");
    f.write(
        "docs/projects/nixos-config/guide.md",
        "---\nprojet: nixos-config\nresume: Guide du projet\n---\n\n# Guide\n\nMARQUEUR-CORPS-INTERDIT\n",
    );
    write_mkdocs(
        &f,
        &[
            "index.md",
            "shared/conventions.md",
            "projects/nixos-config/guide.md",
        ],
    );
    let out = f.corpus(&["context", "--here"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("projects/nixos-config/project.md"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("Projet principal."), "stdout: {stdout}");
    assert!(
        stdout.contains("docs/shared/conventions.md"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("Conventions de rédaction du corpus"),
        "stdout: {stdout}"
    );
    assert!(
        stdout.contains("docs/projects/nixos-config/guide.md"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("Guide du projet"), "stdout: {stdout}");
    assert!(
        !stdout.contains("MARQUEUR-CORPS-INTERDIT"),
        "corps de doc recraché: {stdout}"
    );

    let json = f.corpus(&["context", "--here", "--json"]);
    assert!(
        json.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&json.stderr)
    );
    let json_text = String::from_utf8_lossy(&json.stdout);
    assert!(!json_text.contains("MARQUEUR-CORPS-INTERDIT"));
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json valide");
    assert_eq!(value["projet"], "nixos-config");
    assert!(
        value["project_file"]
            .as_str()
            .unwrap()
            .ends_with("project.md")
    );
    assert!(
        value["project_summary"]
            .as_str()
            .unwrap()
            .contains("Configuration Nix")
    );
    assert!(
        value["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == "docs/shared/conventions.md")
    );
    assert!(
        value["docs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["path"] == "docs/projects/nixos-config/guide.md")
    );
}

#[test]
fn context_spec_includes_body_and_linked_domains() {
    let f = Fixture::new("bare");
    f.write(
        "ideas/2026-12-13-hub.md",
        &valid_idea(
            "I-0001",
            "promue",
            "projet: nixos-config\nspec: projects/nixos-config/specs/2026-12-13-hub.md\n",
        ),
    );
    let spec = valid_spec("S-0001", "brouillon", "domaines: [hub]\n")
        .replace("corps spec\n", "CORPS-SPEC-COMPLET\n");
    f.write("projects/nixos-config/specs/2026-12-13-hub.md", &spec);
    write_domain_file(
        &f,
        "hub",
        &valid_domain("hub").replace("corps\n", "CORPS-DOMAINE-HUB\n"),
    );
    write_domain_file(
        &f,
        "autre",
        &valid_domain("autre").replace("corps\n", "CORPS-DOMAINE-NON-LIE\n"),
    );
    let out = f.corpus(&["context", "S-0001"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("CORPS-SPEC-COMPLET"), "stdout: {stdout}");
    assert!(stdout.contains("CORPS-DOMAINE-HUB"), "stdout: {stdout}");
    assert!(
        !stdout.contains("CORPS-DOMAINE-NON-LIE"),
        "domaine non lié inclus: {stdout}"
    );

    let json = f.corpus(&["context", "S-0001", "--json"]);
    assert!(json.status.success());
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json valide");
    assert_eq!(value["spec"]["id"], "S-0001");
    assert!(
        value["spec"]["body"]
            .as_str()
            .unwrap()
            .contains("CORPS-SPEC-COMPLET")
    );
    let bodies = value["domain_bodies"].as_array().unwrap();
    assert_eq!(bodies.len(), 1);
    assert_eq!(bodies[0]["app"], "hub");
    assert!(
        bodies[0]["body"]
            .as_str()
            .unwrap()
            .contains("CORPS-DOMAINE-HUB")
    );
}

#[test]
fn context_unknown_project_fails_with_list() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.corpus(&["context", "--here"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("nixos-config"), "sortie: {all}");
    assert!(
        all.contains("S-0001") || all.contains("I-0001"),
        "sortie: {all}"
    );

    let out = f.corpus(&["context", "inconnu"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("nixos-config"), "sortie: {all}");
    assert!(
        all.contains("S-0001") || all.contains("I-0001"),
        "sortie: {all}"
    );
}

#[test]
fn search_matches_title_and_body_case_insensitively() {
    let f = Fixture::new("bare");
    f.write(
        "docs/shared/titre.md",
        "---\nprojet: shared\nresume: Un résumé anodin\ntitre: Guide du CERVEAU\n---\n\n# Guide\n\nRien.\n",
    );
    f.write(
        "docs/shared/resume.md",
        "---\nprojet: shared\nresume: Un résumé avec cerveau\n---\n\n# Autre\n\nRien.\n",
    );
    f.write(
        "docs/shared/corps.md",
        "---\nprojet: shared\nresume: Résumé banal\n---\n\n# Corps\n\nTexte avec Le CeRvEaU.\n",
    );
    f.write(
        "ideas/2026-12-13-idee.md",
        &valid_idea("I-0001", "graine", "").replace("Hub d'idées", "Une idée cerveau"),
    );
    f.write(
        "projects/nixos-config/specs/2026-12-13-spec.md",
        &valid_spec("S-0001", "brouillon", "").replace("corps spec\n", "corps avec cerveau\n"),
    );
    write_domain_file(
        &f,
        "hub",
        &valid_domain("hub").replace("corps\n", "domaine cerveau\n"),
    );

    let out = f.corpus(&["search", "MoTcLe"]);
    assert!(out.status.success());
    let _ = out; // ce terme ne doit rien matcher, vérifié ci-dessous
    let out = f.corpus(&["search", "CeRvEaU"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    for path in [
        "docs/shared/titre.md",
        "docs/shared/resume.md",
        "docs/shared/corps.md",
        "ideas/2026-12-13-idee.md",
        "projects/nixos-config/specs/2026-12-13-spec.md",
        "projects/nixos-config/domains/hub.md",
    ] {
        assert!(stdout.contains(path), "chemin {path} absent: {stdout}");
    }
    assert!(
        stdout.contains("docs/shared/titre.md — Un résumé anodin"),
        "stdout: {stdout}"
    );
    assert!(
        !stdout.contains("docs/shared/conventions.md"),
        "stdout: {stdout}"
    );

    let out = f.corpus(&["search", "MoTcLe"]);
    assert!(out.status.success());
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains(".md"),
        "stdout: {:?}",
        String::from_utf8_lossy(&out.stdout)
    );

    let json = f.corpus(&["search", "cerveau", "--json"]);
    assert!(json.status.success());
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json valide");
    let hits = value.as_array().expect("tableau");
    assert_eq!(hits.len(), 6, "hits: {value}");
    let kinds: std::collections::BTreeSet<&str> = hits
        .iter()
        .map(|hit| hit["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.len(), 4, "kinds: {kinds:?}");
    let doc = hits
        .iter()
        .find(|hit| hit["path"] == "docs/shared/titre.md")
        .unwrap();
    assert_eq!(doc["titre"], "Guide du CERVEAU");
    assert_eq!(doc["resume"], "Un résumé anodin");
    let idea = hits
        .iter()
        .find(|hit| hit["path"] == "ideas/2026-12-13-idee.md")
        .unwrap();
    assert_eq!(idea["id"], "I-0001");
    assert_eq!(idea["titre"], "Une idée cerveau");
}
