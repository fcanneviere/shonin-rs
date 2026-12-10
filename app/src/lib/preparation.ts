// Lecture de la préparation de visite calculée par la maquette, pour l'afficher en cartes.

import { D } from "./donnees";
import { sections, puces, titreEtTexte, type Section } from "./texte";

export interface Preparation {
  entete: string[];
  parTitre: Map<string, Section>;
  produits: Record<string, any>[];
}

const cache = new Map<string, Preparation>();

export function preparation(nom: string): Preparation | null {
  const p = D.preparations[nom];
  if (!p) return null;
  if (!cache.has(nom)) {
    const { entete, sections: liste } = sections(p.texte);
    const parTitre = new Map<string, Section>();
    for (const s of liste) {
      const cle = s.titre.startsWith("Dernière visite") ? "Dernière visite" : s.titre.startsWith("En rupture") ? "En rupture" : s.titre;
      parTitre.set(cle, s);
    }
    cache.set(nom, { entete, parTitre, produits: p.produits });
  }
  return cache.get(nom)!;
}

/** Le point le plus important avant d'entrer : ce qui est à régler, sinon le premier point à aborder. */
export function pointCle(nom: string): { titre: string; texte: string; grave: boolean } | null {
  const p = preparation(nom);
  if (!p) return null;
  const aRegler = p.parTitre.get("À régler d'abord");
  if (aRegler) {
    const premier = puces(aRegler.corps)[0];
    if (premier) return { ...titreEtTexte(premier), grave: true };
  }
  const points = p.parTitre.get("Points à aborder");
  const premier = points && puces(points.corps)[0];
  return premier ? { ...titreEtTexte(premier), grave: false } : null;
}

/** « Dernière visite, le 13/11/2026 » → date et texte. */
export function derniereVisite(nom: string): { quand: string; texte: string } | null {
  const s = preparation(nom)?.parTitre.get("Dernière visite");
  if (!s) return null;
  const titre = D.preparations[nom].texte.match(/\*\*Dernière visite, le ([\d/]+)/);
  return { quand: titre?.[1] ?? "", texte: s.enTete };
}
