<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import Carte from "../lib/Carte.svelte";
  import SaisieFicheClient from "../lib/SaisieFicheClient.svelte";
  import { D, AUJOURDHUI, clientsVisibles, SEGMENTS, ETAPES, couleurSegment, couleurRisque, dansPerimetre } from "../lib/donnees.svelte";
  import { nav, aller, ouvrirClient } from "../lib/etat.svelte";
  import { euros, pourcent, variation, relatif, jourCourt } from "../lib/format";

  let { onglet }: { onglet: string } = $props();
  let nouveauProspect = $state(false);

  let recherche = $state("");
  let tri = $state<"ca" | "nom" | "silence" | "evolution">("ca");
  const filtre = $derived(nav.chemin[2] ?? "tous");

  const tous = $derived(clientsVisibles());
  const clients = $derived(tous.filter((c) => !c.prospect));
  const compte = (f: (c: (typeof clients)[number]) => boolean) => clients.filter(f).length;
  const filtres = $derived([
    { id: "tous", libelle: "Tous", n: clients.length, couleur: "" },
    ...SEGMENTS.map((s) => ({ id: s, libelle: s, n: compte((c) => c.segment === s), couleur: couleurSegment(s) })).filter((f) => f.n),
    { id: "risque", libelle: "Décrochent", n: compte((c) => c.risque === "Élevé"), couleur: "rouge" },
    { id: "impayes", libelle: "Impayés", n: compte((c) => (c.echu ?? 0) > 0), couleur: "rouge" },
  ]);
  const sansAccents = (t: string) => t.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  const liste = $derived(
    clients
      .filter((c) => filtre === "tous" || c.segment === filtre || (filtre === "risque" && c.risque === "Élevé") || (filtre === "impayes" && (c.echu ?? 0) > 0))
      .filter((c) => !recherche || sansAccents(`${c.nom} ${c.ville} ${c.type} ${c.groupement ?? ""} ${c.contact ?? ""}`).includes(sansAccents(recherche)))
      .sort((a, b) =>
        tri === "nom" ? a.nom.localeCompare(b.nom)
        : tri === "silence" ? (b.jours_sans_commande ?? 0) - (a.jours_sans_commande ?? 0)
        : tri === "evolution" ? (variation(a.ca12, a.ca12_avant) ?? 0) - (variation(b.ca12, b.ca12_avant) ?? 0)
        : b.ca12 - a.ca12),
  );
  const prospects = $derived(D.prospects.filter((p) => dansPerimetre(p.Client)));
  const groupements = $derived(
    Object.entries(Object.groupBy(clients, (c) => c.groupement ?? "Indépendants"))
      .map(([nom, membres]) => ({ nom, membres: membres!, ca: membres!.reduce((s, c) => s + c.ca12, 0), avant: membres!.reduce((s, c) => s + c.ca12_avant, 0) }))
      .sort((a, b) => b.ca - a.ca),
  );

  const onglets = [
    { id: "liste", libelle: "Clients" },
    { id: "prospects", libelle: "Prospects" },
    { id: "groupements", libelle: "Groupements" },
  ];
</script>

