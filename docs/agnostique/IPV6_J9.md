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

## Glossaire des six langues

| FR | EN | ES | IT | PT | DE |
| --- | --- | --- | --- | --- | --- |
| voisin | neighbor | vecino | vicino | vizinho | Nachbar |
| sollicitation de voisin | neighbor solicitation | solicitud de vecino | richiesta di vicino | solicitação de vizinho | Nachbaranfrage |
| annonce de voisin | neighbor advertisement | anuncio de vecino | annuncio di vicino | anúncio de vizinho | Nachbarankündigung |
| adresse locale au lien | link-local address | dirección local de enlace | indirizzo locale al collegamento | endereço local de ligação | verbindungslokale Adresse |
