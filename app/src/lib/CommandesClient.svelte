<script lang="ts">
  // Commandes d'un client sur deux ans, avec leur composition, et ce qu'il achète produit par produit.
  import { SvelteSet } from "svelte/reactivity";
  import Icone from "./Icone.svelte";
  import BarresMois from "./BarresMois.svelte";
  import { ANNEE, D, AUJOURDHUI } from "./donnees.svelte";
  import { ouvrirProduit } from "./etat.svelte";
  import { euros, prix, pourcent, variation, jourCourt, relatif, ecart, pluriel } from "./format";

  let { nom }: { nom: string } = $props();

  const nombre = (n: number | null) => (n == null ? "—" : Number.isInteger(n) ? String(n) : n.toFixed(2).replace(".", ","));

  let produit = $state<string | null>(null);
  let periode = $state<"12" | "24">("12");

  const toutes = $derived(D.commandes.filter((c) => c.client === nom));
  const commandes = $derived(
    toutes.filter((c) => (periode === "24" || ecart(c.commande_le, AUJOURDHUI) < 365) && (!produit || c.lignes.some((l) => l[0] === produit))),
  );
  const total = $derived(commandes.reduce((s, c) => s + c.montant, 0));
  const ouvertes = new SvelteSet<string>();
  $effect(() => {
    // La plus récente est ouverte d'office.
    if (commandes[0] && !ouvertes.size) ouvertes.add(commandes[0].numero);
  });
  const basculer = (n: string) => (ouvertes.has(n) ? ouvertes.delete(n) : ouvertes.add(n));

  const achats = $derived(
    D.ventes_produits
      .filter((v) => v.client === nom)
      .map((v) => ({ ...v, evolution: variation(v.ca12 ?? 0, v.ca12_avant ?? 0) }))
      .sort((a, b) => (b.ca12 ?? 0) - (a.ca12 ?? 0) || b.derniere.localeCompare(a.derniere)),
  );
  const mois = $derived.by(() => {
    const v = D.ventes_mois.filter((x) => x.client === nom);
    return Array.from({ length: 12 }, (_, i) => ({
      mois: i + 1,
      ca: v.find((x) => x.annee === ANNEE && x.mois === i + 1)?.ca ?? 0,
      ca_avant: v.find((x) => x.annee === ANNEE - 1 && x.mois === i + 1)?.ca ?? 0,
    }));
  });

  function etat(c: (typeof D.commandes)[number]) {
    if (c.a_livrer) return { libelle: "À livrer", couleur: "ambre" };
    if (c.a_facturer) return { libelle: "Livrée, à facturer", couleur: "bleue" };
    return { libelle: `Facturée le ${jourCourt(c.facturee_le)}`, couleur: "" };
  }
</script>

