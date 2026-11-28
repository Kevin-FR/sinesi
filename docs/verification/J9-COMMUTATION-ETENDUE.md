# Vérification de la commutation étendue J9

F-ADV-008 et RS-SWITCHING-EXTENDED-J9. macOS 27.2.1 arm64 (26B131), Rust
1.95.0. Les recettes emploient [les projets du profil 11](../agnostique/COMMUTATION_ETENDUE_J9.md).

## Routage sur un trunk et RSTP dans la CLI

```sh
cargo build -p sns-cli --locked --offline
target/debug/sinesi validate fixtures/valid/vlan-router-on-stick.json
target/debug/sinesi ping fixtures/valid/vlan-router-on-stick.json --source host-a --target 192.168.20.2 --trace /tmp/vlan-router-on-stick.jsonl
target/debug/sinesi validate fixtures/valid/rstp-triangle.json
```

La CLI valide les deux projets et reçoit une réponse au ping inter-VLAN.
La trace compte deux questions ARP et montre les VID 10 et 20 sur le
même câble physique. Le moteur rejette un VID qui ne correspond à aucune
sous-interface du routeur.

```sh
python3 - <<'PY'
import json
from pathlib import Path
project = json.loads(Path("fixtures/valid/rstp-triangle.json").read_bytes())
action = {"id": "rstp-cli-ping", "at_us": "50000", "command": {
    "type": "icmp.ping", "payload": {"source": "host-a", "destination": "192.168.1.3", "ttl": 64}}}
scenario = {"scenario_schema_version": 2, "project": project, "seed": "42",
            "actions": [], "prototype_servers": [], "network_actions": [action]}
Path("/tmp/rstp-scenario.json").write_text(json.dumps(scenario))
PY
target/debug/sinesi run /tmp/rstp-scenario.json --until-us 200000 --trace /tmp/rstp-triangle.jsonl
```

Le scénario CLI reçoit la réponse à 62 000 µs, après un départ programmé
à 50 000 µs. Les faits de proposition, d’accord et de changement d’état
sont produits par la file du moteur.

## Compatibilité des données historiques

```sh
python3 scripts/verify_legacy_switching.py /tmp/sinesi-switching.okM5D5/sinesi-before target/debug/sinesi
```

247 comparaisons concordent octet pour octet, dont les projets historiques,
missions, scénarios, traces, checkpoints, enregistrements et imports Filius.
La CLI de contrôle précédente avait l’empreinte SHA-256
`a97dd91679c981089d4de69f8af29eef260ff9033e89fdb960d407cfee0520d2`.
La version comparée avait l’empreinte
`9757f9e69f73274b4fa599b5df906190b41f745b766121c377afa3a73946e867`.
Le même contrôle sur le CLI intégré des extensions J9, d’empreinte
`fa01aa4d0472052208da8acfc615575f7d975d81fd185728d3af5f161c383a70`,
donne **247 comparaisons identiques et zéro différence**.

La CLI précédente refuse le projet `vlan-router-on-stick` et lit les deux
projets historiques `stp-triangle` et `vlan-trunk`. Pour ces projets v10,
la comparaison supplémentaire utilise un scénario sans entrée, une graine
42 et un arrêt à 12 000 000 µs. Les deux binaires produisent les mêmes
traces, checkpoints et enregistrements avec `run --until-us 12000000
--trace … --checkpoint … --recording …`.

## Moteur, pont et contrats

```sh
cargo test -p sns-engine --test switching -p sns-bridge --test bridge -p sns-project --test contracts -p sns-topology --test editor --locked --offline
```

48 tests réussissent. Le moteur reprend les traces du routeur et de RSTP
depuis un checkpoint. Le triangle démontre la recirculation bornée, la
proposition et l’accord RSTP, la transmission immédiate aux extrémités et
la reprise du ping après basculement sur le chemin alternatif. Les tests
du pont relient deux adaptateurs sur une adresse locale éphémère, transfèrent
le VID 42, rejouent les traces hors ligne et refusent un pair d’une autre
version avant l’activation dans le moteur. Les contrats vérifient les
faits du schéma 13 et le refus des deux projets rétrogradés au profil 10.

La CLI a aussi exécuté le triangle avec `switching = {"loop_demo": true}`
et un ping vers `192.168.1.10` à 0 µs. La trace contient 14 transits et
deux abandons `switch.demo_limit` pour le même identifiant de trame.

## Atelier Expert

Le harnais `switching_extended`, avec `ui-snapshots`, réussit ses deux
tests sur macOS. Il active RSTP, choisit
un port d’extrémité admissible, passe en mode démonstration, retire une
association de sous-interface et active la configuration v2 du modem.
Le projet sauvegardé porte les choix attendus. La capture Metal du routeur
montre le trunk et les champs IPv4 et VLAN de l’inspecteur Expert.

```sh
SNS_SWITCHING_UI_CAPTURE=/tmp/sinesi-switching.okM5D5/router-on-stick-ui.png env -u UPDATE_SNAPSHOTS cargo test -p sns-ui-egui --features ui-snapshots --test switching_extended --locked --offline
```
