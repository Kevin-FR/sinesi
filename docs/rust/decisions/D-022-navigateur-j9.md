# D-022 — Atelier dans le navigateur J9

**Mise en œuvre.** Le périmètre retenu et ses choix de compatibilité sont fixés dans [D-023](D-023-execution-sprints-j9.md). Le cadrage initial ci-dessous garde la trace des options étudiées.

Statut : **proposée** (17 novembre 2026). RS-FUTURE-J9, F-ADV-006.

Cette décision cadre une étude; elle n’ajoute ni dépendance, ni crate, ni cible
de build. Elle ne change pas le statut de F-ADV-006 ni de RS-FUTURE-J9.

## Périmètre

- Un atelier Sinesi **hors ligne** servi comme fichiers statiques (HTML, JS de
  liaison, module WebAssembly). Une fois chargé, il ne contacte aucun serveur.
- Projets, préférences et session de récupération stockés **localement dans le
  navigateur**. Import et export de fichiers uniquement par choix explicite de
  l’utilisateur (sélecteur de fichier, téléchargement).
- Pas de serveur applicatif, de compte, de synchronisation ni de service cloud.
- Exclus : pont entre instances (`sns-bridge`), CLI, accès au système de
  fichiers hôte par chemin, ouverture d’un vrai navigateur. Le moteur reste en
  temps virtuel sur la pile simulée.
- Critère d’acceptation repris de F-ADV-006 : un scénario de référence donne,
  dans le navigateur, la même trace que l’adaptateur bureau.

## Prototype de faisabilité mesuré

Environnement : macOS arm64, toolchain fixée 1.95.0 (`rust-toolchain.toml`),
lockfile courant, `--offline`, `CARGO_TARGET_DIR` hors dépôt.

| Commande | Résultat |
| --- | --- |
| `rustup target list --installed` | `aarch64-apple-darwin` seulement; aucune toolchain installée (1.94.1, 1.95.0, stable) ne fournit `wasm32-unknown-unknown` |
| `cargo check --offline --target wasm32-unknown-unknown -p sns-model` | Échec E0463 sur `itoa`, `base64`, `memchr` : bibliothèque standard de la cible absente. Aucune conclusion de compilation sur le code Sinesi |
| `cargo tree --offline --target wasm32-unknown-unknown --workspace -e normal,features` | Graphe résolu sans réseau : le lockfile contient déjà `wasm-bindgen` 0.2.130, `js-sys`/`web-sys` 0.3.107, `wasm-bindgen-futures` 0.4.80 (via eframe, wgpu, rfd) |
| `which trunk wasm-bindgen wasm-pack wasm-opt` | Aucun outil installé |

La cible n’a pas été installée : la compilation réelle reste à mesurer
(tranche W0). Les résultats ci-dessous sont une **analyse statique** du code et
des sources de dépendances du registre local, pas une preuve de compilation.

### Graphe tiers

- `getrandom` 0.4.3 : `compile_error!` sur `wasm32-unknown-unknown` sans la
  fonctionnalité `wasm_js` (`getrandom-0.4.3/src/backends.rs:170-180`). `zip`
  l’active déjà sur cette cible (`cargo tree -i getrandom@0.4.3` : feature
  `wasm_js` ← `zip`). `tempfile` 3.27.0 ne tire `getrandom` que pour
  `cfg(any(unix, windows, target_os = "wasi"))` et utilise `fastrand` sinon.
- `rfd` 0.17.2 : `FileDialog` synchrone n’existe pas en wasm32
  (`rfd-0.17.2/src/lib.rs:139-140`), seul `AsyncFileDialog` est exporté;
  `FileHandle::path()` est absent côté web (`src/file_handle/web.rs:34`),
  remplacé par `read()` et `write()` asynchrones.
- Pas de `rayon`, `tokio` ni runtime réseau dans le graphe wasm. resvg/usvg,
  tiny-skia, HarfRust, Skrifa, Krilla, image, zip (flate2/zlib-rs), sha2 sont
  en Rust pur et sans I/O implicite dans les chemins utilisés.

### Classement attendu des crates

