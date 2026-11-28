# D-024 — Portage des exercices TCP de Filius

Décision S14 pour F-EXT-001 à F-EXT-004, F-EXT-006 et RS-EXTENSIONS-J8.
Les deux exercices identifiés en S04 deviennent des modèles de l’atelier.
L’import conserve toujours les pièces historiques sous la forme de données
inactives. [Comparaison S04](../../verification/S04-EXTENSIONS-HISTORIQUES.md)

L’API 2 porte deux instructions réservées aux serveurs TCP. La version dans
l’entrée du projet correspond à celle du manifeste. Un lecteur d’API 1 peut
conserver la ressource et refuser son activation. Les trois modèles initiaux
gardent l’API 1 et leurs octets de projet et de checkpoint.

`sns-extension-host` interprète les deux instructions et applique les quotas
d’invocation. `sns-apps` conserve la somme par installation et connexion
simulée et la retire à la fermeture. `sns-protocols` sélectionne les sessions
ouvertes de l’installation et contrôle les limites du transport avant la
diffusion. La simulation sérialise les sommes présentes pour la reprise.
Le document édité garde les sources, la version et la configuration durable.

Le traitement repose sur les blocs remis par le TCP simulé et les capacités
du serveur déjà prévues. L’interpréteur reçoit des octets et un entier.
Les destinations sont choisies par le transport à l’intérieur de la
simulation. [Contrat et quotas](../../agnostique/EXTENSIONS_J8.md)
