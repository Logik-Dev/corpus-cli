use std::path::PathBuf;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Idea,
    Spec,
    Ticket,
}

impl Kind {
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Idea => "I",
            Kind::Spec => "S",
            Kind::Ticket => "T",
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Kind::Idea => "ideas",
            Kind::Spec => "specs",
            Kind::Ticket => "tickets",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdeaStatus {
    Graine,
    Mure,
    Promue,
    Abandonnee,
}

impl IdeaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            IdeaStatus::Graine => "graine",
            IdeaStatus::Mure => "mure",
            IdeaStatus::Promue => "promue",
            IdeaStatus::Abandonnee => "abandonnee",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpecStatus {
    Brouillon,
    Validee,
    EnCours,
    Livree,
    Abandonnee,
}

impl SpecStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            SpecStatus::Brouillon => "brouillon",
            SpecStatus::Validee => "validee",
            SpecStatus::EnCours => "en-cours",
            SpecStatus::Livree => "livree",
            SpecStatus::Abandonnee => "abandonnee",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TicketStatus {
    Todo,
    Doing,
    Bloque,
    Fait,
    Abandonne,
}

/// Espèce d'un ticket. `tache` est le défaut et n'est pas écrit dans la fiche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum TicketType {
    Bug,
    Evolution,
    #[default]
    Tache,
}

impl TicketType {
    pub fn is_tache(&self) -> bool {
        matches!(self, TicketType::Tache)
    }
}

/// Cycle clos d'un lot de tickets `fait`, inscrit par `semis release`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub date: NaiveDate,
    #[serde(default)]
    pub tickets: Vec<String>,
}

impl TicketStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TicketStatus::Todo => "todo",
            TicketStatus::Doing => "doing",
            TicketStatus::Bloque => "bloque",
            TicketStatus::Fait => "fait",
            TicketStatus::Abandonne => "abandonne",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Session,
    Iphone,
    Import,
}

/// Fiche vivante du vocabulaire d'une application (`domains/<app>.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Domain {
    pub app: String,
    pub maj: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Idea {
    pub id: String,
    pub titre: String,
    pub statut: IdeaStatus,
    pub cree: NaiveDate,
    pub maj: NaiveDate,
    pub origine: Origin,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<String>,
    /// Idée dont le besoin a changé (`I-nnnn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suite_de: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    pub titre: String,
    pub statut: SpecStatus,
    pub idee: String,
    pub date: NaiveDate,
    pub maj: NaiveDate,
    pub origine: Origin,
    #[serde(default)]
    pub tickets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<Release>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub id: String,
    pub titre: String,
    pub statut: TicketStatus,
    pub spec: String,
    #[serde(
        rename = "type",
        default,
        skip_serializing_if = "TicketType::is_tache"
    )]
    pub ticket_type: TicketType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projet: Option<String>,
    pub origine: Origin,
    pub maj: NaiveDate,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub commits: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Meta {
    Idea(Idea),
    Spec(Spec),
    Ticket(Ticket),
}

impl Meta {
    pub fn kind(&self) -> Kind {
        match self {
            Meta::Idea(_) => Kind::Idea,
            Meta::Spec(_) => Kind::Spec,
            Meta::Ticket(_) => Kind::Ticket,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Meta::Idea(d) => &d.id,
            Meta::Spec(d) => &d.id,
            Meta::Ticket(d) => &d.id,
        }
    }

    pub fn titre(&self) -> &str {
        match self {
            Meta::Idea(d) => &d.titre,
            Meta::Spec(d) => &d.titre,
            Meta::Ticket(d) => &d.titre,
        }
    }

