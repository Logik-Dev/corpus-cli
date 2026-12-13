# AGENTS.md

Ce dépôt est l'outil `semis` : la CLI qui mute et vérifie un corpus Markdown.
Il ne contient aucun corpus ; le corpus de référence, privé, vit dans le hub
`~/Homelab/semis` (idées, specs, tickets, fiches de domaine).

## Conventions

- Rust, édition 2024. Prose en français, identifiants en anglais.
- `Repo::open` est la frontière du produit : `--root`, `SEMIS_HOME`, sinon
  remontée depuis le dossier courant. Ne jamais supposer où vit un corpus, ni
  en embarquer un dans les tests (ils créent leurs propres dépôts temporaires).
- Test d'abord : un test qui change de comportement se justifie dans le commit.
- Avant de livrer : `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `nix flake check`.

## Livraison

- Les tickets de ce dépôt sont suivis dans le hub (`specs/`, `tickets/`) ; un
  commit poussé se lie par `semis link <T-id> --commit <sha>` depuis le hub.
- Monter la version utilisée par le hub (pin de sa flake) est un ticket du hub
  qui touche les deux dépôts dans le même geste ; jamais un effet de bord d'un
  `nix flake update`.
- Commits signés. Poussée seulement sur demande explicite.
