# Shonin

Application Windows pour les commerciaux de terrain : leurs ventes, leurs clients, leurs visites et un assistant qui répond aux questions. Tout tourne sur le poste, sans internet une fois installé.

Ce projet remplace la maquette Python (étiquette `maquette-1.16`, archivée dans `C:\dev\archives\shonin-maquette-1.16.bundle`). La maquette reste la référence : mêmes définitions métier, mêmes chiffres.

## Décisions

| Sujet | Choix | Raison |
|---|---|---|
| Application | Tauri 2 | Un exécutable léger, l'affichage par WebView2 (déjà dans Windows) |
| Interface | Svelte 5 + TypeScript, types générés depuis Rust | Tableaux, graphiques, carte et agenda existent déjà : on ne les recode pas |
| Calculs, base, assistant | Rust | Tout chiffre vient d'un calcul Rust sur la base |
| Base | DuckDB | Même SQL que la maquette, lit ses bases |
| Moteur d'inférence | llama.cpp dans le programme (crate `llama-cpp-2`) | Mêmes réponses que la maquette avec le même modèle : son évaluation reste valable |
| Modèle | Ministral 3 3B Instruct Q4_K_M | Retenu par l'évaluation de la maquette |
| Machine visée | 16 Go, processeur seul | Le processeur graphique viendra plus tard |
| Installation | Installeur léger ; le modèle est téléchargé au premier lancement et vérifié par son empreinte | L'installeur NSIS tient mal au-delà de 2 Go |
| Fonctions | Toutes celles de la maquette | Sauf la fiche PDF, jugée inutile à l'interview |

## Où en est l'étape 0 (10/12/2026)

| Contrôle | Résultat |
|---|---|
| Chiffre d'affaires en Rust, comparé à la maquette (`cargo test -p base`) | Identique sur tous les cas : titre, texte au caractère près, ligne « Calcul » |
| Texte envoyé au modèle et ses jetons, 176 questions | Identiques à la maquette |
| Fiches rendues par le moteur Rust | 137 sur 176 identiques. Les autres viennent d'écarts de calcul entre versions et compilations de llama.cpp : on ne peut pas exiger l'identité |
| Évaluation complète avec les fiches du moteur Rust (`reference/evaluer_fiches.py`) | **0 « FAUX »**. 371 justes ou confirmées (maquette : 370), 12 contresens à confirmer (maquette : 12) |
| Temps par question interprétée | 6,3 s en moyenne, comme la maquette. Première lecture de la consigne : 57 s |
| Taille de l'exécutable d'essai (DuckDB et llama.cpp compris) | 45 Mo |

Critère retenu pour le moteur : l'évaluation, pas l'identité des fiches.

## Où en est l'étape 3 : le moteur (10/12/2026)

| Contrôle | Avant | Maintenant |
|---|---|---|
| Première question (lecture de la consigne, 2 026 jetons) | 42 à 57 s | 0,1 s : la lecture est gardée sur disque (`%LOCALAPPDATA%\Shonin\cache`, 213 Mo) |
| Temps par question (176 questions, Ryzen 7 5800H) | 6,3 s | **4,5 s** en moyenne, 7,4 s au pire |
| Choix de chaque jeton sous la grammaire | 60 ms | 1 à 2 ms : la grammaire ne vérifie que le jeton le plus probable, sauf s'il est refusé. Même choix qu'avant |
| Évaluation complète (`reference/evaluer_fiches.py`) | 0 « FAUX », 371 justes ou confirmées, 12 contresens | **0 « FAUX »**, 373 justes ou confirmées, 10 contresens, 5 prudentes |

Ce qui reste : la lecture de la question (0,8 s) et le calcul de chaque jeton écrit (110 ms, une trentaine par fiche).

