# S07 — Reprendre un document et une exécution

F-PROJ-003/006, F-SIM-007 / RS-PROJECTS-J7, RS-ENGINE-J7. Vérifications
sur macOS 27.2 arm64, Rust 1.95.0.

| Cas | Commande et preuve |
| --- | --- |
| L’ancien import revient après remplacement | `cargo test -p sns-ui-egui --lib replacing_the_document_discards --locked --offline`. Le sélecteur injecté attend un signal. L’atelier installe un projet différent et démarre une simulation avant le signal. Les identifiants des hôtes et de l’application restent identiques. Le nouveau projet et son fichier sauvegardé gardent leurs données. [Journal](s07-remplacement-macos.log) |
| Récupération de document après arrêt forcé | `cargo xtask ui`. Le test `automatic_gui_snapshot_survives_forced_exit_with_unapplied_buffers_and_explicit_file_preserved` récupère l’état de l’atelier et le brouillon sans modifier les octets du fichier utilisateur. [Test](../../crates/sns-ui-egui/tests/session.rs) · [Journal UI](s01-ui-macos.log) |
| Suffixe après reprise avec nouvelles entrées | `cargo test -p sns-engine --test checkpoint checkpoint_replays_new_inputs_and_merged_event_tail --locked --offline`. Le journal doit prolonger l’historique du checkpoint. Le test compare les faits et l’état de la nouvelle génération. [Journal](s07-checkpoint-macos.log) |

Les fichiers issus de la manipulation native des exports restent
utilisables. Les deux commandes ci-dessous retrouvent une trace identique
de 37 faits, de SHA-256
`769d7199b33ced12c2459cb0375dc326a4a07903d9757785e8b3837071b155b0`.
La borne de trois secondes conserve ces faits et six événements en
attente. Le test du suffixe couvre aussi les événements qui s’ajoutent
après le checkpoint. [Journal CLI](s07-reprise-macos.log)

```sh
target/debug/sinesi resume docs/verification/structure-export-selectors-native-checkpoint.json --until-us 3000000 --trace /tmp/sinesi-s07-reprise.jsonl
target/debug/sinesi replay docs/verification/structure-export-selectors-native-recording.json --trace /tmp/sinesi-s07-rejeu.jsonl
cmp /tmp/sinesi-s07-reprise.jsonl /tmp/sinesi-s07-rejeu.jsonl
```
