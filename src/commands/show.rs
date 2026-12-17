use anyhow::{Result, anyhow};
use serde_json::json;

use crate::commands::{find, relative};
use crate::model::Meta;
use crate::repo::Repo;

pub fn output(repo: &Repo, reference: &str, json_out: bool) -> Result<String> {
    let docs = repo.documents()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    let text = std::fs::read_to_string(&doc.path)?;
    if json_out {
        let value = match &doc.meta {
            Meta::Idea(idea) => json!({
                "id": idea.id,
                "kind": "idea",
                "titre": idea.titre,
                "statut": idea.statut.as_str(),
                "projet": idea.projet,
                "resume": null,
                "path": relative(repo, &doc.path),
                "body": text,
            }),
            Meta::Spec(spec) => json!({
                "id": spec.id,
                "kind": "spec",
                "titre": spec.titre,
                "statut": spec.statut.as_str(),
                "projet": spec.projet,
                "resume": spec.resume,
                "path": relative(repo, &doc.path),
                "body": text,
            }),
        };
        return Ok(serde_json::to_string(&value)?);
    }
    Ok(format!("{}\n\n{text}", doc.path.display()))
}

pub fn run(repo: &Repo, reference: &str, json_out: bool) -> Result<()> {
    print!("{}", output(repo, reference, json_out)?);
    Ok(())
}
