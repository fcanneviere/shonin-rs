<script lang="ts">
  // Carte des clients sur les contours des départements (IGN Admin Express, embarqués : rien n'est demandé à internet).
  import departements from "./departements.json";
  import type { Client } from "./donnees";
  import { couleurSegment, SEGMENTS } from "./donnees";
  import { ouvrirClient } from "./etat.svelte";
  import { euros } from "./format";

  let { clients }: { clients: Client[] } = $props();

  const places = $derived(clients.filter((c) => c.latitude != null && c.longitude != null));
  const L = 900, H = 600, MARGE = 0.35;
  const bornes = $derived.by(() => {
    const lats = places.map((c) => c.latitude!), lons = places.map((c) => c.longitude!);
    if (!lats.length) return { o: -5, e: 8, s: 42, n: 51 };
    return { o: Math.min(...lons) - MARGE, e: Math.max(...lons) + MARGE, s: Math.min(...lats) - MARGE, n: Math.max(...lats) + MARGE };
  });
  // Projection simple : longitudes resserrées par le cosinus de la latitude moyenne.
  const echelle = $derived.by(() => {
    const k = Math.cos((((bornes.n + bornes.s) / 2) * Math.PI) / 180);
    return Math.min(L / ((bornes.e - bornes.o) * k), H / (bornes.n - bornes.s));
  });
  const k = $derived(Math.cos((((bornes.n + bornes.s) / 2) * Math.PI) / 180));
  const x = (lon: number) => (lon - bornes.o) * k * echelle;
  const y = (lat: number) => (bornes.n - lat) * echelle;
  const largeur = $derived((bornes.e - bornes.o) * k * echelle);
  const hauteur = $derived((bornes.n - bornes.s) * echelle);

  const traces = $derived(
    Object.values(departements as Record<string, { nom: string; contours: number[][] }>)
      .flatMap((d) => d.contours)
      .filter((c) => {
        for (let i = 0; i < c.length; i += 2) if (c[i] > bornes.o - 1 && c[i] < bornes.e + 1 && c[i + 1] > bornes.s - 1 && c[i + 1] < bornes.n + 1) return true;
        return false;
      })
      .map((c) => {
        let d = "";
        for (let i = 0; i < c.length; i += 2) d += `${i ? "L" : "M"}${x(c[i]).toFixed(1)},${y(c[i + 1]).toFixed(1)}`;
        return d + "Z";
      }),
  );
  const rayon = (ca: number) => 5 + Math.sqrt(Math.max(ca, 0)) / 14;
</script>

<section class="carte">
  <svg viewBox={`0 0 ${largeur} ${hauteur}`} role="img" aria-label="Carte des clients">
    {#each traces as d}<path {d} class="departement" />{/each}
    {#each [...places].sort((a, b) => b.ca12 - a.ca12) as c (c.nom)}
      <circle cx={x(c.longitude!)} cy={y(c.latitude!)} r={rayon(c.ca12)} class="point {couleurSegment(c.segment) || 'neutre'}"
        role="button" tabindex="0" aria-label={c.nom} onclick={() => ouvrirClient(c.nom)}
        onkeydown={(e) => e.key === "Enter" && ouvrirClient(c.nom)}>
        <title>{c.nom} · {c.segment ?? (c.prospect ? "Prospect" : "")} · {euros(c.ca12)} sur 12 mois</title>
      </circle>
    {/each}
  </svg>
  <div class="ligne petit-texte" style="flex-wrap: wrap">
    {#each SEGMENTS as s}<span class="ligne"><span class="rond point {couleurSegment(s) || 'neutre'}"></span>{s}</span>{/each}
    <span class="discret">· taille : CA sur 12 mois · cliquer un point ouvre la fiche</span>
  </div>
</section>

<style>
  svg { width: 100%; max-height: 62vh; display: block; }
  .departement { fill: var(--surface-2); stroke: var(--bord-fort); stroke-width: 1; }
  .point { fill: var(--texte-3); fill-opacity: .8; stroke: var(--surface); stroke-width: 1.5; cursor: pointer; }
  .point:hover, .point:focus { fill-opacity: 1; stroke: var(--texte); }
  .point.verte { fill: var(--vert); }
  .point.action { fill: var(--action); }
  .point.bleue { fill: var(--bleu); }
  .point.rouge { fill: var(--rouge); }
  .point.ambre { fill: var(--ambre); }
  .rond { display: inline-block; width: 12px; height: 12px; border-radius: 50%; background: var(--texte-3); }
  .rond.verte { background: var(--vert); }
  .rond.action { background: var(--action); }
  .rond.bleue { background: var(--bleu); }
  .rond.rouge { background: var(--rouge); }
  .rond.ambre { background: var(--ambre); }
</style>
