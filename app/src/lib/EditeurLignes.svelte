<script lang="ts">
  // Les lignes d'un client à modifier (interlocuteurs, incidents, concurrents), comme les tableaux modifiables de la maquette :
  // chaque ligne est une petite fiche ; on en ajoute, on en retire, puis on enregistre le tout. Rust écarte les lignes incomplètes.
  import { untrack } from "svelte";
  import Icone from "./Icone.svelte";
  import Tiroir from "./Tiroir.svelte";
  import { remplacerLignesClient } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  type Colonne = { cle: string; titre: string; genre?: "texte" | "date" | "choix" | "liste" | "case"; options?: string[]; requis?: boolean; defaut?: unknown };
  let { client, table, titre, aide = "", colonnes, lignes, ajouter = false, fermer }:
    { client: string; table: "contacts" | "incidents" | "concurrence"; titre: string; aide?: string; colonnes: Colonne[];
      lignes: Record<string, any>[]; ajouter?: boolean; fermer: () => void } = $props();

  const vide = () => Object.fromEntries(untrack(() => colonnes).map((c) => [c.cle, c.defaut ?? (c.genre === "case" ? false : null)]));
  // `ajouter` : ouvre avec une ligne neuve en tête (le bouton « Noter » d'un incident).
  let edition = $state(untrack(() => [...(ajouter ? [vide()] : []), ...structuredClone($state.snapshot(lignes))]));
  let erreur = $state<string | null>(null);
  let envoi = $state(false);

  async function enregistrer() {
    envoi = true;
    erreur = null;
    try {
      const n = await remplacerLignesClient(client, table, $state.snapshot(edition));
      annoncer(`${titre} : ${n} ligne${n > 1 ? "s" : ""} enregistrée${n > 1 ? "s" : ""}`);
      fermer();
    } catch (e) {
      erreur = String(e);
    } finally {
      envoi = false;
    }
  }
</script>

<Tiroir etiquette={client} {titre} {erreur} {fermer}>
  {#if aide}<p class="discret petit-texte">{aide}</p>{/if}
  {#each edition as l, i}
    <div class="ligne-saisie pile-serree">
      {#each colonnes as c (c.cle)}
        {#if c.genre === "case"}
          <label class="ligne petit-texte"><input type="checkbox" bind:checked={l[c.cle]} /> {c.titre}</label>
        {:else}
          <div>
            <label class="petit-texte second" for={`${table}-${i}-${c.cle}`}>{c.titre}{c.requis ? " (obligatoire)" : ""}</label>
            {#if c.genre === "date"}
              <input id={`${table}-${i}-${c.cle}`} class="champ" type="date" bind:value={l[c.cle]} />
            {:else if c.genre === "choix"}
              <select id={`${table}-${i}-${c.cle}`} class="champ" bind:value={l[c.cle]}>
                {#if !c.requis}<option value={null}>—</option>{/if}
                {#each c.options ?? [] as o}<option value={o}>{o}</option>{/each}
              </select>
            {:else if c.genre === "liste"}
              <input id={`${table}-${i}-${c.cle}`} class="champ" list={`${table}-${c.cle}-liste`} bind:value={l[c.cle]} />
            {:else}
              <input id={`${table}-${i}-${c.cle}`} class="champ" bind:value={l[c.cle]} />
            {/if}
          </div>
        {/if}
      {/each}
      <button class="bouton petit discret" style="align-self: flex-end" onclick={() => edition.splice(i, 1)}><Icone nom="poubelle" taille={16} /> Retirer</button>
    </div>
  {:else}
    <p class="discret">Aucune ligne.</p>
  {/each}
  {#each colonnes.filter((c) => c.genre === "liste") as c}
    <datalist id={`${table}-${c.cle}-liste`}>{#each c.options ?? [] as o}<option value={o}></option>{/each}</datalist>
  {/each}
  <button class="bouton petit" style="align-self: flex-start" onclick={() => edition.push(vide())}><Icone nom="plus" taille={18} /> Ajouter une ligne</button>
  {#snippet pied()}
    <span class="espace"></span>
    <button class="bouton" onclick={fermer}>Annuler</button>
    <button class="bouton principal" onclick={enregistrer} disabled={envoi}><Icone nom="coche" /> Enregistrer</button>
  {/snippet}
</Tiroir>

<style>
  .ligne-saisie { border-left: 3px solid var(--action); padding-left: 12px; }
</style>
