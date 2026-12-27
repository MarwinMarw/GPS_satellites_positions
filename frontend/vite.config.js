import { defineConfig } from 'vite';

// Vite build config for the frontend.
//
// Environment variables consumed at runtime (read via import.meta.env):
//   VITE_API_BASE_URL  -> backend origin, defaults to http://localhost:8080
export default defineConfig({
  root: '.',
  build: {
    outDir: 'dist',
    sourcemap: true
  },
  server: {
    port: 5173,
    open: false
  }
});
