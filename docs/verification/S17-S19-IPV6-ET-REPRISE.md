# S17 à S19 — Découverte IPv6, ping et reprise

F-ADV-001 / RS-IPV6-J9. macOS 27.2 arm64 (26B123), Rust 1.95.0.
Le moteur utilise les mêmes trames, commutateurs, liens et temps virtuel
qu’en IPv4. L’état du cache est isolé par interface et les commandes sont
intégrées au scénario, au checkpoint et au journal.

| Recette | Résultat mesuré |
| --- | --- |
| R-IP6-002 | Deux pings IPv6 parallèles reçoivent chacun une réponse et déclenchent une seule sollicitation. Le troisième poste filtre la sollicitation. Le même LAN réussit le ping IPv4. |
| R-IP6-003 | Bouclage sans émission Ethernet. Limite de sauts nulle refusée. Une cible absente expire exactement après 1 000 000 µs avec ICMPv6 1/3. |
| R-IP6-004 | Réutilisation du cache, purge en pause, renouvellement puis ancien timer sans effet. L’entrée renouvelée expire à sa nouvelle date. |
| R-IP6-005 | Le checkpoint est pris à 2 500 µs après la sollicitation et avant l’annonce. Le retour reprend les deux sondes. Original, reprise et rejeu produisent les mêmes octets. Les deux traces IPv4 de S38 conservent également leurs octets. Pour le scénario réseau historique, checkpoint et journal sont aussi identiques à ceux du CLI du ZIP de référence signé. |

Le scénario et les trames version 12 passent leurs schémas, de même que
l’enregistrement et le checkpoint. La ligne de commande `ping` accepte
une IPv6 littérale et affiche le nombre de sollicitations. Le profil
IPv4 garde son champ `arp_requests`. [Trace double pile](s18-lan-double-pile.jsonl)

```sh
cargo test -p sns-engine --test ipv6 --locked --offline
cargo test -p sns-project --test contracts ipv6_actions_facts --locked --offline
cargo build -p sns-cli --locked --offline
target/debug/sinesi run fixtures/valid/ipv6-scenario.json --trace /tmp/sinesi-s18-trace.jsonl --recording /tmp/sinesi-s18-recording.json
target/debug/sinesi replay /tmp/sinesi-s18-recording.json --trace /tmp/sinesi-s18-replayed.jsonl
cmp /tmp/sinesi-s18-trace.jsonl /tmp/sinesi-s18-replayed.jsonl
target/debug/sinesi ping fixtures/valid/ipv6-lan.json --source host-a --target 2001:db8:1::3 --count 2
```

[Tests IPv6](s17-voisinage-macos.log) · [CLI](s18-ping-macos.log) ·
[Contrats](s19-contrats-macos.log) · [Comparaison IPv4](s19-compatibilite-macos.log) ·
[Manifeste](ipv6-runtime-source-macos.json)

L’exigence suit encore l’intégration dans l’atelier et la
mission. Le test de compatibilité couvre aussi la lecture du profil IPv4
dans les contrats S16. [Plan de reprise](../rust/SPRINTS.md)
