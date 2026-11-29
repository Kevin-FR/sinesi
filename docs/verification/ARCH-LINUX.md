# Livraison Arch Linux x86_64

F-CFG-007, F-NFR-007, RS-PLATFORM-J7 et RS-QUALITY-J7. Validation du
29 novembre 2026 dans un conteneur Arch Linux rolling x86_64. L’image de
base `archlinux:base` correspond au digest
`sha256:b1c2fe6e717bfd5673af8fc217e1e1c3ce0dcbb1d53c3414c8425e7ce79fc6d9`.
Pacman 7.1, glibc 2.44 et AT-SPI 2.62.2 après synchronisation des paquets.
Le conteneur x86_64 tourne en émulation sur macOS arm64.

## Paquet

`sinesi-0.1.0-1-x86_64.pkg.tar.zst`, SHA-256
`a44b882f9903c3c870e46329c708b8f41a083d1c5578744b084668b728366116`.
Le paquet contient le bureau `sns-desktop`, le CLI `sinesi` et l’entrée de
menu avec son icône et l’association MIME du format `.sinesi`. Les licences
et la provenance des icônes sont incluses. Le flux Zstandard et `.PKGINFO`
ont été lus indépendamment sur l’hôte.

Les deux binaires x86_64 ont été compilés avec Rust 1.95.0 sous Debian 12
pour la compatibilité glibc. Le `PKGBUILD` vérifie les en-têtes ELF et
l’interpréteur GNU des binaires. Il peut aussi compiler depuis le checkout
sur Arch avec le cache Cargo déjà préparé.
[Manuel makepkg](https://man.archlinux.org/man/makepkg.8.en)

```sh
cargo build --release --locked --offline -p sns-desktop -p sns-cli
mkdir -p "$PWD/artifacts/packages/archlinux"
SINESI_BIN_DIR="$PWD/target/release" PKGDEST="$PWD/artifacts/packages/archlinux" \
    makepkg -D packaging/arch
```

Pour installer le paquet, utiliser `sudo pacman -U` avec le fichier
`.pkg.tar.zst`, puis ouvrir Sinesi depuis le menu des applications.

## Vérifications

`pacman -U` installe le paquet, `pacman -Qkk sinesi` confirme les 20 fichiers
et `ldd` résout toutes les bibliothèques des deux exécutables. Le contrôle
sans fenêtre passe pour les douze configurations langue et vue. Il couvre
aussi le projet au chemin Unicode, le ping, le checkpoint, le rejeu et les
deux exports PNG.

La recette X11 ouvre le projet Unicode par GIO dans le bureau installé.
Les douze combinaisons des six langues et des deux vues passent au clavier
à 150 % sous Xvfb et AT-SPI. La sauvegarde par Ctrl+S conserve les liaisons
et le ping reçoit une réponse. Le retrait par `pacman -R` supprime les
exécutables et l’association. Les 61 fichiers d’exercice gardent leur
empreinte. Le même harnais passe les douze cas sur Debian 12 amd64 et
confirme aussi les 61 empreintes après retrait par `dpkg`.

```sh
sh packaging/smoke-arch.sh "$PAQUET_ARCH" "$SORTIE_ARCH"
sh packaging/smoke-deb.sh "$PAQUET_DEB" "$SORTIE_DEBIAN"
```

Sous Weston 15.0.1 en mode headless, le bureau installé charge le même
projet avec `DISPLAY` absent. Le journal de l’application signale
`project_ready` puis `window_ready`. La trace Wayland confirme le titre de
la fenêtre et l’attachement d’un tampon rendu à sa surface.

Les journaux et empreintes de cette exécution sont conservés sous
`artifacts/packages/archlinux-2026-11-29/proof/`, notamment
`arch-clean-install.log`, `arch-x11.log`, `arch-wayland-final.log` et
`debian-x11-regression.log`. `cargo xtask check`, les contrôles de syntaxe
shell et la lecture du workflow YAML passent localement. Le job Arch de
GitHub Actions est configuré pour fabriquer et valider le paquet nativement.
Son exécution sur GitHub reste à vérifier.
