# S01, S02 et T01 — Import de fichier dans un poste simulé

F-FS-001/003/005 et RS-FILESYSTEM-J2. Mac Apple Silicon, macOS 27.2 (26B123), Rust 1.95.0. La recette réutilise le LAN à trois hôtes, avec l’explorateur et l’afficheur d’images déjà installés sur Poste A et Portable B.

## Chemin d’import et propriétaires

1. Le bouton de l’explorateur capture identifiants du poste et de l’application, chemin virtuel, époque, génération et révision de simulation. Le sélecteur asynchrone fournit le chemin local. Les tests injectent ce chemin au même point.
2. Le fil d’import reçoit ce chemin et le dossier virtuel capturé. Il lit au plus 1 Mio + 1 octet, identifie le type d’après le contenu et prépare `FileCommand::Write` avec `overwrite: false`.
3. Le workbench contrôle l’exécution et l’explorateur avant de passer le résultat au worker moteur. Le worker applique la commande VFS et l’éditeur synchronise les modifications persistantes. Une réponse après arrêt/redémarrage est écartée même si les identifiants du poste et de l’application ont été conservés.

Le bouton affiche l’attente dans l’explorateur concerné avec le dossier virtuel capturé. La sélection, le traitement et l’application se lisent dans le [module d’import](../../crates/sns-ui-egui/src/workbench/desktop/file_import.rs).

## Tests sur macOS

| Commande exécutée | Résultat |
| --- | --- |
| `cargo test -p sns-ui-egui --lib host_file_import --locked --offline` | 3 tests réussis. Sélection retardée, retour de la boucle de sondage, poste initial conservé, doublon refusé par le VFS, annulation, erreur de lecture, quota et retour périmé après redémarrage. |
| `cargo test -p sns-ui-egui --lib --locked --offline` | 26 tests réussis, 1 mesure ignorée. |
| `cargo xtask layers` | Graphe des 22 membres et 12 tests de politique validés. [Journal](t01-couches-macos.log) |
| `cargo xtask ui` | 115 tests réussis, 2 ignorés et références comparées sur Metal. [Journal](s01-ui-macos.log) |
| `python3 scripts/check_i18n.py` | 989 clés vérifiées dans les six langues. |
| `cargo build -p sns-desktop --locked --offline` | Binaire utilisé dans la recette native. |

## Recette native S02

Compiler avec la commande ci-dessus, copier le binaire dans un bundle de développement signé ad hoc et lancer avec un projet de test et des chemins de préférences et de reprise temporaires. Sur une copie de [lan.json](../../fixtures/valid/lan.json), ajouter les logiciels `file_explorer` et `image_viewer` aux applications de `host-a` et `host-b`. Copier l’[image de test](../../crates/sns-ui-egui/tests/snapshots/j7-project-save-pending.png) sous le nom `Schéma du cours.png`.

1. Dans Tester → Bureau → Poste A, ouvrir l’explorateur. Lancer le sélecteur puis l’annuler. L’attente disparaît et la liste reste vide.
2. Ouvrir le sélecteur à nouveau et sélectionner `Schéma du cours.png`. Ouvrir son entrée dans l’afficheur d’images, puis utiliser le bouton de lecture de l’image. Enregistrer le projet par Commande+S.
3. Quitter puis relancer le bundle en lui passant le projet sauvegardé. Le chemin `/Schéma du cours.png` apparaît de nouveau dans l’explorateur de Poste A. Décoder les données du projet sauvé, les comparer au fichier de départ et vérifier l’absence du fichier sur Portable B.

La sélection et l’ouverture sont constatées dans la fenêtre macOS. Le reçu identifie le binaire, les données sauvegardées et l’empreinte de la source. [Afficheur macOS](s02-image-poste-a-macos.png) · [Reçu](s02-macos-resultat.json)
