use anyhow::Result;

use crate::repo::Repo;

pub fn run(repo: &Repo) -> Result<()> {
    crate::mcp::serve(repo)
}
