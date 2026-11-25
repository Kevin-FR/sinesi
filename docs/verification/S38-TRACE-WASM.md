# S38 — Égalité des traces du moteur natif et wasm

F-ADV-006 / RS-WEB-J9. macOS 27.2 arm64, Rust 1.95.0, Node 26.7.0,
Chromium via Google Chrome 157.0.8103.79, wasm-bindgen 0.2.130.

Le [module navigateur](../../apps/sns-web/src/lib.rs) donne les octets
du scénario au lecteur puis au moteur existants. Il renvoie la trace
canonique sous la borne d’événements du CLI. La règle de couches du
workspace interdit au module web d’atteindre le pont, le bureau ou
l’outillage par transitivité.

| Scénario | Événements | SHA-256 identique dans le CLI, Node et Chromium |
| --- | ---: | --- |
| `network-scenario.json` | 61 | `21e9b5b6d457767af76fb5e666b504efbf6e0b16c4ccf30ee9466e1423d42502` |
| `extension-scenario.json` | 255 | `f6f02711e9d159018c1706bb0ef38039c353dfef2e402e65dbe73490192b1e07` |

Le harnais charge les fichiers depuis un serveur éphémère en boucle
locale et récupère les octets produits par le navigateur. Les deux
comparaisons utilisent les trois traces intégrales et les graines
conservées dans les scénarios. [Traces des trois exécutions](s38-traces-macos.zip) · [Journal des comparaisons](s38-comparaison-macos.log) · [Contrôle des couches](s38-couches-macos.log)

```sh
cargo build -p sns-cli --locked --offline
cargo build -p sns-web --target wasm32-unknown-unknown --locked --offline
wasm-bindgen --target web --out-dir /tmp/sinesi-s38-bindings target/wasm32-unknown-unknown/debug/sns_web.wasm
python3 apps/sns-web/verify_trace.py --web /tmp/sinesi-s38-bindings --native target/debug/sinesi \
    --chrome '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' --output /tmp/sinesi-s38-comparaison
cargo xtask layers
```

S39 utilise cette base pour le parcours de l’atelier, le stockage local et
les échanges de projet. Ces fonctions ont une recette distincte.
