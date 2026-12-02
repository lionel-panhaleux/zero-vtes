import type { CatalogDeck, DeckList } from '@krcg/zvtes-client'
import { KRCG_API_URL } from '../config'
import { getCard } from '../cards/catalog'

export type DeckProvider = 'vdb' | 'amaranth' | 'vtesdecks'

export interface SavedDeckLink {
  id: string
  url: string
  provider: DeckProvider
  name: string
  lastRefreshedAt: number
  cryptCount: number
  libraryCount: number
  list?: DeckList
}

export type BotSupertype = 'Any' | 'Bleed' | 'Wall' | 'Rush' | 'Politics' | 'Toolbox'

export const BOT_SUPERTYPES: readonly BotSupertype[] = [
  'Any',
  'Bleed',
  'Wall',
  'Rush',
  'Politics',
  'Toolbox',
]

const STORAGE_KEY = 'zvtes_saved_deck_links_v1'

export function detectDeckProvider(rawUrl: string): DeckProvider | null {
  try {
    const u = new URL(rawUrl.trim())
    const host = u.hostname.toLowerCase()
    if (host === 'vdb.im' || host.endsWith('.vdb.im')) return 'vdb'
    if (host.includes('amaranth.vtes.co.nz')) return 'amaranth'
    if (host === 'vtesdecks.com' || host.endsWith('.vtesdecks.com')) return 'vtesdecks'
    return null
  } catch {
    return null
  }
}

interface KrcgDeckCard {
  id: number
  count: number
  kind?: string
}

interface KrcgDeckResponse {
  name?: string
  cards?: KrcgDeckCard[]
}

/**
 * Fetches a live decklist from VDB, Amaranth, or VTES Decks through `api.krcg.org`
 * so saved links stay auto-refreshed before every game (`docs/web-ui.md` §6).
 */
export async function fetchDeckFromLink(
  rawUrl: string,
  fetchImpl: typeof fetch = globalThis.fetch,
): Promise<{
  provider: DeckProvider
  name: string
  list: DeckList
  cryptCount: number
  libraryCount: number
}> {
  const url = rawUrl.trim()
  const provider = detectDeckProvider(url)
  if (!provider) {
    throw new Error('Unsupported deck URL. Use a link from vdb.im, amaranth.vtes.co.nz, or vtesdecks.com.')
  }

  const res = await fetchImpl(`${KRCG_API_URL}/${provider}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ url }),
  })
  if (!res.ok) {
    const body = await res.text().catch(() => '')
    throw new Error(`Could not load deck from ${provider} (${res.status})${body ? `: ${body.slice(0, 120)}` : ''}`)
  }

  const data = (await res.json()) as KrcgDeckResponse
  const cards = data.cards ?? []
  if (cards.length === 0) {
    throw new Error(`Deck at ${url} contained no cards.`)
  }

  const list: DeckList = {}
  let cryptCount = 0
  let libraryCount = 0
  for (const c of cards) {
    const key = String(c.id)
    list[key] = (list[key] ?? 0) + c.count
    if (c.kind === 'Crypt' || c.id >= 200000) {
      cryptCount += c.count
    } else {
      libraryCount += c.count
    }
  }

  return {
    provider,
    name: data.name?.trim() || `${provider.toUpperCase()} Deck`,
    list,
    cryptCount,
    libraryCount,
  }
}

export function loadSavedLinks(): SavedDeckLink[] {
  if (typeof localStorage === 'undefined') return []
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw) as SavedDeckLink[]
    return Array.isArray(parsed) ? parsed : []
  } catch {
    return []
  }
}

export function persistSavedLinks(links: SavedDeckLink[]): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(links.slice(0, 30)))
  } catch {
    // Ignore storage quota errors.
  }
}

/**
 * Classifies a catalog deck into a VTES strategic supertype (`Bleed`, `Wall`,
 * `Rush`, `Politics`, `Toolbox`) using its library card composition from `vtes.json`.
 */
export function classifyDeckSupertype(list: DeckList): Exclude<BotSupertype, 'Any'> {
  let totalLib = 0
  let political = 0
  let reaction = 0
  let combat = 0
  let bleedMods = 0
  let rushCards = 0

  for (const [idStr, count] of Object.entries(list)) {
    const id = Number(idStr)
    if (!Number.isFinite(id) || id >= 200000) continue
    totalLib += count
    const card = getCard(id)
    if (!card) continue
    const types = card.types
    const text = card.text.toLowerCase()
    if (types.includes('Political Action')) political += count
    if (types.includes('Reaction')) reaction += count
    if (types.includes('Combat')) combat += count
    if (text.includes('+1 bleed') || text.includes('+2 bleed') || text.includes('+3 bleed') || text.includes('bleed with +')) {
      bleedMods += count
    }
    if (text.includes('enter combat with') || text.includes('directed action') && text.includes('combat')) {
      rushCards += count
    }
  }

  if (totalLib === 0) return 'Toolbox'
  const polRatio = political / totalLib
  const reactRatio = reaction / totalLib
  const combatRatio = combat / totalLib
  const bleedRatio = bleedMods / totalLib
  const rushRatio = rushCards / totalLib

  if (polRatio >= 0.12) return 'Politics'
  if (rushRatio >= 0.08 || (combatRatio >= 0.30 && reactRatio < 0.22)) return 'Rush'
  if (reactRatio >= 0.28) return 'Wall'
  if (bleedRatio >= 0.14) return 'Bleed'
  return 'Toolbox'
}

export function pickDeckForSupertype(
  supertype: BotSupertype,
  decks: readonly CatalogDeck[],
  excludeNames: ReadonlySet<string>,
): CatalogDeck | null {
  if (supertype === 'Any') return null
  const pool = decks.filter(
    (d) =>
      d.kind !== 'starter' &&
      !excludeNames.has(d.name) &&
      classifyDeckSupertype(d.list) === supertype,
  )
  if (pool.length === 0) return null
  return pool[Math.floor(Math.random() * pool.length)]!
}
