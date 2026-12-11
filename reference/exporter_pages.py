"""Exporte de la maquette les calculs des pages qui ne sont pas des outils de l'assistant, pour vérifier la version Rust.

    python reference/exporter_pages.py C:/dev/Shonin

Écrit `attendus/pages.jsonl.gz` : synthèse de l'équipe, incidents ouverts, concurrence et conditions d'un client,
pour plusieurs filtres ; liste du catalogue et page de chaque produit (fiche, arguments, ventes). « Aujourd'hui » vaut le 08/12/2026.
"""

import gzip
import json

import exporter
from exporter import AUJOURDHUI, Connexion, analyses, base, catalogue, conditions, resultat, suivi, tableau, valeur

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


def page_produit(produit):
    """Comme la page d'un produit : fiche, arguments, ventes des 12 derniers mois."""
    i, k = catalogue.infos_produit(con, produit), catalogue.chiffres(con, produit)
    champs = ["famille", "conditionnement", "reference", "prix", "plancher", "rupture", "presentation", "origine", "conservation",
              "allergenes", "labels", "caracteristiques"]
    return {"au_catalogue": i["au_catalogue"], "fiche": {c: valeur(i[c]) for c in champs},
            "arguments": [valeur(list(l)) for l in catalogue.arguments(con, produit).itertuples(index=False, name=None)],
            "ventes": {"debut": valeur(k["periode"].debut), "fin": valeur(k["periode"].fin), "lignes": valeur(k["lignes"]),
                       "ca": valeur(k["ca"]), "evolution": valeur(k["evolution"]), "clients": valeur(k["clients"]),
                       "quantite": valeur(k["quantite"]), "remise": valeur(k["remise"]), "taux_marge": valeur(k["taux_marge"])}}


# Bilan des opérations : celles des données fictives, puis des cas limites.
OPERATIONS = suivi.liste_operations(con) + [
    {"id": 0, "libelle": "Sans produits", "debut": dt.date(2026, 10, 1), "fin": dt.date(2026, 10, 15), "familles": [], "produits": []},
    {"id": 0, "libelle": "Après la base", "debut": dt.date(2027, 1, 1), "fin": dt.date(2027, 1, 31), "familles": ["Boissons"], "produits": []},
    {"id": 0, "libelle": "Trop tôt", "debut": dt.date(2023, 1, 5), "fin": dt.date(2023, 1, 20), "familles": ["Boissons"], "produits": []},
    {"id": 0, "libelle": "En cours", "debut": dt.date(2026, 11, 25), "fin": dt.date(2026, 12, 20), "familles": [],
     "produits": ["Café en grains 1 kg", "Thé vert bio"]},
    {"id": 0, "libelle": "Famille et produit", "debut": dt.date(2026, 6, 1), "fin": dt.date(2026, 6, 30), "familles": ["Surgelés"],
     "produits": ["Beurre doux 5 kg"]},
]
for o in OPERATIONS:
    cas.append({"genre": "operation", "operation": {k: valeur(v) for k, v in o.items()}, "resultat": resultat(suivi.bilan_operation(con, o))})

# Catalogue : la liste pour plusieurs filtres, puis sur une base modifiée (un produit sans fiche, un autre sans présentation).
for nom in ("tous", "produit", "Claire Morel"):
    cas.append({"genre": "catalogue", "filtre": nom, "tableau": tableau(catalogue.liste(con, FILTRES[nom]))})
for produit in catalogue.noms_produits(con) + ["Produit inconnu"]:
    cas.append({"genre": "produit", "produit": produit, "page": page_produit(produit)})
MODIFICATIONS = ["DELETE FROM catalogue WHERE produit = (SELECT min(produit) FROM catalogue)",
                 "UPDATE catalogue SET presentation = NULL WHERE produit = (SELECT max(produit) FROM catalogue)",
                 "UPDATE catalogue SET rupture = DATE '2027-01-15' WHERE produit = (SELECT max(produit) FROM catalogue)"]
for sql in MODIFICATIONS:
    con.execute(sql)
cas.append({"genre": "catalogue_modifie", "modifications": MODIFICATIONS, "tableau": tableau(catalogue.liste(con, FILTRES["tous"]))})
for produit in catalogue.noms_produits(con)[:3] + catalogue.noms_produits(con)[-2:]:
    cas.append({"genre": "produit_modifie", "produit": produit, "page": page_produit(produit)})

SORTIE.parent.mkdir(exist_ok=True)
with gzip.open(SORTIE, "wt", encoding="utf-8") as sortie:
    for c in cas:
        sortie.write(json.dumps(c, ensure_ascii=False) + "\n")
print(f"{len(cas)} cas écrits dans {SORTIE}")
