# J7 · Contrôles Python sous Windows

F-NFR-007 / RS-QUALITY-J7, 28 novembre 2026.

Le job Windows du 25 novembre, révision `f8692f939850`, s’arrête dans
`scripts/check_i18n.py` à la lecture du catalogue. Python 3.12.10 utilise
CP1252 et rejette l’octet `0x81` du fichier UTF-8. Les contrôles de la
chaîne `cargo xtask ci` lisent maintenant explicitement le texte en UTF-8.
Les écritures documentaires utilisent le même encodage.
[Journal GitHub Actions](https://github.com/Kevin-FR/sinesi/actions/runs/45618320198)

## Vérifications locales

Sur macOS 27.2.1 arm64, Python 3.14.4, le contrôle du catalogue reproduit
`UnicodeDecodeError` avant correction avec ce test. Il contrôle les 1142
clés après correction.

```sh
PYTHONIOENCODING=cp1252 python3 - <<'PY'
import io
import runpy
from unittest.mock import patch

with patch.object(io, 'text_encoding', side_effect=lambda encoding, *_: encoding or 'cp1252'):
    runpy.run_path('scripts/check_i18n.py', run_name='__main__')
PY
```

Le même réglage passe les treize invocations Python de `cargo xtask ci`,
dont `scripts/docs.py check` et les quatre contrôles PNG. Dans un dossier
temporaire, l’outil documentaire écrit et relit un JSON avec `→` puis les
trois vues issues des registres.

Avec `core.autocrlf=true`, un checkout temporaire modifie les octets de
20 SVG et de la licence OFL sur les 25 fichiers contrôlés. Les règles
`.gitattributes` préservent les 25 empreintes SHA-256 publiées.

```sh
scratch_dir=$(mktemp -d)
git ls-files -z assets/fonts assets/network |
  git -c core.autocrlf=true checkout-index --stdin -z --prefix="$scratch_dir/"
```

La trace de référence `fixtures/valid/trace.jsonl` est aussi comparée
octet par octet à la trace canonique dans `crates/sns-engine/tests/determinism.rs`.
Le checkout CRLF ajoutait six octets. La trace du CLI à graine 42 concorde
avec la référence préservée par `.gitattributes`.

```sh
git -c core.autocrlf=true checkout-index --prefix="$scratch_dir/" -- fixtures/valid/trace.jsonl
target/debug/sinesi run fixtures/valid/scenario.json --seed 42 --trace "$scratch_dir/output.jsonl"
cmp "$scratch_dir/output.jsonl" "$scratch_dir/fixtures/valid/trace.jsonl"
```

Les résultats locaux couvrent l’encodage et les octets du checkout. La
nouvelle exécution de la matrice GitHub Actions et les recettes Windows
interactives suivent leurs propres vérifications.

## Fichiers modifiés

- `.gitattributes`
- `scripts/check_fonts.py`
- `scripts/check_i18n.py`
- `scripts/check_layers.py`
- `scripts/check_network_assets.py`
- `scripts/check_png_exports.py`
- `scripts/docs.py`
- `scripts/inspect_filius.py`
- `docs/verification/J7-CI-WINDOWS-UTF8.md`
