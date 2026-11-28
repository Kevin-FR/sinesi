# S36 — Édition collaborative sur deux Macs

F-ADV-005 / RS-COLLAB-J9. La recette native reste à exécuter sur deux machines
autorisées du même réseau local. Le harnais sur un seul Mac couvre la
convergence, les refus, la simulation locale et la copie après perte de
l’hôte. [Contrat et transport](S32-S34-COLLABORATION.md)
Une [recette équivalente sur deux PC Windows x64](WINDOWS-DEUX-PC.md) est
également disponible.

## Contrôle en boucle locale du 22 novembre 2026

Deux instances du Workbench dans le harnais egui, reliées en boucle locale
sur macOS 27.2 arm64 (26B123) avec Rust 1.95.0. Les commandes du bureau
simulé passent par le worker. Le bouton de reprise est actionné au clavier.

1. Le participant détient le bail de Poste A et écrit `/atelier.txt` dans
   le bureau simulé. Le retour à Construire publie le fichier à la révision 1.
2. Pendant la deuxième simulation, le participant modifie le fichier et
   l’hôte déplace Poste A à la révision 2. Le retour à Construire signale le
   conflit, son auteur et le poste concerné. Les deux copies conservent le
   contenu accepté à la révision 1 et le déplacement de la révision 2.
3. Le participant reprend la modification dans une nouvelle simulation. La
   révision 3 converge. Les deux copies enregistrées et celle récupérée après
   la fermeture de l’hôte ont les mêmes octets. Les trois sont relues par le
   chargeur de projet et restituent le même contenu et les mêmes identifiants.

```sh
cargo test -p sns-ui-egui --lib workbench::collaboration::tests --locked --offline
```

Trois essais passent. La recette native ci-dessous reste à réaliser sur deux
Macs. [Test et journal](s36-simulation-collaborative-macos.log) ·
[Inventaire source](s36-source-macos.json)

## Entrées

- Installer le même bundle sur chaque Mac. Noter les versions de macOS,
  l’architecture, la version du bundle et l’empreinte du paquet.
- Ouvrir la fixture `fixtures/valid/lan.json` sur le Mac hôte. Sur l’autre
  Mac, ouvrir un atelier sans modification en attente.
- Dans Construire, ouvrir « Travailler à plusieurs ». Saisir l’adresse
  privée du Mac hôte, par exemple l’adresse IPv4 Wi-Fi suivie de `:9456`.
  Choisir des pseudonymes d’essai. Relever l’éventuelle demande d’autorisation
  du pare-feu et la réponse donnée. Ne pas mettre le code dans le rapport.

## Séquence à vérifier

1. Rejoindre avec le code affiché. Relever la révision sur les deux fenêtres
   et la liste des participants.
2. Sur l’hôte, sélectionner Poste A. Sur le second poste, vérifier la lecture
   seule de sa fiche et le nom porté par la pastille de bail dans les vues
   Icônes et Schéma. Relâcher le bail et configurer le poste depuis l’autre
   instance. Appliquer, puis vérifier le même nom dans les deux fenêtres.
3. Lancer une simulation sur le participant depuis une fiche dont il possède
   le bail. Créer un fichier sur cet équipement puis revenir en conception
   et attendre l’acquittement sur les deux postes. Relancer la simulation et
   modifier le fichier. Depuis l’hôte, déplacer l’équipement dans le schéma.
   Relever le refus au retour en conception, l’identité de l’auteur et le
   contenu conservé. Activer le bouton de reprise, relancer la simulation,
   puis refaire la modification et attendre le nouvel acquittement.
4. Dans chaque instance, enregistrer une copie distincte pendant que les
   révisions concordent. Fermer la session depuis l’hôte. Sur le participant,
   constater l’état hors ligne, enregistrer une copie et vérifier que
   l’édition redevient disponible. Rouvrir les copies sans session.
5. Comparer les champs des projets, les identités, les liaisons et les
   empreintes des copies. Conserver l’historique des révisions, le diagnostic
   et les captures du bail, du refus et de la copie réouverte.

Le résultat de cette recette permettra de statuer sur F-ADV-005.
