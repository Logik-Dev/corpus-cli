use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use anyhow::{Result, bail};
use chrono::NaiveDate;
use serde_yaml::Value;

use crate::commands::{check, preflight};
use crate::frontmatter;
use crate::model::{Document, Kind, Meta};
use crate::repo::Repo;
use crate::vcs::Vcs;

struct Renamed {
    path: String,
    new_id: String,
    spec: Option<String>,
}

pub fn run(repo: &Repo) -> Result<()> {
    preflight(repo, false, false)?;
    let docs = repo.docs()?;

    let mut groups: BTreeMap<String, Vec<&Document>> = BTreeMap::new();
    for doc in &docs {
        groups.entry(doc.id().to_string()).or_default().push(doc);
    }

    let mut max_by_kind: BTreeMap<Kind, u32> = BTreeMap::new();
    for doc in &docs {
        let prefix = format!("{}-", doc.kind().prefix());
        if let Some(rest) = doc.id().strip_prefix(&prefix) {
            if let Ok(number) = rest.parse::<u32>() {
                max_by_kind
                    .entry(doc.kind())
                    .and_modify(|max| *max = (*max).max(number))
                    .or_insert(number);
            }
        }
    }

    let mut renames: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut renamed_by_old: BTreeMap<String, Vec<Renamed>> = BTreeMap::new();
    for (old, mut group) in groups {
        if group.len() < 2 {
            continue;
        }
        group.sort_by(|a, b| {
            maj(a)
                .cmp(&maj(b))
                .then_with(|| rel(repo, a).cmp(&rel(repo, b)))
        });
        group.remove(0);
        for doc in group {
            let kind = doc.kind();
            let next = max_by_kind
                .entry(kind)
                .and_modify(|max| *max += 1)
                .or_insert(1);
            let new = format!("{}-{:04}", kind.prefix(), *next);
            let path = rel(repo, doc);
            renames.insert(path.clone(), (old.clone(), new.clone()));
            let spec = match &doc.meta {
                Meta::Ticket(ticket) => Some(ticket.spec.clone()),
                _ => None,
            };
            renamed_by_old
                .entry(old.clone())
                .or_default()
                .push(Renamed {
                    path,
                    new_id: new,
                    spec,
                });
        }
    }
    for list in renamed_by_old.values_mut() {
        list.sort_by(|a, b| a.path.cmp(&b.path));
    }

    if renames.is_empty() {
        println!("aucun ID dupliqué");
        return Ok(());
    }

    // ID courant de chaque ticket (renommé ou non) et spec qu'il déclare.
    let ticket_current: Vec<(String, String, String)> = docs
        .iter()
        .filter_map(|doc| match &doc.meta {
            Meta::Ticket(ticket) => {
                let path = rel(repo, doc);
                let current = renames
                    .get(&path)
                    .map(|(_old, new)| new.clone())
                    .unwrap_or_else(|| ticket.id.clone());
                Some((path, ticket.spec.clone(), current))
            }
            _ => None,
        })
        .collect();

    let mut originals: Vec<(PathBuf, String)> = Vec::new();
    let mut assigned: BTreeSet<String> = BTreeSet::new();

    for doc in &docs {
        let path = rel(repo, doc);
        let mut text = std::fs::read_to_string(&doc.path)?;
        let original = text.clone();
        let mut changed = false;
        if let Some((_old, new)) = renames.get(&path) {
            text = frontmatter::update_field(&text, "id", new.clone().into())?;
            changed = true;
        }
        if let Meta::Spec(spec) = &doc.meta {
            let mut entries: Vec<String> = Vec::new();
            for entry in &spec.tickets {
                let mut mapped = entry.clone();
                if let Some(list) = renamed_by_old.get(entry) {
                    if let Some(renamed) = list.iter().find(|renamed| {
                        !assigned.contains(&renamed.path)
                            && renamed.spec.as_deref() == Some(path.as_str())
                    }) {
                        assigned.insert(renamed.path.clone());
                        mapped = renamed.new_id.clone();
                    }
                }
                entries.push(mapped);
            }
            // Tout ticket qui déclare cette spec doit y figurer, y compris le
            // ticket conservé quand la liste ne portait qu'une occurrence.
            for (_ticket_path, ticket_spec, current_id) in &ticket_current {
                if ticket_spec == &path && !entries.iter().any(|entry| entry == current_id) {
                    entries.push(current_id.clone());
                }
            }
            let mut seen = BTreeSet::new();
            entries.retain(|entry| seen.insert(entry.clone()));
            if entries != spec.tickets {
                text = frontmatter::update_field(
                    &text,
                    "tickets",
                    Value::Sequence(entries.into_iter().map(Value::String).collect()),
                )?;
                changed = true;
            }
        }
        if changed {
            originals.push((doc.path.clone(), original));
            std::fs::write(&doc.path, text)?;
        }
    }

    // Ne jamais committer un hub que `check` refuse : on restaure et on sort.
    let report = check::check(repo)?;
    if !report.errors.is_empty() {
        for (path, text) in originals {
            std::fs::write(path, text)?;
        }
        for error in &report.errors {
            eprintln!("E: {error}");
        }
        bail!(
            "renumber: le hub resterait incohérent ({} erreur(s)); fichiers restaurés",
            report.errors.len()
        );
    }

    Vcs::commit(repo.path(), "renumber: IDs dupliqués")?;
    for (path, (old, new)) in &renames {
        println!("{old} -> {new}\t{path}");
    }
    Ok(())
}

fn rel(repo: &Repo, doc: &Document) -> String {
    doc.path
        .strip_prefix(repo.path())
        .unwrap_or(&doc.path)
        .display()
        .to_string()
}

fn maj(doc: &Document) -> NaiveDate {
    match &doc.meta {
        Meta::Idea(idea) => idea.maj,
        Meta::Spec(spec) => spec.maj,
        Meta::Ticket(ticket) => ticket.maj,
    }
}
