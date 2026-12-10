# Shonin

Application Windows pour les commerciaux de terrain : leurs ventes, leurs clients, leurs visites et un assistant qui répond aux questions. Tout tourne sur le poste, sans internet une fois installé.

Ce projet remplace la maquette Python (dépôt `C:\dev\Shonin`, étiquette `maquette-1.16`). La maquette reste la référence : mêmes définitions métier, mêmes chiffres.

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
| Fonctions | Toutes celles de la maquette | Sauf la fiche PDF, à confirmer par l'étude terrain |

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
| 3 | Moteur : banc d'essai, cache de la consigne, jetons imposés écrits d'un coup | Évaluation à 0 « FAUX », temps par question mesuré |
| 4 | Calculs portés module par module, comparés à la maquette | Mêmes chiffres, ou écart voulu et écrit |
| 5 | Écrans, parcours par parcours | Chaque parcours testé par un commercial |
| 6 | Pilote avec 3 à 5 commerciaux | Ils ne veulent plus revenir à la maquette |
| 7 | Serveur : synchronisation, objectifs de la direction, mise à jour | — |
