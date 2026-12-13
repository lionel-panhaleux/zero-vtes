import type {
  ActionKind,
  ActionOutcome,
  ActionStep,
  DueKind,
  EndReason,
  MarkerKind,
  Phase,
  Range,
  ReferendumOutcome,
  ReferendumStep,
  Sect,
  StrikeKind,
  Trait,
  Window,
  Zone,
} from '@krcg/zvtes-client'
import {
  clearCardCatalog,
  setCardCatalog,
  type KrcgCard,
} from '@krcg/vtes-card/core'
import { render } from 'svelte/server'
import { afterEach, describe, expect, it } from 'vitest'
import Card from '../src/components/cards/Card.svelte'
import LocaleSelector from '../src/components/common/LocaleSelector.svelte'
import {
  ACTION_KIND_KEYS,
  ACTION_OUTCOME_KEYS,
  ACTION_STEP_KEYS,
  CARD_TYPE_KEYS,
  COMBAT_WINDOW_KEYS,
  DEFAULT_LOCALE,
  DISCIPLINE_KEYS,
  DUE_KIND_KEYS,
  DUE_KIND_REQUIRED_KEYS,
  END_REASON_KEYS,
  LOCALE_STORAGE_KEY,
  LOCALES,
  MANDATORY_WINDOW_KEYS,
  MARKER_KIND_KEYS,
  PATH_KEYS,
  PHASE_KEYS,
  RANGE_KEYS,
  REFERENDUM_OUTCOME_KEYS,
  REFERENDUM_STEP_KEYS,
  SECT_KEYS,
  STRIKE_KIND_KEYS,
  TITLE_ID_KEYS,
  TRAIT_KEYS,
  ZONE_KEYS,
  createLocaleStore,
  detectBrowserLocale,
  en,
  extractPlaceholders,
  formatActionOutcome,
  formatCardType,
  formatDiscipline,
  formatMarkerKind,
  formatOrdinal,
  formatPhase,
  formatRange,
  formatReferendumOutcome,
  formatReferendumStep,
  formatSect,
  formatStrikeKind,
  formatTitle,
  formatTrait,
  formatZone,
  interpolate,
  localizedCardName,
  localizedMinionName,
  normalizeLocaleTag,
  resolveLocaleTag,
  selectPluralCategory,
  t,
  tp,
  type LocaleStorageLike,
  type MessageKey,
  type Messages,
} from '../src/lib/i18n'

afterEach(() => {
  clearCardCatalog()
})

function makeMemoryStorage(initial: Record<string, string> = {}): LocaleStorageLike & {
  dump(): Record<string, string>
} {
  const map = new Map<string, string>(Object.entries(initial))
  return {
    getItem(key: string): string | null {
      return map.get(key) ?? null
    },
    setItem(key: string, value: string): void {
      map.set(key, value)
    },
    removeItem(key: string): void {
      map.delete(key)
    },
    dump(): Record<string, string> {
      return Object.fromEntries(map.entries())
    },
  }
}

