# S28 · R-COMPAT-03 — Triangle de commutateurs dans Filius 2.14

Une diffusion ARP unique produit des copies répétées tant que le triangle est
fermé, sur la fenêtre observée. Dans le témoin, la topologie ouverte donne
une seule réception et aucun retour à l’émetteur.
La recette [R-COMPAT-03](../rust/decisions/D-019-vlan-stp-j9.md#recettes-de-vérification)
confirme la lecture du chemin appelé dans Filius 2.14.0. Le comportement Sinesi
est documenté dans les [preuves S25 à S28](S25-S28-COMMUTATION.md).

## Montage et observation

Le harnais construit trois `Switch` et leurs `Kabel` simulés. L’émetteur Filius
est relié à A et une sonde passive est reliée à C. Le témoin relie A à B et B
à C. L’essai ajoute le câble C–A dès la construction. Le délai est de 50 ms
par traversée de câble et la perte simulée est désactivée.

Après démarrage des trois firmwares, un seul appel à `ARP.sendArpRequest`
envoie une requête de 192.0.2.1 vers 192.0.2.254 à la MAC de diffusion.
L’émetteur et la sonde ne consomment ni ne retransmettent les trames reçues.
Le harnais lit leurs tampons d’entrée sous verrou. Il contrôle le numéro ARP,
les en-têtes, la représentation du paquet et l’identité des objets reçus.
Le premier relevé attend une réception à la sonde pour le témoin, ou au moins
quatre copies à chaque extrémité pour le triangle. Le deuxième est effectué
1 200 ms plus tard.

Les trois couples d’essais passent. Le témoin reste à zéro retour à l’émetteur
et une réception à la sonde. Le triangle produit des copies de la même requête
sur les deux ports observés, et les deux compteurs augmentent entre les
relevés. Les valeurs précises varient avec l’ordonnancement des threads.
[Harnais Java](FiliusTriangle.java) · [Journal des six exécutions](s28-r-compat-03-filius-macos.log)

L’archive source situe le test d’appartenance et l’ajout dans
[`SwitchPortBeobachter.verarbeiteDatenEinheit`](../../_archive/filius-master/src/main/java/filius/software/netzzugangsschicht/SwitchPortBeobachter.java#L78)
et la copie à chaque traversée dans
[`SimplexVerbindung.run`](../../_archive/filius-master/src/main/java/filius/hardware/SimplexVerbindung.java#L66).
Le bytecode du JAR livré appelle bien `LinkedList.contains` et
`SerializationUtils.clone`. L’égalité d’objet utilisée par le test d’appartenance
laisse passer les copies revenues par un autre câble. L’écart historique
concerne F-L2-004. La protection pédagogique de Sinesi borne les circulations
et explique les abandons dans sa [recette LAN](J1.md).

## Reproduction

macOS 27.2.1 arm64 (26B131), Microsoft Build of OpenJDK 17.0.21.1+2,
GNU coreutils 9.11. Le JAR indique la version 2.14.0 datée du 29 août 2026.
Le ZIP provient de la [page officielle de Filius](https://www.lernsoftware-filius.de/Herunterladen).
L’empreinte du JDK a été vérifiée avec le fichier SHA-256 publié sur la
[page de téléchargement Microsoft](https://learn.microsoft.com/en-us/java/openjdk/download).

Exécuter depuis la racine du dépôt avec `sh` et `gtimeout` disponibles.

```sh
set -eu
proof="$PWD/docs/verification/FiliusTriangle.java"
stage=$(mktemp -d /tmp/sinesi-r-compat-03.XXXXXX)
cd "$stage"
mkdir home

curl -fsSL -o filius-2.14.0.zip \
    https://www.lernsoftware-filius.de/downloads/Setup/filius-2.14.0.zip
printf '%s  %s\n' \
    9b691f995821810428f6f430a2badf7dffea9e7281ef55b42641894749294b9e \
    filius-2.14.0.zip | shasum -a 256 -c -
unzip -tq filius-2.14.0.zip
unzip -q filius-2.14.0.zip
printf '%s  %s\n' \
    b51c3c0476c446918f8f915f1ecdc6c9bec944c682f8c7dc1a9c2a2fd7a48258 \
    filius.jar | shasum -a 256 -c -
unzip -p filius.jar application.properties
printf '\n'

runtime=https://aka.ms/download-jdk/microsoft-jdk-17.0.21.1-1-macos-aarch64.tar.gz
curl -fsSL -o msjdk.tar.gz "$runtime"
curl -fsSL -o msjdk.sha256 "$runtime.sha256sum.txt"
printf '%s  %s\n' \
    f62a02db54516e248eec2d530f60aea4bf90c403b7491162563140d24274389f \
    msjdk.tar.gz | shasum -a 256 -c -
test "$(awk 'NR == 1 { print $1 }' msjdk.sha256)" = \
    "$(shasum -a 256 msjdk.tar.gz | awk '{ print $1 }')"
tar -xzf msjdk.tar.gz
jdk=$(find . -path '*/Contents/Home/bin/java' -print -quit)
"$jdk" -version

for attempt in 1 2 3; do
    for topology in ouvert ferme; do
        printf '\nEssai %s\n' "$attempt"
        gtimeout 10s "$jdk" -Djava.awt.headless=true -Duser.home="$stage/home" \
            -Xmx128m --class-path 'filius.jar:lib/*' "$proof" "$topology"
    done
done
```

Chaque essai exécute les classes du JAR officiel dans une JVM isolée avec un
répertoire temporaire pour les préférences. Le harnais utilise la pile simulée,
sans document `.fls` ni interface graphique. La mesure qualifie le retour et la
retransmission des copies pendant la fenêtre observée. La taille du tas et la
durée maximale de la circulation restent hors de cette mesure.
