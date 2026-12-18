<script lang="ts">
  import type { InPlayView } from '@krcg/zvtes-client'
  import type { CardRim } from '../../lib/game/interaction'
  import { localizedCardName, t, tp } from '../../lib/i18n'
  import Card from './Card.svelte'

  interface Props {
    cards: InPlayView[]
    cardWidth: number
    stepPx?: number
    rimForCopy?: (copy: number | null | undefined) => CardRim
    onCardClick?: (item: InPlayView, ev: MouseEvent) => void
    onCardHover?: (item: InPlayView | null) => void
    onStoredClick?: (item: InPlayView, ev: MouseEvent) => void
  }

  let {
    cards,
    cardWidth,
    stepPx = 15,
    rimForCopy = () => 'none',
    onCardClick,
    onCardHover,
    onStoredClick,
  }: Props = $props()

  let stackEl = $state<HTMLDivElement | null>(null)
  let raisedIdx = $state<number | null>(null)
  let lastHoveredCopy = $state<number | null | undefined>(undefined)

  let cardHeight = $derived(Math.round((cardWidth * 7) / 5))
  let totalHeight = $derived(cardHeight + Math.max(0, cards.length - 1) * stepPx)

  function handlePointerMove(ev: PointerEvent): void {
    if (!stackEl || cards.length === 0) return
    const rect = stackEl.getBoundingClientRect()
    const y = ev.clientY - rect.top
    const topCardStart = (cards.length - 1) * stepPx
    if (y >= 0 && y < topCardStart) {
      const nextRaised = Math.max(
        0,
        Math.min(cards.length - 2, Math.floor(y / stepPx)),
      )
      raisedIdx = nextRaised
      const activeItem = cards[nextRaised] ?? null
      if (onCardHover && activeItem?.card.copy !== lastHoveredCopy) {
        lastHoveredCopy = activeItem?.card.copy
        onCardHover(activeItem)
      }
      return
    }
    if (
      raisedIdx != null &&
      raisedIdx < cards.length - 1 &&
      y < topCardStart + Math.round(cardHeight * 0.55)
    ) {
      return
    }
    raisedIdx = null
    const activeItem = cards[cards.length - 1] ?? null
    if (onCardHover && activeItem?.card.copy !== lastHoveredCopy) {
      lastHoveredCopy = activeItem?.card.copy
      onCardHover(activeItem)
    }
  }

  function handlePointerLeave(): void {
    raisedIdx = null
    lastHoveredCopy = undefined
    onCardHover?.(null)
  }
</script>

<div
  class="shingle-stack"
  role="group"
  aria-label={t('board.stackedPermanents')}
  bind:this={stackEl}
  style:width={`${cardWidth}px`}
  style:height={`${totalHeight}px`}
  onpointermove={handlePointerMove}
  onpointerleave={handlePointerLeave}
>
  {#each cards as item, idx (item.card.copy ?? `${item.card.id}-${idx}`)}
    {@const rim = rimForCopy(item.card.copy)}
    <div
      class="shingle-item"
      class:is-locked={item.locked}
      style:top={`${idx * stepPx}px`}
      style:z-index={raisedIdx === idx ? 40 : idx + 1}
      title={localizedCardName(item.card.id, '')}
    >
      <Card
        cardId={item.card.id}
        width={cardWidth}
        {rim}
        counters={(item.counters ?? 0) > 0 ? item.counters : null}
        vandal={item.vandal ?? null}
        contested={Boolean(item.contested)}
        nth={item.card.nth ?? null}
        onclick={onCardClick ? (ev) => onCardClick(item, ev) : undefined}
      />
      {#if (item.stored?.length ?? 0) > 0 && onStoredClick}
        <button
          type="button"
          class="stored-count-badge"
          title={tp('card.storedTooltip', item.stored!.length)}
          onclick={(ev) => {
            ev.stopPropagation()
            onStoredClick(item, ev)
          }}
        >
          {item.stored!.length}
        </button>
      {/if}
    </div>
  {/each}
</div>

<style>
  .shingle-stack {
    position: relative;
    flex-shrink: 0;
  }

  .shingle-item {
    position: absolute;
    left: 0;
    transition: transform 150ms ease, top 150ms ease;
  }

  .shingle-item.is-locked {
    transform: rotate(90deg);
    transform-origin: center center;
  }

  .stored-count-badge {
    position: absolute;
    bottom: 4px;
    left: 4px;
    z-index: 12;
    min-width: 18px;
    height: 16px;
    padding: 0 4px;
    border-radius: 999px;
    background: rgba(23, 21, 22, 0.92);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-family: var(--font-number);
    font-size: 10px;
    font-weight: 800;
    line-height: 1;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
  }

  .stored-count-badge:hover {
    border-color: var(--silver);
    background: var(--bg-elevated-hover);
  }

  .shingle-item:not(:last-child) .stored-count-badge {
    top: 1px;
    left: 3px;
    bottom: auto;
    min-width: 15px;
    height: 12px;
    padding: 0 3px;
    font-size: 9px;
  }
</style>
