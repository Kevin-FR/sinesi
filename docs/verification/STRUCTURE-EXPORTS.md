# Sélecteurs d’export hors frame

Tranche commencée le 20 novembre et qualifiée sur macOS le 21 novembre 2026.
F-OBS-008/010, F-PROJ-005 et F-SIM-007, dans RS-OBSERVATION-J2/J7,
RS-PROJECTS-J7 et RS-ENGINE-J7. Les prérequis de ces lots sont satisfaits;
leurs statuts fonctionnels restent conservés.

Les sélecteurs texte, JSONL, CSV, rapport de conversion Filius, checkpoint et
journal utilisent la sélection asynchrone de `workbench/export_ui.rs`.
`file_export.rs` possède les instantanés et l’aiguillage vers les sérialiseurs
existants. Texte et rapport sont maintenant sérialisés et écrits hors frame.
Les fichiers d’exécution proviennent toujours de `Worker::capture`; les anciens
workers d’export de `trace_ui.rs` et `runtime_ui.rs` sont retirés. Les API à chemin
explicite utilisent ces mêmes opérations et ne présentent aucun dialogue.

La sélection porte époque, révision, mode et identité d’exécution. Un retour
périmé n’écrit rien. Après départ d’une écriture, l’instantané peut être écrit,
mais son reçu périmé ne valide jamais une nouvelle exécution. Le chemin est
réservé jusqu’au reçu contre les autres exports, le projet et les préférences.
Projet courant, préférences, configuration de lancement et stockage de reprise
gardent les contrôles de destination existants. La fermeture attend la fin de
l’export. Une restauration concurrente est refusée pendant un export d’exécution.
L’annulation du sélecteur ne déclenche aucune capture et laisse une simulation
en cours continuer. PNG/PDF conservent leurs reçus d’instantané pendant l’édition.

Les limites d’écriture restent 8 Mio pour le texte et le rapport d’import,
64 Mio pour les traces structurées et fichiers d’exécution. Aucun format,
catalogue de langues, crate ou dépendance tiers n’est ajouté.

## Vérifications reproductibles

Environnement : macOS 27.2 arm64, Rust 1.95.0, egui 0.37.0/wgpu Metal.

| Commande | Résultat |
| --- | --- |
| `cargo test -p sns-ui-egui --lib file_export --locked --offline` | 6 tests réussis : chemins choisis/injectés pour les six formats dans FR EN ES IT PT DE × Icônes/Schéma, frame d’attente et annulation, simulation toujours active après annulation, sélection périmée par révision/époque/mode, destinations protégées et erreur d’écriture, réservation et reçu périmé pendant une écriture lente. Checkpoints restaurés, journaux rejoués, identifiants filtrés contrôlés. [Journal](structure-export-selectors-tests.log). |
| `cargo test -p sns-ui-egui --test lan j7_ --locked --offline` | 6 tests J7 réussis : import, reprise/export/rejeu, filtres et exports de trace, routage et présentation. [Journal](structure-export-selectors-lan.log). |
| `cargo build -p sns-desktop --locked --offline` | Réussi; binaire utilisé pour la manipulation native. [Journal](structure-export-selectors-build.log). |
| `cargo xtask ci` | Réussi : contrôles statiques, couches, Clippy sans avertissement, 343 tests passés (processus enfants compris), 9 ignorés et quatre preuves PNG décodées. [Journal](structure-export-selectors-ci.log). |
| `cargo xtask ui` | 112 tests passés, 2 ignorés; références existantes à empreintes identiques, nouvelle référence d’attente comparée sur Metal. [Journal](structure-export-selectors-ui.log). |
| `python3 scripts/docs.py render` puis `python3 scripts/docs.py check`; `python3 scripts/check_manifest.py check docs/verification/structure-export-selectors-code-manifest.json` | Registres, vues et inventaire source contrôlés. [Journal](structure-export-selectors-docs.log) · [Manifeste](structure-export-selectors-code-manifest.json). |

La nouvelle capture `j7-export-destination-pending.png` est produite par le seul
test `selection_renders_waiting_frame_and_cancellation_keeps_document_and_confirmation`
avec `--features ui-snapshots` et `UPDATE_SNAPSHOTS=1`, puis inspectée : fond
complet, spinner et texte d’attente lisibles. Aucune référence existante n’est
régénérée dans cette tranche. [Journal ciblé](structure-export-selectors-snapshot.log).

## Manipulation native macOS

Bundle temporaire construit avec `target/debug/sns-desktop`, entrée directe,
signature locale et identité `fr.sinesi.qualification-export`. Préférences et
reprise sont isolées dans un dossier temporaire. Cette manipulation qualifie
les dialogues du binaire de développement, sans requalifier le lanceur du ZIP.

1. Passer Expert puis Tester. Depuis Poste A, envoyer un ping à 192.168.1.3,
   reprendre, constater la réponse puis mettre en pause : 37 faits conservés.
2. Dans Échanges LAN, ouvrir l’export texte et annuler le panneau natif.
   La trace reste en pause avec 37 faits. Réouvrir et enregistrer le texte,
   puis JSONL et CSV, dans le dossier temporaire avec des noms contenant
   espaces et accents. Chaque panneau revient à l’atelier.
3. Dans Exécutions, enregistrer un checkpoint puis un journal dans ce même
   dossier. Le reçu « Fichier d’exécution enregistré » est visible.
4. Dans Construire, importer `fixtures/legacy/lan.fls`. Depuis son rapport,
   exporter le JSON dans le dossier temporaire. Le rapport reste affiché avec
   21 champs convertis, 1 champ non converti et 1 entrée conservée.

Le [reçu natif](structure-export-selectors-native.json) donne les six fichiers,
leurs empreintes et les contrôles. Texte, JSONL et CSV contiennent 37 lignes
d’événements; JSONL et CSV ont exactement les mêmes identifiants ordonnés.
Le rapport a l’empreinte du fichier Filius et `execution_performed = false`.

Depuis la racine du dépôt, avec le CLI local, reprendre et rejouer les fichiers
obtenus (destinations dans un dossier temporaire existant) :

```sh
target/debug/sinesi resume docs/verification/structure-export-selectors-native-checkpoint.json --until-us 3000000 --trace /tmp/export-reprise.jsonl
target/debug/sinesi replay docs/verification/structure-export-selectors-native-recording.json --trace /tmp/export-rejeu.jsonl
```

Ces commandes sont exécutées sur les copies natives dans le dossier de recette.
Les deux traces produites contiennent les mêmes 37 événements et le même hash
canonique `769d7199b33ced12c2459cb0375dc326a4a07903d9757785e8b3837071b155b0`.
La comparaison normalise seulement `run_id` en `run`, comme
`sns_engine::Engine::canonical_trace`.
[Reprise](structure-export-selectors-native-resume.log) ·
[Rejeu](structure-export-selectors-native-replay.log).

## Limites et suite

Les essais restent limités à macOS. Aucun test Windows ou Linux, aucun nouveau
ZIP de livraison. Les cas d’erreur, de concurrence et de résultat périmé sont
des injections du harnais, distinctes des six manipulations natives.
Le seul `FileDialog` synchrone restant dans le workbench concerne le choix d’un
fichier réel à importer dans un hôte simulé (`desktop/mod.rs`), prochaine tranche.
La preuve de transfert R-EXT sur un autre Mac reste ouverte et indépendante.
