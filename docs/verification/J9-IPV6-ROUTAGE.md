# J9 · IPv6 seul, routage et configuration automatique

F-ADV-007 / RS-IPV6-ROUTING-J9. Essais locaux sur macOS 27.2.1 arm64
(26B131), Rust 1.95.0. Le [profil portable](../agnostique/IPV6_J9.md#parcours-ipv6-routé-et-ipv6-seul)
définit R-IP6-008 à R-IP6-011.

## Trajet et erreurs

Le [scénario IPv6 seul](../../fixtures/valid/ipv6-routed-scenario.json)
relie les postes A et B à travers deux routeurs. R1 annonce
`2001:db8:1::/64` sur le lien de A. Le poste apprend `fe80::1` et adopte
`2001:db8:1::ff:fe00:1` à 1 001 000 µs, après DAD. R1 transmet la requête au
prochain saut statique `fe80::12` avec une limite de 63. R2 la transmet à B
avec une limite de 62. B utilise sa passerelle configurée `fe80::21`. R2
emprunte au retour sa route par défaut via `fe80::11`. A reçoit la réponse
après 14 000 µs.

| Commande | Fait observé à A | Date virtuelle |
| --- | --- | ---: |
| `reach-b` | Écho de `2001:db8:2::2` | 1 114 000 µs |
| `ttl-on-r1` | ICMPv6 3/0, limite atteinte | 1 202 000 µs |
| `route-missing` | ICMPv6 1/0, destination sans route | 1 302 000 µs |

Le scénario produit 88 faits, avec 27 événements traités. Aucun fait ARP
n’est émis. La [trace canonique](j9-ipv6-routage-macos.jsonl) a pour empreinte
SHA-256 `3839556efcaa536ce55f857e31a8c7cce43163b23d15805ccf7ddce65c0fdeb8`.

## Déterminisme et compatibilité

Le test moteur restaure un checkpoint pris pendant DAD et retrouve les mêmes
octets jusqu’à l’annonce périodique à 10 s virtuelles. Une adresse préexistante
provoque un conflit à 3 000 µs et l’adresse tentative reste inutilisable. La
perte totale du lien d’accès conserve l’adresse acquise et laisse expirer le
routeur appris à 30 002 000 µs.

Le CLI retrouve aussi la même trace après reprise du checkpoint pendant DAD,
avec l’empreinte
`07180058f14b3caa4d8f562c3fd8a05580ac6c8bc50e55f9beb9e8c952ddfe22`.

La nouvelle exécution CLI du scénario local historique de profil 10 est
identique à la [trace S18](s18-lan-double-pile.jsonl) selon `cmp`. Les deux
traces donnent l’empreinte SHA-256
`baa8bc9d35884414534cd135e28eefd248103925ad7cc471a9176f78e6759b2a`.
La recette topologique vérifie l’application atomique de la configuration,
la promotion vers le profil 11 et la restauration des octets de profil 10
après annulation.

## Reproduction

```sh
cargo test -p sns-engine --test ipv6 -p sns-topology --test editor --locked --offline
cargo test -p sns-project --test contracts routed_ipv6_project_facts_and_resume_match_versioned_contracts --locked --offline
cargo test -p sns-cli --test runner ipv6_ping_can_prepare_slaac_and_route_across_two_routers --locked --offline
cargo test -p sns-ui-egui --features ui-snapshots --test student routed_ipv6_controls_commit_and_show_the_learned_address --locked --offline
cargo build -p sns-cli --locked --offline
stage=$(mktemp -d)
target/debug/sinesi run fixtures/valid/ipv6-routed-scenario.json --until-us 1500000 --max-events 5000 --trace "$stage/route.jsonl"
cmp "$stage/route.jsonl" docs/verification/j9-ipv6-routage-macos.jsonl
target/debug/sinesi run fixtures/valid/ipv6-routed-scenario.json --until-us 500000 --checkpoint "$stage/dad.json"
target/debug/sinesi resume "$stage/dad.json" --until-us 12000000 --trace "$stage/reprise.jsonl"
target/debug/sinesi run fixtures/valid/ipv6-routed-scenario.json --until-us 12000000 --trace "$stage/complet.jsonl"
cmp "$stage/reprise.jsonl" "$stage/complet.jsonl"
target/debug/sinesi run fixtures/valid/ipv6-scenario.json --trace "$stage/local.jsonl"
cmp "$stage/local.jsonl" docs/verification/s18-lan-double-pile.jsonl
```

Le CLI `ping --prepare-until-us 1100000` traite les événements de démarrage
avant la sonde, ce qui permet à un poste SLAAC de passer DAD. Les contrôles
d’atelier utilisent le même moteur simulé dans un harnais egui. Les minuteries,
ports et routes sont simulés. Les résultats ne couvrent aucune interaction
avec une pile IPv6 d’un système hôte.
