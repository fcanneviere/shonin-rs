<script lang="ts">
  // Barre de question. Dans le prototype, les réponses sont simulées à partir des calculs de la maquette.
  // Dans le produit : lecture par les règles, sinon le modèle remplit une fiche, Rust contrôle et calcule.
  import Icone from "./Icone.svelte";
  import { D, AUJOURDHUI, prospectsARelancer } from "./donnees.svelte";
  import { ui, ouvrirClient, aller } from "./etat.svelte";
  import { euros, pourcent, variation, jourCourt } from "./format";
  import { md } from "./texte";
  import { pointCle } from "./preparation";

  interface Message {
    moi?: string;
    html?: string;
    calcul?: string;
    confirmer?: { libelle: string; suite: () => Message };
    liens?: { libelle: string; action: () => void }[];
    attente?: boolean;
  }

  let fil = $state<Message[]>([]);
  let champ: HTMLInputElement | undefined = $state();
  const exemples = ["Quel est mon CA cette année ?", "Qui me lâche en ce moment ?", "Je vois les Halles demain, un topo ?",
    "Ça roule avec la Marmite ?", "Quels prospects relancer ?", "Le stock de comté"];

  $effect(() => {
    if (ui.assistant) setTimeout(() => champ?.focus(), 30);
  });

  const sansAccents = (t: string) => t.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

  /** Le client cité : un mot distinctif de son nom (« Halles », « Marmite », « Moreau »). */
  function clientCite(q: string) {
    const mots = new Set(sansAccents(q).split(/[^a-z0-9]+/));
    const generiques = new Set(["boulangerie", "restaurant", "cafe", "hotel", "traiteur", "le", "la", "les", "du", "de", "des", "au", "l", "chez", "et", "co"]);
    return D.clients.find((c) => sansAccents(c.nom).split(/[^a-z0-9]+/).some((m) => m.length > 2 && !generiques.has(m) && mots.has(m)));
  }

  const debutAnnee = `du 01/01/2026 au ${jourCourt(AUJOURDHUI)}`;

  function repondre(question: string): Message {
    const q = sansAccents(question);
    const c = clientCite(question);
    if (/stock|commission|meteo|pleut|prix des concurrents|concurrent.*prix/.test(q)) {
      return { html: "<p>Je ne peux pas répondre : cette information n'est pas dans votre base. Elle contient les commandes, les fiches clients, le catalogue, les comptes, les visites et les objectifs.</p>" };
    }
    if (c && /vois|visite|topo|briefe|propose|prepar|rendez|dejeune/.test(q)) {
      const point = pointCle(c.nom);
      return {
        html: `<p>La préparation de la visite chez <strong>${c.nom}</strong> est prête.${point ? ` En premier : <strong>${point.titre}</strong>.` : ""}</p>`,
        calcul: "Préparer une visite · situation à la dernière date de la base · " + c.nom,
        liens: [{ libelle: "Ouvrir la préparation", action: () => { ui.assistant = false; ouvrirClient(c.nom); } },
                { libelle: "Mode visite", action: () => { ui.assistant = false; ui.modeVisite = c.nom; } }],
      };
    }
    if (c && /doit|impaye|paie|regle|encours/.test(q)) {
      return {
        html: (c.echu ?? 0) > 0
          ? `<p><strong>${euros(c.echu)}</strong> échus et non réglés chez ${c.nom}, sur ${euros(c.encours)} d'encours. Plus ancien retard : ${c.retard} jours.</p>`
          : `<p>Rien d'échu chez ${c.nom}. Encours : ${euros(c.encours)}.</p>`,
        calcul: "Impayés · factures non réglées de l'échéancier importé · " + c.nom,
      };
    }
    if (c) {
      // Question floue sur un client : le modèle interprète, l'utilisateur confirme avant tout chiffre.
      const calcul = `Chiffre d'affaires · 12 derniers mois et un an plus tôt · ${c.nom}`;
      return {
        html: `<p>J'ai compris : <strong>${calcul}</strong>.</p><p>C'est bien ça ? Sinon, reformulez votre question.</p>`,
        attente: true,
        confirmer: {
          libelle: "Oui, lancer ce calcul",
          suite: () => ({
            html: `<p><strong>${euros(c.ca12)}</strong> facturés sur 12 mois, contre ${euros(c.ca12_avant)} un an plus tôt (<strong>${pourcent(variation(c.ca12, c.ca12_avant))}</strong>). Dernière commande le ${jourCourt(c.derniere_commande)}.</p>`,
            calcul,
            liens: [{ libelle: `Ouvrir la fiche de ${c.nom}`, action: () => { ui.assistant = false; ouvrirClient(c.nom); } }],
          }),
        },
      };
    }
    if (/\bca\b|chiffre|vendu|ventes|facture/.test(q)) {
      return { html: md(D.chiffre_affaires.texte), calcul: `Chiffre d'affaires · ${debutAnnee} · toutes les ventes` };
    }
    if (/risque|lache|decroch|inquiet|perdre/.test(q)) {
      return { html: md(D.risques_resume), calcul: "Clients à risque · situation à la dernière date de la base · tous les clients",
               liens: [{ libelle: "Voir la liste", action: () => { ui.assistant = false; aller("clients", "liste", "risque"); } }] };
    }
    if (/segment|pilier/.test(q)) {
      return { html: md(D.segments_resume), calcul: "Segments de clients · dernière commande, et commandes et CA des 12 derniers mois · tous les clients" };
    }
    if (/prospect|relanc/.test(q)) {
      const r = prospectsARelancer();
      return {
        html: `<p><strong>${r.length} prospects à relancer</strong> : aucun contact depuis 30 jours ou plus, et rien de prévu.</p><ul>${r.map((p) => `<li><strong>${p.Client}</strong> — ${p["Étape"].toLowerCase()}, dernier contact le ${jourCourt(p["Dernier contact"])}</li>`).join("")}</ul>`,
        calcul: "Prospects · à relancer sans contact depuis 30 jours · tous les prospects",
      };
    }
    if (/objectif|prime|retard|annee/.test(q)) {
      const o = D.objectifs;
      return { html: `<ul>${o.slice(0, 4).map((x) => `<li><strong>${x.Objectif}</strong> (${String(x.Statut).toLowerCase()}) : ${x["Réalisé"]} sur ${x.Cible}</li>`).join("")}</ul>`,
               calcul: "Objectifs · en cours · tous",
               liens: [{ libelle: "Tous les objectifs", action: () => { ui.assistant = false; aller("resultats", "objectifs"); } }] };
    }
    return { html: "<p>Je n'ai pas compris. Essayez par exemple : « Quel est mon CA ce trimestre ? », « Quels clients sont en baisse ? », « Je vois Moreau demain ».</p>" };
  }

  function envoyer(texte: string) {
    if (!texte.trim()) return;
    fil = [...fil, { moi: texte }, repondre(texte)];
    ui.question = "";
  }

  function confirmer(i: number) {
    const m = fil[i];
    if (!m.confirmer) return;
    const suite = m.confirmer.suite();
    fil = [...fil.slice(0, i), { ...m, confirmer: undefined, attente: false }, ...fil.slice(i + 1), suite];
  }

  function touche(e: KeyboardEvent) {
    if (e.key === "Escape" && ui.assistant) ui.assistant = false;
  }
