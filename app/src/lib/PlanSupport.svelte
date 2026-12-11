<script lang="ts">
  // Plan du support de visite : quelles diapositives montrer, et dans quel ordre.
  // Le plan vient du support enregistré, retouches comprises ; Rust l'applique au fichier puis le montre.
  // Retirer une diapositive la masque seulement : elle reste dans le fichier et peut revenir.
  import Tiroir from "./Tiroir.svelte";
  import { planSupport, appliquerPlanSupport, demandePlanSupport, type DiapoPlan, type PropositionPlan } from "./donnees.svelte";

  let { client, fermer, applique }: { client: string; fermer: () => void; applique: () => void } = $props();

  let chemin = $state("");
  let diapos = $state<DiapoPlan[]>([]);
  let erreur = $state<string | null>(null);
  let occupe = $state(true);

  // Lu à l'ouverture du panneau, et de nouveau si le client change.
  $effect(() => {
    occupe = true;
    planSupport(client)
      .then((p) => { chemin = p.chemin; diapos = p.diapos; })
      .catch((e) => (erreur = String(e)))
      .finally(() => (occupe = false));
  });

  // Une phrase du commercial : le modèle propose un plan, que le commercial voit avant de l'appliquer.
  let demande = $state("");
  let reflexion = $state(false);
  let proposition = $state<PropositionPlan | null>(null);
  let avantProposition: DiapoPlan[] | null = null;

  function proposer() {
    reflexion = true;
    erreur = null;
    // Les demandes s'ajoutent les unes aux autres ; « Revenir » ramène au plan d'avant la première.
    const base = $state.snapshot(diapos);
    demandePlanSupport(demande, base)
      .then((p) => {
        proposition = p;
        if (p.choix) {
          avantProposition ??= base;
          diapos = p.choix.map(([id, montree]) => ({ ...base.find((d) => d.id === id)!, montree }));
          demande = "";
        }
      })
      .catch((e) => (erreur = String(e)))
      .finally(() => (reflexion = false));
  }

  function annulerProposition() {
    if (avantProposition) diapos = avantProposition;
    avantProposition = null;
    proposition = null;
  }

  // La couverture reste en tête : on ne déplace que ce qui suit.
  function deplacer(i: number, sens: -1 | 1) {
    const j = i + sens;
    if (j < 1 || j >= diapos.length) return;
    [diapos[i], diapos[j]] = [diapos[j], diapos[i]];
  }

  function appliquer() {
    occupe = true;
    erreur = null;
    appliquerPlanSupport(client, chemin, diapos.map((d) => [d.id, d.montree] as [string, boolean]))
      .then(() => { applique(); fermer(); })
      .catch((e) => (erreur = String(e)))
      .finally(() => (occupe = false));
  }
</script>

<Tiroir etiquette={client} titre="Plan du support" {erreur} {fermer}>
  <p class="discret petit-texte">
    Cochez ce que vous montrerez au client, et réglez l'ordre. Une diapositive décochée reste dans le support, hors du diaporama.
    Si la présentation est ouverte, enregistrez d'abord vos retouches : elle sera rechargée.
  </p>
  <div class="demande">
    <label class="titre-champ" for="demande-plan">Que voulez-vous changer ?</label>
    <div class="ligne">
      <input id="demande-plan" class="champ" bind:value={demande} disabled={reflexion || !diapos.length}
        placeholder="Par exemple : il est pressé, juste les nouveautés et les promos"
        onkeydown={(e) => e.key === "Enter" && demande.trim() && proposer()} />
      <button class="bouton" onclick={proposer} disabled={reflexion || !demande.trim() || !diapos.length}>
        {reflexion ? "Réflexion…" : "Proposer"}</button>
    </div>
    <p class="discret petit-texte">L'assistant choisit et ordonne les diapositives, sans rien écrire dessus. Vérifiez sa proposition avant de l'appliquer.</p>
  </div>
  {#if proposition?.refus}
    <p class="carte ambre" role="status">{proposition.refus}</p>
  {:else if proposition?.changements}
    <div class="carte bleue" role="status">
      <strong>Proposition :</strong>
      <ul>{#each proposition.changements as c}<li>{c}</li>{/each}</ul>
      {#each proposition.remarques ?? [] as r}<p class="petit-texte">{r}</p>{/each}
      <button class="bouton petit discret" onclick={annulerProposition}>Revenir au plan d'avant</button>
    </div>
  {/if}
  {#if occupe && !diapos.length}
    <p class="discret">Lecture du support…</p>
  {/if}
  <ol class="plan">
    {#each diapos as d, i (d.id)}
      <li class:retiree={!d.montree}>
        <label class="ligne espace">
          <input type="checkbox" bind:checked={d.montree} disabled={d.genre === "couverture"} />
          <span>{d.titre}</span>
        </label>
        {#if d.genre !== "couverture"}
          <span class="fleches">
            <button class="bouton icone discret" onclick={() => deplacer(i, -1)} disabled={i <= 1} aria-label="Monter {d.titre}">↑</button>
            <button class="bouton icone discret" onclick={() => deplacer(i, 1)} disabled={i === diapos.length - 1} aria-label="Descendre {d.titre}">↓</button>
          </span>
        {/if}
      </li>
    {/each}
  </ol>

  {#snippet pied()}
    <button class="bouton principal" onclick={appliquer} disabled={occupe || !diapos.length}>Appliquer et ouvrir</button>
    <button class="bouton" onclick={fermer}>Annuler</button>
  {/snippet}
</Tiroir>

<style>
  .plan { list-style: none; padding: 0; margin: 0; display: grid; gap: 6px; }
  .plan li { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border: 1px solid var(--bord); border-radius: var(--rayon); }
  .plan li.retiree span { color: var(--texte-3); text-decoration: line-through; }
  .plan label { flex: 1; gap: 10px; }
  .fleches { display: flex; gap: 2px; }
  .demande .ligne { gap: 8px; }
  .demande .champ { flex: 1; }
  .carte ul { margin: 6px 0; padding-left: 20px; }
</style>
