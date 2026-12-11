<script lang="ts">
  // CA de chaque mois de l'année, à côté du même mois l'année d'avant.
  import { euros, moisCourts } from "./format";
  import { ANNEE, AUJOURDHUI } from "./donnees.svelte";

  let { mois, hauteur = 220 }: { mois: { mois: number; ca: number; ca_avant: number }[]; hauteur?: number } = $props();
  const max = $derived(Math.max(1, ...mois.flatMap((m) => [m.ca, m.ca_avant])));
</script>

<div class="graphe" style:height={`${hauteur}px`} role="img" aria-label="CA de chaque mois, comparé à l'année précédente">
  {#each mois as m}
    <div class="mois" title={`${moisCourts[m.mois - 1]} : ${euros(m.ca)} contre ${euros(m.ca_avant)} un an plus tôt`}>
      <div class="barres">
        <div class="barre avant" style:height={`${(m.ca_avant / max) * 100}%`}></div>
        <div class="barre" style:height={`${(m.ca / max) * 100}%`}></div>
      </div>
      <span class="petit-texte discret">{moisCourts[m.mois - 1]}</span>
    </div>
  {/each}
</div>
<div class="ligne petit-texte"><span class="rond"></span> {ANNEE} <span class="rond avant"></span> {ANNEE - 1} <span class="discret">· {moisCourts[Number(AUJOURDHUI.slice(5, 7)) - 1]} {ANNEE} en cours</span></div>

<style>
  .graphe { display: grid; grid-template-columns: repeat(12, 1fr); gap: 6px; align-items: end; margin-bottom: 8px; }
  .mois { display: flex; flex-direction: column; align-items: center; gap: 4px; height: 100%; }
  .barres { flex: 1; width: 100%; display: flex; align-items: flex-end; justify-content: center; gap: 2px; }
  .barre { width: 40%; background: var(--action); border-radius: 3px 3px 0 0; min-height: 1px; }
  .barre.avant { background: var(--bord-fort); }
  .rond { display: inline-block; width: 12px; height: 12px; border-radius: 3px; background: var(--action); }
  .rond.avant { background: var(--bord-fort); margin-left: 12px; }
</style>
