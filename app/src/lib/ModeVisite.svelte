<script lang="ts">
  // Plein écran, gros caractères : ce qu'il faut avoir sous les yeux chez le client, sans fouiller.
  import Icone from "./Icone.svelte";
  import { client as trouver } from "./donnees.svelte";
  import { ui } from "./etat.svelte";
  import { preparation } from "./preparation";
  import { enLigne, puces, titreEtTexte } from "./texte";
  import { questionsCochees } from "./visite.svelte";

  const nom = $derived(ui.modeVisite);
  const c = $derived(nom ? trouver(nom) : undefined);
  const p = $derived(nom ? preparation(nom) : null);
  const aRegler = $derived(puces(p?.parTitre.get("À régler d'abord")?.corps ?? "").map(titreEtTexte));
  const points = $derived(puces(p?.parTitre.get("Points à aborder")?.corps ?? "").map(titreEtTexte));
  const aProposer = $derived(points.filter((x) => /proposer|arguments|palier/i.test(x.titre)));
  const questions = $derived(puces(p?.parTitre.get("Questions à poser")?.corps ?? ""));
  const aRecommander = $derived((p?.produits ?? []).filter((x) => x["À voir"] !== "À jour"));

  function terminer() {
    const posees = questions.filter((_, i) => questionsCochees.has(`${nom}|${i}`)).map((q) => q.replace(/[«»*]/g, "").trim());
    ui.noter = { client: nom!, brouillon: posees.length ? `Questions posées :\n${posees.map((q) => `- ${q}`).join("\n")}\n\n` : "" };
    ui.modeVisite = null;
  }

  function touche(e: KeyboardEvent) {
    if (e.key === "Escape" && ui.modeVisite) ui.modeVisite = null;
  }
</script>

<svelte:window onkeydown={touche} />

{#if nom && c && p}
  <div class="plein" role="dialog" aria-modal="true" aria-label={`Mode visite : ${nom}`}>
    <header class="haut">
      <div class="espace">
        <div class="etiquette">Mode visite</div>
        <h1>{nom}</h1>
        <p class="second">{c.contact}{c.fonction ? `, ${c.fonction.toLowerCase()}` : ""}</p>
      </div>
      <button class="bouton principal" onclick={terminer}><Icone nom="coche" /> Terminer et noter</button>
      <button class="bouton icone" onclick={() => (ui.modeVisite = null)} aria-label="Fermer le mode visite"><Icone nom="fermer" /></button>
    </header>

    <div class="contenu">
      {#if aRegler.length}
        <section class="bloc rouge">
          <h2><Icone nom="alerte" /> À régler d'abord</h2>
          {#each aRegler as x}<p><strong>{x.titre}</strong> — {@html enLigne(x.texte)}</p>{/each}
        </section>
      {/if}

      <section class="bloc">
        <h2><Icone nom="question" /> Questions à poser</h2>
        {#each questions as q, i}
          {@const cle = `${nom}|${i}`}
          <label class="question">
            <input type="checkbox" checked={questionsCochees.has(cle)}
              onchange={(e) => (e.currentTarget.checked ? questionsCochees.add(cle) : questionsCochees.delete(cle))} />
            <span>{@html enLigne(q)}</span>
          </label>
        {/each}
      </section>

      {#if aProposer.length}
        <section class="bloc">
          <h2><Icone nom="paquet" /> À proposer</h2>
          {#each aProposer as x}<p><strong>{x.titre}</strong> — {@html enLigne(x.texte)}</p>{/each}
        </section>
      {/if}

      {#if aRecommander.length}
        <section class="bloc">
          <h2><Icone nom="horloge" /> Ses produits à revoir</h2>
          {#each aRecommander as x}
            <p><strong>{x.Produit}</strong> — {x["À voir"].toLowerCase()}{x["Disponibilité"] ? ` · ${x["Disponibilité"]}` : ""}{x.Condition ? ` · ${x.Condition}` : ""}</p>
          {/each}
        </section>
      {/if}
    </div>
  </div>
{/if}

<style>
  .plein { position: fixed; inset: 0; z-index: 40; background: var(--fond); display: flex; flex-direction: column; font-size: 18px; }
  .haut { display: flex; align-items: center; gap: 12px; padding: 20px 32px; background: var(--surface); border-bottom: 1px solid var(--bord); }
  .haut h1 { font-size: 30px; }
  .contenu { flex: 1; overflow-y: auto; padding: 24px 32px 48px; display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 20px; align-content: start; }
  .bloc { background: var(--surface); border: 1px solid var(--bord); border-radius: 14px; padding: 22px; display: flex; flex-direction: column; gap: 10px; }
  .bloc.rouge { border-left: 6px solid var(--rouge); grid-column: 1 / -1; }
  .bloc h2 { display: flex; align-items: center; gap: 10px; font-size: 21px; margin-bottom: 4px; }
  .question { display: flex; gap: 14px; padding: 12px 0; border-top: 1px solid var(--bord); cursor: pointer; line-height: 1.45; }
  .question input { width: 28px; height: 28px; accent-color: var(--action); flex: none; }
  .question input:checked + span { color: var(--texte-3); text-decoration: line-through; }
</style>
