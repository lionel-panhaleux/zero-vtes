<script lang="ts">
  import type { CatalogDeck, DeckList, TaughtDeck } from '@krcg/zvtes-client'
  import { classifyDeckSupertype, formatBotSupertype } from '../../lib/game/decks'
  import { t } from '../../lib/i18n'
  import DeckListPreview from './DeckListPreview.svelte'

  interface Props {
    seatLabel: string
    catalogDecks: CatalogDeck[]
    taughtDecks: TaughtDeck[]
    selectedName: string | null
    onSelect: (deck: { name: string; title: string; list: DeckList }) => void
    onClear: () => void
    onClose: () => void
  }

  interface PickableDeck {
    name: string
    title: string
    list: DeckList
    meta: string
  }

  let {
    seatLabel,
    catalogDecks,
    taughtDecks,
    selectedName,
    onSelect,
    onClear,
    onClose,
  }: Props = $props()

  let defaultTab = $derived.by((): 'twda' | 'precon' | 'taught' => {
    if (!selectedName) return 'twda'
    const cat = catalogDecks.find((d) => d.name === selectedName)
    if (cat?.kind === 'precon') return 'precon'
    if (cat?.kind === 'twda') return 'twda'
    if (taughtDecks.some((d) => d.name === selectedName)) return 'taught'
    return 'twda'
  })

  let tabOverride = $state<'twda' | 'precon' | 'taught' | null>(null)
  let tab = $derived(tabOverride ?? defaultTab)
  let query = $state('')
  let highlightedOverride = $state<string | null>(null)

  let visibleDecks = $derived.by((): PickableDeck[] => {
    const q = query.trim().toLowerCase()
    if (tab === 'twda') {
      return catalogDecks
        .filter((d) => d.kind === 'twda')
        .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
        .slice(0, 80)
        .map((d) => ({
          name: d.name,
          title: d.title,
          list: d.list,
          meta: `${formatBotSupertype(classifyDeckSupertype(d.list))}${d.date ? ` · ${d.date.slice(0, 4)}` : ''}`,
        }))
    }
    if (tab === 'precon') {
      return catalogDecks
        .filter((d) => d.kind === 'precon')
        .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
        .map((d) => ({
          name: d.name,
          title: d.title,
          list: d.list,
          meta: d.name.replace(d.title, '').replace(/[()]/g, '').trim() || d.name,
        }))
    }
    return taughtDecks
      .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
      .slice(0, 80)
      .map((d) => ({
        name: d.name,
        title: d.title,
        list: d.list,
        meta: t('frontdoor.vpShareMeta', {
          pct: (d.vp_share * 100).toFixed(0),
          year: d.date.slice(0, 4),
        }),
      }))
  })

  let highlightedName = $derived(highlightedOverride ?? selectedName)

  let highlightedDeck = $derived.by((): PickableDeck | null => {
    if (highlightedName) {
      const match = visibleDecks.find((d) => d.name === highlightedName)
      if (match) return match
    }
    return visibleDecks[0] ?? null
  })

  function confirmDeck(deck: PickableDeck | null): void {
    if (!deck) return
    onSelect({ name: deck.name, title: deck.title, list: deck.list })
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      e.preventDefault()
      onClose()
    }
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="picker-backdrop" onclick={onClose}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="picker-modal"
    role="dialog"
    aria-label={t('picker.aria', { seat: seatLabel })}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
  >
    <header class="picker-head">
      <span class="picker-title">{t('picker.title', { seat: seatLabel })}</span>
      <div class="picker-head-actions">
        {#if selectedName}
          <button type="button" class="ghost tiny" onclick={onClear}>{t('picker.resetAuto')}</button>
        {/if}
        <button type="button" class="ghost tiny" onclick={onClose}>{t('ui.esc')}</button>
      </div>
    </header>

    <div class="picker-controls">
      <div class="tab-bar" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'twda'}
          class="tab-btn"
          class:is-active={tab === 'twda'}
          onclick={() => {
            tabOverride = 'twda'
          }}
        >
          {t('picker.tab.twda')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'precon'}
          class="tab-btn"
          class:is-active={tab === 'precon'}
          onclick={() => {
            tabOverride = 'precon'
          }}
        >
          {t('frontdoor.tab.precons')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'taught'}
          class="tab-btn"
          class:is-active={tab === 'taught'}
          onclick={() => {
            tabOverride = 'taught'
          }}
        >
          {t('frontdoor.tab.teachBot')}
        </button>
      </div>
      <input
        type="text"
        class="picker-search"
        placeholder={t('picker.filterPlaceholder')}
        bind:value={query}
      />
    </div>

    <div class="picker-body">
      <div class="picker-list">
        {#if visibleDecks.length === 0}
          <div class="picker-empty">
            {tab === 'taught' && taughtDecks.length === 0
              ? t('picker.emptyTaught')
              : t('picker.emptyMatch')}
          </div>
        {:else}
          {#each visibleDecks as d (d.name)}
            <button
              type="button"
              class="deck-row"
              class:is-highlighted={highlightedDeck?.name === d.name}
              class:is-assigned={selectedName === d.name}
              onclick={() => {
                highlightedOverride = d.name
              }}
              ondblclick={() => confirmDeck(d)}
            >
              <span class="deck-title">{d.title}</span>
              <span class="deck-meta">{d.meta}</span>
            </button>
          {/each}
        {/if}
      </div>

      <div class="picker-preview">
        <DeckListPreview
          list={highlightedDeck?.list ?? null}
          title={highlightedDeck?.title ?? null}
          subtitle={highlightedDeck?.meta ?? null}
          emptyMessage={t('picker.previewEmpty')}
        />
      </div>
    </div>

    <footer class="picker-foot">
      <div class="foot-summary">
        {#if highlightedDeck}
          <span class="foot-deck-name">{highlightedDeck.title}</span>
          <span class="foot-deck-meta">{highlightedDeck.meta}</span>
        {:else}
          <span class="foot-deck-meta">{t('picker.noDeckSelected')}</span>
        {/if}
      </div>
      <div class="foot-actions">
        <button type="button" class="ghost" onclick={onClose}>{t('ui.cancel')}</button>
        <button
          type="button"
          class="primary"
          disabled={!highlightedDeck}
          onclick={() => confirmDeck(highlightedDeck)}
        >
          {t('picker.confirmDeck')}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .picker-backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgba(10, 9, 10, 0.76);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 16px;
    overflow-y: auto;
  }

  .picker-modal {
    width: min(1040px, 94vw);
    height: clamp(584px, calc(100vh - 32px), 620px);
    margin: auto 0;
    flex-shrink: 0;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: 0 20px 52px rgba(0, 0, 0, 0.85);
  }

  .picker-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .picker-title {
    font-weight: 700;
  }

  .picker-head-actions {
    display: flex;
    gap: 6px;
  }

  .tiny {
    padding: 2px 7px;
    font-size: 11px;
  }

  .picker-controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 14px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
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

  .picker-search {
    flex: 1;
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 4px 8px;
  }

  .picker-body {
    display: grid;
    grid-template-columns: 330px minmax(0, 1fr);
    flex: 1;
    min-height: 0;
  }

  .picker-list {
    overflow-y: auto;
    padding: 8px 10px 8px 14px;
    border-right: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
  }

  .picker-preview {
    padding: 10px 14px 10px 12px;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }

  .deck-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 9px;
    background: var(--bg-elevated);
    border-color: var(--border-subtle);
    text-align: left;
  }

  .deck-row:hover {
    background: var(--bg-elevated-hover);
  }

  .deck-row.is-assigned {
    border-color: var(--border-strong);
  }

  .deck-row.is-highlighted {
    border-color: var(--accent-border);
    background: rgba(55, 102, 125, 0.24);
  }

  .deck-title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .deck-meta {
    font-size: 11px;
    color: var(--ink-secondary);
    flex-shrink: 0;
  }

  .picker-empty {
    padding: 24px 12px;
    text-align: center;
    color: var(--ink-muted);
  }

  .picker-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 14px;
    border-top: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .foot-summary {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .foot-deck-name {
    font-weight: 700;
    color: var(--ink-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .foot-deck-meta {
    font-size: 11.5px;
    color: var(--ink-secondary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .foot-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
</style>
