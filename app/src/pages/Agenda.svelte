<script lang="ts">
  import Icone from "../lib/Icone.svelte";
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

  // --- Tournée : ordre de passage à vol d'oiseau majoré de 30 %, 50 km/h, 45 min par visite (règles de la maquette) ---
  let jourTournee = $state(AUJOURDHUI);
  const etapes = $derived(visites.filter((v) => v.date_visite === jourTournee).sort((a, b) => (a.heure ?? "").localeCompare(b.heure ?? "")));
  function km(a: { latitude: number | null; longitude: number | null }, b: { latitude: number | null; longitude: number | null }) {
    if (a.latitude == null || b.latitude == null) return 0;
    const r = Math.PI / 180, dLat = (b.latitude - a.latitude) * r, dLon = (b.longitude! - a.longitude!) * r;
    const h = Math.sin(dLat / 2) ** 2 + Math.cos(a.latitude * r) * Math.cos(b.latitude * r) * Math.sin(dLon / 2) ** 2;
    return 6371 * 2 * Math.asin(Math.sqrt(h)) * 1.3;
  }
  const trajets = $derived(etapes.map((v, i) => (i ? km(client(etapes[i - 1].client)!, client(v.client)!) : 0)));
  const totalKm = $derived(trajets.reduce((s, x) => s + x, 0));
  const villesDuJour = $derived(new Set(etapes.map((v) => client(v.client)?.ville)));
  const derniereVisite = (nom: string) => visites.filter((v) => v.client === nom && v.date_visite < AUJOURDHUI && v.compte_rendu).map((v) => v.date_visite).sort().at(-1);
  const suggestions = $derived(
    clientsVisibles()
      .filter((c) => villesDuJour.has(c.ville) && !etapes.some((v) => v.client === c.nom))
      .map((c) => ({
        c,
        raison: c.risque === "Élevé" ? "décroche" : c.segment === "À reconquérir" ? "à reconquérir" : (c.echu ?? 0) > 0 ? "impayé"
          : c.prospect ? "prospect" : c.segment === "Piliers" ? "gros client" : null,
      }))
      .filter((x) => x.raison)
      .slice(0, 5),
  );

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
    <div class="grille-2">
      <section class="carte">
        <div class="carte-titre">
          <Icone nom="tournee" /><h2>Tournée du {jourBref(jourTournee)}</h2>
          <input type="date" class="champ" style="width: auto" bind:value={jourTournee} min={AUJOURDHUI} aria-label="Jour de la tournée" />
        </div>
        {#if !etapes.length}
          <p class="vide">Aucune visite prévue ce jour. Ajoutez des clients depuis les suggestions.</p>
        {:else}
          <p class="second">{etapes.length} étapes · environ <strong>{Math.round(totalKm)} km</strong> · départ du premier client</p>
          <ol class="etapes">
            {#each etapes as v, i (v.id)}
              {@const c = client(v.client)}
              {#if i}<li class="trajet discret petit-texte"><Icone nom="tournee" taille={14} /> {Math.round(trajets[i])} km · {Math.round((trajets[i] / 50) * 60)} min</li>{/if}
              <li class="etape">
                <span class="numero">{i + 1}</span>
                <div class="espace">
                  <button class="lien" onclick={() => ouvrirClient(v.client)}><strong>{v.client}</strong></button>
                  <div class="discret petit-texte">{v.heure ?? ""} · {c?.adresse}, {c?.ville}</div>
                </div>
                {#if c?.segment}<span class="pastille {couleurSegment(c.segment)}">{c.segment}</span>{/if}
              </li>
            {/each}
          </ol>
          <div class="ligne" style="margin-top: 12px; flex-wrap: wrap">
            <button class="bouton principal" onclick={() => annoncer("Visites prévues (prototype : rien n'est enregistré)")}><Icone nom="coche" /> Prévoir ces visites</button>
            <button class="bouton" onclick={() => annoncer("Fichier .ics prêt pour Outlook (prototype)")}><Icone nom="agenda" /> Ouvrir dans Outlook</button>
          </div>
        {/if}
        <p class="discret petit-texte" style="margin-top: 12px">Distances à vol d'oiseau majorées de 30 %, à 50 km/h, 45 minutes par visite : un ordre de grandeur, sans internet.</p>
      </section>

      <section class="carte">
        <div class="carte-titre"><Icone nom="etincelle" /><h2>À voir sur le chemin</h2></div>
        {#if !suggestions.length}<p class="discret">Aucune suggestion pour ce jour.</p>{/if}
        {#each suggestions as s (s.c.nom)}
          <div class="tache">
            <div class="espace">
              <button class="lien" onclick={() => ouvrirClient(s.c.nom)}><strong>{s.c.nom}</strong></button>
              <div class="discret petit-texte">{s.c.ville} · {s.raison}{s.c.derniere_commande ? ` · dernière commande ${relatif(s.c.derniere_commande, AUJOURDHUI)}` : ""}</div>
            </div>
            <button class="bouton petit" onclick={() => annoncer(`${s.c.nom} ajouté à la tournée (prototype)`)}><Icone nom="plus" taille={18} /> Ajouter</button>
          </div>
        {/each}
      </section>
    </div>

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
  .etapes { list-style: none; margin: 12px 0 0; padding: 0; }
  .etape { display: flex; align-items: center; gap: 12px; padding: 8px 0; }
  .numero { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 50%; background: var(--action); color: var(--sur-action); font-weight: 700; flex: none; }
  .trajet { display: flex; align-items: center; gap: 6px; padding: 2px 0 2px 44px; }
  .tache { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--bord); }
  .lien { background: none; border: none; padding: 0; cursor: pointer; color: inherit; text-align: left; }
  .lien:hover { color: var(--action); text-decoration: underline; }
</style>
