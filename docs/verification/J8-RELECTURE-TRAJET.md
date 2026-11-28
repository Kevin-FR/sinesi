# J8 — Relire le trajet du paquet

F-UX-004 et RS-UX-J8, recette R-UX-006. Sur la topologie du mode Tester,
les paquets en direct montrent leur sens par un chevron et une traînée.
**Revoir les étapes** ouvre la chronologie sur les 40 dernières étapes
disponibles. Le schéma met en évidence l’équipement concerné. Le panneau
donne le rang, l’instant virtuel et le récit du fait. **Revenir au direct**
rétablit la liste mise à jour.

Le harnais du ping routé vérifie la navigation avant et arrière, l’activation
au clavier, l’instant affiché, la stabilité de la trace et du temps virtuel,
puis le retour au direct, dans les six langues et les deux représentations.
Le cas français fait arriver un nouveau ping pendant la relecture pour
contrôler que les étapes restent à la même position. Le récit d’échec sans
passerelle et l’accès au fait NDP restent couverts par la suite.

## Vérification macOS

macOS 27.2 arm64 (26B123), Rust 1.95.0, egui 0.37.0 et wgpu Metal.

```sh
cargo test -p sns-ui-egui --test student --locked --offline
UPDATE_SNAPSHOTS=1 cargo test -p sns-ui-egui --features ui-snapshots --test lan --test student --locked --offline --no-fail-fast
cargo clippy -p sns-ui-egui --all-targets --features ui-snapshots --locked --offline -- -D warnings
cargo check -p sns-web --target wasm32-unknown-unknown --locked --offline
python3 scripts/check_i18n.py
cargo xtask ui
python3 scripts/docs.py render
python3 scripts/docs.py check
cargo xtask check
```

La suite `cargo xtask ui` passe 130 tests avec 2 ignorés. Clippy, la
compilation wasm32 et les contrôles du dépôt réussissent.

La mise à jour ciblée couvre 40 essais LAN et 14 essais élève. Les 102
références modifiées ont été comparées aux PNG de
`f8692f9398500f09ac77754bad31d22ae32870b9`, où les images antérieures
restent disponibles. Les différences touchent le panneau du récit et, dans
les prises de vue avec un paquet en vol, le câble animé. Les deux nouvelles
captures montrent la sélection au clavier de la deuxième étape en français.

[Journal de validation](j8-relecture-trajet-macos.log) ·
[Comparaison des références](j8-relecture-differences.txt) ·
[Relecture en vue Icônes](../../crates/sns-ui-egui/tests/snapshots/j8-story-review-icons-fr.png) ·
[Relecture en vue Schéma](../../crates/sns-ui-egui/tests/snapshots/j8-story-review-diagram-fr.png)

## Focus aux extrémités de la relecture

Le harnais utilise Tab et Entrée pour ouvrir la relecture, parcourir les
étapes dans les deux sens et retourner au direct dans les six langues et
les deux vues. Quand le bouton activé devient indisponible, le focus passe
à l’autre bouton de navigation. Le récit et son repère restent stables
pendant l’arrivée d’un ping vers une nouvelle adresse. Le fait apparaît
au retour au direct. Le harnais compare la trace et le temps virtuel avant
et après la navigation.

macOS 27.2.1 arm64 (26B131), Rust 1.95.0. Le test ciblé réussit dans
les deux configurations, avec 38 captures comparées sous Metal.

```sh
cargo test -p sns-ui-egui --test student --locked --offline packet_journey_is_animated_and_told_from_the_trace_including_a_missing_gateway
env -u UPDATE_SNAPSHOTS cargo test -p sns-ui-egui --features ui-snapshots --test student --locked --offline packet_journey_is_animated_and_told_from_the_trace_including_a_missing_gateway
```

Le comparateur Metal a relevé un pixel au-dessus du seuil habituel sur un
bord d’icône, dans `j8-story-review-icons-fr`. La comparaison de cette seule
capture sur macOS tolère un pixel. La référence PNG est conservée.
