# J9 · Atelier web installable

F-ADV-015 · RS-WEB-INSTALL-J9 · [D-025](../rust/decisions/D-025-extensions-j9.md)

Sur macOS 27.2.1 arm64 avec Rust 1.95.0, wasm-bindgen 0.2.130, Node 26.7.0
et Chromium 158.0.8127.37, la construction statique optimisée réussit. Les
scénarios unitaires vérifient le cache initial, le maintien de l’ancienne
version jusqu’à la fin de ses sessions, le refus d’un déploiement incomplet et
le contrôle d’intégrité des ressources restaurées après éviction du cache.

Le harnais Chromium valide l’installabilité, enregistre un projet à cinq
équipements et compare son téléchargement à IndexedDB. Après une coupure du
réseau, la navigation à froid reprend le module WebAssembly depuis le service
worker. Le projet enregistré garde les mêmes octets. La mission du câble
atteint trois étoiles, puis les trois exports aboutissent avec zéro requête
supplémentaire pendant le parcours hors ligne.

Sur le LAN de cette mission en WebGL2 avec ANGLE Metal, l’intervalle entre
frames au 95e percentile est de 16,7 à 16,8 ms sur 49 mesures par essai. Ce résultat concerne
le rendu accéléré de ce parcours. Le passage de diagnostic avec SwiftShader
sous charge concurrente a mesuré 366,7 ms.

```sh
python3 apps/sns-web/build.py --wasm-bindgen /chemin/wasm-bindgen --output /tmp/sinesi-web
python3 -m http.server 8769 --bind 127.0.0.1 --directory /tmp/sinesi-web
node --test apps/sns-web/test_pwa.mjs
SINESI_WEB_GL_NATIVE=1 SINESI_WEB_URL='http://127.0.0.1:8769/?renderer=webgl' \
  SINESI_WEB_PWA=1 SINESI_WEB_FLOW=/tmp/sinesi-web-preuve \
  SINESI_WEB_COURSE=1 SINESI_WEB_STAGE=cable SINESI_WEB_COMPLETE=1 \
  SINESI_WEB_EXPORT=1 node apps/sns-web/verify_workbench_chromium.mjs
```

## Identité des traces de simulation

La comparaison à 18 000 000 µs virtuelles donne des fichiers JSONL identiques
octet pour octet sur le CLI natif, Node et Chromium.

| Scénario | Faits | SHA-256 |
| --- | ---: | --- |
| IPv6 routé | 92 | `07180058f14b3caa4d8f562c3fd8a05580ac6c8bc50e55f9beb9e8c952ddfe22` |
| DNS avancé | 344 | `afb9abff9855e96734b743bd062cfe48a9c17f244bd7ee6243b4e0c5520792d0` |
| NAT | 204 | `6b5206bbc483093674f113577d9b2a858d582bf73647475f5fd62e825d5cab2b` |
| État de liens | 873 | `1ce481215ca1ced1d59440ad74502f95f5c169822179d8d7c9bf875d996b2725` |
| HTTPS simulé | 842 | `3acc2c31422d34250cf17b2abd5c8d4f65720039eca7831b1ea4b0be43a91cce` |

```sh
cargo build -p sns-cli --locked --offline
python3 apps/sns-web/verify_trace.py --web /tmp/sinesi-web/pkg --native target/debug/sinesi \
  --chrome '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' \
  --output /tmp/sinesi-web-traces --until-us 18000000 \
  --scenario fixtures/valid/ipv6-routed-scenario.json \
  --scenario fixtures/valid/dns-advanced-scenario.json \
  --scenario fixtures/valid/nat-advanced-scenario.json \
  --scenario fixtures/valid/link-state-scenario.json \
  --scenario fixtures/valid/https-classroom-scenario.json
```

[Script de construction](../../apps/sns-web/build.py) ·
[Tests du cache](../../apps/sns-web/test_pwa.mjs) ·
[Modalités de lancement et icônes](../../apps/sns-web/README.md) ·
[Capture de mission et export](j9-svg-export-chromium.png)
