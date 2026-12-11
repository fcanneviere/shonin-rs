"""Exporte de la maquette les calculs des pages qui ne sont pas des outils de l'assistant, pour vérifier la version Rust.

    python reference/exporter_pages.py C:/dev/Shonin

Écrit `attendus/pages.jsonl.gz` : synthèse de l'équipe, incidents ouverts, concurrence et conditions d'un client,
pour plusieurs filtres. « Aujourd'hui » vaut le 08/12/2026.
"""

import gzip
import json

import exporter
from exporter import AUJOURDHUI, Connexion, analyses, base, conditions, resultat, suivi, tableau

dt = exporter.dt
SORTIE = exporter.ICI / "attendus" / "pages.jsonl.gz"

brute = base.ouvrir(":memory:")
brute.execute("SET threads = 1")
con = Connexion(brute)
base.charger_demo(con, AUJOURDHUI)

annee = dict(debut=dt.date(2026, 1, 1), fin=AUJOURDHUI)
FILTRES = {
    "tous": analyses.Filtre(**annee),
    "Claire Morel": analyses.Filtre(**annee, commercial=("Claire Morel",)),
    "Nantes": analyses.Filtre(**annee, ville=("Nantes",)),
    "produit": analyses.Filtre(**annee, famille=("Fromages",)),
    "trimestre": analyses.Filtre(dt.date(2026, 9, 1), dt.date(2026, 11, 30)),
    "2024": analyses.Filtre(dt.date(2024, 1, 1), dt.date(2024, 12, 31)),
    "vide": analyses.Filtre(**annee, client=("Client inconnu",)),
}

cas = []
for nom, f in FILTRES.items():
    cas.append({"genre": "equipe", "filtre": nom, "tableau": tableau(suivi.synthese_commerciaux(con, f))})
    cas.append({"genre": "incidents", "filtre": nom, "tableau": tableau(suivi.incidents_ouverts(con, f))})
    cas.append({"genre": "concurrence", "filtre": nom, "tableau": tableau(suivi.tableau_concurrence(con, f))})
cas.append({"genre": "incidents", "filtre": None, "tableau": tableau(suivi.incidents_ouverts(con))})

for client in analyses.noms_clients(con)[:40] + ["Client inconnu"]:
    cas.append({"genre": "conditions", "client": client, "resultat": resultat(conditions.conditions_client(con, client))})
cas.append({"genre": "conditions_toutes", "tableau": tableau(conditions.tableau(con, conditions.liste(con)))})

SORTIE.parent.mkdir(exist_ok=True)
with gzip.open(SORTIE, "wt", encoding="utf-8") as sortie:
    for c in cas:
        sortie.write(json.dumps(c, ensure_ascii=False) + "\n")
print(f"{len(cas)} cas écrits dans {SORTIE}")
