<script lang="ts">
  // Nouvelle condition commerciale (pour tous, un groupement ou un client), ou modification d'une condition, comme la maquette.
  // Rust contrôle la saisie (`calculs::saisies`) et rend le message à montrer s'il manque quelque chose.
  import { untrack } from "svelte";
  import Icone from "./Icone.svelte";
  import Tiroir from "./Tiroir.svelte";
  import ChoixMultiple from "./ChoixMultiple.svelte";
  import Suppression from "./Suppression.svelte";
  import { enregistrerCondition, supprimer, type ConditionSaisie, type ConditionsSaisies } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  // `condition` : celle à modifier, ou `null` pour une nouvelle (pour `client` ou `groupement` s'ils sont donnés).
  let { condition, donnees, client = null, groupement = null, fermer }:
    { condition: ConditionSaisie | null; donnees: ConditionsSaisies; client?: string | null; groupement?: string | null; fermer: () => void } = $props();

  const POUR = [{ id: "tous", libelle: "Tous les clients" }, { id: "groupement", libelle: "Un groupement" }, { id: "client", libelle: "Un client" }] as const;
  // Valeurs proposées à chaque type, comme la maquette.
  const DEFAUTS: Record<string, { seuil: number; remise: number | null; offerts: number | null }> = {
    quantite: { seuil: 10, remise: 3, offerts: null }, montant: { seuil: 500, remise: 3, offerts: null }, gratuite: { seuil: 12, remise: null, offerts: 1 },
  };

  const depart = untrack(() => condition); // la saisie part de la condition ouverte, sans la suivre ensuite
  const aujourdhui = untrack(() => donnees.aujourdhui);
  const nouvelle = untrack((): ConditionSaisie => ({
    id: 0, libelle: "", pour: client ? "client" : groupement ? "groupement" : "tous", client, groupement, familles: [], produits: [],
    genre: "quantite", ...DEFAUTS.quantite, limitee: false, debut: null, fin: null, remarque: null,
  }));
  let c = $state<ConditionSaisie>(depart ? structuredClone($state.snapshot(depart)) as ConditionSaisie : nouvelle);
  if (!c.debut) c.debut = aujourdhui;
  if (!c.fin) c.fin = `${aujourdhui.slice(0, 4)}-12-31`;
  let erreur = $state<string | null>(null);
  let envoi = $state(false);

  // Changer de type reprend les valeurs proposées, sauf en revenant au type de la condition modifiée.
  function choisirGenre(genre: string) {
    if (genre === c.genre) return;
    const v = depart && depart.genre === genre ? depart : DEFAUTS[genre];
    c.genre = genre;
    c.seuil = v.seuil;
    c.remise = v.remise;
    c.offerts = v.offerts;
  }
  const avec = (liste: string[] | undefined, deja: string[]) => [...new Set([...(liste ?? []), ...deja])].sort((a, b) => a.localeCompare(b, "fr"));

  async function enregistrer() {
    envoi = true;
    erreur = null;
    try {
      await enregistrerCondition($state.snapshot(c) as ConditionSaisie);
      annoncer(depart ? "Condition modifiée" : "Condition enregistrée");
      fermer();
    } catch (e) {
      erreur = String(e);
    } finally {
      envoi = false;
    }
  }

  async function effacer() {
    try {
      await supprimer("conditions", depart!.id);
      annoncer("Condition supprimée");
      fermer();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<Tiroir etiquette="Condition commerciale" titre={depart ? depart.libelle : "Nouvelle condition"} {erreur} {fermer}>
  <div>
    <label class="titre-champ" for="cond-nom">Nom</label>
    <input id="cond-nom" class="champ" bind:value={c.libelle} placeholder="Par exemple : 12+1 sur le beurre" />
  </div>
  <div>
    <span class="titre-champ">Pour</span>
    <div class="ligne" role="radiogroup" aria-label="Pour" style="flex-wrap: wrap">
      {#each POUR as p}
        <button class="pastille" class:choisie={c.pour === p.id} role="radio" aria-checked={c.pour === p.id} onclick={() => (c.pour = p.id)}>{p.libelle}</button>
      {/each}
    </div>
  </div>
  {#if c.pour === "groupement"}
    <div>
      <label class="titre-champ" for="cond-groupement">Groupement</label>
      <select id="cond-groupement" class="champ" bind:value={c.groupement}>
        <option value={null}>Choisir un groupement</option>
        {#each donnees.listes.groupements ?? [] as g}<option value={g}>{g}</option>{/each}
      </select>
    </div>
  {:else if c.pour === "client"}
    <div>
      <label class="titre-champ" for="cond-client">Client</label>
      <input id="cond-client" class="champ" list="cond-clients" bind:value={c.client} placeholder="Choisir un client" />
      <datalist id="cond-clients">{#each donnees.listes.clients ?? [] as n}<option value={n}></option>{/each}</datalist>
    </div>
  {/if}
  <ChoixMultiple id="cond-familles" titre="Familles" noms={avec(donnees.listes.familles, c.familles)} bind:choisis={c.familles} vide="Toutes" />
  <ChoixMultiple id="cond-produits" titre="Produits" noms={avec(donnees.listes.produits, c.produits)} bind:choisis={c.produits} vide="Tous" />
  <p class="discret petit-texte">Sans famille ni produit, la condition porte sur toute la gamme. Le seuil se compte sur une commande, les produits choisis cumulés.</p>
  <div>
    <span class="titre-champ">Type</span>
    <div class="ligne" role="radiogroup" aria-label="Type" style="flex-wrap: wrap">
      {#each donnees.genres as g}
        <button class="pastille" class:choisie={c.genre === g.code} role="radio" aria-checked={c.genre === g.code} onclick={() => choisirGenre(g.code)}>{g.libelle}</button>
      {/each}
    </div>
  </div>
  <div class="ligne" style="align-items: flex-end">
    {#if c.genre === "gratuite"}
      <div class="espace"><label class="titre-champ" for="cond-seuil">Unités achetées</label>
        <input id="cond-seuil" class="champ" type="number" min="1" step="1" bind:value={c.seuil} title="12 pour un 12+1" /></div>
      <div class="espace"><label class="titre-champ" for="cond-offerts">Unités offertes</label>
        <input id="cond-offerts" class="champ" type="number" min="1" step="1" bind:value={c.offerts} /></div>
    {:else}
      <div class="espace"><label class="titre-champ" for="cond-seuil">{c.genre === "montant" ? "Montant de commande, au moins (€ HT)" : "Quantité par commande, au moins"}</label>
        <input id="cond-seuil" class="champ" type="number" min="0" step={c.genre === "montant" ? 50 : 1} bind:value={c.seuil} /></div>
      <div class="espace"><label class="titre-champ" for="cond-remise">Remise (%)</label>
        <input id="cond-remise" class="champ" type="number" min="0" max="99" step="0.5" bind:value={c.remise} /></div>
    {/if}
  </div>
  <label class="ligne"><input type="checkbox" bind:checked={c.limitee} /> Durée limitée</label>
  {#if c.limitee}
    <div class="ligne" style="align-items: flex-end">
      <div class="espace"><label class="titre-champ" for="cond-debut">Du</label><input id="cond-debut" type="date" class="champ" bind:value={c.debut} /></div>
      <div class="espace"><label class="titre-champ" for="cond-fin">Au</label><input id="cond-fin" type="date" class="champ" bind:value={c.fin} /></div>
    </div>
  {/if}
  <div>
    <label class="titre-champ" for="cond-remarque">Remarque</label>
    <input id="cond-remarque" class="champ" bind:value={c.remarque} placeholder="Panachage, contrepartie demandée…" />
  </div>
  {#if depart}<Suppression supprimer={effacer} />{/if}
  {#snippet pied()}
    <span class="espace"></span>
    <button class="bouton" onclick={fermer}>Annuler</button>
    <button class="bouton principal" onclick={enregistrer} disabled={envoi}><Icone nom="coche" /> Enregistrer</button>
  {/snippet}
</Tiroir>
