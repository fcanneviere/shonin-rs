<script lang="ts">
  // Avancement d'un objectif : réalisé, et repère de ce qui devrait être fait à ce jour.
  let { objectif: o, detail = false }: { objectif: Record<string, any>; detail?: boolean } = $props();

  const nombre = (t: unknown) => Number(String(t ?? "").replace(/[^\d,.-]/g, "").replace(",", ".")) || 0;
  const atteint = $derived(Math.min(100, Number(o["Atteint %"]) || 0));
  const cible = $derived(nombre(o["Cible"]));
  const attendu = $derived(cible ? Math.min(100, (nombre(o["Attendu à ce jour"]) / cible) * 100) : null);
  const couleur = $derived(o["Statut"] === "En retard" ? "rouge" : o["Statut"] === "Atteint" ? "verte" : o["Statut"] === "Dans les temps" ? "verte" : "");
</script>

<div class="objectif">
  <div class="ligne">
    <strong class="espace">{o["Objectif"]}</strong>
    <span class="pastille {couleur}">{o["Statut"]}</span>
  </div>
  <div class="jauge" role="progressbar" aria-valuenow={Math.round(atteint)} aria-valuemin="0" aria-valuemax="100"
    aria-label={`${o["Objectif"]} : ${Math.round(atteint)} % atteint`}>
    <div class="rempli {couleur}" style:width={`${atteint}%`}></div>
    {#if attendu != null}<div class="repere" style:left={`${attendu}%`} title="Attendu à ce jour"></div>{/if}
  </div>
  <p class="petit-texte second nombre">
    {o["Réalisé"]} sur {o["Cible"]} · attendu à ce jour {o["Attendu à ce jour"] ?? "—"}
    {#if detail}<br />Reste à faire : <strong>{o["Reste à faire"]}</strong>{#if o["Au carnet de commandes"]}, dont {o["Au carnet de commandes"]} au carnet de commandes{/if} · {o["Période"]} · {o["Périmètre"]}{/if}
  </p>
</div>

<style>
  .objectif { display: flex; flex-direction: column; gap: 6px; }
</style>
