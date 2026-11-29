# Fenêtres et texte à haute densité sous Windows

F-CFG-003 et RS-PLATFORM-J7. La recette du 29 novembre ouvre un profil à
150 %. Sur l’écran Windows de la capture, une partie de la barre de
commandes déborde de la fenêtre visible.

eframe combine la densité native et le zoom de l’interface. Le réglage de
taille de la fenêtre pouvait aussi redemander des dimensions supérieures à
l’espace d’origine après la création de la fenêtre. Le bureau Windows laisse
désormais le système maximiser une fenêtre dont la taille préférée dépasserait
le moniteur. L’affichage limite temporairement le zoom à ce que la surface
visible peut contenir et reprend la valeur demandée dès qu’elle tient. Les
onglets de page reviennent à la ligne sur une surface étroite. Les réglages
persistés et le zoom du réseau restent indépendants de cet ajustement.
[Comportement et critères](../agnostique/AFFICHAGE_J7.md)

## Contrôles

```sh
SNS_WINDOWS_DPI_CAPTURE=/tmp/sinesi-windows-dpi-harness.png env -u UPDATE_SNAPSHOTS \
    cargo test -p sns-ui-egui --lib --features ui-snapshots windows_display_tests --locked --offline
cargo xtask ui
```

Le harnais egui injecte des densités natives de 150 % et 200 %. Il vérifie
les six langues et les deux vues, l’accès aux préférences avec Tab et
Entrée, la maximisation à l’ouverture si nécessaire, le retour à 150 % sur
une grande surface et la relation entre zoom et taille de fenêtre. Les
deux tests passent sur macOS arm64 avec Metal. La capture compacte a été
inspectée. Elle montre les commandes, les onglets et le focus sans découpe
dans la largeur fournie au harnais. Image locale
`artifacts/qualification/recette-j9-2026-11-28.xlUteE/windows-x64/sinesi-affichage-dpi-harnais.png`.
La suite complète `cargo xtask ui` réussit sur cet hôte avec les références
graphiques existantes. `cargo test -p sns-desktop --locked --offline
--no-fail-fast` réussit les onze tests de lancement et de configuration.
Le contrôle général `cargo xtask ci` a validé les contrôles statiques et
Clippy. Son parcours d’ensemble a été arrêté après 295 tests réussis, sept
ignorés et zéro échec observé, une fois les suites ciblées terminées. Journal
local `windows-portable-affichage-ci-macos.log` dans le même dossier de preuve.

Le profil neuf utilise 100 %. Pour vérifier 150 % réellement affichés après
adaptation, le client doit offrir au moins 960 × 660 unités logiques système.
Le contrôle de configuration indique la valeur du profil, y compris lorsque
le rendu limite temporairement l’agrandissement.

La capture utilisateur et les journaux Windows concernent le paquet installé
avant la correction. Le rendu de l’exécutable portable corrigé reste à
observer dans une session graphique Windows. [Recette du paquet livré](RECETTE-NATIVE-J9-2026-11-28.md)
