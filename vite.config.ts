import { defineConfig } from 'vite';

// The app lives in web/: web/index.html loads the JS bridge (boot.ts) and the Rust/WASM bundle (pkg/).
// Static files from public/ (icon, MediaPipe model + wasm) are copied into dist/.
export default defineConfig({
  root: 'web',
  publicDir: '../public',
  build: {
    target: 'es2022',
    outDir: '../dist',
    emptyOutDir: true,
    chunkSizeWarningLimit: 1600,
  },
  server: {
    host: '0.0.0.0',
    port: 5173,
  },
});
