# T03 — Parcours de classe au clavier à 150 %

Harnais egui/AccessKit sur macOS 27.2 arm64 (26B123), Rust 1.95.0.
Vue Schéma, langue française, fenêtre de 1 560 × 1 060 pixels et échelle
de l’atelier à 150 %. Les données de l’exercice passent par les
transactions habituelles. Le chemin de destination est injecté après
ouverture du panneau d’export.

| Étape | Touche et focus observés | Résultat |
| --- | --- | --- |
| Ouvrir la carte puis choisir « Le câble oublié » | Entrée depuis le focus Missions puis depuis le bouton Commencer. | Deux lignes « À faire » donnent les objectifs. La ligne « Réussi » et trois étoiles apparaissent après réparation et ping, avec un libellé complet en plus de la couleur. |
| Rejoindre la trace | F3 ouvre Tester. Depuis Topologie, Tab cible Échanges LAN. Entrée ouvre la trace. Le filtre `icmp.echo.requested` donne la ligne 1. | Le focus visible sur la ligne est confirmé par AccessKit. Entrée ouvre le détail du fait `evt-1`. |
| Exporter un document | Entrée sur Exporter le réseau. Focus sur Exporter le rapport PDF. L’attente de la sélection garde l’indication de travail. | Après l’écriture, le même bouton PDF récupère le focus et le résultat annonce 7 pages et 18 paquets. |
| Retourner à la trace | Échap ferme le panneau d’export. | Le focus revient au bouton Exporter le réseau. L’échange reste sélectionné. |

Le contrôle a conduit à mémoriser le focus d’origine et celui du bouton
PDF pendant la sélection et l’écriture. Les sept pages rendues avec
Poppler ont été inspectées. La page 6 contient l’aller et le retour du
ping entre `192.168.1.2` et `192.168.1.4`, corrélation `lan-ui-1`.

[Trace au clavier](../../crates/sns-ui-egui/tests/snapshots/t03-classe-clavier-trace-fr.png) ·
[Retour du focus](../../crates/sns-ui-egui/tests/snapshots/t03-classe-clavier-rapport-fr.png) ·
[Page 6 du rapport](t03-rapport-page-6.png) · [Journal](t03-clavier-macos.log)

```sh
cargo test -p sns-ui-egui --lib --features ui-snapshots keyboard_classroom_mission_trace_and_export_restore_focus_at_150_percent --locked --offline
```
