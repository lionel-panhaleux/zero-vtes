import { describe, expect, it } from 'vitest'
import type { CatalogDeck, TaughtDeck } from '@krcg/zvtes-client'
import type { KrcgCard } from '../src/lib/cards/catalog'
import {
  buildDeckPreview,
  compareLibraryTypeLabels,
  defaultPreviewCardId,
  filterTeachBotDecks,
  libraryTypeLabel,
  pickDeckForSupertype,
  resolveLoupeCardId,
} from '../src/lib/game/decks'

function makeCard(overrides: Partial<KrcgCard> & Pick<KrcgCard, 'id' | 'printed_name' | 'kind'>): KrcgCard {
  return {
    url: '',
    types: overrides.kind === 'Crypt' ? ['Vampire'] : ['Action'],
    text: '',
    ...overrides,
  }
}

const FIXTURE_CARDS = new Map<number, KrcgCard>([
  [200001, makeCard({ id: 200001, printed_name: 'Arika', kind: 'Crypt', capacity: 11, clan: 'Ventrue', group: 'G2' })],
  [200002, makeCard({ id: 200002, printed_name: 'Marcus Vitel', kind: 'Crypt', capacity: 10, clan: 'Ventrue', group: 'G4' })],
  [200003, makeCard({ id: 200003, printed_name: 'Queen Anne', kind: 'Crypt', capacity: 10, clan: 'Ventrue', group: 'G2' })],
  [200004, makeCard({ id: 200004, printed_name: 'Democritus', kind: 'Crypt', capacity: 10, clan: 'Ventrue', group: 'G2' })],
  [200005, makeCard({ id: 200005, printed_name: 'Lodins', suffix: 'G5', kind: 'Crypt', capacity: 5, clan: 'Ventrue', group: 'G5' })],
  [100001, makeCard({ id: 100001, printed_name: 'Villein', kind: 'Library', types: ['Master'] })],
  [100002, makeCard({ id: 100002, printed_name: 'Dreams of the Sphinx', kind: 'Library', types: ['Master'] })],
  [100003, makeCard({ id: 100003, printed_name: 'Govern the Unaligned', kind: 'Library', types: ['Action'] })],
  [100004, makeCard({ id: 100004, printed_name: 'Parity Shift', kind: 'Library', types: ['Political Action'] })],
  [100005, makeCard({ id: 100005, printed_name: 'Deflection', kind: 'Library', types: ['Reaction'] })],
  [100006, makeCard({ id: 100006, printed_name: 'Conditioning', kind: 'Library', types: ['Action Modifier'] })],
  [100007, makeCard({ id: 100007, printed_name: 'Swallowed by the Night', kind: 'Library', types: ['Combat', 'Action Modifier'] })],
  [100008, makeCard({ id: 100008, printed_name: 'Majesty', kind: 'Library', types: ['Combat'] })],
  [100009, makeCard({ id: 100009, printed_name: 'Anthelios, The Red Star', kind: 'Library', types: ['Event'] })],
])

const lookup = (id: number): KrcgCard | undefined => FIXTURE_CARDS.get(id)

