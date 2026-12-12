import { defineConfig, type Plugin } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const sdkEntry = new URL('../sdk/ts/src/index.ts', import.meta.url).pathname
const cardCoreEntry = new URL('../sdk/card/src/core.ts', import.meta.url).pathname
const cardSvelteEntry = new URL('../sdk/card/src/svelte.ts', import.meta.url).pathname
const repoRoot = new URL('..', import.meta.url).pathname

const BUILD_META_NAME = 'zvtes-build'
const VERSION_FILE = 'version.json'

async function hashBundle(
  bundle: Record<string, { type: string; code?: string; source?: string | Uint8Array }>,
): Promise<string> {
  const encoder = new TextEncoder()
  const parts: Uint8Array[] = []
  let total = 0
  for (const fileName of Object.keys(bundle).sort()) {
    const entry = bundle[fileName]
    if (!entry) continue
    const nameBytes = encoder.encode(`${fileName}\0`)
    const bodyBytes =
      entry.type === 'chunk'
        ? encoder.encode(entry.code ?? '')
        : typeof entry.source === 'string'
          ? encoder.encode(entry.source)
          : (entry.source ?? new Uint8Array())
    parts.push(nameBytes, bodyBytes, new Uint8Array([0]))
    total += nameBytes.byteLength + bodyBytes.byteLength + 1
  }
  const combined = new Uint8Array(total)
  let offset = 0
  for (const part of parts) {
    combined.set(part, offset)
    offset += part.byteLength
  }
  const digest = await globalThis.crypto.subtle.digest('SHA-256', combined)
  return Array.from(new Uint8Array(digest).slice(0, 8), (b) => b.toString(16).padStart(2, '0')).join(
    '',
  )
}

function buildVersionStamp(): Plugin {
  return {
    name: 'zvtes-build-version-stamp',
    apply: 'build',
    enforce: 'post',
    async generateBundle(_options, bundle) {
      const build = await hashBundle(bundle)
      const indexAsset = bundle['index.html']
      if (indexAsset && indexAsset.type === 'asset' && typeof indexAsset.source === 'string') {
        const meta = `<meta name="${BUILD_META_NAME}" content="${build}" />`
        indexAsset.source = indexAsset.source.replace('</head>', `  ${meta}\n  </head>`)
      }
      this.emitFile({
        type: 'asset',
        fileName: VERSION_FILE,
        source: `${JSON.stringify({ build })}\n`,
      })
    },
  }
}

export default defineConfig({
  plugins: [svelte(), buildVersionStamp()],
  resolve: {
    alias: {
      '@krcg/zvtes-client': sdkEntry,
      '@krcg/vtes-card/core': cardCoreEntry,
      '@krcg/vtes-card/svelte': cardSvelteEntry,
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
