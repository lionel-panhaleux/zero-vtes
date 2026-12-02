<script lang="ts">
  import type { InPlayView } from '@krcg/zvtes-client'
  import { getCard } from '../../lib/cards/catalog'
  import Card from './Card.svelte'

  interface Props {
    cards: InPlayView[]
    cardWidth: number
    /** Vertical title-bar step (px) between shingled cards. */
    stepPx?: number
    rimForCopy?: (copy: number | null | undefined) => 'none' | 'usable' | 'staged' | 'candidate'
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

  let cardHeight = $derived(Math.round((cardWidth * 7) / 5))
  let totalHeight = $derived(cardHeight + Math.max(0, cards.length - 1) * stepPx)
</script>

<div
  class="shingle-stack"
  style:width={`${cardWidth}px`}
  style:height={`${totalHeight}px`}
>
  {#each cards as item, idx (item.card.copy ?? `${item.card.id}-${idx}`)}
    {@const rim = rimForCopy(item.card.copy)}
    {@const info = getCard(item.card.id)}
    <div
      class="shingle-item"
      class:is-locked={item.locked}
      style:top={`${idx * stepPx}px`}
      style:z-index={idx + 1}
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
        onmouseenter={onCardHover ? () => onCardHover(item) : undefined}
        onmouseleave={onCardHover ? () => onCardHover(null) : undefined}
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

  .shingle-item:hover {
    z-index: 40 !important;
  }

  .shingle-item.is-locked {
    transform: rotate(90deg);
    transform-origin: center center;
  }
</style>
