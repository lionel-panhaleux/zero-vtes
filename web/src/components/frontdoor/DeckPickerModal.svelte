<script lang="ts">
  import type { CatalogDeck, TaughtDeck } from '@krcg/zvtes-client'
  import { classifyDeckSupertype } from '../../lib/game/decks'

  interface Props {
    seatLabel: string
    catalogDecks: CatalogDeck[]
    taughtDecks: TaughtDeck[]
    selectedName: string | null
    onSelect: (deck: { name: string; title: string; list: Record<string, number> }) => void
    onClear: () => void
    onClose: () => void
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

  let tab = $state<'twda' | 'precon' | 'taught'>('twda')
  let query = $state('')

  let filteredTwda = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return catalogDecks
      .filter((d) => d.kind === 'twda')
      .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
      .slice(0, 80)
  })

  let filteredPrecons = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return catalogDecks
      .filter((d) => d.kind === 'precon')
      .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
  })

  let filteredTaught = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return taughtDecks
      .filter((d) => !q || d.title.toLowerCase().includes(q) || d.name.toLowerCase().includes(q))
      .slice(0, 80)
  })
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="picker-backdrop"
  onclick={onClose}
  onkeydown={(e) => {
    if (e.key === 'Escape') onClose()
  }}
>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="picker-modal" role="dialog" aria-label={`Choose deck for ${seatLabel}`} tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <header class="picker-head">
      <span class="picker-title">Choose Deck · {seatLabel}</span>
      <div class="picker-head-actions">
        {#if selectedName}
          <button type="button" class="ghost tiny" onclick={onClear}>Reset to Auto</button>
        {/if}
        <button type="button" class="ghost tiny" onclick={onClose}>Esc</button>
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
          onclick={() => { tab = 'twda' }}
        >
          TWDA
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'precon'}
          class="tab-btn"
          class:is-active={tab === 'precon'}
          onclick={() => { tab = 'precon' }}
        >
          Precons
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'taught'}
          class="tab-btn"
          class:is-active={tab === 'taught'}
          onclick={() => { tab = 'taught' }}
        >
          Teach the Bot
        </button>
      </div>
      <input
        type="text"
        class="picker-search"
        placeholder="Filter decks…"
        bind:value={query}
      />
    </div>

    <div class="picker-list">
      {#if tab === 'twda'}
        {#each filteredTwda as d (d.name)}
          <button
            type="button"
            class="deck-row"
            class:is-selected={selectedName === d.name}
            onclick={() => onSelect({ name: d.name, title: d.title, list: d.list })}
          >
            <span class="deck-title">{d.title}</span>
            <span class="deck-meta">
              {classifyDeckSupertype(d.list)}
              {#if d.date} · {d.date.slice(0, 4)}{/if}
            </span>
          </button>
        {/each}
      {:else if tab === 'precon'}
        {#each filteredPrecons as d (d.name)}
          <button
            type="button"
            class="deck-row"
            class:is-selected={selectedName === d.name}
            onclick={() => onSelect({ name: d.name, title: d.title, list: d.list })}
          >
            <span class="deck-title">{d.title}</span>
            <span class="deck-meta">{d.name}</span>
          </button>
        {/each}
      {:else}
        {#if filteredTaught.length === 0}
          <div class="picker-empty">No bot deck measurements served yet.</div>
        {:else}
          {#each filteredTaught as d (d.name)}
            <button
              type="button"
              class="deck-row"
              class:is-selected={selectedName === d.name}
              onclick={() => onSelect({ name: d.name, title: d.title, list: d.list })}
            >
              <span class="deck-title">{d.title}</span>
              <span class="deck-meta">{(d.vp_share * 100).toFixed(0)}% VP share</span>
            </button>
          {/each}
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .picker-backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgba(10, 9, 10, 0.76);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .picker-modal {
    width: 540px;
    max-width: 92vw;
    max-height: 76vh;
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

  .picker-list {
    flex: 1;
    overflow-y: auto;
    padding: 8px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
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

  .deck-row:hover,
  .deck-row.is-selected {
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
    padding: 24px;
    text-align: center;
    color: var(--ink-muted);
  }
</style>
