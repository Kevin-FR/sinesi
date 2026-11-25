# S06 — Rapport d’un exercice DNS et web

F-DOC-003/004 et F-OBS-008 / RS-REPORTING-J7, RS-OBSERVATION-J7. macOS
27.2 arm64, Rust 1.95.0. Le test installe l’explorateur sur Serveur école,
injecte les chemins de l’image et d’une page HTML, puis soumet les
commandes existantes pour lancer DNS, HTTP et la navigation depuis Poste A.
L’image reçue par le navigateur simulé est comparée octet pour octet à
l’image importée.

Le fait `evt-1428` confirme une réponse HTTP 200 de 27 986 octets. Les
exports CSV et JSONL ont les mêmes 1 436 identifiants dans le même ordre
et les mêmes charges. Le rapport PDF reprend les trames de l’exécution.
Les séquences 19 (envoi) et 112 (réception) de Poste A ont été rapprochées
de la page 6 et de la corrélation `lan-ui-7`. [Contrôles et extrait](s06-controle-rapports.json)

Le PNG a été décodé puis inspecté. Les 38 pages du PDF ont été rendues
avec Poppler. La vue d’ensemble, la configuration du serveur, les colonnes
d’échanges et les transitions entre pages ont été inspectées. Les accents
de « Serveur école » et « Réception » sont lisibles. [PNG](s06-schema-classe.png) ·
[Rapport PDF](s06-rapport-classe.pdf) · [Page des échanges](s06-rapport-page-echanges.png) ·
[Traces CSV et JSONL](s06-exports-trace.zip)

```sh
SNS_RECORD_S06=/tmp/sinesi-s06-classe cargo test -p sns-ui-egui --lib imported_classroom_image --locked --offline
pdftoppm -scale-to 1050 -png /tmp/sinesi-s06-classe/rapport.pdf /tmp/sinesi-s06-pages/page
pdftotext -layout /tmp/sinesi-s06-classe/rapport.pdf /tmp/sinesi-s06-pages/extraction.txt
```

Le harnais emploie les mêmes opérations que les boutons. La manipulation
native de choix d’image sur macOS est couverte séparément par S02.
[Journal du harnais](s06-classe-macos.log) · [Recette S02](S01-S02-IMPORT-HOTE.md)
