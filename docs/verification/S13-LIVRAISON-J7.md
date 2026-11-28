# S13 — Verdict de livraison J7

Revue locale du 22 novembre 2026 sur macOS arm64. J7 reste ouvert. Les
registres comptent 20 exigences vérifiées sur 22.

| Exigence et lot | Décision de revue | Preuve à joindre à la fermeture |
| --- | --- | --- |
| F-CFG-007 et RS-PLATFORM-J7 | L’association Finder est observée sur le ZIP macOS documenté. L’association GIO est observée sous X11 sur les deux paquets Debian identifiés. L’ouverture effective reste à établir sur Windows x64. | S09, ouverture depuis l’Explorateur avec paquet et processus identifiés. S10, retrait du même paquet avec empreintes des fichiers utilisateur avant et après. |
| F-NFR-007 et RS-QUALITY-J7 | Le parcours Mac natif et la matrice X11 sont documentés. La lecture sous CrossOver renseigne les formats. La matrice exige le clavier, la sauvegarde et le ping dans la session Windows. | S10, séquence native à 150 % dans les six langues et deux représentations sur le paquet S09. |

La [matrice S11](S11-MATRICE-LIVRAISON.md) précise les architectures, les
empreintes et la portée des journaux. Les changements depuis ces paquets
touchent les chemins de sélection et de sauvegarde. Une recette menée sur un
paquet reste attachée à son empreinte.

## Fabrication automatisée du 28 novembre

