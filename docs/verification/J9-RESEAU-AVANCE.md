# Recettes automatisées du réseau avancé J9

F-ADV-009 et F-ADV-013, tâche RS-ADVANCED-NETWORK-J9. Les essais s’exécutent
sur macOS 27.2.1 (26B131), arm64, avec Rust 1.95.0.

| Recette | Scénario | Résultat observé dans la suite moteur |
| --- | --- | --- |
| Alias, recherche inverse, texte et cache négatif | [DNS avancé](../../fixtures/valid/dns-advanced-scenario.json) | CNAME suivi jusqu’à la réponse A et utilisé par le navigateur. PTR et TXT exacts. Boucle limitée. NXDOMAIN et NODATA en cache, contournement par serveur explicite, purge et expiration virtuelle. Reprise et rejeu comparés. |
| Bouclage et libération TCP | [NAT avancé](../../fixtures/valid/nat-advanced-scenario.json) | Le pare-feu refuse le SYN avant création du mapping. Le flux autorisé atteint le serveur LAN et restaure l’adresse publique sur le retour. FIN/ACK et RST libèrent le mapping. Trace identique au rejeu. |
| Convergence et retrait | [État de liens](../../fixtures/valid/link-state-scenario.json) | À trois routeurs, le premier chemin coûte 2, le secours coûte 12. Le premier défaut bascule la route. Le second retire la route. Après remise en service, le ping passe. Ordre inversé des entités et exécution pas à pas donnent la même trace. Reprise et rejeu comparés. |

```sh
cargo test -p sns-engine --test routing --test private --test services
cargo test -p sns-project --test contracts advanced_dns_nat_and_link_state_scenarios_match_their_contracts --locked --offline
cargo test -p sns-ui-egui --test lan --features ui-snapshots --locked --offline j9_advanced
```

La première commande a réussi les 44 tests (13 routage, 18 NAT/pare-feu,
13 services). Les recettes de moteur utilisent les commandes et la pile de
production. La vérification des trois scénarios a validé les schémas du
projet, des faits, du checkpoint et du journal.

Le CLI `target/debug/sinesi` a exécuté les scénarios avec
`run fixtures/valid/<scenario>-scenario.json --until-us <borne> --trace <trace> --recording <journal>`
puis `replay <journal> --trace <rejeu>`. Les traces sont identiques octet
pour octet après rejeu.

| Scénario | Borne (µs) | Lignes | SHA-256 |
| --- | ---: | ---: | --- |
| DNS avancé | 5 000 000 | 344 | `afb9abff9855e96734b743bd062cfe48a9c17f244bd7ee6243b4e0c5520792d0` |
| NAT avancé | 3 000 000 | 202 | `eb04f1b627837104dc905ef2a1c916bfdd909bbd78e43b2e9b7b78752548fd01` |
| État de liens | 18 000 000 | 873 | `1ce481215ca1ced1d59440ad74502f95f5c169822179d8d7c9bf875d996b2725` |

Un essai CLI complémentaire du bouclage UDP a employé le port public
8081, le serveur LAN `192.168.10.2:9999` et le relais
`192.168.10.1:40000`. Avec une règle à états autorisant le port 8081,
le fait de retour restaure `203.0.113.2` en source et `192.168.10.3`
en destination.

Les deux tests ciblés du harnais ont réussi. Ils ouvrent les types DNS et
le réglage de cache depuis le bureau, puis enregistrent les options NAT et
l’état de liens depuis l’inspecteur Expert. Les captures ont confirmé la
présence des six types DNS et des réglages par interface. L’inspection a
fait corriger le libellé hérité de RIP pour les coûts d’état de liens.
La recette réelle demeure dans la phase de qualification finale.
