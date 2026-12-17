use std::path::PathBuf;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Idea,
    Spec,
}

impl Kind {
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Idea => "I",
            Kind::Spec => "S",
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Kind::Idea => "ideas",
            Kind::Spec => "specs",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Idea => "idea",
            Kind::Spec => "spec",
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Session,
    Iphone,
    Import,
}

/// Fiche vivante du vocabulaire d'une application (`projects/<projet>/domains/<app>.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Domain {
    pub app: String,
    pub projet: String,
    pub maj: NaiveDate,
}

/// Métadonnées d'un projet (`projects/<projet>/project.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub projet: String,
    pub repos: Vec<String>,
    pub resume: String,
}

/// Métadonnées d'une page de documentation (`docs/**/*.md`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocMeta {
    pub projet: String,
    pub resume: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titre: Option<String>,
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
    pub projet: Option<String>,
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
    pub projet: String,
    pub idee: String,
    pub resume: String,
    pub date: NaiveDate,
    pub maj: NaiveDate,
    pub origine: Origin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub domaines: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Meta {
    Idea(Idea),
    Spec(Spec),
}

impl Meta {
    pub fn kind(&self) -> Kind {
        match self {
            Meta::Idea(_) => Kind::Idea,
            Meta::Spec(_) => Kind::Spec,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Meta::Idea(d) => &d.id,
            Meta::Spec(d) => &d.id,
        }
    }

    pub fn titre(&self) -> &str {
        match self {
            Meta::Idea(d) => &d.titre,
            Meta::Spec(d) => &d.titre,
        }
    }

    pub fn statut(&self) -> &'static str {
        match self {
            Meta::Idea(d) => d.statut.as_str(),
            Meta::Spec(d) => d.statut.as_str(),
        }
    }

    pub fn projet(&self) -> Option<&str> {
        match self {
            Meta::Idea(d) => d.projet.as_deref(),
            Meta::Spec(d) => Some(d.projet.as_str()),
        }
    }

    pub fn resume(&self) -> Option<&str> {
        match self {
            Meta::Idea(_) => None,
            Meta::Spec(d) => Some(d.resume.as_str()),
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

    pub fn projet(&self) -> Option<&str> {
        self.meta.projet()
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
    }

    #[test]
    fn domain_round_trips() {
        let domain = Domain {
            app: "corpus".into(),
            projet: "nixos-config".into(),
            maj: chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
        };
        let yaml = serde_yaml::to_string(&domain).unwrap();
        let back: Domain = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(back.app, "corpus");
        assert_eq!(back.projet, "nixos-config");
        assert_eq!(back.maj, domain.maj);
    }

    fn spec_yaml(extra: &str) -> String {
        format!(
            "id: S-0001\ntitre: Test\nstatut: validee\nprojet: nixos-config\nidee: ideas/x.md\nresume: Une spec\ndate: 2026-12-13\nmaj: 2026-12-19\norigine: session\n{extra}"
        )
    }

    fn idea_yaml(extra: &str) -> String {
        format!(
            "id: I-0001\ntitre: Test\nstatut: graine\ncree: 2026-12-13\nmaj: 2026-12-13\norigine: session\n{extra}"
        )
    }

    #[test]
    fn spec_requires_resume_in_frontmatter() {
        let yaml = spec_yaml("").replace("resume: Une spec\n", "");
        let err = serde_yaml::from_str::<Spec>(&yaml).unwrap_err();
        assert!(err.to_string().contains("resume"), "err: {err}");
    }

    #[test]
    fn spec_domaines_round_trip_and_are_omitted_when_empty() {
        let spec: Spec = serde_yaml::from_str(&spec_yaml("domaines: [hub]\n")).unwrap();
        assert_eq!(spec.domaines, vec!["hub"]);
        let back: Spec = serde_yaml::from_str(&serde_yaml::to_string(&spec).unwrap()).unwrap();
        assert_eq!(back.domaines, spec.domaines);

        let plain: Spec = serde_yaml::from_str(&spec_yaml("")).unwrap();
        assert!(plain.domaines.is_empty());
        assert!(!serde_yaml::to_string(&plain).unwrap().contains("domaines"));
    }

    #[test]
    fn idea_suite_de_and_projet_round_trip() {
        let idea: Idea =
            serde_yaml::from_str(&idea_yaml("suite_de: I-0011\nprojet: nixos-config\n")).unwrap();
        assert_eq!(idea.suite_de.as_deref(), Some("I-0011"));
        assert_eq!(idea.projet.as_deref(), Some("nixos-config"));
        let yaml = serde_yaml::to_string(&idea).unwrap();
        assert!(yaml.contains("suite_de: I-0011"));
        assert!(yaml.contains("projet: nixos-config"));

        let plain: Idea = serde_yaml::from_str(&idea_yaml("")).unwrap();
        assert_eq!(plain.suite_de, None);
        assert_eq!(plain.projet, None);
        let yaml = serde_yaml::to_string(&plain).unwrap();
        assert!(!yaml.contains("suite_de"));
        assert!(!yaml.contains("projet"));
    }
}
