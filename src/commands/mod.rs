use std::path::Path;

use anyhow::{Result, bail};

use crate::frontmatter;
use crate::model::{Document, Meta, Spec, SpecStatus, TicketStatus};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

pub mod check;
pub mod digest;
pub mod domain;
pub mod link;
pub mod list;
pub mod new;
pub mod promote;
pub mod release;
pub mod renumber;
pub mod show;
pub mod status;
pub mod ticket;

pub fn preflight(repo: &Repo, allow_dirty: bool, offline: bool) -> Result<()> {
    if Vcs::detect(repo.path()).is_none() {
        bail!("not a git/jj repository: the hub must be versioned");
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

/// Réécrit le statut déduit d'une spec (`en-cours` / `livree`) d'après le
/// disque. Ne touche ni une spec brouillon/abandonnée, ni une spec sans ticket
/// ouvert et sans livraison, ni une spec déjà cohérente.
pub fn sync_spec_status(repo: &Repo, spec_path: &Path) -> Result<&'static str> {
    let text = std::fs::read_to_string(spec_path)?;
    let (yaml, _) = frontmatter::split(&text)?;
    let spec: Spec = frontmatter::parse(yaml)?;
    if matches!(spec.statut, SpecStatus::Brouillon | SpecStatus::Abandonnee) {
        return Ok(spec.statut.as_str());
    }
    let spec_rel = spec_path
        .strip_prefix(repo.path())
        .unwrap_or(spec_path)
        .display()
        .to_string();
    let delivered: Vec<&String> = spec.releases.iter().flat_map(|r| &r.tickets).collect();
    let open = repo.docs()?.iter().any(|doc| match &doc.meta {
        Meta::Ticket(ticket) => {
            ticket.spec == spec_rel
                && ticket.statut != TicketStatus::Abandonne
                && !delivered.contains(&&ticket.id)
        }
        _ => false,
    });
    let derived = if open {
        "en-cours"
    } else if !spec.releases.is_empty() {
        "livree"
    } else {
        return Ok(spec.statut.as_str());
    };
    if spec.statut.as_str() == derived {
        return Ok(derived);
    }
    let text = frontmatter::update_field(&text, "statut", derived.into())?;
    let text = frontmatter::update_field(&text, "maj", slug::today().to_string().into())?;
    std::fs::write(spec_path, text)?;
    Ok(derived)
}

pub fn find<'a>(docs: &'a [Document], reference: &str) -> Option<&'a Document> {
    docs.iter().find(|doc| {
        doc.id() == reference
            || doc.path.file_stem().and_then(|stem| stem.to_str()) == Some(reference)
    })
}
