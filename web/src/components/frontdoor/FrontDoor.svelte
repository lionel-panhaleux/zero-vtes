<script lang="ts">
  import { onMount } from 'svelte'
  import type {
    BotPool,
    CatalogDeck,
    DeckList,
    GameSpec,
    SeatSpec,
    ServerVersion,
    TaughtDeck,
  } from '@krcg/zvtes-client'
  import {
    BOT_SUPERTYPES,
    buildV5BeginnerPreset,
    createSavedLinkRefresher,
    fetchDeckFromLink,
    filterTeachBotDecks,
    formatBotSupertype,
    loadSavedLinks,
    loadSeatCountPref,
    persistSavedLinks,
    pickDeckForSupertype,
    saveSeatCountPref,
    type BotSupertype,
    type SavedDeckLink,
  } from '../../lib/game/decks'
  import {
    activeReceiptTokens,
    dismissFeedbackReply,
    loadFeedbackReceipts,
    mergeUnreadFeedbackReplies,
    type StoredFeedbackReceipt,
    type UnreadFeedbackReply,
  } from '../../lib/game/feedback'
  import type { GameController } from '../../lib/game/session.svelte'
  import { t } from '../../lib/i18n'
  import LocaleSelector from '../common/LocaleSelector.svelte'
  import FirstVisitPrompt from '../tutorial/FirstVisitPrompt.svelte'
  import HelpMenu from '../tutorial/HelpMenu.svelte'
  import DeckListPreview from './DeckListPreview.svelte'
  import DeckPickerModal from './DeckPickerModal.svelte'

  interface Props {
    controller: GameController
    updateAvailable?: boolean
    onReloadUpdate?: () => void
    onGameStarted: () => void
    initialFeedbackReplies?: UnreadFeedbackReply[]
  }

  let {
    controller,
    updateAvailable = false,
    onReloadUpdate,
    onGameStarted,
    initialFeedbackReplies,
  }: Props = $props()

  let seatCount = $state<4 | 5>(loadSeatCountPref())
  function setSeatCount(next: 4 | 5): void {
    seatCount = next
    saveSeatCountPref(next)
  }
  let deckTab = $state<'link' | 'taught' | 'precon'>('link')

  let serverVersion = $state<ServerVersion | null>(null)
  let catalogDecks = $state<CatalogDeck[]>([])
  let taughtDecks = $state<TaughtDeck[]>([])
  let loadingCatalog = $state(true)
  let catalogError = $state<string | null>(null)

  const initialLinks = loadSavedLinks()
  let savedLinks = $state<SavedDeckLink[]>(initialLinks)
  let linkInput = $state('')
  let selectedLinkId = $state<string | null>(initialLinks[0]?.id ?? null)
  let fetchingLink = $state(false)
  let linkError = $state<string | null>(null)
  let refreshingLinkIds = $state<ReadonlySet<string>>(new Set())
  let manualRefreshingLinkIds = $state<ReadonlySet<string>>(new Set())
  let alive = true

  let selectedPreconName = $state<string | null>(null)
  let selectedTaughtName = $state<string | null>(null)
  let deckSearch = $state('')

  interface OpponentConfig {
    supertype: BotSupertype
    deck: { name: string; title: string; list: DeckList } | null
  }
  let opponents = $state<OpponentConfig[]>([
    { supertype: 'Any', deck: null },
    { supertype: 'Any', deck: null },
    { supertype: 'Any', deck: null },
    { supertype: 'Any', deck: null },
  ])
  let pickerSeatIdx = $state<number | null>(null)

  let starting = $state(false)
  let startError = $state<string | null>(null)
  let presetNotice = $state<string | null>(null)
  let storedReceipts = $state<StoredFeedbackReceipt[]>([])
  let fetchedReplies = $state<UnreadFeedbackReply[] | null>(null)
  let unreadReplies = $derived(fetchedReplies ?? initialFeedbackReplies ?? [])

  function handleDismissReply(item: UnreadFeedbackReply): void {
    storedReceipts = dismissFeedbackReply(
      storedReceipts,
      item.receipt,
      item.repliedAt,
    )
    fetchedReplies = unreadReplies.filter((r) => r.receipt !== item.receipt)
  }

  $effect(() => {
    if (initialFeedbackReplies !== undefined) return
    let active = true
    const loaded = loadFeedbackReceipts()
    storedReceipts = loaded
    const tokens = activeReceiptTokens(loaded)
    if (tokens.length === 0) return
    void controller.client
      .feedbackReplies(tokens)
      .then((replies) => {
        if (!active) return
        fetchedReplies = mergeUnreadFeedbackReplies(storedReceipts, replies)
      })
      .catch(() => {})
    return () => {
      active = false
    }
  })
  let canApplyBeginnerPreset = $derived(
    !loadingCatalog && buildV5BeginnerPreset(catalogDecks, 4) != null,
  )

  function applyBeginnerPreset(): void {
    const preset = buildV5BeginnerPreset(catalogDecks, 4)
    if (!preset) return
    setSeatCount(preset.seatCount)
    deckTab = 'precon'
    deckSearch = ''
    selectedPreconName = preset.humanDeck.name
    opponents = opponents.map((opp, idx) => {
      const botDeck = preset.botDecks[idx]
      if (!botDeck) return opp
      return {
        supertype: 'Any',
        deck: { name: botDeck.name, title: botDeck.title, list: botDeck.list },
      }
    })
    presetNotice = t('tutorial.frontdoor.presetApplied', { deck: preset.humanDeck.title })
  }
  const BOT_POOL_PREF_KEY = 'zvtes.web.botPool'
  let botPool = $state<BotPool>(
    typeof localStorage !== 'undefined' && localStorage.getItem(BOT_POOL_PREF_KEY) === 'meta'
      ? 'meta'
      : 'mix',
  )
  function setBotPool(next: BotPool): void {
    botPool = next
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(BOT_POOL_PREF_KEY, next)
    }
  }
  const FS_PREF_KEY = 'zvtes.web.fullscreen'
  let autoFullscreen = $state<boolean>(
    typeof localStorage !== 'undefined' ? localStorage.getItem(FS_PREF_KEY) !== '0' : true,
  )

  function toggleAutoFullscreen(checked: boolean): void {
    autoFullscreen = checked
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(FS_PREF_KEY, checked ? '1' : '0')
    }
  }

  $effect(() => {
    let active = true
    loadingCatalog = true
    catalogError = null

    Promise.all([
      controller.client.version().catch(() => null),
      controller.client.catalogDecks(),
      controller.client.taughtDecks().catch(() => null),
    ])
      .then(([ver, decks, taught]) => {
        if (!active) return
        serverVersion = ver
        catalogDecks = decks
        taughtDecks = taught?.decks ?? []
        const firstPrecon = decks.find((d) => d.kind === 'precon')
        if (firstPrecon && !selectedPreconName) {
          selectedPreconName = firstPrecon.name
        }
        const firstTeach = filterTeachBotDecks(taughtDecks)[0]
        if (firstTeach && !selectedTaughtName) {
          selectedTaughtName = firstTeach.name
        }
        if (savedLinks.length === 0 && deckTab === 'link') {
          deckTab = 'precon'
        }
      })
      .catch((err) => {
        if (!active) return
        catalogError =
          err instanceof Error ? err.message : t('frontdoor.error.serverUnreachable')
      })
      .finally(() => {
        if (active) loadingCatalog = false
      })

    return () => {
      active = false
    }
  })

  let precons = $derived.by(() => {
    const q = deckSearch.trim().toLowerCase()
    return catalogDecks
      .filter((d) => d.kind === 'precon')
      .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
  })

  let teachBotDecks = $derived(filterTeachBotDecks(taughtDecks))

  let filteredTaught = $derived.by(() => {
    const q = deckSearch.trim().toLowerCase()
    return teachBotDecks
      .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
      .slice(0, 60)
  })

  let activeDeckPreview = $derived.by((): {
    title: string | null
    subtitle: string | null
    list: DeckList | null
    emptyMessage: string
  } => {
    if (deckTab === 'link') {
      const link = savedLinks.find((l) => l.id === selectedLinkId) ?? null
      if (!link) {
        return {
          title: null,
          subtitle: null,
          list: null,
          emptyMessage: t('frontdoor.preview.emptyLink'),
        }
      }
      return {
        title: link.name,
        subtitle: link.provider,
        list: link.list ?? null,
        emptyMessage: refreshingLinkIds.has(link.id)
          ? t('frontdoor.refreshingLink')
          : t('frontdoor.preview.uncachedLink'),
      }
    }
    if (deckTab === 'taught') {
      const deck = teachBotDecks.find((d) => d.name === selectedTaughtName) ?? null
      if (!deck) {
        return {
          title: null,
          subtitle: null,
          list: null,
          emptyMessage: loadingCatalog
            ? t('frontdoor.loadingDecks')
            : t('frontdoor.preview.emptyTaught'),
        }
      }
      return {
        title: deck.title,
        subtitle: t('frontdoor.vpShareMeta', {
          pct: (deck.vp_share * 100).toFixed(0),
          year: deck.date.slice(0, 4),
        }),
        list: deck.list,
        emptyMessage: t('frontdoor.preview.noCards'),
      }
    }
    const deck = catalogDecks.find((d) => d.kind === 'precon' && d.name === selectedPreconName) ?? null
    if (!deck) {
      return {
        title: null,
        subtitle: null,
        list: null,
        emptyMessage: loadingCatalog
          ? t('frontdoor.loadingPrecons')
          : t('frontdoor.preview.emptyPrecon'),
      }
    }
    const setMeta = deck.name.replace(deck.title, '').replace(/[()]/g, '').trim()
    return {
      title: deck.title,
      subtitle: setMeta || null,
      list: deck.list,
      emptyMessage: t('frontdoor.preview.noCards'),
    }
  })

  let visibleOpponents = $derived(opponents.slice(0, seatCount - 1))

  function opponentRoleLabel(idx: number): string {
    if (idx === 0) return t('seat.role.prey')
    if (idx === seatCount - 2) return t('seat.role.predator')
    if (seatCount === 4 && idx === 1) return t('seat.role.cross')
    return idx === 1 ? t('seat.role.grandPrey') : t('seat.role.grandPredator')
  }

  async function validateSavedDeck(list: DeckList): Promise<void> {
    const check = await controller.client.checkDeck(list, seatCount)
    if (!check.playable) {
      if (check.refusal.error === 'unsupported') {
        throw new Error(
          t('frontdoor.error.unsupportedCards', {
            cards: check.refusal.cards.slice(0, 5).join(', '),
          }),
        )
      }
      throw new Error(t('frontdoor.error.deckRefused', { reason: check.refusal.error }))
    }
  }

  const linkRefresher = createSavedLinkRefresher({
    getLinks: () => savedLinks,
    setLinks: (next) => {
      if (alive) savedLinks = next
    },
    validateDeck: validateSavedDeck,
    onRefreshingChange: (ids) => {
      if (alive) refreshingLinkIds = ids
    },
  })

  function autoRefreshSelectedLink(): void {
    if (deckTab !== 'link' || !selectedLinkId || starting) return
    void linkRefresher.refresh(selectedLinkId, 'auto')
  }

  function selectSavedLink(id: string): void {
    if (selectedLinkId !== id) {
      selectedLinkId = id
      linkError = null
    }
    void linkRefresher.refresh(id, 'auto')
  }

  async function manualRefreshLink(id: string): Promise<void> {
    if (manualRefreshingLinkIds.has(id)) return
    const nextBusy = new Set(manualRefreshingLinkIds)
    nextBusy.add(id)
    manualRefreshingLinkIds = nextBusy
    linkError = null
    try {
      const result = await linkRefresher.refresh(id, 'manual')
      if (!alive) return
      if (result.status === 'error' || result.status === 'invalid') {
        linkError = result.error.message || t('frontdoor.error.loadLinkFailed')
      }
    } finally {
      if (alive) {
        const after = new Set(manualRefreshingLinkIds)
        after.delete(id)
        manualRefreshingLinkIds = after
      }
    }
  }

  onMount(() => {
    autoRefreshSelectedLink()
    const onFocus = () => {
      autoRefreshSelectedLink()
    }
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        autoRefreshSelectedLink()
      }
    }
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      alive = false
      window.removeEventListener('focus', onFocus)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  })

  async function addDeckLink(): Promise<void> {
    const raw = linkInput.trim()
    if (!raw || fetchingLink) return
    fetchingLink = true
    linkError = null
    try {
      const fetched = await fetchDeckFromLink(raw)
      await validateSavedDeck(fetched.list)
      const existingIdx = savedLinks.findIndex((l) => l.url === raw)
      const entry: SavedDeckLink = {
        id: existingIdx >= 0 ? savedLinks[existingIdx]!.id : `link-${Date.now()}`,
        url: raw,
        provider: fetched.provider,
        name: fetched.name,
        lastRefreshedAt: Date.now(),
        cryptCount: fetched.cryptCount,
        libraryCount: fetched.libraryCount,
        list: fetched.list,
      }
      const next =
        existingIdx >= 0
          ? savedLinks.map((l, i) => (i === existingIdx ? entry : l))
          : [entry, ...savedLinks]
      savedLinks = next
      persistSavedLinks(next)
      selectedLinkId = entry.id
      linkInput = ''
    } catch (e) {
      linkError = e instanceof Error ? e.message : t('frontdoor.error.loadLinkFailed')
    } finally {
      fetchingLink = false
    }
  }

  function removeSavedLink(id: string): void {
    const next = savedLinks.filter((l) => l.id !== id)
    savedLinks = next
    persistSavedLinks(next)
    if (selectedLinkId === id) {
      selectedLinkId = next[0]?.id ?? null
      linkError = null
      if (selectedLinkId && deckTab === 'link') {
        void linkRefresher.refresh(selectedLinkId, 'auto')
      }
    }
  }

  let canStart = $derived.by(() => {
    if (starting || loadingCatalog) return false
    if (deckTab === 'link') return selectedLinkId != null || linkInput.trim().length > 0
    if (deckTab === 'precon') return selectedPreconName != null
    return selectedTaughtName != null
  })

  async function resolveHumanDeck(): Promise<DeckList> {
    if (deckTab === 'link') {
      const link = savedLinks.find((l) => l.id === selectedLinkId)
      if (link) {
        const result = await linkRefresher.refresh(link.id, 'auto')
        if (result.status === 'updated') {
          return result.fetched.list
        }
        if (result.status === 'error') {
          throw result.error
        }
        throw new Error(t('frontdoor.error.loadLinkFailed'))
      }
      const targetUrl = linkInput.trim()
      if (!targetUrl) throw new Error(t('frontdoor.error.selectLinkFirst'))
      const refreshed = await fetchDeckFromLink(targetUrl)
      return refreshed.list
    }
    if (deckTab === 'precon') {
      const found = catalogDecks.find((d) => d.name === selectedPreconName)
      if (!found) throw new Error(t('frontdoor.error.selectPrecon'))
      return found.list
    }
    const found = teachBotDecks.find((d) => d.name === selectedTaughtName)
    if (!found) throw new Error(t('frontdoor.error.selectTaught'))
    return found.list
  }

  async function startTable(): Promise<void> {
    if (starting) return
    // Request fullscreen synchronously inside the click gesture before any awaited network calls.
    if (
      autoFullscreen &&
      typeof document !== 'undefined' &&
      !document.fullscreenElement
    ) {
      void document.documentElement.requestFullscreen?.().catch(() => {})
    }
    starting = true
    startError = null
    try {
      const humanDeck = await resolveHumanDeck()
      const check = await controller.client.checkDeck(humanDeck, seatCount)
      if (!check.playable) {
        if (check.refusal.error === 'unsupported') {
          throw new Error(
            t('frontdoor.error.deckUnsupportedCards', {
              cards: check.refusal.cards.join(', '),
            }),
          )
        }
        throw new Error(
          t('frontdoor.error.deckValidationFailed', { reason: check.refusal.error }),
        )
      }

      const profiles = serverVersion?.profiles ?? ['network']
      const botProfile = profiles.includes('network') ? 'network' : (profiles[0] ?? 'network')

      const usedNames = new Set<string>()
      const botSeats: SeatSpec[] = visibleOpponents.map((opp, idx) => {
        let deck: DeckList | undefined
        if (opp.deck) {
          deck = opp.deck.list
          usedNames.add(opp.deck.name)
        } else if (opp.supertype !== 'Any') {
          const picked = pickDeckForSupertype(opp.supertype, catalogDecks, usedNames, {
            taught: taughtDecks,
            pool: botPool,
          })
          if (picked) {
            deck = picked.list
            usedNames.add(picked.name)
          }
        }
        return {
          name: opp.deck ? opp.deck.title.slice(0, 22) : t('seat.botName', { n: idx + 1 }),
          ...(deck ? { deck } : {}),
          player: { type: 'bot', profile: botProfile },
        }
      })

      const humanSeat: SeatSpec = {
        name: t('seat.you'),
        deck: humanDeck,
        player: { type: 'human' },
      }

      const humanPos = Math.floor(Math.random() * seatCount)
      const orderedSeats: SeatSpec[] = new Array<SeatSpec>(seatCount)
      orderedSeats[humanPos] = humanSeat
      for (let i = 0; i < botSeats.length; i++) {
        orderedSeats[(humanPos + 1 + i) % seatCount] = botSeats[i]!
      }

      const spec: GameSpec = { seats: orderedSeats, bot_pool: botPool }
      await controller.startGame(spec)
      onGameStarted()
    } catch (e) {
      startError = e instanceof Error ? e.message : t('frontdoor.error.startFailed')
    } finally {
      starting = false
    }
  }