describe('i18n locale resolution, persistence, and document lang sync', () => {
  it('normalizes and resolves BCP-47 tags (exact then base subtag)', () => {
    const supported = ['en', 'fr', 'es', 'pt-BR', 'it'] as const
    expect(normalizeLocaleTag(' pt_br ')).toBe('pt-br')
    expect(resolveLocaleTag('fr', supported)).toBe('fr')
    expect(resolveLocaleTag('fr-CA', supported)).toBe('fr')
    expect(resolveLocaleTag('ES_mx', supported)).toBe('es')
    expect(resolveLocaleTag('pt-BR', supported)).toBe('pt-BR')
    expect(resolveLocaleTag('pt-PT', supported)).toBe('pt-BR')
    expect(resolveLocaleTag('pt', supported)).toBe('pt-BR')
    expect(resolveLocaleTag('en-GB', supported)).toBe('en')
    expect(resolveLocaleTag('de-DE', supported)).toBeNull()
    expect(resolveLocaleTag('', supported)).toBeNull()
    expect(resolveLocaleTag(null, supported)).toBeNull()
  })

  it('detects preferred locale from navigator.languages with fallback', () => {
    const supported = ['en', 'fr', 'es', 'pt-BR', 'it'] as const
    expect(detectBrowserLocale(['de-DE', 'fr-CA', 'en-US'], supported, 'en')).toBe('fr')
    expect(detectBrowserLocale(['pt-PT', 'en'], supported, 'en')).toBe('pt-BR')
    expect(detectBrowserLocale(['ja-JP', 'ko-KR'], supported, 'en')).toBe('en')
    expect(detectBrowserLocale([], supported, 'en')).toBe('en')
  })

  it('defaults to browser languages, honors localStorage override, and syncs document.documentElement.lang', () => {
    const supported = ['en', 'fr', 'pt-BR'] as const
    const storage = makeMemoryStorage()
    const doc = { documentElement: { lang: '' } }

    const store = createLocaleStore({
      supported,
      fallback: 'en',
      storage,
      languages: () => ['fr-FR', 'en-US'],
      document: doc,
    })

    expect(store.locale).toBe('fr')
    expect(doc.documentElement.lang).toBe('fr')
    expect(storage.getItem(LOCALE_STORAGE_KEY)).toBeNull()

    store.setLocale('pt-BR')
    expect(store.locale).toBe('pt-BR')
    expect(doc.documentElement.lang).toBe('pt-BR')
    expect(storage.getItem(LOCALE_STORAGE_KEY)).toBe('pt-BR')

    const reloaded = createLocaleStore({
      supported,
      fallback: 'en',
      storage,
      languages: () => ['en-US'],
      document: doc,
    })
    expect(reloaded.locale).toBe('pt-BR')
    expect(doc.documentElement.lang).toBe('pt-BR')

    reloaded.setLocale('en', { persist: false })
    expect(reloaded.locale).toBe('en')
    expect(doc.documentElement.lang).toBe('en')
    expect(storage.getItem(LOCALE_STORAGE_KEY)).toBe('pt-BR')

    const resetTo = reloaded.resetOverride()
    expect(resetTo).toBe('en')
    expect(reloaded.locale).toBe('en')
    expect(doc.documentElement.lang).toBe('en')
    expect(storage.getItem(LOCALE_STORAGE_KEY)).toBeNull()
  })

  it('ignores unsupported stored locale tags and stays SSR-safe without document or storage', () => {
    const supported = ['en', 'fr'] as const
    const storage = makeMemoryStorage({ [LOCALE_STORAGE_KEY]: 'xx-UNKNOWN' })
    const store = createLocaleStore({
      supported,
      fallback: 'en',
      storage,
      languages: () => ['fr-BE'],
      document: null,
    })
    expect(store.locale).toBe('fr')

    const ssrStore = createLocaleStore({
      supported,
      fallback: 'en',
      storage: null,
      languages: () => [],
      document: null,
    })
    expect(ssrStore.locale).toBe('en')
    expect(() => ssrStore.setLocale('fr')).not.toThrow()
    expect(ssrStore.locale).toBe('fr')
  })
})

describe('i18n interpolation, plurals, and ordinals', () => {
  it('interpolates named {param} placeholders and leaves missing params intact', () => {
    expect(extractPlaceholders('Transfer {n} pool to {name} ({n})')).toEqual(['n', 'name'])
    expect(interpolate('Transfer {n} pool to {name}', { n: 2, name: 'Arika' })).toBe(
      'Transfer 2 pool to Arika',
    )
    expect(interpolate('Hello {missing}', {})).toBe('Hello {missing}')
    expect(t('frontdoor.playersCount', { n: 5 }, 'en')).toBe('5 Players')
  })

  it('selects plural forms via Intl.PluralRules for English and Romance locales', () => {
    expect(selectPluralCategory('en', 0)).toBe('other')
    expect(selectPluralCategory('en', 1)).toBe('one')
    expect(selectPluralCategory('en', 2)).toBe('other')
    // French treats 0 and 1 as singular ('one').
    expect(selectPluralCategory('fr', 0)).toBe('one')
    expect(selectPluralCategory('fr', 1)).toBe('one')
    expect(selectPluralCategory('fr', 2)).toBe('other')

    expect(tp('unit.card', 0, undefined, 'en')).toBe('0 cards')
    expect(tp('unit.card', 1, undefined, 'en')).toBe('1 card')
    expect(tp('unit.card', 3, undefined, 'en')).toBe('3 cards')
    expect(tp('handDock.ashTitle', 1, undefined, 'en')).toBe(
      'Ash Heap: 1 card (click to browse)',
    )
    expect(tp('handDock.ashTitle', 4, undefined, 'en')).toBe(
      'Ash Heap: 4 cards (click to browse)',
    )
  })

  it('formats ordinals via Intl.PluralRules', () => {
    expect(formatOrdinal(1, 'en')).toBe('1st')
    expect(formatOrdinal(2, 'en')).toBe('2nd')
    expect(formatOrdinal(3, 'en')).toBe('3rd')
    expect(formatOrdinal(4, 'en')).toBe('4th')
    expect(formatOrdinal(11, 'en')).toBe('11th')
    expect(formatOrdinal(21, 'en')).toBe('21st')
    expect(formatOrdinal(22, 'en')).toBe('22nd')
    expect(formatOrdinal(23, 'en')).toBe('23rd')
  })
})

