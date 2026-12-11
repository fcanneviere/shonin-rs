<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import AnalyseRust from "../lib/AnalyseRust.svelte";
  import SaisieProduit from "../lib/SaisieProduit.svelte";
  import { D, AUJOURDHUI, DANS_LA_FENETRE, lirePageProduit, type PageProduit } from "../lib/donnees.svelte";
  import { aller } from "../lib/etat.svelte";
  import { euros, prix, pourcent, jourCourt } from "../lib/format";

  let { nom }: { nom: string } = $props();
  // Fiche, argumentaire et ventes des 12 derniers mois, lus par Rust comme la fiche produit de la maquette : un produit vendu
  // sans fiche s'ouvre aussi. Hors de la fenêtre, la fiche vient des données du prototype.
  let page = $state<PageProduit | null>(null);
  let modifier = $state(false);
  $effect(() => {
    if (!DANS_LA_FENETRE) return;
    const n = nom;
    void D.produits; // relu après une saisie
    lirePageProduit(n).then((x) => { if (nom === n) page = x; }).catch(() => (page = null));
  });
  const p = $derived<Record<string, any> | undefined>(
    DANS_LA_FENETRE ? (page && (page.au_catalogue || page.ventes.lignes) ? { produit: nom, ...page.fiche } : undefined)
                    : D.produits.find((x) => x.produit === nom));
  const argumentaire = $derived(DANS_LA_FENETRE ? (page?.arguments ?? []) : D.arguments.filter((a) => a.produit === nom));
  const leviers: Record<string, string> = {
    "Sécurité": "bleue", "Orgueil": "action", "Nouveauté": "verte", "Confort": "action", "Argent": "ambre", "Sympathie": "verte", "Écologie": "verte",
  };
</script>

