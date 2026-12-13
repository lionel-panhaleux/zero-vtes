<script lang="ts">
  import type { DeckList } from '@krcg/zvtes-client'
  import {
    buildDeckPreview,
    resolveLoupeCardId,
  } from '../../lib/game/decks'
  import { formatCardTypeGroup, t } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'

  interface Props {
    list: DeckList | null | undefined
    title?: string | null
    subtitle?: string | null
    emptyMessage?: string
    loupeWidth?: number
  }

  let {
    list,
    title = null,
    subtitle = null,
    emptyMessage,
    loupeWidth = 244,
  }: Props = $props()

  let resolvedEmptyMessage = $derived(emptyMessage ?? t('deck.preview.selectDeck'))

  let hoveredCardId = $state<number | null>(null)
  let pinnedCardId = $state<number | null>(null)
  let scrollEl = $state<HTMLDivElement | null>(null)

  let summary = $derived(buildDeckPreview(list))
  let activeCardId = $derived(resolveLoupeCardId(summary, hoveredCardId, pinnedCardId))
  let loupeHeight = $derived(Math.round((loupeWidth * 7) / 5))

  $effect(() => {
    const _list = list
    hoveredCardId = null
    pinnedCardId = null
    if (scrollEl) {
      scrollEl.scrollTop = 0
    }
  })

  function togglePin(cardId: number): void {
    pinnedCardId = pinnedCardId === cardId ? null : cardId
  }
</script>

