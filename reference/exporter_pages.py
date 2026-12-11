"""Exporte de la maquette les calculs des pages qui ne sont pas des outils de l'assistant, pour vérifier la version Rust.

    python reference/exporter_pages.py C:/dev/Shonin

Écrit `attendus/pages.jsonl.gz` : synthèse de l'équipe, incidents ouverts, concurrence et conditions d'un client,
pour plusieurs filtres ; liste du catalogue et page de chaque produit (fiche, arguments, ventes) ; bilan des opérations ;
tableau croisé et détail des lignes ; page des objectifs, avec le chiffre d'un an plus tôt et les périodes proposées à la saisie. « Aujourd'hui » vaut le 08/12/2026.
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


# Tableaux et exports : tableau croisé et détail des lignes, pour plusieurs filtres et réglages.
CROISES = [("client", "mois", "montant"), ("famille", "trimestre", "quantite"), ("ville", "annee", "montant"), ("produit", "famille", "montant"),
           ("groupement", "commercial", "quantite"), ("commercial", "client", "montant")]
for nom in ("tous", "Claire Morel", "trimestre", "2024", "vide"):
    for lignes_, colonnes_, mesure in CROISES:
        table = analyses.croise(con, FILTRES[nom], lignes_, colonnes_, mesure).reset_index()
        cas.append({"genre": "croise", "filtre": nom, "lignes": lignes_, "colonnes": colonnes_, "mesure": mesure, "tableau": tableau(table)})
LIGNES = [("ventes", False, None, ""), ("commandes", False, None, ""), ("commandes", True, None, ""), ("commandes", True, "À livrer", ""),
          ("commandes", True, "Livrée, à facturer", ""), ("commandes", False, "Facturée", ""), ("commandes", True, None, "1")]
for nom in ("tous", "Nantes", "trimestre", "vide"):
    for vue, toutes, etat_, numero in LIGNES:
        df = analyses.lignes(con, FILTRES[nom], vue, toutes_dates=toutes, etat=etat_, numero=numero)
        cas.append({"genre": "lignes", "filtre": nom, "vue": vue, "toutes_dates": toutes, "etat": etat_, "numero": numero, "tableau": tableau(df)})

# Objectifs : la page comme la maquette (groupes, sections, cartes), puis avec des objectifs de chaque mesure, portée et statut.
SECTIONS = (("Globaux", ()), ("Par commercial", ("commerciaux",)), ("Par famille", ("familles",)), ("Par produit", ("produits",)),
            ("Par type de client", ("types",)), ("Par groupement", ("groupements",)), ("Par ville", ("villes",)), ("Par client", ("clients",)))


def carte_objectif(o):
    """Ce que montre une carte d'objectif (`carte_objectif` de app.py), et ce qu'il faut pour le modifier."""
    texte = suivi.phrase(o)
    avant = suivi.un_an_avant(con, o)
    return {"id": o["id"], "libelle": o["libelle"], "statut": o["statut"], "mesure": suivi.MESURES[o["mesure"]],
            "perimetre": suivi.perimetre_objectif(o), "periode": analyses.periode_courte(o["debut"], o["fin"]),
            "progression": min(max(o["atteint"] / 100, 0.0), 1.0), "texte": texte[0].upper() + texte[1:] + ".",
            "projection": suivi.phrase_projection(o) or None,
            "un_an_avant": None if avant is None else suivi.forme(o["mesure"], avant),
            "saisie": {"id": o["id"], "libelle": o["libelle"], "debut": valeur(o["debut"]), "fin": valeur(o["fin"]), "mesure": o["mesure"],
                       "cible": o["cible"], **{c: list(o[c]) for c in suivi.PORTEES}}}


def page_objectifs(commercial=None):
    """Comme `page_objectifs` de app.py : en cours, à venir, terminés ; dans chacun, une section par portée."""
    tous = [suivi.avancement(con, o) for o in suivi.liste_objectifs(con)]
    if commercial:
        tous = [o for o in tous if not o["commerciaux"] or commercial in o["commerciaux"]]
    groupes = {"En cours": [o for o in tous if suivi.en_cours(con, o)], "À venir": [o for o in tous if o["statut"] == "À venir"]}
    groupes["Terminés"] = [o for o in tous if o not in groupes["En cours"] and o not in groupes["À venir"]]
    page = []
    for nom, objectifs in groupes.items():
        sections = []
        for section, colonnes in SECTIONS:
            retenus = [o for o in objectifs if next(((c,) for c in suivi.ORDRE_PORTEES if o[c]), ()) == colonnes]
            if retenus:
                sections.append({"section": section, "objectifs": [carte_objectif(o) for o in retenus]})
        page.append({"nom": nom, "nombre": len(objectifs), "sections": sections})
    return page


COMMERCIAL = next(c for c in analyses.commerciaux(con) if c != base.NON_ATTRIBUE)
for qui in (None, COMMERCIAL):
    cas.append({"genre": "objectifs", "commercial": qui, "page": page_objectifs(qui)})
VIDE = "[]::VARCHAR[]"
PORTEES_SQL = "types, familles, produits, villes, clients, groupements, commerciaux"


def objectif(libelle, debut, fin, mesure, cible, **portees):
    listes = ", ".join(portees.get(c, VIDE) for c in PORTEES_SQL.split(", "))
    return (f"INSERT INTO objectifs (libelle, debut, fin, mesure, cible, {PORTEES_SQL}) "
            f"VALUES ('{libelle.replace("'", "''")}', DATE '{debut}', DATE '{fin}', '{mesure}', {cible}, {listes})")


AJOUTS = [
    objectif("Visites du trimestre", "2026-10-01", "2026-12-31", "visites", 40, commerciaux=f"['{COMMERCIAL}']"),
    objectif("Visites de l'an prochain", "2027-01-01", "2027-12-31", "visites", 300),
    objectif("Clients surgelés", "2026-01-01", "2026-12-31", "clients", 30, familles="['Surgelés']"),
    objectif("Café de décembre", "2026-12-01", "2026-12-31", "quantite", 200, produits="['Café en grains 1 kg']"),
    objectif("CA 2027", "2027-01-01", "2027-12-31", "ca", 900000),
    objectif("Nantes 2025", "2025-01-01", "2025-12-31", "ca", 50000, villes="['Nantes']"),
    objectif("Novembre impossible", "2026-11-01", "2026-11-30", "ca", 10000000),
    objectif("Premier type", "2026-01-01", "2026-12-31", "ca", 100000, types="list_value((SELECT min(type) FROM clients))"),
    objectif("Premier groupement", "2026-07-01", "2026-12-31", "ca", 20000,
             groupements="list_value((SELECT min(groupement) FROM clients WHERE groupement <> ''))"),
    objectif("Premier client", "2026-01-01", "2026-12-31", "quantite", 50, clients="list_value((SELECT min(nom) FROM clients))"),
    objectif("Type et ville", "2026-01-01", "2026-12-31", "ca", 30000, types="list_value((SELECT min(type) FROM clients))",
             villes="['Nantes']"),
    objectif("Quatre familles", "2026-09-01", "2026-12-31", "ca", 120000, familles="['Boissons', 'Crèmerie', 'Épicerie', 'Surgelés']"),
]
for sql in AJOUTS:
    con.execute(sql)
for qui in (None, COMMERCIAL):
    cas.append({"genre": "objectifs_ajoutes", "ajouts": AJOUTS, "commercial": qui, "page": page_objectifs(qui)})

# Périodes proposées à la saisie d'un objectif : année, trimestre et mois en cours, et les suivants.
# `app.py` lance les écrans à l'import : on n'en prend que cette fonction.
import ast  # noqa: E402

source = (exporter.MAQUETTE / "app" / "app.py").read_text(encoding="utf-8")
fonction = next(n for n in ast.parse(source).body if isinstance(n, ast.FunctionDef) and n.name == "periodes_objectif")
espace = {"date": dt.date, "timedelta": dt.timedelta}
exec(compile(ast.Module([fonction], []), "app.py", "exec"), espace)
for ref in (AUJOURDHUI, dt.date(2026, 1, 15), dt.date(2026, 11, 30), dt.date(2027, 3, 31), dt.date(2024, 2, 29)):
    cas.append({"genre": "periodes_objectif", "reference": valeur(ref),
                "periodes": [[nom, valeur(d), valeur(f)] for nom, (d, f) in espace["periodes_objectif"](ref).items()]})

SORTIE.parent.mkdir(exist_ok=True)
with gzip.open(SORTIE, "wt", encoding="utf-8") as sortie:
    for c in cas:
        sortie.write(json.dumps(c, ensure_ascii=False) + "\n")
print(f"{len(cas)} cas écrits dans {SORTIE}")
