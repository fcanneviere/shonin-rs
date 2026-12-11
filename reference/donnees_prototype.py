"""Données du prototype d'interface, tirées de la maquette : mêmes clients, mêmes chiffres.

    python reference/donnees_prototype.py C:/dev/Shonin

Écrit `app/src/lib/donnees.json`. Le prototype les affiche telles quelles : il ne calcule rien.
Trois visites sont ajoutées le 08/12/2026 pour montrer une journée type : elles n'existent que dans le prototype.
"""

import json

import exporter
from exporter import AUJOURDHUI, Connexion, analyses, base, catalogue, competences, suivi, valeur

dt = exporter.dt
SORTIE = exporter.ICI.parent / "app" / "src" / "lib" / "donnees.json"
MOI = "Claire Morel"
JOURNEE = [  # visites du jour, pour le prototype seulement
    ("Boulangerie des Halles", "09:00", "Visite"),
    ("Boulangerie du Marché", "10:45", "Visite"),
    ("Restaurant La Marmite", "14:30", "Visite"),
]


def propre(v):
    """Dates sans heure ; pas de « NaT »."""
    if v == "NaT":
        return None
    if isinstance(v, str) and v.endswith("T00:00:00"):
        return v[:10]
    return v


def lignes(df):
    return [{str(k): propre(valeur(v)) for k, v in ligne.items()} for ligne in df.to_dict("records")]


def requete(con, sql, *params):
    return lignes(con.execute(sql, list(params)).df())


brute = base.ouvrir(":memory:")
brute.execute("SET threads = 1")
con = Connexion(brute)
base.charger_demo(con, AUJOURDHUI)
for client, heure, genre in JOURNEE:
    base.enregistrer(con, "visites", {"client": client, "date_visite": AUJOURDHUI, "type": genre, "commercial": MOI,
                                      "contact": None, "compte_rendu": None, "action": None, "echeance": None,
                                      "action_faite": False})

annee = analyses.Filtre(dt.date(2026, 1, 1), AUJOURDHUI)
douze = analyses.Filtre(AUJOURDHUI - dt.timedelta(days=364), AUJOURDHUI)


def tableau(r):
    return lignes(r.tableau) if r.tableau is not None and not r.tableau.empty else []


segments = {x["Client"]: x for x in tableau(competences.segments_clients(con, douze))}
risques = {x["Client"]: x for x in tableau(competences.clients_a_risque(con, douze))}
impayes = {x["Client"]: x for x in tableau(suivi.impayes(con, douze))}
ventes = {x["client"]: x for x in requete(con, f"""
    SELECT client,
           sum(montant) FILTER (date_vente > DATE '{AUJOURDHUI}' - INTERVAL 365 DAY)::DOUBLE AS ca12,
           sum(montant) FILTER (date_vente <= DATE '{AUJOURDHUI}' - INTERVAL 365 DAY AND date_vente > DATE '{AUJOURDHUI}' - INTERVAL 730 DAY)::DOUBLE AS ca12_avant
    FROM ventes GROUP BY client""")}

clients = []
for fiche in requete(con, "SELECT c.* REPLACE (n.nom AS nom) FROM (SELECT client AS nom FROM lignes UNION SELECT nom FROM clients) n LEFT JOIN clients c ON c.nom = n.nom ORDER BY n.nom"):
    nom = fiche["nom"]
    s, r, i, v = segments.get(nom, {}), risques.get(nom, {}), impayes.get(nom, {}), ventes.get(nom, {})
    clients.append({
        **fiche,
        "prospect": nom not in ventes,
        "segment": s.get("Segment"), "a_faire": s.get("À faire"), "derniere_commande": s.get("Dernière commande"),
        "jours_sans_commande": s.get("Jours sans commande"), "commandes12": s.get("Commandes sur 12 mois"),
        "ca12": v.get("ca12") or 0, "ca12_avant": v.get("ca12_avant") or 0,
        "risque": r.get("Risque"), "signaux": r.get("Signaux"), "ca_en_jeu": r.get("CA annuel en jeu"),
        "encours": i.get("Encours"), "echu": i.get("Échu"), "retard": i.get("Retard (jours)"), "depassement": i.get("Dépassement"),
    })

preparations = {}
for c in clients:
    r = competences.preparer_visite(con, analyses.Filtre(annee.debut, annee.fin, client=(c["nom"],)))
    preparations[c["nom"]] = {"titre": r.titre, "texte": r.texte, "produits": tableau(r)}

visites = requete(con, "SELECT * FROM visites ORDER BY date_visite, id")
heures = {client: heure for client, heure, _ in JOURNEE}
for v in visites:  # heure des visites du prototype
    if v["date_visite"] == AUJOURDHUI.isoformat() and v["client"] in heures:
        v["heure"] = heures[v["client"]]

