<script lang="ts">
  // Les objectifs, comme la page de la maquette : en cours, à venir, terminés ; dans chacun, une section par portée.
  // Avancement, phrases et projection viennent de Rust (`calculs::pages::objectifs`) ; l'écran les range et les affiche.
  import Icone from "./Icone.svelte";
  import SaisieObjectif from "./SaisieObjectif.svelte";
  import { D, DANS_LA_FENETRE, lireObjectifs, type ObjectifSaisie, type PageObjectifs } from "./donnees.svelte";
  import { perimetre } from "./etat.svelte";
  import { md } from "./texte";

  // `nouveau` : le bouton « Nouvel objectif » de l'en-tête l'incrémente pour ouvrir la saisie.
  let { nouveau = 0 }: { nouveau?: number } = $props();

  let page = $state<PageObjectifs | null>(null);
  let erreur = $state("");
  let groupe = $state("En cours");
  // Saisie : `undefined` fermée, `null` nouvel objectif, sinon celui qu'on modifie.
  let saisie = $state<ObjectifSaisie | null | undefined>(undefined);

  // Relu quand le commercial choisi change, et après chaque saisie (les objectifs de D changent).
  $effect(() => {
    if (!DANS_LA_FENETRE) return;
    void D.objectifs;
    lireObjectifs(perimetre.commercial).then((p) => (page = p)).catch((e) => (erreur = String(e)));
  });
  $effect(() => {
    if (nouveau) saisie = null;
  });

  const COULEURS: Record<string, string> = { "Atteint": "verte", "Dans les temps": "verte", "En retard": "ambre", "Non atteint": "rouge", "En cours": "bleue" };
  const vide = $derived(page ? page.groupes.every((g) => !g.nombre) : false);
  const choisi = $derived(page?.groupes.find((g) => g.nom === groupe));
</script>

{#if !DANS_LA_FENETRE}
  <p class="vide">Les objectifs se calculent dans la fenêtre Shonin : ce navigateur n'a pas accès à la base.</p>
{:else if erreur}
  <p class="erreur">{erreur}</p>
{:else if !page}
  <p class="discret">Calcul des objectifs…</p>
{:else if vide}
  <p class="vide">Aucun objectif. Créez le premier : global, par famille, par produit, par type de client, par groupement…</p>
{:else}
  <p class="discret petit-texte">{page.aide}</p>
  <div class="onglets" role="tablist" aria-label="Objectifs">
    {#each page.groupes as g}
      <button role="tab" aria-selected={groupe === g.nom} onclick={() => (groupe = g.nom)}>{g.nom} ({g.nombre})</button>
    {/each}
  </div>
  {#if choisi && !choisi.nombre}
    <p class="vide">Aucun objectif ici.</p>
  {:else if choisi}
    {#each choisi.sections as s (s.section)}
      <section>
        <h2 style="margin-bottom: 10px">{s.section}</h2>
        <div class="grille-objectifs">
          {#each s.objectifs as o (o.id)}
            <div class="carte pile-serree">
              <div class="ligne">
                <strong class="espace">{o.libelle}</strong>
                <span class="pastille {COULEURS[o.statut] ?? ''}">{o.statut}</span>
              </div>
              <span class="second petit-texte">{o.mesure} · {o.perimetre} · {o.periode}</span>
              <div class="jauge" role="progressbar" aria-valuenow={Math.round(o.progression * 100)} aria-valuemin="0" aria-valuemax="100"
                aria-label={`${o.libelle} : avancement`}>
                <div class="rempli {COULEURS[o.statut] ?? ''}" style:width={`${o.progression * 100}%`}></div>
              </div>
              <div class="md">{@html md(o.texte)}</div>
              {#if o.projection}<p class="second petit-texte md">{@html md(o.projection + ".")}</p>{/if}
              <button class="bouton petit discret" style="align-self: flex-start" onclick={() => (saisie = o.saisie)}>
                <Icone nom="crayon" taille={16} /> Modifier
              </button>
            </div>
          {/each}
        </div>
      </section>
    {/each}
  {/if}
{/if}

{#if page && saisie !== undefined}
  <SaisieObjectif objectif={saisie} {page} fermer={() => (saisie = undefined)} />
{/if}

<style>
  .grille-objectifs { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 14px; margin-bottom: 20px; }
</style>
