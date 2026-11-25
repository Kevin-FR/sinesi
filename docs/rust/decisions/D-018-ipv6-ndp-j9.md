# D-018 — Périmètre et fidélité d’IPv6/NDP (J9)

**Mise en œuvre.** Le périmètre retenu et ses choix de compatibilité sont fixés dans [D-023](D-023-execution-sprints-j9.md). Le cadrage initial ci-dessous garde la trace des options étudiées.

**Statut : proposée** (17 novembre 2026). Non acceptée : aucune exigence, tâche,
contrat ni code ne change tant que l’utilisateur n’a pas tranché les questions
ouvertes de la dernière section.

F-ADV-001 / RS-FUTURE-J9. La [roadmap](../../agnostique/ROADMAP.md)
exige qu’un lot J9 commence par une décision de périmètre et de fidélité; il ne
bloque pas la parité J8.

## Constat

**Le référentiel n’a pas d’IPv6.** Dans `_archive/filius-master` (2.14.0) :
`EthernetFrame.java` ne déclare que les types `IP = "0x800"` et `ARP = "0x806"`;
`EingabenUeberpruefung.musterIpAdresse` n’accepte que la notation décimale pointée;
le paquet `software/vermittlungsschicht` ne contient que ARP, IP, ICMP et la table
de transfert. Aucune source, ressource de traduction ni exemple ne mentionne IPv6
ou ICMPv6. La seule occurrence est `java/net/Inet6Address` dans la liste de classes
du JRE embarqué (`java-runtime/lib/classlist`), qui n’est pas du code Filius.
`F-ADV-001` est donc `absent_du_referentiel` : aucune parité ni import `.fls` n’est
concerné, et toute divergence se mesure aux RFC, pas à Filius.

**Ce que la pile Sinesi offre déjà** (`sns-protocols`, `sns-engine`, `sns-trace`) :

| Élément existant | Réutilisable tel quel | À étendre |
| --- | --- | --- |
| File unique temps/priorité/séquence, générations, quotas, saturation explicite | Oui | — |
| `Frame` structurée (MAC, `ether_type`, charge typée), liens, latence/gigue, pertes manuelles et conditions de liaison | Oui | Nouvelle variante de `Payload` avec `ether_type` 0x86DD |
| Commutateur : apprentissage SAT, inondation des destinations inconnues, mémoire de boucle | Oui : une MAC multicast `33:33:…` n’est jamais apprise comme source, elle est donc inondée | Aucun suivi MLD |
| Filtre d’entrée des hôtes (`receive_host`) | Partiellement | Accepter `33:33:00:00:00:01` et les MAC de sollicitation de ses adresses |
| ARP : cache par interface, attente groupée des paquets avec corrélations, délai 1 s, purge | Modèle à transposer pour le cache de voisins | Famille distincte, pas de fusion des tables |
| ICMP echo/erreurs, identifiant de sonde opaque, délai de ping 3 s | Logique de sonde et faits de résultat | Types ICMPv6 128/129, 1, 3 |
| Routage (`routing::hop`, préfixe le plus long, passerelle) | Algorithme | Typé `Ipv4Addr`; version IPv6 seulement en tranche routée |
| Faits versionnés, causalité (`caused_by`), hash canonique, `Journey` | Oui : la causalité ne dépend pas des adresses | Nouvelles phrases du récit |
| Checkpoint/journal : état sérialisé, champs vides omis | Oui | Nouveaux champs omis lorsqu’ils sont vides |
| Missions : `Check::EchoReply { from: String }` | Oui | Comparaison sur la forme canonique |
| `std::net::Ipv6Addr` | Oui, bibliothèque standard | Aucune dépendance nouvelle |

`Ipv4Addr` apparaît dans environ 25 fichiers sources (protocoles, transport, NAT,
pare-feu, DHCP, DNS, RIP, modèle, import, UI). Généraliser tous ces types vers une
adresse polymorphe n’est pas nécessaire au périmètre proposé et n’est pas retenu.

## Objectifs pédagogiques

Les rattachements aux programmes sont indicatifs et à confirmer par l’utilisateur.

