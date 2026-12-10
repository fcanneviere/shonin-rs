// Lecture de la préparation de visite calculée par Rust, pour l'afficher en cartes.

import { prepa } from "./donnees.svelte";
import { sections, puces, titreEtTexte, type Section } from "./texte";

export interface Preparation {
  entete: string[];
  parTitre: Map<string, Section>;
  produits: Record<string, any>[];
}

// Gardée tant que le texte calculé ne change pas.
const cache = new Map<string, { texte: string; lue: Preparation }>();

/** Rien tant que Rust ne l'a pas calculée : l'écran s'affiche de nouveau quand elle arrive. */
export function preparation(nom: string): Preparation | null {
  const p = prepa(nom);
  if (!p) return null;
  if (cache.get(nom)?.texte !== p.texte) {
    const { entete, sections: liste } = sections(p.texte);
    const parTitre = new Map<string, Section>();
    for (const s of liste) {
      const cle = s.titre.startsWith("Dernière visite") ? "Dernière visite" : s.titre.startsWith("En rupture") ? "En rupture" : s.titre;
      parTitre.set(cle, s);
    }
    cache.set(nom, { texte: p.texte, lue: { entete, parTitre, produits: p.produits } });
  }
  return cache.get(nom)!.lue;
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
  const titre = prepa(nom)!.texte.match(/\*\*Dernière visite, le ([\d/]+)/);
  return { quand: titre?.[1] ?? "", texte: s.enTete };
}
