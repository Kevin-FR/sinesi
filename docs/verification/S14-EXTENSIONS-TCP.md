# S14 — Portage des serveurs de cumul et de diffusion TCP

F-EXT-001 à F-EXT-004, F-EXT-006 et RS-EXTENSIONS-J8.
Les deux modèles sont accessibles dans **Construire → Expert → Extensions…**.
L’atelier publie leurs sources, puis le bureau du poste permet de les installer
et de les activer. [Contrat d’extension](../agnostique/EXTENSIONS_J8.md) ·
[Décision D-024](../rust/decisions/D-024-portage-extensions-tcp.md)

| Recette | Observation attendue |
| --- | --- |
| Cumul | Le client A envoie `2`, puis une saisie invalide, puis `-2`. Il reçoit `3`, le texte d’erreur et `2`. Le client C reçoit `9` pour `8` puis `7` pour `-3`. Après retour de checkpoint les sommes suivent leur connexion. Un nouveau dialogue repart de zéro. |
| Diffusion | Les deux clients reçoivent les deux premiers blocs dans le même ordre. La connexion d’une autre écoute du même propriétaire ne déclenche aucune diffusion et ne reçoit aucun bloc. Un client qui quitte le groupe et rejoint un serveur d’écho ne reçoit que l’écho de ce second serveur. |
| Quota | Au 33e destinataire ouvert, la tentative arrête l’extension. Le bloc et l’événement préparé restent absents des destinataires et de la trace d’extension. |
| Sauvegarde et reprise | Le projet rouvert garde une installation inactive et le manifeste d’API 2. Un checkpoint actif restitue deux cumuls et les rejeux des deux exercices donnent des traces identiques. |
| Compatibilité | Le serveur écho et la page HTTP conservent l’API 1. La reprise de contrôle compare le checkpoint historique et le suffixe de trace. L’import garde les classes historiques inactives. |

Les modèles portent l’exercice de calcul et celui de remise à plusieurs
abonnés. Le cumul accepte les entiers décimaux ASCII et le texte d’erreur
suit la langue du modèle sélectionné. La diffusion est bornée à 32
connexions du serveur. Chaque modèle traite les blocs livrés par le transport
simulé existant.

## Commandes de validation

Sur macOS 27.2.1 arm64 (26B131), Rust 1.95.0, les 23 tests ciblés du
CLI, du checkpoint, de l’interpréteur, des échanges simulés et de l’atelier
passent.
Le harnais Metal publie les deux modèles, rouvre le cumul et montre le
sélecteur français. L’entrée d’API 2 garde son état inactif dans le projet.
La compilation wasm32 de l’atelier passe.
[Capture du sélecteur](../../crates/sns-ui-egui/tests/snapshots/j8-extensions-templates-fr.png)

```sh
cargo test -p sns-extension-host --test limits -p sns-topology --test extensions \
  -p sns-ui-egui --test extensions -p sns-cli --test extensions \
  -p sns-engine --test checkpoint --locked --offline
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots \
  --test extensions --locked --offline author_publishes_and_reopens_both_session_server_templates
cargo xtask ui
cargo xtask ci
cargo check -p sns-web --target wasm32-unknown-unknown --locked --offline
```

[Test des échanges simulés](../../crates/sns-topology/tests/extensions.rs) ·
[Test d’intégration de l’atelier](../../crates/sns-ui-egui/tests/extensions.rs) ·
[Test de compatibilité du checkpoint](../../crates/sns-engine/tests/checkpoint.rs)
