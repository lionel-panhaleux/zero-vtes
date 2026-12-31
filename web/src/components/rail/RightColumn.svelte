<script lang="ts">
  import type { Card as WireCard, InPlayView, TableView } from '@krcg/zvtes-client'
  import { getCard, parseRulingText } from '@krcg/vtes-card/core'
  import {
    formatPassOption,
    getHoverActionHint,
    refreshLoupeSubject,
    type LoupeSubject,
  } from '../../lib/game/interaction'
  import { computeLoupeZoomWidth, computeRailWidth } from '../../lib/game/layout'
  import { PLAYBACK_SPEEDS, type PlaybackSpeed } from '../../lib/game/log'
  import { seatLetter } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import { formatCardType, formatPhase, localizedCardName, t, tp } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'
  import LocaleSelector from '../common/LocaleSelector.svelte'
  import HelpMenu from '../tutorial/HelpMenu.svelte'
  import { SvgIcon } from '@krcg/vtes-card/svelte'
  import { CARD_ASSETS } from '../../lib/config'
  import FeedbackModal from './FeedbackModal.svelte'
  import StagePanel from './StagePanel.svelte'

  interface Props {
    view: TableView
    controller: GameController
    onLeave: () => void
    railWidth?: number
  }

  let { view, controller, onLeave, railWidth: railWidthProp }: Props = $props()

  let viewportW = $state(typeof window !== 'undefined' ? window.innerWidth : 1366)
  let viewportH = $state(typeof window !== 'undefined' ? window.innerHeight : 768)

  $effect(() => {
    if (typeof window === 'undefined') return
    const onResize = () => {
      viewportW = window.innerWidth
      viewportH = window.innerHeight
    }
    onResize()
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
  })

  let railWidth = $derived(railWidthProp ?? computeRailWidth(viewportW, viewportH))
  let loupeHeight = $derived(Math.round((railWidth * 7) / 5))
  let zoomWidth = $derived(computeLoupeZoomWidth(viewportW, viewportH))

  let logEl = $state<HTMLDivElement | null>(null)
  let zoomScrimEl = $state<HTMLDivElement | null>(null)
  let previewAtt = $state<InPlayView | null>(null)
  let previewStored = $state<WireCard | null>(null)
  let zoomRulingsOpen = $state(false)
  let subject = $derived(controller.loupeSubject)
  let liveZoomed = $derived(
    controller.loupeZoomed ? refreshLoupeSubject(controller.loupeZoomed, view) : null,
  )
  let zoomedRulings = $derived(
    liveZoomed && !liveZoomed.faceDown ? (getCard(liveZoomed.cardId)?.rulings ?? []) : [],
  )
  let zoomHeight = $derived(Math.round((zoomWidth * 7) / 5))

  $effect(() => {
    const _zoomKey = liveZoomed?.cardId ?? null
    void _zoomKey
    zoomRulingsOpen = false
  })

  $effect(() => {
    if (liveZoomed && zoomScrimEl) {
      zoomScrimEl.focus()
    }
  })
  let activePreviewAtt = $derived.by((): InPlayView | null => {
    if (!previewAtt || !subject?.minion) return null
    const targetCopy = previewAtt.card.copy
    return (
      subject.minion.cards.find((c) =>
        targetCopy != null ? c.card.copy === targetCopy : c === previewAtt,
      ) ?? null
    )
  })
  let storedInfo = $derived.by(
    (): { hostCopy: number | null; hostSeat: number | null; cards: WireCard[] } => {
      const raw = subject?.inPlay?.stored ?? subject?.minion?.stored ?? []
      if (raw.length === 0) return { hostCopy: null, hostSeat: null, cards: [] }
      const hostCopy = subject?.inPlay?.card.copy ?? subject?.minion?.card.copy ?? null
      let hostSeat: number | null = null
      if (hostCopy != null) {
        for (const s of view.seats) {
          if (
            s.in_play.some((c) => c.card.copy === hostCopy) ||
            [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])].some(
              (m) =>
                m.card.copy === hostCopy ||
                m.cards.some((a) => a.card.copy === hostCopy),
            )
          ) {
            hostSeat = s.seat
            break
          }
        }
      }
      return { hostCopy, hostSeat, cards: [...raw].reverse() }
    },
  )
  let visibleStored = $derived(storedInfo.cards.filter((c) => c.id != null))
  let hiddenStoredCount = $derived(storedInfo.cards.length - visibleStored.length)
  let activePreviewStored = $derived.by((): WireCard | null => {
    if (!previewStored) return null
    return (
      storedInfo.cards.find((c) =>
        previewStored?.copy != null
          ? c.copy === previewStored.copy
          : c.id != null && c.id === previewStored?.id,
      ) ?? null
    )
  })
  let displayedLoupe = $derived.by((): LoupeSubject | null => {
    if (activePreviewAtt) {
      return { cardId: activePreviewAtt.card.id ?? null, inPlay: activePreviewAtt }
    }
    if (activePreviewStored && activePreviewStored.id != null) {
      return { cardId: activePreviewStored.id }
    }
    if (subject && (subject.cardId != null || subject.faceDown)) {
      return subject
    }
    return null
  })
  let inter = $derived(controller.interaction)
  let hoverHint = $derived(
    !controller.pacing && !activePreviewAtt && !activePreviewStored
      ? getHoverActionHint(
          controller.hovered,
          controller.decision,
          view,
          controller.stage,
          inter,
          controller.combatPressState,
        )
      : null,
  )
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
      : t('pass.default'),
  )

  $effect(() => {
    const _key = subject?.minion?.card.copy ?? subject?.inPlay?.card.copy ?? null
    void _key
    previewAtt = null
    previewStored = null
  })

  $effect(() => {
    const _len = controller.log.length
    if (logEl && _len >= 0) {
      logEl.scrollTop = logEl.scrollHeight
    }
  })

  let phaseLabel = $derived.by(() => {
    const base = formatPhase(view.phase).toUpperCase()
    if (view.phase === 'influence' && view.transfers != null) {
      return t('footer.phaseWithTransfers', { phase: base, n: view.transfers })
    }
    return base
  })
