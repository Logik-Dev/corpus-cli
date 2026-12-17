use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use anyhow::Result;
use serde::Serialize;
use serde_yaml::Value;

use crate::commands::{body_of, project_of_path, relative};
use crate::frontmatter;
use crate::model::{DocMeta, Domain, IdeaStatus, Kind, Meta, Project};
use crate::repo::Repo;
use crate::slug;

#[derive(Debug, Serialize)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn run(repo: &Repo, json_out: bool) -> Result<()> {
    let report = match check(repo) {
        Ok(report) => report,
        Err(err) => {
            let message = format!("{err:#}");
            if json_out {
                let report = Report {
                    errors: vec![message],
                    warnings: Vec::new(),
                };
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!("E: {message}");
                println!("1 erreur, 0 avertissement");
            }
            std::process::exit(1);
        }
    };
    if json_out {
        println!("{}", serde_json::to_string(&report)?);
    } else {
        for error in &report.errors {
            println!("E: {error}");
        }
        for warning in &report.warnings {
            println!("W: {warning}");
        }
        let errors = plural(report.errors.len(), "erreur", "erreurs");
        let warnings = plural(report.warnings.len(), "avertissement", "avertissements");
        println!(
            "{} {}, {} {}",
            report.errors.len(),
            errors,
            report.warnings.len(),
            warnings
        );
    }
    if !report.errors.is_empty() {
        std::process::exit(1);
    }
    Ok(())
}

pub fn check(repo: &Repo) -> Result<Report> {
    let docs = repo.documents()?;
    let today = slug::today();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let mut project_slugs = BTreeSet::new();
    check_projects(repo, &mut project_slugs, &mut errors)?;

    let mut by_id: BTreeMap<String, &crate::model::Document> = BTreeMap::new();
    let mut by_path: BTreeMap<String, &crate::model::Document> = BTreeMap::new();
    for doc in &docs {
        let path = relative(repo, &doc.path);
        by_path.insert(path.clone(), doc);
        if let Some(previous) = by_id.insert(doc.id().to_string(), doc) {
            errors.push(format!(
                "id dupliqué {} ({} et {})",
                doc.id(),
                relative(repo, &previous.path),
                path
            ));
        }
        if !doc.id().starts_with(&format!("{}-", doc.kind().prefix())) {
            errors.push(format!(
                "{}: id {} incompatible avec le dossier {}",
                path,
                doc.id(),
                doc.kind().dir()
            ));
        }
    }

    for doc in &docs {
        let path = relative(repo, &doc.path);
        match &doc.meta {
            Meta::Idea(idea) => {
                if idea.maj < idea.cree {
                    errors.push(format!("{}: maj antérieure à cree", path));
                }
                if let Some(projet) = &idea.projet
                    && !project_slugs.contains(projet)
                {
                    errors.push(format!("{}: projet inconnu `{projet}`", path));
                }
                if let Some(spec_path) = &idea.spec {
                    match by_path.get(spec_path) {
                        Some(spec_doc) if spec_doc.kind() == Kind::Spec => {
                            if let Meta::Spec(spec) = &spec_doc.meta {
                                if spec.idee != path {
                                    errors.push(format!(
                                        "{}: spec {} ne pointe pas vers cette idée",
                                        path, spec_path
                                    ));
                                }
                                if let Some(projet) = &idea.projet
                                    && spec.projet != *projet
                                {
                                    errors.push(format!(
                                        "{}: projet `{projet}` incohérent avec la spec {}",
                                        path, spec_path
                                    ));
                                }
                            }
                        }
                        Some(_) => {
                            errors.push(format!("{}: {} n'est pas une spec", path, spec_path))
                        }
                        None => errors.push(format!("{}: spec absente {}", path, spec_path)),
                    }
                }
                if idea.statut == IdeaStatus::Promue && idea.spec.is_none() {
                    errors.push(format!("{}: idée promue sans spec", path));
                }
                if let Some(target) = &idea.suite_de {
                    if target == &idea.id {
                        errors.push(format!("{}: suite_de pointe vers elle-même", path));
                    } else {
                        match by_id.get(target) {
                            Some(doc) if doc.kind() == Kind::Idea => {}
                            Some(_) => errors
                                .push(format!("{}: suite_de {} n'est pas une idée", path, target)),
                            None => errors.push(format!("{}: suite_de absente {}", path, target)),
                        }
                    }
                }
                if idea.statut == IdeaStatus::Graine && (today - idea.maj).num_days() > 14 {
                    warnings.push(format!(
                        "{}: graine sans nouvelles depuis {} jours",
                        idea.id,
                        (today - idea.maj).num_days()
                    ));
                }
            }
            Meta::Spec(spec) => {
                if spec.maj < spec.date {
                    errors.push(format!("{}: maj antérieure à date", path));
                }
                if spec.resume.trim().is_empty() {
                    errors.push(format!("{}: resume vide", path));
                }
                if let Some(dir_projet) = project_of_path(repo, &doc.path)
                    && spec.projet != dir_projet
                {
                    errors.push(format!(
                        "{}: projet `{}` incohérent avec le dossier `{dir_projet}`",
                        path, spec.projet
                    ));
                }
                if !project_slugs.contains(&spec.projet) {
                    errors.push(format!("{}: projet inconnu `{}`", path, spec.projet));
                }
                for app in &spec.domaines {
                    if !repo.domain_path(&spec.projet, app).is_file() {
                        errors.push(format!("{}: domaine `{app}` absent", path));
                    }
                }
                match by_path.get(&spec.idee) {
                    Some(idea_doc) if idea_doc.kind() == Kind::Idea => {
                        if let Meta::Idea(idea) = &idea_doc.meta
                            && idea.spec.as_deref() != Some(path.as_str())
                        {
                            errors.push(format!(
                                "{}: lien aller-retour manquant vers {}",
                                path, spec.idee
                            ));
                        }
                    }
                    Some(_) => errors.push(format!("{}: {} n'est pas une idée", path, spec.idee)),
                    None => errors.push(format!("{}: idée absente {}", path, spec.idee)),
                }
            }
        }
    }

    check_domains(repo, &mut errors, &mut warnings)?;
    check_docs(repo, &mut errors)?;
    check_mkdocs_nav(repo, &mut errors)?;
    check_links(repo, &mut errors)?;

    errors.sort();
    errors.dedup();
    warnings.sort();
    warnings.dedup();
    Ok(Report { errors, warnings })
}

