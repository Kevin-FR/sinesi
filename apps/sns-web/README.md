# Sinesi dans le navigateur

L’atelier utilise le moteur et les formats du bureau. Les projets et le
brouillon de session sont stockés dans IndexedDB. Les préférences sont
propres à cette origine. Un verrou par projet empêche deux onglets de
détenir le même document. Les téléchargements utilisent les
sérialiseurs du bureau.

## Construire et ouvrir

```sh
rustup target add wasm32-unknown-unknown
python3 apps/sns-web/build.py --output /tmp/sinesi-web-dist
python3 -m http.server 8769 --bind 127.0.0.1 --directory /tmp/sinesi-web-dist
```

Le constructeur attend le CLI `wasm-bindgen` correspondant au
`Cargo.lock`. Utiliser `--wasm-bindgen` pour l’indiquer si nécessaire.
Les fichiers du dossier de sortie peuvent être servis par un serveur
statique. La boucle locale ou HTTPS donne accès au verrou d’onglet.
Le choix du rendu utilise wgpu. Le paramètre `?renderer=webgl` force la
recette de repli WebGL2.

Ouvrir [l’atelier local](http://127.0.0.1:8769/) après lancement.
Enregistrer écrit dans le navigateur. Enregistrer sous télécharge un
fichier `.sinesi`. Le format se relit sur le bureau. Une fois l’atelier
chargé, le moteur simulé et les missions intégrées fonctionnent hors ligne.

## Installation et redémarrage hors ligne

Un navigateur compatible propose l’installation de Sinesi depuis son
menu. La première visite dans un contexte sécurisé prend en charge la mise
en cache de l’atelier. Les lancements suivants utilisent les fichiers de la
même révision et les projets restent dans IndexedDB. Une nouvelle version
entre en service après la fermeture des pages de la version courante.
Les déploiements incomplets sont détectés lors de la vérification des
empreintes des fichiers statiques. [Manifeste Web](https://www.w3.org/TR/appmanifest/) ·
[Service Workers](https://www.w3.org/TR/service-workers/)

Les icônes utilisent le [pictogramme de routeur](../../assets/network/icon/router.svg)
rastérisé à 192 et 512 pixels. Le constructeur ajoute le manifeste de
fichiers au service worker et publie celui-ci après les ressources.

```sh
node --test apps/sns-web/test_pwa.mjs
SINESI_WEB_URL='http://127.0.0.1:8769/?renderer=webgl' \
SINESI_WEB_FLOW=/tmp/web-pwa SINESI_WEB_PWA=1 \
node apps/sns-web/verify_workbench_chromium.mjs
```
