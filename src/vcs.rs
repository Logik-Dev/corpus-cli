use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vcs {
    Jj,
    Git,
}

impl Vcs {
    pub fn detect(root: &Path) -> Option<Vcs> {
        if root.join(".jj").is_dir() {
            Some(Vcs::Jj)
        } else if root.join(".git").exists() {
            Some(Vcs::Git)
        } else {
            None
        }
    }

    pub fn is_clean(root: &Path) -> Result<bool> {
        match Self::detect(root) {
            Some(Vcs::Jj) => Ok(String::from_utf8_lossy(
                &run(root, "jj", &["diff", "--summary"])?.stdout,
            )
            .trim()
            .is_empty()),
            Some(Vcs::Git) => Ok(String::from_utf8_lossy(
                &run(root, "git", &["status", "--porcelain"])?.stdout,
            )
            .trim()
            .is_empty()),
            None => bail!("not a git/jj repository"),
        }
    }

    /// Fetch best-effort : une erreur (pas d'upstream, réseau) est ignorée.
    pub fn fetch(root: &Path) -> Result<()> {
        match Self::detect(root) {
            Some(Vcs::Jj) => {
                let _ = Command::new("jj")
                    .current_dir(root)
                    .args(["git", "fetch", "--quiet"])
                    .output();
            }
            Some(Vcs::Git) => {
                let _ = Command::new("git")
                    .current_dir(root)
                    .args(["fetch", "--quiet"])
                    .output();
            }
            None => {}
        }
        Ok(())
    }

    pub fn is_behind(root: &Path) -> Result<bool> {
        match Self::detect(root) {
            Some(Vcs::Jj) => {
                let out = Command::new("jj")
                    .current_dir(root)
                    .args([
                        "log",
                        "-r",
                        "@-..main@origin",
                        "--no-graph",
                        "-T",
                        "commit_id",
                    ])
                    .output();
                Ok(match out {
                    Ok(output) if output.status.success() => {
                        parse_jj_behind(&String::from_utf8_lossy(&output.stdout))
                    }
                    _ => false,
                })
            }
            Some(Vcs::Git) => {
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
            None => Ok(false),
        }
    }

    pub fn commit(root: &Path, message: &str) -> Result<()> {
        match Self::detect(root) {
            Some(Vcs::Jj) => {
                run(root, "jj", &["commit", "-m", message])?;
            }
            Some(Vcs::Git) => {
                run(root, "git", &["add", "-A"])?;
                run(root, "git", &["commit", "-m", message])?;
            }
            None => bail!("not a git/jj repository"),
        }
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

pub fn parse_jj_behind(stdout: &str) -> bool {
    stdout.lines().any(|line| !line.trim().is_empty())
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
    fn jj_behind_parses_empty_and_lines() {
        assert!(!parse_jj_behind(""));
        assert!(!parse_jj_behind(" \n"));
        assert!(parse_jj_behind("abc123\n"));
    }

    #[test]
    fn git_behind_parses_counts() {
        assert!(!parse_git_behind("0\n"));
        assert!(parse_git_behind("3\n"));
        assert!(!parse_git_behind("not-a-number"));
    }
}
