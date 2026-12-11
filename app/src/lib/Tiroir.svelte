<script lang="ts">
  // Un panneau de saisie ouvert sur le côté de l'écran, comme « Noter une visite » : titre, champs, erreur, boutons.
  import type { Snippet } from "svelte";
  import Icone from "./Icone.svelte";

  let { etiquette, titre, erreur = null, fermer, children, pied }:
    { etiquette: string; titre: string; erreur?: string | null; fermer: () => void; children: Snippet; pied: Snippet } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && fermer()} />
<div class="voile" onclick={fermer} role="presentation"></div>
<div class="tiroir" role="dialog" aria-modal="true" aria-labelledby="titre-tiroir">
  <header class="ligne">
    <div class="espace">
      <div class="etiquette">{etiquette}</div>
      <h2 id="titre-tiroir">{titre}</h2>
    </div>
    <button class="bouton icone discret" onclick={fermer} aria-label="Fermer"><Icone nom="fermer" /></button>
  </header>
  <div class="pile">{@render children()}</div>
  {#if erreur}<p class="carte rouge" role="alert">{erreur}</p>{/if}
  <footer class="ligne">{@render pied()}</footer>
</div>

<style>
  .voile { position: fixed; inset: 0; background: rgb(0 0 0 / 30%); z-index: 45; }
  .tiroir {
    position: fixed; top: 0; right: 0; bottom: 0; width: min(560px, 100vw); z-index: 46; background: var(--surface);
    box-shadow: var(--ombre-haute); display: flex; flex-direction: column; gap: 20px; padding: 24px; overflow-y: auto;
  }
  .tiroir > .pile { flex: 1; }
  .tiroir :global(.bouton:disabled) { opacity: .5; cursor: not-allowed; }
</style>
