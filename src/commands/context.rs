use anyhow::Result;

use crate::context;
use crate::repo::Repo;

pub fn run(repo: &Repo, target: Option<&str>, here: bool, json: bool) -> Result<()> {
    let packet = context::build(repo, target, here)?;
    if json {
        println!("{}", serde_json::to_string(&packet)?);
    } else {
        print!("{}", context::render_markdown(&packet));
    }
    Ok(())
}
