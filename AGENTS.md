# AGENTS.md

This repository is the `corpus` tool: the CLI that reads and keeps a centralized
Markdown corpus alive (ideas, per-project specs, domain sheets, documentation).
It contains no corpus; the reference private corpus lives in
`~/Homelab/corpus`. Tickets are tracked in Kaneo, never in the corpus.

## Conventions

- Rust, edition 2024. Prose in English, identifiers in English.
- `Repo::open` is the product boundary: `--root`, `CORPUS_HOME`, otherwise walk
  up from the current directory. Never assume where a corpus lives, nor embed
  one in tests (they create their own temporary repositories).
- The corpus is read-only for `context`, `search`, `mcp`, `show`, `list` and
  `check`; prose mutations go through `new`, `promote`, `status` and `domain`.
- Test first: a test that changes behavior is justified in the commit.
- Before delivering: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `nix flake check`.

## Delivery

- Signed commits. Push only on explicit request.
