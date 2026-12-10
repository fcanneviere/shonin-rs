"""Fiches rendues par le vrai modèle dans la maquette : la référence du moteur d'inférence Rust.

À lancer dans le conteneur de la maquette, qui fait tourner llama-server (voir `README.md`).
Lit sur l'entrée une liste JSON de questions, écrit une ligne JSON par question :
- `prompt` : le texte exact envoyé au modèle, mise en forme du modèle comprise (`/apply-template`) ;
- `jetons` : leur nombre, et l'empreinte de la liste des identifiants (`/tokenize`) ;
- `fiche` : la fiche rendue, température 0 ; `duree` : secondes.
La première ligne (`"entete": true`) donne la consigne, le format imposé et les jetons communs à toutes les questions.
"""

import hashlib
import json
import sys
import time
import urllib.request

sys.path.insert(0, "/srv/app")
import traduction  # noqa: E402

URL = traduction.URL


def appel(chemin: str, corps: dict) -> dict:
    requete = urllib.request.Request(f"{URL}{chemin}", json.dumps(corps).encode(), {"Content-Type": "application/json"})
    with urllib.request.urlopen(requete, timeout=900) as r:
        return json.load(r)


def messages(question: str) -> list:
    return [{"role": "system", "content": traduction.CONSIGNE}, {"role": "user", "content": f"Question : {question[:500]}\nFiche :"}]


def prompt(question: str) -> str:
    return appel("/apply-template", {"messages": messages(question), "chat_template_kwargs": {"enable_thinking": False}})["prompt"]


def jetons(texte: str) -> list[int]:
    return appel("/tokenize", {"content": texte, "add_special": True, "parse_special": True})["tokens"]


def empreinte(ids: list[int]) -> str:
    return hashlib.sha256(",".join(map(str, ids)).encode()).hexdigest()


if __name__ == "__main__":
    questions = json.load(sys.stdin)
    traduction.traduire("Bonjour", delai=900)  # le modèle a lu sa consigne
    a, b = prompt("AAAA"), prompt("BBBB")
    commun = a[:next(i for i, (x, y) in enumerate(zip(a, b)) if x != y)]
    print(json.dumps({"entete": True, "consigne": traduction.CONSIGNE, "format": traduction.FORMAT,
                      "debut_commun": commun, "jetons_communs": jetons(commun)}, ensure_ascii=False), flush=True)
    for question in questions:
        texte = prompt(question)
        ids = jetons(texte)
        depart = time.monotonic()
        try:
            fiche, erreur = traduction.traduire(question), None
        except (OSError, ValueError, KeyError) as e:
            fiche, erreur = None, f"{type(e).__name__}: {e}"
        print(json.dumps({"question": question, "prompt": texte, "nb_jetons": len(ids), "empreinte_jetons": empreinte(ids),
                          "fiche": fiche, "erreur": erreur, "duree": round(time.monotonic() - depart, 2)},
                         ensure_ascii=False, sort_keys=True), flush=True)