| Crate | Compilation attendue | Exécution dans le navigateur |
| --- | --- | --- |
| `sns-model`, `sns-protocols`, `sns-vfs`, `sns-extension-host`, `sns-apps`, `sns-engine`, `sns-trace`, `sns-missions`, `sns-topology`, `sns-i18n`, `sns-html` | Oui | Portable : aucun `std::fs`, fil, horloge système ni `HashMap` dans le code de production; données par `include_bytes!`/`include_str!` (`sns-i18n/src/lib.rs:83`, `sns-missions/src/lib.rs:270-272`) |
| `sns-fonts`, `sns-render`, `sns-report` | Oui | Portable; fontes et SVG embarqués (`sns-fonts/src/lib.rs:4-7`, `sns-render/src/assets.rs:7-10`), 2,1 Mo de fontes |
| `sns-filius-import` | Oui (via `zip` → `getrandom/wasm_js`) | Portable : `import(bytes, source_name)` (`src/lib.rs:79`) |
| `sns-project` | Oui (stubs de `std`) | **Échoue à l’exécution** : `std::fs` (`src/lib.rs:50`, `session.rs:107-389`), `SystemTime::now` (`session.rs:136`, `158`), `std::process::id` (`session.rs:162`), `thread::sleep` (`session.rs:128`), `current_dir` (`destination.rs:10`). `parse_project`/`parse_scenario` (`src/lib.rs:24`, `30`) sont portables |
| `sns-settings` | Oui | **Échoue à l’exécution** : `std::fs` (`src/lib.rs:55`, `124`), variables d’environnement (`src/lib.rs:133-160`). Catalogue d’aide et résolution portables |
| `sns-bridge` | Oui (stubs) | Exclu : sockets (`src/lib.rs:8`, `102`), fil (`35`), `Instant` (`136`) |
| `sns-ui-egui` | **Non** | Voir ci-dessous |
| `sns-cli`, `sns-desktop`, `xtask` | Hors périmètre | — |

### Obstacles dans `sns-ui-egui`

Erreurs de compilation attendues :

- `rfd::FileDialog` synchrone : `workbench/document.rs:242`,
  `workbench/runtime_ui.rs:293`, `workbench/import_ui.rs:142`,
  `workbench/trace_table.rs:76`, `90`, `97`, `workbench/desktop/mod.rs:742`.
- `FileHandle::path()` : `workbench/document.rs:35`, `workbench/export_ui.rs:379`.

Compilent mais échouent à l’exécution sur `wasm32-unknown-unknown` (pas de
fils sans `atomics`, `std::time::Instant::now` non pris en charge) :

- Fils dédiés : `workbench/worker.rs:80` (propriétaire du moteur),
  `document.rs:55`, `export_ui.rs:54`, `import_ui.rs:20`, `trace_ui.rs:108`,
  `runtime_ui.rs:26`, `session_ui.rs:87`, `preferences_ui.rs:134`,
  `prototype/controller.rs:49`.
- Horloge : `worker.rs:91`, `183`, `186` (conversion temps réel → horizon
  virtuel), `session_ui.rs:74`, `287`, `624`, `766-767`.
- `pollster::block_on` sur le dialogue : `document.rs:30`, `export_ui.rs:371`;
  le fil principal du navigateur ne peut pas bloquer.
- Fichiers hôte par chemin : `document.rs:61`, `import_ui.rs:32`, `42`,
  `desktop/mod.rs:747`, et les écritures `sns_project::atomic_write_runtime`
  (`export_ui.rs:119`, `159`, `runtime_ui.rs:95`, `trace_ui.rs:115`),
  `sns_project::load_project` (`session_ui.rs:245`), `sns_settings::save`
  (`preferences_ui.rs:137`).
- Pont : `worker.rs:11`, `84` construisent `sns_bridge::Driver`.

Sans obstacle identifié : presse-papiers (géré par egui/eframe), polices
(embarquées, aucune police système), `request_repaint_after`, rendu
PNG/PDF CPU.

## Décision proposée

1. **Le moteur reste unique.** Les crates portables ci-dessus sont compilées
   telles quelles pour le navigateur; aucun second moteur ni réécriture JS.
2. **Une frontière de services hôte** remplace les appels directs de
   `sns-ui-egui` au système. Propriétaire : `sns-ui-egui` déclare un trait de
   services (choisir un fichier à lire → octets + nom; proposer un fichier à
   écrire ← octets + nom suggéré; lire/écrire préférences; lire/écrire
   session; horloge monotone; exécution d’une tâche bornée). L’adaptateur
   bureau (`apps/sns-desktop`) l’implémente avec rfd, `std::fs`, fils et
   `Instant`; un adaptateur web l’implémente avec `AsyncFileDialog`,
   téléchargement, stockage du navigateur et `web-time`. Les chemins
   (`PathBuf`) ne traversent plus la frontière du document; ils deviennent un
   détail de l’adaptateur bureau. Ce refactor remplace le chemin courant dans
   la même tranche, sans alias.
