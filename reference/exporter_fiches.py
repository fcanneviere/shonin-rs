"""Exporte de la maquette les imports autres que les commandes, pour vérifier le crate `import`.

    python reference/exporter_fiches.py C:/dev/Shonin

Écrit `attendus/fiches/` : un fichier volontairement mal tenu par sorte d'import (fiches clients, interlocuteurs, catalogue,
arguments, encours, incidents, concurrence, visites, objectifs, conditions), et `fiches.jsonl.gz` : pour chaque fichier,
les colonnes reconnues, les lignes prêtes, le nombre de lignes ignorées, celles écartées après lecture,
le nombre importé et la table écrite, dans la base fictive devenue réelle. « Aujourd'hui » vaut le 08/12/2026.
"""

import gzip
import json

import openpyxl

import exporter
from exporter import AUJOURDHUI, Connexion, base, valeur

dt = exporter.dt
DOSSIER = exporter.ICI / "attendus" / "fiches"
SORTIE = DOSSIER / "fiches.jsonl.gz"

# (fichier, sorte, contenu) : le contenu d'un Excel est une liste de lignes.
CAS = [
    ("clients.csv", "clients",
     "Raison sociale;Code client;Type;Centrale d'achat;Adresse;CP;Ville;Latitude;Longitude;Interlocuteur;Fonction;Tél;Mail;"
     "Potentiel annuel;Règlement;SIRET;Plafond;Commercial;Étape;Montant devis;Remarques\n"
     "BOULANGERIE MARTIN;CL003;Boulangerie;Indépendant;3 rue  du Pain;49300;Cholet;47,06;-0,88;Paul Martin;Gérant;612345678;"
     "p@m.fr;12 000;30 jours;123;5 000;Claire Morel;;;Fidèle\n"
     "Café Nouveau;;Café;;;44000;Nantes;95;-1,5;;;;;;;;;Hugo Lambert;RDV pris;2 500;\n"
     ";X;;;;;;;;;;;;;;;;;;;\n"
     "Café Nouveau;C99;;;;;;;;;;;;;;;;;offre;;deuxième ligne\n"
     "Boulangerie Les Trois Épis;;;;;;;;;;;;;;;;;;client signé;;\n"
     "Hôtel  Inconnu ;;;Aucun;;;;47.2;;;;;;abc;;;;;;;\n"),
    ("clients.xlsx", "clients", [
        ["Nom", "Code postal", "Téléphone", "Latitude", "Longitude", "Potentiel", "Groupement", "Code", "Étape"],
        ["Épicerie Fine Lune", 4000, 240000000, 47.1, -1.2, 15000, "Sans", 1234.0, "Perdu"],
        ["Boulangerie Moreau", "44000", "0240", None, None, None, None, None, None],
        [None, None, None, None, None, None, None, None, None],
        ["Traiteur Soleil", 44100, None, "47,3", "-1,6", 2500.5, "Tables Atlantiques", "T1", "devis envoyé"],
    ]),
    ("contacts.csv", "contacts",
     "Client,Nom,Fonction,Rôle,Téléphone,E-mail\n"
     "BOULANGERIE MARTIN,Paul Martin,Gérant,décide,612345678,p@m.fr\n"
     "Boulangerie Martin,Julie  Roy,Vendeuse,utilise le produit,,\n"
     ",Sans client,,,,\n"
     "Café Inconnu,,Chef,,,\n"
     "Café Inconnu,Marc,Chef,stagiaire,,\n"),
    ("produits.csv", "produits",
     "Désignation;Réf;Gamme;Colisage;Prix tarif HT;Prix plancher;PRU;Disponible le;Origine;DLC;Allergènes;Label;Descriptif;Fiche technique\n"
     "CAFE EN GRAINS 1 KG;12345.0;Boissons;Sac 1 kg;18,50;15;9,2;00/00/0000;Brésil;;;Bio;  Un café  doux  ;\"Arabica\n100 %\"\n"
     "Nouveau thé;;Boissons;;abc;;;15/01/2027;;;;;;\n"
     ";X;;;;;;;;;;;;\n"),
    ("arguments.csv", "arguments",
     "Produit;Levier;Caractéristique;Avantage;Preuve\n"
     "Café en grains 1 kg;S;Torréfié;Goût constant;Avis clients\n"
     "café en grains 1 kg;prix;;Moins cher;\n"
     "Café en grains 1 kg;N;;Nouveau;\n"
     "Thé vert bio;écologique;;Bio;\n"
     "Thé vert bio;;;;\n"
     "Inconnu;confort d'usage;;Simple;\n"),
    ("factures.csv", "factures",
     "Client;N° facture;Date pièce;Date d'échéance;Reste dû\n"
     "Boulangerie Martin;F1;01/10/2026;31/10/2026;1 200,50\n"
     "BOULANGERIE MARTIN;F2;;15/12/2026;300\n"
     "Café X;F3;01/11/2026;;50\n"
     "Café X;F4;01/11/2026;30/11/2026;abc\n"
     "Café X;12345.0;00/00/0000;01/12/2026;(20,00)\n"),
    ("factures.xlsx", "factures", [
        ["Client", "Échéance", "Montant"],
        ["Boulangerie Moreau", dt.datetime(2026, 11, 30), 450.25],
        ["Boulangerie Moreau", "15/01/2027", 100],
        ["Boulangerie Moreau", None, 30],
    ]),
    ("incidents.csv", "incidents",
     "Client;Date;Nature;Produit;Détail;Statut\n"
     "boulangerie martin;05/11/2026;retard;Farine;Livré J+2;clos\n"
     "Boulangerie Martin;2026-11-20;Qualité produit;;;non\n"
     "Café Y;;Litige;;;\n"
     "Café Y;01/12/2026;;;Erreur de prix;X\n"),
    ("concurrence.csv", "concurrence",
     "Client,Fournisseur,Gammes,Point fort,Notes\n"
     "Boulangerie Martin,Moulins Dupont,Farines,Prix,\n"
     "Boulangerie Martin,,,,\n"
     "Café Z,Brûlerie du Coin,Café,Proximité,Vu en salon\n"
     "Boulangerie Martin,Grossiste Ouest,,Livraison rapide,\n"),
    ("visites.csv", "visites",
     "Client;Visite du;Type;Contact rencontré;Compte rendu;Action à suivre;Échéance;Action faite;Commercial\n"
     "Boulangerie Martin;02/12/2026;appel téléphonique;Paul;RAS;Rappeler;10/12/2026;non;Claire Morel\n"
     "Boulangerie Martin;02/12/2026;Appel;Paul;RAS bis;;10/12/2026;oui;Claire Morel\n"
     "Café W;;Visite;;;;;;\n"
     "Café W;03/12/2026;salon pro;;Stand;Envoyer tarif;;x;\n"
     "Boulangerie Moreau;04/12/2026;visio;;Point;Relancer;12/12/2026;fait;Inès Roche\n"),
    ("visites_sans_commercial.csv", "visites",
     "Client,Date,Compte rendu\n"
     "Boulangerie Moreau,04/12/2026,Passage rapide\n"
     "Boulangerie Petit,05/12/2026,\n"),
    ("objectifs.txt", "objectifs",
     "Objectif\tDu\tAu\tIndicateur\tCible\tCommercial\tFamilles\tVilles\n"
     "CA Surgelés\t01/01/2027\t31/03/2027\tchiffre d'affaires\t50 000\tClaire Morel\tSurgelés ; Glaces\t\n"
     "Visites\t01/01/2027\t31/01/2027\tnombre de visites\t40\tHugo Lambert; Inès Roche\t\tNantes|Angers\n"
     "Mauvais\t01/02/2027\t01/01/2027\tCA\t10\t\t\t\n"
     "Inconnu\t01/01/2027\t31/12/2027\tmarge\t10\t\t\t\n"
     "Zéro\t01/01/2027\t31/12/2027\tquantité\t0\t\t\t\n"
     "\t01/01/2027\t31/12/2027\tCA\t10\t\t\t\n"
     "CA de l'année\t01/01/2026\t31/12/2026\tCA\t400000\t\t\t\n"),
    ("conditions.csv", "conditions",
     "Condition,Client,Groupement,Familles,Produits,Type,À partir de,Remise,Offerts,Du,Au,Remarque\n"
     "12+1 sur le beurre,,Fournils de l'Ouest,,Beurre doux 5 kg,12+1,,,,,,Accord\n"
     "Remise volume,BOULANGERIE MARTIN,,\"Surgelés; Glaces\",,remise quantité,10,5%,,01/01/2027,31/12/2027,\n"
     "Promo montant,,Tous,,,remise sur montant,500,0.03,,,,\n"
     "Mauvaise,Boulangerie Martin,Fournils de l'Ouest,,,quantité,10,5,,,,\n"
     "Sans seuil,,,,,quantité,,5,,,,\n"
     "Type inconnu,,,,,bonus,10,5,,,,\n"
     "Gratuit sans offert,,,,,gratuité,10,,,,,\n"
     "Remise 150,,,,,montant,100,150,,,,\n"
     "Dates à l'envers,,,,,montant,100,2,,01/02/2027,01/01/2027,\n"),
    ("conditions_fraction.xlsx", "conditions", [
        ["Condition", "Type", "Seuil", "Remise", "Familles"],
        ["Fraction", "quantité", 20, 0.05, "Boissons"],
        ["Fraction 2", "montant", 1000, 0.1, None],
    ]),
]

