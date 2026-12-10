<script lang="ts">
  // Carte des clients sur les contours des départements (IGN Admin Express, embarqués : rien n'est demandé à internet).
  import departements from "./departements.json";
  import type { Client } from "./donnees.svelte";
  import { couleurSegment, couleurRisque, SEGMENTS } from "./donnees.svelte";
  import { ouvrirClient } from "./etat.svelte";
  import { euros, pourcent, variation } from "./format";

  export type Coloration = "segment" | "evolution" | "risque";

  // Avec `etapes` (une heure par client, dans l'ordre de passage) : la carte d'une journée,
  // points numérotés et reliés, sans légende ni choix de couleur.
  let { clients, coloration = $bindable("segment"), hauteur = "62vh", choix = true, etapes }:
    { clients: Client[]; coloration?: Coloration; hauteur?: string; choix?: boolean; etapes?: string[] } = $props();

  const places = $derived(clients.filter((c) => c.latitude != null && c.longitude != null));
  const L = 900, H = 600;
  const MARGE = $derived(etapes ? 0.06 : 0.25);
  const bornes = $derived.by(() => {
    const lats = places.map((c) => c.latitude!), lons = places.map((c) => c.longitude!);
    if (!lats.length) return { o: -5, e: 8, s: 42, n: 51 };
    return { o: Math.min(...lons) - MARGE * 1.6, e: Math.max(...lons) + MARGE * 1.6, s: Math.min(...lats) - MARGE, n: Math.max(...lats) + MARGE };
  });
  // Projection simple : longitudes resserrées par le cosinus de la latitude moyenne.
  const k = $derived(Math.cos((((bornes.n + bornes.s) / 2) * Math.PI) / 180));
  const echelle = $derived(Math.min(L / ((bornes.e - bornes.o) * k), H / (bornes.n - bornes.s)));
  const x = (lon: number) => (lon - bornes.o) * k * echelle;
  const y = (lat: number) => (bornes.n - lat) * echelle;
  const largeur = $derived((bornes.e - bornes.o) * k * echelle);
  const haut = $derived((bornes.n - bornes.s) * echelle);
  // Taille d'un pixel d'écran en unités de la carte : les textes et les points gardent une taille lisible.
  let ecranL = $state(0), ecranH = $state(0);
  const px = $derived(ecranL && ecranH ? 1 / Math.min(ecranL / largeur, ecranH / haut) : Math.max(largeur, haut) / 700);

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

  // Une étiquette par ville, au-dessus de ses clients.
  const villes = $derived.by(() => {
    const groupes = new Map<string, Client[]>();
    for (const c of places) groupes.set(c.ville ?? "", [...(groupes.get(c.ville ?? "") ?? []), c]);
    return [...groupes].map(([nom, cs]) => ({
      nom, n: cs.length, ca: cs.reduce((s, c) => s + c.ca12, 0),
      x: cs.reduce((s, c) => s + x(c.longitude!), 0) / cs.length,
      y: Math.min(...cs.map((c) => y(c.latitude!))) - px * 22,
    }));
  });

  const rayon = (ca: number) => px * (6 + Math.sqrt(Math.max(ca, 0)) / 12);
  function teinte(c: Client): string {
    if (c.prospect) return "prospect";
    if (coloration === "risque") return couleurRisque(c.risque) || "verte";
    if (coloration === "evolution") {
      const v = variation(c.ca12, c.ca12_avant);
      return v == null ? "bleue" : v <= -15 ? "rouge" : v < 0 ? "ambre" : "verte";
    }
    return couleurSegment(c.segment) || "neutre";
  }
  const legendes: Record<Coloration, [string, string][]> = {
    segment: SEGMENTS.map((s) => [couleurSegment(s) || "neutre", s]),
    evolution: [["verte", "en hausse"], ["ambre", "baisse de moins de 15 %"], ["rouge", "baisse de 15 % ou plus"], ["bleue", "nouveau"]],
    risque: [["rouge", "risque élevé"], ["ambre", "risque moyen"], ["verte", "sans risque signalé"]],
  };

  const trajet = $derived(places.map((c) => `${x(c.longitude!).toFixed(1)},${y(c.latitude!).toFixed(1)}`).join(" "));
  let survole = $state<Client | null>(null);
</script>

