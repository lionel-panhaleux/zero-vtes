import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'
import { beforeAll, describe, expect, it } from 'vitest'

const CANONICAL_ORIGIN = 'https://zero.krcg.org'
const WEB_ROOT = new URL('..', import.meta.url)
const DIST_ROOT = new URL('../dist/', import.meta.url)

function distPath(rel: string): string {
  const clean = rel.replace(/^\/+/, '')
  return fileURLToPath(new URL(clean, DIST_ROOT))
}

function readDistText(rel: string): string {
  const full = distPath(rel)
  expect(existsSync(full), `missing built file web/dist/${rel}`).toBe(true)
  return readFileSync(full, 'utf8')
}

function readDistBytes(rel: string): Uint8Array {
  const full = distPath(rel)
  expect(existsSync(full), `missing built file web/dist/${rel}`).toBe(true)
  return readFileSync(full)
}

function readPngDimensions(bytes: Uint8Array): { width: number; height: number } {
  const pngSig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
  expect(bytes.byteLength).toBeGreaterThanOrEqual(24)
  for (let i = 0; i < pngSig.length; i++) {
    expect(bytes[i]).toBe(pngSig[i])
  }
  const ihdr = String.fromCharCode(bytes[12]!, bytes[13]!, bytes[14]!, bytes[15]!)
  expect(ihdr).toBe('IHDR')
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  return {
    width: view.getUint32(16, false),
    height: view.getUint32(20, false),
  }
}

function readIcoSizes(bytes: Uint8Array): Array<{ width: number; height: number }> {
  expect(bytes.byteLength).toBeGreaterThanOrEqual(6)
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  expect(view.getUint16(0, true)).toBe(0)
  expect(view.getUint16(2, true)).toBe(1)
  const count = view.getUint16(4, true)
  expect(count).toBeGreaterThan(0)
  expect(bytes.byteLength).toBeGreaterThanOrEqual(6 + count * 16)
  const sizes: Array<{ width: number; height: number }> = []
  for (let i = 0; i < count; i++) {
    const off = 6 + i * 16
    const w = bytes[off]!
    const h = bytes[off + 1]!
    sizes.push({ width: w === 0 ? 256 : w, height: h === 0 ? 256 : h })
  }
  return sizes
}

function parseAttrs(tag: string): Record<string, string> {
  const attrs: Record<string, string> = {}
  const re = /([a-zA-Z0-9:-]+)="([^"]*)"/g
  for (const m of tag.matchAll(re)) {
    attrs[m[1]!] = m[2]!
  }
  return attrs
}

function resolveSiteAsset(url: string): string | null {
  if (url.startsWith('/')) return url.slice(1)
  if (url.startsWith(`${CANONICAL_ORIGIN}/`)) {
    const rel = url.slice(CANONICAL_ORIGIN.length + 1)
    return rel.length > 0 ? rel : null
  }
  return null
}

