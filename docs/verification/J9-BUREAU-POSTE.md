# Bureau simulé depuis la topologie

F-OS-001 et F-OS-002 dans RS-APPLICATIONS-J2.

Cette recette qualifie la présentation intégrée à l’atelier. Sur le bureau
natif, le même parcours ouvre désormais une
[fenêtre système indépendante](J9-BUREAU-DETACHE.md).

En mode Tester, un clic sur un ordinateur ou un portable ouvre son Bureau.
Le titre associe le nom du poste à une
adresse IP effective quand elle est disponible. La fenêtre peut se déplacer
et se redimensionner. Le clic modifié et Entrée gardent la sélection sur la
topologie. Le bouton « Ouvrir le bureau » de l’inspecteur est accessible au
clavier.

L’accueil expose les raccourcis des logiciels installés. Le Catalogue et
les applications s’ouvrent dans cette fenêtre. L’onglet Réseau affiche les
adresses, la passerelle et le DNS du poste. Les vues des logiciels partagent
les transactions et les brouillons du Bureau existant. Le moteur simulé
exécute les commandes des logiciels et traite le trafic. Fermer cette fenêtre
conserve les installations, les brouillons et les services.

## Captures

- [Accueil avec le Terminal installé](../../crates/sns-ui-egui/tests/snapshots/j9-host-desktop-fr.png)
- [Catalogue du poste](../../crates/sns-ui-egui/tests/snapshots/j9-host-catalogue-fr.png)
- [Terminal avec la réponse à ipconfig](../../crates/sns-ui-egui/tests/snapshots/j9-host-terminal-fr.png)

## Recette

```sh
cargo test -p sns-ui-egui --test host_desktop --locked --offline
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test host_desktop --locked --offline
cargo xtask ui
cargo xtask check
cargo clippy -p sns-ui-egui --all-targets --features ui-snapshots --locked --offline -- -D warnings
cargo check -p sns-web --target wasm32-unknown-unknown --locked --offline
cargo build -p sns-desktop --locked --offline
target/debug/sns-desktop --check-config --config fixtures/valid/configuration.json --settings fixtures/valid/preferences-v1.json -s --language fr --view icons fixtures/valid/lan.json
python3 scripts/docs.py render
python3 scripts/docs.py check
```

Le parcours vérifie l’ouverture à la souris en simulation, l’adresse
effective, l’installation du Terminal sur le premier poste, l’exécution
d’`ipconfig` dans le Bureau et l’accès au second poste au clavier. Il couvre
le français en vue Icônes dans une grande fenêtre et l’allemand en vue
Schéma en format compact. Les interactions sont observées dans le harnais
egui/AccessKit sur macOS arm64 et les captures sont rendues avec Metal.
La suite `cargo xtask ui` réussit avec 146 tests et deux ignorés.
Le contrôle du lanceur compilé charge le scénario avec quatre équipements
et trois liaisons en format compact.
