use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::commands::{body_of, relative};
use crate::context::doc_title;
use crate::frontmatter;
use crate::model::{DocMeta, Meta};
use crate::repo::Repo;

#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume: Option<String>,
}

pub fn search(repo: &Repo, termes: &[String]) -> Result<Vec<SearchHit>> {
    let query = termes.join(" ").trim().to_lowercase();
    if query.is_empty() {
        bail!("terme de recherche vide");
    }
    let mut hits = Vec::new();

    for path in repo.doc_files()? {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("lecture de {}", path.display()))?;
        let (yaml, body) = frontmatter::split(&text)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let meta: DocMeta = frontmatter::parse(yaml)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let titre = doc_title(meta.titre.as_deref(), body, &path);
        if matches(&query, &[&titre, &meta.resume, body]) {
            hits.push(SearchHit {
                path: relative(repo, &path),
                kind: "doc",
                id: None,
                titre,
                resume: Some(meta.resume),
            });
        }
    }

    for doc in repo.documents()? {
        let text = std::fs::read_to_string(&doc.path)
            .with_context(|| format!("lecture de {}", doc.path.display()))?;
        let body = body_of(&text);
        match &doc.meta {
            Meta::Idea(idea) => {
                if matches(&query, &[&idea.titre, body]) {
                    hits.push(SearchHit {
                        path: relative(repo, &doc.path),
                        kind: "idea",
                        id: Some(idea.id.clone()),
                        titre: idea.titre.clone(),
                        resume: None,
                    });
                }
            }
            Meta::Spec(spec) => {
                if matches(&query, &[&spec.titre, &spec.resume, body]) {
                    hits.push(SearchHit {
                        path: relative(repo, &doc.path),
                        kind: "spec",
                        id: Some(spec.id.clone()),
                        titre: spec.titre.clone(),
                        resume: Some(spec.resume.clone()),
                    });
                }
            }
        }
    }

    for doc in repo.domains()? {
        let text = std::fs::read_to_string(&doc.path)
            .with_context(|| format!("lecture de {}", doc.path.display()))?;
        let body = body_of(&text);
        if matches(&query, &[&doc.meta.app, body]) {
            hits.push(SearchHit {
                path: relative(repo, &doc.path),
                kind: "domain",
                id: None,
                titre: doc.meta.app.clone(),
                resume: None,
            });
        }
    }

    hits.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.kind.cmp(b.kind)));
    Ok(hits)
}

fn matches(query: &str, fields: &[&str]) -> bool {
    fields
        .iter()
        .any(|field| field.to_lowercase().contains(query))
}
