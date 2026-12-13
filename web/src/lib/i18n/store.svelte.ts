import {
  DEFAULT_LOCALE,
  LOCALES,
  detectBrowserLocale,
  resolveLocaleTag,
  type LocaleCode,
} from './catalog'

export const LOCALE_STORAGE_KEY = 'zvtes.web.locale'

export interface LocaleStorageLike {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
  removeItem?(key: string): void
}

export interface DocumentLangTarget {
  documentElement?: { lang: string } | null
}

export interface LocaleStoreOptions<T extends string> {
  supported: readonly T[]
  fallback: T
  storage?: LocaleStorageLike | null
  languages?: () => readonly string[]
  document?: DocumentLangTarget | null
}

export interface LocaleStore<T extends string> {
  readonly locale: T
  setLocale(next: T, opts?: { persist?: boolean }): void
  resetOverride(): T
}

function defaultStorage(): LocaleStorageLike | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null
  } catch {
    return null
  }
}

function defaultBrowserLanguages(): readonly string[] {
  if (typeof navigator === 'undefined') return []
  if (Array.isArray(navigator.languages) && navigator.languages.length > 0) {
    return navigator.languages
  }
  return navigator.language ? [navigator.language] : []
}

function defaultDocument(): DocumentLangTarget | null {
  return typeof document !== 'undefined' ? document : null
}

export function syncDocumentLang(
  code: string,
  doc: DocumentLangTarget | null | undefined = defaultDocument(),
): void {
  if (doc?.documentElement) {
    doc.documentElement.lang = code
  }
}

function readStoredLocale<T extends string>(
  storage: LocaleStorageLike | null,
  supported: readonly T[],
): T | null {
  if (!storage) return null
  try {
    return resolveLocaleTag(storage.getItem(LOCALE_STORAGE_KEY), supported)
  } catch {
    return null
  }
}

function writeStoredLocale(storage: LocaleStorageLike | null, code: string): void {
  if (!storage) return
  try {
    storage.setItem(LOCALE_STORAGE_KEY, code)
  } catch {
    // Ignore storage quota or private-mode errors.
  }
}

function clearStoredLocale(storage: LocaleStorageLike | null): void {
  if (!storage) return
  try {
    storage.removeItem?.(LOCALE_STORAGE_KEY)
  } catch {
    // Ignore storage errors.
  }
}

export function createLocaleStore<T extends string>(
  options: LocaleStoreOptions<T>,
): LocaleStore<T> {
  const storage = options.storage !== undefined ? options.storage : defaultStorage()
  const getLanguages = options.languages ?? defaultBrowserLanguages
  const doc = options.document !== undefined ? options.document : defaultDocument()

  const initial =
    readStoredLocale(storage, options.supported) ??
    detectBrowserLocale(getLanguages(), options.supported, options.fallback)

  let current = $state<T>(initial)
  syncDocumentLang(initial, doc)

  return {
    get locale(): T {
      return current
    },
    setLocale(next: T, opts?: { persist?: boolean }): void {
      const resolved = resolveLocaleTag(next, options.supported)
      if (!resolved) return
      current = resolved
      if (opts?.persist !== false) {
        writeStoredLocale(storage, resolved)
      }
      syncDocumentLang(resolved, doc)
    },
    resetOverride(): T {
      clearStoredLocale(storage)
      const detected = detectBrowserLocale(getLanguages(), options.supported, options.fallback)
      current = detected
      syncDocumentLang(detected, doc)
      return detected
    },
  }
}

const appLocaleStore = createLocaleStore<LocaleCode>({
  supported: LOCALES.map((l) => l.code),
  fallback: DEFAULT_LOCALE,
})

export function getLocale(): LocaleCode {
  return appLocaleStore.locale
}

export function setLocale(code: LocaleCode, opts?: { persist?: boolean }): void {
  appLocaleStore.setLocale(code, opts)
}

export function resetLocaleOverride(): LocaleCode {
  return appLocaleStore.resetOverride()
}