<div class="grille-2">
  <section class="carte" style="padding-bottom: 6px">
    <div class="carte-titre"><Icone nom="liste" /><h2>Commandes</h2>
      <div class="bascule" role="radiogroup" aria-label="Période">
        <button role="radio" aria-checked={periode === "12"} onclick={() => (periode = "12")}>12 mois</button>
        <button role="radio" aria-checked={periode === "24"} onclick={() => (periode = "24")}>24 mois</button>
      </div>
    </div>
    <p class="second petit-texte">
      {pluriel(commandes.length, "commande")} · {euros(total)}
      {#if produit}· avec <strong>{produit}</strong> <button class="lien" onclick={() => (produit = null)}>tous les produits</button>{/if}
    </p>

    <ul class="commandes">
      {#each commandes as c (c.numero)}
        {@const e = etat(c)}
        {@const ouverte = ouvertes.has(c.numero)}
        <li>
          <button class="entete-commande" aria-expanded={ouverte} onclick={() => basculer(c.numero)}>
            <span class="chevron" class:ouverte><Icone nom="droite" taille={16} /></span>
            <span class="quand"><strong>{jourCourt(c.commande_le)}</strong><span class="discret petit-texte">{c.numero}</span></span>
            <span class="pastille {e.couleur}">{e.libelle}</span>
            <span class="discret petit-texte">{pluriel(c.lignes.length, "article")}</span>
            <strong class="nombre montant">{euros(c.montant)}</strong>
          </button>
          {#if ouverte}
            <table class="tableau composition">
              <thead><tr><th>Produit</th><th class="nombre">Qté</th><th class="nombre">Tarif</th><th class="nombre">Remise</th><th class="nombre">Montant</th></tr></thead>
              <tbody>
                {#each c.lignes as [p, q, tarif, remise, montant]}
                  <tr>
                    <td><button class="lien" class:filtre={p === produit} onclick={() => (produit = p)}>{p}</button></td>
                    <td class="nombre">{nombre(q)}</td>
                    <td class="nombre">{prix(tarif)}</td>
                    <td class="nombre">{remise ? `${nombre(remise)} %` : "—"}</td>
                    <td class="nombre"><strong>{prix(montant)}</strong></td>
                  </tr>
                {/each}
              </tbody>
            </table>
            {#if c.livree_le}<p class="discret petit-texte livraison">Livrée le {jourCourt(c.livree_le)}</p>{/if}
          {/if}
        </li>
      {:else}
        <li class="vide">Aucune commande sur la période.</li>
      {/each}
    </ul>
  </section>

  <div class="pile">
    <section class="carte">
      <div class="carte-titre"><Icone nom="resultats" /><h2>Mois par mois</h2></div>
      <BarresMois {mois} hauteur={150} />
    </section>
    <section class="carte" style="padding-bottom: 6px">
      <div class="carte-titre"><Icone nom="paquet" /><h2>Ce qu'il achète</h2></div>
      <table class="tableau compact">
        <thead><tr><th>Produit</th><th class="nombre">12 mois</th><th class="nombre">Sur un an</th><th>Dernière fois</th></tr></thead>
        <tbody>
          {#each achats as a}
            <tr class="cliquable" class:choisie={a.produit === produit} onclick={() => (produit = produit === a.produit ? null : a.produit)}>
              <td><strong>{a.produit}</strong><br /><span class="discret petit-texte">{a.famille}</span></td>
              <td class="nombre">{euros(a.ca12)}</td>
              <td class="nombre"><span class={a.evolution == null ? "discret" : a.evolution < 0 ? "baisse" : "hausse"}>{a.ca12 ? (a.evolution == null ? "nouveau" : pourcent(a.evolution)) : "arrêté"}</span></td>
              <td class="petit-texte" class:baisse={ecart(a.derniere, AUJOURDHUI) > 90}>{relatif(a.derniere, AUJOURDHUI)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="discret petit-texte" style="margin: 8px 0">Cliquer un produit ne garde que les commandes qui le contiennent.
        <button class="lien" onclick={() => produit && ouvrirProduit(produit)} disabled={!produit}>{produit ? `Fiche de ${produit}` : ""}</button></p>
    </section>
  </div>
</div>

<style>
  .carte-titre .bascule { margin-left: auto; }
  .bascule { display: inline-flex; border: 1px solid var(--bord-fort); border-radius: 8px; overflow: hidden; }
  .bascule button { min-height: 34px; padding: 0 12px; background: var(--surface); color: var(--texte-2); font-weight: 600; border: none; cursor: pointer; }
  .bascule button + button { border-left: 1px solid var(--bord-fort); }
  .bascule button[aria-checked="true"] { background: var(--action-doux); color: var(--action); }
  .commandes { list-style: none; margin: 8px 0 0; padding: 0; }
  .commandes li { border-top: 1px solid var(--bord); }
  .entete-commande { display: grid; grid-template-columns: 20px 130px auto 1fr auto; gap: 12px; align-items: center; width: 100%; padding: 10px 0; border: none; background: none; color: var(--texte); text-align: left; cursor: pointer; font: inherit; }
  .entete-commande:hover strong { color: var(--action); }
  .quand { display: flex; flex-direction: column; }
  .pastille { justify-self: start; }
  .chevron { display: grid; place-items: center; color: var(--texte-3); transition: transform .15s; }
  .chevron.ouverte { transform: rotate(90deg); }
  .composition { margin: 0 0 8px 32px; width: calc(100% - 32px); background: var(--surface-2); border-radius: 8px; }
  .composition :global(td), .composition :global(th) { padding-top: 6px; padding-bottom: 6px; }
  .livraison { margin: 0 0 10px 32px; }
  .compact :global(td), .compact :global(th) { padding-top: 7px; padding-bottom: 7px; }
  tr.choisie { background: var(--action-doux); }
  .lien.filtre { text-decoration: underline; }
</style>
