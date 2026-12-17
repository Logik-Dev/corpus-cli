use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;

use crate::commands::{body_of, relative};
use crate::frontmatter;
use crate::model::{DocMeta, Kind, Meta};
use crate::repo::Repo;

#[derive(Debug, Clone, Serialize)]
pub struct IndexEntry {
    pub path: String,
    pub titre: String,
    pub resume: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpecDetail {
    pub path: String,
    pub id: String,
    pub titre: String,
    pub statut: String,
    pub resume: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DomainBody {
    pub path: String,
    pub app: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextPacket {
    pub projet: String,
    pub project_file: String,
    pub project_summary: String,
    #[serde(skip)]
    pub project_body: String,
    pub rules: Vec<IndexEntry>,
    pub docs: Vec<IndexEntry>,
    pub specs: Vec<IndexEntry>,
    pub domains: Vec<IndexEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spec: Option<SpecDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_bodies: Option<Vec<DomainBody>>,
}

pub fn build(repo: &Repo, target: Option<&str>, here: bool) -> Result<ContextPacket> {
    if here {
        let projet = project_for_here(repo)?;
        return build_for_project(repo, &projet);
    }
    let Some(target) = target else {
        bail!("préciser --here ou une cible\n{}", choices(repo)?);
    };

    let docs = repo.documents()?;
    if let Some(doc) = docs.iter().find(|doc| {
        doc.kind() == Kind::Spec
            && (doc.id() == target
                || doc.path.file_stem().and_then(|stem| stem.to_str()) == Some(target))
    }) {
        let Meta::Spec(spec) = &doc.meta else {
            unreachable!()
        };
        let mut packet = build_for_project(repo, &spec.projet)?;
        let text = std::fs::read_to_string(&doc.path)?;
        packet.spec = Some(SpecDetail {
            path: relative(repo, &doc.path),
            id: spec.id.clone(),
            titre: spec.titre.clone(),
            statut: spec.statut.as_str().to_string(),
            resume: spec.resume.clone(),
            body: body_of(&text).to_string(),
        });
        let mut domain_bodies = Vec::new();
        for app in &spec.domaines {
            let path = repo.domain_path(&spec.projet, app);
            if !path.is_file() {
                bail!("domaine introuvable pour la spec {}: {app}", spec.id);
            }
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("lecture de {}", path.display()))?;
            domain_bodies.push(DomainBody {
                path: relative(repo, &path),
                app: app.clone(),
                body: body_of(&text).to_string(),
            });
        }
        packet.domain_bodies = Some(domain_bodies);
        return Ok(packet);
    }

    if let Some(doc) = docs.iter().find(|doc| {
        doc.kind() == Kind::Idea
            && (doc.id() == target
                || doc.path.file_stem().and_then(|stem| stem.to_str()) == Some(target))
    }) {
        let Meta::Idea(idea) = &doc.meta else {
            unreachable!()
        };
        let Some(projet) = &idea.projet else {
            bail!(
                "idée {} sans projet — attribuer un projet avec `corpus status`/`promote`\n{}",
                idea.id,
                choices(repo)?
            );
        };
        return build_for_project(repo, projet);
    }

    if repo
        .project_dirs()?
        .iter()
        .any(|dir| dir.file_name().and_then(|name| name.to_str()) == Some(target))
    {
        return build_for_project(repo, target);
    }

    bail!("cible inconnue: {target}\n{}", choices(repo)?);
}

pub fn build_for_project(repo: &Repo, projet: &str) -> Result<ContextPacket> {
    let project = repo.project(projet)?.ok_or_else(|| {
        anyhow!(
            "projet introuvable: {projet}\n{}",
            choices(repo).unwrap_or_default()
        )
    })?;
    let project_path = repo.project_path(projet);
    let project_text = std::fs::read_to_string(&project_path)
        .with_context(|| format!("lecture de {}", project_path.display()))?;
    Ok(ContextPacket {
        projet: projet.to_string(),
        project_file: relative(repo, &project_path),
        project_summary: project.resume,
        project_body: body_of(&project_text).trim().to_string(),
        rules: shared_rules(repo)?,
        docs: project_docs(repo, projet)?,
        specs: project_specs(repo, projet)?,
        domains: project_domains(repo, projet)?,
        spec: None,
        domain_bodies: None,
    })
}

pub fn render_markdown(packet: &ContextPacket) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Contexte — {}\n\n", packet.projet));
    out.push_str(&format!("Fiche projet : `{}`\n\n", packet.project_file));
    if !packet.project_body.is_empty() {
        out.push_str(packet.project_body.trim());
        out.push_str("\n\n");
    }
    out.push_str("## Règles partagées\n\n");
    render_entries(&mut out, &packet.rules);
    out.push_str("\n## Docs du projet\n\n");
    render_entries(&mut out, &packet.docs);
    out.push_str("\n## Specs\n\n");
    render_entries(&mut out, &packet.specs);
    out.push_str("\n## Domaines\n\n");
    render_entries(&mut out, &packet.domains);

    if let Some(spec) = &packet.spec {
        out.push_str(&format!(
            "\n## Spec `{}` — {}\n\nStatut : {} — {}\n\n{}\n",
            spec.id,
            spec.titre,
            spec.statut,
            spec.resume,
            spec.body.trim()
        ));
        if let Some(bodies) = &packet.domain_bodies {
            for domain in bodies {
                out.push_str(&format!(
                    "\n### Domaine `{}` (`{}`)\n\n{}\n",
                    domain.app,
                    domain.path,
                    domain.body.trim()
                ));
            }
        }
    }
    out
}

fn render_entries(out: &mut String, entries: &[IndexEntry]) {
    if entries.is_empty() {
        out.push_str("(aucun)\n");
        return;
    }
    for entry in entries {
        if entry.resume.trim().is_empty() {
            out.push_str(&format!("- `{}` — **{}**\n", entry.path, entry.titre));
        } else {
            out.push_str(&format!(
                "- `{}` — **{}** — {}\n",
                entry.path, entry.titre, entry.resume
            ));
        }
    }
}

fn shared_rules(repo: &Repo) -> Result<Vec<IndexEntry>> {
    let dir = repo.path().join("docs").join("shared");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .with_context(|| format!("lecture de {}", dir.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().map(|ext| ext == "md").unwrap_or(false))
        .collect();
    paths.sort();
    let mut entries = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("lecture de {}", path.display()))?;
        let (yaml, body) = frontmatter::split(&text)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let meta: DocMeta = frontmatter::parse(yaml)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let titre = doc_title(meta.titre.as_deref(), body, &path);
        entries.push(IndexEntry {
            path: relative(repo, &path),
            titre,
            resume: meta.resume,
            id: None,
        });
    }
    Ok(entries)
}

