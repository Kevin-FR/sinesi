# S11 — Matrice des preuves de livraison J7

Collecte et contrôle documentaire effectués le 21 novembre 2026 sur macOS arm64. F-CFG-007 et F-NFR-007 restent suivies dans RS-PLATFORM-J7 et RS-QUALITY-J7. Les preuves désignent les paquets effectivement essayés.

| Cible et paquet | Gestionnaire de fichiers | Clavier, sauvegarde et ping | Retrait et données | Portée |
| --- | --- | --- | --- | --- |
| macOS 27.2 arm64, ZIP du 17 novembre, `aa0f7aad7fd5ecff9bbab32990ecb116118f0f588269064fcc8c5855b573f796` | Finder « Ouvrir avec » vers le bundle du ZIP. Processus, fenêtre et chemin Unicode identifiés. Choix automatique du gestionnaire observé le 16 novembre sur le bundle de référence. | 12 combinaisons à 150 %. Sauvegarde par Commande+S, projet relu, réponse ICMP visible. | 6 fichiers de l’exercice Finder et 12 projets clavier préservés après retrait. | Session macOS native. Signature locale, paquet identifié. [Rapport Finder et clavier](J7-MACOS-NATIF-2026-11-17.md) · [Gestionnaire par défaut](J7-MACOS-REPRISE.md) |
| macOS 27.2 arm64, ZIP de contrôle du 22 novembre, `0e42b0db0f7b2e3bbaa39ae0f522eb520b0685560a0701e0533adcfbd1297799` | LaunchServices remet le projet Unicode au bundle exact. La preuve Finder de la ligne précédente concerne le ZIP du 17 novembre. | 12 combinaisons à 150 %. Focus accessible, Commande+S, relecture et réponse ICMP. | Les douze copies clavier gardent leur empreinte après retrait du bundle temporaire. | Session macOS native, paquet signé pour essai. [Rapport S13](S13-LIVRAISON-J7.md) |
| Debian 12 arm64, `sinesi_0.1.0_arm64.deb` | GIO sous X11 remet le chemin Unicode au processus de l’application installée. | 12 combinaisons à 150 %. Focus AT-SPI, Ctrl+S, relecture, réponse ICMP. | Empreintes des 61 fichiers de l’exercice préservées. | Conteneur Debian, Xvfb, Openbox, Mesa Vulkan et bus D-Bus privé. [Journal arm64](j7-native-input-debian-arm64.log) |
| Debian 12 amd64, `sinesi_0.1.0_amd64.deb` | Même recette GIO sous X11 sur le paquet amd64. | Même matrice 12/12, avec Ctrl+S et réponse ICMP. | Empreintes préservées selon le rapport de qualification. | Conteneur x86-64 émulé sur arm64. [Journal amd64](j7-native-input-debian-amd64.log) |
| Windows x64 | L’ouverture depuis l’Explorateur dans la session Windows est à établir. | Un binaire PE GNU a relu les profils sous CrossOver. Sauvegarde clavier et réponse ICMP natives restent à établir. | Retrait par l’installateur dans la session Windows à établir. | S09 et S10 sont hors du périmètre d’exécution demandé. [Portée de la preuve Windows](J7-WINDOWS-CLAVIER.md) |

## Empreintes et applicabilité

```sh
shasum -a 256 artifacts/packages/j8-macos-final/Sinesi-0.1.0-macos-arm64.zip
shasum -a 256 -c docs/verification/j7-native-input-packages.sha256.txt
```

Le ZIP du 17 novembre reproduit l’empreinte du rapport Finder. Les deux paquets Debian et le ZIP J7 antérieur reproduisent les trois empreintes de la seconde commande. [Empreintes J7](j7-native-input-packages.sha256.txt)

Le [manifeste de la qualification Debian](j7-native-input-code-manifest.json) porte la révision de sources `3d1c1565bd42830cd0919ac0847b9fe515d0ebdf7613ce9944d88d400388f311`. Le [manifeste S01](s01-source-macos.json) relève des changements postérieurs sur des chemins exercés par la recette, dont `document.rs`, `document_save.rs`, `chrome.rs`, `toolbar.rs` et les scripts de qualification. Le nouveau binaire macOS a une preuve d’import et de sauvegarde sur Poste A. Le passage de l’association et des douze cas d’un ZIP à l’autre nécessite sa propre preuve. [Recette S02](S01-S02-IMPORT-HOTE.md)

Cette collecte renseigne S13. La qualification Windows native reste ouverte dans les registres. Les preuves Debian gardent le périmètre X11 documenté, avec Wayland et le lecteur d’écran en session réelle hors des essais réalisés.
