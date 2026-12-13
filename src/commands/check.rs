use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use crate::frontmatter;
use crate::model::{Document, Domain, IdeaStatus, Kind, Meta, SpecStatus, TicketStatus};
use crate::repo::Repo;
use crate::slug;

pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn run(repo: &Repo) -> Result<()> {
    let report = match check(repo) {
        Ok(report) => report,
        Err(err) => {
            println!("E: {err:#}");
            println!("1 erreur, 0 avertissement");
            std::process::exit(1);
        }
    };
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
    if !report.errors.is_empty() {
        std::process::exit(1);
    }
    Ok(())
}

pub fn check(repo: &Repo) -> Result<Report> {
    let docs = repo.docs()?;
    let today = slug::today();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let mut by_id: BTreeMap<String, &Document> = BTreeMap::new();
    let mut by_path: BTreeMap<String, &Document> = BTreeMap::new();
    for doc in &docs {
        let path = rel(repo, doc);
        by_path.insert(path.clone(), doc);
        if let Some(previous) = by_id.insert(doc.id().to_string(), doc) {
            errors.push(format!(
                "id dupliqué {} ({} et {})",
                doc.id(),
                rel(repo, previous),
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
        let path = rel(repo, doc);
        match &doc.meta {
            Meta::Idea(idea) => {
                if idea.maj < idea.cree {
                    errors.push(format!("{}: maj antérieure à cree", path));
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
                            Some(_) => errors.push(format!(
                                "{}: suite_de {} n'est pas une idée",
                                path, target
                            )),
                            None => {
                                errors.push(format!("{}: suite_de absente {}", path, target))
                            }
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
                match by_path.get(&spec.idee) {
                    Some(idea_doc) if idea_doc.kind() == Kind::Idea => {
                        if let Meta::Idea(idea) = &idea_doc.meta {
                            if idea.spec.as_deref() != Some(path.as_str()) {
                                errors.push(format!(
                                    "{}: lien aller-retour manquant vers {}",
                                    path, spec.idee
                                ));
                            }
                        }
                    }
                    Some(_) => errors.push(format!("{}: {} n'est pas une idée", path, spec.idee)),
                    None => errors.push(format!("{}: idée absente {}", path, spec.idee)),
                }
                for ticket_id in &spec.tickets {
                    match by_id.get(ticket_id) {
                        Some(ticket_doc) if ticket_doc.kind() == Kind::Ticket => {
                            if let Meta::Ticket(ticket) = &ticket_doc.meta {
                                if ticket.spec != path {
                                    errors.push(format!(
                                        "{}: le ticket {} pointe vers {}",
                                        path, ticket_id, ticket.spec
                                    ));
                                }
                            }
                        }
                        Some(_) => {
                            errors.push(format!("{}: {} n'est pas un ticket", path, ticket_id))
                        }
                        None => errors.push(format!("{}: ticket absent {}", path, ticket_id)),
                    }
                }
                let mut released: BTreeSet<&str> = BTreeSet::new();
                let mut previous_date: Option<chrono::NaiveDate> = None;
                for release in &spec.releases {
                    if release.date < spec.date {
                        errors.push(format!(
                            "{}: livraison du {} antérieure à la spec",
                            path, release.date
                        ));
                    }
                    if let Some(previous) = previous_date {
                        if release.date < previous {
                            errors.push(format!(
                                "{}: dates de livraison non croissantes ({} après {})",
                                path, release.date, previous
                            ));
                        }
                    }
                    previous_date = Some(release.date);
                    for ticket_id in &release.tickets {
                        if !released.insert(ticket_id.as_str()) {
                            errors.push(format!("{}: ticket {ticket_id} livré deux fois", path));
                            continue;
                        }
                        match by_id.get(ticket_id) {
                            Some(ticket_doc) if ticket_doc.kind() == Kind::Ticket => {
                                if let Meta::Ticket(ticket) = &ticket_doc.meta {
                                    if ticket.spec != path {
                                        errors.push(format!(
                                            "{}: le ticket {ticket_id} n'appartient pas à cette spec",
                                            path
                                        ));
                                    } else if ticket.statut != TicketStatus::Fait {
                                        errors.push(format!(
                                            "{}: le ticket {ticket_id} livré n'est pas fait",
                                            path
                                        ));
                                    }
                                }
                            }
                            _ => errors.push(format!(
                                "{}: livraison cite le ticket inconnu {ticket_id}",
                                path
                            )),
                        }
                    }
                }
                let open = spec.tickets.iter().any(|ticket_id| {
                    by_id.get(ticket_id).is_some_and(|doc| match &doc.meta {
                        Meta::Ticket(ticket) => {
                            ticket.statut != TicketStatus::Abandonne
                                && !released.contains(ticket_id.as_str())
                        }
                        _ => false,
                    })
                });
                match spec.statut {
                    SpecStatus::Livree => {
                        if spec.releases.is_empty() {
                            errors.push(format!("{}: spec livree sans livraison", path));
                        }
                        if open {
                            errors.push(format!("{}: spec livree avec un ticket non livré", path));
                        }
                    }
                    SpecStatus::EnCours if !open => {
                        errors.push(format!("{}: spec en-cours sans travail ouvert", path));
                    }
                    SpecStatus::Validee | SpecStatus::Brouillon if open => {
                        errors.push(format!(
                            "{}: spec {} avec un ticket non livré",
                            path,
                            spec.statut.as_str()
                        ));
                    }
                    _ => {}
                }
                if spec.statut == SpecStatus::Validee && spec.tickets.is_empty() {
                    warnings.push(format!("{}: spec validée sans ticket", spec.id));
                }
            }
            Meta::Ticket(ticket) => {
                match by_path.get(&ticket.spec) {
                    Some(spec_doc) if spec_doc.kind() == Kind::Spec => {
                        if let Meta::Spec(spec) = &spec_doc.meta {
                            if !spec.tickets.contains(&ticket.id) {
                                errors.push(format!(
                                    "{}: la spec {} ne liste pas ce ticket",
                                    path, ticket.spec
                                ));
                            }
                        }
                    }
                    Some(_) => errors.push(format!("{}: {} n'est pas une spec", path, ticket.spec)),
                    None => errors.push(format!("{}: spec absente {}", path, ticket.spec)),
                }
                for dep in &ticket.depends {
                    match by_id.get(dep) {
                        Some(dep_doc) if dep_doc.kind() == Kind::Ticket => {}
                        Some(_) => {
                            errors.push(format!("{}: dépendance {} n'est pas un ticket", path, dep))
                        }
                        None => errors.push(format!("{}: dépendance absente {}", path, dep)),
                    }
                }
                if ticket.statut == TicketStatus::Fait && ticket.commits.is_empty() {
                    errors.push(format!("{}: ticket fait sans commit", path));
                }
                if ticket.statut == TicketStatus::Fait {
                    let delivered = match by_path.get(&ticket.spec) {
                        Some(spec_doc) => match &spec_doc.meta {
                            Meta::Spec(spec) => spec
                                .releases
                                .iter()
                                .any(|release| release.tickets.contains(&ticket.id)),
                            _ => false,
                        },
                        None => false,
                    };
                    if !delivered && (today - ticket.maj).num_days() > 7 {
                        warnings.push(format!(
                            "{}: ticket fait non livré depuis {} jours",
                            ticket.id,
                            (today - ticket.maj).num_days()
                        ));
                    }
                }
                if ticket.statut == TicketStatus::Doing && (today - ticket.maj).num_days() > 7 {
                    warnings.push(format!(
                        "{}: ticket en cours depuis {} jours",
                        ticket.id,
                        (today - ticket.maj).num_days()
                    ));
                }
            }
        }
    }

    if let Some(cycle) = find_cycle(&docs) {
        errors.push(format!("cycle de dépendances: {}", cycle.join(" -> ")));
    }

    check_domains(repo, &mut errors, &mut warnings)?;

    errors.sort();
    errors.dedup();
    warnings.sort();
    warnings.dedup();
    Ok(Report { errors, warnings })
}

const DOMAIN_SECTIONS: [&str; 4] = [
    "## Contexte et objectif",
    "## Langage ubiquitaire",
    "## Contextes délimités",
    "## Invariants",
];

fn check_domains(repo: &Repo, errors: &mut Vec<String>, warnings: &mut Vec<String>) -> Result<()> {
    for path in repo.domain_files()? {
        let rel_path = path
            .strip_prefix(repo.path())
            .unwrap_or(&path)
            .display()
            .to_string();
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
                warnings.push(format!(
                    "{rel_path}: invariant sans test : {}",
                    text.trim()
                ));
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

fn rel(repo: &Repo, doc: &Document) -> String {
    doc.path
        .strip_prefix(repo.path())
        .unwrap_or(&doc.path)
        .display()
        .to_string()
}

fn find_cycle(docs: &[Document]) -> Option<Vec<String>> {
    let deps: BTreeMap<String, Vec<String>> = docs
        .iter()
        .filter_map(|doc| match &doc.meta {
            Meta::Ticket(ticket) => Some((ticket.id.clone(), ticket.depends.clone())),
            _ => None,
        })
        .collect();
    let mut visiting = BTreeSet::new();
    let mut done = BTreeSet::new();
    for node in deps.keys() {
        if done.contains(node) {
            continue;
        }
        let mut path = Vec::new();
        if let Some(cycle) = visit(node, &deps, &mut visiting, &mut done, &mut path) {
            return Some(cycle);
        }
    }
    None
}

fn visit(
    node: &str,
    deps: &BTreeMap<String, Vec<String>>,
    visiting: &mut BTreeSet<String>,
    done: &mut BTreeSet<String>,
    path: &mut Vec<String>,
) -> Option<Vec<String>> {
    if done.contains(node) {
        return None;
    }
    if !visiting.insert(node.to_string()) {
        let start = path.iter().position(|value| value == node).unwrap_or(0);
        let mut cycle = path[start..].to_vec();
        cycle.push(node.to_string());
        return Some(cycle);
    }
    path.push(node.to_string());
    if let Some(children) = deps.get(node) {
        for child in children {
            if let Some(cycle) = visit(child, deps, visiting, done, path) {
                return Some(cycle);
            }
        }
    }
    path.pop();
    visiting.remove(node);
    done.insert(node.to_string());
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_detection_is_not_fooled_by_a_diamond() {
        let docs = vec![
            ticket("T-1", &["T-2", "T-3"]),
            ticket("T-2", &["T-4"]),
            ticket("T-3", &["T-4"]),
            ticket("T-4", &[]),
        ];
        assert!(find_cycle(&docs).is_none());
    }

    #[test]
    fn cycle_detection_reports_a_loop() {
        let docs = vec![ticket("T-1", &["T-2"]), ticket("T-2", &["T-1"])];
        assert!(find_cycle(&docs).is_some());
    }

    fn ticket(id: &str, depends: &[&str]) -> Document {
        Document {
            meta: Meta::Ticket(crate::model::Ticket {
                id: id.into(),
                titre: id.into(),
                statut: TicketStatus::Todo,
                spec: "specs/x.md".into(),
                ticket_type: crate::model::TicketType::Tache,
                projet: None,
                origine: crate::model::Origin::Session,
                maj: slug::today_from(Some("2026-12-13")),
                depends: depends.iter().map(|d| d.to_string()).collect(),
                commits: Vec::new(),
            }),
            path: std::path::PathBuf::from(format!("tickets/{id}.md")),
        }
    }
}
