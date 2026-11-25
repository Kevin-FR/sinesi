# Suivi de connexion IPv4

Le mode à états du profil avancé 10 est activé par équipement. Les modes
entrants J5 et les actions de purge NAT gardent leur contrat.

## Décision sur un paquet

Le pare-feu examine le paquet avant la traduction entrante. Une règle
explicite ou la politique par défaut décide d’un flux nouveau. Les retours
attendus et les erreurs ICMP associées sont acceptés au titre de leur
connexion existante. Chaque verdict indique la catégorie, le motif et,
lorsqu’elle décide, la position de la règle.

La clé contient l’équipement, le protocole, deux adresses IPv4 et les ports
pour TCP/UDP. ICMP echo utilise son identifiant. La première entrée acceptée
fixe le sens d’ouverture. La traduction NAT associe le tuple avant et le
tuple après traduction à la même entrée, dans les deux sens. Le filtrage
ne prolonge jamais le délai de vie d’un mapping NAT. Un mapping peut garder
son délai historique après la fermeture du flux. Le délai des entrées
et la capacité sont indépendants du temps mural.

Le transport émis par l’équipement alimente aussi son propre suivi.
Cette observation permet d’attendre le retour d’un client local et de
suivre le SYN-ACK d’un service hébergé. Les règles restent appliquées
aux paquets entrants.

| Paquet observé | État nécessaire | Classe et effet attendus |
| --- | --- | --- |
| TCP SYN initial, sans ACK | Absent | `new` passe par les règles. Une acceptation ouvre une entrée pendant 10 s. |
| Nouveau SYN dans le sens d’ouverture | Ouverture | `new` repasse par les règles et renouvelle l’ouverture. |
| SYN-ACK dans le sens retour | Ouverture | `established` confirme le retour et garde le délai d’ouverture. |
| ACK de l’initiateur après SYN-ACK | Ouverture avec retour | `established` termine l’ouverture. L’inactivité expire l’entrée après 60 s. |
| ACK ou données | Établi | `established` renouvelle les 60 s. |
| TCP FIN | Établi ou fermeture | `closing` enregistre le sens fermé et réduit le délai à 10 s. |
| TCP RST | Connexion présente | `closing` accepte la fermeture et libère l’entrée. |
| Dernier ACK après les deux FIN | Fermeture dans les deux sens | `closing` libère l’entrée après les acquittements. |
| UDP dans le premier sens | Absent | `new` passe par les règles. Une acceptation ouvre l’entrée pendant 15 s. |
| UDP dans les deux sens du tuple | Présent | `established` renouvelle les 15 s. |
| ICMP echo request | Absent ou même tuple | `new` suit la politique ICMP. Une acceptation ouvre ou renouvelle l’entrée pour 5 s. |
| ICMP echo reply | Demande suivie dans le sens retour | `established` accepte la réponse. |
| Erreur ICMP avec paquet cité | Le protocole et les extrémités citées correspondent à une entrée présente | `related` accepte l’erreur avec la référence du flux. |
| Retour TCP/ICMP ou données hors état attendu | Absent, expiré ou phase incompatible | `invalid` refuse le paquet et n’alloue rien. |
| Création d’un flux autorisé alors que la table est pleine | 1 024 connexions sur l’équipement | Refus explicite et table gardée dans sa borne. |

Les transitions suivent les drapeaux du transport simulé. Les fenêtres
TCP, numéros de séquence et contrôles binaires restent du ressort du
transport. Les règles J5 continuent d’être appliquées dans leurs modes
historiques. En mode à états, le contrôle des flux nouveaux couvre TCP et
UDP, indépendamment des options J5 « SYN seulement » et « filtrer UDP ».
Le suivi ICMP est limité à echo et aux erreurs citées IPv4.

## Recette retenue

Le scénario de classe part d’une passerelle entre deux LAN simulés.
L’élève observe le flux sortant autorisé et sa réponse, le retour sans
connexion, le retour après expiration, puis l’erreur ICMP associée au
flux. Les tests comparent la décision au champ actif, à la règle et à
l’échéance. La recette revalide les modes SYN et tous segments, le NAT
historique, la limite par équipement et le rejeu déterministe.
