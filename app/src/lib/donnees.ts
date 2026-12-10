// Données du prototype : exportées de la maquette par reference/donnees_prototype.py.
// Le prototype ne fait aucun calcul métier : il trie, filtre et affiche.

import brut from "./donnees.json";
import { perimetre } from "./etat.svelte";
import { ecart } from "./format";

export interface Client {
  nom: string; code: string | null; type: string | null; groupement: string | null; adresse: string | null;
  code_postal: string | null; ville: string | null; latitude: number | null; longitude: number | null;
  contact: string | null; fonction: string | null; telephone: string | null; email: string | null;
  potentiel: number | null; paiement: string | null; plafond: number | null; commercial: string | null;
  etape: string | null; montant_offre: number | null; notes: string | null;
  prospect: boolean; segment: string | null; a_faire: string | null; derniere_commande: string | null;
  jours_sans_commande: number | null; commandes12: number | null; ca12: number; ca12_avant: number;
  risque: string | null; signaux: string | null; ca_en_jeu: number | null;
  encours: number | null; echu: number | null; retard: number | null; depassement: number | null;
}

export interface Visite {
  id: number; client: string; date_visite: string; type: string; contact: string | null; compte_rendu: string | null;
  action: string | null; echeance: string | null; action_faite: boolean; commercial: string | null; heure?: string;
}

export type Ligne = Record<string, any>;

interface Donnees {
  aujourdhui: string; moi: string; commerciaux: string[]; clients: Client[];
  preparations: Record<string, { titre: string; texte: string; produits: Ligne[] }>;
  visites: Visite[]; contacts: Ligne[]; concurrence: Ligne[]; incidents: Ligne[]; factures: Ligne[];
  produits: Ligne[]; arguments: Ligne[]; operations: Ligne[]; conditions: Ligne[]; objectifs: Ligne[]; prospects: Ligne[];
  ca_mois: { mois: number; ca: number | null; ca_avant: number | null }[];
  ventes_mois: { client: string; annee: number; mois: number; ca: number; marge: number }[];
  ventes_produits: { client: string; produit: string; famille: string; ca12: number | null; ca12_avant: number | null; derniere: string }[];
  carnet: { client: string; montant: number }[];
  commandes: {
    client: string; numero: string; commande_le: string; livree_le: string | null; facturee_le: string | null;
    a_facturer: boolean; a_livrer: boolean; montant: number;
    lignes: [string, number | null, number | null, number | null, number][]; // produit, quantité, tarif, remise %, montant
  }[];
  chiffre_affaires: { titre: string; texte: string }; segments_resume: string; risques_resume: string;
}

export const D = brut as unknown as Donnees;
export const AUJOURDHUI = D.aujourdhui;

const parNom = new Map(D.clients.map((c) => [c.nom, c]));
export const client = (nom: string) => parNom.get(nom);

export function dansPerimetre(nom: string): boolean {
  const c = parNom.get(nom);
  return !perimetre.commercial || !c || c.commercial === perimetre.commercial;
}

export const clientsVisibles = () => D.clients.filter((c) => dansPerimetre(c.nom));

export const ventesMoisVisibles = () => D.ventes_mois.filter((v) => dansPerimetre(v.client));
export const ventesProduitsVisibles = () => D.ventes_produits.filter((v) => dansPerimetre(v.client));
export const carnetVisible = () => D.carnet.filter((v) => dansPerimetre(v.client)).reduce((s, v) => s + v.montant, 0);

export const visitesVisibles = () =>
  D.visites.filter((v) => (perimetre.commercial ? (v.commercial ?? client(v.client)?.commercial) === perimetre.commercial : true));

export const visitesDuJour = () =>
  visitesVisibles().filter((v) => v.date_visite === AUJOURDHUI).sort((a, b) => (a.heure ?? "").localeCompare(b.heure ?? ""));

/** Une visite passée est faite si son compte rendu est écrit, sinon le compte rendu reste à écrire. */
export const comptesRendusAEcrire = () =>
  visitesVisibles().filter((v) => v.date_visite < AUJOURDHUI && !v.compte_rendu && ecart(v.date_visite, AUJOURDHUI) <= 30);

export const actionsEchues = () =>
  visitesVisibles().filter((v) => v.action && !v.action_faite && v.echeance && v.echeance <= AUJOURDHUI);

export const actionsAVenir = () =>
  visitesVisibles().filter((v) => v.action && !v.action_faite && v.echeance && v.echeance > AUJOURDHUI);

export const prospectsARelancer = () => D.prospects.filter((p) => p["À relancer"] && dansPerimetre(p.Client));

export const incidentsOuverts = () => D.incidents.filter((i) => !i.regle && dansPerimetre(i.client));

export const ruptures = () => D.produits.filter((p) => p.rupture && p.rupture >= AUJOURDHUI);

export const visitesDuClient = (nom: string) =>
  D.visites.filter((v) => v.client === nom).sort((a, b) => b.date_visite.localeCompare(a.date_visite));

export const SEGMENTS = ["Piliers", "Réguliers", "Nouveaux", "À reconquérir", "À surveiller", "Occasionnels", "Perdus"];

export function couleurSegment(s: string | null): string {
  return { "Piliers": "verte", "Réguliers": "action", "Nouveaux": "bleue", "À reconquérir": "rouge", "À surveiller": "ambre", "Perdus": "" }[s ?? ""] ?? "";
}

export function couleurRisque(r: string | null): string {
  return r === "Élevé" ? "rouge" : r === "Moyen" ? "ambre" : "";
}

export const ETAPES = ["À contacter", "Contacté", "Rendez-vous", "Offre faite", "Perdu"];
