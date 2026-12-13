use anyhow::{Result, anyhow, bail};

use crate::commands::{find, preflight, sync_spec_status};
use crate::frontmatter;
use crate::model::{Document, Kind, Meta, Ticket};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

pub fn run(repo: &Repo, reference: &str, new_status: &str, force: bool) -> Result<()> {
    preflight(repo, false, false)?;
    let docs = repo.docs()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    let from = doc.statut();
    if doc.kind() == Kind::Spec && matches!(new_status, "en-cours" | "livree") {
        bail!(
            "le statut `{new_status}` est déduit : il est posé par `semis release` ou par la création d'un ticket"
        );
    }
    if let Meta::Ticket(ticket) = &doc.meta {
        if from == "fait" && new_status == "todo" && is_released(repo, &docs, ticket) {
            bail!("ticket livré : un correctif passe par un nouveau ticket, pas par une réouverture");
        }
    }
    if !allowed(doc.kind(), from, new_status, force) {
        bail!("transition refusée: {from} -> {new_status}");
    }
    if doc.kind() == Kind::Idea && new_status == "promue" {
        if let Meta::Idea(idea) = &doc.meta {
            if idea.spec.is_none() {
                bail!("utilise `semis promote` pour lier une spec avant le statut `promue`");
            }
        }
    }

    let text = std::fs::read_to_string(&doc.path)?;
    let text = frontmatter::update_field(&text, "statut", new_status.into())?;
    let text = frontmatter::update_field(&text, "maj", slug::today().to_string().into())?;
    std::fs::write(&doc.path, text)?;
    if let Meta::Ticket(ticket) = &doc.meta {
        // Un lien cassé est déjà signalé par `check` ; `status` ne doit pas
        // échouer pour autant.
        let spec_path = repo.path().join(&ticket.spec);
        if spec_path.exists() {
            sync_spec_status(repo, &spec_path)?;
        }
    }
    Vcs::commit(
        repo.path(),
        &format!("status({}): {from} -> {new_status}", doc.id()),
    )?;
    println!("{}\t{from}\t{new_status}", doc.id());
    Ok(())
}

fn is_released(repo: &Repo, docs: &[Document], ticket: &Ticket) -> bool {
    let spec_path = repo.path().join(&ticket.spec);
    docs.iter().any(|doc| match &doc.meta {
        Meta::Spec(spec) => {
            doc.path == spec_path
                && spec
                    .releases
                    .iter()
                    .any(|release| release.tickets.contains(&ticket.id))
        }
        _ => false,
    })
}

pub fn allowed(kind: Kind, from: &str, to: &str, force: bool) -> bool {
    match kind {
        Kind::Idea => match (from, to) {
            ("graine", "mure") | ("mure", "promue") => true,
            (_, "abandonnee") => true,
            _ => false,
        },
        Kind::Spec => match (from, to) {
            ("brouillon", "validee") | ("validee", "en-cours") | ("en-cours", "livree") => true,
            (_, "abandonnee") => true,
            _ => false,
        },
        Kind::Ticket => match (from, to) {
            ("todo", "doing")
            | ("doing", "bloque")
            | ("bloque", "doing")
            | ("doing", "fait")
            | ("bloque", "fait") => true,
            ("fait", "todo") => force,
            (_, "abandonne") => true,
            _ => false,
        },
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
    }

    #[test]
    fn ticket_force_is_required_to_reopen() {
        assert!(!allowed(Kind::Ticket, "fait", "todo", false));
        assert!(allowed(Kind::Ticket, "fait", "todo", true));
    }

    #[test]
    fn spec_transitions() {
        assert!(allowed(Kind::Spec, "brouillon", "validee", false));
        assert!(allowed(Kind::Spec, "validee", "en-cours", false));
        assert!(!allowed(Kind::Spec, "brouillon", "livree", false));
    }
}
