"""Exporte de la maquette l'import des commandes, pour vérifier le crate `import`.

    python reference/exporter_import.py C:/dev/Shonin

Écrit `attendus/import/` : des fichiers de commandes volontairement mal tenus (CSV et Excel), et `import.jsonl.gz` :
pour chaque fichier, les colonnes reconnues, les lignes prêtes à importer, les lignes rejetées, les remises incohérentes,
les modes d'import possibles et le nombre de lignes remplacées dans la base de démonstration, puis dans une base réelle.
« Aujourd'hui » vaut le 08/12/2026.
"""

import gzip
import json

import openpyxl

import exporter
from exporter import AUJOURDHUI, Connexion, base, tableau, valeur

dt = exporter.dt
DOSSIER = exporter.ICI / "attendus" / "import"
SORTIE = DOSSIER / "import.jsonl.gz"

FICHIERS = {
    # Séparateur « ; », nombres à la française, dates jj/mm/aaaa, avoir en « 12,50- », remise avec %.
    "ventes.csv": (
        "N° commande;Date facture;Client;Ville;Article;Famille;Qté;Prix tarif;Remise;Montant HT\n"
        "C001;03/11/2026;Boulangerie Durand;Nantes;Farine T55;Épicerie;10;12,50;10 %;112,50\n"
        "C001;03/11/2026;Boulangerie  Durand ;Nantes;Levure;Épicerie;2;4,00;;8,00\n"
        "C002;15/11/2026;Café du Port;Saint-Nazaire;Café grains;Boissons;5;20;5%;95\n"
        "C003;20/11/2026;Café du Port;Saint-Nazaire;Café grains;Boissons;1;20;;20,00-\n"
        "C004;31/02/2026;Hôtel Rive;Nantes;Sucre;Épicerie;3;2;;6\n"
        "C005;00/00/0000;Hôtel Rive;Nantes;Sucre;Épicerie;3;2;;6\n"
        "C006;01/12/2026;;Nantes;Sucre;Épicerie;3;2;;6\n"
        "C007;02/12/2026;Hôtel Rive;Nantes;Thé;Boissons;1 000;1,5;;1 500,00 €\n"
        "C008;03/12/2026;Hôtel Rive;Nantes;Thé;Boissons;2;1,5;150%;(3,00)\n"
        ";;;;;;;;;\n"
    ),
    # Tabulations, dates ISO avec heure, remise en fraction (0,1 = 10 %), date de livraison à venir, prix unitaire déjà remisé.
    "export_erp.txt": (
        "Numéro de commande\tDate de commande\tDate de livraison\tDate de facturation\tRaison sociale\tCommune\tDésignation\tGamme\t"
        "Quantité\tPU HT\tTaux remise\tMontant net HT\tCoût unitaire\n"
        "12345.0\t2026-11-02 08:00:00\t2026-11-04\t2026-11-05\tRestaurant Bellevue\tNantes\tCrème\tCrèmerie\t4\t10\t0,1\t36\t6\n"
        "12346\t2026-12-01T10:30:00\t2026-12-20\t\tRestaurant Bellevue\tNantes\tBeurre\tCrèmerie\t2\t5\t0\t10\t3\n"
        "12347\t2026-12-02\t\t\tRestaurant Bellevue\tNantes\tLait\tCrèmerie\t6\t1,2\t\t7,2\t0,8\n"
        "12348\t20261203\t20261204\t01/01/1900\tTraiteur Dubois\tAngers\tCrème\tCrèmerie\t1\t10\t0,05\t9,5\t6\n"
    ),
    # Virgules, milliers à l'anglaise, en-têtes sans tarif ni remise, « prix unitaire » ambigu (donc ignoré), sans numéro.
    "simple.csv": (
        "date,client,produit,prix unitaire,montant\n"
        "2026-10-01,Épicerie Martin,Riz,2.50,\"1,250.00\"\n"
        "2026-10-02,Épicerie Martin,Pâtes,1.10,11\n"
        "2026-10-03,Épicerie Martin,Huile,,\n"
    ),
    # Encodage Windows (cp1252) et séparateur « | ».
    "windows.csv": (
        "Date de facture|Client|Produit|Montant\n"
        "05/10/2026|Crêperie Ty Breizh|Farine de blé noir|45,00\n"
        "06/10/26|Crêperie Ty Breizh|Cidre|30\n"
    ),
}


