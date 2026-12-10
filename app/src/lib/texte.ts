// Les textes calculés par la maquette sont en markdown simple : gras, listes, sauts de ligne.
// Ici on les affiche, et on découpe la préparation de visite en sections pour la présenter en cartes.

function echapper(t: string): string {
  return t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/** Gras, italique et caractères échappés d'une ligne. */
export function enLigne(t: string): string {
  return echapper(t.replace(/\\([\\`*_{}\[\]()#+\-.!:|])/g, "$1"))
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[\s(])\*(?!\s)(.+?)\*(?=[\s).,;:]|$)/g, "$1<em>$2</em>");
}

/** Markdown simple → HTML. Le texte vient de l'application, jamais du modèle. */
export function md(texte: string): string {
  const sortie: string[] = [];
  let liste: "ul" | "ol" | null = null;
  const fermer = () => {
    if (liste) sortie.push(`</${liste}>`);
    liste = null;
  };
  for (const brute of texte.split("\n")) {
    const ligne = brute.trimEnd();
    const puce = ligne.match(/^\s*[-*] (.*)$/);
    const numero = ligne.match(/^\s*\d+\. (.*)$/);
    if (puce || numero) {
      const genre = puce ? "ul" : "ol";
      if (liste !== genre) {
        fermer();
        sortie.push(`<${genre}>`);
        liste = genre;
      }
      sortie.push(`<li>${enLigne((puce ?? numero)![1])}</li>`);
    } else if (!ligne.trim()) {
      fermer();
    } else {
      fermer();
      sortie.push(`<p>${enLigne(ligne)}</p>`);
    }
  }
  fermer();
  return sortie.join("").replace(/<\/p><p>/g, "</p><p>");
}

export interface Section {
  titre: string;
  /** Texte sur la même ligne que le titre : « **À savoir :** Sensible au prix. » */
  enTete: string;
  corps: string;
}

/** Découpe la préparation d'une visite : l'en-tête (contact, adresse), puis une section par titre en gras. */
export function sections(texte: string): { entete: string[]; sections: Section[] } {
  const entete: string[] = [];
  const liste: Section[] = [];
  for (const ligne of texte.split("\n")) {
    const m = ligne.match(/^\*\*(.+?)\*\*(.*)$/);
    if (m) {
      liste.push({ titre: m[1].replace(/\s*:$/, "").trim(), enTete: m[2].replace(/^\s*[:,]?\s*/, "").trim(), corps: "" });
    } else if (liste.length) {
      liste[liste.length - 1].corps += ligne + "\n";
    } else if (ligne.trim()) {
      entete.push(ligne.replace(/\s+$/, ""));
    }
  }
  return { entete, sections: liste };
}

/** Puces d'un corps de section, sans le tiret. */
export function puces(corps: string): string[] {
  return corps.split("\n").map((l) => l.match(/^\s*(?:[-*]|\d+\.) (.*)$/)?.[1]).filter((x): x is string => !!x);
}

/** « **Risque élevé** : 81 jours… » → { titre, texte } */
export function titreEtTexte(puce: string): { titre: string; texte: string } {
  const m = puce.match(/^\*\*(.+?)\*\*\s*(?:\([^)]*\))?\s*:?\s*(.*)$/);
  return m ? { titre: m[1], texte: m[2] } : { titre: "", texte: puce };
}

/** Lignes hors puces (paragraphes) d'un corps de section. */
export function paragraphes(corps: string): string[] {
  return corps.split("\n").filter((l) => l.trim() && !/^\s*(?:[-*]|\d+\.) /.test(l));
}
