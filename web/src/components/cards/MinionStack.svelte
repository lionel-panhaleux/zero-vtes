<script lang="ts">
  import type { InPlayView, MinionView } from '@krcg/zvtes-client'
  import type { CardRim } from '../../lib/game/interaction'
  import { ATTACHMENT_STEP_PX, MAX_VISIBLE_ATTACHMENTS } from '../../lib/game/layout'
  import { localizedCardName, localizedMinionName, t, tp } from '../../lib/i18n'
  import Card from './Card.svelte'
  import CardSlot from './CardSlot.svelte'

  interface Props {
    minion: MinionView
    cardWidth: number
    rim: CardRim
    rimForCopy: (copy: number | null | undefined) => CardRim
    isActing: boolean
    isBlocker: boolean
    isActionTarget?: boolean
    inCombat: boolean
    onMinionClick: (minion: MinionView, ev: MouseEvent) => void
    onAttachmentClick: (att: InPlayView, ev: MouseEvent) => void
    onMoreAttachmentsClick: (ev: MouseEvent) => void
    onStoredClick?: (hostCopy: number, ev: MouseEvent) => void
    onHoverMinion: (minion: MinionView | null) => void
    onHoverAttachment: (att: InPlayView | null) => void
    ondragover?: (ev: DragEvent) => void
    ondrop?: (ev: DragEvent) => void
  }

  let {
    minion,
    cardWidth,
    rim,
    rimForCopy,
    isActing,
    isBlocker,
    isActionTarget = false,
    inCombat,
    onMinionClick,
    onAttachmentClick,
    onMoreAttachmentsClick,
    onStoredClick,
    onHoverMinion,
    onHoverAttachment,
    ondragover,
    ondrop,
  }: Props = $props()

  let stackEl = $state<HTMLDivElement | null>(null)
  let raisedAttIdx = $state<number | null>(null)
  let lastHoveredKey = $state<string | null>(null)

  let cardHeight = $derived(Math.round((cardWidth * 7) / 5))
  let visibleAtts = $derived(minion.cards.slice(0, MAX_VISIBLE_ATTACHMENTS))
  let hiddenAtts = $derived(minion.cards.slice(MAX_VISIBLE_ATTACHMENTS))
  let attCount = $derived(visibleAtts.length)
  let attOffsetY = $derived(attCount * ATTACHMENT_STEP_PX)
  let totalHeight = $derived(cardHeight + attOffsetY)
  let cardLeftPx = $derived(Math.round((cardHeight - cardWidth) / 2))

  let hiddenRim = $derived.by(
    (): 'none' | 'low-impact' | 'usable' | 'staged' | 'candidate' | 'target' => {
      let best: 'none' | 'low-impact' | 'usable' | 'staged' | 'candidate' | 'target' = 'none'
      for (const att of hiddenAtts) {
        const r = rimForCopy(att.card.copy)
        if (r === 'staged') return 'staged'
        if (r === 'candidate') best = 'candidate'
        else if (r === 'usable' && (best === 'none' || best === 'low-impact' || best === 'target')) {
          best = 'usable'
        } else if (r === 'target' && (best === 'none' || best === 'low-impact')) {
          best = 'target'
        } else if (r === 'low-impact' && best === 'none') {
          best = 'low-impact'
        }
      }
      return best
    },
  )

  function handlePointerMove(ev: PointerEvent): void {
    if (!stackEl) return
    const rect = stackEl.getBoundingClientRect()
    const x = ev.clientX - rect.left
    const y = ev.clientY - rect.top
    if (attCount > 0 && y >= 0 && y < attOffsetY) {
      const idx = Math.max(0, Math.min(attCount - 1, Math.floor(y / ATTACHMENT_STEP_PX)))
      raisedAttIdx = idx
      const att = visibleAtts[idx]!
      const k = `att-${att.card.copy ?? idx}`
      if (lastHoveredKey !== k) {
        lastHoveredKey = k
        onHoverAttachment(att)
      }
      return
    }
    // Keep a raised attachment clickable across its upper body; drop once
    // moving onto a locked wing or into the minion's lower half.
    if (
      raisedAttIdx != null &&
      raisedAttIdx < attCount &&
      x >= cardLeftPx &&
      x <= cardLeftPx + cardWidth &&
      y < attOffsetY + Math.round(cardHeight * 0.55)
    ) {
      return
    }
    raisedAttIdx = null
    const k = `m-${minion.card.copy ?? minion.name}`
    if (lastHoveredKey !== k) {
      lastHoveredKey = k
      onHoverMinion(minion)
    }
  }

  function handlePointerLeave(): void {
    raisedAttIdx = null
    lastHoveredKey = null
    onHoverMinion(null)
  }
  let displayName = $derived(localizedMinionName(minion))
