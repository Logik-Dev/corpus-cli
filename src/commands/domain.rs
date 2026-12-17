use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;

use crate::commands::{preflight, relative};
use crate::frontmatter;
use crate::model::Domain;
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

/// Squelette d'une fiche de domaine : les quatre sections sont l'invariant
/// vérifié par `corpus check`.
pub const TEMPLATE: &str = "## Contexte et objectif\n\n## Langage ubiquitaire\n\n| Terme | Définition | Ce que ce n'est pas |\n|---|---|---|\n\n## Contextes délimités\n\n## Invariants\n";

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Crée `projects/<projet>/domains/<app>.md` depuis le squelette standard.
    New {
        /// Nom de l'application (réduit en slug pour le nom de fichier).
        app: String,
        /// Projet propriétaire de la fiche.
        #[arg(long)]
        projet: String,
        /// Autorise une working copy sale (commit de tout le changement).
        #[arg(long)]
        allow_dirty: bool,
        /// Ne pas fetcher avant la création (travail hors ligne).
        #[arg(long)]
        offline: bool,
    },

    /// Liste les fiches de domaine (app, projet, date de mise à jour).
    List,

    /// Affiche une fiche de domaine.
    Show {
        /// Slug de l'application (`projects/<projet>/domains/<app>.md`).
        app: String,
    },
}

pub fn run(repo: &Repo, cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::New {
            app,
            projet,
            allow_dirty,
            offline,
        } => new(repo, &app, &projet, allow_dirty, offline),
        Cmd::List => list(repo),
        Cmd::Show { app } => show(repo, &app),
    }
}

fn new(repo: &Repo, app: &str, projet: &str, allow_dirty: bool, offline: bool) -> Result<()> {
    preflight(repo, allow_dirty, offline)?;
    repo.ensure_project(projet)?;

    let app_slug = slug::slugify(app);
    if app_slug.is_empty() {
        bail!("nom d'application vide après réduction en slug: {app:?}");
    }
    let path = repo.domain_path(projet, &app_slug);
    if path.exists() {
        bail!("la fiche {} existe déjà", relative(repo, &path));
    }

    let domain = Domain {
        app: app_slug.clone(),
        projet: projet.to_string(),
        maj: slug::today(),
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("création de {}", parent.display()))?;
    }
    std::fs::write(&path, frontmatter::render(&domain, TEMPLATE))
        .with_context(|| format!("écriture de {}", path.display()))?;
    Vcs::commit(repo.path(), &format!("domain({app_slug}): init"))?;

    let relative = relative(repo, &path);
    println!("{app_slug}\t{relative}");
    Ok(())
}

fn list(repo: &Repo) -> Result<()> {
    let mut domains = repo.domains()?;
    domains.sort_by(|a, b| {
        a.meta
            .app
            .cmp(&b.meta.app)
            .then_with(|| a.meta.projet.cmp(&b.meta.projet))
    });
    for doc in domains {
        println!("{}\t{}\t{}", doc.meta.app, doc.meta.projet, doc.meta.maj);
    }
    Ok(())
}

fn show(repo: &Repo, app: &str) -> Result<()> {
    let domains = repo.domains()?;
    let mut matches: Vec<_> = domains.iter().filter(|doc| doc.meta.app == app).collect();
    if matches.is_empty() {
        return Err(anyhow!("introuvable: {app}"));
    }
    if matches.len() > 1 {
        matches.sort_by(|a, b| a.meta.projet.cmp(&b.meta.projet));
        let projets: Vec<&str> = matches.iter().map(|doc| doc.meta.projet.as_str()).collect();
        bail!(
            "plusieurs fiches pour {app} (projets : {})",
            projets.join(", ")
        );
    }
    let doc = matches[0];
    println!("{}", doc.path.display());
    println!();
    print!("{}", std::fs::read_to_string(&doc.path)?);
    Ok(())
}
