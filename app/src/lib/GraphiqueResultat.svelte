<script lang="ts">
  // Graphique d'un résultat calculé par Rust, comme la maquette (affichage.py) :
  // « barres » : les 15 premières lignes, une barre par libellé, en rouge si négative ;
  // « mois » : le CA de chaque mois, à côté du même mois un an plus tôt s'il est dans le tableau.
  let { graphique, colonnes, lignes }: { graphique: string[]; colonnes: string[]; lignes: unknown[][] } = $props();

  const MOIS = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
  const nombre = (decimales: number) => new Intl.NumberFormat("fr-FR", { maximumFractionDigits: decimales, useGrouping: "always" });
  const fines = (t: string) => t.replace(/\s/g, " ");
  const num = (v: unknown) => (typeof v === "number" ? v : 0);

  const barres = $derived.by(() => {
    if (graphique[0] !== "barres") return null;
    const [, libelle, valeur] = graphique;
    const il = colonnes.indexOf(libelle), iv = colonnes.indexOf(valeur);
    if (il < 0 || iv < 0) return null;
    const unite = valeur.endsWith("%") ? " %" : ["Quantité", "Commandes"].includes(valeur) ? "" : " €";
    const format = nombre(unite === " %" ? 1 : 0);
    const l = lignes.slice(0, 15).map((x) => ({ nom: String(x[il] ?? ""), v: num(x[iv]) }));
    const max = Math.max(1e-9, ...l.map((x) => Math.abs(x.v)));
    return l.map((x) => ({ ...x, court: x.nom.length <= 28 ? x.nom : x.nom.slice(0, 27) + "…", texte: fines(format.format(x.v) + unite),
                           part: (Math.abs(x.v) / max) * 100 }));
  });

  const mois = $derived.by(() => {
    if (graphique[0] !== "mois") return null;
    const im = colonnes.indexOf("Mois"), ic = colonnes.indexOf("CA"), ia = colonnes.indexOf("CA N-1");
    if (im < 0 || ic < 0) return null;
    const l = lignes.map((x) => {
      const d = String(x[im] ?? "");
      return { nom: `${MOIS[Number(d.slice(5, 7)) - 1]} ${d.slice(2, 4)}`, ca: num(x[ic]), avant: ia >= 0 ? num(x[ia]) : null };
    });
    const max = Math.max(1, ...l.flatMap((x) => [x.ca, x.avant ?? 0]));
    return { l, max, avecAvant: ia >= 0 };
  });

  const euros = nombre(0);
</script>

{#if barres}
  <div class="barres" role="img" aria-label={`Graphique : ${graphique[2]} par ${graphique[1].toLowerCase()}`}>
    {#each barres as b}
      <span class="nom" title={b.nom}>{b.court}</span>
      <div class="piste"><div class="barre" class:negative={b.v < 0} style:width={`${b.part * 0.75}%`}></div><span class="valeur">{b.texte}</span></div>
    {/each}
  </div>
{:else if mois}
  <div class="mois" role="img" aria-label="CA de chaque mois">
    {#each mois.l as m}
      <div class="colonne" title={`${m.nom} : ${fines(euros.format(m.ca))} €${m.avant != null ? `, un an plus tôt ${fines(euros.format(m.avant))} €` : ""}`}>
        <div class="paire">
          {#if m.avant != null}<div class="verticale avant" style:height={`${(Math.max(0, m.avant) / mois.max) * 100}%`}></div>{/if}
          <div class="verticale" style:height={`${(Math.max(0, m.ca) / mois.max) * 100}%`}></div>
        </div>
        <span class="petit-texte discret">{m.nom}</span>
      </div>
    {/each}
  </div>
  {#if mois.avecAvant}
    <div class="ligne petit-texte"><span class="rond"></span> Période <span class="rond avant"></span> Un an plus tôt</div>
  {/if}
{/if}

<style>
  .barres { display: grid; grid-template-columns: minmax(80px, max-content) 1fr; gap: 6px 12px; align-items: center; font-size: 13px; }
  .nom { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .piste { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .barre { height: 16px; background: var(--action); border-radius: 0 3px 3px 0; min-width: 1px; }
  .barre.negative { background: var(--rouge); }
  .valeur { white-space: nowrap; color: var(--texte-2); font-variant-numeric: tabular-nums; }
  .mois { display: flex; gap: 4px; align-items: stretch; height: 180px; }
  .colonne { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 4px; min-width: 0; }
  .paire { flex: 1; width: 100%; display: flex; align-items: flex-end; justify-content: center; gap: 2px; }
  .verticale { width: 38%; background: var(--action); border-radius: 3px 3px 0 0; min-height: 1px; }
  .verticale.avant { background: var(--bord-fort); }
  .colonne span { white-space: nowrap; font-size: 11px; }
  .rond { display: inline-block; width: 12px; height: 12px; border-radius: 3px; background: var(--action); }
  .rond.avant { background: var(--bord-fort); margin-left: 12px; }
</style>