</script>

<main class="frontdoor">
  <div class="fd-shell">
    <header class="fd-header">
      <h1 class="fd-title">{t('app.title')}</h1>
      <div class="fd-header-right">
        {#if updateAvailable}
          <button
            type="button"
            class="update-pill"
            onclick={() => onReloadUpdate?.()}
          >
            {t('frontdoor.updateAvailable')}
          </button>
        {/if}
        <LocaleSelector />
        <HelpMenu
          scope="frontdoor"
          {canApplyBeginnerPreset}
          onApplyBeginnerPreset={applyBeginnerPreset}
        />
        <div class="seat-toggle" role="group" aria-label={t('frontdoor.tableSizeAria')}>
          <button
            type="button"
            class="toggle-btn"
            class:is-active={seatCount === 4}
            onclick={() => setSeatCount(4)}
          >
            {t('frontdoor.playersCount', { n: 4 })}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:is-active={seatCount === 5}
            onclick={() => setSeatCount(5)}
          >
            {t('frontdoor.playersCount', { n: 5 })}
          </button>
        </div>
      </div>
    </header>

    {#if catalogError}
      <div class="alert-bar">{catalogError}</div>
    {/if}

    {#if unreadReplies.length > 0}
      <section
        class="reply-notice"
        role="status"
        aria-label={t('frontdoor.feedbackReply.aria')}
      >
        {#each unreadReplies as item (item.receipt)}
          <div class="reply-notice-row">
            <div class="reply-notice-body">
              <span class="reply-badge">{t('frontdoor.feedbackReply.badge')}</span>
              {#if item.excerpt}
                <span class="reply-excerpt">
                  {t('frontdoor.feedbackReply.quote', { excerpt: item.excerpt })}
                </span>
              {/if}
              <span class="reply-text">{item.reply}</span>
            </div>
            <button
              type="button"
              class="ghost reply-dismiss"
              aria-label={t('ui.dismiss')}
              onclick={() => handleDismissReply(item)}
            >
              ×
            </button>
          </div>
        {/each}
      </section>
    {/if}

    <FirstVisitPrompt
      {canApplyBeginnerPreset}
      onApplyBeginnerPreset={applyBeginnerPreset}
    />

    {#if presetNotice}
      <div class="preset-bar" role="status">
        <span>{presetNotice}</span>
        <button
          type="button"
          class="ghost preset-close"
          aria-label={t('ui.dismiss')}
          onclick={() => { presetNotice = null }}
        >
          ×
        </button>
      </div>
    {/if}

    <div class="fd-grid">
      <section class="fd-panel" data-tour="fd-deck">
        <div class="panel-head">
          <h2 class="panel-title">{t('frontdoor.yourDeck')}</h2>
          <div class="tab-bar" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={deckTab === 'link'}
              class="tab-btn"
              class:is-active={deckTab === 'link'}
              onclick={() => {
                deckTab = 'link'
                autoRefreshSelectedLink()
              }}
            >
              {t('frontdoor.tab.link')}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={deckTab === 'taught'}
              class="tab-btn"
              class:is-active={deckTab === 'taught'}
              onclick={() => { deckTab = 'taught' }}
            >
              {t('frontdoor.tab.teachBot')}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={deckTab === 'precon'}
              class="tab-btn"
              class:is-active={deckTab === 'precon'}
              onclick={() => { deckTab = 'precon' }}
            >
              {t('frontdoor.tab.precons')}
            </button>
          </div>
        </div>

        <div class="deck-workspace">
          <div class="deck-chooser-col">
            {#if deckTab === 'link'}
              <div class="link-form">
                <input
                  id="deck-link-input"
                  name="deckLink"
                  type="url"
                  class="link-input"
                  placeholder={t('frontdoor.linkPlaceholder')}
                  bind:value={linkInput}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') void addDeckLink()
                  }}
                />
                <button
                  type="button"
                  class="primary"
                  disabled={!linkInput.trim() || fetchingLink}
                  onclick={() => void addDeckLink()}
                >
                  {fetchingLink ? t('frontdoor.loading') : t('frontdoor.addLink')}
                </button>
              </div>

              {#if linkError}
                <div class="inline-err">{linkError}</div>
              {/if}

              <div class="deck-list">
                {#if savedLinks.length === 0}
                  <div class="empty-state">
                    {t('frontdoor.emptyLinks')}
                  </div>
                {:else}
                  {#each savedLinks as item (item.id)}
                    <div
                      class="saved-row"
                      class:is-selected={selectedLinkId === item.id}
                      role="button"
                      tabindex="0"
                      onclick={() => selectSavedLink(item.id)}
                      onkeydown={(e) => {
                        if (
                          e.target === e.currentTarget &&
                          (e.key === 'Enter' || e.key === ' ')
                        ) {
                          e.preventDefault()
                          selectSavedLink(item.id)
                        }
                      }}
                    >
                      <div class="saved-main">
                        <span class="saved-name">{item.name}</span>
                        <span class="saved-meta">
                          {t('frontdoor.savedLinkMeta', {
                            provider: item.provider,
                            crypt: item.cryptCount,
                            library: item.libraryCount,
                          })}
                        </span>
                      </div>
                      <div class="saved-actions">
                        <button
                          type="button"
                          class="ghost tiny-action tiny-refresh"
                          class:is-spinning={refreshingLinkIds.has(item.id)}
                          title={refreshingLinkIds.has(item.id)
                            ? t('frontdoor.refreshingLink')
                            : t('frontdoor.refreshLink')}
                          aria-label={refreshingLinkIds.has(item.id)
                            ? t('frontdoor.refreshingLink')
                            : t('frontdoor.refreshLink')}
                          aria-busy={refreshingLinkIds.has(item.id)}
                          disabled={manualRefreshingLinkIds.has(item.id)}
                          onclick={(e) => {
                            e.stopPropagation()
                            void manualRefreshLink(item.id)
                          }}
                        >
                          <span class="refresh-glyph" aria-hidden="true">↻</span>
                        </button>
                        <button
                          type="button"
                          class="ghost tiny-action tiny-del"
                          title={t('frontdoor.removeLink')}
                          aria-label={t('frontdoor.removeLink')}
                          onclick={(e) => {
                            e.stopPropagation()
                            removeSavedLink(item.id)
                          }}
                        >
                          ×
                        </button>
                      </div>
                    </div>
                  {/each}
                {/if}
              </div>
            {:else if deckTab === 'taught'}
              <input
                id="taught-deck-filter"
                name="taughtDeckFilter"
                type="text"
                class="filter-input"
                placeholder={t('frontdoor.filterTaught')}
                bind:value={deckSearch}
              />
              <div class="deck-list">
                {#if loadingCatalog}
                  <div class="empty-state">{t('frontdoor.loadingDecks')}</div>
                {:else if filteredTaught.length === 0}
                  <div class="empty-state">{t('frontdoor.noTaughtDecks')}</div>
                {:else}
                  {#each filteredTaught as d (d.name)}
                    <button
                      type="button"
                      class="deck-option"
                      class:is-selected={selectedTaughtName === d.name}
                      onclick={() => { selectedTaughtName = d.name }}
                    >
                      <span class="deck-name">{d.title}</span>
                      <span class="deck-stat">
                        {t('frontdoor.vpShareMeta', {
                          pct: (d.vp_share * 100).toFixed(0),
                          year: d.date.slice(0, 4),
                        })}
                      </span>
                    </button>
                  {/each}
                {/if}
              </div>
            {:else}
              <input
                id="precon-deck-filter"
                name="preconDeckFilter"
                type="text"
                class="filter-input"
                placeholder={t('frontdoor.filterPrecons')}
                bind:value={deckSearch}
              />
              <div class="deck-list">
                {#if loadingCatalog}
                  <div class="empty-state">{t('frontdoor.loadingPrecons')}</div>
                {:else}
                  {#each precons as d (d.name)}
                    <button
                      type="button"
                      class="deck-option"
                      class:is-selected={selectedPreconName === d.name}
                      onclick={() => { selectedPreconName = d.name }}
                    >
                      <span class="deck-name">{d.title}</span>
                      <span class="deck-stat">{d.name.replace(d.title, '').replace(/[()]/g, '').trim()}</span>
                    </button>
                  {/each}
                {/if}
              </div>
            {/if}
          </div>

          <DeckListPreview
            list={activeDeckPreview.list}
            title={activeDeckPreview.title}
            subtitle={activeDeckPreview.subtitle}
            emptyMessage={activeDeckPreview.emptyMessage}
          />
        </div>
      </section>

      <section class="fd-panel fd-opponents" data-tour="fd-opponents">
        <div class="panel-head">
          <h2 class="panel-title">{t('frontdoor.opponents')}</h2>
          <div class="seat-toggle" role="group" aria-label={t('frontdoor.botPoolAria')}>
            <button
              type="button"
              class="toggle-btn"
              class:is-active={botPool === 'mix'}
              onclick={() => setBotPool('mix')}
            >
              {t('frontdoor.poolMix')}
            </button>
            <button
              type="button"
              class="toggle-btn"
              class:is-active={botPool === 'meta'}
              onclick={() => setBotPool('meta')}
            >
              {t('frontdoor.poolMeta')}
            </button>
          </div>
        </div>

        <div class="opp-list">
          {#each visibleOpponents as opp, idx (idx)}
            <div class="opp-row">
              <div class="opp-seat-info">
                <span class="opp-role">{opponentRoleLabel(idx)}</span>
                {#if opp.deck}
                  <span class="opp-picked" title={opp.deck.name}>{opp.deck.title}</span>
                {/if}
              </div>

              <div class="opp-controls">
                <select
                  id={`opponent-supertype-${idx}`}
                  name={`opponentSupertype${idx}`}
                  class="supertype-select"
                  aria-label={t('frontdoor.supertypeAria', { role: opponentRoleLabel(idx) })}
                  value={opp.deck ? '__custom' : opp.supertype}
                  onchange={(e) => {
                    const val = (e.currentTarget as HTMLSelectElement).value
                    if (val !== '__custom') {
                      opponents[idx] = { supertype: val as BotSupertype, deck: null }
                    }
                  }}
                >
                  {#if opp.deck}
                    <option value="__custom">{t('frontdoor.supertypeCustom')}</option>
                  {/if}
                  {#each BOT_SUPERTYPES as st}
                    <option value={st}>{formatBotSupertype(st)}</option>
                  {/each}
                </select>

                <button
                  type="button"
                  class="choose-btn"
                  onclick={() => { pickerSeatIdx = idx }}
                >
                  {opp.deck ? t('frontdoor.changeDeck') : t('frontdoor.chooseDeck')}
                </button>
              </div>
            </div>
          {/each}
        </div>

        {#if startError}
          <div class="inline-err">{startError}</div>
        {/if}

        <div class="start-wrap" data-tour="fd-start">
          <label class="fs-pref">
            <input
              id="auto-fullscreen-pref"
              name="autoFullscreen"
              type="checkbox"
              checked={autoFullscreen}
              onchange={(e) => toggleAutoFullscreen((e.currentTarget as HTMLInputElement).checked)}
            />
            <span>{t('frontdoor.playFullscreen')} <kbd>F</kbd></span>
          </label>
          <button
            type="button"
            class="primary start-cta"
            disabled={!canStart}
            onclick={() => void startTable()}
          >
            {starting ? t('frontdoor.startingTable') : t('frontdoor.startTable')}
          </button>
        </div>
      </section>
    </div>

    <footer class="fd-footer">
      <img src="/dark-pack.png" alt={t('frontdoor.darkPackAlt')} class="dark-pack-logo" />
      <p class="legal-copy">
        {t('frontdoor.legalCopy')}
      </p>
    </footer>
  </div>
</main>

{#if pickerSeatIdx != null}
  {@const idx = pickerSeatIdx}
  <DeckPickerModal
    seatLabel={opponentRoleLabel(idx)}
    {catalogDecks}
    taughtDecks={teachBotDecks}
    selectedName={opponents[idx]?.deck?.name ?? null}
    onSelect={(deck) => {
      opponents[idx] = { supertype: 'Any', deck }
      pickerSeatIdx = null
    }}
    onClear={() => {
      opponents[idx] = { supertype: 'Any', deck: null }
      pickerSeatIdx = null
    }}
    onClose={() => {
      pickerSeatIdx = null
    }}
  />
{/if}

<style>
  .frontdoor {
    width: 100%;
    height: 100%;
    background: radial-gradient(ellipse at 50% 20%, #191618 0%, var(--bg-void) 76%);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 16px 20px;
    overflow-y: auto;
  }

  .fd-shell {
    width: min(1320px, 100%);
    margin: auto 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .fd-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .fd-title {
    margin: 0;
    font-family: var(--font-title);
    font-size: 28px;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: var(--ink-primary);
  }

  .fd-header-right {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }

  .update-pill {
    padding: 5px 11px;
    border: 1px solid var(--accent-border);
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--ink-primary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: background 120ms ease;
  }

  .update-pill:hover {
    background: var(--accent-bg);
    color: #fff;
  }

  .seat-toggle {
    display: inline-flex;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    overflow: hidden;
  }

  .toggle-btn {
    border: none;
    border-radius: 0;
    background: transparent;
    color: var(--ink-secondary);
    padding: 6px 14px;
    font-weight: 600;
  }

  .toggle-btn.is-active {
    background: var(--accent-bg);
    color: #fff;
  }

  .alert-bar {
    padding: 8px 12px;
    background: rgba(168, 28, 40, 0.22);
    border: 1px solid var(--crimson);
    border-radius: 3px;
    color: #f4d0d4;
  }

  .reply-notice {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px;
    background: var(--bg-rail);
    border: 1px solid var(--accent-border);
    border-radius: 3px;
  }

  .reply-notice-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }

  .reply-notice-body {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px 8px;
    font-size: 12.5px;
    line-height: 1.4;
    min-width: 0;
  }

  .reply-badge {
    font-size: 11px;
    font-weight: 700;
    color: var(--silver);
    text-transform: uppercase;
    letter-spacing: 0.03em;
    flex-shrink: 0;
  }

  .reply-excerpt {
    color: var(--ink-muted);
    font-style: italic;
  }

  .reply-text {
    color: var(--ink-primary);
  }

  .reply-dismiss {
    padding: 0 6px;
    font-size: 14px;
    line-height: 1.2;
    flex-shrink: 0;
  }

  .preset-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 12px;
    border: 1px solid var(--accent-border);
    background: rgba(55, 102, 125, 0.22);
    border-radius: 3px;
    color: var(--ink-primary);
    font-size: 12px;
  }

  .preset-close {
    padding: 0 6px;
    font-size: 14px;
    line-height: 1.1;
    color: var(--ink-muted);
  }

  .fd-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 332px;
    gap: 14px;
    height: clamp(492px, calc(100vh - 154px), 600px);
  }

  .fd-panel {
    background: var(--bg-rail);
    border: 1px solid var(--border-subtle);
    border-radius: 4px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    min-width: 0;
  }

  .deck-workspace {
    display: grid;
    grid-template-columns: 274px minmax(0, 1fr);
    gap: 12px;
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .deck-chooser-col {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    min-width: 0;
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .panel-title {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--ink-primary);
    letter-spacing: 0.02em;
  }

  .tab-bar {
    display: flex;
    gap: 4px;
  }

  .tab-btn {
    padding: 4px 9px;
    font-size: 12px;
    background: transparent;
    border-color: var(--border-subtle);
    color: var(--ink-secondary);
  }

  .tab-btn.is-active {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
    font-weight: 700;
  }

  .link-form {
    display: flex;
    gap: 6px;
  }

  .link-input {
    flex: 1;
    min-width: 0;
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 6px 8px;
    color: var(--ink-primary);
  }

  .filter-input {
    width: 100%;
    flex: 0 0 auto;
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 6px 9px;
    color: var(--ink-primary);
  }

  .inline-err {
    color: var(--crimson-bright);
    font-size: 12px;
  }

  .deck-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .empty-state {
    padding: 28px 16px;
    text-align: center;
    color: var(--ink-muted);
    font-size: 12.5px;
    line-height: 1.5;
  }

  .saved-row,
  .deck-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 3px;
    cursor: pointer;
    text-align: left;
  }

  .saved-row:hover,
  .deck-option:hover {
    background: var(--bg-elevated-hover);
  }

  .saved-row.is-selected,
  .deck-option.is-selected {
    border-color: var(--accent-border);
    background: rgba(55, 102, 125, 0.25);
  }

  .saved-main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }

  .saved-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .saved-name,
  .deck-name {
    font-weight: 600;
    color: var(--ink-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .saved-meta,
  .deck-stat {
    font-size: 11px;
    color: var(--ink-secondary);
    flex-shrink: 0;
  }

  .tiny-action {
    padding: 1px 6px;
    font-size: 14px;
    line-height: 1;
    min-width: 24px;
    height: 22px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .refresh-glyph {
    display: inline-block;
  }

  .tiny-refresh.is-spinning .refresh-glyph {
    animation: zvtes-spin 700ms linear infinite;
  }

  @keyframes zvtes-spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .tiny-refresh.is-spinning .refresh-glyph {
      animation: none;
      opacity: 0.65;
    }
  }

  .fd-opponents {
    justify-content: space-between;
  }

  .opp-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .opp-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 3px;
  }

  .opp-seat-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .opp-role {
    font-weight: 700;
    font-size: 12.5px;
    color: var(--ink-primary);
  }

  .opp-picked {
    font-size: 11px;
    color: var(--silver);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 150px;
  }

  .opp-controls {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .supertype-select {
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 4px 8px;
    color: var(--ink-primary);
  }

  .choose-btn {
    padding: 4px 9px;
    font-size: 12px;
  }

  .start-wrap {
    margin-top: auto;
    padding-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .fs-pref {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--ink-secondary);
    cursor: pointer;
    align-self: flex-start;
  }

  .fs-pref input {
    accent-color: var(--accent-border);
    margin: 0;
  }

  .fs-pref kbd {
    font-family: inherit;
    font-size: 10px;
    padding: 0 4px;
    border-radius: 2px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .start-cta {
    width: 100%;
    padding: 11px 16px;
    font-size: 15px;
    letter-spacing: 0.02em;
  }

  .fd-footer {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border-subtle);
  }

  .dark-pack-logo {
    height: 26px;
    width: auto;
    opacity: 0.65;
    flex-shrink: 0;
  }

  .legal-copy {
    margin: 0;
    font-size: 11px;
    color: var(--ink-muted);
    line-height: 1.4;
  }

  @media (max-width: 1120px) {
    .frontdoor {
      align-items: flex-start;
    }

    .fd-grid {
      grid-template-columns: 1fr;
      height: auto;
    }

    .deck-workspace {
      height: 460px;
    }
  }
</style>
