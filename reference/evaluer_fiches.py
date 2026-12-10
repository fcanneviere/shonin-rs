"""Évaluation de la maquette avec des fiches déjà rendues par un moteur : celui de la maquette ou celui de Rust.

    python reference/evaluer_fiches.py C:/dev/Shonin fiches.jsonl

`fiches.jsonl` : une ligne {"question": …, "fiche": …} par question qui passe par le modèle.
Le modèle ne reçoit que la question : sa fiche ne dépend de rien d'autre, elle peut être calculée à l'avance.
Mêmes séries et même jugement que `tests/evaluer_assistant.py` de la maquette ; « aujourd'hui » est fixé comme dans `exporter.py`.
"""

import json
import sys

import exporter  # fixe la date du jour et rend la maquette importable
from exporter import AUJOURDHUI, Connexion, analyses, assistant, base, evaluation, libres, traduction

fiches = {}
for ligne in open(sys.argv[2], encoding="utf-8"):
    x = json.loads(ligne)
    fiches[x["question"]] = x["fiche"]


def traduire(question, delai=0):
    if question not in fiches or fiches[question] is None:
        raise OSError(f"pas de fiche pour : {question}")
    return fiches[question]


traduction.traduire = traduire
brute = base.ouvrir(":memory:")
brute.execute("SET threads = 1")
con = Connexion(brute)
base.charger_demo(con, AUJOURDHUI)
filtre = analyses.Filtre(exporter.dt.date(2026, 1, 1), AUJOURDHUI)

anciennes = [(q, {x}, d[0] if d else {}) for q, x, *d in
             evaluation.REGLAGE + evaluation.ANCIEN_CONTROLE + evaluation.PIEGES + evaluation.CONTROLE]
total = dict.fromkeys(("juste", "confirmer", "prudent", "contresens", "FAUX"), 0)
for nom, questions in (("Libres, réglage", libres.REGLAGE), ("Libres, ancien contrôle", libres.ANCIEN_CONTROLE),
                       ("Libres, contrôle 1.9", libres.CONTROLE_1_9), ("Libres, contrôle 1.15", libres.CONTROLE_1_15),
                       ("Anciennes questions", anciennes), ("Libres, CONTROLE", libres.CONTROLE)):
    bilan = dict.fromkeys(total, 0)
    for question, permis, details in questions:
        try:
            r = assistant.repondre(con, question, filtre)
            issue = evaluation.juger(con, r, permis or {None}, details)
        except assistant.AssistantIndisponible:
            issue, r = "prudent", None
        bilan[issue] += 1
        if issue in ("contresens", "FAUX"):
            print(f"  {issue:11}{question} → {r.source or r.texte[:100]} | {fiches.get(question)}")
    for k in total:
        total[k] += bilan[k]
    print(f"{nom} ({len(questions)}) : {bilan}\n")
print("TOTAL :", total)
