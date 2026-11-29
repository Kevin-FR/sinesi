# ZIP portable Windows x64

F-CFG-007 / RS-PLATFORM-J7 · Contrôle du 29 novembre 2026.

Le paquet se lance par `Sinesi.exe` après extraction dans un dossier
inscriptible. Le fichier `portable.txt` fait choisir `SinesiData` à côté de
l’exécutable pour les préférences et la récupération de session. Les options
explicites de lancement et les variables d’environnement gardent leur priorité.
Le paquet inclut le CLI `sinesi-cli.exe` et ses notices tierces.
La disposition suit le modèle du [ZIP portable PdfCraft](https://github.com/storytold/pdfcraft#windows).

## Fabrication et intégrité

Rust 1.95.0 et MinGW GCC 12 POSIX, Debian 12 arm64 sous Docker sur macOS arm64.
Les sources incluent l’ajustement DPI Windows de cette tranche.

```sh
cargo build --locked --offline --target x86_64-pc-windows-gnu --release \
  -p sns-desktop -p sns-cli --features sns-desktop/windows-portable
python3 packaging/build.py --windows-portable \
  --bin-dir artifacts/packages/.windows-portable-bins-2026-11-29-dpi \
  --output artifacts/packages/windows-portable-2026-11-29-dpi
unzip -t artifacts/packages/windows-portable-2026-11-29-dpi/Sinesi-0.1.0-windows-x64-portable.zip
```

`Sinesi-0.1.0-windows-x64-portable.zip` mesure 40 341 171 octets. Son SHA-256
est `c9126059463f890c80c3720157998c38208cdaf982fbb6cd39ea0ce875368550`.
Les sept entrées passent `unzip -t`. Après extraction, `shasum -a 256 -c
SHA256SUMS` valide les six fichiers couverts. `file` et `objdump -p`
confirment que le bureau est un PE32+ x64 graphique et le CLI un PE32+ x64
console. Les imports directs relèvent des bibliothèques système Windows.
Les empreintes des sources de démarrage et d’affichage ont été comparées avant
et après la recompilation finale pour confirmer leur stabilité pendant le build.

## Vérifications de fabrication

`python3 -m unittest discover -s packaging -p test_build.py -v` réussit les
quatre tests. Ils couvrent la disposition du ZIP, les empreintes des fichiers
archivés, le refus d’un exécutable ARM64 ou d’un bureau en sous-système
console et l’intégrité du kit de recette deux postes lorsque sa source change.
Le kit a aussi été réassemblé à partir de ses binaires de référence et de son
projet écho. Les dix entrées portent les mêmes noms, le manifeste valide les
neuf fichiers couverts et le lanceur `.cmd` garde ses fins de ligne CRLF.
`cargo test -p sns-desktop --locked --offline --all-features` réussit les
onze tests sur macOS arm64. `cargo clippy -p sns-desktop --locked --offline
--all-targets --all-features -- -D warnings` passe également.

## Exécution sous CrossOver

Sous CrossOver 26.1 sur macOS 27.2.1 arm64, `packaging/smoke.py --windows-portable`
a exécuté les deux PE extraits du ZIP final depuis un autre dossier de travail.
L’adaptateur de preuve transmet les mêmes arguments au processus Windows et
convertit les chemins entre macOS et CrossOver. Le smoke confirme la lecture
du profil portable, la priorité des paramètres explicites, la protection du
dossier de session et les douze démarrages langue/vue. Le CLI importe le
projet avec un chemin Unicode, observe le retour ICMP, produit un checkpoint,
rejoue une trace identique et exporte deux PNG.

Le sous-dossier `proof` à côté du ZIP conserve les logs, les empreintes des
entrées et des sources, ainsi que l’adaptateur de lancement CrossOver.

Le workflow `Sinesi packages` prévoit un job Windows x64 MSVC indépendant
pour le ZIP. Il compile avec le runtime C statique et publie l’artefact
`Sinesi-windows-x64-portable` après le contrôle de l’archive et le smoke sur
les deux exécutables extraits. Le double-clic interactif dans l’Explorateur
Windows et le passage de ce job restent des vérifications distinctes.

## Tentative d’ouverture directe dans Parallels

Le 29 novembre, le ZIP final et ses six fichiers ont été vérifiés avant
extraction dans un dossier neuf du bureau partagé. Windows 11 était en cours
d’exécution. Les actions sur la fenêtre Parallels et l’ouverture ponctuelle
par l’alias `Windows 11.app` n’ont affiché ni fenêtre Sinesi ni dossier
`SinesiData`. Les commandes d’exécution et de capture du client Parallels
sont réservées aux éditions Pro/Business. Le passage en Coherence demande
l’activation du partage d’applications. Le mode fenêtre et les préférences
de partage d’origine sont en place à la fin de la tentative.

Le maintien de la fenêtre et la taille des polices restent à observer dans
la VM. Le dossier `proof` contient `vm-windows-parallels.txt` et
`coherence-integrations.txt`.