| Public | Objectif visé | Ce que Sinesi doit montrer |
| --- | --- | --- |
| Collège (technologie) | Une machine peut avoir plusieurs adresses; une adresse IPv6 est plus longue et s’écrit en hexadécimal | Fiche d’un poste avec IPv4 et IPv6 côte à côte; ping réussi dans les deux familles |
| Lycée (SNT, NSI) | IPv6 répond à l’épuisement d’IPv4; préfixe/interface; adresse locale au lien; la découverte du voisin remplace ARP | Récit « qui possède cette adresse ? » sans diffusion générale; comparaison ARP / NDP sur la même trace |
| BTS (SIO SISR, CIEL IR) | Types d’adresses, notation compressée, EUI-64, multicast de sollicitation, cache de voisins, ICMPv6, puis routage statique, RA/SLAAC et DAD | Niveau Expert : champs NS/NA, options d’adresse lien, MAC `33:33:…`, table des voisins, abandons motivés |

## Périmètre minimal proposé (satisfait F-ADV-001)

**Double pile, par interface d’hôte.** Ordinateur et portable peuvent porter, en
plus de leur configuration IPv4 inchangée, une configuration IPv6. IPv4 reste
obligatoire pour ces équipements : un hôte « IPv6 seul » est une question ouverte.
Commutateur et point d’accès transportent IPv6 sans configuration.

**Adressage.**

- Adresse locale au lien automatique `fe80::/64`, dérivée de la MAC par EUI-64
  modifié (bit U/L inversé, `ff:fe` inséré). Déterministe, non éditable.
- Zéro à quatre adresses statiques par interface, avec préfixe 1–128 (64 par
  défaut). Les exemples et fixtures utilisent `2001:db8::/32` (documentation) et
  `fd00::/8` (locales uniques).
- Refus explicites : `::`, `::1`, multicast `ff00::/8`, `fe80::/10` saisi à la
  main, doublon dans l’interface, adresse identique sur deux interfaces du projet
  (diagnostic de projet, comme les doublons IPv4).
- Forme externe canonique RFC 5952 (minuscules, `::` le plus long, pas de zéros
  de tête). Toute lecture normalise; toute comparaison (validation, mission,
  filtre de trace) porte sur la valeur numérique.
- Le préfixe configuré est traité comme « sur le lien ». Divergence assumée avec
  RFC 5942, signalée dans l’explication Expert.
- `::1` est locale comme `127/8` : réponse sans trame ni câble.

**NDP — résolution d’adresse seulement.**

- Le choix de l’interface précède la résolution, comme pour ARP. Une entrée
  absente déclenche une sollicitation de voisin (ICMPv6 135) vers l’adresse
  multicast de sollicitation `ff02::1:ffXX:XXXX`, MAC `33:33:ff:XX:XX:XX`, avec
  l’option d’adresse lien source.
- La cible répond par une annonce de voisin unicast (136), drapeaux S=1, O=1,
  option d’adresse lien cible. Elle apprend l’émetteur depuis l’option de la
  sollicitation. Un hôte non concerné filtre la trame au niveau Ethernet
  (`ethernet.filtered`, motif multicast non abonné) et ne la livre pas à IPv6.
- Cache de voisins par (interface, adresse IPv6). États modélisés :
  `incomplete` et `reachable`. Durée `reachable` fixe de 30 s virtuelles, sans
  facteur aléatoire; l’entrée disparaît à l’échéance. Une échéance périmée ne
  supprime pas une entrée renouvelée. Purge administrative immédiate, même en
  pause, avec un fait distinct.
- Une résolution en cours regroupe les paquets en attente, corrélations
  distinctes conservées. Proposition alignée sur le profil ARP J1 : une seule
  sollicitation, échec après 1 s (`ndp.timeout`), puis ICMPv6 type 1 code 3
  (adresse inaccessible) livré localement. Les trois essais de la RFC 4861 sont
  une alternative (question ouverte).
- Limites et quotas : ceux des tables J1 (65 536 entrées par famille, 4 096
  paquets en attente), sans nouveau plafond.

**ICMPv6 et IPv6.**

- En-tête structuré : source, destination, limite de sauts (64 par défaut;
  0 refusé localement), en-tête suivant implicite (ICMPv6 uniquement).
- Echo 128/129 avec identifiant de sonde opaque et séquence, délai maximum 3 s
  virtuelles, RTT incluant la première résolution. Une commande émet une sonde,
  comme `icmp.ping`.
- Ping vers une adresse locale au lien : sans ambiguïté sur un hôte à une seule
  interface; sinon l’interface est exigée (forme `%` ou paramètre, question
  ouverte).
- Équipements sans IPv6 (routeur, routeur domestique, modem en tranche
  minimale) : une trame 0x86DD est abandonnée avec un motif explicite
  (`ipv6.disabled`). Ainsi le routeur domestique ne transmet jamais un trafic que
  son pare-feu ne sait pas filtrer.

