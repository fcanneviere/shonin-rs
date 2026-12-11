<script lang="ts">
  // Tournée d'un jour. Rust choisit les clients proposés, calcule l'ordre de passage, les heures et les distances
  // (`calculs::tournee`, comme la maquette) ; l'écran les affiche et laisse ajouter ou retirer des clients.
  import Icone from "./Icone.svelte";
  import Carte from "./Carte.svelte";
  import { D, AUJOURDHUI, DANS_LA_FENETRE, client, calculerTournee, prevoirTournee, type Tournee } from "./donnees.svelte";
  import { ouvrirClient, aller, annoncer, perimetre } from "./etat.svelte";
  import { euros, jourBref } from "./format";

  let jour = $state(AUJOURDHUI);
  let heure = $state("08:30");
  let retour = $state(true);
  /** `null` : les six premiers clients proposés. */
  let choisis = $state<string[] | null>(null);
  let t = $state<Tournee | null>(null);
  let erreur = $state("");
  let ajout = $state("");
  // Changer de jour repart des clients proposés pour ce jour (voir le champ Jour).

  $effect(() => {
    if (!DANS_LA_FENETRE || !jour || !heure) return;
    const demande = [jour, heure, retour, choisis ? [...choisis] : null, perimetre.commercial] as const;
    calculerTournee(demande[0], demande[1], demande[2], demande[3])
      .then((r) => { t = r; erreur = ""; })
      .catch((e) => (erreur = String(e)));
  });

  const liste = $derived(choisis ?? t?.choisis ?? []);
  const ajouter = (nom: string) => { if (nom && !liste.includes(nom)) choisis = [...liste, nom]; };
  const retirer = (nom: string) => (choisis = liste.filter((c) => c !== nom));

  const duree = $derived.by(() => {
    const m = Math.round(t?.total.minutes ?? 0);
    return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")}`;
  });
  const clientsCarte = $derived((t?.etapes ?? []).map((e) => client(e.client)).filter((c) => c != null));

  async function prevoir() {
    if (!t) return;
    try {
      const n = await prevoirTournee(jour, t.etapes.map((e) => e.client));
      annoncer(n ? `${n} visite${n > 1 ? "s" : ""} prévue${n > 1 ? "s" : ""} le ${jourBref(jour)}` : "Ces visites étaient déjà prévues");
    } catch (e) {
      annoncer(`Les visites n'ont pas été enregistrées : ${e}`);
    }
  }

  function telecharger() {
    if (!t?.agenda) return;
    const lien = document.createElement("a");
    lien.href = URL.createObjectURL(new Blob([t.agenda], { type: "text/calendar" }));
    lien.download = `tournee-${jour}.ics`;
    lien.click();
    setTimeout(() => URL.revokeObjectURL(lien.href), 1000);
    annoncer("Fichier agenda enregistré dans vos téléchargements : ouvrez-le pour l'ajouter à Outlook");
  }
</script>

