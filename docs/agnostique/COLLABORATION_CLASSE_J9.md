# Session de classe protégée

F-ADV-014 / RS-COLLAB-CLASSROOM-J9, dans le périmètre de D-025.

Dans **Travailler à plusieurs**, l’enseignant choisit **Héberger une classe
protégée** et copie l’invitation temporaire. Il communique l’adresse privée et
l’invitation aux participants. Dans une instance Sinesi, **Rejoindre** ouvre
le rôle d’éditeur et **Suivre l’enseignant** ouvre la lecture seule. Un
observateur reçoit le projet et les transactions acceptées, avec la même
révision et la même empreinte que les éditeurs. Le séquenceur lui refuse
les intentions d’édition et les baux. La classe compte au plus 30 participants,
dont huit éditeurs au maximum, hôte compris.

Le mode **Héberger** garde le fonctionnement d’équipe de la première tranche,
le code à huit caractères et le protocole 1 authentifié sans chiffrement.
Les fonctions de classe nécessitent une invitation protégée `SNS2-…`. Une
invitation appartient à une session. Le mode de jonction découle de sa forme
et un refus d’authentification interrompt la tentative. Les adresses privées
et l’activation explicite restent requises dans les deux modes.

## Simulation diffusée

L’hôte ouvre **Tester**, puis coche **Diffuser cette simulation** dans la
fenêtre de collaboration. Le worker de l’hôte exécute les commandes de
simulation et reste seul à décider de l’horloge, du rythme et des résultats.
Les participants et observateurs consultent la projection dans la fenêtre de
collaboration. Le mode **Suivre l’enseignant** bloque le démarrage d’une
simulation locale. Les commandes de participants vers le moteur de l’hôte
restent hors du flux de diffusion.

Une projection porte la révision du projet, la génération du flux et un
numéro de séquence. Elle contient l’heure virtuelle, l’état marche/pause et
les 24 derniers faits, réduits au type, à l’appareil, au temps et au numéro.
La présentation de l’hôte publie au plus deux vues actives par seconde.
Une nouvelle génération autorise le retour de l’horloge à zéro. Dans une
génération, la révision est fixe et les numéros ainsi que l’heure sont vérifiés.
Un résultat associé à une ancienne révision ou à une ancienne génération
est écarté. Un nouveau participant reçoit l’instantané et la dernière
projection applicable. Les intentions d’édition reprennent à la fin de la
diffusion. Quitter Tester ou désactiver la diffusion envoie la fin du flux.

## Remise volontaire

Un participant qui a ouvert une mission avant de rejoindre peut remettre son
résultat par **Remettre le rapport de mission**. Le rapport reste dans sa
session locale jusqu’au geste. Il transmet l’identifiant de mission, les
identifiants et états des objectifs, le nombre d’indices et les étoiles.
L’hôte associe à l’arrivée le pseudonyme de la connexion, en mémoire de session.
La remise est acquittée à l’émetteur. Une répétition du même identifiant et
des mêmes valeurs reprend le reçu sans ajouter une remise. L’hôte conserve
au plus 64 remises pendant la session. Les formats de projet, de trace, de
checkpoint, de mission et de rapport exporté gardent leurs champs.

## Annulation sélective

**Déplacements à annuler** propose les dernières révisions de déplacement
ou d’alignement acceptées pour l’auteur. Le séquenceur conserve les positions
antérieures connues. Il applique l’inverse avec la transaction de déplacement
existante, lorsque l’auteur est le même et que les changements postérieurs
sont disjoints. Un déplacement sans position antérieure, un changement non
pris en charge ou une intersection reçoit un diagnostic. En cas de conflit, le
rejet indique l’auteur et la révision du changement incompatible le plus récent.
Il énumère uniquement les entités touchées à la fois par ce changement et par le
déplacement à annuler. Si ce changement concerne tout le projet, le rejet énumère
toutes les entités du déplacement. L’instantané après annulation assure la
convergence également chez les nouveaux arrivants.

## Cadrage du flux protégé

Le protocole 2 emploie `Noise_NNpsk0_25519_ChaChaPoly_SHA256` du cadre Noise,
avec un secret aléatoire de 256 bits par classe transmis dans l’invitation.
La possession de l’invitation authentifie l’accès. Sa distribution est réservée
aux participants invités. Après la négociation, les deux sens disposent de
leurs propres séquences authentifiées. Un échec de vérification ferme le
transport. Les enregistrements sont bornés, les messages restent limités à
128 Kio, les files à 32 messages et la copie de projet à 8 Mio. Les fragments
incomplets expirent après 15 secondes. Les secrets et l’identité de remise
restent en mémoire de session.

[Spécification Noise](https://noiseprotocol.org/noise.html) ·
[Schéma de collaboration](../../contracts/collab-message.schema.json) ·
[Édition d’équipe](COLLABORATION_J9.md)
