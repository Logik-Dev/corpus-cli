use anyhow::{Result, anyhow, bail};

use crate::commands::{find, preflight};
use crate::frontmatter;
use crate::model::{Kind, Meta};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

pub fn run(repo: &Repo, reference: &str, new_status: &str, force: bool) -> Result<()> {
    preflight(repo, false, false)?;
    let docs = repo.documents()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    let from = doc.statut();

    if doc.kind() == Kind::Idea
        && new_status == "promue"
        && let Meta::Idea(idea) = &doc.meta
        && idea.spec.is_none()
    {
        bail!("utilise `corpus promote` pour lier une spec avant le statut `promue`");
    }
    if !allowed(doc.kind(), from, new_status, force) {
        bail!("transition refusée: {from} -> {new_status}");
    }

    let text = std::fs::read_to_string(&doc.path)?;
    let text = frontmatter::update_field(&text, "statut", new_status.into())?;
    let text = frontmatter::update_field(&text, "maj", slug::today().to_string().into())?;
    std::fs::write(&doc.path, text)?;
    Vcs::commit(
        repo.path(),
        &format!("status({}): {from} -> {new_status}", doc.id()),
    )?;
    println!("{}\t{from}\t{new_status}", doc.id());
    Ok(())
}

pub fn allowed(kind: Kind, from: &str, to: &str, force: bool) -> bool {
    if force && from != to {
        return true;
    }
    match kind {
        Kind::Idea => matches!(
            (from, to),
            ("graine", "mure") | ("mure", "promue") | (_, "abandonnee")
        ),
        Kind::Spec => matches!(
            (from, to),
            ("brouillon", "validee")
                | ("validee", "en-cours")
                | ("validee", "livree")
                | ("en-cours", "livree")
                | (_, "abandonnee")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idea_transitions() {
        assert!(allowed(Kind::Idea, "graine", "mure", false));
        assert!(allowed(Kind::Idea, "mure", "promue", false));
        assert!(!allowed(Kind::Idea, "graine", "promue", false));
        assert!(allowed(Kind::Idea, "graine", "abandonnee", false));
        assert!(allowed(Kind::Idea, "graine", "promue", true));
    }

    #[test]
    fn spec_transitions() {
        assert!(allowed(Kind::Spec, "brouillon", "validee", false));
        assert!(allowed(Kind::Spec, "validee", "en-cours", false));
        assert!(allowed(Kind::Spec, "validee", "livree", false));
        assert!(allowed(Kind::Spec, "en-cours", "livree", false));
        assert!(!allowed(Kind::Spec, "brouillon", "livree", false));
        assert!(allowed(Kind::Spec, "livree", "en-cours", true));
    }
}
