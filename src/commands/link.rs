use anyhow::{Result, anyhow, bail};
use serde_yaml::Value;

use crate::commands::{find, preflight};
use crate::frontmatter;
use crate::model::Meta;
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

pub fn run(repo: &Repo, reference: &str, sha: &str) -> Result<()> {
    preflight(repo, false, false)?;
    let docs = repo.docs()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    let Meta::Ticket(ticket) = &doc.meta else {
        bail!("{reference} n'est pas un ticket");
    };
    if ticket.commits.iter().any(|value| value == sha) {
        println!("{}\t{sha}", ticket.id);
        return Ok(());
    }

    let mut commits: Vec<Value> = ticket
        .commits
        .iter()
        .map(|value| Value::String(value.clone()))
        .collect();
    commits.push(Value::String(sha.to_string()));
    let text = std::fs::read_to_string(&doc.path)?;
    let text = frontmatter::update_field(&text, "commits", Value::Sequence(commits))?;
    let text = frontmatter::update_field(&text, "maj", slug::today().to_string().into())?;
    std::fs::write(&doc.path, text)?;

    Vcs::commit(repo.path(), &format!("link({}): {sha}", ticket.id))?;
    println!("{}\t{sha}", ticket.id);
    Ok(())
}
