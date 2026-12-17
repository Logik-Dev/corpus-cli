use anyhow::{Result, anyhow, bail};

use crate::commands::{find, preflight, relative};
use crate::frontmatter;
use crate::model::{IdeaStatus, Kind, Meta, Spec, SpecStatus};
use crate::repo::Repo;
use crate::slug;
use crate::vcs::Vcs;

const SKELETON: &str = "## Intention\n\n## Objectifs / non-objectifs\n\n## Approches examinées\n\n## Domaine\n\nVocabulaire, frontières et invariants : `projects/<projet>/domains/<app>.md` (créer avec `corpus domain new <app> --projet <projet>` à la validation).\n\n## Design\n\n## Découpage\n";

pub fn run(repo: &Repo, reference: &str, projet: &str) -> Result<()> {
    preflight(repo, false, false)?;
    repo.ensure_project(projet)?;
    let docs = repo.documents()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    let Meta::Idea(idea) = &doc.meta else {
        bail!("{reference} n'est pas une idée");
    };
    if idea.statut != IdeaStatus::Mure {
        bail!(
            "seule une idée mure peut être promue (statut: {})",
            idea.statut.as_str()
        );
    }

    let today = slug::today();
    let id = repo.next_id(Kind::Spec)?;
    // Réutilise le slug de la fiche d'idée (`YYYY-MM-DD-<slug>.md`) pour que
    // l'idée et sa spec portent le même nom.
    let stem = doc
        .path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    let mut file_slug = stem.get(11..).filter(|s| !s.is_empty()).map(str::to_string);
    if file_slug.is_none() {
        let slug = slug::slugify(&idea.titre);
        file_slug = Some(if slug.is_empty() {
            "spec".to_string()
        } else {
            slug
        });
    }
    let file_slug = file_slug.expect("slug non vide");
    let path = repo.unique_spec_path(projet, today, &file_slug);
    let idea_rel = relative(repo, &doc.path);
    let spec_rel = relative(repo, &path);

    let spec = Spec {
        id: id.clone(),
        titre: idea.titre.clone(),
        statut: SpecStatus::Brouillon,
        projet: projet.to_string(),
        idee: idea_rel,
        resume: idea.titre.clone(),
        date: today,
        maj: today,
        origine: idea.origine,
        domaines: Vec::new(),
    };
    std::fs::write(&path, frontmatter::render(&spec, SKELETON))?;

    let idea_text = std::fs::read_to_string(&doc.path)?;
    let idea_text = frontmatter::update_field(&idea_text, "statut", "promue".into())?;
    let idea_text = frontmatter::update_field(&idea_text, "projet", projet.to_string().into())?;
    let idea_text = frontmatter::update_field(&idea_text, "spec", spec_rel.clone().into())?;
    let idea_text = frontmatter::update_field(&idea_text, "maj", today.to_string().into())?;
    std::fs::write(&doc.path, idea_text)?;

    Vcs::commit(repo.path(), &format!("spec({id}): {}", idea.titre))?;
    println!("{id}\t{spec_rel}");
    Ok(())
}