produits = requete(con, f"""
    SELECT c.*, v.ca12, v.clients12 FROM catalogue c LEFT JOIN (
        SELECT produit, sum(montant)::DOUBLE AS ca12, count(DISTINCT client) AS clients12 FROM ventes
        WHERE date_vente > DATE '{AUJOURDHUI}' - INTERVAL 365 DAY GROUP BY produit) v USING (produit)
    ORDER BY famille, produit""")

# Commandes des deux dernières années, avec leurs lignes (produit, quantité, tarif, remise, montant).
commandes = []
for cmd in requete(con, f"""
        SELECT client, commande AS numero, min(coalesce(date_commande, date_facture))::DATE AS commande_le,
               max(date_livraison)::DATE AS livree_le, max(date_facture)::DATE AS facturee_le,
               bool_or(date_facture IS NULL) AS a_facturer, bool_or(date_livraison IS NULL AND date_facture IS NULL) AS a_livrer,
               sum(montant)::DOUBLE AS montant,
               list([produit, quantite::VARCHAR, tarif::VARCHAR, remise::VARCHAR, montant::VARCHAR] ORDER BY produit) AS lignes
        FROM commandes WHERE date_vente > DATE '{AUJOURDHUI}' - INTERVAL 730 DAY
        GROUP BY client, commande ORDER BY client, commande_le DESC"""):
    cmd["lignes"] = [[l[0], *(float(v) if v is not None else None for v in l[1:])] for l in cmd["lignes"]]
    commandes.append(cmd)

ca = analyses.chiffre_affaires(con, annee)
donnees = {
    "aujourdhui": AUJOURDHUI.isoformat(),
    "moi": MOI,
    "commerciaux": [x[0] for x in con.execute("SELECT DISTINCT commercial FROM clients WHERE commercial IS NOT NULL ORDER BY 1").fetchall()],
    "clients": clients,
    "preparations": preparations,
    "visites": visites,
    "contacts": requete(con, "SELECT * FROM contacts ORDER BY client, rang"),
    "concurrence": requete(con, "SELECT * FROM concurrence ORDER BY client, rang"),
    "incidents": requete(con, "SELECT * FROM incidents ORDER BY date_incident DESC"),
    "factures": requete(con, "SELECT * FROM factures ORDER BY echeance"),
    "produits": produits,
    "arguments": requete(con, "SELECT * FROM arguments ORDER BY produit, rang"),
    "operations": requete(con, "SELECT * FROM operations ORDER BY debut DESC"),
    "conditions": requete(con, "SELECT * FROM conditions ORDER BY libelle"),
    "objectifs": tableau(suivi.suivi_objectifs(con, annee)),
    "prospects": tableau(suivi.prospects(con, annee)),
    "ca_mois": requete(con, """
        SELECT month(date_vente) AS mois,
               sum(montant) FILTER (year(date_vente) = 2026)::DOUBLE AS ca,
               sum(montant) FILTER (year(date_vente) = 2025)::DOUBLE AS ca_avant
        FROM ventes WHERE year(date_vente) IN (2025, 2026) GROUP BY 1 ORDER BY 1"""),
    "ventes_mois": requete(con, """
        SELECT client, year(date_vente) AS annee, month(date_vente) AS mois, sum(montant)::DOUBLE AS ca,
               sum(montant) FILTER (cout_revient IS NOT NULL)::DOUBLE AS ca_cout,
               sum(montant - cout_revient)::DOUBLE AS marge
        FROM ventes WHERE year(date_vente) IN (2025, 2026) GROUP BY ALL ORDER BY ALL"""),
    "ventes_produits": requete(con, f"""
        SELECT client, produit, famille,
               sum(montant) FILTER (date_vente > DATE '{AUJOURDHUI}' - INTERVAL 365 DAY)::DOUBLE AS ca12,
               sum(montant) FILTER (date_vente <= DATE '{AUJOURDHUI}' - INTERVAL 365 DAY
                                    AND date_vente > DATE '{AUJOURDHUI}' - INTERVAL 730 DAY)::DOUBLE AS ca12_avant,
               max(date_vente)::DATE AS derniere
        FROM ventes GROUP BY ALL ORDER BY ALL"""),
    "commandes": commandes,
    "carnet": requete(con, "SELECT client, sum(montant)::DOUBLE AS montant FROM lignes WHERE date_facture IS NULL GROUP BY ALL"),
    "chiffre_affaires": {"titre": ca.titre, "texte": ca.texte},
    "segments_resume": competences.segments_clients(con, douze).texte,
    "risques_resume": competences.clients_a_risque(con, douze).texte,
}
SORTIE.parent.mkdir(parents=True, exist_ok=True)
SORTIE.write_text(json.dumps(donnees, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
print(SORTIE, round(SORTIE.stat().st_size / 1024), "Ko,", len(clients), "clients")
