<script lang="ts">
  // Les autres imports (fiches clients, interlocuteurs, catalogue, encours…), comme la page Importer de la maquette :
  // lire le fichier, vérifier les colonnes, voir le bilan, importer. Rust lit, reconnaît, compte et importe ;
  // l'écran n'envoie que les choix.
  import { invoke } from "@tauri-apps/api/core";
  import Icone from "./Icone.svelte";
  import { DANS_LA_FENETRE, charger } from "./donnees.svelte";
  import { annoncer } from "./etat.svelte";

  interface Bilan {
    sorte: string; titre: string; consigne: string;
    entetes: string[];
    colonnes: { nom: string; libelle: string; obligatoire: boolean; entete: string | null }[];
    manque: string[];
    lues: number;
    sans_commercial: boolean; commerciaux?: string[];
    situation: string;
    // Absents tant qu'il manque une colonne obligatoire.
    pretes?: number; ignorees?: number[]; nb_ignorees?: number;
    avertissements?: string[]; resume?: string;
    inconnus?: { texte: string; noms: string[] } | null;
    regle?: string | null;
    apercu?: (string | number | null)[][];
  }

  let champ: HTMLInputElement | undefined = $state();
  let sorte = $state("");
  let nom = $state("");
  let b = $state<Bilan | null>(null);
  let qui = $state("");
  let situation = $state("");
  let erreur = $state("");
  let occupe = $state(false);

  /** Ouvre le choix du fichier pour cette sorte d'import (« clients », « factures »…). */
  export function choisir(quoi: string) {
    if (!DANS_LA_FENETRE) {
      annoncer("L'import se fait dans la fenêtre Shonin : ce navigateur n'a pas accès à la base.");
      return;
    }
    sorte = quoi;
    champ?.click();
  }

  const choix = () => (b?.colonnes ?? []).map((c) => [c.nom, c.entete] as [string, string | null]);
  const options = () => ({ choix: choix(), qui: qui.trim() || null, situation: situation || null });

  async function lire(fichier: File) {
    erreur = ""; b = null; nom = fichier.name; qui = ""; occupe = true;
    try {
      const contenu = Array.from(new Uint8Array(await fichier.arrayBuffer()));
      b = await invoke<Bilan>("lire_fiches", { sorte, nom: fichier.name, contenu });
      situation = b.situation;
    } catch (e) {
      erreur = String(e);
    } finally {
      occupe = false;
    }
  }

  async function revoir() {
    if (!b) return;
    try {
      b = await invoke<Bilan>("revoir_fiches", options());
    } catch (e) {
      erreur = String(e);
    }
  }

  function changerColonne(colonne: string, entete: string) {
    if (!b) return;
    b.colonnes.find((c) => c.nom === colonne)!.entete = entete || null;
    revoir();
  }

  async function importer() {
    if (!b) return;
    occupe = true;
    try {
      const message = await invoke<string>("importer_fiches", options());
      await charger();
      annoncer(message);
      b = null;
    } catch (e) {
      erreur = String(e);
    } finally {
      occupe = false;
    }
  }

  const cellule = (x: string | number | null) =>
    typeof x === "number" ? x.toLocaleString("fr-FR", { maximumFractionDigits: 2 }) : (x ?? "");
</script>

<input bind:this={champ} type="file" accept=".csv,.txt,.xlsx,.xlsm" hidden
       onchange={(e) => { const f = e.currentTarget.files?.[0]; if (f) lire(f); e.currentTarget.value = ""; }} />

{#if occupe && !b}<p class="discret">Lecture de {nom}…</p>{/if}
{#if erreur}<p class="erreur">{erreur}</p>{/if}

{#if b}
  <section class="carte pile">
    <div class="carte-titre"><Icone nom="importer" /><h2 class="espace">{b.titre} : {nom}</h2>
      <button class="bouton icone discret" onclick={() => (b = null)} aria-label="Annuler l'import"><Icone nom="fermer" /></button></div>
    <p class="discret petit-texte">{b.consigne}</p>

    <h3>Vérifiez les colonnes</h3>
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

    {#if b.manque.length}
      <p class="alerte">Indiquez la colonne pour : {b.manque.join(", ")}.</p>
    {:else}
      {#if b.sans_commercial}
        <label class="petit-texte ligne-champ">Ces visites ont été faites par
          <input class="champ" list="commerciaux-import" placeholder="Le commercial de chaque client" bind:value={qui} onchange={revoir} />
          <datalist id="commerciaux-import">{#each b.commerciaux ?? [] as c}<option value={c}></option>{/each}</datalist>
        </label>
        <p class="discret petit-texte">Le fichier n'a pas de colonne Commercial. Vide : chaque visite compte pour le commercial du client.</p>
      {/if}
      {#if b.sorte === "factures"}
        <label class="petit-texte ligne-champ">Situation au
          <input class="champ" type="date" bind:value={situation} onchange={revoir} />
        </label>
        <p class="discret petit-texte">Date à laquelle le fichier a été tiré. Une facture est échue si son échéance est passée à cette date.</p>
      {/if}

      {#each b.avertissements ?? [] as a}<p class="alerte">{a}</p>{/each}
      {#if b.nb_ignorees}
        <p class="discret petit-texte">Lignes du fichier ignorées : {b.ignorees?.join(", ")}{(b.nb_ignorees ?? 0) > (b.ignorees?.length ?? 0) ? "…" : ""}.</p>
      {/if}

      {#if !b.pretes}
        <p class="erreur">Rien à importer. Vérifiez le choix des colonnes.</p>
      {:else}
        <p><strong>{b.resume}</strong> Aperçu :</p>
        <div class="defile">
          <table class="tableau compact">
            <thead><tr>{#each b.colonnes as c}<th>{c.libelle}</th>{/each}</tr></thead>
            <tbody>
              {#each b.apercu ?? [] as l}<tr>{#each l as x}<td>{cellule(x)}</td>{/each}</tr>{/each}
            </tbody>
          </table>
        </div>
        {#if b.inconnus}
          <details>
            <summary>{b.inconnus.texte}</summary>
            <p class="petit-texte">{b.inconnus.noms.join(", ")}</p>
          </details>
        {/if}
        {#if b.regle}<p class="discret petit-texte">{b.regle}</p>{/if}
        <div class="ligne">
          <button class="bouton principal" disabled={occupe} onclick={importer}><Icone nom="importer" /> Importer</button>
          <button class="bouton" onclick={() => (b = null)}>Annuler</button>
        </div>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .colonnes { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 8px 12px; }
  .colonnes label { display: flex; flex-direction: column; gap: 4px; }
  .ligne-champ { display: flex; flex-direction: column; gap: 4px; max-width: 320px; }
  .defile { overflow-x: auto; }
  .alerte { background: var(--ambre-doux); border-left: 4px solid var(--ambre); padding: 8px 12px; border-radius: 6px; }
  .erreur { color: var(--rouge); }
  summary { cursor: pointer; }
</style>
