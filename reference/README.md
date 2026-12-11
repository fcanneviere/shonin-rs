# Référence : ce que la maquette calcule

La version Rust doit redonner ces résultats. Ils viennent de la maquette Python, étiquette `maquette-1.16`. Le dépôt de la maquette n'est plus sur le disque. Il est archivé dans `C:\dev\archives\shonin-maquette-1.16.bundle`. Pour le retrouver : `git clone C:/dev/archives/shonin-maquette-1.16.bundle C:/dev/Shonin`.

| Fichier | Contenu |
|---|---|
| `base/` | Base de démonstration figée au 08/12/2026 : `schema.sql`, `load.sql` et une table par fichier Parquet |
| `attendus/outils.jsonl.gz` | 1 980 cas : les 38 analyses, sur 8 contextes (tout, un client, deux clients, un produit, une famille, une ville, un groupement, un commercial), 2 périodes et les options que chacune accepte |
| `attendus/questions.jsonl.gz` | 388 questions de l'évaluation, passées par les règles seules : chemin suivi, analyse lancée, filtre, options, ligne « Calcul » et résultat. Celles qui demandent le modèle sont notées « modèle requis » |
| `attendus/questions_modele.jsonl.gz` | Les 176 questions qui passent par le modèle, avec la fiche qu'il a rendue et la réponse de la maquette à cette fiche : contrôle de la fiche, analyse proposée, ligne « Calcul ». Refaire : `python reference/exporter_modele.py C:/dev/Shonin` (10 s) |
| `attendus/tournee.jsonl.gz` | 52 cas de tournée : clients proposés (4 filtres, 4 jours), ordre de passage, heures et distances avec et sans point de départ, clients sur le chemin, fichier agenda, lecture d'une position. Refaire : `python reference/exporter_tournee.py C:/dev/Shonin` (1 min) |
| `attendus/import/` | Cinq fichiers de commandes mal tenus (CSV `;`, tabulations, virgules, Windows, Excel) et `import.jsonl.gz` : colonnes reconnues, lignes prêtes et rejetées, modes d'import, lignes remplacées, base après import (démonstration et réelle). Refaire : `python reference/exporter_import.py C:/dev/Shonin` (10 s) |
| `attendus/fiches/` | Quatorze fichiers mal tenus, un ou deux par sorte d'import (fiches clients en CSV et Excel, interlocuteurs, catalogue, arguments, encours en CSV et Excel, incidents, concurrence, visites avec et sans commercial, objectifs, conditions avec remises en % et en fraction) et `fiches.jsonl.gz` : colonnes reconnues, lignes prêtes, ignorées et écartées, nombre importé, tables écrites dans la base fictive devenue réelle. Refaire : `python reference/exporter_fiches.py C:/dev/Shonin` (10 s) |
| `attendus/pages.jsonl.gz` | 59 cas des pages : synthèse de l'équipe, incidents ouverts et concurrence (7 filtres), conditions de 40 clients et tableau de toutes les conditions. Refaire : `python reference/exporter_pages.py C:/dev/Shonin` (5 s) |
| `modele/fiches.jsonl.gz` | 176 questions qui passent par le modèle : texte exact envoyé (consigne et mise en forme), empreinte de ses jetons, fiche rendue par le vrai modèle (llama-server de la maquette, température 0) et durée. La première ligne donne la consigne et le format imposé |

Chaque cas donne le titre, le texte, le tableau (colonnes, types, lignes) et le graphique, ou l'erreur levée.

## Refaire l'export

```bash
python reference/exporter.py C:/dev/Shonin
```

Il faut le Python de la maquette, avec ses dépendances (`requirements.txt`). Environ 2 minutes. Deux exports donnent les mêmes fichiers, octet pour octet.

Les fiches du modèle se relèvent dans le conteneur de la maquette, qui doit tourner. Ne rien compiler en même temps : une question qui dépasse 120 s est perdue.

```bash
MSYS_NO_PATHCONV=1 docker cp reference/fiches_modele.py shonin-shonin-1:/tmp/
MSYS_NO_PATHCONV=1 docker exec -i shonin-shonin-1 python3 /tmp/fiches_modele.py < questions.json > fiches.jsonl
```

`questions.json` : la liste des questions dont le chemin est « modèle requis » ou « indisponible » dans `questions.jsonl.gz`.

## Ce qu'il faut savoir pour comparer

- **La date du jour est fixée au 08/12/2026**, en Python comme en SQL. La maquette lit la date du jour à plusieurs endroits (visites, ruptures, objectifs). En Rust, « aujourd'hui » est un paramètre des calculs, jamais lu dans l'horloge à l'intérieur d'un calcul.
- **Nombres à virgule :** l'export se calcule sur un seul fil pour être reproductible. Les sommes faites autrement diffèrent vers la 15e décimale : comparer avec une tolérance relative de 1e-9.
- **Textes :** ils sont enregistrés tels quels. La nouvelle interface pourra les reformuler. Les chiffres, eux, doivent être identiques.

## Écarts connus de la maquette

- `analyse_ventes` avec `dimension` = `groupement` ou `commercial` lève `KeyError` (32 cas). L'assistant peut y mener : le modèle peut rendre `par: groupement` avec cette analyse, qui accepte les groupements. En Rust : faire l'analyse par groupement et par commercial, ou la refuser avec une phrase claire.
