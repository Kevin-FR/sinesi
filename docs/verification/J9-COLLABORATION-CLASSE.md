# J9 · Classe protégée et simulation diffusée

F-ADV-014 / RS-COLLAB-CLASSROOM-J9. Le [contrat de classe](../agnostique/COLLABORATION_CLASSE_J9.md)
distingue l’édition d’équipe, l’observation en lecture seule, la projection
du moteur de l’hôte et la remise individuelle.

La protection utilise `snow` **0.10.0**, résolu dans le lockfile pour le pont
natif. Le profil `Noise_NNpsk0_25519_ChaChaPoly_SHA256` utilise le secret
aléatoire de l’invitation de classe. Les invitations d’équipe et les messages
du protocole 1 conservent leur chemin. Une invitation protégée sélectionne le
protocole 2 et tout échec d’authentification termine la jonction.
[Spécification Noise](https://noiseprotocol.org/noise.html) ·
[Documentation Snow 0.10.0](https://docs.rs/snow/0.10.0/snow/)

## Recettes automatisées

| Recette | Chemin et vérification |
| --- | --- |
| Séquenceur | [Tests du domaine](../../crates/sns-collab/tests/session.rs). Rôle observateur, révision et génération des projections, limite de classe, remise et déduplication, inverse de déplacement et refus d’intersection. Le schéma réserve les nouveaux messages au protocole 2. |
| Transport | [Boucle locale](../../crates/sns-bridge/tests/collaboration.rs). Convergence de l’observateur et de l’éditeur, nouveau participant, code erroné, séparation des invitations et remise visible chez l’hôte. L’instantané proche de 8 Mio est lu sur les deux transports. |
| Cadrage protégé | [Test Noise](../../crates/sns-bridge/src/collaboration/secure.rs). Texte masqué, altération et rejeu refusés, enveloppe et enregistrement bornés. |
| Présentation | [Harnais de collaboration](../../crates/sns-ui-egui/src/workbench/collaboration.rs). Ping du worker de l’hôte, projection convergente et remise par action explicite. Les participants n’envoient pas de commande à la simulation diffusée. |

Sur macOS arm64 avec Rust 1.95.0, les contrôles `python3 scripts/check_layers.py`
et `python3 scripts/check_i18n.py` réussissent. Le contrôle du graphe examine
les 24 paquets et la cible wasm32, et le catalogue vérifie les six langues.
Les bibliothèques `sns-collab`, `sns-bridge` et `sns-ui-egui` passent
également `cargo clippy --no-deps --lib --locked --offline -- -D warnings`
avec la sélection de ces trois paquets.

`cargo test -p sns-collab -p sns-bridge --locked --offline` réussit 22 tests
avec le profil de développement du dépôt, plus le processus enfant du pont.
L’annonce de disponibilité suit la préparation de l’instantané initial, ce
qui garde la négociation réseau indépendante de cette préparation. Un essai
isolé avec toutes les dépendances sans optimisation a dépassé le délai du
harnais pour l’instantané maximal. Le test standard des deux modes réussit
avec les délais de transport courants.

Les quatre tests du harnais de collaboration passent sur le même Mac,
également dans le répertoire de compilation standard. Le nouveau test vérifie le refus
de Tester chez l’observateur, la réponse ICMP issue du worker hôte, la remise
par bouton, l’acquittement, la fin de flux et le délai entre publications.

```sh
cargo test -p sns-ui-egui --lib workbench::collaboration::tests --locked --offline
```

Le nouveau scénario a aussi produit un rendu GPU avec `--features ui-snapshots`
et `SNS_CLASSROOM_PROOF` pointant vers un fichier PNG temporaire. La revue a
conduit à désactiver les commandes d’édition et Tester dans la vue de suivi,
et à faire suivre la fin du journal de diffusion. Les quatre tests du
harnais ont repassé après ces ajustements. La seconde capture a été arrêtée
pendant l’attente du verrou partagé avec les vérifications globales.

Les recettes avec deux machines, le pare-feu et la fenêtre native interviennent
après le développement. Le rôle d’observateur permet de suivre le projet et le
flux du professeur. L’hôte seul pilote le moteur de la simulation diffusée.
