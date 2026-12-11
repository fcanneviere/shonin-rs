// Données des écrans. Dans la fenêtre Shonin, elles sont calculées par Rust sur la base du poste
// (crates/calculs/src/ecrans.rs). Ouverte dans un simple navigateur (npm run dev), l'interface prend
// celles du prototype, exportées de la maquette : rien n'y est enregistré.
// L'interface ne fait aucun calcul métier : elle trie, filtre et affiche.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { perimetre } from "./etat.svelte";
import { ecart } from "./format";

/** Vrai dans la fenêtre Shonin ; faux dans un navigateur, où rien n'est enregistré. */
export const DANS_LA_FENETRE = isTauri();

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
  /** Base de démonstration : données fictives, effacées au premier import des commandes. Absent du jeu de l'interface seule. */
  demo?: boolean;
  preparations: Record<string, { titre: string; texte: string; produits: Ligne[] }>; // vides au départ dans la fenêtre : voir `prepa`
  visites: Visite[]; contacts: Ligne[]; concurrence: Ligne[]; incidents: Ligne[]; factures: Ligne[];
  produits: Ligne[]; arguments: Ligne[]; operations: Ligne[]; conditions: Ligne[]; objectifs: Ligne[]; prospects: Ligne[];
  ca_mois: { mois: number; ca: number | null; ca_avant: number | null }[];
  ventes_mois: { client: string; annee: number; mois: number; ca: number; ca_cout: number | null; marge: number | null }[];
  /** Totaux du tableau de bord calculés par Rust : clé vide pour toute l'équipe, sinon le nom du commercial. */
  tableau_de_bord?: Record<string, Totaux>;
  ventes_produits: { client: string; produit: string; famille: string; ca12: number | null; ca12_avant: number | null; derniere: string }[];
  carnet: { client: string; montant: number }[];
  commandes: {
    client: string; numero: string; commande_le: string; livree_le: string | null; facturee_le: string | null;
    a_facturer: boolean; a_livrer: boolean; montant: number;
    lignes: [string, number | null, number | null, number | null, number][]; // produit, quantité, tarif, remise %, montant
  }[];
  /** `calcul` : la ligne « Calcul » de Rust (fenêtre seulement). */
  chiffre_affaires: { titre: string; texte: string; calcul?: string }; segments_resume: string; risques_resume: string;
  /** Point de départ des tournées, tel qu'écrit dans les réglages (fenêtre seulement). */
  depart?: string;
}

export type Totaux = {
  ca12: number; ca12_avant: number; evolution: number | null; actifs: number; clients: number; nouveaux: number; perdus: number;
  ca_annee: number; marge_annee: number; ca_cout: number; carnet: number; echu: number; impayes: number; risque: number; en_jeu: number;
  mois: { mois: number; ca: number; ca_avant: number }[];
  segments: { nom: string; n: number; ca: number }[];
  familles: { nom: string; ca: number; avant: number; evolution: number | null }[];
  hausses: { client: string; ecart: number }[];
  baisses: { client: string; ecart: number }[];
};

export const D: Donnees = $state({} as Donnees);

const SANS_TOTAUX: Totaux = {
  ca12: 0, ca12_avant: 0, evolution: null, actifs: 0, clients: 0, nouveaux: 0, perdus: 0, ca_annee: 0, marge_annee: 0, ca_cout: 0,
  carnet: 0, echu: 0, impayes: 0, risque: 0, en_jeu: 0, mois: [], segments: [], familles: [], hausses: [], baisses: [],
};

/** Totaux du périmètre choisi en haut de l'écran. Hors de la fenêtre (données du prototype), il n'y en a pas : tout vaut zéro. */
export function totaux(): Totaux {
  const t = D.tableau_de_bord;
  return t?.[perimetre.commercial ?? ""] ?? t?.[""] ?? SANS_TOTAUX;
}
export let AUJOURDHUI = "";
/** Année du jour : celle des ventes « de l'année » calculées par Rust. */
export let ANNEE = 0;

