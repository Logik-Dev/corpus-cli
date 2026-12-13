mod cli;
mod commands;
mod frontmatter;
mod model;
mod repo;
mod slug;
mod vcs;

use anyhow::Result;
use clap::Parser;

use cli::{Cli, Cmd};
use commands::check;
use commands::digest;
use commands::domain;
use commands::link;
use commands::list::{self, ListArgs};
use commands::new::{self, NewArgs};
use commands::promote;
use commands::release;
use commands::renumber;
use commands::show;
use commands::status;
use commands::ticket::{self, TicketArgs};
use repo::Repo;

fn main() {
    if let Err(err) = run() {
        eprintln!("semis: {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Version => {
            println!("semis {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Cmd::List {
            statut,
            tag,
            projet,
        } => {
            let repo = Repo::open(cli.root.as_deref())?;
            list::run(
                &repo,
                ListArgs {
                    statut,
                    tag,
                    projet,
                },
            )
        }
        Cmd::Show { reference } => {
            let repo = Repo::open(cli.root.as_deref())?;
            show::run(&repo, &reference)
        }
        Cmd::Domain { cmd } => {
            let repo = Repo::open(cli.root.as_deref())?;
            domain::run(&repo, cmd)
        }
        Cmd::Promote { idea } => {
            let repo = Repo::open(cli.root.as_deref())?;
            promote::run(&repo, &idea)
        }
        Cmd::Check => {
            let repo = Repo::open(cli.root.as_deref())?;
            check::run(&repo)
        }
        Cmd::Renumber => {
            let repo = Repo::open(cli.root.as_deref())?;
            renumber::run(&repo)
        }
        Cmd::Digest { json } => {
            let repo = Repo::open(cli.root.as_deref())?;
            digest::run(&repo, json)
        }
        Cmd::Ticket {
            spec,
            titre,
            projet,
            depends,
            ticket_type,
        } => {
            let repo = Repo::open(cli.root.as_deref())?;
            ticket::run(
                &repo,
                TicketArgs {
                    spec,
                    titre,
                    projet,
                    depends,
                    ticket_type,
                },
            )
        }
        Cmd::Release { spec } => {
            let repo = Repo::open(cli.root.as_deref())?;
            release::run(&repo, &spec)
        }
        Cmd::Link { ticket, commit } => {
            let repo = Repo::open(cli.root.as_deref())?;
            link::run(&repo, &ticket, &commit)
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
                    origine,
                    allow_dirty,
                    offline,
                    suite_de,
                },
            )
        }
    }
}
