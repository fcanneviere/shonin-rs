<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import ConditionsClient from "../lib/ConditionsClient.svelte";
  import GererConditions from "../lib/GererConditions.svelte";
  import SaisieFicheClient from "../lib/SaisieFicheClient.svelte";
  import EditeurLignes from "../lib/EditeurLignes.svelte";
  import { lireFicheClientSaisie, supportVisite, copiePourLeClient, type FicheClientSaisie } from "../lib/donnees.svelte";
  import CommandesClient from "../lib/CommandesClient.svelte";
  import PlanSupport from "../lib/PlanSupport.svelte";
  import {
    D, AUJOURDHUI, client as trouver, visitesDuClient, couleurSegment, couleurRisque, prepa,
  } from "../lib/donnees.svelte";
  import { aller, annoncer, ouvrirClient, ouvrirProduit, ui } from "../lib/etat.svelte";
  import { euros, pourcent, variation, jourCourt, relatif, initiales } from "../lib/format";
  import { preparation, derniereVisite } from "../lib/preparation";
  import { md, enLigne, puces, titreEtTexte, paragraphes } from "../lib/texte";
  import { questionsCochees } from "../lib/visite.svelte";

  let { nom, onglet }: { nom: string; onglet: string } = $props();

  // Saisies : la fiche, ou une liste (interlocuteurs, incidents, concurrents) lue par Rust au moment de l'ouvrir.
  let modifierFiche = $state(false);
  let editeur = $state<{ table: "contacts" | "incidents" | "concurrence"; ajouter: boolean; saisie: FicheClientSaisie } | null>(null);
  let erreurSaisie = $state("");
  function editer(table: "contacts" | "incidents" | "concurrence", ajouter = false) {
    erreurSaisie = "";
    lireFicheClientSaisie(nom).then((saisie) => (editeur = { table, ajouter, saisie })).catch((e) => (erreurSaisie = String(e)));
  }

  // Support de visite : une présentation à montrer au client, ouverte dans une fenêtre de Shonin.
  // Si des données du client ont changé depuis le support du jour, Shonin demande quoi faire (`supportAChoisir`).
  let preparationSupport = $state(false);
  let supportAChoisir = $state(false);
  let planOuvert = $state(false);
  // La question vaut pour ce client seulement.
  $effect(() => {
    nom;
    supportAChoisir = false;
  });
  function preparerSupport(choix?: "garder" | "nouveau") {
    preparationSupport = true;
    supportAChoisir = false;
    supportVisite(nom, choix)
      .then(({ chemin, rouvert, a_choisir }) => {
        if (a_choisir) supportAChoisir = true;
        else if (rouvert) annoncer("Support du jour rouvert, avec vos retouches.");
        else annoncer(`Nouveau support ouvert. Le bouton Enregistrer de la présentation écrit dans ${chemin}`, 10000);
      })
      .catch((e) => annoncer(String(e), 10000))
      .finally(() => (preparationSupport = false));
  }
  // Copie sans les notes, en lecture seule, tirée du dernier support retouché.
  function preparerCopie() {
    preparationSupport = true;
    copiePourLeClient(nom)
      .then((chemin) => annoncer(`Copie pour le client, sans vos notes : ${chemin}`, 10000))
      .catch((e) => annoncer(String(e), 10000))
      .finally(() => (preparationSupport = false));
  }

  const c = $derived(trouver(nom));
  const p = $derived(preparation(nom));
  const s = (titre: string) => p?.parTitre.get(titre);
  const visites = $derived(visitesDuClient(nom));
  const contacts = $derived(D.contacts.filter((x) => x.client === nom));
  const concurrents = $derived(D.concurrence.filter((x) => x.client === nom));
  const factures = $derived(D.factures.filter((x) => x.client === nom));
  const incidents = $derived(D.incidents.filter((x) => x.client === nom));
  const prochaine = $derived(visites.filter((v) => v.date_visite >= AUJOURDHUI).at(-1));
  const evolution = $derived(c ? variation(c.ca12, c.ca12_avant) : null);

  const onglets = [
    { id: "preparer", libelle: "Préparer la visite" },
    { id: "historique", libelle: "Visites" },
    { id: "commandes", libelle: "Commandes" },
    { id: "contacts", libelle: "Contacts" },
    { id: "comptes", libelle: "Comptes et conditions" },
  ];

  /** « Potentiel annuel : 11 000 €, atteint à 58,3 % » → libellé et valeur */
  function indicateur(puce: string) {
    const [libelle, ...reste] = puce.split(" : ");
    return { libelle, valeur: reste.join(" : ") };
  }

  const couleurAVoir = (t: string) => (t === "Abandonné ?" ? "rouge" : t === "À recommander" ? "ambre" : t === "À jour" ? "verte" : "");
  const iconePoint = (t: string) =>
    /risque/i.test(t) ? "alerte" : /remise|marge/i.test(t) ? "euro" : /proposer|arguments/i.test(t) ? "paquet"
      : /carnet/i.test(t) ? "horloge" : /palier|reste/i.test(t) ? "cible" : "info";
