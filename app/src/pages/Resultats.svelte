<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import BarresMois from "../lib/BarresMois.svelte";
  import VueEnsemble from "./VueEnsemble.svelte";
  import AnalyseRust from "../lib/AnalyseRust.svelte";
  import PageObjectifs from "../lib/PageObjectifs.svelte";
  import AnalyseOuverte, { ANALYSES } from "../lib/AnalyseOuverte.svelte";
  import { ANNEE, AUJOURDHUI, D, totaux } from "../lib/donnees.svelte";
  import { aller, ui } from "../lib/etat.svelte";
  import { jourCourt } from "../lib/format";
  import { md } from "../lib/texte";

  let { onglet, detail = "" }: { onglet: string; detail?: string } = $props();
  const ouverte = $derived(onglet === "analyses" ? ANALYSES.find((a) => a.id === detail) : undefined);
  let nouvelObjectif = $state(0);

  const mois = $derived(totaux().mois);
  const onglets = [
    { id: "ensemble", libelle: "Vue d'ensemble" },
    { id: "objectifs", libelle: "Objectifs" },
    { id: "chiffres", libelle: "Mes chiffres" },
    { id: "equipe", libelle: "Équipe" },
    { id: "analyses", libelle: "Analyses" },
  ];
  function demander(q: string) {
    ui.question = q;
    ui.assistant = true;
  }
</script>

<div class="pile">
  <header class="ligne-large">
    <h1 class="espace">Tableau de bord</h1>
    {#if onglet === "objectifs"}<button class="bouton" onclick={() => nouvelObjectif++}><Icone nom="plus" /> Nouvel objectif</button>{/if}
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}<button role="tab" aria-selected={onglet === o.id} onclick={() => aller("resultats", o.id)}>{o.libelle}</button>{/each}
  </div>

  {#if onglet === "ensemble"}
    <VueEnsemble />

  {:else if onglet === "objectifs"}
    <PageObjectifs nouveau={nouvelObjectif} />

  {:else if onglet === "chiffres"}
    <div class="grille-2">
      <section class="carte">
        <div class="carte-titre"><Icone nom="resultats" /><h2>Chiffre d'affaires mois par mois</h2></div>
        <BarresMois {mois} />
      </section>
      <section class="carte">
        <div class="carte-titre"><Icone nom="euro" /><h2>{D.chiffre_affaires.titre}</h2></div>
        <div class="md">{@html md(D.chiffre_affaires.texte)}</div>
        <p class="calcul">Calcul : {D.chiffre_affaires.calcul ?? `Chiffre d'affaires · du 01/01/${ANNEE} au ${jourCourt(AUJOURDHUI)} · toutes les ventes`}</p>
      </section>
    </div>
    <p class="discret petit-texte">Carnet de commandes, détail des commandes, remises, marges et prix plancher : voir l'onglet Analyses.</p>

  {:else if onglet === "equipe"}
    <section class="carte"><AnalyseRust outil="equipe" titre={false} /></section>

  {:else if onglet === "analyses" && ouverte}
    <div class="ligne">
      <button class="bouton petit discret" onclick={() => aller("resultats", "analyses")}><Icone nom="gauche" taille={16} /> Analyses</button>
      <h2 class="espace">{ouverte.titre}</h2>
      {#if ouverte.question}<button class="bouton petit discret" onclick={() => demander(ouverte.question)}><Icone nom="etincelle" taille={16} /> Demander</button>{/if}
    </div>
    <AnalyseOuverte id={ouverte.id} />

  {:else if onglet === "analyses"}
    <div class="grille-cartes">
      {#each ANALYSES as a}
        <section class="carte pile-serree">
          <h2>{a.titre}</h2>
          <p class="second">{a.texte}</p>
          <div class="ligne" style="margin-top: auto">
            <button class="bouton petit" onclick={() => aller("resultats", "analyses", a.id)}>Ouvrir</button>
            {#if a.question}<button class="bouton petit discret" onclick={() => demander(a.question)}><Icone nom="etincelle" taille={16} /> Demander</button>{/if}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<style>
  .calcul { font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; margin-top: 12px; }
</style>
