<script lang="ts">
  import type { Card as WireCard, SeatView } from '@krcg/zvtes-client'
  import {
    getAshPileRim,
    getHandCardRim,
    reconcileHandHoverKey,
    reconcileHandOrder,
    resolveHandRowDropTarget,
    type CardRim,
    type HandDropTarget,
    type HandSlotBounds,
    type OrderedHandCard,
  } from '../../lib/game/interaction'
  import type { GameController } from '../../lib/game/session.svelte'
  import { t, tp } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'
  import { SvgIcon } from '@krcg/vtes-card/svelte'
  import { CARD_ASSETS } from '../../lib/config'

  interface Props {
    seat: SeatView
    cardWidth: number
    miniWidth: number
    dockHeight: number
    handLiftPx: number
    isFullscreen: boolean
    onToggleFullscreen: () => void
    controller: GameController
  }

  let {
    seat,
    cardWidth,
    miniWidth,
    dockHeight,
    handLiftPx,
    isFullscreen,
    onToggleFullscreen,
    controller,
  }: Props = $props()

  let inter = $derived(controller.interaction)
  let cardHeight = $derived(Math.round((cardWidth * 7) / 5))
  let orderedHand = $derived(reconcileHandOrder(controller.handOrder ?? [], seat.hand))
  let hoveredKey = $state<string | null>(null)
  let hoveredCardId = $state<number | null>(null)
  let draggingKey = $state<string | null>(null)
  let dropTarget = $state<HandDropTarget | null>(null)
  let handRowEl = $state<HTMLDivElement | null>(null)
  let prevHandSnapshot: readonly WireCard[] = []

  $effect(() => {
    const nextHand = seat.hand
    const nextOrdered = orderedHand
    const stillPresent =
      hoveredKey != null && nextOrdered.some((item) => item.key === hoveredKey)
    const nextKey = stillPresent
      ? reconcileHandHoverKey(hoveredKey, prevHandSnapshot, nextHand)
      : null
    prevHandSnapshot = nextHand
    if (nextKey !== hoveredKey) {
      if (hoveredCardId != null && controller.hovered?.cardId === hoveredCardId) {
        controller.hovered = null
      }
      hoveredKey = nextKey
      hoveredCardId = null
    }
    if (draggingKey != null && !nextOrdered.some((item) => item.key === draggingKey)) {
      draggingKey = null
      dropTarget = null
    }
  })

  let drawCryptOpt = $derived(
    controller.decision?.options.find((o) => o.kind === 'draw_crypt') ?? null,
  )

  let drawLibraryOpt = $derived(
    controller.decision?.options.find((o) => o.kind === 'draw_library') ?? null,
  )

  let topAsh = $derived(
    seat.ash_heap.length > 0 ? seat.ash_heap[seat.ash_heap.length - 1]! : null,
  )

  let ashPileRim = $derived(getAshPileRim(controller.decision, seat.seat))

  function rimForHand(c: WireCard, idx: number): CardRim {
    return getHandCardRim(c.id, idx, inter)
  }

  function isHandReorderDrag(ev: DragEvent): boolean {
    return (
      draggingKey != null ||
      Boolean(ev.dataTransfer?.types.includes('application/x-zvtes-hand-reorder'))
    )
  }

  function clearDragState(): void {
    draggingKey = null
    dropTarget = null
  }

  function slotBoundsFromRow(): HandSlotBounds[] {
    if (!handRowEl) return []
    const els = handRowEl.querySelectorAll<HTMLElement>('.hand-card-slot[data-hand-key]')
    const bounds: HandSlotBounds[] = []
    for (const el of els) {
      const key = el.dataset.handKey
      if (!key) continue
      const rect = el.getBoundingClientRect()
      bounds.push({ key, left: rect.left, right: rect.right })
    }
    return bounds
  }

  function handleDragStart(item: OrderedHandCard, canPlay: boolean, ev: DragEvent): void {
    if (hoveredCardId != null && controller.hovered?.cardId === hoveredCardId) {
      controller.hovered = null
    }
    hoveredKey = null
    hoveredCardId = null
    const canReorder = orderedHand.length > 1
    draggingKey = canReorder ? item.key : null
    dropTarget = null
    if (!ev.dataTransfer) return
    if (canReorder) {
      ev.dataTransfer.setData('application/x-zvtes-hand-reorder', item.key)
    }
    if (canPlay && item.card.id != null) {
      ev.dataTransfer.setData('application/x-zvtes-hand-card', String(item.card.id))
    }
    ev.dataTransfer.effectAllowed = 'move'
  }

  function handleRowDragOver(ev: DragEvent): void {
    if (!isHandReorderDrag(ev) || orderedHand.length <= 1) return
    ev.preventDefault()
    ev.stopPropagation()
    if (ev.dataTransfer) ev.dataTransfer.dropEffect = 'move'
    if (!draggingKey) return
    const next = resolveHandRowDropTarget(ev.clientX, slotBoundsFromRow(), draggingKey)
    if (
      next?.key !== dropTarget?.key ||
      next?.placeAfter !== dropTarget?.placeAfter
    ) {
      dropTarget = next
    }
  }

  function handleRowDragLeave(ev: DragEvent): void {
    if (handRowEl && !handRowEl.contains(ev.relatedTarget as Node | null)) {
      dropTarget = null
    }
  }

  function handleRowDrop(ev: DragEvent): void {
    if (!isHandReorderDrag(ev)) return
    ev.preventDefault()
    ev.stopPropagation()
    const fromKey =
      ev.dataTransfer?.getData('application/x-zvtes-hand-reorder') || draggingKey
    if (fromKey) {
      const target = resolveHandRowDropTarget(ev.clientX, slotBoundsFromRow(), fromKey)
      if (target) {
        controller.reorderHand(seat.hand, fromKey, target.key, target.placeAfter)
      }
    }
    clearDragState()
  }
