<script lang="ts">
  import Icone from "../lib/Icone.svelte";
  import ImportCommandes from "../lib/ImportCommandes.svelte";
  import ImportFichier from "../lib/ImportFichier.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { D, regler, charger, DANS_LA_FENETRE } from "../lib/donnees.svelte";
  import { annoncer } from "../lib/etat.svelte";

  async function enregistrerNom(nom: string) {
    try {
      await regler("commercial", nom.trim() || null);
      annoncer(DANS_LA_FENETRE ? "Nom enregistré" : "Nom changé (navigateur : rien n'est enregistré)");
    } catch (e) {
      annoncer(`Le nom n'a pas été enregistré : ${e}`);
    }
  }

  let importCommandes: ImportCommandes | undefined = $state();

  // Sauvegardes : Rust ferme la base, la copie et la rouvre.
  let copies = $state<{ dossier: string; copies: { fichier: string; quand: string }[] } | null>(null);
  let choisie = $state<string | null>(null);
  let occupe = $state(false);

  async function sauvegarder() {
    if (!DANS_LA_FENETRE) return annoncer("La sauvegarde se fait dans la fenêtre Shonin.");
    occupe = true;
    try {
      annoncer(await invoke<string>("sauvegarder_maintenant"));
      if (copies) copies = await invoke("sauvegardes");
    } catch (e) {
      annoncer(String(e));
    } finally {
      occupe = false;
    }
  }

  async function voirCopies() {
    if (!DANS_LA_FENETRE) return annoncer("La restauration se fait dans la fenêtre Shonin.");
    try {
      copies = copies ? null : await invoke("sauvegardes");
      choisie = null;
    } catch (e) {
      annoncer(String(e));
    }
  }

  async function restaurer(fichier: string) {
    occupe = true;
    try {
      const message = await invoke<string>("restaurer_copie", { fichier });
      await charger();
      annoncer(message);
      copies = await invoke("sauvegardes");
      choisie = null;
    } catch (e) {
      annoncer(String(e));
    } finally {
      occupe = false;
    }
  }
  let importFichier: ImportFichier | undefined = $state();

  async function enregistrerDepart(texte: string) {
    try {
      await regler("depart", texte.trim() || null);
      annoncer(DANS_LA_FENETRE ? "Point de départ enregistré" : "Point de départ changé (navigateur : rien n'est enregistré)");
    } catch (e) {
      annoncer(String(e));
    }
  }

  const imports = [
    { titre: "Commandes", texte: "Une ligne par article commandé. CSV ou Excel. Le plus fréquent : chaque mois.", principal: true },
    { titre: "Encours clients", sorte: "factures", texte: "Les factures non réglées, à une date. Remplace le précédent." },
    { titre: "Fiches clients", sorte: "clients", texte: "Adresse, contact, groupement, commercial, potentiel, étape des prospects." },
    { titre: "Catalogue produits", sorte: "produits", texte: "Fiches, prix tarif, coût, prix plancher, rupture." },
    { titre: "Arguments de vente", sorte: "arguments", texte: "Caractéristique, avantage, preuve et levier, par produit." },
    { titre: "Conditions commerciales", sorte: "conditions", texte: "Remises sur quantité ou montant, unités gratuites (12+1)." },
    { titre: "Interlocuteurs", sorte: "contacts", texte: "Les personnes qui comptent dans l'achat, avec leur rôle." },
    { titre: "Concurrence", sorte: "concurrence", texte: "Les concurrents de chaque client, leurs gammes et leur atout." },
    { titre: "Incidents", sorte: "incidents", texte: "Litiges, retards, qualité, erreurs de facture." },
    { titre: "Visites", sorte: "visites", texte: "Les visites exportées par un autre poste." },
    { titre: "Objectifs", sorte: "objectifs", texte: "Les objectifs diffusés par la direction." },
  ];
</script>

<div class="pile">
  <h1>Réglages</h1>

  <section class="pile-serree">
    <h2>Importer</h2>
    <p class="second">Déposez un fichier CSV ou Excel. Les colonnes sont reconnues et restent modifiables avant l'import. Réimporter le même fichier ne double rien.</p>
    <div class="grille-cartes">
      {#each imports as i}
        <button class="carte cliquable depot" class:principal={i.principal} onclick={() => (i.sorte ? importFichier?.choisir(i.sorte) : importCommandes?.choisir())}>
          <Icone nom="importer" taille={24} />
          <strong>{i.titre}</strong>
          <span class="second petit-texte">{i.texte}</span>
        </button>
      {/each}
    </div>
    <ImportCommandes bind:this={importCommandes} />
    <ImportFichier bind:this={importFichier} />
  </section>

  <div class="grille-2">
    <section class="carte pile">
      <h2>Ce poste</h2>
      <div><label class="titre-champ" for="nom">Votre nom</label><input id="nom" class="champ" value={D.moi} onchange={(e) => enregistrerNom(e.currentTarget.value)} /><p class="discret petit-texte">Proposé par défaut pour les nouvelles visites.</p></div>
      <div><label class="titre-champ" for="depart">Point de départ des tournées</label><input id="depart" class="champ" placeholder="47.21840, -1.55360 (coordonnées copiées d'une carte)" value={D.depart ?? ""} onchange={(e) => enregistrerDepart(e.currentTarget.value)} /><p class="discret petit-texte">Votre domicile ou l'agence. Vide : la tournée part du premier client.</p></div>
    </section>
    <section class="carte pile">
      <h2>Données</h2>
      <p class="second">Votre base est sur ce poste. Une copie est faite chaque jour au démarrage, les 7 dernières sont gardées.</p>
      <div class="ligne" style="flex-wrap: wrap">
        <button class="bouton" disabled={occupe} onclick={sauvegarder}>Sauvegarder maintenant</button>
        <button class="bouton" disabled={occupe} onclick={voirCopies}>Restaurer une sauvegarde</button>
      </div>
      {#if copies}
        <div class="pile-serree">
          {#if !copies.copies.length}
            <p class="discret petit-texte">Aucune copie pour l'instant.</p>
          {:else}
            <p class="discret petit-texte">Copies gardées dans {copies.dossier}. La base actuelle est copiée avant d'être remplacée.</p>
            {#each copies.copies as c (c.fichier)}
              <div class="ligne copie">
                <span class="espace">Copie du {c.quand}</span>
                {#if choisie === c.fichier}
                  <button class="bouton principal" disabled={occupe} onclick={() => restaurer(c.fichier)}>Restaurer</button>
                  <button class="bouton" onclick={() => (choisie = null)}>Annuler</button>
                {:else}
                  <button class="bouton" onclick={() => (choisie = c.fichier)}>Choisir</button>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      {/if}
      {#if D.demo ?? true}
        <p class="conseil"><Icone nom="info" taille={18} /> Vous utilisez des données fictives, pour essayer. Elles sont effacées au premier import de vos commandes.</p>
      {/if}
    </section>
  </div>
</div>

<style>
  .depot { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; border-style: dashed; }
  .depot :global(svg) { color: var(--action); }
  .depot.principal { border-color: var(--action); background: var(--action-doux); }
  .copie { align-items: center; padding: 6px 0; border-bottom: 1px solid var(--bord); }
  .conseil { display: flex; gap: 8px; align-items: flex-start; padding: 10px 12px; border-radius: 8px; background: var(--action-doux); font-size: 14px; }
</style>
