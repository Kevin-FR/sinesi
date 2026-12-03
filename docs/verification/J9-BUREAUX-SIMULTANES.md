# Bureaux simultanés

F-OS-001 dans RS-APPLICATIONS-J2. L’atelier associe chaque fenêtre à
l’identifiant du poste. Chaque fenêtre conserve l’écran du poste et
envoie les commandes aux logiciels de cet hôte. Un nouveau clic sur
le poste ramène sa fenêtre au premier plan. Fermer un bureau laisse les
autres ouverts. Quitter Tester ferme les bureaux de cette exécution.

## Vérification

```sh
cargo test -p sns-ui-egui --lib --locked --offline detached_desktops
cargo test -p sns-ui-egui --features ui-snapshots --test host_desktop --locked --offline
cargo clippy -p sns-ui-egui --all-targets --features ui-snapshots --locked --offline -- -D warnings
cargo check -p sns-web --target wasm32-unknown-unknown --locked --offline
cargo build -p sns-desktop --locked --offline
cargo xtask check
python3 scripts/docs.py render
python3 scripts/docs.py check
```

Le test des fenêtres simule une intégration graphique. Il contrôle la
présence de deux fenêtres secondaires distinctes, la réutilisation de leur
identité et le traitement d’une fermeture pendant la simulation. Le harnais
ouvre deux bureaux dans l’atelier en grand format et en compact. Il vérifie
que fermer un poste conserve la sortie du Terminal de l’autre et compare
les trois captures existantes.

Le binaire a été recompilé sur macOS 27.2.1 arm64 avec Rust 1.95.0.
La session macOS verrouillée a empêché la manipulation côte à côte des
deux fenêtres système. Ce parcours reste à exercer en session native.
La limite d’accessibilité de la fenêtre secondaire est documentée avec la
[recette précédente](J9-BUREAU-DETACHE.md).
