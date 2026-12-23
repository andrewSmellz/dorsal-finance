import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  server: {
    // `npm run dev` serves the page itself and passes API calls to the Rust server
    proxy: { "/api": "http://127.0.0.1:3000" },
  },
});
