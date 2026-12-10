"""Réponses de la maquette aux questions qui passent par le modèle, avec les fiches qu'il a rendues.

    python reference/exporter_modele.py C:/dev/Shonin

Le modèle ne reçoit que la question : ses fiches (`modele/fiches.jsonl.gz`) sont rejouées telles quelles.
Écrit `attendus/questions_modele.jsonl.gz` : pour chaque question, la fiche et la réponse de la maquette
(texte, outil proposé, options, ligne « Calcul », propositions). La version Rust doit rendre la même réponse
avec la même fiche : c'est le contrôle de la fiche (`assistant.demande_traduite`) qui est vérifié.
"""

import gzip
import json

import exporter  # fixe la date du jour et rend la maquette importable
from exporter import AUJOURDHUI, ICI, Connexion, analyses, assistant, base, ecrire, reponse, traduction, valeur

fiches = {}
with gzip.open(ICI / "modele" / "fiches.jsonl.gz", "rt", encoding="utf-8") as f:
    for ligne in f:
        x = json.loads(ligne)
        if not x.get("entete"):
            fiches[x["question"]] = x["fiche"]


def traduire(question, delai=0):
    if fiches.get(question) is None:
        raise OSError(f"pas de fiche pour : {question}")
    return fiches[question]


def cas(con):
    filtre = analyses.Filtre(exporter.dt.date(2026, 1, 1), AUJOURDHUI)
    for question, fiche in fiches.items():
        c = {"question": question, "fiche": valeur(fiche)}
        try:
            c["reponse"] = reponse(assistant.repondre(con, question, filtre))
        except assistant.AssistantIndisponible as e:
            c["reponse"] = {"chemin": "indisponible", "erreur": str(e)}
        yield c


if __name__ == "__main__":
    traduction.traduire = traduire
    brute = base.ouvrir(":memory:")
    brute.execute("SET threads = 1")
    con = Connexion(brute)
    base.charger_demo(con, AUJOURDHUI)
    print("questions du modèle :", ecrire(ICI / "attendus" / "questions_modele.jsonl.gz", cas(con)), "cas")
