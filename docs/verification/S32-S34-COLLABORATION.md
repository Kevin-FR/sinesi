# S32 à S34 — Édition partagée et transport local

Essais exécutés sur macOS 27.2 arm64 (26B123), Rust 1.95.0. Le
[profil portable](../agnostique/COLLABORATION_J9.md) et le
[schéma de messages](../../contracts/collab-message.schema.json) donnent
les entrées de la recette. Le projet garde son format durable.

## Convergence en mémoire

Les quatre cas du contrat exécutent deux éditions disjointes, deux
éditions concurrentes sur le même poste, le retour de la décision d’une
commande répétée et le refus de la version 2. Le code de conflit indique
l’équipement, l’auteur et la révision. Trois répliques appliquent ensuite
120 intentions générées avec la graine 7325. Elles vérifient les révisions,
les identifiants alloués, les MAC et les empreintes après chaque acceptation.

Un bail reste exclusif jusqu’à 120 000 ms d’inactivité. La mutation durable
de simulation utilise le même historique. Un participant arrivé après
la modification obtient le nouvel instantané après l’annulation, puis le
rétablissement. Une empreinte erronée préserve la dernière copie validée.

## Transport en boucle locale

Deux instances s’authentifient par défi-réponse avec le code temporaire.
Une intention appliquée une fois produit le même reçu lors de son renvoi.
La copie déjà reçue demeure disponible après fermeture de l’hôte. Une
tentative de jonction avec profil incompatible est refusée. Les essais de
code erroné déclenchent le délai prévu. L’adaptateur refuse une adresse hors
des plages locales avant la création de la connexion.

Le projet utilisé pour l’essai de fragmentation est à moins de 8 Kio de
la limite de 8 Mio. L’émetteur le découpe en messages bornés. Le receveur
compare l’empreinte des octets puis celle du projet. L’adaptateur refuse une
intention au-delà de 128 Kio. Les E/S réelles appartiennent à `sns-bridge`
et leur activation reste explicite.

```sh
cargo test -p sns-collab --locked --offline
cargo test -p sns-bridge --test collaboration --locked --offline
cargo xtask layers
```

[Convergence et contrat](s33-collaboration-macos.log) ·
[Jonction et fragmentation](s34-transport-macos.log)
