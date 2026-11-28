# HTTPS pédagogique

Le navigateur et le serveur web réutilisent le TCP et le traitement HTTP
de l’atelier. Une adresse `https://` emploie le port 443 par défaut.
Le format de projet 11 conserve le magasin de confiance par poste et le
certificat choisi par le serveur. La configuration est éditable en mode
Expert. Le magasin se trouve dans l’inspecteur du poste. Le certificat se
choisit dans les paramètres du serveur arrêté.

| Élément | Comportement |
| --- | --- |
| Certificat | Ressource `application/vnd.sinesi.certificate+json`. Elle porte un nom normalisé, l’identifiant de l’autorité, deux instants virtuels, une clé publique et une signature jouets. La date de fin est exclusive. Le serveur détient aussi l’exposant privé de sa clé jouet dans le projet. |
| Validation | Le navigateur vérifie le nom exact, la période de validité, la présence de l’autorité dans le magasin et la signature jouet. Il affiche le refus et sa cause. Un refus empêche toute requête HTTP de cette session. |
| Échange | `client_hello`, `server_hello`, `certificate`, `key_exchange`, `finished`, `application_data`, `alert`. La graine, le temps virtuel et l’identité de la socket déterminent les paramètres. L’exemple utilise un petit groupe de Diffie-Hellman, une signature jouet et du XOR jouet. |
| Données | Le trafic reste encodé dans des enregistrements pédagogiques sur TCP simulé. Chaque message HTTP est limité à 512 Kio et chaque bloc d’application à 8 Kio. Le navigateur affiche la page reçue, ses images, ses liens et ses formulaires d’après le traitement HTTP existant. |
| Observation | Échanges affiche les octets chiffrés en mode Élève. En mode Expert, l’utilisateur peut demander à voir la clé et le texte correspondant à un bloc. Les faits exportés et le terminal `tcpdump` contiennent les octets chiffrés. Le rejeu reconstruit la projection Expert depuis les commandes du scénario. |
| Erreurs | Les faits v13 distinguent notamment nom différent, certificat expiré ou futur, autorité inconnue, signature invalide, échange invalide et délai écoulé. |

Le cadenas indique une validation dans cet exercice. Le bandeau rappelle dans
les six langues que les primitives sont illustratives. Le format des
enregistrements ne correspond pas au TLS des navigateurs réels. Le
scénario synthétique n’emploie aucun service externe. L’exercice couvre le
navigateur et son serveur web ordinaire. L’administration HTTP et les
protocoles de courrier gardent leurs modes de fonctionnement actuels.

[Scénario HTTPS](../../fixtures/valid/https-classroom-scenario.json) · [Recettes](../verification/J9-HTTPS.md)
