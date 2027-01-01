<script lang="ts">
  import type { OverMessage } from '@krcg/zvtes-client'
  import { formatVp, seatLetter } from '../../lib/game/seating'
  import { END_REASON_KEYS, t } from '../../lib/i18n'

  interface Props {
    over: OverMessage
    selfSeat: number
    onReturnFrontDoor: () => void
    onReport: () => void
    onUndo?: () => void
    onResume?: () => void
  }

  let { over, selfSeat, onReturnFrontDoor, onReport, onUndo, onResume }: Props = $props()

  let isPaused = $derived(over.reason.type === 'idle_timeout' && onResume != null)
  let canUndo = $derived(Boolean(!isPaused && over.undo && over.decision != null && onUndo != null))

  let selfTurns = $derived(
    over.view.seats.find((s) => s.seat === selfSeat)?.turns_taken ?? null,
  )

  let reasonText = $derived.by(() => {
    if (over.reason.type === 'abandoned') {
      return t('endReason.abandoned', { seat: seatLetter(over.reason.seat) })
    }
    const key = END_REASON_KEYS[over.reason.type]
    return key ? t(key) : t('endReason.unknown')
  })
</script>

<div class="gameover-backdrop">
  <div class="gameover-card" role="dialog" aria-label={t('gameover.aria')}>
    <h2 class="go-title">
      {#if isPaused}
        {t('gameover.tablePaused')}
      {:else if over.winner != null}
        {t('gameover.seatWins', { seat: seatLetter(over.winner) })}
      {:else}
        {t('gameover.tableComplete')}
      {/if}
    </h2>
    <div class="go-reason">
      {#if selfTurns != null}
        {t('gameover.reasonTurns', {
          reason: reasonText,
          yourTurns: selfTurns,
          turn: over.view.turn,
        })}
      {:else}
        {t('gameover.reasonTurn', { reason: reasonText, turn: over.view.turn })}
      {/if}
    </div>

    <div class="go-table">
      {#each over.view.seats as s}
        <div class="go-row" class:is-winner={over.winner === s.seat} class:is-self={s.seat === selfSeat}>
          <span class="go-letter" class:is-self={s.seat === selfSeat}>{seatLetter(s.seat)}</span>
          <span class="go-name">{s.name}</span>
          <span class="go-vp">
            {t('seatArea.vpValue', { vp: formatVp(over.vp_halves[s.seat] ?? s.vp_halves) })}
          </span>
        </div>
      {/each}
    </div>

    <div class="go-actions">
      <button type="button" class="ghost" onclick={onReport}>{t('gameover.reportIssue')}</button>
      {#if isPaused}
        <button type="button" class="ghost" onclick={onReturnFrontDoor}>{t('gameover.newTable')}</button>
        <button type="button" class="primary" onclick={onResume}>{t('gameover.resumeTable')}</button>
      {:else}
        {#if canUndo}
          <button type="button" class="ghost" title={t('footer.undoTitle')} onclick={onUndo}>
            {t('gameover.undo')}
          </button>
        {/if}
        <button type="button" class="primary" onclick={onReturnFrontDoor}>{t('gameover.newTable')}</button>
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
    min-width: 360px;
    max-width: min(440px, calc(100% - 32px));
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
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
