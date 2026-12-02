<script lang="ts">
  import type { InPlayView, MinionView, SeatView } from '@krcg/zvtes-client'
  import { getCard } from '../../lib/cards/catalog'
  import { slotKey } from '../../lib/game/interaction'
  import type { SeatLayout } from '../../lib/game/layout'
  import { formatVp, seatLetter } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import Card from '../cards/Card.svelte'
  import CardSlot from '../cards/CardSlot.svelte'
  import ShingledStack from '../cards/ShingledStack.svelte'

  interface Props {
    seat: SeatView
    lane: 'top' | 'bottom'
    isSelf: boolean
    isActive: boolean
    cardWidth: number
    miniWidth: number
    seatLayout: SeatLayout
    controller: GameController
  }

  let {
    seat,
    lane,
    isSelf,
    isActive,
    cardWidth,
    miniWidth,
    seatLayout,
    controller,
  }: Props = $props()

  let inter = $derived(controller.interaction)
  let cardHeight = $derived(Math.round((cardWidth * 7) / 5))
  let letter = $derived(seatLetter(seat.seat))
  let seatRim = $derived.by((): 'none' | 'usable' | 'candidate' => {
    if (inter.candidateSeats.has(seat.seat)) return 'candidate'
    if (inter.usableSeats.has(seat.seat)) return 'usable'
    return 'none'
  })

  function rimForCopy(copy: number | null | undefined): 'none' | 'usable' | 'staged' | 'candidate' {
    if (copy == null) return 'none'
    if (inter.stagedCopy === copy) return 'staged'
    if (inter.candidateCopies.has(copy)) return 'candidate'
    if (inter.step === 'none' && inter.usableCopies.has(copy)) return 'usable'
    return 'none'
  }

  function rimForSlot(
    slotIdx: number,
    cardCopy?: number | null,
  ): 'none' | 'usable' | 'staged' | 'candidate' {
    const k = slotKey({ seat: seat.seat, slot: slotIdx })
    if (inter.stagedSlot === k) return 'staged'
    if (inter.candidateSlots.has(k) || (cardCopy != null && inter.candidateCopies.has(cardCopy))) {
      return 'candidate'
    }
    if (inter.step === 'none' && inter.usableSlots.has(k)) return 'usable'
    return 'none'
  }

  function rimForHiddenAttachments(atts: readonly InPlayView[]): 'none' | 'usable' | 'staged' | 'candidate' {
    let best: 'none' | 'usable' | 'staged' | 'candidate' = 'none'
    for (const att of atts) {
      const r = rimForCopy(att.card.copy)
      if (r === 'staged') return 'staged'
      if (r === 'candidate') best = 'candidate'
      else if (r === 'usable' && best === 'none') best = 'usable'
    }
    return best
  }

  function handleDragOver(ev: DragEvent): void {
    if (ev.dataTransfer?.types.includes('application/x-zvtes-hand-card')) {
      ev.preventDefault()
    }
  }

  function handleDropOnCopy(copy: number | null | undefined, ev: DragEvent): void {
    if (copy == null) return
    const raw = ev.dataTransfer?.getData('application/x-zvtes-hand-card')
    if (!raw) return
    ev.preventDefault()
    ev.stopPropagation()
    const cardId = Number(raw)
    if (Number.isFinite(cardId)) {
      controller.onDropHandCardOnCopy(cardId, copy)
    }
  }

  function handleDropOnSeat(ev: DragEvent): void {
    const raw = ev.dataTransfer?.getData('application/x-zvtes-hand-card')
    if (!raw) return
    ev.preventDefault()
    const cardId = Number(raw)
    if (Number.isFinite(cardId)) {
      controller.onDropHandCardOnSeat(cardId, seat.seat)
    }
  }

  function onMinionClick(m: MinionView, ev: MouseEvent): void {
    ev.stopPropagation()
    controller.onBoardCopyClick(m.card.copy)
  }

  function onPermanentClick(item: InPlayView, ev: MouseEvent): void {
    ev.stopPropagation()
    controller.onBoardCopyClick(item.card.copy)
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<section
  class="seat-area"
  class:lane-top={lane === 'top'}
  class:lane-bottom={lane === 'bottom'}
  class:is-self={isSelf}
  class:is-active={isActive}
  class:is-ousted={seat.ousted}
  class:seat-candidate={seatRim === 'candidate'}
  class:seat-usable={seatRim === 'usable'}
  style:flex-grow={seatLayout.flexWeight}
  onclick={(e) => {
    if (seatRim !== 'none') {
      e.stopPropagation()
      controller.onSeatClick(seat.seat)
    }
  }}
  ondragover={handleDragOver}
  ondrop={handleDropOnSeat}
>
  {#snippet outStrip()}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="out-strip"
      class:strip-interactive={seatRim !== 'none'}
      onclick={(e) => {
        if (seatRim !== 'none') {
          e.stopPropagation()
          controller.onSeatClick(seat.seat)
        }
      }}
      onkeydown={(e) => {
        if (seatRim !== 'none' && e.key === 'Enter') {
          e.preventDefault()
          e.stopPropagation()
          controller.onSeatClick(seat.seat)
        }
      }}
      role={seatRim !== 'none' ? 'button' : undefined}
      tabindex={seatRim !== 'none' ? 0 : undefined}
    >
      <div class="strip-identity">
        <span class="seat-letter" class:is-self={isSelf} class:is-active={isActive}>
          {letter}
        </span>
        <span class="seat-name" title={seat.name}>{seat.name}</span>
        <span class="pool-pill" title="Pool">{seat.pool}</span>
        {#if seat.vp_halves > 0}
          <span class="vp-pill" title="Victory Points">{formatVp(seat.vp_halves)} VP</span>
        {/if}
        {#if seat.ousted}
          <span class="status-pill status-ousted">{seat.withdrew ? 'WITHDREW' : 'OUSTED'}</span>
        {:else if seat.withdrawing}
          <span class="status-pill status-warn">WITHDRAWING</span>
        {/if}
        {#if seat.shattered && seat.shattered > 0}
          <span class="status-pill status-warn" title="Shattered counters">S:{seat.shattered}</span>
        {/if}
        {#if seat.edge}
          <span class="edge-medallion" title="The Edge">Edge</span>
        {/if}
      </div>

      <div class="zone-badges">
        {#if !isSelf && seat.hand.some((c) => c.id != null)}
          <button
            type="button"
            class="zone-chip zone-btn"
            title={`View Seat ${letter} revealed hand`}
            onclick={(e) => {
              e.stopPropagation()
              controller.openPopover(seat.seat, 'hand')
            }}
          >
            H{seat.hand.length}
          </button>
        {:else}
          <span class="zone-chip" title="Hand size">H{seat.hand.length}</span>
        {/if}
        <span class="zone-chip" title="Library cards">L{seat.library.length}</span>
        <span class="zone-chip" title="Crypt cards">C{seat.crypt.length}</span>
        <button
          type="button"
          class="zone-chip zone-btn"
          title={`View Seat ${letter} Ash Heap`}
          onclick={(e) => {
            e.stopPropagation()
            controller.openPopover(seat.seat, 'ash_heap')
          }}
        >
          A{seat.ash_heap.length}
        </button>
        {#if seat.removed.length > 0}
          <button
            type="button"
            class="zone-chip zone-btn"
            title={`View Seat ${letter} Removed from game`}
            onclick={(e) => {
              e.stopPropagation()
              controller.openPopover(seat.seat, 'removed')
            }}
          >
            R{seat.removed.length}
          </button>
        {/if}
      </div>

      <div class="out-cards">
        {#if seat.uncontrolled.length > 0}
          <div class="out-group" title="Uncontrolled region">
            <span class="out-tag">UNC</span>
            {#each seat.uncontrolled as slot, sIdx (`unc-${seat.seat}-${sIdx}`)}
              {@const sRim = rimForSlot(sIdx, slot.card.copy)}
              <div class="out-card-wrap">
                <Card
                  cardId={slot.card.id}
                  faceDown={slot.card.id == null}
                  cryptBack={true}
                  width={Math.max(26, Math.round(miniWidth * 0.62))}
                  rim={sRim}
                  counters={slot.counters > 0 ? slot.counters : null}
                  onclick={(e) => {
                    e.stopPropagation()
                    controller.onUncontrolledClick({ seat: seat.seat, slot: sIdx })
                  }}
                  onmouseenter={() => {
                    if (slot.card.id != null) {
                      controller.hovered = { cardId: slot.card.id }
                    }
                  }}
                  onmouseleave={() => {
                    controller.hovered = null
                  }}
                />
              </div>
            {/each}
          </div>
        {/if}

        {#if seat.torpor.length > 0}
          <div class="out-group out-torpor" title="Torpor">
            <span class="out-tag tag-torpor">TRP</span>
            {#each seat.torpor as m (`trp-${m.card.copy}`)}
              <div class="out-card-wrap">
                <Card
                  cardId={m.card.id}
                  width={Math.max(26, Math.round(miniWidth * 0.62))}
                  rim={rimForCopy(m.card.copy)}
                  blood={m.blood}
                  capacity={m.capacity}
                  minionKind={m.kind}
                  numbered={m.card.numbered}
                  onclick={(e) => onMinionClick(m, e)}
                  onmouseenter={() => {
                    controller.hovered = { cardId: m.card.id ?? null, minion: m }
                  }}
                  onmouseleave={() => {
                    controller.hovered = null
                  }}
                  ondragover={handleDragOver}
                  ondrop={(e) => handleDropOnCopy(m.card.copy, e)}
                />
              </div>
            {/each}
          </div>
        {/if}

        {#if (seat.incapacitated?.length ?? 0) > 0}
          <div class="out-group out-torpor" title="Incapacitated">
            <span class="out-tag tag-torpor">INC</span>
            {#each seat.incapacitated ?? [] as m (`inc-${m.card.copy}`)}
              <div class="out-card-wrap">
                <Card
                  cardId={m.card.id}
                  width={Math.max(26, Math.round(miniWidth * 0.62))}
                  rim={rimForCopy(m.card.copy)}
                  blood={m.blood}
                  minionKind={m.kind}
                  onclick={(e) => onMinionClick(m, e)}
                  onmouseenter={() => {
                    controller.hovered = { cardId: m.card.id ?? null, minion: m }
                  }}
                  onmouseleave={() => {
                    controller.hovered = null
                  }}
                />
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {/snippet}

  {#snippet minionsLane()}
    <div class="sublane minions-lane">
      {#each seat.ready as minion (minion.card.copy ?? minion.name)}
        {@const rim = rimForCopy(minion.card.copy)}
        {@const isActing = controller.view?.action?.acting === minion.card.copy}
        {@const isBlocker = controller.view?.action?.blocker === minion.card.copy}
        {@const inCombat = controller.view?.combat?.minions.includes(minion.card.copy ?? -1) ?? false}
        <div
          class="minion-unit"
          class:is-acting={isActing}
          class:is-blocker={isBlocker}
          class:in-combat={inCombat}
          style:width={`${cardHeight}px`}
        >
          <CardSlot {cardWidth} locked={minion.locked}>
            <Card
              cardId={minion.card.id}
              width={cardWidth}
              {rim}
              blood={minion.blood}
              capacity={minion.capacity}
              contested={Boolean(minion.contested)}
              minionKind={minion.kind}
              title={minion.title}
              traits={minion.traits}
              markers={minion.markers}
              numbered={minion.card.numbered}
              nth={minion.card.nth}
              onclick={(e) => onMinionClick(minion, e)}
              onmouseenter={() => {
                controller.hovered = { cardId: minion.card.id ?? null, minion }
              }}
              onmouseleave={() => {
                controller.hovered = null
              }}
              ondragover={handleDragOver}
              ondrop={(e) => handleDropOnCopy(minion.card.copy, e)}
            />
          </CardSlot>

          {#if minion.cards.length > 0}
            {@const visibleAtts = minion.cards.slice(0, 2)}
            {@const hiddenAtts = minion.cards.slice(2)}
            {@const hiddenRim = rimForHiddenAttachments(hiddenAtts)}
            <div class="attachments-row">
              {#each visibleAtts as att (att.card.copy ?? att.card.id)}
                {@const attInfo = getCard(att.card.id)}
                {@const attRim = rimForCopy(att.card.copy)}
                <button
                  type="button"
                  class="attachment-chip"
                  class:rim-usable={attRim === 'usable'}
                  class:rim-staged={attRim === 'staged'}
                  class:rim-candidate={attRim === 'candidate'}
                  class:is-locked={att.locked}
                  title={attInfo?.printed_name ?? 'Attachment'}
                  onclick={(e) => onPermanentClick(att, e)}
                  onmouseenter={() => {
                    controller.hovered = { cardId: att.card.id ?? null, inPlay: att }
                  }}
                  onmouseleave={() => {
                    controller.hovered = null
                  }}
                >
                  <span class="att-name">{attInfo?.printed_name ?? `#${att.card.id}`}</span>
                  {#if (att.counters ?? 0) > 0}
                    <span class="att-cnt">{att.counters}</span>
                  {/if}
                </button>
              {/each}
              {#if hiddenAtts.length > 0}
                <button
                  type="button"
                  class="attachment-chip att-more"
                  class:rim-usable={hiddenRim === 'usable'}
                  class:rim-staged={hiddenRim === 'staged'}
                  class:rim-candidate={hiddenRim === 'candidate'}
                  title={`Inspect all ${minion.cards.length} attachments on ${minion.name}`}
                  onclick={(e) => {
                    e.stopPropagation()
                    controller.openPopover(seat.seat, 'attachments', minion.card.copy ?? undefined)
                  }}
                >
                  +{hiddenAtts.length}
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/snippet}

  {#snippet permanentsLane()}
    <div class="sublane permanents-lane">
      {#each seatLayout.permanentStacks as stack (stack.key)}
        {#if stack.cards.length === 1}
          {@const item = stack.cards[0]!}
          <CardSlot {cardWidth} locked={item.locked}>
            <Card
              cardId={item.card.id}
              width={cardWidth}
              rim={rimForCopy(item.card.copy)}
              counters={(item.counters ?? 0) > 0 ? item.counters : null}
              vandal={item.vandal ?? null}
              contested={Boolean(item.contested)}
              nth={item.card.nth}
              onclick={(e) => onPermanentClick(item, e)}
              onmouseenter={() => {
                controller.hovered = { cardId: item.card.id ?? null, inPlay: item }
              }}
              onmouseleave={() => {
                controller.hovered = null
              }}
              ondragover={handleDragOver}
              ondrop={(e) => handleDropOnCopy(item.card.copy, e)}
            />
          </CardSlot>
        {:else}
          <ShingledStack
            cards={stack.cards}
            {cardWidth}
            {rimForCopy}
            onCardClick={onPermanentClick}
            onCardHover={(item) => {
              controller.hovered = item ? { cardId: item.card.id ?? null, inPlay: item } : null
            }}
          />
        {/if}
      {/each}
    </div>
  {/snippet}

  {#if lane === 'top'}
    {@render outStrip()}
    <div class="play-field">
      {@render minionsLane()}
      {@render permanentsLane()}
    </div>
  {:else}
    <div class="play-field play-field-bottom">
      {@render permanentsLane()}
      {@render minionsLane()}
    </div>
    {@render outStrip()}
  {/if}
</section>

<style>
  .seat-area {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex-basis: 0;
    overflow: hidden;
    position: relative;
    border-right: 1px solid rgba(43, 39, 42, 0.55);
  }

  .seat-area:last-child {
    border-right: none;
  }

  .seat-area.is-ousted {
    opacity: 0.45;
  }

  .seat-area.seat-candidate {
    box-shadow: inset 0 0 0 2px var(--rim-candidate);
  }

  .seat-area.seat-usable {
    box-shadow: inset 0 0 0 1.5px var(--rim-usable);
  }

  .out-strip {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
    padding: 3px 8px;
    background: var(--bg-strip);
    border-bottom: 1px solid var(--border-subtle);
    flex-shrink: 0;
    overflow: hidden;
  }

  .lane-bottom .out-strip {
    border-bottom: none;
    border-top: 1px solid var(--border-subtle);
  }

  .out-strip.strip-interactive {
    cursor: pointer;
    background: rgba(95, 168, 194, 0.14);
  }

  .strip-identity {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex-shrink: 1;
  }

  .seat-letter {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 3px;
    font-weight: 700;
    font-size: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-secondary);
    flex-shrink: 0;
  }

  .seat-letter.is-self {
    background: var(--silver);
    border-color: #ffffff;
    color: #0a090a;
  }

  .seat-letter.is-active {
    box-shadow: 0 0 0 1.5px var(--silver);
  }

  .seat-name {
    font-weight: 700;
    font-size: 12px;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 96px;
  }

  .pool-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 24px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--crimson);
    color: #ffffff;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 12px;
    flex-shrink: 0;
  }

  .vp-pill {
    font-size: 11px;
    font-weight: 700;
    color: var(--silver);
    padding: 1px 5px;
    border-radius: 3px;
    border: 1px solid var(--border-strong);
    background: var(--bg-elevated);
    flex-shrink: 0;
  }

  .status-pill {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.05em;
    padding: 1px 5px;
    border-radius: 2px;
    flex-shrink: 0;
  }

  .status-ousted {
    background: rgba(168, 28, 40, 0.3);
    color: #f3c4c9;
    border: 1px solid var(--crimson);
  }

  .status-warn {
    background: rgba(168, 28, 40, 0.24);
    color: #f3c4c9;
  }

  .edge-medallion {
    display: inline-flex;
    align-items: center;
    padding: 1px 7px;
    border-radius: 999px;
    background: linear-gradient(135deg, #3c3a3e, #1f1d20);
    border: 1px solid var(--silver);
    color: var(--silver);
    font-family: var(--font-title);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    flex-shrink: 0;
  }

  .zone-badges {
    display: flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }

  .zone-chip {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-secondary);
    padding: 1px 5px;
    border-radius: 3px;
    background: rgba(33, 30, 32, 0.72);
    border: 1px solid var(--border-subtle);
  }

  .zone-btn {
    color: var(--ink-primary);
    border-color: var(--border-strong);
  }

  .zone-btn:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .out-cards {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    min-width: 0;
    overflow: hidden;
  }

  .out-group {
    display: flex;
    align-items: center;
    gap: 3px;
  }

  .out-tag {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--ink-muted);
  }

  .tag-torpor {
    color: var(--crimson-bright);
  }

  .out-card-wrap {
    padding: 2px;
  }

  .play-field {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 4px 8px;
    gap: 6px;
    min-height: 0;
    overflow: hidden;
  }

  .play-field-bottom {
    justify-content: space-between;
  }

  .sublane {
    display: flex;
    align-items: center;
    flex-wrap: nowrap;
    gap: 6px;
    padding: 4px;
    min-height: 0;
  }

  .permanents-lane {
    justify-content: flex-start;
  }

  .minions-lane {
    justify-content: flex-start;
  }

  .minion-unit {
    display: flex;
    flex-direction: column;
    align-items: center;
    position: relative;
    flex-shrink: 0;
  }

  .minion-unit.is-acting {
    filter: drop-shadow(0 0 6px rgba(220, 226, 232, 0.55));
  }

  .minion-unit.is-blocker {
    filter: drop-shadow(0 0 6px rgba(95, 168, 194, 0.65));
  }

  .minion-unit.in-combat {
    filter: drop-shadow(0 0 6px rgba(207, 42, 56, 0.7));
  }

  .attachments-row {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
    width: 100%;
    margin-top: -10px;
    z-index: 8;
  }

  .attachment-chip {
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: 3px;
    width: 100%;
    padding: 1px 4px;
    font-size: 9.5px;
    line-height: 1.2;
    background: rgba(23, 21, 22, 0.94);
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    color: var(--ink-primary);
  }

  .attachment-chip.att-more {
    justify-content: center;
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
    font-weight: 700;
  }

  .attachment-chip.is-locked {
    border-style: dashed;
    color: var(--ink-secondary);
  }

  .att-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .att-cnt {
    font-weight: 700;
    color: var(--silver);
    flex-shrink: 0;
  }
</style>
