# D-021 — Édition collaborative en classe (J9)

**Mise en œuvre.** Le périmètre retenu et ses choix de compatibilité sont fixés dans [D-023](D-023-execution-sprints-j9.md). Le cadrage initial ci-dessous garde la trace des options étudiées.

Statut : **proposée** — 17 novembre 2026. F-ADV-005 / RS-FUTURE-J9.
Aucun code, aucune dépendance et aucun registre ne changent avec ce document.
Sur acceptation, une tâche dédiée (identifiant neuf, par exemple `RS-COLLAB-J9`)
est créée et F-ADV-005 reçoit des critères détaillés. La décision ne bloque pas
la porte de sortie J8 (ROADMAP, « J9 ne bloque pas la parité »).

## Contexte vérifié dans le dépôt

- **Transactions.** `sns-topology::Editor::apply(expected_revision, Edit)` refuse
  une révision périmée (`state.revision_conflict`), valide le projet entier puis
  incrémente `revision`. L’annulation est une pile d’**instantanés complets**
  (100 niveaux), globale au document. `Edit` dérive `Clone, Debug` seulement : ce
  n’est pas un format d’échange. Les identités et MAC créées dépendent d’un
  compteur `serial` interne à l’éditeur, non persisté; le code de duplication ne
  lit ni horloge ni aléa, donc le rejeu est déterministe à état + compteur égaux.
- **Autre chemin d’écriture.** `accept_runtime`/`accept_applications` réinjectent
  dans le projet des changements faits en simulation (logiciels, fichiers,
  passerelle, pare-feu, symboles), hors de `Edit`.
- **Gros grain.** `Edit::Configure(Box<Device>, LanConfig)` remplace un équipement
  entier : deux configurations concurrentes du même équipement perdraient l’une
  d’elles sans arbitrage.
- **Pont.** `sns-bridge` est le seul crate autorisé à ouvrir des sockets de l’OS.
  `SNS-BRIDGE/1` : ligne d’accueil, longueur 4 octets réseau + JSON, 128 Kio max,
  files de 32, pas d’authentification ni de chiffrement, activation explicite
  uniquement en simulation, fermeture au retour en conception. Il transporte des
  trames simulées, pas des documents.
- **D-009.** Un seul travail de stockage à la fois hors de la frame; verrou par
  instance; la récupération n’est pas une VM.
- **D-016.** Les missions sont des fichiers ouverts par le chemin de remplacement
  de document; étoiles en préférence utilisateur; réparations par transactions
  ordinaires.
- `sha2` est déjà une dépendance du workspace.

## Décision

### 1. Modèle : instance hôte sur le réseau local, aucun service cloud

Une instance Sinesi ordinaire (en général le poste enseignant, possiblement un
poste élève pour son équipe) devient **hôte** d’un document partagé. Les autres
instances le **rejoignent** sur le réseau local. Pas de serveur dédié, de compte,
d’annuaire ni de relais Internet : AGENTS.md interdit d’en introduire sans
décision, et celle-ci les écarte. Un service cloud ne pourrait être réexaminé que
par une décision distincte, avec analyse RGPD de l’établissement.

Bornes initiales : un document par hôte, **8 participants** hôte compris
(groupe ou îlot). Plusieurs équipes = plusieurs hôtes. La diffusion à toute la
classe (30 postes) est une tranche ultérieure en lecture seule (§ 9, T5).

### 2. Granularité : transactions existantes séquencées par l’hôte

L’hôte est l’**unique séquenceur**. Il possède le seul `Editor` faisant autorité.

1. Un participant envoie une **intention** : version de contrat, identifiant de
   commande (déduplication comme `command_id`), révision de base, transaction.
2. L’hôte calcule l’**empreinte** de l’intention (identifiants d’équipements,
   interfaces, liens, annotations lus ou modifiés) et la compare aux empreintes
   des transactions acceptées depuis la révision de base.
   - Empreintes disjointes : l’hôte la rejoue via `Editor::apply` sur la révision
     courante (rebasage trivial). La validation complète reste celle de l’éditeur.
   - Intersection, validation refusée ou bail détenu par un autre : **rejet
     explicite** `collab.conflict` avec les identifiants en cause, l’auteur et la
     révision concurrents. L’intention reste proposée au participant pour la
     reformuler; rien n’est fusionné en silence.
