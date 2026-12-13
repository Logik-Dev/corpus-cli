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

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(kind: &str) -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "semis-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["ideas", "specs", "tickets"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let fixture = Fixture { dir };
        match kind {
            "git" => {
                run(&fixture.dir, "git", &["init", "-q"]);
                run(
                    &fixture.dir,
                    "git",
                    &["config", "user.email", "test@example.com"],
                );
                run(&fixture.dir, "git", &["config", "user.name", "Test"]);
                std::fs::write(fixture.dir.join("README.md"), "test\n").unwrap();
                run(&fixture.dir, "git", &["add", "."]);
                run(&fixture.dir, "git", &["commit", "-qm", "init"]);
            }
            "jj" => {
                run(&fixture.dir, "jj", &["git", "init", "--colocate"]);
                run(
                    &fixture.dir,
                    "jj",
                    &["config", "set", "--repo", "user.email", "test@example.com"],
                );
                run(
                    &fixture.dir,
                    "jj",
                    &["config", "set", "--repo", "user.name", "Test"],
                );
                std::fs::write(fixture.dir.join("README.md"), "test\n").unwrap();
                run(&fixture.dir, "jj", &["commit", "-m", "init"]);
            }
            "bare" => {}
            other => panic!("unknown fixture kind: {other}"),
        }
        fixture
    }

    fn semis(&self, args: &[&str]) -> Output {
        self.semis_in(&self.dir, args)
    }

    fn semis_in(&self, cwd: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_semis"))
            .current_dir(cwd)
            .args(args)
            .env("HOME", &self.dir)
            .env("SEMIS_TODAY", "2026-12-13")
            .output()
            .expect("semis should run")
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel))
            .unwrap_or_else(|err| panic!("lecture de {rel}: {err}"))
    }

    fn write(&self, rel: &str, content: &str) {
        std::fs::write(self.dir.join(rel), content).unwrap();
    }

    fn commit_all(&self) {
        run(&self.dir, "git", &["add", "."]);
        run(&self.dir, "git", &["commit", "-qm", "docs"]);
    }

    fn git_log(&self) -> String {
        String::from_utf8_lossy(&run(&self.dir, "git", &["log", "--format=%s"]).stdout).into_owned()
    }

    fn jj_log(&self) -> String {
        String::from_utf8_lossy(
            &run(
                &self.dir,
                "jj",
                &[
                    "log",
                    "--no-graph",
                    "-r",
                    "all()",
                    "-T",
                    "description.first_line() ++ \"\\n\"",
                ],
            )
            .stdout,
        )
        .into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn version_is_printed() {
    let out = Command::new(env!("CARGO_BIN_EXE_semis"))
        .arg("--version")
        .output()
        .expect("semis should run");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("semis 0.1.0"));
}

