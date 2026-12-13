use anyhow::{Result, anyhow, bail};
use serde_yaml::Value;

use crate::commands::{find, preflight, sync_spec_status};
use crate::frontmatter;
use crate::model::{Kind, Meta, SpecStatus, Ticket, TicketStatus, TicketType};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

const SKELETON: &str = "## Contexte\n\n## Critère d'acceptation\n\n## Notes\n";

pub struct TicketArgs {
    pub spec: String,
    pub titre: String,
    pub projet: Option<String>,
    pub depends: Vec<String>,
    pub ticket_type: TicketType,
}

pub fn run(repo: &Repo, args: TicketArgs) -> Result<()> {
    preflight(repo, false, false)?;
    let docs = repo.docs()?;
    let spec_doc = find(&docs, &args.spec).ok_or_else(|| anyhow!("introuvable: {}", args.spec))?;
    let Meta::Spec(spec) = &spec_doc.meta else {
        bail!("{} n'est pas une spec", args.spec);
    };
    if !matches!(
        spec.statut,
        SpecStatus::Validee | SpecStatus::EnCours | SpecStatus::Livree
    ) {
        bail!("validez la spec d'abord (statut: {})", spec.statut.as_str());
    }

    for dep in &args.depends {
        let dep_doc = find(&docs, dep).ok_or_else(|| anyhow!("dépendance inconnue: {dep}"))?;
        if dep_doc.kind() != Kind::Ticket {
            bail!("dépendance {dep} n'est pas un ticket");
        }
    }

    let today = slug::today();
    let id = repo.next_id(Kind::Ticket)?;
    let mut file_slug = slug::slugify(&args.titre);
    if file_slug.is_empty() {
        file_slug = "ticket".to_string();
    }
    let path = repo.unique_doc_path(Kind::Ticket, today, &file_slug);
    let spec_rel = spec_doc
        .path
        .strip_prefix(repo.path())
        .unwrap_or(&spec_doc.path)
        .display()
        .to_string();
    let ticket_rel = path
        .strip_prefix(repo.path())
        .unwrap_or(&path)
        .display()
        .to_string();

    let ticket = Ticket {
        id: id.clone(),
        titre: args.titre.clone(),
        statut: TicketStatus::Todo,
        spec: spec_rel,
        ticket_type: args.ticket_type,
        projet: args.projet,
        origine: spec.origine,
        maj: today,
        depends: args.depends,
        commits: Vec::new(),
    };
    std::fs::write(&path, frontmatter::render(&ticket, SKELETON))?;

    let mut tickets: Vec<Value> = spec
        .tickets
        .iter()
        .map(|value| Value::String(value.clone()))
        .collect();
    tickets.push(Value::String(id.clone()));
    let spec_text = std::fs::read_to_string(&spec_doc.path)?;
    let spec_text = frontmatter::update_field(&spec_text, "tickets", Value::Sequence(tickets))?;
    let spec_text = frontmatter::update_field(&spec_text, "maj", today.to_string().into())?;
    std::fs::write(&spec_doc.path, spec_text)?;
    // Un ticket créé, c'est du travail ouvert : la spec repasse `en-cours`.
    sync_spec_status(repo, &spec_doc.path)?;

    Vcs::commit(repo.path(), &format!("ticket({id}): {}", args.titre))?;
    println!("{id}\t{ticket_rel}");
    Ok(())
}
