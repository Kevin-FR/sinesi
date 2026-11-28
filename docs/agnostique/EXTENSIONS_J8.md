# Extensions pédagogiques — J8

En mode Expert, ouvrir **Extensions…** depuis Construire. Choisir Client TCP,
Serveur écho TCP, Page HTTP dynamique, Serveur de cumul TCP ou Serveur de
diffusion TCP. Renseigner le nom et éditer les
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
`application/vnd.sinesi.extension+json`, référencée par une entrée `extensions`.
L’API 1 garde les trois modèles initiaux. L’API 2 est réservée aux serveurs
TCP et ajoute les instructions de cumul et de diffusion. Le profil de projet
11 accepte l’API 3 et la capacité `transform`. Dans ce profil, l’atelier
Expert propose un modèle de transformation et permet d’éditer sa capacité.
L’API 3 garde les instructions serveur pour les extensions TCP de rôle serveur.
Le manifeste indique
la même version que l’entrée du projet. Un logiciel installé référence l’identifiant de cette entrée par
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
| `accumulate "…"` | Serveurs TCP API 2 ou 3. Lit dans le tampon un entier décimal signé sur 32 bits, ajoute cet entier et un à la somme de la connexion, puis remplace le tampon par la somme en décimal. Si la saisie est invalide, remplace le tampon par le texte fourni et conserve la somme. |
| `broadcast` | Serveurs TCP API 2 ou 3. Adresse le tampon de retour à toutes les connexions établies et ouvertes de ce serveur, émetteur compris. |
| `transform {…}` | API 3 et capacité `transform`. Applique une opération jouet au tampon courant et le remplace par le résultat. Les paramètres sont un objet JSON typé qui indique la méthode et ses valeurs. |
| `read "/chemin"` | Remplace le tampon par les octets du fichier sur le poste simulé. Capacité `read_files`. |
| `event "…"` | Prépare un fait `extension.event`. Capacité `events`. |
| `jump module.sns` | Continue au début du module indiqué. Un saut peut créer une boucle. |
| `return` | Termine l’invocation et remet le tampon au transport TCP ou à la réponse HTTP. |

Le rôle client applique le programme au moment d’envoyer sur une connexion
établie. Le rôle serveur répond aux blocs livrés par TCP, par défaut sur la
même connexion.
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

Le cumul démarre à zéro pour chaque connexion. Il utilise les entiers décimaux
ASCII de `-2147483648` à `2147483647` avec signe facultatif, sans espace. Une
somme qui dépasse cet intervalle revient cycliquement à l’autre extrémité.
Le checkpoint et le rejeu conservent la somme d’une connexion en cours.
La fermeture ou l’arrêt retire cette somme, et le projet durable garde
seulement l’installation inactive.

La diffusion cible jusqu’à 32 connexions virtuelles du serveur, dans l’ordre
stable de leurs identifiants. Le transport contrôle les places disponibles
avant d’envoyer la première copie du bloc. Un dépassement ferme l’installation
avec `extension.stopped`, comme les autres dépassements de quota.

La capacité `transform` reconnaît `caesar`, `vigenere`, `xor`, `rsa`,
`sign` et `verify`. Les primitives sont celles de l’atelier pédagogique.
L’instruction occupe une étape. Les octets d’entrée et de résultat comptent
tous deux dans le budget de copie. Le résultat et les événements préparés
doivent tenir en mémoire. Une clé ou une donnée invalide arrête l’extension
avec `extension.transform_failed`. L’instruction n’accorde aucun accès aux
sockets ni aux fichiers. Le modèle d’écho chiffré utilise les données
reçues sur la connexion que l’utilisateur a démarrée.

```text
input
transform {"method":"caesar","shift":3,"decrypt":false}
return
```

Le [scénario écho et HTTP](../../fixtures/valid/extension-scenario.json)
porte les modèles client/serveur historiques vers ce contrat et illustre
la lecture VFS d’une page. Les limites de segmentation et de cadrage de TCP,
ainsi que les limites HTML, sont celles des protocoles simulés existants.
Les modèles de cumul et de diffusion reprennent les exercices Accumulator et
Broadcast dans ce même atelier. Les [parcours et preuves](../verification/S14-EXTENSIONS-TCP.md)
détaillent l’activation, les deux clients et le rejeu.