let parNom = new Map<string, Client>();
/** La fiche d'un client. Lit `D.clients` pour que l'écran suive les saisies (la table de recherche, elle, n'est pas suivie). */
export const client = (nom: string) => (void D.clients, parNom.get(nom));

/** Lit les données une fois, avant d'afficher quoi que ce soit. */
export async function charger() {
  const brut = DANS_LA_FENETRE
    ? await invoke<Donnees>("donnees")
    : ((await import("./donnees.json")).default as unknown as Donnees);
  Object.assign(D, brut);
  AUJOURDHUI = D.aujourdhui;
  ANNEE = Number(AUJOURDHUI.slice(0, 4));
  parNom = new Map(D.clients.map((c) => [c.nom, c]));
  // Le périmètre de départ : moi si je suis l'un des commerciaux, sinon toute l'équipe.
  perimetre.commercial = D.commerciaux.includes(D.moi) ? D.moi : null;
}

export type Prepa = { titre: string; texte: string; produits: Ligne[] };
const prepaEnCours = new Set<string>();

/** La préparation de visite d'un client. Dans la fenêtre, Rust la calcule à la première demande (un tiers de seconde) :
 *  elle est vide jusque-là, et l'écran s'affiche de nouveau quand elle arrive. */
export function prepa(nom: string): Prepa | undefined {
  const p = D.preparations[nom];
  if (!p && DANS_LA_FENETRE && !prepaEnCours.has(nom) && parNom.has(nom)) {
    prepaEnCours.add(nom);
    invoke<Prepa>("preparation", { client: nom })
      .then((r) => (D.preparations[nom] = r))
      .catch((e) => console.error(`préparation de ${nom} :`, e))
      .finally(() => prepaEnCours.delete(nom));
  }
  return p;
}

/** Relit les données après une saisie, sans changer le périmètre choisi en haut de l'écran. */
export async function recharger() {
  if (!DANS_LA_FENETRE) return;
  Object.assign(D, await invoke<Donnees>("donnees"));
  parNom = new Map(D.clients.map((c) => [c.nom, c]));
}

/** Noms présents en base, pour les listes de choix (clé : client, ville, famille, produit, groupement, commercial, operation). */
export async function nomsConnus(): Promise<Record<string, string[]>> {
  if (DANS_LA_FENETRE) return invoke("noms_connus");
  const uniques = (l: (string | null)[]) => [...new Set(l.filter((x): x is string => !!x))].sort();
  return { client: uniques(D.clients.map((c) => c.nom)), famille: uniques(D.produits.map((p) => p.famille as string | null)),
           produit: uniques(D.produits.map((p) => p.produit as string | null)), commercial: D.commerciaux };
}

export type OperationSaisie = { id: number; libelle: string; debut: string | null; fin: string | null; familles: string[]; produits: string[] };

/** Ajoute ou modifie une opération. Rust contrôle la saisie et rend le message à montrer s'il manque quelque chose. */
export async function enregistrerOperation(operation: OperationSaisie) {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  await invoke("enregistrer_operation", { operation });
  await recharger();
}

export type ObjectifSaisie = {
  id: number; libelle: string; debut: string | null; fin: string | null; mesure: string; cible: number | null;
  commerciaux: string[]; types: string[]; groupements: string[]; familles: string[]; produits: string[]; villes: string[]; clients: string[];
};
export type CarteObjectif = {
  id: number; libelle: string; statut: string; mesure: string; perimetre: string; periode: string; progression: number;
  texte: string; projection: string | null; un_an_avant: string | null; saisie: ObjectifSaisie;
};
export type PageObjectifs = {
  groupes: { nom: string; nombre: number; sections: { section: string; objectifs: CarteObjectif[] }[] }[];
  periodes: { nom: string; debut: string; fin: string }[];
  mesures: { code: string; libelle: string }[];
  aide: string; avec_groupements: boolean; avec_commerciaux: boolean; listes: Record<string, string[]>;
};

/** Page des objectifs calculée par Rust : avancement, phrases, périodes proposées et listes de la saisie. */
export function lireObjectifs(commercial: string | null): Promise<PageObjectifs> {
  return invoke("objectifs", { commercial });
}

