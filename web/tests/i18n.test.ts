import type {
  ActionKind,
  ActionOutcome,
  ActionStep,
  ActiveEffectKind,
  ActiveEffectScope,
  CauseRule,
  DueKind,
  EndReason,
  ExpectedWindow,
  MarkerKind,
  OverMessage,
  Phase,
  Range,
  ReferendumOutcome,
  ReferendumStep,
  SeatView,
  Sect,
  StatSourceKind,
  StrikeKind,
  Trait,
  UnplayableCondition,
  UnplayableReason,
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
import GameOverOverlay from '../src/components/tabletop/GameOverOverlay.svelte'
import {
  ACTION_KIND_KEYS,
  ACTION_OUTCOME_KEYS,
  ACTION_STEP_KEYS,
  ACTION_STEP_TIP_KEYS,
  ACTIVE_EFFECT_KIND_KEYS,
  ACTIVE_EFFECT_SCOPE_KEYS,
  CARD_TYPE_KEYS,
  CAUSE_RULE_KEYS,
  COMBAT_WINDOW_KEYS,
  COMBAT_WINDOW_TIP_KEYS,
  DEFAULT_LOCALE,
  DISCIPLINE_KEYS,
  DUE_KIND_KEYS,
  DUE_KIND_REQUIRED_KEYS,
  END_REASON_KEYS,
  EXPECTED_WINDOW_KEYS,
  LOCALE_STORAGE_KEY,
  LOCALES,
  MANDATORY_WINDOW_KEYS,
  MARKER_KIND_KEYS,
  PATH_KEYS,
  PHASE_KEYS,
  RANGE_KEYS,
  REFERENDUM_OUTCOME_KEYS,
  REFERENDUM_STEP_KEYS,
  REFERENDUM_STEP_TIP_KEYS,
  SECT_KEYS,
  STAT_SOURCE_KIND_KEYS,
  STRIKE_KIND_KEYS,
  TITLE_ID_KEYS,
  TRAIT_KEYS,
  UNPLAYABLE_CONDITION_KEYS,
  UNPLAYABLE_REASON_KEYS,
  UNPLAYABLE_SUBTYPE_KEYS,
  ZONE_KEYS,
  createLocaleStore,
  detectBrowserLocale,
  en,
  extractPlaceholders,
  formatActionOutcome,
  formatActionStepTip,
  formatCardType,
  formatCauseRule,
  formatCombatWindowTip,
  formatDiscipline,
  formatMarkerKind,
  formatOrdinal,
  formatPhase,
  formatRange,
  formatReferendumOutcome,
  formatReferendumStep,
  formatReferendumStepTip,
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
  setLocale,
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
): {
  missing: string[]
  extra: string[]
  empty: string[]
  placeholderMismatches: string[]
  logWhitespaceMismatches: string[]
} {
  const canonicalKeys = Object.keys(canonical) as MessageKey[]
  const candidateKeys = new Set(Object.keys(candidate))
  const missing: string[] = []
  const extra: string[] = []
  const empty: string[] = []
  const placeholderMismatches: string[] = []
  const logWhitespaceMismatches: string[] = []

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
    if (key.startsWith('log.')) {
      const leadMatch = canonical[key].startsWith(' ') === val.startsWith(' ')
      const trailMatch = canonical[key].endsWith(' ') === val.endsWith(' ')
      if (!leadMatch || !trailMatch) {
        logWhitespaceMismatches.push(`${key}: expected "${canonical[key]}", got "${val}"`)
      }
    }
  }
  const canonicalSet = new Set<string>(canonicalKeys)
  for (const key of candidateKeys) {
    if (!canonicalSet.has(key)) extra.push(key)
  }
  return { missing, extra, empty, placeholderMismatches, logWhitespaceMismatches }
}

