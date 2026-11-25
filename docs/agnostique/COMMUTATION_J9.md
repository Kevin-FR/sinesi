# Commutation VLAN et arbre couvrant

Le profil avancé de projet version 10 accepte la configuration facultative
`switching`. Les projets 1 à 9 conservent le comportement historique.

| Configuration | Valeur par défaut | Valeurs admises |
| --- | --- | --- |
| Mode de port | Accès au VLAN 1 | Accès à un VID de 1 à 4094, ou trunk |
| Liste du trunk | Renseignée lors du choix du trunk | 1 à 128 VID distincts, dont le VLAN natif |
| VLAN natif | 1 | Un des VID autorisés |
| Coût court STP | 19 | De 1 à 65 535 |
| Prévention de boucle | Garde historique | Un arbre couvrant simplifié, activé par `stp` sur le projet |
| Priorité | 32 768 | Multiples de 4 096 jusqu’à 61 440 |
| Temporisations STP | 2 s, 20 s, 15 s | Hello 1–10 s, âge maximal 6–40 s, délai 4–30 s |

Pour activer STP avec les temporisations standard, le projet contient
`"stp": {}`. Les temporisations rapides sont 1 s, 6 s et 4 s. Les valeurs
doivent satisfaire `2 × (hello + 1) ≤ âge maximal ≤ 2 × (délai − 1)`.
Les ports configurés appartiennent à un commutateur Ethernet. Le port relié à
un modem reste en accès. Un port sans fil garde le VLAN 1 non étiqueté.

Une transaction de topologie introduit ou retire les réglages. La première
configuration active promeut le projet à la version 10. Son annulation
restaure la version précédente. Retirer les réglages par une nouvelle
transaction conserve la version 10. Les copies d’équipements remappent leurs
ports et leurs priorités. La suppression d’un commutateur retire ses réglages.

## Trames, diffusion et apprentissage

Une carte d’hôte ou de routeur émet une trame sans étiquette. Le commutateur
attribue le VID du port d’accès ou du VLAN natif du trunk à l’entrée. Il apprend
l’adresse source dans une table propre au commutateur et au VID. La diffusion
atteint uniquement les ports qui acceptent ce VID. Le trunk transmet le VLAN
natif sans étiquette et les autres VID autorisés avec une étiquette. Le champ
`frame.vlan` porte le VID. Le champ `ether_type` conserve son type interne.

Une étiquette sur un port d’accès produit `vlan.ingress_mismatch`. Une trame
étiquetée reçue par un hôte produit `vlan.tagged_to_host`. Le trunk refuse
un VID non autorisé avec `vlan.not_allowed`. Quand les VLAN natifs diffèrent,
le voisin classe la trame selon son propre VLAN natif et le fait
`vlan.native_mismatch` expose les deux paramètres. Un routeur joint deux
VLAN par ses interfaces physiques sur deux ports d’accès.

Les faits VLAN utilisent le contrat version 12. La table par VLAN, ses
échéances et les trames en transit appartiennent à l’état du réseau simulé
et sont reconstruits par le rejeu du checkpoint.

## Élection et reconvergence

Chaque commutateur annonce son identifiant numérique de pont sur les
ports désignés. Une configuration BPDU transporte la racine annoncée,
le coût, le pont émetteur, le numéro de port, l’âge, les temporisations et
les indicateurs TC et TCA. Le port racine minimise ces critères après
ajout de son coût local. Le commutateur compare ensuite ses annonces
aux annonces reçues pour désigner ou bloquer ses autres ports.

Les BPDU restent sur la liaison voisine, avec l’encapsulation LLC
`42:42:03` et l’adresse de groupe `01:80:c2:00:00:00`. Un port bloqué
reçoit les annonces de son voisin. Les données attendent la transmission.
L’écoute et l’apprentissage prennent chacun le délai configuré. Une
notification de changement gagne la racine et les annonces signalent
le changement le temps de raccourcir le vieillissement de la table MAC.

La cadence des annonces, les transitions de port, l’expiration de l’annonce
et la table MAC suivent la file virtuelle. Le profil conserve la garde
historique quand STP est désactivé. En mode STP, le budget de traversée borne
toujours les ressources et les états de port décident du chemin des données.
Cette instance simplifiée sert aux exercices de boucle sur des câbles.
