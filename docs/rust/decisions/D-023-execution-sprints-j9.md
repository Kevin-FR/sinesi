# D-023 — Périmètre des tranches J9 engagées

Décision du 21 novembre 2026 pour l’exécution de S15 à S40 et T05 à T10.
Le plan retient les premières tranches livrables des cinq propositions, sous
les critères ci-dessous. Les choix des propositions d’origine restent
consultables. Les preuves de livraison J7–J8 suivent leur propre parcours.

## Adressage et découverte IPv6

Retenir un LAN double pile pour F-ADV-001. Une interface activée possède une
adresse locale dérivée et jusqu’à quatre adresses statiques. La résolution
émet une sollicitation et expire après une seconde virtuelle. Le cache
réutilisable expire après 30 secondes virtuelles. L’hôte cible est choisi par
identifiant de poste. Une portée ambiguë se résout avec un identifiant
d’interface explicite dans la commande. La commande de consultation des voisins s’appelle `ndp`. Le mode Élève expose IPv6 dans
un projet qui l’emploie.

Le routage, les annonces de routeur, SLAAC, la saisie manuelle du lien local et
les hôtes IPv6 seuls restent des extensions de périmètre. [D-018](D-018-ipv6-ndp-j9.md)

## Commutation

Retenir les ports d’accès et trunk et l’arbre couvrant simplifié à instance
unique pour F-ADV-002. Le mode historique reste le défaut des projets. Le
profil STP utilise les valeurs standard 2/20/15 s, un préréglage rapide
1/6/4 s et des coûts courts. Les exercices emploient un routeur à interfaces
d’accès distinctes et des missions dédiées. La configuration des VLAN et les
temporisations sont éditables au niveau Expert. L’élève lit l’état des ports
et l’explication.

Les sous-interfaces, la propagation d’étiquettes sur le pont et le mode sans
prévention sont des options distinctes. [D-019](D-019-vlan-stp-j9.md)

## Filtrage

Retenir le lot A de F-ADV-003 pour S29 à S31. Il couvre le suivi de connexion
dans le simulateur, un mode de pare-feu explicite et son scénario de cours.
Les autres mécanismes et les variantes de chiffrement demeurent des
propositions. [D-020](D-020-protocoles-avances-j9.md)

## Collaboration

Retenir l’édition locale en équipe (huit participants au maximum), avec une
instance hôte explicitement choisie. Le bail couvre l’équipement. Le
séquenceur détecte les conflits sur les autres objets. Les simulations sont
locales et leurs modifications durables passent par les intentions prévues.
Les essais utilisent des scénarios d’exercice sur deux machines autorisées.
La première version suit le transport local authentifié par la session
proposé dans D-021. Elle indique l’absence de chiffrement à la jonction. La
diffusion de classe, la remise de rapports et le travail en simulation partagée
restent des décisions séparées. [D-021](D-021-collaboration-j9.md)

## Navigateur

Retenir le préréglage wgpu avec repli WebGL2, IndexedDB pour projets et
session, et un seul onglet propriétaire par document. La première distribution
prend la forme de fichiers statiques. La qualification couvre l’atelier de
classe hors ligne après chargement, la persistance et l’égalité de trace.
Le PDF et le PNG sont évalués en W4 après mesure du démarrage et de la taille.
Utiliser les liaisons wasm-bindgen correspondant au lockfile pour mesurer W0
et W1. [D-022](D-022-navigateur-j9.md)

## Fiches de passation T05

Les cinq lignes rapprochent le choix pédagogique restant de la tranche
déjà retenue. L’effet d’un report indique le parcours qui reste
indisponible tant que cette tranche attend sa livraison.

| Proposition et question ouverte | Première tranche retenue | Propriétaire et format | Effet d’un report |
| --- | --- | --- | --- |
| [D-018](D-018-ipv6-ndp-j9.md) · Faut-il un exercice IPv6 seul après la découverte des voisins en double pile ? | LAN à adresses statiques, NDP, ping et mission du voisin absent. | F-ADV-001 / RS-IPV6-J9. Profil 10 et faits IPv6 version 12. | Les exercices restent en IPv4 et le récit ne permet pas de comparer ARP et NDP sur le même LAN. |
| [D-019](D-019-vlan-stp-j9.md) · Faut-il enseigner les sous-interfaces 802.1Q du routeur ? | Ports d’accès et trunks entre commutateurs, STP à instance unique et mission de reconvergence. | F-ADV-002 / RS-SWITCHING-J9. Même profil 10 et faits de commutation version 12. Les routeurs du cours gardent des interfaces d’accès distinctes. | Les classes conservent les exercices de commutation historique. L’isolation et la reprise par le port de secours restent à enseigner ailleurs. |
| [D-020](D-020-protocoles-avances-j9.md) · Quel mécanisme de protection ajouter après le suivi de connexion ? | Lot A. Filtrage à états IPv4, ordre avec NAT et cours sur le retour attendu et l’expiration. | F-ADV-003 / RS-CONNTRACK-J9. Profil 10, faits de filtrage version 12 et échéances virtuelles dans le checkpoint. | Les exercices J5 gardent le filtrage existant. La classe ne peut pas suivre un flux de son établissement à son expiration. |
| [D-021](D-021-collaboration-j9.md) · Le cours doit-il prévoir une simulation partagée ou une remise de rapport à l’hôte ? | Édition locale avec hôte, baux, conflits et copies. La simulation de chaque participant demeure locale. | F-ADV-005 / RS-COLLAB-J9. Contrat de session indépendant, transport dans le pont, transactions dans l’éditeur. | Les participants s’échangent des fichiers et arbitrent les modifications à la main. La recette sur deux postes demeure un prérequis de livraison. |
| [D-022](D-022-navigateur-j9.md) · Quel budget de téléchargement retenir pour un établissement qui distribue l’atelier ? | Atelier statique avec moteur commun, IndexedDB, onglet propriétaire et projet échangeable avec le bureau. | F-ADV-006 / RS-WEB-J9. Adaptateur des services hôte et stockage propre au navigateur. Formats de projet et de trace communs. | L’atelier de bureau reste le point d’entrée. Le travail hors ligne après chargement, sans installation native, attend sa livraison. |

## Compatibilité entre les tranches

Les évolutions de données IPv6, VLAN/STP et filtrage activées par le projet
partagent le profil de projet 10 `sns-educational-advanced-v1`. Chaque
nouveau champ est facultatif dans ce profil. Le projet promeut sa version
quand une transaction introduit une de ces données et garde la version
lorsqu’une autre transaction retire la dernière. Les projets 1–9 se relisent
dans leur profil et refusent les nouveaux champs. Les lots ajoutent leurs
contrats au même profil 10 de façon incrémentale.

Les faits existants gardent leur version. Les faits propres aux familles J9
utilisent un discriminant stable et la version 12, avec extensions de schéma
par famille. Scénario réseau 2, journal et checkpoint conservent les
enveloppes existantes et les nouveaux champs d’état sont omis lorsqu’ils
sont vides. Pour un projet IPv4 historique, la trace de référence et les
formats durables restent stables. Chaque intégration vérifie la recette de
compatibilité avant de qualifier son lot.

Les contrats de collaboration utilisent leur version indépendante. La
frontière web concerne l’accès aux services de l’hôte. Les schémas de projet
et de simulation restent partagés avec le bureau.

[Plan des sprints](../SPRINTS.md) · [Contrats portables](../../agnostique/CONTRATS.md)
