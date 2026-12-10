<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import { D, AUJOURDHUI } from "../lib/donnees.svelte";
  import { aller } from "../lib/etat.svelte";
  import { euros, jourCourt } from "../lib/format";

  let { nom }: { nom: string } = $props();
  const p = $derived(D.produits.find((x) => x.produit === nom));
  const argumentaire = $derived(D.arguments.filter((a) => a.produit === nom));
  const leviers: Record<string, string> = {
    "Sécurité": "bleue", "Orgueil": "action", "Nouveauté": "verte", "Confort": "action", "Argent": "ambre", "Sympathie": "verte", "Écologie": "verte",
  };
</script>

{#if !p}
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
        <p class="second">{p.famille} · {p.conditionnement ?? "—"} · réf. {p.reference ?? "—"}</p>
      </div>
      <div class="prix">
        <div><div class="etiquette">Prix tarif HT</div><div class="chiffre">{euros(p.prix)}</div></div>
        {#if p.plancher}<div><div class="etiquette">Prix plancher</div><div class="chiffre moyen">{euros(p.plancher)}</div></div>{/if}
      </div>
      <button class="bouton"><Icone nom="crayon" /> Modifier</button>
    </header>

    <div class="grille-2">
      <div class="pile">
        {#if p.presentation}<section class="carte"><p class="presentation">{p.presentation}</p></section>{/if}
        <section class="carte">
          <div class="carte-titre"><Icone nom="message" /><h2>Argumentaire</h2><span class="discret petit-texte">ce que le client y gagne</span></div>
          {#if !argumentaire.length}<p class="discret">Aucun argument. <button class="bouton petit">Ajouter un argument</button></p>{/if}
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
        <section class="carte">
          <div class="carte-titre"><Icone nom="resultats" /><h2>Ventes sur 12 mois</h2></div>
          <div class="chiffre">{euros(p.ca12)}</div>
          <p class="second">{p.clients12 ?? 0} clients acheteurs</p>
          <p class="discret petit-texte" style="margin-top: 8px">Dans le produit : la courbe, qui l'achète, et à qui le proposer (comme la fiche produit de la maquette).</p>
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
  </div>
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
