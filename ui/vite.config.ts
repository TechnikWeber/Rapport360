import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri expects a fixed port in dev and serves `dist/` in production.
// The same build is also served by the built-in LAN server.
export default defineConfig(({ command }) => ({
  // In dev the styles travel inside each component's module: as separate CSS modules the
  // dev server sometimes served them unscoped (the callsign field's large grey text then
  // showed up on other buttons). Builds keep one CSS file.
  plugins: [svelte({ emitCss: command === 'build' })],
  clearScreen: false,
  server: { port: 5173, strictPort: true, host: '127.0.0.1' },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    target: 'es2022',
    sourcemap: false,
    chunkSizeWarningLimit: 1500,
  },
}));
