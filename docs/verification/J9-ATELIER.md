# Atelier de construction et de test

F-UX-002 et F-UX-003 dans RS-UX-J8, F-UX-007 dans RS-UX-THEME-J9.

Le parcours retenu est celui de l’élève qui construit un réseau puis le met à
l’épreuve. Dans l’atelier clair, le bleu profond indique l’espace actif. La
consigne est immédiatement sous les commandes de projet, et les pages sont
repérées par des pictogrammes et un trait sous l’onglet actif. En mode Tester,
les commandes de lecture, de pas à pas et d’arrêt restent ensemble. Le ping
et l’accès au Bureau du poste sélectionné sont en haut de l’inspecteur. L’espace
accordé au récit préserve la visibilité du réseau.

Les panneaux sont bleus pâles, les champs blancs et le canevas est traité comme
une feuille pointillée dans les deux vues. La palette concentre la couleur
autour des symboles. Les câbles sont sarcelle et la sélection est indiquée
par un contour bleu. Le zoom s’affiche en pourcentage et la taille minimale
des légendes facilite la lecture à faible zoom. En fenêtre
compacte, C et le bouton Câble ouvrent le canevas à l’activation, pour placer
immédiatement la première extrémité. Une désactivation efface l’extrémité en
cours et laisse l’onglet visible en place.

## Captures

- [Construire, câble guidé, Icônes](../../crates/sns-ui-egui/tests/snapshots/j9-light-cable-icons-fr.png)
- [Construire, câble guidé, Schéma](../../crates/sns-ui-egui/tests/snapshots/j9-light-cable-diagram-fr.png)
- [Tester, Icônes](../../crates/sns-ui-egui/tests/snapshots/j9-light-test-icons-fr.png)
- [Tester, Schéma](../../crates/sns-ui-egui/tests/snapshots/j9-light-test-diagram-fr.png)
- [Fenêtre compacte, Schéma, allemand](../../crates/sns-ui-egui/tests/snapshots/j7-compact-light-diagram-de.png)
- [Empreintes des quatorze références précédentes](../../crates/sns-ui-egui/tests/snapshots-historique/theme-clair-j9/SHA256SUMS)

## Commandes de recette

```sh
cargo test -p sns-ui-egui --test configuration --locked --offline compact_cable_tool
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test student --locked --offline light_theme
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test configuration --locked --offline compact_workbench
cargo xtask ui
cargo xtask check
cargo clippy -p sns-ui-egui -p sns-desktop --all-targets --features sns-ui-egui/ui-snapshots --locked --offline -- -D warnings
cargo check -p sns-web --target wasm32-unknown-unknown --locked --offline
cargo run --locked --offline -p sns-desktop -- --check-config --config fixtures/valid/configuration.json --settings fixtures/valid/preferences-v1.json -s --language fr --view icons fixtures/valid/lan.json
python3 scripts/docs.py render
python3 scripts/docs.py check
```

Le harnais vérifie les actions et l’arbre d’accessibilité d’egui. Le contrôle
graphique porte sur macOS 27.2.1 arm64 avec Rust 1.95.0 et Metal.
`cargo xtask ui` réussit avec 145 tests et deux ignorés. Les douze
captures compactes couvrent FR, EN, ES, IT, PT et DE dans les deux vues. Les
quatre captures grand format couvrent Construire et Tester en français.
Le lanceur de bureau en mode de contrôle charge le scénario de quatre
équipements et trois liaisons avec la disposition compacte.
L’observation de la fenêtre native et de son accessibilité système reste à
faire.
