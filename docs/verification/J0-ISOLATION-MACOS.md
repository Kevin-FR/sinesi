# J0 — simulation hors ligne et isolation de l’import et du rendu

F-NFR-001 et F-NFR-006 dans RS-QUALITY-J0. Recette exécutée le 16 novembre
2026 sur macOS 27.2 (26B123) arm64, Rust 1.95.0, base `1255a1a`.

Le profil Seatbelt `(version 1) (allow default) (deny network*)` s’applique
aux processus de test et à leurs descendants. Deux témoins TCP non
privilégiés, `bind(("127.0.0.1", 0))` et `connect(("127.0.0.1", 9))`,
ont tous deux échoué avec `EPERM` sous ce profil.

```sh
sandbox-exec -p '(version 1) (allow default) (deny network*)' \
  cargo test -p sns-engine --test lan --test services --locked --offline
sandbox-exec -p '(version 1) (allow default) (deny network*)' \
  cargo test -p sns-filius-import -p sns-html --locked --offline
```

- 11 tests LAN et 12 tests services réussis. R-LAN vérifie le ping et
  l’apprentissage MAC. R-WEB résout le DNS puis charge page, image et formulaire
  via TCP simulé avec le réseau hôte interdit.
- 11 tests d’import portables réussis et 6 tests réservés au corpus ignorés.
  Les chemins sortants, entités XML externes et archives invalides sont refusés.
  Une pièce de code historique est conservée en données inactives.
- 3 tests HTML réussis. Le parseur refuse les ressources externes, URL de
  fichiers, scripts, formulaires externes et tentatives de contournement par
  entité encodée. L’intégration R-WEB utilise le même rendu pédagogique.
