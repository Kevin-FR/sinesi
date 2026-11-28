# Commutation étendue J9

F-ADV-008 prolonge les choix de D-019 après la tranche initiale de D-023.
La première transaction qui active l’une des fonctions ci-dessous promeut
le projet, avec son accord de comportement `sns-educational-advanced-v2`,
à la version 11. Une annulation restaure la version précédente avec le
reste du projet. Les réglages historiques gardent leur interprétation et
leurs octets. Les faits des parcours étendus utilisent [le contrat 13](../../contracts/switching-extended-event.schema.json).

## Routage IPv4 sur un seul câble

`switching.router_subinterfaces` associe l’identifiant d’une interface
logique au port physique `parent` du même routeur et à son `vid`. Les
interfaces logiques portent chacune un IPv4 statique. Leur port physique
accepte ses propres échanges non étiquetés. Une interface logique se
raccorde par le parent, qui porte le câble du trunk. Chaque paire parent
et VID est unique. Le schéma borne les VID à 1–4094.

La pile IPv4, les routes et la table ARP gardent l’identité de l’interface
logique. Le port physique ajoute l’étiquette à la sortie et dirige à la
réception un VID reconnu vers l’interface logique. Les faits
`vlan.tag_added` et `vlan.tag_removed` indiquent les deux identités. Un VID
inconnu est abandonné. Les sous-interfaces émettent toujours avec une
étiquette. Réserver le VLAN natif du trunk aux échanges non étiquetés du
port physique. Ce profil couvre IPv4 statique sur Ethernet et un seul VID
par trame.

## Transport de VLAN entre instances

`switching.tagged_modems` liste les modems du projet qui utilisent le pont
v2. L’activation du pont reste une action distincte. Les deux extrémités
doivent utiliser le même contrat. Le cadre v2 ouvre avec `SNS-BRIDGE/2` et
transporte des paquets de version 2. L’étiquette facultative conserve le
VID de la trame et le type interne demeure ARP ou IPv4. Le cadrage, les
numéros de séquence monotones et le budget de transit conservent les bornes
du pont. Un port de commutateur relié à un modem accepte le mode trunk
lorsque ce modem est configuré en v2.

Les projets sans modem v2 gardent le dialogue `SNS-BRIDGE/1` et les paquets
de version 1. Un désaccord de version fait échouer l’ouverture de session.
Le moteur valide le VID, le type, la séquence et le budget avant d’injecter
une trame. Le journal enregistre les paquets entrants pour une relecture
hors ligne. Les BPDU restent sur leur liaison simulée.

## Démonstration de boucle

`switching.loop_demo` observe la recirculation des copies dans un projet
câblé sans modem ni arbre couvrant. Le moteur partage un plafond de 24 transits
entre toutes les branches d’une trame initiale. Une branche ne peut pas
reconstituer son budget en recopiant la trame. Une fois la limite atteinte,
`ethernet.dropped` porte la cause `switch.demo_limit`. La garde historique
reste le défaut des projets et conserve sa propre cause.

## RSTP pédagogique

`switching.stp.rapid` sélectionne une variante pédagogique à instance unique
sur Ethernet câblé. Le moteur réutilise l’élection et la file virtuelle de
l’arbre couvrant. Il distingue les rôles racine, désigné et alternatif et
affiche les états rejet, apprentissage et transmission. Les ports
d’extrémité déclarés dans `edge_ports` passent en transmission à la mise
en route s’ils sont raccordés. Un port d’extrémité ne peut pas être relié
à un commutateur ou à un modem. Les autres ports vers un équipement final
utilisent les temporisations de rejet puis d’apprentissage.

Sur une liaison entre commutateurs, le désigné propose sa génération
courante et attend la réponse du voisin. Le voisin n’accepte la proposition
que depuis le port racine élu. Il met au préalable ses ports désignés
entre commutateurs en rejet. L’accord identifie la proposition, le pont et
le port concernés. Un accord périmé ne fait pas transmettre un port. Un
port alternatif reste en rejet jusqu’à une nouvelle élection. L’expiration
virtuelle de la dernière annonce déclenche le changement de chemin. Les
entrées SAT concernées par une notification de topologie expirent à
l’instant de la notification en mode rapide.

Le profil illustre la proposition, l’accord et la synchronisation dans
la topologie du projet. Il conserve les messages pédagogiques de changement
de topologie du moteur STP. Ses BPDU structurées illustrent le protocole
sans servir à l’interopérabilité IEEE, au mélange de versions sur une
liaison ou au calcul de plusieurs arbres par VLAN.

## Parcours et résultats attendus

| Parcours | Résultat attendu |
| --- | --- |
| Deux VLAN et routeur sur un câble | Le ping traverse le routeur. Les VID 10 et 20 apparaissent sur le même câble et les faits de retrait citent deux interfaces logiques. |
| Pont v2 entre deux projets | Le même VID arrive chez le pair, disparaît sur le port d’accès, puis le journal peut être rejoué hors ligne. |
| Triangle en mode démonstration | Un commutateur revoit la même trame et la diffusion se termine par la limite explicite. |
| Triangle RSTP | Les ports d’extrémité transmettent dès le départ, l’accord établit le chemin et l’alternative devient utilisable après l’expiration d’une annonce. |

Au niveau Expert, les réglages se trouvent dans l’inspecteur du routeur,
du modem ou du commutateur. La surbrillance des ports bloqués, la table de
l’arbre et son récit lisent les faits de la même exécution dans l’atelier.
