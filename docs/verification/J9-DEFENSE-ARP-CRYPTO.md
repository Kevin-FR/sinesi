# J9 · Défense ARP et cryptographie pédagogique

F-ADV-010 · F-ADV-011 · RS-SECURITY-LESSONS-J9 ·
[D-025](../rust/decisions/D-025-extensions-j9.md) ·
[Profil portable](../agnostique/DEFENSE_ARP_CRYPTO_J9.md)

Le commutateur vérifie les associations déclarées ou issues des baux actifs
des clients branchés directement. Un poste peut déclarer ses associations
statiques et afficher les conflits et refus. Chaque décision de la politique
est associée à un motif dans la trace. Le point d’observation du commutateur
produit des métadonnées sans copier le contenu des trames. Les essais utilisent
les adresses et câbles du simulateur.

L’atelier de cryptographie se trouve dans les logiciels du poste simulé en
mode Expert. Les opérations lisent ou écrivent les fichiers virtuels du poste.
Il couvre César, Vigenère, XOR, RSA de petite taille, Diffie-Hellman de petite
taille, signature et vérification. La trace indique l’opération et la taille du
résultat. Ces fonctions illustrent les principes sur des données d’exercice.

```sh
cargo test -p sns-engine --test arp_policy --test crypto --locked --offline --no-fail-fast
cargo test -p sns-project --test contracts --locked --offline
cargo test -p sns-ui-egui --test student crypto_workshop_opens_from_expert_catalogue_and_executes_in_the_simulated_desktop --locked --offline
```

Sur macOS 27.2.1 arm64 avec Rust 1.95.0, la suite moteur réussit trois tests
ARP et un test de vecteurs, limites et rejeu de l’atelier. La suite de
contrats réussit 25 tests, dont la garde du profil projet et le refus d’un
paramètre de cryptographie hors borne.
Le harnais installe et ouvre l’atelier depuis le catalogue Expert, exécute le
calcul de clé publique Diffie-Hellman et vérifie son fait de résultat.
[Capture de l’atelier](../../crates/sns-ui-egui/tests/snapshots/j9-crypto-workshop-fr.png)

[Tests de la politique ARP](../../crates/sns-engine/tests/arp_policy.rs) ·
[Vecteurs, limites et rejeu de l’atelier](../../crates/sns-engine/tests/crypto.rs) ·
[Contrats](../../crates/sns-project/tests/contracts.rs) ·
[Harnais du bureau](../../crates/sns-ui-egui/tests/student.rs)