/** Le même périmètre un an plus tôt, pendant la saisie d'un objectif. */
export function objectifUnAnAvant(objectif: ObjectifSaisie): Promise<string | null> {
  return DANS_LA_FENETRE ? invoke("objectif_un_an_avant", { objectif }) : Promise.resolve(null);
}

/** Ajoute ou modifie un objectif. Rust contrôle la saisie et rend le message à montrer s'il manque quelque chose. */
export async function enregistrerObjectif(objectif: ObjectifSaisie) {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  await invoke("enregistrer_objectif", { objectif });
  await recharger();
}

export type ConditionSaisie = {
  id: number; libelle: string; pour: "tous" | "groupement" | "client"; client: string | null; groupement: string | null;
  familles: string[]; produits: string[]; genre: string; seuil: number | null; remise: number | null; offerts: number | null;
  limitee: boolean; debut: string | null; fin: string | null; remarque: string | null;
};
export type ConditionsSaisies = {
  conditions: { id: number; nom: string; terminee: boolean; saisie: ConditionSaisie }[];
  genres: { code: string; libelle: string }[];
  listes: Record<string, string[]>;
  aujourdhui: string;
};

/** Conditions à modifier et listes de la saisie. Avec `client`, seulement celles propres à ce client. */
export function lireConditionsSaisies(client: string | null = null): Promise<ConditionsSaisies> {
  return invoke("conditions_saisies", { client });
}

/** Ajoute ou modifie une condition. Rust contrôle la saisie et rend le message à montrer s'il manque quelque chose. */
export async function enregistrerCondition(condition: ConditionSaisie) {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  await invoke("enregistrer_condition", { condition });
  await recharger();
}

export type ArgumentSaisi = { levier: string | null; caracteristique: string | null; avantage: string | null; preuve: string | null };
export type FicheSaisie = {
  fiche: Record<string, string | number | null> & { produit: string }; arguments: ArgumentSaisi[]; au_catalogue: boolean;
  familles: string[]; leviers: string[];
};

/** Fiche et argumentaire d'un produit à saisir (`nom` absent : nouveau produit), avec les familles connues et les leviers. */
export function lireFicheSaisie(nom: string | null): Promise<FicheSaisie> {
  return invoke("fiche_produit_saisie", { nom });
}

/** Enregistre la fiche et l'argumentaire. Rend le nom enregistré (rapproché d'un produit connu s'il est écrit autrement). */
export async function enregistrerProduit(fiche: FicheSaisie["fiche"], argumentsSaisis: ArgumentSaisi[], nouveau: boolean): Promise<string> {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  const nom = await invoke<string>("enregistrer_produit", { fiche, arguments: argumentsSaisis, nouveau });
  await recharger();
  return nom;
}

/** Retire un produit du catalogue (fiche et arguments). Ses ventes restent. */
export async function retirerDuCatalogue(produit: string) {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  await invoke("retirer_du_catalogue", { produit });
  await recharger();
}

export type FicheClientSaisie = {
  nom: string; valeurs: Record<string, string | number | null>; position: string;
  contacts: Record<string, any>[]; incidents: Record<string, any>[]; concurrence: Record<string, any>[];
  listes: Record<string, string[]>; aujourdhui: string;
};

/** Fiche d'un client à saisir (`nom` absent : nouveau prospect), avec ses interlocuteurs, incidents, concurrents et les listes de choix. */
export function lireFicheClientSaisie(nom: string | null): Promise<FicheClientSaisie> {
  return invoke("fiche_client_saisie", { nom });
}

/** Enregistre la fiche d'un client. Rend le nom enregistré. */
export async function enregistrerFicheClient(nom: string, valeurs: FicheClientSaisie["valeurs"], position: string, nouveau: boolean): Promise<string> {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  const n = await invoke<string>("enregistrer_fiche_client", { nom, valeurs, position, nouveau });
  await recharger();
  return n;
}

