# Transformations jouets dans les extensions

L’API 3 est réservée au profil de projet 11. Le modèle Expert de
transformation traite un échange par le serveur TCP simulé. L’extension
requiert une installation et une activation explicites. Les API 1 et 2
gardent leur grammaire et leurs capacités.

```sh
cargo test -p sns-extension-host --test limits -p sns-topology --test extensions --locked --offline
```

Résultat sur macOS 27.2.1 arm64, Rust 1.95.0. Les six tests de limites
et les neuf tests d’intégration ont réussi, dont les recettes des API 1 et 2.

Le test de compilateur vérifie le refus du nouveau mot sur les anciennes
API, la capacité obligatoire, le rejet des opérations hors tampon et le
budget cumulé de copie. Le test du serveur vérifie le refus sur un ancien
profil, l’activation, le résultat exact `Def abc !`, les octets des sources
et le rejeu. Deux essais supplémentaires font dépasser la mémoire par une
transformation qui agrandit le tampon et font refuser une clé invalide.
Ils exigent l’arrêt de l’extension et l’absence de données reçues.

[Contrat d’extensions](../agnostique/EXTENSIONS_J8.md) · [Schéma de manifeste](../../contracts/extension.schema.json)
