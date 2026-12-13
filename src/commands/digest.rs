use anyhow::Result;
use serde::Serialize;

use crate::model::{IdeaStatus, Meta, SpecStatus, TicketStatus};
use crate::repo::Repo;
use crate::slug;

pub const STALE_IDEA_DAYS: i64 = 14;
pub const STALE_TICKET_DAYS: i64 = 7;

#[derive(Debug, Serialize)]
pub struct Item {
    pub id: String,
    pub titre: String,
    pub days: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct DigestReport {
    pub stale_ideas: Vec<Item>,
    pub uncovered_specs: Vec<Item>,
    pub stale_tickets: Vec<Item>,
}

impl DigestReport {
    pub fn is_empty(&self) -> bool {
        self.stale_ideas.is_empty()
            && self.uncovered_specs.is_empty()
            && self.stale_tickets.is_empty()
    }
}

pub fn run(repo: &Repo, json: bool) -> Result<()> {
    let report = digest(repo)?;
    if json {
        println!("{}", serde_json::to_string(&report)?);
        return Ok(());
    }
    if report.is_empty() {
        println!("Rien à signaler.");
        return Ok(());
    }
    println!("Semis — {}", slug::today());
    print_section(
        &report.stale_ideas,
        "graine sans nouvelles depuis 14 j",
        "graines sans nouvelles depuis 14 j",
    );
    print_section(
        &report.uncovered_specs,
        "spec validée sans ticket",
        "specs validées sans ticket",
    );
    print_section(
        &report.stale_tickets,
        "ticket en cours depuis 7 j",
        "tickets en cours depuis 7 j",
    );
    Ok(())
}

pub fn digest(repo: &Repo) -> Result<DigestReport> {
    let docs = repo.docs()?;
    let today = slug::today();
    let mut report = DigestReport::default();
    for doc in &docs {
        match &doc.meta {
            Meta::Idea(idea) if idea.statut == IdeaStatus::Graine => {
                let days = (today - idea.maj).num_days();
                if days > STALE_IDEA_DAYS {
                    report.stale_ideas.push(item(&idea.id, &idea.titre, days));
                }
            }
            Meta::Spec(spec) if spec.statut == SpecStatus::Validee && spec.tickets.is_empty() => {
                let days = (today - spec.maj).num_days();
                report
                    .uncovered_specs
                    .push(item(&spec.id, &spec.titre, days));
            }
            Meta::Ticket(ticket) if ticket.statut == TicketStatus::Doing => {
                let days = (today - ticket.maj).num_days();
                if days > STALE_TICKET_DAYS {
                    report
                        .stale_tickets
                        .push(item(&ticket.id, &ticket.titre, days));
                }
            }
            _ => {}
        }
    }
    report.stale_ideas.sort_by(|a, b| a.id.cmp(&b.id));
    report.uncovered_specs.sort_by(|a, b| a.id.cmp(&b.id));
    report.stale_tickets.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(report)
}

fn item(id: &str, titre: &str, days: i64) -> Item {
    Item {
        id: id.to_string(),
        titre: titre.to_string(),
        days,
    }
}

fn print_section(items: &[Item], singular: &str, plural: &str) {
    if items.is_empty() {
        return;
    }
    let label = if items.len() == 1 { singular } else { plural };
    println!("{} {} :", items.len(), label);
    for item in items {
        println!("  {}  {}  ({} j)", item.id, item.titre, item.days);
    }
}