</script>

<div class="hand-dock" data-tour="tt-hand-dock" style:height={`${dockHeight}px`}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="dock-hud" onclick={(e) => e.stopPropagation()}>
    <button
      type="button"
      class="hud-btn"
      title={isFullscreen ? t('handDock.exitFullscreenTitle') : t('handDock.enterFullscreenTitle')}
      onclick={onToggleFullscreen}
    >
      {isFullscreen ? t('handDock.exitFs') : t('handDock.fullscreen')}
    </button>
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="hand-row"
    bind:this={handRowEl}
    ondragover={handleRowDragOver}
    ondragleave={handleRowDragLeave}
    ondrop={handleRowDrop}
    ondragend={clearDragState}
  >
    {#each orderedHand as item (item.key)}
      {@const card = item.card}
      {@const idx = item.handIdx}
      {@const cardKey = item.key}
      {@const rim = rimForHand(card, idx)}
      {@const canPlay =
        rim === 'usable' ||
        rim === 'low-impact' ||
        rim === 'staged' ||
        rim === 'candidate'}
      {@const isStaged =
        card.id != null &&
        inter.stagedHandId === card.id &&
        (inter.stagedHandIdx == null ? idx === seat.hand.findIndex((h) => h.id === card.id) : inter.stagedHandIdx === idx)}
      {@const isDragging = draggingKey === cardKey}
      {@const isDropBefore = dropTarget?.key === cardKey && !dropTarget.placeAfter}
      {@const isDropAfter = dropTarget?.key === cardKey && dropTarget.placeAfter}
      {@const isLifted = isStaged || (!draggingKey && hoveredKey === cardKey)}
      {@const showModePills = isStaged && inter.step === 'mode' && inter.modePills.length > 0}
      <div
        class="hand-card-slot"
        class:is-lifted={isLifted}
        class:is-staged={isStaged}
        class:is-dragging={isDragging}
        class:drop-before={isDropBefore}
        class:drop-after={isDropAfter}
        data-hand-key={cardKey}
        data-hand-idx={idx}
        style:--lift={`${handLiftPx}px`}
        style:width={`${cardWidth}px`}
        style:height={`${cardHeight}px`}
      >
        {#if showModePills}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div class="anchored-modes" onclick={(e) => e.stopPropagation()} role="toolbar" tabindex="-1" aria-label={t('handDock.chooseModeAria')}>
            {#each inter.modePills as pill (pill.key)}
              <button
                type="button"
                class="mode-pill"
                class:tone-to-blood={pill.tone === 'to-blood'}
                class:tone-to-pool={pill.tone === 'to-pool'}
                onclick={() => controller.onModePillClick(pill)}
              >
                {#if pill.disciplines.length > 0}
                  <span class="pill-discs">
                    {#each pill.disciplines as d}
                      <SvgIcon
                        kind="disc"
                        code={d.discipline}
                        superior={d.superior}
                        backed={true}
                        size="16px"
                        assets={CARD_ASSETS}
                      />
                    {/each}
                  </span>
                {/if}
                <span class="pill-label">{pill.label}</span>
              </button>
            {/each}
          </div>
        {/if}

        <Card
          cardId={card.id}
          faceDown={card.id == null}
          width={cardWidth}
          {rim}
          nth={card.nth}
          draggable={canPlay || orderedHand.length > 1}
          ondragstart={(e) => handleDragStart(item, canPlay, e)}
          onclick={(e) => {
            e.stopPropagation()
            hoveredKey = null
            if (hoveredCardId != null && controller.hovered?.cardId === hoveredCardId) {
              controller.hovered = null
            }
            hoveredCardId = null
            controller.onHandCardClick(card, idx)
          }}
          onmouseenter={() => {
            hoveredKey = cardKey
            hoveredCardId = card.id ?? null
            if (card.id != null) {
              controller.hovered = { cardId: card.id, hoverSource: 'hand', handIdx: idx }
            }
          }}
          onmouseleave={() => {
            if (hoveredKey === cardKey) {
              hoveredKey = null
              hoveredCardId = null
            }
            controller.hovered = null
          }}
        />
      </div>
    {/each}
  </div>

  <div class="self-piles">
    <div class="pile-box" title={tp('handDock.libraryTitle', seat.library.length)}>
      <Card
        faceDown={true}
        width={miniWidth}
        rim={drawLibraryOpt ? 'usable' : 'none'}
        onclick={drawLibraryOpt
          ? (e) => {
              e.stopPropagation()
              controller.submitOption(drawLibraryOpt)
            }
          : undefined}
      />
      <span class="pile-badge">{t('handDock.pileLibrary', { n: seat.library.length })}</span>
    </div>

    <div class="pile-box" title={tp('handDock.cryptTitle', seat.crypt.length)}>
      <Card
        faceDown={true}
        cryptBack={true}
        width={miniWidth}
        rim={drawCryptOpt ? 'usable' : 'none'}
        onclick={drawCryptOpt
          ? (e) => {
              e.stopPropagation()
              controller.submitOption(drawCryptOpt)
            }
          : undefined}
      />
      <span class="pile-badge">{t('handDock.pileCrypt', { n: seat.crypt.length })}</span>
    </div>

    <div
      class="pile-box pile-clickable"
      title={tp('handDock.ashTitle', seat.ash_heap.length)}
    >
      {#if topAsh}
        <Card
          cardId={topAsh.id}
          width={miniWidth}
          rim={ashPileRim}
          onclick={(e) => {
            e.stopPropagation()
            controller.openPopover(seat.seat, 'ash_heap')
          }}
          onmouseenter={() => {
            if (topAsh.id != null) controller.hovered = { cardId: topAsh.id }
          }}
          onmouseleave={() => {
            controller.hovered = null
          }}
        />
      {:else}
        <button
          type="button"
          class="empty-ash"
          style:width={`${miniWidth}px`}
          style:height={`${Math.round((miniWidth * 7) / 5)}px`}
          onclick={(e) => {
            e.stopPropagation()
            controller.openPopover(seat.seat, 'ash_heap')
          }}
        >
          {t('handDock.emptyAsh')}
        </button>
      {/if}
      <span class="pile-badge">{t('handDock.pileAsh', { n: seat.ash_heap.length })}</span>
    </div>
  </div>
</div>

<style>
  .hand-dock {
    position: relative;
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 10px 0;
    background: var(--bg-strip);
    border-top: 1px solid var(--border-subtle);
    flex-shrink: 0;
    overflow: visible;
    z-index: 20;
  }

  .dock-hud {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 2px;
    width: 82px;
    flex-shrink: 0;
  }

  .hud-btn {
    width: 100%;
    padding: 3px 6px;
    font-size: 11px;
    font-weight: 700;
    line-height: 1.2;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .hud-btn:hover {
    background: var(--bg-elevated-hover);
    border-color: var(--silver);
  }

  .hand-row {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 4px;
    flex: 1;
    min-width: 0;
    justify-content: center;
  }

  .hand-card-slot {
    position: relative;
    flex-shrink: 1;
    transition: transform 150ms cubic-bezier(0.2, 0.8, 0.2, 1);
    z-index: 1;
  }

  .hand-card-slot.is-lifted {
    transform: translateY(calc(-1 * var(--lift)));
    z-index: 30;
  }

  .hand-card-slot.is-staged {
    z-index: 35;
  }

  .hand-card-slot.is-dragging {
    opacity: 0.45;
  }

  .hand-card-slot.drop-before::before,
  .hand-card-slot.drop-after::after {
    content: '';
    position: absolute;
    top: 4px;
    bottom: 4px;
    width: 3px;
    border-radius: 2px;
    background: var(--accent-border);
    box-shadow: 0 0 8px rgba(108, 199, 232, 0.85);
    pointer-events: none;
    z-index: 40;
  }

  .hand-card-slot.drop-before::before {
    left: -5px;
  }

  .hand-card-slot.drop-after::after {
    right: -5px;
  }

  .anchored-modes {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.72);
    z-index: 60;
    min-width: 140px;
  }

  .mode-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
    padding: 5px 8px;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    text-align: left;
  }

  .mode-pill:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .mode-pill.tone-to-blood {
    background: rgba(55, 102, 125, 0.36);
    border-color: var(--accent-border);
    color: #eef6fa;
    font-weight: 700;
  }

  .mode-pill.tone-to-pool {
    background: rgba(168, 28, 40, 0.3);
    border-color: var(--crimson);
    color: #f8dfe1;
    font-weight: 700;
  }

  .pill-discs {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .pill-label {
    font-size: 12px;
    font-weight: 600;
  }

  .self-piles {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding-top: 2px;
    flex-shrink: 0;
  }

  .pile-box {
    position: relative;
    display: inline-flex;
    flex-direction: column;
    align-items: center;
  }

  .pile-badge {
    position: absolute;
    bottom: 4px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(10, 9, 10, 0.9);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-size: 10px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 3px;
    white-space: nowrap;
    pointer-events: none;
    z-index: 8;
  }

  .empty-ash {
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px dashed var(--border-strong);
    background: rgba(23, 21, 22, 0.55);
    color: var(--ink-muted);
    font-size: 10px;
    font-weight: 700;
    border-radius: 4px;
    padding: 0;
  }
</style>
