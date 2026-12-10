// Questions cochées pendant la préparation ou en visite : partagées entre la fiche et le mode visite.
import { SvelteSet } from "svelte/reactivity";

/** Clé : « client|rang de la question » */
export const questionsCochees = new SvelteSet<string>();