Essayé et abandonné : écrire nous-mêmes les parties imposées de la fiche (noms des champs, fin d'un nom d'analyse). Sur ce processeur, lire plusieurs jetons d'un coup coûte presque autant que les lire un par un : aucun gain. Et imposer la ponctuation fait dérailler le modèle (noms vides, conditions inventées).

Fils de calcul : un par cœur physique (8 ici). 4, 6 ou 12 ne font pas mieux. `SHONIN_FILS` en impose un autre nombre.

Refaire la mesure (15 minutes), puis l'évaluation avec le Python de la maquette :

```bash
target/release/essai fiches reference/modele/fiches.jsonl.gz --sortie fiches_rust.jsonl
python reference/evaluer_fiches.py C:/dev/Shonin fiches_rust.jsonl
```

## Où en est l'étape 4 : les calculs (10/12/2026)

Les 38 outils de l'assistant sont portés en Rust (`crates/calculs`). Chacun est comparé à la maquette sur les 1 980 cas enregistrés : 15 périmètres, plusieurs périodes et options, sur la base de référence.

| Contrôle | Résultat |
|---|---|
| Titre, texte au caractère près, ligne « Calcul » | **1 980 cas sur 1 980 identiques** |
| Tableau et graphique | Identiques, à 1 milliardième près sur les nombres décimaux |
| Cas où la maquette s'arrête sur une erreur | Erreur aussi en Rust |

Pour arriver au même arrondi que pandas, les sommes sont faites sans perte de précision (`somme_exacte`). Les tris, rangs et médianes suivent les règles de pandas.

Un écart voulu : la date du jour. La maquette lisait l'horloge au milieu des calculs (visites, objectifs, ruptures, conditions). En Rust, elle est lue une fois et passée au calcul (`Options::aujourdhui`). Le test la fixe au 08/12/2026, la date d'enregistrement des cas.

Les calculs des pages qui ne sont pas des outils de l'assistant (tournée, conditions, catalogue, équipe, objectifs, tableau croisé, lignes de commande) ont leurs propres tests, décrits à l'étape 5.

## Où en est l'étape 5 : les écrans (11/12/2026)

La fenêtre est branchée sur Rust. L'interface ne calcule rien : elle trie, filtre et affiche.

