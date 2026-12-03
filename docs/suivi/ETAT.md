# État de reprise — Sinesi

## Stabilisation de l’atelier — 3 décembre 2026

Revue de `18339e5..132f538` sur les bureaux simultanés, l’atelier
Construire / Tester et le thème clair. Les fichiers touchés et les preuves
figurent dans les [exigences](features.json) et les [tâches Rust](../rust/taches.json).

- **Bureaux et fichiers** — quitter un écran ferme sa vue et conserve son
  service. Un import en attente est écarté si son Explorateur est quitté,
  y compris lorsque le résultat arrive pendant cette frame. Les tuiles
  gardent leur identifiant au redimensionnement. Le bureau affiche aussi
  l’adresse IPv6 locale au lien quand aucune autre adresse n’est disponible.
  Le rappel du Terminal tient compte de l’historique de la nouvelle simulation.
- **Atelier** — le raccourci C ignore les accords de touches et la répétition.
  Le câblage écarte les premiers ports devenus indisponibles, réinitialise
  les gestes lors d’un remplacement et traduit sa confirmation à l’affichage.
  Le champ de ping conserve le focus lors du changement de thème couvert
  par le harnais. Les libellés tronqués du canevas clair se lisent au survol,
  et les diagnostics utilisent les couleurs de leur thème.

Sur macOS 27.2.1 arm64, Rust 1.95.0, `cargo xtask ci` réussit avec Clippy,
463 tests workspace réussis, neuf ignorés et quatre preuves PNG décodées.
`cargo xtask ui` compte 156 tests réussis, deux ignorés et aucun échec,
avec les références graphiques existantes. La construction et le contrôle
de `sns-web` pour `wasm32-unknown-unknown` passent en profil dev.
`cargo xtask check`, `cargo xtask layers`, `python3 scripts/docs.py render`
et `python3 scripts/docs.py check` réussissent.

La preuve sur les fenêtres secondaires repose sur le harnais. La prochaine
recette exerce deux bureaux côte à côte dans une session native et confirme
le déplacement, la remise au premier plan et la fermeture indépendante sur
les systèmes visés. Le contrôle documentaire utilise l’inventaire historique
de Filius, dont l’archive locale est absente dans ce worktree.

## Accessibilité du bureau détaché — 3 décembre 2026

F-OS-001 dans RS-APPLICATIONS-J2. Le correctif local d’eframe 0.37.0
installe l’adaptateur AccessKit de chaque fenêtre de poste avant son
affichage. L’arbre propre au poste expose l’accueil, le catalogue, les
logiciels, le Terminal et la configuration réseau. Les libellés sont
disponibles en FR, EN, ES, IT, PT et DE. Les tuiles d’accueil gardent leur
identifiant après changement du nombre de colonnes.