describe('decklist preview grouping, sorting, and counts', () => {
  it('sorts crypt by capacity desc, copy count desc, then name asc with weighted average capacity', () => {
    const summary = buildDeckPreview(
      {
        '200005': 2,
        '200002': 1,
        '200003': 3,
        '200004': 1,
        '200001': 2,
      },
      lookup,
    )

    expect(summary.cryptCount).toBe(9)
    expect(summary.libraryCount).toBe(0)
    expect(summary.totalCount).toBe(9)
    expect(summary.crypt.map((c) => [c.name, c.capacity, c.count])).toEqual([
      ['Arika', 11, 2],
      ['Queen Anne', 10, 3],
      ['Democritus', 10, 1],
      ['Marcus Vitel', 10, 1],
      ['Lodins (G5)', 5, 2],
    ])
    expect(summary.cryptAvgCap).toBeCloseTo(
      (2 * 11 + 3 * 10 + 1 * 10 + 1 * 10 + 2 * 5) / 9,
      6,
    )
  })

  it('groups library cards in canonical VTES type order, normalizes twin-type cards, and sorts cards alphabetically', () => {
    const summary = buildDeckPreview(
      {
        '100009': 1,
        '100008': 6,
        '100007': 4,
        '100006': 8,
        '100005': 7,
        '100004': 5,
        '100003': 10,
        '100001': 4,
        '100002': 2,
      },
      lookup,
    )

    expect(summary.cryptCount).toBe(0)
    expect(summary.libraryCount).toBe(47)
    expect(summary.totalCount).toBe(47)
    expect(summary.libraryGroups.map((g) => [g.type, g.count])).toEqual([
      ['Master', 6],
      ['Action', 10],
      ['Political Action', 5],
      ['Action Modifier', 8],
      ['Action Modifier / Combat', 4],
      ['Reaction', 7],
      ['Combat', 6],
      ['Event', 1],
    ])
    expect(summary.libraryGroups[0]!.cards.map((c) => [c.name, c.count])).toEqual([
      ['Dreams of the Sphinx', 2],
      ['Villein', 4],
    ])
    expect(libraryTypeLabel(['Combat', 'Action Modifier'])).toBe('Action Modifier / Combat')
    expect(compareLibraryTypeLabels('Action Modifier', 'Action Modifier / Combat')).toBeLessThan(0)
    expect(compareLibraryTypeLabels('Action Modifier / Combat', 'Reaction')).toBeLessThan(0)
  })

  it('handles empty lists, invalid entries, and unknown catalog ids gracefully', () => {
    const empty = buildDeckPreview(null, lookup)
    expect(empty).toEqual({
      cryptCount: 0,
      libraryCount: 0,
      totalCount: 0,
      cryptAvgCap: null,
      crypt: [],
      libraryGroups: [],
    })

    const partial = buildDeckPreview(
      {
        '200999': 2,
        '100999': 3,
        '100001': 0,
        '-5': 4,
        notAnId: 2,
      },
      lookup,
    )

    expect(partial.cryptCount).toBe(2)
    expect(partial.crypt[0]).toMatchObject({ id: 200999, name: '#200999', capacity: null, count: 2 })
    expect(partial.cryptAvgCap).toBeNull()
    expect(partial.libraryCount).toBe(3)
    expect(partial.libraryGroups).toEqual([
      {
        type: 'Other',
        count: 3,
        cards: [
          {
            id: 100999,
            count: 3,
            name: '#100999',
            capacity: null,
          },
        ],
      },
    ])
  })

  it('resolves Loupe precedence: hover over pin over default card, ignoring stale ids across decks', () => {
    const deck = buildDeckPreview(
      { '200001': 2, '200005': 2, '100001': 4, '100005': 6 },
      lookup,
    )

    expect(defaultPreviewCardId(deck)).toBe(200001)
    expect(resolveLoupeCardId(deck, null, null)).toBe(200001)
    expect(resolveLoupeCardId(deck, null, 100005)).toBe(100005)
    expect(resolveLoupeCardId(deck, 100001, 100005)).toBe(100001)
    expect(resolveLoupeCardId(deck, null, 200003)).toBe(200001)
    expect(resolveLoupeCardId(deck, 100009, 100005)).toBe(100005)

    const libOnly = buildDeckPreview({ '100001': 4, '100002': 2 }, lookup)
    expect(defaultPreviewCardId(libOnly)).toBe(100002)
  })
})

describe('bot deck pool and Teach-the-Bot filters', () => {
  const mkCatalog = (name: string, kind: CatalogDeck['kind']): CatalogDeck => ({
    name,
    title: name,
    kind,
    list: { '100004': 10 },
  })
  const mkTaught = (name: string, vp_share: number): TaughtDeck => ({
    name,
    title: name,
    list: { '100004': 10 },
    twda: '1',
    event: 'Event',
    date: '2026-08-01',
    games: 100,
    wins: Math.round(vp_share * 100),
    vp: vp_share * 4,
    vp_share,
  })

  it('filters Teach the Bot strictly to decks below 0.10 VP share', () => {
    const taught = [
      mkTaught('Very Weak', 0.04),
      mkTaught('Just Under', 0.099),
      mkTaught('At Boundary', 0.10),
      mkTaught('Mid', 0.14),
      mkTaught('Mastered', 0.25),
    ]
    expect(filterTeachBotDecks(taught).map((d) => d.name)).toEqual(['Very Weak', 'Just Under'])
  })

  it('restricts pickDeckForSupertype to qualifying taught TWDA decks (and precons only in mix)', () => {
    const decks: CatalogDeck[] = [
      mkCatalog('V5 Precon', 'precon'),
      mkCatalog('New Blood', 'starter'),
      mkCatalog('Weak TWDA', 'twda'),
      mkCatalog('Strong TWDA', 'twda'),
      mkCatalog('Unmeasured TWDA', 'twda'),
    ]
    const taught: TaughtDeck[] = [
      mkTaught('Weak TWDA', 0.14),
      mkTaught('Strong TWDA', 0.15),
    ]
    const classify = () => 'Politics' as const

    // Meta: only Strong TWDA qualifies (no precons or weak/unmeasured TWDA).
    for (let i = 0; i < 20; i++) {
      const picked = pickDeckForSupertype('Politics', decks, new Set(), {
        taught,
        pool: 'meta',
        classify,
      })
      expect(picked?.name).toBe('Strong TWDA')
    }

    // Mix: V5 Precon and Strong TWDA qualify; starters and weak TWDA do not.
    const seen = new Set<string>()
    for (let i = 0; i < 40; i++) {
      const picked = pickDeckForSupertype('Politics', decks, new Set(), {
        taught,
        pool: 'mix',
        classify,
      })
      expect(picked).not.toBeNull()
      seen.add(picked!.name)
    }
    expect([...seen].sort()).toEqual(['Strong TWDA', 'V5 Precon'])
  })
})