</script>

<aside class="right-column" style:--rail-width={`${railWidth}px`}>
  <div
    class="loupe-box"
    data-tour="tt-loupe"
    style:width={`${railWidth}px`}
    style:height={`${loupeHeight}px`}
    role="region"
    aria-label={t('loupe.aria')}
    onmouseenter={() => controller.pausePacing('loupe')}
    onmouseleave={() => controller.resumePacing('loupe')}
  >
    {#if displayedLoupe}
      <button
        type="button"
        class="loupe-trigger"
        title={t('loupe.zoomTitle')}
        aria-label={t('loupe.zoomAria')}
        onclick={() => controller.openLoupeZoom(displayedLoupe)}
      >
        <Card
          cardId={displayedLoupe.cardId}
          faceDown={Boolean(displayedLoupe.faceDown)}
          cryptBack={Boolean(displayedLoupe.cryptBack)}
          width={railWidth}
          loupe={true}
          blood={displayedLoupe.minion?.blood ?? null}
          capacity={displayedLoupe.minion?.capacity ?? null}
          strength={displayedLoupe.minion?.strength ?? null}
          bleed={displayedLoupe.minion?.bleed ?? null}
          mode={displayedLoupe.minion?.mode ?? displayedLoupe.inPlay?.mode ?? null}
          counters={displayedLoupe.inPlay && (displayedLoupe.inPlay.counters ?? 0) > 0
            ? displayedLoupe.inPlay.counters
            : null}
          vandal={displayedLoupe.inPlay?.vandal ?? null}
          contested={Boolean(
            displayedLoupe.minion?.contested || displayedLoupe.inPlay?.contested,
          )}
          minionKind={displayedLoupe.minion?.kind ?? null}
          sect={displayedLoupe.minion?.sect ?? null}
          title={displayedLoupe.minion?.title ?? null}
          traits={displayedLoupe.minion?.traits ?? []}
          disciplines={displayedLoupe.minion?.disciplines ?? null}
          markers={displayedLoupe.minion?.markers ?? []}
        />
      </button>
    {:else}
      <div class="loupe-empty">
        <span>{t('loupe.empty')}</span>
      </div>
    {/if}
  </div>

  {#if hoverHint}
    <div
      class="loupe-action-hint"
      class:is-submit={hoverHint.action === 'submit'}
      class:is-block={hoverHint.tone === 'block'}
      class:is-candidate={hoverHint.tone === 'candidate'}
      class:is-low-impact={hoverHint.tone === 'low-impact'}
      class:is-muted={hoverHint.tone === 'muted'}
      role="status"
      aria-live="polite"
      aria-label={t('loupe.hint.aria')}
      title={hoverHint.label}
    >
      <span class="loupe-hint-tag">
        {hoverHint.action === 'submit'
          ? t('loupe.hint.clickTag')
          : hoverHint.action === 'blocked'
            ? t('loupe.hint.blockedTag')
            : t('loupe.hint.chooseTag')}
      </span>
      <span class="loupe-hint-text">{hoverHint.label}</span>
    </div>
  {/if}

  {#if subject?.minion && subject.minion.cards.length > 0}
    <div
      class="loupe-att-strip"
      aria-label={t('loupe.attachedAria')}
      role="region"
      onmouseleave={() => {
        previewAtt = null
      }}
    >
      <span class="loupe-att-tag">{t('loupe.onCard')}</span>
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
            {localizedCardName(att.card.id)}{(att.counters ?? 0) > 0 ? ` (${att.counters})` : ''}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  {#if storedInfo.cards.length > 0}
    <div
      class="loupe-att-strip"
      aria-label={t('loupe.storedAria')}
      role="region"
      onmouseleave={() => {
        previewStored = null
      }}
    >
      <span class="loupe-att-tag">{t('loupe.stored')}</span>
      <div class="loupe-att-list">
        {#each visibleStored as sc, idx (sc.copy ?? `${sc.id}-${idx}`)}
          {@const isPreview =
            activePreviewStored != null &&
            (activePreviewStored.copy != null
              ? activePreviewStored.copy === sc.copy
              : activePreviewStored.id === sc.id)}
          <button
            type="button"
            class="loupe-att-chip"
            class:is-preview={isPreview}
            onclick={() => {
              if (storedInfo.hostSeat != null && storedInfo.hostCopy != null) {
                controller.openPopover(storedInfo.hostSeat, 'stored', undefined, storedInfo.hostCopy)
              }
            }}
            onmouseenter={() => {
              previewStored = sc
            }}
            onmouseleave={() => {
              if (previewStored === sc) previewStored = null
            }}
            onfocus={() => {
              previewStored = sc
            }}
            onblur={() => {
              if (previewStored === sc) previewStored = null
            }}
          >
            {localizedCardName(sc.id)}
          </button>
        {/each}
        {#if hiddenStoredCount > 0}
          <button
            type="button"
            class="loupe-att-chip"
            onclick={() => {
              if (storedInfo.hostSeat != null && storedInfo.hostCopy != null) {
                controller.openPopover(storedInfo.hostSeat, 'stored', undefined, storedInfo.hostCopy)
              }
            }}
          >
            {tp('loupe.faceDownCount', hiddenStoredCount)}
          </button>
        {/if}
      </div>
    </div>
  {/if}

  <div class="engine-log" data-tour="tt-log-stage" bind:this={logEl} aria-label={t('log.aria')}>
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
              {localizedCardName(tok.cardId, tok.name)}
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

  <footer class="rail-footer" data-tour="tt-footer">
    {#if controller.feedbackNotice}
      <div class="feedback-toast">{controller.feedbackNotice}</div>
    {/if}

    <div class="footer-status">
      <span class="turn-badge">
        {t('footer.turnBadge', { turn: view.turn, seat: seatLetter(view.active) })}
      </span>
      <span class="phase-badge">{phaseLabel}</span>
    </div>

    <div class="footer-actions" class:is-pacing={controller.pacing}>
      {#if controller.pacing}
        <button
          type="button"
          class="undo-btn pace-pause-btn"
          class:is-paused={controller.paceManualPaused}
          aria-pressed={controller.paceManualPaused}
          title={controller.paceManualPaused ? t('footer.resumeTitle') : t('footer.pauseTitle')}
          onclick={() => controller.toggleManualPause()}
        >
          <span class="pause-btn-label">
            {controller.paceManualPaused ? t('footer.resume') : t('footer.pause')}
          </span>
          <kbd>{t('tutorial.quickRef.kbdP')}</kbd>
        </button>
      {:else}
        <button
          type="button"
          class="undo-btn"
          disabled={!canUndo}
          title={t('footer.undoTitle')}
          onclick={() => controller.undo()}
        >
          {t('footer.undo')}
        </button>
      {/if}
      <button
        type="button"
        class="pass-btn"
        class:primary={!hasUncastVotes || controller.pacing}
        class:is-ready={canPass || controller.pacing}
        disabled={!canPass && !controller.pacing}
        title={controller.pacing
          ? controller.paceManualPaused
            ? t('footer.stepTitle')
            : t('footer.skipTitle')
          : t('footer.passTitle', { label: passLabel })}
        onclick={() => controller.pass()}
      >
        <span class="pass-btn-label">
          {controller.pacing
            ? controller.paceManualPaused
              ? t('footer.step')
              : t('footer.skip')
            : passLabel}
        </span>
        <kbd>{t('key.space')}</kbd>
      </button>
    </div>

    <div class="footer-controls">
      <label class="smart-pass-row">
        <span class="sp-label">{t('footer.smartPass')}</span>
        <button
          type="button"
          role="switch"
          aria-label={t('footer.smartPassAria')}
          aria-checked={controller.smartPass}
          class="sp-switch"
          class:is-on={controller.smartPass}
          onclick={() => controller.toggleSmartPass()}
        >
          <span class="sp-knob"></span>
        </button>
      </label>
      <label class="speed-row" title={t('footer.speedTitle')}>
        <span class="sp-label">{t('footer.speed')}</span>
        <select
          class="speed-select"
          aria-label={t('footer.speedAria')}
          value={controller.playbackSpeed}
          onchange={(e) => {
            controller.setPlaybackSpeed(
              (e.currentTarget as HTMLSelectElement).value as PlaybackSpeed,
            )
          }}
        >
          {#each PLAYBACK_SPEEDS as speed (speed)}
            <option value={speed}>{t(`footer.speed.${speed}`)}</option>
          {/each}
        </select>
      </label>
      <div class="footer-meta-btns">
        <HelpMenu scope="tabletop" compact={true} />
        <LocaleSelector compact={true} />
        <button
          type="button"
          class="ghost meta-btn"
          title={t('footer.feedbackTitle')}
          onclick={() => {
            controller.feedbackOpen = true
          }}
        >
          {t('footer.feedback')}
        </button>
        <button
          type="button"
          class="ghost meta-btn"
          title={t('footer.exitTitle')}
          onclick={onLeave}
        >
          {t('footer.exit')}
        </button>
      </div>
    </div>
  </footer>
</aside>

{#if liveZoomed}
  {@const zoomed = liveZoomed}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    bind:this={zoomScrimEl}
    class="loupe-zoom-scrim"
    role="dialog"
    aria-modal="true"
    aria-label={t('loupe.zoomDialogAria')}
    tabindex="-1"
    onclick={() => controller.closeLoupeZoom()}
  >
    <div class="loupe-zoom-layout">
      <div class="loupe-zoom-card">
        <Card
          cardId={zoomed.cardId}
          faceDown={Boolean(zoomed.faceDown)}
          cryptBack={Boolean(zoomed.cryptBack)}
          width={zoomWidth}
          loupe={true}
          blood={zoomed.minion?.blood ?? null}
          capacity={zoomed.minion?.capacity ?? null}
          strength={zoomed.minion?.strength ?? null}
          bleed={zoomed.minion?.bleed ?? null}
          mode={zoomed.minion?.mode ?? zoomed.inPlay?.mode ?? null}
          counters={zoomed.inPlay && (zoomed.inPlay.counters ?? 0) > 0
            ? zoomed.inPlay.counters
            : null}
          vandal={zoomed.inPlay?.vandal ?? null}
          contested={Boolean(zoomed.minion?.contested || zoomed.inPlay?.contested)}
          minionKind={zoomed.minion?.kind ?? null}
          sect={zoomed.minion?.sect ?? null}
          title={zoomed.minion?.title ?? null}
          traits={zoomed.minion?.traits ?? []}
          disciplines={zoomed.minion?.disciplines ?? null}
          markers={zoomed.minion?.markers ?? []}
        />
        <div class="loupe-zoom-footer">
          {#if zoomedRulings.length > 0}
            <button
              type="button"
              class="ghost loupe-rulings-toggle"
              aria-expanded={zoomRulingsOpen}
              onclick={(e) => {
                e.stopPropagation()
                zoomRulingsOpen = !zoomRulingsOpen
              }}
            >
              <span>{zoomRulingsOpen ? '▾' : '▸'}</span>
              <span>
                {zoomRulingsOpen
                  ? t('loupe.rulings.hide')
                  : tp('loupe.rulings.toggle', zoomedRulings.length)}
              </span>
            </button>
          {/if}
          <div class="loupe-zoom-hint">{t('loupe.zoomHint')}</div>
        </div>
      </div>

      {#if zoomRulingsOpen && zoomedRulings.length > 0}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <aside
          class="loupe-zoom-rulings"
          style:max-height={`${zoomHeight}px`}
          aria-label={t('loupe.rulings.panelAria')}
          onclick={(e) => e.stopPropagation()}
        >
          <div class="loupe-rulings-head">
            <span class="loupe-rulings-title">
              {tp('loupe.rulings.toggle', zoomedRulings.length)}
            </span>
            <button
              type="button"
              class="ghost loupe-rulings-close"
              aria-label={t('loupe.rulings.hide')}
              onclick={() => {
                zoomRulingsOpen = false
              }}
            >
              ×
            </button>
          </div>
          <ul class="loupe-rulings-list">
            {#each zoomedRulings as ruling, idx (`${idx}-${ruling.text.slice(0, 24)}`)}
              <li class="loupe-ruling-item">
                {#if ruling.reminder}
                  <span class="ruling-reminder">{t('loupe.rulings.reminder')}</span>
                {/if}
                {#each parseRulingText(ruling) as tok}
                  {#if tok.kind === 'card'}
                    <span class="ruling-card">{localizedCardName(tok.id, tok.name)}</span>
                  {:else if tok.kind === 'ref'}
                    {#if tok.url}
                      <a
                        class="ruling-ref"
                        href={tok.url}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        [{tok.label}]
                      </a>
                    {:else}
                      <span class="ruling-ref-plain">[{tok.label}]</span>
                    {/if}
                  {:else if tok.kind === 'disc'}
                    <span class="ruling-icon">
                      <SvgIcon
                        kind="disc"
                        code={tok.code}
                        superior={tok.superior}
                        backed={true}
                        size="13px"
                        assets={CARD_ASSETS}
                      />
                    </span>
                  {:else if tok.kind === 'type'}
                    <span class="ruling-icon">
                      <SvgIcon
                        kind="type"
                        code={tok.code}
                        size="13px"
                        assets={CARD_ASSETS}
                      />
                    </span>
                  {:else if tok.kind === 'directed'}
                    <span class="ruling-icon">
                      <SvgIcon kind="directed" size="13px" assets={CARD_ASSETS} />
                    </span>
                  {:else if tok.kind === 'icon'}
                    <span class="ruling-icon">
                      <SvgIcon
                        kind={tok.icon}
                        backed={tok.icon === 'flight'}
                        size="13px"
                        assets={CARD_ASSETS}
                      />
                    </span>
                  {:else if tok.kind === 'conviction'}
                    <span class="ruling-conv" title={formatCardType('Conviction')}>
                      <span>{tok.count}</span>
                      <SvgIcon
                        kind="type"
                        code="Conviction"
                        size="13px"
                        assets={CARD_ASSETS}
                      />
                    </span>
                  {:else}
                    <span>{tok.text}</span>
                  {/if}
                {/each}
              </li>
            {/each}
          </ul>
        </aside>
      {/if}
    </div>
  </div>
{/if}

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
    flex-shrink: 0;
    background: var(--bg-void);
    border-bottom: 1px solid var(--border-subtle);
    overflow: hidden;
  }

  .loupe-trigger {
    display: block;
    width: 100%;
    height: 100%;
    padding: 0;
    margin: 0;
    border: none;
    background: transparent;
    cursor: zoom-in;
    text-align: left;
  }

  .loupe-trigger:hover {
    background: transparent;
  }

  .loupe-zoom-scrim {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgba(6, 5, 6, 0.78);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: zoom-out;
  }

  .loupe-zoom-layout {
    display: flex;
    align-items: flex-start;
    justify-content: center;
    gap: 16px;
    max-width: calc(100vw - 32px);
    padding: 0 12px;
  }

  .loupe-zoom-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    flex-shrink: 0;
    filter: drop-shadow(0 18px 40px rgba(0, 0, 0, 0.85));
  }

  .loupe-zoom-footer {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .loupe-rulings-toggle {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 10px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--silver);
    background: rgba(23, 21, 22, 0.9);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    cursor: pointer;
  }

  .loupe-rulings-toggle:hover {
    border-color: var(--accent-border);
    color: var(--ink-primary);
  }

  .loupe-zoom-rulings {
    width: min(420px, calc(100vw - 480px));
    min-width: 260px;
    display: flex;
    flex-direction: column;
    background: rgba(23, 21, 22, 0.97);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.85);
    overflow: hidden;
    cursor: default;
  }

  .loupe-rulings-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
  }

  .loupe-rulings-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--silver);
    letter-spacing: 0.02em;
  }

  .loupe-rulings-close {
    padding: 0 6px;
    font-size: 16px;
    line-height: 1.1;
    color: var(--ink-muted);
  }

  .loupe-rulings-list {
    margin: 0;
    padding: 10px 12px;
    list-style: none;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .loupe-ruling-item {
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-primary);
    padding-bottom: 9px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .loupe-ruling-item:last-child {
    border-bottom: none;
    padding-bottom: 0;
  }

  .ruling-reminder {
    display: inline-block;
    margin-right: 5px;
    padding: 0 4px;
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ink-secondary);
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid var(--border-subtle);
    border-radius: 2px;
    vertical-align: 1px;
  }

  .ruling-card {
    font-weight: 700;
    color: var(--silver);
  }

  .ruling-ref {
    color: #8bc6df;
    text-decoration: none;
    font-size: 11px;
    font-weight: 600;
  }

  .ruling-ref:hover {
    text-decoration: underline;
    color: #bce4f5;
  }

  .ruling-ref-plain {
    color: var(--ink-muted);
    font-size: 11px;
  }

  .ruling-icon {
    display: inline-flex;
    vertical-align: -2px;
    margin: 0 1px;
  }

  .ruling-conv {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-primary);
    vertical-align: -2px;
    margin: 0 1px;
  }

  .loupe-zoom-hint {
    font-size: 11.5px;
    color: var(--ink-secondary);
    letter-spacing: 0.02em;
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

  .loupe-action-hint {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    background: rgba(18, 16, 18, 0.94);
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
    min-width: 0;
    overflow: hidden;
  }

  .loupe-hint-tag {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    padding: 1px 4px;
    border-radius: 2px;
    flex-shrink: 0;
    color: var(--ink-secondary);
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--border-strong);
  }

  .loupe-action-hint.is-submit .loupe-hint-tag {
    color: #dff4fc;
    background: rgba(108, 199, 232, 0.16);
    border-color: rgba(108, 199, 232, 0.55);
  }

  .loupe-action-hint.is-candidate .loupe-hint-tag {
    color: #fde8bc;
    background: rgba(242, 185, 80, 0.16);
    border-color: rgba(242, 185, 80, 0.55);
  }

  .loupe-action-hint.is-block .loupe-hint-tag {
    color: #ffd8dc;
    background: rgba(232, 69, 85, 0.2);
    border-color: rgba(232, 69, 85, 0.65);
  }

  .loupe-action-hint.is-low-impact .loupe-hint-tag {
    color: var(--ink-muted);
    background: rgba(122, 138, 150, 0.14);
    border-color: rgba(122, 138, 150, 0.45);
  }

  .loupe-action-hint.is-muted {
    align-items: flex-start;
  }

  .loupe-action-hint.is-muted .loupe-hint-tag {
    color: var(--ink-muted);
    background: rgba(255, 255, 255, 0.04);
    border-color: var(--border-subtle);
    margin-top: 1px;
  }

  .loupe-action-hint.is-muted .loupe-hint-text {
    color: var(--ink-secondary);
    font-weight: 500;
    white-space: normal;
    line-height: 1.28;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .loupe-hint-text {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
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
    flex-wrap: wrap;
    gap: 4px 6px;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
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
    align-items: center;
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

  .speed-row {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--ink-secondary);
  }

  .speed-select {
    padding: 1px 4px;
    font-size: 11px;
    font-weight: 600;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    color: var(--ink-primary);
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
    grid-template-columns: 68px 1fr;
    gap: 6px;
  }

  .footer-actions.is-pacing {
    grid-template-columns: minmax(76px, auto) 1fr;
  }

  .undo-btn {
    min-height: 40px;
    padding: 8px 6px;
    font-size: 12px;
    font-weight: 600;
  }

  .pace-pause-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 8px 7px;
    font-size: 11.5px;
    white-space: nowrap;
  }

  .pace-pause-btn.is-paused {
    border-color: var(--accent-border);
    background: rgba(55, 102, 125, 0.28);
    color: var(--ink-primary);
  }

  .pace-pause-btn kbd {
    flex-shrink: 0;
    font-family: inherit;
    font-size: 9.5px;
    padding: 1px 4px;
    border-radius: 2px;
    background: rgba(10, 9, 10, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.2);
    font-weight: 600;
  }

  .pass-btn {
    min-height: 40px;
    padding: 8px 12px;
    min-width: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    font-size: 13.5px;
    font-weight: 700;
    letter-spacing: 0.01em;
  }

  .pass-btn.primary.is-ready {
    background: var(--accent-bg-hover);
    border-color: var(--accent-border);
    box-shadow: 0 0 0 1px rgba(90, 148, 176, 0.35), 0 4px 12px rgba(0, 0, 0, 0.45);
  }

  .pass-btn.primary.is-ready:hover {
    background: #4b86a4;
    border-color: #77b2ce;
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
