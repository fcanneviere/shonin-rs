import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { charger } from "./lib/donnees.svelte";

// Les données sont lues avant d'afficher quoi que ce soit : chaque écran les trouve prêtes.
const cible = document.getElementById("app")!;
charger()
  .then(() => {
    cible.replaceChildren();
    mount(App, { target: cible });
  })
  .catch((e) => {
    cible.querySelector(".attente")!.textContent = `Les données n'ont pas pu être lues : ${e}`;
  });