{#if !DANS_LA_FENETRE}
  <section class="carte"><p class="vide">La tournée se calcule dans la fenêtre Shonin : ce navigateur n'a pas accès à la base.</p></section>
{:else}
  <div class="grille-2">
    <section class="carte pile">
      <div class="carte-titre">
        <Icone nom="tournee" /><h2 class="espace">Tournée du {jourBref(jour)}</h2>
      </div>
      <div class="ligne" style="flex-wrap: wrap">
        <label class="petit-texte">Jour <input type="date" class="champ" style="width: auto" bind:value={jour} min={AUJOURDHUI}
          onchange={() => (choisis = null)} /></label>
        <label class="petit-texte">Départ à <input type="time" class="champ" style="width: auto" step="900" bind:value={heure} /></label>
        <label class="petit-texte" title={t?.depart_lu ? "" : "Indiquez votre point de départ dans les réglages"}>
          <input type="checkbox" bind:checked={retour} disabled={!t?.depart_lu} /> Revenir au point de départ
        </label>
      </div>
      <p class="discret petit-texte">
        {#if t?.depart_lu}Départ : {t.depart}.{:else}Sans point de départ, la tournée part du premier client.{/if}
        <button class="lien" onclick={() => aller("reglages")}>Changer</button>
      </p>

      {#if erreur}<p class="erreur">{erreur}</p>{/if}

      {#if t && !t.etapes.length}
        <p class="vide">{liste.length ? "Aucun de ces clients n'a de position GPS." : "Choisissez les clients à voir à droite."}</p>
      {:else if t}
        <p>
          <strong>{t.etapes.length} étape{t.etapes.length > 1 ? "s" : ""}</strong>, environ <strong>{Math.round(t.total.km)} km</strong>
          et <strong>{duree}</strong> de route et de visites : {t.retour ? "retour" : "dernière visite finie"} vers {t.total.fin}.
        </p>
        <Carte clients={clientsCarte} etapes={t.etapes.map((e) => e.arrivee)} hauteur="360px" />
        <ol class="etapes">
          {#each t.etapes as e (e.client)}
            {@const c = client(e.client)}
            <li class="trajet discret petit-texte"><Icone nom="tournee" taille={14} /> {e.trajet_km.toLocaleString("fr-FR")} km</li>
            <li class="etape">
              <span class="numero">{e.ordre}</span>
              <div class="espace">
                <button class="lien" onclick={() => ouvrirClient(e.client)}><strong>{e.client}</strong></button>
                <div class="discret petit-texte">
                  vers {e.arrivee} · {[c?.adresse, e.ville].filter(Boolean).join(", ")}{e.telephone ? ` · ${e.telephone}` : ""}
                </div>
              </div>
              <button class="bouton icone discret" onclick={() => retirer(e.client)} aria-label={`Retirer ${e.client}`}><Icone nom="fermer" taille={18} /></button>
            </li>
          {/each}
        </ol>
        {#if t.sans.length}
          <p class="discret petit-texte">Sans position GPS, donc hors de la tournée : {t.sans.join(", ")}. Indiquez leur position dans leur fiche.</p>
        {/if}
        <div class="ligne" style="flex-wrap: wrap">
          <button class="bouton principal" onclick={prevoir}><Icone nom="coche" /> Prévoir ces visites</button>
          <button class="bouton" onclick={telecharger}><Icone nom="agenda" /> Ajouter à mon agenda</button>
        </div>
      {/if}
      {#if t}
        <p class="discret petit-texte">
          Distances à vol d'oiseau × {t.regles.detour.toLocaleString("fr-FR")} pour approcher la route, {t.regles.vitesse} km/h de moyenne
          et {t.regles.visite} minutes par visite : un ordre de grandeur, sans internet.
        </p>
      {/if}
    </section>

    <section class="carte pile">
      <div class="carte-titre"><Icone nom="etincelle" /><h2>Clients à voir en priorité</h2></div>
      {#if t && !t.proposes.length}<p class="discret">Aucun client prioritaire : choisissez les clients vous-même.</p>{/if}
      {#each t?.proposes ?? [] as p (p.client)}
        <div class="tache">
          <div class="espace">
            <button class="lien" onclick={() => ouvrirClient(p.client)}><strong>{p.client}</strong></button>
            <div class="discret petit-texte">{p.ville ?? ""} · {p.pourquoi} · {euros(p.ca12)} sur 12 mois</div>
          </div>
          {#if liste.includes(p.client)}
            <span class="pastille verte">Dans la tournée</span>
          {:else}
            <button class="bouton petit" onclick={() => ajouter(p.client)}><Icone nom="plus" taille={18} /> Ajouter</button>
          {/if}
        </div>
      {/each}

      {#if t?.chemin.length}
        <div class="carte-titre" style="margin-top: 8px"><Icone nom="carte" /><h2>Sur le chemin</h2></div>
        <p class="discret petit-texte">À moins de {t.regles.proche} km d'une étape, sans visite depuis {t.regles.couverture} jours.</p>
        {#each t.chemin as p (p.client)}
          <div class="tache">
            <div class="espace">
              <button class="lien" onclick={() => ouvrirClient(p.client)}><strong>{p.client}</strong></button>
              <div class="discret petit-texte">{p.statut} · {p.km.toLocaleString("fr-FR")} km de {p.pres} · {euros(p.ca12)} sur 12 mois</div>
            </div>
            <button class="bouton petit" onclick={() => ajouter(p.client)}><Icone nom="plus" taille={18} /> Ajouter</button>
          </div>
        {/each}
      {/if}

      {#if t}
        <div class="ligne" style="margin-top: 8px">
          <select class="champ espace" bind:value={ajout} aria-label="Ajouter un client">
            <option value="">Ajouter un autre client…</option>
            {#each t.noms.filter((n) => !liste.includes(n)) as n}<option value={n}>{n}</option>{/each}
          </select>
          <button class="bouton" disabled={!ajout} onclick={() => { ajouter(ajout); ajout = ""; }}>Ajouter</button>
        </div>
      {/if}
    </section>
  </div>
{/if}

<style>
  .etapes { list-style: none; margin: 4px 0 0; padding: 0; }
  .etape { display: flex; align-items: center; gap: 12px; padding: 6px 0; }
  .numero { display: grid; place-items: center; width: 32px; height: 32px; border-radius: 50%; background: var(--action); color: var(--sur-action); font-weight: 700; flex: none; }
  .trajet { display: flex; align-items: center; gap: 6px; padding: 2px 0 2px 44px; }
  .tache { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--bord); }
  .lien { background: none; border: none; padding: 0; cursor: pointer; color: inherit; text-align: left; }
  .lien:hover { color: var(--action); text-decoration: underline; }
  .erreur { color: var(--rouge); }
</style>
