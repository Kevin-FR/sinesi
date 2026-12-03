# Copie locale d’eframe 0.37.0

Les sources, les données, le manifeste Cargo normalisé, le manifeste original,
le README et les métadonnées VCS viennent de la distribution `eframe` 0.37.0
de crates.io. Le SHA-256 de l’archive est
`9c5642501a65ca657d05f00c643a5c14ff2346cb3818032bfe23d58e1f8e5f84`.
Cargo indique le commit amont `3c6eb8261c3293ad9c7ea1ed58487e038860ebef`
et le chemin `crates/eframe`. Les deux licences proviennent de ce commit.
[Distribution](https://crates.io/crates/eframe/0.37.0) ·
[Source amont](https://github.com/emilk/egui/tree/3c6eb8261c3293ad9c7ea1ed58487e038860ebef/crates/eframe)

Le patch de Sinesi est limité à `src/native/wgpu_integration.rs`. L’intégration
WGPU amont installe l’adaptateur AccessKit sur le `State` winit de la fenêtre
racine. Les fenêtres filles, immédiates ou différées, créent leur propre
`State` sans adaptateur. Leurs passes egui produisent un arbre distinct quand
AccessKit est actif, et `handle_platform_output` transmet cet arbre seulement
si le `State` possède son adaptateur. Sur macOS, cet adaptateur relie l’arbre à
la vue AppKit de la fenêtre correspondante.

Le correctif initialise l’adaptateur de chaque fenêtre fille avant le premier
affichage. Les requêtes AccessKit empruntent la boucle winit existante et
retrouvent le `State` par l’identifiant de la fenêtre. La génération des arbres
reste active tant qu’au moins un adaptateur en a besoin. L’initialisation de
la fenêtre racine, le chemin Glow et le rendu web suivent leurs intégrations
amont.

Le workspace utilise cette copie via `[patch.crates-io]`. Lors d’une mise à jour
d’eframe, vérifier la création des adaptateurs filles et l’activation partagée
dans la version amont, puis rejouer la [recette du bureau détaché](../../docs/verification/J9-BUREAU-DETACHE.md).
