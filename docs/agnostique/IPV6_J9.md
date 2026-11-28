# IPv6 sur un réseau local

F-ADV-001 ajoute un parcours double pile à l’exercice réseau local. Une
même topologie permet d’observer un ping IPv4 avec résolution ARP et un
ping IPv6 avec découverte de voisin. Le réseau utilise les mêmes liens,
files et dates virtuelles dans les deux parcours.

## Projet et commandes

Un poste fixe ou portable peut activer IPv6 sur une interface qui possède
aussi une configuration IPv4. La présence de l’objet `ipv6` active la
famille. L’objet contient une liste `addresses` de zéro à quatre adresses
statiques. Chaque entrée fournit une adresse IPv6 et un préfixe de 1 à
128 bits, avec 64 par défaut. Les adresses utilisent la notation comprimée
à la sérialisation. Les comparaisons portent sur la valeur numérique.
L’adresse non spécifiée, le bouclage, le multicast et le lien local sont
réservés et refusés dans la configuration statique. Les doublons statiques
sur le projet sont refusés.

L’adresse locale du lien suit `fe80::/64`. Son identifiant est dérivé de
la MAC en insérant `ff:fe` au milieu et en inversant le bit universel/local
du premier octet. Elle est calculée et visible sur la fiche de l’interface.
Le préfixe configuré désigne une destination sur le lien.

Le projet prend le profil 10 `sns-educational-advanced-v1` lorsqu’une
transaction ajoute la configuration. Les profils 1 à 9 la refusent et les
anciens fichiers gardent leur représentation. Le projet décrit la
configuration. L’état des voisins appartient à l’exécution. Dupliquer un poste conserve
l’activation de la famille, attribue un nouveau lien local via sa MAC et
laisse sa liste d’adresses statiques vide.

- `icmpv6.ping` reçoit `source` (identifiant de poste), `destination`,
  `hop_limit` de 1 à 255 et, si demandé, `interface`. Une destination
  locale au lien qui peut correspondre à plusieurs interfaces exige
  l’identifiant de l’interface source. L’écho vers `::1` est local.
- `ndp.clear` reçoit `device` et purge ses voisins sans faire avancer le
  temps. La table du terminal s’appelle `ndp`.

## Découverte de voisin

Une destination sur le lien dont la MAC est inconnue déclenche une
sollicitation de voisin vers le multicast associé à l’adresse cible,
avec l’option qui identifie la MAC de la source. Le poste cible répond
par une annonce unicast avec sa MAC. Les autres postes filtrent le
multicast de sollicitation sauf s’ils appartiennent au groupe concerné.

Le cache distingue une résolution incomplète d’une entrée utilisable.
Les paquets qui attendent le même voisin conservent leurs propres
corrélations. Une sollicitation sans réponse expire après une seconde
virtuelle. L’entrée utilisable expire après 30 secondes virtuelles.
Un renouvellement rend l’ancienne échéance inopérante.

| Famille | Comportement couvert | Limite du profil |
| --- | --- | --- |
| IPv6 et Ethernet | Adresses statiques et de lien local, type Ethernet IPv6, destination multicast de sollicitation, limite de sauts | Couche structurée, transfert limité au lien, sans extensions d’en-tête ni fragmentation |
| NDP | Sollicitation, annonce, file d’attente, expiration et purge du cache par interface | Une seule tentative, valeurs fixes, sans annonce de routeur ni sondes de maintien |
| ICMPv6 | Requête et réponse d’écho, boucle locale, échec de résolution expliqué | Sondes structurées en temps virtuel. Les applications TCP/UDP du profil restent IPv4. |

Le récit suit l’ordre réel des faits. L’élève compare ARP à la demande de
voisin. Le niveau Expert expose les états du cache, la portée du lien,
les adresses et les types de message. Aucune conformité exhaustive à un
protocole Internet n’est revendiquée.

## Recettes

| Recette | Observation requise |
| --- | --- |
| R-IP6-001 | L’adresse compressée, deux adresses équivalentes, EUI-64, quotas, préfixe invalide et doublon sont contrôlés à la validation ou à l’édition. Un champ IPv6 dans un projet de profil antérieur est refusé. |
| R-IP6-002 | Deux postes joints par le même commutateur échangent d’abord en IPv4, puis en IPv6. L’apprentissage ARP et le cache de voisins sont distincts. Un troisième poste filtre la sollicitation. |
| R-IP6-003 | Cible absente, limite de sauts nulle et équipement IPv6 désactivé ont des causes distinctes. Le bouclage ne produit aucune trame. |
| R-IP6-004 | Cache réutilisé, renouvellement ou expiration et purge en pause sont observés aux dates virtuelles prévues. |
| R-IP6-005 | Une résolution en attente survit au checkpoint et produit le même suffixe de trace. Les fixtures IPv4 conservent leur format et leur trace. |
| R-IP6-006 | Fiche, terminal, table de voisins et récit sont cohérents avec la trace dans les six langues et deux vues. |
| R-IP6-007 | Une mission échoue avec une explication, puis réussit après réparation. La correction exportée reprend les mêmes objectifs. |

## Parcours IPv6 routé et IPv6 seul

