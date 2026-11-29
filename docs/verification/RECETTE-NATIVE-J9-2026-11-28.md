# Recette des paquets J9 du 28 novembre 2026

Les essais utilisent les paquets Sinesi 0.1.0 de la révision
`d00409a21b5683ff9b8115cc34a0e542d1f5b64e`. Ils ont été téléchargés avec
`gh run download 46173019611 --repo Kevin-FR/sinesi`. Les empreintes portent
sur les fichiers distribués extraits des archives GitHub Actions.
[Livraison 46173019611](https://github.com/Kevin-FR/sinesi/actions/runs/46173019611)

| Système | Fichier | SHA-256 |
| --- | --- | --- |
| macOS arm64 | `Sinesi-0.1.0-macos-arm64.zip` | `7083bba03eabff00999549d678c977b0fc69679af19d5ca443e8981b3fe8a981` |
| Linux amd64 | `sinesi_0.1.0_amd64.deb` | `9da2da4b477b99cb277a9b0f0554c983b672daabc9d929de9bc9461da60ccbb6` |
| Windows x64 | `Sinesi-0.1.0-windows-x64.exe` | `b8ca76227eb96aa5c04952a00b9f7beafaa9f34ad50c4de1b2bee7a369e0a36d` |

## macOS arm64

macOS 27.2.1 (26B131), session graphique native. Le paquet est signé et
déclare `.sinesi`. LaunchServices ouvre `- réseau de classe.sinesi` avec le
bundle extrait désigné par le harnais. Les douze combinaisons des six langues
et des deux vues à 150 % passent. Pour chaque cas, Tab et Entrée ajoutent un
portable, Cmd+S enregistre le projet et F3 ouvre la simulation. Le ping apparaît
dans les échanges. Les liaisons et les octets du projet restent conformes.
Les essais interrompus à la suite d’un changement de fenêtre active ont été
repris sur les deux cas DE. Le passage sans clavier couvre la configuration,
l’import Filius, le checkpoint, le rejeu, l’export PNG et le retrait du bundle
avec vérification des fichiers conservés.

```sh
sh packaging/smoke-macos.sh "$PAQUET_MACOS" "$SORTIE/macos-arm64" --keyboard
sh packaging/smoke-macos.sh "$PAQUET_MACOS" "$SORTIE/macos-arm64-de" --keyboard de/icons de/diagram
sh packaging/smoke-macos.sh "$PAQUET_MACOS" "$SORTIE/macos-arm64-retrait"
```

Journaux locaux `macos-arm64.log`, `macos-arm64-de-apres-parallels.log`,
`macos-bilan.json` et `macos-arm64-retrait.log`.

### Scénarios J9 et extension S08

Le CLI signé du paquet a exécuté cinq scénarios à 18 000 000 µs de temps
virtuel. Les traces correspondent octet pour octet aux références et à celles
du rejeu. Les nombres de faits sont respectivement 92 pour IPv6 routé, 344
pour le DNS avancé, 204 pour le NAT avancé, 873 pour l’état de liens et 842
pour HTTPS. [Références et empreintes des traces](J9-WEB-INSTALLABLE.md#identité-des-traces-de-simulation)

```sh
codesign --verify --deep --strict "$BUNDLE"
for cas in ipv6-routed dns-advanced nat-advanced link-state https-classroom; do
    "$BUNDLE/Contents/MacOS/sinesi" run "fixtures/valid/$cas-scenario.json" \
        --until-us 18000000 --trace "$SORTIE/$cas.jsonl" --recording "$SORTIE/$cas.json"
    "$BUNDLE/Contents/MacOS/sinesi" replay "$SORTIE/$cas.json" --trace "$SORTIE/$cas-rejeu.jsonl"
    cmp "$SORTIE/$cas.jsonl" "$SORTIE/$cas-rejeu.jsonl"
done
```

Le projet d’écho fourni dans le kit est lisible par ce CLI. Le démarrage
produit `extension.inactive` avant activation. Après activation, le client
reçoit `Bonjour!` et la trace contient `extension.event`. Le fichier source
est inchangé. Le transfert et la réouverture dans une seconde fenêtre native
restent à couvrir sur le poste de réception. Journaux locaux `j9-cli-macos.json`,
`verification-cli/` et `verification-s08-cli/`.

```sh
"$BUNDLE/Contents/MacOS/sinesi" run "$SORTIE/verification-s08-cli/inactif.json" --until-us 1000000
"$BUNDLE/Contents/MacOS/sinesi" run "$SORTIE/verification-s08-cli/actif.json" --until-us 1000000 \
    --trace "$SORTIE/verification-s08-cli/actif.jsonl"
```

## Linux amd64

L’exécution de livraison teste ce `.deb` sur un hôte Ubuntu 24.04 x64, en
conteneur Debian 12 avec Xvfb. Le passage de `sh packaging/smoke-deb.sh`
valide l’installation, l’association GIO et les douze parcours clavier et
AT-SPI à 150 %. Le journal montre une réponse ICMP par cas, puis la
désinstallation et la conservation des fichiers par empreinte. Le paquet
est publié après ce contrôle dans le même job.
[Journal de livraison Linux](https://github.com/Kevin-FR/sinesi/actions/runs/46173019611/job/141065448374)

Deux passages locaux avec le `.deb` récupéré, en Debian 12 amd64 émulé sur
macOS arm64, passent l’installation, l’association GIO et les contrôles sans
fenêtre. Le premier valide neuf cas clavier avant un délai dépassé à l’attente
de la réponse ICMP en PT/Schéma. Le second valide FR/Icônes et FR/Schéma
avant un délai dépassé à l’ouverture des échanges en EN/Icônes. Les délais
interrompent le script avant son contrôle de retrait.

Le passage ciblé valide PT/Schéma puis rencontre un fichier momentanément
introuvable lors de la lecture de la sauvegarde DE/Icônes sur le dossier
partagé avec macOS. Le fichier sauvegardé est visible après l’arrêt du harnais.
En plaçant les fichiers d’exercice sur le disque du conteneur, les deux cas DE
et le retrait passent. Les onze empreintes correspondent aussi après la copie
des résultats vers macOS. Les douze cas sont ainsi observés sur l’ensemble des
passages locaux. Les deux harnais ciblés changent uniquement la liste des cas.

Commande de l’essai local dans le conteneur Debian 12 amd64 (Docker sur
macOS arm64), avec un chemin de sortie vierge à chaque passage.

```sh
sh packaging/smoke-deb.sh "$PAQUET_DEB" /tmp/recette-de
```

Journaux locaux `linux-amd64.log`, `linux-amd64-reprise.log`,
`linux-amd64-cibles.log`, `linux-amd64-de-interne.log`, `linux-bilan.json`
et `linux-amd64-github-actions.log`.

## Windows x64

Le job de livraison sur Windows Server 2025 x64 installe l’EXE livré et
ouvre le projet associé dans une fenêtre native via `ShellExecute`. Les
douze profils de démarrage, la sauvegarde, le ping, le checkpoint, le rejeu
et l’export PNG passent. La désinstallation conserve les onze fichiers
d’exercice. Le job exécute `packaging/smoke-windows.ps1` avec
`SINESI_WINDOWS_KEYBOARD=false`. [Journal de livraison Windows](https://github.com/Kevin-FR/sinesi/actions/runs/46173019611/job/141065448171)

Le premier démarrage de la VM Windows 11 s’est arrêté sur l’authentification
Parallels. La VM est ensuite devenue accessible jusqu’au bureau Windows.
Les commandes de clavier et de souris tentées depuis macOS restent sans
effet dans la session invitée. Le paquet et le lanceur ont été copiés sur le
bureau partagé. Le lancement interactif est en attente. Le kit
`windows-x64/Sinesi-J9-recette-Windows.zip` contient l’EXE livré, le contrôle
de son empreinte et un lanceur pour la recette avec `-Keyboard`.

### Reprise dans Parallels le 29 novembre

Après le redémarrage de mise à jour, les exécutions de 08 h 12 et 08 h 13
ont rendu un journal sur le bureau partagé. Elles utilisent Windows 11
Professionnel build 26100 ARM64 (type de processeur CIM 12) et l’exécutable
x64 livré, dont l’empreinte correspond au tableau.

Les deux exécutions valident les douze configurations de démarrage et les
contrôles hors interface, puis l’ouverture du projet Unicode dans la fenêtre
du processus lancé pour `Sinesi.Project` par `ShellExecute`. Le premier cas
clavier FR/Icônes à 150 % expire en attendant la fenêtre Sinesi au premier
plan. Le garde du harnais n’envoie aucune touche pour ce cas. Les contrôles
finaux des empreintes ne sont pas atteints. Journaux et fichiers d’exercice
dans `windows-x64/vm-win11-results-081205.zip` et
`windows-x64/vm-win11-results-081325.zip`.

À 08 h 17, l’ancien lanceur termine en erreur après l’ouverture associée.
La capture de la console montre aussi l’échec de compression sur
`smoke/app/unins000.exe`, encore utilisé quand l’archive est créée. Le
lanceur partagé a été remplacé par une reprise sans relais réseau. Elle
demande le premier plan pour la fenêtre du processus contrôlé avant
l’envoi des touches. Elle archive le journal et les fichiers d’exercice
hors du répertoire de l’application. Aucun nouveau journal de cette reprise
n’était disponible au dernier contrôle du dossier partagé.

## Deux postes sur le même réseau local

Le kit `Sinesi-recette-deux-postes-2026-11-28.zip` réunit les trois paquets
du tableau, les projets d’atelier et d’écho, la mission « Le câble oublié »,
la procédure et la feuille de résultats. Les huit entrées du manifeste
`SHA256SUMS` et l’intégrité du ZIP ont été contrôlées. SHA-256 du kit
`f0da4eb0804f4952753f83e67e33fcd0fb08105ddc602494d8cd6299ff1818b0`.
S36, la classe protégée et la réception S08 sur le second poste restent à
exécuter. [Procédure et critères par poste](J9-DEUX-POSTES.md)

Les journaux locaux et les kits se trouvent sous
`artifacts/qualification/recette-j9-2026-11-28.xlUteE/`.
