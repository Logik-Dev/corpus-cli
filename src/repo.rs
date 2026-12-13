use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;

use crate::frontmatter;
use crate::model::{Document, Domain, Kind, Meta};

pub struct Repo {
    root: PathBuf,
}

impl Repo {
    pub fn open(root: Option<&Path>) -> Result<Repo> {
        let root = match root {
            Some(path) => path.to_path_buf(),
            None => match std::env::var_os("SEMIS_HOME") {
                Some(value) => PathBuf::from(value),
                None => {
                    let mut dir = std::env::current_dir().context("dossier courant")?;
                    loop {
                        if is_hub(&dir) {
                            break dir;
                        }
                        if !dir.pop() {
                            bail!("not a semis repository (run from the hub or set SEMIS_HOME)");
                        }
                    }
                }
            },
        };
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        if !is_hub(&root) {
            bail!(
                "{} is not a semis repository (missing ideas/, specs/ or tickets/)",
                root.display()
            );
        }
        Ok(Repo { root })
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn docs(&self) -> Result<Vec<Document>> {
        let mut docs = Vec::new();
        for kind in [Kind::Idea, Kind::Spec, Kind::Ticket] {
            let dir = self.root.join(kind.dir());
            let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
                .with_context(|| format!("lecture de {}", dir.display()))?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.extension().map(|ext| ext == "md").unwrap_or(false))
                .collect();
            paths.sort();
            for path in paths {
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("lecture de {}", path.display()))?;
                let (yaml, _body) = frontmatter::split(&text)
                    .with_context(|| format!("frontmatter de {}", path.display()))?;
                let context = || format!("frontmatter de {}", path.display());
                let meta = match kind {
                    Kind::Idea => Meta::Idea(frontmatter::parse(yaml).with_context(context)?),
                    Kind::Spec => Meta::Spec(frontmatter::parse(yaml).with_context(context)?),
                    Kind::Ticket => Meta::Ticket(frontmatter::parse(yaml).with_context(context)?),
                };
                docs.push(Document { meta, path });
            }
        }
        Ok(docs)
    }

    pub fn next_id(&self, kind: Kind) -> Result<String> {
        let prefix = format!("{}-", kind.prefix());
        let mut max = 0u32;
        for doc in self.docs()? {
            if doc.kind() != kind {
                continue;
            }
            if let Some(rest) = doc.id().strip_prefix(&prefix) {
                if let Ok(number) = rest.parse::<u32>() {
                    max = max.max(number);
                }
            }
        }
        Ok(format!("{}-{:04}", kind.prefix(), max + 1))
    }

    pub fn domain_path(&self, app: &str) -> PathBuf {
        self.root.join("domains").join(format!("{app}.md"))
    }

    /// Chemins des fiches de domaine (`domains/*.md`), hors `_*` (gabarits).
    pub fn domain_files(&self) -> Result<Vec<PathBuf>> {
        let dir = self.root.join("domains");
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .with_context(|| format!("lecture de {}", dir.display()))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().map(|ext| ext == "md").unwrap_or(false))
            .filter(|path| {
                !path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.starts_with('_'))
                    .unwrap_or(false)
            })
            .collect();
        paths.sort();
        Ok(paths)
    }

    /// Fiches de domaine parsées.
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

    pub fn doc_path(&self, kind: Kind, date: NaiveDate, slug: &str) -> PathBuf {
        self.root.join(kind.dir()).join(format!("{date}-{slug}.md"))
    }

    pub fn unique_doc_path(&self, kind: Kind, date: NaiveDate, slug: &str) -> PathBuf {
        let mut candidate = self.doc_path(kind, date, slug);
        let mut suffix = 2;
        while candidate.exists() {
            candidate = self
                .root
                .join(kind.dir())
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

fn is_hub(dir: &Path) -> bool {
    ["ideas", "specs", "tickets"]
        .iter()
        .all(|name| dir.join(name).is_dir())
}
