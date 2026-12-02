<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    /** Card width in px; slot occupies a fixed square `cardH x cardH` (`docs/web-ui.md` §3). */
    cardWidth: number
    locked?: boolean
    children: Snippet
  }

  let { cardWidth, locked = false, children }: Props = $props()

  let cardHeight = $derived(Math.round((cardWidth * 7) / 5))
</script>

<div
  class="card-slot"
  style:width={`${cardHeight}px`}
  style:height={`${cardHeight}px`}
>
  <div class="slot-rotator" class:is-locked={locked}>
    {@render children()}
  </div>
</div>

<style>
  .card-slot {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .slot-rotator {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: transform 180ms cubic-bezier(0.2, 0.8, 0.2, 1);
    transform-origin: center center;
  }

  .slot-rotator.is-locked {
    transform: rotate(90deg);
  }
</style>
