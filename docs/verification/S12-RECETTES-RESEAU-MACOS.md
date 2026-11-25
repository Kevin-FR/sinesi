# S12 — Régression réseau J1 à J6 sur macOS

F-NFR-001/003 / RS-QUALITY-J0. macOS 27.2 arm64 (26B123), Rust 1.95.0,
avec les sources du LAN double pile. Les scénarios des précédents jalons
restent les entrées des recettes. [Journal de la passe réseau](s12-reseau-macos.log)

```sh
cargo test -p sns-engine -p sns-bridge --locked --offline
```

| Recette | Entrée et contrôle rejoué |
| --- | --- |
| R-LAN | Suite `lan`, fixture `fixtures/valid/lan.json`. Apprentissage ARP/SAT, ping, trois hôtes, boucle bornée et redémarrages. |
| R-TCP | Suites `transport` et `applications`. Sessions réelles dans la pile virtuelle, retransmission après perte, texte segmenté et port libéré. |
| R-FICHIERS | Suite `applications`. Fichiers isolés par hôte, commandes du terminal, enregistrement et réouverture. S01 et S02 complètent le chemin d’import. |
| R-ROUTES et R-RIP | Suite `routing`, projets `routed`, `rip` et `rip-chain`. Routes directes et défaut, TTL, convergence de la chaîne et ordre déterministe. |
| R-DHCP et R-WEB | Suite `services`, fixture `services`. Baux, DNS, HTTP, images, formulaires, hôtes virtuels et contrôles d’isolation. |
| R-NAT et R-FILTRE | Suite `private`, fixture `private`. Ports identiques, redirection, ICMP cité, WAN DHCP, filtrage et journal de règle. |
| R-MAIL | Suite `mail`, fixture `mail`. Livraison locale puis relais, récupération POP3, confidentialité et état après réouverture. |
| R-P2P | Suite `p2p`, fixture `p2p`. Recherche, téléchargement, annulation et remise à zéro sans résultats résiduels. |
| R-PONT | Suites `wireless` et `bridge`, projet `wireless` et paire `bridge-local`/ `bridge-remote`. Un processus enfant réel échange un ping entre deux réseaux simulés en boucle locale. Le pont est activé explicitement. La suite `checkpoint` couvre le rejeu des entrées capturées avec le moteur seul. |

La passe comprend aussi IPv6 et la reprise. Les traces historiques
IPv4 et d’extension ont été recomparées à celles de S38 octet par octet.
[Comparaison](s19-compatibilite-macos.log) · [Recettes historiques](../agnostique/RECETTE.md)
