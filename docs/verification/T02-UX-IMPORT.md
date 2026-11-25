# T02 — Attente et erreur dans l’explorateur

F-FS-003 et F-NFR-005 / RS-FILESYSTEM-J2. macOS 27.2 arm64, Rust 1.95.0,
Metal. Harnais egui à 150 %, six langues et vues Icônes/Schéma.

La fenêtre indique le poste et l’attente indique le dossier capturé. Le
bouton d’import est indisponible jusqu’au retour de la sélection. La
ligne d’état se replie quand la largeur du panneau l’exige. Une erreur
de lecture s’affiche en haut de l’atelier. Le bouton redevient disponible
et la saisie du chemin virtuel conserve le focus.

Les références ciblent la langue française en vue Schéma. Le test vérifie
les douze combinaisons par l’arbre d’accessibilité. La capture d’erreur est
prise après la stabilisation du panneau et montre le focus du champ.

```sh
cargo test -p sns-ui-egui --lib host_file_import_wait_and_failure --locked --offline
```

[Attente](../../crates/sns-ui-egui/tests/snapshots/host-file-import-pending.png) ·
[Erreur et focus](../../crates/sns-ui-egui/tests/snapshots/host-file-import-failed.png) ·
[Exécution graphique ciblée](t02-reference-macos.log)
