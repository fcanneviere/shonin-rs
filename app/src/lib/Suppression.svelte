<script lang="ts">
  // Deux gestes pour supprimer, comme la maquette : cocher, puis valider.
  import Icone from "./Icone.svelte";

  let { supprimer }: { supprimer: () => void } = $props();
  let sur = $state(false);
</script>

<div class="ligne" style="flex-wrap: wrap">
  <label class="ligne espace petit-texte"><input type="checkbox" bind:checked={sur} /> Je veux supprimer cet élément</label>
  <button class="bouton petit" disabled={!sur} onclick={supprimer}><Icone nom="poubelle" taille={18} /> Supprimer</button>
</div>
