use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;

use crate::frontmatter;
use crate::model::{Document, Domain, Kind, Meta, Project};

pub struct Repo {
    root: PathBuf,
}

impl Repo {
    pub fn open(root: Option<&Path>) -> Result<Repo> {
        let root = match root {
            Some(path) => path.to_path_buf(),
            None => match std::env::var_os("CORPUS_HOME") {
                Some(value) => PathBuf::from(value),
                None => {
                    let mut dir = std::env::current_dir().context("dossier courant")?;
                    loop {
                        if is_corpus(&dir) {
                            break dir;
                        }
                        if !dir.pop() {
                            bail!(
                                "not a corpus repository (run from the corpus or set CORPUS_HOME)"
                            );
                        }
                    }
                }
            },
        };
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        if !is_corpus(&root) {
            bail!(
                "{} is not a corpus repository (missing ideas/ or projects/)",
                root.display()
            );
        }
        Ok(Repo { root })
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    fn read_dir_md(&self, dir: &Path) -> Result<Vec<PathBuf>> {
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
            .with_context(|| format!("lecture de {}", dir.display()))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().map(|ext| ext == "md").unwrap_or(false))
            .collect();
        paths.sort();
        Ok(paths)
    }

    pub fn idea_files(&self) -> Result<Vec<PathBuf>> {
        self.read_dir_md(&self.root.join("ideas"))
    }

    pub fn project_dirs(&self) -> Result<Vec<PathBuf>> {
        let dir = self.root.join("projects");
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .with_context(|| format!("lecture de {}", dir.display()))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        paths.sort();
        Ok(paths)
    }

    pub fn spec_files(&self) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        for project in self.project_dirs()? {
            paths.extend(self.read_dir_md(&project.join("specs"))?);
        }
        paths.sort();
        Ok(paths)
    }

    pub fn documents(&self) -> Result<Vec<Document>> {
        let mut docs = Vec::new();
        for path in self.idea_files()? {
            docs.push(parse_document(Kind::Idea, path)?);
        }
        for path in self.spec_files()? {
            docs.push(parse_document(Kind::Spec, path)?);
        }
        Ok(docs)
    }

    pub fn next_id(&self, kind: Kind) -> Result<String> {
        let prefix = format!("{}-", kind.prefix());
        let mut max = 0u32;
        for doc in self.documents()? {
            if doc.kind() != kind {
                continue;
            }
            if let Some(rest) = doc.id().strip_prefix(&prefix)
                && let Ok(number) = rest.parse::<u32>()
            {
                max = max.max(number);
            }
        }
        Ok(format!("{}-{:04}", kind.prefix(), max + 1))
    }

    pub fn project_path(&self, projet: &str) -> PathBuf {
        self.root.join("projects").join(projet).join("project.md")
    }

    pub fn project(&self, projet: &str) -> Result<Option<Project>> {
        let path = self.project_path(projet);
        if !path.is_file() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("lecture de {}", path.display()))?;
        let (yaml, _body) = frontmatter::split(&text)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let meta = frontmatter::parse(yaml)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        Ok(Some(meta))
    }

    pub fn ensure_project(&self, projet: &str) -> Result<()> {
        if self.project(projet)?.is_none() {
            bail!("projet inconnu: {projet}");
        }
        Ok(())
    }

    pub fn domain_path(&self, projet: &str, app: &str) -> PathBuf {
        self.root
            .join("projects")
            .join(projet)
            .join("domains")
            .join(format!("{app}.md"))
    }

    /// Chemins des fiches de domaine (`projects/*/domains/*.md`), hors `_*`.
    pub fn domain_files(&self) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        for project in self.project_dirs()? {
            for path in self.read_dir_md(&project.join("domains"))? {
                let hidden = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.starts_with('_'))
                    .unwrap_or(false);
                if !hidden {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        Ok(paths)
    }

    pub fn domains(&self) -> Result<Vec<DomainDoc>> {
        let mut docs = Vec::new();
        for path in self.domain_files()? {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("lecture de {}", path.display()))?;
            let (yaml, _body) = frontmatter::split(&text)
                .with_context(|| format!("frontmatter de {}", path.display()))?;
            let meta = frontmatter::parse(yaml)
                .with_context(|| format!("frontmatter de {}", path.display()))?;
            docs.push(DomainDoc { meta, path });
        }
        Ok(docs)
    }

    pub fn doc_files(&self) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        collect_md(&self.root.join("docs"), &mut paths)?;
        paths.sort();
        Ok(paths)
    }

    /// Tous les Markdown actifs du corpus (hors archive) pour la vérification des liens.
    pub fn active_markdown_files(&self) -> Result<Vec<PathBuf>> {
        let mut set = BTreeSet::new();
        for path in self.doc_files()? {
            set.insert(path);
        }
        for path in self.idea_files()? {
            set.insert(path);
        }
        for path in self.spec_files()? {
            set.insert(path);
        }
        for path in self.domain_files()? {
            set.insert(path);
        }
        for project in self.project_dirs()? {
            let path = project.join("project.md");
            if path.is_file() {
                set.insert(path);
            }
        }
        Ok(set.into_iter().collect())
    }

    pub fn idea_path(&self, date: NaiveDate, slug: &str) -> PathBuf {
        self.root.join("ideas").join(format!("{date}-{slug}.md"))
    }

    pub fn unique_idea_path(&self, date: NaiveDate, slug: &str) -> PathBuf {
        let mut candidate = self.idea_path(date, slug);
        let mut suffix = 2;
        while candidate.exists() {
            candidate = self
                .root
                .join("ideas")
                .join(format!("{date}-{slug}-{suffix}.md"));
            suffix += 1;
        }
        candidate
    }

    pub fn spec_path(&self, projet: &str, date: NaiveDate, slug: &str) -> PathBuf {
        self.root
            .join("projects")
            .join(projet)
            .join("specs")
            .join(format!("{date}-{slug}.md"))
    }

    pub fn unique_spec_path(&self, projet: &str, date: NaiveDate, slug: &str) -> PathBuf {
        let mut candidate = self.spec_path(projet, date, slug);
        let mut suffix = 2;
        while candidate.exists() {
            candidate = self
                .root
                .join("projects")
                .join(projet)
                .join("specs")
                .join(format!("{date}-{slug}-{suffix}.md"));
            suffix += 1;
        }
        candidate
    }
}

#[derive(Debug, Clone)]
pub struct DomainDoc {
    pub meta: Domain,
    pub path: PathBuf,
}

fn parse_document(kind: Kind, path: PathBuf) -> Result<Document> {
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("lecture de {}", path.display()))?;
    let (yaml, _body) =
        frontmatter::split(&text).with_context(|| format!("frontmatter de {}", path.display()))?;
    let context = || format!("frontmatter de {}", path.display());
    let meta = match kind {
        Kind::Idea => Meta::Idea(frontmatter::parse(yaml).with_context(context)?),
        Kind::Spec => Meta::Spec(frontmatter::parse(yaml).with_context(context)?),
    };
    Ok(Document { meta, path })
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("lecture de {}", dir.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_md(&path, out)?;
        } else if path.extension().map(|ext| ext == "md").unwrap_or(false) {
            out.push(path);
        }
    }
    Ok(())
}

fn is_corpus(dir: &Path) -> bool {
    dir.join("ideas").is_dir() && dir.join("projects").is_dir()
}
