"""Exporte de la maquette les tournées attendues, pour vérifier `calculs::tournee`.

    python reference/exporter_tournee.py C:/dev/Shonin

Écrit `attendus/tournee.jsonl.gz` : clients proposés pour plusieurs filtres et jours, tournées calculées
(avec et sans point de départ, avec et sans retour), clients sur le chemin, fichiers agenda, et positions lues.
« Aujourd'hui » vaut le 08/12/2026 ; l'heure de création des fichiers agenda, 07:00 ce jour-là.
"""

import gzip
import json

import exporter
from exporter import AUJOURDHUI, Connexion, analyses, base, tableau, tournee, valeur

dt = exporter.dt
SORTIE = exporter.ICI / "attendus" / "tournee.jsonl.gz"
CREE = dt.datetime(2026, 12, 8, 7, 0, 0)


class Maintenant(dt.datetime):
    @classmethod
    def now(cls, tz=None):
        return cls(CREE.year, CREE.month, CREE.day, CREE.hour, CREE.minute, CREE.second)


tournee.datetime = Maintenant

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
}
JOURS = [AUJOURDHUI + dt.timedelta(days=n) for n in (0, 1, 2, 7)]
DEPARTS = [None, (47.2184, -1.5536)]
POSITIONS = ["47.2184, -1.5536", "47,2184 ; -1,5536", "47.2184", "91, 3", "-33.9, 151.2", "", "lat 45.5 lon -0.5", "45, 2, 3"]

cas = []
listes = []
for nom, f in FILTRES.items():
    for jour in JOURS:
        s = tournee.suggestions(con, f, jour)
        cas.append({"genre": "suggestions", "filtre": nom, "jour": jour.isoformat(), "tableau": tableau(s)})
        if jour == AUJOURDHUI:
            listes.append((nom, list(s["Client"].head(6))))
tous = analyses.noms_clients(con)
listes += [("tous", tous), ("tous", ["Client inconnu", tous[0], tous[0]]), ("tous", [])]

for nom, choisis in listes:
    for depart in DEPARTS:
        for retour in (True, False):
            debut = dt.datetime(2026, 12, 9, 8, 30)
            etapes, sans, total = tournee.calculer(con, choisis, depart, debut, retour and depart is not None)
            chemin = tournee.sur_le_chemin(con, FILTRES[nom], etapes, choisis)
            cas.append({
                "genre": "tournee", "filtre": nom, "clients": choisis, "depart": valeur(depart), "retour": retour and depart is not None,
                "debut": debut.isoformat(), "etapes": tableau(etapes), "sans": sans, "total": valeur(total),
                "chemin": tableau(chemin), "agenda": tournee.agenda(con, etapes).decode() if not etapes.empty else None,
            })

for texte in POSITIONS:
    cas.append({"genre": "position", "texte": texte, "position": valeur(base.lire_position(texte))})

SORTIE.parent.mkdir(exist_ok=True)
with gzip.open(SORTIE, "wt", encoding="utf-8") as sortie:
    for c in cas:
        sortie.write(json.dumps(c, ensure_ascii=False) + "\n")
print(f"{len(cas)} cas écrits dans {SORTIE}")
