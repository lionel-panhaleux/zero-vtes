<script lang="ts">
  import type { Card as WireCard, InPlayView, TableView } from '@krcg/zvtes-client'
  import {
    getPlayableAshCardIds,
    getPlayableStoredCardIds,
    type CardRim,
  } from '../../lib/game/interaction'
  import { seatLetter } from '../../lib/game/seating'
  import type { GameController, ZonePopoverState } from '../../lib/game/session.svelte'
  import { formatZone, localizedCardName, localizedMinionName, t, tp } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'

  interface Props {
    popover: ZonePopoverState
    view: TableView
    controller: GameController
  }

  let { popover, view, controller }: Props = $props()

  let seat = $derived(view.seats[popover.seat] ?? null)
  let targetMinion = $derived.by(() => {
    if (!seat || popover.zone !== 'attachments' || popover.minionCopy == null) return null
    return [...seat.ready, ...seat.torpor, ...(seat.incapacitated ?? [])].find(
      (m) => m.card.copy === popover.minionCopy,
    ) ?? null
  })

  let storedHost = $derived.by((): { name: string; cards: WireCard[] } | null => {
    if (!seat || popover.zone !== 'stored' || popover.hostCopy == null) return null
    const ip = seat.in_play.find((c) => c.card.copy === popover.hostCopy)
    if (ip) {
      return {
        name: localizedCardName(ip.card.id, t('card.generic')),
        cards: [...(ip.stored ?? [])].reverse(),
      }
    }
    for (const m of [...seat.ready, ...seat.torpor, ...(seat.incapacitated ?? [])]) {
      if (m.card.copy === popover.hostCopy) {
        return {
          name: localizedMinionName(m),
          cards: [...(m.stored ?? [])].reverse(),
        }
      }
      const att = m.cards.find((a) => a.card.copy === popover.hostCopy)
      if (att) {
        return {
          name: localizedCardName(att.card.id, t('card.attachment')),
          cards: [...(att.stored ?? [])].reverse(),
        }
      }
    }
    return null
  })

  let attachments = $derived.by((): InPlayView[] => {
    if (popover.zone !== 'attachments') return []
    return targetMinion?.cards ?? []
  })

  let cards = $derived.by((): WireCard[] => {
    if (!seat) return []
    switch (popover.zone) {
      case 'ash_heap':
        return [...seat.ash_heap].reverse()
      case 'removed':
        return [...seat.removed].reverse()
      case 'hand':
        return seat.hand
      case 'attachments':
        return attachments.map((c) => c.card)
      case 'stored':
        return storedHost?.cards ?? []
    }
  })

  let title = $derived.by(() => {
    if (popover.zone === 'attachments') {
      return t('popover.attachmentsTitle', {
        name: targetMinion ? localizedMinionName(targetMinion) : t('card.minion'),
        count: cards.length,
      })
    }
    if (popover.zone === 'stored') {
      return t('popover.storedTitle', {
        name: storedHost?.name ?? t('card.generic'),
        count: cards.length,
      })
    }
    return t('popover.zoneTitle', {
      seat: seatLetter(popover.seat),
      zone: formatZone(popover.zone),
      count: cards.length,
    })
  })
  let inter = $derived(controller.interaction)
  let playableAsh = $derived(
    popover.zone === 'ash_heap'
      ? getPlayableAshCardIds(controller.decision, popover.seat)
      : { usable: new Set<number>(), lowImpact: new Set<number>() },
  )
  let playableStored = $derived(
    popover.zone === 'stored' && popover.hostCopy != null
      ? getPlayableStoredCardIds(controller.decision, popover.hostCopy)
      : { usable: new Set<number>(), lowImpact: new Set<number>() },
  )

  function rimForCopy(copy: number | null | undefined): CardRim {
    if (popover.zone !== 'attachments' || copy == null) return 'none'
    if (inter.stagedCopy === copy) return 'staged'
    if (inter.candidateCopies.has(copy)) return 'candidate'
    if (inter.step === 'none' && inter.usableCopies.has(copy)) {
      return inter.lowImpactCopies.has(copy) ? 'low-impact' : 'usable'
    }
    return 'none'
  }

  function rimForZoneCard(cardId: number | null | undefined): CardRim {
    if (cardId == null) return 'none'
    if (popover.zone === 'ash_heap' && playableAsh.usable.has(cardId)) {
      if (inter.stagedPlayCardId === cardId) return 'staged'
      return playableAsh.lowImpact.has(cardId) ? 'low-impact' : 'usable'
    }
    if (popover.zone === 'stored' && playableStored.usable.has(cardId)) {
      if (inter.stagedPlayCardId === cardId) return 'staged'
      return playableStored.lowImpact.has(cardId) ? 'low-impact' : 'usable'
    }
    return 'none'
  }
</script>

