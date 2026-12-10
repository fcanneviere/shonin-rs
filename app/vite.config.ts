import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// La fenêtre Tauri attend l'interface sur ce port : pas d'autre port en secours.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
})