3. L’hôte diffuse la transaction **acceptée** : révision, auteur (pseudonyme de
   session), intention, `EditResult` (identités créées) et **empreinte SHA-256 du
   projet canonique** après application.
4. Chaque réplique rejoue par le même `Editor::apply`. Une empreinte divergente
   déclenche une resynchronisation par instantané complet et un diagnostic
   `collab.desync`; ce cas doit rester un bogue détectable, pas un chemin normal.

Seul `Move` (coordonnées sans incidence réseau) est en « dernier écrivain gagne »;
c’est l’unique exception, documentée dans le profil portable.

**Baux par équipement.** Ouvrir la configuration d’un équipement demande un bail
à l’hôte. Il est exclusif, visible des autres, relâché à la fermeture du panneau,
à la déconnexion ou après 120 s réelles sans activité (temps réel acceptable :
ce n’est pas un temps de protocole). Sans bail, une intention `Configure` est
refusée. Cela traite la perte de mise à jour du gros grain sans découper `Edit`.

**Contrat d’intention distinct de l’enum.** Le format d’échange est un schéma
versionné (`collab-message`) traduit vers `Edit`; l’enum interne ne devient pas
un format de fil. Le compteur `serial` fait partie de l’état transmis à la
jonction pour que le rejeu produise les mêmes identités et MAC.

**CRDT écarté.** Les invariants sont globaux (validation entière, ports occupés,
références, 8 Mio), les transactions ne commutent pas (duplication, suppression
en cascade) et un CRDT exigerait une bibliothèque nouvelle plus un second modèle
du projet — contraire à « pas de double implémentation ». Le séquenceur réutilise
le chemin existant et rend les conflits visibles, ce que demande le critère
d’acceptation de F-ADV-005.

**Annuler/rétablir.** La pile d’instantanés est globale : annuler en session
pourrait défaire le travail d’un autre. En session, « Annuler » n’est accepté par
l’hôte que si la dernière transaction acceptée est celle du demandeur; sinon rejet
explicite (« une modification plus récente de Poste 3 empêche l’annulation »).
L’annulation sélective (inverse calculé) est reportée.

### 3. Simulation : locale à chaque instance

La règle métier 4 (topologie verrouillée en simulation) est conservée.

- Chaque participant peut lancer **sa propre** simulation sur la révision courante.
  Le moteur reste local, déterministe, sans entrée réseau supplémentaire.
- Pendant sa simulation, son éditeur est verrouillé; les transactions reçues sont
  mises en file locale bornée et appliquées au retour en conception (qui invalide
  déjà la génération). Un débordement force une resynchronisation par instantané.
- Les modifications issues de la simulation (`accept_runtime`) deviennent, au
  retour en conception, une intention ordinaire soumise à empreinte et bail.
- Le modem existant reste une fonction indépendante; il n’est pas utilisé pour la
  collaboration et la collaboration n’active jamais le modem.

**Simulation partagée** (un moteur hôte, projections diffusées, commandes des
participants journalisées comme entrées externes à la manière de `bridge.input`)
: reportée à une décision ultérieure. Elle exige un contrat de flux de projections,
une politique de débit de traces et une recette de rejeu multi-auteurs.

### 4. Confidentialité des élèves

- **Aucune donnée hors de l’établissement** : pas de service tiers; refus de
  connexion vers ou depuis une adresse non privée (§ 5).
- **Pseudonyme de session** court (par défaut « Poste N »), avec un avertissement
  de ne pas saisir nom et prénom. Il n’est jamais écrit dans le fichier de projet,
  les traces, les checkpoints, les rapports PDF ni les missions. L’auteur d’une
  transaction n’existe que dans le journal de session.
- **Journal de session** en mémoire chez l’hôte, détruit à la fermeture. Un export
  (pour bilan enseignant) est une action explicite, locale, signalée comme
  contenant des pseudonymes.
- Les étoiles et corrections de missions (D-016) restent locales. Une « remise »
  d’un rapport de mission à l’hôte est une question ouverte, pas un acquis.
- Pas d’adresse MAC/nom d’hôte réels des postes affichés aux autres participants;
  l’adresse IP de l’hôte n’est visible que de qui la saisit.
- La conformité RGPD n’est pas déclarée par ce document : la minimisation est
  visée, la validation revient au référent/DPO de l’établissement.

### 5. Découverte et sécurité du pont

