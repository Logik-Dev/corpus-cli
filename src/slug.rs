use chrono::NaiveDate;

/// Réduit un titre à un slug ASCII : minuscules, accents repliés,
/// tout caractère non alphanumérique remplacé par `-`, tirets compactés.
pub fn slugify(title: &str) -> String {
    let mut out = String::new();
    for ch in title.chars() {
        let mapped: Option<&str> = match ch {
            'a'..='z' | '0'..='9' => None,
            'A'..='Z' => None,
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' | 'À' | 'Â' | 'Ä' | 'Á' | 'Ã' | 'Å' => {
                Some("a")
            }
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => Some("e"),
            'î' | 'ï' | 'í' | 'ì' | 'Î' | 'Ï' | 'Í' | 'Ì' => Some("i"),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' | 'Ô' | 'Ö' | 'Ó' | 'Ò' | 'Õ' => Some("o"),
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' | 'Ú' => Some("u"),
            'ç' | 'Ç' => Some("c"),
            'ñ' | 'Ñ' => Some("n"),
            'œ' | 'Œ' => Some("oe"),
            'æ' | 'Æ' => Some("ae"),
            _ => Some("-"),
        };
        match mapped {
            None => out.push(ch.to_ascii_lowercase()),
            Some(s) => out.push_str(s),
        }
    }
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in out.chars() {
        if ch == '-' {
            if !last_dash && !slug.is_empty() {
                slug.push('-');
                last_dash = true;
            }
        } else {
            slug.push(ch);
            last_dash = false;
        }
    }
    slug.trim_end_matches('-').to_string()
}

/// Date du jour, figée par `SEMIS_TODAY=YYYY-MM-DD` (tests et digest).
pub fn today() -> NaiveDate {
    today_from(std::env::var("SEMIS_TODAY").ok().as_deref())
}

pub fn today_from(override_date: Option<&str>) -> NaiveDate {
    override_date
        .and_then(|raw| NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok())
        .unwrap_or_else(|| chrono::Local::now().date_naive())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_folds_accents_and_punctuation() {
        assert_eq!(slugify("Hub d'idées — v2"), "hub-d-idees-v2");
    }

    #[test]
    fn slugify_folds_uppercase_accents() {
        assert_eq!(slugify("À propos d'Été — Œuvre"), "a-propos-d-ete-oeuvre");
    }

    #[test]
    fn slugify_never_emits_path_separators() {
        let slug = slugify("../etc/passwd");
        assert!(!slug.contains('/'));
        assert!(!slug.contains(".."));
        assert_eq!(slug, "etc-passwd");
    }

    #[test]
    fn slugify_is_empty_for_symbols_only() {
        assert_eq!(slugify("---"), "");
    }

    #[test]
    fn today_parses_override() {
        let date = today_from(Some("2026-01-02"));
        assert_eq!(date.to_string(), "2026-01-02");
    }

    #[test]
    fn today_falls_back_to_real_date_when_override_is_invalid() {
        let date = today_from(Some("not-a-date"));
        assert_ne!(date.to_string(), "not-a-date");
    }
}
