# T04 et S14 — Revue de parité J8

Revue des preuves disponibles le 22 novembre 2026 sur macOS arm64. La
[porte J8](../agnostique/ROADMAP.md#j8--extensions-et-fermeture-de-la-parité)
reste ouverte. Les 11 exigences J8 gardent leurs preuves. Deux exigences de
livraison J7 et la réception R-EXT de la version transférée restent ouvertes.

| Exigence | Lot propriétaire | Preuve disponible et décision |
| --- | --- | --- |
| F-NFR-008 | RS-QUALITY-J0 | Les dossiers J0–J8 sont reliés à leurs exigences et lots. Les deux réserves J7 sont identifiées par le contrôle des registres et reprises dans le verdict S13. [S13](S13-LIVRAISON-J7.md) |
| F-NFR-009 | RS-QUALITY-J0 | Les décisions de provenance désignent le dépôt d’origine des polices, leurs notices et la sélection d’icônes. Les fichiers embarqués ont été rapprochés de leur inventaire local. [Décision de provenance](../rust/decisions/D-007-provenance.md) |
| F-EXT-003 | RS-EXTENSIONS-J8 | L’activation explicite est déjà démontrée sur le Mac de préparation. Les données historiques restent inactives après import. Il reste à exécuter R-EXT sur le Mac receveur. [S04](S04-EXTENSIONS-HISTORIQUES.md) · [R-EXT macOS](J8-EXTENSIONS.md) |
| F-EXT-006 | RS-EXTENSIONS-J8 | Les preuves locales couvrent capacités, quota et installation. La copie transférée attend son ouverture et l’échange TCP de réception. [Recette S08](R-EXT-TRANSFERT-MACOS.md) |
| F-ADV-004 | RS-UX-J8 | L’épreuve DNS produit les mêmes corrections dans l’atelier et le CLI aux trois étapes. Les étoiles restent dans le profil de l’élève. [S05](S05-MISSION-DNS.md) |
| Recettes LAN à pont | RS-QUALITY-J0 | R-LAN, R-TCP, R-FICHIERS, routage, DHCP, NAT, mail, P2P et deux instances du pont sont couverts par l’index macOS. [S12](S12-RECETTES-RESEAU-MACOS.md) |

## Réserves de fidélité

| Cas | Comportement de référence | Propriétaire et décision nécessaire |
| --- | --- | --- |
| Accumulator | Le service conserve une somme arithmétique par connexion. Le nouveau modèle écho couvre le dialogue client/serveur et sa transformation de réponse. | RS-EXTENSIONS-J8. Accepter la substitution pour cet exercice ou spécifier un modèle déclaratif borné de cumul, puis exécuter sa recette. |
| Broadcast | La classe historique remet un message aux autres connexions TCP ouvertes. Le modèle écho répond sur la connexion d’origine. | RS-EXTENSIONS-J8. Accepter cette divergence ou définir un modèle de diffusion bornée et vérifier les destinataires. |
| Transfert J8 | Les octets du dossier ont été vérifiés sur le Mac de préparation. | RS-EXTENSIONS-J8, S08. Sur le second Mac, ouvrir la copie, vérifier l’état inactif, activer le serveur, obtenir `Bonjour!`, enregistrer puis rouvrir. |
| Livraison J7 | La matrice historique identifie les paquets et leur portée. | RS-PLATFORM-J7 et RS-QUALITY-J7, S09/S10. Joindre les preuves de la session Windows. |

La revue s’appuie sur les commandes effectivement exécutées dans les
journaux liés. Les archives de référence ont été consultées en lecture.
