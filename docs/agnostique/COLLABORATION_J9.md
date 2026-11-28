# Édition partagée en classe

La [session de classe protégée](COLLABORATION_CLASSE_J9.md) décrit le mode
ajouté par F-ADV-014. Ce document décrit l’édition d’équipe.

Une instance décide de l’ordre des intentions d’édition. Chaque
participant rejoint explicitement la session avec un pseudonyme et reçoit
le projet, la révision et le compteur d’identités de l’éditeur. Le projet
sauvegardé contient les seules données de l’atelier. Le compteur, les baux
et les pseudonymes appartiennent à la session.

## Intention et résultat

Le protocole d’édition 1 transporte la version de projet et le profil à
la jonction. Les deux valeurs concordent avec le projet que l’instance
hôte ouvre à la classe. Une intention contient un identifiant de commande,
la révision observée et l’opération. Le participant est identifié par sa
connexion et attribué par l’hôte. Une intention ne porte pas un auteur
déclaré par son émetteur.

Les deux extrémités utilisent la transaction de l’éditeur. Les identités
ajoutées et les identités omises font partie du résultat. La référence
est l’empreinte SHA-256 du projet commun, au format JSON canonique UTF-8
avec les clés d’objet triées et l’ordre des tableaux conservé. La révision
et le compteur d’identités sont des entiers décimaux en chaînes.

| Intention | Transaction et périmètre lu par l’hôte |
| --- | --- |
| Déplacer ou aligner | Position des objets existants. Le déplacement simple prend la dernière position acceptée. |
| Ajouter un équipement ou une annotation | Édition habituelle avec l’allocateur de l’hôte. |
| Configurer un équipement ou changer son symbole | Équipement, ports et liaisons concernés. L’intention de configuration requiert le bail. |
| Configurer la commutation | Configuration commune du projet. |
| Câbler et débrancher | Extrémités, propriétaires et liaisons concernées. |
| Supprimer ou dupliquer | Sélection, identités de ses ports et objets affectés par la transaction. |
| Modifier une annotation | Annotation identifiée. |
| Appliquer les données de simulation | Transaction de retour vers le projet, sur la révision observée et les seuls équipements couverts par les baux du demandeur. |
| Annuler ou rétablir | Dernière opération de l’auteur, si aucun autre participant ne l’a dépassée. |

L’hôte accepte une intention construite sur une révision antérieure si
son périmètre et les transactions intervenues sont disjoints. Il rejette
une révision future, une intersection, un bail absent ou la validation
refusée par l’éditeur. Le rejouement d’un identifiant avec le même contenu
renvoie la décision d’origine. Avec un autre contenu, cet identifiant est
refusé. Aucun de ces refus n’incrémente la révision.

## Baux et reprise

Un bail exclusif donne 120 secondes réelles d’inactivité à l’auteur pour
configurer un équipement. Fermer sa fiche, quitter la session ou expirer
libère ce bail. L’hôte diffuse le propriétaire courant du bail et sa date
limite de session. Les répliques comparent l’empreinte après chaque
application. Un désaccord impose un nouvel instantané.

Pendant une simulation locale, les modifications distantes attendent
dans une file bornée. À la reprise de la conception, l’instance applique
les modifications dans l’ordre. Un débordement déclenche une demande
d’instantané. Les données durables produites par la simulation suivent la
même règle de révision et de bail. Après perte de l’hôte, le participant
peut enregistrer sa dernière révision reçue dans une copie.

## Limites de la session

La jonction manuelle vise une adresse locale choisie et un code temporaire
de session. Les messages entrent après authentification des deux
instances. Les contenus restent visibles sur le réseau local. La session
accepte au plus huit participants. Les files réseau portent 32 messages
chacune, le message sérialisé est borné à 128 Kio et la copie de projet à
8 Mio. Un instantané fragmenté est accepté après contrôle de la taille et
de son empreinte. Les baux et journaux de session restent dans la mémoire
de l’hôte.

Le transport ouvre `SNS-COLLAB/1` dans une session explicitement créée.
Les commandes d’édition, résultats, baux et instantanés suivent
[collab-message](../../contracts/collab-message.schema.json). Le transport
contrôle la présence et la fin de session et borne la durée de la jonction.
Chaque fragment est transporté avec une taille bornée. L’empreinte annoncée
porte sur le message complet. Après annulation ou rétablissement, l’hôte
envoie l’instantané résultant avant le reçu afin que les nouveaux arrivants
retrouvent le même document.

Une session garde 512 décisions de commande. Quand elle atteint cette
borne, l’hôte peut enregistrer le document puis ouvrir une nouvelle session.
L’édition des sources d’extension se fait depuis un projet ouvert
individuellement. Les ressources d’extension déjà présentes voyagent dans
le projet avec leurs états durables.