fn project_docs(repo: &Repo, projet: &str) -> Result<Vec<IndexEntry>> {
    let dir = repo.path().join("docs").join("projects").join(projet);
    let mut paths = Vec::new();
    collect_md(&dir, &mut paths)?;
    paths.sort();
    let mut entries = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("lecture de {}", path.display()))?;
        let (yaml, body) = frontmatter::split(&text)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let meta: DocMeta = frontmatter::parse(yaml)
            .with_context(|| format!("frontmatter de {}", path.display()))?;
        let titre = doc_title(meta.titre.as_deref(), body, &path);
        entries.push(IndexEntry {
            path: relative(repo, &path),
            titre,
            resume: meta.resume,
            id: None,
        });
    }
    Ok(entries)
}

fn project_specs(repo: &Repo, projet: &str) -> Result<Vec<IndexEntry>> {
    let docs = repo.documents()?;
    let mut entries: Vec<IndexEntry> = docs
        .iter()
        .filter_map(|doc| match &doc.meta {
            Meta::Spec(spec) if spec.projet == projet => Some(IndexEntry {
                path: relative(repo, &doc.path),
                titre: spec.titre.clone(),
                resume: spec.resume.clone(),
                id: Some(spec.id.clone()),
            }),
            _ => None,
        })
        .collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

fn project_domains(repo: &Repo, projet: &str) -> Result<Vec<IndexEntry>> {
    let mut entries: Vec<IndexEntry> = repo
        .domains()?
        .into_iter()
        .filter(|doc| doc.meta.projet == projet)
        .map(|doc| IndexEntry {
            path: relative(repo, &doc.path),
            titre: doc.meta.app,
            resume: String::new(),
            id: None,
        })
        .collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

pub fn doc_title(titre: Option<&str>, body: &str, path: &Path) -> String {
    if let Some(titre) = titre
        && !titre.trim().is_empty()
    {
        return titre.trim().to_string();
    }
    let mut in_fence = false;
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            let title = rest.trim();
            if !title.is_empty() {
                return title.to_string();
            }
        }
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .to_string()
}

pub fn project_for_here(repo: &Repo) -> Result<String> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| repo.path().to_path_buf());
    project_for_dir(repo, &cwd)
}

