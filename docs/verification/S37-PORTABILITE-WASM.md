# S37 — Compilation du moteur pour wasm32 depuis macOS

W0, F-ADV-006. macOS 27.2 arm64 et toolchain Rust 1.95.0. La cible a été
installée par `rustup target add wasm32-unknown-unknown`. Le cache de
compilation wasm32 se trouve dans un dossier temporaire distinct du bureau.

```sh
CARGO_TARGET_DIR=/tmp/sinesi-s37-target cargo check --locked --offline \
  --target wasm32-unknown-unknown --keep-going \
  -p sns-model -p sns-protocols -p sns-vfs -p sns-extension-host -p sns-apps \
  -p sns-engine -p sns-trace -p sns-missions -p sns-topology -p sns-i18n -p sns-html \
  -p sns-fonts -p sns-render -p sns-report -p sns-filius-import -p sns-project -p sns-settings
CARGO_TARGET_DIR=/tmp/sinesi-s37-target cargo check --locked --offline \
  --target wasm32-unknown-unknown --keep-going -p sns-ui-egui
```

La première commande compile les 17 bibliothèques demandées avec succès.
La seconde localise quatre usages de `FileHandle::path` indisponibles dans
un navigateur. Ils appartiennent à l’ouverture, à l’enregistrement, aux
exports et au nouvel import dans un hôte simulé. Leur séparation relève de
S39, qui remplacera les chemins de fichiers par le service hôte adapté.
Un composant qui compile peut encore appeler une implémentation
non disponible à l’exécution. `sns-project` et `sns-settings` conservent
dans leur adaptateur disque les appels qu’il faut isoler pour S39.
[Journal du cœur](s37-wasm-coeur.log) · [Diagnostics du workbench](s37-wasm-interface.log)

## Conversions vérifiées

| Propriétaire | Conversions | Limite vérifiée dans le chemin appelé |
| --- | --- | --- |
| `sns-engine`, journal et continuation | Budget des événements de `u64` vers taille locale | Le journal borne le cumul à 1 000 000 avant conversion. La continuation valide le journal complet, puis consomme une sous-séquence du même total. |
| `sns-engine`, estimation de la taille du journal | `usize::MAX` en cas d’échec de conversion vers JSON | Sentinelle supérieure au quota de 64 Mio sur les deux architectures. |
| `sns-protocols`, transport et validation du pont | Longueur déclarée vers taille locale | Le champ de longueur est au plus de 32 bits. La longueur de charge est comparée aux octets contrôlés. |
| `sns-extension-host`, compilateur | Nombre d’instructions vers taille locale | Constante plafonnée à 1 024 dans les deux environnements. |

S38 doit exécuter les deux scénarios avec le moteur compilé pour cette
cible puis comparer les traces. Les appels au système de fichiers et le
rendu dans une vraie fenêtre de navigateur appartiennent à S39 et S40.
[Décision navigateur](../rust/decisions/D-022-navigateur-j9.md)