| Partie | État |
|---|---|
| Base du poste | `%LOCALAPPDATA%\Shonin\shonin.duckdb` (ou `SHONIN_BASE`). Créée au premier lancement avec les données fictives, figées au 08/12/2026 (réglage `jour_demo`) |
| Données des écrans | Calculées par Rust (`calculs::ecrans`), identiques à celles du prototype exportées de la maquette (`cargo test --release -p calculs --test ecrans`) |
| Préparation de visite | Calculée à l'ouverture de la fiche du client : 0,3 s. Les 35 d'un coup prenaient 12 s au démarrage |
| Enregistré dans la base | Visites notées, actions faites, nom du commercial |
| Lecture de la question | En Rust (`crates/assistant`). 388 questions de la maquette : même outil, même période, mêmes filtres, même texte |
| Fiche du modèle | 176 fiches enregistrées dans la maquette : même suite (proposition, refus, choix) en Rust. Consigne et format identiques au caractère près |
| Assistant dans la fenêtre | Questions, choix d'un nom ambigu, propositions à confirmer, « Choisir l'analyse moi-même », graphiques et tableaux mis en forme comme la maquette, ligne « Calcul ». Le modèle tourne dans son propre fil, chargé au démarrage ; sans fichier de modèle, les questions simples marchent encore |
| Tournée | Portée en Rust (`calculs::tournee`) : 52 cas identiques à la maquette (`cargo test --release -p calculs --test tournee`). Page Agenda > Tournée : clients proposés, ordre de passage, carte, clients sur le chemin, visites à prévoir, fichier agenda. Point de départ dans les réglages |
| Sauvegarde | Au démarrage, base fermée : une copie par jour dans `sauvegardes`, à côté de la base. Les 7 dernières sont gardées. Pour revenir en arrière : fermer Shonin et remettre une copie à la place de `shonin.duckdb` |
| Journal | Comme la maquette : chemin suivi, fiche, durée, version et empreinte de la consigne. `essai journal <base>` affiche les dernières questions |
| Import des commandes | Porté en Rust (`crates/import`) : CSV ou Excel, colonnes reconnues, dates, montants et remises, lignes ignorées, modes ajouter ou remplacer. Identique à la maquette sur 5 fichiers (`cargo test -p import`). Réglages > Commandes : choix du fichier, colonnes à corriger, aperçu, puis import. Sur la base fictive, l'import remplace les données fictives |
| Autres imports | Fiches clients, interlocuteurs, catalogue, arguments de vente, encours, incidents, concurrence, visites, objectifs et conditions commerciales, portés en Rust (`crates/import/src/fiches.rs`) : colonnes reconnues, cellules lues comme la maquette, noms rapprochés de ceux de la base, puis écriture (fiches complétées, lignes d'un client remplacées, encours remplacé en entier). Identique à la maquette sur 14 fichiers mal tenus (`cargo test -p import --test fiches`). Réglages : chaque tuile ouvre le choix du fichier, les colonnes à corriger, le bilan et l'aperçu. Refusé tant que la base contient les données fictives, comme la maquette |
| Sauvegardes | Une copie par jour au démarrage, les 7 dernières gardées. Réglages : « Sauvegarder maintenant » ferme la base, la copie et la rouvre ; « Restaurer » remet une copie choisie, après avoir copié la base actuelle (copie « avant restauration », pour revenir en arrière). Pas dans la maquette |
| Catalogue | Produits > Catalogue et fiche produit : liste des produits (fiche complète, à compléter ou à créer, ventes, clients et évolution sur 12 mois) et chiffres d'un produit (CA, clients acheteurs, prix moyen payé, marge brute) calculés en Rust comme la maquette (`calculs::catalogue::liste` et `page_produit`, 34 cas ajoutés au test des pages, dont une base modifiée). « Qui l'achète », « À qui le proposer » et « Évolution » sont les analyses Rust de l'assistant, filtrées sur le produit |
| Pages équipe et conditions | En Rust (`calculs::pages`) : synthèse de l'équipe (Tableau de bord > Équipe), toutes les conditions (Produits > Conditions, terminées masquées) et conditions d'un client face à ses commandes (fiche > Comptes et conditions). Incidents ouverts et concurrence aussi portés. 59 cas identiques à la maquette (`cargo test -p shonin -p calculs --test pages`) |
| Opérations commerciales | Produits > Opérations : ajout, modification, suppression en deux gestes (cocher, puis valider), et bilan de l'opération calculé en Rust (`suivi::bilan_operation`, 5 opérations et 5 cas limites identiques à la maquette dans le test des pages), avec sa ligne « Calcul ». Contrôles de la saisie dans `calculs::saisies` |
| Objectifs | Tableau de bord > Objectifs : la page de la maquette (en cours, à venir, terminés ; une section par portée ; avancement, attendu, reste, projection), calculée par `calculs::pages::objectifs`. Saisie comme la maquette : mesure, période proposée ou personnalisée, cible, portées, chiffre du même périmètre un an plus tôt. 4 pages (dont 12 objectifs ajoutés : chaque mesure, portée et statut) et 5 jeux de périodes identiques à la maquette |
| Saisie des conditions | Produits > Conditions (nouvelle condition, « Modifier une condition ») et fiche client > Comptes et conditions (nouvelle condition pour ce client, conditions propres au client). Pour tous, un groupement ou un client ; remise sur quantité, sur montant ou unités gratuites ; durée limitée ou non. Contrôles et écriture dans `calculs::saisies`, avec les messages de la maquette |
| Saisie des produits | Produits > Nouveau produit, et fiche produit > Modifier (ou « Créer la fiche » pour un produit vendu sans fiche) : fiche du catalogue et argumentaire, enregistrés en une fois ; le nom saisi rejoint un produit connu écrit autrement ; « Retirer du catalogue » en deux gestes (les ventes restent). La fiche produit lit sa fiche par Rust : un produit vendu sans fiche s'ouvre, comme dans la maquette |
| Saisie des fiches clients | Fiche client > Modifier la fiche (champs de la maquette, position GPS, étape datée quand elle change) ; Clients > Nouveau prospect (pas dans la maquette, où les prospects viennent de l'import) ; interlocuteurs, concurrence et incidents modifiables ligne à ligne, avec les règles de la maquette (ligne sans nom, sans concurrent ou sans date écartée, type d'incident inconnu → « Autre ») |
| Analyses et exports | Tableau de bord > Analyses : chaque carte s'ouvre, comme les pages Commandes et Tableaux et exports de la maquette. Fidélité et cohortes, segments, remises (par axe) et remises à revoir, marges (par axe, les plus faibles d'abord) et ventes sous le prix plancher, carnet de commandes et ses lignes, détail des commandes (état, numéro cherché dans toutes les dates), tableau croisé (axe en lignes, temps ou autre axe en colonnes, montant ou quantité), lignes facturées (5 000 affichées, toutes exportées), questions posées et chiffres de qualité de l'assistant. Tableau croisé et lignes calculés par `calculs::pages::croise` et `lignes` (58 cas identiques à la maquette dans le test des pages) ; journal par `assistant::journal` |
| Export CSV | « Exporter en CSV » sous chaque tableau : Rust écrit le fichier comme la maquette (`Tableau::en_csv` : « ; », virgule décimale, UTF-8 avec BOM pour Excel), la fenêtre l'enregistre dans Téléchargements |
| Totaux du tableau de bord | En Rust (`ecrans::tableau_de_bord`), pour toute l'équipe et pour chaque commercial : CA sur 12 mois, marge depuis janvier, clients actifs, nouveaux et perdus, carnet, impayés, risque, mois, segments, familles, hausses et baisses. Vérifiés contre des sommes faites directement sur la base (`cargo test -p shonin -p calculs --test ecrans`) |

