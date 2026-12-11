<script lang="ts">
  // Conditions d'un client, calculées par Rust (celles du client, de son groupement et de tous, face à ses commandes),
  // présentées une par une : le tableau entier ne tient pas dans la colonne de la fiche.
  import Icone from "./Icone.svelte";
  import { DANS_LA_FENETRE, analyse, type Analyse } from "./donnees.svelte";
  import { md } from "./texte";

  let { client }: { client: string } = $props();

  let r = $state<Analyse | null>(null);
  let erreur = $state("");

  $effect(() => {
    if (!DANS_LA_FENETRE) return;
    analyse({ outil: "conditions_client", client: [client] }).then((x) => { r = x; erreur = ""; }).catch((e) => (erreur = String(e)));
  });

  /// Les lignes du tableau, en objets par nom de colonne.
  const conditions = $derived.by(() => {
    const t = r?.tableau;
    if (!t) return [];
    return t.lignes.map((l) => Object.fromEntries(t.colonnes.map((c, i) => [c, l[i]])) as Record<string, string | number | null>);
  });
</script>

{#if !DANS_LA_FENETRE}
  <p class="discret">Les conditions se calculent dans la fenêtre Shonin.</p>
{:else if erreur}
  <p class="erreur">{erreur}</p>
{:else if r}
  <div class="pile-serree">
    <div class="md">{@html md(r.texte)}</div>
    {#each conditions as k}
      <div class="condition">
        <div class="ligne">
          <strong class="espace">{k["Condition"]}</strong>
          <span class="pastille {k['État'] === 'En cours' ? 'verte' : ''}">{k["État"]}</span>
        </div>
        <p class="second petit-texte">{k["Avantage"]} · {k["Sur"]} · {k["Pour"]} · {k["Validité"]}{k["Remarque"] ? ` · ${k["Remarque"]}` : ""}</p>
        {#if k["À voir"]}<p class="petit-texte">{k["À voir"]}</p>{/if}
        {#if k["Sous le plancher"]}<p class="petit-texte alerte"><Icone nom="alerte" taille={14} /> Sous le prix plancher : {k["Sous le plancher"]}</p>{/if}
      </div>
    {/each}
    <p class="calcul"><Icone nom="info" taille={14} /> Calcul : {r.calcul}</p>
  </div>
{:else}
  <p class="discret">Calcul en cours…</p>
{/if}

<style>
  .condition { border-top: 1px solid var(--bord); padding-top: 10px; display: flex; flex-direction: column; gap: 4px; }
  .condition p { margin: 0; }
  .alerte { color: var(--ambre, var(--texte-2)); display: flex; align-items: center; gap: 4px; }
  .calcul { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; }
  .erreur { color: var(--rouge); }
</style>