/** Remplace les interlocuteurs, les incidents ou les concurrents d'un client. */
export async function remplacerLignesClient(client: string, table: "contacts" | "incidents" | "concurrence", lignes: Record<string, any>[]) {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  const n = await invoke<number>("remplacer_lignes_client", { client, table, lignes });
  await recharger();
  return n;
}

/** Supprime un élément saisi : visite, objectif, opération ou condition. */
export async function supprimer(table: "visites" | "objectifs" | "operations" | "conditions", id: number) {
  if (!DANS_LA_FENETRE) throw "le navigateur n'enregistre rien";
  await invoke("supprimer", { table, id });
  await recharger();
}

/** Note une visite faite aujourd'hui. Rust complète la visite prévue ce jour, ou en ajoute une. */
export async function noterVisite(note: { client: string; genre: string; compte_rendu: string; action: string | null; echeance: string | null }) {
  if (DANS_LA_FENETRE) {
    D.visites = await invoke<Visite[]>("noter_visite", { note });
    delete D.preparations[note.client]; // la dernière visite et les actions promises ont changé : elle sera recalculée
    return;
  }
  const prevue = D.visites.find((v) => v.client === note.client && v.date_visite === AUJOURDHUI && !v.compte_rendu);
  const champs = { type: note.genre, compte_rendu: note.compte_rendu, action: note.action, echeance: note.action ? note.echeance : null, action_faite: false };
  if (prevue) Object.assign(prevue, champs);
  else D.visites.push({ id: Math.max(0, ...D.visites.map((v) => v.id)) + 1, client: note.client, date_visite: AUJOURDHUI,
                        contact: client(note.client)?.contact ?? null, commercial: D.moi || null, ...champs });
}

/** Marque faite l'action promise lors d'une visite. */
export async function marquerFaite(id: number, faite = true) {
  if (DANS_LA_FENETRE) {
    D.visites = await invoke<Visite[]>("action_faite", { id, faite });
    const client = D.visites.find((x) => x.id === id)?.client;
    if (client) delete D.preparations[client]; // ses actions promises ont changé
    return;
  }
  const v = D.visites.find((x) => x.id === id);
  if (v) v.action_faite = faite;
}

/** Enregistre un réglage du poste (mon nom, point de départ des tournées). */
export async function regler(cle: "commercial" | "depart", valeur: string | null) {
  if (DANS_LA_FENETRE) await invoke("regler", { cle, valeur });
  if (cle === "commercial") D.moi = valeur ?? "";
  if (cle === "depart") D.depart = valeur ?? "";
}

/** Une analyse calculée par Rust, avec sa ligne « Calcul ». Seulement dans la fenêtre. */
export interface Analyse {
  titre: string; texte: string; calcul: string; graphique: string[] | null;
  tableau: { colonnes: string[]; lignes: any[][] } | null;
}
/** Sans `debut` ni `fin` : l'année en cours, jusqu'à la dernière date de la base. */
export function analyse(demande: { outil: string; debut?: string; fin?: string; client?: string[]; groupement?: string[];
                                   commercial?: string[]; options?: Record<string, unknown> }) {
  return invoke<Analyse>("analyse", { demande });
}

/** Un message de l'assistant. La conversation reste dans Rust : un clic renvoie le numéro du message et du bouton. */
export interface MessageAssistant {
  numero: number; question: string; texte: string;
  /** Ce qui a été réellement calculé : outil, période, filtres. Seulement avec un résultat. */
  calcul: string | null;
  resultat: Omit<Analyse, "calcul"> | null;
  /** Le nom cité était ambigu : un bouton par possibilité. */
  choix: string[];
  /** Analyses à lancer d'un clic. `traduite` : proposée par le modèle, à confirmer. */
  propositions: string[]; traduite: boolean;
  demo: boolean;
}

const commercialChoisi = () => perimetre.commercial ?? null;
export const poser = (texte: string) => invoke<MessageAssistant>("question", { texte, commercial: commercialChoisi() });
export const preciser = (numero: number, choix: number) =>
  invoke<MessageAssistant>("choisir", { numero, choix, commercial: commercialChoisi() });
