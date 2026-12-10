<script lang="ts">
  import { SvelteSet } from "svelte/reactivity";
  import Icone from "../lib/Icone.svelte";
  import Jauge from "../lib/Jauge.svelte";
  import Carte from "../lib/Carte.svelte";
  import {
    D, AUJOURDHUI, client, clientsVisibles, visitesDuJour, comptesRendusAEcrire, prospectsARelancer,
    incidentsOuverts, ruptures, couleurSegment, couleurRisque, dansPerimetre, marquerFaite, visitesVisibles, DANS_LA_FENETRE,
  } from "../lib/donnees.svelte";
  import { ouvrirClient, ouvrirProduit, aller, ui, perimetre, annoncer } from "../lib/etat.svelte";
  import { euros, pourcent, variation, jourLong, jourCourt, relatif, pluriel } from "../lib/format";
  import { pointCle } from "../lib/preparation";
  import { enLigne } from "../lib/texte";

  const prenom = $derived(perimetre.commercial === D.moi ? D.moi.split(" ")[0] : null);
  const journee = $derived(visitesDuJour());
  const villes = $derived([...new Set(journee.map((v) => client(v.client)?.ville).filter(Boolean))]);
  const comptesRendus = $derived(comptesRendusAEcrire());
  // Une action faite reste affichée, barrée, jusqu'au prochain passage sur la page.
  const faits = new SvelteSet<number>();
  const echues = $derived(visitesVisibles().filter((v) => v.action && v.echeance && v.echeance <= AUJOURDHUI
    && (!v.action_faite || faits.has(v.id))));
  const relances = $derived(prospectsARelancer());
  const clients = $derived(clientsVisibles());
  const impayes = $derived(clients.filter((c) => (c.echu ?? 0) > 0).sort((a, b) => (b.echu ?? 0) - (a.echu ?? 0)));
  const totalEchu = $derived(impayes.reduce((s, c) => s + (c.echu ?? 0), 0));
  const decrochent = $derived(clients.filter((c) => c.risque === "Élevé").sort((a, b) => (b.ca_en_jeu ?? 0) - (a.ca_en_jeu ?? 0)));
  const incidents = $derived(incidentsOuverts());
  const enRupture = ruptures();
  const ca12 = $derived(clients.reduce((s, c) => s + c.ca12, 0));
  const ca12Avant = $derived(clients.reduce((s, c) => s + c.ca12_avant, 0));
  const objectifs = $derived(
    D.objectifs
      .filter((o) => !perimetre.commercial || o["Périmètre"] === "Global" || String(o["Périmètre"]).includes(perimetre.commercial))
      .sort((a, b) => Number(a["Atteint %"]) - Number(b["Atteint %"]))
      .slice(0, 3),
  );
  async function faire(id: number) {
    try {
      await marquerFaite(id);
      faits.add(id);
      annoncer(DANS_LA_FENETRE ? "Action marquée faite" : "Action marquée faite (navigateur : rien n'est enregistré)");
    } catch (e) {
      annoncer(`L'action n'a pas été enregistrée : ${e}`);
    }
  }
</script>