#[test]
fn new_creates_idea_and_commits() {
    let f = Fixture::new("git");
    let out = f.semis(&["new", "Hub d'idées", "--note", "phrase brute"]);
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
    let out = f.semis(&["new", "Sale"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("working copy"), "stderr: {stderr}");
}

#[test]
fn new_allow_dirty_commits_everything() {
    let f = Fixture::new("git");
    std::fs::write(f.dir.join("dirty.txt"), "dirty\n").unwrap();
    let out = f.semis(&["new", "Sale", "--allow-dirty"]);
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
    let first = f.semis(&["new", "Même titre"]);
    let second = f.semis(&["new", "Même titre"]);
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
    let out = f.semis(&["new", "Sans VCS"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("git/jj"), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}

#[test]
fn new_commits_with_jj() {
    let f = Fixture::new("jj");
    let out = f.semis(&["new", "Avec jj"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        f.jj_log().contains("idea(I-0001): Avec jj"),
        "log: {}",
        f.jj_log()
    );
}

#[test]
fn root_resolves_from_env_and_walk_up() {
    let f = Fixture::new("git");
    let sub = f.dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let out = f.semis_in(&sub, &["new", "Depuis sous-dossier"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let outside = std::env::temp_dir().join(format!("semis-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_semis"))
        .current_dir(&outside)
        .args(["new", "Depuis env"])
        .env("SEMIS_TODAY", "2026-12-13")
        .env("SEMIS_HOME", &f.dir)
        .output()
        .expect("semis should run");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&outside);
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
        "specs/2026-12-13-hub.md",
        "---\nid: S-0001\ntitre: Hub d'idées\nstatut: brouillon\nidee: ideas/2026-12-13-hub.md\ndate: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntickets: []\n---\n\ncorps spec\n",
    );
    f.write(
        "tickets/2026-12-13-parseur.md",
        "---\nid: T-0001\ntitre: Parseur\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: []\n---\n\ncorps ticket\n",
    );
    f.commit_all();
}

#[test]
fn list_prints_all_docs_sorted() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.semis(&["list"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 4, "stdout: {stdout}");
    assert!(lines[0].starts_with("I-0001\tgraine\tHub d'idées"));
    assert!(lines[1].starts_with("I-0002\tmure\tAutre idée"));
    assert!(lines[2].starts_with("S-0001\tbrouillon\tHub d'idées"));
    assert!(lines[3].starts_with("T-0001\ttodo\tParseur"));
}

#[test]
fn list_filters_by_status_and_tag() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.semis(&["list", "--statut", "graine"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"));
    assert!(!stdout.contains("I-0002"));
    assert!(!stdout.contains("S-0001"));

    let out = f.semis(&["list", "--tag", "workflow"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"));
    assert!(!stdout.contains("I-0002"));

    let out = f.semis(&["list", "--projet", "semis"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("T-0001"));
    assert!(!stdout.contains("I-0001"));
}

#[test]
fn show_resolves_id_and_filename_stem() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let by_id = f.semis(&["show", "I-0001"]);
    assert!(by_id.status.success());
    let out = String::from_utf8_lossy(&by_id.stdout);
    assert!(out.contains("2026-12-13-hub.md"));
    assert!(out.contains("corps idée"));

    let by_stem = f.semis(&["show", "2026-12-13-hub"]);
    assert!(by_stem.status.success());
}

#[test]
fn show_unknown_id_fails() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.semis(&["show", "I-9999"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("introuvable"));
}

fn seed_idea(f: &Fixture, statut: &str) {
    f.write(
        "ideas/2026-12-13-hub.md",
        &format!("---\nid: I-0001\ntitre: Hub d'idées\nstatut: {statut}\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n---\n\ncorps\n"),
    );
    f.commit_all();
}

#[test]
fn promote_creates_spec_skeleton_and_links_idea() {
    let f = Fixture::new("git");
    seed_idea(&f, "mure");
    let out = f.semis(&["promote", "I-0001"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("S-0001"));
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("id: S-0001"), "spec: {spec}");
    assert!(spec.contains("statut: brouillon"));
    assert!(spec.contains("idee: ideas/2026-12-13-hub.md"));
    assert!(spec.contains("## Domaine"), "spec: {spec}");
    assert!(spec.contains("## Découpage"));
    let idea = f.read("ideas/2026-12-13-hub.md");
    assert!(idea.contains("statut: promue"), "idea: {idea}");
    assert!(idea.contains("spec: specs/2026-12-13-hub.md"));
    assert!(f.git_log().contains("spec(S-0001): Hub d'idées"));
}

#[test]
fn promote_refuses_graine() {
    let f = Fixture::new("git");
    seed_idea(&f, "graine");
    let out = f.semis(&["promote", "I-0001"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("mure"));
}

#[test]
fn status_updates_statut_and_maj_and_commits() {
    let f = Fixture::new("git");
    f.write(
        "specs/2026-12-13-hub.md",
        "---\nid: S-0001\ntitre: Hub\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: brouillon\nidee: ideas/2026-12-13-hub.md\norigine: session\ntickets: []\n---\n\ncorps\n",
    );
    f.commit_all();
    let out = f.semis(&["status", "S-0001", "validee"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("statut: validee"), "spec: {spec}");
    assert!(spec.contains("maj: 2026-12-13"), "spec: {spec}");
    assert!(f.git_log().contains("status(S-0001): brouillon -> validee"));
}

#[test]
fn status_refuses_invalid_transition() {
    let f = Fixture::new("git");
    seed_idea(&f, "graine");
    let out = f.semis(&["status", "I-0001", "livree"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("refusée"));
}

#[test]
fn status_refuses_promue_without_spec() {
    let f = Fixture::new("git");
    seed_idea(&f, "mure");
    let out = f.semis(&["status", "I-0001", "promue"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("promote"));
}

#[test]
fn status_ticket_fait_to_todo_needs_force() {
    let f = Fixture::new("git");
    f.write(
        "tickets/2026-12-13-parseur.md",
        "---\nid: T-0001\ntitre: Parseur\nstatut: fait\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: [abc1234]\n---\n\ncorps\n",
    );
    f.commit_all();
    let out = f.semis(&["status", "T-0001", "todo"]);
    assert!(!out.status.success());
    let out = f.semis(&["status", "T-0001", "todo", "--force"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn seed_spec(f: &Fixture, statut: &str) {
    f.write(
        "specs/2026-12-13-hub.md",
        &format!("---\nid: S-0001\ntitre: Hub\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: {statut}\nidee: ideas/2026-12-13-hub.md\norigine: session\ntickets: []\n---\n\ncorps spec\n"),
    );
    f.write(
        "ideas/2026-12-13-hub.md",
        "---\nid: I-0001\ntitre: Hub\nstatut: promue\ncree: 2026-12-01\nmaj: 2026-12-01\norigine: session\ntags: []\nspec: specs/2026-12-13-hub.md\n---\n\ncorps\n",
    );
    f.commit_all();
}

#[test]
fn ticket_links_both_ways() {
    let f = Fixture::new("git");
    seed_spec(&f, "validee");
    let out = f.semis(&["ticket", "--spec", "S-0001", "--titre", "Parseur"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("T-0001"));
    let ticket = f.read("tickets/2026-12-13-parseur.md");
    assert!(ticket.contains("id: T-0001"), "ticket: {ticket}");
    assert!(ticket.contains("statut: todo"));
    assert!(ticket.contains("spec: specs/2026-12-13-hub.md"));
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("tickets:"), "spec: {spec}");
    assert!(spec.contains("T-0001"), "spec: {spec}");
    assert!(spec.contains("maj: 2026-12-13"), "spec: {spec}");
    assert!(f.git_log().contains("ticket(T-0001): Parseur"));
}

#[test]
fn ticket_requires_existing_spec() {
    let f = Fixture::new("git");
    seed_spec(&f, "validee");
    let out = f.semis(&["ticket", "--spec", "S-9999", "--titre", "X"]);
    assert!(!out.status.success());
}

#[test]
fn ticket_refuses_brouillon_spec() {
    let f = Fixture::new("git");
    seed_spec(&f, "brouillon");
    let out = f.semis(&["ticket", "--spec", "S-0001", "--titre", "X"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("validez"));
}

#[test]
fn ticket_records_dependencies() {
    let f = Fixture::new("git");
    seed_spec(&f, "validee");
    let first = f.semis(&["ticket", "--spec", "S-0001", "--titre", "Base"]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let out = f.semis(&[
        "ticket",
        "--spec",
        "S-0001",
        "--titre",
        "Parseur",
        "--depends",
        "T-0001",
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ticket = f.read("tickets/2026-12-13-parseur.md");
    assert!(ticket.contains("T-0001"), "ticket: {ticket}");
    let check = f.semis(&["check"]);
    assert!(
        check.status.success(),
        "stdout: {} stderr: {}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn link_appends_commit_once() {
    let f = Fixture::new("git");
    f.write(
        "tickets/2026-12-13-parseur.md",
        "---\nid: T-0001\ntitre: Parseur\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-01\ndepends: []\ncommits: []\n---\n\ncorps\n",
    );
    f.commit_all();
    let first = f.semis(&["link", "T-0001", "--commit", "abc1234"]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = f.semis(&["link", "T-0001", "--commit", "abc1234"]);
    assert!(second.status.success());
    let ticket = f.read("tickets/2026-12-13-parseur.md");
    assert_eq!(ticket.matches("abc1234").count(), 1, "ticket: {ticket}");
    assert!(ticket.contains("maj: 2026-12-13"));
    assert!(f.git_log().contains("link(T-0001): abc1234"));
}

#[test]
fn link_unknown_ticket_fails() {
    let f = Fixture::new("git");
    let out = f.semis(&["link", "T-9999", "--commit", "abc1234"]);
    assert!(!out.status.success());
}

fn valid_hub(f: &Fixture) {
    f.write(
        "ideas/2026-12-13-hub.md",
        "---\nid: I-0001\ntitre: Hub\nstatut: promue\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\nspec: specs/2026-12-13-hub.md\n---\n\ncorps\n",
    );
    f.write(
        "specs/2026-12-13-hub.md",
        "---\nid: S-0001\ntitre: Hub\ndate: 2026-12-13\nmaj: 2026-12-13\nstatut: en-cours\nidee: ideas/2026-12-13-hub.md\norigine: session\ntickets: [T-0001]\n---\n\ncorps\n",
    );
    f.write(
        "tickets/2026-12-13-parseur.md",
        "---\nid: T-0001\ntitre: Parseur\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: []\n---\n\ncorps\n",
    );
}

#[test]
fn check_passes_on_valid_fixture() {
    let f = Fixture::new("bare");
    valid_hub(&f);
    let out = f.semis(&["check"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "stdout: {stdout} stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("0 erreurs"), "stdout: {stdout}");
}

#[test]
fn check_detects_duplicate_ids() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n---\n\n");
    f.write("ideas/b.md", "---\nid: I-0001\ntitre: B\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("I-0001"), "output: {all}");
}

#[test]
fn check_detects_dangling_spec_link() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: promue\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\nspec: specs/absent.md\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
}

#[test]
fn check_detects_dependency_cycle() {
    let f = Fixture::new("bare");
    valid_hub(&f);
    f.write("tickets/2026-12-13-a.md", "---\nid: T-0002\ntitre: A\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: [T-0003]\ncommits: []\n---\n\n");
    f.write("tickets/2026-12-13-b.md", "---\nid: T-0003\ntitre: B\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: [T-0002]\ncommits: []\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("cycle"), "output: {all}");
}

#[test]
fn check_detects_one_way_ticket_link() {
    let f = Fixture::new("bare");
    valid_hub(&f);
    f.write("tickets/2026-12-13-parseur.md", "---\nid: T-0001\ntitre: Parseur\nstatut: todo\nspec: specs/absente.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: []\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
}

#[test]
fn check_flags_done_without_commit() {
    let f = Fixture::new("bare");
    valid_hub(&f);
    f.write("tickets/2026-12-13-parseur.md", "---\nid: T-0001\ntitre: Parseur\nstatut: fait\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: []\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
}

#[test]
fn check_warnings_do_not_fail() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: graine\ncree: 2026-01-01\nmaj: 2026-01-01\norigine: session\ntags: []\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("avertissement"));
}

#[test]
fn renumber_repairs_ticket_references() {
    let f = Fixture::new("git");
    f.write(
        "ideas/2026-12-13-hub.md",
        "---\nid: I-0001\ntitre: Hub\nstatut: promue\ncree: 2026-12-01\nmaj: 2026-12-01\norigine: session\ntags: []\nspec: specs/2026-12-13-hub.md\n---\n\n",
    );
    f.write(
        "specs/2026-12-13-hub.md",
        "---\nid: S-0001\ntitre: Hub\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: en-cours\nidee: ideas/2026-12-13-hub.md\norigine: session\ntickets:\n- T-0001\n- T-0001\n- T-0002\n---\n\n",
    );
    f.write("tickets/2026-12-13-a.md", "---\nid: T-0001\ntitre: A\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-01\ndepends: []\ncommits: []\n---\n\n");
    f.write("tickets/2026-12-13-b.md", "---\nid: T-0001\ntitre: B\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-02\ndepends: []\ncommits: []\n---\n\n");
    f.write("tickets/2026-12-13-c.md", "---\nid: T-0002\ntitre: C\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-02\ndepends: [T-0001]\ncommits: []\n---\n\n");
    f.commit_all();

    let out = f.semis(&["renumber"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("T-0003"));
    let a = f.read("tickets/2026-12-13-a.md");
    assert!(a.contains("id: T-0001"), "a: {a}");
    let b = f.read("tickets/2026-12-13-b.md");
    assert!(b.contains("id: T-0003"), "b: {b}");
    let spec = f.read("specs/2026-12-13-hub.md");
    assert_eq!(spec.matches("T-0001").count(), 1, "spec: {spec}");
    assert!(spec.contains("T-0003"), "spec: {spec}");
    let c = f.read("tickets/2026-12-13-c.md");
    assert!(c.contains("T-0001"), "c: {c}");
    assert!(f.git_log().contains("renumber"));
    let check = f.semis(&["check"]);
    assert!(
        check.status.success(),
        "stdout: {} stderr: {}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn digest_lists_stale_items() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: Idée vieille\nstatut: graine\ncree: 2026-11-01\nmaj: 2026-11-01\norigine: session\ntags: []\n---\n\n");
    f.write("specs/s.md", "---\nid: S-0001\ntitre: Spec sans ticket\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: validee\nidee: ideas/a.md\norigine: session\ntickets: []\n---\n\n");
    f.write("tickets/t.md", "---\nid: T-0001\ntitre: Ticket en cours\nstatut: doing\nspec: specs/s.md\nprojet: semis\norigine: session\nmaj: 2026-12-01\ndepends: []\ncommits: []\n---\n\n");
    let out = f.semis(&["digest"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"), "stdout: {stdout}");
    assert!(stdout.contains("S-0001"), "stdout: {stdout}");
    assert!(stdout.contains("T-0001"), "stdout: {stdout}");
    assert!(stdout.contains("42 j"), "stdout: {stdout}");
}

#[test]
fn digest_is_empty_when_clean() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\n---\n\n");
    let out = f.semis(&["digest"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Rien à signaler."));
}

#[test]
fn digest_json_parses() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: graine\ncree: 2026-11-01\nmaj: 2026-11-01\norigine: session\ntags: []\n---\n\n");
    let out = f.semis(&["digest", "--json"]);
    assert!(out.status.success());
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json valide");
    assert!(value["stale_ideas"].is_array());
    assert_eq!(value["stale_ideas"][0]["id"], "I-0001");
    assert!(value["uncovered_specs"].is_array());
    assert!(value["stale_tickets"].is_array());
}

fn write_idea(f: &Fixture, id: &str, file: &str, spec_file: &str) {
    f.write(file, &format!("---\nid: {id}\ntitre: {id}\nstatut: promue\ncree: 2026-12-01\nmaj: 2026-12-01\norigine: session\ntags: []\nspec: {spec_file}\n---\n\n"));
}

fn write_spec(f: &Fixture, id: &str, file: &str, idea_file: &str, tickets: &[&str]) {
    let list = if tickets.is_empty() {
        "[]".to_string()
    } else {
        format!("[{}]", tickets.join(", "))
    };
    let statut = if tickets.is_empty() {
        "validee"
    } else {
        "en-cours"
    };
    f.write(file, &format!("---\nid: {id}\ntitre: {id}\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: {statut}\nidee: {idea_file}\norigine: session\ntickets: {list}\n---\n\n"));
}

fn write_ticket(f: &Fixture, id: &str, file: &str, spec_file: &str, maj: &str) {
    f.write(file, &format!("---\nid: {id}\ntitre: {id}\nstatut: todo\nspec: {spec_file}\nprojet: semis\norigine: session\nmaj: {maj}\ndepends: []\ncommits: []\n---\n\n"));
}

#[test]
fn renumber_does_not_touch_unrelated_specs() {
    let f = Fixture::new("git");
    write_idea(&f, "I-0001", "ideas/a.md", "specs/a.md");
    write_idea(&f, "I-0002", "ideas/b.md", "specs/b.md");
    write_idea(&f, "I-0003", "ideas/c.md", "specs/c.md");
    write_spec(&f, "S-0001", "specs/a.md", "ideas/a.md", &["T-0005"]);
    write_spec(&f, "S-0002", "specs/b.md", "ideas/b.md", &["T-0007"]);
    write_spec(&f, "S-0003", "specs/c.md", "ideas/c.md", &[]);
    write_ticket(&f, "T-0005", "tickets/t1.md", "specs/a.md", "2026-12-01");
    write_ticket(&f, "T-0005", "tickets/t2.md", "specs/a.md", "2026-12-02");
    write_ticket(&f, "T-0007", "tickets/t3.md", "specs/b.md", "2026-12-02");
    f.commit_all();

    let out = f.semis(&["renumber"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s3 = f.read("specs/c.md");
    assert!(!s3.contains("T-0008"), "spec c: {s3}");
    let check = f.semis(&["check"]);
    assert!(
        check.status.success(),
        "stdout: {} stderr: {}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn renumber_maps_tickets_by_their_spec() {
    let f = Fixture::new("git");
    write_idea(&f, "I-0001", "ideas/a.md", "specs/a.md");
    write_idea(&f, "I-0002", "ideas/b.md", "specs/b.md");
    write_spec(&f, "S-0001", "specs/a.md", "ideas/a.md", &["T-0005"]);
    write_spec(&f, "S-0002", "specs/b.md", "ideas/b.md", &["T-0005"]);
    write_ticket(&f, "T-0005", "tickets/t1.md", "specs/b.md", "2026-12-01");
    write_ticket(&f, "T-0005", "tickets/t2.md", "specs/a.md", "2026-12-02");
    f.commit_all();

    let out = f.semis(&["renumber"]);
    assert!(out.status.success());
    let a = f.read("specs/a.md");
    let b = f.read("specs/b.md");
    assert!(a.contains("T-0006"), "a: {a}");
    assert!(!a.contains("T-0005"), "a: {a}");
    assert!(b.contains("T-0005"), "b: {b}");
    assert!(!b.contains("T-0006"), "b: {b}");
    let check = f.semis(&["check"]);
    assert!(
        check.status.success(),
        "stdout: {} stderr: {}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn renumber_refuses_to_commit_an_incoherent_result() {
    let f = Fixture::new("git");
    // Lien idée→spec cassé, sans rapport avec la duplication : renumber doit
    // restaurer les fichiers et refuser de committer.
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: promue\ncree: 2026-12-01\nmaj: 2026-12-01\norigine: session\ntags: []\nspec: specs/absente.md\n---\n\n");
    write_spec(&f, "S-0001", "specs/a.md", "ideas/a.md", &["T-0005"]);
    write_ticket(&f, "T-0005", "tickets/t1.md", "specs/a.md", "2026-12-01");
    write_ticket(&f, "T-0005", "tickets/t2.md", "specs/a.md", "2026-12-02");
    f.commit_all();

    let out = f.semis(&["renumber"]);
    assert!(!out.status.success());
    assert!(!f.git_log().contains("renumber"), "log: {}", f.git_log());
    let t2 = f.read("tickets/t2.md");
    assert!(t2.contains("id: T-0005"), "t2: {t2}");
}

#[test]
fn new_fetches_before_checking_behind() {
    let f = Fixture::new("git");
    let base = f.dir.parent().unwrap().to_path_buf();
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let pid = std::process::id();
    let origin = base.join(format!("semis-origin-{pid}-{n}.git"));
    let other = base.join(format!("semis-other-{pid}-{n}"));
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
    let out = f.semis(&["new", "Hors ligne", "--offline"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // En ligne : le préflight fetche et voit le commit distant.
    let out = f.semis(&["new", "En retard"]);
    assert!(
        !out.status.success(),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("behind"));

    let _ = std::fs::remove_dir_all(&origin);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn check_names_the_file_with_bad_frontmatter() {
    let f = Fixture::new("bare");
    f.write("ideas/bad.md", "---\ntitre: Sans id ni statut\n---\n\n");
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("ideas/bad.md"), "output: {all}");
}

#[test]
fn ticket_rejects_unknown_dependency() {
    let f = Fixture::new("git");
    seed_spec(&f, "validee");
    let out = f.semis(&[
        "ticket",
        "--spec",
        "S-0001",
        "--titre",
        "X",
        "--depends",
        "T-9999",
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("T-9999"));
}

fn write_domain(f: &Fixture, app: &str, maj: &str) {
    std::fs::create_dir_all(f.dir.join("domains")).unwrap();
    f.write(
        &format!("domains/{app}.md"),
        &format!("---\napp: {app}\nmaj: {maj}\n---\n\n## Contexte et objectif\n\ncorps {app}\n"),
    );
}

#[test]
fn domain_new_creates_fiche_and_commits() {
    let f = Fixture::new("git");
    let out = f.semis(&["domain", "new", "Semis Hub"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("domains/semis-hub.md"), "stdout: {stdout}");
    let fiche = f.read("domains/semis-hub.md");
    assert!(fiche.contains("app: semis-hub"), "fiche: {fiche}");
    assert!(fiche.contains("maj: 2026-12-13"), "fiche: {fiche}");
    for heading in [
        "## Contexte et objectif",
        "## Langage ubiquitaire",
        "## Contextes délimités",
        "## Invariants",
    ] {
        assert!(fiche.contains(heading), "titre {heading} absent: {fiche}");
    }
    assert!(
        fiche.contains("| Terme | Définition | Ce que ce n'est pas |"),
        "table absente: {fiche}"
    );
    assert!(f.git_log().contains("domain(semis-hub): init"));
}

#[test]
fn domain_new_refuses_existing_fiche() {
    let f = Fixture::new("git");
    assert!(f.semis(&["domain", "new", "Semis"]).status.success());
    let out = f.semis(&["domain", "new", "Semis"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("existe"), "stderr: {stderr}");
}

#[test]
fn domain_new_refuses_dirty_worktree() {
    let f = Fixture::new("git");
    std::fs::write(f.dir.join("dirty.txt"), "dirty\n").unwrap();
    let out = f.semis(&["domain", "new", "Sale"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("working copy"), "stderr: {stderr}");
}

#[test]
fn domain_new_refuses_empty_name() {
    let f = Fixture::new("git");
    let out = f.semis(&["domain", "new", "!!!"]);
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
    let out = f.semis(&["domain", "list"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "stdout: {stdout}");
    assert!(
        lines[0].starts_with("alpha\t2026-12-01"),
        "stdout: {stdout}"
    );
    assert!(
        lines[1].starts_with("semis\t2026-12-13"),
        "stdout: {stdout}"
    );
}

#[test]
fn domain_show_prints_path_and_body() {
    let f = Fixture::new("git");
    write_domain(&f, "semis", "2026-12-13");
    f.commit_all();
    let out = f.semis(&["domain", "show", "semis"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("domains/semis.md"), "stdout: {stdout}");
    assert!(stdout.contains("corps semis"), "stdout: {stdout}");

    let unknown = f.semis(&["domain", "show", "inconnue"]);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("introuvable"));
}

fn valid_domain(app: &str) -> String {
    format!(
        "---\napp: {app}\nmaj: 2026-12-13\n---\n\n## Contexte et objectif\n\ncorps\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n| Idée | graine de travail | un ticket |\n\n## Contextes délimités\n\n- **Hub** — tient les fiches.\n\n## Invariants\n\n- Un id est stable — test : `check_rejects_duplicates`.\n"
    )
}

fn write_domain_file(f: &Fixture, name: &str, content: &str) {
    std::fs::create_dir_all(f.dir.join("domains")).unwrap();
    f.write(&format!("domains/{name}.md"), content);
}

#[test]
fn check_accepts_valid_domain() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "semis", &valid_domain("semis"));
    let out = f.semis(&["check"]);
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("0 erreurs"));
}

#[test]
fn check_reports_app_mismatch() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "semis", &valid_domain("autre"));
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("domains/semis.md"), "sortie: {all}");
    assert!(all.contains("app"), "sortie: {all}");
}

#[test]
fn check_reports_missing_section() {
    let f = Fixture::new("bare");
    let body = valid_domain("semis").replace("## Contextes délimités", "## Autre section");
    write_domain_file(&f, "semis", &body);
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("Contextes délimités"), "sortie: {all}");
}

#[test]
fn check_reports_misordered_sections() {
    let f = Fixture::new("bare");
    let body = "---\napp: semis\nmaj: 2026-12-13\n---\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n| Idée | graine | ticket |\n\n## Contexte et objectif\n\ncorps\n\n## Contextes délimités\n\n- **Hub** — tient.\n\n## Invariants\n\n- r — test : `t`.\n";
    write_domain_file(&f, "semis", body);
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("ordre"), "sortie: {all}");
}

#[test]
fn check_reports_empty_glossary() {
    let f = Fixture::new("bare");
    let body = "---\napp: semis\nmaj: 2026-12-13\n---\n\n## Contexte et objectif\n\ncorps\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n\n## Contextes délimités\n\n- **Hub** — tient.\n\n## Invariants\n\n- r — test : `t`.\n";
    write_domain_file(&f, "semis", body);
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("vide"), "sortie: {all}");
}

#[test]
fn check_reports_duplicate_term() {
    let f = Fixture::new("bare");
    let body = valid_domain("semis").replace(
        "| Idée | graine de travail | un ticket |",
        "| Idée | graine de travail | un ticket |\n| Idée | doublon | rien |",
    );
    write_domain_file(&f, "semis", &body);
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("dupliqué"), "sortie: {all}");
}

#[test]
fn check_reports_short_glossary_row() {
    let f = Fixture::new("bare");
    let body = valid_domain("semis").replace(
        "| Idée | graine de travail | un ticket |",
        "| Orpheline | | |",
    );
    write_domain_file(&f, "semis", &body);
    let out = f.semis(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("cellules"), "sortie: {all}");
}

#[test]
fn check_warns_invariant_without_test() {
    let f = Fixture::new("bare");
    let body = valid_domain("semis").replace(
        "- Un id est stable — test : `check_rejects_duplicates`.",
        "- Une règle sans test.",
    );
    write_domain_file(&f, "semis", &body);
    let out = f.semis(&["check"]);
    assert!(
        out.status.success(),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("W: domains/semis.md"), "sortie: {stdout}");
    assert!(stdout.contains("test"), "sortie: {stdout}");
}

#[test]
fn check_ignores_underscore_domain_files() {
    let f = Fixture::new("bare");
    write_domain_file(&f, "_gabarit", "pas un frontmatter\n");
    let out = f.semis(&["check"]);
    assert!(
        out.status.success(),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn check_accepts_wrapped_invariant_with_test() {
    let f = Fixture::new("bare");
    let body = valid_domain("semis").replace(
        "- Un id est stable — test : `check_rejects_duplicates`.",
        "- Un id est stable et unique\n  — test : `check_rejects_duplicates`.",
    );
    write_domain_file(&f, "semis", &body);
    let out = f.semis(&["check"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stdout: {stdout}");
    assert!(!stdout.contains("invariant sans test"), "sortie: {stdout}");
}

/// Spec `S-0001` liée à `I-0001`, plus des tickets `(slug, statut)` numérotés
/// `T-0001`, `T-0002`… ; `releases` est le bloc YAML déjà rendu ("" = aucun).
fn seed_delivery(f: &Fixture, spec_statut: &str, tickets: &[(&str, &str)], releases: &str) {
    let ids: Vec<String> = (1..=tickets.len()).map(|n| format!("T-{n:04}")).collect();
    let list = if ids.is_empty() {
        "[]".to_string()
    } else {
        format!("[{}]", ids.join(", "))
    };
    f.write(
        "ideas/2026-12-13-hub.md",
        "---\nid: I-0001\ntitre: Hub\nstatut: promue\ncree: 2026-12-01\nmaj: 2026-12-01\norigine: session\ntags: []\nspec: specs/2026-12-13-hub.md\n---\n\n",
    );
    f.write(
        "specs/2026-12-13-hub.md",
        &format!(
            "---\nid: S-0001\ntitre: Hub\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: {spec_statut}\nidee: ideas/2026-12-13-hub.md\norigine: session\ntickets: {list}\n{releases}---\n\ncorps spec\n"
        ),
    );
    for ((slug, statut), id) in tickets.iter().zip(&ids) {
        f.write(
            &format!("tickets/2026-12-13-{slug}.md"),
            &format!(
                "---\nid: {id}\ntitre: {slug}\nstatut: {statut}\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-01\ndepends: []\ncommits: [abc1234]\n---\n\ncorps\n"
            ),
        );
    }
    f.commit_all();
}

#[test]
fn release_records_fait_tickets_and_marks_spec_livree() {
    let f = Fixture::new("git");
    seed_delivery(&f, "en-cours", &[("parseur", "fait")], "");
    let out = f.semis(&["release", "S-0001"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("statut: livree"), "spec: {spec}");
    assert!(spec.contains("releases:"), "spec: {spec}");
    assert!(spec.contains("date: 2026-12-13"), "spec: {spec}");
    assert!(spec.contains("T-0001"), "spec: {spec}");
    assert!(spec.contains("maj: 2026-12-13"), "spec: {spec}");
    assert!(
        f.git_log().contains("release(S-0001): 1 ticket"),
        "log: {}",
        f.git_log()
    );
}

#[test]
fn release_keeps_spec_en_cours_when_a_ticket_is_open() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "en-cours",
        &[("parseur", "fait"), ("parseur-2", "doing")],
        "",
    );
    let out = f.semis(&["release", "S-0001"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("statut: en-cours"), "spec: {spec}");
    let releases = spec.split("releases:").nth(1).expect("bloc releases");
    assert!(releases.contains("T-0001"), "spec: {spec}");
    assert!(!releases.contains("T-0002"), "spec: {spec}");
}

#[test]
fn release_refuses_when_nothing_is_left_to_deliver() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let out = f.semis(&["release", "S-0001"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("rien à livrer"), "stderr: {stderr}");
}

#[test]
fn release_refuses_brouillon_spec() {
    let f = Fixture::new("git");
    seed_delivery(&f, "brouillon", &[], "");
    let out = f.semis(&["release", "S-0001"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("validez"));
}

#[test]
fn ticket_on_released_spec_reopens_it_and_records_type() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let out = f.semis(&[
        "ticket", "--spec", "S-0001", "--titre", "Bug", "--type", "bug",
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("statut: en-cours"), "spec: {spec}");
    let ticket = f.read("tickets/2026-12-13-bug.md");
    assert!(ticket.contains("type: bug"), "ticket: {ticket}");

    let plain = f.semis(&["ticket", "--spec", "S-0001", "--titre", "Tâche"]);
    assert!(
        plain.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plain.stderr)
    );
    let tache = f.read("tickets/2026-12-13-tache.md");
    assert!(!tache.contains("type:"), "ticket: {tache}");
}

#[test]
fn ticket_rejects_unknown_type() {
    let f = Fixture::new("git");
    seed_delivery(&f, "validee", &[], "");
    let out = f.semis(&[
        "ticket",
        "--spec",
        "S-0001",
        "--titre",
        "X",
        "--type",
        "regression",
    ]);
    assert!(!out.status.success());
}

#[test]
fn status_refuses_manual_spec_en_cours_and_livree() {
    let f = Fixture::new("git");
    seed_delivery(&f, "en-cours", &[("parseur", "doing")], "");
    let out = f.semis(&["status", "S-0001", "livree"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("semis release"), "stderr: {stderr}");

    let out = f.semis(&["status", "S-0001", "en-cours"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("semis release"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn status_refuses_reopen_of_released_ticket_even_with_force() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let out = f.semis(&["status", "T-0001", "todo", "--force"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("livré"), "stderr: {stderr}");
    let ticket = f.read("tickets/2026-12-13-parseur.md");
    assert!(ticket.contains("statut: fait"), "ticket: {ticket}");
}

#[test]
fn status_ticket_recomputes_spec_status_to_en_cours() {
    let f = Fixture::new("git");
    seed_delivery(&f, "validee", &[("parseur", "todo")], "");
    let out = f.semis(&["status", "T-0001", "doing"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("statut: en-cours"), "spec: {spec}");
}

#[test]
fn status_abandoning_last_open_ticket_marks_spec_livree() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "en-cours",
        &[("parseur", "fait"), ("parseur-2", "doing")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let out = f.semis(&["status", "T-0002", "abandonne"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let spec = f.read("specs/2026-12-13-hub.md");
    assert!(spec.contains("statut: livree"), "spec: {spec}");
}

fn check_output(f: &Fixture) -> (bool, String) {
    let out = f.semis(&["check"]);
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
fn check_rejects_release_with_unknown_ticket() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001, T-9999]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("T-9999"), "sortie: {output}");
}

#[test]
fn check_rejects_release_of_foreign_ticket() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "en-cours",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0002]\n",
    );
    f.write(
        "ideas/2026-12-13-autre.md",
        "---\nid: I-0002\ntitre: Autre\nstatut: promue\ncree: 2026-12-01\nmaj: 2026-12-01\norigine: session\ntags: []\nspec: specs/2026-12-13-autre.md\n---\n\n",
    );
    f.write(
        "specs/2026-12-13-autre.md",
        "---\nid: S-0002\ntitre: Autre\ndate: 2026-12-01\nmaj: 2026-12-01\nstatut: en-cours\nidee: ideas/2026-12-13-autre.md\norigine: session\ntickets: [T-0002]\n---\n\n",
    );
    f.write(
        "tickets/2026-12-13-autre.md",
        "---\nid: T-0002\ntitre: Autre\nstatut: fait\nspec: specs/2026-12-13-autre.md\nprojet: semis\norigine: session\nmaj: 2026-12-01\ndepends: []\ncommits: [abc1234]\n---\n\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("appartient"), "sortie: {output}");
}

#[test]
fn check_rejects_release_with_open_ticket() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "todo")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("fait"), "sortie: {output}");
}

#[test]
fn check_rejects_ticket_released_twice() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-12\n  tickets: [T-0001]\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("deux fois"), "sortie: {output}");
}

#[test]
fn check_rejects_decreasing_release_dates() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait"), ("parseur-2", "fait")],
        "releases:\n- date: 2026-12-10\n  tickets: [T-0001]\n- date: 2026-12-05\n  tickets: [T-0002]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("croissantes"), "sortie: {output}");
}

#[test]
fn check_rejects_release_before_spec_date() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-11-01\n  tickets: [T-0001]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("antérieure"), "sortie: {output}");
}

#[test]
fn check_rejects_livree_without_release() {
    let f = Fixture::new("git");
    seed_delivery(&f, "livree", &[("parseur", "fait")], "");
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("sans livraison"), "sortie: {output}");
}

#[test]
fn check_rejects_livree_with_open_ticket() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "livree",
        &[("parseur", "fait"), ("parseur-2", "todo")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("non livré"), "sortie: {output}");
}

#[test]
fn check_rejects_en_cours_without_open_ticket() {
    let f = Fixture::new("git");
    seed_delivery(
        &f,
        "en-cours",
        &[("parseur", "fait")],
        "releases:\n- date: 2026-12-13\n  tickets: [T-0001]\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("sans travail ouvert"), "sortie: {output}");
}

#[test]
fn check_rejects_validee_with_ticket() {
    let f = Fixture::new("git");
    seed_delivery(&f, "validee", &[("parseur", "todo")], "");
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("ticket non livré"), "sortie: {output}");
}

#[test]
fn check_rejects_dangling_suite_de() {
    let f = Fixture::new("git");
    f.write(
        "ideas/2026-12-13-suite.md",
        "---\nid: I-0002\ntitre: Suite\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\nsuite_de: I-9999\n---\n\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("suite_de"), "sortie: {output}");
}

#[test]
fn check_rejects_self_suite_de() {
    let f = Fixture::new("git");
    f.write(
        "ideas/2026-12-13-suite.md",
        "---\nid: I-0002\ntitre: Suite\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\ntags: []\nsuite_de: I-0002\n---\n\n",
    );
    let (ok, output) = check_output(&f);
    assert!(!ok, "sortie: {output}");
    assert!(output.contains("elle-même"), "sortie: {output}");
}

#[test]
fn check_warns_about_done_ticket_never_released() {
    let f = Fixture::new("git");
    seed_delivery(&f, "en-cours", &[("parseur", "fait")], "");
    let (ok, output) = check_output(&f);
    assert!(ok, "sortie: {output}");
    assert!(output.contains("non livré"), "sortie: {output}");
}

#[test]
fn new_records_suite_de_link() {
    let f = Fixture::new("git");
    let first = f.semis(&["new", "Besoin initial"]);
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let out = f.semis(&["new", "Besoin changé", "--suite-de", "I-0001"]);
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
    let out = f.semis(&["new", "Orpheline", "--suite-de", "I-9999"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("suite_de"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!f.dir.join("ideas/2026-12-13-orpheline.md").exists());
    assert_eq!(f.git_log().lines().count(), 1, "log: {}", f.git_log());
}