function validateLocaleParity(
  canonical: Messages,
  candidate: Record<string, string>,
): { missing: string[]; extra: string[]; empty: string[]; placeholderMismatches: string[] } {
  const canonicalKeys = Object.keys(canonical) as MessageKey[]
  const candidateKeys = new Set(Object.keys(candidate))
  const missing: string[] = []
  const extra: string[] = []
  const empty: string[] = []
  const placeholderMismatches: string[] = []

  for (const key of canonicalKeys) {
    if (!candidateKeys.has(key)) {
      missing.push(key)
      continue
    }
    const val = candidate[key] ?? ''
    if (val.trim().length === 0) {
      empty.push(key)
    }
    const expectedParams = extractPlaceholders(canonical[key])
    const actualParams = extractPlaceholders(val)
    if (
      expectedParams.length !== actualParams.length ||
      expectedParams.some((p, idx) => p !== actualParams[idx])
    ) {
      placeholderMismatches.push(
        `${key}: expected {${expectedParams.join(',')}}, got {${actualParams.join(',')}}`,
      )
    }
  }
  const canonicalSet = new Set<string>(canonicalKeys)
  for (const key of candidateKeys) {
    if (!canonicalSet.has(key)) extra.push(key)
  }
  return { missing, extra, empty, placeholderMismatches }
}

describe('i18n catalog completeness and {param} placeholder parity', () => {
  it('registers DEFAULT_LOCALE and validates every registered locale against canonical en', () => {
    expect(LOCALES.some((l) => l.code === DEFAULT_LOCALE)).toBe(true)

    for (const def of LOCALES) {
      expect(def.nativeName.trim().length).toBeGreaterThan(0)
      expect(def.shortLabel.trim().length).toBeGreaterThan(0)
      const report = validateLocaleParity(en, def.messages)
      expect(report.missing, `${def.code} missing keys`).toEqual([])
      expect(report.extra, `${def.code} extra keys`).toEqual([])
      expect(report.empty, `${def.code} empty values`).toEqual([])
      expect(
        report.placeholderMismatches,
        `${def.code} placeholder mismatches`,
      ).toEqual([])
    }
  })

  it('pairs every .one plural key with .other and identical placeholders', () => {
    const keys = Object.keys(en) as MessageKey[]
    const keySet = new Set<string>(keys)
    for (const key of keys) {
      if (key.endsWith('.one')) {
        const other = `${key.slice(0, -4)}.other` as MessageKey
        expect(keySet.has(other), `missing ${other}`).toBe(true)
        expect(extractPlaceholders(en[key]), `plural params for ${key}`).toEqual(
          extractPlaceholders(en[other]),
        )
      } else if (key.endsWith('.other') && key !== 'ordinal.other' && key !== 'cardType.other') {
        const one = `${key.slice(0, -6)}.one` as MessageKey
        expect(keySet.has(one), `missing ${one}`).toBe(true)
      }
    }
  })

  it('detects missing keys, empty values, and {param} drift in candidate locales', () => {
    const broken: Record<string, string> = { ...en }
    delete broken['app.title']
    broken['ui.cancel'] = '   '
    broken['frontdoor.playersCount'] = '{count} Joueurs'
    broken['extra.bogus'] = 'Oops'

    const report = validateLocaleParity(en, broken)
    expect(report.missing).toEqual(['app.title'])
    expect(report.extra).toEqual(['extra.bogus'])
    expect(report.empty).toEqual(['ui.cancel'])
    expect(report.placeholderMismatches).toEqual([
      'frontdoor.playersCount: expected {n}, got {count}',
    ])
  })
})

