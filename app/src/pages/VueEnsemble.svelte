<script lang="ts">
  // Vue d'ensemble : l'état du portefeuille en un écran, pour le périmètre choisi en haut.
  // Chaque bloc mène au détail : un clic sur une tuile, une barre ou un point ouvre la liste ou la fiche.
  import Icone from "../lib/Icone.svelte";
  import Jauge from "../lib/Jauge.svelte";
  import Carte from "../lib/Carte.svelte";
  import BarresMois from "../lib/BarresMois.svelte";
  import { D, AUJOURDHUI, couleurSegment, clientsVisibles, totaux } from "../lib/donnees.svelte";
  import { aller, ouvrirClient, perimetre } from "../lib/etat.svelte";
  import { euros, eurosCourt, pourcent, jourCourt, ajouterJours, pluriel } from "../lib/format";

  // Tous les totaux viennent de Rust (`ecrans::tableau_de_bord`) : la page ne fait que les afficher.
  const t = $derived(totaux());
  // La carte place les clients du périmètre : affichage seul, sans calcul.
  const clients = $derived(clientsVisibles());
  const mois = $derived(t.mois);
  const segments = $derived(t.segments);
  const familles = $derived(t.familles);
  const maxFamille = $derived(Math.max(1, ...familles.map((f) => f.ca)));
  const hausses = $derived(t.hausses);
  const baisses = $derived(t.baisses);

  const objectifs = $derived(
    D.objectifs.filter((o) => !perimetre.commercial || o["Périmètre"] === "Global" || String(o["Périmètre"]).includes(perimetre.commercial)),
  );
  const enRetard = $derived(objectifs.filter((o) => o["Statut"] === "En retard").length);


  const tuiles = $derived([
    { titre: "CA sur 12 mois", valeur: eurosCourt(t.ca12), detail: `${pourcent(t.evolution)} sur un an`, sens: t.evolution, aller: ["resultats", "chiffres"] },
    { titre: "Marge brute depuis janvier", valeur: pourcent(t.ca_cout ? (t.marge_annee / t.ca_cout) * 100 : null, false),
      detail: !t.ca_cout ? "Coût des produits inconnu" : t.ca_cout < t.ca_annee ? `${euros(t.marge_annee)} sur ${eurosCourt(t.ca_cout)}, coût connu pour ${pourcent((t.ca_cout / t.ca_annee) * 100, false)} du CA` : `${euros(t.marge_annee)} sur ${eurosCourt(t.ca_annee)}`, sens: null, aller: ["resultats", "chiffres"] },
    { titre: "Clients actifs", valeur: String(t.actifs), detail: `${pluriel(t.nouveaux, "nouveau", "nouveaux")} · ${pluriel(t.perdus, "perdu")}`, sens: null, aller: ["clients", "liste"] },
    { titre: "Carnet de commandes", valeur: eurosCourt(t.carnet), detail: "commandé, pas encore facturé", sens: null, aller: ["resultats", "chiffres"] },
    { titre: "Impayés échus", valeur: eurosCourt(t.echu), detail: pluriel(t.impayes, "client"), sens: t.echu > 0 ? -1 : null, aller: ["clients", "liste", "impayes"] },
    { titre: "Clients à risque élevé", valeur: String(t.risque), detail: `${euros(t.en_jeu)} par an en jeu`, sens: t.risque ? -1 : null, aller: ["clients", "liste", "risque"] },
  ]);
</script>

