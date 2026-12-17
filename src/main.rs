mod cli;
mod commands;
mod context;
mod frontmatter;
mod mcp;
mod model;
mod repo;
mod search;
mod slug;
mod vcs;

use anyhow::Result;
use clap::Parser;

use cli::{Cli, Cmd};
use commands::check;
use commands::domain;
use commands::list::{self, ListArgs};
use commands::new::{self, NewArgs};
use commands::promote;
use commands::show;
use commands::status;
use repo::Repo;

fn main() {
    if let Err(err) = run() {
        eprintln!("corpus: {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Version => {
            println!("corpus {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Cmd::List {
            statut,
            tag,
            projet,
            json,
        } => {
            let repo = Repo::open(cli.root.as_deref())?;
            list::run(
                &repo,
                ListArgs {
                    statut,
                    tag,
                    projet,
                    json,
                },
            )
        }
        Cmd::Show { reference, json } => {
            let repo = Repo::open(cli.root.as_deref())?;
            show::run(&repo, &reference, json)
        }
        Cmd::Domain { cmd } => {
            let repo = Repo::open(cli.root.as_deref())?;
            domain::run(&repo, cmd)
        }
        Cmd::Promote { idea, projet } => {
            let repo = Repo::open(cli.root.as_deref())?;
            promote::run(&repo, &idea, &projet)
        }
        Cmd::Check { json } => {
            let repo = Repo::open(cli.root.as_deref())?;
            check::run(&repo, json)
        }
        Cmd::Context { target, here, json } => {
            let repo = Repo::open(cli.root.as_deref())?;
            commands::context::run(&repo, target.as_deref(), here, json)
        }
        Cmd::Search { termes, json } => {
            let repo = Repo::open(cli.root.as_deref())?;
            commands::search::run(&repo, &termes, json)
        }
        Cmd::Mcp => {
            let repo = Repo::open(cli.root.as_deref())?;
            commands::mcp::run(&repo)
        }
        Cmd::Status {
            reference,
            statut,
            force,
        } => {
            let repo = Repo::open(cli.root.as_deref())?;
            status::run(&repo, &reference, &statut, force)
        }
        Cmd::New {
            titre,
            note,
            tag,
            projet,
            origine,
            allow_dirty,
            offline,
            suite_de,
        } => {
            let repo = Repo::open(cli.root.as_deref())?;
            new::run(
                &repo,
                NewArgs {
                    titre,
                    note,
                    tags: tag,
                    projet,
                    origine,
                    allow_dirty,
                    offline,
                    suite_de,
                },
            )
        }
    }
}