describe('@krcg/zvtes-client protocol enum coverage', () => {
  it('exhaustively covers every protocol enum map with non-empty translations', () => {
    // Compile-time exhaustiveness assertions against @krcg/zvtes-client types.
    const _phase: Readonly<Record<Phase, MessageKey>> = PHASE_KEYS
    const _actionKind: Readonly<Record<ActionKind, MessageKey>> = ACTION_KIND_KEYS
    const _actionStep: Readonly<Record<ActionStep, MessageKey>> = ACTION_STEP_KEYS
    const _actionOutcome: Readonly<Record<ActionOutcome, MessageKey>> = ACTION_OUTCOME_KEYS
    const _refStep: Readonly<Record<ReferendumStep, MessageKey>> = REFERENDUM_STEP_KEYS
    const _refOutcome: Readonly<Record<ReferendumOutcome, MessageKey>> = REFERENDUM_OUTCOME_KEYS
    const _range: Readonly<Record<Range, MessageKey>> = RANGE_KEYS
    const _strikeKind: Readonly<Record<StrikeKind, MessageKey>> = STRIKE_KIND_KEYS
    const _dueKind: Readonly<Record<DueKind, MessageKey>> = DUE_KIND_KEYS
    const _dueKindRequired: Readonly<Record<DueKind, MessageKey>> = DUE_KIND_REQUIRED_KEYS
    const _zone: Readonly<Record<Zone, MessageKey>> = ZONE_KEYS
    const _sect: Readonly<Record<Sect, MessageKey>> = SECT_KEYS
    const _trait: Readonly<Record<Trait, MessageKey>> = TRAIT_KEYS
    const _markerKind: Readonly<Record<MarkerKind, MessageKey>> = MARKER_KIND_KEYS
    const _endReason: Readonly<Record<EndReason['type'], MessageKey>> = END_REASON_KEYS

    const allMaps = [
      _phase,
      _actionKind,
      _actionStep,
      _actionOutcome,
      _refStep,
      _refOutcome,
      _range,
      _strikeKind,
      _dueKind,
      _dueKindRequired,
      _zone,
      _sect,
      _trait,
      _markerKind,
      _endReason,
      COMBAT_WINDOW_KEYS,
      MANDATORY_WINDOW_KEYS,
      CARD_TYPE_KEYS,
      TITLE_ID_KEYS,
      DISCIPLINE_KEYS,
      PATH_KEYS,
    ]

    for (const map of allMaps) {
      const entries = Object.entries(map)
      expect(entries.length).toBeGreaterThan(0)
      for (const [variant, key] of entries) {
        const val = en[key as MessageKey]
        expect(val, `missing en key ${key} for ${variant}`).toBeDefined()
        expect(val.trim().length, `empty en value for ${key}`).toBeGreaterThan(0)
      }
    }

    // Spot-check enum formatter helpers.
    expect(formatPhase('influence', 'en')).toBe('Influence')
    expect(t(ACTION_KIND_KEYS.political, undefined, 'en')).toBe('Political Action')
    expect(t(ACTION_STEP_KEYS.attempt, undefined, 'en')).toBe('Block attempt')
    expect(formatActionOutcome('succeeds', 'en')).toBe('succeeds')
    expect(formatReferendumStep('polling', 'en')).toBe('polling')
    expect(formatReferendumOutcome('passes', 'en')).toBe('passes')
    expect(formatRange('long', 'en')).toBe('Long')
    expect(formatStrikeKind('hand', 'en')).toBe('hand')
    expect(t(DUE_KIND_KEYS.hunt, undefined, 'en')).toBe('must hunt')
    expect(t(DUE_KIND_REQUIRED_KEYS.hunt, undefined, 'en')).toBe('Required: hunt')
    expect(t(DUE_KIND_REQUIRED_KEYS.take_control, undefined, 'en')).toBe('Required: take control')
    expect(formatZone('ash_heap', 'en')).toBe('Ash Heap')
    expect(formatSect('camarilla', 'en')).toBe('Camarilla')
    expect(formatTitle({ id: 'prince', of: 'Paris' }, 'en')).toBe('Prince (Paris)')
    expect(formatTrait('red_list', 'en')).toBe('Red List')
    expect(formatMarkerKind('corruption', 'en')).toBe('Corruption')
    expect(formatCardType('Action Modifier', 'en')).toBe('Action Modifier')
    expect(formatDiscipline('dom', 'en')).toBe('Dominate')
  })

  it('exhaustively covers combat and non-unknown Window variants at compile time and runtime', () => {
    const _combatWindows: Readonly<Record<Extract<Window, `combat_${string}`>, MessageKey>> =
      COMBAT_WINDOW_KEYS
    const _mandatoryWindows: Readonly<Record<Exclude<Window, 'unknown'>, MessageKey>> =
      MANDATORY_WINDOW_KEYS

    const combatKeys = Object.keys(_combatWindows)
    const mandatoryKeys = Object.keys(_mandatoryWindows)
    const mandatorySet = new Set(mandatoryKeys)

    expect(combatKeys.length).toBeGreaterThan(0)
    expect(mandatoryKeys.length).toBeGreaterThan(combatKeys.length)
    for (const key of combatKeys) {
      expect(key.startsWith('combat_')).toBe(true)
      expect(mandatorySet.has(key), `combat window ${key} missing from MANDATORY_WINDOW_KEYS`).toBe(
        true,
      )
    }
    expect(mandatorySet.has('unknown')).toBe(false)
  })
})

