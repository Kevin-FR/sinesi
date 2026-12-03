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

Lors de cette première recette, l’arbre d’accessibilité macOS exposait la
fenêtre secondaire et ses contrôles système. Les contrôles internes du
poste restaient absents. L’onglet Bureau de la fenêtre principale exposait
les logiciels au lecteur d’écran.

## Accessibilité de la fenêtre détachée — 3 décembre 2026

L’application `sns-desktop` active AccessKit dans eframe et sélectionne
le backend natif WGPU. `Workbench::show` affiche le bureau du poste
avec `show_viewport_immediate`. eframe exécute une passe egui séparée
avec le `ViewportId` du poste. Quand AccessKit est actif, egui produit
un `TreeUpdate` pour cette passe et eframe le remet au `State` egui-winit
de la fenêtre. Le viewport différé exécuterait son callback via
`run_ui_and_paint`, avec la même frontière de publication. La passe
principale produit son propre arbre.

Dans eframe 0.37.0, `init_run_state` appelait `State::init_accesskit`
pour la fenêtre principale. `Viewport::initialize_window`, utilisé pour
les fenêtres immédiates et différées, laissait le champ `accesskit` du
`State` enfant vide. `handle_platform_output` transmet une mise à jour
uniquement si cet adaptateur existe. Sur macOS, `accesskit_winit` relie
l’adaptateur à la vue AppKit de la fenêtre correspondante. Les contrôles
système provenaient d’AppKit, tandis que l’arbre egui du poste s’arrêtait
à la frontière egui-winit.
Le backend WGPU corrigé initialise un adaptateur par fenêtre avant de
l’afficher et conserve le routage des actions par `WindowId`. Fermer ou
désactiver un adaptateur laisse la génération des arbres active tant
qu’un autre adaptateur l’utilise. La fenêtre immédiate continue d’utiliser
l’état et les commandes de l’atelier.
[Présentation](../../crates/sns-ui-egui/src/workbench/desktop/host_ui.rs) ·
[Intégration WGPU](../../third_party/eframe/src/native/wgpu_integration.rs) ·
[Provenance du correctif](../../third_party/eframe/README.sinesi.md)

Le harnais capture l’arbre de la fenêtre enfant et vérifie que le bouton
d’ouverture du Terminal est absent de l’arbre principal. Il utilise les
actions AccessKit pour parcourir l’accueil, le catalogue, les informations
réseau et le Terminal dans les six langues. Une frame supplémentaire,
comme dans `2bee7a3`, laisse à egui le temps de publier les contrôles d’un
nouvel écran. Le test vérifie l’identité d’une tuile de logiciel après
passage à une seule colonne.

```sh
cargo test -p sns-ui-egui --lib --locked --offline detached_desktop
cargo xtask ui
cargo build -p sns-desktop --locked --offline
swift docs/verification/j9-bureau-detache-ax.swift target/debug/sns-desktop positive
```

Sur macOS 27.2.1 (26B131) arm64, Rust 1.95.0 et Swift 6.4.2, les deux tests
du harnais passent. La suite graphique compte 148 tests réussis et deux
ignorés. Les trois comparaisons du Bureau intégré réussissent. Le parcours
natif en français passe sur le binaire debug. La sonde Swift utilise `AXUIElement`
en session graphique avec les autorisations d’accessibilité et d’envoi
d’événements. Elle exécute `AXPress` sur les contrôles du poste, installe
et ouvre le Terminal, focalise son champ et saisit `ipconfig`. L’adresse
`192.168.1.2/24` est lisible dans le Terminal puis dans le groupe
« Configuration réseau ». Le bureau republie son arbre à la réouverture.
Avec les deux postes ouverts, la fermeture de Portable B laisse l’arbre
de Poste A accessible. [Sonde Swift](j9-bureau-detache-ax.swift)

La même sonde en mode `negative`, sur l’ancien binaire debug, a observé
deux fenêtres système. Les quatre contrôles internes recherchés étaient
absents de la fenêtre du poste après trois secondes. Le SHA-256 de ce
binaire est `c120fa757f335fa67d7b3b4b637461bb16a4baa321c33c2dad07f4da3fd12ed5`.
Celui du binaire corrigé est
`09f3f4ebedec82a5ec9636772b1bc4b6451ce447ee10503250d5115136ef6111`.
La recette utilise l’API système d’accessibilité. La lecture par VoiceOver
et les essais natifs Windows et Linux restent à exercer.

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
