<script lang="ts">
  import type { TableView } from '@krcg/zvtes-client'
  import { cardDisplayName, getCard } from '../../lib/cards/catalog'
  import { getInfluenceSlotActions } from '../../lib/game/interaction'
  import { computeBoardLayout } from '../../lib/game/layout'
  import { computeTableSeating } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import Card from '../cards/Card.svelte'
  import SvgIcon from '../cards/SvgIcon.svelte'
  import GameOverOverlay from './GameOverOverlay.svelte'
  import HandDock from './HandDock.svelte'
  import SearchOverlay from './SearchOverlay.svelte'
  import SeatArea from './SeatArea.svelte'
  import ZonePopover from './ZonePopover.svelte'

  interface Props {
    view: TableView
    controller: GameController
    onReturnFrontDoor: () => void
  }

  let { view, controller, onReturnFrontDoor }: Props = $props()

  let clothEl = $state<HTMLDivElement | null>(null)
  let clothW = $state(1120)
  let clothH = $state(768)
  let isFullscreen = $state(false)

  $effect(() => {
    const el = clothEl
    if (!el || typeof ResizeObserver === 'undefined') return
    const update = () => {
      const rect = el.getBoundingClientRect()
      if (rect.width > 0 && rect.height > 0) {
        clothW = rect.width
        clothH = rect.height
      }
    }
    update()
    const obs = new ResizeObserver(update)
    obs.observe(el)
    return () => obs.disconnect()
  })

  $effect(() => {
    if (typeof document === 'undefined') return
    const sync = () => {
      isFullscreen = Boolean(document.fullscreenElement)
    }
    sync()
    document.addEventListener('fullscreenchange', sync)
    return () => document.removeEventListener('fullscreenchange', sync)
  })

  function toggleFullscreen(): void {
    if (typeof document === 'undefined') return
    if (document.fullscreenElement) {
      void document.exitFullscreen?.().catch(() => {})
    } else {
      void document.documentElement.requestFullscreen?.().catch(() => {})
    }
  }

  let viewerSeat = $derived(controller.joined?.seat ?? view.viewer ?? 0)
  let seating = $derived(computeTableSeating(view, viewerSeat))
  let layout = $derived(computeBoardLayout(view, clothW, clothH, viewerSeat))
  let selfSeatView = $derived(view.seats[seating.selfSeat] ?? null)
  let inter = $derived(controller.interaction)

  let influenceActions = $derived(
    getInfluenceSlotActions(controller.decision, controller.influenceSlot),
  )

  let influenceSummary = $derived.by(() => {
    const slotRef = controller.influenceSlot
    if (!slotRef || !influenceActions) return null
    const seatView = view.seats[slotRef.seat]
    const unc = seatView?.uncontrolled[slotRef.slot]
    if (!seatView || !unc) return null
    const info = getCard(unc.card.id)
    const cap = info?.capacity ?? null
    const transfersLeft = view.transfers ?? 0
    const maxAdd = influenceActions.transfer
      ? Math.max(1, Math.min(transfersLeft > 0 ? transfersLeft : 1, seatView.pool))
      : 0
    const neededToOut =
      cap != null && cap > unc.counters ? cap - unc.counters : null
    const addSteps: number[] = []
    if (maxAdd >= 1) addSteps.push(1)
    if (neededToOut != null && neededToOut > 1 && neededToOut < maxAdd) {
      addSteps.push(neededToOut)
    }
    if (maxAdd > 1) addSteps.push(maxAdd)
    return {
      slotRef,
      name: info?.printed_name ?? `Slot ${slotRef.slot + 1}`,
      counters: unc.counters,
      cap,
      transfersLeft,
      addSteps,
      actions: influenceActions,
    }
  })

  let showBoardModeBar = $derived(
    !influenceSummary &&
      inter.step === 'mode' &&
      inter.stagedHandId == null &&
      inter.modePills.length > 0,
  )

  let resolvingCard = $derived.by(() => {
    const srcId = controller.decision?.source?.id ?? null
    const actId = view.action?.card?.id ?? null
    const refId = view.referendum?.card ?? null
    const stagedId = inter.stagedHandId ?? null
    const id = srcId ?? refId ?? actId ?? stagedId
    if (id == null) return null
    const tag =
      srcId != null
        ? 'RESOLVING'
        : refId != null
          ? 'VOTE'
          : actId != null
            ? 'IN PLAY'
            : 'PLAYING'
    return { id, tag, name: cardDisplayName(id) }
  })

  let anchoredStyle = $derived.by(() => {
    const a = controller.anchorRect
    if (!a || !clothEl) return null
    const clothRect = clothEl.getBoundingClientRect()
    const centerX = a.left - clothRect.left + a.width / 2
    const relTop = a.top - clothRect.top
    const relBottom = relTop + a.height
    const placeAbove = relTop > 110
    const vPos = placeAbove
      ? `bottom:${Math.round(Math.max(10, clothRect.height - relTop + 8))}px;`
      : `top:${Math.round(Math.min(clothRect.height - 96, relBottom + 8))}px;`
    if (clothRect.width - centerX < 240) {
      return `right:10px;${vPos}`
    }
    if (centerX < 240) {
      return `left:10px;${vPos}`
    }
    return `left:${Math.round(centerX)}px;transform:translateX(-50%);${vPos}`
  })

  function handleClothClick(): void {
    if (controller.popover) {
      controller.closePopover()
      return
    }
    if (inter.hasStage || controller.influenceSlot) {
      controller.clearStage()
    }
  }

  function handleClothContextMenu(ev: MouseEvent): void {
    if (inter.hasStage || controller.influenceSlot || controller.popover) {
      ev.preventDefault()
      controller.clearStage()
      controller.closePopover()
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="tabletop-cloth"
  bind:this={clothEl}
  onclick={handleClothClick}
  oncontextmenu={handleClothContextMenu}
>
  {#if controller.errorBanner}
    <div class="error-strip" role="alert">
      <span>{controller.errorBanner}</span>
      <button type="button" class="ghost" onclick={() => { controller.errorBanner = null }}>
        Dismiss
      </button>
    </div>
  {/if}

  <div class="table-lane lane-top">
    {#each seating.topSeats as seat (seat.seat)}
      {@const sLayout = layout.seats.get(seat.seat) ?? {
        seat: seat.seat,
        flexWeight: 1,
        minWidth: 0,
        shinglePermanents: false,
        permanentStacks: [],
      }}
      <SeatArea
        {seat}
        lane="top"
        isSelf={seat.seat === seating.selfSeat}
        isActive={view.active === seat.seat}
        cardWidth={layout.cardWidth}
        seatLayout={sLayout}
        {controller}
      />
    {/each}
  </div>

  <div class="center-seam"></div>

  {#if resolvingCard}
    <div class="resolving-card-stage" aria-label={`${resolvingCard.tag}: ${resolvingCard.name}`}>
      <div class="resolving-card-shell">
        <span class="resolving-tag">{resolvingCard.tag}</span>
        <Card
          cardId={resolvingCard.id}
          width={92}
          rim="staged"
          onmouseenter={() => {
            controller.hovered = { cardId: resolvingCard.id }
          }}
          onmouseleave={() => {
            controller.hovered = null
          }}
        />
      </div>
    </div>
  {/if}

  <div class="table-lane lane-bottom">
    {#each seating.bottomSeats as seat (seat.seat)}
      {@const sLayout = layout.seats.get(seat.seat) ?? {
        seat: seat.seat,
        flexWeight: 1,
        minWidth: 0,
        shinglePermanents: false,
        permanentStacks: [],
      }}
      <SeatArea
        {seat}
        lane="bottom"
        isSelf={seat.seat === seating.selfSeat}
        isActive={view.active === seat.seat}
        cardWidth={layout.cardWidth}
        seatLayout={sLayout}
        {controller}
      />
    {/each}
  </div>

  {#if influenceSummary}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="anchored-card-bar"
      class:bar-centered={!anchoredStyle}
      style={anchoredStyle ?? undefined}
      onclick={(e) => e.stopPropagation()}
    >
      <div class="bar-head">
        <span class="bar-title">{influenceSummary.name}</span>
        <span class="bar-stat">
          {influenceSummary.counters}{influenceSummary.cap != null ? `/${influenceSummary.cap}` : ''} blood
          {#if influenceSummary.transfersLeft > 0}
            · {influenceSummary.transfersLeft}T left
          {/if}
        </span>
      </div>
      <div class="bar-actions">
        {#if influenceSummary.actions.withdraw}
          {@const wOpt = influenceSummary.actions.withdraw}
          <button
            type="button"
            class="danger inf-btn"
            title="Withdraw 1 blood back to pool (costs 2 transfers)"
            onclick={() => controller.submitOption(wOpt, undefined, true)}
          >
            -1
          </button>
        {/if}
        {#each influenceSummary.addSteps as step}
          <button
            type="button"
            class="primary inf-btn"
            title={`Transfer ${step} pool to ${influenceSummary.name}`}
            onclick={() => controller.queueTransfers(influenceSummary.slotRef, step)}
          >
            +{step}
          </button>
        {/each}
        {#if influenceSummary.actions.influenceOut}
          {@const outOpt = influenceSummary.actions.influenceOut}
          <button
            type="button"
            class="primary inf-out-btn"
            onclick={() => controller.submitOption(outOpt)}
          >
            Influence Out
          </button>
        {/if}
        {#if influenceSummary.actions.merge}
          {@const mergeOpt = influenceSummary.actions.merge}
          <button
            type="button"
            class="primary inf-out-btn"
            onclick={() => controller.submitOption(mergeOpt)}
          >
            Merge
          </button>
        {/if}
        <button type="button" class="ghost inf-close" onclick={() => controller.clearStage()}>
          Done
        </button>
      </div>
    </div>
  {:else if showBoardModeBar}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="anchored-card-bar"
      class:bar-centered={!anchoredStyle}
      style={anchoredStyle ?? undefined}
      onclick={(e) => e.stopPropagation()}
    >
      <div class="bar-actions">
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
                    size="15px"
                  />
                {/each}
              </span>
            {/if}
            <span>{pill.label}</span>
          </button>
        {/each}
        <button type="button" class="ghost" onclick={() => controller.clearStage()}>
          Cancel
        </button>
      </div>
    </div>
  {/if}

  {#if selfSeatView}
    <HandDock
      seat={selfSeatView}
      cardWidth={layout.handCardWidth}
      miniWidth={layout.miniWidth}
      dockHeight={layout.dockHeight}
      handLiftPx={layout.handLiftPx}
      {isFullscreen}
      onToggleFullscreen={toggleFullscreen}
      {controller}
    />
  {/if}

  {#if controller.popover}
    <ZonePopover popover={controller.popover} {view} {controller} />
  {/if}

  {#if inter.step === 'search' && inter.searchCandidates.length > 0}
    <SearchOverlay {controller} />
  {/if}

  {#if controller.over}
    <GameOverOverlay
      over={controller.over}
      selfSeat={seating.selfSeat}
      {onReturnFrontDoor}
      onReport={() => {
        controller.feedbackOpen = true
      }}
    />
  {/if}
</div>

<style>
  .tabletop-cloth {
    flex: 1;
    min-width: 0;
    height: 100%;
    position: relative;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: radial-gradient(ellipse at 50% 46%, var(--bg-cloth-center) 0%, var(--bg-cloth) 72%, #0e0c0d 100%);
  }

  .error-strip {
    position: absolute;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 90;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
    background: rgba(168, 28, 40, 0.94);
    border: 1px solid #f0c0c5;
    border-radius: 3px;
    color: #fff;
    font-weight: 600;
  }

  .table-lane {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: row;
    overflow: hidden;
  }

  .center-seam {
    position: relative;
    height: 1px;
    background: rgba(43, 39, 42, 0.7);
    flex-shrink: 0;
    z-index: 30;
  }

  .anchored-card-bar {
    position: absolute;
    z-index: 80;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 7px 9px;
    background: rgba(23, 21, 22, 0.96);
    border: 1px solid var(--rim-staged);
    border-radius: 5px;
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.88);
    max-width: min(460px, 86%);
  }

  .anchored-card-bar.bar-centered {
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
  }

  .bar-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 11px;
    border-bottom: 1px solid var(--border-subtle);
    padding-bottom: 4px;
  }

  .bar-title {
    font-weight: 700;
    color: var(--ink-primary);
    white-space: nowrap;
  }

  .bar-stat {
    font-family: var(--font-number);
    font-weight: 700;
    color: var(--silver);
    white-space: nowrap;
  }

  .bar-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
  }

  .inf-btn {
    font-family: var(--font-number);
    font-weight: 800;
    min-width: 36px;
    padding: 4px 8px;
    font-size: 12.5px;
  }

  .inf-out-btn {
    padding: 4px 10px;
    font-size: 12px;
  }

  .inf-close {
    padding: 4px 7px;
    font-size: 11px;
  }

  .mode-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 9px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    font-weight: 600;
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

  .mode-pill.tone-to-blood:hover {
    background: var(--accent-bg);
    color: #fff;
  }

  .mode-pill.tone-to-pool {
    background: rgba(168, 28, 40, 0.3);
    border-color: var(--crimson);
    color: #f8dfe1;
    font-weight: 700;
  }

  .mode-pill.tone-to-pool:hover {
    background: rgba(207, 42, 56, 0.44);
    border-color: var(--crimson-bright);
    color: #fff;
  }

  .resolving-card-stage {
    position: absolute;
    right: 12px;
    top: 46%;
    transform: translateY(-50%);
    z-index: 45;
    pointer-events: none;
  }

  .resolving-card-shell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 5px;
    border-radius: 6px;
    background: rgba(14, 12, 14, 0.88);
    border: 1px solid rgba(248, 223, 166, 0.55);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.82);
    pointer-events: auto;
  }

  .resolving-tag {
    font-size: 9px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: var(--rim-staged);
    line-height: 1;
  }

  .pill-discs {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
</style>
