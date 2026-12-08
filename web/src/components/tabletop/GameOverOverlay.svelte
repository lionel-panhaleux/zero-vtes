<script lang="ts">
  import type { OverMessage } from '@krcg/zvtes-client'
  import { formatVp, seatLetter } from '../../lib/game/seating'

  interface Props {
    over: OverMessage
    selfSeat: number
    onReturnFrontDoor: () => void
    onReport: () => void
    onResume?: () => void
  }

  let { over, selfSeat, onReturnFrontDoor, onReport, onResume }: Props = $props()

  let isPaused = $derived(over.reason.type === 'idle_timeout' && onResume != null)

  let reasonText = $derived.by(() => {
    switch (over.reason.type) {
      case 'last_standing':
        return 'Last Methuselah standing'
      case 'time_limit':
        return 'Time limit reached'
      case 'humans_ousted':
        return 'All human seats ousted'
      case 'abandoned':
        return `Abandoned by Seat ${seatLetter(over.reason.seat)}`
      case 'idle_timeout':
        return 'Paused (idle timeout)'
      case 'engine_error':
        return 'Engine error'
      default:
        return over.reason.type.replace(/_/g, ' ')
    }
  })
</script>

<div class="gameover-backdrop">
  <div class="gameover-card" role="dialog" aria-label="Game over">
    <h2 class="go-title">
      {#if isPaused}
        Table Paused
      {:else if over.winner != null}
        Seat {seatLetter(over.winner)} Wins
      {:else}
        Table Complete
      {/if}
    </h2>
    <div class="go-reason">{reasonText} · Turn {over.view.turn}</div>

    <div class="go-table">
      {#each over.view.seats as s}
        <div class="go-row" class:is-winner={over.winner === s.seat} class:is-self={s.seat === selfSeat}>
          <span class="go-letter" class:is-self={s.seat === selfSeat}>{seatLetter(s.seat)}</span>
          <span class="go-name">{s.name}</span>
          <span class="go-vp">{formatVp(over.vp_halves[s.seat] ?? s.vp_halves)} VP</span>
        </div>
      {/each}
    </div>

    <div class="go-actions">
      <button type="button" class="ghost" onclick={onReport}>Report Issue</button>
      {#if isPaused}
        <button type="button" class="ghost" onclick={onReturnFrontDoor}>New Table</button>
        <button type="button" class="primary" onclick={onResume}>Resume Table</button>
      {:else}
        <button type="button" class="primary" onclick={onReturnFrontDoor}>New Table</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .gameover-backdrop {
    position: absolute;
    inset: 0;
    z-index: 80;
    background: rgba(10, 9, 10, 0.72);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .gameover-card {
    width: 360px;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    padding: 20px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.85);
  }

  .go-title {
    margin: 0 0 4px;
    font-family: var(--font-title);
    font-size: 22px;
    color: var(--ink-primary);
  }

  .go-reason {
    color: var(--ink-secondary);
    font-size: 12px;
    margin-bottom: 14px;
  }

  .go-table {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 18px;
  }

  .go-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 3px;
  }

  .go-row.is-winner {
    border-color: var(--accent-border);
    background: rgba(55, 102, 125, 0.24);
  }

  .go-letter {
    width: 22px;
    height: 22px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 3px;
    background: var(--bg-rail);
    font-weight: 700;
  }

  .go-letter.is-self {
    background: var(--silver);
    color: #0a090a;
  }

  .go-name {
    flex: 1;
    font-weight: 600;
  }

  .go-vp {
    font-family: var(--font-number);
    font-weight: 800;
    color: var(--silver);
  }

  .go-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
