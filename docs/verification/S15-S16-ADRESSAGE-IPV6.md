# S15 et S16 — Contrat et modèle d’adressage IPv6

F-ADV-001 / RS-IPV6-J9. Contrat d’un LAN double pile, profil de projet
10 et configuration durable des interfaces. [Profil portable](../agnostique/IPV6_J9.md) · [Décision](../rust/decisions/D-023-execution-sprints-j9.md)

Dans le modèle, les valeurs typées se sérialisent en notation canonique et
une configuration sans préfixe explicite reçoit 64. Le validateur contrôle la
forme, le nombre d’adresses, les exclusions et l’absence de doublon dans le
projet. La transaction `Edit::Configure` promeut le profil seulement après
validation du résultat. Le lien local est dérivé de la MAC. La duplication
crée une nouvelle MAC et repart avec une liste statique vide.

Les schémas du projet J9, du scénario, du checkpoint, de la session et du
journal admettent les données IPv6 avec profil 10. Les profils 1 à 9 gardent
leurs discriminants. Le [LAN double pile](../../fixtures/valid/ipv6-lan.json)
et le [préfixe 129](../../fixtures/invalid/ipv6-prefix.json) donnent les deux
cas structurels. Les nouveaux faits, le cache et les commandes de ping
relèvent de S17 à S19.

## Vérification macOS

macOS 27.2 arm64 (26B123), Rust 1.95.0.

| Commande exécutée | Résultat |
| --- | --- |
| `cargo test -p sns-topology --test editor ipv6_configuration --locked --offline` | R-IP6-001. Ancien profil, refus du préfixe 129, promotion, adresse locale EUI-64, doublon transactionnel, adresse réservée, forme canonique et préfixe par défaut, duplication et sauvegarde/réouverture. [Journal](s16-adressage-macos.log) |
| `cargo test -p sns-project --test contracts --locked --offline` | 16 contrats existants passent, avec scénarios, checkpoints et sessions des profils précédents. [Journal](s16-contrats-macos.log) |
| `python3 scripts/check_i18n.py` | 993 clés et diagnostiques vérifiés dans les six langues. |

[Manifeste source](s16-source-macos.json)
