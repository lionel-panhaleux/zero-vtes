import { en, type Messages } from './locales/en'
import { es } from './locales/es'
import { fr } from './locales/fr'
import { it } from './locales/it'
import { ptBR } from './locales/pt-BR'

export interface LocaleDefinition<Code extends string = string> {
  readonly code: Code
  readonly nativeName: string
  readonly shortLabel: string
  readonly messages: Messages
}

export const LOCALES = [
  {
    code: 'en',
    nativeName: 'English',
    shortLabel: 'EN',
    messages: en,
  },
  {
    code: 'fr',
    nativeName: 'Français',
    shortLabel: 'FR',
    messages: fr,
  },
  {
    code: 'es',
    nativeName: 'Español',
    shortLabel: 'ES',
    messages: es,
  },
  {
    code: 'pt-BR',
    nativeName: 'Português (BR)',
    shortLabel: 'PT',
    messages: ptBR,
  },
  {
    code: 'it',
    nativeName: 'Italiano',
    shortLabel: 'IT',
    messages: it,
  },
] as const satisfies readonly LocaleDefinition[]

export type LocaleCode = (typeof LOCALES)[number]['code']
export const DEFAULT_LOCALE: LocaleCode = 'en'

export const LOCALE_BY_CODE: Readonly<Record<LocaleCode, LocaleDefinition<LocaleCode>>> =
  Object.fromEntries(LOCALES.map((entry) => [entry.code, entry])) as Record<
    LocaleCode,
    LocaleDefinition<LocaleCode>
  >

export function normalizeLocaleTag(tag: string | null | undefined): string | null {
  if (!tag) return null
  const normalized = tag.trim().replace(/_/g, '-').toLowerCase()
  return normalized.length > 0 ? normalized : null
}

export function resolveLocaleTag<T extends string>(
  raw: string | null | undefined,
  supported: readonly T[],
): T | null {
  const norm = normalizeLocaleTag(raw)
  if (!norm) return null
  for (const code of supported) {
    if (normalizeLocaleTag(code) === norm) return code
  }
  const base = norm.split('-')[0] ?? norm
  for (const code of supported) {
    const cand = normalizeLocaleTag(code)
    if (cand && (cand === base || cand.split('-')[0] === base)) {
      return code
    }
  }
  return null
}

export function detectBrowserLocale<T extends string>(
  languages: readonly string[] | null | undefined,
  supported: readonly T[],
  fallback: T,
): T {
  if (languages) {
    for (const tag of languages) {
      const matched = resolveLocaleTag(tag, supported)
      if (matched) return matched
    }
  }
  return fallback
}
