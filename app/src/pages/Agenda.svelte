<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import TourneeJour from "../lib/TourneeJour.svelte";
  import { D, AUJOURDHUI, client, visitesVisibles, clientsVisibles, couleurSegment } from "../lib/donnees.svelte";
  import { aller, ouvrirClient, ui, annoncer } from "../lib/etat.svelte";
  import { ajouterJours, date, iso, jourBref, jourCourt, relatif, euros, moisCourts } from "../lib/format";

  let { onglet }: { onglet: string } = $props();

  // --- Semaine ---
  let decalage = $state(0);
  const lundi = $derived.by(() => {
    const d = date(AUJOURDHUI);
    d.setDate(d.getDate() - ((d.getDay() + 6) % 7) + decalage * 7);
    return iso(d);
  });
  const jours = $derived(Array.from({ length: 7 }, (_, i) => ajouterJours(lundi, i)));
  const visites = $derived(visitesVisibles());
  const etat = (v: (typeof visites)[number]) =>
    v.date_visite >= AUJOURDHUI && !v.compte_rendu ? { libelle: "Prévue", couleur: "bleue" }
    : v.compte_rendu ? { libelle: "Faite", couleur: "verte" } : { libelle: "Compte rendu à écrire", couleur: "ambre" };

  const derniereVisite = (nom: string) => visites.filter((v) => v.client === nom && v.date_visite < AUJOURDHUI && v.compte_rendu).map((v) => v.date_visite).sort().at(-1);

  // --- Couverture des gros clients : ceux qui font 80 % du CA, vus depuis 60 jours ? ---
  const gros = $derived.by(() => {
    const tries = clientsVisibles().filter((c) => c.ca12 > 0).sort((a, b) => b.ca12 - a.ca12);
    const total = tries.reduce((s, c) => s + c.ca12, 0);
    let cumul = 0;
    return tries.filter((c) => { const garde = cumul < total * 0.8; cumul += c.ca12; return garde; })
      .map((c) => ({ c, vue: derniereVisite(c.nom) }));
  });
  const vus = $derived(gros.filter((g) => g.vue && g.vue >= ajouterJours(AUJOURDHUI, -60)));

  const onglets = [
    { id: "semaine", libelle: "Semaine" },
    { id: "tournee", libelle: "Tournée" },
    { id: "couverture", libelle: "Couverture des gros clients" },
  ];
</script>

<div class="pile">
  <header class="ligne-large">
    <h1 class="espace">Agenda</h1>
    <button class="bouton principal" onclick={() => aller("agenda", "tournee")}><Icone nom="tournee" /> Préparer une tournée</button>
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}
      <button role="tab" aria-selected={onglet === o.id} onclick={() => aller("agenda", o.id)}>{o.libelle}</button>
    {/each}
  </div>

  {#if onglet === "semaine"}
    <div class="ligne">
      <button class="bouton icone" onclick={() => decalage--} aria-label="Semaine précédente"><Icone nom="gauche" /></button>
      <button class="bouton" onclick={() => (decalage = 0)}>Aujourd'hui</button>
      <button class="bouton icone" onclick={() => decalage++} aria-label="Semaine suivante"><Icone nom="droite" /></button>
      <h2 style="margin-left: 8px">Semaine du {jourCourt(lundi)}</h2>
    </div>
    <div class="semaine">
      {#each jours as j}
        {@const duJour = visites.filter((v) => v.date_visite === j)}
        {@const actions = visites.filter((v) => v.action && !v.action_faite && v.echeance === j)}
        <section class="jour" class:aujourdhui={j === AUJOURDHUI} aria-label={jourBref(j)}>
          <h3>{jourBref(j)}</h3>
          {#each duJour as v (v.id)}
            {@const e = etat(v)}
            <button class="evenement {e.couleur}" onclick={() => (e.libelle === "Compte rendu à écrire" ? (ui.noter = { client: v.client }) : ouvrirClient(v.client))}>
              {#if v.heure}<span class="nombre">{v.heure}</span>{/if}
              <strong>{v.client}</strong>
              <span class="petit-texte">{v.type} · {e.libelle}</span>
            </button>
          {/each}
          {#each actions as v (v.id)}
            <button class="evenement action-due" class:retard={j < AUJOURDHUI} onclick={() => ouvrirClient(v.client)}>
              <span class="petit-texte"><Icone nom="horloge" taille={14} /> À faire</span>
              <strong>{v.action}</strong>
              <span class="petit-texte">{v.client}</span>
            </button>
          {/each}
        </section>
      {/each}
    </div>
    <p class="discret petit-texte">Vue mois, et la liste de la période pour modifier une visite, comme dans la maquette.</p>

  {:else if onglet === "tournee"}
    <TourneeJour />

  {:else if onglet === "couverture"}
    <section class="carte">
      <div class="carte-titre"><Icone nom="cible" /><h2>Gros clients vus depuis 60 jours</h2></div>
      <p><span class="chiffre">{vus.length} sur {gros.length}</span> <span class="second">· les clients qui font ensemble 80 % du CA des 12 derniers mois</span></p>
      <table class="tableau" style="margin-top: 12px">
        <thead><tr><th>Client</th><th class="nombre">CA 12 mois</th><th>Dernière visite</th><th></th></tr></thead>
        <tbody>
          {#each gros as g (g.c.nom)}
            {@const ok = g.vue && g.vue >= ajouterJours(AUJOURDHUI, -60)}
            <tr class="cliquable" onclick={() => ouvrirClient(g.c.nom)}>
              <td><strong>{g.c.nom}</strong> <span class="discret petit-texte">· {g.c.ville}</span></td>
              <td class="nombre">{euros(g.c.ca12)}</td>
              <td>{g.vue ? relatif(g.vue, AUJOURDHUI) : "jamais"}</td>
              <td>{#if ok}<span class="pastille verte">Vu</span>{:else}<span class="pastille ambre">À voir</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
</div>

<style>
  .semaine { display: grid; grid-template-columns: repeat(7, minmax(130px, 1fr)); gap: 8px; overflow-x: auto; }
  .jour { background: var(--surface); border: 1px solid var(--bord); border-radius: var(--rayon); padding: 10px; min-height: 260px; display: flex; flex-direction: column; gap: 6px; }
  .jour.aujourdhui { border: 2px solid var(--action); }
  .jour h3 { font-size: 14px; color: var(--texte-2); text-transform: capitalize; }
  .evenement { display: flex; flex-direction: column; gap: 2px; text-align: left; border: none; border-left: 4px solid var(--texte-3); border-radius: 6px; padding: 6px 8px; background: var(--surface-2); cursor: pointer; font-size: 14px; }
  .evenement.bleue { border-left-color: var(--bleu); background: var(--bleu-doux); }
  .evenement.verte { border-left-color: var(--vert); }
  .evenement.ambre { border-left-color: var(--ambre); background: var(--ambre-doux); }
  .evenement.action-due { border-left-style: dashed; }
  .evenement.retard { border-left-color: var(--rouge); background: var(--rouge-doux); }
  .lien { background: none; border: none; padding: 0; cursor: pointer; color: inherit; text-align: left; }
  .lien:hover { color: var(--action); text-decoration: underline; }
</style>
