# Missions HTTPS et ARP du chapitre 4

F-ADV-017. Les deux projets embarqués s’ouvrent depuis la carte Missions.
Le chapitre 4 vient après les cinq missions historiques. Le déverrouillage
utilise les étoiles et l’ordre de la carte existante. Les libellés,
explications et indices existent en FR, EN, ES, IT, PT et DE.

## HTTPS et certificat

Dans Tester, ouvrir le Bureau de Serveur école et démarrer les services DNS
sur 53 et Web sur 443. Reprendre la simulation pour laisser les deux postes
recevoir leur configuration. Dans le navigateur de chaque Bureau simulé,
entrer `https://www.ecole.test/`. Poste A reconnaît l’autorité et reçoit la
page de l’école. Poste C rejette le certificat pour autorité inconnue.

La correction valide la réponse HTTPS principale de Poste A avec le fait
d’acceptation du certificat du nom demandé sur la même connexion. Poste C
doit émettre `tls.alert` avec `tls.unknown_issuer`. La recette vérifie aussi
la page HTTP 200 dans le navigateur et l’état partiel avant la tentative
de Poste C. Les scénarios passent par le moteur et les applications
simulés.

## Association ARP après remplacement de carte

Dans Tester, envoyer depuis Portable B un ping vers Poste A à
`192.168.1.2`. L’association statique de Poste A contient l’ancienne MAC.
L’inspecteur de Poste A et la trace indiquent le conflit et le rejet de
l’association contradictoire. En mode Construire au niveau Expert, ouvrir
Protection ARP sur Poste A. Remplacer la MAC de l’association de
`192.168.1.3` par celle affichée dans l’inspecteur de Portable B. Appliquer,
revenir à Tester et reprendre le ping. L’acquis de trace de la première
exécution complète la correction de la seconde avec la configuration
corrigée et la réponse d’écho.

## Vérification automatisée

```sh
cargo test -p sns-missions --locked --offline
```

Sur macOS 27.2.1 arm64 (26B131) et Rust 1.95.0, les huit tests moteur et
catalogue et le test des contrats réussissent. Le catalogue conserve les
cinq identifiants historiques dans le même ordre, puis les deux missions
du chapitre 4. Les tests vérifient les six langues et le rejet d’une cause
TLS inconnue du contrat. Les tests HTTPS et ARP utilisent les événements
du moteur et la même correction que l’atelier et la CLI.

[Comportement et contrats des missions](../agnostique/MISSIONS.md)
