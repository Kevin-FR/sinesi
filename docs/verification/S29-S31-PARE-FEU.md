# S29 à S31 et T08 — Pare-feu à états

Recette exécutée sur macOS 27.2 arm64 (26B123), Rust 1.95.0. Le
[profil du lot A](../agnostique/PARE_FEU_ETATS_J9.md) et sa
[matrice de transitions](../../fixtures/valid/conntrack-transitions.json)
fixent la portée pédagogique.

## Trafic simulé et isolation

| Fait | Temps virtuel (µs) | Décision du pare-feu |
| --- | ---: | --- |
| `evt-33` | 106 000 | Nouveau flux TCP accepté par la règle 1. |
| `evt-70` | 114 000 | Réponse WAN reconnue comme établie et restituée au poste privé. |
| `evt-219` | 1 204 000 | Erreur ICMP associée au flux cité et traduite vers le poste privé. |
| `evt-268` | 65 006 000 | Retour TCP invalide et rejeté après expiration du suivi. |

Le flux de départ utilise `192.168.10.2:40000 → 198.51.100.10:7777`.
L’inspection d’entrée rapproche le tuple WAN et le tuple privé avant le
filtrage. Le classement « établi » sur le WAN explique l’autorisation
du retour. Le classement « invalide » après expiration explique le
refus. Le test de saturation atteint le plafond de 1 024 connexions pour
l’équipement et contrôle la libération par purge. L’administration
HTTP locale voit le même état et les mêmes tuples, avec un retour TCP
suivi jusqu’à sa fermeture.

Le [scénario de cours](../../fixtures/valid/stateful-firewall-scenario.json)
et son rejeu produisent la même [trace JSONL](s31-pare-feu-trace.jsonl).
SHA-256 `4a3abf80bb754f15ef5dc4fb49d9f573d286302da4f9b0b4f6844f79664ea59e`.
Les essais historiques NAT et filtrage sont inclus dans les 17 essais
du moteur. Ils repassent sous interdiction de toute E/S réseau hôte
par Seatbelt. Au moment de la revue, le contrôle des couches couvre
23 paquets et 13 essais de garde-fous.

## Présentation et données durables

Le harnais ouvre le fait exact depuis la ligne de la table, dans les
six langues et les deux vues. Les rendus Schéma FR et Icônes DE ont été
inspectés. La comparaison complète passe avec 125 essais réussis et
deux ignorés. Les 20 tests de contrats comprennent le projet, la commande
de purge, les événements v12 et le checkpoint d’une connexion établie.
Les délais de la recette sont calculés par le moteur virtuel.

[Schéma FR](../../crates/sns-ui-egui/tests/snapshots/j9-conntrack-diagram-fr.png) ·
[Icônes DE](../../crates/sns-ui-egui/tests/snapshots/j9-conntrack-icons-de.png) ·
[Suite graphique](s31-ui-macos.log) · [Contrats](s30-contrats-macos.log) ·
[Surveillance et régression J5](s30-pare-feu-macos.log) · [Saturation](s30-capacite-macos.log) ·
[Isolation](t08-isolation-macos.log) · [Couches](t08-couches-macos.log)

## Reproduction

```sh
cargo test -p sns-engine --test private --locked --offline
cargo test -p sns-protocols the_stateful_policy_holds_the_per_device_limit_and_purges --locked --offline
cargo test -p sns-project --test contracts --locked --offline
sandbox-exec -p '(version 1) (allow default) (deny network*)' cargo test -p sns-engine --test private --locked --offline
cargo xtask layers
cargo xtask ui
cargo build -p sns-cli --locked --offline
target/debug/sinesi run fixtures/valid/stateful-firewall-scenario.json --until-us 70000000 --trace /tmp/sinesi-s31-trace.jsonl --recording /tmp/sinesi-s31-recording.json
target/debug/sinesi replay /tmp/sinesi-s31-recording.json --trace /tmp/sinesi-s31-replayed.jsonl
cmp /tmp/sinesi-s31-trace.jsonl /tmp/sinesi-s31-replayed.jsonl
```

F-ADV-003 est vérifiée pour le lot A accepté dans
[D-023](../rust/decisions/D-023-execution-sprints-j9.md).