**Propriétaire des sockets.** Le transport `SNS-COLLAB/1` est un module de
`sns-bridge`, qui reste l’unique crate à ouvrir des sockets. Le séquenceur,
l’empreinte, les baux et les messages vivent dans un nouveau crate sans I/O,
`sns-collab` (dépend de `sns-model`, `sns-topology`, `serde`, `sha2`). Arêtes
prévues dans `docs/rust/layers.json` : `sns-bridge → sns-collab`,
`sns-ui-egui → sns-collab`, `sns-cli → sns-collab` (tests/recette); `sns-collab`
ne dépend ni du pont ni de l’interface. `cargo xtask layers` les contrôle.

**Activation.** Uniquement par une action explicite « Héberger » ou « Rejoindre »
en conception. Ouvrir un projet ou une mission n’ouvre aucune connexion. Fermer la
session, quitter ou remplacer le document ferme le transport.

**Découverte manuelle.** L’hôte affiche son adresse `IP:port` et un **code de
session** (8 caractères base32 sans ambiguïté, ~40 bits, nouveau à chaque
session). Pas de diffusion UDP ni mDNS en première tranche : souvent filtrés en
établissement et sources de bruit; un QR code ou une découverte locale pourront
être étudiés plus tard sans nouvelle bibliothèque imposée ici.

**Adresses.** L’hôte écoute sur une adresse choisie dans la liste de ses
interfaces privées (RFC 1918, lien local IPv4/IPv6, ULA `fc00::/7`, boucle
locale pour les tests), jamais `0.0.0.0` par défaut. Le client refuse une cible
hors de ces plages (`collab.address_not_private`).

**Authentification.** Défi-réponse mutuel HMAC-SHA256 avec le code (HMAC écrit
sur `sha2`, déjà présent), nonces des deux côtés : le code ne circule pas en clair.
Trois échecs par adresse ferment l’écoute pour 30 s; refus au-delà de 8 participants.
**Pas de chiffrement** du flux en première tranche (TLS imposerait une
dépendance) : les contenus sont pédagogiques et les pseudonymes non nominatifs.
Cette limite est affichée dans l’interface et la documentation.

**Robustesse.** Ligne `SNS-COLLAB/1`, même cadrage que le pont (longueur 4 octets
+ JSON UTF-8), 128 Kio par message, files de 32 dans chaque sens, instantané
découpé en fragments de 128 Kio avec empreinte finale (projet ≤ 8 Mio), délais
réels de connexion et de négociation bornés, pas de reconnexion automatique.
Version de protocole **et** profil de sémantique/version de schéma identiques
exigés (`collab.incompatible_version`). Toutes les E/S restent sur des fils dédiés;
la frame ne fait que lire des lots bornés.

**Perte de l’hôte.** Les participants gardent leur copie, marquée « non
synchronisée », éditable seulement après « Enregistrer une copie ». Pas de
migration automatique d’hôte. Rejoindre à nouveau = nouvel instantané; les
intentions non acquittées sont listées comme perdues.

### 6. Formats et contrats

- Nouveau profil portable `docs/agnostique/COLLABORATION_J9.md` : rôles,
  messages, empreinte, baux, exception `Move`, règle d’annulation, bornes,
  confidentialité, erreurs.
- Nouveau schéma `contracts/collab-message.schema.json` version 1 : `hello`,
  `challenge`, `join`, `snapshot_part`, `intent`, `accepted`, `rejected`,
  `lease_request/granted/released`, `presence`, `bye`.
- Catalogue de commandes (CONTRATS, famille Avancé) : `collab.host`,
  `collab.join`, `collab.leave`, `collab.close`, `collab.lease.acquire/release`.
- Codes d’erreur : `collab.conflict`, `collab.lease_held`, `collab.auth_failed`,
  `collab.session_full`, `collab.incompatible_version`,
  `collab.address_not_private`, `collab.desync`, `collab.host_lost`.
- **Format de projet inchangé** : aucune métadonnée de session dans le projet.
  L’hôte enregistre le document; un participant n’enregistre qu’une copie.
  La récupération D-009 de l’hôte couvre le document; celle d’un participant est
  une copie qui ne rejoint jamais une session automatiquement.

### 7. Interface

- Espace Construire : entrée « Travailler à plusieurs » (Élève et Expert) avec
  Héberger / Rejoindre. Dialogue hôte : choix de l’adresse privée, code, liste des
  participants, exclusion, fermeture. Dialogue de jonction : adresse, code,
  pseudonyme.
