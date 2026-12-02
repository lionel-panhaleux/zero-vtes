<script lang="ts">
  import type { TableView } from '@krcg/zvtes-client'
  import { computeBoardLayout } from '../../lib/game/layout'
  import { computeTableSeating } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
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

  let viewerSeat = $derived(controller.joined?.seat ?? view.viewer ?? 0)
  let seating = $derived(computeTableSeating(view, viewerSeat))
  let layout = $derived(computeBoardLayout(view, clothW, clothH, viewerSeat))
  let selfSeatView = $derived(view.seats[seating.selfSeat] ?? null)
  let inter = $derived(controller.interaction)

  let showBoardModeBar = $derived(
    inter.step === 'mode' &&
      inter.stagedHandId == null &&
      inter.modePills.length > 0,
  )

  function handleClothClick(): void {
    if (controller.popover) {
      controller.closePopover()
      return
    }
    if (inter.hasStage) {
      controller.clearStage()
    }
  }

  function handleClothContextMenu(ev: MouseEvent): void {
    if (inter.hasStage || controller.popover) {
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
        shinglePermanents: false,
        permanentStacks: [],
      }}
      <SeatArea
        {seat}
        lane="top"
        isSelf={seat.seat === seating.selfSeat}
        isActive={view.active === seat.seat}
        cardWidth={layout.cardWidth}
        miniWidth={layout.miniWidth}
        seatLayout={sLayout}
        {controller}
      />
    {/each}
  </div>

  <div class="center-seam">
    {#if showBoardModeBar}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="board-mode-bar" onclick={(e) => e.stopPropagation()}>
        {#each inter.modePills as pill (pill.key)}
          <button
            type="button"
            class="mode-pill"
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
    {/if}
  </div>

  <div class="table-lane lane-bottom">
    {#each seating.bottomSeats as seat (seat.seat)}
      {@const sLayout = layout.seats.get(seat.seat) ?? {
        seat: seat.seat,
        flexWeight: 1,
        shinglePermanents: false,
        permanentStacks: [],
      }}
      <SeatArea
        {seat}
        lane="bottom"
        isSelf={seat.seat === seating.selfSeat}
        isActive={view.active === seat.seat}
        cardWidth={layout.cardWidth}
        miniWidth={layout.miniWidth}
        seatLayout={sLayout}
        {controller}
      />
    {/each}
  </div>

  {#if selfSeatView}
    <HandDock
      seat={selfSeatView}
      cardWidth={layout.cardWidth}
      miniWidth={layout.miniWidth}
      dockHeight={layout.dockHeight}
      handLiftPx={layout.handLiftPx}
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

  .board-mode-bar {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.8);
  }

  .mode-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 9px;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
  }

  .mode-pill:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .pill-discs {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
</style>
