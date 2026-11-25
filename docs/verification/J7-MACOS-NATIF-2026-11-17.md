# Recette native J7 sur macOS — 17 novembre 2026

Périmètre macOS de F-CFG-007, F-NFR-007, RS-PLATFORM-J7 et RS-QUALITY-J7.
Session graphique déverrouillée sur macOS 27.2 arm64 (26B123).
ZIP `artifacts/packages/j8-macos-final/Sinesi-0.1.0-macos-arm64.zip`,
SHA-256 `aa0f7aad7fd5ecff9bbab32990ecb116118f0f588269064fcc8c5855b573f796`.

## Ouverture depuis le Finder

1. Extraire le ZIP avec `ditto -x -k` dans un dossier temporaire, vérifier le
   bundle avec `codesign --verify --deep --strict` et copier la fixture
   `fixtures/valid/lan.json` sous le nom `Réseau Finder.sinesi`.
2. Démarrer ce bundle en arrière-plan avec `open -g -a` et les variables
   `SINESI_SETTINGS_PATH` et `SINESI_SESSION_DIR` pointant dans le dossier de
   recette. Le lanceur peut alors recevoir le document en isolant le profil.
3. Dans le Finder, choisir **Ouvrir avec → Autres…** sur le projet et sélectionner
   le `Sinesi.app` exact. Le sélecteur a nécessité **Toutes les applications**
   pour cette copie temporaire. **Toujours ouvrir avec** est resté décoché.
4. Vérifier que le processus fils de ce bundle a reçu le fichier Unicode
   attendu et possède une fenêtre native. Arrêter les processus de recette
   puis retirer le bundle temporaire.

Le Finder a ouvert le document dans une fenêtre Sinesi. Le binaire et le
chemin de document transmis ont été vérifiés par leur inode. Les six fichiers
d’exercice ont gardé leur empreinte au retrait du bundle. L’empreinte du
projet est `d685f8256a3341191741d3b1e1d06578b06668c453f2c06b0810d3ee79fba880`.
Le choix du gestionnaire par défaut est une preuve distincte obtenue le
16 novembre avec le [bundle de référence](J7-MACOS-REPRISE.md).

## Matrice clavier native à 150 %

| Langue | Icônes | Schéma |
| --- | --- | --- |
| Français | Réussi | Réussi |
| Anglais | Réussi | Réussi |
| Espagnol | Réussi | Réussi |
| Italien | Réussi | Réussi |
| Portugais | Réussi | Réussi |
| Allemand | Réussi | Réussi |

Le pilote relit le profil effectif, vérifie le focus accessible, ajoute un
portable au clavier et relit le projet après Commande+S. Il lance la
simulation avec F3, envoie le ping, filtre les Échanges et vérifie
`icmp.echo.reply` dans le tableau. Le texte saisi dans le filtre ne valide
pas cette assertion. La simulation laisse intacts les octets du projet
enregistré. Les douze projets ont été relus après retrait des bundles.

Premiers essais via le [script de recette](../../packaging/smoke-macos.sh) sur
le ZIP final. L’option `--keyboard` seule sélectionne toute la matrice. Des cas
`langue/vue` peuvent être indiqués pour reprendre une sélection.

```sh
zip="$PWD/artifacts/packages/j8-macos-final/Sinesi-0.1.0-macos-arm64.zip"
work=$(mktemp -d)
/usr/bin/caffeinate -di sh packaging/smoke-macos.sh "$zip" "$work/receipt" --keyboard
work=$(mktemp -d)
/usr/bin/caffeinate -di sh packaging/smoke-macos.sh "$zip" "$work/receipt" --keyboard \
  en/icons en/diagram es/icons es/diagram it/icons it/diagram \
  pt/icons pt/diagram de/icons de/diagram
```

Deux changements de premier plan ont interrompu ces essais après les deux cas
français puis après `en/icons`. Le pilote a arrêté l’envoi de touches à
chaque perte de focus. Les neuf autres cas ont ensuite été exécutés un par un,
chacun dans un nouveau dossier, avec le pilote compilé pour macOS 13 et
`caffeinate -di` pendant la série.

```sh
work=$(mktemp -d)
ditto -x -k "$zip" "$work"
swiftc -target arm64-apple-macos13.0 -parse-as-library \
  packaging/macos/SmokeAssociation.swift packaging/macos/SmokeKeyboard.swift \
  -o "$work/smoke-association"
/usr/bin/caffeinate -di sh -s -- "$work" <<'SH'
set -e
work=$1
for case in en/diagram es/icons es/diagram it/icons it/diagram pt/icons pt/diagram de/icons de/diagram; do
    exercise=$(mktemp -d "$work/exercice.XXXXXX")
    "$work/smoke-association" "$work/Sinesi.app" "Réseau de classe.sinesi" "$exercise" \
      --keyboard "$case"
done
SH
```

Journaux locaux dans `artifacts/qualification/j7-macos-2026-11-17/`.
`finder.log` trace le retrait et les empreintes. `matrix.log` associe les
douze cas réussis à leurs journaux d’origine. Les validations Windows et
Linux restent reportées à la demande de l’utilisateur.