fn check_projects(
    repo: &Repo,
    project_slugs: &mut BTreeSet<String>,
    errors: &mut Vec<String>,
) -> Result<()> {
    for project_dir in repo.project_dirs()? {
        let Some(slug) = project_dir.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        project_slugs.insert(slug.to_string());
        let path = project_dir.join("project.md");
        if !path.is_file() {
            errors.push(format!("projects/{slug}: project.md absent"));
            continue;
        }
        let rel_path = relative(repo, &path);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                errors.push(format!("{rel_path}: lecture impossible: {err}"));
                continue;
            }
        };
        let (yaml, _body) = match frontmatter::split(&text) {
            Ok(parts) => parts,
            Err(err) => {
                errors.push(format!("{rel_path}: {err}"));
                continue;
            }
        };
        let project: Project = match frontmatter::parse(yaml) {
            Ok(project) => project,
            Err(err) => {
                errors.push(format!("{rel_path}: {err}"));
                continue;
            }
        };
        if project.projet != slug {
            errors.push(format!(
                "{rel_path}: projet `{}` incohérent avec le dossier `{slug}`",
                project.projet
            ));
        }
        if project.resume.trim().is_empty() {
            errors.push(format!("{rel_path}: resume vide"));
        }
    }
    Ok(())
}

fn check_docs(repo: &Repo, errors: &mut Vec<String>) -> Result<()> {
    for path in repo.doc_files()? {
        let rel_path = relative(repo, &path);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                errors.push(format!("{rel_path}: lecture impossible: {err}"));
                continue;
            }
        };
        let (yaml, _body) = match frontmatter::split(&text) {
            Ok(parts) => parts,
            Err(err) => {
                errors.push(format!("{rel_path}: {err}"));
                continue;
            }
        };
        let meta: DocMeta = match frontmatter::parse(yaml) {
            Ok(meta) => meta,
            Err(err) => {
                errors.push(format!("{rel_path}: {err}"));
                continue;
            }
        };
        if meta.projet.trim().is_empty() {
            errors.push(format!("{rel_path}: projet vide"));
        }
        if meta.resume.trim().is_empty() {
            errors.push(format!("{rel_path}: resume vide"));
        }
    }
    Ok(())
}

