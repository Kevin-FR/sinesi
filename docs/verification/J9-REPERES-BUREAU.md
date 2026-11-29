# Repères visuels du Bureau et des menus

F-OS-002 / RS-APPLICATIONS-J2 et F-UX-002 / RS-UX-J8.

Le Bureau du poste sépare les logiciels installés et les logiciels à installer.
Chaque fiche associe un pictogramme au nom et à une explication courte de son
usage, par exemple la traduction d’un nom de domaine en adresse IP pour le
serveur DNS. La grille passe de trois à deux puis à une colonne selon la place.
Les commandes visibles sont courtes. Leur nom accessible et leur infobulle
indiquent aussi le logiciel concerné. Le catalogue conserve son parcours
d’installation au clavier et ses règles de fermeture et de désinstallation.

Topologie, Échanges LAN, Tables ARP / SAT et Bureau ont chacun un pictogramme
associé à leur libellé. La simulation utilise aussi des symboles de lecture,
pause, étape et arrêt. Les libellés et descriptions sont disponibles en français,
anglais, espagnol, italien, portugais et allemand.

La référence [Bureau d’un poste neuf](../../crates/sns-ui-egui/tests/snapshots/j9-bureau-catalogue-fr.png)
montre les treize logiciels et les commandes de simulation. Les références
courantes qui contiennent ce Bureau ou les onglets communs sont concernées par
la comparaison graphique.

## Vérification

Sur macOS 27.2.1 arm64 et Rust 1.95.0, le harnais installe le Terminal
par Entrée dans les six langues. Il vérifie l’apparition de la section des
logiciels installés, l’ouverture du Terminal et l’écriture d’un dossier
dans le projet. La recette clavier à 150 % passe aussi dans les six langues
et les deux vues avec les nouveaux onglets.

```sh
cargo test -p sns-ui-egui --test lan six_language_desktops_terminal_history_and_persistent_document --locked --offline
cargo clippy -p sns-ui-egui --all-targets --features ui-snapshots --locked --offline -- -D warnings
cargo xtask ui
cargo xtask check
```

`cargo xtask ui` se termine avec 143 tests réussis, deux ignorés et zéro
échec. Clippy et les contrôles statiques et documentaires passent.

459 références de la suite active ont été actualisées avec les tests
graphiques qui rendent ces écrans. Une référence dédiée montre le catalogue
avant la première installation. Les différences ont été mesurées, puis les
états représentatifs inspectés, notamment le Bureau sombre, la navigation
compacte en thème clair et le dialogue de rapport au-dessus des échanges.
Les versions précédentes, leurs empreintes et les journaux sont conservés
sous `artifacts/qualification/catalogue-bureau-2026-11-29/`.