Sur la révision `ee685395f410`, GitHub Actions fabrique le paquet Debian
amd64 et l’installateur Windows x64 MSVC. Les jobs installent et retirent le
paquet dans leur environnement de test. Sous Windows, les douze profils de
démarrage passent, le shell ouvre le projet par son association et le retrait
préserve les onze fichiers de recette. Les deux paquets sont joints au run.
La suite clavier Windows interactive reste dans S10. La recette depuis
l’Explorateur reste dans S09.
[Debian amd64](https://github.com/Kevin-FR/sinesi/actions/runs/46160877441/job/141027682704) ·
[Windows x64](https://github.com/Kevin-FR/sinesi/actions/runs/46160877441/job/141027682999)

Sous Xcode 16.4, `lipo -verify_arch` lit les arguments restants comme des
architectures. Le chemin du binaire doit précéder cette option.
Le fabricant et le script de contrôle appliquent cet ordre. Sur le Mac
local, le ZIP issu des binaires de développement passe les douze
démarrages automatisés, les contrôles de signature et le retrait.
[Fabrication sous Xcode 16.4](https://github.com/Kevin-FR/sinesi/actions/runs/46160877441/job/141027682924) ·
[Contrôle sous Xcode 16.4](https://github.com/Kevin-FR/sinesi/actions/runs/46162115437/job/141031504424)

## Recettes portant sur le document

- R-IMPORT rapproche 18 exemples et deux fixtures des propriétés reconnues
  et des pertes signalées. Les traces d’import et les pièces inactives des
  logiciels personnalisés restent explicites. [Corpus S03](S03-CORPUS-FILIUS.md)
- R-REPRISE conserve la révision et écarte le résultat d’un fichier périmé.
  Le suffixe après checkpoint correspond au rejeu. [S07](S07-REPRISE-DOCUMENT-EXECUTION.md)
- R-RAPPORT rapproche le schéma, le document PDF et l’échange reçu de la
  trace JSONL/CSV. Le texte du rapport et ses ruptures de page ont été
  inspectés. [S06](S06-RAPPORT-EXERCICE-WEB.md)

La qualification S09/S10 est hors du périmètre de cette exécution.

La révision de travail ajoute une preuve à 150 % pour le parcours de
classe, avec la sélection au clavier d’un échange et le retour du focus
après export PDF. Cette preuve est exécutée dans le harnais egui sur
macOS. [T03](T03-CLAVIER-CLASSE.md)

## Paquet de contrôle initial

Le paquet local de contrôle arm64 a été construit depuis `target/debug`
avec signature d’essai. SHA-256
`7f99b4c0892a71254f9b5c5dd54a383604ca274e2fc5328df40d5e6090b85163`.
Le mode sans fenêtre confirme la déclaration `.sinesi`, les douze
configurations de démarrage, la sauvegarde, le ping, le checkpoint, le
rejeu et les PNG. Les fichiers de l’exercice gardent leurs empreintes
après retrait du bundle temporaire.

Le lancement de la recette graphique `--keyboard fr/diagram` s’est
arrêté avec `lockedSession`. La session graphique de ce Mac était
verrouillée. À cette étape, la preuve Finder et clavier natif portait
sur le paquet du 17 novembre.

```sh
python3 packaging/build.py --bin-dir target/debug --output "$stage/packages"
shasum -a 256 "$stage"/packages/Sinesi-*-macos-*.zip
sh packaging/smoke-macos.sh "$stage"/packages/Sinesi-*-macos-*.zip "$stage/execution" --keyboard fr/diagram
sh packaging/smoke-macos.sh "$stage"/packages/Sinesi-*-macos-*.zip "$stage/headless"
```

[Contrôle de démarrage et de retrait](s13-paquet-courant-macos.log)

## Paquet de contrôle après la correction des checkpoints

Le nouveau ZIP arm64 signé pour essai a pour SHA-256
`0e42b0db0f7b2e3bbaa39ae0f522eb520b0685560a0701e0533adcfbd1297799`.
La copie locale est dans `artifacts/packages/s13-r-compat-macos/`, avec
son fichier d’empreinte. Les douze démarrages, la sauvegarde, le ping,
le checkpoint, le rejeu, les PNG et les empreintes après retrait passent.
Le CLI extrait de ce ZIP réussit aussi les 247 comparaisons R-COMPAT-01.

```sh
cargo build -p sns-desktop -p sns-cli --locked --offline
python3 packaging/build.py --bin-dir target/debug --output "$stage/packages"
shasum -a 256 "$stage"/packages/Sinesi-*-macos-*.zip
sh packaging/smoke-macos.sh "$stage"/packages/Sinesi-*-macos-*.zip "$stage/headless"
```

[Journal du paquet corrigé](s13-paquet-compat-macos.log) · [Recette R-COMPAT-01](S25-S28-COMMUTATION.md#r-compat-01--comparaison-du-corpus-historique) ·
[Inventaire source](s28-r-compat-01-source.json)

## Clavier natif du 22 novembre 2026

La recette a utilisé ce même ZIP sur une session déverrouillée de
macOS 27.2 arm64 (26B123). La vérification du profil et le parcours
clavier à 150 % passent dans les douze combinaisons.

| Langue | Icônes | Schéma |
| --- | --- | --- |
| Français | Réussi | Réussi |
| Anglais | Réussi | Réussi |
| Espagnol | Réussi | Réussi |
| Italien | Réussi | Réussi |
| Portugais | Réussi | Réussi |
| Allemand | Réussi | Réussi |

LaunchServices remet le chemin Unicode à une fenêtre native du bundle
exact. Le pilote confirme le focus accessible, ajoute un portable et
relit le fichier après Commande+S. F3 lance la simulation et le fait
`icmp.echo.reply` est présent dans le tableau Échanges. Les liaisons et les
octets enregistrés sont préservés par la simulation. Les douze copies de
projet ont été relues avec cinq équipements chacune après le retrait du
bundle temporaire. Leurs empreintes concordent.

```sh
zip="$PWD/artifacts/packages/s13-r-compat-macos/Sinesi-0.1.0-macos-arm64.zip"
stage=$(mktemp -d)
/usr/bin/caffeinate -di sh packaging/smoke-macos.sh "$zip" "$stage/keyboard" --keyboard
```

[Journal clavier natif](s13-clavier-natif-macos.log)

## Finder sur le paquet courant

Le Finder a sélectionné `Réseau Finder.sinesi`, une copie de la fixture LAN.
Dans **Ouvrir avec → Autres…**, le sélecteur affiche le `Sinesi.app` exact
du paquet. Le filtre **Applications recommandées** le laisse grisé. Le choix
par défaut de cette session pointe vers la copie `artifacts/packages/1255a1a/`.
La qualification Finder sur le paquet courant reste ouverte. Le sélecteur de
recette est prêt pour un choix ponctuel avec **Toutes les applications**.

L’empreinte de la copie du projet est intacte. La tentative de liaison
locale à ce fichier a été retirée et le gestionnaire du fichier témoin a
gardé le même chemin. La remise du document Unicode au bundle courant par
LaunchServices est vérifiée séparément dans les douze cas clavier ci-dessus.
