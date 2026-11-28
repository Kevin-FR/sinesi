# DNS, NAT et routage avancés J9

Ces options utilisent le profil de projet 11 `sns-educational-advanced-v2`.
Elles partagent la pile réseau et le temps virtuel de l’atelier. Le chargement
du projet conserve la configuration, tandis que les états appris se
reconstruisent au démarrage. Le checkpoint et le rejeu conservent les états
et les échéances de l’exécution. Les nouveaux faits portent la version 13.

| Famille | Configuration | Traitement | Limites |
| --- | --- | --- | --- |
| DNS | Le panneau Expert ajoute CNAME, PTR et TXT. Une option de 1 à 604 800 secondes autorise le cache négatif. Zéro dans le panneau désactive cette option. | Une requête de type CNAME retourne l’alias. Pour les autres types, le client suit au plus huit alias, en repartant de son serveur initial à chaque nom. Les alias traversent les délégations existantes. Le TTL positif retient le plus court TTL de la réponse et de sa chaîne. Le client garde NXDOMAIN et NODATA par poste, nom et type. | TXT conserve ses caractères et sa casse, dans une chaîne UTF-8 de 255 octets. PTR utilise la zone inverse IPv4 `in-addr.arpa`. Le terminal accepte l’adresse IPv4 directe pour ce type. Les boucles, temporisations et erreurs de format expirent sans entrer en cache. |
| NAT | Le panneau Expert de la passerelle propose deux options indépendantes. Le bouclage utilise les redirections TCP ou UDP existantes. | Pour un client LAN appelant une adresse WAN publiée, la source devient l’adresse LAN de la passerelle avec un port du pool, et la destination devient le serveur LAN. Le retour restaure le serveur public et le client d’origine. Le pare-feu décide avant les deux traductions. La seconde option libère le mapping TCP après RST, ou après les deux FIN et leurs ACK. | Le bouclage vise les redirections publiées de cette passerelle. Il réutilise les quotas, réservations de ports et délais d’inactivité J5. Sans fermeture observable, le délai hérité reste applicable. |
| État de liens IPv4 | Dans Construire en mode Expert, activer l’état de liens sur chaque routeur. Le coût de sortie par interface Ethernet IPv4 vaut 1 par défaut et se règle de 1 à 100. Les tables et le terminal `route` affichent origine, coût, interface, prochain saut et échéance. | Un Hello est émis chaque seconde. Un voisin expire en 3 secondes. Les annonces portent les préfixes locaux et les voisins avec leurs coûts. Elles se propagent une fois par origine et numéro de séquence, se renouvellent toutes les 4 secondes et expirent après 8 secondes. Le calcul du chemin minimal utilise les liens déclarés dans les deux sens et tranche les égalités par identifiants. | Une zone pédagogique, 32 routeurs au plus, annonces JSON sur UDP simulé port 5509 en multicast IPv4 local. Les coûts n’affectent que le coût des liens de transit. À préfixe égal, une route directement connectée ou statique précède l’état de liens, qui précède RIP. |

`host -t CNAME|PTR|TXT NOM [IP_DNS]` et
`nslookup -type=CNAME|PTR|TXT NOM [IP_DNS]` emploient le résolveur de l’atelier.
Un serveur explicite contourne la lecture du cache, et `dnscache -d` le purge
pour le poste courant. Les DNS J4 sans TTL négatif gardent leur comportement.

Le routage illustre la découverte, la diffusion d’un état de liens, le retrait
et le calcul du plus court chemin. Le périmètre de l’exercice utilise une zone
unique et les messages typés du simulateur. DNSSEC, OSPF filaire et les échanges
avec le réseau réel sont hors de ce profil.

[DNS J4](SERVICES_J4.md) · [NAT J5](RESEAUX_PRIVES_J5.md) · [Routage J3](ROUTAGE_J3.md) · [Recettes automatisées](../verification/J9-RESEAU-AVANCE.md)
