# S21 — Réparer l’adresse du voisin IPv6

R-IP6-007, F-ADV-001 / RS-IPV6-J9. Le harnais de l’atelier ouvre « Le voisin
IPv6 introuvable » depuis la carte. Dans le terminal de A, la sollicitation
pour `2001:db8:1::3` expire. « Vérifier » oriente vers la fiche de B. La
transaction remplace `2001:db8:1::30/64` par `2001:db8:1::3/64`. A reçoit
ensuite les réponses de B en IPv6 et IPv4. La correction valide les trois
objectifs et le profil rouvert conserve trois étoiles.

Le CLI produit les mêmes octets de correction sur les projets et les traces
capturés dans l’atelier. La tentative initiale compte 16 faits et retourne le
code 2. La correction validée compte 76 faits et retourne le code 0.
[Corrections et empreintes](s21-corrections-comparees.json)

```sh
SNS_RECORD_S21=/tmp/sinesi-s21 cargo test -p sns-ui-egui --test student ipv6_mission_reports --locked --offline
cargo test -p sns-missions -p sns-cli --test missions --locked --offline
cargo test -p sns-missions --test contracts --locked --offline
for stage in absent repaired; do
    out="/tmp/sinesi-s21/$stage"
    target/debug/sinesi mission-check crates/sns-missions/missions/absent-ipv6-neighbor.json \
        --project "$out/project.json" --trace "$out/trace.jsonl" --language fr --output "$out/cli.json"
    cmp "$out/workbench.json" "$out/cli.json"
done
```

macOS 27.2 arm64 (26B123), Rust 1.95.0.
[Journal des missions et contrats](s21-missions-macos.log) ·
[Harnais](../../crates/sns-ui-egui/tests/student.rs)
