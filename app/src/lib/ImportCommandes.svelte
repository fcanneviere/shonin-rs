<script lang="ts">
  // Import des commandes, comme la maquette : lire le fichier, vérifier les colonnes, voir le bilan, choisir quoi remplacer.
  // Rust lit le fichier, reconnaît les colonnes, calcule le bilan et importe ; l'écran n'envoie que les choix.
  import { invoke } from "@tauri-apps/api/core";
  import Icone from "./Icone.svelte";
  import { DANS_LA_FENETRE, charger } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";
  import { euros, jourCourt } from "./format";

  interface Bilan {
    entetes: string[];
    colonnes: { nom: string; libelle: string; obligatoire: boolean; entete: string | null }[];
    lues: number; pretes: number; ignorees: number[]; nb_ignorees: number; incoherentes: number;
    debut: string | null; fin: string | null; facture: number; carnet: number; lignes_carnet: number;
    apercu: Record<string, string | number | null>[];
    demo: boolean; base_vide: boolean;
    modes: { mode: string; libelle: string; conseil: string; effacees: number }[];
  }

  let champ: HTMLInputElement | undefined = $state();
  let nom = $state("");
  let b = $state<Bilan | null>(null);
  let mode = $state<string | null>(null);
  let erreur = $state("");
  let occupe = $state(false);

  /** Ouvre le choix du fichier. */
  export function choisir() {
    if (!DANS_LA_FENETRE) {
      annoncer("L'import se fait dans la fenêtre Shonin : ce navigateur n'a pas accès à la base.");
      return;
    }
    champ?.click();
  }

  const choix = () => (b?.colonnes ?? []).map((c) => [c.nom, c.entete] as [string, string | null]);

  async function lire(fichier: File) {
    erreur = ""; b = null; nom = fichier.name; occupe = true;
    try {
      const contenu = Array.from(new Uint8Array(await fichier.arrayBuffer()));
      b = await invoke<Bilan>("lire_commandes", { nom: fichier.name, contenu });
      mode = b.modes[0]?.mode ?? null;
    } catch (e) {
      erreur = `Fichier illisible : ${e}`;
    } finally {
      occupe = false;
    }
  }

  async function changerColonne(colonne: string, entete: string) {
    if (!b) return;
    b.colonnes.find((c) => c.nom === colonne)!.entete = entete || null;
    try {
      b = await invoke<Bilan>("colonnes_commandes", { choix: choix() });
      if (!b.modes.some((m) => m.mode === mode)) mode = b.modes[0]?.mode ?? null;
    } catch (e) {
      erreur = String(e);
    }
  }

  async function importer() {
    if (!b) return;
    occupe = true;
    try {
      const n = await invoke<number>("importer_commandes", { choix: choix(), mode });
      await charger();
      annoncer(`${n.toLocaleString("fr-FR")} lignes importées.`);
      b = null;
    } catch (e) {
      erreur = String(e);
    } finally {
      occupe = false;
    }
  }

  const jour = (d: unknown) => (typeof d === "string" ? jourCourt(d) : "");
  const nombre = (x: unknown) => (typeof x === "number" ? x.toLocaleString("fr-FR", { maximumFractionDigits: 2 }) : "");
</script>

<input bind:this={champ} type="file" accept=".csv,.txt,.xlsx,.xlsm" hidden
       onchange={(e) => { const f = e.currentTarget.files?.[0]; if (f) lire(f); e.currentTarget.value = ""; }} />

