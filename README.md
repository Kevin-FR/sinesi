# Sinesi — Simple Network Simulator

Sinesi est un simulateur de réseaux libre pour la classe. Dessinez une
topologie, reliez des équipements, lancez une simulation et observez le
trajet des paquets. Le **Bureau** de chaque poste présente les logiciels
simulés avec une icône et une explication de leur rôle. L’interface propose
les niveaux **Élève** et **Expert**, les vues **Icônes** et **Schéma**, et
six langues (FR, EN, ES, IT, PT, DE). [Aperçu du Bureau](crates/sns-ui-egui/tests/snapshots/j9-bureau-catalogue-fr.png)

## État du projet

| Jalon | État au 29 novembre 2026 |
| --- | --- |
| **J0–J6 · Socle** | Qualifié localement. Édition de topologie, Ethernet, IPv4, TCP/UDP, routage, DHCP, DNS, web, NAT, pare-feu, messagerie, P2P et Wi-Fi simulé. Le modem entre instances s’active explicitement. |
| **J7 · Projets et distribution** | Import Filius avec rapport, récupération, rejeu, annotations et exports PNG/PDF sont disponibles. Les essais d’installation sont documentés par système. La recette Explorer et clavier à 150 % sur Windows x64 reste à terminer. |
| **J8 · Interface élève et extensions** | L’interface élève et ses parcours clavier ont des preuves de harnais. L’atelier d’extensions est réalisé. La réception et la réouverture d’un projet d’extension sur un deuxième poste restent à vérifier. |
| **J9 · Évolutions** | Les évolutions réalisées incluent l’export SVG, le routage IPv6, la commutation VLAN/RSTP, les missions HTTPS, le web installable et la collaboration. La recette de collaboration sur deux machines distinctes reste à exécuter. |

[L’état et les preuves par jalon](docs/suivi/ETAT.md) ·
[Roadmap](docs/agnostique/ROADMAP.md) ·
[Recette des paquets](docs/verification/RECETTE-NATIVE-J9-2026-11-28.md)

## Télécharger et installer

