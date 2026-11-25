# D-020 — Protocoles avancés et sécurité pédagogique J9

**Mise en œuvre.** Le périmètre retenu et ses choix de compatibilité sont fixés dans [D-023](D-023-execution-sprints-j9.md). Le cadrage initial ci-dessous garde la trace des options étudiées.

Statut : **proposée**. RS-FUTURE-J9, F-ADV-003. Aucun code, aucun contrat ni
aucune dépendance ne découle de ce document tant qu’il n’est pas accepté.

## Contexte

F-ADV-003 demande d’« étudier TLS, DNS supplémentaires, routage avancé et suivi
de connexion réel », avec une matrice de conformité et un scénario pédagogique
par protocole ajouté. Le lot est optionnel et ne bloque pas la parité J8.

Le dépôt couvre déjà une partie de la « sécurité » attendue. Cette décision
part de ces chemins appelés, pas des noms de modules :

| Existant | Où | Limite utile pour J9 |
| --- | --- | --- |
| NAT/PAT TCP/UDP/ICMP, redirections, erreurs ICMP citées | `RESEAUX_PRIVES_J5.md`, `sns-protocols/src/nat.rs` | Pas de suivi d’état TCP : une entrée expire par inactivité, pas à la fermeture; pas de hairpin |
| Pare-feu ordonné, modes SYN / tous segments, UDP inversé Filius | `sns-protocols/src/firewall.rs` | Explicitement « sans suivi de connexion » |
| Injection ARP `arpsend SOURCE CIBLE` | F-L2-006, `sns-apps/src/terminal.rs` | Empoisonne un cache simulé, sans détection ni contre-mesure |
| Capture `tcpdump` du poste, Échanges, Tables | terminal, observation J7 | Voit les trames de l’interface du poste; un switch ne recopie pas l’unicast |
| Transfert IP activable sur un hôte | `sns-protocols/src/forwarding.rs` | Permet déjà un relais d’homme du milieu dans la pile simulée |
| SMTP `AUTH PLAIN`, POP3 `USER/PASS`, administration HTTP | `APPLICATIONS_J6.md`, J5 | Identifiants en clair, « sans prétention de sécurité » |
| Empreinte SHA-256 (P2P, provenance, rapports) | dépendance `sha2` existante | Contrôle d’intégrité et de provenance, jamais présenté comme mécanisme de sécurité |
| Extensions J8 | `EXTENSIONS_J8.md`, D-017 | Instructions `input/text/append/read/event/jump/return` : aucune transformation d’octets |

## Principes

1. **Aucune vraie primitive cryptographique.** Ni AES, ChaCha, RSA ou courbes
   de taille réelle, ni bibliothèque de chiffrement ou de TLS. Les algorithmes
   jouets opèrent sur de petits entiers ou de petits alphabets et sont
   cassables à la main ou par énumération dans la simulation. L’usage existant
   de SHA-256 reste confiné à l’intégrité et à la provenance; il n’est pas
   réutilisé pour signer, chiffrer ou « hacher un mot de passe » dans une
   leçon de sécurité.
2. **Aucune socket réelle.** Tout passe par la pile simulée et le temps
   virtuel. Le pont modem (J6) n’est ni chiffré ni modifié par ce lot; un
   protocole J9 n’est pas annoncé comme transportable hors de l’instance.
3. **Déterminisme.** Clés, nonces et aléas dérivent de la graine du scénario.
   Deux exécutions identiques produisent la même trace canonique.
4. **Visée défensive et explicite.** Les démonstrations d’écoute ou
   d’usurpation ne ciblent que des équipements du projet. Chaque leçon
   d’attaque se termine par une détection ou une contre-mesure observable.
   Un bandeau « illustratif, sans sécurité réelle » accompagne toute fonction
   de chiffrement, dans les six langues.
5. **Compatibilité Filius.** Les comportements J5 par défaut (modes SYN et
   tous segments, UDP inversé, expiration par inactivité) restent inchangés.
   Les nouveaux comportements sont des modes ou options explicites.
6. **Matrice obligatoire.** Chaque protocole publie états, champs actifs,
   délais, erreurs, simplifications et cas non pris en charge, conformément à
   `FIDELITE.md`, avant d’être déclaré `verified`.