<div class="pile">
  <header>
    <h1>{prenom ? `Bonjour ${prenom}` : perimetre.commercial ? `La journée de ${perimetre.commercial}` : "La journée de l'équipe"}</h1>
    <p class="second">
      {jourLong(AUJOURDHUI)[0].toUpperCase() + jourLong(AUJOURDHUI).slice(1)} ·
      {pluriel(journee.length, "visite prévue", "visites prévues")}{villes.length ? ` à ${villes.join(", ")}` : ""}
      {#if comptesRendus.length} · {pluriel(comptesRendus.length, "compte rendu à écrire", "comptes rendus à écrire")}{/if}
    </p>
  </header>

  <div class="grille-2">
    <div class="pile">
      <section class="carte" aria-labelledby="journee">
        <div class="carte-titre">
          <Icone nom="agenda" />
          <h2 id="journee">Ma journée</h2>
          <button class="bouton petit" onclick={() => aller("agenda", "tournee")}><Icone nom="tournee" taille={18} /> Tournée</button>
        </div>
        {#if journee.length === 0}
          <p class="vide">Rien de prévu aujourd'hui. <button class="bouton discret" onclick={() => aller("agenda", "tournee")}>Préparer une tournée</button></p>
        {/if}
        <ol class="journee">
          {#each journee as v (v.id)}
            {@const c = client(v.client)}
            {@const point = pointCle(v.client)}
            <li>
              <div class="heure nombre">{v.heure ?? "—"}</div>
              <div class="arret">
                <div class="ligne-large">
                  <button class="nom-client" onclick={() => ouvrirClient(v.client)}>{v.client}</button>
                  {#if c?.segment}<span class="pastille {couleurSegment(c.segment)}">{c.segment}</span>{/if}
                  {#if c?.risque === "Élevé"}<span class="pastille rouge"><Icone nom="alerte" taille={14} /> Décroche</span>{/if}
                  {#if (c?.echu ?? 0) > 0}<span class="pastille rouge"><Icone nom="euro" taille={14} /> {euros(c?.echu)} échus</span>{/if}
                </div>
                <p class="discret petit-texte">{v.type} · {c?.adresse}, {c?.ville} · {c?.contact}</p>
                {#if point}
                  <p class="point" class:grave={point.grave}>
                    <strong>{point.titre}</strong> : {@html enLigne(point.texte)}
                  </p>
                {/if}
                <div class="ligne">
                  <button class="bouton principal petit" onclick={() => ouvrirClient(v.client)}><Icone nom="visite" taille={18} /> Préparer</button>
                  {#if c?.telephone}<a class="bouton petit" href={`tel:${c.telephone}`}><Icone nom="telephone" taille={18} /> Appeler</a>{/if}
                  <button class="bouton petit discret" onclick={() => (ui.noter = { client: v.client })}><Icone nom="crayon" taille={18} /> Noter</button>
                </div>
              </div>
            </li>
          {/each}
        </ol>
      </section>

      <section class="carte" aria-labelledby="presse">
        <div class="carte-titre"><Icone nom="horloge" /><h2 id="presse">Ce qui presse</h2></div>
        <div class="pile">
          {#if comptesRendus.length}
            <div>
              <h3 class="groupe">Comptes rendus à écrire <span class="pastille ambre">{comptesRendus.length}</span></h3>
              {#each comptesRendus as v (v.id)}
                <div class="tache">
                  <div class="espace">
                    <button class="lien" onclick={() => ouvrirClient(v.client)}>{v.client}</button>
                    <span class="discret petit-texte">· {v.type.toLowerCase()} du {jourCourt(v.date_visite)}</span>
                  </div>
                  <button class="bouton petit" onclick={() => (ui.noter = { client: v.client })}><Icone nom="crayon" taille={18} /> Écrire</button>
                </div>
              {/each}
            </div>
          {/if}
          {#if echues.length}
            <div>
              <h3 class="groupe">Actions promises, échéance passée <span class="pastille rouge">{echues.filter((v) => !faits.has(v.id)).length}</span></h3>
              {#each echues as v (v.id)}
                <div class="tache" class:faite={faits.has(v.id)}>
                  <div class="espace">
                    <div>{v.action}</div>
                    <span class="discret petit-texte">
                      <button class="lien" onclick={() => ouvrirClient(v.client)}>{v.client}</button> · promis pour le {jourCourt(v.echeance)} ({relatif(v.echeance, AUJOURDHUI)})
                    </span>
                  </div>
                  <button class="bouton petit" onclick={() => faire(v.id)}
                    disabled={faits.has(v.id)}><Icone nom="coche" taille={18} /> {faits.has(v.id) ? "Faite" : "C'est fait"}</button>
                </div>
              {/each}
            </div>
          {/if}
          {#if relances.length}
            <div>
              <h3 class="groupe">Prospects à relancer <span class="pastille ambre">{relances.length}</span></h3>
              {#each relances as p}
                <div class="tache">
                  <div class="espace">
                    <button class="lien" onclick={() => ouvrirClient(p.Client)}>{p.Client}</button>
                    <span class="discret petit-texte">· {p["Étape"]}{p["Montant de l'offre"] ? `, offre de ${euros(p["Montant de l'offre"])}` : ""} · dernier contact {relatif(p["Dernier contact"], AUJOURDHUI)}</span>
                  </div>
                  {#if p["Téléphone"]}<a class="bouton petit" href={`tel:${p["Téléphone"]}`}><Icone nom="telephone" taille={18} /> Appeler</a>{/if}
                </div>
              {/each}
            </div>
          {/if}
          {#if !comptesRendus.length && !echues.length && !relances.length}<p class="vide">Rien en retard.</p>{/if}
        </div>
      </section>
    </div>

    <div class="pile">
      {#if journee.length}
        <section class="carte" aria-labelledby="trajet">
          <div class="carte-titre"><Icone nom="lieu" /><h2 id="trajet">Mes visites du jour</h2>
            <button class="lien" onclick={() => aller("agenda", "tournee")}>Tournée</button></div>
          <Carte clients={journee.map((v) => client(v.client)).filter((c) => c != null)} etapes={journee.map((v) => v.heure ?? "")} hauteur="300px" />
        </section>
      {/if}
      <section class="carte" aria-labelledby="surveiller">
        <div class="carte-titre"><Icone nom="alerte" /><h2 id="surveiller">À surveiller</h2></div>
        <div class="pile">
          {#if impayes.length}
            <div>
              <div class="ligne"><span class="pastille rouge">Impayés</span><span class="espace"></span><strong class="nombre">{euros(totalEchu)}</strong></div>
              <ul class="petite-liste">
                {#each impayes.slice(0, 3) as c}
                  <li><button class="lien" onclick={() => ouvrirClient(c.nom, "comptes")}>{c.nom}</button> <span class="nombre">{euros(c.echu)}</span> <span class="discret">· {c.retard} j</span></li>
                {/each}
              </ul>
              {#if impayes.length > 3}<button class="bouton discret petit" onclick={() => aller("clients", "liste", "impayes")}>Les {impayes.length} clients</button>{/if}
            </div>
          {/if}
          {#if decrochent.length}
            <div>
              <div class="ligne"><span class="pastille rouge">Clients qui décrochent</span><span class="espace"></span><strong>{decrochent.length}</strong></div>
              <ul class="petite-liste">
                {#each decrochent.slice(0, 3) as c}
                  <li><button class="lien" onclick={() => ouvrirClient(c.nom)}>{c.nom}</button> <span class="discret">· {c.jours_sans_commande} j sans commande, {euros(c.ca_en_jeu)} par an en jeu</span></li>
                {/each}
              </ul>
              {#if decrochent.length > 3}<button class="bouton discret petit" onclick={() => aller("clients", "liste", "risque")}>Les {decrochent.length} clients</button>{/if}
            </div>
          {/if}
          {#if incidents.length}
            <div>
              <div class="ligne"><span class="pastille ambre">Incidents ouverts</span><span class="espace"></span><strong>{incidents.length}</strong></div>
              <ul class="petite-liste">
                {#each incidents as i}
                  <li><button class="lien" onclick={() => ouvrirClient(i.client, "comptes")}>{i.client}</button> <span class="discret">· {i.type.toLowerCase()}, {relatif(i.date_incident, AUJOURDHUI)}</span></li>
                {/each}
              </ul>
            </div>
          {/if}
          {#if enRupture.length}
            <div>
              <div class="ligne"><span class="pastille ambre">En rupture</span><span class="espace"></span><strong>{enRupture.length}</strong></div>
              <ul class="petite-liste">
                {#each enRupture as p}
                  <li><button class="lien" onclick={() => ouvrirProduit(p.produit)}>{p.produit}</button> <span class="discret">· jusqu'au {jourCourt(p.rupture)}</span></li>
                {/each}
              </ul>
            </div>
          {/if}
        </div>
      </section>

      <section class="carte" aria-labelledby="objectifs">
        <div class="carte-titre">
          <Icone nom="cible" /><h2 id="objectifs">Objectifs</h2>
          <button class="bouton discret petit" onclick={() => aller("resultats", "objectifs")}>Tous</button>
        </div>
        <div class="pile">
          {#each objectifs as o}
            <Jauge objectif={o} />
          {/each}
        </div>
      </section>

      <section class="carte" aria-labelledby="annee">
        <div class="carte-titre"><Icone nom="resultats" /><h2 id="annee">Sur 12 mois</h2></div>
        <div class="chiffre">{euros(ca12)}</div>
        <p class="second">
          facturés,
          {#if variation(ca12, ca12Avant) != null}
            <span class={variation(ca12, ca12Avant)! >= 0 ? "hausse" : "baisse"}>{pourcent(variation(ca12, ca12Avant))}</span> sur un an
          {/if}
          · {pluriel(clients.filter((c) => !c.prospect).length, "client")}
        </p>
        <button class="bouton discret petit" onclick={() => aller("resultats", "chiffres")}>Mes chiffres</button>
      </section>
    </div>
  </div>
</div>

<style>
  .journee { list-style: none; margin: 0; padding: 0; }
  .journee li { display: grid; grid-template-columns: 64px 1fr; gap: 12px; padding: 14px 0; border-top: 1px solid var(--bord); }
  .journee li:first-child { border-top: none; padding-top: 0; }
  .heure { font-family: var(--police-titre); font-size: 20px; font-weight: 650; color: var(--action); }
  .arret { display: flex; flex-direction: column; gap: 6px; }
  .nom-client, .lien { background: none; border: none; padding: 0; cursor: pointer; color: inherit; font-weight: 650; text-align: left; }
  .nom-client { font-size: 17px; font-family: var(--police-titre); }
  .nom-client:hover, .lien:hover { color: var(--action); text-decoration: underline; }
  .point { background: var(--surface-2); border-radius: 8px; padding: 8px 12px; font-size: 14px; }
  .point.grave { background: var(--rouge-doux); }
  .groupe { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; color: var(--texte-2); }
  .tache { display: flex; align-items: center; gap: 12px; padding: 8px 0; border-top: 1px solid var(--bord); }
  .tache.faite { opacity: .55; }
  .tache.faite > .espace > div { text-decoration: line-through; }
  .petite-liste { list-style: none; margin: 6px 0 0; padding: 0; font-size: 14px; }
  .petite-liste li { padding: 3px 0; }
</style>
