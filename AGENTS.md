# AGENTS.md

Ce dépôt est l'outil `corpus` : la CLI qui lit et fait vivre un corpus Markdown
centralisé (idées, specs par projet, fiches de domaine, documentation). Il ne
contient aucun corpus ; le corpus de référence, privé, vit dans
`~/Homelab/corpus`. Les tickets sont suivis dans Kaneo, jamais dans le corpus.

## Conventions

- Rust, édition 2024. Prose en français, identifiants en anglais.
- `Repo::open` est la frontière du produit : `--root`, `CORPUS_HOME`, sinon
  remontée depuis le dossier courant. Ne jamais supposer où vit un corpus, ni
  en embarquer un dans les tests (ils créent leurs propres dépôts temporaires).
- Le corpus est en lecture seule pour `context`, `search`, `mcp`, `show`,
  `list` et `check` ; les mutations de rédaction passent par `new`, `promote`,
  `status` et `domain`.
- Test d'abord : un test qui change de comportement se justifie dans le commit.
- Avant de livrer : `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `nix flake check`.

## Livraison

- Commits signés. Poussée seulement sur demande explicite.
