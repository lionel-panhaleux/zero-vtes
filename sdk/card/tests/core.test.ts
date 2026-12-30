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
  ADV_VIEWBOX,
  extractSvgMarkup,
  findCardByName,
  formatSectLabel,
  frameHasBakedClanCrest,
  frameKeyForCard,
  frameUrlForCard,
  gainedSectBadge,
  getLocalizedCard,
  isImbuedVirtue,
  libraryTypeGroupsForCard,
  parseCardText,
  parseRulingText,
  pathSvgUrl,
  POWER_SQUARE_VIEWBOX,
  printedSectOf,
  resolvedCardTextLang,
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
      { code: 'obf', superior: false, gained: true, upgraded: false },
      { code: 'aus', superior: true, gained: true, upgraded: true },
      { code: 'cel', superior: true, gained: false, upgraded: false },
    ])

    // Non-crypt minion (e.g. The Great Beast) with chosen disciplines.
    expect(
      resolveEffectiveDisciplines(undefined, [
        { discipline: 'pot', superior: false },
        { discipline: 'ani', superior: false },
      ]),
    ).toEqual([
      { code: 'ani', superior: false, gained: true, upgraded: false },
      { code: 'pot', superior: false, gained: true, upgraded: false },
    ])

    // Contested vampire falls back to printed disciplines.
    expect(resolveEffectiveDisciplines(['CEL', 'aus'], [], true)).toEqual([
      { code: 'aus', superior: false, gained: false, upgraded: false },
      { code: 'cel', superior: true, gained: false, upgraded: false },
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

  it('normalizes BCP-47 tags and falls back to English when translations or texts are missing', () => {
    const alastor = slimCard({
      id: 100038,
      printed_name: 'Alastor',
      kind: 'Library',
      url: 'https://static.krcg.org/card/alastor.jpg',
      types: ['Political Action'],
      text: 'Requires a justicar or Inner Circle member.',
      i18n: {
        fr: { name: 'Alastor', text: 'Requiert un justicar ou un membre du Cercle intérieur.' },
        es: { name: 'Alastor', text: 'Requiere a un justicar o miembro del Círculo Interior.' },
        pt: { name: 'Alastor (PT)', text: 'Requer um justicar ou membro do Círculo Interno.' },
        'pt-BR': { name: 'Alastor (BR)', text: 'Requer um justicar ou membro do Círculo Interior.' },
        it: { name: 'Alastor (IT)', text: 'Richiede un justicar o un membro del Circolo Interno.' },
      },
    })
    const theo = slimCard({
      id: 201362,
      printed_name: 'Theo Bell',
      suffix: 'G2',
      kind: 'Crypt',
      url: 'https://static.krcg.org/card/theobellg2.jpg',
      types: ['Vampire'],
      text: 'Camarilla: Theo may enter combat.',
      i18n: {
        fr: { name: 'Théo Bell', text: 'Camarilla : Théo peut entrer en combat.' },
        pt: { name: 'Theo Bell PT', text: 'Camarilla: Theo pode entrar em combate.' },
      },
    })
    const nameOnlyFr = slimCard({
      id: 100900,
      printed_name: "Heaven's Gate",
      kind: 'Library',
      url: 'https://static.krcg.org/card/heavensgate.jpg',
      types: ['Reaction'],
      text: 'Only usable by a ready unlocked vampire.',
      i18n: {
        fr: { name: 'Porte du Paradis', text: '' },
      },
    })
    setCardCatalog([alastor, theo, nameOnlyFr])

    // Exact regional match beats base tag; base tag catches regional requests
    // when exact is absent.
    expect(cardDisplayName(100038, undefined, 'pt-BR')).toBe('Alastor (BR)')
    expect(cardDisplayName(100038, undefined, 'pt_BR')).toBe('Alastor (BR)')
    expect(cardDisplayName(100038, undefined, 'pt')).toBe('Alastor (PT)')
    expect(cardDisplayName(201362, undefined, 'pt-BR')).toBe('Theo Bell PT (G2)')
    expect(cardDisplayName(201362, undefined, 'fr-FR')).toBe('Théo Bell (G2)')
    expect(cardDisplayName(201362, undefined, 'es')).toBe('Theo Bell (G2)')
    expect(cardDisplayName(201362, undefined, 'it')).toBe('Theo Bell (G2)')
    expect(cardDisplayName(100038, undefined, 'en-US')).toBe('Alastor')
    expect(cardDisplayName(100038, undefined, 'it')).toBe('Alastor (IT)')

    // Mixed-case i18n keys on hand-built cards (bypassing slimCard) also match.
    const rawPtBr: KrcgCard = {
      ...theo,
      i18n: { 'pt-BR': { name: 'Théo BR', text: 'Camarilla: texto.' } },
    }
    expect(getLocalizedCard(rawPtBr, 'pt-BR').name).toBe('Théo BR')
    expect(resolvedCardTextLang(rawPtBr, 'pt-BR')).toBe('pt-br')

    // Name-only translation (empty text in KRCG) keeps localized name but
    // resolves text lang to 'en'.
    expect(getLocalizedCard(nameOnlyFr, 'fr')).toEqual({
      name: 'Porte du Paradis',
      text: 'Only usable by a ready unlocked vampire.',
    })
    expect(resolvedCardTextLang(nameOnlyFr, 'fr')).toBe('en')
    expect(resolvedCardTextLang(theo, 'pt-BR')).toBe('pt')
    expect(resolvedCardTextLang(theo, 'it')).toBe('en')
    expect(resolvedCardTextLang(alastor, 'en')).toBe('en')
  })

  it('localizes library side-column card-type labels only when localized text exists', () => {
    const mkLib = (types: string[], i18n?: KrcgCard['i18n']): KrcgCard => ({
      id: 1,
      printed_name: 'Test Card',
      kind: 'Library',
      url: 'https://static.krcg.org/card/test.jpg',
      types,
      text: 'English text.',
      i18n,
    })

    const allTranslated = mkLib(['Political Action'], {
      fr: { name: 'Test FR', text: 'Texte français.' },
      es: { name: 'Test ES', text: 'Texto español.' },
      pt: { name: 'Test PT', text: 'Texto português.' },
      it: { name: 'Test IT', text: 'Testo italiano.' },
      de: { name: 'Test DE', text: 'Deutscher Text.' },
    })

    expect(libraryTypeGroupsForCard(allTranslated, 'en')).toEqual([
      { icons: ['Action', 'Political Action'], lines: ['POLITICAL', 'ACTION'], sub: '1 Vote' },
    ])
    expect(libraryTypeGroupsForCard(allTranslated, 'fr')).toEqual([
      { icons: ['Action', 'Political Action'], lines: ['ACTION', 'POLITIQUE'], sub: '1 voix' },
    ])
    expect(libraryTypeGroupsForCard(allTranslated, 'es')).toEqual([
      { icons: ['Action', 'Political Action'], lines: ['ACCIÓN', 'POLÍTICA'], sub: '1 voto' },
    ])
    expect(libraryTypeGroupsForCard(allTranslated, 'pt-BR')).toEqual([
      { icons: ['Action', 'Political Action'], lines: ['AÇÃO', 'POLÍTICA'], sub: '1 Voto' },
    ])
    expect(libraryTypeGroupsForCard(allTranslated, 'it')).toEqual([
      { icons: ['Action', 'Political Action'], lines: ['AZIONE', 'POLITICA'], sub: '1 voto' },
    ])
    // Unsupported language falls back to English side-column labels.
    expect(libraryTypeGroupsForCard(allTranslated, 'de')).toEqual([
      { icons: ['Action', 'Political Action'], lines: ['POLITICAL', 'ACTION'], sub: '1 Vote' },
    ])

    // Untranslated and name-only cards keep English side-column labels so cards
    // never mix languages.
    const untranslated = mkLib(['Master'])
    expect(libraryTypeGroupsForCard(untranslated, 'fr')).toEqual([
      { icons: [], lines: ['MASTER'] },
    ])
    expect(libraryTypeGroupsForCard(untranslated, 'es')).toEqual([
      { icons: [], lines: ['MASTER'] },
    ])

    const nameOnly = mkLib(['Equipment'], { fr: { name: 'Magnum .44', text: '' } })
    expect(libraryTypeGroupsForCard(nameOnly, 'fr')).toEqual([
      { icons: ['Action', 'Equipment'], lines: ['EQUIP', 'ACTION'] },
    ])

    // Verify all library card types and combo cards across fr, es, pt-BR, it.
    const localized = (types: string[]) =>
      mkLib(types, {
        fr: { text: 'fr' },
        es: { text: 'es' },
        pt: { text: 'pt' },
        it: { text: 'it' },
      })

    expect(libraryTypeGroupsForCard(localized(['Master']), 'fr')[0]!.lines).toEqual(['MAÎTRE'])
    expect(libraryTypeGroupsForCard(localized(['Master']), 'es')[0]!.lines).toEqual(['HERIL'])
    expect(libraryTypeGroupsForCard(localized(['Master']), 'pt-BR')[0]!.lines).toEqual(['MESTRE'])
    expect(libraryTypeGroupsForCard(localized(['Master']), 'it')[0]!.lines).toEqual(['DOMINUS'])

    expect(libraryTypeGroupsForCard(localized(['Ally']), 'fr')[0]!.lines).toEqual([
      'ACTION',
      'RECRUTEMENT',
    ])
    expect(libraryTypeGroupsForCard(localized(['Ally']), 'es')[0]!.lines).toEqual([
      'ACCIÓN DE',
      'RECLUTAR',
    ])
    expect(libraryTypeGroupsForCard(localized(['Ally']), 'pt-BR')[0]!.lines).toEqual([
      'AÇÃO DE',
      'RECRUTAR',
    ])
    expect(libraryTypeGroupsForCard(localized(['Ally']), 'it')[0]!.lines).toEqual([
      'AZIONE DI',
      'RECLUTARE',
    ])

    expect(libraryTypeGroupsForCard(localized(['Equipment']), 'fr')[0]!.lines).toEqual([
      'ACTION',
      'ÉQUIPEMENT',
    ])
    expect(libraryTypeGroupsForCard(localized(['Equipment']), 'es')[0]!.lines).toEqual([
      'ACCIÓN DE',
      'EQUIPARSE',
    ])
    expect(libraryTypeGroupsForCard(localized(['Equipment']), 'pt-BR')[0]!.lines).toEqual([
      'AÇÃO DE',
      'EQUIPAR',
    ])
    expect(libraryTypeGroupsForCard(localized(['Equipment']), 'it')[0]!.lines).toEqual([
      'AZIONE DI',
      'EQUIPAGGIARE',
    ])

    expect(libraryTypeGroupsForCard(localized(['Retainer']), 'fr')[0]!.lines).toEqual([
      'ACTION',
      'EMPLOI',
    ])
    expect(libraryTypeGroupsForCard(localized(['Retainer']), 'es')[0]!.lines).toEqual([
      'ACCIÓN DE',
      'EMPLEAR',
    ])
    expect(libraryTypeGroupsForCard(localized(['Retainer']), 'pt-BR')[0]!.lines).toEqual([
      'AÇÃO DE',
      'EMPREGAR',
    ])
    expect(libraryTypeGroupsForCard(localized(['Retainer']), 'it')[0]!.lines).toEqual([
      'AZIONE DI',
      'IMPIEGARE',
    ])

    expect(libraryTypeGroupsForCard(localized(['Action Modifier', 'Reaction']), 'fr')).toEqual([
      { icons: ['Action Modifier'], lines: ['MODIFICATEUR'] },
      { icons: ['Reaction'], lines: ['RÉACTION'] },
    ])
    expect(libraryTypeGroupsForCard(localized(['Event']), 'fr')[0]!.lines).toEqual(['ÉVÉNEMENT'])
    expect(libraryTypeGroupsForCard(localized(['Power']), 'es')[0]!.lines).toEqual([
      'ACCIÓN DE',
      'PODER',
    ])
    expect(libraryTypeGroupsForCard(localized(['Conviction']), 'pt-BR')[0]!.lines).toEqual([
      'CONVICÇÃO',
    ])
    expect(libraryTypeGroupsForCard(localized(['Combat']), 'it')[0]!.lines).toEqual([
      'COMBATTIMENTO',
    ])

    // Crypt cards produce no library type groups.
    expect(
      libraryTypeGroupsForCard(
        { kind: 'Crypt', types: ['Vampire'], i18n: { fr: { text: 'Camarilla :' } } },
        'fr',
      ),
    ).toEqual([])
  })

  it('tightens default KRCG SVG viewBox for square, power, and adv icons', () => {
    const raw = '<svg viewBox="-10 0 1010 1000"><path d="M0 0"/></svg>'
    expect(extractSvgMarkup(raw, true)?.viewBox).toBe(TIGHT_SQUARE_VIEWBOX)
    expect(extractSvgMarkup(raw, 'power')?.viewBox).toBe(POWER_SQUARE_VIEWBOX)
    expect(extractSvgMarkup(raw, 'adv')?.viewBox).toBe(ADV_VIEWBOX)
    expect(extractSvgMarkup(raw, false)?.viewBox).toBe('-10 0 1010 1000')
  })

  it('preserves slimmed KRCG rulings and tokenizes card refs, symbols, and citations', () => {
    const card = slimCard({
      id: 100790,
      printed_name: 'Freak Drive',
      kind: 'Library',
      url: 'https://static.krcg.org/card/freakdrive.jpg',
      types: ['Action Modifier'],
      text: 'Only usable after action resolution.',
      rulings: [
        {
          text: 'Can be played with [FOR] after {101989|Toreador Grand Ball} resolves as an [ACTION] (D) or [POWER] [1 CONVICTION]. [LSJ 20011022]',
          group: 'Timing',
          reminder: true,
          references: [
            {
              text: '[LSJ 20011022]',
              label: 'LSJ 20011022',
              url: 'https://usenet.krcg.org/t/example/#m1',
            },
            {
              text: '[ANK 20200101]',
              label: 'ANK 20200101',
              url: 'javascript:alert(1)',
            },
          ],
          cards: [{ id: 101989, printed_name: 'Toreador Grand Ball' }],
          symbols: [{ text: '[FOR]', symbol: 'F' }],
        },
        { text: '   ' },
      ],
    })

    expect(card.rulings).toEqual([
      {
        text: 'Can be played with [FOR] after {101989|Toreador Grand Ball} resolves as an [ACTION] (D) or [POWER] [1 CONVICTION]. [LSJ 20011022]',
        group: 'Timing',
        reminder: true,
        references: [
          {
            text: '[LSJ 20011022]',
            label: 'LSJ 20011022',
            url: 'https://usenet.krcg.org/t/example/#m1',
          },
          {
            text: '[ANK 20200101]',
            label: 'ANK 20200101',
          },
        ],
      },
    ])

    const tokens = parseRulingText(card.rulings![0]!)
    expect(tokens).toEqual([
      { kind: 'text', text: 'Can be played with ' },
      { kind: 'disc', code: 'for', superior: true },
      { kind: 'text', text: ' after ' },
      { kind: 'card', id: 101989, name: 'Toreador Grand Ball' },
      { kind: 'text', text: ' resolves as an ' },
      { kind: 'type', code: 'Action' },
      { kind: 'text', text: ' ' },
      { kind: 'directed' },
      { kind: 'text', text: ' or ' },
      { kind: 'type', code: 'Power' },
      { kind: 'text', text: ' ' },
      { kind: 'conviction', count: 1 },
      { kind: 'text', text: '. ' },
      { kind: 'ref', label: 'LSJ 20011022', url: 'https://usenet.krcg.org/t/example/#m1' },
      { kind: 'text', text: ' ' },
      { kind: 'ref', label: 'ANK 20200101' },
    ])
  })
})
