export interface ParsedSvg {
  viewBox: string
  inner: string
}

const svgCache = new Map<string, ParsedSvg>()
const inFlight = new Map<string, Promise<ParsedSvg | null>>()

/**
 * Tightened viewBox for square KRCG `inf` discipline and card-type SVGs
 * (`docs/web-ui.md` §3): strips the 11.4% outer margin from `-10 0 1010 1000`
 * while preserving the crisp white print border.
 */
export const TIGHT_SQUARE_VIEWBOX = '84 84 832 832'
const DEFAULT_KRCG_VIEWBOX = '-10 0 1010 1000'

export function extractSvgMarkup(raw: string, tightenSquare: boolean): ParsedSvg | null {
  const vbMatch = raw.match(/viewBox="([^"]+)"/i)
  const openEnd = raw.indexOf('>', raw.search(/<svg\b/i))
  const closeStart = raw.lastIndexOf('</svg>')
  if (openEnd === -1 || closeStart === -1 || closeStart <= openEnd) return null
  const inner = raw.slice(openEnd + 1, closeStart).trim()
  const originalVb = vbMatch?.[1] ?? DEFAULT_KRCG_VIEWBOX
  const viewBox =
    tightenSquare && originalVb.trim() === DEFAULT_KRCG_VIEWBOX
      ? TIGHT_SQUARE_VIEWBOX
      : originalVb
  return { viewBox, inner }
}

export async function fetchKrcgSvg(
  url: string,
  tightenSquare: boolean,
): Promise<ParsedSvg | null> {
  const key = `${tightenSquare ? 'T' : 'F'}:${url}`
  const hit = svgCache.get(key)
  if (hit) return hit
  const pending = inFlight.get(key)
  if (pending) return pending

  const p = (async () => {
    try {
      const res = await fetch(url)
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

export function getCachedSvg(url: string, tightenSquare: boolean): ParsedSvg | null {
  return svgCache.get(`${tightenSquare ? 'T' : 'F'}:${url}`) ?? null
}
