import { KRCG_STATIC_URL } from '../config'

export interface KrcgCost {
  type: 'Blood' | 'Pool' | 'Conviction'
  value: number | 'X'
}

export interface KrcgDisciplineReq {
  type: 'Mono' | 'Combo' | 'Choice'
  disciplines: string[]
}

export interface KrcgCard {
  id: number
  printed_name: string
  unicity_suffix?: string
  suffix?: string
  kind: 'Crypt' | 'Library'
  url: string
  types: string[]
  text: string
  clan?: string | null
  path?: string | null
  advanced?: boolean
  capacity?: number | null
  group?: string | null
  disciplines?: string[]
  title?: string | null
  cost?: KrcgCost | null
  burn_option?: boolean
  trifle?: boolean
  clan_requirement?: string[]
  path_requirement?: string[]
  discipline_requirement?: KrcgDisciplineReq | null
  artists?: string[]
}

export interface CardCatalog {
  byId: Map<number, KrcgCard>
  all: KrcgCard[]
  library: KrcgCard[]
  crypt: KrcgCard[]
}

const DB_NAME = 'zvtes_web_cache'
const STORE_NAME = 'krcg'
const CACHE_KEY = 'vtes_v5'
const CACHE_TTL_MS = 24 * 60 * 60 * 1000

let inMemoryCatalog: CardCatalog | null = null
let inFlightLoad: Promise<CardCatalog> | null = null

function buildCatalog(cards: KrcgCard[]): CardCatalog {
  const byId = new Map<number, KrcgCard>()
  const library: KrcgCard[] = []
  const crypt: KrcgCard[] = []
  for (const c of cards) {
    byId.set(c.id, c)
    if (c.kind === 'Crypt') {
      crypt.push(c)
    } else {
      library.push(c)
    }
  }
  library.sort((a, b) => a.printed_name.localeCompare(b.printed_name))
  crypt.sort((a, b) => a.printed_name.localeCompare(b.printed_name))
  return { byId, all: cards, library, crypt }
}

export function getCachedCatalog(): CardCatalog | null {
  return inMemoryCatalog
}

export function getCard(id: number | null | undefined): KrcgCard | undefined {
  if (id == null || !inMemoryCatalog) return undefined
  return inMemoryCatalog.byId.get(id)
}

export function cardDisplayName(id: number | null | undefined, fallback?: string): string {
  const card = getCard(id)
  if (!card) return fallback ?? (id != null ? `#${id}` : 'Card')
  if (card.kind === 'Crypt' && card.suffix) {
    return `${card.printed_name} (${card.suffix})`
  }
  return card.printed_name
}

/**
 * Crypt discipline display order (`docs/web-ui.md` §3):
 * Inferior A–Z on top, Superior A–Z below.
 */
export function sortCryptDisciplines(disciplines: readonly string[] | undefined): Array<{
  code: string
  superior: boolean
}> {
  if (!disciplines || disciplines.length === 0) return []
  const inf: string[] = []
  const sup: string[] = []
  for (const raw of disciplines) {
    if (!raw) continue
    const isSup = raw === raw.toUpperCase() && raw !== raw.toLowerCase()
    const code = raw.toLowerCase()
    if (isSup) {
      sup.push(code)
    } else {
      inf.push(code)
    }
  }
  inf.sort((a, b) => a.localeCompare(b))
  sup.sort((a, b) => a.localeCompare(b))
  return [
    ...inf.map((code) => ({ code, superior: false })),
    ...sup.map((code) => ({ code, superior: true })),
  ]
}

export interface EffectiveDiscipline {
  code: string
  superior: boolean
  gained: boolean
}

/**
 * Resolve a minion's displayed disciplines in VTES order (Inferior A–Z on top,
 * Superior A–Z below), flagging disciplines gained or upgraded beyond printed.
 */
export function resolveEffectiveDisciplines(
  printed: readonly string[] | undefined,
  live: readonly { discipline: string; superior: boolean }[] | null | undefined,
  contested = false,
): EffectiveDiscipline[] {
  if (!live || contested) {
    return sortCryptDisciplines(printed).map((d) => ({ ...d, gained: false }))
  }
  const printedLevels = new Map<string, number>()
  for (const raw of printed ?? []) {
    if (!raw) continue
    const isSup = raw === raw.toUpperCase() && raw !== raw.toLowerCase()
    const code = raw.toLowerCase()
    printedLevels.set(code, Math.max(printedLevels.get(code) ?? 0, isSup ? 2 : 1))
  }
  const inf: EffectiveDiscipline[] = []
  const sup: EffectiveDiscipline[] = []
  for (const d of live) {
    const code = d.discipline.toLowerCase()
    const level = d.superior ? 2 : 1
    const gained = level > (printedLevels.get(code) ?? 0)
    const entry: EffectiveDiscipline = { code, superior: d.superior, gained }
    if (d.superior) {
      sup.push(entry)
    } else {
      inf.push(entry)
    }
  }
  inf.sort((a, b) => a.code.localeCompare(b.code))
  sup.sort((a, b) => a.code.localeCompare(b.code))
  return [...inf, ...sup]
}

