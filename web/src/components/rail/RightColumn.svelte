<script lang="ts">
  import type { InPlayView, TableView } from '@krcg/zvtes-client'
  import { cardDisplayName } from '@krcg/vtes-card/core'
  import { formatPassOption } from '../../lib/game/interaction'
  import { seatLetter } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import Card from '../cards/Card.svelte'
  import { SvgIcon } from '@krcg/vtes-card/svelte'
  import { CARD_ASSETS } from '../../lib/config'
  import FeedbackModal from './FeedbackModal.svelte'
  import StagePanel from './StagePanel.svelte'

  interface Props {
    view: TableView
    controller: GameController
    onLeave: () => void
  }

  let { view, controller, onLeave }: Props = $props()

  let logEl = $state<HTMLDivElement | null>(null)
  let previewAtt = $state<InPlayView | null>(null)
  let subject = $derived(controller.loupeSubject)
  let activePreviewAtt = $derived.by((): InPlayView | null => {
    if (!previewAtt || !subject?.minion) return null
    const targetCopy = previewAtt.card.copy
    return (
      subject.minion.cards.find((c) =>
        targetCopy != null ? c.card.copy === targetCopy : c === previewAtt,
      ) ?? null
    )
  })
  let inter = $derived(controller.interaction)
  let canUndo = $derived(Boolean(controller.decision?.undo))
  let canPass = $derived(Boolean(inter.passOption))
  let hasUncastVotes = $derived(
    Boolean(
      controller.decision?.votes &&
        (controller.decision.votes.favor > 0 || controller.decision.votes.against > 0),
    ),
  )
  let passLabel = $derived(
    inter.passOption
      ? formatPassOption(inter.passOption, view, controller.decision).label
      : 'Pass',
  )

  $effect(() => {
    const _key = subject?.minion?.card.copy ?? null
    void _key
    previewAtt = null
  })

  $effect(() => {
    const _len = controller.log.length
    if (logEl && _len >= 0) {
      logEl.scrollTop = logEl.scrollHeight
    }
  })

  let phaseLabel = $derived.by(() => {
    const base = view.phase.toUpperCase()
    if (view.phase === 'influence' && view.transfers != null) {
      return `${base} (${view.transfers}T)`
    }
    return base
  })
</script>

