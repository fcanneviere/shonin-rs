<script lang="ts">
  // Noter une visite en une minute : le compte rendu, puis la suite promise avec une date proposée.
  import Icone from "./Icone.svelte";
  import { AUJOURDHUI, DANS_LA_FENETRE, noterVisite } from "./donnees.svelte";
  import { ui, annoncer } from "./etat.svelte";
  import { ajouterJours, jourBref } from "./format";

  const types = ["Visite", "Appel", "Rendez-vous", "Salon", "Livraison"];
  const delais = [
    { libelle: "Demain", jours: 1 },
    { libelle: "Dans une semaine", jours: 7 },
    { libelle: "Dans deux semaines", jours: 14 },
    { libelle: "Dans un mois", jours: 30 },
  ];

  let genre = $state("Visite");
  let compteRendu = $state("");
  let action = $state("");
  let echeance = $state<string | null>(null);
  let zone: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    if (ui.noter) {
      compteRendu = ui.noter.brouillon ?? "";
      action = "";
      echeance = null;
      genre = "Visite";
      setTimeout(() => zone?.focus(), 50);
    }
  });

  let envoi = $state(false);
  let erreur = $state<string | null>(null);

  async function enregistrer() {
    const nom = ui.noter!.client;
    envoi = true;
    erreur = null;
    try {
      await noterVisite({ client: nom, genre, compte_rendu: compteRendu.trim(), action: action.trim() || null, echeance });
      annoncer(DANS_LA_FENETRE ? `Visite chez ${nom} notée` : `Visite chez ${nom} notée (navigateur : rien n'est enregistré)`);
      ui.noter = null;
    } catch (e) {
      erreur = `La visite n'a pas été enregistrée : ${e}`;
    } finally {
      envoi = false;
    }
  }
</script>

{#if ui.noter}
  <div class="voile" onclick={() => (ui.noter = null)} role="presentation"></div>
  <div class="tiroir" role="dialog" aria-modal="true" aria-labelledby="titre-noter">
    <header class="ligne">
      <div class="espace">
        <div class="etiquette">Noter une visite · {jourBref(AUJOURDHUI)}</div>
        <h2 id="titre-noter">{ui.noter.client}</h2>
      </div>
      <button class="bouton icone discret" onclick={() => (ui.noter = null)} aria-label="Fermer"><Icone nom="fermer" /></button>
    </header>

    <div class="pile">
      <div class="ligne" role="radiogroup" aria-label="Type de contact" style="flex-wrap: wrap">
        {#each types as t}
          <button class="pastille" class:choisie={genre === t} role="radio" aria-checked={genre === t} onclick={() => (genre = t)}>{t}</button>
        {/each}
      </div>

      <div>
        <label class="titre-champ" for="cr">Ce qui s'est dit</label>
        <textarea id="cr" class="champ" bind:this={zone} bind:value={compteRendu}
          placeholder="Besoins, objections, ce qui a été proposé, l'ambiance…"></textarea>
        <p class="discret petit-texte ligne"><Icone nom="micro" taille={16} /> Pour dicter : Windows + H</p>
      </div>

      <div>
        <label class="titre-champ" for="action">La suite promise</label>
        <input id="action" class="champ" bind:value={action} placeholder="Ex. : envoyer une proposition sur les volumes" />
        <div class="ligne" style="flex-wrap: wrap; margin-top: 8px">
          {#each delais as d}
            {@const jour = ajouterJours(AUJOURDHUI, d.jours)}
            <button class="pastille" class:choisie={echeance === jour} onclick={() => (echeance = echeance === jour ? null : jour)}>
              {d.libelle} <span class="discret">· {jourBref(jour)}</span>
            </button>
          {/each}
        </div>
        <p class="discret petit-texte" style="margin-top: 6px">Une vente sans prochaine étape datée ralentit.</p>
      </div>
    </div>

    {#if erreur}<p class="carte rouge" role="alert">{erreur}</p>{/if}
    <footer class="ligne">
      <span class="espace"></span>
      <button class="bouton" onclick={() => (ui.noter = null)}>Annuler</button>
      <button class="bouton principal" onclick={enregistrer} disabled={!compteRendu.trim() || envoi}><Icone nom="coche" /> Enregistrer</button>
    </footer>
  </div>
{/if}

<style>
  .voile { position: fixed; inset: 0; background: rgb(0 0 0 / 30%); z-index: 45; }
  .tiroir {
    position: fixed; top: 0; right: 0; bottom: 0; width: min(520px, 100vw); z-index: 46; background: var(--surface);
    box-shadow: var(--ombre-haute); display: flex; flex-direction: column; gap: 20px; padding: 24px; overflow-y: auto;
  }
  .tiroir > .pile { flex: 1; }
  textarea { min-height: 180px !important; }
  .bouton:disabled { opacity: .5; cursor: not-allowed; }
</style>
