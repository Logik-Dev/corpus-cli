use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::commands::domain;
use crate::model::Origin;

/// Corpus centralisé : idées, specs, domaines et documentation.
#[derive(Debug, Parser)]
#[command(name = "corpus", version, about)]
pub struct Cli {
    /// Racine du corpus (défaut : CORPUS_HOME, puis remontée depuis le dossier courant).
    #[arg(long, global = true, env = "CORPUS_HOME")]
    pub root: Option<PathBuf>,

    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Affiche la version.
    Version,

    /// Liste les documents (idée, spec).
    List {
        /// Filtre par statut.
        #[arg(long)]
        statut: Option<String>,
        /// Filtre les idées par tag.
        #[arg(long)]
        tag: Option<String>,
        /// Filtre par projet.
        #[arg(long)]
        projet: Option<String>,
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },

    /// Affiche un document par id ou nom de fichier.
    Show {
        /// `I-0001`, `S-0001` ou le stem du fichier.
        reference: String,
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },

    /// Gère les fiches de vocabulaire de domaine (`projects/<projet>/domains/`).
    Domain {
        #[command(subcommand)]
        cmd: domain::Cmd,
    },

    /// Promeut une idée mure en spec (crée `S-nnnn` et lie l'idée).
    Promote {
        /// Idée à promouvoir (`I-nnnn` ou stem).
        idea: String,
        /// Projet cible de la spec.
        #[arg(long)]
        projet: String,
    },

    /// Change le statut d'un document (transitions validées).
    Status {
        /// Document ciblé (`I-0001`, `S-0001` ou stem).
        reference: String,
        /// Nouveau statut.
        statut: String,
        /// Autorise les transitions hors cycle normal.
        #[arg(long)]
        force: bool,
    },

    /// Vérifie les invariants du corpus (frontmatter, liens, structure).
    Check {
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },

    /// Paquet de contexte d'un projet ou d'une spec (lecture seule).
    Context {
        /// Cible : `S-nnnn`, `I-nnnn` ou slug de projet.
        target: Option<String>,
        /// Déduit le projet du dépôt git courant.
        #[arg(long)]
        here: bool,
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },

    /// Recherche insensible à la casse dans le corpus (lecture seule).
    Search {
        /// Termes recherchés.
        termes: Vec<String>,
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },

    /// Serveur MCP stdio en lecture seule.
    Mcp,

    /// Capture une idée (une phrase, aucun tri).
    New {
        /// Titre de l'idée.
        titre: String,
        /// Phrase verbatim à recopier dans le journal.
        #[arg(long)]
        note: Option<String>,
        /// Tag libre (répétable).
        #[arg(long = "tag")]
        tag: Vec<String>,
        /// Projet associé à l'idée.
        #[arg(long)]
        projet: Option<String>,
        /// Origine de la capture.
        #[arg(long, value_enum, default_value = "session")]
        origine: Origin,
        /// Autorise une working copy sale (commit de tout le changement).
        #[arg(long)]
        allow_dirty: bool,
        /// Ne pas fetcher avant la capture (travail hors ligne).
        #[arg(long)]
        offline: bool,
        /// Idée dont le besoin a changé (`I-nnnn`).
        #[arg(long = "suite-de")]
        suite_de: Option<String>,
    },
}
