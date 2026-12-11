<script lang="ts">
  // Fiche du catalogue et argumentaire d'un produit, comme la maquette. `nom` absent : nouveau produit.
  // Rust rapproche le nom d'un produit connu, contrôle la saisie et enregistre fiche et arguments en une fois (`calculs::saisies`).
  import { untrack } from "svelte";
  import Icone from "./Icone.svelte";
  import Tiroir from "./Tiroir.svelte";
  import { lireFicheSaisie, enregistrerProduit, retirerDuCatalogue, type ArgumentSaisi, type FicheSaisie } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  // `enregistre` reçoit le nom enregistré, pour ouvrir le produit ; `retire` est appelé quand il quitte le catalogue.
  let { nom = null, fermer, enregistre = () => {}, retire = () => {} }:
    { nom?: string | null; fermer: () => void; enregistre?: (nom: string) => void; retire?: () => void } = $props();

  const depart = untrack(() => nom);
  const TEXTES: [string, string][] = [["reference", "Référence"], ["conditionnement", "Conditionnement"], ["origine", "Origine"],
    ["conservation", "Conservation"], ["allergenes", "Allergènes"], ["labels", "Labels"]];
  const PRIX: [string, string, string][] = [
    ["prix", "Prix tarif HT", "Prix avant remise, par unité de vente"],
    ["plancher", "Prix plancher HT", "Prix net le plus bas accepté, par unité. Les ventes en dessous sont signalées (marges et prix plancher)."],
    ["cout", "Coût unitaire HT", "Prix de revient par unité : il sert au calcul de la marge, quand la ligne de commande ne donne pas le sien."],
  ];

  let saisie = $state<FicheSaisie | null>(null);
  let erreur = $state<string | null>(null);
  let envoi = $state(false);
  let sur = $state(false);
  lireFicheSaisie(depart).then((s) => (saisie = s)).catch((e) => (erreur = String(e)));

  const ajouter = () => saisie!.arguments.push({ levier: null, caracteristique: null, avantage: null, preuve: null } satisfies ArgumentSaisi);

  async function enregistrer() {
    envoi = true;
    erreur = null;
    try {
      const s = $state.snapshot(saisie!);
      // Une date ou un nombre effacé arrive vide : il part vide.
      for (const c of ["prix", "plancher", "cout", "rupture"]) if (s.fiche[c] === "" || s.fiche[c] === undefined) s.fiche[c] = null;
      const enregistreSous = await enregistrerProduit(s.fiche, s.arguments, !depart);
      annoncer(depart ? "Fiche enregistrée" : `${enregistreSous} ajouté au catalogue`);
      fermer();
      enregistre(enregistreSous);
    } catch (e) {
      erreur = String(e);
    } finally {
      envoi = false;
    }
  }

  async function retirer() {
    try {
      await retirerDuCatalogue(depart!);
      annoncer(`${depart} retiré du catalogue`);
      fermer();
      retire();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<Tiroir etiquette="Fiche produit" titre={depart ?? "Nouveau produit"} {erreur} {fermer}>
  {#if !saisie}
    <p class="discret">Lecture de la fiche…</p>
  {:else}
    {#if !depart}
      <div>
        <label class="titre-champ" for="p-nom">Nom du produit</label>
        <input id="p-nom" class="champ" bind:value={saisie.fiche.produit} placeholder="Écrit comme dans vos commandes, s'il en a déjà" />
      </div>
    {/if}
    <div class="deux">
      <div>
        <label class="titre-champ" for="p-famille">Famille</label>
        <input id="p-famille" class="champ" list="p-familles" bind:value={saisie.fiche.famille} placeholder="Choisir ou taper une famille" />
        <datalist id="p-familles">{#each saisie.familles as f}<option value={f}></option>{/each}</datalist>
      </div>
      {#each TEXTES as [cle, titre]}
        <div><label class="titre-champ" for={`p-${cle}`}>{titre}</label><input id={`p-${cle}`} class="champ" bind:value={saisie.fiche[cle]} /></div>
      {/each}
      {#each PRIX as [cle, titre, aide]}
        <div>
          <label class="titre-champ" for={`p-${cle}`} title={aide}>{titre}</label>
          <input id={`p-${cle}`} class="champ" type="number" min="0" step="0.5" bind:value={saisie.fiche[cle]} title={aide} />
        </div>
      {/each}
      <div>
        <label class="titre-champ" for="p-rupture">En rupture jusqu'au</label>
        <input id="p-rupture" class="champ" type="date" bind:value={saisie.fiche.rupture}
          title="Date de retour prévue. Jusque-là, le produit n'est plus proposé dans « Préparer la visite ». Videz-la quand il revient." />
      </div>
    </div>
    <div>
      <label class="titre-champ" for="p-presentation">Présentation</label>
      <textarea id="p-presentation" class="champ" bind:value={saisie.fiche.presentation} style="min-height: 80px"
        placeholder="Deux ou trois phrases simples : ce qu'est le produit et à quoi il sert."></textarea>
    </div>
    <div>
      <label class="titre-champ" for="p-caracteristiques">Autres caractéristiques, une par ligne</label>
      <textarea id="p-caracteristiques" class="champ" bind:value={saisie.fiche.caracteristiques} style="min-height: 100px"></textarea>
    </div>
    <div class="pile-serree">
      <p><strong>Argumentaire</strong> : une ligne par argument. Le levier est ce qui motive l'acheteur ; la caractéristique est un fait sur le produit,
        l'avantage ce que le client y gagne, la preuve ce qui le montre.</p>
      {#each saisie.arguments as a, i}
        <div class="argument pile-serree">
          <div class="ligne">
            <select class="champ" bind:value={a.levier} aria-label="Levier" style="max-width: 180px">
              <option value={null}>Levier</option>
              {#each saisie.leviers as l}<option value={l}>{l}</option>{/each}
            </select>
            <span class="espace"></span>
            <button class="bouton icone discret" onclick={() => saisie!.arguments.splice(i, 1)} aria-label="Retirer cet argument"><Icone nom="poubelle" taille={18} /></button>
          </div>
          <input class="champ" bind:value={a.avantage} placeholder="Avantage pour le client (obligatoire)" aria-label="Avantage pour le client" />
          <input class="champ" bind:value={a.caracteristique} placeholder="Caractéristique" aria-label="Caractéristique" />
          <input class="champ" bind:value={a.preuve} placeholder="Preuve" aria-label="Preuve" />
        </div>
      {/each}
      <button class="bouton petit" style="align-self: flex-start" onclick={ajouter}><Icone nom="plus" taille={18} /> Ajouter un argument</button>
    </div>
    {#if depart && saisie.au_catalogue}
      <div class="ligne" style="flex-wrap: wrap">
        <label class="ligne espace petit-texte" title="Ses ventes restent."><input type="checkbox" bind:checked={sur} /> Je veux retirer ce produit du catalogue</label>
        <button class="bouton petit" disabled={!sur} onclick={retirer}><Icone nom="poubelle" taille={18} /> Retirer du catalogue</button>
      </div>
    {/if}
  {/if}
  {#snippet pied()}
    <span class="espace"></span>
    <button class="bouton" onclick={fermer}>Annuler</button>
    <button class="bouton principal" onclick={enregistrer} disabled={envoi || !saisie}><Icone nom="coche" /> Enregistrer</button>
  {/snippet}
</Tiroir>

<style>
  .deux { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .argument { border-left: 3px solid var(--action); padding-left: 12px; }
</style>
