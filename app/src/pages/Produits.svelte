<script lang="ts">
  // Catalogue : la liste et les chiffres viennent de Rust (`calculs::catalogue`), comme la page Produits de la maquette.
  // L'écran trie, cherche et affiche ; il ne calcule aucun chiffre.
  import Icone from "../lib/Icone.svelte";
  import AnalyseRust from "../lib/AnalyseRust.svelte";
  import SaisieOperation from "../lib/SaisieOperation.svelte";
  import GererConditions from "../lib/GererConditions.svelte";
  import SaisieProduit from "../lib/SaisieProduit.svelte";
  import { D, AUJOURDHUI, DANS_LA_FENETRE, lireCatalogue, lirePageProduit, type Catalogue, type PageProduit, type OperationSaisie } from "../lib/donnees.svelte";
  import { aller, ouvrirProduit } from "../lib/etat.svelte";
  import { euros, prix, pourcent, jourCourt } from "../lib/format";

  let { onglet }: { onglet: string } = $props();
  let terminees = $state(false);
  let recherche = $state("");
  let famille = $state<string | null>(null);
  let choisi = $state<string | null>(null);
  let cat = $state<Catalogue | null>(null);
  let page = $state<PageProduit | null>(null);
  let erreur = $state("");
  let vue = $state<"acheteurs" | "cibles" | "evolution">("acheteurs");
  let operation = $state<number | null>(null);
  // Saisie d'une opération : `undefined` fermée, `null` nouvelle, sinon celle qu'on modifie.
  let saisieOp = $state<OperationSaisie | null | undefined>(undefined);
  let nouvelleCondition = $state(0);
  let nouveauProduit = $state(false);
  const opOuverte = $derived(D.operations.find((o) => o.id === operation));
  const enSaisie = (o: Record<string, any>): OperationSaisie =>
    ({ id: o.id, libelle: o.libelle, debut: o.debut, fin: o.fin, familles: o.familles ?? [], produits: o.produits ?? [] });

  $effect(() => {
    if (!DANS_LA_FENETRE || onglet !== "catalogue") return;
    void D.produits; // relu après une saisie
    lireCatalogue().then((c) => { cat = c; choisi ??= String(c.lignes[0]?.[0] ?? ""); }).catch((e) => (erreur = String(e)));
  });
  $effect(() => {
    if (!DANS_LA_FENETRE || !choisi) return;
    const nom = choisi;
    void D.produits;
    lirePageProduit(nom).then((p) => { if (choisi === nom) page = p; }).catch((e) => (erreur = String(e)));
  });

  type Ligne = Record<string, string | number | boolean | null>;
  const produits = $derived<Ligne[]>(cat ? cat.lignes.map((l) => Object.fromEntries(cat!.colonnes.map((c, i) => [c, l[i]]))) : []);
  const familles = $derived([...new Set(produits.map((p) => String(p["Famille"] ?? "Sans famille")))].sort());
  const operationsEnCours = $derived(D.operations.filter((o) => o.debut <= AUJOURDHUI && o.fin >= AUJOURDHUI));
  const conditionsActives = $derived(D.conditions.filter((k) => !k.fin || k.fin >= AUJOURDHUI));
  const concerne = (k: Record<string, any>, nom: string, fam: unknown) =>
    (k.produits ?? []).includes(nom) || (k.familles ?? []).includes(fam) || (!k.produits?.length && !k.familles?.length);

  const cherche = (p: Ligne) => `${p["Produit"]} ${p["Famille"] ?? ""} ${p["Référence"] ?? ""}`.toLowerCase().includes(recherche.toLowerCase());
  const liste = $derived(produits.filter((p) => (!famille || (p["Famille"] ?? "Sans famille") === famille) && (!recherche || cherche(p))));
  const parFamille = $derived(familles.map((f) => ({ f, produits: liste.filter((p) => (p["Famille"] ?? "Sans famille") === f) })).filter((g) => g.produits.length));

  const fiche = $derived(page?.fiche ?? {});
  const enRupture = $derived(typeof fiche.rupture === "string" && fiche.rupture >= AUJOURDHUI);
  const ops = $derived(page ? operationsEnCours.filter((o) => concerne(o, page!.produit, fiche.famille)) : []);
  const conds = $derived(page ? conditionsActives.filter((k) => concerne(k, page!.produit, fiche.famille) && (k.produits?.length || k.familles?.length)) : []);
  const nombre = (x: unknown) => (typeof x === "number" ? x : null);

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
    <button class="bouton" onclick={() => { if (onglet === "operations") saisieOp = null; else if (onglet === "conditions") nouvelleCondition++; else nouveauProduit = true; }}><Icone nom="plus" /> {onglet === "operations" ? "Nouvelle opération" : onglet === "conditions" ? "Nouvelle condition" : "Nouveau produit"}</button>
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}<button role="tab" aria-selected={onglet === o.id} onclick={() => aller("produits", o.id)}>{o.libelle}</button>{/each}
  </div>

  {#if onglet === "catalogue"}
    {#if !DANS_LA_FENETRE}
      <p class="vide">Le catalogue se calcule dans la fenêtre Shonin : ce navigateur n'a pas accès à la base.</p>
    {:else if erreur}
      <p class="erreur">{erreur}</p>
    {:else if cat}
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
          {#each g.produits as x (x["Produit"])}
            {@const nom = String(x["Produit"])}
            {@const e = nombre(x["Évolution %"])}
            <button class="produit" class:choisi={nom === choisi} onclick={() => (choisi = nom)} aria-pressed={nom === choisi}>
              <span class="gauche">
                <strong>{nom}</strong>
                <span class="discret petit-texte">{x["Conditionnement"] ?? ""}</span>
              </span>
              <span class="marques">
                {#if x["En rupture jusqu'au"]}<span class="pastille rouge petite">Rupture</span>{/if}
                {#if x["Fiche"] !== "Complète"}<span class="pastille petite">{x["Fiche"]}</span>{/if}
                {#if operationsEnCours.some((o) => concerne(o, nom, x["Famille"]))}<span class="pastille bleue petite">Opération</span>{/if}
                {#if conditionsActives.some((k) => (k.produits ?? []).includes(nom))}<span class="pastille action petite">Condition</span>{/if}
              </span>
              <span class="droite">
                <strong class="nombre">{prix(nombre(x["Prix tarif HT"]))}</strong>
                <span class="petit-texte nombre">
                  {#if nombre(x["CA 12 mois"])}<span class="second">{x["Clients 12 mois"]} client{Number(x["Clients 12 mois"]) > 1 ? "s" : ""}</span>
                    <span class={e == null ? "discret" : e < 0 ? "baisse" : "hausse"}>{e == null ? "nouveau" : pourcent(e)}</span>
                  {:else}<span class="discret">pas vendu</span>{/if}
                </span>
              </span>
            </button>
          {/each}
        {/each}
        {#if !liste.length}<p class="vide">Aucun produit ne correspond.</p>{/if}
        <p class="calcul petit-texte"><Icone nom="info" taille={14} /> {cat.calcul}</p>
      </section>

      {#if page}
      {@const v = page.ventes}
      <section class="carte detail" aria-live="polite">
        <span class="etiquette">{[fiche.famille, fiche.reference, fiche.conditionnement].filter(Boolean).join(" · ")}</span>
        <div class="ligne-large">
          <h2 class="titre-produit espace">{page.produit}</h2>
          <button class="bouton petit" onclick={() => ouvrirProduit(page!.produit)}>Fiche complète <Icone nom="droite" taille={16} /></button>
        </div>
        {#if !page.au_catalogue}<p class="offre">Ce produit est vendu mais n'a pas de fiche au catalogue. Importez-la : Réglages, Catalogue produits.</p>{/if}
        {#if enRupture}<p class="alerte"><Icone nom="alerte" taille={18} /> En rupture jusqu'au {jourCourt(String(fiche.rupture))} : prévenir les clients qui l'achètent, proposer un produit de remplacement.</p>{/if}

        <div class="chiffres">
          <div><span class="etiquette">Prix tarif HT</span><span class="chiffre moyen">{prix(nombre(fiche.prix))}</span></div>
          <div><span class="etiquette">Prix plancher</span><span class="chiffre moyen">{prix(nombre(fiche.plancher))}</span></div>
          <div><span class="etiquette">CA facturé</span><span class="chiffre moyen">{euros(v.ca)}</span>
            {#if v.evolution != null}<span class="petit-texte {v.evolution < 0 ? 'baisse' : 'hausse'}">{pourcent(v.evolution)} sur un an</span>{/if}</div>
          <div><span class="etiquette">Clients acheteurs</span><span class="chiffre moyen">{v.clients}</span></div>
          <div><span class="etiquette">Prix moyen payé</span><span class="chiffre moyen">{prix(v.prix_moyen)}</span></div>
          <div><span class="etiquette">Marge brute</span><span class="chiffre moyen">{v.taux_marge == null ? "—" : pourcent(v.taux_marge, false)}</span>
            {#if v.taux_marge == null && v.lignes}<span class="petit-texte discret">Coût du produit inconnu</span>{/if}</div>
        </div>
        {#if page.calcul}<p class="calcul petit-texte"><Icone nom="info" taille={14} /> {page.calcul}</p>{/if}

        {#if fiche.presentation}<p class="presentation">{fiche.presentation}</p>{/if}
        {#if fiche.labels || fiche.allergenes || fiche.origine}
          <div class="ligne petit-texte" style="flex-wrap: wrap">
            {#if fiche.labels}<span class="pastille verte">{fiche.labels}</span>{/if}
            {#if fiche.origine}<span class="second">{fiche.origine}</span>{/if}
            {#if fiche.allergenes}<span class="discret">· Allergènes : {fiche.allergenes}</span>{/if}
          </div>
        {/if}

        {#if ops.length || conds.length}
          <div class="pile-serree">
            {#each ops as o}<p class="offre bleue"><Icone nom="etincelle" taille={18} /><span><strong>{o.libelle}</strong> jusqu'au {jourCourt(o.fin)}</span></p>{/each}
            {#each conds as k}<p class="offre"><Icone nom="euro" taille={18} /><span><strong>{k.libelle}</strong> · {k.client ?? k.groupement ?? "tous les clients"}{k.fin ? ` · jusqu'au ${jourCourt(k.fin)}` : ""}</span></p>{/each}
          </div>
        {/if}

        <h3>Pourquoi l'acheter</h3>
        {#if page.arguments.length}
          <ul class="arguments">
            {#each page.arguments as a}
              <li><span class="pastille petite">{a.levier ?? "—"}</span><span><strong>{a.avantage}</strong><br /><span class="second petit-texte">{a.caracteristique ?? ""}{a.preuve ? ` · preuve : ${a.preuve}` : ""}</span></span></li>
            {/each}
          </ul>
        {:else}
          <p class="discret">Pas encore d'argument : un fait sur le produit, ce que le client y gagne, et une preuve. Importez-les : Réglages, Arguments de vente.</p>
        {/if}

        <div class="onglets" role="tablist">
          <button role="tab" aria-selected={vue === "acheteurs"} onclick={() => (vue = "acheteurs")}>Qui l'achète</button>
          <button role="tab" aria-selected={vue === "cibles"} onclick={() => (vue = "cibles")}>À qui le proposer</button>
          <button role="tab" aria-selected={vue === "evolution"} onclick={() => (vue = "evolution")}>Évolution</button>
        </div>
        {#key `${page.produit}-${vue}`}
          <AnalyseRust outil={vue === "acheteurs" ? "meilleurs_clients" : vue === "cibles" ? "cibler_clients" : "evolution_mensuelle"}
                       produit={page.produit} titre={false} />
        {/key}
      </section>
      {/if}
    </div>
    {:else}
      <p class="discret">Calcul du catalogue…</p>
    {/if}

  {:else if onglet === "operations"}
    <p class="discret petit-texte">Promotion, quinzaine, lancement : notez les dates et les produits concernés. Le bilan compare les commandes pendant l'opération, puis juste après, au rythme des 8 semaines d'avant.</p>
    {#if !D.operations.length}<p class="vide">Aucune opération enregistrée.</p>{/if}
    <div class="grille-cartes">
      {#each D.operations as o}
        {@const enCours = o.debut <= AUJOURDHUI && o.fin >= AUJOURDHUI}
        <section class="carte pile-serree">
          <div class="ligne"><strong class="espace">{o.libelle}</strong><span class="pastille {enCours ? 'verte' : ''}">{enCours ? "En cours" : o.fin < AUJOURDHUI ? "Terminée" : "À venir"}</span></div>
          <span class="second petit-texte">du {jourCourt(o.debut)} au {jourCourt(o.fin)} · {portee(o)}</span>
          <div class="ligne" style="flex-wrap: wrap">
            <button class="bouton petit {operation === o.id ? 'principal' : ''}"
              onclick={() => (operation = operation === o.id ? null : o.id)}>Bilan de l'opération</button>
            <button class="bouton petit discret" onclick={() => (saisieOp = enSaisie(o))}><Icone nom="crayon" taille={16} /> Modifier</button>
          </div>
        </section>
      {/each}
    </div>
    {#if opOuverte}
      <!-- Recalculé si l'opération est modifiée ; disparaît si elle est supprimée. -->
      {#key JSON.stringify(opOuverte)}
        <section class="carte"><AnalyseRust outil="operation" options={{ id: operation }} /></section>
      {/key}
    {/if}

  {:else if onglet === "conditions"}
    <label class="ligne petit-texte"><input type="checkbox" bind:checked={terminees} /> Voir les conditions terminées</label>
    <!-- Recalculé après chaque saisie. -->
    {#key D.conditions}
      <section class="carte"><AnalyseRust outil="conditions" options={{ terminees }} titre={false} /></section>
    {/key}
    <GererConditions nouveau={nouvelleCondition} {terminees} />
  {/if}
</div>

{#if nouveauProduit}
  <SaisieProduit fermer={() => (nouveauProduit = false)} enregistre={(nom) => ouvrirProduit(nom)} />
{/if}
{#if saisieOp !== undefined}
  <SaisieOperation operation={saisieOp} fermer={() => (saisieOp = undefined)} />
{/if}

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
  .chiffres { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; padding: 12px 0; border-top: 1px solid var(--bord); border-bottom: 1px solid var(--bord); }
  .chiffres div { display: flex; flex-direction: column; gap: 2px; }
  .presentation { font-size: 16px; }
  .alerte, .offre { display: flex; gap: 8px; align-items: flex-start; padding: 10px 12px; border-radius: 8px; background: var(--action-doux); }
  .alerte { background: var(--rouge-doux); color: var(--rouge); font-weight: 600; }
  .offre.bleue { background: var(--bleu-doux); }
  h3 { font-size: 16px; margin-bottom: 4px; }
  .arguments { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 10px; }
  .arguments li { display: grid; grid-template-columns: 90px 1fr; gap: 10px; align-items: start; }
  .arguments .pastille { justify-self: start; }
  .calcul { display: flex; gap: 6px; align-items: center; color: var(--texte-3); padding: 8px 18px 0; }
  .detail .calcul { padding: 0; }
  .erreur { color: var(--rouge); }
  @media (max-width: 1100px) { .catalogue { grid-template-columns: 1fr; } .detail { position: static; } .chiffres { grid-template-columns: repeat(2, 1fr); } }
</style>
