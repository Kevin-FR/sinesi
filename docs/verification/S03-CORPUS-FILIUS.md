# S03 — Conversion du corpus Filius

R-IMPORT pour F-PROJ-005 / RS-PROJECTS-J7, exécutée sur macOS 27.2 arm64 (26B123), Rust 1.95.0, base Git `1255a1a` et travail local.

```sh
SNS_RECORD_J7_IMPORT=/tmp/sinesi-s03-corpus.json cargo test -p sns-filius-import --test import --locked --offline -- --ignored
```

Les six recettes réussissent. Le [test de corpus](../../crates/sns-filius-import/tests/import.rs) valide le projet et le schéma, compare le nombre d’équipements au contenu XML, reconstruit les pièces originales octet pour octet et relit le projet. Les six recettes couvrent le corpus, le LAN, les routes et DHCP, RIP, le courrier et le réseau privé. [Journal macOS](s03-corpus-macos.log)

## Comptes par scénario

Les lignes sont dans le même ordre que les données d’accompagnement. « Champs » compte les propriétés XML non transposées. Les diagnostics ont une position ou une entrée d’archive dans le fichier de preuve. Les ressources du projet comprennent aussi les pièces conservées. [Diagnostics et empreintes des 20 sources](s03-points-non-convertis.json)

| Exemple ou fixture | Équip. | Liens | Interf. | Apps | Fichiers | Annot. | Ress. | Champs | Diagnostics |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `beispiele/Internet_Complete_with_e-Mail_Webserver_Intranet_Portforwarding_Firewall_DHCP_EN.fls` | 25 | 22 | 54 | 36 | 25 | 14 | 2 | 499 | 13 |
| `beispiele/Internet_Komplett_mit_eMail_Webserver_Intranet_Portforwarding_Firewall_DHCP_DE.fls` | 25 | 22 | 54 | 35 | 24 | 12 | 2 | 477 | 11 |
| `beispiele/Public_and_Private_Networks_2_EN.fls` | 7 | 4 | 13 | 8 | 5 | 12 | 2 | 123 | 18 |
| `beispiele/anwendung_komplett.fls` | 4 | 3 | 6 | 2 | 0 | 0 | 10 | 56 | 9 |
| `beispiele/dhcp_test_scenario.fls` | 7 | 5 | 11 | 1 | 0 | 0 | 10 | 83 | 8 |
| `beispiele/dns_server.fls` | 8 | 7 | 14 | 6 | 12 | 0 | 2 | 108 | 7 |
| `beispiele/einfaches_rechnernetz_komplett.fls` | 12 | 11 | 22 | 7 | 9 | 0 | 10 | 154 | 17 |
| `beispiele/email_komplett.fls` | 9 | 8 | 16 | 12 | 13 | 0 | 2 | 207 | 8 |
| `beispiele/internetwork_komplett.fls` | 14 | 13 | 26 | 10 | 8 | 0 | 2 | 200 | 1 |
| `beispiele/man-in-the-middle.fls` | 7 | 6 | 13 | 12 | 13 | 3 | 2 | 155 | 3 |
| `beispiele/modem_beispiel.fls` | 4 | 2 | 4 | 6 | 4 | 0 | 2 | 56 | 5 |
| `beispiele/multicast_server.fls` | 4 | 1 | 7 | 5 | 2 | 0 | 10 | 73 | 11 |
| `beispiele/nat.fls` | 4 | 3 | 7 | 6 | 3 | 0 | 2 | 61 | 1 |
| `beispiele/nat_with_mapped_port.fls` | 15 | 14 | 33 | 21 | 11 | 9 | 2 | 274 | 3 |
| `beispiele/private_and_public_network.fls` | 6 | 3 | 12 | 7 | 8 | 7 | 2 | 96 | 3 |
| `beispiele/private_und_public_networks_mit_provider_DE.fls` | 10 | 7 | 21 | 13 | 13 | 10 | 2 | 166 | 7 |
| `beispiele/webserver.fls` | 3 | 2 | 4 | 6 | 7 | 0 | 10 | 47 | 10 |
| `beispiele/zwei_rechnernetze_komplett.fls` | 6 | 5 | 10 | 7 | 14 | 0 | 2 | 86 | 1 |
| `src/test/resources/einfaches_rechnernetz_komplett.fls` | 12 | 11 | 22 | 7 | 9 | 0 | 10 | 154 | 17 |
| `src/test/resources/empty.fls` | 0 | 0 | 0 | 0 | 0 | 0 | 10 | 0 | 7 |

## Conséquences pour l’exercice

Les compteurs n’établissent pas l’équivalence fonctionnelle du scénario complet. Dans les exercices de messagerie, tester les comptes et les identités nécessaires. Dans les exercices sans fil et modem, vérifier l’association et l’activation requises avant le parcours élève. Les propriétés sans diagnostic individuel restent disponibles par position dans le XML conservé.

| Diagnostic de conversion | Effet observable |
| --- | --- |
| `additional_mail_identities_preserved_in_original` | Les autres identités restent consultables dans la pièce historique. |
| `annotation_minimum_size` | La zone reçoit la taille minimale affichable. |
| `annotation_type_from_text` | Une zone ou une note est choisie selon la présence de texte. |
| `application_class_preserved_in_source` | Le logiciel historique reste dans les pièces et ne rejoint pas le catalogue actif. |
| `duplicate_or_invalid_ssid` | Le SSID invalide ou en conflit est écarté de la configuration active. |
| `embedded_executable_inactive` | L’entrée reste disponible comme donnée enregistrée, avec exécution désactivée. |
| `historical_wireless_cable_replaced_by_ssid_association` | La connexion sans fil passe par l’association au SSID. |
| `mac_generated_or_collision_repaired` | Une MAC unique est générée. Les anciennes adresses nécessitant une comparaison se lisent dans la pièce. |
| `mail_server_xml_snapshot_preserved_in_original` | L’instantané historique reste consultable dans la pièce originale. |
| `modem_endpoint_requires_explicit_configuration` | Le pont attend une configuration et une activation explicites. |
| `rip_inactive_default_gateway` | La passerelle historique inactive est consignée sans créer de route active. |
| Compte de propriétés XML ignorées | La propriété n’est pas transposée et reste lisible dans le XML original. Utiliser les recettes du service concerné avant de déclarer une équivalence. |

S04 reprend les deux exemples à logiciel personnalisé. Le rapport complet conserve les classes Accumulator et Broadcast et leurs sources comme pièces inactives.
