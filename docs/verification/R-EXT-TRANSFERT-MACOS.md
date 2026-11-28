# R-EXT — recette sur le Mac de réception

Utiliser un deuxième Mac Apple Silicon, de préférence sous la même version
de macOS que celle qualifiée localement (27.2 arm64, build 26B123). Le dossier
de transfert contient le ZIP de livraison signé localement, le projet
`Écho de la classe.sinesi` et leurs empreintes. Sinesi charge l’extension et
ses sources depuis le projet. Le dépôt et les sources séparées sont inutiles
sur le Mac de réception.
Le même parcours est préparé pour [deux PC Windows x64](WINDOWS-DEUX-PC.md).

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
   se connecter à **192.168.1.3:7777** et reprendre la simulation si elle
   est en pause. Attendre l’état `ESTABLISHED`, puis envoyer `Bonjour`.
   Si la simulation s’est remise en pause, cliquer à nouveau sur
   **Reprendre** pour livrer le message. Le client doit recevoir exactement
   `Bonjour!` et le filtre `extension.event` dans **Échanges LAN** doit
   afficher le fait de l’extension.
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

## Répétition sur le Mac de préparation — 25 novembre 2026

Le ZIP de transfert extrait a passé `shasum -a 256 -c SHA256SUMS` et le
bundle a passé `codesign --verify --deep --strict Sinesi.app`. Le bundle
extrait a ouvert la copie dans une nouvelle instance avec un dossier de
session et un fichier de préférences temporaires. Le parcours a été piloté
dans la fenêtre native par l’accessibilité macOS sur macOS 27.2 (26B123)
arm64. La première tentative de démarrage a donné `extension.inactive`.
Après activation, le service écoutait sur 7777. Le client a reçu `Bonjour!`
et le filtre **Échanges LAN** a affiché `extension.event`.

La commande **Enregistrer** a réécrit la copie pendant que le serveur
écoutait. Son empreinte est restée identique à celle du projet fourni.
Après fermeture de la fenêtre et ouverture dans une nouvelle instance,
le catalogue indiquait **Inactif** et la tentative de démarrage redonnait
`extension.inactive`. Le contrôle final des deux fichiers originaux a
réussi. La recette S08 attend la réception sur un second Mac.
[Extraits AX et empreintes](s08-repetition-macos.log) ·
[Catalogue après réouverture](s08-reouverture-catalogue-macos.png)
