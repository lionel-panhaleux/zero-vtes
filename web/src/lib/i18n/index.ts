import { cardDisplayName, getCard, getLocalizedCard } from '@krcg/vtes-card/core'
import {
  DEFAULT_LOCALE,
  LOCALE_BY_CODE,
  LOCALES,
  detectBrowserLocale,
  normalizeLocaleTag,
  resolveLocaleTag,
  type LocaleCode,
  type LocaleDefinition,
} from './catalog'
import { en, type MessageKey, type Messages } from './locales/en'
import { es } from './locales/es'
import { fr } from './locales/fr'
import { it } from './locales/it'
import { ptBR } from './locales/pt-BR'
import {
  LOCALE_STORAGE_KEY,
  createLocaleStore,
  getLocale,
  resetLocaleOverride,
  setLocale,
  syncDocumentLang,
  type DocumentLangTarget,
  type LocaleStorageLike,
  type LocaleStore,
  type LocaleStoreOptions,
} from './store.svelte'

export * from './enums'

export {
  DEFAULT_LOCALE,
  LOCALE_BY_CODE,
  LOCALE_STORAGE_KEY,
  LOCALES,
  createLocaleStore,
  detectBrowserLocale,
  en,
  es,
  fr,
  getLocale,
  it,
  normalizeLocaleTag,
  ptBR,
  resetLocaleOverride,
  resolveLocaleTag,
  setLocale,
  syncDocumentLang,
  type DocumentLangTarget,
  type LocaleCode,
  type LocaleDefinition,
  type LocaleStorageLike,
  type LocaleStore,
  type LocaleStoreOptions,
  type MessageKey,
  type Messages,
}

export type TranslationParams = Record<string, string | number>

export type PluralBaseKey = {
  [K in MessageKey]: K extends `${infer Base}.one`
    ? `${Base}.other` extends MessageKey
      ? Base
      : never
    : never
}[MessageKey]

const PLACEHOLDER_RE = /\{([a-zA-Z0-9_]+)\}/g

export function extractPlaceholders(template: string): string[] {
  const seen = new Set<string>()
  for (const match of template.matchAll(PLACEHOLDER_RE)) {
    const name = match[1]
    if (name) seen.add(name)
  }
  return Array.from(seen).sort()
}

export function interpolate(template: string, params?: TranslationParams): string {
  if (!params) return template
  return template.replace(PLACEHOLDER_RE, (full, key: string) => {
    const value = params[key]
    return value !== undefined ? String(value) : full
  })
}

const cardinalRulesCache = new Map<string, Intl.PluralRules>()
const ordinalRulesCache = new Map<string, Intl.PluralRules>()

function getPluralRules(locale: string, type: 'cardinal' | 'ordinal'): Intl.PluralRules {
  const cache = type === 'cardinal' ? cardinalRulesCache : ordinalRulesCache
  let rules = cache.get(locale)
  if (!rules) {
    rules = new Intl.PluralRules(locale, { type })
    cache.set(locale, rules)
  }
  return rules
}

export function selectPluralCategory(locale: string, count: number): 'one' | 'other' {
  const cat = getPluralRules(locale, 'cardinal').select(Math.abs(count))
  return cat === 'one' ? 'one' : 'other'
}

export function rawTemplate(
  key: MessageKey,
  locale: LocaleCode = getLocale(),
): string {
  const catalog = LOCALE_BY_CODE[locale]?.messages ?? en
  return catalog[key] ?? en[key]
}

export function t(
  key: MessageKey,
  params?: TranslationParams,
  locale: LocaleCode = getLocale(),
): string {
  return interpolate(rawTemplate(key, locale), params)
}

export function tp(
  baseKey: PluralBaseKey,
  count: number,
  params?: TranslationParams,
  locale: LocaleCode = getLocale(),
): string {
  const cat = selectPluralCategory(locale, count)
  const key = `${baseKey}.${cat}` as MessageKey
  return t(key, { n: Math.abs(count), ...params }, locale)
}

export function formatOrdinal(n: number, locale: LocaleCode = getLocale()): string {
  const cat = getPluralRules(locale, 'ordinal').select(n)
  const key: MessageKey =
    cat === 'one'
      ? 'ordinal.one'
      : cat === 'two'
        ? 'ordinal.two'
        : cat === 'few'
          ? 'ordinal.few'
          : 'ordinal.other'
  return t(key, { n }, locale)
}

export function localizedCardName(
  id: number | null | undefined,
  fallback?: string,
  locale: LocaleCode = getLocale(),
): string {
  return cardDisplayName(id, fallback ?? (id != null ? `#${id}` : t('card.generic', undefined, locale)), locale)
}

export interface MinionNameLike {
  card: { id?: number | null; numbered?: number | null }
  name: string
}

export function localizedMinionName(minion: MinionNameLike, locale?: LocaleCode): string
export function localizedMinionName(
  cardId: number | null | undefined,
  fallbackName: string,
  numbered?: number | null,
  locale?: LocaleCode,
): string
export function localizedMinionName(
  minionOrCardId: MinionNameLike | number | null | undefined,
  fallbackOrLocale?: string,
  numbered?: number | null,
  locale?: LocaleCode,
): string {
  if (minionOrCardId != null && typeof minionOrCardId === 'object') {
    const loc = (fallbackOrLocale as LocaleCode | undefined) ?? getLocale()
    return localizedMinionName(
      minionOrCardId.card.id,
      minionOrCardId.name,
      minionOrCardId.card.numbered,
      loc,
    )
  }
  const loc = locale ?? getLocale()
  const fallbackName = fallbackOrLocale ?? ''
  const card = getCard(minionOrCardId)
  let base = fallbackName
  if (card) {
    const localized = getLocalizedCard(card, loc).name
    if (localized !== card.printed_name) {
      base = localized
    }
  }
  const suffix = numbered && numbered > 1 ? ` (${numbered})` : ''
  return `${base}${suffix}`
}
