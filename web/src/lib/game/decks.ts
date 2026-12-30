import type { BotPool, CatalogDeck, DeckList, TaughtDeck } from '@krcg/zvtes-client'
import { KRCG_API_URL } from '../config'
import { getCard, getLocalizedCard, type KrcgCard } from '@krcg/vtes-card/core'
import { getLocale, t, type LocaleCode, type MessageKey } from '../i18n'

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

const BOT_SUPERTYPE_KEYS: Readonly<Record<BotSupertype, MessageKey>> = {
  Any: 'supertype.any',
  Bleed: 'supertype.bleed',
  Wall: 'supertype.wall',
  Rush: 'supertype.rush',
  Politics: 'supertype.politics',
  Toolbox: 'supertype.toolbox',
}

export function formatBotSupertype(
  supertype: BotSupertype,
  locale: LocaleCode = getLocale(),
): string {
  return t(BOT_SUPERTYPE_KEYS[supertype], undefined, locale)
}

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

export interface FetchedDeckLink {
  provider: DeckProvider
  name: string
  list: DeckList
  cryptCount: number
  libraryCount: number
}

export async function fetchDeckFromLink(
  rawUrl: string,
  fetchImpl: typeof fetch = globalThis.fetch,
): Promise<FetchedDeckLink> {
  const url = rawUrl.trim()
  const provider = detectDeckProvider(url)
  if (!provider) {
    throw new Error(t('deck.error.unsupportedUrl'))
  }

  const res = await fetchImpl(`${KRCG_API_URL}/${provider}`, {
    method: 'POST',
    cache: 'no-store',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ url }),
  })
  if (!res.ok) {
    const body = await res.text().catch(() => '')
    const detail = body.slice(0, 120)
    throw new Error(
      detail
        ? t('deck.error.loadFailedDetail', { provider, status: res.status, detail })
        : t('deck.error.loadFailed', { provider, status: res.status }),
    )
  }

  const data = (await res.json()) as KrcgDeckResponse
  const cards = data.cards ?? []
  if (cards.length === 0) {
    throw new Error(t('deck.error.emptyDeck', { url }))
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
    name: data.name?.trim() || t('deck.defaultName', { provider: provider.toUpperCase() }),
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

function deckListsEqual(a: DeckList | undefined, b: DeckList | undefined): boolean {
  if (a === b) return true
  if (!a || !b) return false
  const keysA = Object.keys(a)
  const keysB = Object.keys(b)
  if (keysA.length !== keysB.length) return false
  for (const key of keysA) {
    if (!Object.prototype.hasOwnProperty.call(b, key) || a[key] !== b[key]) {
      return false
    }
  }
  return true
}

export function applyRefreshedDeckLink(
  links: readonly SavedDeckLink[],
  id: string,
  fetched: FetchedDeckLink,
  now: number = Date.now(),
): SavedDeckLink[] {
  return links.map((l) =>
    l.id === id
      ? {
          ...l,
          provider: fetched.provider,
          name: fetched.name,
          lastRefreshedAt: now,
          cryptCount: fetched.cryptCount,
          libraryCount: fetched.libraryCount,
          list: deckListsEqual(l.list, fetched.list) ? l.list : fetched.list,
        }
      : l,
  )
}

export type SavedLinkRefreshMode = 'auto' | 'manual'

export type SavedLinkRefreshResult =
  | { status: 'updated'; link: SavedDeckLink; fetched: FetchedDeckLink }
  | { status: 'invalid'; link: SavedDeckLink; fetched: FetchedDeckLink; error: Error }
  | { status: 'missing' }
  | { status: 'error'; error: Error }

export interface SavedLinkRefresherOptions {
  getLinks: () => readonly SavedDeckLink[]
  setLinks: (next: SavedDeckLink[]) => void
  persist?: (next: SavedDeckLink[]) => void
  fetchLink?: (url: string) => Promise<FetchedDeckLink>
  validateDeck?: (list: DeckList) => Promise<void>
  now?: () => number
  onRefreshingChange?: (refreshingIds: ReadonlySet<string>) => void
}

export interface SavedLinkRefresher {
  refresh(id: string, mode: SavedLinkRefreshMode): Promise<SavedLinkRefreshResult>
  isRefreshing(id: string): boolean
}

export function createSavedLinkRefresher(
  options: SavedLinkRefresherOptions,
): SavedLinkRefresher {
  const persist = options.persist ?? persistSavedLinks
  const fetchLink = options.fetchLink ?? ((url: string) => fetchDeckFromLink(url))
  const now = options.now ?? (() => Date.now())

  const inflight = new Map<string, Promise<FetchedDeckLink>>()
  const validating = new Map<string, number>()

  function notifyRefreshing(): void {
    if (!options.onRefreshingChange) return
    const ids = new Set<string>(inflight.keys())
    for (const id of validating.keys()) ids.add(id)
    options.onRefreshingChange(ids)
  }

  function runFetch(id: string, url: string): Promise<FetchedDeckLink> {
    const existing = inflight.get(id)
    if (existing) return existing

    let settled = false
    let promise: Promise<FetchedDeckLink> | undefined
    promise = (async () => {
      try {
        const fetched = await fetchLink(url)
        const current = options.getLinks()
        if (current.some((l) => l.id === id)) {
          const next = applyRefreshedDeckLink(current, id, fetched, now())
          options.setLinks(next)
          persist(next)
        }
        return fetched
      } finally {
        settled = true
        if (promise && inflight.get(id) === promise) {
          inflight.delete(id)
          notifyRefreshing()
        }
      }
    })()

    if (!settled) {
      inflight.set(id, promise)
      notifyRefreshing()
    }
    return promise
  }

  async function refresh(
    id: string,
    mode: SavedLinkRefreshMode,
  ): Promise<SavedLinkRefreshResult> {
    const link = options.getLinks().find((l) => l.id === id)
    if (!link) return { status: 'missing' }

    let fetched: FetchedDeckLink
    try {
      fetched = await runFetch(id, link.url)
    } catch (err) {
      return {
        status: 'error',
        error: err instanceof Error ? err : new Error(String(err)),
      }
    }

    const updated = options.getLinks().find((l) => l.id === id)
    if (!updated) return { status: 'missing' }

    if (mode === 'manual' && options.validateDeck) {
      validating.set(id, (validating.get(id) ?? 0) + 1)
      notifyRefreshing()
      try {
        await options.validateDeck(fetched.list)
      } catch (err) {
        const afterValidation = options.getLinks().find((l) => l.id === id)
        if (!afterValidation) return { status: 'missing' }
        return {
          status: 'invalid',
          link: afterValidation,
          fetched,
          error: err instanceof Error ? err : new Error(String(err)),
        }
      } finally {
        const remaining = (validating.get(id) ?? 1) - 1
        if (remaining <= 0) validating.delete(id)
        else validating.set(id, remaining)
        notifyRefreshing()
      }
      const afterValidation = options.getLinks().find((l) => l.id === id)
      if (!afterValidation) return { status: 'missing' }
      return { status: 'updated', link: afterValidation, fetched }
    }

    return { status: 'updated', link: updated, fetched }
  }

  function isRefreshing(id: string): boolean {
    return inflight.has(id) || validating.has(id)
  }

  return { refresh, isRefreshing }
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

/** Minimum served-bot VP share for a TWDA deck to enter bot deck pools. */
export const BOT_POOL_MIN_VP_SHARE = 0.15

/** Maximum served-bot VP share for a TWDA deck to appear in "Teach the Bot". */
export const TEACH_BOT_MAX_VP_SHARE = 0.10

export function filterTeachBotDecks(taught: readonly TaughtDeck[]): TaughtDeck[] {
  return taught.filter((d) => d.vp_share < TEACH_BOT_MAX_VP_SHARE)
}

export function pickDeckForSupertype(
  supertype: BotSupertype,
  decks: readonly CatalogDeck[],
  excludeNames: ReadonlySet<string>,
  options?: {
    taught?: readonly TaughtDeck[]
    pool?: BotPool
    classify?: (list: DeckList) => BotSupertype
  },
): CatalogDeck | null {
  if (supertype === 'Any') return null
  const botPool: BotPool = options?.pool ?? 'mix'
  const taught = options?.taught ?? []
  const classify = options?.classify ?? classifyDeckSupertype
  let eligible: readonly CatalogDeck[]
  if (taught.length > 0) {
    const mastered = new Set(
      taught.filter((d) => d.vp_share >= BOT_POOL_MIN_VP_SHARE).map((d) => d.name),
    )
    eligible = decks.filter((d) =>
      botPool === 'meta'
        ? d.kind === 'twda' && mastered.has(d.name)
        : d.kind === 'precon' || (d.kind === 'twda' && mastered.has(d.name)),
    )
  } else {
    eligible = decks.filter((d) =>
      botPool === 'meta' ? d.kind === 'twda' : d.kind !== 'starter',
    )
  }
  const pool = eligible.filter(
    (d) => !excludeNames.has(d.name) && classify(d.list) === supertype,
  )
  if (pool.length === 0) return null
  return pool[Math.floor(Math.random() * pool.length)]!
}

export const LIBRARY_TYPE_ORDER: readonly string[] = [
  'Master',
  'Conviction',
  'Action',
  'Political Action',
  'Ally',
  'Equipment',
  'Retainer',
  'Power',
  'Action Modifier',
  'Reaction',
  'Combat',
  'Event',
]

export interface DeckPreviewCard {
  id: number
  count: number
  name: string
  capacity: number | null
}

export interface DeckLibraryGroup {
  type: string
  count: number
  cards: DeckPreviewCard[]
}

export interface DeckPreviewSummary {
  cryptCount: number
  libraryCount: number
  totalCount: number
  cryptAvgCap: number | null
  crypt: DeckPreviewCard[]
  libraryGroups: DeckLibraryGroup[]
}

function libraryTypeIndex(type: string): number {
  const idx = LIBRARY_TYPE_ORDER.indexOf(type)
  return idx >= 0 ? idx : LIBRARY_TYPE_ORDER.length
}

export function libraryTypeLabel(types: readonly string[]): string {
  if (types.length === 0) return 'Other'
  const unique = Array.from(new Set(types.filter((t) => t.length > 0)))
  if (unique.length === 0) return 'Other'
  unique.sort((a, b) => {
    const diff = libraryTypeIndex(a) - libraryTypeIndex(b)
    return diff !== 0 ? diff : a.localeCompare(b)
  })
  return unique.join(' / ')
}

export function compareLibraryTypeLabels(a: string, b: string): number {
  const partsA = a.split(' / ')
  const partsB = b.split(' / ')
  const primaryDiff = libraryTypeIndex(partsA[0]!) - libraryTypeIndex(partsB[0]!)
  if (primaryDiff !== 0) return primaryDiff
  if (partsA.length !== partsB.length) return partsA.length - partsB.length
  for (let i = 1; i < partsA.length; i++) {
    const diff = libraryTypeIndex(partsA[i]!) - libraryTypeIndex(partsB[i]!)
    if (diff !== 0) return diff
  }
  return a.localeCompare(b)
}

export function buildDeckPreview(
  list: DeckList | null | undefined,
  lookup: (id: number) => KrcgCard | undefined = getCard,
  locale: LocaleCode = getLocale(),
): DeckPreviewSummary {
  if (!list) {
    return {
      cryptCount: 0,
      libraryCount: 0,
      totalCount: 0,
      cryptAvgCap: null,
      crypt: [],
      libraryGroups: [],
    }
  }

  const countsById = new Map<number, number>()
  for (const [idStr, rawCount] of Object.entries(list)) {
    const id = Number(idStr)
    if (!Number.isInteger(id) || id <= 0) continue
    if (!Number.isFinite(rawCount) || rawCount <= 0) continue
    const count = Math.floor(rawCount)
    if (count <= 0) continue
    countsById.set(id, (countsById.get(id) ?? 0) + count)
  }

  const crypt: DeckPreviewCard[] = []
  const groupMap = new Map<string, DeckLibraryGroup>()
  let cryptCount = 0
  let libraryCount = 0
  let capWeightedSum = 0
  let capWeightedCount = 0

  for (const [id, count] of countsById) {
    const card = lookup(id)
    const kind: 'Crypt' | 'Library' = card ? card.kind : id >= 200000 ? 'Crypt' : 'Library'
    const localizedName = card ? getLocalizedCard(card, locale).name : null
    const name =
      card && localizedName
        ? card.kind === 'Crypt' && card.suffix
          ? `${localizedName} (${card.suffix})`
          : localizedName
        : `#${id}`
    const entry: DeckPreviewCard = {
      id,
      count,
      name,
      capacity: card?.capacity ?? null,
    }

    if (kind === 'Crypt') {
      crypt.push(entry)
      cryptCount += count
      if (entry.capacity != null) {
        capWeightedSum += entry.capacity * count
        capWeightedCount += count
      }
    } else {
      libraryCount += count
      const type = libraryTypeLabel(card?.types ?? [])
      let group = groupMap.get(type)
      if (!group) {
        group = { type, count: 0, cards: [] }
        groupMap.set(type, group)
      }
      group.count += count
      group.cards.push(entry)
    }
  }

  crypt.sort((a, b) => {
    const capDiff = (b.capacity ?? -1) - (a.capacity ?? -1)
    if (capDiff !== 0) return capDiff
    const countDiff = b.count - a.count
    if (countDiff !== 0) return countDiff
    const nameDiff = a.name.localeCompare(b.name)
    return nameDiff !== 0 ? nameDiff : a.id - b.id
  })

  const libraryGroups = Array.from(groupMap.values())
  for (const group of libraryGroups) {
    group.cards.sort((a, b) => {
      const nameDiff = a.name.localeCompare(b.name)
      return nameDiff !== 0 ? nameDiff : a.id - b.id
    })
  }
  libraryGroups.sort((a, b) => compareLibraryTypeLabels(a.type, b.type))

  return {
    cryptCount,
    libraryCount,
    totalCount: cryptCount + libraryCount,
    cryptAvgCap: capWeightedCount > 0 ? capWeightedSum / capWeightedCount : null,
    crypt,
    libraryGroups,
  }
}

export function defaultPreviewCardId(summary: DeckPreviewSummary): number | null {
  return summary.crypt[0]?.id ?? summary.libraryGroups[0]?.cards[0]?.id ?? null
}

function summaryHasCard(summary: DeckPreviewSummary, cardId: number): boolean {
  if (summary.crypt.some((c) => c.id === cardId)) return true
  return summary.libraryGroups.some((g) => g.cards.some((c) => c.id === cardId))
}

export function resolveLoupeCardId(
  summary: DeckPreviewSummary,
  hoveredCardId: number | null,
  pinnedCardId: number | null,
): number | null {
  if (hoveredCardId != null && summaryHasCard(summary, hoveredCardId)) {
    return hoveredCardId
  }
  if (pinnedCardId != null && summaryHasCard(summary, pinnedCardId)) {
    return pinnedCardId
  }
  return defaultPreviewCardId(summary)
}

export function togglePinnedCardId(
  pinnedCardId: number | null,
  cardId: number,
): number | null {
  return pinnedCardId === cardId ? null : cardId
}

const V5_BEGINNER_PREFERRED_NAMES: readonly string[] = [
  'Ventrue (Fifth Edition)',
  'Malkavian (Fifth Edition)',
  'Toreador (Fifth Edition)',
  'Tremere (Fifth Edition)',
  'Nosferatu (Fifth Edition)',
]

export interface V5BeginnerPreset {
  seatCount: 4 | 5
  humanDeck: CatalogDeck
  botDecks: CatalogDeck[]
}

export function buildV5BeginnerPreset(
  catalogDecks: readonly CatalogDeck[],
  seatCount: 4 | 5 = 4,
): V5BeginnerPreset | null {
  const precons = catalogDecks.filter((d) => d.kind === 'precon')
  if (precons.length === 0) return null

  const picked: CatalogDeck[] = []
  const used = new Set<string>()
  const addIfAvailable = (deck: CatalogDeck | undefined): void => {
    if (!deck || used.has(deck.name)) return
    used.add(deck.name)
    picked.push(deck)
  }

  for (const name of V5_BEGINNER_PREFERRED_NAMES) {
    if (picked.length >= seatCount) break
    addIfAvailable(precons.find((d) => d.name === name))
  }
  for (const deck of precons) {
    if (picked.length >= seatCount) break
    if (deck.name.includes('Fifth Edition')) addIfAvailable(deck)
  }
  for (const deck of precons) {
    if (picked.length >= seatCount) break
    addIfAvailable(deck)
  }

  const humanDeck = picked[0]
  if (!humanDeck) return null
  const botDecks: CatalogDeck[] = []
  for (let i = 1; i < seatCount; i++) {
    botDecks.push(picked[i] ?? precons[i % precons.length]!)
  }
  return { seatCount, humanDeck, botDecks }
}

export const SEAT_COUNT_PREF_KEY = 'zvtes.web.seatCount'

export function loadSeatCountPref(): 4 | 5 {
  if (typeof localStorage === 'undefined') return 5
  try {
    return localStorage.getItem(SEAT_COUNT_PREF_KEY) === '4' ? 4 : 5
  } catch {
    return 5
  }
}

export function saveSeatCountPref(next: 4 | 5): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(SEAT_COUNT_PREF_KEY, String(next))
  } catch {
    // Storage unavailable (private mode or quota); ignore.
  }
}