</script>

<div
  class="minion-stack"
  class:is-acting={isActing}
  class:is-blocker={isBlocker}
  class:in-combat={inCombat}
  role="group"
  aria-label={displayName}
  bind:this={stackEl}
  style:width={`${cardHeight}px`}
  style:height={`${totalHeight}px`}
  onpointermove={handlePointerMove}
  onpointerleave={handlePointerLeave}
>
  {#each visibleAtts as att, idx (att.card.copy ?? `${att.card.id}-${idx}`)}
    {@const attName = localizedCardName(att.card.id, t('card.attachment'))}
    {@const attRim = rimForCopy(att.card.copy)}
    <div
      class="att-card-layer"
      class:att-locked={att.locked}
      class:att-has-counters={(att.counters ?? 0) > 0}
      style:left={`${cardLeftPx}px`}
      style:top={`${idx * ATTACHMENT_STEP_PX}px`}
      style:z-index={raisedAttIdx === idx ? 40 : idx + 1}
      title={att.locked ? t('card.attachmentLockedTooltip', { name: attName }) : attName}
    >
      {#if att.locked}
        <span class="att-locked-badge" aria-label={t('card.lockedAria')}>{t('card.lockedBadge')}</span>
      {/if}
      <Card
        cardId={att.card.id}
        width={cardWidth}
        rim={attRim}
        counters={(att.counters ?? 0) > 0 ? att.counters : null}
        vandal={att.vandal ?? null}
        contested={Boolean(att.contested)}
        nth={att.card.nth ?? null}
        onclick={(e) => onAttachmentClick(att, e)}
      />
      {#if (att.stored?.length ?? 0) > 0 && att.card.copy != null && onStoredClick}
        <button
          type="button"
          class="stored-count-badge"
          title={tp('card.storedTooltip', att.stored!.length)}
          onclick={(e) => {
            e.stopPropagation()
            onStoredClick(att.card.copy!, e)
          }}
        >
          {att.stored!.length}
        </button>
      {/if}
    </div>
  {/each}

  {#if hiddenAtts.length > 0}
    <button
      type="button"
      class="att-overflow-badge"
      class:rim-usable={hiddenRim === 'usable'}
      class:rim-low-impact={hiddenRim === 'low-impact'}
      class:rim-staged={hiddenRim === 'staged'}
      class:rim-candidate={hiddenRim === 'candidate'}
      class:rim-target={hiddenRim === 'target'}
      title={t('card.inspectAttachments', { count: minion.cards.length, name: displayName })}
      onclick={(e) => {
        e.stopPropagation()
        onMoreAttachmentsClick(e)
      }}
    >
      +{hiddenAtts.length}
    </button>
  {/if}

  <div
    class="minion-front-layer"
    style:top={`${attOffsetY}px`}
    style:z-index={attCount + 2}
  >
    {#if inCombat}
      <span class="role-badge badge-combat">{t('badge.combat')}</span>
    {:else if isActing}
      <span class="role-badge badge-acting">{t('badge.acting')}</span>
    {:else if isBlocker}
      <span class="role-badge badge-blocking">{t('badge.blocking')}</span>
    {:else if isActionTarget}
      <span class="role-badge badge-target">{t('badge.target')}</span>
    {/if}
    <CardSlot {cardWidth} locked={minion.locked}>
      <Card
        cardId={minion.card.id}
        width={cardWidth}
        {rim}
        blood={minion.blood}
        capacity={minion.capacity}
        contested={Boolean(minion.contested)}
        minionKind={minion.kind}
        sect={minion.sect ?? null}
        title={minion.title}
        traits={minion.traits}
        disciplines={minion.disciplines ?? null}
        markers={minion.markers}
        numbered={minion.card.numbered}
        nth={minion.card.nth}
        onclick={(e) => onMinionClick(minion, e)}
        {ondragover}
        {ondrop}
      />
    </CardSlot>
    {#if (minion.stored?.length ?? 0) > 0 && minion.card.copy != null && onStoredClick}
      <button
        type="button"
        class="stored-count-badge"
        title={tp('card.storedTooltip', minion.stored!.length)}
        onclick={(e) => {
          e.stopPropagation()
          onStoredClick(minion.card.copy!, e)
        }}
      >
        {minion.stored!.length}
      </button>
    {/if}
  </div>
</div>

<style>
  .minion-stack {
    position: relative;
    flex-shrink: 0;
  }

  .minion-stack.is-acting {
    filter: drop-shadow(0 0 7px rgba(220, 226, 232, 0.65));
  }

  .minion-stack.is-blocker {
    filter: drop-shadow(0 0 8px rgba(232, 69, 85, 0.92));
  }

  .minion-stack.in-combat {
    filter: drop-shadow(0 0 7px rgba(207, 42, 56, 0.78));
  }

  .att-card-layer {
    position: absolute;
    transform-origin: center center;
    transition: transform 140ms ease, top 140ms ease;
  }

  .att-card-layer.att-locked {
    transform: translateX(6px) rotate(10deg);
  }

  .att-card-layer.att-locked > :global(.vtes-card) {
    filter: saturate(0.45) brightness(0.76);
  }

  .att-card-layer :global(.live-counters) {
    top: 1px;
    right: 3px;
    z-index: 11;
    min-width: 15px;
    height: 12px;
    padding: 0 3px;
    font-size: 9.5px;
    border-width: 1px;
  }

  .att-card-layer.att-has-counters .att-locked-badge {
    right: 22px;
  }

  .att-locked-badge {
    position: absolute;
    top: 1px;
    right: 3px;
    z-index: 12;
    pointer-events: none;
    padding: 1px 4px;
    border-radius: 2px;
    background: rgba(10, 9, 10, 0.92);
    border: 1px solid var(--silver);
    color: var(--silver);
    font-size: 7.5px;
    font-weight: 800;
    letter-spacing: 0.07em;
    line-height: 1.15;
    white-space: nowrap;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
  }

  .minion-front-layer {
    position: absolute;
    left: 0;
  }

  .role-badge {
    position: absolute;
    top: -6px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 35;
    pointer-events: none;
    padding: 1px 5px;
    border-radius: 2px;
    font-size: 8.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    line-height: 1.25;
    white-space: nowrap;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.85);
  }

  .badge-acting {
    background: var(--silver);
    color: #0a090a;
    border: 1px solid #ffffff;
  }

  .badge-blocking,
  .badge-combat {
    background: var(--crimson);
    color: #ffffff;
    border: 1px solid #f4a3aa;
  }

  .badge-target {
    background: var(--rim-candidate);
    color: #14100b;
    border: 1px solid #ffe4a3;
  }

  .att-overflow-badge {
    position: absolute;
    top: 1px;
    right: 2px;
    z-index: 45;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--accent-bg);
    border: 1.5px solid var(--accent-border);
    color: #ffffff;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 11px;
    line-height: 1.25;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.85);
  }

  .att-overflow-badge:hover {
    background: var(--accent-bg-hover);
  }

  .stored-count-badge {
    position: absolute;
    bottom: 4px;
    left: 4px;
    z-index: 38;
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

  .att-card-layer .stored-count-badge {
    top: 1px;
    left: 3px;
    bottom: auto;
    min-width: 15px;
    height: 12px;
    padding: 0 3px;
    font-size: 9px;
  }
</style>
