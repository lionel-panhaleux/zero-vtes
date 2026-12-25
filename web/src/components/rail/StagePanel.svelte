<script lang="ts">
  import type { Allocation, TableView } from '@krcg/zvtes-client'
  import { getCachedCatalog } from '@krcg/vtes-card/core'
  import {
    allocationMinNonzeroHint,
    canIncrementAllocation,
    formatActionStep,
    formatAllocationSummary,
    formatCombatWindow,
    formatCompactOption,
    formatDecisionPrompt,
    formatDisciplineName,
    formatPrisciTally,
    formatReferendumTerms,
    formatStatBreakdown,
    formatVoteAllButtons,
    getBoardCardChoices,
    getCombatDirectChoices,
    getInfluenceSlotActions,
    getNonCardActionChoices,
    getStageChoices,
    hasContinueActionDecision,
    isAllocationValid,
    isNonHandPlayOption,
    maxAllocationForRecipient,
    optionDisciplineIcons,
    resolveActionDisciplines,
    resolveActionLabel,
    resolveActionTarget,
    resolveReferendumCardId,
  } from '../../lib/game/interaction'
  import { seatLetter, seatRelation } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import {
    formatActionStepTip,
    formatCombatWindowTip,
    formatRange,
    formatReferendumStep,
    formatReferendumStepTip,
    formatStrikeKind,
    localizedCardName,
    localizedMinionName,
    t,
    tp,
  } from '../../lib/i18n'
  import { SvgIcon } from '@krcg/vtes-card/svelte'
  import { CARD_ASSETS } from '../../lib/config'

  interface Props {
    view: TableView
    controller: GameController
  }

  let { view, controller }: Props = $props()

  let decision = $derived(controller.decision)
  let inter = $derived(controller.interaction)
  let viewerSeat = $derived(controller.joined?.seat ?? view.viewer ?? null)

  let allocAmounts = $state<number[]>([])
  let lastAllocDecision = $state<number | null>(null)

  $effect(() => {
    const dec = decision
    const alloc = dec?.allocation ?? null
    if (!alloc || !dec) {
      allocAmounts = []
      lastAllocDecision = null
      return
    }
    if (dec.decision !== lastAllocDecision) {
      allocAmounts = alloc.recipients.map(() => 0)
      lastAllocDecision = dec.decision
    }
  })

  let allocSpent = $derived(allocAmounts.reduce((a, b) => a + b, 0))
  let allocRemaining = $derived((decision?.allocation?.points ?? 0) - allocSpent)
  let allocValid = $derived(
    decision?.allocation ? isAllocationValid(decision.allocation, allocAmounts) : false,
  )
  let allocMinHint = $derived(
    decision?.allocation && !allocValid
      ? allocationMinNonzeroHint(decision.allocation, allocAmounts)
      : null,
  )

  function adjustAlloc(idx: number, delta: number, alloc: Allocation): void {
    const cur = allocAmounts[idx] ?? 0
    const maxVal =
      delta > 0
        ? maxAllocationForRecipient(alloc, allocAmounts, idx)
        : (alloc.recipients[idx]?.cap ?? alloc.points)
    const next = Math.max(0, Math.min(maxVal, cur + delta))
    if (next === cur) return
    const copy = [...allocAmounts]
    copy[idx] = next
    allocAmounts = copy
  }

  function recipientLabel(alloc: Allocation, idx: number): string {
    const r = alloc.recipients[idx]
    if (!r) return `#${idx + 1}`
    if (r.to.kind === 'seat') {
      const rel = seatRelation(view, r.to.seat, viewerSeat)
      const seat = seatLetter(r.to.seat)
      if (rel === 'self') return t('seat.withTag', { seat, tag: t('seat.you') })
      if (rel === 'prey') return t('seat.withTag', { seat, tag: t('seat.role.prey') })
      if (rel === 'predator') return t('seat.withTag', { seat, tag: t('seat.role.predShort') })
      return t('seat.label', { seat })
    }
    for (const s of view.seats) {
      for (const m of [...s.ready, ...s.torpor]) {
        if (m.card.copy === r.to.copy) return localizedMinionName(m)
      }
      for (const c of s.in_play) {
        if (c.card.copy === r.to.copy) return localizedCardName(c.card.id)
      }
    }
    return t('card.numbered', { n: r.to.copy })
  }

  let nameQuery = $state('')
  let librarySuggestions = $derived.by((): Array<[number, string]> => {
    const q = nameQuery.trim().toLowerCase()
    const serverList = controller.serverCards.filter(([id]) => id < 200000)
    const source: Array<[number, string, string]> =
      serverList.length > 0
        ? serverList.map(([id, enName]) => [id, localizedCardName(id, enName), enName])
        : (getCachedCatalog()?.library.map(
            (c) => [c.id, localizedCardName(c.id, c.printed_name), c.printed_name] as [number, string, string],
          ) ?? [])
    const filtered = q
      ? source.filter(
          ([, locName, enName]) =>
            locName.toLowerCase().includes(q) || enName.toLowerCase().includes(q),
        )
      : source
    return filtered.slice(0, 14).map(([id, locName]) => [id, locName])
  })

  function findMinionName(copy: number | null | undefined): string {
    if (copy == null) return ''
    for (const s of view.seats) {
      for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
        if (m.card.copy === copy) return localizedMinionName(m)
      }
    }
    return `#${copy}`
  }

  function findMinionCardId(copy: number | null | undefined): number | null {
    if (copy == null) return null
    for (const s of view.seats) {
      for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
        if (m.card.copy === copy) return m.card.id ?? null
      }
    }
    return null
  }

  let referendumCardId = $derived(resolveReferendumCardId(view))
  let actionTargetInfo = $derived(resolveActionTarget(view, viewerSeat))

  let combatStep = $derived(formatCombatWindow(decision?.window))
  let combatStepTip = $derived(formatCombatWindowTip(decision?.window))
  let combatDirectChoices = $derived(
    getCombatDirectChoices(decision, view, inter),
  )
  let referendumTerms = $derived(
    formatReferendumTerms(view.referendum, view, viewerSeat),
  )
  let prisciTally = $derived(formatPrisciTally(view.referendum))

  function recipientPolarity(alloc: Allocation, idx: number): { text: string; tone: 'loss' | 'gain' } | null {
    const eff = alloc.recipients[idx]?.effects?.[0]
    if (!eff) return null
    if (eff.kind === 'pool' && (eff.n ?? 0) < 0) return { text: t('alloc.polarity.poolLoss'), tone: 'loss' }
    if (eff.kind === 'pool' && (eff.n ?? 0) > 0) return { text: t('alloc.polarity.poolGain'), tone: 'gain' }
    if (eff.kind === 'burn') return { text: t('alloc.polarity.burn'), tone: 'loss' }
    return null
  }

  let stageChoices = $derived(getStageChoices(decision, view, inter))

  let guidanceHint = $derived.by((): string | null => {
    if (!decision) return null
    if (decision.allocation) return null
    if (controller.influenceSlot) {
      const inf = getInfluenceSlotActions(decision, controller.influenceSlot)
      if (inf?.influenceOut && !inf.transfer) return t('stage.influenceOut')
      return t('stage.transferBlood')
    }
    if (
      !inter.hasStage &&
      stageChoices.length === 0 &&
      combatDirectChoices.length === 0 &&
      (getBoardCardChoices(decision, view, inter).length > 0 ||
        getNonCardActionChoices(decision, view, inter).length > 0)
    ) {
      return null
    }
    return formatDecisionPrompt(decision, view, inter, viewerSeat)
  })
