# J9 · Export SVG vectoriel

F-DOC-006 · RS-SVG-J9 · [D-025](../rust/decisions/D-025-extensions-j9.md)

L’export utilise la scène figée du réseau, ses libellés, ses annotations et sa
représentation Icônes ou Schéma. Les symboles et contours de glyphes sont intégrés
au fichier et le fond peut être transparent. La destination suit le sélecteur
du bureau ou le téléchargement du navigateur. L’export garde le document et la
trace intacts.

Sur macOS 27.2.1 arm64 avec Rust 1.95.0,
`cargo test -p sns-render --test svg --locked --offline` réussit. Le test
`svg_preserves_the_annotated_scene_as_autonomous_vectors` rasterise le
SVG avec un lecteur distinct du sérialiseur, compare sa géométrie au PNG dans
les deux vues et vérifie qu’une annotation qui ressemble à du balisage produit
uniquement des tracés de glyphes. Il couvre un réseau câblé avec annotation et
un fond transparent.

Le test `selected_and_explicit_file_exports_match_in_six_languages_and_both_views`
vérifie l’identité des octets entre le sélecteur de destination injecté et
l’appel explicite de l’export, dans les six langues et les deux vues.
Les sept tests du module réussissent avec
`cargo test -p sns-ui-egui --lib file_export --locked --offline`.

Le parcours clavier à 150 % conserve le focus de l’export PDF. La comparaison
de la [référence active](../../crates/sns-ui-egui/tests/snapshots/t03-classe-clavier-rapport-fr.png)
isole l’ajout du bouton SVG et l’agrandissement de la fenêtre d’export. La
référence a été régénérée avec le seul test
`keyboard_classroom_mission_trace_and_export_restore_focus_at_150_percent`
et les deux rendus ont été inspectés.

Les tests ciblés `png_controls_and_background_exports_preserve_six_languages_two_views_and_document`
et `pdf_buttons_and_background_export_preserve_six_languages_views_and_frozen_document`
ont régénéré les 24 références actives de la même fenêtre. La comparaison
pixel à pixel dans les six langues et les deux vues situe les écarts dans
la fenêtre d’export et son ombre. Les captures historiques des rapports
de validation conservent leur rôle de preuves des versions précédentes.

Le [parcours Chromium](J9-WEB-INSTALLABLE.md) déclenche les trois téléchargements
depuis la [fenêtre d’export](j9-svg-export-chromium.png) pendant la mission hors
ligne. Le SVG fait 20 246 octets. Le fichier téléchargé a été rasterisé et
inspecté en regard du PNG. SHA-256 du document SVG
`44b81faa5ed1ad3be6bb134231e9a79a8b1f066084ba20c373520412a1b039e2`.

[Test de rendu](../../crates/sns-render/tests/svg.rs) ·
[Test de l’atelier](../../crates/sns-ui-egui/src/workbench/file_export.rs) ·
[Parcours automatisé navigateur](../../apps/sns-web/verify_workbench_chromium.mjs)
