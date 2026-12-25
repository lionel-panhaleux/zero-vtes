import { DEFAULT_CARD_ASSETS } from './assets'

export interface KrcgCost {
  type: 'Blood' | 'Pool' | 'Conviction'
  value: number | 'X'
}

export interface KrcgDisciplineReq {
  type: 'Mono' | 'Combo' | 'Choice'
  disciplines: string[]
}

export interface KrcgCardI18n {
  name?: string
  text?: string
}

export interface KrcgRulingReference {
  text: string
  label: string
  url?: string
}

export interface KrcgRuling {
  text: string
  group?: string
  reminder?: boolean
  references?: KrcgRulingReference[]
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
  i18n?: Record<string, KrcgCardI18n>
  rulings?: KrcgRuling[]
}

export interface CardCatalog {
  byId: Map<number, KrcgCard>
  byName: Map<string, KrcgCard>
  all: KrcgCard[]
  library: KrcgCard[]
  crypt: KrcgCard[]
}

export type CardDetail = 'auto' | 'miniature' | 'full'

export interface CardDiscipline {
  code: string
  superior: boolean
  gained?: boolean
  upgraded?: boolean
}

export interface EffectiveDiscipline {
  code: string
  superior: boolean
  gained: boolean
  upgraded: boolean
}

export interface LoadCatalogOptions {
  url?: string
  fetch?: typeof fetch
  useCache?: boolean
}

const DB_NAME = 'krcg_vtes_card_cache'
const STORE_NAME = 'krcg'
const CACHE_TTL_MS = 24 * 60 * 60 * 1000

const catalogsByUrl = new Map<string, CardCatalog>()
const inFlightByUrl = new Map<string, Promise<CardCatalog>>()
let defaultCatalog: CardCatalog | null = null

function normalizeNameKey(raw: string): string {
  return raw
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
}

export function buildCardCatalog(cards: KrcgCard[]): CardCatalog {
  const byId = new Map<number, KrcgCard>()
  const byName = new Map<string, KrcgCard>()
  const library: KrcgCard[] = []
  const crypt: KrcgCard[] = []
  for (const c of cards) {
    byId.set(c.id, c)
    const baseKey = normalizeNameKey(c.printed_name)
    if (c.suffix) {
      byName.set(normalizeNameKey(`${c.printed_name} (${c.suffix})`), c)
      byName.set(normalizeNameKey(`${c.printed_name} ${c.suffix}`), c)
    }
    if (!byName.has(baseKey)) {
      byName.set(baseKey, c)
    }
    if (c.kind === 'Crypt') {
      crypt.push(c)
    } else {
      library.push(c)
    }
  }
  library.sort((a, b) => a.printed_name.localeCompare(b.printed_name))
  crypt.sort((a, b) => a.printed_name.localeCompare(b.printed_name))
  return { byId, byName, all: cards, library, crypt }
}

export function setCardCatalog(
  cards: KrcgCard[],
  url = DEFAULT_CARD_ASSETS.vtesJsonUrl,
): CardCatalog {
  const catalog = buildCardCatalog(cards)
  catalogsByUrl.set(url, catalog)
  defaultCatalog = catalog
  return catalog
}

export function clearCardCatalog(): void {
  catalogsByUrl.clear()
  inFlightByUrl.clear()
  defaultCatalog = null
}

export function getCachedCatalog(url?: string): CardCatalog | null {
  if (url) return catalogsByUrl.get(url) ?? null
  return defaultCatalog
}

export function getCard(
  id: number | null | undefined,
  catalog?: CardCatalog | null,
): KrcgCard | undefined {
  const cat = catalog ?? defaultCatalog
  if (id == null || !cat) return undefined
  return cat.byId.get(id)
}

export function findCardByName(
  name: string | null | undefined,
  catalog?: CardCatalog | null,
): KrcgCard | undefined {
  const cat = catalog ?? defaultCatalog
  if (!name || !cat) return undefined
  return cat.byName.get(normalizeNameKey(name))
}

function normalizeLangTag(lang: string | null | undefined): string | null {
  if (!lang) return null
  const normalized = lang.trim().replace(/_/g, '-').toLowerCase()
  return normalized || null
}

function nonEmpty(value: string | undefined): string | undefined {
  return typeof value === 'string' && value.trim().length > 0 ? value : undefined
}

