<script lang="ts">
  import type { InPlayView, MinionView, SeatView } from '@krcg/zvtes-client'
  import {
    getCardRim,
    getHiddenAttachmentRim,
    isAsPlayedTargetSeat,
    isAsPlayedTargetSlot,
    slotKey,
    type CardRim,
  } from '../../lib/game/interaction'
  import {
    buildOutStripStyle,
    oppOutCardWidth,
    partitionVisibleAttachments,
    selfOutCardWidth,
    splitMinionRows,
    type SeatLayout,
  } from '../../lib/game/layout'
  import { formatVp, seatLetter } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import { localizedMinionName, t, tp } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'
  import CardSlot from '../cards/CardSlot.svelte'
  import MinionStack from '../cards/MinionStack.svelte'
  import ShingledStack from '../cards/ShingledStack.svelte'

  interface Props {
    seat: SeatView
    lane: 'top' | 'bottom'
    isSelf: boolean
    isActive: boolean
    compactStrip?: boolean
    cardWidth: number
    seatLayout: SeatLayout
    controller: GameController
  }

  let {
    seat,
    lane,
    isSelf,
    isActive,
    compactStrip = false,
    cardWidth,
    seatLayout,
    controller,
  }: Props = $props()

  let inter = $derived(controller.interaction)
  let selfOutW = $derived(selfOutCardWidth(cardWidth))
  let oppOutW = $derived(oppOutCardWidth(cardWidth))
  let outStripStyle = $derived(
    seatLayout.outStrip ?? buildOutStripStyle(compactStrip ? 'compact' : 'normal', cardWidth),
  )
  let maxOutAtts = $derived(outStripStyle.maxOutAtts)
  let letter = $derived(seatLetter(seat.seat))
  let seatRim = $derived.by((): 'none' | 'usable' | 'candidate' | 'target' => {
    if (inter.candidateSeats.has(seat.seat)) return 'candidate'
    if (inter.usableSeats.has(seat.seat)) return 'usable'
    if (isAsPlayedTargetSeat(seat.seat, controller.decision)) return 'target'
    return 'none'
  })
  let isSeatClickable = $derived(seatRim === 'usable' || seatRim === 'candidate')

  let edgePoolOpt = $derived(
    isSelf && seat.edge
      ? (controller.decision?.options.find((o) => o.kind === 'edge_pool') ?? null)
      : null,
  )

  function rimForCopy(copy: number | null | undefined): CardRim {
    return getCardRim(copy, inter, controller.view, controller.decision)
  }

  function rimForSlot(slotIdx: number, cardCopy?: number | null): CardRim {
    const k = slotKey({ seat: seat.seat, slot: slotIdx })
    if (
      controller.influenceSlot &&
      controller.influenceSlot.seat === seat.seat &&
      controller.influenceSlot.slot === slotIdx
    ) {
      return 'staged'
    }
    if (inter.stagedSlot === k) return 'staged'
    if (inter.candidateSlots.has(k) || (cardCopy != null && inter.candidateCopies.has(cardCopy))) {
      return 'candidate'
    }
    if (inter.step === 'none' && inter.usableSlots.has(k)) return 'usable'
    if (
      isAsPlayedTargetSlot({ seat: seat.seat, slot: slotIdx }, controller.decision) ||
      (cardCopy != null && getCardRim(cardCopy, inter, controller.view, controller.decision) === 'target')
    ) {
      return 'target'
    }
    return 'none'
  }

  function rectFromEvent(ev: MouseEvent): DOMRect | null {
    const el = ev.currentTarget as HTMLElement | null
    return el ? el.getBoundingClientRect() : null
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
    controller.onBoardCopyClick(m.card.copy, rectFromEvent(ev))
  }

  function onPermanentClick(item: InPlayView, ev: MouseEvent): void {
    ev.stopPropagation()
    controller.onBoardCopyClick(item.card.copy, rectFromEvent(ev))
  }

  let hasSelfOutCards = $derived(
    isSelf &&
      (seat.uncontrolled.length > 0 ||
        seat.torpor.length > 0 ||
        (seat.incapacitated?.length ?? 0) > 0),
  )

  let minionRowGroups = $derived(splitMinionRows(seat.ready, seatLayout.minionRows))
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
  class:seat-target={seatRim === 'target'}
  style:flex-grow={seatLayout.flexWeight}
  style:min-width={seatLayout.minWidth > 0 ? `${seatLayout.minWidth}px` : undefined}
  onclick={(e) => {
    if (isSeatClickable) {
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
      data-tour={isSelf ? 'tt-seat-strip' : undefined}
      class:is-compact={outStripStyle.mode !== 'normal'}
      class:is-tight={outStripStyle.mode === 'tight'}
      class:strip-active={isActive && !seat.ousted}
      class:strip-interactive={isSeatClickable}
      class:strip-candidate={seatRim === 'candidate'}
      class:strip-target={seatRim === 'target'}
      style:--out-unc-overlap={`${outStripStyle.uncOverlapPx}px`}
      style:--out-trp-overlap={`${outStripStyle.torporOverlapPx}px`}
      style:--out-inc-overlap={`${outStripStyle.incapOverlapPx}px`}
      style:--out-att-overlap={`${outStripStyle.attOverlapPx}px`}
      style:--out-att-lead={`${outStripStyle.attLeadOverlapPx}px`}
      onclick={(e) => {
        if (isSeatClickable) {
          e.stopPropagation()
          controller.onSeatClick(seat.seat)
        }
      }}
      onkeydown={(e) => {
        if (isSeatClickable && e.key === 'Enter') {
          e.preventDefault()
          e.stopPropagation()
          controller.onSeatClick(seat.seat)
        }
      }}
      role={isSeatClickable ? 'button' : undefined}
      tabindex={isSeatClickable ? 0 : undefined}
    >
      <div class="strip-core">
        <span class="seat-letter" class:is-self={isSelf} class:is-active={isActive}>
          {letter}
        </span>
        <span class="pool-pill" title={t('seatArea.poolTitle')}>{seat.pool}</span>
      </div>
      <div class="strip-identity">
        <span class="seat-name" title={seat.name}>{seat.name}</span>
        {#if isActive && !seat.ousted}
          <span class="turn-pill" title={t('seatArea.activeTurnTitle')}>{t('seatArea.turnPill')}</span>
        {/if}
        {#if seat.vp_halves > 0}
          <span class="vp-pill" title={t('seatArea.vpTitle')}>
            {t('seatArea.vpValue', { vp: formatVp(seat.vp_halves) })}
          </span>
        {/if}
        {#if seatRim === 'candidate' || seatRim === 'target'}
          <span class="target-pill" class:target-pill-live={seatRim === 'target'}>{t('card.target')}</span>
        {/if}
        {#if seat.ousted}
          <span class="status-pill status-ousted">
            {seat.withdrew ? t('seatArea.withdrew') : t('seatArea.ousted')}
          </span>
        {:else if seat.withdrawing}
          <span class="status-pill status-warn">{t('seatArea.withdrawing')}</span>
        {/if}
        {#if seat.shattered && seat.shattered > 0}
          <span class="status-pill status-warn" title={t('seatArea.shatteredTitle')}>
            {t('seatArea.shatteredBadge', { n: seat.shattered })}
          </span>
        {/if}
        {#if seat.edge}
          {#if edgePoolOpt}
            <button
              type="button"
              class="edge-medallion edge-btn rim-usable"
              title={t('seatArea.edgePoolTitle')}
              onclick={(e) => {
                e.stopPropagation()
                controller.submitOption(edgePoolOpt)
              }}
            >
              {t('seatArea.edgePlusOne')}
            </button>
          {:else}
            <span class="edge-medallion" title={t('seatArea.edgeTitle')}>{t('seatArea.edge')}</span>
          {/if}
        {/if}
      </div>

      {#if !seat.ousted || seat.ash_heap.length > 0 || seat.removed.length > 0}
        <div class="zone-badges">
          {#if !seat.ousted}
            {#if !isSelf && seat.hand.some((c) => c.id != null)}
              <button
                type="button"
                class="zone-chip zone-btn"
                title={t('seatArea.viewHandTitle', { seat: letter })}
                onclick={(e) => {
                  e.stopPropagation()
                  controller.openPopover(seat.seat, 'hand')
                }}
              >
                {t('seatArea.chipHand', { n: seat.hand.length })}
              </button>
            {:else}
              <span class="zone-chip" title={t('seatArea.handSizeTitle')}>
                {t('seatArea.chipHand', { n: seat.hand.length })}
              </span>
            {/if}
            <span class="zone-chip" title={t('seatArea.libraryCardsTitle')}>
              {t('seatArea.chipLibrary', { n: seat.library.length })}
            </span>
            <span class="zone-chip" title={t('seatArea.cryptCardsTitle')}>
              {t('seatArea.chipCrypt', { n: seat.crypt.length })}
            </span>
          {/if}
          {#if !seat.ousted || seat.ash_heap.length > 0}
            <button
              type="button"
              class="zone-chip zone-btn"
              title={t('seatArea.viewAshTitle', { seat: letter })}
              onclick={(e) => {
                e.stopPropagation()
                controller.openPopover(seat.seat, 'ash_heap')
              }}
            >
              {t('seatArea.chipAsh', { n: seat.ash_heap.length })}
            </button>
          {/if}
          {#if seat.removed.length > 0}
            <button
              type="button"
              class="zone-chip zone-btn"
              title={t('seatArea.viewRemovedTitle', { seat: letter })}
              onclick={(e) => {
                e.stopPropagation()
                controller.openPopover(seat.seat, 'removed')
              }}
            >
              {t('seatArea.chipRemoved', { n: seat.removed.length })}
            </button>
          {/if}
        </div>
      {/if}

      {#if !isSelf}
        <div class="out-cards">
          {#if seat.uncontrolled.length > 0}
            <div class="out-group out-unc" title={t('seatArea.uncontrolledTitle')}>
              <span class="out-tag">{t('seatArea.uncTag')}</span>
              {#each seat.uncontrolled as slot, sIdx (`unc-${seat.seat}-${sIdx}`)}
                {@const sRim = rimForSlot(sIdx, slot.card.copy)}
                <div class="out-card-wrap">
                  <Card
                    cardId={slot.card.id}
                    faceDown={slot.card.id == null}
                    cryptBack={true}
                    width={oppOutW}
                    rim={sRim}
                    counters={slot.counters > 0 ? slot.counters : null}
                    onclick={(e) => {
                      e.stopPropagation()
                      controller.onUncontrolledClick({ seat: seat.seat, slot: sIdx }, rectFromEvent(e))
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
            <div class="out-group out-torpor" title={t('seatArea.torporTitle')}>
              <span class="out-tag tag-torpor">{t('seatArea.trpTag')}</span>
              {#each seat.torpor as m (`trp-${m.card.copy}`)}
                {@const attPartition = partitionVisibleAttachments(m.cards, maxOutAtts)}
                {@const visibleAtts = attPartition.visible}
                {@const extraAtts = attPartition.hidden}
                {@const extraRim = getHiddenAttachmentRim(extraAtts, rimForCopy)}
                {@const mName = localizedMinionName(m)}
                <div class="out-card-wrap" class:has-out-atts={m.cards.length > 0}>
                  <div class="perm-slot-wrap">
                    <CardSlot cardWidth={oppOutW} locked={m.locked}>
                      <Card
                        cardId={m.card.id}
                        width={oppOutW}
                        rim={rimForCopy(m.card.copy)}
                        blood={m.blood}
                        capacity={m.capacity}
                        minionKind={m.kind}
                        sect={m.sect ?? null}
                        disciplines={m.disciplines ?? null}
                        markers={m.markers}
                        numbered={m.card.numbered}
                        onclick={(e) => onMinionClick(m, e)}
                        onmouseenter={() => {
                          controller.hovered = { cardId: m.card.id ?? null, minion: m, hoverSource: 'board' }
                        }}
                        onmouseleave={() => {
                          controller.hovered = null
                        }}
                        ondragover={handleDragOver}
                        ondrop={(e) => handleDropOnCopy(m.card.copy, e)}
                      />
                    </CardSlot>
                    {#if (m.stored?.length ?? 0) > 0 && m.card.copy != null}
                      <button
                        type="button"
                        class="stored-count-badge"
                        title={tp('card.storedTooltip', m.stored!.length)}
                        onclick={(e) => {
                          e.stopPropagation()
                          controller.openPopover(seat.seat, 'stored', undefined, m.card.copy ?? undefined)
                        }}
                      >
                        {m.stored!.length}
                      </button>
                    {/if}
                  </div>
                  {#if visibleAtts.length > 0}
                    <div class="out-att-strip" aria-label={t('card.attachmentsAria', { name: mName })}>
                      {#each visibleAtts as att, idx (att.card.copy ?? `${att.card.id}-${idx}`)}
                        <div class="out-att-item">
                          <Card
                            cardId={att.card.id}
                            width={oppOutW}
                            rim={rimForCopy(att.card.copy)}
                            counters={(att.counters ?? 0) > 0 ? att.counters : null}
                            vandal={att.vandal ?? null}
                            contested={Boolean(att.contested)}
                            nth={att.card.nth ?? null}
                            onclick={(e) => onPermanentClick(att, e)}
                            onmouseenter={() => {
                              controller.hovered = { cardId: att.card.id ?? null, inPlay: att, hoverSource: 'board' }
                            }}
                            onmouseleave={() => {
                              controller.hovered = null
                            }}
                          />
                          {#if (att.stored?.length ?? 0) > 0 && att.card.copy != null}
                            <button
                              type="button"
                              class="stored-count-badge"
                              title={tp('card.storedTooltip', att.stored!.length)}
                              onclick={(e) => {
                                e.stopPropagation()
                                controller.openPopover(seat.seat, 'stored', undefined, att.card.copy ?? undefined)
                              }}
                            >
                              {att.stored!.length}
                            </button>
                          {/if}
                        </div>
                      {/each}
                      {#if extraAtts.length > 0}
                        <button
                          type="button"
                          class="out-att-more"
                          class:rim-usable={extraRim === 'usable'}
                          class:rim-low-impact={extraRim === 'low-impact'}
                          class:rim-staged={extraRim === 'staged'}
                          class:rim-candidate={extraRim === 'candidate'}
                          class:rim-target={extraRim === 'target'}
                          title={t('card.inspectAttachments', { count: m.cards.length, name: mName })}
                          onclick={(e) => {
                            e.stopPropagation()
                            controller.openPopover(seat.seat, 'attachments', m.card.copy ?? undefined)
                          }}
                        >
                          +{extraAtts.length}
                        </button>
                      {/if}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}

          {#if (seat.incapacitated?.length ?? 0) > 0}
            <div class="out-group out-incap" title={t('seatArea.incapacitatedTitle')}>
              <span class="out-tag tag-torpor">{t('seatArea.incTag')}</span>
              {#each seat.incapacitated ?? [] as m (`inc-${m.card.copy}`)}
                {@const attPartition = partitionVisibleAttachments(m.cards, maxOutAtts)}
                {@const visibleAtts = attPartition.visible}
                {@const extraAtts = attPartition.hidden}
                {@const extraRim = getHiddenAttachmentRim(extraAtts, rimForCopy)}
                {@const mName = localizedMinionName(m)}
                <div class="out-card-wrap" class:has-out-atts={m.cards.length > 0}>
                  <div class="perm-slot-wrap">
                    <Card
                      cardId={m.card.id}
                      width={oppOutW}
                      rim={rimForCopy(m.card.copy)}
                      blood={m.blood}
                      minionKind={m.kind}
                      markers={m.markers}
                      onclick={(e) => onMinionClick(m, e)}
                      onmouseenter={() => {
                        controller.hovered = { cardId: m.card.id ?? null, minion: m, hoverSource: 'board' }
                      }}
                      onmouseleave={() => {
                        controller.hovered = null
                      }}
                    />
                    {#if (m.stored?.length ?? 0) > 0 && m.card.copy != null}
                      <button
                        type="button"
                        class="stored-count-badge"
                        title={tp('card.storedTooltip', m.stored!.length)}
                        onclick={(e) => {
                          e.stopPropagation()
                          controller.openPopover(seat.seat, 'stored', undefined, m.card.copy ?? undefined)
                        }}
                      >
                        {m.stored!.length}
                      </button>
                    {/if}
                  </div>
                  {#if visibleAtts.length > 0}
                    <div class="out-att-strip" aria-label={t('card.attachmentsAria', { name: mName })}>
                      {#each visibleAtts as att, idx (att.card.copy ?? `${att.card.id}-${idx}`)}
                        <div class="out-att-item">
                          <Card
                            cardId={att.card.id}
                            width={oppOutW}
                            rim={rimForCopy(att.card.copy)}
                            counters={(att.counters ?? 0) > 0 ? att.counters : null}
                            vandal={att.vandal ?? null}
                            contested={Boolean(att.contested)}
                            nth={att.card.nth ?? null}
                            onclick={(e) => onPermanentClick(att, e)}
                            onmouseenter={() => {
                              controller.hovered = { cardId: att.card.id ?? null, inPlay: att, hoverSource: 'board' }
                            }}
                            onmouseleave={() => {
                              controller.hovered = null
                            }}
                          />
                          {#if (att.stored?.length ?? 0) > 0 && att.card.copy != null}
                            <button
                              type="button"
                              class="stored-count-badge"
                              title={tp('card.storedTooltip', att.stored!.length)}
                              onclick={(e) => {
                                e.stopPropagation()
                                controller.openPopover(seat.seat, 'stored', undefined, att.card.copy ?? undefined)
                              }}
                            >
                              {att.stored!.length}
                            </button>
                          {/if}
                        </div>
                      {/each}
                      {#if extraAtts.length > 0}
                        <button
                          type="button"
                          class="out-att-more"
                          class:rim-usable={extraRim === 'usable'}
                          class:rim-low-impact={extraRim === 'low-impact'}
                          class:rim-staged={extraRim === 'staged'}
                          class:rim-candidate={extraRim === 'candidate'}
                          class:rim-target={extraRim === 'target'}
                          title={t('card.inspectAttachments', { count: m.cards.length, name: mName })}
                          onclick={(e) => {
                            e.stopPropagation()
                            controller.openPopover(seat.seat, 'attachments', m.card.copy ?? undefined)
                          }}
                        >
                          +{extraAtts.length}
                        </button>
                      {/if}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/snippet}

  {#snippet minionsLane()}
    <div
      class="sublane minions-lane"
      class:is-wrapped={seatLayout.minionRows === 2 && minionRowGroups.length > 1}
      data-minion-rows={minionRowGroups.length || 1}
    >
      {#each minionRowGroups as row, rowIdx (`mrow-${rowIdx}`)}
        <div class="minions-row">
          {#each row as minion (minion.card.copy ?? minion.name)}
            {@const rim = rimForCopy(minion.card.copy)}
            {@const isActing = controller.view?.action?.acting === minion.card.copy}
            {@const isBlocker = controller.view?.action?.blocker === minion.card.copy}
            {@const isActionTarget =
              controller.view?.action?.target?.kind === 'card' &&
              controller.view.action.target.copy === minion.card.copy}
            {@const inCombat = controller.view?.combat?.minions.includes(minion.card.copy ?? -1) ?? false}
            <MinionStack
              {minion}
              {cardWidth}
              {rim}
              {rimForCopy}
              {isActing}
              {isBlocker}
              {isActionTarget}
              {inCombat}
              {onMinionClick}
              onAttachmentClick={onPermanentClick}
              onMoreAttachmentsClick={() => {
                controller.openPopover(seat.seat, 'attachments', minion.card.copy ?? undefined)
              }}
              onStoredClick={(hostCopy) => {
                controller.openPopover(seat.seat, 'stored', undefined, hostCopy)
              }}
              onHoverMinion={(m) => {
                controller.hovered = m ? { cardId: m.card.id ?? null, minion: m, hoverSource: 'board' } : null
              }}
              onHoverAttachment={(att) => {
                controller.hovered = att ? { cardId: att.card.id ?? null, inPlay: att, hoverSource: 'board' } : null
              }}
              ondragover={handleDragOver}
              ondrop={(e) => handleDropOnCopy(minion.card.copy, e)}
            />
          {/each}
        </div>
      {/each}
    </div>
  {/snippet}

  {#snippet selfOutTray()}
    {#if hasSelfOutCards}
      <div class="self-out-tray">
        {#if seat.uncontrolled.length > 0}
          <div class="self-out-block">
            <span class="self-out-label">{t('seatArea.selfUncontrolled')}</span>
            <div class="self-out-row">
              {#each seat.uncontrolled as slot, sIdx (`self-unc-${sIdx}`)}
                {@const sRim = rimForSlot(sIdx, slot.card.copy)}
                <Card
                  cardId={slot.card.id}
                  faceDown={slot.card.id == null}
                  cryptBack={true}
                  width={selfOutW}
                  rim={sRim}
                  counters={slot.counters > 0 ? slot.counters : null}
                  onclick={(e) => {
                    e.stopPropagation()
                    controller.onUncontrolledClick({ seat: seat.seat, slot: sIdx }, rectFromEvent(e))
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
              {/each}
            </div>
          </div>
        {/if}

        {#if seat.torpor.length > 0}
          <div class="self-out-block">
            <span class="self-out-label label-torpor">{t('seatArea.selfTorpor')}</span>
            <div class="self-out-row">
              {#each seat.torpor as m (`self-trp-${m.card.copy}`)}
                {@const isActing = controller.view?.action?.acting === m.card.copy}
                {@const isActionTarget =
                  controller.view?.action?.target?.kind === 'card' &&
                  controller.view.action.target.copy === m.card.copy}
                <MinionStack
                  minion={m}
                  cardWidth={selfOutW}
                  rim={rimForCopy(m.card.copy)}
                  {rimForCopy}
                  {isActing}
                  isBlocker={false}
                  {isActionTarget}
                  inCombat={false}
                  {onMinionClick}
                  onAttachmentClick={onPermanentClick}
                  onMoreAttachmentsClick={() => {
                    controller.openPopover(seat.seat, 'attachments', m.card.copy ?? undefined)
                  }}
                  onStoredClick={(hostCopy) => {
                    controller.openPopover(seat.seat, 'stored', undefined, hostCopy)
                  }}
                  onHoverMinion={(hm) => {
                    controller.hovered = hm ? { cardId: hm.card.id ?? null, minion: hm, hoverSource: 'board' } : null
                  }}
                  onHoverAttachment={(att) => {
                    controller.hovered = att ? { cardId: att.card.id ?? null, inPlay: att, hoverSource: 'board' } : null
                  }}
                  ondragover={handleDragOver}
                  ondrop={(e) => handleDropOnCopy(m.card.copy, e)}
                />
              {/each}
            </div>
          </div>
        {/if}

        {#if (seat.incapacitated?.length ?? 0) > 0}
          <div class="self-out-block">
            <span class="self-out-label label-torpor">{t('seatArea.selfIncap')}</span>
            <div class="self-out-row">
              {#each seat.incapacitated ?? [] as m (`self-inc-${m.card.copy}`)}
                <MinionStack
                  minion={m}
                  cardWidth={selfOutW}
                  rim={rimForCopy(m.card.copy)}
                  {rimForCopy}
                  isActing={false}
                  isBlocker={false}
                  isActionTarget={false}
                  inCombat={false}
                  {onMinionClick}
                  onAttachmentClick={onPermanentClick}
                  onMoreAttachmentsClick={() => {
                    controller.openPopover(seat.seat, 'attachments', m.card.copy ?? undefined)
                  }}
                  onStoredClick={(hostCopy) => {
                    controller.openPopover(seat.seat, 'stored', undefined, hostCopy)
                  }}
                  onHoverMinion={(hm) => {
                    controller.hovered = hm ? { cardId: hm.card.id ?? null, minion: hm, hoverSource: 'board' } : null
                  }}
                  onHoverAttachment={(att) => {
                    controller.hovered = att ? { cardId: att.card.id ?? null, inPlay: att, hoverSource: 'board' } : null
                  }}
                />
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {/if}
  {/snippet}

  {#snippet permanentsLane()}
    <div class="sublane permanents-lane">
      {#each seatLayout.permanentStacks as stack (stack.key)}
        {#if stack.cards.length === 1}
          {@const item = stack.cards[0]!}
          <div class="perm-slot-wrap">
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
                  controller.hovered = { cardId: item.card.id ?? null, inPlay: item, hoverSource: 'board' }
                }}
                onmouseleave={() => {
                  controller.hovered = null
                }}
                ondragover={handleDragOver}
                ondrop={(e) => handleDropOnCopy(item.card.copy, e)}
              />
            </CardSlot>
            {#if (item.stored?.length ?? 0) > 0 && item.card.copy != null}
              <button
                type="button"
                class="stored-count-badge"
                title={tp('card.storedTooltip', item.stored!.length)}
                onclick={(e) => {
                  e.stopPropagation()
                  controller.openPopover(seat.seat, 'stored', undefined, item.card.copy ?? undefined)
                }}
              >
                {item.stored!.length}
              </button>
            {/if}
          </div>
        {:else}
          <ShingledStack
            cards={stack.cards}
            {cardWidth}
            {rimForCopy}
            onCardClick={onPermanentClick}
            onCardHover={(item) => {
              controller.hovered = item ? { cardId: item.card.id ?? null, inPlay: item, hoverSource: 'board' } : null
            }}
            onStoredClick={(item) => {
              if (item.card.copy != null) {
                controller.openPopover(seat.seat, 'stored', undefined, item.card.copy)
              }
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
    {@render selfOutTray()}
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
    box-shadow: inset 0 0 0 2.5px var(--rim-candidate), inset 0 0 24px rgba(242, 185, 80, 0.16);
  }

  .seat-area.seat-usable {
    box-shadow: inset 0 0 0 2px var(--rim-usable), inset 0 0 18px rgba(108, 199, 232, 0.12);
  }

  .seat-area.seat-target {
    box-shadow: inset 0 0 0 2px #f08a4b, inset 0 0 18px rgba(240, 138, 75, 0.14);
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

  .out-strip.strip-active {
    background: rgba(55, 102, 125, 0.22);
    border-bottom-color: var(--accent-border);
    box-shadow: inset 0 2px 0 var(--silver);
  }

  .lane-bottom .out-strip.strip-active {
    border-bottom-color: transparent;
    border-top-color: var(--accent-border);
    box-shadow: inset 0 -2px 0 var(--silver);
  }

  .out-strip.strip-interactive {
    cursor: pointer;
    background: rgba(108, 199, 232, 0.14);
  }

  .out-strip.strip-candidate {
    background: rgba(242, 185, 80, 0.2);
  }

  .out-strip.strip-target {
    background: rgba(240, 138, 75, 0.18);
  }

  .target-pill.target-pill-live {
    background: rgba(180, 62, 22, 0.92);
    color: #fff6ee;
  }

  .strip-core {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .strip-identity {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex-shrink: 1;
    overflow: hidden;
  }

  .seat-letter {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 21px;
    height: 21px;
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
    border-color: var(--accent-border);
    box-shadow: 0 0 0 2px var(--accent-border);
  }

  .turn-pill {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    padding: 1px 6px;
    border-radius: 2px;
    background: var(--silver);
    color: #0a090a;
    border: 1px solid #ffffff;
    line-height: 1.25;
    flex-shrink: 0;
  }

  .seat-name {
    font-weight: 700;
    font-size: 12px;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    max-width: 96px;
    flex: 0 1 auto;
  }

  .pool-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    height: 22px;
    padding: 0 7px;
    border-radius: 999px;
    background: var(--crimson);
    border: 1px solid rgba(255, 255, 255, 0.22);
    color: #ffffff;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 13.5px;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.01em;
    line-height: 1;
    flex-shrink: 0;
  }

  .vp-pill {
    font-family: var(--font-number);
    font-size: 11px;
    font-weight: 700;
    color: var(--silver);
    padding: 1px 6px;
    border-radius: 3px;
    border: 1px solid var(--border-strong);
    background: var(--bg-elevated);
    flex-shrink: 0;
  }

  .target-pill {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.06em;
    padding: 1px 6px;
    border-radius: 2px;
    background: var(--rim-candidate);
    color: #14100b;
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

  .edge-btn {
    cursor: pointer;
    color: #ffffff;
  }

  .zone-badges {
    display: flex;
    align-items: center;
    gap: 3px;
    flex-shrink: 0;
  }

  .zone-chip {
    font-family: var(--font-number);
    font-size: 11px;
    font-weight: 700;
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
    flex-shrink: 1;
  }

  .out-group {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .out-tag {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .tag-torpor {
    color: var(--crimson-bright);
  }

  .out-card-wrap {
    position: relative;
    padding: 4px;
    display: flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }

  .out-card-wrap.has-out-atts {
    border-radius: 4px;
    background: rgba(207, 42, 56, 0.08);
    border: 1px solid rgba(207, 42, 56, 0.25);
    padding: 2px 3px;
  }

  .out-att-strip {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .out-att-item {
    position: relative;
    flex-shrink: 0;
  }

  .out-card-wrap:hover,
  .out-card-wrap:focus-within,
  .out-att-strip:hover,
  .out-att-strip:focus-within,
  .out-att-item:hover,
  .out-att-item:focus-within {
    z-index: 10;
  }

  .out-att-more {
    position: relative;
    z-index: 3;
    flex-shrink: 0;
    padding: 1px 4px;
    font-size: 9.5px;
    font-weight: 700;
    color: var(--ink-primary);
    background: rgba(18, 16, 18, 0.9);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
  }

  .out-att-more:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .seat-area.is-ousted .out-strip {
    gap: 4px;
    padding: 3px 5px;
  }

  .seat-area.is-ousted .seat-name {
    max-width: 64px;
  }

  .out-strip.is-compact {
    gap: 4px;
    padding: 3px 5px;
  }

  .out-strip.is-tight {
    gap: 3px;
    padding: 2px 4px;
  }

  .out-strip.is-tight .seat-name {
    max-width: 56px;
  }

  .out-strip.is-compact .strip-core,
  .out-strip.is-compact .strip-identity {
    gap: 4px;
  }

  .out-strip.is-tight .strip-core,
  .out-strip.is-tight .strip-identity {
    gap: 3px;
  }

  .out-strip.is-compact .zone-chip {
    padding: 1px 3.5px;
    font-size: 10px;
  }

  .out-strip.is-tight .zone-chip {
    padding: 1px 3px;
    font-size: 9.5px;
  }

  .out-strip.is-compact .out-cards {
    gap: 4px;
  }

  .out-strip.is-compact .out-group {
    gap: 0;
  }

  .out-strip.is-compact .out-unc .out-tag {
    display: none;
  }

  .out-strip.is-compact .out-tag {
    font-size: 8px;
    margin-right: 2px;
  }

  .out-strip.is-compact .out-card-wrap {
    padding: 2px 1px;
  }

  .out-strip.is-compact .out-card-wrap.has-out-atts {
    padding: 1px 2px;
    gap: 0;
  }

  .out-strip.is-compact .out-unc .out-card-wrap + .out-card-wrap {
    margin-left: var(--out-unc-overlap, -14px);
  }

  .out-strip.is-compact .out-torpor .out-card-wrap + .out-card-wrap {
    margin-left: var(--out-trp-overlap, 0px);
  }

  .out-strip.is-compact .out-incap .out-card-wrap + .out-card-wrap {
    margin-left: var(--out-inc-overlap, 0px);
  }

  .out-strip.is-compact .out-att-strip {
    gap: 0;
    margin-left: var(--out-att-lead, 0px);
  }

  .out-strip.is-compact .out-att-item + .out-att-item {
    margin-left: var(--out-att-overlap, 0px);
  }

  .out-strip.is-compact .out-att-more {
    margin-left: 2px;
    padding: 1px 3px;
    font-size: 9px;
  }

  .play-field {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 4px 5px;
    gap: 6px;
    min-height: 0;
    overflow: hidden;
  }

  .play-field-bottom {
    justify-content: space-between;
  }

  .sublane {
    display: flex;
    align-items: flex-end;
    flex-wrap: nowrap;
    gap: 4px;
    padding: 2px;
    min-height: 0;
  }

  .lane-top .sublane {
    align-items: flex-start;
  }

  .permanents-lane {
    justify-content: flex-start;
  }

  .minions-lane {
    justify-content: flex-start;
  }

  .minions-lane.is-wrapped {
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }

  .minions-row {
    display: flex;
    align-items: flex-end;
    flex-wrap: nowrap;
    gap: 4px;
    min-height: 0;
  }

  .lane-top .minions-row {
    align-items: flex-start;
  }

  .self-out-tray {
    position: absolute;
    right: 6px;
    bottom: 3px;
    z-index: 12;
    display: flex;
    align-items: flex-end;
    gap: 8px;
    padding: 3px 6px 2px;
    border-radius: 5px 5px 0 0;
    background: rgba(14, 12, 14, 0.78);
    border: 1px solid rgba(70, 63, 67, 0.55);
    border-bottom: none;
  }

  .self-out-block {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
  }

  .self-out-label {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--ink-muted);
    line-height: 1;
  }

  .self-out-label.label-torpor {
    color: var(--crimson-bright);
  }

  .self-out-row {
    display: flex;
    align-items: flex-end;
    gap: 5px;
    padding: 4px;
  }

  .perm-slot-wrap {
    position: relative;
    display: inline-flex;
    flex-shrink: 0;
  }

  .stored-count-badge {
    position: absolute;
    bottom: 4px;
    left: 4px;
    z-index: 12;
    min-width: 18px;
    height: 16px;
    padding: 0 4px;
    border-radius: 999px;
    background: rgba(23, 21, 22, 0.92);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-family: var(--font-number);
    font-size: 10px;
    font-weight: 800;
    line-height: 1;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
  }

  .stored-count-badge:hover {
    border-color: var(--silver);
    background: var(--bg-elevated-hover);
  }
</style>
