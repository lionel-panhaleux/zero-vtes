import { afterEach, describe, expect, it, vi } from 'vitest'
import { render } from 'svelte/server'
import type { CatalogDeck, DeckList, TaughtDeck } from '@krcg/zvtes-client'
import type { KrcgCard } from '@krcg/vtes-card/core'
import DeckListPreview from '../src/components/frontdoor/DeckListPreview.svelte'
import FrontDoor from '../src/components/frontdoor/FrontDoor.svelte'
import { setLocale } from '../src/lib/i18n'
import {
  applyRefreshedDeckLink,
  buildDeckPreview,
  compareLibraryTypeLabels,
  createSavedLinkRefresher,
  defaultPreviewCardId,
  fetchDeckFromLink,
  filterTeachBotDecks,
  libraryTypeLabel,
  loadSeatCountPref,
  pickDeckForSupertype,
  resolveLoupeCardId,
  saveSeatCountPref,
  SEAT_COUNT_PREF_KEY,
  togglePinnedCardId,
  type FetchedDeckLink,
  type SavedDeckLink,
} from '../src/lib/game/decks'
import type { GameController } from '../src/lib/game/session.svelte'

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

    // Click-to-pin and click-again-to-unpin toggle on card rows.
    let pinned: number | null = null
    pinned = togglePinnedCardId(pinned, 100005)
    expect(pinned).toBe(100005)
    expect(resolveLoupeCardId(deck, null, pinned)).toBe(100005)
    pinned = togglePinnedCardId(pinned, 100001)
    expect(pinned).toBe(100001)
    pinned = togglePinnedCardId(pinned, 100001)
    expect(pinned).toBeNull()
    expect(resolveLoupeCardId(deck, null, pinned)).toBe(200001)
  })

  it('omits the redundant loupe status and Unpin bar in DeckListPreview while keeping pinnable card rows', () => {
    const { body } = render(DeckListPreview, {
      props: {
        list: { '200001': 2, '100001': 4 },
        title: 'Test Deck',
      },
    })
    expect(body).not.toContain('loupe-bar')
    expect(body).not.toContain('loupe-status')
    expect(body).not.toContain('unpin-btn')
    expect(body).toContain('aria-pressed="false"')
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

function mockDeckResponse(body: unknown, ok = true, status = 200): Response {
  return {
    ok,
    status,
    json: async () => body,
    text: async () => (typeof body === 'string' ? body : JSON.stringify(body)),
  } as unknown as Response
}

function makeSavedLink(overrides: Partial<SavedDeckLink> = {}): SavedDeckLink {
  return {
    id: 'link-1',
    url: 'https://vdb.im/decks/abc123',
    provider: 'vdb',
    name: 'Old Ventrue Lawfirm',
    lastRefreshedAt: 1_000,
    cryptCount: 12,
    libraryCount: 70,
    list: { '200001': 12, '100001': 70 },
    ...overrides,
  }
}

describe('fetchDeckFromLink', () => {
  it('passes cache: no-store and parses crypt and library counts from the provider response', async () => {
    const fetchImpl = vi.fn<typeof fetch>().mockResolvedValue(
      mockDeckResponse({
        name: '  Updated Lawfirm  ',
        cards: [
          { id: 200001, count: 4, kind: 'Crypt' },
          { id: 200002, count: 8 },
          { id: 100001, count: 60, kind: 'Library' },
        ],
      }),
    )

    const fetched = await fetchDeckFromLink('  https://vdb.im/decks/abc123  ', fetchImpl)

    expect(fetchImpl).toHaveBeenCalledTimes(1)
    const [url, init] = fetchImpl.mock.calls[0]!
    expect(url).toMatch(/\/vdb$/)
    expect(init).toMatchObject({
      method: 'POST',
      cache: 'no-store',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ url: 'https://vdb.im/decks/abc123' }),
    })
    expect(fetched).toEqual({
      provider: 'vdb',
      name: 'Updated Lawfirm',
      list: { '200001': 4, '200002': 8, '100001': 60 },
      cryptCount: 12,
      libraryCount: 60,
    })
  })

  it('rejects unsupported deckbuilder URLs without fetching', async () => {
    const fetchImpl = vi.fn<typeof fetch>()
    await expect(fetchDeckFromLink('https://example.com/deck/1', fetchImpl)).rejects.toThrow()
    expect(fetchImpl).not.toHaveBeenCalled()
  })
})