La tranche touche `Cargo.toml`, `Cargo.lock`, `third_party/eframe`,
`desktop/host_ui.rs`, `desktop/mod.rs`, le catalogue de traductions, les
registres et la sonde Swift. Sur macOS 27.2.1 arm64, `cargo test -p
sns-ui-egui --lib --locked --offline detached_desktop` réussit avec deux
tests. `cargo build -p sns-desktop --locked --offline` réussit. La sonde
`swift docs/verification/j9-bureau-detache-ax.swift target/debug/sns-desktop positive`
ouvre le Terminal par AccessKit, lit la réponse d’`ipconfig` et confirme
que fermer un bureau préserve l’arbre de l’autre. `cargo xtask check`,
Clippy sur `sns-ui-egui` et `sns-desktop` et la compilation de contrôle
WebAssembly passent. `cargo xtask ui` réussit avec 148 tests et deux
ignorés, dont la comparaison des trois références intégrées du Bureau.
La lecture par VoiceOver sur macOS et les recettes natives Windows et
Linux restent à exercer.
[Diagnostic, recette et témoins](../verification/J9-BUREAU-DETACHE.md#accessibilité-de-la-fenêtre-détachée--3-décembre-2026)

## Conflit d’annulation sélective en classe — 3 décembre 2026

F-ADV-014 dans RS-COLLAB-CLASSROOM-J9. Après un déplacement groupé, le
séquenceur désigne les seuls postes concernés par la retouche incompatible
la plus récente. Il indique l’auteur et la révision de cette retouche et
conserve le projet en cas de refus.

La tranche touche `crates/sns-collab/src/session.rs`, les tests
`crates/sns-collab/tests/session.rs` et `crates/sns-bridge/tests/collaboration.rs`,
le contrat de classe et les registres. Le test du séquenceur reproduit le
diagnostic initial trop large et passe après correction. Le test du pont
vérifie le refus puis la convergence après une annulation disjointe sur
macOS arm64, en boucle locale. `cargo test -p sns-collab -p sns-bridge --locked --offline`
passe 23 tests. Clippy ciblé, `cargo xtask check` et `python3 scripts/docs.py check`
réussissent après régénération des vues.
[Commandes et résultats](../verification/J9-COLLABORATION-CLASSE.md#conflit-dannulation-sélective--3-décembre-2026)

La prochaine qualification de F-ADV-014 reste la recette de classe protégée
sur deux machines physiques du même réseau local. [Recette sur deux postes](../verification/J9-DEUX-POSTES.md#classe-protégée-j9)

## Situation courante — 1er décembre 2026

**J0 à J6 sont qualifiés localement. J7 reste ouvert pour la livraison native.
La refonte élève RS-UX-J8 a ses preuves de harnais sur les trois systèmes et de
fenêtre native sur macOS et Linux. Le suivi d’extensions J8 est dans
RS-EXTENSIONS-J8.** FR EN ES IT PT DE et les vues Icônes/Schéma sont conservés.

| Registre de référence | État |
| --- | --- |
| [197 exigences](features.json) | **193 verified**, 4 implemented |
| [66 lots Rust](../rust/taches.json) | **60 verified**, 6 in_progress |
| J7 | **20 exigences vérifiées sur 22**, 2 implémentées à qualifier |
| Lots en cours de qualification ou de suivi | RS-PLATFORM-J7, RS-QUALITY-J7, RS-EXTENSIONS-J8, RS-COLLAB-J9, RS-COLLAB-CLASSROOM-J9, RS-FUTURE-J9 |

Les registres et leurs preuves sont l’autorité. Les résumés historiques ne ferment
pas une exigence; [leur chronologie antérieure](ETAT-HISTORIQUE-2026-11-08.md) est conservée.

## Bureaux simultanés — 2 décembre 2026

F-OS-001 dans RS-APPLICATIONS-J2. L’atelier ouvre une fenêtre par poste,
avec son écran et ses logiciels. Ouvrir de nouveau un poste ramène sa
fenêtre au premier plan. La fermeture d’un bureau préserve les autres et
le passage à Construire ferme tous les bureaux de la simulation.

La tranche touche `desktop/host_ui.rs`, `desktop/mod.rs`, `chrome.rs`,
`mod.rs` et `tests/host_desktop.rs`. Deux tests ciblés passent sur macOS
arm64, dont la comparaison des trois captures intégrées. Clippy, la
compilation WebAssembly et le binaire de bureau recompilé passent. Le
prochain contrôle porte sur l’usage côte à côte dans une session macOS
déverrouillée. [Commandes et résultats](../verification/J9-BUREAUX-SIMULTANES.md)

## Bureau du poste détaché — 1er décembre 2026

F-OS-001 dans RS-APPLICATIONS-J2. Dans l’application de bureau, le clic
ouvre une fenêtre système indépendante. Le navigateur utilise la fenêtre
intégrée à l’atelier. La tranche touche `desktop/host_ui.rs` et `chrome.rs`.

Le binaire recompilé a été exercé sur macOS arm64. La fenêtre du poste a
été déplacée à côté de la topologie, redimensionnée, utilisée pour saisir
`ipconfig` puis fermée avec le bouton macOS. Le harnais compare les trois
références de la fenêtre intégrée. Les contrôles internes du poste détaché
restent à exposer au lecteur d’écran sur macOS. Les manipulations natives
sous Windows et Linux restent à vérifier. [Recette et capture](../verification/J9-BUREAU-DETACHE.md)

## Bureau du poste depuis la topologie — 1er décembre 2026

F-OS-001 et F-OS-002 dans RS-APPLICATIONS-J2. En simulation, un clic sur un
ordinateur ou un portable ouvre sa fenêtre. L’accueil, le catalogue, les
logiciels et la configuration réseau du poste y sont accessibles. Entrée
sélectionne l’équipement et le bouton de l’inspecteur ouvre le Bureau au
clavier.

La tranche touche `desktop/host_ui.rs`, les modules de catalogue et de vues
applicatives, les points d’entrée de l’atelier et le catalogue des langues.
`tests/host_desktop.rs` exerce le Bureau dans une grande fenêtre et en format
compact. Les trois captures du harnais montrent l’accueil, le Catalogue et le
Terminal. `cargo xtask ui` réussit avec 146 tests et deux ignorés sur
macOS arm64. Clippy, les contrôles du dépôt, la compilation WebAssembly et le
lanceur de bureau en mode contrôle réussissent. La prochaine qualification porte sur la manipulation dans la
fenêtre native. [Recette et captures](../verification/J9-BUREAU-POSTE.md)

## Atelier Construire / Tester — 1er décembre 2026

F-UX-002 et F-UX-003 dans RS-UX-J8, F-UX-007 dans RS-UX-THEME-J9.
Le thème clair fait ressortir l’espace actif et le canevas pointillé des deux
vues. Les légendes restent lisibles à faible zoom. En mode Tester, le ping et
le Bureau du poste sélectionné sont accessibles en haut de l’inspecteur. En
fenêtre compacte, l’activation du câble à la souris ou avec C affiche le
canevas et sa consigne.

La tranche touche `toolbar.rs`, `chrome.rs`, `theme.rs`, `canvas.rs`,
`inspector.rs` et `commands.rs` dans le workbench. Les tests de
`configuration.rs` et `student.rs` couvrent le retour au canevas, les vues
claires et les six langues en format compact. Les quatorze références claires
précédentes sont archivées avec leurs empreintes.

Sur macOS arm64, `cargo xtask ui` réussit avec 145 tests et deux ignorés.
`cargo xtask check`, Clippy, la compilation WebAssembly, le contrôle du
lanceur de bureau sans fenêtre et les contrôles des registres réussissent.
La prochaine qualification porte sur la fenêtre native et son accessibilité
système. [Commandes et captures](../verification/J9-ATELIER.md)

## Thème clair par défaut — 1er décembre 2026

F-UX-007 / RS-UX-THEME-J9. L’atelier s’ouvre en thème clair, en natif comme
sur le web. `-n` suit toujours le système, avec repli clair. Le thème clair
utilise une palette pour la classe : fonds bleu très pâle, texte foncé, accent
bleu et coins arrondis. Le canevas Icônes devient clair, avec une trame de
points, des cartes blanches et des câbles sarcelle foncé. Les textes d’erreur et
de réussite restent lisibles. Le thème sombre et ses références sont inchangés.

Fichiers : `crates/sns-ui-egui/src/workbench/theme.rs` (nouveau), `canvas.rs`,
`preferences_ui.rs`, `annotations.rs`, `chrome.rs`, `missions_ui.rs`,
`trace_ui.rs`, `apps/sns-desktop/src/launch.rs`, `main.rs`, `apps/sns-web`
(lancement et couleurs de page), `tests/student.rs`, deux nouvelles références
`j9-light-cable-*` et les douze `j7-compact-light-*` régénérées.

Exécuté sur macOS arm64 : `cargo xtask ui` (toutes les références sombres et
historiques identiques), test de lancement `sns-desktop`, Clippy, vérification
wasm de `sns-web`, `cargo xtask check`. Limites : harnais seulement, pas de
fenêtre native ni d’autre système observés. Prochaine action : observer la
fenêtre native en thème clair et faire relire la palette par un enseignant.
[Détails et références](../verification/J9-THEME-CLAIR.md)

## Bureau et repères visuels — 29 novembre 2026

Le Bureau distingue les logiciels installés de l’offre à installer et
explique le rôle de chaque logiciel. Le catalogue et les onglets principaux
utilisent des pictogrammes avec libellés. Les boutons d’installation et
d’ouverture gardent un nom accessible complet. Le test d’installation du
Terminal par Entrée et la recette clavier à 150 % passent dans les six
langues. [Capture et commandes de vérification](../verification/J9-REPERES-BUREAU.md)

## Arch Linux x86_64 — 29 novembre 2026

Le paquet `sinesi-0.1.0-1-x86_64.pkg.tar.zst` s’installe avec `pacman` dans
un conteneur Arch rolling neuf. L’ouverture associée, le clavier à 150 %,
la sauvegarde et le ping réussissent dans les douze cas X11. Les 61 fichiers
d’exercice gardent leur empreinte après retrait. Le bureau rend un projet
en Wayland sous Weston headless. La régression Debian amd64 confirme les
douze cas sur le harnais d’accessibilité partagé. La fabrication Arch est
configurée dans Packages. [Paquet, commandes et preuves](../verification/ARCH-LINUX.md)

## Windows portable et affichage haute densité — 29 novembre 2026

Le ZIP Windows x64 autonome s’extrait dans un dossier inscriptible et se
lance par `Sinesi.exe`. Le profil et la récupération restent dans
`SinesiData` à côté de l’exécutable. Les deux exécutables PE et les six
empreintes de fichiers du ZIP ont été contrôlés. Le job de fabrication MSVC
est prêt dans le workflow Packages. [Fabrication et vérification du ZIP](../verification/WINDOWS-PORTABLE.md)

Sous Windows, le zoom s’adapte à une vue trop petite et retrouve la valeur
demandée lorsque la surface s’agrandit. Le harnais simule deux densités
système dans six langues et deux vues. Il vérifie aussi l’accès clavier
aux préférences. `cargo xtask ui` réussit les comparaisons de référence.
Dans le test direct du ZIP, la VM Windows est restée accessible en lecture.
L’entrée distante et l’ouverture par l’alias Parallels n’ont pas lancé
`Sinesi.exe`. Le maintien de la fenêtre et la taille du texte restent à
observer dans Windows. [Journal de la tentative](../verification/WINDOWS-PORTABLE.md#tentative-douverture-directe-dans-parallels)
[Test, commande et capture](../verification/J7-AFFICHAGE-HAUT-DPI-WINDOWS.md)

## Recette des paquets J9 — 28 novembre 2026

Les paquets publiés sur la révision `d00409a` ont été récupérés et leurs
empreintes vérifiées. Le parcours natif à 150 % passe dans les six langues et
les deux vues sur macOS arm64. Le CLI livré reproduit les cinq traces J9 et
leurs rejeux. Le job de livraison Debian amd64 passe la matrice X11 complète
et le retrait. Les douze cas passent aussi en émulation locale sur plusieurs
exécutions, avec des reprises ciblées et un retrait validé. Sur Windows Server
x64, le job confirme l’association shell et le retrait du paquet. La VM
Windows 11 ARM64 locale exécute le paquet x64 après une mise à jour le
29 novembre. Les contrôles hors interface et l’association shell passent
dans la VM. Les deux passages clavier s’arrêtent au premier cas, avant
l’envoi de touches, faute d’activation de la fenêtre dans le délai du harnais.
[Paquets, commandes, résultats et journaux](../verification/RECETTE-NATIVE-J9-2026-11-28.md)

Le kit deux postes réunit les paquets livrés, les projets et la procédure.
Les fichiers du kit ont été contrôlés par empreinte. La prochaine exécution
sur le réseau local couvre S36, la classe protégée et le transfert S08.
[Procédure et critères d’acceptation](../verification/J9-DEUX-POSTES.md)

## Développement des extensions J9 — 28 novembre 2026

Le profil de projet 11 porte les nouvelles configurations. Les scénarios,
journaux, checkpoints et sessions le lisent, et les nouvelles familles de
faits utilisent la version 13. [Contrats](../../contracts/README.md#protocoles-et-exercices-du-profil-11) ·
[Périmètre](../rust/decisions/D-025-extensions-j9.md)

| Tranche | Réalisation et preuve automatisée |
| --- | --- |
| RS-SVG-J9 | Export vectoriel de la scène annotée dans les deux vues. Le téléchargement Chromium et le rendu autonome ont été inspectés. [Export SVG](../verification/J9-EXPORT-SVG.md) |
| RS-IPV6-ROUTING-J9 | Projets IPv6 seuls, annonces, SLAAC, DAD, deux routeurs et reprise déterministe. [IPv6 routé](../verification/J9-IPV6-ROUTAGE.md) |
| RS-SWITCHING-EXTENDED-J9 | Sous-interfaces, pont VLAN v2, boucle bornée et reconvergence RSTP. [Commutation](../verification/J9-COMMUTATION-ETENDUE.md) |
| RS-ADVANCED-NETWORK-J9 | DNS avancé, expiration du cache négatif, état de liens et bouclage NAT avec fermeture TCP. [Protocoles](../verification/J9-RESEAU-AVANCE.md) |
| RS-SECURITY-LESSONS-J9 | Défenses ARP, atelier cryptographique sur le poste simulé et validation des certificats par le navigateur du simulateur. [Défenses et atelier](../verification/J9-DEFENSE-ARP-CRYPTO.md) · [HTTPS](../verification/J9-HTTPS.md) |
| RS-COLLAB-CLASSROOM-J9 | Suivi de l’enseignant, moteur piloté par l’hôte, remise volontaire, annulation sélective et invitations protégées. Les tests de domaine, de transport en boucle locale et de harnais réussissent. [Classe protégée](../verification/J9-COLLABORATION-CLASSE.md) |
| RS-WEB-INSTALL-J9 | Installation contrôlée dans Chromium, redémarrage hors ligne depuis le cache intègre et projet conservé dans IndexedDB. [Atelier web](../verification/J9-WEB-INSTALLABLE.md) |
| RS-EXT-TRANSFORMS-J9 | L’API 3 d’extension ajoute des transformations jouets sous capacité déclarée. Les tests couvrent les quotas, l’activation, le résultat déterministe et les deux anciennes API. [Transformations d’extension](../verification/J9-TRANSFORM-EXTENSIONS.md) |
| RS-DEFENCE-MISSIONS-J9 | Deux missions intégrées de défense ARP et de confiance HTTPS, avec descriptions et corrections dans les six langues. [Missions](../verification/J9-MISSIONS-SECURITE.md) |

Les traces de cinq scénarios J9 sont identiques sur le CLI, Node et Chromium.
Les versions historiques et les archives Filius font l’objet du contrôle de
compatibilité R-COMPAT-01. [Identité des traces et commandes](../verification/J9-WEB-INSTALLABLE.md#identité-des-traces-de-simulation)

La fabrication et les contrôles automatisés des paquets Windows x64,
macOS arm64 et Linux amd64 réussissent dans GitHub Actions, sur le code
de `d00409a`. Les harnais de reprise et de collaboration attendent désormais
la fin de l’autosauvegarde et les réponses du séquenceur avant d’examiner
le document ou d’envoyer une transaction concurrente.
[Paquets natifs et journaux de construction](https://github.com/Kevin-FR/sinesi/actions/runs/46173019611)

Les essais automatisés de transport de cette tranche tournent en boucle locale.

## Préparation de la recette finale — 28 novembre 2026

| Tranche | Réalisation et vérification |
| --- | --- |
| S14 · Portage J8 | L’atelier, l’interpréteur et le transport simulé intègrent les modèles de cumul par connexion et de diffusion TCP. La validation cible la compilation, l’atelier, deux clients, le quota, le projet durable, le checkpoint et le rejeu CLI. [Détail des fichiers et commandes](../verification/S14-EXTENSIONS-TCP.md) |
| S28 · Compatibilité Filius | R-COMPAT-03 passe sur le JAR officiel. Trois essais par topologie confirment la circulation répétée uniquement sur le triangle fermé. F-L2-004 consigne cet écart de référence, F-ADV-002 et RS-SWITCHING-J9 sont vérifiées. [Harnais et journal](../verification/S28-R-COMPAT-03-FILIUS.md) |
| S08 et S36 · Kit et transport | `packaging/build.py` calcule les empreintes sur les membres du ZIP. `python3 -m unittest discover -s packaging -p test_build.py -v` passe la régression du fichier remplacé. Les cinq essais de transport passent en boucle locale macOS, puis sur le PE du 25 novembre sous CrossOver. Les scénarios S08 passent dans le CLI Windows sous CrossOver. [Preuves et portée](../verification/WINDOWS-DEUX-PC.md) |
| F-UX-004 · Relecture | Le récit conserve le focus du bouton aux extrémités. Le harnais teste Tab et Entrée dans six langues et deux vues, puis le retour au direct avec une nouvelle destination. [Relecture et preuves](../verification/J8-RELECTURE-TRAJET.md) |
| J7 · CI Windows | Les lectures et écritures Python précisent UTF-8. Les treize contrôles Python passent sous CP1252 simulé, et le checkout avec CRLF conserve les 25 empreintes d’actifs et la trace canonique. [.gitattributes](../../.gitattributes) · [Commandes et preuves](../verification/J7-CI-WINDOWS-UTF8.md) |
| R-PONT · Harnais | Le client de test lit le salut du pont avant de vérifier les refus et termine l’écriture pour le cas tronqué. Les trois tests passent sur macOS et dans le binaire Windows sous CrossOver. [Procédure et preuves](../verification/J7-CI-WINDOWS-UTF8.md#harnais-du-pont-réseau) |
| J7 · Fabrication des paquets | Le workflow se déclenche à chaque changement de la fabrication. Son premier passage livre Debian amd64 et Windows x64 avec vérifications automatiques. La fabrication et le contrôle du ZIP macOS placent le chemin avant `lipo -verify_arch` pour Xcode 16.4. [Bilan et journaux](../verification/S13-LIVRAISON-J7.md#fabrication-automatisée-du-28-novembre) |

Sur macOS 27.2.1 arm64, `cargo xtask ci` passe 401 tests (neuf ignorés,
processus enfants compris), Clippy et les quatre contrôles PNG.
`cargo xtask ui` passe 131 tests (deux ignorés) et les comparaisons Metal.
Les six recettes locales du corpus Filius passent avec
`cargo test -p sns-filius-import --test import --locked --offline -- --ignored`.

**Recette en conditions réelles.** S09/S10 couvrent l’Explorateur Windows,
le clavier à 150 %, le ping, la sauvegarde et le retrait. S08 couvre
l’activation et la réouverture du projet d’extension reçu sur un second
poste. S36 couvre la collaboration et la réouverture de deux copies sur
le réseau local. Ces preuves restent nécessaires aux portes J7, J8 et
au lot de collaboration J9. [Matrice de livraison](../verification/S13-LIVRAISON-J7.md) ·
[Réception S08](../verification/R-EXT-TRANSFERT-MACOS.md) ·
[Collaboration S36](../verification/S36-RECETTE-DEUX-MACS.md)

Cette première passe suivait D-023. D-025 fixe le périmètre élargi présenté
ci-dessus. [D-023](../rust/decisions/D-023-execution-sprints-j9.md) ·
[D-025](../rust/decisions/D-025-extensions-j9.md)

## S08 et S36 · Kit de recette sur deux PC Windows x64 — 25 novembre 2026

Le ZIP portable réunit les exécutables Windows x64, les projets d’écho
et de collaboration, un lanceur avec profil de recette et les empreintes.
La marche à suivre couvre la réception du projet sur le PC 2 et une session
collaborative hébergée par le PC 1. Le correctif du mode bloquant de la
socket acceptée fait passer le cas proche de 8 Mio sous CrossOver.
Le chargement des deux projets et l’écho sont vérifiés en mode sans
fenêtre. La prochaine action est de jouer les deux parcours dans les
fenêtres natives des PC Windows. [Construction, commandes et résultats](../verification/WINDOWS-DEUX-PC.md)

## F-UX-004 et S08 · Relecture du trajet et répétition du transfert — 25 novembre 2026

Dans **Tester → Topologie**, les paquets animés rendent leur sens visible.
Le récit permet de revoir les étapes au clavier, avec l’instant virtuel et
l’équipement concerné. La relecture garde le même ensemble d’étapes pendant
que le direct continue. Le panneau, le canevas, l’animation et le catalogue
des traductions sont concernés. Sur macOS, `cargo xtask ui` passe 130 tests
avec 2 ignorés. Clippy, la compilation wasm32, `cargo xtask check` et le
contrôle documentaire réussissent. [Vérification et captures](../verification/J8-RELECTURE-TRAJET.md)

La répétition de **S08** sur le Mac de préparation a ouvert la copie de
l’archive signée, obtenu `Bonjour!` et `extension.event`, puis confirmé
le refus de démarrer sans activation après sauvegarde et réouverture.
Les empreintes des originaux concordent. Ce résultat qualifie le parcours
sur le Mac de préparation. La réception sur une seconde machine fait
l’objet des recettes de transfert macOS et Windows.
[Procédure et preuve native](../verification/R-EXT-TRANSFERT-MACOS.md)

## F-DOC-005 · Export SVG retiré — 24 novembre 2026

F-DOC-005 et RS-REPORTING-J9 sont vérifiés. La [matrice de
fidélité](../agnostique/FIDELITE.md#exports-dimage) distingue l'export SVG
retiré par Filius des exports PNG et PDF actifs. Les sélecteurs d'export
natifs et navigateur lisent une seule table, `Format::dialog`
(`crates/sns-ui-egui/src/workbench/export_ui.rs`). Le test
`document_exports_offer_png_and_pdf_but_no_svg` (`file_export.rs`) refuse
tout format d'export SVG.

Exécuté sur macOS 27.2 arm64, Rust 1.95.0 : tests de la bibliothèque
`sns-ui-egui` (35 réussis, 1 ignoré), Clippy, cible wasm32, `cargo xtask
layers`, puis `docs.py render` et `check`. [Rapport et
journal](../verification/F-DOC-005-EXPORT-SVG.md). Aucune capture : le texte
des fenêtres d'export ne change pas.

Les réserves de livraison et de compatibilité recensées le 24 novembre
ont leur état à jour dans la préparation de la recette finale ci-dessus.

## Plan des prochains sprints — 21 novembre 2026

Le [plan de travail des agents](../rust/SPRINTS.md) ordonne 40 sprints produit et
livraison et 10 sprints transverses. Chaque mandat donne son entrée, les exigences
et lots concernés, le résultat à livrer et sa recette. Le guide documentaire
et les deux registres renvoient au plan. Cette tranche porte sur la planification.

Commencer par **S01**, l’import de fichier réel dans un hôte simulé. S03, S05,
S11 et T01 peuvent avancer sur le socle actuel. S08 attend le Mac destinataire.
S09 et S10 attendent la reprise autorisée de la qualification Windows native.
Les décisions de périmètre D-018 à D-022 conditionnent les familles J9.

Contrôles exécutés sur le dépôt local : `python3 scripts/docs.py render` puis
`python3 scripts/docs.py check` (184 exigences, 51 lots, 1 061 fichiers source).
Un contrôle Python du plan a aussi vérifié les 50 identifiants ordonnés, les
renvois F/RS, les entrées de chaque sprint et l’absence de cycle entre sprints.

## Exécution des sprints sur macOS — 21 et 22 novembre 2026

| Sprint | Résultat sur la tranche |
| --- | --- |
| S01, T01 | Le sélecteur natif et la lecture quittent la frame dans `desktop/file_import.rs`. La commande VFS est appliquée par le moteur après contrôle d’exécution et d’application. Trois tests ciblés et la politique des couches passent. [Rapport](../verification/S01-S02-IMPORT-HOTE.md) |
| S02 | Après une annulation native, l’image importée est ouverte, sauvée et retrouvée dans le projet relancé sur macOS. Poste A reçoit les octets d’origine, Portable B garde son contenu. [Reçu](../verification/s02-macos-resultat.json) |
| S03 | Six recettes Filius, 20 archives contrôlées. Le rapport relie les comptes, les champs et les diagnostics à la source. [Rapport](../verification/S03-CORPUS-FILIUS.md) |
| S04 | Les exemples historiques Accumulator et Broadcast restent inactifs après import. Le scénario écho/HTTP de substitution est rejoué à trace identique. Les deux divergences sont à examiner lors de S14. [Rapport](../verification/S04-EXTENSIONS-HISTORIQUES.md) |
| S05 | Trois états de la mission DNS sont reproduits dans l’atelier et le CLI sur les mêmes projet et trace. Le profil relu conserve trois étoiles. [Rapport](../verification/S05-MISSION-DNS.md) |
| S06 | L’image importée est reçue dans le navigateur simulé. Le CSV et le JSONL concordent sur 1 436 faits. Le schéma et les 38 pages du rapport sont inspectés. [Rapport](../verification/S06-RAPPORT-EXERCICE-WEB.md) |
| S07 | Le remplacement d’un document écarte un retour d’import périmé. La récupération préserve le fichier utilisateur et le checkpoint reproduit son suffixe. [Rapport](../verification/S07-REPRISE-DOCUMENT-EXECUTION.md) |
| S08 en attente | Sur le Mac de préparation, le bundle signé renvoie `Bonjour!` et l’extension redevient inactive après sauvegarde et réouverture. La recette de réception attend le second Mac. [Recette](../verification/R-EXT-TRANSFERT-MACOS.md) |
| S09 et S10 hors périmètre | L’Explorateur et le parcours Windows natif restent à qualifier. Les essais Linux existants sont repris par S11. [Matrice](../verification/S11-MATRICE-LIVRAISON.md) |
| S11 | Les journaux Finder, clavier et Debian sont rapprochés des paquets. Les empreintes publiées sont confirmées. [Matrice](../verification/S11-MATRICE-LIVRAISON.md) |
| S12 | Les recettes réseau historiques passent dans la suite moteur et pont sur macOS. Le pont utilise deux instances locales et une activation explicite. [Recettes et journal](../verification/S12-RECETTES-RESEAU-MACOS.md) |
| S13 | Le clavier natif passe sur le ZIP macOS courant dans les douze combinaisons à 150 %. L’ouverture via le Finder attend le choix du bundle courant dans le sélecteur. F-CFG-007 et F-NFR-007 gardent la réserve Windows. [Verdict](../verification/S13-LIVRAISON-J7.md) |
| T04, S14 | La revue des preuves et des 25 empreintes d’actifs est faite. Les divergences Accumulator et Broadcast ont un propriétaire. La réception S08 et les deux réserves J7 maintiennent la porte J8 ouverte. [Revue et réserves](../verification/T04-S14-PARITE-J8.md) |
| T02 | Les états d’attente et d’erreur sont inspectés à 150 %. Le harnais vérifie le bouton, la destination et le focus dans les douze combinaisons. [Captures et test](../verification/T02-UX-IMPORT.md) |
| T03 | Le harnais à 150 % confirme la mission, l’accès clavier à l’échange et les deux retours du focus après export PDF. Les sept pages sont inspectées. [Captures et test](../verification/T03-CLAVIER-CLASSE.md) |
| T05 | Les cinq fiches donnent le périmètre retenu, le choix pédagogique ouvert, le propriétaire, les formats et l’effet d’un report. IPv6, commutation et filtrage partagent le profil de projet 10. [D-023](../rust/decisions/D-023-execution-sprints-j9.md#fiches-de-passation-t05) |
| S15, S16 | Profil 10, validation et transaction IPv6 mises en œuvre. R-IP6-001 et 16 tests de contrats passent. [Rapport](../verification/S15-S16-ADRESSAGE-IPV6.md) |
| S17 à S19 | Deux pings simultanés partagent une sollicitation, le bouclage reste local et un voisin absent expire à 1 s virtuelle. La reprise en cours de résolution et le rejeu gardent la trace. Les fichiers IPv4 de référence restent lisibles et les sorties comparées sont identiques. [Rapport](../verification/S17-S19-IPV6-ET-REPRISE.md) |
| S20, T06 | La fiche, le terminal, la trace et le cache NDP concordent en douze combinaisons langue/vue. Le récit ouvre au clavier le fait du voisin absent. `cargo xtask ui` passe 122 tests (2 ignorés). [Preuves](../verification/S20-OBSERVATION-IPV6.md) |
| S21 | La mission du voisin absent vérifie la réparation puis les pings IPv6 et IPv4. Les corrections de l’atelier et du CLI ont les mêmes octets aux deux étapes. F-ADV-001 et RS-IPV6-J9 sont vérifiés. [Correction](../verification/S21-MISSION-IPV6.md) |
| S22 à S24 | Le contrat protège les projets historiques. Les tests moteur et contrats couvrent les accès, le trunk, le routage via deux ports et les VLAN natifs discordants. Le journal et le checkpoint de référence gardent leurs octets. [Traces et essais](../verification/S22-S24-VLAN.md) |
| S25 à S28 | L’atelier, le modèle et les preuves couvrent les ports VLAN, le blocage STP, la reconvergence et la mission. Le rapport rapproche l’état du port du fait moteur. La suite graphique passe 124 tests (2 ignorés). F-ADV-002 est vérifiée. [Recettes et rapport](../verification/S25-S28-COMMUTATION.md) |
| T07 | Les p95 CPU du rendu et de la trace restent sous 100 ms dans le harnais. Trois cadences produisent la même trace. Le coût moteur de la charge VLAN progresse d’environ 78 %. [Mesures](../verification/T07-CHARGE-COMMUTATION.md) |
| S29 | Le lot A fixe la clé, l’ordre NAT, les phases, les délais virtuels et les bornes du suivi. La fixture de transition comporte douze cas. [Profil](../agnostique/PARE_FEU_ETATS_J9.md) |
| S30, S31, T08 | Le cours rejoue les mêmes verdicts du premier paquet au refus après expiration. Le moteur passe 17 essais sous interdiction des sockets hôte. Les 20 contrats et les 125 essais graphiques passent (2 ignorés dans la suite graphique). F-ADV-003 et RS-CONNTRACK-J9 sont vérifiés pour le lot A. [Preuves et trace](../verification/S29-S31-PARE-FEU.md) |
| S32 à S34 | Le contrat et le séquenceur couvrent conflits, baux et rejeu via l’éditeur. Trois répliques convergent. En boucle locale, deux instances vérifient la jonction, une copie fragmentée proche de 8 Mio et la conservation de la copie après la fermeture. [Recettes](../verification/S32-S34-COLLABORATION.md) |
| S35 et T09 | Deux workbenches convergent après un conflit dans les six langues et deux vues. L’essai de concurrence couvre la perte de connexion avant lecture du reçu, la jonction explicite et la récupération d’une copie. [Harnais](../verification/S35-T09-ATELIER-COLLABORATIF.md) |
| S36 en attente | Trois tests d’atelier passent en boucle locale. Une écriture issue de la simulation converge, un conflit préserve le contenu accepté, puis la reprise produit trois copies identiques après réouverture. R-COLLAB 6 attend deux Macs autorisés. [Recette et journal](../verification/S36-RECETTE-DEUX-MACS.md) |
| S37, S38 | Compilation wasm32 des 17 bibliothèques évaluées. Les traces des deux scénarios sont identiques dans le CLI natif, Node et Chromium. [W0](../verification/S37-PORTABILITE-WASM.md) · [Traces](../verification/S38-TRACE-WASM.md) |
| S39, T10 et S40 | Construction statique wgpu, brouillon IndexedDB, verrou d’onglet et projet portable. 24 combinaisons Chromium/Firefox à 150 %, mission réussie hors ligne et exports inspectés. La construction statique retrouve les deux traces canoniques. F-ADV-006 et RS-WEB-J9 sont vérifiés. [Recettes et mesures](../verification/S39-S40-NAVIGATEUR.md) |

La fiche, le terminal et le récit IPv6 ont leurs preuves dans
`crates/sns-ui-egui/tests/student.rs`. La mission est dans
`crates/sns-missions/missions/`. La commutation s’appuie sur `switching.rs`
dans le modèle et les protocoles, le schéma de projet et le contrat d’événements
version 12.
Les essais Windows et Linux restent hors du périmètre. S08 requiert un second
Mac. Le contrôle local des empreintes du ZIP et du projet de transfert réussit.
La CI du socle avant le moteur IPv6 passe 351 tests (processus du pont inclus), 9 ignorés et quatre preuves PNG. [Journal](../verification/sprints-ci-macos.log)
La CI locale sur la révision corrigée passe 394 essais avec neuf ignorés et
valide les quatre preuves PNG. La dernière suite de comparaison graphique
de la tranche navigateur passe 128 essais avec deux ignorés.
Le paquet de contrôle macOS corrigé passe les douze démarrages sans fenêtre,
le retrait et les 247 comparaisons R-COMPAT-01. La reprise en session
déverrouillée valide les douze parcours clavier natifs et les empreintes
des copies après retrait. [CI](../verification/sprints-ci-r-compat-macos.log) ·
[Suite graphique](../verification/sprints-ui-finale-macos.log) ·
[Paquet de contrôle](../verification/S13-LIVRAISON-J7.md)

S08 et S36 restent en attente d’un second poste. S09 et S10 maintiennent
la porte de livraison native ouverte.

### S28 · Compatibilité des checkpoints d’extensions

R-COMPAT-01 compare le CLI courant au paquet J8 signé. Le checkpoint du
scénario écho/HTTP retrouvait auparavant une trace identique avec un état
compact incompatible avec le paquet J8. Le moteur écrit de nouveau l’état
historique lorsqu’il tient dans la limite. Les deux variantes retrouvent
le même suffixe, dont les expirations ARP. Les 247 sorties comparées dans
les projets, scénarios, missions et imports sont identiques à l’octet.
`cargo test -p sns-extension-host --test limits -p sns-engine --test checkpoint -p sns-project --test contracts -p sns-cli --test extensions --locked --offline`
exerce la reprise, la forme compacte et les contrats sur macOS arm64.
[Détails et preuves](../verification/S25-S28-COMMUTATION.md#r-compat-01--comparaison-du-corpus-historique)

R-COMPAT-02 passe avec les deux CLI empaquetés. Le lecteur J8 refuse la
version 10 et relit la version 9 obtenue après annulation de la première
configuration VLAN. Les octets avant édition et après annulation sont
identiques. Le retrait du VLAN par une nouvelle édition conserve la
version 10. Les dix tests de `cargo test -p sns-topology --test editor --locked --offline`
passent sur macOS arm64. [Recette et journal](../verification/S22-S24-VLAN.md#r-compat-02--version-9-première-édition-vlan-et-annulation)

## Tranche structure — sélecteurs d’export hors frame

F-OBS-008/010, F-PROJ-005 et F-SIM-007, lots RS-OBSERVATION-J2/J7,
RS-PROJECTS-J7 et RS-ENGINE-J7. Les sélecteurs texte, JSONL, CSV, rapport
d’import Filius, checkpoint et journal utilisent désormais `export_ui.rs`.
Le nouveau `file_export.rs` possède les instantanés et l’aiguillage vers les
sérialiseurs existants. Les anciens workers d’export de `trace_ui` et
`runtime_ui` sont retirés; les panneaux `trace_table`, `import_ui` et
`runtime_ui` transmettent seulement l’intention. `chrome`, `session_ui`, le
guide et la carte d’architecture suivent ce cycle commun. Les chemins explicites
des outils utilisent les mêmes opérations. Une sélection périmée n’écrit rien;
la destination reste réservée jusqu’au reçu et une ancienne écriture ne valide
jamais une autre exécution. PNG/PDF conservent leur comportement d’instantané.

Sur macOS arm64, les six tests `--lib file_export` et les six tests d’intégration
`--test lan j7_` passent, ainsi que le build bureau. `cargo xtask ui` passe
112 tests (2 ignorés); `cargo xtask ci` passe 343 tests (9 ignorés, processus
enfants compris), Clippy et les quatre preuves PNG. Les registres et le manifeste
source passent les contrôles documentaires. La nouvelle référence d’attente est inspectée, puis
comparée; les références existantes restent inchangées. Les six formats sont
exportés par les panneaux natifs avec chemins Unicode, après un essai
d’annulation. Les trois exports de trafic conservent les mêmes 37 événements;
le checkpoint repris et le journal rejoué retrouvent la même trace canonique.
Le rapport d’import garde l’empreinte de `lan.fls`, sans exécution de code.
[Rapport et preuves](../verification/STRUCTURE-EXPORTS.md).

Prochaine tranche : sélecteur d’import de fichier réel dans un hôte simulé,
dernier `FileDialog` synchrone du workbench. Aucun test Windows/Linux ni nouveau
ZIP dans cette tranche. Le transfert R-EXT attend toujours un autre Mac.

## Tranche structure — enregistrement du projet hors frame

F-PROJ-001 et RS-PROJECTS-J1/J7 : sélection native et écriture atomique
passent par `workbench/document_save.rs`, avec chemin injecté pour les outils.
L’interface affiche une attente traduite en six langues; le reçu vérifie époque,
mode et révision. L’annulation, l’erreur et un résultat périmé préservent le
document modifié. Nouveau/Fermer ne continuent qu’après une écriture réussie.
La destination est réservée contre les exports et les préférences, en complément
de F-PROJ-003/006. Les changements concernent aussi `document`, `chrome`,
`session_ui`, `runtime_ui`, `import_ui`, `mod`, le catalogue, le test clavier et
la nouvelle référence graphique de l’attente.

Commandes exécutées sur macOS arm64 : `cargo check -p sns-ui-egui --locked
--offline`, les sept tests `--lib document_save`, le test clavier agrandi dans
les douze combinaisons et le build bureau. `cargo xtask ci` passe 337 tests
(9 ignorés, processus enfants compris); `cargo xtask ui` passe 106 tests
(2 ignorés). Le diagnostic d’extensions reçoit sa référence courante pour les
libellés déjà présents dans le catalogue; l’image antérieure est conservée.
Les registres et l’inventaire source passent les contrôles documentaires.
Le dialogue natif est manipulé sur
un bundle de développement isolé : annulation, chemin avec espaces/accents,
Commande+S et Enregistrer et continuer avant Nouveau. Le fichier obtenu garde
les sept équipements; le nouveau projet est vide. La fermeture reste une preuve
de harnais dans cette tranche. [Rapport](../verification/STRUCTURE-ENREGISTREMENT.md).

Prochaine action de structure : extraire les sélecteurs des exports de fichiers
encore synchrones et des applications simulées. Les tests Windows/Linux restent
reportés. R-EXT attend toujours le parcours de transfert sur un autre Mac selon
la [recette de réception](../verification/R-EXT-TRANSFERT-MACOS.md).

## Tranche J8 — atelier d’extensions et isolation

F-EXT-001 à F-EXT-004 et F-EXT-006 sont vérifiées sur macOS arm64.
Dans Construire en mode Expert, l’atelier compile plusieurs sources,
localise les diagnostics et embarque les modèles client TCP, serveur écho
et page HTTP dans le projet. Le bureau simulé permet l’installation et
l’activation explicite. L’hôte borné appartient à `sns-extension-host`.
Le moteur réutilise TCP, HTTP, le VFS et la trace sans dépendance tierce
supplémentaire. Le lecteur de projets conserve les pièces Filius inactives.

Les tests ont exercé l’atelier, la sauvegarde et la réouverture sur le Mac,
le CLI, le rejeu à trace identique et l’arrêt par quotas. `cargo xtask ui`
passe 98 tests sur Metal, dont la nouvelle capture du diagnostic. Le test
d’intégration exporte le projet d’exercice R-EXT avec le serveur écho installé
et inactif. Une copie a été validée et ouverte avec le ZIP final sur le même
Mac. Le dossier de transfert réunit le ZIP, le projet et leurs empreintes.
Le [Mac de réception](../verification/R-EXT-TRANSFERT-MACOS.md) doit encore
prouver l’ouverture inactive, l’écho après activation puis la réouverture
inactive après un enregistrement pendant l’exécution. Les chemins réalisés
figurent dans RS-EXTENSIONS-J8. [Commandes et preuves](../verification/J8-EXTENSIONS.md) ·
[Contrat](../agnostique/EXTENSIONS_J8.md)

## Tranche J7 — paquet macOS et LaunchServices

L’identité du projet et du binaire est contrôlée même si les chemins
contiennent un alias système ou un nom Unicode décomposé. Sur macOS arm64,
le paquet de référence a livré le projet à une fenêtre native par
LaunchServices, y compris en laissant le système choisir l’application
associée à `.sinesi`. Le nouveau ZIP est signé localement et passe la recette
sans fenêtre dans les douze combinaisons. Le 17 novembre, le Finder ouvre un
projet Unicode dans le bundle du ZIP final et la matrice clavier native passe
dans les douze combinaisons à 150 %. Commande+S enregistre le projet, le
tableau montre la réponse ICMP et les fichiers d’exercice gardent leurs
empreintes au retrait. Les validations Windows et Linux restent reportées.
[Recette native macOS](../verification/J7-MACOS-NATIF-2026-11-17.md) ·
[Preuves antérieures](../verification/J7-MACOS-REPRISE.md)

## Clôture J0 — isolation du réseau hôte, de l’import et du rendu

F-NFR-001, F-NFR-006 et RS-QUALITY-J0 sont vérifiés. Les recettes LAN et
DNS/HTTP réussissent sous interdiction Seatbelt des sockets réelles. Les tests
d’import et de rendu refusent chemins sortants, XML à entités externes et
ressources HTML externes. [Commandes et preuves](../verification/J0-ISOLATION-MACOS.md)

## Tranche J8 — recette native macOS et clôture

RS-UX-J8 vérifié. Le parcours élève a été exécuté dans la fenêtre native macOS
pilotée par l’accessibilité : carte des missions, mission « Le câble oublié »,
explication, câble guidé, ping réussi raconté, trois étoiles, passage Expert et
profil relu (`level = expert`, étoiles enregistrées). Les missions d’enseignant
s’ouvrent par le chargement de document asynchrone (section « De la classe »).
Les suites élève et missions passent aussi sous Debian 12 arm64 (138 tests) et
Windows x64 sous CrossOver (15 tests). [Recette native](../verification/J8-NATIF-MACOS.md) ·
[Trois systèmes](../verification/J8-TROIS-OS.md)

## Tranche J8 — missions évaluables et finitions

F-ADV-004 (implemented) dans RS-UX-J8, décision [D-016](../rust/decisions/D-016-missions.md).
Le crate sans interface `sns-missions` (format version 1, contrôles sur projet et
trace, étoiles, correction) est déclaré dans la politique de couches; `sinesi
mission-check` exporte la correction. Trois missions intégrées en six langues, dont
la panne DNS réparée de la recette F-ADV-004, vérifiée sur simulation réelle.
L’atelier ajoute le bouton Missions, la carte par chapitre et la carte de mission;
les étoiles sont un champ facultatif `missions` du profil 2. Contrats
`mission`/`mission-report`. F-UX-006 (fiche pédagogique, avis sur la passerelle)
est implémentée dans la tranche précédente de la même série.

Finitions : placement libre des nouveaux équipements, fenêtre de messagerie qui ne
déborde plus, capture de mission stabilisée. Commandes exécutées : `cargo xtask
check`, `cargo xtask layers`, Clippy (avec et sans captures), `cargo test
--workspace`, suite graphique complète et `cargo xtask ui` (33 tests), sur macOS
arm64. Les missions d’enseignant s’ouvrent depuis la carte par le chargement de document
asynchrone existant (section « De la classe »). Limite : harnais seulement.
Prochaine action : qualification native et trois OS du parcours élève.
[Missions](../verification/J8-MISSIONS.md) · [Parcours élève](../verification/J8-UX-NIVEAUX.md)

## Tranche J8 — paquets animés et récit du trajet

F-UX-004 (implemented) dans RS-UX-J8. En mode Tester, chaque `ethernet.sent` de
la trace devient une pastille colorée qui parcourt son câble (demande orange,
réponse bleue, ARP violet); les départs sont espacés et l’arriéré est borné.
« Le voyage du paquet », sous le canevas, raconte les étapes en langage courant
depuis la trace (`src/story.rs`, lecture seule) et explique les échecs : absence de
passerelle (`routing.no_route`), ARP sans réponse, délai, TTL. Détail technique au
niveau Expert. Nouveaux fichiers : `story.rs`, `workbench/packets.rs`,
`workbench/story_ui.rs`; modifiés : `canvas.rs`, `trace_table.rs`, `mod.rs`,
`lib.rs`, catalogue, `tests/student.rs`. 36 références `j8-story-*`/`j8-packet-*`;
9 familles de références en mode Tester changent avec le panneau. Commandes :
`cargo xtask check`, Clippy (avec et sans captures), `cargo test --workspace`,
suite graphique complète et `cargo xtask ui` (30 tests), en succès sur macOS arm64.
Limite : harnais seulement; l’animation à vitesse réelle n’a pas été observée dans
l’application native.
[Commandes et preuves](../verification/J8-UX-NIVEAUX.md)

## Tranche J8 — palette illustrée et câble guidé

F-UX-003 (implemented) dans RS-UX-J8. La palette montre six tuiles colorées avec
le symbole de la vue courante; leur nom accessible reste « Ajouter un … ». L’outil
Câble est un bouton à bascule et une bulle accessible sur le canevas guide les
deux clics puis confirme le câble posé. Fichiers : `inspector.rs`, `canvas.rs`,
`commands.rs`, `mod.rs`, catalogue, `tests/student.rs` et 12 références
`j8-cable-*`; 23 références changent avec la palette. Commandes exécutées :
`cargo xtask check`, Clippy workspace, `cargo test --workspace`, suite graphique
complète et `cargo xtask ui` (29 tests), toutes en succès sur macOS arm64.
Limite : harnais seulement.
[Commandes et preuves](../verification/J8-UX-NIVEAUX.md)

## Tranche J8 — interface élève : niveaux et trois espaces

F-UX-001 et F-UX-002 (implemented) dans RS-UX-J8, nouveau domaine UX.
[D-015](../rust/decisions/D-015-interface-eleve.md) retient une seule interface :
niveau Élève par défaut, niveau Expert pour import Filius, exécutions et export,
préférence `display.level` facultative du profil v2 (aussi en configuration
administrateur et en option temporaire). Construire/Tester/Annoter remplacent
Conception/Simulation/Documentation avec F2/F3/F4 et une consigne traduite.
Le nouveau module `workbench/toolbar.rs` possède la barre; `chrome.rs` la compose.

Les 519 PNG J0–J7 sont archivés avec manifeste; 315 références sont régénérées,
36 `j8-student-*` ajoutées. Commandes exécutées : `cargo xtask check`, Clippy
workspace, `cargo test --workspace`, suite graphique complète et `cargo xtask ui`
(28 tests), toutes en succès sur macOS arm64. Limite : harnais seulement, pas de
recette native ni trois OS. Écart antérieur absorbé, corrigé depuis (tranche missions) : fenêtre de
messagerie plus étroite, zone de texte rognée (`j6-mail-client-*`).
[Commandes et preuves](../verification/J8-UX-NIVEAUX.md)

## Tranche J7 — recette clavier de la fenêtre macOS

F-CFG-007 et F-NFR-007 dans RS-PLATFORM-J7 et RS-QUALITY-J7.
Le pilote de qualification macOS ajoute un mode clavier à 150 %.
Il prévoit l’ouverture par LaunchServices, le contrôle AX du focus, la
sauvegarde par Commande+S et la lecture de la réponse ICMP. Les touches
sont destinées au seul processus d’exercice au premier plan.

Le pilote compile pour macOS 13 et le binaire du ZIP relit les douze
profils préparés. La recette de paquet préserve les huit fichiers
d’exercice au retrait. Le Mac est verrouillé. L’ouverture via Finder
et l’exécution clavier native restent à valider sur macOS, ainsi que
l’Explorateur et le clavier sur Windows.
[Commandes et preuves](../verification/J7-MACOS-CLAVIER.md)

## Tranche J7 — recette clavier de la fenêtre Windows

F-CFG-007 et F-NFR-007 dans RS-PLATFORM-J7 et RS-QUALITY-J7.
La recette Windows prépare les douze profils à 150 %, observe le focus
UI Automation avant d’activer un contrôle et refuse d’envoyer des touches
si le premier plan change. Elle vérifie le projet sauvegardé, la réponse
ICMP et les empreintes de tous les fichiers d’exercice au retrait.

Les douze profils sont relus par le binaire Windows sous CrossOver.
L’analyse PowerShell et le test synthétique de séquence et de perte du
premier plan passent. L’exécution UI Automation et le passage par
l’Explorateur restent à faire dans une session Windows. Finder et le
clavier macOS restent également à qualifier.
[Commandes et preuves](../verification/J7-WINDOWS-CLAVIER.md)

## Tranche J7 — recette LaunchServices macOS

F-CFG-007 et F-NFR-007 dans RS-PLATFORM-J7 et RS-QUALITY-J7.
Le fabricant macOS contrôle les exécutables Mach-O. La recette valide
la signature du bundle et sa déclaration exclusive de `.sinesi`, puis
les douze démarrages par chemin explicite, l’import et le rejeu. Le
retrait préserve le projet. Un binaire Windows et un bundle déclarant
aussi `.json` sont refusés.

Le pilote LaunchServices compile pour macOS 13 et son option graphique
est disponible dans le workflow. La session locale reste verrouillée.
L’événement d’ouverture, le passage par Finder et le clavier natif
macOS restent à valider, ainsi que l’Explorateur et le clavier sous
Windows. [Commandes et preuves](../verification/J7-MACOS-LAUNCHSERVICES.md)

## Tranche J7 — installateur Windows x64 de compatibilité

F-CFG-007 et F-NFR-007 dans RS-PLATFORM-J7 et RS-QUALITY-J7.
Les deux exécutables x64 sont compilés avec Rust/MinGW et empaquetés par
Inno Setup 6.7.4. Sous CrossOver, l’installation écrit le ProgID et la
commande de document attendus. Les binaires installés passent les douze
combinaisons de démarrage, l’import, le ping, le rejeu et les PNG. Le retrait
efface les inscriptions testées et conserve l’empreinte du projet.
Le harnais clavier Windows x64 passe aussi sous CrossOver, à 150 %
dans les douze combinaisons.

Le fabricant contrôle les en-têtes PE et le workflow provisionne ISCC.
La recette MSVC, l’Explorateur et le clavier Windows natifs, ainsi que
Finder et le clavier macOS natifs, restent à qualifier.
[Commandes et preuves](../verification/J7-WINDOWS-COMPATIBILITE.md)

## Tranche J7 — fenêtre installée et raccourci de sauvegarde

F-CFG-007 et F-NFR-007 dans RS-PLATFORM-J7 et RS-QUALITY-J7.
Le raccourci utilise les modificateurs de l’événement clavier. Un Ctrl
relâché avant le rendu ne perd plus la sauvegarde. Le fabricant Debian
refuse les binaires d’un autre format ou d’une autre architecture.

Debian 12 arm64 et amd64 sous émulation passent chacun les douze parcours
GIO, AT-SPI et clavier à 150 %. Le retrait préserve les 61 fichiers de
projet, de préférences et de récupération recensés pour chaque architecture.
Le ZIP macOS reconstruit passe par chemin explicite dans les douze
combinaisons. Finder, Windows et leurs parcours clavier natifs restent
à qualifier. [Commandes et preuves](../verification/J7-BUREAU-NATIF-DEBIAN.md)

## Tranche structurelle — manifestes et preuves graphiques

RS-QUALITY-J0 et F-NFR-008. La comparaison de SolidCraft et WordCraft
confirme le découpage actuel. Les manifests bureau et présentation déclarent
leurs fonctionnalités graphiques, avec la même résolution Cargo sur 521
paquets et le même lockfile. `xtask ui` neutralise le mode de régénération
hérité. Les 25 tests graphiques passent et les 519 PNG de référence recensés
sous le crate UI conservent leurs empreintes. Les statuts restent inchangés.
La prochaine extraction produit vise les sélecteurs d’enregistrement et d’export.
[Comparaison et commandes](../verification/STRUCTURE-COMPLEMENTS-2026-11.md)

## Tranche J7 — qualification bureau partielle

F-CFG-007 et F-NFR-007 dans RS-PLATFORM-J7 et RS-QUALITY-J7.
F-PROJ-001 et RS-PROJECTS-J1 sont vérifiés. Le harnais à 150 % couvre les
douze combinaisons langue/vue sur macOS arm64 et Debian 12 arm64/amd64.
Le paquet Debian amd64 passe la recette GIO sous Xvfb, sous émulation.
Le script Windows vérifie désormais la fenêtre du processus lancé via le
ProgID et le retrait de l’inscription. Son contrôle local porte sur PowerShell
et C#. L’exécution native Windows, l’ouverture Finder en session
déverrouillée et l’accessibilité native restent les prochaines validations.
[Commandes et preuves](../verification/J7-LIVRAISON-CLAVIER-AMD64.md)

## Tranche J7 — qualification du corpus et du courrier

F-PROJ-005 et RS-PROJECTS-J7 sont vérifiés. Les 20 rapports couvrent les
champs convertis, les pertes et les extensions conservées inactives. Le
corpus fournit 14 configurations clientes, 12 comptes serveur, 19 messages
dans les dossiers clients et deux en boîte serveur. Les contacts sont
qualifiés sur une archive synthétique. La relève POP3 simulée récupère les
deux messages serveur avec reprise et rejeu identiques.

Les cinq fichiers modifiés sont dans `sns-filius-import`. Les preuves publient
les rapports et un condensat de la recette POP3, sans corps ni secrets.
Les identités supplémentaires, dates locales et brouillons restent dans les
originaux. Les six langues et les vues Icônes/Schéma sont conservées.
La prochaine porte de sortie est la qualification interactive et Windows.
[Commandes et preuves](../verification/J7-IMPORT-COURRIER.md)

## Tranche J7 — paquets et associations

F-CFG-007 est implémentée et F-NFR-007 reste en cours. La construction native et
la matrice sont dans `packaging/` et `.github/workflows/packages.yml`. Les projets
`.sinesi` utilisent le chargeur existant, avec ouverture des anciens JSON.

Debian 12 arm64 installe le paquet, ouvre le projet via GIO sous Xvfb et le
préserve au retrait. Le ZIP macOS arm64 passe l’inspection de l’association,
le lancement par chemin explicite et le retrait en espace temporaire. Les deux
paquets passent 12 combinaisons langue/vue et les recettes CLI de sauvegarde,
ping, checkpoint, rejeu et export. L’installateur Windows et le Finder en
session déverrouillée restent à qualifier, ainsi que les parcours interactifs
de livraison et d’accessibilité.
[Paquets, commandes et preuves](../verification/J7-LIVRAISON-PAQUETS.md)

## Tranche J7 — import RIP et annotations

Cette tranche couvre 17 routeurs RIP
et 67 annotations avec géométrie et style. Les cinq fichiers de code et de tests
modifiés sont dans `sns-filius-import`. Sur l’exemple Internet, sept routeurs
convergent, un ping traverse les routes apprises à l’aller et au retour, et le
rejeu intégral comme la reprise depuis le checkpoint reproduisent la trace.

Les contrôles comparent les octets des entrées des 20 archives. Les deux PNG
importés ont été décodés et inspectés. Ils montrent des textes tronqués et des
recouvrements sur la topologie dense, avec les textes complets dans le projet.
Les langues FR EN ES IT PT DE et les vues Icônes/Schéma restent couvertes.
La livraison multiplateforme reste à qualifier.
[Commandes et preuves](../verification/J7-IMPORT-RIP-DOCUMENTATION.md)

## Tranche J7 — import NAT et filtrage

Le NAT des passerelles, les
redirections et les politiques de filtrage représentables sont convertis.
Les six fichiers modifiés sont dans `sns-filius-import`. Le corpus conserve
trois redirections et deux politiques de six règles. Les 20 originaux sont
préservés. Le moteur reçoit HTTP 200 derrière une redirection, exerce les
décisions d’autorisation et de refus, puis restaure et rejoue les traces.
Les six langues et les vues Icônes/Schéma restent couvertes par le harnais.

Les travaux RIP et présentation sont suivis dans la tranche suivante.
[Commandes et preuves](../verification/J7-IMPORT-NAT-FILTRAGE.md)

## Tranche J7 — import DHCP et routage statique

L’import convertit les plages DHCP
actives, les réservations valides et les routes statiques manuelles. Le mode client
d’une passerelle reste côté WAN. Son serveur distribue les baux côté LAN.
Les cinq fichiers modifiés se trouvent dans `sns-filius-import`. Les traductions,
les vues et le schéma du rapport restent inchangés.

Sept tests portables, trois tests du corpus et Clippy passent. Les 20 fichiers
conservent les octets de leurs entrées. Le moteur délivre deux baux sur le scénario
DHCP et fait passer un ping historique par les routes statiques dans les deux sens.
[Commandes et preuves](../verification/J7-IMPORT-DHCP-ROUTES.md)

## Tranche structurelle — ouverture de documents

F-PROJ-001 et F-PROJ-005, dans la suite de RS-PROJECTS-J7 et RS-QUALITY-J0.
F-TOP-001 et RS-TOPOLOGY-J1 sont qualifiés. Les sélecteurs d’ouverture et
la lecture du projet passent hors de la frame. Le chemin sélectionné rejoint les
traitements existants d’import, de scénario, de checkpoint ou de rejeu.
L’installation d’un projet est commune à Nouveau, Ouvrir, Exemples et Import.
Une sélection annulée, invalide ou périmée préserve le document courant.

Le changement touche `workbench/document.rs`, ses appelants, le catalogue et
AGENTS. F-PROJ-001 garde son statut vérifié et F-PROJ-005 reste partielle.
Les sélecteurs d’enregistrement et certains exports restent synchrones.
La qualification s’appuie sur les chemins injectés par les tests. Le dialogue
natif reste à vérifier en session macOS déverrouillée.
La prochaine tranche fonctionnelle de J7 vise la qualification du corpus d’import.

`cargo xtask ci` et `cargo xtask ui` réussissent localement avec 287 tests
du workspace, un enfant du pont et 25 tests graphiques. Les 520 PNG conservent
leurs empreintes. Les registres et le manifeste ont été contrôlés.
[Commandes et preuves](../verification/STRUCTURE-OUVERTURE.md)

## Dernière tranche — lancement et exemples

**F-CFG-005 et F-CFG-008 sont vérifiées localement.** `-n` suit le thème
système. `-s` propose 840 × 600, les onglets et une échelle de 90 %, avec
un minimum de fenêtre de 640 × 480. Le lanceur applique les options
explicites valides après le préréglage compact. Les contrôles de lancement
et la politique de persistance sont décrits dans le
[profil portable](../agnostique/CONFIGURATION_J7.md).

Le catalogue partagé par le menu et l’aide comprend 14 projets.
La liaison directe, l’atelier ARP et les deux projets modem s’ajoutent
aux exemples précédents. Les treize recettes correspondent aux familles
de F-CFG-008, avec RIP détaillé à côté des routes statiques.
[Catalogue](../agnostique/EXEMPLES_J7.md) · [Recettes](../rust/EXEMPLES_J7.md)

La suite locale a réussi avec 284 tests du workspace et un enfant du
pont, cinq ignorés et Clippy sans avertissement. La suite graphique
compte 25 tests et 132 références. Douze captures compactes couvrent
FR EN ES IT PT DE et les vues Icônes/Schéma. Le manifeste courant compte
821 fichiers.
[Preuves de qualification](../verification/J7-LANCEMENT-EXEMPLES.md)

## Journal technique

**F-CFG-006 est vérifiée.** La tranche suivante a qualifié n/s. Les options
`-v`, `-l` et `--log-file` sont raccordées au lanceur. Le fichier neuf est
annoncé à son chemin absolu et les rôles du projet, des profils et de la
récupération sont protégés. Dans Exécutions, l’export situe une erreur avec des
codes d’étape prédéfinis. Le fichier de lancement conserve les 256 premières
entrées et l’export manuel les 256 dernières. Le journal n’a accès ni aux
secrets ni au contenu des exercices.

Les fichiers principaux sont le lanceur, `sns-settings/src/diagnostics.rs`,
`sns-project/src/destination.rs` et les opérations d’export de l’atelier.
Clippy et les 278 tests du workspace plus un enfant du pont ont réussi, avec
cinq tests ignorés. La suite graphique compte 23 tests et 120 références.
Les douze nouvelles captures couvrent les six langues et les deux vues.
Le manifeste contient 805 fichiers. Les limites de qualification, commandes et
artefacts figurent dans le [rapport](../verification/J7-DIAGNOSTIC.md).
Le [contrat portable](../agnostique/DIAGNOSTIC_J7.md) et
l’[adaptateur Rust](../rust/DIAGNOSTIC_J7.md) décrivent la réalisation.

## Facteur d’attente RTT

**Le facteur RTT est vérifié.** Le
[contrat portable](../agnostique/ATTENTES_J7.md), l’[adaptateur](../rust/ATTENTES_J7.md),
[D-014](../rust/decisions/D-014-attentes-j7.md) et les
[preuves](../verification/J7-ATTENTES.md) décrivent `-r/--rtt-factor` 1–5. Les
attentes ARP, ICMP, TCP, DHCP et applicatives sont étendues en temps virtuel. Les
câbles, durées de vie, cadence RIP et intervalle du ping du terminal sont conservés.
Sur le réseau lent de recette, le facteur 1 expire avant la réponse ARP; le facteur 5
obtient un ping. Rejeu et continuation reproduisent exactement la trace.

Le moteur, le workbench, les lanceurs et les schémas sont raccordés. L’exécution
standard garde les formats 1; les versions 2 stockent le facteur étendu dans le
journal et le checkpoint. La reprise privilégie la politique enregistrée; un nouveau
réseau reprend celle du lancement. Les préférences ne reçoivent pas cette option.

Qualification locale : 38 tests ciblés, **274 tests workspace plus un enfant du pont**,
cinq ignorés, Clippy sans avertissement; **22 tests GPU et 108 références** comparées.
Six aides et douze rapports natifs sans fenêtre, **851 clés × six langues**;
**496 PNG antérieurs inchangés**. Registres et inventaire contrôlés avec le référentiel.
Le manifeste RTT contient **790 fichiers**, révision `sha256:bbd20f87e9e141f1b10d02655d53e95a0c94199ac7418a8018e905aa7eb2bf05`.
Le workspace reste à 20 membres et aucun paquet tiers ne change.

La tranche suivante a raccordé v/l et qualifié F-CFG-006.

## Dernière revue structurelle — 9 novembre 2026

**RS-QUALITY-J0 reste en cours; F-NFR-002/008 conservent leur qualification.** La
[comparaison actualisée](../rust/REVUE_STRUCTURE_2026_11.md) relit les quatre fichiers
SolidCraft/WordCraft à des révisions figées et ordonne les extractions suivantes.
Le contrôle des couches active désormais toutes les fonctionnalités Cargo : une
GUI optionnelle désactivée par défaut ne peut plus lui échapper. Les métadonnées
des membres héritent aussi de la racine. AGENTS, le guide, la décision D-011 et les
deux scripts de politique sont actualisés; aucun fichier Rust ni manifeste Cargo
ne change dans cette tranche.

[Preuves](../verification/STRUCTURE-REVUE-2026-11.md) : douze tests de politique,
`cargo xtask ci` réussi localement, Clippy sans avertissement, 265 tests workspace
plus un enfant du pont, cinq ignorés, quatre PNG contrôlés. Les 496 PNG du manifeste
précédent, les catalogues FR EN ES IT PT DE et les contrats restent identiques.
Aucun test GPU supplémentaire n’est revendiqué pour cette modification d’outillage.
Le manifeste de cette revue contient **787 fichiers**, révision
`sha256:40cc7928a7359d07ae577db0e47b05f5701e34c821bade2937ac0adc05cc83de`.
Les identifiants, `planned_paths` et statuts des deux registres sont préservés.
L’extraction des sélecteurs d’ouverture est suivie en tête de cette page.

## Dernière tranche : configuration de démarrage

**F-CFG-004 est vérifiée.** Le
[profil portable](../agnostique/CONFIGURATION_J7.md), l’[adaptateur](../rust/CONFIGURATION_J7.md),
[D-013](../rust/decisions/D-013-configuration-j7.md) et la
[qualification](../verification/J7-CONFIGURATION.md) fixent les priorités intégrées /
administrateur / utilisateur / CLI, les valeurs sûres et les diagnostics localisés.
L’état avant CLI est distinct de l’affichage effectif; les modifications UI ne
copient pas les options temporaires sans rapport dans le profil.

Le lanceur propose aide, version longue, contrôle sans fenêtre, chemins, répertoire
de travail et options d’affichage. Il partage la résolution et le constructeur du
projet avec l’interface. Les fichiers sont préservés sur invalidité et protégés selon
leur rôle, y compris après traversée `..` et liens. Les clics ordinaires dans l’aide
ne mémorisent plus de géométrie temporaire; un déplacement réel reste enregistré.

Fichiers principaux : `sns-settings/src/configuration.rs`, `workbench/configuration_ui.rs`,
`apps/sns-desktop/src/launch.rs`, point d’entrée natif, contrats/fixtures et recettes.
Les chemins précis sont dans le registre Rust. Les préférences d’affichage restent
qualifiées dans leur [rapport](../verification/J7-AFFICHAGE.md).

Qualification : **265 tests workspace et un enfant**, cinq ignorés, Clippy sans
avertissement et contrôles réussis; **21 tests de la suite graphique**, **108 captures
comparées sans mise à jour**, dont **12 nouvelles**, **483 anciennes images inchangées**;
**849 clés × six langues**. Le vrai binaire est testé sans fenêtre, avec les six
langues, le projet effectivement chargé, les valeurs invalides et les chemins.
Six aides et douze rapports réels sont aussi enregistrés, entrées inchangées.

Manifeste : **787 fichiers**,
`sha256:e4b36f5f1bf57c7a268f27ce0bd12dcb529ad9e170e071e84d69c9c7fcff48d2`.
Le workspace reste à **20 membres**; aucun paquet tiers ajouté, retiré ou changé.

## Socle et périmètre déjà qualifié

La [décision D-011](../rust/decisions/D-011-structure-et-workflow.md), le
[guide de développement](../rust/DEVELOPPEMENT.md) et la [carte actuelle](../rust/ARCHITECTURE.md)
fixent les responsabilités et les vérifications communes. Le [complément de politique](../verification/STRUCTURE-POLITIQUE-2026-11.md)
refuse une catégorie mal orthographiée avant l’analyse du graphe.

- [Import](../verification/J7-IMPORT-EN-COURS.md) : données ZIP/XML bornées, original préservé, rapport de pertes; **F-PROJ-005 reste implemented**, pas verified.
- [Scénarios/reprise/rejeu](../verification/J7-REPRISE-EN-COURS.md) et [pannes de liaison](../verification/J7-PANNES.md) : F-SIM-007/008.
- [Duplication/alignement](../verification/J7-TOPOLOGIE.md) et [nuage](../verification/J7-PRESENTATION.md) : F-TOP-009, F-EQU-008.
- [Observation](../verification/J7-OBSERVATION.md) et [diagnostic interne](../verification/J7-TERMINAL.md) : F-OBS-006/008, F-CLI-019.
- [Session/récupération](../verification/J7-SESSION.md) : F-PROJ-003/006.
- [Notes/zones](../verification/J7-ANNOTATIONS.md), [PNG](../verification/J7-PNG.md) et [PDF](../verification/J7-RAPPORT.md) : F-DOC-001/002/003/004.
- [Aide contextuelle et informations](../verification/J7-AIDE.md) : F-CFG-002; F1 et Échap préservent une saisie active.

## Prochaine action et limites

Les validations Windows et Linux sont suspendues à la demande de l’utilisateur.
La livraison J7 conserve la qualification Windows native en attente. Les
preuves de la tranche courante sont exécutées sur macOS arm64. Les registres
détaillent les qualifications restantes. Les archives Filius et network-kit
restent des références en lecture seule.
