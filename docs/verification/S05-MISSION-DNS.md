# S05 — Correction de la mission DNS

F-ADV-004 / RS-UX-J8. macOS 27.2 arm64, Rust 1.95.0. Le harnais ouvre la
carte des missions avec les deux missions précédentes déjà remportées.
Il lance « L’annuaire en panne », affiche une explication par « Vérifier »,
démarre le DNS, corrige l’adresse sur Poste A et soumet `host www.ecole.test`
au terminal de l’hôte simulé. Il relit le profil après l’exercice.

| Étape | Service à l’écoute | Poste A configuré | Nom résolu | Code CLI |
| --- | --- | --- | --- | ---: |
| Départ | À faire | À faire | À faire | 2 |
| Service démarré | Réussi | À faire | À faire | 2 |
| Réparation et résolution | Réussi | Réussi | Réussi | 0 |

Les corrections CLI et workbench sont structurellement identiques sur
chaque paire projet/trace. La correction finale attribue trois étoiles. Le
workbench les retrouve à la relecture des préférences. [Corrections et empreintes](s05-corrections-comparees.json)

```sh
SNS_RECORD_S05=/tmp/sinesi-s05-mission cargo test -p sns-ui-egui --test student dns_mission_from_the_map --locked --offline
for stage in initial service repaired; do
    out="/tmp/sinesi-s05-mission/$stage"
    target/debug/sinesi mission-check crates/sns-missions/missions/broken-directory.json \
        --project "$out/project.json" --trace "$out/trace.jsonl" --language fr --output "$out/cli.json"
done
```

[Harnais d’interaction](../../crates/sns-ui-egui/tests/student.rs) · [Journal](s05-mission-macos.log)
