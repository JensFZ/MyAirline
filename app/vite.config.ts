import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import wasm from 'vite-plugin-wasm';

export default defineConfig({
  plugins: [svelte(), wasm()],
  server: {
    port: 5173,
    // Needed so the simulation worker can be reached from a phone on the same
    // network during mobile testing.
    host: true,
    fs: {
      // The artboards under app/artboards/ read the real content files, so a
      // marker is judged against the actual airports rather than a fixture
      // that drifts. Dev server only; nothing outside app/ is bundled.
      allow: ['..'],
    },
  },
  build: {
    // es2022 has top-level await natively, which the wasm glue needs. Lowering
    // this would bring back a transform plugin for no benefit: every platform
    // we ship to (WebView2, WKWebView, Android WebView, current browsers)
    // supports it.
    target: 'es2022',
  },
  worker: {
    format: 'es',
    plugins: () => [wasm()],
  },
});
