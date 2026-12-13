import { afterEach, describe, expect, it } from 'vitest'
import {
  artUrlForCard,
  cardBackUrl,
  cardDisplayName,
  cardTypeSvgUrl,
  clanSvgUrl,
  clearCardCatalog,
  computeTextMetrics,
  costBadgeUrl,
  createCardAssets,
  DEFAULT_CARD_ASSETS,
  disciplineSvgUrl,
  extractSvgMarkup,
  findCardByName,
  formatSectLabel,
  frameHasBakedClanCrest,
  frameKeyForCard,
  frameUrlForCard,
  gainedSectBadge,
  getLocalizedCard,
  isImbuedVirtue,
  parseCardText,
  pathSvgUrl,
  POWER_SQUARE_VIEWBOX,
  printedSectOf,
  resolveEffectiveDisciplines,
  setCardCatalog,
  slimCard,
  sortCryptDisciplines,
  specialTypeIconUrl,
  stripCardMarkup,
  TIGHT_SQUARE_VIEWBOX,
  type KrcgCard,
} from '../src/core'

afterEach(() => {
  clearCardCatalog()
})

describe('@krcg/vtes-card/core assets and config', () => {
  it('defaults all asset URLs to https://static.krcg.org and derives overrides cleanly', () => {
    expect(DEFAULT_CARD_ASSETS).toEqual({
      staticBaseUrl: 'https://static.krcg.org',
      frameBaseUrl: 'https://static.krcg.org/frame',
      iconBaseUrl: 'https://static.krcg.org/svg/icon',
      artBaseUrl: 'https://static.krcg.org/art',
      svgBaseUrl: 'https://static.krcg.org/svg',
      cryptBackUrl: 'https://static.krcg.org/card/cardbackcrypt.webp',
      libraryBackUrl: 'https://static.krcg.org/card/cardbacklibrary.webp',
      vtesJsonUrl: 'https://static.krcg.org/data/v5/vtes.json',
    })

    const local = createCardAssets({ staticBaseUrl: 'http://127.0.0.1:8080/' })
    expect(local.frameBaseUrl).toBe('http://127.0.0.1:8080/frame')
    expect(local.iconBaseUrl).toBe('http://127.0.0.1:8080/svg/icon')
    expect(local.artBaseUrl).toBe('http://127.0.0.1:8080/art')
    expect(local.cryptBackUrl).toBe('http://127.0.0.1:8080/card/cardbackcrypt.webp')

    expect(cardBackUrl(true)).toBe('https://static.krcg.org/card/cardbackcrypt.webp')
    expect(cardBackUrl(false)).toBe('https://static.krcg.org/card/cardbacklibrary.webp')
    expect(costBadgeUrl('Blood')).toBe('https://static.krcg.org/svg/icon/blood-badge.svg')
    expect(costBadgeUrl('Pool')).toBe('https://static.krcg.org/svg/icon/pool-badge.svg')
    expect(costBadgeUrl('Conviction')).toBe(
      'https://static.krcg.org/svg/icon/conviction-badge.svg',
    )
    expect(specialTypeIconUrl('Conviction')).toBe(
      'https://static.krcg.org/svg/icon/conviction-badge.svg',
    )
  })

  it('derives /art/<slug>.webp from card.url and falls back to scan clipping when artBaseUrl is empty', () => {
    const theo = { url: 'https://static.krcg.org/card/theobellg2.jpg' }
    expect(artUrlForCard(theo)).toEqual({
      url: 'https://static.krcg.org/art/theobellg2.webp',
      preCropped: true,
    })

    const custom = createCardAssets({ artBaseUrl: 'http://localhost:9000/art/' })
    expect(artUrlForCard(theo, custom)).toEqual({
      url: 'http://localhost:9000/art/theobellg2.webp',
      preCropped: true,
    })

    const scanFallback = createCardAssets({ artBaseUrl: '' })
    expect(artUrlForCard(theo, scanFallback)).toEqual({
      url: 'https://static.krcg.org/card/theobellg2.jpg',
      preCropped: false,
    })
  })

  it('maps V5 clans, legacy clans, Imbued creeds, and twin-type library cards to frames and SVGs', () => {
    expect(frameKeyForCard({ kind: 'Crypt', clan: 'Toreador', types: ['Vampire'] })).toBe(
      'crypt_toreador',
    )
    expect(frameUrlForCard({ kind: 'Crypt', clan: 'Toreador', types: ['Vampire'] })).toBe(
      'https://static.krcg.org/frame/crypt_toreador.webp',
    )
    expect(frameKeyForCard({ kind: 'Crypt', clan: 'Baali', types: ['Vampire'] })).toBe('crypt_baali')
    expect(frameKeyForCard({ kind: 'Crypt', clan: 'Gangrel antitribu', types: ['Vampire'] })).toBe(
      'crypt_gangrel_antitribu',
    )
    expect(frameKeyForCard({ kind: 'Crypt', clan: 'Martyr', types: ['Imbued'] })).toBe(
      'crypt_imbued',
    )
    expect(frameKeyForCard({ kind: 'Library', types: ['Conviction'] })).toBe('lib_conviction')
    expect(frameKeyForCard({ kind: 'Library', types: ['Power'] })).toBe('lib_power')
    expect(frameKeyForCard({ kind: 'Library', types: ['Reaction', 'Combat'] })).toBe(
      'lib_combat_reaction',
    )
    expect(frameKeyForCard({ kind: 'Library', types: ['Political Action'] })).toBe(
      'lib_political_action',
    )
    expect(frameHasBakedClanCrest({ kind: 'Crypt', clan: 'Toreador', types: ['Vampire'] })).toBe(
      false,
    )
    expect(frameHasBakedClanCrest({ kind: 'Crypt', clan: 'Gangrel', types: ['Vampire'] })).toBe(
      false,
    )
    expect(frameHasBakedClanCrest({ kind: 'Crypt', clan: 'Baali', types: ['Vampire'] })).toBe(true)
    expect(
      frameHasBakedClanCrest({ kind: 'Crypt', clan: 'Gangrel antitribu', types: ['Vampire'] }),
    ).toBe(true)
    expect(frameHasBakedClanCrest({ kind: 'Crypt', clan: 'Martyr', types: ['Imbued'] })).toBe(false)
    expect(isImbuedVirtue('jud')).toBe(true)
    expect(isImbuedVirtue('dom')).toBe(false)

    expect(clanSvgUrl('Ahrimane')).toBe('https://static.krcg.org/svg/clan/ahrimanes.svg')
    expect(clanSvgUrl('Daughter of Cacophony')).toBe(
      'https://static.krcg.org/svg/clan/daughtersofcacophony.svg',
    )
    expect(clanSvgUrl('Harbinger of Skulls')).toBe(
      'https://static.krcg.org/svg/clan/harbingersofskulls.svg',
    )
    expect(clanSvgUrl('Abomination')).toBe('https://static.krcg.org/svg/clan/abominations.svg')
    expect(clanSvgUrl('Gargoyle')).toBe('https://static.krcg.org/svg/clan/gargoyles.svg')
    expect(disciplineSvgUrl('jud', true)).toBe('https://static.krcg.org/svg/disc/inf/jus.svg')
    expect(disciplineSvgUrl('viz', false)).toBe('https://static.krcg.org/svg/disc/inf/vin.svg')
    expect(disciplineSvgUrl('fli', false)).toBe('https://static.krcg.org/svg/disc/inf/flight.svg')
    expect(disciplineSvgUrl('flight', true)).toBe('https://static.krcg.org/svg/disc/inf/flight.svg')
    expect(disciplineSvgUrl('dom', true)).toBe('https://static.krcg.org/svg/disc/sup/dom.svg')
    expect(cardTypeSvgUrl('Action Modifier')).toBe(
      'https://static.krcg.org/svg/icon/modifier.svg',
    )
    expect(cardTypeSvgUrl('Political Action')).toBe(
      'https://static.krcg.org/svg/icon/political.svg',
    )
    expect(pathSvgUrl('Caine')).toBe('https://static.krcg.org/svg/path/caine.svg')
    expect(pathSvgUrl('Cathari')).toBe('https://static.krcg.org/svg/path/cathari.svg')
    expect(pathSvgUrl('Death and the Soul')).toBe('https://static.krcg.org/svg/path/death.svg')
    expect(pathSvgUrl('Power and the Inner Voice')).toBe(
      'https://static.krcg.org/svg/path/power.svg',
    )
  })
})

