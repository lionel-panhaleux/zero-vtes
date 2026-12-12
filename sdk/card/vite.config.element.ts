import { fileURLToPath } from 'node:url'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [
    svelte({
      compilerOptions: {
        customElement: true,
        css: 'injected',
      },
    }),
  ],
  build: {
    emptyOutDir: false,
    outDir: 'dist',
    sourcemap: false,
    lib: {
      entry: fileURLToPath(new URL('./src/element.ts', import.meta.url)),
      formats: ['es'],
      fileName: () => 'vtes-card.js',
    },
  },
})