describe('createSavedLinkRefresher', () => {
  it('auto-refreshes a saved link, dedupes concurrent in-flight fetches, and skips validation', async () => {
    let links: SavedDeckLink[] = [
      makeSavedLink(),
      makeSavedLink({ id: 'link-2', url: 'https://vtesdecks.com/deck/xyz', provider: 'vtesdecks', name: 'Other Deck' }),
    ]
    const persist = vi.fn()
    const validateDeck = vi.fn<(list: DeckList) => Promise<void>>()
    const refreshingSnapshots: string[][] = []

    let resolveFetch!: (value: FetchedDeckLink) => void
    const fetchLink = vi.fn<(url: string) => Promise<FetchedDeckLink>>(
      () =>
        new Promise<FetchedDeckLink>((resolve) => {
          resolveFetch = resolve
        }),
    )

    const refresher = createSavedLinkRefresher({
      getLinks: () => links,
      setLinks: (next) => {
        links = next
      },
      persist,
      fetchLink,
      validateDeck,
      now: () => 5_000,
      onRefreshingChange: (ids) => refreshingSnapshots.push([...ids]),
    })

    const first = refresher.refresh('link-1', 'auto')
    const second = refresher.refresh('link-1', 'auto')
    expect(refresher.isRefreshing('link-1')).toBe(true)
    expect(fetchLink).toHaveBeenCalledTimes(1)

    resolveFetch({
      provider: 'vdb',
      name: 'Edited Lawfirm',
      list: { '200001': 12, '100001': 72 },
      cryptCount: 12,
      libraryCount: 72,
    })

    const [resA, resB] = await Promise.all([first, second])
    expect(resA.status).toBe('updated')
    expect(resB.status).toBe('updated')
    expect(refresher.isRefreshing('link-1')).toBe(false)
    expect(persist).toHaveBeenCalledTimes(1)
    expect(validateDeck).not.toHaveBeenCalled()
    expect(links[0]).toMatchObject({
      id: 'link-1',
      name: 'Edited Lawfirm',
      cryptCount: 12,
      libraryCount: 72,
      lastRefreshedAt: 5_000,
      list: { '200001': 12, '100001': 72 },
    })
    expect(links[1]!.name).toBe('Other Deck')
    expect(refreshingSnapshots).toEqual([['link-1'], []])
  })

  it('preserves the cached list on transient error and allows subsequent retries', async () => {
    const initial = makeSavedLink()
    let links: SavedDeckLink[] = [initial]
    const setLinks = vi.fn((next: SavedDeckLink[]) => {
      links = next
    })
    const persist = vi.fn()
    const fetchLink = vi
      .fn<(url: string) => Promise<FetchedDeckLink>>()
      .mockRejectedValueOnce(new Error('network timeout'))
      .mockResolvedValueOnce({
        provider: 'vdb',
        name: 'Recovered Lawfirm',
        list: { '200001': 12, '100001': 75 },
        cryptCount: 12,
        libraryCount: 75,
      })

    const refresher = createSavedLinkRefresher({
      getLinks: () => links,
      setLinks,
      persist,
      fetchLink,
      now: () => 9_000,
    })

    const failed = await refresher.refresh('link-1', 'auto')
    expect(failed.status).toBe('error')
    expect(refresher.isRefreshing('link-1')).toBe(false)
    expect(links[0]).toEqual(initial)
    expect(setLinks).not.toHaveBeenCalled()
    expect(persist).not.toHaveBeenCalled()

    const retried = await refresher.refresh('link-1', 'auto')
    expect(retried.status).toBe('updated')
    expect(links[0]).toMatchObject({
      name: 'Recovered Lawfirm',
      libraryCount: 75,
      list: { '200001': 12, '100001': 75 },
    })
    expect(persist).toHaveBeenCalledTimes(1)
  })

  it('manual refresh updates state, validates on demand, surfaces refusal errors, and joins in-flight fetches', async () => {
    let links: SavedDeckLink[] = [makeSavedLink()]
    const persist = vi.fn()
    let resolveFetch!: (value: FetchedDeckLink) => void
    let resolveValidate!: () => void

    const fetchLink = vi.fn<(url: string) => Promise<FetchedDeckLink>>(
      () =>
        new Promise<FetchedDeckLink>((resolve) => {
          resolveFetch = resolve
        }),
    )
    const validateDeck = vi.fn<(list: DeckList) => Promise<void>>(
      () =>
        new Promise<void>((resolve) => {
          resolveValidate = resolve
        }),
    )

    const refresher = createSavedLinkRefresher({
      getLinks: () => links,
      setLinks: (next) => {
        links = next
      },
      persist,
      fetchLink,
      validateDeck,
      now: () => 12_000,
    })

    const autoPending = refresher.refresh('link-1', 'auto')
    const manualPending = refresher.refresh('link-1', 'manual')
    expect(fetchLink).toHaveBeenCalledTimes(1)

    resolveFetch({
      provider: 'vdb',
      name: 'Validated Lawfirm',
      list: { '200001': 12, '100001': 66 },
      cryptCount: 12,
      libraryCount: 66,
    })

    await autoPending
    expect(validateDeck).toHaveBeenCalledWith({ '200001': 12, '100001': 66 })
    expect(refresher.isRefreshing('link-1')).toBe(true)

    resolveValidate()
    const manualRes = await manualPending
    expect(manualRes.status).toBe('updated')
    expect(refresher.isRefreshing('link-1')).toBe(false)
    expect(links[0]).toMatchObject({
      name: 'Validated Lawfirm',
      libraryCount: 66,
      lastRefreshedAt: 12_000,
    })

    fetchLink.mockResolvedValueOnce({
      provider: 'vdb',
      name: 'Too Small Deck',
      list: { '200001': 12, '100001': 40 },
      cryptCount: 12,
      libraryCount: 40,
    })
    validateDeck.mockRejectedValueOnce(new Error('Deck refused by server (library_too_small)'))

    const invalidRes = await refresher.refresh('link-1', 'manual')
    expect(invalidRes.status).toBe('invalid')
    if (invalidRes.status === 'invalid') {
      expect(invalidRes.error.message).toBe('Deck refused by server (library_too_small)')
    }
    expect(links[0]).toMatchObject({
      name: 'Too Small Deck',
      libraryCount: 40,
      list: { '200001': 12, '100001': 40 },
    })
  })

  it('drops stale updates when a saved link is removed mid-refresh', async () => {
    let links: SavedDeckLink[] = [makeSavedLink()]
    const setLinks = vi.fn((next: SavedDeckLink[]) => {
      links = next
    })
    const persist = vi.fn()
    let resolveFetch!: (value: FetchedDeckLink) => void
    const fetchLink = vi.fn<(url: string) => Promise<FetchedDeckLink>>(
      () =>
        new Promise<FetchedDeckLink>((resolve) => {
          resolveFetch = resolve
        }),
    )

    const refresher = createSavedLinkRefresher({
      getLinks: () => links,
      setLinks,
      persist,
      fetchLink,
    })

    const pending = refresher.refresh('link-1', 'auto')
    links = []
    resolveFetch({
      provider: 'vdb',
      name: 'Deleted Link',
      list: { '200001': 12, '100001': 60 },
      cryptCount: 12,
      libraryCount: 60,
    })

    expect(await pending).toEqual({ status: 'missing' })
    expect(setLinks).not.toHaveBeenCalled()
    expect(persist).not.toHaveBeenCalled()
    expect(applyRefreshedDeckLink([], 'link-1', {
      provider: 'vdb',
      name: 'Deleted Link',
      list: { '200001': 12, '100001': 60 },
      cryptCount: 12,
      libraryCount: 60,
    })).toEqual([])
  })

  it('preserves the cached list reference on unchanged refreshes so DeckListPreview keeps pin and scroll', () => {
    const cachedList: DeckList = { '200001': 12, '100001': 70 }
    const saved = [makeSavedLink({ list: cachedList })]

    const unchanged = applyRefreshedDeckLink(
      saved,
      'link-1',
      {
        provider: 'vdb',
        name: 'Renamed Only',
        list: { '100001': 70, '200001': 12 },
        cryptCount: 12,
        libraryCount: 70,
      },
      2_000,
    )
    expect(unchanged[0]!.name).toBe('Renamed Only')
    expect(unchanged[0]!.list).toBe(cachedList)

    const changedList: DeckList = { '200001': 12, '100001': 71 }
    const changed = applyRefreshedDeckLink(
      saved,
      'link-1',
      {
        provider: 'vdb',
        name: 'Updated Cards',
        list: changedList,
        cryptCount: 12,
        libraryCount: 71,
      },
      3_000,
    )
    expect(changed[0]!.list).toBe(changedList)
    expect(changed[0]!.list).not.toBe(cachedList)
  })
})

