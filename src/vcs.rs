use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vcs;

impl Vcs {
    pub fn detect(root: &Path) -> Option<Vcs> {
        root.join(".git").exists().then_some(Vcs)
    }

    pub fn is_clean(root: &Path) -> Result<bool> {
        if Self::detect(root).is_none() {
            bail!("not a git repository");
        }
        Ok(
            String::from_utf8_lossy(&run(root, "git", &["status", "--porcelain"])?.stdout)
                .trim()
                .is_empty(),
        )
    }

    /// Fetch best-effort : une erreur (pas d'upstream, réseau) est ignorée.
    pub fn fetch(root: &Path) -> Result<()> {
        if Self::detect(root).is_some() {
            let _ = Command::new("git")
                .current_dir(root)
                .args(["fetch", "--quiet"])
                .output();
        }
        Ok(())
    }

    pub fn is_behind(root: &Path) -> Result<bool> {
        if Self::detect(root).is_none() {
            return Ok(false);
        }
        let out = Command::new("git")
            .current_dir(root)
            .args(["rev-list", "--count", "HEAD..@{u}"])
            .output();
        Ok(match out {
            Ok(output) if output.status.success() => {
                parse_git_behind(&String::from_utf8_lossy(&output.stdout))
            }
            _ => false,
        })
    }

    pub fn commit(root: &Path, message: &str) -> Result<()> {
        if Self::detect(root).is_none() {
            bail!("not a git repository");
        }
        run(root, "git", &["add", "-A"])?;
        run(root, "git", &["commit", "-m", message])?;
        Ok(())
    }
}

fn run(root: &Path, program: &str, args: &[&str]) -> Result<std::process::Output> {
    let output = Command::new(program)
        .current_dir(root)
        .args(args)
        .output()
        .with_context(|| format!("échec de lancement de {program}"))?;
    if !output.status.success() {
        bail!(
            "{program} {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output)
}

pub fn parse_git_behind(stdout: &str) -> bool {
    stdout
        .trim()
        .parse::<u64>()
        .map(|count| count > 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_behind_parses_counts() {
        assert!(!parse_git_behind("0\n"));
        assert!(parse_git_behind("3\n"));
        assert!(!parse_git_behind("not-a-number"));
    }
}