export const lancerProposition = (numero: number, choix: number) => invoke<MessageAssistant>("proposer", { numero, choix });
export const effacerConversation = () => invoke("effacer");
/** Analyses à choisir soi-même, et leur lancement sur la période et les filtres de la dernière réponse. */
export const outilsSimples = () => invoke<{ nom: string; libelle: string; aide: string }[]>("outils_simples");
export const choisirOutil = (outil: string) => invoke<MessageAssistant>("choisir_outil", { outil, commercial: commercialChoisi() });
/** « démarre », « prêt » ou « absent » (avec la raison). */
export const etatAssistant = () => invoke<{ etat: string; raison: string }>("etat_assistant");

/** Une tournée calculée par Rust (`calculs::tournee`), comme la page Tournée de la maquette. */
export interface Tournee {
  depart: string; depart_lu: boolean; retour: boolean;
  proposes: { client: string; pourquoi: string; ville: string | null; ca12: number }[];
  choisis: string[];
  etapes: { ordre: number; client: string; ville: string | null; arrivee: string; trajet_km: number; telephone: string | null;
            contact: string | null; latitude: number; longitude: number }[];
  sans: string[];
  total: { km: number; minutes: number; fin: string | null };
  chemin: { client: string; statut: string; ville: string | null; ca12: number; km: number; pres: string }[];
  agenda: string | null;
  noms: string[];
  regles: { detour: number; vitesse: number; visite: number; proche: number; couverture: number };
}
/** `clients` absent : les six premiers clients proposés. */
export const calculerTournee = (jour: string, heure: string, retour: boolean, clients: string[] | null) =>
  invoke<Tournee>("tournee", { demande: { jour, heure, retour, clients, commercial: commercialChoisi() } });

/** Prévoit une visite chez chaque client de la tournée, sauf s'il en a déjà une ce jour-là. Rend le nombre ajouté. */
export async function prevoirTournee(jour: string, clients: string[]) {
  const r = await invoke<{ ajoutees: number; visites: Visite[] }>("prevoir_tournee", { jour, clients });
  D.visites = r.visites;
  for (const c of clients) delete D.preparations[c];
  return r.ajoutees;
}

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

/** Liste du catalogue calculée par Rust (`calculs::catalogue::liste`) : une ligne par produit, colonnes de la maquette. */
export interface Catalogue { colonnes: string[]; lignes: (string | number | boolean | null)[][]; calcul: string }
export const lireCatalogue = () => invoke<Catalogue>("catalogue");

/** Page d'un produit calculée par Rust : fiche, argumentaire, ventes des 12 derniers mois. */
export interface PageProduit {
  produit: string; au_catalogue: boolean; calcul?: string;
  fiche: Record<string, string | number | null>;
  arguments: { levier: string | null; caracteristique: string | null; avantage: string; preuve: string | null }[];
  ventes: { debut: string; fin: string; lignes: number; ca: number; evolution: number | null; clients: number; quantite: number;
            prix_moyen: number | null; remise: number | null; taux_marge: number | null };
}
export const lirePageProduit = (nom: string) => invoke<PageProduit>("produit", { nom });

// --- Tableaux et exports : calculés par Rust, la fenêtre affiche et enregistre le fichier ---


export interface Axe { code: string; libelle: string }
export interface Croise { axes: Axe[]; colonnes: string[]; lignes: (string | number)[][]; csv: string; calcul: string }
/** Tableau croisé des ventes facturées de l'année, sur le commercial choisi. */
export const lireCroise = (lignes: string, colonnes: string, mesure: string) =>
  invoke<Croise>("croise", { lignes, colonnes, mesure, commercial: commercialChoisi() });

export interface LignesDetail {
  colonnes: string[]; lignes: (string | number | null)[][]; total: number; tronque: boolean; csv: string;
  legende: string; etats: string[]; entete: string; calcul: string;
}
/** Lignes facturées, lignes du carnet de commandes, ou détail des commandes (état et numéro au choix). */
export const lireLignes = (quoi: "facturees" | "carnet" | "commandes", etat: string | null = null, numero = "") =>
  invoke<LignesDetail>("lignes_detail", { quoi, commercial: commercialChoisi(), etatCommande: etat, numero });