Connectez-vous à GitHub et ouvrez le workflow **Sinesi packages**. Choisissez
une exécution dont la section **Artifacts** contient le paquet voulu, puis
téléchargez et extrayez l’archive GitHub. Le nom du fichier à utiliser à
l’intérieur figure ci-dessous. [Paquets GitHub Actions](https://github.com/Kevin-FR/sinesi/actions/workflows/packages.yml) ·
[Aide GitHub sur le téléchargement](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts)

Les paquets correspondent à la révision indiquée sur chaque exécution. La
recette du 28 novembre a utilisé des paquets encore téléchargeables pour
Windows x64, macOS arm64 et Debian amd64. [Paquets de la recette du 28 novembre](https://github.com/Kevin-FR/sinesi/actions/runs/46173019611)

| Système | Artefact GitHub | Fichier à utiliser après extraction |
| --- | --- | --- |
| **Windows x64** | `Sinesi-windows-x64` | `Sinesi-<version>-windows-x64.exe` |
| **Windows x64 portable** | `Sinesi-windows-x64-portable` | `Sinesi-<version>-windows-x64-portable.zip` |
| **macOS Apple Silicon** | `Sinesi-macos-arm64` | `Sinesi-<version>-macos-arm64.zip` |
| **Debian 12 amd64** | `Sinesi-linux-amd64` | `sinesi_<version>_amd64.deb` |
| **Arch Linux x86_64** | `Sinesi-archlinux-x86_64` | `sinesi-<version>-<révision>-x86_64.pkg.tar.zst` |

Pour une autre architecture, ou si le paquet voulu n’est pas disponible,
utilisez la section [Lancer depuis les sources](#lancer-depuis-les-sources).
[Guide de fabrication des paquets](docs/rust/LIVRAISON_J7.md)

### Windows x64

Ouvrez l’installateur `.exe`, suivez l’assistant, puis lancez **Sinesi**
depuis le menu Démarrer.

Pour utiliser la version **portable**, extrayez aussi le ZIP intérieur dans
un dossier inscriptible et ouvrez `Sinesi.exe`. Gardez `portable.txt` à
côté de l’exécutable. Les préférences et les sessions de récupération sont
dans `SinesiData`, que vous pouvez déplacer avec le dossier complet.
[Version portable Windows](docs/verification/WINDOWS-PORTABLE.md)

### macOS Apple Silicon

Le bundle indique macOS 13 ou ultérieur. Extrayez le ZIP intérieur,
glissez `Sinesi.app` dans **Applications**, puis ouvrez l’application.
Le bundle de développement Actions porte une signature ad hoc. Si macOS
bloque son ouverture pour absence de notarisation, Apple documente
l’ouverture ponctuelle d’un fichier de confiance. [Procédure Apple](https://support.apple.com/en-us/102445)

### Debian 12 amd64

Depuis le dossier qui contient le paquet, utilisez son nom exact. Exemple
avec Sinesi 0.1.0.

```sh
sudo apt install ./sinesi_0.1.0_amd64.deb
```

Ouvrez **Sinesi** depuis le menu des applications ou lancez `sns-desktop`.
La commande de simulation en ligne de commande est `sinesi`.

### Arch Linux x86_64

Depuis le dossier qui contient le paquet, utilisez son nom exact. Exemple
avec Sinesi 0.1.0, révision de paquet 1.

```sh
sudo pacman -U ./sinesi-0.1.0-1-x86_64.pkg.tar.zst
```

Ouvrez **Sinesi** depuis le menu des applications ou lancez `sns-desktop`.
Pour retirer le paquet, fermez Sinesi puis utilisez `sudo pacman -R sinesi`.
Le retrait conserve les fichiers de projet. [Validation Arch Linux](docs/verification/ARCH-LINUX.md)

## Premier exercice

1. Dans **Exemples**, ouvrez **Exemple LAN**.
2. Sélectionnez **Poste A**, passez dans **Tester** (F3), puis choisissez
   **Envoyer un ping** et **Reprendre**.
3. Ouvrez **Échanges LAN** pour suivre les requêtes et les réponses ou
   **Bureau** pour découvrir les logiciels du poste simulé.

Enregistrez vos projets au format `.sinesi`. L’aide intégrée s’ouvre avec F1.

## Lancer depuis les sources

Le dépôt fixe Rust 1.95.0 dans `rust-toolchain.toml` et verrouille les
dépendances dans `Cargo.lock`. Après avoir installé Rust et les dépendances
système de votre plateforme, clonez et lancez Sinesi. [Dépendances et guide de développement](docs/rust/DEVELOPPEMENT.md)

```sh
git clone https://github.com/Kevin-FR/sinesi.git
cd sinesi
cargo fetch --locked
cargo run -p sns-desktop --locked
```

Pour exécuter un ping avec le CLI.

```sh
cargo run -p sns-cli --locked -- ping fixtures/valid/lan.json --source host-a --target 192.168.1.3 --count 2
```

## Vérifier et contribuer

Le contrôle du dépôt est `cargo xtask ci`. Les parcours et les comparaisons
graphiques s’exécutent avec `cargo xtask ui`. [Contribuer à Sinesi](CONTRIBUTING.md) ·
[CI GitHub](https://github.com/Kevin-FR/sinesi/actions)

| Référence | Contenu |
| --- | --- |
| [Catalogue fonctionnel](docs/agnostique/CATALOGUE.md) | Exigences et critères de recette |
| [Cahier des charges](docs/agnostique/CAHIER_DES_CHARGES.md) | Parcours et comportements attendus |
| [Architecture](docs/agnostique/ARCHITECTURE.md) | Simulation, projets et présentation |
| [Contrats](docs/agnostique/CONTRATS.md) | Modèle, commandes, événements et formats |
| [Matrice de fidélité](docs/agnostique/FIDELITE.md) | Correspondances et écarts avec Filius |
| [Plan Rust](docs/rust/PLAN.md) | Lots d’implémentation et liens aux exigences |
| [Matrice de traçabilité](docs/suivi/MATRICE.md) | Correspondances entre exigences, jalons et tâches |
| [Audit de référence](docs/audit/METHODE.md) | Sources et méthode de vérification |

## Licence et référence historique

Le code de Sinesi est sous licence MIT. L’inventaire historique est fondé
sur Filius 2.14.0. Son archive, ses actifs et son runtime restent dans le
corpus local de référence. Les références et empreintes figurent dans
`docs/audit/`. [Licence MIT](LICENSE) · [Décision de provenance](docs/rust/decisions/D-007-provenance.md)

Le contrôle documentaire complet du corpus utilise
`python3 scripts/docs.py check --require-reference`. Les 14 symboles SVG
du kit graphique sélectionné sont embarqués dans `assets/network/`.
[Provenance des symboles](assets/network/provenance.json)
