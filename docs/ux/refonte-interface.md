# Refonte de l'interface

Document de conception du prototype (`app/`). À valider par l'interview des commerciaux : les questions sont à la fin.

## Constat sur la maquette

- **Pensée pour explorer des données, pas pour une journée de terrain.** 14 entrées de menu. La page Clients a 12 onglets, la fiche client 11. Pour préparer une visite, il faut savoir que c'est le premier onglet de la fiche, elle-même ouverte en cochant une ligne d'un tableau.
- **Les réponses sont des blocs de texte.** La préparation d'une visite réunit tout ce qu'il faut (impayés, risque, produits à proposer, questions à poser, paliers) mais en une page de texte continu : rien ne ressort, rien ne se coche.
- **Les filtres sont cachés à gauche** et s'appliquent à toutes les pages sans qu'on le voie.
- **L'assistant est une page à part**, alors que c'est le chemin le plus court vers une réponse.
- **La saisie est lourde** : une visite, c'est un formulaire de 8 champs.

## Pour qui, à quel moment

Un commercial terrain : 6 à 10 visites par jour, portable Windows (parfois une tablette), souvent dans la voiture. L'outil ne lui sert pas à « analyser » : il sert à ne pas arriver chez un client sans savoir, et à ne rien oublier après.

| Moment | Ce qu'il veut | Temps disponible | Écran |
|---|---|---|---|
| Le matin, avant de partir | Ma journée, l'ordre de passage, ce qui presse | 5 min | **Aujourd'hui** |
| Sur le parking, avant d'entrer | Tout ce qu'il faut savoir sur ce client, en un coup d'œil | 2 min | **Fiche client > Préparer** |
| Chez le client | Les questions et les produits sous les yeux, sans fouiller | — | **Mode visite** |
| En sortant | Noter ce qui s'est dit et la suite promise | 1 min | **Noter la visite** |
| Le vendredi | Où j'en suis de mes objectifs, qui voir la semaine prochaine | 15 min | **Tableau de bord**, **Agenda** |
| Une fois par mois | Charger les ventes, les comptes | 10 min | **Réglages > Importer** |
| N'importe quand | Une question précise | 30 s | **Barre de question** |

## Principes

1. **Que faire, avant ce qui s'est passé.** Chaque écran commence par les actions : à régler, à proposer, à relancer. Les chiffres viennent après.
2. **Tout part du client.** Un nom de client est toujours cliquable et ouvre sa fiche.
3. **Une question, une réponse.** La barre de question est en haut de chaque écran (Ctrl+K). La réponse donne une phrase, le chiffre et la ligne « Calcul ».
4. **Préparer une visite en deux clics** : Aujourd'hui → le client → la préparation est le premier onglet.
5. **Saisir en une minute.** Compte rendu en texte libre (la dictée Windows, Win+H, marche), la suite promise avec des dates proposées (« dans une semaine »), rien d'obligatoire sauf le texte.
6. **Le périmètre se voit.** Le commercial ou le groupement choisi est affiché en haut, en clair, pas caché dans une barre latérale.
7. **Lisible en voiture.** Gros chiffres, contraste élevé, zones cliquables de 44 px au moins, aucune information portée par la couleur seule.
8. **Chiffres honnêtes.** Toujours la période et la comparaison. Le prototype ne calcule rien : il affiche les chiffres de la maquette.

## Organisation

Cinq entrées au lieu de quatorze, plus les réglages.

| Entrée | Contenu |
|---|---|
| **Aujourd'hui** | Visites du jour dans l'ordre de passage ; à faire (comptes rendus à écrire, actions échues, prospects à relancer) ; à surveiller (impayés, incidents, ruptures, clients qui décrochent) ; objectifs en cours |
| **Clients** | Une liste unique, avec recherche et pastilles de segment ; vue Liste ou Carte ; onglets Clients, Prospects (par étape), Groupements |
| **Agenda** | Semaine ou mois ; tournée d'une journée ; couverture des gros clients |
| **Produits** | Catalogue en liste par famille, avec à côté le produit choisi : prix, plancher, marge, arguments, à qui le proposer, qui l'achète et qui a arrêté ; fiche produit complète ; opérations ; conditions commerciales |
| **Tableau de bord** | Vue d'ensemble (indicateurs clés, CA mois par mois, objectifs, carte, segments, familles, clients qui bougent le plus) ; objectifs ; mes chiffres (CA, carnet de commandes, marges, remises) ; équipe ; analyses avancées (fidélité, cohortes, tableau croisé, journal des questions) |
| Réglages | Importer, mon nom, point de départ des tournées, sauvegarde, données fictives |

**La fiche client** (ouverte de partout) : en-tête avec le nom, le type, la ville, le téléphone, le segment et les alertes ; deux boutons, « Mode visite » et « Noter une visite » ; quatre onglets :

| Onglet | Contenu |
|---|---|
| **Préparer** | À régler d'abord · Où on en est (4 chiffres) · Points à aborder · À proposer, avec l'argument · Questions à poser (à cocher) · Paliers à portée · Produits habituels |
| **Historique** | Visites et comptes rendus, commandes, ventes par année et par produit |
| **Contacts** | Interlocuteurs et leur rôle, concurrence, notes |
| **Comptes** | Encours, impayés, incidents, conditions commerciales, remises comparées |

## Ce que devient chaque fonction de la maquette

Rien n'est retiré, sauf la fiche PDF : l'interview l'a jugée inutile.

