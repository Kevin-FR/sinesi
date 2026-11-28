# Vérification automatisée du HTTPS pédagogique

F-ADV-012, tâche RS-SECURITY-LESSONS-J9. Le scénario
[HTTPS pédagogique](../../fixtures/valid/https-classroom-scenario.json) ouvre
la même adresse depuis deux postes. Le premier connaît l’autorité et reçoit
la page. Le second refuse le certificat. Le moteur couvre aussi les refus
de nom, de date de début, de date de fin et de signature, avec des certificats
synthétiques. Le test compare les octets du transport et l’aperçu Expert, le
checkpoint et le rejeu.

```sh
cargo test -p sns-engine --test https --test services --locked --offline
cargo test -p sns-project --test contracts classroom_https_certificate_and_trace_match_versioned_contracts --locked --offline
cargo test -p sns-ui-egui --test lan --features ui-snapshots --locked --offline j9_classroom_https
cargo run -p sns-cli --locked --offline -- run fixtures/valid/https-classroom-scenario.json --until-us 3000000 --trace /tmp/sinesi-https.jsonl --recording /tmp/sinesi-https-recording.json
target/debug/sinesi replay /tmp/sinesi-https-recording.json --trace /tmp/sinesi-https-replay.jsonl
cmp /tmp/sinesi-https.jsonl /tmp/sinesi-https-replay.jsonl
```

Les trois tests HTTPS et les treize tests de services passent sur macOS
27.2.1 arm64, Rust 1.95.0. Le test de contrat valide le certificat, le
scénario, les faits version 13 et le checkpoint. Le CLI a traité 201 événements d’ordonnancement
jusqu’à 3 secondes virtuelles. `cmp` confirme l’égalité des 832 lignes après
rejeu. SHA-256 `76a6d800c6e64a854470f58ca2a6c74e116abb1d5fe9e09443da6b751c93b1e5`.

Le harnais a réussi les deux parcours. Il enregistre une autorité depuis
l’inspecteur, puis rejoue le scénario en mode Élève et passe en Expert.
La capture a été inspectée. Elle montre les données chiffrées et l’aperçu
explicite de la requête `GET` sous « Révéler la clé de session jouet ».

La recette terrain relève de la qualification finale. Cette preuve vise la
pile et l’interface simulées sur macOS arm64.
