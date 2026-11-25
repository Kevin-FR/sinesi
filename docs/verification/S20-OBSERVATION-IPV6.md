# S20 et T06 — Observer un LAN double pile

Travail dans F-ADV-001 / RS-IPV6-J9 sur macOS 27.2 arm64, Rust 1.95.0.
Le filtre reconnaît les deux écritures équivalentes de `2001:db8:1::3`.
Le détail d’une trame IPv6 expose Ethernet et IPv6 dans les deux couches
correspondantes. ICMPv6 a un filtre propre et les champs d’IPv4 restent
testés dans la suite d’observation.

Le harnais ouvre la fiche de A, refuse une adresse mal formée et applique deux
adresses par la transaction de configuration, dont une écriture longue. Le
terminal affiche aussi l’adresse locale au lien et l’identifiant d’interface.
Le parcours enchaîne IPv4, IPv6, lecture du cache par `ndp`, puis un ping
vers un voisin absent. Le bouton de constat dans le récit ouvre au clavier le
fait `ndp.timeout` avec la cible et le port du moteur. La vue Expert montre
les mêmes entrées et leur échéance. Le pas à pas vérifie la disparition des
entrées au terme de la période virtuelle.

La suite graphique passe sur macOS avec 122 tests réussis et deux tests
ignorés. Douze nouvelles références montrent le succès, la sollicitation
sans réponse et la fiche dans les représentations Icônes et Schéma, en
FR, EN, ES, IT, PT et DE. Les captures ont été inspectées. Ce contrôle
repose sur un harnais egui et AccessKit.

```sh
cargo test -p sns-trace --test observation --locked --offline
cargo test -p sns-ui-egui --lib ipv6_journey_retells --locked --offline
cargo test -p sns-engine --test ipv6 --locked --offline
cargo test -p sns-ui-egui --test student dual_stack_terminal_inspector_story --locked --offline
cargo xtask ui
python3 scripts/check_i18n.py
```

[Observation](s20-observation-macos.log) · [Récit six langues](s20-recit-macos.log)
· [Suite graphique](s20-s21-ui-macos.log)
· [Icônes FR](../../crates/sns-ui-egui/tests/snapshots/j9-ipv6-neighbor-absent-icons-fr.png)
· [Schéma DE](../../crates/sns-ui-egui/tests/snapshots/j9-ipv6-neighbor-absent-diagram-de.png)
