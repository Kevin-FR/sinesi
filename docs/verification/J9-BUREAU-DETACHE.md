# Fenêtre native du poste

F-OS-001 dans RS-APPLICATIONS-J2. Le bureau du poste utilise une fenêtre
système indépendante dans l’application de bureau. Un même atelier fournit
les projections du réseau et relaie les commandes des logiciels. La
présentation intégrée est utilisée dans le navigateur.

[Recette de plusieurs bureaux simultanés](J9-BUREAUX-SIMULTANES.md).

## Recette native macOS

```sh
cargo build -p sns-desktop --locked --offline
exercise=$(mktemp -d)
cp fixtures/valid/lan.json "$exercise/lan.json"
SINESI_SETTINGS_PATH="$exercise/settings.json" SINESI_SESSION_DIR="$exercise/sessions" \
  target/debug/sns-desktop -s --language fr --view icons -- "$exercise/lan.json"
```

Cette recette a été exécutée sur macOS 27.2.1 arm64 avec un profil isolé.
Le clic sur Poste A en mode Tester a créé une seconde fenêtre système.
Les positions lues par AppKit confirment que la fenêtre du poste a été
placée à droite de la topologie. Elle a été redimensionnée à 540 × 408 points.
Le Catalogue a installé le Terminal et le clavier a saisi `ipconfig` dans
la fenêtre du poste. La réponse affiche `192.168.1.2/24`. Le bouton de
fermeture macOS a retiré la fenêtre du poste. La topologie est restée en
mode Tester. [Capture native](j9-bureau-detache-macos.png)

L’arbre d’accessibilité macOS expose la fenêtre secondaire et ses contrôles
système. Les contrôles internes du poste ne sont pas exposés par eframe
dans cette fenêtre. L’onglet Bureau de la fenêtre principale fournit
l’accès aux logiciels avec le lecteur d’écran.

## Contrôles automatisés

```sh
cargo test -p sns-ui-egui --features ui-snapshots --test host_desktop --locked --offline
cargo clippy -p sns-ui-egui --all-targets --features ui-snapshots --locked --offline -- -D warnings
cargo check -p sns-web --target wasm32-unknown-unknown --locked --offline
cargo xtask check
python3 scripts/docs.py render
python3 scripts/docs.py check
```

Le harnais compare les trois références intégrées. La recette native a été
exécutée sur macOS. Le déplacement et la fermeture restent à vérifier sur
Windows et Linux.
