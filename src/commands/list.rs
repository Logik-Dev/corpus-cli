use anyhow::Result;
use serde_json::{Value, json};

use crate::commands::relative;
use crate::model::Meta;
use crate::repo::Repo;

pub struct ListArgs {
    pub statut: Option<String>,
    pub tag: Option<String>,
    pub projet: Option<String>,
    pub json: bool,
}

pub fn run(repo: &Repo, args: ListArgs) -> Result<()> {
    let mut docs = repo.documents()?;
    docs.sort_by(|a, b| a.kind().cmp(&b.kind()).then_with(|| a.id().cmp(b.id())));
    let mut rows = Vec::new();
    for doc in docs {
        if let Some(statut) = &args.statut
            && doc.statut() != statut
        {
            continue;
        }
        if let Some(tag) = &args.tag {
            let matched = match &doc.meta {
                Meta::Idea(idea) => idea.tags.iter().any(|value| value == tag),
                _ => false,
            };
            if !matched {
                continue;
            }
        }
        if let Some(projet) = &args.projet
            && doc.projet() != Some(projet.as_str())
        {
            continue;
        }
        rows.push(doc);
    }

    if args.json {
        let items: Vec<Value> = rows
            .iter()
            .map(|doc| {
                json!({
                    "id": doc.id(),
                    "kind": doc.kind().as_str(),
                    "statut": doc.statut(),
                    "titre": doc.titre(),
                    "projet": doc.projet(),
                    "resume": doc.meta.resume(),
                    "path": relative(repo, &doc.path),
                })
            })
            .collect();
        println!("{}", serde_json::to_string(&items)?);
        return Ok(());
    }

    for doc in rows {
        println!(
            "{}\t{}\t{}\t{}",
            doc.id(),
            doc.statut(),
            doc.titre(),
            relative(repo, &doc.path)
        );
    }
    Ok(())
}
