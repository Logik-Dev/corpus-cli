# semis — CLI d'un corpus d'idées, specs et tickets

`semis` tient les invariants d'un corpus Markdown versionné : une idée est
capturée en une phrase, mûrit par conversation, devient une spec, puis se
découpe en tickets traçables jusqu'aux commits. L'humain et l'agent écrivent la
prose ; la CLI possède les statuts, les liens et les transitions — le modèle ne
décide jamais d'un statut qu'il ne peut pas vérifier.

L'outil ne sait pas où vit un corpus : il le découvre par `--root`, par
`SEMIS_HOME`, ou en remontant depuis le dossier courant. Le corpus de référence
reste privé, dans un autre dépôt ; ce dépôt-ci ne contient que le programme.

## Construire

```bash
nix build .#semis
./result/bin/semis version

# ou, sans construire :
nix run . -- version
```

## Format du corpus

```
ideas/    une fiche par idée, journal daté en ajout seul
specs/    une spec par idée promue
tickets/  un ticket par étape
domains/  vocabulaire de domaine par application
```

Frontmatter YAML plat, corps Markdown, identifiants stables `I-nnnn`, `S-nnnn`,
`T-nnnn`, noms de fichiers datés et jamais renommés.

## Commandes

```
semis new "<titre>" [--note …] [--tag …] [--suite-de I-nnnn]
semis list [--statut …] [--tag …] [--projet …]
semis show <id|slug>
semis status <id> <statut> [--force]
semis promote <I-id>
semis ticket --spec <S-id> --titre "…" [--type tache|bug|evolution]
semis link <T-id> --commit <sha>
semis release <S-id>
semis domain new|list|show <app>
semis check
semis digest [--json]
semis renumber
```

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
