use anyhow::{Result, anyhow};

use crate::commands::find;
use crate::repo::Repo;

pub fn run(repo: &Repo, reference: &str) -> Result<()> {
    let docs = repo.docs()?;
    let doc = find(&docs, reference).ok_or_else(|| anyhow!("introuvable: {reference}"))?;
    println!("{}", doc.path.display());
    println!();
    print!("{}", std::fs::read_to_string(&doc.path)?);
    Ok(())
}
