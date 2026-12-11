<script lang="ts">
  // Une analyse calculée par Rust sur le filtre de l'écran (l'année en cours, le commercial choisi, et le client ou le produit s'il est donné),
  // affichée comme dans l'assistant : texte, graphique, tableau et ligne « Calcul ».
  import Icone from "./Icone.svelte";
  import TableauResultat from "./TableauResultat.svelte";
  import GraphiqueResultat from "./GraphiqueResultat.svelte";
  import { DANS_LA_FENETRE, analyse, type Analyse } from "./donnees.svelte";
  import { perimetre } from "./etat.svelte";
  import { md } from "./texte";

  let { outil, options = {}, titre = true, client = "", produit = "" }:
    { outil: string; options?: Record<string, unknown>; titre?: boolean; client?: string; produit?: string } = $props();

  let r = $state<Analyse | null>(null);
  let erreur = $state("");

  $effect(() => {
    if (!DANS_LA_FENETRE) return;
    const demande = { outil, options: { ...options }, client: client ? [client] : [], produit: produit ? [produit] : [], commercial: perimetre.commercial ? [perimetre.commercial] : [] };
    analyse(demande).then((x) => { r = x; erreur = ""; }).catch((e) => (erreur = String(e)));
  });
</script>

{#if !DANS_LA_FENETRE}
  <p class="vide">Cette analyse se calcule dans la fenêtre Shonin : ce navigateur n'a pas accès à la base.</p>
{:else if erreur}
  <p class="erreur">{erreur}</p>
{:else if r}
  <div class="pile">
    {#if titre}<h2>{r.titre}</h2>{/if}
    <div class="md">{@html md(r.texte)}</div>
    {#if r.tableau && r.tableau.lignes.length}
      {#if r.graphique}
        <GraphiqueResultat graphique={r.graphique} colonnes={r.tableau.colonnes} lignes={r.tableau.lignes} />
        <details>
          <summary class="petit-texte">Voir le tableau</summary>
          <TableauResultat colonnes={r.tableau.colonnes} lignes={r.tableau.lignes} fichier="{outil}.csv" />
        </details>
      {:else}
        <TableauResultat colonnes={r.tableau.colonnes} lignes={r.tableau.lignes} fichier="{outil}.csv" />
      {/if}
    {/if}
    <p class="calcul"><Icone nom="info" taille={14} /> Calcul : {r.calcul}</p>
  </div>
{:else}
  <p class="discret">Calcul en cours…</p>
{/if}

<style>
  .calcul { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; }
  .erreur { color: var(--rouge); }
</style>