F-ADV-007 étend la configuration aux postes et aux routeurs. Un poste peut
activer IPv6 avec `ipv4: null`. Un routeur utilise au moins deux interfaces
IPv6 et active le transfert avec `network.ipv6_forwarding`. Une interface
peut indiquer son adresse `ipv6.link_local` dans `fe80::/64`. En l’absence
de valeur manuelle, la dérivation par la MAC du profil local s’applique.
La première édition qui utilise ces possibilités prend le profil de projet
11 `sns-educational-advanced-v2`. L’annulation rétablit le projet précédent,
profil compris. Les faits du parcours IPv6 issu du profil 11 ont la version 13.

Un poste peut configurer `network.ipv6_gateway` avec une adresse locale au lien
et l’identifiant de l’interface de sortie. Un routeur peut définir jusqu’à
256 routes dans `network.ipv6_routes`. Chaque route associe un réseau canonique,
une longueur de préfixe de 0 à 128, une interface et une passerelle facultative.
Le préfixe `::/0` représente la route par défaut. Une passerelle statique est
locale au lien ou appartient à un préfixe statique de l’interface. Sans
passerelle, la route déclenche une résolution de voisin pour la destination.
La sélection prend le plus long préfixe, privilégie la route directement
connectée à égalité et départage les autres routes par interface puis adresse
de prochain saut, dans l’ordre croissant. Un poste rattache d’abord le paquet
à son lien s’il le peut. Il utilise ensuite sa passerelle manuelle ou le
routeur appris. S’il existe plusieurs annonces utilisables, le choix suit
le même ordre stable par interface et adresse de routeur.

Le prochain saut est résolu par NDP sur l’interface de sortie. Chaque routeur
décrémente la limite de sauts. Une limite atteinte produit une erreur ICMPv6
de type 3 code 0. Une destination sans route produit une erreur de type 1
code 0. L’erreur suit le chemin de retour disponible et conserve l’identifiant
de l’écho d’origine. Les routeurs ne renvoient aucune erreur en réponse à
une erreur ICMPv6. Le trafic de portée locale au lien garde sa portée.

Sur une interface routeur, `ipv6.advertise_prefix` désigne un préfixe /64
directement connecté. Le routeur l’annonce au démarrage, toutes les 10 s
virtuelles et en réponse aux sollicitations reçues. Un poste dont l’interface
active `ipv6.slaac` envoie une sollicitation au démarrage et peut apprendre
jusqu’à huit routeurs par interface. Une annonce renouvelle le routeur
pour 30 s virtuelles. Le poste forme au plus quatre adresses automatiques
par interface à partir du préfixe et de la MAC. Il envoie une sollicitation
de détection de doublon depuis `::` et attend 1 s virtuelle. Une réponse ou
une sollicitation concurrente pour l’adresse tentative signale un conflit.
L’adresse en conflit reste inutilisable pendant cette exécution. Une adresse
acquise reste utilisable jusqu’à la fin de l’exécution, même après expiration
du routeur appris. Les réglages sont durables et les acquisitions appartiennent
à la simulation. Une reprise restitue les acquisitions et les échéances.

L’atelier Expert règle les adresses, les annonces, la passerelle, le transfert et
les routes par la transaction de configuration existante. Le terminal `ipconfig`
et la fiche en simulation montrent l’adresse acquise et le routeur appris.
Le récit rattache l’adresse acquise ou refusée et les sauts à leurs faits.
Le parcours exclut DHCPv6, DNS AAAA, applications IPv6, routage dynamique
IPv6, filtrage et traduction IPv6, fragmentation, en-têtes d’extension
et pont IPv6 entre instances. La validation refuse le transfert IPv6 sur le
routeur domestique, le modem et un routeur muni d’un pare-feu.

| Recette | Observation requise |
| --- | --- |
| R-IP6-008 | Un poste IPv6 seul joint une destination derrière deux routeurs. La trace expose route statique, route par défaut, saut 64 → 63 → 62 et réponse d’écho. |
| R-IP6-009 | Une limite de 1 et une destination sans route renvoient respectivement les erreurs 3/0 et 1/0 à l’émetteur. |
| R-IP6-010 | Le démarrage envoie RS/RA, le poste vérifie l’adresse par DAD et l’active après 1 s. Un doublon bloque l’adresse. Après coupure du lien, le routeur appris expire à son échéance. |
| R-IP6-011 | Une reprise pendant DAD donne la même trace, un lecteur valide le profil 11 et les faits 13, et annuler l’édition rend les octets du projet local antérieur. |

## Glossaire des six langues

| FR | EN | ES | IT | PT | DE |
| --- | --- | --- | --- | --- | --- |
| voisin | neighbor | vecino | vicino | vizinho | Nachbar |
| sollicitation de voisin | neighbor solicitation | solicitud de vecino | richiesta di vicino | solicitação de vizinho | Nachbaranfrage |
| annonce de voisin | neighbor advertisement | anuncio de vecino | annuncio di vicino | anúncio de vizinho | Nachbarankündigung |
| adresse locale au lien | link-local address | dirección local de enlace | indirizzo locale al collegamento | endereço local de ligação | verbindungslokale Adresse |