export interface QuestionsPosees {
  colonnes: string[]; lignes: (string | number | null)[][]; csv: string;
  qualite: { total: number; sans_modele: number | null; confirmees: number | null; duree_moyenne: number | null; duree_max: number | null;
             propositions: { analyse: string; proposees: number; confirmees: number; taux: number | null }[] };
}
export const lireQuestionsPosees = () => invoke<QuestionsPosees>("questions_posees");

/** CSV d'un tableau déjà calculé, écrit par Rust comme la maquette (« ; », virgule décimale, UTF-8 avec BOM). */
export const enCsv = (colonnes: string[], lignes: unknown[][]) => invoke<string>("en_csv", { colonnes, lignes });

/** Enregistre un texte dans les téléchargements, comme le fichier agenda de la tournée. */
export function telecharger(texte: string, fichier: string, type = "text/csv") {
  const lien = document.createElement("a");
  lien.href = URL.createObjectURL(new Blob([texte], { type }));
  lien.download = fichier;
  lien.click();
  setTimeout(() => URL.revokeObjectURL(lien.href), 1000);
}

/** Axes des écrans « Par … » : groupement et commercial seulement s'ils servent. */
export const lireAxes = () => invoke<Axe[]>("axes_ecran");

/** Ouvre dans une fenêtre Shonin le support de visite du jour (présentation Bento) : celui déjà enregistré, retouches comprises,
 *  sinon un nouveau. Si des données du client ont changé depuis, rien n'est ouvert et `a_choisir` est vrai :
 *  le commercial choisit de « garder » le support retouché ou d'en calculer un « nouveau ». */
export async function supportVisite(client: string, choix?: "garder" | "nouveau"): Promise<{ chemin: string; rouvert: boolean; a_choisir: boolean }> {
  if (!DANS_LA_FENETRE) throw new Error("Le support de visite se prépare dans l'application installée.");
  return invoke("support_visite", { client, choix: choix ?? null });
}

/** La copie à laisser au client, sans les notes, tirée de son dernier support. Renvoie le chemin du fichier. */
export async function copiePourLeClient(client: string): Promise<string> {
  if (!DANS_LA_FENETRE) throw new Error("La copie pour le client se prépare dans l'application installée.");
  return invoke("copie_pour_le_client", { client });
}

/** Une diapositive du plan du support : son genre (couverture, habituels, proposition, conditions, operations, recapitulatif,
 *  achats, ajoutee), son titre, et si elle est montrée au client. */
export interface DiapoPlan { id: string; genre: string; titre: string; montree: boolean }

/** Le plan du support du jour de ce client (calculé s'il n'existe pas encore). */
export async function planSupport(client: string): Promise<{ chemin: string; diapos: DiapoPlan[] }> {
  if (!DANS_LA_FENETRE) throw new Error("Le plan du support se règle dans l'application installée.");
  return invoke("plan_support", { client });
}

/** Applique le plan (chaque diapositive dans l'ordre voulu, et si elle est montrée), puis ouvre le support. */
export async function appliquerPlanSupport(client: string, chemin: string, choix: [string, boolean][]) {
  if (!DANS_LA_FENETRE) throw new Error("Le plan du support se règle dans l'application installée.");
  await invoke("appliquer_plan_support", { client, chemin, choix });
}

/** Une phrase du commercial sur le plan : le plan proposé (à confirmer) et ce qui change, ou la raison d'un refus. */
export interface PropositionPlan { choix?: [string, boolean][]; changements?: string[]; remarques?: string[]; refus?: string }
export async function demandePlanSupport(demande: string, diapos: DiapoPlan[]): Promise<PropositionPlan> {
  if (!DANS_LA_FENETRE) throw new Error("L'assistant du support répond dans l'application installée.");
  return invoke("demande_plan_support", { demande, diapos });
}
