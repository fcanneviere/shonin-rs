<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import { D, AUJOURDHUI } from "../lib/donnees";
  import { aller, ouvrirProduit } from "../lib/etat.svelte";
  import { euros, jourCourt } from "../lib/format";

  let { onglet }: { onglet: string } = $props();
  let recherche = $state("");
  let famille = $state<string | null>(null);

  const familles = [...new Set(D.produits.map((p) => p.famille))];
  const nbArguments = (nom: string) => D.arguments.filter((a) => a.produit === nom).length;
  const etatFiche = (p: Record<string, any>) =>
    p.presentation && nbArguments(p.produit) ? { libelle: "Fiche complète", couleur: "verte" } : { libelle: "À compléter", couleur: "ambre" };
  const liste = $derived(
    D.produits.filter((p) => (!famille || p.famille === famille) && (!recherche || p.produit.toLowerCase().includes(recherche.toLowerCase()))),
  );
  const onglets = [
    { id: "catalogue", libelle: "Catalogue" },
    { id: "operations", libelle: "Opérations" },
    { id: "conditions", libelle: "Conditions commerciales" },
  ];
  const portee = (k: Record<string, any>) => [...(k.familles ?? []), ...(k.produits ?? [])].join(", ") || "toute la gamme";
</script>

<div class="pile">
  <header class="ligne-large">
    <h1 class="espace">Produits</h1>
    <button class="bouton"><Icone nom="plus" /> {onglet === "operations" ? "Nouvelle opération" : onglet === "conditions" ? "Nouvelle condition" : "Nouveau produit"}</button>
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}<button role="tab" aria-selected={onglet === o.id} onclick={() => aller("produits", o.id)}>{o.libelle}</button>{/each}
  </div>

  {#if onglet === "catalogue"}
    <div class="ligne-large">
      <label class="recherche">
        <Icone nom="chercher" taille={18} /><span class="sr">Chercher un produit</span>
        <input bind:value={recherche} placeholder="Chercher un produit" />
      </label>
      <div class="ligne" style="flex-wrap: wrap">
        <button class="pastille" class:choisie={!famille} onclick={() => (famille = null)}>Toutes</button>
        {#each familles as f}<button class="pastille" class:choisie={famille === f} onclick={() => (famille = f)}>{f}</button>{/each}
      </div>
    </div>
    <div class="grille-cartes">
      {#each liste as p (p.produit)}
        {@const e = etatFiche(p)}
        <button class="carte cliquable produit" onclick={() => ouvrirProduit(p.produit)}>
          <span class="etiquette">{p.famille} · {p.conditionnement ?? ""}</span>
          <strong class="nom">{p.produit}</strong>
          <span class="ligne"><span class="chiffre moyen">{euros(p.prix)}</span><span class="discret petit-texte">HT, tarif</span></span>
          <span class="second petit-texte">{p.ca12 ? `${euros(p.ca12)} sur 12 mois · ${p.clients12} clients` : "Pas encore vendu"}</span>
          <span class="ligne" style="flex-wrap: wrap">
            <span class="pastille {e.couleur}">{e.libelle}</span>
            {#if p.rupture && p.rupture >= AUJOURDHUI}<span class="pastille rouge">Rupture jusqu'au {jourCourt(p.rupture)}</span>{/if}
          </span>
        </button>
      {/each}
    </div>

  {:else if onglet === "operations"}
    <div class="grille-cartes">
      {#each D.operations as o}
        {@const enCours = o.debut <= AUJOURDHUI && o.fin >= AUJOURDHUI}
        <section class="carte pile-serree">
          <div class="ligne"><strong class="espace">{o.libelle}</strong><span class="pastille {enCours ? 'verte' : ''}">{enCours ? "En cours" : o.fin < AUJOURDHUI ? "Terminée" : "À venir"}</span></div>
          <span class="second petit-texte">du {jourCourt(o.debut)} au {jourCourt(o.fin)} · {portee(o)}</span>
          <button class="bouton petit" style="align-self: flex-start">Bilan de l'opération</button>
        </section>
      {/each}
    </div>
    <p class="discret petit-texte">Le bilan compare les commandes pendant l'opération au rythme des 8 semaines d'avant, la même durée après, les autres produits des familles, et l'année précédente (maquette, onglet Opérations).</p>

  {:else if onglet === "conditions"}
    <section class="carte" style="padding: 6px 0">
      <table class="tableau">
        <thead><tr><th style="padding-left: 18px">Condition</th><th>Pour</th><th>Sur</th><th>Ce qu'elle donne</th><th>Dates</th></tr></thead>
        <tbody>
          {#each D.conditions as k}
            <tr>
              <td style="padding-left: 18px"><strong>{k.libelle}</strong>{#if k.remarque}<br /><span class="discret petit-texte">{k.remarque}</span>{/if}</td>
              <td>{k.client ?? k.groupement ?? "Tous les clients"}</td>
              <td>{portee(k)}</td>
              <td>{k.genre} · seuil {k.seuil}{k.remise ? ` · ${k.remise} %` : ""}{k.offerts ? ` · ${k.offerts} offert` : ""}</td>
              <td>{k.debut || k.fin ? `${jourCourt(k.debut)} → ${jourCourt(k.fin)}` : "Sans limite"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
</div>

<style>
  .recherche { flex: 1; max-width: 360px; display: flex; align-items: center; gap: 8px; border: 1px solid var(--bord-fort); border-radius: 8px; padding: 0 12px; background: var(--surface); color: var(--texte-3); }
  .recherche input { flex: 1; border: none; outline: none; background: none; min-height: 44px; color: var(--texte); }
  .produit { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .nom { font-family: var(--police-titre); font-size: 17px; }
</style>
