# S08 et S36 sur deux PC Windows x64

Le kit portable réunit le projet avec l’extension **Écho de la classe**
(F-EXT-003, F-EXT-006, RS-EXTENSIONS-J8) et le projet de départ pour la
collaboration (F-ADV-005, RS-COLLAB-J9). Extraire le même ZIP dans un
dossier inscriptible sur chacun des deux PC. Le lanceur isole les
préférences et la récupération dans le dossier extrait.
[Marche à suivre pour PC 1 et PC 2](../../packaging/windows/LISEZ-MOI-DEUX-PC.txt)

## Assembler le kit

Utiliser deux binaires de la même construction Windows x64. La
construction croisée locale emploie Rust 1.95.0 et MinGW dans Debian
12 arm64. Les deux exécutables de recette sont livrés en ZIP et
sans signature Authenticode.

```sh
cargo build --release --locked --offline --target x86_64-pc-windows-gnu -p sns-desktop -p sns-cli
python3 packaging/build.py \
  --bin-dir target/x86_64-pc-windows-gnu/release \
  --output artifacts/packages/windows-deux-pc-2026-11-25 \
  --windows-portable-kit 'artifacts/qualification/r-ext-macos/Écho de la classe.sinesi'
```

La [recette du projet d’extension](J8-EXTENSIONS.md#projet-à-transférer-pour-r-ext)
indique comment régénérer le projet d’entrée. L’assemblage vérifie les
en-têtes PE32+ x64 et joint un manifeste SHA-256 des fichiers extraits.

## Contrôles exécutés le 25 novembre 2026

Les deux projets extraits sont validés avec le CLI Windows et lus par
`sns-desktop.exe --check-config` sous CrossOver 26.1.0. Les scénarios de
l’extension refusent le démarrage à l’état inactif et produisent
`Bonjour!` et `extension.event` après activation. Le ZIP et les
empreintes des fichiers extraits ont été vérifiés.

L’essai avec un projet proche de 8 Mio perdait la connexion sous
CrossOver. La trace Winsock indiquait une écriture qui devrait attendre,
puis la fermeture de la socket. Le worker de l’hôte configure désormais
explicitement en mode bloquant la socket acceptée avant de poser ses
délais de lecture et d’écriture. Les cinq essais du transport Windows
passent sous CrossOver en boucle locale, en série puis en parallèle.
Sur macOS, les cinq essais du transport et les trois essais de l’atelier
collaboratif passent. [Journal et empreinte du ZIP](windows-deux-pc.log)

## Contrôle du fabricant le 28 novembre 2026

Le fabricant calcule le SHA-256 à partir des octets de chaque entrée du ZIP.
Le test remplace le projet source juste après sa copie dans l’archive. Il
échoue avec le calcul sur le fichier source et réussit avec le calcul sur
l’entrée du ZIP.

```sh
python3 -m unittest discover -s packaging -p test_build.py -v
python3 packaging/build.py \
  --bin-dir artifacts/packages/windows-deux-pc-2026-11-25 \
  --output /tmp/sinesi-kit-verification \
  --windows-portable-kit 'artifacts/qualification/r-ext-macos/Écho de la classe.sinesi'
```

Sous macOS 27.2.1 arm64 (26B131), le réassemblage dans un dossier temporaire
à partir des PE du 25 novembre a passé le contrôle CRC et celui des neuf
empreintes du manifeste. Les dix entrées, manifeste compris, sont identiques
octet par octet à celles du kit du 25 novembre. Les cinq essais du binaire
Windows de transport du 25 novembre passent à nouveau sous CrossOver 26.1.0
en boucle locale, en série puis en parallèle.
`cargo test -p sns-bridge --test collaboration --locked --offline` réussit
également les cinq essais en boucle locale sur macOS avec le code courant.

Sous CrossOver, `sinesi.exe validate` et `sns-desktop.exe --check-config`
ouvrent les deux projets extraits. Le CLI rejoue les trois scénarios
d’extension avec le projet fourni dans le ZIP. Les deux scénarios sans
activation renvoient `extension.inactive`. Le scénario actif émet
`extension.event` et livre `Bonjour!` au client de Poste A.
[Scénarios de transfert](J8-EXTENSIONS.md#projet-à-transférer-pour-r-ext)

## Qualification attendue sur le réseau local

Pour S08, le PC 2 ouvre la copie reçue, obtient `Bonjour!` et
`extension.event`, puis confirme le retour à l’état inactif après
sauvegarde et réouverture.

Pour S36, le PC 1 héberge avec son adresse privée et le PC 2 rejoint
la session avec le code temporaire. Le parcours vérifie le bail,
la résolution d’un conflit et la réouverture des copies. La qualification
s’effectue dans les fenêtres natives des deux PC.
L’installateur, l’ouverture par association dans l’Explorateur et le
clavier Windows relèvent de [S09 et S10](J7-WINDOWS-CLAVIER.md).