<div class="pile">
  <p class="second">
    {perimetre.commercial ? `Portefeuille de ${perimetre.commercial}` : "Toute l'équipe"} au {jourCourt(AUJOURDHUI)}.
    Douze mois : du {jourCourt(ajouterJours(AUJOURDHUI, -364))} au {jourCourt(AUJOURDHUI)}, comparés aux douze mois d'avant.
  </p>

  <div class="tuiles">
    {#each tuiles as t}
      <button class="carte cliquable tuile" onclick={() => aller(...t.aller)}>
        <span class="etiquette">{t.titre}</span>
        <span class="chiffre">{t.valeur}</span>
        <span class="petit-texte {t.sens == null ? 'second' : t.sens < 0 ? 'baisse' : 'hausse'}">{t.detail}</span>
      </button>
    {/each}
  </div>

  <div class="grille-2">
    <section class="carte">
      <div class="carte-titre"><Icone nom="resultats" /><h2>Chiffre d'affaires mois par mois</h2>
        <button class="lien" onclick={() => aller("resultats", "chiffres")}>Détail</button></div>
      <BarresMois {mois} />
    </section>
    <section class="carte pile-serree">
      <div class="carte-titre"><Icone nom="cible" /><h2>Objectifs</h2>
        {#if enRetard}<span class="pastille rouge">{enRetard} en retard</span>{/if}
        <button class="lien" onclick={() => aller("resultats", "objectifs")}>Tous</button></div>
      {#each objectifs.slice(0, 4) as o}<Jauge objectif={o} />{/each}
    </section>
  </div>

  <div class="grille-2">
    <section class="carte">
      <div class="carte-titre"><Icone nom="carte" /><h2>Où sont les clients</h2>
        <button class="lien" onclick={() => aller("clients", "carte")}>Plein écran</button></div>
      <Carte clients={clients} coloration="evolution" hauteur="440px" />
    </section>
    <section class="carte pile-serree">
      <div class="carte-titre"><Icone nom="groupe" /><h2>Portefeuille</h2></div>
      <div class="empile" role="img" aria-label="Part du CA par segment">
        {#each segments as s}<div class="part s-{couleurSegment(s.nom) || 'neutre'}" style:flex-grow={s.ca} title={`${s.nom} : ${euros(s.ca)}`}></div>{/each}
      </div>
      <table class="tableau compact">
        <thead><tr><th>Segment</th><th class="nombre">Clients</th><th class="nombre">CA 12 mois</th><th class="nombre">Part</th></tr></thead>
        <tbody>
          {#each segments as s}
            <tr class="cliquable" onclick={() => aller("clients", "liste", s.nom)}>
              <td><span class="rond s-{couleurSegment(s.nom) || 'neutre'}"></span> {s.nom}</td>
              <td class="nombre">{s.n}</td>
              <td class="nombre">{euros(s.ca)}</td>
              <td class="nombre">{pourcent(t.ca12 ? (s.ca / t.ca12) * 100 : null, false)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="discret petit-texte">Cliquer un segment ouvre la liste de ses clients, avec ce qu'il faut faire.</p>
    </section>
  </div>

  <div class="grille-2">
    <section class="carte">
      <div class="carte-titre"><Icone nom="paquet" /><h2>Familles de produits</h2>
        <button class="lien" onclick={() => aller("produits", "catalogue")}>Catalogue</button></div>
      <div class="familles">
        {#each familles as f}
          <span class="nom-famille">{f.nom}</span>
          <div class="piste"><div class="plein" style:width={`${(f.ca / maxFamille) * 100}%`}></div></div>
          <span class="nombre"><strong>{euros(f.ca)}</strong></span>
          <span class="nombre {f.evolution == null ? 'discret' : f.evolution < 0 ? 'baisse' : 'hausse'}">{pourcent(f.evolution)}</span>
        {/each}
      </div>
    </section>
    <section class="carte">
      <div class="carte-titre"><Icone nom="hausse" /><h2>Ce qui bouge le plus</h2></div>
      <div class="bouge">
        <div>
          <h3 class="petit-titre hausse">En hausse</h3>
          {#each hausses as { client, ecart }}
            <button class="ligne-client" onclick={() => ouvrirClient(client)}><span>{client}</span><span class="hausse nombre">+{euros(ecart)}</span></button>
          {/each}
        </div>
        <div>
          <h3 class="petit-titre baisse">En baisse</h3>
          {#each baisses as { client, ecart }}
            <button class="ligne-client" onclick={() => ouvrirClient(client)}><span>{client}</span><span class="baisse nombre">−{euros(-ecart)}</span></button>
          {/each}
        </div>
      </div>
      <p class="discret petit-texte">Écart de CA sur 12 mois par rapport aux 12 mois d'avant.</p>
    </section>
  </div>
</div>

<style>
  .tuiles { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 12px; }
  @media (max-width: 1250px) { .tuiles { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  .tuile { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: left; }
  .tuile .chiffre { font-size: 26px; }
  .empile { display: flex; height: 18px; border-radius: 6px; overflow: hidden; gap: 2px; margin-bottom: 6px; }
  .part { min-width: 4px; }
  .s-verte { background: var(--vert); } .s-action { background: var(--action); } .s-bleue { background: var(--bleu); }
  .s-rouge { background: var(--rouge); } .s-ambre { background: var(--ambre); } .s-neutre { background: var(--texte-3); }
  .rond { display: inline-block; width: 10px; height: 10px; border-radius: 50%; margin-right: 4px; }
  .compact :global(td), .compact :global(th) { padding-top: 7px; padding-bottom: 7px; }
  .familles { display: grid; grid-template-columns: auto 1fr auto auto; gap: 10px 14px; align-items: center; }
  .nom-famille { font-weight: 600; }
  .piste { height: 10px; background: var(--surface-2); border-radius: 5px; overflow: hidden; }
  .plein { height: 100%; background: var(--action); border-radius: 5px; }
  .bouge { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; }
  .petit-titre { font-size: 14px; margin-bottom: 6px; }
  .ligne-client { display: flex; justify-content: space-between; gap: 8px; width: 100%; padding: 7px 0; border: none; border-bottom: 1px solid var(--bord); background: none; color: var(--texte); text-align: left; cursor: pointer; font: inherit; }
  .ligne-client:hover span:first-child { color: var(--action); text-decoration: underline; }
</style>
