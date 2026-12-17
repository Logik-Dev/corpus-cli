use anyhow::{Context, Result, bail};
use chrono::NaiveDate;

use crate::commands::preflight;
use crate::frontmatter;
use crate::model::{Idea, IdeaStatus, Kind, Origin};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

pub struct NewArgs {
    pub titre: String,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub projet: Option<String>,
    pub origine: Origin,
    pub allow_dirty: bool,
    pub offline: bool,
    pub suite_de: Option<String>,
}

pub fn run(repo: &Repo, args: NewArgs) -> Result<()> {
    preflight(repo, args.allow_dirty, args.offline)?;
    if let Some(target) = &args.suite_de {
        let docs = repo.documents()?;
        match docs.iter().find(|doc| doc.id() == target) {
            Some(doc) if doc.kind() == Kind::Idea => {}
            Some(_) => bail!("suite_de {target} n'est pas une idée"),
            None => bail!("suite_de absente: {target}"),
        }
    }
    if let Some(projet) = &args.projet {
        repo.ensure_project(projet)?;
    }

    let today = slug::today();
    let id = repo.next_id(Kind::Idea)?;
    let mut slug = slug::slugify(&args.titre);
    if slug.is_empty() {
        slug = "idee".to_string();
    }
    let path = repo.unique_idea_path(today, &slug);

    let idea = Idea {
        id: id.clone(),
        titre: args.titre.clone(),
        statut: IdeaStatus::Graine,
        cree: today,
        maj: today,
        origine: args.origine,
        tags: args.tags,
        projet: args.projet,
        spec: None,
        suite_de: args.suite_de,
    };
    let body = capture_body(today, args.note.as_deref());
    let text = frontmatter::render(&idea, &body);
    std::fs::write(&path, text).with_context(|| format!("écriture de {}", path.display()))?;
    Vcs::commit(repo.path(), &format!("idea({id}): {}", args.titre))?;

    let relative = path.strip_prefix(repo.path()).unwrap_or(&path);
    println!("{id}\t{}", relative.display());
    Ok(())
}

fn capture_body(today: NaiveDate, note: Option<&str>) -> String {
    match note {
        Some(note) => format!("## {today} — capture\n\n{note}\n"),
        None => format!("## {today} — capture\n"),
    }
}
