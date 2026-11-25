# S22 à S24 — Contrat, ports d’accès et trunks

F-ADV-002. Essais sur macOS 27.2 arm64 (26B123), Rust 1.95.0. Le contrat
accepte les projets à un et deux commutateurs et le triangle préparé pour
STP. Les tests vérifient l’édition transactionnelle et la restauration du
checkpoint VLAN. Le triangle sert de fixture à l’implémentation STP.

Le scénario IPv4 de référence conserve exactement les octets de sa trace,
de son journal et de son checkpoint par comparaison avec le CLI du ZIP
signé utilisé en S19. [Empreintes comparées](s24-compatibilite-macos.log)

| Recette | Résultat relevé dans la trace |
| --- | --- |
| R-VLAN-01 | A atteint B dans le VLAN 10. A reçoit `arp.timeout` en cherchant C. Aucun fait `ethernet.received` sur C ni D pendant ces deux pings. |
| R-VLAN-02 | Dans la trace trunk, `evt-8` et `evt-20` portent le VID 10 sur les ports `switch-a-p2` et `switch-b-p2`. Les liens d’accès gardent des trames sans étiquette. Le test de la table apprend une même MAC en 10 et en 20 et vérifie leurs échéances distinctes. |
| R-VLAN-03 | Le routeur relie deux ports d’accès. `evt-51` arrive sur `host-c-p0` avec TTL 63 après l’émission à TTL 64. |
| R-VLAN-04 | Un trunk dont la liste omet le VLAN 10 refuse la trame. Dans le cas des VLAN natifs discordants, `evt-7` indique 10 côté émetteur et 20 côté récepteur. D reçoit la diffusion sans étiquette dans le VLAN 20. |

```sh
cargo test -p sns-topology --test editor switching_configuration --locked --offline
SNS_RECORD_S24=/tmp/sinesi-s24 cargo test -p sns-engine --test switching --test ipv6 --test lan --locked --offline
cargo test -p sns-protocols --lib switching::tests --locked --offline
cargo test -p sns-project --test contracts --locked --offline
```

[Tests et vieillissement de la table](s23-s24-reseau-macos.log) ·
[Contrats](s22-contrats-macos.log) ·
[Trunk](s24-trunk.jsonl) ·
[Routage inter-VLAN](s24-routage-inter-vlan.jsonl) ·
[VLAN natifs discordants](s24-natif-discordant.jsonl)

## R-COMPAT-02 · Version 9, première édition VLAN et annulation

Sur macOS 27.2 arm64 (26B123), le test d’éditeur enregistre quatre états
issus de `fixtures/valid/annotations.json`. Le port `switch-p0` reçoit le
VLAN 20 lors de la première édition. Les annotations restent présentes dans
chaque copie. L’annulation restaure les octets du premier fichier. Après
rétablissement, une nouvelle édition qui retire le VLAN conserve la version 10.

| Fichier enregistré | Version | CLI du paquet J8 signé | CLI du paquet de contrôle S13 signé |
| --- | --- | --- | --- |
| `avant.sinesi` | 9 | Accepté | Accepté |
| `vlan.sinesi` | 10 | Champ `switching` inconnu | Accepté |
| `annule.sinesi` | 9 | Accepté | Accepté |
| `sans-vlan.sinesi` | 10 | Version non prise en charge | Accepté |

```sh
stage=$(mktemp -d)
SNS_RECORD_R_COMPAT_02="$stage" cargo test -p sns-topology --test editor --locked --offline
cmp "$stage/avant.sinesi" "$stage/annule.sinesi"
```

Extraire les ZIP `j8-macos-final` et `s13-r-compat-macos` de
`artifacts/packages/` dans deux dossiers de travail. Vérifier chaque
signature par `codesign --verify --deep --strict Sinesi.app`. Tester les
quatre fichiers avec `Sinesi.app/Contents/MacOS/sinesi validate` pour chacun
des CLI. Le journal contient les statuts, les deux empreintes des ZIP et les
empreintes des projets. Les dix tests d’éditeur passent. Depuis le manifeste
R-COMPAT-01, seul le fichier de tests `crates/sns-topology/tests/editor.rs`+a changé dans l’inventaire source.

[Journal R-COMPAT-02](s28-r-compat-02-macos.log) · [Paquets et provenance](S13-LIVRAISON-J7.md)