function findI18nEntry(
  i18n: Record<string, KrcgCardI18n> | undefined,
  tag: string,
): KrcgCardI18n | undefined {
  if (!i18n) return undefined
  const direct = i18n[tag]
  if (direct) return direct
  for (const [key, entry] of Object.entries(i18n)) {
    if (normalizeLangTag(key) === tag) return entry
  }
  return undefined
}

export function resolvedCardTextLang(
  card: Pick<KrcgCard, 'i18n'>,
  lang?: string | null,
): string {
  const code = normalizeLangTag(lang)
  if (!code || code === 'en' || code.startsWith('en-')) return 'en'
  const exact = findI18nEntry(card.i18n, code)
  if (nonEmpty(exact?.text)) return code
  const short = code.split('-')[0] ?? code
  if (short !== code) {
    const base = findI18nEntry(card.i18n, short)
    if (nonEmpty(base?.text)) return short
  }
  return 'en'
}

export function getLocalizedCard(
  card: Pick<KrcgCard, 'printed_name' | 'text' | 'i18n'>,
  lang?: string | null,
): { name: string; text: string } {
  const code = normalizeLangTag(lang)
  if (!code || code === 'en' || code.startsWith('en-')) {
    return { name: card.printed_name, text: card.text }
  }
  const short = code.split('-')[0] ?? code
  const exact = findI18nEntry(card.i18n, code)
  const base = short !== code ? findI18nEntry(card.i18n, short) : undefined
  return {
    name: nonEmpty(exact?.name) ?? nonEmpty(base?.name) ?? card.printed_name,
    text: nonEmpty(exact?.text) ?? nonEmpty(base?.text) ?? card.text,
  }
}

export function cardDisplayName(
  id: number | null | undefined,
  fallback?: string,
  lang?: string | null,
  catalog?: CardCatalog | null,
): string {
  const card = getCard(id, catalog)
  if (!card) return fallback ?? (id != null ? `#${id}` : 'Card')
  const { name } = getLocalizedCard(card, lang)
  if (card.kind === 'Crypt' && card.suffix) {
    return `${name} (${card.suffix})`
  }
  return name
}

/**
 * Crypt discipline display order: Inferior A–Z on top, Superior A–Z below.
 */
export function sortCryptDisciplines(
  disciplines: readonly string[] | undefined,
): Array<{ code: string; superior: boolean }> {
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

/**
 * Resolve displayed disciplines in VTES order (Inferior A–Z, then Superior A–Z),
 * flagging disciplines gained or upgraded beyond printed.
 */
export function resolveEffectiveDisciplines(
  printed: readonly string[] | undefined,
  live: readonly { discipline: string; superior: boolean }[] | null | undefined,
  contested = false,
): EffectiveDiscipline[] {
  if (!live || contested) {
    return sortCryptDisciplines(printed).map((d) => ({ ...d, gained: false, upgraded: false }))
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
    const printedLevel = printedLevels.get(code) ?? 0
    const gained = level > printedLevel
    const upgraded = printedLevel === 1 && level === 2
    const entry: EffectiveDiscipline = { code, superior: d.superior, gained, upgraded }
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

async function readStoredCatalog(cacheKey: string): Promise<StoredRecord | null> {
  const db = await openCacheDb()
  if (!db) return null
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, 'readonly')
      const req = tx.objectStore(STORE_NAME).get(cacheKey)
      req.onsuccess = () =>
        resolve((req.result as StoredRecord | undefined) ?? null)
      req.onerror = () => resolve(null)
    } catch {
      resolve(null)
    }
  })
}

async function writeStoredCatalog(
  cacheKey: string,
  cards: KrcgCard[],
): Promise<void> {
  const db = await openCacheDb()
  if (!db) return
  await new Promise<void>((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, 'readwrite')
      tx.objectStore(STORE_NAME).put({ savedAt: Date.now(), cards }, cacheKey)
      tx.oncomplete = () => resolve()
      tx.onerror = () => resolve()
    } catch {
      resolve()
    }
  })
}

function slimI18n(raw: unknown): Record<string, KrcgCardI18n> | undefined {
  if (!raw || typeof raw !== 'object') return undefined
  const out: Record<string, KrcgCardI18n> = {}
  let any = false
  for (const [lang, entry] of Object.entries(raw as Record<string, unknown>)) {
    if (!entry || typeof entry !== 'object') continue
    const key = normalizeLangTag(lang)
    if (!key) continue
    const rec = entry as Record<string, unknown>
    const name = typeof rec['name'] === 'string' ? nonEmpty(rec['name']) : undefined
    const text = typeof rec['text'] === 'string' ? nonEmpty(rec['text']) : undefined
    if (name || text) {
      out[key] = { name, text }
      any = true
    }
  }
  return any ? out : undefined
}