Tous les écrans de la maquette sont portés, exports CSV compris. Les analyses du tableau de bord prennent l'année en cours et le commercial choisi en haut de l'écran : la fenêtre n'a pas le filtre libre (période, client, produit…) de la barre latérale de la maquette ; pour un autre périmètre, l'assistant.

À savoir :

- Pendant que le modèle lit une question (4 à 5 s), la base est occupée : un autre écran qui la demande attend.
- La base écrite par Rust (DuckDB 2.0) ne s'ouvre plus avec la maquette (DuckDB 1.5). L'inverse marche : Rust lit les bases de la maquette.
- Dans un simple navigateur (`npm run dev`), les écrans prennent les données du prototype et l'assistant ne répond pas.
- Le fichier agenda d'une tournée porte son heure de création en vraie heure UTC. La maquette y mettait l'heure locale marquée UTC : écart voulu.
- Les données du prototype (`donnees.json`) avaient deux défauts invisibles sur les données fictives, corrigés comme la maquette : la liste des clients prend aussi les clients des commandes sans fiche, et la marge ne porte que sur les ventes dont le coût est connu (sans coût, pas de taux). Vu en important un vrai fichier.
- Pour les tests, compiler avec les mêmes paquets que l'application (`cargo test -p shonin -p calculs ...`) : un autre choix de paquets recompile DuckDB (6 à 9 Go de plus dans `target`).

## Support de visite (maquette, 11/12/2026)

Dans la fiche d'un client, **Support à montrer** prépare une présentation à montrer au client dans le point de vente, pour appuyer ce que dit le commercial. Elle s'ouvre dans une fenêtre de Shonin, où le commercial la retouche avant la visite et la présente en plein écran.

