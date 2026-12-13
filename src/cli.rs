use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::commands::domain;
use crate::model::Origin;

/// Hub d'idées, specs et tickets pour le workflow agentique.
#[derive(Debug, Parser)]
#[command(name = "semis", version, about)]
pub struct Cli {
    /// Racine du hub (défaut : SEMIS_HOME, puis remontée depuis le dossier courant).
    #[arg(long, global = true, env = "SEMIS_HOME")]
    pub root: Option<PathBuf>,

    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Affiche la version.
    Version,

    /// Liste les documents (idée, spec, ticket).
    List {
        /// Filtre par statut.
        #[arg(long)]
        statut: Option<String>,
        /// Filtre les idées par tag.
        #[arg(long)]
        tag: Option<String>,
        /// Filtre les tickets par projet.
        #[arg(long)]
        projet: Option<String>,
    },

    /// Affiche un document par id ou nom de fichier.
    Show {
        /// `I-0001`, `S-0001`, `T-0001` ou le stem du fichier.
        reference: String,
    },

    /// Gère les fiches de vocabulaire de domaine (`domains/`).
    Domain {
        #[command(subcommand)]
        cmd: domain::Cmd,
    },

    /// Promeut une idée mure en spec (crée `S-nnnn` et lie l'idée).
    Promote {
        /// Idée à promouvoir (`I-0001` ou stem).
        idea: String,
    },

    /// Crée un ticket et le lie dans les deux sens à sa spec.
    Ticket {
        /// Spec validée (`S-0001` ou stem).
        #[arg(long)]
        spec: String,
        /// Titre du ticket.
        #[arg(long)]
        titre: String,
        /// Slug de projet cible.
        #[arg(long)]
        projet: Option<String>,
        /// Ticket dont dépend celui-ci (répétable).
        #[arg(long = "depends")]
        depends: Vec<String>,
        /// Espèce du ticket.
        #[arg(long = "type", value_enum, default_value = "tache")]
        ticket_type: crate::model::TicketType,
    },

    /// Enregistre une livraison des tickets faits de la spec.
    Release {
        /// Spec livrée (`S-0001` ou stem).
        spec: String,
    },

    /// Ajoute un commit à un ticket.
    Link {
        /// Ticket ciblé (`T-0001` ou stem).
        ticket: String,
        /// SHA du commit.
        #[arg(long)]
        commit: String,
    },

    /// Change le statut d'un document (transitions validées).
    Status {
        /// Document ciblé (`I-0001`, `S-0001`, `T-0001` ou stem).
        reference: String,
        /// Nouveau statut.
        statut: String,
        /// Autorise les réouvertures (`fait` → `todo`).
        #[arg(long)]
        force: bool,
    },

    /// Vérifie les invariants du hub (liens, IDs, transitions).
    Check,

    /// Répare les IDs dupliqués et leurs références.
    Renumber,

    /// Revue des idées, specs et tickets qui dorment (aucune mutation).
    Digest {
        /// Sortie JSON.
        #[arg(long)]
        json: bool,
    },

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
