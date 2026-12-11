<script lang="ts">
  // Plusieurs noms choisis dans une liste : chaque choix devient une pastille qu'on retire d'un clic.
  // On tape le début d'un nom, la liste propose ; Entrée ou un choix dans la liste l'ajoute.
  import Icone from "./Icone.svelte";

  let { id, titre, noms, choisis = $bindable([]), vide = "Aucun" }:
    { id: string; titre: string; noms: string[]; choisis?: string[]; vide?: string } = $props();

  let saisie = $state("");
  const restants = $derived(noms.filter((n) => !choisis.includes(n)));

  function ajouter() {
    const t = saisie.trim().toLowerCase();
    const nom = noms.find((n) => n.toLowerCase() === t);
    if (nom && !choisis.includes(nom)) choisis = [...choisis, nom];
    if (nom) saisie = "";
  }
</script>

<div>
  <label class="titre-champ" for={id}>{titre}</label>
  <div class="ligne" style="flex-wrap: wrap; gap: 6px; margin-bottom: 6px">
    {#each choisis as c (c)}
      <button class="pastille choisie" onclick={() => (choisis = choisis.filter((x) => x !== c))} aria-label={`Retirer ${c}`}>
        {c} <Icone nom="fermer" taille={14} />
      </button>
    {:else}
      <span class="discret petit-texte">{vide}</span>
    {/each}
  </div>
  <input {id} class="champ" list={`${id}-liste`} bind:value={saisie} placeholder="Taper pour chercher…"
    oninput={() => restants.some((n) => n === saisie) && ajouter()}
    onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); ajouter(); } }} />
  <datalist id={`${id}-liste`}>
    {#each restants as n}<option value={n}></option>{/each}
  </datalist>
</div>
