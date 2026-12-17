use anyhow::{Result, anyhow};
use serde::{Serialize, de::DeserializeOwned};

/// Découpe un document en (yaml, corps).
pub fn split(text: &str) -> Result<(&str, &str)> {
    let rest = text
        .strip_prefix("---\n")
        .ok_or_else(|| anyhow!("frontmatter: ouverture `---` absente"))?;
    let end = rest
        .find("\n---\n")
        .ok_or_else(|| anyhow!("frontmatter: fermeture `---` absente"))?;
    let yaml = &rest[..end];
    let after = &rest[end + 5..];
    let body = after.strip_prefix('\n').unwrap_or(after);
    Ok((yaml, body))
}

pub fn parse<T: DeserializeOwned>(yaml: &str) -> Result<T> {
    serde_yaml::from_str(yaml).map_err(|err| anyhow!("frontmatter invalide: {err}"))
}

pub fn render<T: Serialize>(meta: &T, body: &str) -> String {
    let yaml = serde_yaml::to_string(meta).expect("frontmatter serialisable");
    format!("---\n{yaml}---\n\n{body}")
}

/// Remplace une clé du frontmatter sans perdre les clés inconnues ni le corps.
pub fn update_field(text: &str, key: &str, value: serde_yaml::Value) -> Result<String> {
    let (yaml, body) = split(text)?;
    let mut root: serde_yaml::Value =
        serde_yaml::from_str(yaml).map_err(|err| anyhow!("frontmatter invalide: {err}"))?;
    let map = root
        .as_mapping_mut()
        .ok_or_else(|| anyhow!("frontmatter: la racine n'est pas un mapping"))?;
    map.insert(serde_yaml::Value::String(key.to_string()), value);
    let yaml = serde_yaml::to_string(&root).map_err(|err| anyhow!("frontmatter: {err}"))?;
    Ok(format!("---\n{yaml}---\n\n{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_requires_closing_fence() {
        assert!(split("---\nid: I-1\n").is_err());
    }

    #[test]
    fn split_returns_yaml_and_body() {
        let (yaml, body) = split("---\na: 1\n---\n\ncorps\n").unwrap();
        assert_eq!(yaml, "a: 1");
        assert_eq!(body, "corps\n");
    }

    #[test]
    fn update_field_preserves_unknown_keys_and_body() {
        let src = "---\nid: I-1\nextra: garde\n---\n\ncorps\n";
        let out = update_field(src, "statut", "mure".into()).unwrap();
        assert!(out.contains("extra: garde"));
        assert!(out.contains("statut: mure"));
        assert!(out.ends_with("corps\n"));
    }

    #[test]
    fn parse_rejects_bad_status() {
        #[derive(serde::Deserialize)]
        struct S {
            #[allow(dead_code)]
            statut: crate::model::IdeaStatus,
        }
        assert!(parse::<S>("statut: inconnu").is_err());
    }

    #[test]
    fn render_round_trips() {
        let meta = crate::model::Idea {
            id: "I-0001".into(),
            titre: "Test".into(),
            statut: crate::model::IdeaStatus::Graine,
            cree: chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
            maj: chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
            origine: crate::model::Origin::Session,
            tags: vec![],
            projet: None,
            spec: None,
            suite_de: None,
        };
        let text = render(&meta, "corps\n");
        let (yaml, body) = split(&text).unwrap();
        assert_eq!(body, "corps\n");
        let back: crate::model::Idea = parse(yaml).unwrap();
        assert_eq!(back.id, "I-0001");
    }
}
