"""Exporte de la maquette Python les résultats attendus, pour vérifier la version Rust.

À lancer avec le Python de la maquette :
    python reference/exporter.py C:/dev/Shonin

Produit, dans `reference/` :
- `base/` : la base de démonstration (schéma et données au format Parquet), figée au 08/12/2026 ;
- `attendus/outils.jsonl.gz` : chaque analyse lancée sur une grille de filtres et d'options ;
- `attendus/questions.jsonl.gz` : chaque question de l'évaluation, passée par les règles seules (sans modèle).

« Aujourd'hui » est fixé au 08/12/2026 partout, en Python comme en SQL : sans cela, les résultats changeraient chaque jour.
"""

import datetime as dt
import gzip
import io
import inspect
import json
import math
import shutil
import sys
from decimal import Decimal
from pathlib import Path
from types import SimpleNamespace

AUJOURDHUI = dt.date(2026, 12, 8)
ICI = Path(__file__).resolve().parent
MAQUETTE = Path(sys.argv[1] if len(sys.argv) > 1 else "C:/dev/Shonin").resolve()
sys.path.insert(0, str(MAQUETTE / "app"))
sys.path.insert(0, str(MAQUETTE / "tests"))


class Jour(dt.date):
    """`date` dont le jour est fixé."""

    @classmethod
    def today(cls):
        return cls(AUJOURDHUI.year, AUJOURDHUI.month, AUJOURDHUI.day)


import analyses  # noqa: E402
import assistant  # noqa: E402
import base  # noqa: E402
import catalogue  # noqa: E402
import competences  # noqa: E402
import comprehension  # noqa: E402
import conditions  # noqa: E402
import demo  # noqa: E402
import suivi  # noqa: E402
import tournee  # noqa: E402
import traduction  # noqa: E402

for module in (analyses, assistant, base, catalogue, competences, comprehension, conditions, demo, suivi, tournee):
    if getattr(module, "date", None) is dt.date:
        module.date = Jour

import evaluer_assistant as evaluation  # noqa: E402
import questions_libres as libres  # noqa: E402
from outils import OUTILS, hors_contrat  # noqa: E402


class Connexion:
    """Connexion DuckDB dont `current_date` vaut AUJOURDHUI."""

    def __init__(self, con):
        self._con = con

    def execute(self, sql, *args, **kwargs):
        return self._con.execute(sql.replace("current_date", f"DATE '{AUJOURDHUI}'"), *args, **kwargs)

    def cursor(self):
        return Connexion(self._con.cursor())

    def __getattr__(self, nom):
        return getattr(self._con, nom)


# --- Mise en JSON -------------------------------------------------------------


def valeur(x):
    """Une valeur Python, pandas ou numpy, en JSON stable."""
    if x is None:
        return None
    if isinstance(x, (str, bool)):
        return x
    if isinstance(x, (dt.datetime,)):
        return x.isoformat()
    if isinstance(x, dt.date):
        return x.isoformat()
    if isinstance(x, Decimal):
        return float(x)
    if isinstance(x, (int, float)):
        return None if isinstance(x, float) and math.isnan(x) else x
    if hasattr(x, "isoformat"):  # pd.Timestamp
        return None if str(x) == "NaT" else (x.date().isoformat() if x == x.normalize() else x.isoformat())
    if getattr(x, "ndim", 0) > 0:  # tableau numpy dans une cellule
        return valeur(x.tolist())
    if hasattr(x, "item"):  # numpy
        return valeur(x.item())
    if isinstance(x, dict):
        return {str(k): valeur(v) for k, v in x.items()}
    if isinstance(x, (list, tuple, set, frozenset)):
        return [valeur(v) for v in (sorted(x, key=str) if isinstance(x, (set, frozenset)) else x)]
    if hasattr(x, "tolist"):  # tableau numpy dans une cellule
        return valeur(x.tolist())
    if x is getattr(__import__("pandas"), "NA", object()):
        return None
    if hasattr(x, "__dataclass_fields__"):
        return {k: valeur(getattr(x, k)) for k in x.__dataclass_fields__}
    return repr(x)


def tableau(df):
    if df is None or df.empty and len(df.columns) == 0:
        return None
    return {
        "colonnes": [str(c) for c in df.columns],
        "types": [str(t) for t in df.dtypes],
        "index": None if df.index.equals(__import__("pandas").RangeIndex(len(df))) else [valeur(i) for i in df.index],
        "lignes": [[valeur(v) for v in ligne] for ligne in df.itertuples(index=False, name=None)],
    }


def resultat(r):
    if r is None:
        return None
    return {"titre": r.titre, "texte": r.texte, "tableau": tableau(r.tableau), "graphique": valeur(r.graphique)}


def reponse(r):
    return {
        "chemin": r.chemin, "texte": r.texte, "outil": r.outil, "filtre": valeur(r.filtre), "options": valeur(r.options),
        "source": r.source, "traduite": r.traduite, "resultat": resultat(r.resultat),
        "choix": [{"libelle": l, "precisions": valeur(p)} for l, p in r.choix],
        "propositions": [{"libelle": l, "outil": o, "filtre": valeur(f), "options": valeur(opt)} for l, o, f, opt in r.propositions],
    }


# --- Grille des outils ---------------------------------------------------------


def contextes(con):
    """Éléments cités possibles. Les noms viennent de la base de démonstration."""
    groupement = next(g for g in analyses.groupements(con) if g != base.INDEPENDANTS)
    commercial = next(c for c in analyses.commerciaux(con) if c != base.NON_ATTRIBUE)
    return {
        "tout": {},
        "client": {"client": ("Boulangerie Moreau",)},
        "deux_clients": {"client": ("Boulangerie Moreau", "Restaurant La Marmite")},
        "produit": {"produit": ("Comté 12 mois",)},
        "famille": {"famille": ("Surgelés",)},
        "ville": {"ville": ("Nantes",)},
        "groupement": {"groupement": (groupement,)},
        "commercial": {"commercial": (commercial,)},
    }