    pub fn statut(&self) -> &'static str {
        match self {
            Meta::Idea(d) => d.statut.as_str(),
            Meta::Spec(d) => d.statut.as_str(),
            Meta::Ticket(d) => d.statut.as_str(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Document {
    pub meta: Meta,
    pub path: PathBuf,
}

impl Document {
    pub fn id(&self) -> &str {
        self.meta.id()
    }

    pub fn kind(&self) -> Kind {
        self.meta.kind()
    }

    pub fn titre(&self) -> &str {
        self.meta.titre()
    }

    pub fn statut(&self) -> &'static str {
        self.meta.statut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_status_serializes_kebab_case() {
        let raw = serde_yaml::to_string(&SpecStatus::EnCours).unwrap();
        assert_eq!(raw.trim(), "en-cours");
    }

    #[test]
    fn idea_status_rejects_unknown() {
        assert!(serde_yaml::from_str::<IdeaStatus>("inconnu").is_err());
    }

    #[test]
    fn kind_prefixes_and_dirs() {
        assert_eq!(Kind::Idea.prefix(), "I");
        assert_eq!(Kind::Spec.dir(), "specs");
        assert_eq!(Kind::Ticket.prefix(), "T");
    }

    #[test]
    fn domain_round_trips() {
        let domain = Domain {
            app: "semis".into(),
            maj: chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
        };
        let yaml = serde_yaml::to_string(&domain).unwrap();
        let back: Domain = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(back.app, "semis");
        assert_eq!(back.maj, domain.maj);
    }

    fn ticket_yaml(extra: &str) -> String {
        format!(
            "id: T-0001\ntitre: Test\nstatut: todo\nspec: specs/x.md\norigine: session\nmaj: 2026-12-13\n{extra}"
        )
    }

    fn spec_yaml(extra: &str) -> String {
        format!(
            "id: S-0001\ntitre: Test\nstatut: livree\nidee: ideas/x.md\ndate: 2026-12-13\nmaj: 2026-12-19\norigine: session\ntickets: [T-0001]\n{extra}"
        )
    }

    fn idea_yaml(extra: &str) -> String {
        format!(
            "id: I-0001\ntitre: Test\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\n{extra}"
        )
    }

    #[test]
    fn ticket_type_defaults_to_tache_and_is_omitted() {
        let ticket: Ticket = serde_yaml::from_str(&ticket_yaml("")).unwrap();
        assert_eq!(ticket.ticket_type, TicketType::Tache);
        let yaml = serde_yaml::to_string(&ticket).unwrap();
        assert!(!yaml.contains("type:"));
    }

    #[test]
    fn ticket_type_serializes_bug() {
        let ticket: Ticket = serde_yaml::from_str(&ticket_yaml("type: bug\n")).unwrap();
        assert_eq!(ticket.ticket_type, TicketType::Bug);
        let yaml = serde_yaml::to_string(&ticket).unwrap();
        assert!(yaml.contains("type: bug"));
    }

    #[test]
    fn ticket_type_rejects_unknown() {
        assert!(serde_yaml::from_str::<Ticket>(&ticket_yaml("type: regression\n")).is_err());
    }

    #[test]
    fn spec_releases_round_trip() {
        let yaml = spec_yaml(
            "releases:\n- date: 2026-12-14\n  tickets: [T-0001, T-0002]\n- date: 2026-12-19\n  tickets: [T-0007]\n",
        );
        let spec: Spec = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(spec.releases.len(), 2);
        assert_eq!(spec.releases[0].tickets, vec!["T-0001", "T-0002"]);
        assert_eq!(
            spec.releases[1].date,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()
        );
        let back: Spec =
            serde_yaml::from_str(&serde_yaml::to_string(&spec).unwrap()).unwrap();
        assert_eq!(back.releases, spec.releases);
    }

    #[test]
    fn spec_without_releases_omits_the_field() {
        let spec: Spec = serde_yaml::from_str(&spec_yaml("")).unwrap();
        assert!(spec.releases.is_empty());
        let yaml = serde_yaml::to_string(&spec).unwrap();
        assert!(!yaml.contains("releases"));
    }

    #[test]
    fn idea_suite_de_round_trips_and_is_omitted_when_absent() {
        let idea: Idea = serde_yaml::from_str(&idea_yaml("suite_de: I-0011\n")).unwrap();
        assert_eq!(idea.suite_de.as_deref(), Some("I-0011"));
        let yaml = serde_yaml::to_string(&idea).unwrap();
        assert!(yaml.contains("suite_de: I-0011"));

        let plain: Idea = serde_yaml::from_str(&idea_yaml("")).unwrap();
        assert_eq!(plain.suite_de, None);
        let yaml = serde_yaml::to_string(&plain).unwrap();
        assert!(!yaml.contains("suite_de"));
    }
}
