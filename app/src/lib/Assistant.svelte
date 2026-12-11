<script lang="ts">
  // Barre de question. Rust lit la question ; s'il doute, le modèle remplit une fiche que Rust contrôle
  // et que l'utilisateur confirme. Tout chiffre vient d'un calcul de Rust sur la base du poste.
  import Icone from "./Icone.svelte";
  import TableauResultat from "./TableauResultat.svelte";
  import GraphiqueResultat from "./GraphiqueResultat.svelte";
  import { DANS_LA_FENETRE, poser, preciser, lancerProposition, effacerConversation, etatAssistant, outilsSimples, choisirOutil,
           type MessageAssistant } from "./donnees.svelte";
  import { ui } from "./etat.svelte";
  import { md } from "./texte";

  type Ligne = { moi: string } | { reponse: MessageAssistant } | { erreur: string };

  let fil = $state<Ligne[]>([]);
  let attente = $state(false);
  let modele = $state<{ etat: string; raison: string }>({ etat: "prêt", raison: "" });
  let outils = $state<{ nom: string; libelle: string; aide: string }[]>([]);
  let choisirSoiMeme = $state(false);
  let champ: HTMLInputElement | undefined = $state();
  let bas: HTMLDivElement | undefined = $state();
  const exemples = ["Quel est mon chiffre d'affaires ce trimestre ?", "Quels clients sont en baisse ?", "Où en sont mes objectifs ?",
    "Quel est mon carnet de commandes ?", "À qui proposer une promotion sur le comté ?"];

  // L'interface repart d'un fil vide (démarrage, rechargement) : la conversation gardée par Rust aussi,
  // sinon une réponse qui n'est plus affichée servirait de contexte à la question suivante.
  if (DANS_LA_FENETRE) effacerConversation().catch(() => {});

  $effect(() => {
    if (!ui.assistant) return;
    setTimeout(() => champ?.focus(), 30);
    if (!DANS_LA_FENETRE) return;
    // Tant que le modèle démarre, on revérifie : les questions simples marchent déjà.
    if (!outils.length) outilsSimples().then((o) => (outils = o)).catch(() => {});
    const verifier = () => etatAssistant().then((e) => (modele = e)).catch(() => {});
    verifier();
    const minuterie = setInterval(() => { if (modele.etat === "démarre") verifier(); }, 5000);
    return () => clearInterval(minuterie);
  });

  $effect(() => {
    fil.length;
    attente;
    setTimeout(() => bas?.scrollIntoView({ block: "end" }), 0);
  });

  /** Seul le dernier message garde ses boutons, comme dans la maquette. */
  const dernier = $derived.by(() => {
    const l = fil[fil.length - 1];
    return l && "reponse" in l ? l.reponse.numero : -1;
  });

  async function attendre(question: string | null, appel: () => Promise<MessageAssistant>) {
    if (attente) return;
    if (question) fil = [...fil, { moi: question }];
    attente = true;
    try {
      fil = [...fil, { reponse: await appel() }];
    } catch (e) {
      fil = [...fil, { erreur: String(e) }];
    } finally {
      attente = false;
    }
  }

  function envoyer(texte: string) {
    const q = texte.trim();
    if (!q) return;
    ui.question = "";
    if (!DANS_LA_FENETRE) {
      fil = [...fil, { moi: q }, { erreur: "L'assistant ne répond que dans la fenêtre Shonin : ce navigateur n'a pas accès à la base." }];
      return;
    }
    attendre(q, () => poser(q));
  }

  async function effacer() {
    if (attente) return;
    if (DANS_LA_FENETRE) await effacerConversation();
    fil = [];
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
      <button class="bouton principal petit" type="submit" disabled={attente}>Demander</button>
      {#if fil.length}
        <button class="bouton petit discret" type="button" onclick={effacer} disabled={attente}>Effacer</button>
      {/if}
      <button class="bouton icone discret" type="button" onclick={() => (ui.assistant = false)} aria-label="Fermer"><Icone nom="fermer" /></button>
    </form>

    <div class="fil">
      {#if !fil.length}
        <p class="discret petit-texte">Exemples</p>
        <div class="ligne" style="flex-wrap: wrap">
          {#each exemples as e}<button class="pastille" onclick={() => envoyer(e)}>{e}</button>{/each}
        </div>
      {/if}
      {#each fil as l}
        {#if "moi" in l}
          <div class="moi">{l.moi}</div>
        {:else if "erreur" in l}
          <div class="reponse"><p>{l.erreur}</p></div>
        {:else}
          {@const m = l.reponse}
          <div class="reponse">
            {#if m.resultat}
              <p><strong>{m.resultat.titre}</strong></p>
              <div class="md">{@html md(m.resultat.texte)}</div>
              {#if m.resultat.tableau && m.resultat.tableau.lignes.length}
                {@const t = m.resultat.tableau}
                {#if m.resultat.graphique}
                  <GraphiqueResultat graphique={m.resultat.graphique} colonnes={t.colonnes} lignes={t.lignes} />
                  <details>
                    <summary class="petit-texte">Voir le tableau</summary>
                    <TableauResultat colonnes={t.colonnes} lignes={t.lignes} />
                  </details>
                {:else}
                  <TableauResultat colonnes={t.colonnes} lignes={t.lignes} />
                {/if}
              {/if}
            {:else}
              <div class="md">{@html md(m.texte)}</div>
            {/if}
            {#if m.numero === dernier && (m.choix.length || m.propositions.length)}
              <div class="ligne" style="flex-wrap: wrap">
                {#each m.choix as c, n}
                  <button class="bouton petit" disabled={attente} onclick={() => attendre(null, () => preciser(m.numero, n))}>{c}</button>
                {/each}
                {#each m.propositions as p, n}
                  <button class="bouton petit" class:principal={m.traduite} disabled={attente}
                          onclick={() => attendre(null, () => lancerProposition(m.numero, n))}>
                    {#if m.traduite}<Icone nom="coche" taille={18} />{/if} {p}
                  </button>
                {/each}
                {#if m.traduite}
                  <button class="bouton petit" onclick={() => champ?.focus()}>Non, je reformule</button>
                {/if}
              </div>
            {/if}
            {#if m.calcul}
              <p class="calcul"><Icone nom="info" taille={14} /> {m.demo ? "Données fictives · " : ""}Calcul : {m.calcul}</p>
            {/if}
          </div>
        {/if}
      {/each}
      {#if attente}<p class="discret petit-texte">Recherche de la bonne analyse…</p>{/if}
      {#if outils.length}
        <div>
          <button class="bouton petit discret" onclick={() => (choisirSoiMeme = !choisirSoiMeme)} aria-expanded={choisirSoiMeme}>
            Choisir l'analyse moi-même
          </button>
          {#if choisirSoiMeme}
            <p class="discret petit-texte">Utile si l'assistant a mal compris. La période et les filtres de la dernière réponse sont gardés.</p>
            <div class="ligne" style="flex-wrap: wrap">
              {#each outils as o}
                <button class="pastille" title={o.aide} disabled={attente}
                        onclick={() => { choisirSoiMeme = false; attendre(o.libelle, () => choisirOutil(o.nom)); }}>{o.libelle}</button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
      {#if modele.etat === "démarre"}
        <p class="discret petit-texte">L'assistant démarre : les questions libres auront une réponse d'ici une à deux minutes.
          Les questions simples marchent déjà.</p>
      {:else if modele.etat === "absent"}
        <p class="discret petit-texte">Seules les questions simples ont une réponse : {modele.raison}.</p>
      {/if}
      <p class="discret petit-texte">Tous les chiffres viennent d'un calcul dans votre base. En cas de doute, l'assistant demande.</p>
      <div bind:this={bas}></div>
    </div>
  </div>
{/if}

<style>
  .voile { position: fixed; inset: 0; background: rgb(0 0 0 / 30%); z-index: 45; }
  .fenetre {
    position: fixed; top: 8vh; left: 50%; transform: translateX(-50%); width: min(820px, 94vw); max-height: 80vh;
    z-index: 46; background: var(--surface); border-radius: 16px; box-shadow: var(--ombre-haute); display: flex; flex-direction: column;
  }
  .saisie { display: flex; align-items: center; gap: 10px; padding: 14px 16px; border-bottom: 1px solid var(--bord); color: var(--action); }
  .saisie input { flex: 1; border: none; background: none; font-size: 18px; outline: none; color: var(--texte); min-height: 44px; }
  .fil { overflow-y: auto; padding: 16px 20px 20px; display: flex; flex-direction: column; gap: 12px; }
  .moi { align-self: flex-end; background: var(--action); color: var(--sur-action); padding: 8px 14px; border-radius: 14px 14px 4px 14px; max-width: 80%; }
  .reponse { background: var(--surface-2); border: 1px solid var(--bord); border-radius: 4px 14px 14px 14px; padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; }
  .calcul { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; }
</style>