PERIODES = {"annee_en_cours": (dt.date(2026, 1, 1), AUJOURDHUI), "annee_2025": (dt.date(2025, 1, 1), dt.date(2025, 12, 31))}


def variantes(nom):
    """Jeux d'options selon ce que la fonction de l'outil accepte."""
    fonction = next(getattr(m, nom) for m in (competences, suivi, catalogue, analyses) if hasattr(m, nom))
    accepte = set(inspect.signature(fonction).parameters)
    liste = [{}]
    if "ordre" in accepte:
        liste.append({"ordre": "moins"})
    if "limite" in accepte:
        liste.append({"limite": 3})
    if "dimension" in accepte:
        liste += [{"dimension": d} for d in analyses.AXES]
    if "jours" in accepte:
        liste.append({"jours": 30})
    if "explicite" in accepte:
        liste.append({"explicite": True})
    if "etat" in accepte:
        liste += [{"etat": e} for e in analyses.ETATS]
    if "periodes" in accepte:
        liste.append({"periodes": [(dt.date(2025, 1, 1), dt.date(2025, 6, 30)), (dt.date(2026, 1, 1), dt.date(2026, 6, 30))]})
    if "mesure" in accepte:
        liste.append({"mesure": "Quantité"})
    return liste


def grille(con):
    for nom in OUTILS:
        for contexte, cite in contextes(con).items():
            for periode, (debut, fin) in PERIODES.items():
                d = SimpleNamespace(client=cite.get("client", ()), produit=cite.get("produit", ()), famille=cite.get("famille", ()),
                                    ville=cite.get("ville", ()), groupement=cite.get("groupement", ()),
                                    commercial=cite.get("commercial", ()), periodes=[(debut, fin)] if periode != "annee_en_cours" else [])
                if hors_contrat(nom, d):
                    continue
                for options in variantes(nom):
                    filtre = analyses.Filtre(debut, fin, **cite)
                    cas = {"outil": nom, "contexte": contexte, "periode": periode, "filtre": valeur(filtre), "options": valeur(options)}
                    try:
                        cas["reponse"] = reponse(assistant.lancer(con, nom, filtre, dict(options)))
                    except Exception as e:  # une erreur est aussi un comportement à reproduire, ou à corriger exprès
                        cas["erreur"] = f"{type(e).__name__}: {e}"
                    yield cas


# --- Questions de l'évaluation ----------------------------------------------------


def sans_modele(question, delai=0):
    raise OSError("modèle non appelé : l'export ne mesure que les règles")


def questions(con):
    filtre = analyses.Filtre(dt.date(2026, 1, 1), AUJOURDHUI)
    anciennes = [(q, {x}, d[0] if d else {}) for q, x, *d in
                 evaluation.REGLAGE + evaluation.ANCIEN_CONTROLE + evaluation.PIEGES + evaluation.CONTROLE]
    series = (("libres_reglage", libres.REGLAGE), ("libres_ancien_controle", libres.ANCIEN_CONTROLE),
              ("libres_controle_1_9", libres.CONTROLE_1_9), ("libres_controle_1_15", libres.CONTROLE_1_15),
              ("anciennes", anciennes), ("libres_controle", libres.CONTROLE))
    for serie, liste in series:
        for question, permis, details in liste:
            cas = {"serie": serie, "question": question, "permis": valeur(permis), "details": valeur(details)}
            try:
                cas["reponse"] = reponse(assistant.repondre(con, question, filtre))
            except assistant.AssistantIndisponible:
                cas["reponse"] = {"chemin": "modèle requis"}
            except Exception as e:
                cas["erreur"] = f"{type(e).__name__}: {e}"
            yield cas


def ecrire(chemin: Path, cas) -> int:
    n = 0
    # Compressé, sans date dans l'en-tête : deux exports identiques donnent le même fichier.
    with gzip.GzipFile(chemin, "wb", mtime=0) as brut, io.TextIOWrapper(brut, encoding="utf-8", newline="\n") as f:
        for c in cas:
            f.write(json.dumps(c, ensure_ascii=False, sort_keys=True) + "\n")
            n += 1
    return n


if __name__ == "__main__":
    traduction.traduire = sans_modele
    brute = base.ouvrir(":memory:")
    # Un seul fil de calcul : l'ordre des additions est fixe, deux exports sont identiques à la dernière décimale.
    # Ailleurs, les sommes peuvent différer vers la 15e décimale : la comparaison avec Rust a une tolérance.
    brute.execute("SET threads = 1")
    con = Connexion(brute)
    base.charger_demo(con, AUJOURDHUI)

    dossier = ICI / "base"
    shutil.rmtree(dossier, ignore_errors=True)
    brute.execute(f"EXPORT DATABASE '{dossier.as_posix()}' (FORMAT parquet)")
    # Chemins relatifs dans load.sql : l'export ne dépend pas du dossier où il a été fait.
    load = dossier / "load.sql"
    load.write_text(load.read_text(encoding="utf-8").replace(f"{dossier.as_posix()}/", ""), encoding="utf-8", newline="\n")

    attendus = ICI / "attendus"
    attendus.mkdir(exist_ok=True)
    print("outils :", ecrire(attendus / "outils.jsonl.gz", grille(con)), "cas")
    print("questions :", ecrire(attendus / "questions.jsonl.gz", questions(con)), "cas")