</script>

<svelte:window onkeydown={touche} />

{#if ui.assistant}
  <div class="voile" onclick={() => (ui.assistant = false)} role="presentation"></div>
  <div class="fenetre" role="dialog" aria-modal="true" aria-label="Poser une question">
    <form class="saisie" onsubmit={(e) => { e.preventDefault(); envoyer(ui.question); }}>
      <Icone nom="etincelle" taille={22} />
      <input bind:this={champ} bind:value={ui.question} placeholder="Votre question, avec vos mots" aria-label="Votre question" />
      <button class="bouton principal petit" type="submit">Demander</button>
      <button class="bouton icone discret" type="button" onclick={() => (ui.assistant = false)} aria-label="Fermer"><Icone nom="fermer" /></button>
    </form>

    <div class="fil">
      {#if !fil.length}
        <p class="discret petit-texte">Exemples</p>
        <div class="ligne" style="flex-wrap: wrap">
          {#each exemples as e}<button class="pastille" onclick={() => envoyer(e)}>{e}</button>{/each}
        </div>
        <p class="discret petit-texte" style="margin-top: 16px">
          Tous les chiffres viennent d'un calcul sur votre base. Quand la question est floue, je vous dis ce que j'ai compris avant de calculer.
        </p>
      {/if}
      {#each fil as m, i}
        {#if m.moi}
          <div class="moi">{m.moi}</div>
        {:else}
          <div class="reponse">
            <div class="md">{@html m.html}</div>
            {#if m.confirmer}
              <div class="ligne">
                <button class="bouton principal petit" onclick={() => confirmer(i)}><Icone nom="coche" taille={18} /> {m.confirmer.libelle}</button>
                <button class="bouton petit" onclick={() => champ?.focus()}>Non, je reformule</button>
              </div>
            {/if}
            {#if m.liens}
              <div class="ligne" style="flex-wrap: wrap">
                {#each m.liens as l}<button class="bouton petit" onclick={l.action}>{l.libelle}</button>{/each}
              </div>
            {/if}
            {#if m.calcul}<p class="calcul"><Icone nom="info" taille={14} /> Calcul : {m.calcul}</p>{/if}
          </div>
        {/if}
      {/each}
    </div>
  </div>
{/if}

<style>
  .voile { position: fixed; inset: 0; background: rgb(0 0 0 / 30%); z-index: 45; }
  .fenetre {
    position: fixed; top: 8vh; left: 50%; transform: translateX(-50%); width: min(760px, 94vw); max-height: 80vh;
    z-index: 46; background: var(--surface); border-radius: 16px; box-shadow: var(--ombre-haute); display: flex; flex-direction: column;
  }
  .saisie { display: flex; align-items: center; gap: 10px; padding: 14px 16px; border-bottom: 1px solid var(--bord); color: var(--action); }
  .saisie input { flex: 1; border: none; background: none; font-size: 18px; outline: none; color: var(--texte); min-height: 44px; }
  .fil { overflow-y: auto; padding: 16px 20px 20px; display: flex; flex-direction: column; gap: 12px; }
  .moi { align-self: flex-end; background: var(--action); color: var(--sur-action); padding: 8px 14px; border-radius: 14px 14px 4px 14px; max-width: 80%; }
  .reponse { background: var(--surface-2); border: 1px solid var(--bord); border-radius: 4px 14px 14px 14px; padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; }
  .calcul { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; }
</style>
