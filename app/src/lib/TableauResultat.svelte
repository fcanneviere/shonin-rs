<script lang="ts">
  // Tableau d'un résultat calculé par Rust. Mêmes formats de colonnes que la maquette (affichage.py) :
  // montants à l'euro (ou au centime), pourcentages à une décimale, dates en jour/mois/année.
  // Une ligne avec un client connu ouvre sa fiche.
  import { client } from "./donnees.svelte";
  import { ouvrirClient, ui } from "./etat.svelte";

  let { colonnes, lignes }: { colonnes: string[]; lignes: unknown[][] } = $props();

  const MONTANTS = ["CA", "Écart", "Montant", "Carnet de commandes", "À livrer", "Livré, à facturer", "Potentiel", "Reste à prendre",
    "Remise en trop", "Achats au tarif", "Marge", "Encours", "Échu", "Impayés", "Reste dû", "Dépassement", "Manque à gagner"];
  const AU_CENTIME = ["Montant HT", "Prix tarif", "Prix tarif HT", "Prix plancher", "Prix plancher HT", "Prix moyen payé", "Reste dû"];
  const DATES = ["Commandé le", "Livré le", "Facturé le", "Dernière commande", "Plus ancienne commande", "Plus ancienne échéance",
    "Visite du", "Échéance", "Dernière visite", "Visite prévue", "Dernière vente", "Dernier contact", "Étape depuis",
    "En rupture jusqu'au", "Date"];

  const nombre = (decimales: number) =>
    new Intl.NumberFormat("fr-FR", { minimumFractionDigits: decimales, maximumFractionDigits: decimales, useGrouping: "always" });
  const aLEuro = nombre(0), auCentime = nombre(2), uneDecimale = nombre(1);
  const libre = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2, useGrouping: "always" });
  const fines = (t: string) => t.replace(/\s/g, " ");

  function cellule(colonne: string, v: unknown): string {
    if (v == null || v === "") return "";
    if (typeof v === "boolean") return v ? "Oui" : "Non";
    if (colonne === "Mois" && typeof v === "string") return `${v.slice(5, 7)}/${v.slice(0, 4)}`;
    if (DATES.includes(colonne) && typeof v === "string" && /^\d{4}-\d{2}-\d{2}/.test(v)) return `${v.slice(8, 10)}/${v.slice(5, 7)}/${v.slice(0, 4)}`;
    if (typeof v !== "number") return String(v);
    if (colonne.includes("%")) return fines(`${uneDecimale.format(v)} %`);
    if (AU_CENTIME.includes(colonne)) return fines(auCentime.format(v));
    if (MONTANTS.some((m) => colonne.startsWith(m))) return fines(aLEuro.format(v));
    return fines(libre.format(v));
  }

  const iClient = $derived(colonnes.indexOf("Client"));
</script>

<div class="defile">
  <table class="tableau compact">
    <thead><tr>{#each colonnes as c}<th>{c}</th>{/each}</tr></thead>
    <tbody>
      {#each lignes as l}
        <tr>
          {#each l as v, j}
            {#if j === iClient && typeof v === "string" && client(v)}
              <td><button class="lien" onclick={() => { ui.assistant = false; ouvrirClient(v); }}>{v}</button></td>
            {:else}
              <td class:nombre={typeof v === "number"}>{cellule(colonnes[j], v)}</td>
            {/if}
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .defile { max-height: 340px; overflow: auto; }
  .nombre { text-align: right; white-space: nowrap; }
  .lien { background: none; border: none; padding: 0; color: var(--action); cursor: pointer; text-align: left; font: inherit; }
  .lien:hover { text-decoration: underline; }
</style>
