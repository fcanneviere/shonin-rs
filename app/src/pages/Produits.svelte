<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import { D, AUJOURDHUI, client, clientsVisibles, ventesProduitsVisibles, couleurSegment } from "../lib/donnees.svelte";
  import { aller, ouvrirClient, ouvrirProduit } from "../lib/etat.svelte";
  import { euros, prix, pourcent, variation, jourCourt, relatif, ecart, pluriel } from "../lib/format";

  let { onglet }: { onglet: string } = $props();
  let recherche = $state("");
  let famille = $state<string | null>(null);
  let choisi = $state<string>(D.produits[0].produit);

  const familles = [...new Set(D.produits.map((p) => p.famille))];
  const operationsEnCours = D.operations.filter((o) => o.debut <= AUJOURDHUI && o.fin >= AUJOURDHUI);
  const conditionsActives = D.conditions.filter((k) => !k.fin || k.fin >= AUJOURDHUI);
  const concerne = (k: Record<string, any>, p: Record<string, any>) =>
    (k.produits ?? []).includes(p.produit) || (k.familles ?? []).includes(p.famille) || (!k.produits?.length && !k.familles?.length);

  // Ventes du périmètre, par produit : CA, évolution, clients.
  const ventes = $derived.by(() => {
    const m = new Map<string, { ca: number; avant: number; clients: Set<string> }>();
    for (const v of ventesProduitsVisibles()) {
      const x = m.get(v.produit) ?? { ca: 0, avant: 0, clients: new Set<string>() };
      x.ca += v.ca12 ?? 0;
      x.avant += v.ca12_avant ?? 0;
      if (v.ca12) x.clients.add(v.client);
      m.set(v.produit, x);
    }
    return m;
  });
  const actifs = $derived(clientsVisibles().filter((c) => c.ca12 > 0));

  const liste = $derived(
    D.produits.filter((p) => (!famille || p.famille === famille) && (!recherche || `${p.produit} ${p.famille} ${p.reference}`.toLowerCase().includes(recherche.toLowerCase()))),
  );
  const parFamille = $derived(familles.map((f) => ({ f, produits: liste.filter((p) => p.famille === f) })).filter((g) => g.produits.length));

  const p = $derived(D.produits.find((x) => x.produit === choisi) ?? D.produits[0]);
  const v = $derived(ventes.get(p.produit));
  const args = $derived(D.arguments.filter((a) => a.produit === p.produit));
  const marge = $derived(p.prix && p.cout != null ? ((p.prix - p.cout) / p.prix) * 100 : null);
  const enRupture = $derived(p.rupture && p.rupture >= AUJOURDHUI);
  const ops = $derived(operationsEnCours.filter((o) => concerne(o, p)));
  const conds = $derived(conditionsActives.filter((k) => concerne(k, p) && (k.produits?.length || k.familles?.length)));

  // Qui l'achète, qui a arrêté, à qui le proposer.
  const lignes = $derived(ventesProduitsVisibles().filter((x) => x.produit === p.produit));
  const acheteurs = $derived(lignes.filter((x) => x.ca12).sort((a, b) => (b.ca12 ?? 0) - (a.ca12 ?? 0)));
  const arretes = $derived(lignes.filter((x) => ecart(x.derniere, AUJOURDHUI) > 90 && actifs.some((c) => c.nom === x.client)));
  const aProposer = $derived.by(() => {
    const deja = new Set(lignes.map((x) => x.client));
    const caFamille = new Map<string, number>();
    for (const x of ventesProduitsVisibles()) if (x.famille === p.famille) caFamille.set(x.client, (caFamille.get(x.client) ?? 0) + (x.ca12 ?? 0));
    const typesAcheteurs = new Set(acheteurs.map((x) => client(x.client)?.type));
    return actifs
      .filter((c) => !deja.has(c.nom))
      .map((c) => ({ c, famille: caFamille.get(c.nom) ?? 0, memeType: typesAcheteurs.has(c.type) }))
      .filter((x) => x.famille > 0 || x.memeType)
      .sort((a, b) => Number(b.memeType) - Number(a.memeType) || b.famille - a.famille)
      .slice(0, 6);
  });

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
        <input bind:value={recherche} placeholder="Nom, famille, référence" />
      </label>
      <div class="ligne" style="flex-wrap: wrap">
        <button class="pastille" class:choisie={!famille} onclick={() => (famille = null)}>Toutes</button>
        {#each familles as f}<button class="pastille" class:choisie={famille === f} onclick={() => (famille = f)}>{f}</button>{/each}
      </div>
    </div>

    <div class="catalogue">
      <section class="carte liste" aria-label="Produits">
        {#each parFamille as g}
          <h2 class="famille">{g.f} <span class="discret">{g.produits.length}</span></h2>
          {#each g.produits as x (x.produit)}
            {@const vx = ventes.get(x.produit)}
            {@const e = vx ? variation(vx.ca, vx.avant) : null}
            <button class="produit" class:choisi={x.produit === p.produit} onclick={() => (choisi = x.produit)} aria-pressed={x.produit === p.produit}>
              <span class="gauche">
                <strong>{x.produit}</strong>
                <span class="discret petit-texte">{x.conditionnement}</span>
              </span>
              <span class="marques">
                {#if x.rupture && x.rupture >= AUJOURDHUI}<span class="pastille rouge petite">Rupture</span>{/if}
                {#if operationsEnCours.some((o) => concerne(o, x))}<span class="pastille bleue petite">Opération</span>{/if}
                {#if conditionsActives.some((k) => (k.produits ?? []).includes(x.produit))}<span class="pastille action petite">Condition</span>{/if}
              </span>
              <span class="droite">
                <strong class="nombre">{prix(x.prix)}</strong>
                <span class="petit-texte nombre">
                  {#if vx?.ca}<span class="second">{vx.clients.size}/{actifs.length} clients</span>
                    <span class={e == null ? "discret" : e < 0 ? "baisse" : "hausse"}>{e == null ? "nouveau" : pourcent(e)}</span>
                  {:else}<span class="discret">pas vendu</span>{/if}
                </span>
              </span>
            </button>
          {/each}
        {/each}
        {#if !liste.length}<p class="vide">Aucun produit ne correspond.</p>{/if}
      </section>

      <section class="carte detail" aria-live="polite">
        <span class="etiquette">{p.famille} · {p.reference} · {p.conditionnement}</span>
        <div class="ligne-large">
          <h2 class="titre-produit espace">{p.produit}</h2>
          <button class="bouton petit" onclick={() => ouvrirProduit(p.produit)}>Fiche complète <Icone nom="droite" taille={16} /></button>
        </div>
        {#if enRupture}<p class="alerte"><Icone nom="alerte" taille={18} /> En rupture jusqu'au {jourCourt(p.rupture)} : prévenir les clients qui l'achètent, proposer un produit de remplacement.</p>{/if}

        <div class="chiffres">
          <div><span class="etiquette">Prix tarif HT</span><span class="chiffre moyen">{prix(p.prix)}</span></div>
          <div><span class="etiquette">Prix plancher</span><span class="chiffre moyen">{prix(p.plancher)}</span></div>
          <div><span class="etiquette">Marge au tarif</span><span class="chiffre moyen">{pourcent(marge, false)}</span></div>
          <div><span class="etiquette">Vendu sur 12 mois</span><span class="chiffre moyen">{euros(v?.ca)}</span>
            {#if v?.avant}<span class="petit-texte {(variation(v.ca, v.avant) ?? 0) < 0 ? 'baisse' : 'hausse'}">{pourcent(variation(v.ca, v.avant))} sur un an</span>{/if}</div>
        </div>

        {#if p.presentation}<p class="presentation">{p.presentation}</p>{/if}
        {#if p.labels || p.allergenes || p.origine}
          <div class="ligne petit-texte" style="flex-wrap: wrap">
            {#if p.labels}<span class="pastille verte">{p.labels}</span>{/if}
            {#if p.origine}<span class="second">{p.origine}</span>{/if}
            {#if p.allergenes}<span class="discret">· Allergènes : {p.allergenes}</span>{/if}
          </div>
        {/if}

        {#if ops.length || conds.length}
          <div class="pile-serree">
            {#each ops as o}<p class="offre bleue"><Icone nom="etincelle" taille={18} /><span><strong>{o.libelle}</strong> jusqu'au {jourCourt(o.fin)}</span></p>{/each}
            {#each conds as k}<p class="offre"><Icone nom="euro" taille={18} /><span><strong>{k.libelle}</strong> · {k.client ?? k.groupement ?? "tous les clients"}{k.fin ? ` · jusqu'au ${jourCourt(k.fin)}` : ""}</span></p>{/each}
          </div>
        {/if}

        <h3>Pourquoi l'acheter</h3>
        {#if args.length}
          <ul class="arguments">
            {#each args as a}
              <li><span class="pastille petite">{a.levier}</span><span><strong>{a.avantage}</strong><br /><span class="second petit-texte">{a.caracteristique}{a.preuve ? ` · preuve : ${a.preuve}` : ""}</span></span></li>
            {/each}
          </ul>
        {:else}
          <p class="discret">Pas encore d'argument. <button class="lien" onclick={() => ouvrirProduit(p.produit)}>En ajouter</button></p>
        {/if}

        <div class="qui">
          <div>
            <h3>À qui le proposer</h3>
            {#each aProposer as { c, famille: f, memeType }}
              <button class="ligne-client" onclick={() => ouvrirClient(c.nom)}>
                <span><strong>{c.nom}</strong><br /><span class="discret petit-texte">{memeType ? `${c.type}, comme ceux qui l'achètent` : ""}{memeType && f ? " · " : ""}{f ? `${euros(f)} en ${p.famille.toLowerCase()}` : ""}</span></span>
                {#if c.segment}<span class="pastille petite {couleurSegment(c.segment)}">{c.segment}</span>{/if}
              </button>
            {:else}<p class="discret petit-texte">Tous les clients qui pourraient l'acheter l'achètent déjà.</p>{/each}
          </div>
          <div>
            <h3>Qui l'achète</h3>
            {#each acheteurs.slice(0, 6) as x}
              {@const e = variation(x.ca12 ?? 0, x.ca12_avant ?? 0)}
              <button class="ligne-client" onclick={() => ouvrirClient(x.client)}>
                <span>{x.client}</span>
                <span class="nombre petit-texte">{euros(x.ca12)} <span class={e == null ? "discret" : e < 0 ? "baisse" : "hausse"}>{e == null ? "nouveau" : pourcent(e)}</span></span>
              </button>
            {:else}<p class="discret petit-texte">Aucun client sur 12 mois.</p>{/each}
            {#if arretes.length}
              <p class="petit-texte" style="margin-top: 8px"><span class="baisse">Plus commandé depuis 3 mois :</span>
                {#each arretes as x, i}{i ? ", " : ""}<button class="lien" onclick={() => ouvrirClient(x.client)}>{x.client}</button> <span class="discret">({relatif(x.derniere, AUJOURDHUI)})</span>{/each}</p>
            {/if}
          </div>
        </div>
      </section>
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
  .catalogue { display: grid; grid-template-columns: minmax(340px, 1fr) minmax(0, 1.25fr); gap: 20px; align-items: start; }
  .liste { padding: 6px 0; }
  .famille { font-size: 13px; text-transform: uppercase; letter-spacing: .04em; color: var(--texte-3); padding: 14px 18px 6px; }
  .produit { display: grid; grid-template-columns: 1fr auto auto; gap: 10px; align-items: center; width: 100%; padding: 10px 18px; border: none; border-left: 3px solid transparent; background: none; color: var(--texte); text-align: left; cursor: pointer; font: inherit; }
  .produit:hover { background: var(--surface-2); }
  .produit.choisi { background: var(--action-doux); border-left-color: var(--action); }
  .gauche, .droite { display: flex; flex-direction: column; gap: 2px; }
  .droite { align-items: flex-end; }
  .droite .petit-texte { display: flex; gap: 8px; }
  .marques { display: flex; gap: 4px; flex-wrap: wrap; justify-content: flex-end; }
  .petite { font-size: 12px; padding: 1px 8px; min-height: 0; }
  .detail { position: sticky; top: 0; display: flex; flex-direction: column; gap: 14px; }
  .titre-produit { font-size: 24px; }
  .chiffres { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; padding: 12px 0; border-top: 1px solid var(--bord); border-bottom: 1px solid var(--bord); }
  .chiffres div { display: flex; flex-direction: column; gap: 2px; }
  .presentation { font-size: 16px; }
  .alerte, .offre { display: flex; gap: 8px; align-items: flex-start; padding: 10px 12px; border-radius: 8px; background: var(--action-doux); }
  .alerte { background: var(--rouge-doux); color: var(--rouge); font-weight: 600; }
  .offre.bleue { background: var(--bleu-doux); }
  h3 { font-size: 16px; margin-bottom: 4px; }
  .arguments { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 10px; }
  .arguments li { display: grid; grid-template-columns: 90px 1fr; gap: 10px; align-items: start; }
  .arguments .pastille { justify-self: start; }
  .qui { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; }
  .ligne-client { display: flex; justify-content: space-between; align-items: center; gap: 8px; width: 100%; padding: 7px 0; border: none; border-bottom: 1px solid var(--bord); background: none; color: var(--texte); text-align: left; cursor: pointer; font: inherit; }
  .ligne-client:hover strong, .ligne-client:hover > span:first-child { color: var(--action); }
  @media (max-width: 1100px) { .catalogue { grid-template-columns: 1fr; } .detail { position: static; } .chiffres { grid-template-columns: repeat(2, 1fr); } }
</style>