{#if DANS_LA_FENETRE && !page}
  <p class="discret">Lecture du produit…</p>
{:else if !p}
  <p class="vide">Produit inconnu. <button class="bouton" onclick={() => aller("produits")}>Revenir au catalogue</button></p>
{:else}
  <div class="pile">
    <nav class="fil petit-texte" aria-label="Fil d'Ariane"><a href="#/produits">Produits</a> <Icone nom="droite" taille={14} /> <span>{p.produit}</span></nav>
    <header class="ligne-large">
      <div class="espace pile-serree">
        <div class="ligne-large">
          <h1>{p.produit}</h1>
          {#if p.rupture && p.rupture >= AUJOURDHUI}<span class="pastille rouge">Rupture jusqu'au {jourCourt(p.rupture)}</span>{/if}
        </div>
        <p class="second">{p.famille ?? "Sans famille"} · {p.conditionnement ?? "—"} · réf. {p.reference ?? "—"}</p>
        {#if page && !page.au_catalogue}<p class="petit-texte"><span class="pastille ambre">Fiche à créer</span> Ce produit est vendu mais n'a pas de fiche au catalogue.</p>{/if}
      </div>
      <div class="prix">
        <div><div class="etiquette">Prix tarif HT</div><div class="chiffre">{prix(p.prix)}</div></div>
        {#if p.plancher}<div><div class="etiquette">Prix plancher</div><div class="chiffre moyen">{prix(p.plancher)}</div></div>{/if}
      </div>
      <button class="bouton" onclick={() => (modifier = true)}><Icone nom="crayon" /> {page && !page.au_catalogue ? "Créer la fiche" : "Modifier"}</button>
    </header>

    <div class="grille-2">
      <div class="pile">
        {#if p.presentation}<section class="carte"><p class="presentation">{p.presentation}</p></section>{/if}
        <section class="carte">
          <div class="carte-titre"><Icone nom="message" /><h2>Argumentaire</h2><span class="discret petit-texte">ce que le client y gagne</span></div>
          {#if !argumentaire.length}<p class="discret">Aucun argument. <button class="bouton petit" onclick={() => (modifier = true)}>Ajouter un argument</button></p>{/if}
          <div class="pile">
            {#each argumentaire as a}
              <article class="argument">
                {#if a.levier}<span class="pastille {leviers[a.levier] ?? ''}">{a.levier}</span>{/if}
                <p class="avantage">{a.avantage}</p>
                {#if a.caracteristique}<p class="second petit-texte"><strong>Parce que :</strong> {a.caracteristique}</p>{/if}
                {#if a.preuve}<p class="second petit-texte"><strong>La preuve :</strong> {a.preuve}</p>{/if}
              </article>
            {/each}
          </div>
        </section>
      </div>
      <div class="pile">
        <section class="carte pile-serree">
          <div class="carte-titre"><Icone nom="resultats" /><h2>Ventes sur 12 mois</h2></div>
          {#if page}
            {@const v = page.ventes}
            {#if !v.lignes}
              <p class="discret">Aucune vente de ce produit sur 12 mois.</p>
            {:else}
              <div class="chiffre">{euros(v.ca)}</div>
              <p class="second">{v.evolution == null ? "" : `${pourcent(v.evolution)} sur un an · `}{v.clients} client{v.clients > 1 ? "s" : ""} acheteur{v.clients > 1 ? "s" : ""}
                · prix moyen payé {prix(v.prix_moyen)}{v.taux_marge == null ? "" : ` · marge brute ${pourcent(v.taux_marge, false)}`}</p>
            {/if}
            {#if page.calcul}<p class="discret petit-texte">{page.calcul}</p>{/if}
          {:else}
            <p class="discret">Les ventes se calculent dans la fenêtre Shonin.</p>
          {/if}
        </section>
        <section class="carte">
          <div class="carte-titre"><Icone nom="info" /><h2>Caractéristiques</h2></div>
          <dl class="fiche">
            <dt>Origine</dt><dd>{p.origine ?? "—"}</dd>
            <dt>Conservation</dt><dd>{p.conservation ?? "—"}</dd>
            <dt>Allergènes</dt><dd>{p.allergenes ?? "—"}</dd>
            <dt>Labels</dt><dd>{p.labels ?? "—"}</dd>
            {#if p.caracteristiques}<dt>Autres</dt><dd>{p.caracteristiques}</dd>{/if}
          </dl>
        </section>
      </div>
    </div>
    <section class="carte pile">
      <div class="carte-titre"><Icone nom="clients" /><h2>Qui l'achète</h2></div>
      <AnalyseRust outil="meilleurs_clients" produit={nom} titre={false} />
    </section>
    <div class="grille-2">
      <section class="carte pile">
        <div class="carte-titre"><Icone nom="etincelle" /><h2>À qui le proposer</h2></div>
        <AnalyseRust outil="cibler_clients" produit={nom} titre={false} />
      </section>
      <section class="carte pile">
        <div class="carte-titre"><Icone nom="resultats" /><h2>Évolution</h2></div>
        <AnalyseRust outil="evolution_mensuelle" produit={nom} titre={false} />
      </section>
    </div>
  </div>
{/if}


{#if modifier}
  <SaisieProduit {nom} fermer={() => (modifier = false)} />
{/if}
<style>
  .fil { display: flex; align-items: center; gap: 4px; color: var(--texte-3); }
  .fil a { color: var(--texte-3); }
  .prix { display: flex; gap: 24px; align-items: flex-end; }
  .presentation { font-size: 17px; line-height: 1.6; }
  .argument { border-left: 3px solid var(--action); padding: 4px 0 4px 14px; display: flex; flex-direction: column; gap: 4px; align-items: flex-start; }
  .avantage { font-size: 17px; font-weight: 600; }
  .fiche { display: grid; grid-template-columns: 120px 1fr; gap: 8px; margin: 0; }
  .fiche dt { color: var(--texte-3); }
  .fiche dd { margin: 0; }
</style>
