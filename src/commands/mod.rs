use std::path::Path;

use anyhow::{Result, bail};

use crate::frontmatter;
use crate::model::Document;
use crate::repo::Repo;
use crate::vcs::Vcs;

pub mod check;
pub mod context;
pub mod domain;
pub mod list;
pub mod mcp;
pub mod new;
pub mod promote;
pub mod search;
pub mod show;
pub mod status;

pub fn preflight(repo: &Repo, allow_dirty: bool, offline: bool) -> Result<()> {
    if Vcs::detect(repo.path()).is_none() {
        bail!("not a git repository: the corpus must be versioned");
    }
    if !offline {
        // Best-effort : un dépôt sans upstream (ou une panne réseau) ne doit
        // pas empêcher une capture locale. `is_behind` voit alors la dernière
        // référence distante connue.
        Vcs::fetch(repo.path())?;
    }
    if Vcs::is_behind(repo.path())? {
        bail!("repository is behind origin; fetch and rebase first");
    }
    if !allow_dirty && !Vcs::is_clean(repo.path())? {
        bail!("working copy is not clean; commit or stash first (or --allow-dirty)");
    }
    Ok(())
}

pub fn find<'a>(docs: &'a [Document], reference: &str) -> Option<&'a Document> {
    docs.iter().find(|doc| {
        doc.id() == reference
            || doc.path.file_stem().and_then(|stem| stem.to_str()) == Some(reference)
    })
}

pub fn relative(repo: &Repo, path: &Path) -> String {
    path.strip_prefix(repo.path())
        .unwrap_or(path)
        .display()
        .to_string()
}

pub fn project_of_path(repo: &Repo, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(repo.path()).ok()?;
    let mut components = rel.components();
    if components.next()?.as_os_str() != "projects" {
        return None;
    }
    Some(
        components
            .next()?
            .as_os_str()
            .to_string_lossy()
            .into_owned(),
    )
}

/// Extrait le frontmatter d'un document sans exiger de schéma.
pub fn body_of(text: &str) -> &str {
    match frontmatter::split(text) {
        Ok((_yaml, body)) => body,
        Err(_) => text,
    }
}