describe('Card.svelte lang forwarding and LocaleSelector UI', () => {
  const FRENCH_ACTION_MOD: KrcgCard = {
    id: 100401,
    printed_name: 'Conditioning',
    kind: 'Library',
    types: ['Action Modifier'],
    disciplines: ['dom'],
    text: '[dom] +2 bleed. [DOM] +3 bleed.',
    url: 'https://static.krcg.org/card/conditioning.jpg',
    i18n: {
      fr: {
        name: 'Conditionnement',
        text: '[dom] +2 morsure. [DOM] +3 morsure.',
      },
    },
  }

  it('forwards lang through Card.svelte to CardFace (including localized side-column type label) and cardDisplayName', () => {
    setCardCatalog([FRENCH_ACTION_MOD])

    expect(localizedCardName(100401, undefined, 'en')).toBe('Conditioning')
    expect(localizedCardName(100401, undefined, 'fr' as never)).toBe('Conditionnement')
    expect(
      localizedMinionName({ card: { id: 100401, numbered: 2 }, name: 'Conditioning' }, 'fr' as never),
    ).toBe('Conditionnement (2)')

    const frRendered = render(Card, {
      props: { cardId: 100401, lang: 'fr', width: 244, loupe: true },
    })
    expect(frRendered.body).toContain('aria-label="Conditionnement"')
    expect(frRendered.body).toContain('Conditionnement')
    expect(frRendered.body).toContain('morsure')
    expect(frRendered.body).toContain('<span>MODIFICATEUR</span>')

    const enRendered = render(Card, {
      props: { cardId: 100401, lang: 'en', width: 244, loupe: true },
    })
    expect(enRendered.body).toContain('aria-label="Conditioning"')
    expect(enRendered.body).toContain('Conditioning')
    expect(enRendered.body).toContain('bleed')
    expect(enRendered.body).toContain('<span>MODIFIER</span>')
  })

  it('renders LocaleSelector in both full and compact footer modes', () => {
    const full = render(LocaleSelector, { props: {} })
    expect(full.body).toContain('aria-label="Language"')
    expect(full.body).toContain('English')

    const compact = render(LocaleSelector, { props: { compact: true } })
    expect(compact.body).toContain('is-compact')
    expect(compact.body).toContain('>EN<')
  })
})

describe('zero hardcoded English UI strings outside web/src/lib/i18n/', () => {
  function stripBalancedBraces(input: string): string {
    let out = ''
    let depth = 0
    for (const ch of input) {
      if (ch === '{') depth += 1
      else if (ch === '}') depth = Math.max(0, depth - 1)
      else if (depth === 0) out += ch
    }
    return out
  }

  it('finds zero raw English text nodes or static user-facing attributes in Svelte templates', () => {
    const svelteModules = import.meta.glob<string>('../src/**/*.svelte', {
      query: '?raw',
      import: 'default',
      eager: true,
    })
    const entries = Object.entries(svelteModules)
    expect(entries.length).toBeGreaterThan(10)

    const violations: string[] = []
    for (const [rel, raw] of entries) {
      const noStyle = raw.replace(/<style[^>]*>[\s\S]*?<\/style>/g, '')
      const noComments = noStyle.replace(/<!--[\s\S]*?-->/g, '')
      const parts = noComments.split('</script>')
      const template = parts.length > 1 ? parts.slice(1).join('</script>') : noComments

      for (const m of template.matchAll(/\b(title|aria-label|placeholder|alt)="([^"]+)"/g)) {
        violations.push(`${rel}: static ${m[1]}="${m[2]}"`)
      }

      const withoutExpr = stripBalancedBraces(template)
      const withoutTags = withoutExpr.replace(/<[^>]+>/g, '\n')
      for (const line of withoutTags.split('\n')) {
        const trimmed = line.trim()
        if (/[A-Za-z]{2,}/.test(trimmed)) {
          violations.push(`${rel}: raw text "${trimmed}"`)
        }
      }
    }

    expect(violations).toEqual([])
  })
})
