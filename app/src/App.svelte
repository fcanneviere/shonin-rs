<script lang="ts">
  import Icone from "./lib/Icone.svelte";
  import Assistant from "./lib/Assistant.svelte";
  import NoterVisite from "./lib/NoterVisite.svelte";
  import ModeVisite from "./lib/ModeVisite.svelte";
  import Aujourdhui from "./pages/Aujourdhui.svelte";
  import Clients from "./pages/Clients.svelte";
  import FicheClient from "./pages/FicheClient.svelte";
  import Agenda from "./pages/Agenda.svelte";
  import Produits from "./pages/Produits.svelte";
  import FicheProduit from "./pages/FicheProduit.svelte";
  import Resultats from "./pages/Resultats.svelte";
  import Reglages from "./pages/Reglages.svelte";
  import { nav, aller, perimetre, ui, theme } from "./lib/etat.svelte";
  import { D, AUJOURDHUI } from "./lib/donnees.svelte";
  import { jourLong } from "./lib/format";

  const entrees = [
    { id: "aujourdhui", libelle: "Aujourd'hui", icone: "aujourdhui" },
    { id: "resultats", libelle: "Tableau de bord", icone: "resultats" },
    { id: "clients", libelle: "Clients", icone: "clients" },
    { id: "agenda", libelle: "Agenda", icone: "agenda" },
    { id: "produits", libelle: "Produits", icone: "produits" },
  ];
  // La fiche client se range sous Clients, la fiche produit sous Produits.
  const rubrique = $derived(({ client: "clients", produit: "produits" } as Record<string, string>)[nav.chemin[0]] ?? nav.chemin[0]);

  $effect(() => {
    document.documentElement.dataset.theme = theme.sombre ? "sombre" : "clair";
  });

  function touche(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      ui.assistant = true;
    }
  }
</script>

<svelte:window onkeydown={touche} />

<div class="cadre">
  <nav class="rail" aria-label="Navigation principale">
    <div class="marque">
      <span class="logo" aria-hidden="true">S</span>
      <span>Shonin</span>
    </div>
    {#each entrees as e}
      <a href={`#/${e.id}`} class="entree" aria-current={rubrique === e.id ? "page" : undefined}>
        <Icone nom={e.icone} taille={22} />
        <span>{e.libelle}</span>
      </a>
    {/each}
    <div class="espace"></div>
    <a href="#/reglages" class="entree" aria-current={rubrique === "reglages" ? "page" : undefined}>
      <Icone nom="reglages" taille={22} />
      <span>Réglages</span>
    </a>
  </nav>

  <div class="principal">
    <header class="haut">
      <button class="question" onclick={() => (ui.assistant = true)}>
        <Icone nom="etincelle" />
        <span>Posez une question : « Qu'est-ce que je propose à Moreau ? »</span>
        <kbd>Ctrl K</kbd>
      </button>
      <label class="perimetre">
        <span class="sr">Périmètre</span>
        <Icone nom="personne" taille={18} />
        <select bind:value={perimetre.commercial}>
          {#each D.commerciaux as c}
            <option value={c}>{c === D.moi ? `${c} (moi)` : c}</option>
          {/each}
          <option value={null}>Toute l'équipe</option>
        </select>
      </label>
      <span class="date discret">{jourLong(AUJOURDHUI)}</span>
      <button class="bouton icone discret" onclick={() => (theme.sombre = !theme.sombre)}
        aria-label={theme.sombre ? "Passer en mode clair" : "Passer en mode sombre"}>
        <Icone nom={theme.sombre ? "soleil" : "lune"} />
      </button>
    </header>

    <main>
      {#if nav.chemin[0] === "aujourdhui"}<Aujourdhui />
      {:else if nav.chemin[0] === "clients"}<Clients onglet={nav.chemin[1] ?? "liste"} />
      {:else if nav.chemin[0] === "client"}<FicheClient nom={nav.chemin[1]} onglet={nav.chemin[2] ?? "preparer"} />
      {:else if nav.chemin[0] === "agenda"}<Agenda onglet={nav.chemin[1] ?? "semaine"} />
      {:else if nav.chemin[0] === "produits"}<Produits onglet={nav.chemin[1] ?? "catalogue"} />
      {:else if nav.chemin[0] === "produit"}<FicheProduit nom={nav.chemin[1]} />
      {:else if nav.chemin[0] === "resultats"}<Resultats onglet={nav.chemin[1] ?? "ensemble"} detail={nav.chemin[2] ?? ""} />
      {:else if nav.chemin[0] === "reglages"}<Reglages />
      {:else}
        <div class="vide">Page inconnue. <button class="bouton" onclick={() => aller("aujourdhui")}>Revenir à Aujourd'hui</button></div>
      {/if}
    </main>
  </div>
</div>

<Assistant />
<NoterVisite />
<ModeVisite />

{#if ui.message}
  <div class="message" role="status">
    <Icone nom="coche" /> {ui.message}
  </div>
{/if}

<style>
  .cadre { display: grid; grid-template-columns: 200px 1fr; height: 100vh; }
  .rail {
    display: flex; flex-direction: column; gap: 4px; padding: 16px 12px; background: var(--surface);
    border-right: 1px solid var(--bord);
  }
  .marque { display: flex; align-items: center; gap: 10px; font-family: var(--police-titre); font-weight: 700; font-size: 18px; padding: 4px 8px 20px; }
  .logo {
    display: grid; place-items: center; width: 32px; height: 32px; border-radius: 8px;
    background: var(--action); color: var(--sur-action); font-size: 17px;
  }
  .entree {
    display: flex; align-items: center; gap: 12px; min-height: 48px; padding: 0 12px; border-radius: 8px;
    color: var(--texte-2); text-decoration: none; font-weight: 600;
  }
  .entree:hover { background: var(--surface-2); color: var(--texte); }
  .entree[aria-current="page"] { background: var(--action-doux); color: var(--action); }
  .principal { display: flex; flex-direction: column; min-width: 0; height: 100vh; }
  .haut {
    display: flex; align-items: center; gap: 12px; padding: 12px 28px; border-bottom: 1px solid var(--bord);
    background: var(--surface);
  }
  .question {
    flex: 1; max-width: 640px; display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 14px;
    border: 1px solid var(--bord-fort); border-radius: 999px; background: var(--surface-2); color: var(--texte-3);
    cursor: text; text-align: left;
  }
  .question span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .question :global(svg) { color: var(--action); }
  kbd { font-family: inherit; font-size: 12px; border: 1px solid var(--bord-fort); border-radius: 4px; padding: 1px 6px; color: var(--texte-3); }
  .perimetre { display: flex; align-items: center; gap: 6px; color: var(--texte-2); }
  .perimetre select { min-height: 40px; border: 1px solid var(--bord); border-radius: 8px; background: var(--surface); padding: 0 8px; font-weight: 600; }
  .date { margin-left: auto; white-space: nowrap; }
  main { flex: 1; overflow-y: auto; padding: 24px 28px 48px; }
  .message {
    position: fixed; bottom: 24px; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 8px;
    background: var(--texte); color: var(--surface); padding: 12px 18px; border-radius: 999px; box-shadow: var(--ombre-haute); z-index: 50;
  }
  @media (max-width: 900px) {
    .cadre { grid-template-columns: 72px 1fr; }
    .entree span, .marque span:last-child { display: none; }
    .date { display: none; }
  }
</style>
