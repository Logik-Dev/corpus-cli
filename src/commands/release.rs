use anyhow::{Result, anyhow, bail};

use crate::commands::{find, preflight, sync_spec_status};
use crate::frontmatter;
use crate::model::{Meta, Release, SpecStatus, TicketStatus};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

pub fn run(repo: &Repo, reference: &str) -> Result<()> {
    preflight(repo, false, false)?;
    let docs = repo.docs()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    let Meta::Spec(spec) = &doc.meta else {
        bail!("{reference} n'est pas une spec");
    };
    match spec.statut {
        SpecStatus::Brouillon => bail!("validez la spec d'abord (statut: brouillon)"),
        SpecStatus::Abandonnee => bail!("la spec est abandonnée"),
        _ => {}
    }

    let spec_rel = doc
        .path
        .strip_prefix(repo.path())
        .unwrap_or(&doc.path)
        .display()
        .to_string();
    let released: Vec<&String> = spec.releases.iter().flat_map(|r| &r.tickets).collect();
    let mut pending: Vec<String> = docs
        .iter()
        .filter_map(|doc| match &doc.meta {
            Meta::Ticket(ticket)
                if ticket.spec == spec_rel
                    && ticket.statut == TicketStatus::Fait
                    && !released.contains(&&ticket.id) =>
            {
                Some(ticket.id.clone())
            }
            _ => None,
        })
        .collect();
    pending.sort();
    if pending.is_empty() {
        bail!("rien à livrer pour {reference}");
    }

    let date = slug::today();
    let mut releases = spec.releases.clone();
    releases.push(Release {
        date,
        tickets: pending.clone(),
    });

    let text = std::fs::read_to_string(&doc.path)?;
    let text = frontmatter::update_field(&text, "releases", serde_yaml::to_value(&releases)?)?;
    let text = frontmatter::update_field(&text, "maj", date.to_string().into())?;
    std::fs::write(&doc.path, text)?;
    let statut = sync_spec_status(repo, &doc.path)?;

    let count = pending.len();
    let plural = if count > 1 { "s" } else { "" };
    Vcs::commit(
        repo.path(),
        &format!("release({}): {count} ticket{plural}", doc.id()),
    )?;
    println!("{}\t{statut}\t{}", doc.id(), pending.join(","));
    Ok(())
}
