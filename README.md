# corpus — CLI du corpus centralisé

`corpus` lit et fait vivre un corpus Markdown versionné : idées (`ideas/`),
spécifications par projet (`projects/<slug>/specs/`), fiches de domaine
(`projects/<slug>/domains/`) et documentation (`docs/`). Kaneo reste la seule
source de vérité des tickets ; la CLI ne crée ni ne modifie de tickets.

Le corpus de référence vit dans un autre dépôt (`Logik-Dev/corpus`). La CLI ne
contient aucune donnée : elle découvre la racine par `--root`, par
`CORPUS_HOME`, ou en remontant depuis le dossier courant.

## Construire

```bash
nix build .#corpus
./result/bin/corpus version

# ou, sans construire :
nix run . -- version
```

## Commandes

```
corpus new "<titre>" [--note …] [--tag …] [--suite-de I-nnnn] [--projet <slug>]
corpus list [--statut …] [--tag …] [--projet …] [--json]
corpus show <id|slug> [--json]
corpus status <id> <statut> [--force]
corpus promote <I-nnnn> --projet <slug>
corpus domain new|list|show <app> [--projet <slug>]
corpus check [--json]
corpus context [--here | <S-nnnn|I-nnnn|slug>] [--json]
corpus search <termes…> [--json]
corpus mcp
```

`corpus context --here` produit un paquet court : la fiche du projet, les
règles partagées et l'index des docs/specs/domaines, sans le corps des docs.
`corpus mcp` expose la lecture du corpus via MCP stdio.

## Vérifier

```bash
cargo test
cargo clippy --all-targets -- -D warnings
nix flake check
```

La dérivation du paquet inclut `tests/`, et `checks.default` l'aliasse : `nix
flake check` compile **et** exécute les tests.

## Licence

MIT — voir `LICENSE`.
