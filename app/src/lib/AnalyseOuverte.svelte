<script lang="ts" module>
  /** Les analyses du tableau de bord, dans l'ordre des cartes. `question` : à poser à l'assistant. */
  export const ANALYSES = [
    { id: "fidelite", titre: "Fidélité et cohortes", texte: "Part du CA conservée d'une année sur l'autre, et les clients groupés par année de première commande.", question: "Quelle est la rétention de mes clients ?" },
    { id: "segments", titre: "Segments", texte: "Récence, fréquence et montant de chaque client, et que faire.", question: "Segmente mes clients" },
    { id: "remises", titre: "Remises", texte: "Remise moyenne par client, produit ou famille, et les remises plus fortes que pour les clients du même type.", question: "Quels clients ont des remises trop fortes ?" },
    { id: "marges", titre: "Marges et prix plancher", texte: "Marge par client, produit ou famille, et ventes sous le prix plancher.", question: "Quelle est ma marge ?" },
    { id: "carnet", titre: "Carnet de commandes", texte: "Commandé et pas encore facturé : à livrer, livré à facturer.", question: "Mon carnet de commandes" },
    { id: "commandes", titre: "Détail des commandes", texte: "Les commandes passées, ligne à ligne, par état ou par numéro.", question: "" },
    { id: "croise", titre: "Tableau croisé", texte: "Lignes et colonnes au choix, export pour Excel.", question: "" },
    { id: "facturees", titre: "Lignes facturées", texte: "Toutes les lignes qui composent le chiffre d'affaires, export pour Excel.", question: "" },
    { id: "questions", titre: "Questions posées", texte: "Le journal de l'assistant : ce qui a été compris, confirmé, refusé.", question: "" },
  ];
</script>

<script lang="ts">
  // Une analyse ouverte depuis le tableau de bord, comme les pages Commandes et Tableaux et exports de la maquette.
  // Tout est calculé par Rust ; la fenêtre choisit l'axe et affiche.
  import Icone from "./Icone.svelte";
  import AnalyseRust from "./AnalyseRust.svelte";
  import LignesDetail from "./LignesDetail.svelte";
  import TableauResultat from "./TableauResultat.svelte";
  import { lireAxes, lireCroise, lireLignes, lireQuestionsPosees, type Axe, type Croise, type QuestionsPosees } from "./donnees.svelte";
  import { perimetre } from "./etat.svelte";

  let { id }: { id: string } = $props();

  let axes = $state<Axe[]>([]);
  lireAxes().then((a) => (axes = a));

  let axe = $state("client");
  let faibles = $state(false);

  // Détail des commandes
  let etatCommande = $state<string | null>(null);
  let numero = $state("");
  let etats = $state<string[]>([]);
  let entete = $state("");
  $effect(() => {
    if (id !== "commandes") return;
    void perimetre.commercial;
    lireLignes("commandes").then((r) => { etats = r.etats; entete = r.entete; });
  });

  // Tableau croisé
  const TEMPS: Axe[] = [{ code: "mois", libelle: "Mois" }, { code: "trimestre", libelle: "Trimestre" }, { code: "annee", libelle: "Année" }];
  let enLignes = $state("client");
  let enColonnes = $state("mois");
  let mesure = $state("montant");
  let croise = $state<Croise | null>(null);
  let erreurCroise = $state("");
  const choixColonnes = $derived([...TEMPS, ...axes.filter((a) => a.code !== enLignes)]);
  $effect(() => {
    if (id !== "croise") return;
    if (enColonnes === enLignes) { enColonnes = "mois"; return; }
    void perimetre.commercial;
    lireCroise(enLignes, enColonnes, mesure).then((r) => { croise = r; erreurCroise = ""; }).catch((e) => (erreurCroise = String(e)));
  });

  // Questions posées
  let questions = $state<QuestionsPosees | null>(null);
  $effect(() => {
    if (id === "questions") lireQuestionsPosees().then((q) => (questions = q));
  });
  const MONTREES = ["Moment", "Question", "Calcul", "Réponse"];
  const vue = $derived.by(() => {
    if (!questions) return null;
    const indices = MONTREES.map((c) => questions!.colonnes.indexOf(c));
    return { colonnes: MONTREES, lignes: questions.lignes.map((l) => indices.map((i) => l[i])) };
  });
  const pourcent = (x: number | null) => (x == null ? "—" : `${Math.round(x * 100)} %`);
  const secondes = (x: number) => `${x.toFixed(1).replace(".", ",")} s`;