# Sorte → colonnes, tables relues après l'import.
COLONNES = {"clients": base.FICHE, "contacts": base.CONTACT, "produits": base.PRODUIT, "arguments": base.ARGUMENT,
            "factures": base.FACTURE, "incidents": base.INCIDENT, "concurrence": base.CONCURRENT, "visites": base.VISITE,
            "objectifs": base.OBJECTIF, "conditions": base.CONDITION}
TABLES = {"clients": ["clients", "etapes"], "contacts": ["contacts"], "produits": ["catalogue"], "arguments": ["arguments"],
          "factures": ["factures"], "incidents": ["incidents"], "concurrence": ["concurrence"], "visites": ["visites"],
          "objectifs": ["objectifs"], "conditions": ["conditions"]}
# Le commercial choisi dans la page quand le fichier de visites n'a pas de colonne Commercial.
QUI = "Hugo Lambert"


def ecrire_fichiers():
    DOSSIER.mkdir(parents=True, exist_ok=True)
    for nom, _, contenu in CAS:
        if isinstance(contenu, str):
            (DOSSIER / nom).write_bytes(contenu.encode("utf-8"))
        else:
            classeur = openpyxl.Workbook()
            for ligne in contenu:
                classeur.active.append(ligne)
            classeur.save(DOSSIER / nom)