describe('@krcg/vtes-card/core text, disciplines, i18n, and svgCache', () => {
  it('sorts crypt disciplines Inferior A-Z on top, Superior A-Z below, with gained flags', () => {
    expect(sortCryptDisciplines(['DOM', 'pre', 'AUS', 'cel'])).toEqual([
      { code: 'cel', superior: false },
      { code: 'pre', superior: false },
      { code: 'aus', superior: true },
      { code: 'dom', superior: true },
    ])

    expect(
      resolveEffectiveDisciplines(
        ['CEL', 'aus'],
        [
          { discipline: 'aus', superior: true },
          { discipline: 'cel', superior: true },
          { discipline: 'obf', superior: false },
        ],
      ),
    ).toEqual([
      { code: 'obf', superior: false, gained: true },
      { code: 'aus', superior: true, gained: true },
      { code: 'cel', superior: true, gained: false },
    ])

    // Non-crypt minion (e.g. The Great Beast) with chosen disciplines.
    expect(
      resolveEffectiveDisciplines(undefined, [
        { discipline: 'pot', superior: false },
        { discipline: 'ani', superior: false },
      ]),
    ).toEqual([
      { code: 'ani', superior: false, gained: true },
      { code: 'pot', superior: false, gained: true },
    ])

    // Contested vampire falls back to printed disciplines.
    expect(resolveEffectiveDisciplines(['CEL', 'aus'], [], true)).toEqual([
      { code: 'aus', superior: false, gained: false },
      { code: 'cel', superior: true, gained: false },
    ])
  })

  it('parses V5 library text hierarchy, inline tokens, and crypt bonuses', () => {
    const lib = parseCardText(
      'Requires a Camarilla vampire.\n[dom] (D) Bleed (+1 bleed).\n[DOM] [ACTION] [2 CONVICTION]',
      'Library',
    )
    expect(lib.map((p) => p.style)).toEqual(['requirement', 'inferior', 'superior'])
    expect(lib[1]!.tokens.some((t) => t.kind === 'directed')).toBe(true)
    expect(lib[1]!.tokens.some((t) => t.kind === 'italic')).toBe(true)
    expect(lib[2]!.tokens).toContainEqual({ kind: 'type', code: 'Action' })
    expect(lib[2]!.tokens).toContainEqual({ kind: 'conviction', count: 2 })

    const crypt = parseCardText('Camarilla Ventrue Prince: +1 bleed. Red List.', 'Crypt')
    expect(crypt[0]!.tokens.filter((t) => t.kind === 'bold').map((t) => t.text)).toEqual([
      'Camarilla Ventrue Prince:',
      '+1 bleed.',
      'Red List.',
    ])
    const slave = parseCardText(
      'Sabbat. Tremere antitribu slave: Visceratika cards cost 1 less blood.',
      'Crypt',
    )
    expect(slave[0]!.tokens[0]).toEqual({
      kind: 'bold',
      text: 'Sabbat. Tremere antitribu slave:',
    })
    const anna = parseCardText(
      'Anna may move 2 blood from the blood bank to any vampire as a +1 stealth action.',
      'Crypt',
    )
    expect(anna[0]!.tokens.filter((t) => t.kind === 'bold')).toEqual([])
    expect(stripCardMarkup('Only if <Blood Doll> is in play.')).toBe(
      'Only if Blood Doll is in play.',
    )

    const shortMetrics = computeTextMetrics('[dom] (D) Bleed with +2 bleed.', 'Library')
    expect(shortMetrics.dense).toBe(false)
    expect(shortMetrics.padXPct).toBe(4.8)
    expect(shortMetrics.padYPct).toBe(4.2)

    const dense = computeTextMetrics('x '.repeat(220), 'Library')
    expect(dense.dense).toBe(true)
    expect(dense.padXPct).toBe(2.2)
    expect(dense.padYPct).toBe(1.0)

    const advancedCam = { kind: 'Crypt', text: 'Advanced, Camarilla: +1 bleed.' }
    expect(printedSectOf(advancedCam)).toBe('camarilla')
    expect(gainedSectBadge('camarilla', advancedCam)).toBeNull()
    expect(gainedSectBadge('sabbat', advancedCam)).toBe('Sabbat')
    expect(gainedSectBadge(null, advancedCam)).toBeNull()
    expect(gainedSectBadge('unknown', advancedCam)).toBeNull()
    const embrace = { kind: 'Library', text: 'Put this card in play as a 1-capacity vampire.' }
    expect(printedSectOf(embrace)).toBeNull()
    expect(gainedSectBadge('anarch', embrace)).toBe('Anarch')
    expect(formatSectLabel('sabbat')).toBe('Sabbat')
    expect(formatSectLabel('unknown')).toBeNull()
  })

  it('resolves localized name/text from v5 i18n and name lookup', () => {
    const raw = {
      id: 100029,
      printed_name: 'Aid from Bats',
      kind: 'Library',
      url: 'https://static.krcg.org/card/aidfrombats.jpg',
      types: ['Combat'],
      text: '[ani] Strike: 1R damage, with 1 optional maneuver.',
      i18n: {
        fr: {
          name: 'Aide des chauves-souris',
          text: '[ani] Frapper à toute portée : 1 point de dégâts.',
        },
      },
    }
    const card: KrcgCard = slimCard(raw)
    setCardCatalog([card])

    expect(findCardByName('aid from bats')?.id).toBe(100029)
    expect(getLocalizedCard(card, 'fr')).toEqual({
      name: 'Aide des chauves-souris',
      text: '[ani] Frapper à toute portée : 1 point de dégâts.',
    })
    expect(getLocalizedCard(card, 'fr-FR').name).toBe('Aide des chauves-souris')
    expect(getLocalizedCard(card, 'de').name).toBe('Aid from Bats')
    expect(cardDisplayName(100029, undefined, 'fr')).toBe('Aide des chauves-souris')
  })

  it('tightens default KRCG SVG viewBox for square and power icons', () => {
    const raw = '<svg viewBox="-10 0 1010 1000"><path d="M0 0"/></svg>'
    expect(extractSvgMarkup(raw, true)?.viewBox).toBe(TIGHT_SQUARE_VIEWBOX)
    expect(extractSvgMarkup(raw, 'power')?.viewBox).toBe(POWER_SQUARE_VIEWBOX)
    expect(extractSvgMarkup(raw, false)?.viewBox).toBe('-10 0 1010 1000')
  })
})
