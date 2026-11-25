# S39, S40 et T10 — Atelier dans deux navigateurs sur macOS

macOS 27.2 arm64 (26B123), Rust 1.95.0, Node 26.7.0,
wasm-bindgen 0.2.130, Google Chrome 157.0.8103.79 et Firefox 160.0.1.
Les navigateurs ont utilisé le mode headless à 1 440 × 900 pixels.
Les essais de rendu ont forcé WebGL2.

| Recette | Observation |
| --- | --- |
| R-WEB-PROJET | Le cinquième poste ajouté par l’atelier est présent dans IndexedDB et après rechargement. Le téléchargement et les octets IndexedDB concordent. Le CLI natif valide le fichier. La sélection navigateur rouvre le projet du bureau de huit équipements. |
| Reprise et verrou | Un sixième poste entre dans le brouillon après 1,5 s sans nouvelle révision. Le projet enregistré reste à cinq postes. Le rechargement signale le brouillon récupéré. Le verrou exclusif refuse une seconde acquisition. L’enregistrement porte le projet à six postes et efface le brouillon dans la même transaction. |
| R-WEB-IMPORT | Le fichier `fixtures/legacy/lan.fls` est choisi dans l’atelier. Le rapport téléchargé et celui du CLI ont les mêmes octets. Il contient 3 équipements, 2 liaisons, 2 logiciels, 21 champs convertis, 1 champ non converti et 1 entrée conservée. |
| R-WEB-HORS-LIGNE | Après chargement, Chromium passe hors ligne. La touche C lance le câble, les deux extrémités sont reliées et F3 ouvre Tester. Le retour ICMP de Poste C arrive en 8 ms virtuelles. La mission valide les deux objectifs et donne trois étoiles. Aucune requête HTTP après la coupure. |
| R-WEB-STOCKAGE | Le harnais injecte `QuotaExceededError` sur l’écriture IndexedDB. La raison apparaît dans l’atelier. Le sixième poste reste modifiable en mémoire et la copie précédente garde ses octets. |
| R-WEB-UI | 24 ouvertures à 150 % couvrent les six langues et les vues Icônes/Schéma dans les deux moteurs. F3 atteint Tester dans Chromium et Firefox. Le rendu Schéma FR et DE est inspecté. |
| R-WEB-FRAME | Pendant le ping du cours et l’avancement par lots, le p95 des intervalles `requestAnimationFrame` est de 33,4 ms sur 49 mesures. Pause et reprise gardent la génération. |
| Exports | Le PNG téléchargé mesure 2 400 × 1 803 pixels, RGBA. Le PDF comporte 7 pages A4. Les rendus de toutes les pages et du PNG ont été inspectés. |
| R-WEB-TRACE | Le CLI, Node et Chromium donnent les mêmes octets JSONL sur les deux scénarios. Les résultats SHA-256 et les 61/255 faits retrouvent le contrôle S38. |

Les chargements locaux mesurés dans la recette 24 combinaisons prennent
2 022 ms dans Chromium et 389 ms dans Firefox. Le module wasm de la construction finale fait 30 111 585 octets, ou 10 291 000 octets compressés par gzip.
La mesure de frame porte sur le LAN de quatre équipements de la mission.
L’essai de charge des 100 équipements concerne le bureau.

[Mission hors ligne](s40-mission-hors-ligne.png) · [Brouillon](s39-brouillon-navigateur.png) ·
[Rapport Filius](s39-import-filius-navigateur.json) · [Erreur de quota](s40-quotas-navigateur.png) ·
[Schéma Chromium](t10-chromium-schema-fr.png) · [Schéma Firefox](t10-firefox-schema-de.png) ·
[Clavier Firefox](t10-firefox-clavier.png) · [Matrice et empreintes](t10-matrice-navigateurs.json) ·
[Page du rapport](s40-rapport-navigateur-page-6.png)

## Reproduction

Démarrer le serveur statique avec les [commandes de l’adaptateur](../../apps/sns-web/README.md).
Les scripts ouvrent des profils temporaires. Ils utilisent les barres
d’outils et la sélection de fichier de l’atelier à 1 440 × 900. Le
contrôle de session et le refus de quota sont deux passages distincts.

```sh
export SINESI_WEB_URL='http://127.0.0.1:8769/?renderer=webgl'
SINESI_WEB_FLOW=/tmp/web-cours SINESI_WEB_COURSE=1 SINESI_WEB_STAGE=cable SINESI_WEB_COMPLETE=1 SINESI_WEB_EXPORT=1 node apps/sns-web/verify_workbench_chromium.mjs
SINESI_WEB_FLOW=/tmp/web-quota SINESI_WEB_QUOTA=1 node apps/sns-web/verify_workbench_chromium.mjs
SINESI_WEB_FLOW=/tmp/web-reprise SINESI_WEB_RECOVERY=1 node apps/sns-web/verify_workbench_chromium.mjs
SINESI_WEB_FLOW=/tmp/web-import SINESI_WEB_IMPORT="$PWD/fixtures/legacy/lan.fls" node apps/sns-web/verify_workbench_chromium.mjs
SINESI_WEB_FLOW=/tmp/web-ouverture SINESI_WEB_OPEN="$PWD/fixtures/valid/classroom.json" node apps/sns-web/verify_workbench_chromium.mjs
SINESI_WEB_MATRIX=/tmp/web-matrice SINESI_WEB_KEYBOARD=/tmp/web-clavier node apps/sns-web/verify_workbench_chromium.mjs
SINESI_WEB_MATRIX=/tmp/web-matrice SINESI_WEB_KEYBOARD=/tmp/web-clavier node apps/sns-web/verify_workbench_firefox.mjs
cargo xtask layers
```

La comparaison des traces réutilise les [commandes S38](S38-TRACE-WASM.md)
sur le dossier `pkg` de la construction statique.
[Égalité des traces](s40-identite-traces.log) · [Mesures du cours](s40-mission-exports-macos.log) ·
[Reprise](s39-reprise-navigateur.log) · [Chromium](t10-chromium-macos.log) · [Firefox](t10-firefox-macos.log)
