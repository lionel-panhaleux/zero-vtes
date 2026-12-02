<script lang="ts">
  import type { InPlayView } from '@krcg/zvtes-client'
  import { getCard } from '../../lib/cards/catalog'
  import type { CardRim } from '../../lib/game/interaction'
  import Card from './Card.svelte'

  interface Props {
    cards: InPlayView[]
    cardWidth: number
    stepPx?: number
    rimForCopy?: (copy: number | null | undefined) => CardRim
    onCardClick?: (item: InPlayView, ev: MouseEvent) => void
    onCardHover?: (item: InPlayView | null) => void
  }

  let {
    cards,
    cardWidth,
    stepPx = 15,
    rimForCopy = () => 'none',
    onCardClick,
    onCardHover,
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
  aria-label="Stacked permanents"
  bind:this={stackEl}
  style:width={`${cardWidth}px`}
  style:height={`${totalHeight}px`}
  onpointermove={handlePointerMove}
  onpointerleave={handlePointerLeave}
>
  {#each cards as item, idx (item.card.copy ?? `${item.card.id}-${idx}`)}
    {@const rim = rimForCopy(item.card.copy)}
    {@const info = getCard(item.card.id)}
    <div
      class="shingle-item"
      class:is-locked={item.locked}
      style:top={`${idx * stepPx}px`}
      style:z-index={raisedIdx === idx ? 40 : idx + 1}
      title={info?.printed_name ?? ''}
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
</style>
