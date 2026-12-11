<script lang="ts">
  // Fiche d'un client, comme « Modifier la fiche » de la maquette ; `nom` absent : nouveau prospect (étape « À contacter »).
  // Rust contrôle la saisie (nom déjà pris, position illisible, montants) et date un changement d'étape (`calculs::saisies`).
  import { untrack } from "svelte";
  import Icone from "./Icone.svelte";
  import Tiroir from "./Tiroir.svelte";
  import { lireFicheClientSaisie, enregistrerFicheClient, type FicheClientSaisie } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  let { nom = null, fermer, enregistre = () => {} }: { nom?: string | null; fermer: () => void; enregistre?: (nom: string) => void } = $props();

  const depart = untrack(() => nom);
  // Les champs, dans l'ordre de la maquette. `liste` : une liste de choix où l'on peut aussi taper un nouveau nom.
  const CHAMPS: { cle: string; titre: string; genre?: "montant" | "liste" | "etape"; liste?: string; aide?: string }[] = [
    { cle: "code", titre: "Code client" },
    { cle: "type", titre: "Type de client", genre: "liste", liste: "types" },
    { cle: "groupement", titre: "Groupement", genre: "liste", liste: "groupements", aide: "Choisissez un groupement, ou tapez le nom d'un nouveau. Vide : client indépendant." },
    { cle: "adresse", titre: "Adresse" }, { cle: "code_postal", titre: "Code postal" }, { cle: "ville", titre: "Ville" },
    { cle: "contact", titre: "Contact" }, { cle: "fonction", titre: "Fonction du contact" }, { cle: "telephone", titre: "Téléphone" },
    { cle: "email", titre: "E-mail" },
    { cle: "potentiel", titre: "Potentiel annuel HT", genre: "montant", aide: "Chiffre d'affaires que ce client pourrait vous faire en un an" },
    { cle: "paiement", titre: "Conditions de paiement" }, { cle: "siret", titre: "SIRET" },
    { cle: "plafond", titre: "Encours autorisé HT", genre: "montant", aide: "Montant dû au-delà duquel « Préparer la visite » signale un encours trop élevé" },
    { cle: "commercial", titre: "Commercial", genre: "liste", liste: "commerciaux", aide: "Le commercial qui suit ce client. Choisissez, ou tapez un nouveau nom." },
    { cle: "etape", titre: "Étape du prospect", genre: "etape", aide: "Pour un prospect : où en est la démarche. Ne sert plus dès la première commande." },
    { cle: "montant_offre", titre: "Montant de l'offre HT", genre: "montant", aide: "Pour un prospect : le montant de l'offre faite. Sert au suivi des affaires en cours." },
  ];

  let saisie = $state<FicheClientSaisie | null>(null);
  let nouveauNom = $state("");
  let erreur = $state<string | null>(null);
  let envoi = $state(false);
  lireFicheClientSaisie(depart).then((s) => {
    if (!depart) s.valeurs.etape = "À contacter";
    saisie = s;
  }).catch((e) => (erreur = String(e)));

  async function enregistrer() {
    envoi = true;
    erreur = null;
    try {
      const s = $state.snapshot(saisie!);
      for (const c of CHAMPS) if (c.genre === "montant" && (s.valeurs[c.cle] === "" || s.valeurs[c.cle] === undefined)) s.valeurs[c.cle] = null;
      const n = await enregistrerFicheClient(depart ?? nouveauNom, s.valeurs, s.position, !depart);
      annoncer(depart ? "Fiche enregistrée" : `Prospect ${n} ajouté`);
      fermer();
      enregistre(n);
    } catch (e) {
      erreur = String(e);
    } finally {
      envoi = false;
    }
  }
</script>

<Tiroir etiquette={depart ? "Modifier la fiche" : "Nouveau prospect"} titre={depart ?? "Nouveau prospect"} {erreur} {fermer}>
  {#if !saisie}
    <p class="discret">Lecture de la fiche…</p>
  {:else}
    {#if !depart}
      <div>
        <label class="titre-champ" for="fc-nom">Nom</label>
        <input id="fc-nom" class="champ" bind:value={nouveauNom} placeholder="Raison sociale ou enseigne" />
      </div>
    {/if}
    <div class="deux">
      {#each CHAMPS as c (c.cle)}
        <div>
          <label class="titre-champ" for={`fc-${c.cle}`} title={c.aide}>{c.titre}</label>
          {#if c.genre === "montant"}
            <input id={`fc-${c.cle}`} class="champ" type="number" min="0" step="500" bind:value={saisie.valeurs[c.cle]} title={c.aide} />
          {:else if c.genre === "etape"}
            <select id={`fc-${c.cle}`} class="champ" bind:value={saisie.valeurs[c.cle]} title={c.aide}>
              <option value={null}>Aucune</option>
              {#each saisie.listes.etapes as e}<option value={e}>{e}</option>{/each}
            </select>
          {:else if c.genre === "liste"}
            <input id={`fc-${c.cle}`} class="champ" list={`fc-${c.cle}-liste`} bind:value={saisie.valeurs[c.cle]} title={c.aide}
              placeholder={c.cle === "groupement" ? "Aucun : indépendant" : c.cle === "commercial" ? "Aucun" : ""} />
            <datalist id={`fc-${c.cle}-liste`}>{#each saisie.listes[c.liste!] ?? [] as n}<option value={n}></option>{/each}</datalist>
          {:else}
            <input id={`fc-${c.cle}`} class="champ" bind:value={saisie.valeurs[c.cle]} />
          {/if}
        </div>
      {/each}
    </div>
    <div>
      <label class="titre-champ" for="fc-position">Position GPS (latitude, longitude)</label>
      <input id="fc-position" class="champ" bind:value={saisie.position} placeholder="47.21840, -1.55360"
        title="Copiez les coordonnées du client depuis une carte. Exemple : 47.21840, -1.55360 pour Nantes." />
    </div>
    <div>
      <label class="titre-champ" for="fc-notes">Notes</label>
      <textarea id="fc-notes" class="champ" bind:value={saisie.valeurs.notes}></textarea>
    </div>
  {/if}
  {#snippet pied()}
    <span class="espace"></span>
    <button class="bouton" onclick={fermer}>Annuler</button>
    <button class="bouton principal" onclick={enregistrer} disabled={envoi || !saisie}><Icone nom="coche" /> Enregistrer</button>
  {/snippet}
</Tiroir>

<style>
  .deux { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
</style>
