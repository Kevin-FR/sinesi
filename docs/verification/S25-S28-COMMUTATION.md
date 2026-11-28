# S25 à S28 — L’atelier VLAN et STP sur macOS

Environnement macOS 27.2 arm64 (26B123), Rust 1.95.0.

## Ports et table VLAN

Le harnais choisit le marqueur VLAN au clavier, ouvre la fiche Expert,
refuse le VID 4095 et applique le VLAN 20. Il configure ensuite le trunk,
enregistre le projet et le rouvre. Le ping rejoint C après réouverture.
Depuis la table MAC, le filtre sélectionne les faits du VLAN 20 par leur VID.
La recette parcourt six langues et deux représentations.
[Icônes FR](../../crates/sns-ui-egui/tests/snapshots/j9-vlan-port-icons-fr.png) ·
[Schéma EN](../../crates/sns-ui-egui/tests/snapshots/j9-vlan-port-diagram-en.png)

## Élection et coupure sur le triangle

Le coût et l’identifiant de pont élisent SWA. Le changement de priorité
élit SWC dans la seconde recette. En mode rapide, les ports actifs
transmettent après 8 000 000 µs et le ping passe. La coupure à 22 500 000 µs
supprime ensuite le chemin racine direct de SWC. La dernière BPDU reçue
expire à 28 001 000 µs. Le port de secours transmet à 36 001 000 µs.
Sur SWA, `evt-702` raccourcit deux entrées de table jusqu’à 40 003 000 µs.
Le ping pendant la coupure échoue. Le ping après expiration réussit.

Les cadences de 250 000 µs et 4 000 000 µs et la progression événement par
événement produisent la même trace. Dix arrêts vident la file et dix
redémarrages retrouvent les mêmes échéances de convergence.
[Triangle](s27-stp-triangle.jsonl) · [Coupure](s27-stp-reconvergence.jsonl) ·
[Journal moteur](s25-s28-moteur-macos.log)

## Indices pour l’élève et le professeur

La forme du marqueur désigne le port bloqué. Son activation au clavier
ouvre exactement le fait qui fixe le rôle. La table Expert montre la
racine, le coût et les temporisations. Le filtre BPDU expose les annonces
dans la trace. Le passage au niveau Élève rétablit le filtre initial.
La mission « Le port de secours » valide le fait de blocage et le ping.

Le rapport de 10 pages contient une section de commutation dédiée. À la
page 7, le port `switch-c-p1` reprend `evt-47` et son rôle bloqué, observés
à 2 000 µs. Les dix pages ont été rendues avec Poppler et inspectées.
[Page 7](s28-rapport-stp-page-7.png) · [Trace du rapport](s28-rapport-stp-trace.jsonl) ·
[Marqueur Schéma](../../crates/sns-ui-egui/tests/snapshots/j9-stp-blocked-diagram-fr.png)

## Commandes et portée

```sh
SNS_RECORD_S24=/tmp/sinesi-s27-final cargo test -p sns-engine --test switching --test lan --test ipv6 --locked --offline
cargo test -p sns-project --test contracts stp_llc_frames --locked --offline
cargo test -p sns-missions --test missions --test contracts --locked --offline
cargo xtask layers
cargo xtask ui
```

Les preuves couvrent Sinesi. La comparaison exacte trace, journal et
checkpoint avec le CLI historique passe sur le scénario IPv4 de référence.
L’examen du chemin appelé dans Filius 2.14 est consigné dans D-019.
La [recette dynamique R-COMPAT-03](S28-R-COMPAT-03-FILIUS.md) confirme la
circulation répétée dans le triangle Filius. Le lot RS-SWITCHING-J9 est vérifié.

## R-COMPAT-01 · Comparaison du corpus historique

Le CLI de référence provient du paquet `artifacts/packages/j8-macos-final/Sinesi-0.1.0-macos-arm64.zip`,
d’empreinte SHA-256 `aa0f7aad7fd5ecff9bbab32990ecb116118f0f588269064fcc8c5855b573f796`.
Sa signature est contrôlée après extraction. Les deux CLI s’exécutent sur
macOS 27.2 arm64 (26B123), avec Rust 1.95.0 pour la construction courante.

Les 247 comparaisons sont identiques à l’octet. La recette couvre 20 projets
historiques, dont tous les exemples intégrés, 5 scénarios, 3 missions dans
leur état initial, un checkpoint version 1 et les 18 archives Filius de
l’inventaire. Les projets et rapports produits par l’import concordent, ainsi
que les traces, journaux et checkpoints aux bornes indiquées dans le script.
Les projets ordinaires sont comparés dans leur journal de démarrage. Les
projets importés démarrent sans commande d’activation ni code Filius exécuté.

Avant correction, seul le checkpoint du scénario écho/HTTP divergeait.
L’export a retrouvé les octets produits par le CLI J8, modules compilés
compris dans la limite de taille du fichier. La sérialisation ordinaire
du programme garde son format compact.
Le lecteur restaure aussi la variante compacte et rejette un module falsifié
même après recalcul de son empreinte. Le CLI historique reprend son checkpoint
et le CLI courant reprend chacune des deux variantes. Chaque reprise exécute
quatre événements jusqu’à 60 008 000 µs virtuelles. Les trois traces ont la
même empreinte, y compris après expiration des entrées ARP.

```sh
reference=$(mktemp -d)
package=artifacts/packages/j8-macos-final/Sinesi-0.1.0-macos-arm64.zip
candidate=$(mktemp -d)
current=artifacts/packages/s13-r-compat-macos/Sinesi-0.1.0-macos-arm64.zip
shasum -a 256 "$package"
ditto -x -k "$package" "$reference"
codesign --verify --deep --strict "$reference/Sinesi.app"
ditto -x -k "$current" "$candidate"
codesign --verify --deep --strict "$candidate/Sinesi.app"
python3 scripts/verify_legacy_switching.py "$reference/Sinesi.app/Contents/MacOS/sinesi" "$candidate/Sinesi.app/Contents/MacOS/sinesi"
cargo test -p sns-extension-host --test limits -p sns-engine --test checkpoint -p sns-project --test contracts -p sns-cli --test extensions --locked --offline
```

La reconstruction statique du navigateur retrouve aussi les traces de
référence dans le CLI, Node et Chromium, avec 61 et 255 faits pour les deux
scénarios. La vérification utilise `apps/sns-web/build.py` et
`apps/sns-web/verify_trace.py` selon la [recette S38](S38-TRACE-WASM.md).

[247 comparaisons](s28-r-compat-01-macos.json) · [Reprises CLI](s28-r-compat-01-reprises-macos.log) ·
[Traces wasm](s28-r-compat-01-wasm-macos.log) · [Inventaire source](s28-r-compat-01-source.json) ·
[CI macOS](sprints-ci-r-compat-macos.log)