- **Format** : [Bento](https://github.com/nyblnet/bento) (licence MIT), un seul fichier HTML qui contient le lecteur, l'éditeur et le mode présentateur. La version 1.3.1 est figée dans `app/src-tauri/ressources/bento`. En changer seulement après avoir regardé le rendu.
- **Contenu** (`calculs::support`) : ses produits habituels et ceux à recommander, jusqu'à 3 produits à proposer avec leurs arguments du catalogue, ses conditions et les paliers à sa portée, les opérations en cours, un récapitulatif. Une diapositive masquée, à montrer seulement s'il le demande, donne ses commandes des 12 derniers mois.
- **Deux couches** : les diapositives sont vues par le client. Les notes du présentateur ne sont lues que par le commercial : la préparation complète sur la couverture (à régler d'abord, risque, questions), puis une question à poser sur chaque produit. Aucune marge, aucun prix plancher, impayé ou risque sur une diapositive : un test le vérifie (`--test support`).
- **Hors ligne** : Bento cherche ses mises à jour sur internet à l'ouverture. Une règle de sécurité ajoutée en tête du fichier lui interdit toute connexion : vérifié dans Edge, aucune requête ne sort.
- **Retouches** : le bouton Enregistrer de Bento écrit directement dans le fichier, dans `Documents\Shonin\Supports`, sans fenêtre « Enregistrer sous ». La fenêtre charge le support par le protocole `support` de Shonin (`http://support.localhost/<fichier>`), et Shonin remet le fichier ouvert à Bento au démarrage (`launchQueue` et `showSaveFilePicker`, ce que Bento attend d'une application hôte). Shonin transmet la date de modification du fichier : si un autre programme l'a changé entre-temps, Bento le signale au lieu d'écraser. Dans cette fenêtre, la règle de sécurité permet de joindre Shonin et rien d'autre ; sur le disque, le fichier garde « aucune connexion ». La fenêtre ne suit aucun lien vers internet.
- **Rouvrir** : « Support à montrer » rouvre le support du jour de ce client, retouches comprises. À sa création, le support garde dans ses propriétés (mots-clés) une empreinte des données dont il a été calculé. À la réouverture, Shonin recalcule et compare : si des données du client ont changé (commande, visite notée, condition, catalogue…), la fiche demande s'il faut repartir des chiffres à jour ou ouvrir le support retouché. Repartir crée un nouveau fichier (« … (2) ») et garde le support retouché. Un support d'un autre jour n'est jamais rouvert. Un support retouché avant cette version, dans Documents ou Téléchargements, est retrouvé et rangé dans « Supports ».
- **Copie pour le client** : le bouton du même nom prend le dernier support du client, retouché ou non, dans les mêmes dossiers. Il le reconnaît à sa marque dans les propriétés (mots-clés), pas à son nom de fichier. La copie n'a ni notes ni commentaires et s'ouvre directement en présentation. Elle est enregistrée à côté des supports et montrée dans l'explorateur, prête à joindre à un courriel.
- **Quantité habituelle** : une médiane, arrondie à l'unité supérieure sur le support (8,5 → 9). La fiche Préparer garde la valeur exacte.
- **Plan du support** : sur la fiche client, le bouton « Plan du support » liste les diapositives. On les coche, on les déplace, puis « Appliquer et ouvrir ». La couverture reste en premier.
- **Demande en une phrase** : dans le même panneau, « Que voulez-vous changer ? » (« juste les nouveautés », « enlève l'huile »). Le modèle ne reçoit que la phrase. Il remplit une fiche : diapositives à garder seules, à retirer, à ajouter, à mettre en premier, produits cités. Il n'écrit aucun texte sur les diapositives.
- **Contrôles sans le modèle** (`crates/assistant/src/support.rs`, `garde_fous`) : la fiche ne touche qu'aux diapositives dont la phrase parle. Rien n'est retiré sans « enlève », « sans », « pas »… Rien n'est caché sans « juste » ou « seulement ». Si la phrase parle d'une diapositive que la fiche ne traite pas, Shonin demande de reformuler. Le commercial voit ce qui change avant d'appliquer.
- **Évaluation** : `essai support` passe les 45 phrases de `reference/support/demandes.json` au vrai modèle. Le 11/12/2026 : 44 JUSTE, 1 REFUS, 0 FAUX (250 s). Les mots des contrôles ont été choisis en voyant ces phrases : il faudra de nouvelles phrases pour une mesure honnête.

## Compiler

Visual Studio 2022 Build Tools (C++), Rust (rustup), CMake et LLVM. `LIBCLANG_PATH` doit désigner `C:\Program Files\LLVM\bin`. Première compilation : environ 15 minutes.

```bash
cargo test --release -p calculs -- --nocapture   # les 38 outils et les écrans comparés à la maquette (2 min)
cargo test --release -p assistant                # questions, fiches du modèle et consigne comparées à la maquette (30 s)
cargo build --release -p essai
target/release/essai ca                 # chiffre d'affaires de la base de référence
target/release/essai fiches reference/modele/fiches.jsonl.gz   # moteur comparé à la maquette (20 min)
target/release/essai question "Où en est mon chiffre ?"
target/release/essai ecrans             # temps de calcul des données des écrans
target/release/essai journal <base>     # dernières questions posées à l'assistant
```

Interface (dans `app/`) :

```bash
npm run dev        # dans le navigateur, http://localhost:5173
npm run fenetre    # dans la fenêtre Shonin, rechargée à chaque changement
npm run livrer     # target/release/shonin.exe et l'installeur
                   # target/release/bundle/nsis/Shonin_0.1.0_x64-setup.exe
```

L'installeur (2 Mo) s'installe sans droits d'administrateur. La fenêtre n'ouvre aucun port : l'interface est servie de l'intérieur du programme. Seul `npm run fenetre` passe par le port 5173 de la machine, pendant le développement.

Le modèle est cherché dans `%LOCALAPPDATA%\Shonin\modeles` (ou `SHONIN_MODELE`).

## Organisation du code

```
crates/
  domaine     types : filtre, résultat, fiches
  base        DuckDB, schéma, migrations, sauvegarde automatique
  import      CSV et Excel, reconnaissance des en-têtes
  calculs     analyses, compétences, suivi, conditions, tournée, catalogue
  assistant   lecture de la question, registre des outils, contrôles, journal
  ia          moteur d'inférence
app/          Tauri et interface Svelte
```

Le cœur ne dépend pas de Tauri : il servira tel quel au serveur.

## Étapes

| # | Étape | Fini quand |
|---|---|---|
| 0 | Cadrage : résultats attendus exportés de la maquette, premier essai Tauri + DuckDB + llama.cpp | L'essai pose une question et affiche un chiffre |
| 1 | Interface : étude terrain, parcours, maquettes, prototype testé | Prototype validé par 5 commerciaux |
| 2 | Socle : base, reprise d'une base 1.16, sauvegarde, compilation automatique, installeur signé | Installation sans droits d'administrateur sur une machine neuve |
| 3 | Moteur : banc d'essai, cache de la consigne, choix rapide sous la grammaire (fait) | Évaluation à 0 « FAUX », temps par question mesuré |
| 4 | Calculs portés module par module, comparés à la maquette (fait pour les 38 outils) | Mêmes chiffres, ou écart voulu et écrit |
| 5 | Écrans, parcours par parcours (en cours : données, visites, assistant) | Chaque parcours testé par un commercial |
| 6 | Pilote avec 3 à 5 commerciaux | Ils ne veulent plus revenir à la maquette |
| 7 | Serveur : synchronisation, objectifs de la direction, mise à jour | — |
