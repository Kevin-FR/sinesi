# R-EXT — recette sur le Mac de réception

Utiliser un deuxième Mac Apple Silicon, de préférence sous la même version
de macOS que celle qualifiée localement (27.2 arm64, build 26B123). Le dossier
de transfert contient le ZIP de livraison signé localement, le projet
`Écho de la classe.sinesi` et leurs empreintes. Sinesi charge l’extension et
ses sources depuis le projet. Le dépôt et les sources séparées sont inutiles
sur le Mac de réception.

## Contrôler les fichiers reçus

Dans le Terminal, depuis le dossier extrait de l’archive de transfert :

```sh
shasum -a 256 -c SHA256SUMS
ditto -x -k Sinesi-0.1.0-macos-arm64.zip .
codesign --verify --deep --strict Sinesi.app
cp "Écho de la classe.sinesi" "Écho de la classe - essai.sinesi"
```

Ouvrir la copie avec le `Sinesi.app` extrait. Exécuter la recette dans une
session ou un profil Sinesi neuf sur le Mac de réception.

## Vérifier l’activation et la reprise

1. Passer dans **Tester → Bureau**. Sur **Portable B**, vérifier qu’**Écho de la
   classe** est déjà installé et marqué inactif. Ouvrir sa fenêtre et
   tenter de démarrer le serveur sur le port **7777**. Le démarrage est
   refusé tant que l’extension est inactive.
2. Activer l’extension dans le bureau de **Portable B** et démarrer le
   serveur sur **7777**. Sur **Poste A**, ouvrir le client TCP générique,
   se connecter à **192.168.1.3:7777**, lancer la simulation si elle est en
   pause et envoyer `Bonjour`. Le client doit recevoir exactement `Bonjour!`
   et les Échanges doivent contenir le fait `extension.event`.
3. Enregistrer la copie alors que le serveur est encore actif. Fermer le
   projet, le rouvrir et retourner dans **Tester → Bureau**. Vérifier que
   le serveur apparaît toujours installé, qu’il est redevenu inactif et que
   le démarrage sur le port **7777** requiert une nouvelle activation.

Consigner la date, le modèle du Mac de réception, la version de macOS et
les empreintes vérifiées. Joindre la réponse TCP ou son extrait de trace et
une capture du catalogue après réouverture. Conserver le projet original
pour le contrôle final avec `shasum -a 256 -c SHA256SUMS`.

La compilation et ses diagnostics, la version d’API incompatible, le
retrait du logiciel et les quotas ont des preuves locales. Le parcours
ci-dessus qualifie le transfert et la réouverture sur une seconde machine.