## Périmètre proposé

### Lot A — Suivi de connexion et pare-feu à états

Répond directement à « suivi de connexion réel ».

- Table de suivi par équipement : protocole, endpoints, état
  `new / established / related / closing / invalid`, échéance virtuelle.
  TCP suit SYN, SYN-ACK, ACK, FIN et RST du transport J2; UDP et ICMP echo
  utilisent un délai de réponse; une erreur ICMP citée est `related`.
- Nouveau mode de pare-feu **à états** à côté de SYN et tous segments :
  les règles décident des flux `new`, `established/related` sont acceptés,
  `invalid` est refusé et journalisé avec sa cause.
- Option NAT : libérer un mapping TCP à la fermeture observée plutôt qu’à la
  seule inactivité. Le hairpin NAT, exclu de J5, peut rejoindre ce lot
  s’il est demandé.
- Bornes : 1 024 entrées par équipement comme le NAT; saturation explicite.
- Vue Tables « Connexions suivies », page d’administration `/admin/conntrack`.

### Lot B — Couche liaison défensive : écoute et usurpation ARP

- **Écoute** : port miroir configurable sur un switch (copie des trames d’un
  ou plusieurs ports vers un port d’observation) et mode « toutes les trames
  reçues » de `tcpdump` sur l’interface simulée. Le scénario montre que les
  identifiants SMTP/POP3/HTTP circulent en clair.
- **Usurpation** : `arpsend` existant, plus transfert IP de l’hôte attaquant
  pour un relais d’homme du milieu dans la pile simulée.
- **Défense** : détection de conflit (une IPv4 annoncée par deux MAC) émise
  comme fait et alerte; entrées ARP statiques; inspection ARP pédagogique
  sur un switch, fondée sur les baux DHCP observés (liaison IP/MAC/port) ou
  une table déclarée. La trame refusée garde sa règle responsable.
- Le cache ARP et la table MAC restent ceux de J1; aucune nouvelle
  résolution n’est inventée.

### Lot C — Chiffrement jouet

Fonctions pures, documentées dans le profil agnostique, sans dépendance :

| Famille | Algorithme jouet | Leçon |
| --- | --- | --- |
| Substitution | César, Vigenère | Clé partagée, analyse de fréquences |
| Flux | XOR avec clé courte répétée | Réutilisation de clé, texte connu |
| Asymétrique | RSA à petits nombres premiers (module < 2¹⁶) | Clé publique/privée, factorisation triviale |
| Échange de clé | Diffie-Hellman à petit groupe | Secret commun sans le transmettre, homme du milieu |
| Signature | Signature RSA jouet d’une empreinte jouet (somme modulaire) | Authenticité, et pourquoi l’empreinte jouet est falsifiable |

- Logiciel du poste « Atelier de chiffrement » : chiffre, déchiffre, signe et
  vérifie des fichiers du VFS simulé; le courrier peut transporter le résultat.
- Les clés sont des données du projet, visibles par l’enseignant et en mode
  Expert. Aucune ne prétend protéger le fichier du projet lui-même.

### Lot D — TLS simulé illustratif (« TLS pédagogique »)

- Sur TCP simulé, port 443 par défaut. Messages structurés et typés :
  `client_hello`, `server_hello`, `certificate`, `key_exchange` (DH jouet),
  `finished`, `application_data`, `alert`. Aucun format filaire TLS, aucune
  conformité ni interopérabilité RFC 8446 revendiquée.
- Certificats : ressources du projet (nom, émetteur, validité en temps
  virtuel, clé publique jouet, signature jouet). Chaque poste a un magasin
  d’autorités de confiance éditable.
- Navigateur simulé : URL `https://`, cadenas, refus expliqués (nom
  différent, expiré, autorité inconnue, signature invalide), sans option
  de contournement silencieuse.
- `application_data` porte le texte chiffré jouet; la trace montre l’opaque
  au niveau Élève et le clair au niveau Expert (« clé de session révélée »).
- Le scénario d’homme du milieu du lot B échoue sur la vérification du
  certificat : c’est la conclusion défensive attendue.