3. **Formats portables séparés des I/O.** `sns-project` et `sns-settings`
   exposent la conversion octets ↔ données (déjà le cas pour
   `parse_project`/`parse_scenario`/`import`), et isolent l’écriture atomique,
   les verrous de session et les chemins par défaut dans un module « hôte
   fichier » utilisé seulement par le bureau et le CLI. Les contrats
   `contracts/*.schema.json` et l’enregistrement durable restent identiques :
   un projet exporté du navigateur s’ouvre sur le bureau et inversement.
4. **Exécution du moteur dans le navigateur, premier palier :** le
   propriétaire du moteur avance par lots bornés (comme `pump(128, horizon)`
   actuel) depuis la boucle de frame, avec un budget d’événements fixe et
   l’horizon calculé depuis l’horloge fournie par le service. La frame ne fait
   toujours pas avancer un protocole par sa fréquence : le temps virtuel ne
   dépend que de l’horizon et du budget. Les générations/révisions du worker
   sont conservées. Second palier éventuel, sur mesure : un Web Worker avec
   une seconde instance wasm et des commandes/projections sérialisées; pas de
   threads wasm partagés (exige `build-std` nightly et en-têtes COOP/COEP).
5. **Stockage local :** projets et session dans IndexedDB, préférences dans
   le stockage clé-valeur de l’origine. Quotas, éviction possible par le
   navigateur et refus du stockage (navigation privée) sont signalés
   explicitement; l’export par téléchargement reste le moyen durable.
6. **Nouvel assemblage** `apps/sns-web`, catégorie de couche dédiée, seul à
   activer les fonctionnalités web d’eframe et les liaisons JS. Le pont n’y
   figure pas.

Dépendances : celles qui seraient déclarées directement (`wasm-bindgen`,
`web-sys`, `js-sys`, `wasm-bindgen-futures`, `web-time`, fonctionnalités web
d’eframe/wgpu ou `glow`) sont déjà résolues dans le lockfile, mais leur adoption
directe, l’outil de construction (trunk ou `wasm-bindgen-cli`) et
l’installation de la cible relèvent de la tranche W1 et d’une mise à jour de
DEPENDANCES. Rien n’est ajouté par cette décision.

## Contrôle par `cargo xtask layers`

- `layers.json` gagne une catégorie `web` pour `sns-web` (même rôle que
  `desktop`) et une liste `web_portable` des crates sans GUI qui doivent
  compiler et s’exécuter sur la cible.
- `scripts/check_layers.py` vérifie, à partir de `cargo metadata
  --filter-platform wasm32-unknown-unknown`, que le graphe de `sns-web`
  n’atteint ni `sns-bridge`, ni `sns-cli`, ni `rfd` synchrone, ni `tempfile`,
  et que `sns-desktop` n’atteint pas les liaisons web. Comme aujourd’hui,
  toutes les fonctionnalités Cargo sont analysées.
- Les appels `std::fs`, `std::thread`, `std::time::Instant`/`SystemTime`,
  `std::env` et `std::process` sont interdits dans les crates `web_portable`
  et dans `sns-ui-egui` hors module adaptateur déclaré; contrôle textuel dans
  `xtask check`, complété par la revue (un contrôle textuel ne prouve pas
  l’absence d’appel indirect).
- `cargo xtask` gagne une étape `cargo check --target wasm32-unknown-unknown`
  pour chaque crate `web_portable` et pour `sns-web`, lancée seulement si la
  cible est installée et signalée comme sautée sinon (pas de faux succès).

## Recettes

- **R-WEB-TRACE (critère F-ADV-006)** : `fixtures/valid/network-scenario.json`
  et `fixtures/valid/extension-scenario.json` exécutés par `sns-cli run` et par
  le moteur compilé en wasm (harnais `wasm-bindgen-test` sous Node puis
  navigateur headless) produisent une trace JSONL identique octet pour octet.
- **R-WEB-PROJET** : créer, enregistrer localement, recharger la page, rouvrir;
  exporter par téléchargement et ouvrir le fichier dans l’atelier bureau, puis
  l’inverse; vérifier contrats et versions.