{#if occupe && !b}<p class="discret">Lecture de {nom}…</p>{/if}
{#if erreur}<p class="erreur">{erreur}</p>{/if}

{#if b}
  <section class="carte pile">
    <div class="carte-titre"><Icone nom="importer" /><h2 class="espace">Commandes : {nom}</h2>
      <button class="bouton icone discret" onclick={() => (b = null)} aria-label="Annuler l'import"><Icone nom="fermer" /></button></div>

    <h3>Vérifiez les colonnes</h3>
    <p class="discret petit-texte">Une ligne sans date de facture va au carnet de commandes. Si votre fichier n'a qu'une seule date,
      mettez-la en date de facture : tout sera compté comme facturé.</p>
    <div class="colonnes">
      {#each b.colonnes as c (c.nom)}
        <label class="petit-texte">{c.libelle}{c.obligatoire ? " *" : ""}
          <select class="champ" value={c.entete ?? ""} onchange={(e) => changerColonne(c.nom, e.currentTarget.value)}>
            <option value="">—</option>
            {#each b.entetes as e}<option value={e}>{e}</option>{/each}
          </select>
        </label>
      {/each}
    </div>

    {#if b.nb_ignorees}
      <p class="alerte">{b.nb_ignorees} ligne{b.nb_ignorees > 1 ? "s" : ""} ignorée{b.nb_ignorees > 1 ? "s" : ""} : date illisible ou absente,
        montant illisible, client ou produit vide. Lignes du fichier : {b.ignorees.join(", ")}{b.nb_ignorees > b.ignorees.length ? "…" : ""}.</p>
    {/if}
    {#if !b.pretes}
      <p class="erreur">Aucune ligne valide. Vérifiez le choix des colonnes.</p>
    {:else}
      {#if b.incoherentes}
        <p class="alerte">Sur {b.incoherentes} lignes, quantité × prix unitaire − remise ne redonne pas le montant. Vérifiez que le prix
          est avant remise, et que le montant est après remise.</p>
      {/if}
      <p><strong>{b.pretes.toLocaleString("fr-FR")} lignes</strong> prêtes, du {jour(b.debut)} au {jour(b.fin)} :
        {euros(b.facture)} facturés et {euros(b.carnet)} au carnet de commandes ({b.lignes_carnet} ligne{b.lignes_carnet > 1 ? "s" : ""}). Aperçu :</p>
      <div class="defile">
        <table class="tableau compact">
          <thead><tr>{#each b.colonnes.filter((c) => c.nom !== "montant_brut") as c}<th>{c.libelle}</th>{/each}</tr></thead>
          <tbody>
            {#each b.apercu as l}
              <tr>{#each b.colonnes as c}<td>{c.nom.startsWith("date") ? jour(l[c.nom]) : typeof l[c.nom] === "number" ? nombre(l[c.nom]) : (l[c.nom] ?? "")}</td>{/each}</tr>
            {/each}
          </tbody>
        </table>
      </div>

      {#if b.demo}
        <p class="alerte">Les données fictives seront effacées : clients, visites, objectifs, catalogue… Seul ce fichier restera.</p>
      {:else if b.modes.length}
        <fieldset class="pile-serree">
          <legend>Que faire des lignes déjà en base ?</legend>
          {#each b.modes as m}
            <label><input type="radio" name="mode" value={m.mode} bind:group={mode} />
              {m.libelle} ({m.effacees.toLocaleString("fr-FR")} lignes en base seront effacées)</label>
          {/each}
          {#if b.modes[0].mode === "tout"}
            <p class="alerte">Les dates de commande ne sont pas renseignées de la même façon en base et dans ce fichier. Pour éviter de compter
              des ventes deux fois, importez un fichier complet et effacez le reste.</p>
          {/if}
          <p class="discret petit-texte">{b.modes.find((m) => m.mode === mode)?.conseil}</p>
        </fieldset>
      {/if}
      <div class="ligne">
        <button class="bouton principal" disabled={occupe} onclick={importer}><Icone nom="importer" /> Importer</button>
        <button class="bouton" onclick={() => (b = null)}>Annuler</button>
      </div>
    {/if}
  </section>
{/if}

<style>
  .colonnes { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 8px 12px; }
  .colonnes label { display: flex; flex-direction: column; gap: 4px; }
  .defile { overflow-x: auto; }
  .alerte { background: var(--ambre-doux); border-left: 4px solid var(--ambre); padding: 8px 12px; border-radius: 6px; }
  .erreur { color: var(--rouge); }
  fieldset { border: 1px solid var(--bord); border-radius: var(--rayon); padding: 10px 14px; }
</style>
