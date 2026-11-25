#!/bin/sh
# Parcours natif X11 : deux postes, IPv4, câble, Enregistrer, ping, fermeture, réouverture, ping.
# Préalable : native-start.sh (Xvfb, Openbox, D-Bus, AT-SPI). Clics xdotool aux extents AT-SPI.
set -eu
. /native-env.sh
P=/native/reseau-classe.sinesi
cp /native/reseau-classe.initial.json "$P"
rm -rf /native/profil; mkdir -p /native/profil

wait_label() { i=0; until python3 /at.py has "$1"; do i=$((i+1)); [ $i -lt 60 ] || { echo "ABSENT: $1"; exit 1; }; sleep 0.5; done; echo "vu : $1"; }
launch() {
  /usr/bin/sns-desktop -- "$P" >"/native/desktop-$1.log" 2>&1 &
  echo "lancement $1 : PID $!"
  xdotool search --sync --onlyvisible --name 'Sinesi' >/dev/null
  wait_label "Construire · F2"
}
ping_a() {
  python3 /at.py click "Tester · F3"; sleep 1
  python3 /at.py click "Équipement Ordinateur 1"; sleep 1
  python3 /at.py click "Destination du ping" 1; sleep 0.3
  xdotool key ctrl+a; xdotool type --delay 40 192.168.1.3
  python3 /at.py click "Envoyer un ping"; sleep 0.5
  python3 /at.py click "Reprendre"
  wait_label "Ordinateur 1 reçoit la réponse de 192.168.1.3 en 4 ms : la connexion fonctionne !"
}
close() { xdotool key alt+F4; i=0; while pgrep -x sns-desktop >/dev/null; do i=$((i+1)); [ $i -lt 40 ] || { echo "fenêtre non fermée"; exit 1; }; sleep 0.25; done; echo "processus terminé"; }

launch 1
xdotool search --name Sinesi getwindowgeometry
python3 /at.py click "Ajouter un ordinateur"; sleep 1
python3 /at.py click "Ajouter un ordinateur"; sleep 1
wait_label "Équipement Ordinateur 1"; wait_label "Équipement Ordinateur 2"
sh /native/set-ip.sh "Équipement Ordinateur 1" 192.168.1.2
sh /native/set-ip.sh "Équipement Ordinateur 2" 192.168.1.3
python3 /at.py click "Outil câble · C"; sleep 0.6
python3 /at.py click "Équipement Ordinateur 1"; sleep 0.6
python3 /at.py click "Équipement Ordinateur 2"; sleep 1
wait_label "Câble posé entre Ordinateur 1 et Ordinateur 2 !"
xdotool key Escape
python3 /at.py click "Enregistrer"; sleep 1.5
python3 - "$P" <<'EOF'
import json, sys
d = json.load(open(sys.argv[1]))
devices = {x["label"]: x for x in d["devices"]}
assert sorted(devices) == ["Ordinateur 1", "Ordinateur 2"], devices.keys()
ips = {k: v["interfaces"][0]["ipv4"]["address"] for k, v in devices.items()}
assert ips == {"Ordinateur 1": "192.168.1.2", "Ordinateur 2": "192.168.1.3"}, ips
ports = {v["interfaces"][0]["id"] for v in devices.values()}
assert len(d["links"]) == 1 and set(d["links"][0]["endpoints"]) == ports, d["links"]
print("projet enregistré :", ips, d["links"])
EOF
sha256sum "$P" | tee /native/saved.sha256
import -window root /native/etape-construction.png
ping_a
import -window root /native/etape-ping.png
sha256sum -c /native/saved.sha256
close

launch 2
wait_label "Équipement Ordinateur 1"; wait_label "Équipement Ordinateur 2"
import -window root /native/etape-reouverture.png
ping_a
sha256sum -c /native/saved.sha256
close
echo "PARCOURS OK"