- STARTTLS pour SMTP/POP3 et HTTPS pour l’administration J5 sont des suites
  possibles, pas des engagements.

### Hors de cette décision

- **DNS supplémentaires** (CNAME, PTR, TXT, cache négatif) et **routage
  avancé** (état de liens type OSPF pédagogique) font partie de F-ADV-003
  mais n’ont pas de dimension sécurité. Ils reçoivent leur propre décision
  et leur propre matrice. DNSSEC est exclu, faute de vraie cryptographie.
- VPN/IPsec/WireGuard, Wi-Fi chiffré (WPA), authentification forte, attaques
  par déni de service non bornées, export de trafic vers des outils réels
  d’attaque, et toute interaction avec le réseau réel.

## Moteur ou extensions J8 ?

Le critère : ce qui modifie le traitement d’une trame, d’un paquet, d’une
table ou du navigateur natif appartient au moteur; ce qui est une
application au-dessus de TCP ou HTTP peut passer par les extensions.

| Élément | Voie proposée | Raison |
| --- | --- | --- |
| Suivi de connexion, pare-feu à états, option NAT | Moteur (`sns-protocols`) | Ordre des traitements J5, tables, quotas |
| Port miroir, détection de conflit, inspection ARP, ARP statique | Moteur | Commutation et cache ARP J1 |
| TLS pédagogique, magasin d’autorités, cadenas | Moteur + `sns-apps` web | Le navigateur et le serveur HTTP sont natifs |
| Primitives jouets | Module pur unique (domaine) | Réutilisé par l’atelier, TLS et éventuellement les extensions |
| Serveur « à secret partagé », page de connexion en clair vs « hachée jouet », client chiffrant César, défi-réponse | **Extensions** | Rôles client/serveur/page J8 suffisants |

Les extensions ne savent aujourd’hui que copier ou concaténer des octets.
Proposition : une API d’extension 2 ajoute des instructions de
transformation pures (`caesar`, `vigenere`, `xor`, `toy_rsa`, `toy_sign`,
`toy_verify`) adossées au même module, sous une capacité déclarée
`transform`, sans nouvel accès hôte. Les budgets J8 (instructions, octets,
événements) s’appliquent tels quels; l’API 1 reste acceptée. Les extensions
ne peuvent ni intercepter le trafic d’un autre logiciel ni agir sur les
tables du moteur.

## Impacts

**Contrats.** Nouveau profil de projet (prochain numéro libre, 10 à la date
de rédaction) `sns-educational-security-v1` : mode à états et options NAT,
ARP statiques, port miroir et inspection ARP, ressources
`application/vnd.sinesi.certificate+json` et `…toy-key+json`, magasins
d’autorités, configuration TLS des serveurs web. Commandes API 1 :
purge de la table de suivi, ARP statique, port miroir, inspection.
Nouvelle version de faits : `conntrack.*`, `arp.conflict_detected`,
`arp.inspection.dropped`, `tls.handshake.*`, `tls.alert`,
`crypto.toy.applied`. Les checkpoints conservent la table de suivi et les
sessions TLS; le journal et le rejeu acceptent les nouvelles commandes.
Schémas autonomes, versions précédentes inchangées. Missions : nouveaux
contrôles (`tls_established`, `certificate_rejected`,
`arp_conflict_detected`, `firewall_state_mode`). Import Filius : sans
objet, ces fonctions sont absentes du référentiel.

**Couches.** `docs/rust/layers.json` attribue un propriétaire au module jouet
et au TLS pédagogique; `cargo xtask layers` doit refuser toute crate de
chiffrement ou de TLS (`aes`, `rsa`, `ring`, `rustls`, `openssl`…) et
limiter `sha2` à ses usages actuels.

**Interface.** Niveau Élève : cadenas et explication d’échec de certificat,
alerte de conflit ARP, onglet Connexions suivies, atelier de chiffrement
avec bandeau illustratif. Niveau Expert : clés, clés de session révélées,
champs TLS dans Échanges, inspection ARP, port miroir. Port miroir visible
dans les vues Icônes et Schéma. Identifiants de widgets stables; aucune
traduction comme discriminant.