def ecrire_fichiers():
    DOSSIER.mkdir(parents=True, exist_ok=True)
    for nom, texte in FICHIERS.items():
        encodage = "cp1252" if nom == "windows.csv" else "utf-8"
        (DOSSIER / nom).write_bytes(texte.encode(encodage))
    # Excel : vraies dates, nombres, pourcentages en fraction, cellules vides.
    classeur = openpyxl.Workbook()
    feuille = classeur.active
    feuille.append(["Commande", "Date facture", "Client", "Produit", "Famille", "Quantité", "Tarif", "Remise", "Montant HT", "Coût"])
    feuille.append([5001, dt.datetime(2026, 11, 10), "Hôtel Le Cèdre", "Champagne", "Boissons", 6, 25.0, 0.2, 120.0, 14.0])
    feuille.append([5001, dt.datetime(2026, 11, 10), "Hôtel Le Cèdre", "Jus", "Boissons", 12, 2.0, None, 24.0, None])
    feuille.append([5002, "12/11/2026", "Hôtel Le Cèdre", "Jus", "Boissons", -2, 2.0, 0, -4.0, None])
    feuille.append([None, None, None, None, None, None, None, None, None, None])
    feuille.append([5003, dt.datetime(2026, 11, 20), "Hôtel Le Cèdre", "Eau", "Boissons", 24, 0.5, 0.1, 10.8, 0.2])
    classeur.save(DOSSIER / "classeur.xlsx")


def cas_pour(nom):
    brut = base.lire_fichier(nom, (DOSSIER / nom).read_bytes())
    choix = base.deviner_colonnes(list(brut.columns))
    pretes, rejetees = base.preparer(brut, choix)
    resultat = {
        "fichier": nom, "entetes": list(brut.columns), "lignes_lues": len(brut), "choix": choix,
        "pretes": tableau(pretes), "rejetees": [int(i) for i in rejetees.index], "incoherentes": base.remises_incoherentes(pretes),
    }
    for genre in ("demo", "reelle"):
        brute = base.ouvrir(":memory:")
        brute.execute("SET threads = 1")
        con = Connexion(brute)
        base.charger_demo(con, AUJOURDHUI)
        if genre == "reelle":
            con.execute("DELETE FROM parametres WHERE cle = 'demo'")
        modes = base.modes_possibles(con, pretes) if not pretes.empty else []
        par_mode = {}
        for mode in modes:
            par_mode[mode] = base.lignes_remplacees(con, pretes, mode)
        importees = None
        if not pretes.empty:
            importees = base.importer(con, pretes, modes[0])
        restent = con.execute("SELECT count(*), coalesce(sum(montant), 0)::DOUBLE FROM lignes").fetchone()
        clients = con.execute("SELECT count(*) FROM clients").fetchone()[0]
        resultat[genre] = {"modes": modes, "remplacees": par_mode, "importees": importees, "lignes": restent[0],
                           "total": restent[1], "clients": clients,
                           "demo": base.est_demo(con)}
    return resultat


ecrire_fichiers()
with gzip.open(SORTIE, "wt", encoding="utf-8") as sortie:
    for nom in [*FICHIERS, "classeur.xlsx"]:
        sortie.write(json.dumps(valeur(cas_pour(nom)), ensure_ascii=False) + "\n")
print(f"{len(FICHIERS) + 1} fichiers écrits dans {DOSSIER}")