| Maquette | Nouvelle place |
|---|---|
| Tableau de bord : cartes, agenda, alertes | **Aujourd'hui** (alertes, objectifs) et **Agenda** |
| Commandes : carnet, détail, remises, marges et plancher | **Tableau de bord > Mes chiffres** ; pour un client, **Fiche > Comptes** |
| Clients : tous, carte (bascule Liste / Carte, couleur par segment, évolution ou risque), segments, fidélité, prospects, risque, comptes, concurrence, potentiel, baisse, hausse, à relancer | **Clients** (liste, carte, pastilles de segment et de risque, prospects) ; fidélité et cohortes dans **Tableau de bord > Analyses** ; comptes et concurrence dans la fiche, et en filtres de la liste |
| Fiche client : 11 onglets | **4 onglets** (voir ci-dessus) |
| Préparer une visite | **Fiche > Préparer**, et **Mode visite** plein écran |
| Groupements | **Clients > Groupements** et filtre de périmètre |
| Équipe | **Tableau de bord > Équipe** |
| Visites : à faire, historique, sans visite récente, couverture, tournée | **Aujourd'hui** (à faire), **Agenda** (semaine, tournée, couverture), **Fiche > Visites** ; commandes passées dans **Fiche > Commandes** |
| Objectifs | **Tableau de bord > Objectifs**, résumé sur **Aujourd'hui** |
| Produits : catalogue, ventes, opérations, conditions ; fiche produit | **Produits** |
| Tableaux et exports : tableau croisé, lignes, questions posées | **Tableau de bord > Analyses** |
| Importer | **Réglages > Importer** |
| Assistant (page) | **Barre de question** en haut de chaque écran |
| Filtres de la barre latérale | **Périmètre** en haut (commercial, groupement) ; période et filtres propres à chaque écran, affichés en clair |
| Fiche de visite à imprimer | Supprimée : personne n'imprime pour une visite |

## Parcours testés par le prototype

1. **Préparer sa journée.** Aujourd'hui → voir les 3 visites → ouvrir Boulangerie des Halles → lire « À régler d'abord » et les questions.
2. **En visite.** Fiche → Mode visite → cocher les questions posées → Terminer → Noter la visite (compte rendu, suite promise dans 7 jours).
3. **Une question.** Ctrl+K → « Quel est mon CA cette année ? » → réponse avec la ligne Calcul. « Ça roule avec l'Hôtel du Port ? » → « J'ai compris : … C'est bien ça ? ».
4. **Qui relancer.** Clients → pastille « À reconquérir » → appeler.
5. **Objectifs du vendredi.** Tableau de bord → objectifs en retard → ce qu'il reste à faire.

## Charte

| Élément | Choix |
|---|---|
| Police | Segoe UI Variable, celle de Windows : rien à télécharger, lisible à petite taille |
| Taille du texte | 15 px pour le texte, 28 à 40 px pour les chiffres clés ; chiffres à chasse fixe dans les tableaux |
| Couleurs | Fond gris très clair, cartes blanches, bleu pétrole pour l'action principale. Rouge : à régler. Ambre : à surveiller. Vert : bonne nouvelle. Toujours accompagnées d'un mot ou d'une icône |
| Contraste | 4,5:1 au moins pour tout texte (WCAG AA) |
| Zones cliquables | 44 px au moins |
| Mode sombre | Oui, pour le soir et la voiture |
| Fenêtre | Pensée pour 1366 × 768 (portables les plus courants), s'étire jusqu'au grand écran |

## Questions pour l'interview

1. Ce matin, qu'avez-vous regardé avant de partir ? L'écran **Aujourd'hui** vous l'aurait-il donné ?
2. Sur la fiche Préparer, que lisez-vous en premier ? Qu'est-ce qui manque, qu'est-ce qui est de trop ?
3. Sortez-vous l'ordinateur chez le client ? Le **Mode visite** servirait-il, ou plutôt un téléphone ?
4. Noter une visite en une minute, en sortant : c'est réaliste ? Dicteriez-vous ?
5. Imprimez-vous quoi que ce soit pour une visite ? (fiche PDF)
6. Poseriez-vous vos questions à la barre du haut plutôt que de chercher dans les menus ?
7. Le périmètre (commercial, groupement) : vous servez-vous d'un autre filtre au quotidien ?
8. Dans **Tableau de bord**, quels chiffres regardez-vous chaque semaine ? Lesquels jamais ?
9. Ordinateur, tablette ou téléphone ? Faut-il une version téléphone ?

## Résultats de l'interview (10/12/2026)

Interface validée : on passe à la fenêtre Tauri, puis au portage des calculs. Les retours suivants se feront au fil de l'eau.

| Question | Réponse | Ce que ça change |
|---|---|---|
| 1. Le matin | **Aujourd'hui** donne tout ce qu'il faut | Rien |
| 2. Préparer | On lit d'abord **ce qu'il y a à proposer** | À revoir : remonter « À proposer » au niveau de « À régler d'abord » |
| 3. En visite | L'ordinateur sort chez le client | Le **Mode visite** est gardé |
| 4. Noter | Une minute en tapant, c'est réaliste | Rien : texte libre, la dictée reste possible |
| 5. Imprimer | Rien n'est imprimé | Fiche PDF supprimée |
| 6. Barre de question | Servira parfois | Garder les menus complets, la barre en plus |
| 7. Périmètre | Commercial et groupement suffisent | Rien |
| 8. Tableau de bord | **Vue d'ensemble** chaque semaine ; **Équipe** jamais | Vue d'ensemble par défaut (déjà fait). Équipe : à réserver au responsable |
| 9. Appareil | PC pour préparer, **téléphone** pour consulter une fiche ou noter | Prévoir une version téléphone réduite : fiche client, noter une visite |
