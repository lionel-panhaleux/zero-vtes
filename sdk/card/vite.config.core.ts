import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

export default defineConfig({
  build: {
    emptyOutDir: false,
    outDir: 'dist',
    sourcemap: true,
    lib: {
      entry: fileURLToPath(new URL('./src/core.ts', import.meta.url)),
      formats: ['es'],
      fileName: () => 'core.js',
    },
  },
})