<div
  class="zone-popover"
  role="dialog"
  aria-label={title}
  tabindex="-1"
  onclick={(e) => e.stopPropagation()}
  onkeydown={(e) => {
    if (e.key === 'Escape') controller.closePopover()
  }}
>
  <header class="pop-header">
    <span>{title}</span>
    <button type="button" class="ghost close-btn" onclick={() => controller.closePopover()}>
      {t('ui.closeEsc')}
    </button>
  </header>

  {#if cards.length === 0}
    <div class="pop-empty">{t('ui.empty')}</div>
  {:else if popover.zone === 'attachments'}
    <div class="pop-grid">
      {#each attachments as att, i (att.card.copy ?? `${att.card.id}-${i}`)}
        {@const storedCount = att.stored?.length ?? 0}
        <div class="pop-card-item" class:is-locked={att.locked}>
          {#if att.locked}
            <span class="pop-locked-badge" aria-label={t('card.lockedAria')}>
              {t('card.lockedBadge')}
            </span>
          {/if}
          <Card
            cardId={att.card.id}
            faceDown={att.card.id == null}
            cryptBack={Boolean(att.card.crypt)}
            width={92}
            rim={rimForCopy(att.card.copy)}
            counters={(att.counters ?? 0) > 0 ? att.counters : null}
            vandal={att.vandal ?? null}
            contested={Boolean(att.contested)}
            nth={att.card.nth}
            onclick={att.card.copy != null
              ? (e) => {
                  e.stopPropagation()
                  controller.onBoardCopyClick(att.card.copy)
                }
              : undefined}
            onmouseenter={() => {
              controller.hovered = {
                cardId: att.card.id ?? null,
                inPlay: att,
                hoverSource: 'board',
              }
            }}
            onmouseleave={() => {
              controller.hovered = null
            }}
          />
          {#if storedCount > 0 && att.card.copy != null}
            <button
              type="button"
              class="pop-stored-badge"
              title={tp('card.storedTooltip', storedCount)}
              onclick={(e) => {
                e.stopPropagation()
                controller.openPopover(popover.seat, 'stored', undefined, att.card.copy ?? undefined)
              }}
            >
              {storedCount}
            </button>
          {/if}
        </div>
      {/each}
    </div>
  {:else}
    <div class="pop-grid">
      {#each cards as c, i (c.copy ?? `${c.id}-${i}`)}
        {@const canPlayAsh =
          popover.zone === 'ash_heap' && c.id != null && playableAsh.usable.has(c.id)}
        {@const canPlayStored =
          popover.zone === 'stored' &&
          popover.hostCopy != null &&
          c.id != null &&
          playableStored.usable.has(c.id)}
        <Card
          cardId={c.id}
          faceDown={c.id == null}
          cryptBack={Boolean(c.crypt)}
          width={92}
          rim={rimForZoneCard(c.id)}
          nth={c.nth}
          onclick={canPlayAsh && c.id != null
            ? (e) => {
                e.stopPropagation()
                controller.onNonHandPlaySelect(c.id!, { seat: popover.seat, zone: 'ash_heap' })
              }
            : canPlayStored && c.id != null && popover.hostCopy != null
              ? (e) => {
                  e.stopPropagation()
                  controller.onStoredCardSelect(c.id!, popover.hostCopy!)
                }
              : undefined}
          onmouseenter={() => {
            if (c.id != null) controller.hovered = { cardId: c.id }
          }}
          onmouseleave={() => {
            controller.hovered = null
          }}
        />
      {/each}
    </div>
  {/if}
</div>

<style>
  .zone-popover {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    z-index: 70;
    width: min(680px, 86%);
    max-height: 74%;
    display: flex;
    flex-direction: column;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.85);
  }

  .pop-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-subtle);
    font-weight: 700;
    color: var(--ink-primary);
  }

  .close-btn {
    padding: 2px 8px;
    font-size: 11px;
  }

  .pop-empty {
    padding: 28px;
    text-align: center;
    color: var(--ink-muted);
  }

  .pop-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 12px;
    overflow-y: auto;
    justify-content: flex-start;
  }

  .pop-card-item {
    position: relative;
    display: inline-flex;
  }

  .pop-card-item.is-locked > :global(.vtes-card) {
    filter: saturate(0.45) brightness(0.76);
  }

  .pop-locked-badge {
    position: absolute;
    top: 3px;
    left: 3px;
    z-index: 12;
    pointer-events: none;
    padding: 1px 4px;
    border-radius: 2px;
    background: rgba(10, 9, 10, 0.92);
    border: 1px solid var(--silver);
    color: var(--silver);
    font-size: 8px;
    font-weight: 800;
    letter-spacing: 0.07em;
    line-height: 1.15;
    white-space: nowrap;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
  }

  .pop-stored-badge {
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

  .pop-stored-badge:hover {
    border-color: var(--silver);
    background: var(--bg-elevated-hover);
  }
</style>
