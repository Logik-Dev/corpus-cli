use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;

use crate::commands::preflight;
use crate::frontmatter;
use crate::model::Domain;
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

/// Squelette d'une fiche de domaine : les quatre sections sont l'invariant
/// vérifié par `semis check`.
pub const TEMPLATE: &str = "## Contexte et objectif\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n\n## Contextes délimités\n\n## Invariants\n";

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Crée `domains/<app>.md` depuis le squelette standard.
    New {
        /// Nom de l'application (réduit en slug pour le nom de fichier).
        app: String,
        /// Autorise une working copy sale (commit de tout le changement).
        #[arg(long)]
        allow_dirty: bool,
        /// Ne pas fetcher avant la création (travail hors ligne).
        #[arg(long)]
        offline: bool,
    },

    /// Liste les fiches de domaine (app, date de mise à jour).
    List,

    /// Affiche une fiche de domaine.
    Show {
        /// Slug de l'application (`domains/<app>.md`).
        app: String,
    },
}

pub fn run(repo: &Repo, cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::New {
            app,
            allow_dirty,
            offline,
        } => new(repo, &app, allow_dirty, offline),
        Cmd::List => list(repo),
        Cmd::Show { app } => show(repo, &app),
    }
}

fn new(repo: &Repo, app: &str, allow_dirty: bool, offline: bool) -> Result<()> {
    preflight(repo, allow_dirty, offline)?;

    let app_slug = slug::slugify(app);
    if app_slug.is_empty() {
        bail!("nom d'application vide après réduction en slug: {app:?}");
    }
    let path = repo.domain_path(&app_slug);
    if path.exists() {
        bail!(
            "la fiche {} existe déjà",
            path.strip_prefix(repo.path()).unwrap_or(&path).display()
        );
    }

    let domain = Domain {
        app: app_slug.clone(),
        maj: slug::today(),
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("création de {}", parent.display()))?;
    }
    std::fs::write(&path, frontmatter::render(&domain, TEMPLATE))
        .with_context(|| format!("écriture de {}", path.display()))?;
    Vcs::commit(repo.path(), &format!("domain({app_slug}): init"))?;

    let relative = path.strip_prefix(repo.path()).unwrap_or(&path);
    println!("{app_slug}\t{}", relative.display());
    Ok(())
}

fn list(repo: &Repo) -> Result<()> {
    let mut domains = repo.domains()?;
    domains.sort_by(|a, b| a.meta.app.cmp(&b.meta.app));
    for doc in domains {
        println!("{}\t{}", doc.meta.app, doc.meta.maj);
    }
    Ok(())
}

fn show(repo: &Repo, app: &str) -> Result<()> {
    let domains = repo.domains()?;
    let doc = domains
        .iter()
        .find(|doc| doc.meta.app == app)
        .ok_or_else(|| anyhow!("introuvable: {app}"))?;
    println!("{}", doc.path.display());
    println!();
    print!("{}", std::fs::read_to_string(&doc.path)?);
    Ok(())
}