<div class="deck-preview">
  {#if title || summary.totalCount > 0}
    <div class="preview-head">
      <div class="preview-title-wrap">
        {#if title}
          <span class="preview-title" title={title}>{title}</span>
        {/if}
        {#if subtitle}
          <span class="preview-sub">{subtitle}</span>
        {/if}
      </div>
      {#if summary.totalCount > 0}
        <span
          class="preview-totals"
          title={t('deck.preview.totalsTooltip', {
            crypt: summary.cryptCount,
            library: summary.libraryCount,
          })}
        >
          {t('deck.preview.totalsShort', {
            crypt: summary.cryptCount,
            library: summary.libraryCount,
          })}
        </span>
      {/if}
    </div>
  {/if}

  <div class="preview-body">
    <div
      class="deck-scroll"
      bind:this={scrollEl}
      onmouseleave={() => {
        hoveredCardId = null
      }}
      role="region"
      aria-label={t('deck.preview.aria')}
    >
      {#if summary.totalCount === 0}
        <div class="preview-empty">{resolvedEmptyMessage}</div>
      {:else}
        {#if summary.crypt.length > 0}
          <section class="deck-section">
            <header class="section-head">
              <span class="section-name">{t('deck.preview.cryptHeader', { count: summary.cryptCount })}</span>
              {#if summary.cryptAvgCap != null}
                <span class="section-meta">{t('deck.preview.avgCap', { avg: summary.cryptAvgCap.toFixed(1) })}</span>
              {/if}
            </header>
            <div class="section-rows">
              {#each summary.crypt as card (card.id)}
                <button
                  type="button"
                  class="card-row"
                  class:is-active={activeCardId === card.id}
                  class:is-pinned={pinnedCardId === card.id}
                  aria-pressed={pinnedCardId === card.id}
                  onmouseenter={() => {
                    hoveredCardId = card.id
                  }}
                  onclick={() => togglePin(card.id)}
                >
                  <span class="card-count">{card.count}×</span>
                  <span class="card-name">{card.name}</span>
                  {#if pinnedCardId === card.id}
                    <span class="pin-dot" aria-label={t('deck.preview.pinned')}></span>
                  {/if}
                  <span
                    class="cap-badge"
                    title={card.capacity != null
                      ? t('deck.preview.capacity', { n: card.capacity })
                      : t('deck.preview.capacityUnknown')}
                  >
                    {card.capacity ?? '—'}
                  </span>
                </button>
              {/each}
            </div>
          </section>
        {/if}

        {#each summary.libraryGroups as group (group.type)}
          <section class="deck-section">
            <header class="section-head">
              <span class="section-name">{formatCardTypeGroup(group.type)}</span>
              <span class="section-count">{group.count}</span>
            </header>
            <div class="section-rows">
              {#each group.cards as card (card.id)}
                <button
                  type="button"
                  class="card-row"
                  class:is-active={activeCardId === card.id}
                  class:is-pinned={pinnedCardId === card.id}
                  aria-pressed={pinnedCardId === card.id}
                  onmouseenter={() => {
                    hoveredCardId = card.id
                  }}
                  onclick={() => togglePin(card.id)}
                >
                  <span class="card-count">{card.count}×</span>
                  <span class="card-name">{card.name}</span>
                  {#if pinnedCardId === card.id}
                    <span class="pin-dot" aria-label={t('deck.preview.pinned')}></span>
                  {/if}
                </button>
              {/each}
            </div>
          </section>
        {/each}
      {/if}
    </div>

    <div class="loupe-col" style:width={`${loupeWidth}px`}>
      {#if activeCardId != null}
        <Card cardId={activeCardId} width={loupeWidth} loupe={true} />
      {:else}
        <div
          class="loupe-empty"
          style:width={`${loupeWidth}px`}
          style:height={`${loupeHeight}px`}
        >
          <span>{t('deck.preview.hoverCard')}</span>
        </div>
      {/if}

      <div class="loupe-bar">
        {#if pinnedCardId != null}
          <span class="loupe-status is-pinned">
            {hoveredCardId != null && hoveredCardId !== pinnedCardId
              ? t('deck.preview.previewingPinned')
              : t('deck.preview.pinned')}
          </span>
          <button
            type="button"
            class="ghost unpin-btn"
            onclick={() => {
              pinnedCardId = null
            }}
          >
            {t('deck.preview.unpin')}
          </button>
        {:else if activeCardId != null}
          <span class="loupe-status">{t('deck.preview.hoverOrPin')}</span>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .deck-preview {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    min-height: 0;
    height: 100%;
    background: var(--bg-void);
    border: 1px solid var(--border-subtle);
    border-radius: 3px;
    padding: 9px 10px;
  }

  .preview-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .preview-title-wrap {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .preview-title {
    font-weight: 700;
    font-size: 13px;
    color: var(--ink-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .preview-sub {
    font-size: 11px;
    color: var(--ink-muted);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .preview-totals {
    font-family: var(--font-number);
    font-size: 11.5px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--ink-secondary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .preview-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 10px;
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .deck-scroll {
    overflow-y: auto;
    min-height: 0;
    min-width: 0;
    padding-right: 4px;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .preview-empty {
    margin: auto 0;
    padding: 20px 12px;
    text-align: center;
    color: var(--ink-muted);
    font-size: 12px;
    line-height: 1.45;
  }

  .deck-section {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 6px;
    padding: 2px 4px 3px;
    border-bottom: 1px solid var(--border-subtle);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    color: var(--ink-secondary);
  }

  .section-meta,
  .section-count {
    font-family: var(--font-number);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    text-transform: none;
    letter-spacing: 0;
    color: var(--ink-muted);
  }

  .section-rows {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .card-row {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 3px 5px;
    border: 1px solid transparent;
    border-radius: 2px;
    background: transparent;
    text-align: left;
    font-size: 12px;
    line-height: 1.3;
    color: var(--ink-primary);
  }

  .card-row:hover {
    background: var(--bg-elevated);
  }

  .card-row.is-active {
    background: var(--bg-elevated);
    border-color: var(--border-strong);
  }

  .card-row.is-pinned {
    background: rgba(55, 102, 125, 0.28);
    border-color: var(--accent-border);
  }

  .card-count {
    font-family: var(--font-number);
    font-size: 11px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--ink-secondary);
    min-width: 22px;
    text-align: right;
    flex-shrink: 0;
  }

  .card-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pin-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-border);
    flex-shrink: 0;
  }

  .cap-badge {
    font-family: var(--font-number);
    font-size: 10.5px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--ink-primary);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    min-width: 20px;
    padding: 0 4px;
    text-align: center;
    line-height: 1.45;
    flex-shrink: 0;
  }

  .loupe-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .loupe-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-cloth);
    border: 1px solid var(--border-subtle);
    border-radius: 5.0% / 3.6%;
    color: var(--ink-muted);
    font-size: 12px;
    text-align: center;
    padding: 12px;
  }

  .loupe-bar {
    width: 100%;
    min-height: 20px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .loupe-status {
    font-size: 11px;
    color: var(--ink-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .loupe-status.is-pinned {
    color: var(--silver);
    font-weight: 600;
  }

  .unpin-btn {
    padding: 1px 7px;
    font-size: 11px;
    line-height: 1.4;
    flex-shrink: 0;
  }
</style>
