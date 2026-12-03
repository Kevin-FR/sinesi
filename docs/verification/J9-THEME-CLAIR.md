# Thème clair par défaut

F-UX-007 / RS-UX-THEME-J9.

L’atelier s’ouvre désormais en thème clair. Le lancement natif et la version
web demandent le thème clair; `-n` / `--native-theme` suit toujours le système,
avec repli clair quand le système ne donne pas d’information.

La palette claire Sinesi remplace les gris d’egui : fond de panneau bleu très
pâle, texte foncé, accent bleu, coins arrondis et contours visibles sur les
boutons et champs. Dans la vue Icônes, le canevas n’est plus bleu nuit en
thème clair : il devient bleu très clair avec une trame de points, les
équipements sont des cartes blanches, la sélection est bleue et les câbles
sont sarcelle foncé. Les textes d’erreur, d’avertissement et de réussite
(missions, filtre de trace, parcours incomplet) utilisent des teintes lisibles
sur fond clair. La vue Schéma garde son aspect papier.

Le thème sombre conserve ses couleurs : seules les références claires
changent.

## Références

- [Câble guidé, Icônes, thème clair](../../crates/sns-ui-egui/tests/snapshots-historique/theme-clair-j9/j9-light-cable-icons-fr.png)
- [Câble guidé, Schéma, thème clair](../../crates/sns-ui-egui/tests/snapshots-historique/theme-clair-j9/j9-light-cable-diagram-fr.png)
- Les douze références `j7-compact-light-*` ont été régénérées : panneaux et
  canevas suivent la nouvelle palette. Les références sombres sont inchangées.

Les captures de cette tranche sont conservées dans le
[jeu historique](../../crates/sns-ui-egui/tests/snapshots-historique/theme-clair-j9/SHA256SUMS).
Les références courantes suivent la [refonte de l’atelier](J9-ATELIER.md).

## Vérification

```sh
cargo test -p sns-desktop --bins --locked --offline launch_
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test student --locked --offline light_theme
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test configuration --locked --offline compact_workbench
cargo xtask ui
cargo xtask check
```

Environnement : macOS 27.2 arm64, Rust 1.95.0, egui 0.37.0/wgpu, harnais
uniquement. Aucune fenêtre native ni autre système n’a été observé pour cette
tranche.
