# Défenses ARP et atelier cryptographique J9

## Associations IPv4 déclarées

Une association a pour clé l’interface de l’équipement et l’adresse IPv4.
Elle désigne une adresse MAC unicast. Un poste qui possède une association
statique émet vers la MAC déclarée sans consulter son cache dynamique. Il
consigne et refuse les annonces qui contredisent cette association. La
détection optionnelle compare aussi les annonces à son cache tant qu’il est
valide, et signale un changement de MAC.

Sur un commutateur avec inspection active, une déclaration par port est
prioritaire sur les baux DHCP. À défaut, la MAC et l’IPv4 doivent correspondre
à un bail actif d’un équipement relié directement au port. Les sondes ARP
initiales avec adresse source indéfinie sont permises si les MAC source
Ethernet et ARP concordent. Un refus contient le port, l’adresse et le motif.
Le point d’observation facultatif produit des métadonnées de trame, notamment
les MAC, le type et le VLAN. Il ne livre pas le contenu de la trame.

## Atelier sur les fichiers virtuels

Dans le bureau d’un poste simulé, l’atelier Expert expose les transformations
de César, Vigenère, XOR et RSA de petite taille. Les exemples Diffie-Hellman
produisent une valeur publique ou partagée depuis des nombres de petite
taille. La signature et la vérification utilisent une fonction jouet avec un
résumé de fichier. Ces outils illustrent la relation entre les données et les
paramètres d’une opération historique ou simplifiée.

La commande valide les paramètres et impose une destination dans le système
de fichiers du poste avant d’enregistrer le résultat. Une opération implique
au plus 65 536 octets de texte clair. Un résultat existant est protégé sauf
remplacement explicite. La trace de résultat indique l’opération et la
taille, avec l’identité de l’atelier.

Les réglages font partie du [profil projet 11](../../contracts/README.md#protocoles-et-exercices-du-profil-11).
[Recettes automatisées](../verification/J9-DEFENSE-ARP-CRYPTO.md)
