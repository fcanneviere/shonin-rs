<script lang="ts">
  // Lignes de commande calculées par Rust : facturées, du carnet de commandes, ou détail des commandes (état et numéro au choix).
  // La fenêtre en montre 5 000 ; le fichier CSV les contient toutes.
  import Icone from "./Icone.svelte";
  import TableauResultat from "./TableauResultat.svelte";
  import { lireLignes, type LignesDetail } from "./donnees.svelte";
  import { perimetre } from "./etat.svelte";
  import { md } from "./texte";

  let { quoi, etat = null, numero = "", fichier, titre = "", vide = "Aucune ligne." }:
    { quoi: "facturees" | "carnet" | "commandes"; etat?: string | null; numero?: string; fichier: string; titre?: string; vide?: string } = $props();

  let r = $state<LignesDetail | null>(null);
  let erreur = $state("");

  $effect(() => {
    void perimetre.commercial;
    lireLignes(quoi, etat, numero).then((x) => { r = x; erreur = ""; }).catch((e) => (erreur = String(e)));
  });
</script>

{#if erreur}
  <p class="erreur">{erreur}</p>
{:else if !r}
  <p class="discret">Calcul en cours…</p>
{:else if r.total === 0}
  {#if quoi !== "carnet"}<p class="vide">{vide}</p>{/if}
{:else}
  <div class="pile-serree">
    {#if titre}<h3>{titre}</h3>{/if}
    {#if r.legende}<div class="md second">{@html md(r.legende)}</div>{/if}
    <TableauResultat colonnes={r.colonnes} lignes={r.lignes} csv={r.csv} {fichier} haut={520} />
    {#if r.tronque}<p class="discret petit-texte">Les 5 000 plus récentes sont affichées. L'export les contient toutes.</p>{/if}
    <p class="calcul"><Icone nom="info" taille={14} /> Calcul : {r.calcul}</p>
  </div>
{/if}

<style>
  .calcul { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; }
  .erreur { color: var(--rouge); }
</style>