</script>

<section class="stage-panel">
  {#if view.action}
    {@const actionLabel = resolveActionLabel(view)}
    {@const actionDisciplines = resolveActionDisciplines(view)}
    {@const stealthTip = formatStatBreakdown(view.action.stealth_breakdown, view.action.stealth)}
    <div class="stage-block">
      <div class="block-head">
        <span class="block-tag">{t('stage.actionTag')}</span>
        <span class="block-meta">
          {seatLetter(view.action.seat)} · {actionLabel}
        </span>
      </div>
      <div class="action-line">
        <span class="actor-name">{findMinionName(view.action.acting)}</span>
        <div class="action-badges">
          {#each actionDisciplines as d}
            <span
              class="stat-badge stat-disc"
              class:stat-disc-sup={d.superior}
              title={t('discipline.titleWithLevel', {
                name: formatDisciplineName(d.discipline),
                level: d.superior ? t('discipline.superior') : t('discipline.inferior'),
              })}
            >
              <SvgIcon
                kind="disc"
                code={d.discipline}
                superior={d.superior}
                backed={true}
                size="13px"
                assets={CARD_ASSETS}
              />
              <span>{d.superior ? t('discipline.supShort') : t('discipline.infShort')}</span>
            </span>
          {/each}
          {#if view.action.bleed != null}
            {@const bleedTip = formatStatBreakdown(view.action.bleed_breakdown, view.action.bleed)}
            <span
              class="stat-badge stat-crimson"
              class:has-tip={Boolean(bleedTip)}
              title={bleedTip ?? undefined}
            >
              {t('tabletop.actionBleed', { n: view.action.bleed })}
            </span>
          {/if}
          {#if actionTargetInfo}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span
              class="stat-badge stat-target"
              class:stat-crimson={actionTargetInfo.alert}
              title={actionTargetInfo.inTorpor
                ? t('stage.targetInTorporTitle', { label: actionTargetInfo.label })
                : t('stage.targetTitle', { label: actionTargetInfo.label })}
              onmouseenter={() => {
                if (actionTargetInfo.cardId != null) {
                  controller.hovered = {
                    cardId: actionTargetInfo.cardId,
                    ...(actionTargetInfo.minion ? { minion: actionTargetInfo.minion } : {}),
                  }
                }
              }}
              onmouseleave={() => {
                if (actionTargetInfo.cardId != null) controller.hovered = null
              }}
            >
              → {actionTargetInfo.label}
            </span>
          {/if}
        </div>
      </div>
      <div class="meter-row">
        <span
          class="meter-chip"
          class:has-tip={Boolean(stealthTip)}
          title={stealthTip ?? undefined}
        >
          {t('stage.stealth')} <strong>{view.action.stealth}</strong>
        </span>
        {#if view.action.blocker != null}
          {@const interceptTip =
            view.action.intercept != null
              ? formatStatBreakdown(view.action.intercept_breakdown, view.action.intercept)
              : null}
          {@const stepTip = formatActionStepTip(view.action.step, false)}
          <span
            class="meter-chip meter-block has-tip"
            title={interceptTip ? `${interceptTip}\n${stepTip}` : stepTip}
          >
            {t('stage.intercept')} <strong>{view.action.intercept ?? 0}</strong> ({findMinionName(view.action.blocker)})
          </span>
        {:else}
          {@const continueOpen = hasContinueActionDecision(decision)}
          <span
            class="meter-chip has-tip"
            class:meter-muted={!continueOpen}
            class:meter-block={continueOpen}
            title={formatActionStepTip(view.action.step, continueOpen)}
          >
            {formatActionStep(view.action.step, decision)}
          </span>
        {/if}
      </div>
    </div>
  {/if}

  {#if view.combat}
    <div class="stage-block block-combat">
      <div class="block-head">
        <span class="block-tag tag-crimson">{t('stage.combatTag', { round: view.combat.round })}</span>
        <span
          class="combat-range"
          class:range-set={view.combat.range != null}
        >
          {view.combat.range
            ? t('stage.rangeSet', { range: formatRange(view.combat.range) })
            : t('stage.rangeUndetermined')}
        </span>
      </div>
      {#if combatStep || ((decision?.window === 'combat_press' || decision?.window === 'combat_end_of_round') && controller.combatPressState !== 'none')}
        <div class="combat-step-bar">
          {#if combatStep}
            <span class="combat-step-label">{t('stage.stepLabel')}</span>
            <span
              class="combat-step-val"
              class:has-tip={Boolean(combatStepTip)}
              title={combatStepTip ?? undefined}
            >
              {combatStep}
            </span>
          {/if}
          {#if decision?.window === 'combat_press' || decision?.window === 'combat_end_of_round'}
            {#if controller.combatPressState === 'continue'}
              <span class="press-pill press-continue">{t('stage.pressContinuing')}</span>
            {:else if controller.combatPressState === 'canceled'}
              <span class="press-pill press-canceled">{t('stage.pressCanceled')}</span>
            {/if}
          {/if}
        </div>
      {/if}
      {#each view.combat.sides as side, i}
        {@const strikeTip =
          side.strike?.n != null
            ? formatStatBreakdown(side.strike.breakdown, side.strike.n)
            : null}
        <div class="combat-side">
          <span class="side-name">{findMinionName(side.minion)}</span>
          <span class="side-meta">
            {#if side.maneuvers > 0}
              <span
                class="combat-chip"
                title={tp('unit.optionalManeuver', side.maneuvers)}
              >
                {t('stage.maneuverShort', { n: side.maneuvers })}
              </span>
            {/if}
            {#if side.presses > 0}
              <span
                class="combat-chip"
                title={tp('unit.optionalPress', side.presses)}
              >
                {t('stage.pressShort', { n: side.presses })}
              </span>
            {/if}
            <span
              class="side-detail"
              class:has-tip={Boolean(strikeTip)}
              title={strikeTip ?? undefined}
            >
              {#if side.strike}
                {formatStrikeKind(side.strike.kind)}{side.strike.n != null
                  ? ` ${side.strike.n}`
                  : ''}{side.strike.aggravated ? ` ${t('strike.aggTag')}` : ''}
              {:else if i === 0}
                {t('stage.sideActing')}
              {:else if view.action?.blocker === side.minion}
                {t('stage.sideBlocking')}
              {:else}
                {t('stage.sideDefending')}
              {/if}
            </span>
          </span>
        </div>
      {/each}
      {#if combatDirectChoices.length > 0}
        <div class="combat-actions">
          {#each combatDirectChoices as opt (opt.index)}
            {@const compact = formatCompactOption(opt, view, {
              decision,
              combatPressState: controller.combatPressState,
              includeCardName:
                opt.kind === 'use_ability' || opt.kind === 'gain_strength',
              includeTargetName:
                opt.kind === 'use_ability' && opt.target != null,
              preferApart: opt.kind === 'use_ability',
            })}
            {@const hoverCardId =
              opt.card?.id ??
              (opt.minion != null ? findMinionCardId(opt.minion) : null)}
            <button
              type="button"
              class="choice-btn combat-action-btn"
              class:tone-to-pool={compact.tone === 'to-pool'}
              class:tone-to-blood={compact.tone === 'to-blood'}
              onclick={() => controller.submitOption(opt)}
              onmouseenter={() => {
                if (hoverCardId != null) controller.hovered = { cardId: hoverCardId }
              }}
              onmouseleave={() => {
                if (hoverCardId != null) controller.hovered = null
              }}
            >
              <span class="choice-label">{compact.label}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  {#if view.referendum}
    <div class="stage-block">
      <div class="block-head">
        <span class="block-tag">{t('stage.referendumTag')}</span>
        <span
          class="block-meta has-tip"
          title={formatReferendumStepTip(view.referendum.step)}
        >
          {seatLetter(view.referendum.caller)} · {formatReferendumStep(view.referendum.step)}
        </span>
      </div>
      {#if referendumCardId != null}
        <div class="ref-card-name">
          {localizedCardName(referendumCardId)}
        </div>
      {/if}
      {#if referendumTerms.length > 0}
        <div class="ref-terms-row">
          <span class="ref-terms-label">{t('stage.termsLabel')}</span>
          <div class="ref-terms-chips">
            {#each referendumTerms as term}
              <span
                class="ref-term-chip"
                class:term-target={term.tone === 'target'}
                class:term-alloc={term.tone === 'alloc'}
                class:term-card={term.tone === 'card'}
                class:term-alert={term.alert}
              >
                {term.label}
              </span>
            {/each}
          </div>
        </div>
      {/if}
      <div class="tally-row">
        <span class="tally-for">{t('stage.tallyFor', { n: view.referendum.votes_for })}</span>
        <span class="tally-against">{t('stage.tallyAgainst', { n: view.referendum.votes_against })}</span>
      </div>
      {#if prisciTally}
        <div
          class="prisci-row"
          title={t('stage.prisciTitle')}
        >
          <span class="prisci-tag">{t('stage.prisciTag')}</span>
          <span class="prisci-counts">
            <span class="tally-for">{prisciTally.ballotsFor}</span>–<span class="tally-against">{prisciTally.ballotsAgainst}</span>
          </span>
          <span
            class="prisci-block"
            class:prisci-for={prisciTally.leader === 'for'}
            class:prisci-against={prisciTally.leader === 'against'}
          >
            {prisciTally.blockLabel}
          </span>
        </div>
      {/if}
      {#if decision?.votes}
        {@const voteAll = formatVoteAllButtons(decision.votes)}
        <div class="vote-all-row">
          <button
            type="button"
            class="primary vote-btn"
            disabled={!voteAll.canFavor}
            onclick={() => controller.voteAll(true)}
          >
            {voteAll.favorLabel}
          </button>
          <button
            type="button"
            class="danger vote-btn"
            disabled={!voteAll.canAgainst}
            onclick={() => controller.voteAll(false)}
          >
            {voteAll.againstLabel}
          </button>
        </div>
      {/if}
    </div>
  {/if}

  {#if decision?.allocation}
    {@const alloc = decision.allocation}
    {@const allocSummary = formatAllocationSummary(alloc, decision, viewerSeat)}
    <div class="stage-block">
      <div class="block-head">
        <span class="block-tag">{t('stage.allocateTag')}</span>
        <span class="block-meta">{t('stage.allocateLeft', { remaining: allocRemaining, total: alloc.points })}</span>
      </div>
      <div class="alloc-summary">{allocSummary}</div>
      <div class="alloc-list">
        {#each alloc.recipients as rec, idx}
          {@const pol = recipientPolarity(alloc, idx)}
          <div class="alloc-row">
            <span class="alloc-label">
              {recipientLabel(alloc, idx)}
              {#if pol}
                <span
                  class="alloc-pol"
                  class:pol-loss={pol.tone === 'loss'}
                  class:pol-gain={pol.tone === 'gain'}
                >
                  {pol.text}
                </span>
              {/if}
            </span>
            <div class="alloc-ctrls">
              <button
                type="button"
                class="step-btn"
                disabled={(allocAmounts[idx] ?? 0) <= 0}
                onclick={() => adjustAlloc(idx, -1, alloc)}
              >-</button>
              <span class="alloc-val">{allocAmounts[idx] ?? 0}</span>
              <button
                type="button"
                class="step-btn"
                disabled={!canIncrementAllocation(alloc, allocAmounts, idx)}
                onclick={() => adjustAlloc(idx, 1, alloc)}
              >+</button>
            </div>
          </div>
        {/each}
      </div>
      {#if allocMinHint}
        <div class="alloc-req">{allocMinHint}</div>
      {/if}
      <button
        type="button"
        class="primary full-btn"
        disabled={!allocValid}
        title={allocMinHint ?? undefined}
        onclick={() => controller.submitAllocation(allocAmounts)}
      >
        {t('stage.confirmAllocation')}
      </button>
    </div>
  {/if}

  {#if inter.step === 'name_card' && inter.nameCardOption}
    {@const nameOpt = inter.nameCardOption}
    <div class="stage-block">
      <div class="block-head">
        <span class="block-tag">{t('stage.nameCardTag')}</span>
      </div>
      <input
        type="text"
        class="name-input"
        placeholder={t('stage.nameCardPlaceholder')}
        bind:value={nameQuery}
      />
      <div class="name-results">
        {#each librarySuggestions as [id, name]}
          <button
            type="button"
            class="name-item"
            onclick={() => {
              nameQuery = ''
              controller.submitOption(nameOpt, id)
            }}
            onmouseenter={() => {
              controller.hovered = { cardId: id }
            }}
            onmouseleave={() => {
              controller.hovered = null
            }}
          >
            {name}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  {#if guidanceHint || stageChoices.length > 0}
    {@const nonHandStageTag =
      !guidanceHint &&
      stageChoices.length > 0 &&
      stageChoices.every((o) => isNonHandPlayOption(o))
        ? stageChoices.every((o) => o.zone?.zone === 'library')
          ? t('stage.playFromLibrary')
          : stageChoices.every((o) => o.zone?.zone === 'ash_heap')
            ? t('stage.playFromAsh')
            : t('stage.playFromZone')
        : null}
    <div class="stage-block">
      {#if guidanceHint}
        <div class="guidance-line">
          <span>{guidanceHint}</span>
          {#if inter.hasStage}
            <button type="button" class="ghost tiny-btn" onclick={() => controller.clearStage()}>
              {t('ui.cancel')}
            </button>
          {/if}
        </div>
      {:else if nonHandStageTag}
        <div class="block-head">
          <span class="block-tag">{nonHandStageTag}</span>
        </div>
      {/if}

      {#if stageChoices.length > 0}
        <div class="choice-list">
          {#each stageChoices as opt (opt.index)}
            {@const compact = formatCompactOption(opt, view, {
              decision,
              combatPressState: controller.combatPressState,
            })}
            {@const discIcons = optionDisciplineIcons(opt)}
            <button
              type="button"
              class="choice-btn"
              class:tone-to-pool={compact.tone === 'to-pool'}
              class:tone-to-blood={compact.tone === 'to-blood'}
              title={compact.label}
              onclick={() => controller.submitOption(opt)}
              onmouseenter={() => {
                const hoverId = opt.card?.id ?? findMinionCardId(opt.minion)
                if (hoverId != null) controller.hovered = { cardId: hoverId }
              }}
              onmouseleave={() => {
                controller.hovered = null
              }}
            >
              {#if discIcons.length > 0}
                <span class="choice-discs">
                  {#each discIcons as d}
                    <SvgIcon kind="disc" code={d.discipline} superior={d.superior} backed={true} size="13px" assets={CARD_ASSETS} />
                  {/each}
                </span>
              {/if}
              <span class="choice-label">{compact.label}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .stage-panel {
    display: flex;
    flex-direction: column;
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
  }

  .stage-block {
    padding: 7px 9px;
    border-top: 1px solid var(--border-subtle);
    background: rgba(33, 30, 32, 0.42);
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .stage-block.block-combat {
    background: rgba(168, 28, 40, 0.14);
  }

  .block-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 10px;
    letter-spacing: 0.06em;
  }

  .block-tag {
    font-weight: 700;
    color: var(--silver);
  }

  .block-tag.tag-crimson {
    color: var(--crimson-bright);
  }

  .block-meta {
    color: var(--ink-secondary);
    text-transform: uppercase;
  }

  .action-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 4px 6px;
  }

  .action-badges {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
    max-width: 100%;
  }

  .actor-name {
    font-weight: 700;
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .stat-badge {
    font-size: 11px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 3px;
  }

  .stat-disc {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 5px;
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.04em;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-secondary);
  }

  .stat-disc.stat-disc-sup {
    background: rgba(248, 223, 166, 0.16);
    border-color: rgba(248, 223, 166, 0.72);
    color: var(--rim-staged);
  }

  .stat-target {
    background: rgba(240, 138, 75, 0.24);
    border: 1px solid rgba(240, 138, 75, 0.72);
    color: #ffe2cc;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .stat-crimson {
    background: var(--crimson);
    border-color: var(--crimson-bright);
    color: #fff;
  }

  .meter-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    font-size: 11px;
  }

  .meter-chip {
    padding: 1px 6px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
  }

  .meter-block {
    border-color: var(--rim-candidate);
  }

  .meter-muted {
    color: var(--ink-muted);
    border-color: var(--border-subtle);
  }

  .combat-range {
    font-size: 10px;
    font-weight: 700;
    color: var(--ink-muted);
    padding: 1px 5px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }

  .combat-range.range-set {
    color: var(--ink-primary);
    border-color: var(--border-strong);
  }

  .combat-step-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 3px 6px;
    border-radius: 3px;
    background: rgba(168, 28, 40, 0.22);
    border: 1px solid rgba(207, 42, 56, 0.55);
  }

  .combat-step-label {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-secondary);
  }

  .combat-step-val {
    font-size: 11px;
    font-weight: 800;
    color: #fff;
  }

  .press-pill {
    font-size: 9.5px;
    font-weight: 800;
    padding: 1px 5px;
    border-radius: 3px;
    white-space: nowrap;
  }

  .press-continue {
    background: rgba(45, 130, 110, 0.36);
    border: 1px solid rgba(112, 214, 180, 0.78);
    color: #d9fff0;
  }

  .press-canceled {
    background: rgba(168, 28, 40, 0.7);
    border: 1px solid var(--crimson-bright);
    color: #fff;
  }

  .combat-side {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    gap: 6px;
  }

  .side-meta {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .combat-chip {
    font-size: 9.5px;
    font-weight: 800;
    padding: 0 4px;
    border-radius: 3px;
    background: rgba(55, 102, 125, 0.35);
    border: 1px solid var(--accent-border);
    color: #e6f5fc;
  }

  .combat-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 2px;
  }

  .combat-action-btn {
    flex: 1 1 auto;
    justify-content: center;
    padding: 4px 7px;
    font-size: 11px;
    font-weight: 700;
  }

  .side-name {
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .side-detail {
    color: var(--ink-secondary);
    flex-shrink: 0;
  }

  .ref-card-name {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--ink-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ref-terms-row {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 3px 6px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
  }

  .ref-terms-label {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-muted);
    padding-top: 2px;
    flex-shrink: 0;
  }

  .ref-terms-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
  }

  .ref-term-chip {
    font-size: 10.5px;
    font-weight: 700;
    padding: 0 5px;
    border-radius: 3px;
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .ref-term-chip.term-target {
    background: rgba(205, 102, 36, 0.28);
    border-color: rgba(240, 148, 86, 0.85);
    color: #ffe8d6;
  }

  .ref-term-chip.term-alloc {
    background: rgba(34, 128, 92, 0.3);
    border-color: rgba(102, 206, 162, 0.82);
    color: #dcfff0;
  }

  .ref-term-chip.term-card {
    background: rgba(124, 96, 178, 0.3);
    border-color: rgba(182, 154, 232, 0.78);
    color: #f0e8ff;
  }

  .ref-term-chip.term-alert {
    background: rgba(168, 28, 40, 0.88);
    border-color: var(--crimson-bright);
    color: #fff;
  }

  .tally-row {
    display: flex;
    justify-content: space-between;
    font-weight: 700;
    font-size: 12px;
  }

  .tally-for {
    color: var(--silver);
  }

  .tally-against {
    color: var(--crimson-bright);
  }

  .prisci-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 2px 6px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 10.5px;
    font-weight: 700;
  }

  .prisci-tag {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: var(--ink-muted);
  }

  .prisci-counts {
    font-variant-numeric: tabular-nums;
    color: var(--ink-secondary);
  }

  .prisci-block {
    font-size: 10px;
    font-weight: 800;
    padding: 0 4px;
    border-radius: 3px;
    color: var(--ink-muted);
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
  }

  .prisci-block.prisci-for {
    color: #e6f5fc;
    background: rgba(55, 102, 125, 0.4);
    border-color: var(--accent-border);
  }

  .prisci-block.prisci-against {
    color: #fff;
    background: rgba(168, 28, 40, 0.72);
    border-color: var(--crimson-bright);
  }

  .vote-all-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 5px;
  }

  .vote-btn {
    padding: 4px 6px;
    font-size: 11px;
    line-height: 1.2;
  }

  .alloc-summary {
    font-size: 11px;
    font-weight: 600;
    color: var(--silver);
  }

  .alloc-req {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--rim-candidate);
  }

  .alloc-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .alloc-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
    gap: 6px;
  }

  .alloc-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  .alloc-pol {
    font-size: 9.5px;
    font-weight: 800;
    padding: 0 4px;
    border-radius: 3px;
    flex-shrink: 0;
  }

  .alloc-pol.pol-loss {
    background: rgba(168, 28, 40, 0.34);
    border: 1px solid rgba(207, 42, 56, 0.72);
    color: #ffdce0;
  }

  .alloc-pol.pol-gain {
    background: rgba(34, 128, 92, 0.34);
    border: 1px solid rgba(102, 206, 162, 0.78);
    color: #dcfff0;
  }

  .alloc-ctrls {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .step-btn {
    width: 22px;
    height: 22px;
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .alloc-val {
    min-width: 18px;
    text-align: center;
    font-weight: 700;
  }

  .full-btn {
    width: 100%;
    padding: 5px;
    font-size: 12px;
  }

  .name-input {
    width: 100%;
    padding: 5px 7px;
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    font-size: 12px;
  }

  .name-results {
    max-height: 130px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .name-item {
    text-align: left;
    padding: 4px 6px;
    font-size: 11px;
    background: var(--bg-rail);
    border-color: var(--border-subtle);
  }

  .name-item:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .guidance-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 11px;
    color: var(--silver);
    font-weight: 600;
  }

  .tiny-btn {
    padding: 1px 6px;
    font-size: 10px;
  }

  .choice-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-height: 150px;
    overflow-y: auto;
  }

  .choice-btn {
    display: flex;
    align-items: center;
    gap: 5px;
    text-align: left;
    padding: 4px 7px;
    font-size: 11px;
    background: var(--bg-elevated);
    border-color: var(--border-strong);
  }

  .choice-btn:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .choice-btn.tone-to-blood {
    background: rgba(55, 102, 125, 0.34);
    border-color: var(--accent-border);
    color: #eef6fa;
    font-weight: 700;
  }

  .choice-btn.tone-to-blood:hover {
    background: var(--accent-bg);
    color: #fff;
  }

  .choice-btn.tone-to-pool {
    background: rgba(168, 28, 40, 0.28);
    border-color: var(--crimson);
    color: #f8dfe1;
    font-weight: 700;
  }

  .choice-btn.tone-to-pool:hover {
    background: rgba(207, 42, 56, 0.44);
    border-color: var(--crimson-bright);
    color: #fff;
  }

  .choice-discs {
    display: inline-flex;
    gap: 2px;
    flex-shrink: 0;
  }

  .choice-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .has-tip {
    cursor: help;
  }
</style>
