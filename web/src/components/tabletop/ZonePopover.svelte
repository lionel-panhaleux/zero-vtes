<script lang="ts">
  import type { Card as WireCard, TableView } from '@krcg/zvtes-client'
  import { seatLetter } from '../../lib/game/seating'
  import type { GameController, ZonePopoverState } from '../../lib/game/session.svelte'
  import { formatZone, localizedMinionName, t } from '../../lib/i18n'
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
        return (targetMinion?.cards ?? []).map((c) => c.card)
    }
  })

  let title = $derived.by(() => {
    if (popover.zone === 'attachments') {
      return t('popover.attachmentsTitle', {
        name: targetMinion ? localizedMinionName(targetMinion) : t('card.minion'),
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

  function rimForCopy(
    copy: number | null | undefined,
  ): 'none' | 'low-impact' | 'usable' | 'staged' | 'candidate' {
    if (popover.zone !== 'attachments' || copy == null) return 'none'
    if (inter.stagedCopy === copy) return 'staged'
    if (inter.candidateCopies.has(copy)) return 'candidate'
    if (inter.step === 'none' && inter.usableCopies.has(copy)) {
      return inter.lowImpactCopies.has(copy) ? 'low-impact' : 'usable'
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
  {:else}
    <div class="pop-grid">
      {#each cards as c, i (c.copy ?? `${c.id}-${i}`)}
        <Card
          cardId={c.id}
          faceDown={c.id == null}
          cryptBack={Boolean(c.crypt)}
          width={92}
          rim={rimForCopy(c.copy)}
          nth={c.nth}
          onclick={popover.zone === 'attachments' && c.copy != null
            ? (e) => {
                e.stopPropagation()
                controller.onBoardCopyClick(c.copy)
              }
            : undefined}
          onmouseenter={() => {
            if (popover.zone === 'attachments') {
              const att = targetMinion?.cards[i] ?? null
              if (att) {
                controller.hovered = { cardId: att.card.id ?? null, inPlay: att, hoverSource: 'board' }
                return
              }
            }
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
</style>
