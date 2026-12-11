// État partagé de l'interface : page affichée, périmètre, fenêtres ouvertes, thème.

function lireAdresse(): string[] {
  const brut = location.hash.replace(/^#\/?/, "");
  return brut ? brut.split("/").map(decodeURIComponent) : ["aujourdhui"];
}

/** Page affichée, lue dans l'adresse : #/client/Boulangerie%20Moreau/preparer */
export const nav = $state({ chemin: lireAdresse() });
window.addEventListener("hashchange", () => {
  nav.chemin = lireAdresse();
  document.querySelector("main")?.scrollTo(0, 0);
});

export function aller(...parties: string[]) {
  location.hash = "/" + parties.map(encodeURIComponent).join("/");
}

export const ouvrirClient = (nom: string, onglet = "preparer") => aller("client", nom, onglet);
export const ouvrirProduit = (nom: string) => aller("produit", nom);

/** Périmètre choisi en haut de l'écran : un commercial, ou toute l'équipe (null). */
export const perimetre = $state<{ commercial: string | null }>({ commercial: "Claire Morel" });

/** Fenêtres par-dessus la page. */
export const ui = $state<{
  assistant: boolean;
  question: string;
  noter: { client: string; brouillon?: string } | null;
  modeVisite: string | null;
  message: string | null;
}>({ assistant: false, question: "", noter: null, modeVisite: null, message: null });

let minuteur: ReturnType<typeof setTimeout> | undefined;
export function annoncer(texte: string, duree = 4000) {
  ui.message = texte;
  clearTimeout(minuteur);
  minuteur = setTimeout(() => (ui.message = null), duree);
}

export const theme = $state({ sombre: matchMedia("(prefers-color-scheme: dark)").matches });
