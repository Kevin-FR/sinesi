# J7 — paquet et ouverture de projet sur macOS

Le Finder et la matrice clavier ont leur [recette du 17 novembre](J7-MACOS-NATIF-2026-11-17.md).

F-CFG-007 et F-NFR-007 restent ouvertes dans RS-PLATFORM-J7 et RS-QUALITY-J7.
Recettes du 16 novembre 2026 sur macOS 27.2 arm64 (26B123), Rust 1.95.0.
Le pilote compare le périphérique et l’inode des chemins du binaire et du
projet. LaunchServices peut écrire `/tmp` ou `/private/tmp` et livrer un nom
Unicode décomposé. Le chemin doit désigner le même fichier.

## Recettes exécutées

```sh
sh packaging/smoke-macos.sh artifacts/packages/1255a1a/Sinesi-0.1.0-macos-arm64.zip \
  /tmp/sinesi-qualification-ls --association
cargo build --release -p sns-cli -p sns-desktop --locked --offline
python3 packaging/build.py --output artifacts/packages/j8-macos-final
sh packaging/smoke-macos.sh artifacts/packages/j8-macos-final/Sinesi-0.1.0-macos-arm64.zip \
  /tmp/sinesi-qualification-j8
```

- Le paquet de la base `1255a1a` ouvre le projet Unicode dans une fenêtre
  native via LaunchServices. Les douze démarrages sans fenêtre, l’import,
  le ping, le checkpoint, le rejeu et les deux PNG réussissent. Le retrait
  du bundle conserve les onze fichiers d’exercice.
- Le pilote `--default-association` vérifie le gestionnaire par défaut
  sans modifier l’association. Il ouvre la copie temporaire du projet
  sans imposer d’application à LaunchServices. L’app de la base
  `1255a1a` reçoit le document dans une fenêtre et ses octets restent
  identiques à la fixture.
- Le ZIP de la tranche J8 est construit et signé localement. Empreinte SHA-256
  `aa0f7aad7fd5ecff9bbab32990ecb116118f0f588269064fcc8c5855b573f796`.
  Les douze démarrages et la recette sans fenêtre réussissent. Le retrait
  conserve les huit fichiers d’exercice.
- Une seconde exécution de `smoke-macos.sh` avec `--association` sur ce
  même ZIP final confirme la fenêtre native dans WindowServer et le
  retrait. Les onze fichiers d’exercice gardent leur empreinte.
- Avec `--keyboard` sur le paquet `1255a1a`, les profils français Icônes et
  Schéma et anglais Icônes ont passé le focus AX, Commande+S et la lecture de
  `icmp.echo.reply` dans le tableau. Une autre application a repris le
  premier plan pendant la matrice. Le pilote s’est arrêté avant d’envoyer
  la touche suivante.
- Le pilote courant distingue la valeur du filtre d’une réponse affichée
  dans la trace. Il est compilé pour macOS 13. La recette stricte de toute
  la matrice et l’ouverture depuis le Finder restent à confirmer dans une
  session graphique disponible. Sur le ZIP final, l’essai clavier a expiré en
  attendant le premier plan. CoreGraphics indiquait une session verrouillée
  et `loginwindow` au premier plan. Le pilote refuse désormais cette condition
  avant de créer les projets de la matrice. L’essai négatif s’arrête avec
  `lockedSession` et ne crée aucun répertoire `keyboard`.

La recette du gestionnaire par défaut utilise un bundle de qualification
déjà enregistré pour les fichiers `.sinesi` et un profil temporaire.

```sh
exercise=$(mktemp -d)
swiftc -target arm64-apple-macos13.0 -parse-as-library \
  packaging/macos/SmokeAssociation.swift packaging/macos/SmokeKeyboard.swift \
  -o "$exercise/smoke-association"
cp fixtures/valid/lan.json "$exercise/réseau de classe.sinesi"
"$exercise/smoke-association" "$PWD/artifacts/packages/1255a1a/Sinesi.app" \
  "$exercise/réseau de classe.sinesi" "$exercise" --default-association
cmp fixtures/valid/lan.json "$exercise/réseau de classe.sinesi"
```

Les validations Windows et Linux sont reportées à la demande de l’utilisateur.