## Tranche routée optionnelle (après la minimale)

Elle exige une décision d’acceptation distincte et de nouveaux identifiants
`F-*` (aucun numéro réservé ici).

- Routeur multi-interface : adresses IPv6, transfert, décrément de la limite de
  sauts, routes statiques IPv6 et route par défaut, ICMPv6 type 3 (limite
  atteinte) et type 1 code 0 (pas de route), sans erreur sur une erreur.
- Passerelle IPv6 d’un hôte (adresse locale au lien du routeur en pratique).
- Sollicitation (133) et annonce de routeur (134) : préfixe /64 annoncé,
  intervalle fixe, routeur par défaut appris.
- SLAAC : préfixe annoncé + identifiant EUI-64; détection de doublon (DAD)
  simplifiée : une sollicitation depuis `::`, attente fixe de 1 s, conflit
  signalé par un fait et adresse non utilisée.
- Les délais aléatoires de la RFC 4861 sont remplacés par des valeurs fixes ou
  par le générateur à graine du moteur; le choix est consigné dans le profil.

## Hors périmètre

DHCPv6; DNS AAAA et résolution de noms en IPv6; TCP, UDP, HTTP, mail et P2P sur
IPv6 (les sockets restent IPv4); RIPng, OSPFv3; MLD et commutation consciente du
multicast; redirections ICMPv6 (137); états NUD `stale`, `delay`, `probe` et
sondes d’accessibilité; adresses temporaires (RFC 8981) ou stables opaques
(RFC 7217); en-têtes d’extension, fragmentation, découverte de MTU; sommes de
contrôle et sérialisation octet par octet; NAT64/NAT66, filtrage et NAT IPv6;
IPsec; transport d’IPv6 par le pont entre instances (le modem refuse ces trames
avec un motif explicite); import Filius (aucune donnée source). Aucune conformité
aux RFC 4291, 4861, 4862, 4443 ou 8200 n’est revendiquée.

## Matrice de fidélité proposée

| Comportement | Pris en charge | Simplifié | Non pris en charge |
| --- | --- | --- | --- |
| Adresses | Statique, locale au lien EUI-64, `::1`, forme RFC 5952 | Préfixe configuré = sur le lien | Adresses temporaires, anycast, portée de zone générale |
| Ethernet | 0x86DD, MAC multicast `33:33:…` | Filtre multicast par hôte, inondation par le commutateur | MLD, snooping |
| NDP | NS/NA, options d’adresse lien, drapeaux S/O | Une sollicitation, 1 s, états `incomplete`/`reachable`, 30 s fixe | NUD, redirection, drapeau R (tranche routée) |
| ICMPv6 | 128/129, 1 code 3 | Identifiant de sonde opaque, pas de données d’écho | Citation complète du paquet, limitation de débit |
| IPv6 | Source, destination, limite de sauts | En-tête suivant implicite | Extensions, fragmentation, classe de trafic, étiquette de flux |
| Routage (option) | Routes statiques, transfert, erreurs 1/3 | RA à intervalle fixe, DAD à un essai | Routage dynamique |

Le profil portable publiera, comme chaque famille, états, champs actifs, délais,
erreurs, simplifications et cas non pris en charge avant toute déclaration
`verified`.

## Impacts sur les contrats

Toutes les versions existantes restent lisibles et inchangées; un projet ou une
trace sans IPv6 garde ses octets et son hash.