fn check_mkdocs_nav(repo: &Repo, errors: &mut Vec<String>) -> Result<()> {
    let mkdocs = repo.path().join("mkdocs.yml");
    if !mkdocs.is_file() {
        errors.push("mkdocs.yml absent".into());
        return Ok(());
    }
    let text = match std::fs::read_to_string(&mkdocs) {
        Ok(text) => text,
        Err(err) => {
            errors.push(format!("mkdocs.yml: lecture impossible: {err}"));
            return Ok(());
        }
    };
    let value: Value = match serde_yaml::from_str(&text) {
        Ok(value) => value,
        Err(err) => {
            errors.push(format!("mkdocs.yml: YAML invalide: {err}"));
            return Ok(());
        }
    };
    let Some(nav) = value.get("nav") else {
        errors.push("mkdocs.yml: nav absente".into());
        return Ok(());
    };
    let mut raw = Vec::new();
    collect_nav_strings(nav, &mut raw);
    let nav_paths: BTreeSet<String> = raw
        .into_iter()
        .filter(|entry| entry.ends_with(".md"))
        .map(|entry| entry.replace('\\', "/"))
        .collect();

    let docs_dir = repo.path().join("docs");
    let mut docs_paths = BTreeSet::new();
    for path in repo.doc_files()? {
        let Ok(rel) = path.strip_prefix(&docs_dir) else {
            continue;
        };
        let rel = rel.display().to_string().replace('\\', "/");
        docs_paths.insert(rel.clone());
        if !nav_paths.contains(&rel) {
            errors.push(format!(
                "docs/{rel}: absent de la nav de mkdocs.yml (attendu `{rel}`)"
            ));
        }
    }
    for entry in &nav_paths {
        if !docs_paths.contains(entry) {
            errors.push(format!(
                "mkdocs.yml: entrée de nav vers un fichier absent: {entry}"
            ));
        }
    }
    Ok(())
}

fn collect_nav_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.trim().trim_start_matches("./").to_string()),
        Value::Sequence(seq) => {
            for item in seq {
                collect_nav_strings(item, out);
            }
        }
        Value::Mapping(map) => {
            for item in map.values() {
                collect_nav_strings(item, out);
            }
        }
        _ => {}
    }
}

fn check_links(repo: &Repo, errors: &mut Vec<String>) -> Result<()> {
    for path in repo.active_markdown_files()? {
        let rel_path = relative(repo, &path);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                errors.push(format!("{rel_path}: lecture impossible: {err}"));
                continue;
            }
        };
        let body = body_of(&text);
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
            let line = strip_inline_code(line);
            let mut rest = line.as_str();
            while let Some(idx) = rest.find("](") {
                let after = &rest[idx + 2..];
                let Some(end) = after.find(')') else {
                    break;
                };
                let url = parse_link_url(&after[..end]);
                if !url.is_empty() && is_relative_link(url) {
                    let target = url.split(['#', '?']).next().unwrap_or("");
                    if !target.is_empty() {
                        let resolved =
                            normalize(&path.parent().unwrap_or(repo.path()).join(target));
                        if !resolved.exists() {
                            errors.push(format!("{rel_path}: lien relatif cassé `{url}`"));
                        }
                    }
                }
                rest = &after[end + 1..];
            }
        }
    }
    Ok(())
}