describe('zvtes-web brand, SEO, social card, and discovery outputs in web/dist/', () => {
  beforeAll(async () => {
    await build({
      configFile: fileURLToPath(new URL('vite.config.ts', WEB_ROOT)),
      logLevel: 'silent',
    })
  }, 30_000)

  it('emits valid SEO, Open Graph, Twitter Card, icon links, and JSON-LD in web/dist/index.html', () => {
    const html = readDistText('index.html')

    expect(html).toContain('<title>Zero VTES</title>')
    expect(html).not.toContain('data:image/svg+xml')

    const links = Array.from(html.matchAll(/<link\b[^>]*>/g), (m) => parseAttrs(m[0]))
    const metas = Array.from(html.matchAll(/<meta\b[^>]*>/g), (m) => parseAttrs(m[0]))

    const metaByName = (name: string) => metas.find((m) => m.name === name)?.content
    const metaByProp = (prop: string) => metas.find((m) => m.property === prop)?.content

    expect(metaByName('description')).toBeTruthy()
    expect(metaByName('theme-color')).toBe('#0a090a')
    expect(metaByName('zvtes-build')).toMatch(/^[0-9a-f]{16}$/)

    expect(links.find((l) => l.rel === 'canonical')?.href).toBe(`${CANONICAL_ORIGIN}/`)
    expect(links.find((l) => l.rel === 'icon' && l.href === '/favicon.ico')).toBeTruthy()
    expect(
      links.find((l) => l.rel === 'icon' && l.type === 'image/svg+xml' && l.href === '/favicon.svg'),
    ).toBeTruthy()
    expect(
      links.find((l) => l.rel === 'apple-touch-icon' && l.href === '/apple-touch-icon.png'),
    ).toBeTruthy()
    expect(links.find((l) => l.rel === 'manifest')?.href).toBe('/site.webmanifest')

    expect(metaByProp('og:type')).toBe('website')
    expect(metaByProp('og:site_name')).toBe('Zero VTES')
    expect(metaByProp('og:title')).toContain('Zero VTES')
    expect(metaByProp('og:description')).toBeTruthy()
    expect(metaByProp('og:url')).toBe(`${CANONICAL_ORIGIN}/`)
    expect(metaByProp('og:image')).toBe(`${CANONICAL_ORIGIN}/og-image.png`)
    expect(metaByProp('og:image:type')).toBe('image/png')
    expect(metaByProp('og:image:width')).toBe('1200')
    expect(metaByProp('og:image:height')).toBe('630')
    expect(metaByProp('og:image:alt')).toBeTruthy()

    expect(metaByName('twitter:card')).toBe('summary_large_image')
    expect(metaByName('twitter:title')).toContain('Zero VTES')
    expect(metaByName('twitter:description')).toBeTruthy()
    expect(metaByName('twitter:image')).toBe(`${CANONICAL_ORIGIN}/og-image.png`)
    expect(metaByName('twitter:image:alt')).toBeTruthy()

    // Every site-local link/meta asset referenced by index.html must exist in web/dist/.
    const referencedUrls = [
      ...links.map((l) => l.href).filter((v): v is string => Boolean(v)),
      metaByProp('og:image'),
      metaByName('twitter:image'),
    ].filter((v): v is string => Boolean(v))

    for (const url of referencedUrls) {
      const rel = resolveSiteAsset(url)
      if (rel) {
        expect(existsSync(distPath(rel)), `referenced asset missing: web/dist/${rel}`).toBe(true)
      }
    }

    const ldMatch = html.match(/<script\s+type="application\/ld\+json">([\s\S]*?)<\/script>/)
    expect(ldMatch, 'missing JSON-LD script block').toBeTruthy()
    const ld = JSON.parse(ldMatch![1]!) as Record<string, unknown>
    expect(ld['@context']).toBe('https://schema.org')
    expect(ld['@type']).toBe('WebApplication')
    expect(ld.name).toBe('Zero VTES')
    expect(ld.url).toBe(`${CANONICAL_ORIGIN}/`)
    expect(ld.image).toBe(`${CANONICAL_ORIGIN}/og-image.png`)
    expect(String(ld.creditText)).toContain('Paradox Interactive AB')
    expect(String(ld.creditText)).toContain('Dark Pack Agreement')
    const ldImageRel = resolveSiteAsset(String(ld.image))
    expect(ldImageRel).toBe('og-image.png')
    expect(existsSync(distPath(ldImageRel!))).toBe(true)
  })

  it('verifies every brand icon and og-image.png format and dimensions in web/dist/', () => {
    const svg = readDistText('favicon.svg')
    expect(svg).toContain('<svg')
    expect(svg).toContain('viewBox="0 0 512 512"')
    expect(svg).not.toContain('<script')

    const icoSizes = readIcoSizes(readDistBytes('favicon.ico'))
    expect(icoSizes).toEqual(
      expect.arrayContaining([
        { width: 16, height: 16 },
        { width: 32, height: 32 },
        { width: 48, height: 48 },
      ]),
    )

    expect(readPngDimensions(readDistBytes('apple-touch-icon.png'))).toEqual({
      width: 180,
      height: 180,
    })
    expect(readPngDimensions(readDistBytes('icon-192.png'))).toEqual({ width: 192, height: 192 })
    expect(readPngDimensions(readDistBytes('icon-512.png'))).toEqual({ width: 512, height: 512 })
    expect(readPngDimensions(readDistBytes('og-image.png'))).toEqual({ width: 1200, height: 630 })
  })

  it('verifies site.webmanifest is valid JSON and all declared icons match PNG dimensions', () => {
    const manifest = JSON.parse(readDistText('site.webmanifest')) as {
      name: string
      short_name: string
      start_url: string
      display: string
      background_color: string
      theme_color: string
      icons: Array<{ src: string; sizes: string; type: string }>
    }

    expect(manifest.name).toBe('Zero VTES')
    expect(manifest.short_name).toBe('Zero VTES')
    expect(manifest.start_url).toBe('/')
    expect(manifest.display).toBe('standalone')
    expect(manifest.background_color).toBe('#0a090a')
    expect(manifest.theme_color).toBe('#0a090a')
    expect(manifest.icons.length).toBeGreaterThanOrEqual(2)

    for (const icon of manifest.icons) {
      const rel = resolveSiteAsset(icon.src)
      expect(rel, `manifest icon must be site-local: ${icon.src}`).toBeTruthy()
      const [wStr, hStr] = icon.sizes.split('x')
      const expected = { width: Number(wStr), height: Number(hStr) }
      expect(readPngDimensions(readDistBytes(rel!))).toEqual(expected)
      expect(icon.type).toBe('image/png')
    }
  })

  it('verifies robots.txt, sitemap.xml, and llms.txt discovery files in web/dist/', () => {
    const robots = readDistText('robots.txt')
    expect(robots).toContain('User-agent: *')
    expect(robots).toContain('Allow: /')
    const sitemapLine = robots
      .split(/\r?\n/)
      .find((line) => line.startsWith('Sitemap:'))
    expect(sitemapLine).toBe(`Sitemap: ${CANONICAL_ORIGIN}/sitemap.xml`)
    expect(existsSync(distPath('sitemap.xml'))).toBe(true)

    const sitemap = readDistText('sitemap.xml')
    expect(sitemap).toContain('<?xml version="1.0" encoding="UTF-8"?>')
    expect(sitemap).toContain('<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">')
    expect(sitemap).toContain(`<loc>${CANONICAL_ORIGIN}/</loc>`)

    const llms = readDistText('llms.txt')
    expect(llms.startsWith('# Zero VTES\n')).toBe(true)
    expect(llms).toContain(`${CANONICAL_ORIGIN}/`)
    expect(llms).toContain('https://engine.krcg.org')
    expect(llms).toContain('Paradox Interactive AB')
    expect(llms).toContain('Dark Pack Agreement')
    expect(llms).toContain('recorded anonymously for two years')
  })
})