interface StoredRecord {
  savedAt: number
  cards: KrcgCard[]
}

function openCacheDb(): Promise<IDBDatabase | null> {
  if (typeof indexedDB === 'undefined') return Promise.resolve(null)
  return new Promise((resolve) => {
    try {
      const req = indexedDB.open(DB_NAME, 1)
      req.onupgradeneeded = () => {
        if (!req.result.objectStoreNames.contains(STORE_NAME)) {
          req.result.createObjectStore(STORE_NAME)
        }
      }
      req.onsuccess = () => resolve(req.result)
      req.onerror = () => resolve(null)
    } catch {
      resolve(null)
    }
  })
}

async function readStoredCatalog(): Promise<StoredRecord | null> {
  const db = await openCacheDb()
  if (!db) return null
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, 'readonly')
      const req = tx.objectStore(STORE_NAME).get(CACHE_KEY)
      req.onsuccess = () => resolve((req.result as StoredRecord | undefined) ?? null)
      req.onerror = () => resolve(null)
    } catch {
      resolve(null)
    }
  })
}

async function writeStoredCatalog(cards: KrcgCard[]): Promise<void> {
  const db = await openCacheDb()
  if (!db) return
  await new Promise<void>((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, 'readwrite')
      tx.objectStore(STORE_NAME).put({ savedAt: Date.now(), cards }, CACHE_KEY)
      tx.oncomplete = () => resolve()
      tx.onerror = () => resolve()
    } catch {
      resolve()
    }
  })
}

function slimCard(raw: Record<string, unknown>): KrcgCard {
  return {
    id: raw['id'] as number,
    printed_name: (raw['printed_name'] as string) ?? '',
    unicity_suffix: raw['unicity_suffix'] as string | undefined,
    suffix: raw['suffix'] as string | undefined,
    kind: (raw['kind'] as 'Crypt' | 'Library') ?? 'Library',
    url: (raw['url'] as string) ?? '',
    types: (raw['types'] as string[]) ?? [],
    text: (raw['text'] as string) ?? '',
    clan: (raw['clan'] as string | null) ?? null,
    path: (raw['path'] as string | null) ?? null,
    advanced: Boolean(raw['advanced']),
    capacity: (raw['capacity'] as number | null) ?? null,
    group: (raw['group'] as string | null) ?? null,
    disciplines: (raw['disciplines'] as string[] | undefined) ?? undefined,
    title: (raw['title'] as string | null) ?? null,
    cost: (raw['cost'] as KrcgCost | null) ?? null,
    burn_option: Boolean(raw['burn_option']),
    trifle: Boolean(raw['trifle']),
    clan_requirement: (raw['clan_requirement'] as string[] | undefined) ?? undefined,
    path_requirement: (raw['path_requirement'] as string[] | undefined) ?? undefined,
    discipline_requirement:
      (raw['discipline_requirement'] as KrcgDisciplineReq | null) ?? null,
    artists: (raw['artists'] as string[] | undefined) ?? undefined,
  }
}

export async function loadCardCatalog(
  fetchImpl: typeof fetch = globalThis.fetch,
): Promise<CardCatalog> {
  if (inMemoryCatalog) return inMemoryCatalog
  if (inFlightLoad) return inFlightLoad

  inFlightLoad = (async () => {
    const cached = await readStoredCatalog()
    if (cached && cached.cards.length > 3500) {
      inMemoryCatalog = buildCatalog(cached.cards)
      if (Date.now() - cached.savedAt > CACHE_TTL_MS) {
        // Refresh silently in background when stale.
        void fetchAndStoreCatalog(fetchImpl)
      }
      return inMemoryCatalog
    }
    return fetchAndStoreCatalog(fetchImpl)
  })()

  try {
    return await inFlightLoad
  } finally {
    inFlightLoad = null
  }
}

async function fetchAndStoreCatalog(
  fetchImpl: typeof fetch,
): Promise<CardCatalog> {
  const res = await fetchImpl(`${KRCG_STATIC_URL}/data/v5/vtes.json`)
  if (!res.ok) {
    throw new Error(`Failed to fetch KRCG vtes.json (${res.status})`)
  }
  const raw = (await res.json()) as Record<string, unknown>[]
  const slim = raw.map(slimCard)
  inMemoryCatalog = buildCatalog(slim)
  void writeStoredCatalog(slim)
  return inMemoryCatalog
}
