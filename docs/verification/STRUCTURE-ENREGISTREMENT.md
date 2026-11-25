# Qualification de l’enregistrement hors frame

Le 20 novembre 2026, la suite du refactor d’ouverture traite l’enregistrement
du projet : F-PROJ-001, RS-PROJECTS-J1 et RS-PROJECTS-J7, avec la protection
des destinations de préférences et de reprise F-PROJ-003/006. Les statuts et
preuves historiques restent conservés dans les registres.

`workbench/document_save.rs` possède la sélection asynchrone, l’écriture
atomique et son acquittement. Le sélecteur fournit seulement un chemin au
même traitement que `begin_project_save_to`. Le contenu figé passe à
`sns_project::save_project` dans un worker borné; le rendu affiche un état
d’attente traduit dans les six langues. Le reçu vérifie époque, mode et
révision avant de modifier le chemin courant, de marquer le document
enregistré ou de poursuivre Nouveau/Fermer. La destination reste réservée
aux exports et aux préférences jusqu’au retour du worker.

L’annulation et les erreurs conservent les modifications et la confirmation
en attente. Une sélection périmée n’écrit rien. Si une révision change après
le départ de l’écriture, le fichier peut contenir l’instantané capturé, mais
son reçu ne marque jamais la nouvelle révision enregistrée. Les appels
programmatiques gardent `save_project_to` et une attente explicite, hors
frame, sur cette même opération.

Environnement : macOS 27.2 arm64, Rust 1.95.0, egui 0.37.0/wgpu Metal.

| Vérification | Résultat |
| --- | --- |
| `cargo check -p sns-ui-egui --locked --offline` | Réussi. |
| `cargo test -p sns-ui-egui --lib document_save --locked --offline` | 7 tests : attente avec frame rendue, annulation, chemin choisi/injecté, écriture atomique et erreur, sélection périmée, réservation et reçu périmé, remplacement/fermeture après écriture, destination protégée et bouton de confirmation. [Journal](structure-document-save-tests.log). |
| `cargo test -p sns-ui-egui --test lan enlarged_keyboard_only --locked --offline` | Un test, douze combinaisons FR EN ES IT PT DE × Icônes/Schéma à 150 %, avec enregistrement, réouverture et ping. L’attente du worker est explicite dans le harnais. [Journal](structure-document-save-keyboard.log). |
| `cargo build -p sns-desktop --locked --offline` | Réussi; binaire utilisé pour la manipulation native ci-dessous. [Journal](structure-document-save-build.log). |
| `cargo xtask ci` | Réussi : contrôles statiques, couches, Clippy sans avertissement, workspace (337 tests passés, dont les processus enfants; 9 ignorés), quatre preuves PNG décodées. [Journal](structure-document-save-ci.log). |
| `cargo xtask ui` après actualisation ciblée ci-dessous | Réussi : 106 tests passés, 2 ignorés, harnais et références rendues sur Metal. [Journal final](structure-document-save-ui.log). |
| `target/debug/sinesi validate docs/verification/structure-document-save-native.sinesi` | Le CLI local valide le projet obtenu par la recette native. [Journal](structure-document-save-native-validation.log). |
| `UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test extensions author_reads_a_localized_source_error_then_installs_and_activates_the_repair --locked --offline` | Actualisation ciblée du diagnostic d’extensions après revue des libellés existants; test réussi. [Journal](structure-document-save-reference-update.log). |
| `python3 scripts/docs.py render` puis `python3 scripts/docs.py check` et `python3 scripts/check_manifest.py check docs/verification/structure-document-save-code-manifest.json` | Registres, vues et inventaire source contrôlés. [Journal](structure-document-save-docs.log). |

## Manipulation native sur ce Mac

Un bundle temporaire est construit à partir de `target/debug`, avec profil et
session isolés. Pour le pilotage par accessibilité, son entrée temporaire est
`sns-desktop`, son identité `fr.sinesi.qualification-save`, et il est signé
localement. Cela vérifie les dialogues du binaire courant; le lanceur du ZIP
de livraison n’est pas requalifié par cette manipulation.

Depuis le projet initial à quatre équipements : ajouter Portable 5, ouvrir
Enregistrer sous et annuler le panneau natif. Le projet est conservé. Refaire
Enregistrer sous dans un dossier temporaire, avec le nom
`Réseau asynchrone.sinesi`; retour à l’atelier. Ajouter Portable 6 et utiliser
Commande+S. Ajouter Portable 7, choisir Nouveau puis Enregistrer et continuer :
le nouveau projet vide est visible et le fichier écrit conserve les sept
équipements. Le [reçu](structure-document-save-native.json) donne l’empreinte
du [projet obtenu](structure-document-save-native.sinesi).

Commande+W et Commande+Q n’ont pas produit de fermeture observable dans ce
bundle temporaire. La fermeture après enregistrement est vérifiée par le
harnais, sans nouvelle qualification native de fermeture dans cette tranche.

## Limites et suite

Une nouvelle référence rendue `j7-project-save-pending.png` couvre le fond,
le spinner et le texte d’attente. Elle a été créée par le test ciblé avec
`UPDATE_SNAPSHOTS=1` puis inspectée visuellement.

Le premier `cargo xtask ui` révèle une référence d’extensions antérieure aux
libellés présents dans le catalogue à la reprise. Ce
[premier journal](structure-document-save-ui-initial.log) conserve l’échec.
L’image courante est
actualisée par le seul test ciblé ci-dessus : « Serveur echo personnalisé »,
« Compiler et ajouter au projet » et texte d’aide à la taille normale. Les
différences sont inspectées : diagnostic lisible, disposition et topologie
conservées. L’[ancienne image](j8-extensions-diagnostic-before-labels.png)
reste identique à son empreinte initiale
`00ad1fe0908e4d181ecf0ec06b0c3ad35c36ae214a07f0ce584c2b6d2c089087`.
L’image courante a l’empreinte
`2d4909ca01a5898c5c1cfce2a25924556f2bb4a6d6743342370fbf8275740aa2`.
Les autres références préexistantes ne sont pas régénérées pour cette tranche.
Le [manifeste avant actualisation](structure-document-save-before-reference-manifest.json)
conserve l’inventaire utilisé par `cargo xtask ci`; le code Rust ne change pas
pendant cette actualisation de référence. Seul
`crates/sns-ui-egui/tests/snapshots/j8-extensions-diagnostic.png` diffère de
l’[inventaire final](structure-document-save-code-manifest.json).

Les prochains sélecteurs à extraire concernent les exports de fichiers encore
synchrones et les applications simulées indiqués dans le guide. Aucun test
Windows ou Linux n’est lancé. Aucun ZIP de livraison n’est reconstruit ici.
R-EXT exige toujours un autre Mac pour prouver le transfert du projet,
l’ouverture inactive, l’écho après activation explicite, puis la réouverture
inactive après enregistrement pendant l’exécution; voir la
[recette du Mac de réception](R-EXT-TRANSFERT-MACOS.md).