| Contrat | Proposition | Compatibilité |
| --- | --- | --- |
| Projet | Version 10 / `sns-educational-ipv6-v1`. Interface : objet facultatif `ipv6` (`addresses` : `[{address, prefix_length}]`). Tranche routée : `network.ipv6_gateway`, `ipv6_routes`, `ipv6_forwarding`, annonces de routeur | Comme les tranches précédentes, seule une édition qui ajoute de l’IPv6 promeut le projet en 10. Les projets 1–9 refusent ces champs; un lecteur J8 refuse le profil 10 (refus explicite existant, sans perte). La session de récupération et le schéma de mission admettent le profil 10 |
| Commandes (API 1) | `icmpv6.ping {source, destination, hop_limit}` et `ndp.clear {device}` dans un schéma `ipv6-command` | `icmp.ping` reste IPv4 : un ancien lecteur ne peut pas confondre les familles |
| Faits | Version 12 : `ndp.solicitation.*`, `ndp.advertisement.*`, `ndp.cache.*`, `ndp.timeout`, `icmpv6.echo.*`, `icmpv6.error`, `ipv6.dropped`; schéma `ipv6-event` | Un fait d’émission/réception de trame dont la charge est IPv6 utilise la version 12, comme les pertes de liaison utilisent la 9; les faits IPv4 gardent leurs versions 2 à 11 |
| Scénario réseau | Version 2 inchangée; ses `network_actions` admettent les deux commandes et le profil 10 | Même pratique que la présentation J7 et les extensions J8 |
| Journal / checkpoint | Versions 1/2 inchangées; l’état ajoute cache de voisins, attentes et sondes IPv6, omis lorsqu’ils sont vides | Hash des fixtures IPv4 identique (recette); un lecteur J8 refuse un état contenant ces champs. Alternative : version 3 dédiée (question ouverte) |
| Trace / exports | Filtres et export texte acceptent les adresses IPv6 canoniques; rapport PDF liste les adresses IPv6 des interfaces | Exports IPv4 identiques |
| Préférences | Aucun changement | — |
| Mission | Version 1 inchangée; `echo_reply.from` comparé sur la forme canonique | Une mission dont le projet de départ est en profil 10 est refusée par un lecteur J8 |
| Erreurs | `validation.invalid_ipv6`, `validation.invalid_ipv6_prefix`, `validation.reserved_ipv6`, `ndp.timeout`, `ipv6.disabled` | Codes nouveaux, stables, non localisés |

Le contrat portable serait `docs/agnostique/IPV6_J9.md`, avec schémas autonomes,
fixtures valides et invalides et entrée dans `contracts/README.md`.

## Impacts sur l’interface

- **Élève.** La fiche n’affiche la section IPv6 que si le projet en contient
  (mission ou enseignant); sinon rien ne change et les captures existantes
  restent identiques. Une phrase explique l’adresse locale au lien et la
  différence avec l’adresse IPv4. Le récit du trajet raconte la sollicitation
  (« A demande aux machines dont l’adresse finit par …:10 : qui a cette
  adresse ? ») puis l’annonce, avec la couleur « résolution » déjà utilisée pour
  ARP. `ipconfig`, la table des voisins et `ping` vers une adresse IPv6 ont leur
  présentation en phrases.
- **Expert.** Édition des adresses, préfixes et, en tranche routée, routes et
  annonces; détail des champs NS/NA, MAC multicast, limite de sauts; sortie
  structurée du terminal. Affichage optionnel de l’adresse IPv6 sous les icônes
  (valeur d’affichage supplémentaire, donc profil 10).
- **Terminal.** `ping` reconnaît une adresse IPv6 littérale et produit la
  commande `icmpv6.ping`; `ipconfig` liste les adresses IPv6; nouvelle commande
  de table des voisins (nom à choisir) et purge; `tcpdump` affiche les nouveaux
  types. Le terminal ne délègue toujours rien à l’hôte.
- **Tables.** Page Tables : table des voisins à côté du cache ARP, mêmes
  boutons de purge et de filtre.
- **Langues.** Toutes les chaînes passent par le catalogue FR EN ES IT PT DE;
  les noms de protocoles ne servent pas de discriminants. Le glossaire des
  six langues (voisin, sollicitation, annonce, adresse locale au lien) est fixé
  avec le contrat.
- **Lisibilité.** Les adresses longues imposent coupure ou abréviation au
  canevas, dans les tableaux et le rapport; les vues Icônes et Schéma restent
  disponibles. Identifiants de widgets stables, nouvelles captures ciblées.

## Recettes proposées

