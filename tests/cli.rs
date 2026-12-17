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
        std::fs::write(self.dir.join(rel), content).unwrap();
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

    let outside = std::env::temp_dir().join(format!("semis-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_corpus"))
        .current_dir(&outside)
        .args(["new", "Depuis env"])
        .env("CORPUS_TODAY", "2026-12-13")
        .env("CORPUS_HOME", &f.dir)
        .output()
        .expect("corpus should run");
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
    let out = f.corpus(&["list"]);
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
    let out = f.corpus(&["list", "--statut", "graine"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"));
    assert!(!stdout.contains("I-0002"));
    assert!(!stdout.contains("S-0001"));

    let out = f.corpus(&["list", "--tag", "workflow"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("I-0001"));
    assert!(!stdout.contains("I-0002"));

    let out = f.corpus(&["list", "--projet", "semis"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("T-0001"));
    assert!(!stdout.contains("I-0001"));
}

#[test]
fn show_resolves_id_and_filename_stem() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let by_id = f.corpus(&["show", "I-0001"]);
    assert!(by_id.status.success());
    let out = String::from_utf8_lossy(&by_id.stdout);
    assert!(out.contains("2026-12-13-hub.md"));
    assert!(out.contains("corps idée"));

    let by_stem = f.corpus(&["show", "2026-12-13-hub"]);
    assert!(by_stem.status.success());
}

#[test]
fn show_unknown_id_fails() {
    let f = Fixture::new("git");
    seed_docs(&f);
    let out = f.corpus(&["show", "I-9999"]);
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
    let out = f.corpus(&["promote", "I-0001"]);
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
    let out = f.corpus(&["promote", "I-0001"]);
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
    let out = f.corpus(&["status", "S-0001", "validee"]);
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
fn status_ticket_fait_to_todo_needs_force() {
    let f = Fixture::new("git");
    f.write(
        "tickets/2026-12-13-parseur.md",
        "---\nid: T-0001\ntitre: Parseur\nstatut: fait\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: [abc1234]\n---\n\ncorps\n",
    );
    f.commit_all();
    let out = f.corpus(&["status", "T-0001", "todo"]);
    assert!(!out.status.success());
    let out = f.corpus(&["status", "T-0001", "todo", "--force"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
    assert!(!out.status.success());
}

#[test]
fn check_detects_dependency_cycle() {
    let f = Fixture::new("bare");
    valid_hub(&f);
    f.write("tickets/2026-12-13-a.md", "---\nid: T-0002\ntitre: A\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: [T-0003]\ncommits: []\n---\n\n");
    f.write("tickets/2026-12-13-b.md", "---\nid: T-0003\ntitre: B\nstatut: todo\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: [T-0002]\ncommits: []\n---\n\n");
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
    assert!(!out.status.success());
}

#[test]
fn check_flags_done_without_commit() {
    let f = Fixture::new("bare");
    valid_hub(&f);
    f.write("tickets/2026-12-13-parseur.md", "---\nid: T-0001\ntitre: Parseur\nstatut: fait\nspec: specs/2026-12-13-hub.md\nprojet: semis\norigine: session\nmaj: 2026-12-13\ndepends: []\ncommits: []\n---\n\n");
    let out = f.corpus(&["check"]);
    assert!(!out.status.success());
}

#[test]
fn check_warnings_do_not_fail() {
    let f = Fixture::new("bare");
    f.write("ideas/a.md", "---\nid: I-0001\ntitre: A\nstatut: graine\ncree: 2026-01-01\nmaj: 2026-01-01\norigine: session\ntags: []\n---\n\n");
    let out = f.corpus(&["check"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("avertissement"));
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

#[test]
fn check_names_the_file_with_bad_frontmatter() {
    let f = Fixture::new("bare");
    f.write("ideas/bad.md", "---\ntitre: Sans id ni statut\n---\n\n");
    let out = f.corpus(&["check"]);
    assert!(!out.status.success());
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(all.contains("ideas/bad.md"), "output: {all}");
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
    let out = f.corpus(&["domain", "new", "Semis Hub"]);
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
    assert!(f.corpus(&["domain", "new", "Semis"]).status.success());
    let out = f.corpus(&["domain", "new", "Semis"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("existe"), "stderr: {stderr}");
}

#[test]
fn domain_new_refuses_dirty_worktree() {
    let f = Fixture::new("git");
    std::fs::write(f.dir.join("dirty.txt"), "dirty\n").unwrap();
    let out = f.corpus(&["domain", "new", "Sale"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("working copy"), "stderr: {stderr}");
}

#[test]
fn domain_new_refuses_empty_name() {
    let f = Fixture::new("git");
    let out = f.corpus(&["domain", "new", "!!!"]);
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
    let out = f.corpus(&["domain", "show", "semis"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("domains/semis.md"), "stdout: {stdout}");
    assert!(stdout.contains("corps semis"), "stdout: {stdout}");

    let unknown = f.corpus(&["domain", "show", "inconnue"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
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
    let out = f.corpus(&["check"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stdout: {stdout}");
    assert!(!stdout.contains("invariant sans test"), "sortie: {stdout}");
}

#[test]
fn status_refuses_manual_spec_en_cours_and_livree() {
    let f = Fixture::new("git");
    seed_delivery(&f, "en-cours", &[("parseur", "doing")], "");
    let out = f.corpus(&["status", "S-0001", "livree"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("déduit"), "stderr: {stderr}");

    let out = f.corpus(&["status", "S-0001", "en-cours"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("déduit"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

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
                "---\nid: {id}\ntitre: {slug}\nstatut: {statut}\nspec: specs/2026-12-13-hub.md\nprojet: semis\rorigine: session\nmaj: 2026-12-01\ndepends: []\ncommits: [abc1234]\n---\n\ncorps\n"
            ),
        );
    }
    f.commit_all();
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
