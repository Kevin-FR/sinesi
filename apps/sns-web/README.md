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
