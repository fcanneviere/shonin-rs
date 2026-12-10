<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import Jauge from "../lib/Jauge.svelte";
  import { D } from "../lib/donnees";
  import { aller, perimetre, ui } from "../lib/etat.svelte";
  import { euros, pourcent, variation, moisCourts } from "../lib/format";
  import { md } from "../lib/texte";

  let { onglet }: { onglet: string } = $props();

  const statuts = ["En retard", "En cours", "Dans les temps", "Atteint"];
  const objectifs = $derived(
    D.objectifs.filter((o) => !perimetre.commercial || o["Périmètre"] === "Global" || String(o["Périmètre"]).includes(perimetre.commercial)),
  );
  const maxMois = Math.max(...D.ca_mois.flatMap((m) => [m.ca ?? 0, m.ca_avant ?? 0]));
  const equipe = $derived(
    D.commerciaux.map((nom) => {
      const siens = D.clients.filter((c) => c.commercial === nom && !c.prospect);
      const ca = siens.reduce((s, c) => s + c.ca12, 0), avant = siens.reduce((s, c) => s + c.ca12_avant, 0);
      return { nom, clients: siens.length, ca, evolution: variation(ca, avant), impayes: siens.reduce((s, c) => s + (c.echu ?? 0), 0),
               risque: siens.filter((c) => c.risque === "Élevé").length };
    }).sort((a, b) => b.ca - a.ca),
  );
  const analyses = [
    { titre: "Fidélité", texte: "Part du CA conservée d'une année sur l'autre, clients gardés, perdus et nouveaux.", question: "Quelle est la rétention de mes clients ?" },
    { titre: "Cohortes", texte: "Les clients groupés par année de première commande, et leur CA chaque année.", question: "Cohortes de clients" },
    { titre: "Segments", texte: "Récence, fréquence et montant de chaque client, et que faire.", question: "Segmente mes clients" },
    { titre: "Remises à revoir", texte: "Remises plus fortes que pour les clients du même type, et ce qu'elles coûtent.", question: "Quels clients ont des remises trop fortes ?" },
    { titre: "Marges et prix plancher", texte: "Marge par client, produit ou famille, et ventes sous le prix plancher.", question: "Quelle est ma marge ?" },
    { titre: "Carnet de commandes", texte: "Commandé et pas encore facturé : à livrer, livré à facturer.", question: "Mon carnet de commandes" },
    { titre: "Tableau croisé", texte: "Lignes et colonnes au choix, export Excel.", question: "" },
    { titre: "Questions posées", texte: "Le journal de l'assistant : ce qui a été compris, confirmé, refusé.", question: "" },
  ];
  const onglets = [
    { id: "objectifs", libelle: "Objectifs" },
    { id: "chiffres", libelle: "Mes chiffres" },
    { id: "equipe", libelle: "Équipe" },
    { id: "analyses", libelle: "Analyses" },
  ];
  function demander(q: string) {
    ui.question = q;
    ui.assistant = true;
  }
</script>

