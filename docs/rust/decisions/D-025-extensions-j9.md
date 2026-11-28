# D-025 — Extensions J9 acceptées

Décision du 28 novembre 2026. Le périmètre comprend les évolutions
identifiées au-delà des premières tranches de D-023. Les recettes
automatisées accompagnent chaque lot. Les parcours en conditions réelles
interviennent après le développement.

| Exigence | Lot | Périmètre accepté |
| --- | --- | --- |
| F-DOC-006 | RS-SVG-J9 | Export vectoriel de la scène courante avec les vues Icônes et Schéma et les annotations. |
| F-ADV-007 | RS-IPV6-ROUTING-J9 | Routage et routes statiques, passerelle, annonces, SLAAC et DAD, lien local configuré et exercices IPv6 seuls. |
| F-ADV-008 | RS-SWITCHING-EXTENDED-J9 | Sous-interfaces 802.1Q, transport des étiquettes sur le pont explicitement activé, mode de démonstration borné et RSTP pédagogique. |
| F-ADV-009, F-ADV-013 | RS-ADVANCED-NETWORK-J9 | DNS CNAME, PTR, TXT et cache négatif, NAT hairpin et fermeture TCP, routage pédagogique à état de liens. |
| F-ADV-010, F-ADV-011, F-ADV-012 | RS-SECURITY-LESSONS-J9 | Défenses ARP, atelier de fonctions jouets sur les données simulées, HTTPS pédagogique et refus de certificats dans des scénarios synthétiques. |
| F-ADV-014 | RS-COLLAB-CLASSROOM-J9 | Suivi de l’enseignant, simulation partagée par l’hôte, remise explicite de rapports et annulation sélective. |
| F-ADV-015 | RS-WEB-INSTALL-J9 | Installation de l’atelier web, démarrage hors ligne et validation automatisée des mêmes formats et du même moteur. |
| F-ADV-016 | RS-EXT-TRANSFORMS-J9 | Transformations jouets sur le tampon d’une extension active avec capacité déclarée. |
| F-ADV-017 | RS-DEFENCE-MISSIONS-J9 | Missions intégrées de défense ARP et de confiance HTTPS, évaluées à partir des faits du moteur. |

Le projet 11 porte le profil `sns-educational-advanced-v2`. Une transaction
promeut le projet lorsque la nouvelle configuration est employée. Les
versions 1 à 10 gardent leurs profils et leurs formats. L’annulation restaure
le document précédent, version comprise. Les nouveaux faits de simulation
utilisent la version 13. Les versions des faits déjà définis restent
attachées à leurs contrats. Les extensions liées au navigateur, à l’export
et aux sessions peuvent fonctionner avec les versions courantes de projet.

La commutation et IPv6 gardent leur ordre et leurs limites explicites. Les
recettes de protection ARP vérifient les conflits et les décisions de rejet
avec des entrées synthétiques et des métadonnées d’observation. Les
fonctions de chiffrement jouets appartiennent à l’exercice simulé. Le
contrat de la session de classe et sa protection suivent une frontière
indépendante des logiciels simulés.

IndexedDB demeure le stockage retenu. L’application web installable
réutilise le moteur et les formats du bureau. La mesure R-WEB-FRAME du
parcours de la mission donne un 95e percentile de 16,8 ms avec le rendu
accéléré. Ce parcours conserve les lots bornés dans la frame prévus par
D-022. [Mesure et environnement](../../verification/J9-WEB-INSTALLABLE.md)

[Périmètre initial D-023](D-023-execution-sprints-j9.md) ·
[Feuille de route](../../agnostique/ROADMAP.md)