- Bandeau d’état : synchronisé (révision), en attente, hors ligne/non synchronisé.
- Bail visible sur l’équipement dans les vues **Icônes et Schéma** (pastille +
  pseudonyme); panneau de configuration en lecture seule sans bail.
- Rejets expliqués en langage courant, avec bouton « Réessayer sur la version
  actuelle ». Textes dans le catalogue FR EN ES IT PT DE, codes d’erreur comme
  discriminant (jamais la traduction). Identifiants de widgets stables.
- Accessible au clavier; aucune attente réseau dans la frame.

### 8. Recettes (R-COLLAB)

1. **Pures (`sns-collab`)** : intentions disjointes concurrentes acceptées et
   convergence des empreintes; intentions chevauchantes → second rejet nommant
   les identifiants; bail détenu; règle d’annulation; déduplication `command_id`;
   rejeu identités/MAC identiques.
2. **Propriété** : séquences aléatoires bornées à graine fixe sur 3 répliques →
   même révision et même empreinte, tout rejet expliqué.
3. **Transport en boucle locale** (`sns-bridge`, 127.0.0.1) : jonction, code
   faux, limitation des essais, version incompatible, message trop grand, file
   saturée, perte de l’hôte, instantané fragmenté à 8 Mio.
4. **Isolation** : sans activation, aucune socket (instrumentation existante des
   recettes hors ligne); adresse publique refusée.
5. **Harnais graphique** : deux `Workbench` reliés en boucle locale, conflit
   affiché, bail visible dans les deux vues, captures par `cargo xtask ui`.
6. **Native** : deux machines sur un réseau local réel (sur le modèle de
   R-EXT-TRANSFERT), dont pare-feu de l’OS au premier `listen`. Une preuve macOS
   ne qualifie pas trois OS.

### 9. Tranches proposées

| Tranche | Contenu | Porte |
| --- | --- | --- |
| T0 | Profil portable, schéma, catalogue d’erreurs, entrée F-ADV-005 détaillée, tâche dédiée | `docs.py check` |
| T1 | `sns-collab` : contrat d’intention ↔ `Edit`, empreintes, séquenceur, baux, journal | Recettes 1–2 |
| T2 | `SNS-COLLAB/1` dans `sns-bridge`, HMAC, adresses privées, fragments | Recettes 3–4, `xtask layers` |
| T3 | Interface hôte/jonction, bandeau, baux, rejets, 6 langues | Recette 5 |
| T4 | Simulation locale en session, `accept_runtime` en intention, copies et D-009 | Recettes 1, 5, 6 |
| T5 (option) | Diffusion lecture seule « Suivre l’enseignant » à la classe | Décision complémentaire |
| T6 (option) | Simulation partagée | Décision distincte |

### 10. Risques

| Risque | Réduction |
| --- | --- |
| Empreinte incomplète → fusion incorrecte | Empreinte calculée dans `sns-topology` à côté de chaque `Edit`, testée par variante; contrôle d’empreinte du projet après rejeu |
| `Configure` à gros grain | Bail obligatoire; découpage ultérieur seulement si les recettes le justifient |
| Compteur `serial` divergent | Transmis à la jonction; empreinte après chaque transaction |
| Annulation globale | Restreinte à sa propre dernière transaction |
| Réseau d’établissement (isolement Wi-Fi, pare-feu, invite OS) | Découverte manuelle, message d’échec clair, recette native |
| Flux non chiffré | Adresses privées, HMAC, pseudonymes, limite affichée; TLS = décision ultérieure |
| Versions différentes des postes | Version de protocole et profil identiques exigés |
| Charge hôte / volume | 8 participants, files bornées, instantanés fragmentés |
| Dérive vers un second modèle | Un seul `Editor` qui fait autorité; pas de CRDT, pas de copie parallèle du domaine |

## Questions ouvertes

1. Cible principale : co-édition par équipe (≤ 8) ou aussi diffusion enseignant
   à toute la classe dès la première livraison ?
2. Un poste élève peut-il héberger, ou seulement l’instance enseignant ?
3. Remise des rapports de mission à l’hôte : souhaitée ? (impact RGPD)
4. Absence de chiffrement acceptable en première tranche ?
5. Bail par équipement suffisant, ou faut-il verrouiller aussi liens et annotations ?
6. Simulation partagée : besoin réel ou simulation locale suffisante ?