<div class="pile">
  <header class="ligne-large">
    <h1 class="espace">Résultats</h1>
    {#if onglet === "objectifs"}<button class="bouton"><Icone nom="plus" /> Nouvel objectif</button>{/if}
  </header>

  <div class="onglets" role="tablist">
    {#each onglets as o}<button role="tab" aria-selected={onglet === o.id} onclick={() => aller("resultats", o.id)}>{o.libelle}</button>{/each}
  </div>

  {#if onglet === "objectifs"}
    {#each statuts as s}
      {@const ici = objectifs.filter((o) => o["Statut"] === s)}
      {#if ici.length}
        <section>
          <h2 class="ligne" style="margin-bottom: 10px">{s} <span class="pastille">{ici.length}</span></h2>
          <div class="grille-objectifs">
            {#each ici as o}<div class="carte"><Jauge objectif={o} detail /></div>{/each}
          </div>
        </section>
      {/if}
    {/each}

  {:else if onglet === "chiffres"}
    <div class="grille-2">
      <section class="carte">
        <div class="carte-titre"><Icone nom="resultats" /><h2>Chiffre d'affaires mois par mois</h2></div>
        <div class="graphe" role="img" aria-label="CA mensuel 2026 comparé à 2025">
          {#each D.ca_mois as m}
            <div class="mois">
              <div class="barres">
                <div class="barre avant" style:height={`${((m.ca_avant ?? 0) / maxMois) * 100}%`} title={`${moisCourts[m.mois - 1]} 2025 : ${euros(m.ca_avant)}`}></div>
                <div class="barre" style:height={`${((m.ca ?? 0) / maxMois) * 100}%`} title={`${moisCourts[m.mois - 1]} 2026 : ${euros(m.ca)}`}></div>
              </div>
              <span class="petit-texte discret">{moisCourts[m.mois - 1]}</span>
            </div>
          {/each}
        </div>
        <div class="ligne petit-texte"><span class="rond"></span> 2026 <span class="rond avant"></span> 2025 <span class="discret">· décembre 2026 en cours</span></div>
      </section>
      <section class="carte">
        <div class="carte-titre"><Icone nom="euro" /><h2>{D.chiffre_affaires.titre}</h2></div>
        <div class="md">{@html md(D.chiffre_affaires.texte)}</div>
        <p class="calcul">Calcul : Chiffre d'affaires · du 01/01/2026 au 08/12/2026 · toutes les ventes</p>
      </section>
    </div>
    <p class="discret petit-texte">Dans le produit : carnet de commandes, détail des commandes, remises, marges et prix plancher, avec la période et le détail (client, produit, famille, ville, groupement, commercial) choisis en haut de l'écran.</p>

  {:else if onglet === "equipe"}
    <section class="carte" style="padding: 6px 0">
      <table class="tableau">
        <thead><tr><th style="padding-left: 18px">Commercial</th><th class="nombre">Clients</th><th class="nombre">CA 12 mois</th><th class="nombre">Sur un an</th><th class="nombre">Impayés</th><th class="nombre">Clients qui décrochent</th></tr></thead>
        <tbody>
          {#each equipe as e}
            <tr class="cliquable" onclick={() => (perimetre.commercial = e.nom)}>
              <td style="padding-left: 18px"><strong>{e.nom}</strong>{e.nom === D.moi ? " (moi)" : ""}</td>
              <td class="nombre">{e.clients}</td>
              <td class="nombre"><strong>{euros(e.ca)}</strong></td>
              <td class="nombre"><span class={e.evolution != null && e.evolution < 0 ? "baisse" : "hausse"}>{pourcent(e.evolution)}</span></td>
              <td class="nombre">{euros(e.impayes)}</td>
              <td class="nombre">{e.risque}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
    <p class="discret petit-texte">Cliquer un commercial le choisit comme périmètre, en haut de l'écran.</p>

  {:else if onglet === "analyses"}
    <div class="grille-cartes">
      {#each analyses as a}
        <section class="carte pile-serree">
          <h2>{a.titre}</h2>
          <p class="second">{a.texte}</p>
          <div class="ligne" style="margin-top: auto">
            <button class="bouton petit">Ouvrir</button>
            {#if a.question}<button class="bouton petit discret" onclick={() => demander(a.question)}><Icone nom="etincelle" taille={16} /> Demander</button>{/if}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<style>
  .grille-objectifs { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 14px; margin-bottom: 20px; }
  .graphe { display: grid; grid-template-columns: repeat(12, 1fr); gap: 6px; height: 220px; align-items: end; margin-bottom: 8px; }
  .mois { display: flex; flex-direction: column; align-items: center; gap: 4px; height: 100%; }
  .barres { flex: 1; width: 100%; display: flex; align-items: flex-end; justify-content: center; gap: 2px; }
  .barre { width: 40%; background: var(--action); border-radius: 3px 3px 0 0; min-height: 1px; }
  .barre.avant { background: var(--bord-fort); }
  .rond { display: inline-block; width: 12px; height: 12px; border-radius: 3px; background: var(--action); }
  .rond.avant { background: var(--bord-fort); margin-left: 12px; }
  .calcul { font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; margin-top: 12px; }
</style>
