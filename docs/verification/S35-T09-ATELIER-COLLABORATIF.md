# S35 et T09 — Deux ateliers et reprise locale

macOS 27.2 arm64 (26B123), Rust 1.95.0. Le harnais relie deux workbenches
par le transport de boucle locale. Il couvre les six langues et les deux
représentations.

L’hôte obtient un bail sur Poste A. Le participant voit la pastille et la
fiche en lecture seule. Le participant déplace Poste A pendant que l’hôte
prépare sa configuration. Le rejet montre le poste et le pseudonyme du
participant. Le clavier peut activer la reprise depuis la révision
courante. Après la correction, les ateliers affichent le même nouveau nom
et la révision 2.

Une simulation locale retarde l’application d’une édition distante.
L’atelier récupère l’édition reçue au retour en conception, même si
l’hôte a fermé la session. Le participant enregistre une copie distincte,
la rouvre et reprend l’édition. La révision de session et les pseudonymes
restent hors du fichier.

Le test de transport retire un participant avant qu’il lise le reçu.
L’hôte a accepté sa commande et un troisième atelier en obtient le reçu.
Une jonction manuelle transmet cette révision acquise. L’arrivée d’un
ancien reçu n’abaisse pas la révision de l’atelier déjà à jour.
Le test de saturation conserve les 32 demandes en file et refuse la
suivante. Le test de convergence en mémoire applique 120 intentions sur
trois répliques avec la graine 7325.

```sh
cargo test -p sns-collab -p sns-bridge -p sns-topology --locked --offline
cargo test -p sns-ui-egui --lib workbench::collaboration::tests --locked --offline
cargo test -p sns-ui-egui --lib --features ui-snapshots two_workbenches_explain_a_conflict_and_complete_the_edit_in_six_languages_and_views --locked --offline
```

[Schéma FR](../../crates/sns-ui-egui/tests/snapshots/j9-collaboration-conflict-diagram-fr.png) ·
[Icônes DE](../../crates/sns-ui-egui/tests/snapshots/j9-collaboration-conflict-icons-de.png) ·
[Ateliers](s35-atelier-collaboration-macos.log) · [Concurrence et reprise](t09-concurrence-macos.log)

La recette native sur deux machines reste inscrite dans
[S36](S36-RECETTE-DEUX-MACS.md).