</script>

{#if !c}
  <p class="vide">Client inconnu : {nom}. <button class="bouton" onclick={() => aller("clients")}>Revenir aux clients</button></p>
{:else}
  <div class="pile">
    <nav class="fil petit-texte" aria-label="Fil d'Ariane">
      <a href="#/clients">Clients</a> <Icone nom="droite" taille={14} /> <span>{c.nom}</span>
    </nav>

    <header class="entete">
      <div class="avatar" aria-hidden="true">{initiales(c.nom)}</div>
      <div class="identite">
        <div class="ligne-large">
          <h1>{c.nom}</h1>
          {#if c.prospect}<span class="pastille bleue">Prospect · {c.etape ?? "à contacter"}</span>{/if}
          {#if c.segment}<span class="pastille {couleurSegment(c.segment)}">{c.segment}</span>{/if}
          {#if c.risque}<span class="pastille {couleurRisque(c.risque)}">Risque {c.risque.toLowerCase()}</span>{/if}
          {#if (c.echu ?? 0) > 0}<span class="pastille rouge">{euros(c.echu)} échus</span>{/if}
        </div>
        <p class="second">
          {[c.type, c.groupement ?? "indépendant", [c.adresse, [c.code_postal, c.ville].filter(Boolean).join(" ")].filter(Boolean).join(", ")]
            .filter(Boolean).join(" · ")}
        </p>
        <p class="second">
          {c.contact}{c.fonction ? `, ${c.fonction.toLowerCase()}` : ""}
          {#if c.telephone} · <a href={`tel:${c.telephone}`}>{c.telephone}</a>{/if}
          {#if c.commercial} · suivi par {c.commercial}{/if}
          {#if prochaine} · <strong>visite {relatif(prochaine.date_visite, AUJOURDHUI)}</strong>{/if}
        </p>
      </div>
      <div class="actions">
        <button class="bouton principal" onclick={() => (ui.modeVisite = c.nom)}><Icone nom="visite" /> Mode visite</button>
        <button class="bouton" onclick={() => preparerSupport()} disabled={preparationSupport}><Icone nom="resultats" /> {preparationSupport ? "Préparation…" : "Support à montrer"}</button>
        <button class="bouton" onclick={() => (planOuvert = true)} disabled={preparationSupport}><Icone nom="liste" /> Plan du support</button>
        <button class="bouton" onclick={preparerCopie} disabled={preparationSupport}><Icone nom="message" /> Copie pour le client</button>
        <button class="bouton" onclick={() => (ui.noter = { client: c.nom })}><Icone nom="crayon" /> Noter une visite</button>
        <button class="bouton" onclick={() => (modifierFiche = true)}><Icone nom="crayon" /> Modifier la fiche</button>
      </div>
    </header>

    {#if planOuvert}
      <PlanSupport client={nom} fermer={() => (planOuvert = false)} applique={() => annoncer("Plan appliqué : le support est ouvert.")} />
    {/if}

    {#if supportAChoisir}
      <div class="carte ambre choix-support" role="alert">
        <p><strong>Des données de ce client ont changé</strong> depuis la préparation du support du jour (commande, visite, condition…).
          Le support enregistré, avec vos retouches, montre les chiffres d'avant.</p>
        <div class="ligne">
          <button class="bouton principal" onclick={() => preparerSupport("nouveau")}>Repartir des chiffres à jour</button>
          <button class="bouton" onclick={() => preparerSupport("garder")}>Ouvrir le support retouché</button>
          <button class="bouton discret" onclick={() => (supportAChoisir = false)}>Annuler</button>
        </div>
        <p class="discret petit-texte">Repartir des chiffres à jour crée un nouveau support. Le support retouché reste enregistré.</p>
      </div>
    {/if}

    <div class="onglets" role="tablist">
      {#each onglets as o}
        <button role="tab" aria-selected={onglet === o.id} onclick={() => ouvrirClient(nom, o.id)}>{o.libelle}</button>
      {/each}
    </div>

    {#if onglet === "preparer" && !p}
      <p class="vide">Préparation de la visite…</p>
    {:else if onglet === "preparer" && p}
      <div class="grille-2">
        <div class="pile">
          {#if s("À régler d'abord")}
            {@const r = s("À régler d'abord")!}
            <section class="carte rouge">
              <div class="carte-titre"><Icone nom="alerte" /><h2>À régler d'abord</h2></div>
              <ul class="points">
                {#each puces(r.corps) as x}
                  {@const t = titreEtTexte(x)}
                  <li><strong>{t.titre}</strong> — {@html enLigne(t.texte)}</li>
                {/each}
              </ul>
              {#each paragraphes(r.corps) as x}<p class="discret petit-texte">{@html enLigne(x)}</p>{/each}
            </section>
          {/if}

          {#if s("Points à aborder")}
            <section class="carte">
              <div class="carte-titre"><Icone nom="liste" /><h2>Points à aborder</h2></div>
              <ol class="aborder">
                {#each puces(s("Points à aborder")!.corps) as x}
                  {@const t = titreEtTexte(x)}
                  <li>
                    <span class="puce-icone"><Icone nom={iconePoint(t.titre)} taille={18} /></span>
                    <div><strong>{t.titre}</strong><br /><span class="second">{@html enLigne(t.texte)}</span></div>
                  </li>
                {/each}
              </ol>
            </section>
          {/if}

          <section class="carte">
            <div class="carte-titre">
              <Icone nom="question" /><h2>Questions à poser</h2>
              <span class="discret petit-texte">avant de proposer · cochez en visite</span>
            </div>
            <ul class="questions">
              {#each puces(s("Questions à poser")?.corps ?? "") as q, i}
                {@const cle = `${nom}|${i}`}
                <li>
                  <label>
                    <input type="checkbox" checked={questionsCochees.has(cle)}
                      onchange={(e) => (e.currentTarget.checked ? questionsCochees.add(cle) : questionsCochees.delete(cle))} />
                    <span>{@html enLigne(q)}</span>
                  </label>
                </li>
              {/each}
            </ul>
            {#if s("Avant de partir")}<p class="conseil"><Icone nom="info" taille={18} /> <span><strong>Avant de partir :</strong> {@html enLigne(s("Avant de partir")!.enTete)}</span></p>{/if}
          </section>

          {#if p.produits.length}
            <section class="carte">
              <div class="carte-titre"><Icone nom="paquet" /><h2>Produits habituels</h2><span class="discret petit-texte">sur un an</span></div>
              <table class="tableau">
                <thead><tr><th>Produit</th><th>À voir</th><th class="nombre">Habituel</th><th class="nombre">Tous les</th><th>Dernière</th><th class="nombre">CA</th></tr></thead>
                <tbody>
                  {#each p.produits as x}
                    <tr class="cliquable" onclick={() => ouvrirProduit(x.Produit)}>
                      <td>
                        {x.Produit}
                        {#if x["Disponibilité"]}<br /><span class="pastille ambre">{x["Disponibilité"]}</span>{/if}
                        {#if x.Condition}<br /><span class="pastille action">{x.Condition}</span>{/if}
                      </td>
                      <td><span class="pastille {couleurAVoir(x['À voir'])}">{x["À voir"]}</span></td>
                      <td class="nombre">{x["Quantité habituelle"] ?? "—"}</td>
                      <td class="nombre">{x["Rythme (jours)"] ? `${Math.round(x["Rythme (jours)"])} j` : "—"}</td>
                      <td>{jourCourt(x["Dernière commande"])}</td>
                      <td class="nombre">{euros(x["CA commandé sur un an"])}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </section>
          {/if}
        </div>

        <div class="pile">
          {#if s("Où on en est")}
            <section class="carte">
              <div class="carte-titre"><Icone nom="resultats" /><h2>Où on en est</h2></div>
              <div class="indicateurs">
                {#each puces(s("Où on en est")!.corps) as x}
                  {@const i = indicateur(x)}
                  <div><div class="etiquette">{i.libelle}</div><div class="valeur">{@html enLigne(i.valeur)}</div></div>
                {/each}
              </div>
            </section>
          {:else if s("Aucune commande de ce client.")}
            <section class="carte"><p>Aucune commande de ce client pour l'instant.</p></section>
          {/if}

          {#if derniereVisite(nom)}
            {@const d = derniereVisite(nom)!}
            <section class="carte">
              <div class="carte-titre"><Icone nom="message" /><h3>Dernière visite, le {d.quand}</h3></div>
              <p>{@html enLigne(d.texte)}</p>
            </section>
          {/if}

          {#if s("Actions promises, pas encore faites")}
            <section class="carte ambre">
              <div class="carte-titre"><Icone nom="horloge" /><h3>Promis, pas encore fait</h3></div>
              <div class="md">{@html md(s("Actions promises, pas encore faites")!.corps)}</div>
            </section>
          {/if}

          {#if s("À savoir") || s("Interlocuteurs") || s("Concurrence")}
            <section class="carte">
              <div class="carte-titre"><Icone nom="info" /><h3>À savoir</h3></div>
              <div class="pile-serree">
                {#if s("À savoir")}<p>{@html enLigne(s("À savoir")!.enTete)}</p>{/if}
                {#if s("Interlocuteurs")}<p><strong>Interlocuteurs :</strong> {@html enLigne(s("Interlocuteurs")!.enTete)}</p>{/if}
                {#if s("Concurrence")}<p><strong>Concurrence :</strong> {@html enLigne(s("Concurrence")!.enTete)}</p>{/if}
              </div>
            </section>
          {/if}

          {#if s("En rupture")}
            <section class="carte ambre">
              <div class="carte-titre"><Icone nom="paquet" /><h3>En rupture</h3></div>
              <p>{@html enLigne(prepa(nom)!.texte.match(/\*\*En rupture\*\*[^\n]*/)?.[0] ?? "")}</p>
            </section>
          {/if}

          {#if s("Conditions commerciales") || s("Conditions à présenter")}
            {@const k = s("Conditions commerciales") ?? s("Conditions à présenter")!}
            <section class="carte">
              <div class="carte-titre"><Icone nom="euro" /><h3>{k.titre}</h3></div>
              <div class="md petit-texte">{@html md(k.corps)}</div>
            </section>
          {/if}
        </div>
      </div>

    {:else if onglet === "historique"}
      <div class="grille-2">
        <section class="carte">
          <div class="carte-titre"><Icone nom="message" /><h2>Visites et comptes rendus</h2>
            <button class="bouton petit" onclick={() => (ui.noter = { client: nom })}><Icone nom="plus" taille={18} /> Noter</button></div>
          {#if !visites.length}<p class="vide">Aucune visite notée.</p>{/if}
          <ol class="fil-visites">
            {#each visites as v (v.id)}
              <li>
                <div class="ligne-large">
                  <strong>{jourCourt(v.date_visite)}</strong>
                  <span class="pastille">{v.type}</span>
                  {#if v.date_visite >= AUJOURDHUI}<span class="pastille bleue">Prévue</span>
                  {:else if !v.compte_rendu}<span class="pastille ambre">Compte rendu à écrire</span>{/if}
                  {#if v.contact}<span class="discret petit-texte">avec {v.contact}</span>{/if}
                </div>
                {#if v.compte_rendu}<p>{v.compte_rendu}</p>{/if}
                {#if v.action}<p class="petit-texte"><strong>Suite :</strong> {v.action}{v.echeance ? `, pour le ${jourCourt(v.echeance)}` : ""}
                  {#if v.action_faite}<span class="pastille verte">faite</span>{:else}<span class="pastille ambre">à faire</span>{/if}</p>{/if}
              </li>
            {/each}
          </ol>
        </section>
        <section class="carte">
          <div class="carte-titre"><Icone nom="resultats" /><h2>Ventes</h2></div>
          <div class="indicateurs">
            <div><div class="etiquette">CA sur 12 mois</div><div class="chiffre moyen">{euros(c.ca12)}</div></div>
            <div><div class="etiquette">Un an plus tôt</div><div class="chiffre moyen">{euros(c.ca12_avant)}</div></div>
            <div><div class="etiquette">Évolution</div><div class="chiffre moyen {evolution != null && evolution < 0 ? 'baisse' : 'hausse'}">{pourcent(evolution)}</div></div>
            <div><div class="etiquette">Commandes sur 12 mois</div><div class="chiffre moyen">{c.commandes12 ?? 0}</div></div>
          </div>
          <button class="bouton petit" style="margin-top: 14px" onclick={() => ouvrirClient(nom, "commandes")}><Icone nom="liste" taille={18} /> Voir les commandes</button>
        </section>
      </div>

    {:else if onglet === "commandes"}
      {#key nom}<CommandesClient {nom} />{/key}

    {:else if onglet === "contacts"}
      <div class="grille-2">
        <section class="carte">
          <div class="carte-titre"><Icone nom="personne" /><h2>Interlocuteurs</h2><button class="bouton petit" onclick={() => editer("contacts")}><Icone nom="crayon" taille={16} /> Modifier</button></div>
          {#if !contacts.length}
            <p>{c.contact}{c.fonction ? `, ${c.fonction}` : ""} · {c.telephone} · {c.email}</p>
            <p class="conseil"><Icone nom="info" taille={18} /> Une seule personne connue : si elle part, le client peut partir avec elle. Qui décide des achats ?</p>
          {/if}
          {#each contacts as x}
            <div class="tache">
              <div class="avatar petit" aria-hidden="true">{initiales(x.nom)}</div>
              <div class="espace"><strong>{x.nom}</strong> <span class="pastille">{x.role ?? "Autre"}</span><br /><span class="second petit-texte">{x.fonction ?? ""} · {x.email ?? ""}</span></div>
              {#if x.telephone}<a class="bouton petit" href={`tel:${x.telephone}`}><Icone nom="telephone" taille={18} /> {x.telephone}</a>{/if}
            </div>
          {/each}
        </section>
        <div class="pile">
          <section class="carte">
            <div class="carte-titre"><Icone nom="concurrence" /><h2>Concurrence</h2><button class="bouton petit" onclick={() => editer("concurrence")}><Icone nom="crayon" taille={16} /> Modifier</button></div>
            {#if !concurrents.length}<p class="discret">Aucun concurrent noté.</p>{/if}
            {#each concurrents as x}
              <p><strong>{x.concurrent}</strong> · {x.gammes ?? "gammes non précisées"}<br /><span class="second petit-texte">Atout : {x.atout ?? "—"}{x.remarque ? ` · ${x.remarque}` : ""}</span></p>
            {/each}
          </section>
          <section class="carte">
            <div class="carte-titre"><Icone nom="info" /><h2>Fiche</h2></div>
            <dl class="fiche">
              <dt>Notes</dt><dd>{c.notes ?? "—"}</dd>
              <dt>Paiement</dt><dd>{c.paiement ?? "—"}</dd>
              <dt>Potentiel annuel</dt><dd>{c.potentiel ? euros(c.potentiel) : "—"}</dd>
              <dt>Code</dt><dd>{c.code ?? "—"}</dd>
              <dt>E-mail</dt><dd>{c.email ?? "—"}</dd>
            </dl>
          </section>
        </div>
      </div>

    {:else if onglet === "comptes"}
      <div class="grille-2">
        <div class="pile">
          <section class="carte" class:rouge={(c.echu ?? 0) > 0}>
            <div class="carte-titre"><Icone nom="euro" /><h2>Encours</h2></div>
            <div class="indicateurs">
              <div><div class="etiquette">Encours</div><div class="chiffre moyen">{euros(c.encours)}</div></div>
              <div><div class="etiquette">Échu</div><div class="chiffre moyen" class:baisse={(c.echu ?? 0) > 0}>{euros(c.echu)}</div></div>
              <div><div class="etiquette">Encours autorisé</div><div class="chiffre moyen">{c.plafond ? euros(c.plafond) : "—"}</div></div>
              <div><div class="etiquette">Dépassement</div><div class="chiffre moyen" class:baisse={(c.depassement ?? 0) > 0}>{euros(c.depassement)}</div></div>
            </div>
            {#if factures.length}
              <table class="tableau" style="margin-top: 12px">
                <thead><tr><th>Facture</th><th>Échéance</th><th class="nombre">Reste dû</th></tr></thead>
                <tbody>
                  {#each factures as f}
                    <tr><td>{f.numero ?? "—"}</td><td>{jourCourt(f.echeance)} {#if f.echeance < AUJOURDHUI}<span class="pastille rouge">échue</span>{/if}</td><td class="nombre">{euros(f.montant)}</td></tr>
                  {/each}
                </tbody>
              </table>
            {/if}
          </section>
          <section class="carte">
            <div class="carte-titre"><Icone nom="alerte" /><h2>Incidents</h2><button class="bouton petit" onclick={() => editer("incidents", true)}><Icone nom="plus" taille={18} /> Noter</button>
              {#if incidents.length}<button class="bouton petit discret" onclick={() => editer("incidents")}><Icone nom="crayon" taille={16} /> Modifier</button>{/if}</div>
            {#if erreurSaisie}<p class="erreur">{erreurSaisie}</p>{/if}
            {#if !incidents.length}<p class="discret">Aucun incident.</p>{/if}
            {#each incidents as i}
              <p><span class="pastille {i.regle ? 'verte' : 'ambre'}">{i.regle ? "Réglé" : "Ouvert"}</span> <strong>{i.type}</strong> · {jourCourt(i.date_incident)}{i.produit ? ` · ${i.produit}` : ""}<br /><span class="second">{i.description}</span></p>
            {/each}
          </section>
        </div>
        <section class="carte">
          <div class="carte-titre"><Icone nom="cible" /><h2>Conditions commerciales</h2></div>
          {#key D.conditions}<ConditionsClient client={nom} />{/key}
          <p class="discret petit-texte" style="margin: 8px 0">Les conditions d'un groupement ou de tous les clients se modifient dans Produits &gt; Conditions.</p>
          <GererConditions client={nom} />
        </section>
      </div>
    {/if}
  </div>
{/if}


{#if modifierFiche}
  <SaisieFicheClient {nom} fermer={() => (modifierFiche = false)} />
{/if}
{#if editeur}
  {@const l = editeur.saisie.listes}
  {#if editeur.table === "contacts"}
    <EditeurLignes client={nom} table="contacts" titre="Interlocuteurs" lignes={editeur.saisie.contacts} fermer={() => (editeur = null)}
      aide="Notez chaque personne qui compte dans l'achat : qui décide, qui achète, qui utilise. « Préparer la visite » signale l'absence de décideur."
      colonnes={[{ cle: "nom", titre: "Nom", requis: true }, { cle: "fonction", titre: "Fonction" },
                 { cle: "role", titre: "Rôle dans l'achat", genre: "choix", options: l.roles }, { cle: "telephone", titre: "Téléphone" },
                 { cle: "email", titre: "E-mail" }]} />
  {:else if editeur.table === "incidents"}
    <EditeurLignes client={nom} table="incidents" titre="Incidents" lignes={editeur.saisie.incidents} ajouter={editeur.ajouter} fermer={() => (editeur = null)}
      aide="Réclamations, litiges, retards : ils remontent dans « Préparer la visite » tant qu'ils ne sont pas réglés."
      colonnes={[{ cle: "date_incident", titre: "Date", genre: "date", requis: true, defaut: editeur.saisie.aujourdhui },
                 { cle: "type", titre: "Type", genre: "choix", options: l.types_incident, requis: true, defaut: "Réclamation" },
                 { cle: "produit", titre: "Produit", genre: "liste", options: l.produits }, { cle: "description", titre: "Description" },
                 { cle: "regle", titre: "Réglé", genre: "case" }]} />
  {:else}
    <EditeurLignes client={nom} table="concurrence" titre="Concurrence" lignes={editeur.saisie.concurrence} fermer={() => (editeur = null)}
      aide="Chez qui ce client achète-t-il ce qu'il ne prend pas chez vous, et pourquoi ? « Préparer la visite » en tire une question."
      colonnes={[{ cle: "concurrent", titre: "Concurrent", requis: true }, { cle: "gammes", titre: "Produits achetés chez lui" },
                 { cle: "atout", titre: "Son atout (prix, service, proximité, gamme…)" }, { cle: "remarque", titre: "Remarque" }]} />
  {/if}
{/if}
<style>
  .fil { display: flex; align-items: center; gap: 4px; color: var(--texte-3); }
  .fil a { color: var(--texte-3); }
  .entete { display: flex; gap: 16px; align-items: flex-start; flex-wrap: wrap; }
  .identite { flex: 1; min-width: 300px; display: flex; flex-direction: column; gap: 4px; }
  .actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .avatar {
    display: grid; place-items: center; width: 56px; height: 56px; border-radius: 14px; flex: none;
    background: var(--action-doux); color: var(--action); font-weight: 700; font-size: 20px;
  }
  .avatar.petit { width: 40px; height: 40px; border-radius: 10px; font-size: 15px; }
  .points { margin: 0; padding-left: 18px; }
  .points li + li { margin-top: 6px; }
  .aborder { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 12px; }
  .aborder li { display: flex; gap: 12px; }
  .puce-icone { display: grid; place-items: center; width: 34px; height: 34px; border-radius: 8px; background: var(--action-doux); color: var(--action); flex: none; }
  .questions { list-style: none; margin: 0; padding: 0; }
  .questions li { border-top: 1px solid var(--bord); }
  .questions label { display: flex; gap: 12px; padding: 10px 0; cursor: pointer; align-items: flex-start; }
  .questions input { width: 22px; height: 22px; margin-top: 1px; accent-color: var(--action); flex: none; }
  .questions input:checked + span { color: var(--texte-3); text-decoration: line-through; }
  .conseil { display: flex; gap: 8px; align-items: flex-start; margin-top: 12px; padding: 10px 12px; border-radius: 8px; background: var(--action-doux); font-size: 14px; }
  .indicateurs { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .valeur { font-size: 15px; }
  .valeur :global(strong) { font-family: var(--police-titre); font-size: 22px; }
  .fil-visites { list-style: none; margin: 0; padding: 0; }
  .fil-visites li { padding: 12px 0; border-top: 1px solid var(--bord); display: flex; flex-direction: column; gap: 4px; }
  .tache { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--bord); }
  .fiche { display: grid; grid-template-columns: 140px 1fr; gap: 8px; margin: 0; }
  .fiche dt { color: var(--texte-3); }
  .fiche dd { margin: 0; }
  .condition { padding: 10px 0; border-top: 1px solid var(--bord); }
  .choix-support { margin: 0 0 16px; display: grid; gap: 10px; }
</style>