def preparer(con, sorte, brut, choix):
    """Comme la page Importer de la maquette : (lignes à importer, ignorées, écartées après lecture)."""
    if sorte == "clients":
        df, rejets = base.preparer_clients(con, brut, choix)
    elif sorte == "contacts":
        df, rejets = base.preparer_contacts(con, brut, choix)
    elif sorte in ("produits", "arguments"):
        df, rejets = base.preparer_catalogue(con, brut, choix, COLONNES[sorte])
    elif sorte == "conditions":
        df, rejets = base.preparer_conditions(con, brut, choix)
    else:
        df, rejets = base.preparer_table(con, brut, choix, COLONNES[sorte], base.LECTURES.get(sorte))
    ecartees = 0
    if sorte in ("objectifs", "conditions") and not df.empty:
        mauvais = base.objectifs_invalides(df) if sorte == "objectifs" else base.conditions_invalides(df)
        ecartees = int(mauvais.sum())
        df = df[~mauvais].reset_index(drop=True)
    if sorte == "visites" and not choix.get("commercial"):
        df["commercial"] = QUI
    return df, len(rejets), ecartees


def importer(con, sorte, df):
    return {"clients": lambda: base.enregistrer_clients(con, df), "contacts": lambda: base.importer_contacts(con, df),
            "produits": lambda: base.enregistrer_produits(con, df), "arguments": lambda: base.importer_arguments(con, df),
            "factures": lambda: base.importer_factures(con, df, AUJOURDHUI),
            "incidents": lambda: base.importer_incidents(con, df), "concurrence": lambda: base.importer_concurrence(con, df),
            "visites": lambda: base.importer_visites(con, df), "objectifs": lambda: base.importer_objectifs(con, df),
            "conditions": lambda: base.importer_conditions(con, df)}[sorte]()


def relire(con, table):
    """La table entière, sans identifiant, dans un ordre stable."""
    colonnes = [c for (c,) in con.execute("SELECT column_name FROM information_schema.columns WHERE table_name = ? "
                                          "ORDER BY ordinal_position", [table]).fetchall() if c != "id"]
    lignes = con.execute(f"SELECT {', '.join(f'\"{c}\"' for c in colonnes)} FROM {table} ORDER BY ALL").fetchall()
    return {"colonnes": colonnes, "lignes": [[valeur(v) for v in l] for l in lignes]}


def cas_pour(nom, sorte):
    brute = base.ouvrir(":memory:")
    brute.execute("SET threads = 1")
    con = Connexion(brute)
    base.charger_demo(con, AUJOURDHUI)
    con.execute("DELETE FROM parametres WHERE cle = 'demo'")
    brut = base.lire_fichier(nom, (DOSSIER / nom).read_bytes())
    choix = base.deviner_colonnes(list(brut.columns), COLONNES[sorte])
    df, ignorees, ecartees = preparer(con, sorte, brut, choix)
    resultat = {"fichier": nom, "sorte": sorte, "entetes": list(brut.columns), "choix": choix,
                "colonnes": list(df.columns), "pretes": [[valeur(v) for v in l] for l in df.itertuples(index=False, name=None)],
                "ignorees": ignorees, "ecartees": ecartees}
    resultat["importees"] = importer(con, sorte, df) if not df.empty else None
    resultat["tables"] = {t: relire(con, t) for t in TABLES[sorte]}
    resultat["encours_au"] = base.parametre(con, "encours_au")
    return resultat


ecrire_fichiers()
with gzip.open(SORTIE, "wt", encoding="utf-8") as sortie:
    for nom, sorte, _ in CAS:
        sortie.write(json.dumps(valeur(cas_pour(nom, sorte)), ensure_ascii=False) + "\n")
print(f"{len(CAS)} fichiers écrits dans {DOSSIER}")
