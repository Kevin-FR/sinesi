# T07 — Charge de commutation et déterminisme

Mesures sur macOS 27.2 arm64, build Rust 1.95.0 optimisé. La charge lance
40 pings avec la graine 42 sur 100 équipements et 150 liens. Le harnais
conserve 10 000 faits pour chaque mesure de présentation. Chaque valeur
de latence de présentation est le 95e percentile de 100 frames à 1320 × 880.
La mesure porte sur le rendu CPU egui et AccessKit.

| Mesure | Historique | VLAN 10 sur accès et trunks |
| --- | ---: | ---: |
| Événements exécutés | 10 000 | 10 000 |
| Événements en file à la borne | 840 | 840 |
| Faits produits | 27 093 | 27 093 |
| Temps moteur | 5 891 ms | 10 470 ms |
| Mémoire résidente maximale du processus | 125,4 Mio | 124,9 Mio |
| Topologie, p95 CPU | 0,60 ms | 1,14 ms |
| Table de trace, p95 CPU | 0,92 ms | 1,60 ms |

Les deux mesures de présentation restent sous le budget de 100 ms. Le
temps du moteur augmente d’environ 78 % sur cette charge. Le triangle STP
traité à part atteint 44 000 000 µs virtuelles en 0,03 s murale, avec
531 événements exécutés et 36 en file. Le coût mémoire résident du
processus CLI est d’environ 15,2 Mio.

Le test de coupure recoupe les échéances et les empreintes entre les
cadences de 250 000 µs, 4 000 000 µs et événement par événement.
[Échéances et trace](S25-S28-COMMUTATION.md)

```sh
cargo test --release -p sns-ui-egui --lib reference_load_100_nodes_150_links_10000_events --no-run --locked --offline
/usr/bin/time -l <exécutable-du-test> reference_load_100_nodes_150_links_10000_events --ignored --nocapture
/usr/bin/time -l env SNS_LOAD_VLAN=1 <exécutable-du-test> reference_load_100_nodes_150_links_10000_events --ignored --nocapture
```

[Historique](t07-charge-historique-macos.log) · [VLAN](t07-charge-vlan-macos.log) ·
[Triangle STP](t07-triangle-stp-macos.log)
