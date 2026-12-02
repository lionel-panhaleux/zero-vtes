import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const sdkEntry = new URL('../sdk/ts/src/index.ts', import.meta.url).pathname
const repoRoot = new URL('..', import.meta.url).pathname

export default defineConfig({
  plugins: [svelte()],
  resolve: {
    alias: {
      '@krcg/zvtes-client': sdkEntry,
    },
  },
  server: {
    port: 5173,
    fs: {
      allow: [repoRoot],
    },
  },
  build: {
    target: 'es2022',
    sourcemap: false,
  },
})
