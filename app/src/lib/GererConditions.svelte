<script lang="ts">
  // Ajouter ou modifier une condition, sous le tableau des conditions (Produits > Conditions) ou sur la fiche d'un client.
  // Avec `client` : les conditions propres à ce client, et une nouvelle condition est pour lui.
  import Icone from "./Icone.svelte";
  import SaisieCondition from "./SaisieCondition.svelte";
  import { D, DANS_LA_FENETRE, lireConditionsSaisies, type ConditionSaisie, type ConditionsSaisies } from "./donnees.svelte";

  // `nouveau` : un bouton ailleurs (en-tête de la page) l'incrémente pour ouvrir une nouvelle condition.
  // `terminees` : montrer aussi les conditions terminées dans la liste à modifier.
  let { client = null, nouveau = 0, terminees = true }: { client?: string | null; nouveau?: number; terminees?: boolean } = $props();

  let donnees = $state<ConditionsSaisies | null>(null);
  let choisie = $state<number | null>(null);
  // Saisie : `undefined` fermée, `null` nouvelle condition, sinon celle qu'on modifie.
  let saisie = $state<ConditionSaisie | null | undefined>(undefined);

  // Relu après chaque saisie (les conditions de D changent).
  $effect(() => {
    if (!DANS_LA_FENETRE) return;
    void D.conditions;
    lireConditionsSaisies(client).then((d) => (donnees = d)).catch(() => (donnees = null));
  });
  $effect(() => {
    if (nouveau) saisie = null;
  });
  const liste = $derived((donnees?.conditions ?? []).filter((c) => terminees || !c.terminee));
</script>

{#if DANS_LA_FENETRE && donnees}
  <div class="ligne" style="flex-wrap: wrap; align-items: flex-end">
    {#if client}
      <button class="bouton petit" onclick={() => (saisie = null)}><Icone nom="plus" taille={18} /> Nouvelle condition pour ce client</button>
    {/if}
    {#if liste.length}
      <select class="champ espace" style="max-width: 420px" bind:value={choisie} aria-label={client ? "Condition propre à ce client" : "Modifier une condition"}>
        <option value={null}>{client ? "Condition propre à ce client" : "Modifier une condition"}</option>
        {#each liste as c}<option value={c.id}>{client ? c.saisie.libelle : c.nom}</option>{/each}
      </select>
      <button class="bouton petit" disabled={choisie === null} onclick={() => (saisie = liste.find((c) => c.id === choisie)?.saisie)}>
        <Icone nom="crayon" taille={16} /> Modifier
      </button>
    {/if}
  </div>
  {#if saisie !== undefined}
    <SaisieCondition condition={saisie} {donnees} {client} fermer={() => { saisie = undefined; choisie = null; }} />
  {/if}
{/if}