pub fn project_for_dir(repo: &Repo, dir: &Path) -> Result<String> {
    let cwd = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut candidates = Vec::new();
    if let Ok(out) = Command::new("git")
        .current_dir(&cwd)
        .args(["remote", "get-url", "origin"])
        .output()
        && out.status.success()
    {
        let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Some(name) = url_basename(&url) {
            candidates.push(name);
        }
    }
    if let Ok(out) = Command::new("git")
        .current_dir(&cwd)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        && out.status.success()
    {
        let top = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Some(name) = Path::new(&top).file_name().and_then(|name| name.to_str()) {
            candidates.push(name.to_string());
        }
    }
    if let Some(name) = cwd.file_name().and_then(|name| name.to_str()) {
        candidates.push(name.to_string());
    }

    for candidate in &candidates {
        for project_dir in repo.project_dirs()? {
            let Some(slug) = project_dir.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if slug.eq_ignore_ascii_case(candidate) {
                return Ok(slug.to_string());
            }
            if let Some(project) = repo.project(slug)?
                && project
                    .repos
                    .iter()
                    .any(|repo_name| repo_name.eq_ignore_ascii_case(candidate))
            {
                return Ok(slug.to_string());
            }
        }
    }
    bail!(
        "projet introuvable pour le dossier courant (candidats : {})\n{}",
        if candidates.is_empty() {
            "aucun".to_string()
        } else {
            candidates.join(", ")
        },
        choices(repo)?
    )
}

fn url_basename(url: &str) -> Option<String> {
    let trimmed = url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let last = trimmed
        .rsplit(['/', ':'])
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches(".git");
    (!last.is_empty()).then(|| last.to_string())
}

pub fn choices(repo: &Repo) -> Result<String> {
    let projects: Vec<String> = repo
        .project_dirs()?
        .iter()
        .filter_map(|dir| dir.file_name().and_then(|name| name.to_str()))
        .map(str::to_string)
        .collect();
    let mut targets = Vec::new();
    if let Ok(docs) = repo.documents() {
        for doc in docs {
            targets.push(doc.id().to_string());
            if let Some(stem) = doc.path.file_stem().and_then(|stem| stem.to_str())
                && stem != doc.id()
            {
                targets.push(stem.to_string());
            }
        }
    }
    Ok(format!(
        "projets valides : {}\ncibles valides : {}",
        if projects.is_empty() {
            "(aucun)".to_string()
        } else {
            projects.join(", ")
        },
        if targets.is_empty() {
            "(aucune)".to_string()
        } else {
            targets.join(", ")
        }
    ))
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("lecture de {}", dir.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_md(&path, out)?;
        } else if path.extension().map(|ext| ext == "md").unwrap_or(false) {
            out.push(path);
        }
    }
    Ok(())
}
