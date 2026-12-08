import { describe, expect, it } from 'vitest'
import {
  cardBackUrl,
  cardTypeSvgUrl,
  clanSvgUrl,
  disciplineSvgUrl,
  frameHasBakedClanCrest,
  frameKeyForCard,
  isImbuedVirtue,
  pathSvgUrl,
} from '../src/lib/cards/assets'
import {
  computeTextMetrics,
  formatSectLabel,
  gainedSectBadge,
  parseCardText,
  printedSectOf,
  stripCardMarkup,
} from '../src/lib/cards/cardText'
import { resolveEffectiveDisciplines, sortCryptDisciplines } from '../src/lib/cards/catalog'
import { extractSvgMarkup, TIGHT_SQUARE_VIEWBOX } from '../src/lib/cards/svgCache'

describe('4-layer card compositor logic', () => {
  it('sorts crypt disciplines Inferior A-Z on top, Superior A-Z below', () => {
    const sorted = sortCryptDisciplines(['DOM', 'pre', 'AUS', 'cel', 'OBF', 'ani'])
    expect(sorted).toEqual([
      { code: 'ani', superior: false },
      { code: 'cel', superior: false },
      { code: 'pre', superior: false },
      { code: 'aus', superior: true },
      { code: 'dom', superior: true },
      { code: 'obf', superior: true },
    ])
  })

  it('resolves effective MinionView.disciplines with gained/upgraded flags and contested fallback', () => {
    // Printed: CEL, PRE, aus, dom; live adds obf and upgrades aus to superior.
    const live = [
      { discipline: 'aus', superior: true },
      { discipline: 'cel', superior: true },
      { discipline: 'dom', superior: false },
      { discipline: 'obf', superior: false },
      { discipline: 'pre', superior: true },
    ]
    expect(resolveEffectiveDisciplines(['CEL', 'PRE', 'aus', 'dom'], live, false)).toEqual([
      { code: 'dom', superior: false, gained: false },
      { code: 'obf', superior: false, gained: true },
      { code: 'aus', superior: true, gained: true },
      { code: 'cel', superior: true, gained: false },
      { code: 'pre', superior: true, gained: false },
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

  it('parses V5 library text hierarchy: requirement bold, [inf] normal, [SUP] bold, (D), italics', () => {
    const text =
      'Requires a Camarilla vampire.\n' +
      '[dom] \u24b9 Bleed with +2 bleed (this action cannot be redirected).\n' +
      '[DOM] +1 stealth action. Add 3 blood to a younger vampire.'
    const paras = parseCardText(text, 'Library')
    expect(paras).toHaveLength(3)
    expect(paras[0]!.style).toBe('requirement')
    expect(paras[1]!.style).toBe('inferior')
    expect(paras[2]!.style).toBe('superior')

    const infTokens = paras[1]!.tokens
    expect(infTokens.some((t) => t.kind === 'disc' && t.code === 'dom' && !t.superior)).toBe(true)
    expect(infTokens.some((t) => t.kind === 'directed')).toBe(true)
    expect(infTokens.some((t) => t.kind === 'italic' && t.text.includes('redirected'))).toBe(true)

    const supTokens = paras[2]!.tokens
    expect(supTokens.some((t) => t.kind === 'disc' && t.code === 'dom' && t.superior)).toBe(true)
  })

  it('strips KRCG v5 angle-bracket card references cleanly', () => {
    expect(stripCardMarkup('Only if <Nefertiti> is ready and <Blood Doll> is in play.')).toBe(
      'Only if Nefertiti is ready and Blood Doll is in play.',
    )
  })

  it('tightens padding automatically when dense library text shrinks below 80% of cap', () => {
    const shortMetrics = computeTextMetrics('[dom] (D) Bleed with +2 bleed.', 'Library')
    expect(shortMetrics.dense).toBe(false)
    expect(shortMetrics.padXPct).toBe(4.8)
    expect(shortMetrics.padYPct).toBe(4.2)

    const denseText =
      'Unique master. Put this card in play with 2 life counters. During your unlock phase, you may burn 1 life counter to draw 1 card or gain 1 pool. '.repeat(3)
    const denseMetrics = computeTextMetrics(denseText, 'Library')
    expect(denseMetrics.dense).toBe(true)
    expect(denseMetrics.fontScale).toBeLessThan(0.8)
    expect(denseMetrics.padXPct).toBe(2.2)
    expect(denseMetrics.padYPct).toBe(1.0)
  })

  it('tightens square KRCG SVG viewBox from -10 0 1010 1000 to 84 84 832 832', () => {
    const raw =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-10 0 1010 1000"><path d="M0 0"/></svg>'
    const tight = extractSvgMarkup(raw, true)
    expect(tight?.viewBox).toBe(TIGHT_SQUARE_VIEWBOX)
    expect(tight?.inner).toBe('<path d="M0 0"/>')

    const preserved = extractSvgMarkup(raw, false)
    expect(preserved?.viewBox).toBe('-10 0 1010 1000')
  })

  it('maps every V5 clan, legacy clan, Imbued creed, and twin-type library card to a valid frame key', () => {
    expect(frameKeyForCard({ kind: 'Crypt', clan: 'Toreador', types: ['Vampire'] })).toBe(
      'crypt_toreador',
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
    expect(cardBackUrl(true)).toMatch(/\/cards\/back_crypt\.webp$/)
    expect(cardBackUrl(false)).toMatch(/\/cards\/back_library\.webp$/)
  })

  it('translates inline card-type and conviction tokens in rules text', () => {
    const paras = parseCardText(
      '[ACTION] [1 CONVICTION] +1 stealth action. [2 CONVICTION] [COMBAT]',
      'Library',
    )
    expect(paras[0]!.tokens.filter((t) => t.kind === 'type')).toEqual([
      { kind: 'type', code: 'Action' },
      { kind: 'type', code: 'Combat' },
    ])
    expect(paras[0]!.tokens.filter((t) => t.kind === 'conviction')).toEqual([
      { kind: 'conviction', count: 1 },
      { kind: 'conviction', count: 2 },
    ])
  })

  it('bolds vampire sect/title prefix and printed bonuses/traits', () => {
    const paras = parseCardText(
      'Camarilla Ventrue Inner Circle: +2 bleed. Red List. Infernal.',
      'Crypt',
    )
    const bolds = paras[0]!.tokens.filter((t) => t.kind === 'bold').map((t) => t.text)
    expect(bolds).toEqual([
      'Camarilla Ventrue Inner Circle:',
      '+2 bleed.',
      'Red List.',
      'Infernal.',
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
      'Anna may move 2 blood from the blood bank to any vampire as a +1 stealth action. During your unlock phase, you may look at the top three cards of your library.',
      'Crypt',
    )
    expect(anna[0]!.tokens.filter((t) => t.kind === 'bold')).toEqual([])
  })

  it('resolves KRCG SVG overrides for pluralized clans and Imbued virtues', () => {
    expect(clanSvgUrl('Ahrimane')).toMatch(/\/clan\/ahrimanes\.svg$/)
    expect(clanSvgUrl('Daughter of Cacophony')).toMatch(/\/clan\/daughtersofcacophony\.svg$/)
    expect(clanSvgUrl('Harbinger of Skulls')).toMatch(/\/clan\/harbingersofskulls\.svg$/)
    expect(clanSvgUrl('Abomination')).toMatch(/\/clan\/abominations\.svg$/)
    expect(clanSvgUrl('Gargoyle')).toMatch(/\/clan\/gargoyles\.svg$/)
    expect(disciplineSvgUrl('jud', false)).toMatch(/\/disc\/inf\/jus\.svg$/)
    expect(disciplineSvgUrl('viz', false)).toMatch(/\/disc\/inf\/vin\.svg$/)
    expect(disciplineSvgUrl('fli', false)).toMatch(/\/disc\/inf\/flight\.svg$/)
    expect(disciplineSvgUrl('flight', true)).toMatch(/\/disc\/inf\/flight\.svg$/)
    expect(disciplineSvgUrl('dom', true)).toMatch(/\/disc\/sup\/dom\.svg$/)
    expect(cardTypeSvgUrl('Action Modifier')).toMatch(/\/icon\/modifier\.svg$/)
    expect(cardTypeSvgUrl('Political Action')).toMatch(/\/icon\/political\.svg$/)
    expect(pathSvgUrl('Caine')).toMatch(/\/path\/caine\.svg$/)
    expect(pathSvgUrl('Cathari')).toMatch(/\/path\/cathari\.svg$/)
    expect(pathSvgUrl('Death and the Soul')).toMatch(/\/path\/death\.svg$/)
    expect(pathSvgUrl('Power and the Inner Voice')).toMatch(
      /\/path\/power\.svg$/,
    )
  })

  it('shows a gained-sect badge when live sect differs from printed sect and omits matching printed sect', () => {
    const nakhthorheb = {
      kind: 'Crypt',
      text: 'Independent: Nakhthorheb gets +1 bleed when bleeding your prey.',
    }
    expect(printedSectOf(nakhthorheb)).toBe('independent')
    expect(gainedSectBadge('anarch', nakhthorheb)).toBe('Anarch')
    expect(gainedSectBadge('independent', nakhthorheb)).toBeNull()
    expect(gainedSectBadge(null, nakhthorheb)).toBeNull()
    expect(gainedSectBadge('unknown', nakhthorheb)).toBeNull()

    const advancedCamarilla = {
      kind: 'Crypt',
      text: 'Advanced, Camarilla: +1 stealth.',
    }
    expect(printedSectOf(advancedCamarilla)).toBe('camarilla')
    expect(gainedSectBadge('camarilla', advancedCamarilla)).toBeNull()
    expect(gainedSectBadge('sabbat', advancedCamarilla)).toBe('Sabbat')

    const embrace = {
      kind: 'Library',
      text: 'Put this card in play as a 1-capacity vampire.',
    }
    expect(printedSectOf(embrace)).toBeNull()
    expect(gainedSectBadge('anarch', embrace)).toBe('Anarch')
    expect(formatSectLabel('anarch')).toBe('Anarch')
    expect(formatSectLabel('unknown')).toBeNull()
  })
})
