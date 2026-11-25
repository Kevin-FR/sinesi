# J8 — extensions pédagogiques

F-EXT-001 à F-EXT-004 et F-EXT-006 dans RS-EXTENSIONS-J8.
Environnement de recette du 16 novembre 2026. macOS 27.2 arm64 (26B123),
Rust 1.95.0, Metal pour les captures. Base `1255a1a` et fichiers de la
tranche référencés par le lot.

| Parcours | Preuve |
| --- | --- |
| Atelier Expert | Le harnais sélectionne le modèle écho, saisit une instruction invalide et vérifie le diagnostic traduit `handler.sns:2`. Il corrige le fichier, compile, ouvre le bureau, installe, relit la capacité TCP simulée affichée et active l’extension. La version erronée ne rejoint pas le projet. [Test](../../crates/sns-ui-egui/tests/extensions.rs) · [Capture inspectée](../../crates/sns-ui-egui/tests/snapshots/j8-extensions-diagnostic.png) |
| TCP et sauvegarde | L’éditeur intègre deux sources, le moteur répond au client TCP générique puis sauvegarde un fichier `.sinesi`. Une nouvelle instance recharge l’installation inactive. Elle refuse le démarrage avant activation, répond après activation puis permet désactivation, désinstallation et suppression réversible. [Test](../../crates/sns-topology/tests/extensions.rs) |
| CLI, HTTP et rejeu | Deux processus `sinesi` exécutent puis rejouent le scénario client, serveur et page. La réponse écho transformée arrive par TCP. La page combine un fichier du VFS et du HTML produit par l’extension. Les traces JSONL sont identiques. [Scénario](../../fixtures/valid/extension-scenario.json) · [Test](../../crates/sns-cli/tests/extensions.rs) |
| Capacités, version et quotas | Le moteur refuse une API différente, une lecture sans capacité, un chemin sortant et une instruction réseau hôte. Un saut cyclique et une sortie au-delà de la mémoire déclarée arrêtent leur installation et libèrent son port. Un serveur standard répond ensuite sur ce port. [Test](../../crates/sns-topology/tests/extensions.rs) |
| Contrats | Le test contrôle le manifeste, les enveloppes d’installation et d’activation, les faits et le checkpoint produit. Le checkpoint restauré reproduit la trace. [Schémas](../../contracts/README.md#extensions-j8) |

```sh
cargo xtask ci
cargo test -p sns-ui-egui --features ui-snapshots --test extensions --locked --offline
cargo xtask ui
```

R-EXT est exercée entre projets et processus indépendants sur ce Mac. La
réouverture sur une autre machine est reportée. L’image vient du harnais egui
avec Metal. Le périmètre d’API et le choix du langage pédagogique sont décrits
dans le [profil J8](../agnostique/EXTENSIONS_J8.md) et la
[décision D-017](../rust/decisions/D-017-extensions-j8.md).

Le même scénario est exécuté et rejoué par le binaire de livraison avec
`sandbox-exec -p '(version 1) (allow default) (deny network*)'`. Le fichier
JSONL de chaque processus donne le SHA-256
`b291df0a3b20e4800cc253e4cc67c45b56fc6fd73a5acdaf2a809da08e64b842`.
[Construction et recette du ZIP](J7-MACOS-REPRISE.md)

La revue des captures compare les 36 références Expert modifiées. Les écarts
sont dans la barre qui reçoit **Extensions…**. Une nouvelle capture montre
le diagnostic dans l’éditeur.


## Projet à transférer pour R-EXT

Le test d’intégration peut enregistrer son projet portable après avoir vérifié
la compilation, l’installation, la réouverture et le rejeu.

```sh
mkdir -p artifacts/qualification/r-ext-macos
SNS_RECORD_J8_EXTENSION_PROJECT="$PWD/artifacts/qualification/r-ext-macos/Écho de la classe.sinesi" \
  cargo test -p sns-topology --test extensions --locked --offline
shasum -a 256 "artifacts/qualification/r-ext-macos/Écho de la classe.sinesi"
```

Les deux tests passent. L’empreinte du projet d’exercice est
`6b9c9689e4c2dc9aaa9b189bbf7376a3db80960f2826ce7777c4800323a31133`.
Sur le Mac de développement, le CLI du ZIP valide la copie dans un dossier
temporaire avec le réseau interdit. LaunchServices transmet cette copie à la
fenêtre du ZIP. Les octets restent identiques.

Le dossier de transfert réunit ce projet, le ZIP macOS arm64, leurs empreintes
et la [recette du Mac de réception](R-EXT-TRANSFERT-MACOS.md). La réception
vérifie le démarrage refusé avant activation, l’écho via TCP et le retour à
l’état inactif après réouverture d’une copie enregistrée alors que le serveur
était actif. Le passage sur une autre machine reste ouvert.


L’archive de transfert est `artifacts/qualification/r-ext-macos/R-EXT-transfert-macOS-arm64.zip`
(SHA-256 `be721a28902791949b9bd45dc139c8e6161e2c692fee8e0e036066e0be5efed5`).
Le contrôle local du 17 novembre a extrait l’archive dans un dossier temporaire
avec `ditto -x -k`, vérifié les deux empreintes avec `shasum -a 256 -c SHA256SUMS`
et vérifié la signature du bundle avec `codesign --verify --deep --strict`.
Le CLI livré a validé la copie du projet puis exécuté trois scénarios créés
à partir de cette copie, sous interdiction réseau. Chaque scénario s’exécute
dans un nouveau processus.

```sh
sandbox-exec -p '(version 1) (allow default) (deny network*)' \
  Sinesi.app/Contents/MacOS/sinesi run active.json --until-us 900000 --trace active.jsonl
```

`inactive.json` et `reopened.json` demandent directement le démarrage du
serveur et renvoient `extension.inactive`. `active.json` effectue l’activation
explicite, démarre le serveur puis échange `Bonjour` et `Bonjour!`. La trace
contient `extension.event`. Le projet copié est inchangé. Les scénarios et
la trace de ce contrôle local sont conservés sous
`artifacts/qualification/r-ext-macos/transfer-local/`. Ces résultats
couvrent le lot à transférer sur le Mac de développement.