<div class="conteneur">
  {#if choix && !etapes}
    <div class="ligne petit-texte choix" role="radiogroup" aria-label="Couleur des points">
      <span class="discret">Couleur :</span>
      {#each [["segment", "Segment"], ["evolution", "Évolution sur un an"], ["risque", "Risque"]] as [id, libelle]}
        <button class="pastille" class:choisie={coloration === id} role="radio" aria-checked={coloration === id}
          onclick={() => (coloration = id as Coloration)}>{libelle}</button>
      {/each}
    </div>
  {/if}
  <div class="zone">
    <svg viewBox={`0 0 ${largeur} ${haut}`} style:max-height={hauteur} bind:clientWidth={ecranL} bind:clientHeight={ecranH} role="img" aria-label="Carte des clients">
      {#each traces as d}<path {d} class="departement" />{/each}
      {#if etapes}
        <polyline points={trajet} class="trajet" stroke-width={px * 2.5} stroke-dasharray={`${px * 7} ${px * 5}`} />
        {#each places as c (c.nom)}
          {@const cx = x(c.longitude!)}
          {@const cy = y(c.latitude!)}
          <g class="etape" role="button" tabindex="0" aria-label={`${clients.indexOf(c) + 1}. ${c.nom}`} onclick={() => ouvrirClient(c.nom)}
            onmouseenter={() => (survole = c)} onmouseleave={() => (survole = null)}
            onfocus={() => (survole = c)} onblur={() => (survole = null)}
            onkeydown={(e) => e.key === "Enter" && ouvrirClient(c.nom)}>
            <circle {cx} {cy} r={px * 13} class="point {teinte(c)}" stroke-width={px * 2} />
            <text x={cx} y={cy} dy=".35em" text-anchor="middle" class="numero" font-size={px * 14}>{clients.indexOf(c) + 1}</text>
            <text x={cx} y={cy + px * 30} text-anchor="middle" class="ville" font-size={px * 14}>{c.nom}<tspan class="sous" x={cx} dy="1.2em" font-size={px * 12}>{etapes[clients.indexOf(c)] ?? ""}</tspan></text>
          </g>
        {/each}
      {:else}
      {#each [...places].sort((a, b) => b.ca12 - a.ca12) as c (c.nom)}
        <circle cx={x(c.longitude!)} cy={y(c.latitude!)} r={rayon(c.ca12)} class="point {teinte(c)}" stroke-width={px * 2}
          role="button" tabindex="0" aria-label={c.nom} onclick={() => ouvrirClient(c.nom)}
          onmouseenter={() => (survole = c)} onmouseleave={() => (survole = null)}
          onfocus={() => (survole = c)} onblur={() => (survole = null)}
          onkeydown={(e) => e.key === "Enter" && ouvrirClient(c.nom)} />
      {/each}
      {#each villes as v}
        <text x={v.x} y={v.y} class="ville" text-anchor="middle" font-size={px * 15}>{v.nom}<tspan class="sous" dx="6" font-size={px * 12}>{v.n} · {euros(v.ca)}</tspan></text>
      {/each}
      {/if}
    </svg>
    {#if survole}
      <div class="info carte">
        <strong>{survole.nom}</strong>
        <span class="second petit-texte">{survole.ville} · {survole.prospect ? "prospect" : survole.segment}</span>
        {#if !survole.prospect}
          <span class="petit-texte">{euros(survole.ca12)} sur 12 mois · <span class={(variation(survole.ca12, survole.ca12_avant) ?? 0) < 0 ? "baisse" : "hausse"}>{pourcent(variation(survole.ca12, survole.ca12_avant))}</span></span>
        {/if}
        {#if survole.risque}<span class="petit-texte">Risque {survole.risque.toLowerCase()}</span>{/if}
        {#if survole.echu}<span class="petit-texte baisse">{euros(survole.echu)} échus</span>{/if}
      </div>
    {/if}
  </div>
  {#if !etapes}
  <div class="ligne petit-texte legende">
    {#each legendes[coloration] as [c, libelle]}<span class="ligne"><span class="rond {c}"></span>{libelle}</span>{/each}
    <span class="ligne"><span class="rond prospect"></span>prospect</span>
    <span class="discret">· taille : CA sur 12 mois · cliquer un point ouvre la fiche</span>
  </div>
  {/if}
</div>

<style>
  .conteneur { display: flex; flex-direction: column; gap: 10px; }
  .choix { flex-wrap: wrap; }
  .zone { position: relative; }
  svg { width: 100%; display: block; }
  .departement { fill: var(--surface-2); stroke: var(--bord-fort); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .ville { font-weight: 700; fill: var(--texte); paint-order: stroke; stroke: var(--surface); stroke-width: .3em; stroke-linejoin: round; pointer-events: none; }
  .ville .sous { font-weight: 400; fill: var(--texte-2); }
  .point { fill: var(--texte-3); fill-opacity: .85; stroke: var(--surface); cursor: pointer; }
  .point:hover, .point:focus { fill-opacity: 1; stroke: var(--texte); outline: none; }
  .point.verte { fill: var(--vert); } .rond.verte { background: var(--vert); }
  .point.action { fill: var(--action); } .rond.action { background: var(--action); }
  .point.bleue { fill: var(--bleu); } .rond.bleue { background: var(--bleu); }
  .point.rouge { fill: var(--rouge); } .rond.rouge { background: var(--rouge); }
  .point.ambre { fill: var(--ambre); } .rond.ambre { background: var(--ambre); }
  .point.prospect { fill: var(--surface); stroke: var(--texte-2); stroke-dasharray: 3 2; }
  .trajet { fill: none; stroke: var(--action); stroke-linecap: round; opacity: .8; }
  .etape { cursor: pointer; outline: none; }
  .etape:hover .point, .etape:focus .point { stroke: var(--texte); fill-opacity: 1; }
  .numero { fill: var(--surface); font-weight: 800; pointer-events: none; }
  .legende { flex-wrap: wrap; gap: 6px 14px; }
  .rond { display: inline-block; width: 12px; height: 12px; border-radius: 50%; background: var(--texte-3); }
  .rond.prospect { background: none; border: 1.5px dashed var(--texte-2); }
  .info { position: absolute; top: 8px; right: 8px; display: flex; flex-direction: column; gap: 2px; padding: 10px 14px; box-shadow: var(--ombre-haute); pointer-events: none; min-width: 220px; }
</style>
