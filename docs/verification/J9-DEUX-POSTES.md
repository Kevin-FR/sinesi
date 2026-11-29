# Sinesi · Recette sur deux postes

S36 / F-ADV-005, classe protégée / F-ADV-014 et transfert d’extension S08.
Les paquets du kit correspondent à la livraison `d00409a` (exécution GitHub
Actions `46173019611`). Les fichiers de départ sont des données de recette.

## Préparation commune

1. Extraire le kit sur chacun des deux postes et contrôler `SHA256SUMS`
   depuis sa racine. Sur macOS utiliser `shasum -a 256 -c SHA256SUMS`, sur
   Linux `sha256sum -c SHA256SUMS`. Dans PowerShell, lancer le bloc ci-dessous.
2. Ouvrir le paquet adapté à chaque poste. Utiliser un profil d’essai et des
   copies inscriptibles. Garder les fichiers de départ dans `projets/` et
   enregistrer les résultats dans un dossier séparé sur chacun des postes.
3. Relier les deux postes au même réseau local. Relever l’adresse IPv4 privée
   de l’interface réseau utilisée par le poste A. Saisir cette adresse suivie
   de `:9456` dans Sinesi. Si le pare-feu sollicite une autorisation, relever
   le message et la décision pour ce réseau privé.
4. Utiliser les pseudonymes **Recette A** et **Recette B**. Échanger le code
   ou l’invitation par le canal entre les deux opérateurs. Les captures et
   `RESULTATS.md` doivent être exempts de code ou d’invitation.

```powershell
Get-Content -Encoding UTF8 -LiteralPath .\SHA256SUMS | ForEach-Object {
    $hash, $path = $_ -split '  ', 2
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $hash) {
        throw "Empreinte incorrecte pour $path"
    }
}
```

## Équipe S36

1. A ouvre `projets/Atelier-deux-postes.sinesi`, passe dans **Construire →
   Travailler à plusieurs**, renseigne son adresse et choisit **Héberger**.
   B ouvre un atelier disponible et choisit **Rejoindre** avec la même
   adresse et le code temporaire. Attendre que les deux fenêtres affichent
   la même révision.
2. A sélectionne **Poste A**. B sélectionne cet équipement et constate la
   lecture seule, avec le pseudonyme A sur le bail, en vues Icônes et Schéma.
   A sélectionne un autre équipement. B reprend le bail, change le nom de
   l’équipement et applique. Relever le nouveau nom et la révision des deux côtés.
3. Avec ce bail, B ouvre **Tester → Bureau**, utilise l’éditeur de texte du
   poste simulé pour écrire `/atelier.txt` avec `avant`, puis revient dans
   **Construire**. Attendre l’acquittement sur les deux postes. B repasse
   en simulation et remplace `avant` par `après`. Pendant cet essai, A
   déplace l’équipement. Au retour de B dans **Construire**, relever le
   conflit, l’auteur et le contenu conservé. B choisit **Revoir sur la
   version actuelle**, reprend l’édition et attend la convergence.
4. Au même numéro de révision, enregistrer deux copies distinctes. A ferme
   sa session. B constate l’état hors ligne, enregistre une troisième copie
   puis rouvre les trois documents sans session. Comparer les projets, les
   liaisons, le contenu d’`/atelier.txt` et les empreintes des fichiers.

## Classe protégée J9

1. Fermer la session d’équipe des deux côtés. Sur B, démarrer **Le câble
   oublié** depuis **Missions** ou ouvrir `projets/Mission-cable-oublie.json`
   depuis le menu de chargement d’une mission. Relier Poste C au commutateur,
   obtenir un ping de Poste A vers `192.168.1.4` et constater la correction.
   Revenir dans **Construire** et enregistrer une copie de la mission. Laisser
   la mission ouverte pour conserver le rapport à remettre.
2. A rouvre `projets/Atelier-deux-postes.sinesi` et choisit **Héberger une
   classe protégée**. B utilise **Suivre l’enseignant** avec la nouvelle
   invitation. Relever les révisions et les restrictions de la lecture seule.
   A ouvre la fenêtre de collaboration et vérifie que la liste des rapports
   reste vide avant toute action de B.
3. A passe dans **Tester** et active **Diffuser cette simulation**. A lance
   un ping de Poste A vers `192.168.1.4`. B consulte la section **Simulation
   de l’hôte** et relève le temps virtuel, l’état et le fait `icmp.echo.reply`.
   A revient dans **Construire**. B constate la fin de la projection.
4. B choisit **Remettre le rapport de mission**. B reçoit la confirmation
   et A voit une remise pour le pseudonyme B. Relever les objectifs et les
   étoiles reçus. A déplace ensuite un équipement en conception puis choisit
   sa révision dans **Déplacements à annuler**. B constate le retour à la
   position initiale et la convergence de la révision.

## Réception de l’extension S08

1. A ouvre `projets/Echo-de-la-classe.sinesi`, enregistre une copie et la
   transfère à B. Comparer les empreintes de la copie avant ouverture sur B.
2. Sur B, dans **Tester → Bureau → Portable B**, vérifier l’état inactif
   d’**Écho de la classe** et le refus de démarrer sur le port simulé `7777`.
   Activer le logiciel et démarrer le serveur. Depuis Poste A, connecter le
   client TCP à `192.168.1.3:7777`, envoyer `Bonjour` et relever `Bonjour!`
   ainsi que le fait `extension.event` dans **Échanges LAN**.
3. B enregistre la copie pendant que le serveur écoute, puis ferme et rouvre
   le document. Vérifier l’état inactif et le refus de démarrage avant une
   nouvelle activation.

## Relevés

Renseigner `RESULTATS.md` avec l’OS, l’architecture et les empreintes des
deux paquets. Joindre les captures du bail, du conflit, de la projection, de
l’accusé de réception et de la réouverture des copies. Relever les différences
avant une nouvelle tentative. Une exécution sur deux appareils distincts
du réseau local est nécessaire à la qualification S36 et à celle de la classe.
