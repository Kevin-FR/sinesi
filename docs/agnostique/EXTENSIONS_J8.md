# Extensions pédagogiques — J8

En mode Expert, ouvrir **Extensions…** depuis Construire. Choisir Client TCP,
Serveur écho TCP ou Page HTTP dynamique. Renseigner le nom et éditer les
sources. **Compiler et intégrer** vérifie les métadonnées, les capacités et
toutes les sources. Une erreur indique le fichier et la ligne. Une compilation
échouée préserve la version déjà intégrée au projet.

Dans Tester, choisir le poste puis **Bureau**. L’extension apparaît dans le
catalogue avec ses capacités déclarées. L’installer, l’activer puis démarrer son service ou connecter son
client. Le bouton de désactivation ferme ses sockets virtuelles. La
désinstallation retire le logiciel du poste. Depuis Construire, retirer
l’extension du projet après l’avoir désinstallée des postes qui l’utilisent.
L’annulation de l’édition du projet fonctionne aussi pour les extensions.

## Données portables

Le projet conserve les sources et la déclaration dans une ressource
`application/vnd.sinesi.extension+json`, référencée par une entrée `extensions`
d’API 1. Un logiciel installé référence l’identifiant de cette entrée par
`config.sinesi_extension`. La sauvegarde conserve l’installation et
`enabled: false`. Chaque nouvelle simulation exige sa propre activation.
Une version incompatible reste visible et la demande d’activation est refusée.
Les pièces conservées par l’import Filius ont leur format et leur provenance
d’origine. L’hôte d’extensions n’interprète que le format Sinesi.

L’activation est une commande d’exécution. Elle est enregistrée pour les
reprises et les rejeux. Une action explicite de lancement d’un scénario,
de reprise ou de rejeu applique les commandes enregistrées à leurs instants
virtuels. Le chargement d’un projet seul ne lance aucun service personnalisé.

## Contrat d’exécution

Chaque source `.sns` comporte une instruction par ligne. Les lignes vides et
celles commençant par `#` sont ignorées. Les chaînes entre guillemets suivent
les règles JSON. Le manifeste désigne le fichier d’entrée.

| Instruction | Effet |
| --- | --- |
| `input` | Charge la saisie du client, le bloc d’octets reçu par le serveur TCP ou le corps de la requête HTTP. |
| `text "…"` | Remplace le tampon par du texte UTF-8. |
| `append "…"` | Ajoute du texte au tampon. |
| `read "/chemin"` | Remplace le tampon par les octets du fichier sur le poste simulé. Capacité `read_files`. |
| `event "…"` | Prépare un fait `extension.event`. Capacité `events`. |
| `jump module.sns` | Continue au début du module indiqué. Un saut peut créer une boucle. |
| `return` | Termine l’invocation et remet le tampon au transport TCP ou à la réponse HTTP. |

Le rôle client applique le programme au moment d’envoyer sur une connexion
établie. Le rôle serveur répond aux blocs livrés par TCP, sur la même connexion.
Les deux déclarent `tcp`. Le rôle page déclare `http` et répond au chemin GET ou
POST déclaré dans le manifeste. Le navigateur affiche la réponse avec le
rendu HTML simulé usuel. Le VFS est celui du poste courant et la seule opération
sur ses fichiers est la lecture. Les instructions ne reçoivent ni descripteur
hôte, ni API de processus, ni accès à une socket du système.

Le manifeste fixe un budget de 1 à 1024 instructions et de 1 à 65 536 octets
utiles pour le tampon et les événements d’une invocation. Il contient au plus
8 fichiers et 32 768 octets de texte source au total. Un projet contient au
plus 32 ressources d’extensions. Une invocation prépare au plus 16 événements
de 256 octets et publie ses effets en cas de succès. Le total des octets
copiés par ses instructions ne dépasse pas quatre fois son budget de
mémoire. Une réponse qui ne tient plus dans le tampon d’émission de la
connexion compte comme un dépassement. Le nom et les événements refusent les
caractères de contrôle et de mise en forme Unicode. Un dépassement arrête
l’extension, ferme les sockets de cette installation et produit
`extension.stopped`. Une nouvelle activation est explicite. Les autres
logiciels et le temps virtuel continuent.

Le [scénario écho et HTTP](../../fixtures/valid/extension-scenario.json)
porte les modèles client/serveur historiques vers ce contrat et illustre
la lecture VFS d’une page. Les limites de segmentation et de cadrage de TCP,
ainsi que les limites HTML, sont celles des protocoles simulés existants.
