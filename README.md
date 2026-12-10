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

Critère retenu pour le moteur : l'évaluation, pas l'identité des fiches. Prochain levier de vitesse : garder sur disque la consigne déjà lue (57 s au premier lancement aujourd'hui).

## Compiler

Visual Studio 2022 Build Tools (C++), Rust (rustup), CMake et LLVM. `LIBCLANG_PATH` doit désigner `C:\Program Files\LLVM\bin`. Première compilation : environ 15 minutes.

```bash
cargo test -p base                      # parité avec la maquette
cargo build --release -p essai
target/release/essai ca                 # chiffre d'affaires de la base de référence
target/release/essai fiches reference/modele/fiches.jsonl.gz   # moteur comparé à la maquette (20 min)
target/release/essai question "Où en est mon chiffre ?"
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
| 3 | Moteur : banc d'essai, cache de la consigne, jetons imposés écrits d'un coup | Évaluation à 0 « FAUX », temps par question mesuré |
| 4 | Calculs portés module par module, comparés à la maquette | Mêmes chiffres, ou écart voulu et écrit |
| 5 | Écrans, parcours par parcours | Chaque parcours testé par un commercial |
| 6 | Pilote avec 3 à 5 commerciaux | Ils ne veulent plus revenir à la maquette |
| 7 | Serveur : synchronisation, objectifs de la direction, mise à jour | — |
