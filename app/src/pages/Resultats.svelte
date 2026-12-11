<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import Jauge from "../lib/Jauge.svelte";
  import BarresMois from "../lib/BarresMois.svelte";
  import VueEnsemble from "./VueEnsemble.svelte";
  import AnalyseRust from "../lib/AnalyseRust.svelte";
  import { ANNEE, AUJOURDHUI, D, ventesMoisVisibles } from "../lib/donnees.svelte";
  import { aller, perimetre, ui } from "../lib/etat.svelte";
  import { jourCourt } from "../lib/format";
  import { md } from "../lib/texte";

  let { onglet }: { onglet: string } = $props();

  const statuts = ["En retard", "En cours", "Dans les temps", "Atteint"];
  const objectifs = $derived(
    D.objectifs.filter((o) => !perimetre.commercial || o["Périmètre"] === "Global" || String(o["Périmètre"]).includes(perimetre.commercial)),
  );
  const mois = $derived.by(() => {
    const v = ventesMoisVisibles();
    return Array.from({ length: 12 }, (_, i) => ({
      mois: i + 1,
      ca: v.filter((x) => x.annee === ANNEE && x.mois === i + 1).reduce((s, x) => s + x.ca, 0),
      ca_avant: v.filter((x) => x.annee === ANNEE - 1 && x.mois === i + 1).reduce((s, x) => s + x.ca, 0),
    }));
  });
  const analyses = [
    { titre: "Fidélité", texte: "Part du CA conservée d'une année sur l'autre, clients gardés, perdus et nouveaux.", question: "Quelle est la rétention de mes clients ?" },
    { titre: "Cohortes", texte: "Les clients groupés par année de première commande, et leur CA chaque année.", question: "Cohortes de clients" },
    { titre: "Segments", texte: "Récence, fréquence et montant de chaque client, et que faire.", question: "Segmente mes clients" },
    { titre: "Remises à revoir", texte: "Remises plus fortes que pour les clients du même type, et ce qu'elles coûtent.", question: "Quels clients ont des remises trop fortes ?" },
    { titre: "Marges et prix plancher", texte: "Marge par client, produit ou famille, et ventes sous le prix plancher.", question: "Quelle est ma marge ?" },
    { titre: "Carnet de commandes", texte: "Commandé et pas encore facturé : à livrer, livré à facturer.", question: "Mon carnet de commandes" },
    { titre: "Tableau croisé", texte: "Lignes et colonnes au choix, export Excel.", question: "" },
    { titre: "Questions posées", texte: "Le journal de l'assistant : ce qui a été compris, confirmé, refusé.", question: "" },
  ];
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
    {#if onglet === "objectifs"}<button class="bouton"><Icone nom="plus" /> Nouvel objectif</button>{/if}
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}<button role="tab" aria-selected={onglet === o.id} onclick={() => aller("resultats", o.id)}>{o.libelle}</button>{/each}
  </div>

  {#if onglet === "ensemble"}
    <VueEnsemble />

  {:else if onglet === "objectifs"}
    {#each statuts as s}
      {@const ici = objectifs.filter((o) => o["Statut"] === s)}
      {#if ici.length}
        <section>
          <h2 class="ligne" style="margin-bottom: 10px">{s} <span class="pastille">{ici.length}</span></h2>
          <div class="grille-objectifs">
            {#each ici as o}<div class="carte"><Jauge objectif={o} detail /></div>{/each}
          </div>
        </section>
      {/if}
    {/each}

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
    <p class="discret petit-texte">Dans le produit : carnet de commandes, détail des commandes, remises, marges et prix plancher, avec la période et le détail (client, produit, famille, ville, groupement, commercial) choisis en haut de l'écran.</p>

  {:else if onglet === "equipe"}
    <section class="carte"><AnalyseRust outil="equipe" titre={false} /></section>

  {:else if onglet === "analyses"}
    <div class="grille-cartes">
      {#each analyses as a}
        <section class="carte pile-serree">
          <h2>{a.titre}</h2>
          <p class="second">{a.texte}</p>
          <div class="ligne" style="margin-top: auto">
            <button class="bouton petit">Ouvrir</button>
            {#if a.question}<button class="bouton petit discret" onclick={() => demander(a.question)}><Icone nom="etincelle" taille={16} /> Demander</button>{/if}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<style>
  .grille-objectifs { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 14px; margin-bottom: 20px; }
  .calcul { font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; margin-top: 12px; }
</style>