- **R-WEB-HORS-LIGNE** : après chargement, réseau coupé (outils du
  navigateur), parcours élève complet et mission évaluée; journal réseau du
  navigateur vide hors fichiers statiques initiaux.
- **R-WEB-IMPORT** : import Filius `.fls` choisi par l’utilisateur, même
  rapport de pertes que sur le bureau; aucune exécution de contenu importé.
- **R-WEB-STOCKAGE** : quota dépassé, stockage refusé et éviction : message
  explicite, aucune perte silencieuse du projet ouvert.
- **R-WEB-UI** : FR EN ES IT PT DE, vues Icônes/Schéma, mêmes identifiants de
  widgets; inspection du rendu dans au moins deux moteurs de navigateur
  (Chromium, Firefox ou WebKit) en WebGL2 et, si retenu, WebGPU.
- **R-WEB-FRAME** : scénario chargé, la frame reste sous budget pendant
  l’avancement du moteur; pause/reprise sans perte de génération.

## Tranches

| Tranche | Contenu | Porte de sortie |
| --- | --- | --- |
| W0 | Installer la cible, `cargo check` réel des crates `web_portable`; inventorier les usages de `usize`/32 bits dans le moteur | Liste mesurée; écarts consignés dans cette décision |
| W1 | `layers.json` + contrôles, harnais `wasm-bindgen-test`, R-WEB-TRACE sur le moteur seul | Trace identique; aucune GUI |
| W2 | Frontière de services hôte dans `sns-ui-egui`, adaptateur bureau; séparation formats/I/O de `sns-project` et `sns-settings` | `cargo xtask ci` et `cargo xtask ui` inchangés sur le bureau |
| W3 | `apps/sns-web`, moteur par lots dans la frame, stockage local, sélection/téléchargement | R-WEB-PROJET, R-WEB-IMPORT, R-WEB-HORS-LIGNE |
| W4 | Export PNG/PDF, langues, missions, mesure de taille et de démarrage, recette multi-navigateurs | R-WEB-UI, R-WEB-STOCKAGE, R-WEB-FRAME |

## Risques

- **Compilation non mesurée** : l’analyse statique peut manquer un `cfg` ou une
  dépendance transitive; W0 conditionne la suite.
- **Déterminisme 32 bits** : `usize` vaut 32 bits en wasm32. Huit conversions
  `as usize`/`usize::MAX` dans `sns-protocols`, `sns-engine` et
  `sns-extension-host` sont à relire, ainsi que les budgets et tailles
  sérialisés.
- **Fil unique** : un lot moteur trop long gèle la page; l’horloge du
  navigateur peut être ralentie en arrière-plan (onglet inactif). Le temps
  virtuel reste correct, la vitesse perçue non.
- **Stockage** : quotas variables, éviction et navigation privée; IndexedDB
  est asynchrone et doit suivre le même découpage choix/traitement/application
  que les sélecteurs actuels (annulation, erreur, résultat périmé).
- **Taille du module** : fontes (2,1 Mo), egui, wgpu/glow, resvg, Krilla et
  image; un budget de téléchargement est à fixer en W4.
- **Rendu** : WebGPU inégalement disponible; WebGL2 via wgpu ou glow change le
  backend des snapshots. Les références `cargo xtask ui` restent celles du
  bureau; le web a ses propres preuves.
- **Accessibilité** : AccessKit n’a pas le même chemin dans le navigateur;
  parité non supposée.
- **Sécurité** : le module ne doit pas acquérir d’accès réseau réel; aucune
  page simulée ne peut atteindre `fetch` ou le DOM.

## Questions ouvertes

- Backend graphique : wgpu (WebGPU + repli WebGL2) ou glow seul ?
- Stockage : IndexedDB pour tout, ou projets dans le système de fichiers privé
  de l’origine (OPFS) quand il est disponible ?
- Session de récupération : conserver le verrou multi-instance (plusieurs
  onglets) ou se limiter à un onglet propriétaire ?
- Livraison : simple archive statique ouvrable depuis un serveur local de
  l’établissement, ou aussi Progressive Web App installable (service worker) ?
- Rapport PDF et PNG dans le navigateur dès W3, ou après mesure de taille ?
- Outil de construction (trunk ou `wasm-bindgen-cli` piloté par `xtask`) et
  exécution des recettes navigateur en CI.
