# Référence : ce que la maquette calcule

La version Rust doit redonner ces résultats. Ils viennent de la maquette Python (`C:\dev\Shonin`, étiquette `maquette-1.16`).

| Fichier | Contenu |
|---|---|
| `base/` | Base de démonstration figée au 08/12/2026 : `schema.sql`, `load.sql` et une table par fichier Parquet |
| `attendus/outils.jsonl.gz` | 1 980 cas : les 38 analyses, sur 8 contextes (tout, un client, deux clients, un produit, une famille, une ville, un groupement, un commercial), 2 périodes et les options que chacune accepte |
| `attendus/questions.jsonl.gz` | 388 questions de l'évaluation, passées par les règles seules : chemin suivi, analyse lancée, filtre, options, ligne « Calcul » et résultat. Celles qui demandent le modèle sont notées « modèle requis » |

Chaque cas donne le titre, le texte, le tableau (colonnes, types, lignes) et le graphique, ou l'erreur levée.

## Refaire l'export

```bash
python reference/exporter.py C:/dev/Shonin
```

Il faut le Python de la maquette, avec ses dépendances (`requirements.txt`). Environ 2 minutes. Deux exports donnent les mêmes fichiers, octet pour octet.

## Ce qu'il faut savoir pour comparer

- **La date du jour est fixée au 08/12/2026**, en Python comme en SQL. La maquette lit la date du jour à plusieurs endroits (visites, ruptures, objectifs). En Rust, « aujourd'hui » est un paramètre des calculs, jamais lu dans l'horloge à l'intérieur d'un calcul.
- **Nombres à virgule :** l'export se calcule sur un seul fil pour être reproductible. Les sommes faites autrement diffèrent vers la 15e décimale : comparer avec une tolérance relative de 1e-9.
- **Textes :** ils sont enregistrés tels quels. La nouvelle interface pourra les reformuler. Les chiffres, eux, doivent être identiques.

## Écarts connus de la maquette

- `analyse_ventes` avec `dimension` = `groupement` ou `commercial` lève `KeyError` (32 cas). L'assistant peut y mener : le modèle peut rendre `par: groupement` avec cette analyse, qui accepte les groupements. En Rust : faire l'analyse par groupement et par commercial, ou la refuser avec une phrase claire.
