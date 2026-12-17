use anyhow::Result;

use crate::repo::Repo;
use crate::search;

pub fn run(repo: &Repo, termes: &[String], json: bool) -> Result<()> {
    let hits = search::search(repo, termes)?;
    if json {
        println!("{}", serde_json::to_string(&hits)?);
    } else {
        print!("{}", render_human(&hits));
    }
    Ok(())
}

pub fn render_human(hits: &[search::SearchHit]) -> String {
    let mut out = String::new();
    for hit in hits {
        let label = hit
            .resume
            .as_deref()
            .filter(|resume| !resume.is_empty())
            .unwrap_or(&hit.titre);
        out.push_str(&format!("{} — {}\n", hit.path, label));
    }
    out
}