describe('FrontDoor rendering and preferences', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    setLocale('en', { persist: false })
  })

  it('renders a compact per-link Refresh button beside × with localized labels', () => {
    const saved = [makeSavedLink()]
    const storageMap = new Map<string, string>([
      ['zvtes_saved_deck_links_v1', JSON.stringify(saved)],
    ])
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => storageMap.get(k) ?? null,
      setItem: (k: string, v: string) => {
        storageMap.set(k, v)
      },
      removeItem: (k: string) => {
        storageMap.delete(k)
      },
    })

    const stubController = {} as GameController

    setLocale('en', { persist: false })
    const enHtml = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(enHtml).toContain('tiny-refresh')
    expect(enHtml).toContain('aria-label="Refresh saved link"')
    expect(enHtml).toContain('title="Refresh saved link"')
    expect(enHtml).toContain('aria-label="Remove saved link"')
    expect(enHtml.indexOf('tiny-refresh')).toBeLessThan(enHtml.indexOf('tiny-del'))

    setLocale('fr', { persist: false })
    const frHtml = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(frHtml).toContain('aria-label="Actualiser le lien enregistré"')
    expect(frHtml).toContain('title="Actualiser le lien enregistré"')
  })

  it('persists and restores FrontDoor table size (4 or 5) in localStorage with default 5', () => {
    const storageMap = new Map<string, string>()
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => storageMap.get(k) ?? null,
      setItem: (k: string, v: string) => {
        storageMap.set(k, v)
      },
      removeItem: (k: string) => {
        storageMap.delete(k)
      },
    })
    const stubController = {} as GameController
    setLocale('en', { persist: false })

    expect(loadSeatCountPref()).toBe(5)
    const htmlDefault = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(htmlDefault).toMatch(/class="toggle-btn[^"]*\bis-active\b[^"]*"[^>]*>\s*5 Players/)
    expect(htmlDefault).not.toMatch(/class="toggle-btn[^"]*\bis-active\b[^"]*"[^>]*>\s*4 Players/)
    expect(htmlDefault.match(/class="opp-row\b/g)?.length).toBe(4)

    saveSeatCountPref(4)
    expect(storageMap.get(SEAT_COUNT_PREF_KEY)).toBe('4')
    expect(loadSeatCountPref()).toBe(4)
    const html4 = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(html4).toMatch(/class="toggle-btn[^"]*\bis-active\b[^"]*"[^>]*>\s*4 Players/)
    expect(html4).not.toMatch(/class="toggle-btn[^"]*\bis-active\b[^"]*"[^>]*>\s*5 Players/)
    expect(html4.match(/class="opp-row\b/g)?.length).toBe(3)

    for (const bad of ['', '3', '6', 'abc']) {
      storageMap.set(SEAT_COUNT_PREF_KEY, bad)
      expect(loadSeatCountPref()).toBe(5)
    }
    const htmlInvalid = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(htmlInvalid).toMatch(/class="toggle-btn[^"]*\bis-active\b[^"]*"[^>]*>\s*5 Players/)
    expect(htmlInvalid.match(/class="opp-row\b/g)?.length).toBe(4)

    saveSeatCountPref(5)
    expect(storageMap.get(SEAT_COUNT_PREF_KEY)).toBe('5')
    expect(loadSeatCountPref()).toBe(5)
    const html5 = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(html5).toMatch(/class="toggle-btn[^"]*\bis-active\b[^"]*"[^>]*>\s*5 Players/)
    expect(html5.match(/class="opp-row\b/g)?.length).toBe(4)
  })
})
