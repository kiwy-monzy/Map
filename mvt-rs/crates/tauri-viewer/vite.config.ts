import { defineConfig } from 'vite';
import { resolve } from 'node:path';

// Tauri's beforeDevCommand spawns `pnpm dev` which runs Vite. The Tauri window
// loads http://127.0.0.1:1420 in dev, so we pin Vite to that port.
//
// For production: `pnpm build` produces `dist/` which Tauri bundles via
// frontendDist (see tauri.conf.json).
export default defineConfig({
    root: 'src',
    server: {
        port: 1420,
        strictPort: true,
        host: '127.0.0.1',
    },
    build: {
        outDir: '../dist',
        emptyOutDir: true,
        target: 'esnext',
        sourcemap: true,
        rollupOptions: {
            input: {
                main: resolve(__dirname, 'src/index.html'),
                fleetMap: resolve(__dirname, 'src/fleet-map.html'),
            },
        },
    },
    clearScreen: false,
});