fn strip_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for ch in line.chars() {
        if ch == '`' {
            in_code = !in_code;
            out.push(' ');
        } else if in_code {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_link_url(inside: &str) -> &str {
    let trimmed = inside.trim();
    if let Some(rest) = trimmed.strip_prefix('<') {
        return rest.split('>').next().unwrap_or("");
    }
    trimmed.split_whitespace().next().unwrap_or("")
}

fn is_relative_link(url: &str) -> bool {
    if url.starts_with('#') || url.starts_with('/') {
        return false;
    }
    if url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("mailto:")
        || url.starts_with("tel:")
        || url.starts_with("data:")
    {
        return false;
    }
    let first = url.split('/').next().unwrap_or("");
    !first.contains(':')
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

const DOMAIN_SECTIONS: [&str; 4] = [
    "## Contexte et objectif",
    "## Langage ubiquitaire",
    "## Contextes délimités",
    "## Invariants",
];

fn check_domains(repo: &Repo, errors: &mut Vec<String>, warnings: &mut Vec<String>) -> Result<()> {
    for path in repo.domain_files()? {
        let rel_path = relative(repo, &path);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                errors.push(format!("{rel_path}: lecture impossible: {err}"));
                continue;
            }
        };
        let (yaml, body) = match frontmatter::split(&text) {
            Ok(parts) => parts,
            Err(err) => {
                errors.push(format!("{rel_path}: {err}"));
                continue;
            }
        };
        let domain: Domain = match frontmatter::parse(yaml) {
            Ok(domain) => domain,
            Err(err) => {
                errors.push(format!("{rel_path}: {err}"));
                continue;
            }
        };
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        if domain.app != stem {
            errors.push(format!(
                "{rel_path}: app `{}` incohérent avec le nom de fichier",
                domain.app
            ));
        }
        if let Some(expected_project) = project_of_path(repo, &path)
            && domain.projet != expected_project
        {
            errors.push(format!(
                "{rel_path}: projet `{}` incohérent avec le dossier `{expected_project}`",
                domain.projet
            ));
        }

        let lines: Vec<&str> = body.lines().collect();
        let mut positions: Vec<(&str, usize)> = Vec::new();
        let mut missing = false;
        for section in DOMAIN_SECTIONS {
            match lines.iter().position(|line| line.trim_end() == section) {
                Some(position) => positions.push((section, position)),
                None => {
                    missing = true;
                    errors.push(format!("{rel_path}: section `{section}` absente"));
                }
            }
        }
        if !missing {
            let ordered = positions.windows(2).all(|pair| pair[0].1 < pair[1].1);
            if !ordered {
                errors.push(format!(
                    "{rel_path}: sections dans le mauvais ordre (attendu : {})",
                    DOMAIN_SECTIONS.join(", ")
                ));
            }
        }

        let glossary = section_lines(&lines, "## Langage ubiquitaire");
        check_glossary(&rel_path, &glossary, errors);

        let mut blocks: Vec<Vec<&str>> = Vec::new();
        for line in section_lines(&lines, "## Invariants") {
            if line.starts_with("- ") || line.starts_with("* ") {
                blocks.push(vec![line]);
            } else if let Some(block) = blocks.last_mut() {
                block.push(line);
            }
        }
        for block in blocks {
            let text = block.join(" ");
            if !text.contains("test :") {
                warnings.push(format!("{rel_path}: invariant sans test : {}", text.trim()));
            }
        }
    }
    Ok(())
}

fn section_lines<'a>(lines: &'a [&'a str], heading: &str) -> Vec<&'a str> {
    let start = match lines.iter().position(|line| line.trim_end() == heading) {
        Some(position) => position,
        None => return Vec::new(),
    };
    let mut out = Vec::new();
    for line in &lines[start + 1..] {
        if line.starts_with("## ") || line.starts_with("# ") {
            break;
        }
        out.push(*line);
    }
    out
}

fn check_glossary(rel_path: &str, lines: &[&str], errors: &mut Vec<String>) {
    let rows: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.trim_start().starts_with('|'))
        .collect();
    let data = if rows.len() > 2 { &rows[2..] } else { &[] };
    if data.is_empty() {
        errors.push(format!("{rel_path}: table du langage ubiquitaire vide"));
        return;
    }
    let mut seen = BTreeSet::new();
    for row in data {
        let cells: Vec<&str> = row
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.iter().filter(|cell| !cell.is_empty()).count() < 2 {
            errors.push(format!(
                "{rel_path}: ligne du glossaire sans deux cellules non vides: {row}"
            ));
            continue;
        }
        let term = cells.first().copied().unwrap_or("").trim();
        if !term.is_empty() && !seen.insert(term.to_string()) {
            errors.push(format!("{rel_path}: terme « {term} » dupliqué"));
        }
    }
}

fn plural(count: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}
