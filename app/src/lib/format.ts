// Mise en forme, comme la maquette : espace fine dans les milliers, insécable avant € et %.

const entier = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0, useGrouping: "always" });

/** Arrondi à l'entier, moitié au pair comme la maquette (Python) : 2 500,5 → 2 500 ; 2 501,5 → 2 502. Jamais « -0 ». */
export function arrondi(x: number): number {
  const r = Math.round(x);
  return (Math.abs(x % 1) === 0.5 && r % 2 !== 0 ? r - 1 : r) || 0;
}

export function euros(n: number | null | undefined): string {
  return `${entier.format(arrondi(n ?? 0)).replace(/\s/g, " ")} €`;
}

const decimal = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2, useGrouping: "always" });

/** Prix unitaire, au centime : « 18,50 € » */
export function prix(n: number | null | undefined): string {
  return n == null ? "—" : `${decimal.format(n).replace(/\s/g, " ")} €`;
}

/** Montant court pour les tuiles : « 278 k€ » au-delà de 100 000 €. */
export function eurosCourt(n: number): string {
  return Math.abs(n) >= 100000 ? `${entier.format(Math.round(n / 1000)).replace(/\s/g, " ")} k€` : euros(n);
}

export function pourcent(n: number | null | undefined, signe = true): string {
  if (n == null || !isFinite(n)) return "—";
  const t = n.toFixed(1).replace(".", ",");
  return `${signe && n > 0 ? "+" : ""}${t} %`;
}

export function variation(actuel: number, avant: number): number | null {
  return avant > 0 ? ((actuel - avant) / avant) * 100 : null;
}

const jours = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];
const mois = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
export const moisCourts = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

export function date(iso: string): Date {
  const [a, m, j] = iso.slice(0, 10).split("-").map(Number);
  return new Date(a, m - 1, j);
}

export function iso(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function ajouterJours(isoDate: string, n: number): string {
  const d = date(isoDate);
  d.setDate(d.getDate() + n);
  return iso(d);
}

export function ecart(de: string, a: string): number {
  return Math.round((date(a).getTime() - date(de).getTime()) / 86400000);
}

/** « mardi 8 décembre » */
export function jourLong(isoDate: string): string {
  const d = date(isoDate);
  return `${jours[d.getDay()]} ${d.getDate()} ${mois[d.getMonth()]}`;
}

/** « 08/12/2026 » */
export function jourCourt(isoDate: string | null | undefined): string {
  if (!isoDate) return "—";
  const [a, m, j] = isoDate.slice(0, 10).split("-");
  return `${j}/${m}/${a}`;
}

/** « mar. 8 déc. » */
export function jourBref(isoDate: string): string {
  const d = date(isoDate);
  return `${jours[d.getDay()].slice(0, 3)}. ${d.getDate()} ${moisCourts[d.getMonth()]}`;
}

/** « il y a 3 jours », « aujourd'hui », « dans 2 jours » */
export function relatif(isoDate: string | null | undefined, reference: string): string {
  if (!isoDate) return "—";
  const n = ecart(reference, isoDate);
  if (n === 0) return "aujourd'hui";
  if (n === -1) return "hier";
  if (n === 1) return "demain";
  return n < 0 ? `il y a ${-n} jours` : `dans ${n} jours`;
}

export function pluriel(n: number, nom: string, nomPluriel = `${nom}s`): string {
  return `${n} ${n > 1 ? nomPluriel : nom}`;
}

export function initiales(nom: string): string {
  return nom.split(/\s+/).filter((m) => /^[A-ZÀ-Ý]/.test(m)).slice(0, 2).map((m) => m[0]).join("");
}