| Recette | Vérification |
| --- | --- |
| R-IP6-001 Adressage | Forme canonique, préfixes 0–128 et bits hôte, refus réservés/doublons, dérivation EUI-64 sur fixtures de MAC; projets 1–9 refusent `ipv6` |
| R-IP6-002 LAN double pile (critère F-ADV-001) | Deux hôtes et un commutateur : `ping` IPv4 (ARP) puis IPv6 (NS multicast, NA unicast, echo 128/129); entrées ARP et voisins distinctes; un troisième hôte filtre la sollicitation; deux exécutions donnent le même hash |
| R-IP6-003 Échecs | Cible absente : `ndp.timeout` à 1 s, erreur 1/3, sonde terminée; limite de sauts 0 refusée; trame IPv6 vers un routeur sans IPv6 abandonnée avec motif |
| R-IP6-004 Cache | Réutilisation dans les 30 s, expiration, renouvellement, purge en pause sans avancer le temps |
| R-IP6-005 Compatibilité | Fixtures IPv4 : octets de projet, traces et checkpoints inchangés; reprise d’un checkpoint pris pendant une résolution NDP puis traces identiques; scénario 2 avec `icmpv6.ping`; refus des versions incompatibles |
| R-IP6-006 Interface | Élève/Expert, six langues, récit, terminal en phrases, table des voisins; `cargo xtask ui` sans différence sur les références existantes, nouvelles références revues |
| R-IP6-007 Mission | Mission « ping IPv6 » réussie, puis échouée avec explication; correction exportée |
| R-IP6-008/009 (option routée) | Transfert et erreurs ICMPv6 sur deux LAN; SLAAC, routeur par défaut appris et conflit DAD |

Validation de chaque tranche selon le [guide](../DEVELOPPEMENT.md) : tests ciblés
des crates touchés, `cargo xtask check`, `cargo xtask layers`, clippy et tests de
l’espace de travail, `cargo xtask ui`, puis `python3 scripts/docs.py render` et
`check`. Une preuve macOS ne qualifie pas Linux ni Windows.

## Découpage proposé

1. **Contrat** : `IPV6_J9.md`, matrice, schémas, fixtures, glossaire six
   langues; nouvelle tâche `RS-*` dédiée plutôt que `RS-FUTURE-J9` global.
2. **Modèle** (`sns-model`, `sns-topology`) : profil 10, validation,
   normalisation, dérivation locale au lien, transactions d’édition et promotion.
3. **Moteur LAN** (`sns-protocols`, `sns-engine`) : charge IPv6, filtre
   multicast, NS/NA, cache, ICMPv6 echo, commandes, faits 12, état de checkpoint.
   Ferme R-IP6-002 à 005, donc F-ADV-001.
4. **Présentation** (`sns-apps` terminal, `sns-trace`, `sns-ui-egui`,
   `sns-report`, `sns-missions`) : terminal, tables, récit, fiche, rapport,
   missions, six langues. Ferme R-IP6-006/007.
5. **Option routée** : décision d’acceptation et exigences dédiées, puis
   routeur, routes, RA/SLAAC/DAD.

Aucun nouveau crate ni dépendance : les modules IPv6 vivent dans les crates
existants et restent soumis à `cargo xtask layers`. Le chemin IPv4 n’est ni
dupliqué ni remplacé : la famille IPv6 réutilise trame, lien, file, faits et
causalité, et n’a ses propres modules que pour l’adressage, NDP et ICMPv6.

## Risques

| Risque | Réduction |
| --- | --- |
| Régression IPv4 (traces, hash, checkpoints, captures) | Champs omis lorsqu’ils sont vides; R-IP6-005 et `cargo xtask ui` sur les références existantes |
| Tentation de généraliser tous les `Ipv4Addr` | Refusée dans ce lot; partage limité au transport de trames et à l’ordonnancement |
| Contournement du pare-feu par IPv6 | Abandon explicite sur tout équipement sans IPv6; pas de transfert par le routeur domestique |
| Surcharge cognitive au collège | Section absente au niveau Élève sans IPv6 dans le projet |
| Annonce d’une conformité RFC | Matrice et profil explicites, vocabulaire « simplifié » dans l’aide |
| Dérive du périmètre (DNS AAAA, TCP/HTTP sur IPv6) | Hors périmètre, décision distincte exigée |
| Lisibilité des adresses longues dans six langues | Glossaire validé et captures ciblées par langue |
| Interopérabilité entre versions | Refus explicites existants, aucune lecture partielle d’un profil inconnu |

## Questions ouvertes

1. Périmètre accepté : tranche minimale seule (F-ADV-001), ou minimale puis
   option routée avec RA/SLAAC ?
2. NDP : une sollicitation et 1 s (cohérent avec ARP J1) ou trois essais d’1 s
   (RFC 4861) ?
3. Hôte IPv6 seul autorisé, ou double pile obligatoire ?
4. Adresses locales au lien saisies à la main et ping avec `%interface` ?
5. Checkpoint : versions 1/2 avec champs facultatifs, ou version 3 dédiée ?
6. Nom de la commande de table des voisins (`ndp`, `neighbors`, autre) ?
7. Faut-il montrer IPv6 au niveau Élève sans action de l’enseignant ?
