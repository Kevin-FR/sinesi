# D-019 — VLAN 802.1Q et prévention normalisée des boucles (J9)

**Mise en œuvre.** Le périmètre retenu et ses choix de compatibilité sont fixés dans [D-023](D-023-execution-sprints-j9.md). Le cadrage initial ci-dessous garde la trace des options étudiées.

**Statut : proposée** (17 novembre 2026). F-ADV-002 / RS-FUTURE-J9.
Aucune implémentation, aucune dépendance ni aucun contrat ne sont encore modifiés.
Cette décision fixe le périmètre et la fidélité avant toute tranche de code, comme
l’exige la [feuille de route J9](../../agnostique/ROADMAP.md#j9--évolutions-optionnelles).

Critère d’acceptation visé : « Deux VLAN restent isolés et une boucle est traitée
par le protocole retenu. » Le [cahier des charges](../../agnostique/CAHIER_DES_CHARGES.md#niveau-de-fidélité)
exclut la prévention normalisée des boucles de la parité; ce lot n’en change pas
la porte de sortie J8.

## Constat

### Sinesi (chemin appelé)

`sns-protocols`, `Network::switch`, réalise le profil [LAN_J1](../../agnostique/LAN_J1.md) :

- apprentissage de la MAC source sur le port d’entrée, SAT indexée par
  `(commutateur, MAC)`, rétention par commutateur (`LanConfig::sat_retention_us`,
  1 µs–24 h, défaut 300 s) et expiration gardée par date en temps virtuel;
- destination connue : transmission au seul port appris; inconnue ou broadcast :
  diffusion aux autres ports câblés (et réémission sur le port sans fil d’entrée);
- protection pédagogique : mémoire `seen` des couples `(commutateur, frame_id)`
  bornée à 65 536 entrées et budget `remaining_hops` de 64 traversées, non
  sérialisé. Un doublon produit `ethernet.dropped` / `switch.loop_detected`;
- faits `switch.sat.learned`, `switch.forward`, `switch.flood`, trame structurée
  `frame_id`, MAC source/destination, `ether_type` (0x0800 ou 0x0806), charge
  utile; aucune étiquette, aucune BPDU.

Conséquence observable : une topologie redondante fonctionne déjà. Chaque
commutateur traite la première copie d’une trame, apprend selon le chemin le plus
rapide et abandonne les suivantes. Ce n’est ni STP ni RSTP; LAN_J1 l’annonce.
Le test `loop_protection_is_bounded_and_explained` (`crates/sns-engine/tests/lan.rs`)
et la [recette J1](../../verification/J1.md) en sont la preuve.

### Filius 2.14 (lecture seule, chemin appelé)

Le référentiel ne connaît ni VLAN ni STP. `SwitchPortBeobachter.verarbeiteDatenEinheit`
consulte `SwitchFirmware.durchgelaufeneFrames` (`LinkedList<EthernetFrame>`) par
`contains`. Le commentaire annonce un rejet des répétitions dues à un cycle.
Pourtant, le chemin appelé ne le garantit pas :

- `EthernetFrame` et `ProtocolDataUnit` ne redéfinissent pas `equals`;
  `contains` compare donc des identités d’objet (`sameContent` existe, mais il ne
  sert qu’au `Lauscher` et à la vue des couches);
- `SimplexVerbindung.run` livre `SerializationUtils.clone(frame)` à chaque
  traversée de câble, donc une copie revenue par la boucle est un nouvel objet;
- la liste n’est jamais vidée, pas même par `starten()` (qui ne réinitialise que
  la SAT).

Il faut s’attendre à ce qu’une boucle de commutateurs entretienne une diffusion
dans le référentiel, avec une mémoire croissante. Cette lecture reste à
confirmer par une manipulation du binaire 2.14 (voir R-COMPAT-03). La preuve
historique citée par F-L2-004 dans le catalogue (ligne 97 de `SwitchFirmware`)
désigne la déclaration, pas l’effet. Il faudra documenter l’écart dans le
registre si la manipulation le confirme. Ce document ne le modifie pas.

Aucun projet `.fls` ne peut donc contenir de configuration VLAN/STP; l’import
historique n’est pas concerné.

## Options examinées

| Option | Intérêt | Coût / risque | Décision |
| --- | --- | --- | --- |
| A. Garder seulement la déduplication | Zéro coût, compatibilité totale | Aucun protocole, ne satisfait pas F-ADV-002 | Reste le **défaut** |
| B. STP 802.1D simplifié, instance unique | Notions enseignées (racine, port racine, désigné, bloqué, états), automate court, temporisations lisibles | Convergence lente (30 s avec les valeurs standard) | **Retenue** |
| C. RSTP 802.1w | Convergence rapide, ports d’extrémité, rôles alterné/secours | Négociation proposition/accord, synchronisation, plus d’états et de tests | Tranche optionnelle ultérieure |
| D. Arbre calculé hors protocole au démarrage | Immédiat | Aucune BPDU ni explication, pas « normalisé » | Rejetée |
| E. PVST+/MSTP (un arbre par VLAN) | Réalisme équipementier | Propriétaire (PVST) ou trop vaste (MST) | Hors périmètre |

## Décision proposée

### 1. Activation explicite, compatibilité stricte

- Les deux fonctions sont **opt-in par projet**. Tout projet existant (versions 1
  à 9, dont `sns-educational-documentation-v1`) et tout import `.fls` gardent
  exactement le comportement J1 : tous les ports en accès VLAN 1, prévention
  `pedagogical` (déduplication actuelle). Leur trace canonique, leurs octets
  enregistrés et leurs checkpoints restent identiques.
- Un nouveau profil de projet **version 10** (nom proposé
  `sns-educational-switching-v1`) n’est appliqué que par une transaction qui pose
  une valeur non par défaut (VLAN, trunk, STP). Les versions de projet existantes
  suivent déjà cette promotion par usage, par exemple dans `sns-topology` et
  `presentation.rs`. L’annulation restaure l’instantané précédent, version
  comprise. Il n’y a pas de rétrogradation implicite quand on revient aux valeurs
  par défaut (question ouverte Q5).
- Les champs nouveaux sont omis lorsqu’ils valent leur défaut, dans le projet, les
  faits et les checkpoints. Un lecteur antérieur refuse la version 10 avec
  `project.unsupported_version`. Aucune migration n’est silencieuse.
- La prévention des boucles est un **choix global du projet**
  (`pedagogical` | `stp`), pas un réglage par commutateur. Mélanger la
  déduplication et des BPDU dans une même boucle rendrait la causalité illisible
  et multiplierait les cas de test.
- Le budget interne de 64 traversées reste actif dans tous les modes. Il borne les
  ressources; ce n’est pas un mécanisme protocolaire. En mode `stp`, la
  déduplication `seen` est désactivée : une boucle mal configurée doit devenir
  visible au lieu d’être masquée (voir Q3 pour le mode « tempête »).

### 2. VLAN 802.1Q — sous-ensemble

| Pris en charge | Simplifié | Non pris en charge |
| --- | --- | --- |
| Port de commutateur en **accès** (un VID 1–4094, défaut 1) ou **trunk** (liste autorisée bornée, VLAN natif défaut 1) | Étiquette réduite au VID; TPID 0x8100 représenté par la présence de l’étiquette, `ether_type` garde le type interne | PCP/DEI, QinQ, GVRP/MVRP, VTP, DTP, négociation automatique |
| SAT indépendante par VLAN : clé `(commutateur, VID, MAC)` | Les hôtes et routeurs n’émettent que des trames non étiquetées | Sous-interfaces de routeur (« router-on-a-stick »), cartes d’hôte 802.1Q (Q4) |
| Diffusion et inondation confinées au VLAN d’entrée | Une trame étiquetée reçue par un hôte est abandonnée avec cause | VLAN sur interfaces sans fil (toujours VLAN 1 non étiqueté) |
| Étiquette visible dans la trace sur les seuls segments trunk, pour les VLAN non natifs | Désaccord de VLAN natif : non bloquant, signalé comme avertissement Expert, fuite observable dans la trace | Pont/modem entre instances étiqueté : port relié forcé en accès (Q6) |
| Routage inter-VLAN par un routeur dont chaque interface est sur un port d’accès | — | — |

Causes d’abandon nouvelles proposées : `vlan.not_allowed` (VID absent de la liste
du trunk), `vlan.tagged_to_host`, `vlan.ingress_mismatch` (trame étiquetée reçue
sur un port d’accès). Le fait `switch.sat.learned` et la SAT exposent `vlan`
uniquement dans le profil 10.

### 3. STP 802.1D simplifié — instance unique

- **Identité de pont** : priorité (défaut 32 768, pas de 4 096) + plus petite MAC
  d’interface du commutateur. Toutes les comparaisons sont numériques et totales
  (ID racine, coût, ID émetteur, ID de port), donc déterministes.
- **Coût de port** : le modèle ne connaît pas le débit. Coût uniforme 19 (table
  802.1D-1998, 100 Mb/s), réglable 1–65 535 par port (Q2 sur les coûts longs
  802.1D-2004).
- **BPDU** : configuration et notification de changement (TCN), adressées à
  `01:80:c2:00:00:00`, charge structurée (racine, coût, émetteur, port, âge,
  temporisations, drapeaux TC/TCA). Le contrat dira comment la trame représente
  l’encapsulation LLC (`ether_type` facultatif + `llc` dans la nouvelle version
  d’événements). Une seule instance (CST), BPDU non étiquetées sur tous les ports
  actifs, trunks compris.
- **Rôles et états** : racine / désigné / bloqué; désactivé, blocage, écoute,
  apprentissage, transmission. Seul l’état transmission relaie des données, et
  l’apprentissage SAT commence en état apprentissage.
- **Temporisations en temps virtuel** : hello 2 s, âge maximal 20 s, délai de
  transmission 15 s par défaut, avec les plages et la contrainte 802.1D
  (`2 × (délai − 1) ≥ âge max ≥ 2 × (hello + 1)`). Un préréglage « rapide »
  utilise les minima légaux (1 s / 6 s / 4 s), soit 8 s de convergence au lieu
  de 30 s, sans sortir de la norme (Q1). Les timers sont des actions de la file
  unique, gardées par date/jeton comme `SatExpire`. La vitesse d’animation ne
  modifie aucun résultat.
- **Changement de topologie** : TCN vers la racine, drapeau TC diffusé pendant
  âge max + délai de transmission, rétention SAT réduite au délai de transmission
  pendant cette fenêtre. La panne d’un lien (pannes J7) est détectée par
  l’expiration de l’âge maximal, sans détection physique instantanée.
- **Simplifications explicites** : pas de port d’extrémité en 802.1D (les ports
  vers les hôtes attendent aussi les deux délais, voir Q1), pas de garde
  BPDU/racine, pas de compteurs de hold-time ni d’agrégation de liens. Les
  routeurs et hôtes ignorent les BPDU sans les relayer.

RSTP reste une tranche ultérieure. Elle réutilisera les mêmes contrats avec un
champ `version` (`stp` | `rstp`) et ses propres recettes.

## Impacts contrats

Tous les nouveaux schémas sont autonomes; les schémas existants restent inchangés.

| Contrat | Changement proposé |
| --- | --- |
| Projet | Version 10 : objet facultatif `switching` (mode de prévention, temporisations/préréglage, priorité par commutateur, mode/VID/liste/natif/coût par port) |
| Commandes API 1 | Transactions de topologie `switch.port.configure`, `switch.stp.configure`, `project.switching.configure`; refus `validation.invalid_vlan`, `validation.invalid_stp_timers` sans mutation |
| Événements | Nouvelle version : trame avec `vlan` facultatif, BPDU, faits `stp.port_state`, `stp.root_changed`, `stp.topology_change`, causes VLAN ci-dessus |
| Checkpoint / enregistrement | Nouvelle version si état STP ou SAT par VLAN présent; reprise d’un checkpoint antérieur inchangée |
| Scénario réseau / missions | Assertions facultatives `vlan_isolated`, `stp_port_role` (tranche UI/missions, Q7) |
| Rapport PDF / export de scène | Tableau des ports VLAN et état STP dans la section configuration |
| Import Filius | Aucun : rien à convertir |

## Impacts interface

- **Niveau Élève** : palette, câblage et consignes inchangés. Un projet sans VLAN
  ni STP s’affiche exactement comme aujourd’hui, et les références d’image
  existantes ne bougent pas. Si une mission ou un enseignant fournit un projet
  VLAN/STP, l’élève voit :
  - une pastille de VLAN sur chaque port, avec une couleur doublée d’un numéro
    lisible;
  - un marqueur « port bloqué » à l’extrémité du câble, avec une forme et un nom
    accessible, pas seulement une couleur;
  - des phrases du « voyage du paquet » : étiquette ajoutée ou retirée sur la
    liaison entre commutateurs, trame arrêtée par un port bloqué, commutateur
    qui écoute le réseau avant de transmettre, avec le délai restant.

  La configuration reste réservée au niveau Expert.
- **Niveau Expert** : l’inspecteur du commutateur permet de régler le mode par
  port, le VID, la liste autorisée, le VLAN natif et le coût. L’onglet STP
  affiche les identités de pont, la racine, le port racine, les rôles, états et
  temporisations. La SAT gagne une colonne VLAN, et la trace affiche le VID et
  le détail des BPDU, avec un filtre BPDU masqué par défaut au niveau Élève.
- **Vues Icônes et Schéma** : les marqueurs de port et de VLAN existent dans les
  deux vues, avec les identifiants de widgets stables. L’animation des paquets
  gagne une teinte BPDU distincte des quatre teintes existantes.
- **Langues** : toutes les clés sont dans le catalogue FR EN ES IT PT DE. Les
  sigles VLAN, STP et BPDU ne sont pas traduits; « accès », « trunk », « port
  bloqué » et « racine » le sont. Aucune traduction ne sert de discriminant.

## Recettes de vérification

| Recette | Vérification |
| --- | --- |
| R-VLAN-01 | Un commutateur, A/B en VLAN 10 et C/D en VLAN 20, même sous-réseau IPv4 : A→B réussit. A→C échoue par `arp.timeout`, et ni C ni D ne reçoivent la diffusion ARP. |
| R-VLAN-02 | Deux commutateurs reliés par un trunk : le VID n’apparaît que sur le segment trunk, et la SAT sépare les VLAN pour une même MAC. |
| R-VLAN-03 | Routage inter-VLAN par un routeur à deux interfaces d’accès : le ping traverse le routeur, et le TTL est décrémenté. |
| R-VLAN-04 | VLAN absent de la liste du trunk → `vlan.not_allowed`. Désaccord de VLAN natif → avertissement Expert et fuite tracée. |
| R-STP-01 | Triangle de trois commutateurs en mode `stp` : racine et port bloqué attendus selon priorité/MAC. Il n’y a aucun `switch.loop_detected`, et le ping réussit après la convergence à la date virtuelle exacte attendue. |
| R-STP-02 | Panne du lien racine : reconvergence après âge max + 2 × délai, TCN, SAT raccourcie, puis reprise du ping. Les dates sont vérifiées en µs. |
| R-STP-03 | Changer la priorité change la racine. Les temporisations invalides sont refusées sans mutation. |
| R-STP-04 | Même graine et mêmes entrées, pas à pas puis deux vitesses : hash de trace canonique identique. Dix cycles arrêt/démarrage ne laissent aucune BPDU fantôme. |
| R-COMPAT-01 | Corpus : fixtures `contracts/`, exemples intégrés, missions et import des 18 exemples Filius. Résultats identiques à l’octet pour le projet réenregistré, le hash de trace et les checkpoints, avant et après le lot. |
| R-COMPAT-02 | Un projet version 10 est refusé par un lecteur version 9. Annuler la première configuration VLAN rend la version 9. |
| R-COMPAT-03 | Manipulation documentée de Filius 2.14 sur un triangle de commutateurs, pour confirmer ou infirmer la lecture du chemin appelé (ci-dessus). |
| R-UI-VLAN | `cargo xtask ui` : scène VLAN/STP en Élève et Expert, vues Icônes/Schéma, six langues. Revue des nouvelles références; les références existantes sont inchangées. Contrôle clavier et nom accessible des marqueurs. |

La [matrice de fidélité](../../agnostique/FIDELITE.md) recevra une section
« pris en charge / simplifié / non pris en charge » reprenant les tableaux §2 et
§3 avant toute déclaration `verified`.

## Tranches proposées

1. **T0 — contrats et profil portable** : `docs/agnostique/COMMUTATION_J9.md`,
   schémas, fixtures, ligne de fidélité. Création de tâches `RS-VLAN-J9` et
   `RS-STP-J9`, issues de RS-FUTURE-J9, dans les registres. Pas de code moteur.
2. **T1 — VLAN moteur et CLI** : modèle, validation, transactions, commutation
   par VLAN, faits. R-VLAN-01 à 04 et R-COMPAT-01/02.
3. **T2 — VLAN interface** : inspecteur Expert, marqueurs, trace, récit, six
   langues, R-UI-VLAN (partie VLAN).
4. **T3 — STP moteur** : BPDU, élection, états, timers, TCN, mode global.
   R-STP-01 à 04 et R-COMPAT-01 relancée.
5. **T4 — STP interface, missions et rapports** : table STP, marqueurs, filtre
   BPDU, assertions de mission, section PDF, R-UI-VLAN complète.
6. **Optionnel** : RSTP, sous-interfaces de routeur, mode « tempête »
   démonstratif.

Chaque tranche relance R-COMPAT-01. F-ADV-002 ne passe `verified` qu’après T3
(isolation et boucle traitée), avec les preuves de T1 et T3.

## Risques

| Risque | Réduction |
| --- | --- |
| Régression des projets existants (octets, traces, images) | Opt-in, champs omis par défaut, corpus R-COMPAT à chaque tranche, références UI intactes |
| Volume de trace des BPDU : 100 commutateurs × 8 ports toutes les 2 s approchent la limite de 100 000 faits en quelques minutes virtuelles | Faits BPDU filtrables, masqués par défaut au niveau Élève, mesure de charge sur la référence J1 |
| Convergence de 30 s : un ping immédiat échoue et déroute l’élève | Préréglage « rapide » légal, message d’état « le commutateur écoute », avance du temps virtuel |
| Coût du clone transactionnel de l’état réseau, qui grossit (SAT par VLAN, état STP) | Mesure avant/après sur la charge J1, bornes de 65 536 entrées par famille conservées |
| Nondéterminisme d’un départage | Ordre total sur des identifiants numériques, tests de permutation de l’ordre des liens |
| Promesse implicite de conformité 802.1Q/802.1D | Matrice de fidélité explicite, aucune revendication de conformité |
| Surcharge cognitive collège/lycée | Configuration Expert seulement, visuel Élève limité à la lecture |
| Interactions avec pannes J7, sans fil, pont entre instances | Cas listés en recette T3; sans fil et pont non étiquetés dans ce lot |
| Preuve historique F-L2-004 fragile | R-COMPAT-03, puis écart consigné dans le registre si confirmé |

## Questions ouvertes

- **Q1.** Temporisations STP par défaut : standard (30 s) ou préréglage « rapide »
  (8 s)? Faut-il admettre des ports d’extrémité immédiats (emprunt RSTP)?
- **Q2.** Coûts de port courts (1998, 19) ou longs (2004, 200 000)?
- **Q3.** Offrir un mode « sans prévention » pour montrer une tempête? Il faudrait
  un plafond de démonstration distinct de la saturation actuelle, qui annule
  l’événement.
- **Q4.** Inclure les sous-interfaces 802.1Q de routeur dans la tranche VLAN?
- **Q5.** Rétrograder en version 9 un projet revenu entièrement aux valeurs par
  défaut, ou garder la version 10?
- **Q6.** Transporter l’étiquette à travers le pont entre instances (contrat du
  pont versionné)?
- **Q7.** Ajouter des missions VLAN/STP au catalogue intégré, et à quel niveau?
