# Shonin

Application Windows en Rust (Tauri 2, interface Svelte), pour des commerciaux de terrain. Le `README.md` donne les décisions et les étapes.

La maquette Python (`C:\dev\Shonin`, étiquette `maquette-1.16`) est la référence : son `README.md` donne les définitions métier, l'import et l'assistant. Lis la partie concernée avant d'écrire un calcul. Un écart de chiffre avec la maquette est un bug, sauf s'il est voulu et écrit.

## Règles à ne pas casser

- Tout chiffre vient d'un calcul Rust sur la base. Le modèle ne voit aucune donnée, ne reçoit pas la conversation et ne produit aucun chiffre : il remplit une fiche que Rust contrôle et que l'utilisateur confirme.
- Dans le doute, l'assistant demande ou refuse. Un chiffre qui ne répond pas à la question (« FAUX » dans l'évaluation) est le pire résultat : en garder zéro.
- La ligne « Calcul » affiche ce qui a été réellement calculé : outil, période, filtres.
- Une fois le modèle installé, l'application marche sans internet. Elle n'ouvre aucun port réseau.
- Le cœur (`crates/`) ne dépend pas de Tauri.

## Style

Code, commentaires, interface et documentation en français, en phrases courtes et sans jargon. Les noms des crates et des fonctions sont en français, comme dans la maquette.