describe('i18n catalog completeness and {param} placeholder parity', () => {
  it('registers all five locales and validates every registered locale against canonical en', () => {
    expect(LOCALES.some((l) => l.code === DEFAULT_LOCALE)).toBe(true)
    expect(LOCALES.map((l) => l.code)).toEqual(['en', 'fr', 'es', 'pt-BR', 'it'])

    const registeredCodes = LOCALES.map((l) => l.code)
    expect(resolveLocaleTag('fr-CA', registeredCodes)).toBe('fr')
    expect(resolveLocaleTag('es-MX', registeredCodes)).toBe('es')
    expect(resolveLocaleTag('pt', registeredCodes)).toBe('pt-BR')
    expect(resolveLocaleTag('pt-BR', registeredCodes)).toBe('pt-BR')
    expect(resolveLocaleTag('pt-PT', registeredCodes)).toBe('pt-BR')
    expect(resolveLocaleTag('it-IT', registeredCodes)).toBe('it')
    expect(detectBrowserLocale(['de-DE'], registeredCodes, DEFAULT_LOCALE)).toBe('en')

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
      expect(
        report.logWhitespaceMismatches,
        `${def.code} log whitespace mismatches`,
      ).toEqual([])
    }
  })

  it('uses authentic VTES terminology per locale and prevents untranslated English sentence leakage', () => {
    // Core official VTES terms grounded in primogen vtes_guide(terms) + KRCG.
    expect(t('phase.unlock', undefined, 'fr')).toBe('Redressement')
    expect(t('actionKind.bleed', undefined, 'fr')).toBe('Morsure')
    expect(t('zone.ash_heap', undefined, 'fr')).toBe('Tas de cendres')
    expect(t('zone.torpor', undefined, 'fr')).toBe('Torpeur')
    expect(t('seatArea.poolTitle', undefined, 'fr')).toBe('Réserve')
    expect(t('stage.stealth', undefined, 'fr')).toBe('Discrétion')
    expect(t('stage.intercept', undefined, 'fr')).toBe('Interception')
    expect(t('seatArea.edge', undefined, 'fr')).toBe('Avantage')
    expect(t('cardType.retainer', undefined, 'fr')).toBe('Compagnon')

    expect(t('phase.unlock', undefined, 'es')).toBe('Enderezamiento')
    expect(t('phase.master', undefined, 'es')).toBe('Heril')
    expect(t('actionKind.bleed', undefined, 'es')).toBe('Sangrar')
    expect(t('zone.ash_heap', undefined, 'es')).toBe('Montón de ceniza')
    expect(t('zone.torpor', undefined, 'es')).toBe('Letargo')
    expect(t('stage.stealth', undefined, 'es')).toBe('Sigilo')
    expect(t('stage.intercept', undefined, 'es')).toBe('Intercepción')
    expect(t('seatArea.edge', undefined, 'es')).toBe('Ventaja')
    expect(t('cardType.retainer', undefined, 'es')).toBe('Criado')

    expect(t('phase.unlock', undefined, 'pt-BR')).toBe('Destravar')
    expect(t('actionKind.bleed', undefined, 'pt-BR')).toBe('Sangrar')
    expect(t('zone.ash_heap', undefined, 'pt-BR')).toBe('Pilha de Cinzas')
    expect(t('seatArea.poolTitle', undefined, 'pt-BR')).toContain('Recurso')
    expect(t('stage.stealth', undefined, 'pt-BR')).toBe('Furtividade')
    expect(t('stage.intercept', undefined, 'pt-BR')).toBe('Percepção')
    expect(t('seatArea.edge', undefined, 'pt-BR')).toBe('Vantagem')
    expect(t('cardType.retainer', undefined, 'pt-BR')).toBe('Lacaio')
    expect(t('sect.sabbat', undefined, 'pt-BR')).toBe('Sabá')

    expect(t('phase.unlock', undefined, 'it')).toBe('Disimpegno')
    expect(t('phase.master', undefined, 'it')).toBe('Dominus')
    expect(t('actionKind.bleed', undefined, 'it')).toBe('Dissanguare')
    expect(t('zone.ash_heap', undefined, 'it')).toBe('Pila degli Scarti')
    expect(t('zone.torpor', undefined, 'it')).toBe('Torpore')
    expect(t('seatArea.poolTitle', undefined, 'it')).toBe('Risorse')
    expect(t('stage.stealth', undefined, 'it')).toBe('Furtività')
    expect(t('stage.intercept', undefined, 'it')).toBe('Intercetto')
    expect(t('seatArea.edge', undefined, 'it')).toBe('Vantaggio')
    expect(t('cardType.retainer', undefined, 'it')).toBe('Seguace')
    expect(t('title.justicar', undefined, 'it')).toBe('Conciliatore')

    // Multi-word entries allowed to match English verbatim (proper nouns, URLs,
    // exact VTES cognates, or format-only strings).
    const ALLOWED_VERBATIM_MULTIWORD = new Set<MessageKey>([
      'app.title',
      'frontdoor.linkPlaceholder',
      'frontdoor.savedLinkMeta',
      'frontdoor.darkPackAlt',
      'deck.preview.totalsShort',
      'tabletop.influenceSlot',
      'tabletop.transferBackLabel',
      'stage.combatTag',
      'harness.miniCap',
      'effect.counters.conviction',
      'playTerm.xConviction.one',
      'playTerm.xConviction.other',
      'effect.corruption.plusN',
      'setx.xCounters',
      'vote.priscusCount',
      'vote.describeMinionDetail',
      'pace.tag.combatRound',
      'log.actionOutcome',
      'log.strikeRound',
      'log.referendumEnds',
    ])

    for (const def of LOCALES) {
      if (def.code === 'en') continue
      const leaked: string[] = []
      for (const key of Object.keys(en) as MessageKey[]) {
        if (ALLOWED_VERBATIM_MULTIWORD.has(key)) continue
        const enVal = en[key]
        const locVal = def.messages[key]
        const stripped = enVal.replace(/\{[^}]+\}/g, '').trim()
        if (locVal === enVal && enVal.includes(' ') && stripped.length >= 4) {
          leaked.push(`${key}: "${locVal}"`)
        }
      }
      expect(leaked, `${def.code} unexpected verbatim English strings`).toEqual([])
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
    const _actionStepTip: Readonly<Record<ActionStep, MessageKey>> = ACTION_STEP_TIP_KEYS
    const _actionOutcome: Readonly<Record<ActionOutcome, MessageKey>> = ACTION_OUTCOME_KEYS
    const _causeRule: Readonly<Record<CauseRule, MessageKey>> = CAUSE_RULE_KEYS
    const _refStep: Readonly<Record<ReferendumStep, MessageKey>> = REFERENDUM_STEP_KEYS
    const _refStepTip: Readonly<Record<ReferendumStep, MessageKey>> = REFERENDUM_STEP_TIP_KEYS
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
    const _unplayableReason: Readonly<Record<UnplayableReason, MessageKey>> = UNPLAYABLE_REASON_KEYS
    const _unplayableCondition: Readonly<Record<UnplayableCondition, MessageKey>> =
      UNPLAYABLE_CONDITION_KEYS
    const _expectedWindow: Readonly<Record<ExpectedWindow, MessageKey>> = EXPECTED_WINDOW_KEYS
    const _statSourceKind: Readonly<Record<StatSourceKind, MessageKey>> = STAT_SOURCE_KIND_KEYS
    const _activeEffectScope: Readonly<Record<ActiveEffectScope, MessageKey>> =
      ACTIVE_EFFECT_SCOPE_KEYS
    const _activeEffectKind: Readonly<Record<ActiveEffectKind, MessageKey>> =
      ACTIVE_EFFECT_KIND_KEYS

    const allMaps = [
      _phase,
      _actionKind,
      _actionStep,
      _actionStepTip,
      _actionOutcome,
      _causeRule,
      _refStep,
      _refStepTip,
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
      _unplayableReason,
      _unplayableCondition,
      UNPLAYABLE_SUBTYPE_KEYS,
      _expectedWindow,
      _statSourceKind,
      _activeEffectScope,
      _activeEffectKind,
      COMBAT_WINDOW_KEYS,
      COMBAT_WINDOW_TIP_KEYS,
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
    expect(formatCauseRule('edge', 'en')).toBe('Edge')
    expect(formatCauseRule('edge', 'fr')).toBe('Avantage')
    expect(formatCauseRule('unknown', 'en')).toBeNull()
    expect(formatActionStepTip('declined', false, 'en')).toContain('declined to block')
    expect(formatActionStepTip('resolved', true, 'en')).toContain('continue the action')
    expect(formatCombatWindowTip('combat_press', 'en')).toContain('press')
    expect(formatCombatWindowTip('combat_additional_strikes', 'en')).toContain('additional strikes')
    expect(formatReferendumStepTip('polling', 'en')).toContain('votes For')
    expect(formatReferendumStepTip('shortfall', 'en')).toContain('less pool than allocated')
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
    expect(localizedCardName(100401, undefined, 'fr')).toBe('Conditionnement')
    expect(
      localizedMinionName({ card: { id: 100401, numbered: 2 }, name: 'Conditioning' }, 'fr'),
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

    // Cards lacking KRCG translations fall back cleanly to English card face
    // and English side-column labels without mixing languages.
    for (const fallbackLang of ['es', 'pt-BR', 'it'] as const) {
      expect(localizedCardName(100401, undefined, fallbackLang)).toBe('Conditioning')
      const rendered = render(Card, {
        props: { cardId: 100401, lang: fallbackLang, width: 244, loupe: true },
      })
      expect(rendered.body).toContain('aria-label="Conditioning"')
      expect(rendered.body).toContain('bleed')
      expect(rendered.body).toContain('<span>MODIFIER</span>')
    }
  })

  it('renders LocaleSelector with all five locales in both full and compact footer modes', () => {
    const full = render(LocaleSelector, { props: {} })
    expect(full.body).toContain('aria-label="Language"')
    for (const label of ['English', 'Français', 'Español', 'Português (BR)', 'Italiano']) {
      expect(full.body).toContain(`>${label}<`)
    }

    const compact = render(LocaleSelector, { props: { compact: true } })
    expect(compact.body).toContain('is-compact')
    for (const short of ['EN', 'FR', 'ES', 'PT', 'IT']) {
      expect(compact.body).toContain(`>${short}<`)
    }
  })

  it('renders GameOverOverlay with the player own turns taken across all five locales and falls back when absent', () => {
    const makeSeat = (seat: number, name: string, turnsTaken?: number): SeatView => ({
      seat,
      name,
      pool: seat === 1 ? 0 : 12,
      vp_halves: seat === 0 ? 4 : 0,
      ...(turnsTaken !== undefined ? { turns_taken: turnsTaken } : {}),
      ousted: seat === 1,
      edge: seat === 0,
      prey: (seat + 1) % 4,
      predator: (seat + 3) % 4,
      crypt: [],
      library: [],
      hand: [],
      ash_heap: [],
      removed: [],
      uncontrolled: [],
      ready: [],
      torpor: [],
      in_play: [],
      limbo: [],
    })
    const makeOver = (selfTurns?: number): OverMessage => ({
      seq: 42,
      type: 'over',
      reason: { type: 'last_standing' },
      winner: 0,
      vp_halves: [4, 0, 0, 0],
      view: {
        viewer: 1,
        decision: 42,
        turn: 19,
        active: 0,
        phase: 'over',
        seats: [
          makeSeat(0, 'Bot A', 6),
          makeSeat(1, 'You', selfTurns),
          makeSeat(2, 'Bot C', 5),
          makeSeat(3, 'Bot D', 4),
        ],
      },
    })

    const expected: Record<string, string> = {
      en: 'Last Methuselah standing · Your turns: 4 (table turn 19)',
      fr: 'Dernier Mathusalem en lice · Vos tours\u00a0: 4 (tour 19 de table)',
      es: 'Último Matusalén en pie · Tus turnos: 4 (turno 19 de mesa)',
      it: 'Ultimo Matusalemme rimasto · I tuoi turni: 4 (turno 19 del tavolo)',
      'pt-BR': 'Último Matusalém sobrevivente · Seus turnos: 4 (turno 19 da mesa)',
    }

    try {
      for (const [code, text] of Object.entries(expected)) {
        setLocale(code as 'en' | 'fr' | 'es' | 'it' | 'pt-BR', { persist: false })
        const html = render(GameOverOverlay, {
          props: {
            over: makeOver(4),
            selfSeat: 1,
            onReturnFrontDoor: () => {},
            onReport: () => {},
          },
        }).body
        expect(html).toContain(text)
      }

      // Zero turns taken (ousted before first turn) still renders explicitly.
      setLocale('en', { persist: false })
      const zeroHtml = render(GameOverOverlay, {
        props: {
          over: makeOver(0),
          selfSeat: 1,
          onReturnFrontDoor: () => {},
          onReport: () => {},
        },
      }).body
      expect(zeroHtml).toContain('Last Methuselah standing · Your turns: 0 (table turn 19)')

      // Older payloads omitting turns_taken fall back to total table turn only.
      const legacyHtml = render(GameOverOverlay, {
        props: {
          over: makeOver(undefined),
          selfSeat: 1,
          onReturnFrontDoor: () => {},
          onReport: () => {},
        },
      }).body
      expect(legacyHtml).toContain('Last Methuselah standing · Turn 19')
      expect(legacyHtml).not.toContain('Your turns:')
    } finally {
      setLocale('en', { persist: false })
    }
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