function slimRulings(raw: unknown): KrcgRuling[] | undefined {
  if (!Array.isArray(raw) || raw.length === 0) return undefined
  const out: KrcgRuling[] = []
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue
    const rec = item as Record<string, unknown>
    const text = typeof rec['text'] === 'string' ? nonEmpty(rec['text']) : undefined
    if (!text) continue
    const entry: KrcgRuling = { text }
    if (typeof rec['group'] === 'string') {
      const group = nonEmpty(rec['group'])
      if (group) entry.group = group
    }
    if (rec['reminder'] === true) {
      entry.reminder = true
    }
    if (Array.isArray(rec['references']) && rec['references'].length > 0) {
      const refs: KrcgRulingReference[] = []
      for (const r of rec['references']) {
        if (!r || typeof r !== 'object') continue
        const rr = r as Record<string, unknown>
        const refText = typeof rr['text'] === 'string' ? nonEmpty(rr['text']) : undefined
        const label = typeof rr['label'] === 'string' ? nonEmpty(rr['label']) : undefined
        if (!refText && !label) continue
        const url =
          typeof rr['url'] === 'string' && /^https?:\/\//i.test(rr['url'])
            ? rr['url']
            : undefined
        refs.push({
          text: refText ?? `[${label!}]`,
          label: label ?? refText!.replace(/^\[|\]$/g, ''),
          ...(url ? { url } : {}),
        })
      }
      if (refs.length > 0) entry.references = refs
    }
    out.push(entry)
  }
  return out.length > 0 ? out : undefined
}

export function slimCard(raw: Record<string, unknown>): KrcgCard {
  const rulings = slimRulings(raw['rulings'])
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
    clan_requirement:
      (raw['clan_requirement'] as string[] | undefined) ?? undefined,
    path_requirement:
      (raw['path_requirement'] as string[] | undefined) ?? undefined,
    discipline_requirement:
      (raw['discipline_requirement'] as KrcgDisciplineReq | null) ?? null,
    artists: (raw['artists'] as string[] | undefined) ?? undefined,
    i18n: slimI18n(raw['i18n']),
    ...(rulings ? { rulings } : {}),
  }
}

export async function loadCardCatalog(
  options?: LoadCatalogOptions | typeof fetch,
): Promise<CardCatalog> {
  const opts: LoadCatalogOptions =
    typeof options === 'function' ? { fetch: options } : (options ?? {})
  const url = opts.url || DEFAULT_CARD_ASSETS.vtesJsonUrl
  const fetchImpl = opts.fetch ?? globalThis.fetch
  const useCache = opts.useCache ?? true

  const existing = catalogsByUrl.get(url)
  if (existing) return existing
  const pending = inFlightByUrl.get(url)
  if (pending) return pending

  const cacheKey = `v5-r1:${url}`
  const loadPromise = (async () => {
    if (useCache) {
      const cached = await readStoredCatalog(cacheKey)
      if (cached && cached.cards.length > 3500) {
        const cat = setCardCatalog(cached.cards, url)
        if (Date.now() - cached.savedAt > CACHE_TTL_MS) {
          void fetchAndStoreCatalog(url, cacheKey, fetchImpl, useCache)
        }
        return cat
      }
    }
    return fetchAndStoreCatalog(url, cacheKey, fetchImpl, useCache)
  })()

  inFlightByUrl.set(url, loadPromise)
  try {
    return await loadPromise
  } finally {
    inFlightByUrl.delete(url)
  }
}

async function fetchAndStoreCatalog(
  url: string,
  cacheKey: string,
  fetchImpl: typeof fetch,
  useCache: boolean,
): Promise<CardCatalog> {
  const res = await fetchImpl(url)
  if (!res.ok) {
    throw new Error(`Failed to fetch KRCG vtes.json (${res.status})`)
  }
  const raw = (await res.json()) as Record<string, unknown>[]
  const slim = raw.map(slimCard)
  const catalog = setCardCatalog(slim, url)
  if (useCache) {
    void writeStoredCatalog(cacheKey, slim)
  }
  return catalog
}
