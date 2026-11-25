# D-017 — Contrat d’extensions pédagogiques J8

RS-EXTENSIONS-J8, F-EXT-001 à F-EXT-004 et F-EXT-006.

Les modèles historiques utilisent une classe client ou serveur et une socket
simulée. Le point d’extension web produit une réponse dans le serveur. Le
contrat Sinesi conserve ces rôles. Leurs sources et classes historiques
restent des pièces inactives dans le rapport d’import.

L’hôte J8 interprète des instructions pédagogiques bornées. Le prototype
représente une invocation par un compteur, une mémoire d’octets, des sources
compilées et une liste bornée d’événements. Il reçoit les octets d’une socket
virtuelle, d’une requête HTTP ou de la saisie du client. La lecture facultative
passe par le VFS de l’hôte simulé. Le moteur reprend l’unique résultat via son
transport ou serveur HTTP courant. Les budgets sont des nombres déterministes.

Wasmtime figurait comme piste de prototype dans le plan initial. Les modèles
client, serveur et page n’ont besoin que de transformations et d’effets bornés.
Le petit interpréteur offre les mêmes frontières sur le moteur sans interface
et l’atelier, sans compilateur externe ni dépendance tierce supplémentaire.
Les capacités autorisées sont énumérées. L’interpréteur ne reçoit aucun
objet capable de lire un fichier ou d’ouvrir une socket du système.
