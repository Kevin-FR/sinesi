# S04 — Logiciels personnalisés dans les projets Filius

F-PROJ-005 et F-EXT-003 / RS-PROJECTS-J7, RS-EXTENSIONS-J8. Comparaison effectuée à partir des entrées Java en lecture seule dans les deux archives et des résultats de l’import S03. [Résultats S03](S03-CORPUS-FILIUS.md)

| Archive et source historique | Fonction de l’exercice | Résultat après import | Substitution et réserve à examiner en S14 |
| --- | --- | --- | --- |
| `anwendung_komplett.fls`, `AccumulatorMitarbeiter.java`, méthode `verarbeiteNachricht` | Chaque connexion TCP a sa somme. Le serveur ajoute l’entier reçu plus un, renvoie le cumul et signale une saisie invalide. | Les sources et classes d’Accumulator sont conservées comme pièces inactives. Aucune installation active ne leur est associée. | Le scénario écho illustre l’aller-retour TCP et une transformation bornée de la réponse. Le contrat J8 ne fournit pas l’état arithmétique par connexion requis par le cumul. |
| `multicast_server.fls`, `Broadcast.java`, méthode `sendBroadcastMessage` | Chaque message TCP reçu est remis à toutes les connexions desservies par le serveur. | Les sources et classes de Broadcast sont conservées comme pièces inactives. Aucune installation active ne leur est associée. | Le scénario écho permet d’observer la réponse sur la connexion d’origine. La remise aux autres connexions est une divergence à décider. |

Pour un cours sur la réponse client/serveur, utiliser le [scénario écho et page HTTP](../../fixtures/valid/extension-scenario.json). Dans les deux projets importés, le rapport relève `import.inactive_extension` et le test de corpus contrôle l’absence d’exécution. La comparaison porte sur le [contrat d’extensions J8](../agnostique/EXTENSIONS_J8.md).

## Suite du 28 novembre 2026

L’atelier propose désormais **Serveur de cumul TCP** et **Serveur de
diffusion TCP**. Les sources de ces modèles sont écrites pour Sinesi
et leur intégration est explicite. Le rapport d’import continue de
signaler les pièces historiques inactives. [Recette S14](S14-EXTENSIONS-TCP.md)

## Exécution du scénario de substitution

macOS 27.2 arm64. CLI local SHA-256 `b4700267a28d89e01d2305f474d6987a359e30bca295da22c85f289f01230444`.

```sh
target/debug/sinesi run fixtures/valid/extension-scenario.json --trace /tmp/sinesi-s04-extension.jsonl --recording /tmp/sinesi-s04-recording.json
target/debug/sinesi replay /tmp/sinesi-s04-recording.json --trace /tmp/sinesi-s04-replay.jsonl
cmp /tmp/sinesi-s04-extension.jsonl /tmp/sinesi-s04-replay.jsonl
```

Les 255 lignes sont identiques après rejeu. L’extrait retient l’événement d’extension, la réponse client `Bonjour? !` et la réponse HTTP. Prochaine décision en S14 pour les exercices qui nécessitent le cumul ou la diffusion. [Résultat du CLI](s04-extension-rejeu.log) · [Faits observés](s04-extension-extrait.json)
