<script lang="ts">
  // Nouvel objectif, ou modification d'un objectif, comme la maquette : nom, mesure, période, cible, et ce sur quoi il porte.
  // Rust contrôle la saisie (`calculs::saisies`), donne le chiffre d'un an plus tôt et rend le message à montrer s'il manque quelque chose.
  import { untrack } from "svelte";
  import Icone from "./Icone.svelte";
  import Tiroir from "./Tiroir.svelte";
  import ChoixMultiple from "./ChoixMultiple.svelte";
  import Suppression from "./Suppression.svelte";
  import { enregistrerObjectif, objectifUnAnAvant, supprimer, type ObjectifSaisie, type PageObjectifs } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  let { objectif, page, fermer }: { objectif: ObjectifSaisie | null; page: PageObjectifs; fermer: () => void } = $props();

  const PORTEES: [keyof ObjectifSaisie & string, string][] = [
    ["commerciaux", "Commerciaux"], ["types", "Types de client"], ["groupements", "Groupements"], ["familles", "Familles"],
    ["produits", "Produits"], ["villes", "Villes"], ["clients", "Clients"],
  ];
  const PERSONNALISEE = "Personnalisée";

  const depart = untrack(() => objectif); // la saisie part de l'objectif ouvert, sans le suivre ensuite
  const vide = { commerciaux: [], types: [], groupements: [], familles: [], produits: [], villes: [], clients: [] };
  let o = $state<ObjectifSaisie>(depart ? structuredClone($state.snapshot(depart)) as ObjectifSaisie
    : { id: 0, libelle: "", debut: null, fin: null, mesure: untrack(() => page.mesures[0]?.code ?? "ca"), cible: null, ...vide });
  // La période : l'une de celles proposées si les dates y correspondent, sinon « Personnalisée ».
  const connue = untrack(() => depart ? (page.periodes.find((p) => p.debut === depart.debut && p.fin === depart.fin)?.nom ?? PERSONNALISEE)
                                      : page.periodes[0]?.nom ?? PERSONNALISEE);
  let periode = $state(connue);
  let debut = $state(depart?.debut ?? "");
  let fin = $state(depart?.fin ?? "");
  let avant = $state<string | null>(null);
  let erreur = $state<string | null>(null);
  let envoi = $state(false);

  const dates = $derived(periode === PERSONNALISEE ? { debut: debut || null, fin: fin || null }
                                                   : (({ debut, fin }) => ({ debut, fin }))(page.periodes.find((p) => p.nom === periode)!));
  // Les listes proposées, comme la maquette : groupements et commerciaux seulement s'ils servent ; une visite n'a ni famille ni produit.
  const listes = $derived(PORTEES.filter(([c]) =>
    !(c === "groupements" && !page.avec_groupements)
    && !(c === "commerciaux" && !page.avec_commerciaux && !depart?.commerciaux.length)
    && !(o.mesure === "visites" && (c === "familles" || c === "produits"))));
  const plusieurs = $derived(["commerciaux", "types", "groupements", "clients"].filter((c) => (o[c as keyof ObjectifSaisie] as string[]).length).length > 1);
  const avec = (liste: string[] | undefined, deja: string[]) => [...new Set([...(liste ?? []), ...deja])].sort((a, b) => a.localeCompare(b, "fr"));

  // Le chiffre d'un an plus tôt suit la saisie, une demi-seconde après le dernier changement.
  $effect(() => {
    const saisie = { ...$state.snapshot(o), ...dates } as ObjectifSaisie;
    const minuterie = setTimeout(() => objectifUnAnAvant(saisie).then((t) => (avant = t)).catch(() => (avant = null)), 500);
    return () => clearTimeout(minuterie);
  });

  async function enregistrer() {
    envoi = true;
    erreur = null;
    try {
      await enregistrerObjectif({ ...$state.snapshot(o), ...dates } as ObjectifSaisie);
      annoncer(depart ? "Objectif modifié" : "Objectif enregistré");
      fermer();
    } catch (e) {
      erreur = String(e);
    } finally {
      envoi = false;
    }
  }

  async function effacer() {
    try {
      await supprimer("objectifs", depart!.id);
      annoncer("Objectif supprimé");
      fermer();
    } catch (e) {
      erreur = String(e);
    }
  }
</script>

<Tiroir etiquette="Objectif" titre={depart ? depart.libelle : "Nouvel objectif"} {erreur} {fermer}>
  <div>
    <label class="titre-champ" for="obj-nom">Nom</label>
    <input id="obj-nom" class="champ" bind:value={o.libelle} placeholder="Par exemple : Surgelés 2027" />
  </div>
  <div class="ligne" style="align-items: flex-end; flex-wrap: wrap">
    <div class="espace">
      <label class="titre-champ" for="obj-mesure">Mesure</label>
      <select id="obj-mesure" class="champ" bind:value={o.mesure}>
        {#each page.mesures as m}<option value={m.code}>{m.libelle}</option>{/each}
      </select>
    </div>
    <div class="espace">
      <label class="titre-champ" for="obj-periode">Période</label>
      <select id="obj-periode" class="champ" bind:value={periode}>
        {#each page.periodes as p}<option value={p.nom}>{p.nom}</option>{/each}
        <option value={PERSONNALISEE}>{PERSONNALISEE}</option>
      </select>
    </div>
    <div class="espace">
      <label class="titre-champ" for="obj-cible">Cible</label>
      <input id="obj-cible" class="champ" type="number" min="0" step={o.mesure === "clients" || o.mesure === "visites" ? 1 : 100} bind:value={o.cible} />
    </div>
  </div>
  {#if o.mesure === "clients"}<p class="discret petit-texte">« Clients acheteurs » : combien de clients différents achètent cette famille ou ce produit.</p>{/if}
  {#if periode === PERSONNALISEE}
    <div class="ligne" style="align-items: flex-end">
      <div class="espace"><label class="titre-champ" for="obj-debut">Du</label><input id="obj-debut" type="date" class="champ" bind:value={debut} /></div>
      <div class="espace"><label class="titre-champ" for="obj-fin">Au</label><input id="obj-fin" type="date" class="champ" bind:value={fin} /></div>
    </div>
  {/if}
  <p><strong>Sur quoi porte l'objectif ?</strong> Laissez tout vide pour un objectif global.</p>
  {#each listes as [cle, titre] (cle)}
    <ChoixMultiple id={`obj-${cle}`} {titre} noms={avec(page.listes[cle], o[cle] as string[])} bind:choisis={o[cle] as string[]} vide="Tous" />
  {/each}
  {#if plusieurs}<p class="discret petit-texte">Seuls les clients qui répondent à tous les choix comptent : par exemple, ceux de ce type et de ce groupement.</p>{/if}
  {#if avant}<p class="carte bleue petit-texte">{avant}</p>{/if}
  {#if depart}<Suppression supprimer={effacer} />{/if}
  {#snippet pied()}
    <span class="espace"></span>
    <button class="bouton" onclick={fermer}>Annuler</button>
    <button class="bouton principal" onclick={enregistrer} disabled={envoi}><Icone nom="coche" /> Enregistrer</button>
  {/snippet}
</Tiroir>