</script>

{#snippet choixAxe()}
  <div class="ligne choix" role="group" aria-label="Par">
    <span class="second petit-texte">Par</span>
    {#each axes as a}
      <button class="bouton petit" class:discret={axe !== a.code} aria-pressed={axe === a.code} onclick={() => (axe = a.code)}>{a.libelle}</button>
    {/each}
  </div>
{/snippet}

<div class="pile">
  {#if id === "fidelite"}
    <p class="discret petit-texte">Les filtres de client, de ville, de groupement, de famille et de produit s'appliquent ; la période, non.</p>
    <section class="carte"><AnalyseRust outil="cohortes" /></section>

  {:else if id === "segments"}
    <p class="discret petit-texte">La période ne s'applique pas : un segment vaut pour tout le client.</p>
    <section class="carte"><AnalyseRust outil="segments_clients" /></section>

  {:else if id === "remises"}
    {@render choixAxe()}
    <section class="carte"><AnalyseRust outil="remises" options={{ dimension: axe }} /></section>
    <section class="carte"><AnalyseRust outil="remises_a_revoir" /></section>

  {:else if id === "marges"}
    <div class="ligne-large">
      {@render choixAxe()}
      <label class="ligne second petit-texte"><input type="checkbox" bind:checked={faibles} /> Les plus faibles d'abord</label>
    </div>
    <section class="carte"><AnalyseRust outil="marges" options={{ dimension: axe, ordre: faibles ? "moins" : "plus" }} /></section>
    <section class="carte"><AnalyseRust outil="ventes_sous_plancher" /></section>

  {:else if id === "carnet"}
    <p class="discret petit-texte">Commandé et non facturé à ce jour, toutes dates de commande. La période ne s'applique pas ici.</p>
    {@render choixAxe()}
    <section class="carte"><AnalyseRust outil="portefeuille" options={{ dimension: axe }} /></section>
    <section class="carte"><LignesDetail quoi="carnet" titre="Lignes du carnet de commandes" fichier="carnet_de_commandes.csv" /></section>

  {:else if id === "commandes"}
    {#if entete}<p class="discret petit-texte">{entete}</p>{/if}
    <div class="ligne-large">
      <div class="espace">
        <label class="titre-champ" for="cmd-etat">État</label>
        <select id="cmd-etat" class="champ" bind:value={etatCommande}>
          <option value={null}>Tous</option>
          {#each etats as e}<option value={e}>{e}</option>{/each}
        </select>
      </div>
      <div class="espace">
        <label class="titre-champ" for="cmd-numero">N° de commande</label>
        <input id="cmd-numero" class="champ" bind:value={numero} placeholder="Cherche dans toutes les dates" />
      </div>
    </div>
    <section class="carte">
      <LignesDetail quoi="commandes" etat={etatCommande} {numero} fichier="commandes.csv" vide="Aucune commande pour ces critères." />
    </section>

  {:else if id === "croise"}
    <div class="ligne-large">
      <div class="espace">
        <label class="titre-champ" for="cr-lignes">En lignes</label>
        <select id="cr-lignes" class="champ" bind:value={enLignes}>{#each axes as a}<option value={a.code}>{a.libelle}</option>{/each}</select>
      </div>
      <div class="espace">
        <label class="titre-champ" for="cr-colonnes">En colonnes</label>
        <select id="cr-colonnes" class="champ" bind:value={enColonnes}>{#each choixColonnes as a}<option value={a.code}>{a.libelle}</option>{/each}</select>
      </div>
      <div class="espace">
        <label class="titre-champ" for="cr-mesure">Valeur</label>
        <select id="cr-mesure" class="champ" bind:value={mesure}>
          <option value="montant">Montant HT</option>
          <option value="quantite">Quantité</option>
        </select>
      </div>
    </div>
    <section class="carte pile-serree">
      {#if erreurCroise}<p class="erreur">{erreurCroise}</p>
      {:else if !croise}<p class="discret">Calcul en cours…</p>
      {:else if !croise.lignes.length}<p class="vide">Aucune vente sur la période.</p>
      {:else}
        <TableauResultat colonnes={croise.colonnes} lignes={croise.lignes} csv={croise.csv} fichier="tableau_croise.csv" decimales={0} haut={520} />
        <p class="calcul"><Icone nom="info" taille={14} /> Calcul : {croise.calcul}</p>
      {/if}
    </section>

  {:else if id === "facturees"}
    <section class="carte"><LignesDetail quoi="facturees" fichier="ventes.csv" vide="Aucune ligne facturée sur la période." /></section>

  {:else if id === "questions"}
    <p class="discret petit-texte">Les questions posées à l'assistant et ses réponses. Elles restent sur cette machine.</p>
    {#if !questions || !vue}
      <p class="discret">Lecture du journal…</p>
    {:else if !questions.lignes.length}
      <p class="vide">Aucune question posée pour l'instant.</p>
    {:else}
      <section class="carte pile-serree">
        <TableauResultat colonnes={vue.colonnes} lignes={vue.lignes} csv={questions.csv} fichier="questions.csv" haut={520} />
        <p class="discret petit-texte">Le fichier contient aussi le détail technique, utile pour améliorer l'assistant.</p>
      </section>
      <details class="carte">
        <summary>Détail technique, pour améliorer l'assistant</summary>
        <div class="pile" style="margin-top: 12px">
          {#if questions.qualite.total}
            {@const q = questions.qualite}
            <div class="grille-cartes">
              <div><div class="etiquette">Réponses notées</div><div class="chiffre">{q.total}</div></div>
              <div title="Questions calculées directement, tous les mots étant compris."><div class="etiquette">Comprises sans le modèle</div><div class="chiffre">{pourcent(q.sans_modele)}</div></div>
              <div title="Part des interprétations « J'ai compris : … » lancées d'un clic dans l'heure. Une analyse souvent proposée et peu confirmée est à corriger.">
                <div class="etiquette">Propositions du modèle confirmées</div><div class="chiffre">{pourcent(q.confirmees)}</div>
              </div>
              {#if q.duree_moyenne != null}
                <div title="En moyenne ; {secondes(q.duree_max ?? q.duree_moyenne)} au pire."><div class="etiquette">Attente du modèle</div><div class="chiffre">{secondes(q.duree_moyenne)}</div></div>
              {/if}
            </div>
            {#if q.propositions.length}
              <TableauResultat colonnes={["Analyse", "Proposées", "Confirmées", "Taux de confirmation %"]}
                lignes={q.propositions.map((p) => [p.analyse, p.proposees, p.confirmees, p.taux == null ? null : p.taux * 100])} fichier={null} />
            {/if}
          {/if}
          <TableauResultat colonnes={questions.colonnes} lignes={questions.lignes} fichier={null} />
        </div>
      </details>
    {/if}
  {/if}
</div>

<style>
  .choix { flex-wrap: wrap; }
  .calcul { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--texte-3); border-top: 1px dashed var(--bord); padding-top: 8px; }
  .erreur { color: var(--rouge); }
  summary { cursor: pointer; font-weight: 600; }
</style>