<div class="pile">
  <header class="ligne-large">
    <h1 class="espace">Clients</h1>
    <button class="bouton" onclick={() => (nouveauProspect = true)}><Icone nom="plus" /> Nouveau prospect</button>
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}
      <button role="tab" aria-selected={onglet === o.id || (o.id === "liste" && onglet === "carte")} onclick={() => aller("clients", o.id)}>{o.libelle}</button>
    {/each}
  </div>

  {#if onglet === "liste" || onglet === "carte"}
    <div class="ligne-large">
      <label class="recherche">
        <Icone nom="chercher" taille={18} />
        <span class="sr">Chercher un client</span>
        <input bind:value={recherche} placeholder="Nom, ville, contact, groupement…" />
      </label>
      <div class="bascule" role="radiogroup" aria-label="Affichage">
        <button role="radio" aria-checked={onglet === "liste"} onclick={() => aller("clients", "liste", filtre)}><Icone nom="liste" taille={18} /> Liste</button>
        <button role="radio" aria-checked={onglet === "carte"} onclick={() => aller("clients", "carte", filtre)}><Icone nom="carte" taille={18} /> Carte</button>
      </div>
      {#if onglet === "liste"}
        <label class="ligne second petit-texte">Trier par
          <select class="champ" style="width: auto; min-height: 40px" bind:value={tri}>
            <option value="ca">CA sur 12 mois</option>
            <option value="evolution">Plus forte baisse</option>
            <option value="silence">Plus long silence</option>
            <option value="nom">Nom</option>
          </select>
        </label>
      {/if}
    </div>
    <div class="ligne" style="flex-wrap: wrap" role="group" aria-label="Filtrer">
      {#each filtres as f}
        <button class="pastille" class:choisie={filtre === f.id} onclick={() => aller("clients", onglet, f.id)}>
          {f.libelle} <span class="nombre">{f.n}</span>
        </button>
      {/each}
    </div>
    {#if filtre !== "tous" && filtres.find((f) => f.id === filtre)}
      {@const exemple = liste[0]}
      {#if exemple?.a_faire && SEGMENTS.includes(filtre)}<p class="conseil"><Icone nom="info" taille={18} /> <span><strong>{filtre} :</strong> {exemple.a_faire}</span></p>{/if}
    {/if}

    {#if onglet === "liste"}
      <section class="carte" style="padding: 6px 0">
        <table class="tableau">
          <thead>
            <tr><th style="padding-left: 18px">Client</th><th>Segment</th><th class="nombre">CA 12 mois</th><th class="nombre">Sur un an</th><th>Dernière commande</th><th>Signaux</th><th></th></tr>
          </thead>
          <tbody>
            {#each liste as c (c.nom)}
              {@const e = variation(c.ca12, c.ca12_avant)}
              <tr class="cliquable" onclick={() => ouvrirClient(c.nom)}>
                <td style="padding-left: 18px"><strong>{c.nom}</strong><br /><span class="discret petit-texte">{c.type} · {c.ville}{c.groupement ? ` · ${c.groupement}` : ""}</span></td>
                <td>{#if c.segment}<span class="pastille {couleurSegment(c.segment)}">{c.segment}</span>{/if}</td>
                <td class="nombre"><strong>{euros(c.ca12)}</strong></td>
                <td class="nombre"><span class={e == null ? "discret" : e < 0 ? "baisse" : "hausse"}>{pourcent(e)}</span></td>
                <td>{relatif(c.derniere_commande, AUJOURDHUI)}</td>
                <td>
                  <div class="ligne" style="flex-wrap: wrap">
                    {#if c.risque}<span class="pastille {couleurRisque(c.risque)}">Risque {c.risque.toLowerCase()}</span>{/if}
                    {#if (c.echu ?? 0) > 0}<span class="pastille rouge">{euros(c.echu)} échus</span>{/if}
                  </div>
                </td>
                <td onclick={(ev) => ev.stopPropagation()}>
                  {#if c.telephone}<a class="bouton icone discret" href={`tel:${c.telephone}`} aria-label={`Appeler ${c.nom}`}><Icone nom="telephone" taille={18} /></a>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if !liste.length}<p class="vide">Aucun client ne correspond.</p>{/if}
      </section>
    {:else}
      <section class="carte"><Carte clients={liste} /></section>
    {/if}

  {:else if onglet === "prospects"}
    <div class="colonnes">
      {#each ETAPES as etape}
        {@const ici = prospects.filter((p) => p["Étape"] === etape)}
        <section class="colonne" aria-label={etape}>
          <h2 class="ligne">{etape} <span class="pastille">{ici.length}</span></h2>
          {#each ici as p}
            <button class="carte cliquable pile-serree" onclick={() => ouvrirClient(p.Client)}>
              <strong>{p.Client}</strong>
              <span class="discret petit-texte">{p.Type} · {p.Ville}</span>
              <span class="petit-texte">Potentiel {euros(p.Potentiel)}{p["Montant de l'offre"] ? ` · offre ${euros(p["Montant de l'offre"])}` : ""}</span>
              <span class="petit-texte second">Dernier contact : {jourCourt(p["Dernier contact"])}</span>
              {#if p["À relancer"]}<span class="pastille ambre">À relancer</span>{/if}
              {#if p["Visite prévue"]}<span class="pastille bleue">Visite le {jourCourt(p["Visite prévue"])}</span>{/if}
            </button>
          {/each}
          {#if !ici.length}<p class="discret petit-texte">—</p>{/if}
        </section>
      {/each}
    </div>
    <p class="discret petit-texte">Dans le produit, comme dans la maquette : taux de transformation, cycle de vente et rythme des affaires en tête de cet onglet.</p>

  {:else if onglet === "groupements"}
    <div class="grille-cartes">
      {#each groupements as g}
        {@const e = variation(g.ca, g.avant)}
        <section class="carte pile-serree">
          <div class="ligne"><Icone nom="groupe" /><h2 class="espace">{g.nom}</h2></div>
          <div class="chiffre moyen">{euros(g.ca)}</div>
          <p class="second petit-texte">sur 12 mois · <span class={e != null && e < 0 ? "baisse" : "hausse"}>{pourcent(e)}</span> · {g.membres.length} clients</p>
          <ul class="membres">
            {#each g.membres.slice(0, 5) as c}<li><button class="lien" onclick={() => ouvrirClient(c.nom)}>{c.nom}</button> <span class="discret nombre">{euros(c.ca12)}</span></li>{/each}
            {#if g.membres.length > 5}<li class="discret">et {g.membres.length - 5} autres</li>{/if}
          </ul>
        </section>
      {/each}
    </div>
  {/if}
</div>


{#if nouveauProspect}
  <SaisieFicheClient fermer={() => (nouveauProspect = false)} enregistre={(n) => ouvrirClient(n)} />
{/if}
<style>
  .bascule { display: inline-flex; border: 1px solid var(--bord-fort); border-radius: 8px; overflow: hidden; }
  .bascule button { display: inline-flex; align-items: center; gap: 6px; min-height: 42px; padding: 0 14px; background: var(--surface); color: var(--texte-2); font-weight: 600; border: none; cursor: pointer; }
  .bascule button + button { border-left: 1px solid var(--bord-fort); }
  .bascule button[aria-checked="true"] { background: var(--action-doux); color: var(--action); }
  .recherche { flex: 1; max-width: 460px; display: flex; align-items: center; gap: 8px; border: 1px solid var(--bord-fort); border-radius: 8px; padding: 0 12px; background: var(--surface); color: var(--texte-3); }
  .recherche input { flex: 1; border: none; outline: none; background: none; min-height: 44px; color: var(--texte); }
  .conseil { display: flex; gap: 8px; align-items: flex-start; padding: 10px 12px; border-radius: 8px; background: var(--action-doux); font-size: 14px; }
  .colonnes { display: grid; grid-template-columns: repeat(5, minmax(200px, 1fr)); gap: 12px; overflow-x: auto; }
  .colonne { display: flex; flex-direction: column; gap: 10px; background: var(--surface-2); border: 1px solid var(--bord); border-radius: var(--rayon); padding: 12px; min-height: 200px; }
  .colonne h2 { font-size: 15px; }
  .colonne .carte { padding: 12px; align-items: flex-start; }
  .membres { list-style: none; padding: 0; margin: 4px 0 0; font-size: 14px; }
  .membres li { display: flex; justify-content: space-between; gap: 8px; padding: 3px 0; }
  .lien { background: none; border: none; padding: 0; cursor: pointer; color: inherit; text-align: left; }
  .lien:hover { color: var(--action); text-decoration: underline; }
</style>
