use anyhow::Result;

use crate::model::Meta;
use crate::repo::Repo;

pub struct ListArgs {
    pub statut: Option<String>,
    pub tag: Option<String>,
    pub projet: Option<String>,
}

pub fn run(repo: &Repo, args: ListArgs) -> Result<()> {
    let mut docs = repo.docs()?;
    docs.sort_by(|a, b| a.kind().cmp(&b.kind()).then_with(|| a.id().cmp(b.id())));
    for doc in docs {
        if let Some(statut) = &args.statut {
            if doc.statut() != statut {
                continue;
            }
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
        if let Some(projet) = &args.projet {
            let matched = match &doc.meta {
                Meta::Ticket(ticket) => ticket.projet.as_deref() == Some(projet.as_str()),
                _ => false,
            };
            if !matched {
                continue;
            }
        }
        let relative = doc.path.strip_prefix(repo.path()).unwrap_or(&doc.path);
        println!(
            "{}\t{}\t{}\t{}",
            doc.id(),
            doc.statut(),
            doc.titre(),
            relative.display()
        );
    }
    Ok(())
}