**Six langues.** Tous les textes, pages d’administration et missions en
FR/EN/ES/IT/PT/DE. Un glossaire fixé avant les textes (chiffrement/
encryption/cifrado/cifratura/criptografia/Verschlüsselung; certificat,
autorité, usurpation, homme du milieu). Le bandeau « illustratif » et les
avertissements éthiques sont traduits et relus, pas seulement générés.

## Recettes proposées

| Recette | Vérifie |
| --- | --- |
| R-ETATS | Flux sortant accepté et retour `established` sans règle de retour; segment hors connexion `invalid`; erreur ICMP `related`; expiration et fermeture; saturation; modes J5 inchangés |
| R-ARP-DEF | Port miroir capture l’unicast; usurpation + relais visibles; conflit détecté; ARP statique et inspection bloquent l’usurpation avec règle responsable |
| R-CRYPTO-JOUET | Vecteurs fixes par algorithme; aller-retour; cassage par énumération en temps virtuel borné; refus des tailles hors bornes |
| R-TLS-SIM | Poignée de main réussie; quatre refus de certificat; homme du milieu refusé; trace opaque/clair selon le niveau; temps virtuel des validités |
| R-EXT-2 | Instructions de transformation, capacité `transform` refusée si non déclarée, budgets J8 inchangés, API 1 acceptée |
| R-ISOLATION-SEC | Aucune socket hors pont, aucune crate de chiffrement dans le graphe, double exécution à trace canonique identique |

Chaque recette a son scénario d’exemple, sa mission et des captures
`cargo xtask ui` dans les six langues pour les écrans modifiés.

## Tranches

1. **T0 — Acceptation.** Décision acceptée, glossaire six langues, matrices
   de fidélité vides, schémas et fixtures valides/invalides.
2. **T1 — Lot A.** Suivi de connexion et pare-feu à états. Aucune
   cryptographie; risque le plus faible; répond au cœur de F-ADV-003.
3. **T2 — Lot B.** Port miroir, détection, ARP statique, inspection; mission
   « qui écoute mes identifiants ? ».
4. **T3 — Lot C.** Module jouet, atelier de chiffrement, puis API
   d’extension 2 si confirmée.
5. **T4 — Lot D.** TLS pédagogique, certificats, navigateur; dépend de T3 et
   réutilise la mission de T2 comme preuve défensive.
6. **T5 — Exemples et missions.** Parcours complet clair → écoute →
   chiffrement → TLS → homme du milieu refusé.

## Risques

| Risque | Réduction |
| --- | --- |
| Confusion avec une sécurité réelle | Vocabulaire « jouet/illustratif », bandeau permanent, matrices, refus des primitives réelles contrôlé par `xtask` |
| Contenu offensif détourné | Cibles limitées au projet, aucune sortie réelle, chaque attaque appariée à une défense; activation éventuelle par l’enseignant (question ouverte) |
| Glissement vers un vrai TLS | Messages structurés non filaires; aucune interopérabilité annoncée |
| Régression Filius J5 | Modes nouveaux opt-in; recettes R-NAT/R-FILTRE rejouées sans changement |
| Non-déterminisme des clés | Dérivation depuis la graine; test de double exécution |
| Taille de trace et de tables | Bornes 1 024, faits avant/après comme J5, pagination existante |
| Terminologie incohérente entre langues | Glossaire T0, relecture humaine des six langues |
| Ambiguïté de `sha2` | Usages listés et figés par la politique de couches |

## Questions ouvertes

1. Ordre et périmètre : T1 et T2 suffisent-ils pour une première livraison,
   TLS restant facultatif ?
2. Les démonstrations d’usurpation et d’écoute doivent-elles être activées
   par l’enseignant (projet ou mission), ou disponibles en mode Expert ?
3. Le chiffrement jouet doit-il être natif, extension, ou les deux (API
   d’extension 2) ?
4. RSA/DH jouets : quelle taille maximale de nombres pour rester cassable en
   classe ?
5. STARTTLS courrier et HTTPS de l’administration J5 : à inclure ou non ?
6. DNS supplémentaires et routage avancé : décision séparée confirmée ?
