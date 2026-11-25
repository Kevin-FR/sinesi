# F-DOC-005 · Export SVG historique retiré

Tranche du 24 novembre 2026, lot RS-REPORTING-J9. Filius 2.x a retiré son
export SVG (`_archive/filius-master/Changelog.md`, ligne 149, « Remove svg
export »). Sinesi suit ce retrait : l'image du réseau sort en **PNG**
(F-DOC-003) ou dans le **rapport PDF** (F-DOC-004). La réintroduction d'un
SVG reste une évolution optionnelle, non livrée.

## Ce qui change

- La [matrice de fidélité](../agnostique/FIDELITE.md#exports-dimage) porte
  une ligne « Exports d'image » qui distingue l'export SVG retiré des exports
  PNG et PDF actifs.
- Les sélecteurs de destination lisent leur titre, filtre, extension et nom
  proposé dans une seule table, `Format::dialog`
  (`crates/sns-ui-egui/src/workbench/export_ui.rs`), pour l'atelier natif
  comme pour le navigateur. Les deux chemins dupliquaient ces valeurs.
- Le test `document_exports_offer_png_and_pdf_but_no_svg`
  (`crates/sns-ui-egui/src/workbench/file_export.rs`) parcourt tous les
  formats d'export. Il échoue si un titre, un filtre, une extension ou un nom
  de fichier propose du SVG, ou si l'image sort ailleurs qu'en PNG/PDF.

Les SVG embarqués restent des **entrées** de rendu (icônes et symboles
fournis, lus par resvg) : ils ne sont pas un format de sortie.

## Commandes exécutées

macOS 27.2 arm64 (26B123), Rust 1.95.0. Journal :
[f-doc-005-macos.log](f-doc-005-macos.log).

```sh
cargo test -p sns-ui-egui --lib --locked --offline
cargo clippy -p sns-ui-egui --all-targets --locked --offline -- -D warnings
cargo check -p sns-ui-egui --target wasm32-unknown-unknown --locked --offline
cargo xtask layers
python3 scripts/check_manifest.py write docs/verification/f-doc-005-source-macos.json
```

Résultat : 35 tests réussis, 1 ignoré ; Clippy sans avertissement ; cible
wasm32 compilée ; couches conformes. Révision des sources :
`sha256:c724dae76bed4e9a4a8787d23ed3cdc40859854fa52a5fc5039e73b2de2df88e`.

## Portée

Preuve locale de harnais sur macOS. Aucune capture n'est ajoutée : le texte
visible des fenêtres d'export ne change pas.
