<script lang="ts">
  // Nouvelle opération (promotion, quinzaine, lancement), ou modification d'une opération : nom, dates, familles et produits.
  // Rust contrôle la saisie (`calculs::saisies`) et rend le message à montrer s'il manque quelque chose.
  import { untrack } from "svelte";
  import Icone from "./Icone.svelte";
  import Tiroir from "./Tiroir.svelte";
  import ChoixMultiple from "./ChoixMultiple.svelte";
  import Suppression from "./Suppression.svelte";
  import { AUJOURDHUI, nomsConnus, enregistrerOperation, supprimer, type OperationSaisie } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  let { operation, fermer }: { operation: OperationSaisie | null; fermer: () => void } = $props();

  const depart = untrack(() => operation); // la saisie part de l'opération ouverte, sans la suivre ensuite
  let libelle = $state(depart?.libelle ?? "");
  let debut = $state(depart?.debut ?? AUJOURDHUI);
  let fin = $state(depart?.fin ?? AUJOURDHUI);
  let familles = $state([...(depart?.familles ?? [])]);
  let produits = $state([...(depart?.produits ?? [])]);
  let noms = $state<Record<string, string[]>>({});
  let erreur = $state<string | null>(null);
  let envoi = $state(false);

  nomsConnus().then((n) => (noms = n)).catch((e) => (erreur = String(e)));
  // Les noms déjà choisis restent proposés, même s'ils ne sont plus en base.
  const avec = (liste: string[] | undefined, deja: string[]) => [...new Set([...(liste ?? []), ...deja])].sort((a, b) => a.localeCompare(b, "fr"));

  async function enregistrer() {
    envoi = true;
    erreur = null;
    try {
      await enregistrerOperation({ id: depart?.id ?? 0, libelle, debut: debut || null, fin: fin || null, familles, produits });
      annoncer(depart ? "Opération modifiée" : "Opération enregistrée");
      fermer();
    } catch (e) {
      erreur = String(e);
    } finally {
      envoi = false;
    }
  }

  async function effacer() {
    try {
      await supprimer("operations", depart!.id);
      annoncer("Opération supprimée");
      fermer();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<Tiroir etiquette="Opération commerciale" titre={depart ? depart.libelle : "Nouvelle opération"} {erreur} {fermer}>
  <div>
    <label class="titre-champ" for="op-nom">Nom</label>
    <input id="op-nom" class="champ" bind:value={libelle} placeholder="Par exemple : Promotion comté de mars" />
  </div>
  <div class="ligne" style="align-items: flex-end">
    <div class="espace"><label class="titre-champ" for="op-debut">Du</label><input id="op-debut" type="date" class="champ" bind:value={debut} /></div>
    <div class="espace"><label class="titre-champ" for="op-fin">Au</label><input id="op-fin" type="date" class="champ" bind:value={fin} /></div>
  </div>
  <ChoixMultiple id="op-familles" titre="Familles" noms={avec(noms.famille, familles)} bind:choisis={familles} vide="Aucune" />
  <ChoixMultiple id="op-produits" titre="Produits" noms={avec(noms.produit, produits)} bind:choisis={produits} />
  {#if depart}<Suppression supprimer={effacer} />{/if}
  {#snippet pied()}
    <span class="espace"></span>
    <button class="bouton" onclick={fermer}>Annuler</button>
    <button class="bouton principal" onclick={enregistrer} disabled={envoi}><Icone nom="coche" /> Enregistrer</button>
  {/snippet}
</Tiroir>