<aside class="right-column">
  <div class="loupe-box">
    {#if activePreviewAtt}
      <Card
        cardId={activePreviewAtt.card.id ?? null}
        width={244}
        loupe={true}
        counters={(activePreviewAtt.counters ?? 0) > 0 ? activePreviewAtt.counters : null}
        vandal={activePreviewAtt.vandal ?? null}
        contested={Boolean(activePreviewAtt.contested)}
      />
    {:else if subject && (subject.cardId != null || subject.faceDown)}
      <Card
        cardId={subject.cardId}
        faceDown={Boolean(subject.faceDown)}
        cryptBack={Boolean(subject.cryptBack)}
        width={244}
        loupe={true}
        blood={subject.minion?.blood ?? null}
        capacity={subject.minion?.capacity ?? null}
        counters={subject.inPlay && (subject.inPlay.counters ?? 0) > 0 ? subject.inPlay.counters : null}
        vandal={subject.inPlay?.vandal ?? null}
        contested={Boolean(subject.minion?.contested || subject.inPlay?.contested)}
        minionKind={subject.minion?.kind ?? null}
        sect={subject.minion?.sect ?? null}
        title={subject.minion?.title ?? null}
        traits={subject.minion?.traits ?? []}
        disciplines={subject.minion?.disciplines ?? null}
        markers={subject.minion?.markers ?? []}
      />
    {:else}
      <div class="loupe-empty">
        <span>Hover any card to inspect</span>
      </div>
    {/if}
  </div>

  {#if subject?.minion && subject.minion.cards.length > 0}
    <div
      class="loupe-att-strip"
      aria-label="Attached cards"
      role="region"
      onmouseleave={() => {
        previewAtt = null
      }}
    >
      <span class="loupe-att-tag">ON CARD</span>
      <div class="loupe-att-list">
        {#each subject.minion.cards as att, idx (att.card.copy ?? `${att.card.id}-${idx}`)}
          {@const isPreview =
            activePreviewAtt != null &&
            (activePreviewAtt.card.copy != null
              ? activePreviewAtt.card.copy === att.card.copy
              : activePreviewAtt === att)}
          <button
            type="button"
            class="loupe-att-chip"
            class:is-preview={isPreview}
            onmouseenter={() => {
              previewAtt = att
            }}
            onmouseleave={() => {
              if (previewAtt === att) previewAtt = null
            }}
            onfocus={() => {
              previewAtt = att
            }}
            onblur={() => {
              if (previewAtt === att) previewAtt = null
            }}
          >
            {cardDisplayName(att.card.id)}{(att.counters ?? 0) > 0 ? ` (${att.counters})` : ''}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <div class="engine-log" bind:this={logEl} aria-label="Game log">
    {#each controller.log as entry (entry.id)}
      <div class="log-line" class:log-turn={entry.kind === 'turn'} class:log-phase={entry.kind === 'phase'} class:log-combat={entry.kind === 'combat'}>
        {#each entry.tokens as tok}
          {#if tok.kind === 'seat'}
            <span class="log-seat">{tok.letter}</span>
          {:else if tok.kind === 'card'}
            <button
              type="button"
              class="log-card"
              onmouseenter={() => {
                controller.hovered = { cardId: tok.cardId }
              }}
              onmouseleave={() => {
                controller.hovered = null
              }}
            >
              {tok.name}
            </button>
          {:else if tok.kind === 'disc'}
            <span class="log-disc">
              <SvgIcon kind="disc" code={tok.code} superior={tok.superior} backed={true} size="13px" assets={CARD_ASSETS} />
            </span>
          {:else if tok.kind === 'delta'}
            <span class="log-delta" class:delta-crimson={tok.tone === 'crimson'} class:delta-silver={tok.tone === 'silver'}>
              {tok.text}
            </span>
          {:else}
            <span>{tok.text}</span>
          {/if}
        {/each}
      </div>
    {/each}
  </div>

  <StagePanel {view} {controller} />

  <footer class="rail-footer">
    {#if controller.feedbackNotice}
      <div class="feedback-toast">{controller.feedbackNotice}</div>
    {/if}

    <div class="footer-status">
      <span class="turn-badge">T{view.turn} · {seatLetter(view.active)}</span>
      <span class="phase-badge">{phaseLabel}</span>
    </div>

    <div class="footer-controls">
      <label class="smart-pass-row">
        <span class="sp-label">Smart pass</span>
        <button
          type="button"
          role="switch"
          aria-label="Toggle smart pass"
          aria-checked={controller.smartPass}
          class="sp-switch"
          class:is-on={controller.smartPass}
          onclick={() => controller.toggleSmartPass()}
        >
          <span class="sp-knob"></span>
        </button>
      </label>
      <div class="footer-meta-btns">
        <button
          type="button"
          class="ghost meta-btn"
          title="Send UI, card, or rules feedback (Shift+F)"
          onclick={() => {
            controller.feedbackOpen = true
          }}
        >
          Feedback
        </button>
        <button
          type="button"
          class="ghost meta-btn"
          title="Leave table"
          onclick={onLeave}
        >
          Exit
        </button>
      </div>
    </div>

    <div class="footer-actions">
      <button
        type="button"
        class="undo-btn"
        disabled={!canUndo}
        title="Undo last decision (Backspace)"
        onclick={() => controller.undo()}
      >
        Undo
      </button>
      <button
        type="button"
        class="pass-btn"
        class:primary={!hasUncastVotes || controller.pacing}
        disabled={!canPass && !controller.pacing}
        title={controller.pacing ? 'Fast-forward opponent play (Space)' : `${passLabel} (Space)`}
        onclick={() => controller.pass()}
      >
        <span class="pass-btn-label">{controller.pacing ? 'Skip ▶▶' : passLabel}</span>
        <kbd>Space</kbd>
      </button>
    </div>
  </footer>
</aside>

{#if controller.feedbackOpen}
  <FeedbackModal
    onSubmit={(txt) => controller.sendFeedback(txt)}
    onClose={() => {
      controller.feedbackOpen = false
    }}
  />
{/if}

<style>
  .right-column {
    width: var(--rail-width);
    min-width: var(--rail-width);
    max-width: var(--rail-width);
    height: 100%;
    background: var(--bg-rail);
    border-left: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    flex-shrink: 0;
  }

  .loupe-box {
    width: 244px;
    height: 342px;
    flex-shrink: 0;
    background: var(--bg-void);
    border-bottom: 1px solid var(--border-subtle);
    overflow: hidden;
  }

  .loupe-empty {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-muted);
    font-size: 12px;
  }

  .loupe-att-strip {
    display: flex;
    align-items: flex-start;
    gap: 5px;
    padding: 4px 8px;
    background: rgba(18, 16, 18, 0.92);
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .loupe-att-tag {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--ink-muted);
    padding-top: 2px;
    flex-shrink: 0;
  }

  .loupe-att-list {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    min-width: 0;
  }

  .loupe-att-chip {
    padding: 1px 5px;
    font-size: 10.5px;
    color: var(--ink-primary);
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--border-subtle);
    border-radius: 3px;
    text-align: left;
  }

  .loupe-att-chip:hover,
  .loupe-att-chip.is-preview {
    border-color: var(--accent-border);
    background: var(--accent-bg);
    color: #fff;
  }

  .engine-log {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11.5px;
    line-height: 1.35;
  }

  .log-line {
    color: var(--ink-secondary);
    word-break: break-word;
  }

  .log-line.log-turn {
    margin-top: 6px;
    padding-top: 4px;
    border-top: 1px solid var(--border-subtle);
    color: var(--silver);
    font-weight: 700;
  }

  .log-line.log-phase {
    font-size: 10px;
    letter-spacing: 0.06em;
    color: var(--ink-muted);
    font-weight: 700;
  }

  .log-line.log-combat {
    color: #efc4c9;
  }

  .log-seat {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 15px;
    height: 15px;
    padding: 0 3px;
    border-radius: 2px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-weight: 700;
    font-size: 10px;
    vertical-align: baseline;
  }

  .log-card {
    display: inline;
    padding: 0;
    margin: 0;
    background: none;
    border: none;
    color: var(--ink-primary);
    font-weight: 600;
    text-decoration: underline dotted rgba(168, 159, 152, 0.45);
  }

  .log-card:hover {
    background: none;
    color: var(--silver);
  }

  .log-disc {
    display: inline-flex;
    vertical-align: -2px;
    margin: 0 1px;
  }

  .log-delta {
    font-weight: 700;
  }

  .delta-crimson {
    color: var(--crimson-bright);
  }

  .delta-silver {
    color: var(--silver);
  }

  .rail-footer {
    flex-shrink: 0;
    padding: 8px 9px;
    background: var(--bg-void);
    border-top: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .feedback-toast {
    font-size: 11px;
    color: var(--silver);
    background: rgba(55, 102, 125, 0.25);
    border: 1px solid var(--accent-border);
    border-radius: 3px;
    padding: 4px 6px;
  }

  .footer-status {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .footer-controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .turn-badge {
    font-weight: 700;
    font-size: 11px;
    color: var(--silver);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    padding: 2px 5px;
    border-radius: 3px;
    flex-shrink: 0;
  }

  .phase-badge {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    color: var(--ink-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .footer-meta-btns {
    display: flex;
    gap: 4px;
    flex-shrink: 0;
  }

  .meta-btn {
    padding: 2px 6px;
    font-size: 11px;
  }

  .smart-pass-row {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
    font-size: 11.5px;
    color: var(--ink-secondary);
  }

  .sp-switch {
    position: relative;
    width: 34px;
    height: 18px;
    padding: 0;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
  }

  .sp-switch.is-on {
    background: var(--accent-bg);
    border-color: var(--accent-border);
  }

  .sp-knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--ink-primary);
    transition: transform 140ms ease;
  }

  .sp-switch.is-on .sp-knob {
    transform: translateX(16px);
  }

  .footer-actions {
    display: grid;
    grid-template-columns: 74px 1fr;
    gap: 6px;
  }

  .undo-btn {
    padding: 7px 6px;
    font-weight: 600;
  }

  .pass-btn {
    padding: 7px 10px;
    min-width: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .pass-btn-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pass-btn kbd {
    flex-shrink: 0;
    font-family: inherit;
    font-size: 10px;
    padding: 1px 4px;
    border-radius: 2px;
    background: rgba(10, 9, 10, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.2);
    font-weight: 600;
  }
</style>
