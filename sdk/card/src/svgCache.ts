export interface ParsedSvg {
  viewBox: string
  inner: string
}

const svgCache = new Map<string, ParsedSvg>()
const inFlight = new Map<string, Promise<ParsedSvg | null>>()

/** Tightened viewBox stripping the 11.4% outer margin from KRCG `-10 0 1010 1000` SVGs. */
export const TIGHT_SQUARE_VIEWBOX = '84 86 832 832'
export const POWER_SQUARE_VIEWBOX = '52 50 896 896'
export const ADV_VIEWBOX = '190 -15 620 990'
const DEFAULT_KRCG_VIEWBOX = '-10 0 1010 1000'

export type TightenMode = boolean | 'power' | 'adv'

export function extractSvgMarkup(
  raw: string,
  tightenSquare: TightenMode,
): ParsedSvg | null {
  const vbMatch = raw.match(/viewBox="([^"]+)"/i)
  const openEnd = raw.indexOf('>', raw.search(/<svg\b/i))
  const closeStart = raw.lastIndexOf('</svg>')
  if (openEnd === -1 || closeStart === -1 || closeStart <= openEnd) return null
  const inner = raw.slice(openEnd + 1, closeStart).trim()
  const originalVb = vbMatch?.[1] ?? DEFAULT_KRCG_VIEWBOX
  let viewBox = originalVb
  if (originalVb.trim() === DEFAULT_KRCG_VIEWBOX) {
    if (tightenSquare === 'power') viewBox = POWER_SQUARE_VIEWBOX
    else if (tightenSquare === 'adv') viewBox = ADV_VIEWBOX
    else if (tightenSquare) viewBox = TIGHT_SQUARE_VIEWBOX
  }
  return { viewBox, inner }
}

function cacheKey(url: string, tightenSquare: TightenMode): string {
  const prefix =
    tightenSquare === 'power'
      ? 'P'
      : tightenSquare === 'adv'
        ? 'A'
        : tightenSquare
          ? 'T'
          : 'F'
  return `${prefix}:${url}`
}

export async function fetchKrcgSvg(
  url: string,
  tightenSquare: TightenMode,
  fetchImpl: typeof fetch = globalThis.fetch,
): Promise<ParsedSvg | null> {
  const key = cacheKey(url, tightenSquare)
  const hit = svgCache.get(key)
  if (hit) return hit
  const pending = inFlight.get(key)
  if (pending) return pending

  const p = (async () => {
    try {
      const res = await fetchImpl(url)
      if (!res.ok) return null
      const text = await res.text()
      const parsed = extractSvgMarkup(text, tightenSquare)
      if (parsed) svgCache.set(key, parsed)
      return parsed
    } catch {
      return null
    } finally {
      inFlight.delete(key)
    }
  })()
  inFlight.set(key, p)
  return p
}

export function getCachedSvg(
  url: string,
  tightenSquare: TightenMode,
): ParsedSvg | null {
  return svgCache.get(cacheKey(url, tightenSquare)) ?? null
}

export function clearSvgCache(): void {
  svgCache.clear()
  inFlight.clear()
}
