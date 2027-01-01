<script lang="ts">
  import type { TableView } from '@krcg/zvtes-client'
  import { getCard } from '@krcg/vtes-card/core'
  import {
    findLimboCards,
    formatCompactOption,
    formatDecisionPrompt,
    formatDisciplineName,
    formatPlayedTerms,
    formatReferendumTerms,
    getBoardCardChoices,
    getInfluenceSlotActions,
    getMandatoryPromptCue,
    getNonCardActionChoices,
    getResolvingCard,
    optionDisciplineIcons,
    resolveActionTarget,
    resolvePlayTarget,
    resolveReferendumCardId,
    resolveTabletopAction,
    type ActionPlayedCard,
  } from '../../lib/game/interaction'
  import { computeBoardLayout } from '../../lib/game/layout'
  import { computeTableSeating, seatLetter } from '../../lib/game/seating'
  import type { GameController } from '../../lib/game/session.svelte'
  import { localizedCardName, t } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'
  import { SvgIcon } from '@krcg/vtes-card/svelte'
  import { CARD_ASSETS } from '../../lib/config'
  import GameOverOverlay from './GameOverOverlay.svelte'
  import HandDock from './HandDock.svelte'
  import RulesGuideCard from '../tutorial/RulesGuideCard.svelte'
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
    if (neededToOut != null && neededToOut > 1) {
      const bulk = Math.min(maxAdd, neededToOut)
      if (bulk > 1) addSteps.push(bulk)
    }
    return {
      slotRef,
      name:
        unc.card.id != null
          ? localizedCardName(unc.card.id, t('tabletop.influenceSlot', { n: slotRef.slot + 1 }))
          : t('tabletop.influenceSlot', { n: slotRef.slot + 1 }),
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

  let activeHold = $derived(
    controller.paceBeat?.relevant && controller.paceBeat.featured
      ? {
          id: controller.paceBeat.id,
          durationMs: controller.paceBeat.durationMs,
          featured: controller.paceBeat.featured,
        }
      : null,
  )

  let resolvingCard = $derived.by(() => {
    const base = getResolvingCard(controller.decision, view, inter)
    if (!base) return null
    const isAsPlayed =
      controller.decision?.window === 'card_as_played' && controller.decision.play != null
    const isLimboCard = base.seat != null
    const a = view.action
    const targetInfo = isAsPlayed
      ? resolvePlayTarget(controller.decision!.play, view, viewerSeat)
      : isLimboCard
        ? null
        : resolveActionTarget(view, viewerSeat)
    const targetLabel = targetInfo?.shortLabel ?? null
    const isTargetingViewer = targetInfo?.alert ?? false
    const seatNote = isLimboCard
      ? targetLabel != null
        ? `${seatLetter(base.seat!)} → ${targetLabel}`
        : seatLetter(base.seat!)
      : a != null
        ? targetLabel != null
          ? `${seatLetter(a.seat)} → ${targetLabel}`
          : seatLetter(a.seat)
        : view.referendum != null
          ? seatLetter(view.referendum.caller)
          : null
    return {
      ...base,
      disciplines: base.disciplines ?? [],
      name: localizedCardName(base.id),
      seatNote,
      isTargetingViewer,
    }
  })

  let nonCardAction = $derived.by(() => {
    if (resolvingCard) return null
    const act = resolveTabletopAction(view, viewerSeat, controller.decision)
    if (!act) return null
    const seatNote = act.targetShortLabel
      ? `${seatLetter(act.seat)} → ${act.targetShortLabel}`
      : seatLetter(act.seat)
    return { ...act, seatNote }
  })

  let trayCards = $derived.by((): ActionPlayedCard[] => {
    const out: ActionPlayedCard[] = [...controller.actionCards]
    let synthKey = -1_000_000
    for (const c of findLimboCards(view)) {
      if (
        resolvingCard &&
        resolvingCard.id === c.id &&
        (resolvingCard.seat == null || resolvingCard.seat === c.seat)
      ) {
        continue
      }
      if (out.some((p) => p.cardId === c.id && p.seat === c.seat && !p.canceled)) {
        continue
      }
      out.push({ key: synthKey--, cardId: c.id, seat: c.seat })
    }
    return out
  })

  let resolvingCardChoices = $derived(
    getBoardCardChoices(controller.decision, view, inter),
  )

  let nonCardActionChoices = $derived(
    getNonCardActionChoices(controller.decision, view, inter),
  )

  let nonCardActionPrompt = $derived.by((): string | null => {
    if (!nonCardAction || nonCardActionChoices.length === 0) return null
    return formatDecisionPrompt(controller.decision, view, inter, viewerSeat)
  })

  let resolvingTerms = $derived(
    controller.decision?.window === 'card_as_played' && controller.decision.play != null
      ? formatPlayedTerms(controller.decision.play, view, viewerSeat)
      : view.referendum != null &&
          (resolvingCard?.tag === t('resolving.tag.vote') ||
            resolvingCard?.id === resolveReferendumCardId(view))
        ? formatReferendumTerms(view.referendum, view, viewerSeat)
        : [],
  )

  let resolvingPrompt = $derived.by((): string | null => {
    if (!resolvingCard) return null
    if (controller.decision?.allocation) return null
    const text = formatDecisionPrompt(controller.decision, view, inter, viewerSeat)
    if (!text || text === resolvingCard.name) return null
    if (
      resolvingCardChoices.length > 0 ||
      controller.decision?.about?.detail != null ||
      controller.decision?.purpose != null
    ) {
      return text
    }
    return null
  })

  let mandatoryCue = $derived(
    !controller.over && inter.step !== 'search'
      ? getMandatoryPromptCue(controller.decision, view, inter, viewerSeat)
      : null,
  )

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
        {t('ui.dismiss')}
      </button>
    </div>
  {/if}

  <div class="table-lane lane-top" data-tour="tt-seating">
    {#each seating.topSeats as seat (seat.seat)}
      {@const sLayout = layout.seats.get(seat.seat) ?? {
        seat: seat.seat,
        flexWeight: 1,
        minWidth: 0,
        shinglePermanents: false,
        permanentStacks: [],
        minionRows: 1 as const,
      }}
      <SeatArea
        {seat}
        lane="top"
        isSelf={seat.seat === seating.selfSeat}
        isActive={view.active === seat.seat}
        compactStrip={seating.topSeats.length >= 3}
        cardWidth={layout.cardWidth}
        seatLayout={sLayout}
        {controller}
      />
    {/each}
  </div>

  <div class="center-seam">
    {#if mandatoryCue}
      <div
        class="mandatory-cue"
        class:has-card={mandatoryCue.cardId != null}
        role="status"
        aria-live="polite"
        onmouseenter={() => {
          if (mandatoryCue.cardId != null) {
            controller.hovered = { cardId: mandatoryCue.cardId }
          }
        }}
        onmouseleave={() => {
          if (mandatoryCue.cardId != null) controller.hovered = null
        }}
      >
        <span class="mandatory-cue-badge">{mandatoryCue.badge}</span>
        {#if mandatoryCue.sourceName}
          <span class="mandatory-cue-source">{mandatoryCue.sourceName}</span>
          <span class="mandatory-cue-sep" aria-hidden="true">·</span>
        {/if}
        <span class="mandatory-cue-text">{mandatoryCue.text}</span>
      </div>
    {/if}
  </div>

  {#if activeHold || resolvingCard || nonCardAction || trayCards.length > 0}
    <div
      class="resolving-card-stage"
      aria-label={activeHold
        ? `${activeHold.featured.tag}: ${activeHold.featured.caption}`
        : resolvingCard
          ? `${resolvingCard.tag}: ${resolvingCard.name}`
          : nonCardAction
            ? t('tabletop.actionAria', { label: nonCardAction.label })
            : t('tabletop.playedCardsAria')}
    >
      {#if !activeHold && trayCards.length > 0}
        <div class="action-played-tray">
          {#each trayCards as played (played.key)}
            <div class="played-mini-shell" class:is-canceled={played.canceled}>
              <span class="played-mini-seat">{seatLetter(played.seat)}</span>
              {#if played.disciplines && played.disciplines.length > 0}
                <span class="played-mini-discs">
                  {#each played.disciplines as d}
                    <span
                      class="played-mini-disc"
                      title={t('discipline.titleWithLevel', { name: formatDisciplineName(d.discipline), level: d.superior ? t('discipline.superior') : t('discipline.inferior') })}
                    >
                      <SvgIcon
                        kind="disc"
                        code={d.discipline}
                        superior={d.superior}
                        backed={true}
                        size="12px"
                        assets={CARD_ASSETS}
                      />
                    </span>
                  {/each}
                </span>
              {/if}
              {#if played.canceled}
                <span class="played-canceled-tag">{t('tabletop.canceledBadge')}</span>
              {/if}
              <Card
                cardId={played.cardId}
                width={74}
                dimmed={Boolean(played.canceled)}
                onmouseenter={() => {
                  controller.hovered = { cardId: played.cardId }
                }}
                onmouseleave={() => {
                  controller.hovered = null
                }}
              />
            </div>
          {/each}
        </div>
      {/if}
      {#if activeHold}
        {@const feat = activeHold.featured}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="resolving-card-shell pace-hold-shell"
          class:is-paused={controller.pacePaused}
          onclick={(e) => e.stopPropagation()}
          onmouseenter={() => {
            controller.pausePacing('hold')
            if (feat.cardId != null) controller.hovered = { cardId: feat.cardId }
          }}
          onmouseleave={() => {
            controller.hovered = null
            controller.resumePacing('hold')
          }}
        >
          <div class="resolving-head">
            <span
              class="resolving-tag"
              class:tag-alert={Boolean(feat.canceled || feat.alert)}
            >
              {feat.tag}
            </span>
            {#if feat.seat != null}
              <span class="resolving-seat">{seatLetter(feat.seat)}</span>
            {/if}
          </div>
          {#if feat.disciplines && feat.disciplines.length > 0}
            <div class="resolving-disc-row">
              {#each feat.disciplines as d}
                <span
                  class="resolving-disc-badge"
                  class:disc-sup={d.superior}
                  title={t('discipline.titleWithLevel', { name: formatDisciplineName(d.discipline), level: d.superior ? t('discipline.superior') : t('discipline.inferior') })}
                >
                  <SvgIcon
                    kind="disc"
                    code={d.discipline}
                    superior={d.superior}
                    backed={true}
                    size="14px"
                    assets={CARD_ASSETS}
                  />
                  <span>{d.superior ? t('discipline.supShort') : t('discipline.infShort')}</span>
                </span>
              {/each}
            </div>
          {/if}
          {#if feat.cardId != null}
            <Card
              cardId={feat.cardId}
              width={98}
              rim="staged"
              dimmed={Boolean(feat.canceled)}
            />
          {/if}
          <div class="pace-hold-caption">{feat.caption}</div>
          {#key activeHold.id}
            <div class="pace-progress-track">
              <div
                class="pace-progress-bar"
                class:is-paused={controller.pacePaused}
                style:animation-duration={`${activeHold.durationMs}ms`}
              ></div>
            </div>
          {/key}
        </div>
      {:else if resolvingCard}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="resolving-card-shell" onclick={(e) => e.stopPropagation()}>
        <div class="resolving-head">
          <span class="resolving-tag">{resolvingCard.tag}</span>
          {#if resolvingCard.seatNote}
            <span class="resolving-seat" class:seat-alert={resolvingCard.isTargetingViewer}>
              {resolvingCard.seatNote}
            </span>
          {/if}
        </div>
        {#if resolvingCard.disciplines.length > 0}
          <div class="resolving-disc-row">
            {#each resolvingCard.disciplines as d}
                <span
                  class="resolving-disc-badge"
                  class:disc-sup={d.superior}
                  title={t('discipline.titleWithLevel', { name: formatDisciplineName(d.discipline), level: d.superior ? t('discipline.superior') : t('discipline.inferior') })}
                >
                  <SvgIcon
                    kind="disc"
                    code={d.discipline}
                    superior={d.superior}
                    backed={true}
                    size="14px"
                    assets={CARD_ASSETS}
                  />
                  <span>{d.superior ? t('discipline.supShort') : t('discipline.infShort')}</span>
                </span>
              {/each}
            </div>
          {/if}
        <Card
          cardId={resolvingCard.id}
          width={98}
          rim="staged"
          onmouseenter={() => {
            controller.hovered = { cardId: resolvingCard.id }
          }}
          onmouseleave={() => {
            controller.hovered = null
          }}
        />
        {#if resolvingTerms.length > 0}
          <div class="resolving-terms">
            <span class="resolving-terms-k">{t('tabletop.termsPrefix')}</span>
            {#each resolvingTerms as term}
              <span
                class="resolving-term"
                class:term-target={term.tone === 'target'}
                class:term-alloc={term.tone === 'alloc'}
                class:term-card={term.tone === 'card'}
                class:term-alert={term.alert}
              >
                {term.label}
              </span>
            {/each}
          </div>
        {/if}
        {#if resolvingPrompt}
          <div class="resolving-prompt">{resolvingPrompt}</div>
        {/if}
        {#if resolvingCardChoices.length > 0}
          <div class="resolving-choices">
            {#each resolvingCardChoices as opt (opt.index)}
              {@const compact = formatCompactOption(opt, view, {
                decision: controller.decision,
              })}
              {@const discIcons = optionDisciplineIcons(opt)}
              <button
                type="button"
                class="mode-pill resolving-choice-btn"
                class:tone-to-blood={compact.tone === 'to-blood'}
                class:tone-to-pool={compact.tone === 'to-pool'}
                onclick={() => controller.submitOption(opt)}
                onmouseenter={() => {
                  if (opt.card?.id != null) {
                    controller.hovered = { cardId: opt.card.id }
                  }
                }}
                onmouseleave={() => {
                  controller.hovered = null
                }}
              >
                {#if discIcons.length > 0}
                  <span class="pill-discs">
                    {#each discIcons as d}
                      <SvgIcon
                        kind="disc"
                        code={d.discipline}
                        superior={d.superior}
                        backed={true}
                        size="12px"
                        assets={CARD_ASSETS}
                      />
                    {/each}
                  </span>
                {/if}
                <span>{compact.label}</span>
              </button>
            {/each}
          </div>
        {/if}
        </div>
      {:else if nonCardAction}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="resolving-card-shell noncard-action-shell"
          onclick={(e) => e.stopPropagation()}
          onmouseenter={() => {
            if (nonCardAction.actingCardId != null) {
              controller.hovered = {
                cardId: nonCardAction.actingCardId,
                ...(nonCardAction.actingMinion
                  ? { minion: nonCardAction.actingMinion }
                  : {}),
              }
            }
          }}
          onmouseleave={() => {
            if (nonCardAction.actingCardId != null) controller.hovered = null
          }}
        >
          <div class="resolving-head">
            <span class="resolving-tag">{t('stage.actionTag')}</span>
            <span class="resolving-seat" class:seat-alert={nonCardAction.isTargetingViewer}>
              {nonCardAction.seatNote}
            </span>
          </div>
          <div class="noncard-action-title">{nonCardAction.label}</div>
          <div class="noncard-action-actor">{nonCardAction.actingName}</div>
          <div class="noncard-action-stats">
            {#if nonCardAction.bleed != null}
              <span class="noncard-chip chip-crimson">
                {t('tabletop.actionBleed', { n: nonCardAction.bleed })}
              </span>
            {/if}
            <span class="noncard-chip">
              {t('tabletop.actionStealth', { n: nonCardAction.stealth })}
            </span>
            {#if nonCardAction.intercept != null}
              <span class="noncard-chip chip-block">
                {t('tabletop.actionInterceptShort', { n: nonCardAction.intercept })}
              </span>
            {:else}
              <span class="noncard-chip chip-muted">{nonCardAction.step}</span>
            {/if}
          </div>
          {#if nonCardActionPrompt}
            <div class="resolving-prompt">{nonCardActionPrompt}</div>
          {/if}
          {#if nonCardActionChoices.length > 0}
            <div class="resolving-choices">
              {#each nonCardActionChoices as opt (opt.index)}
                {@const compact = formatCompactOption(opt, view, {
                  decision: controller.decision,
                })}
                <button
                  type="button"
                  class="mode-pill resolving-choice-btn"
                  class:tone-to-blood={compact.tone === 'to-blood'}
                  class:tone-to-pool={compact.tone === 'to-pool'}
                  onclick={() => controller.submitOption(opt)}
                >
                  <span>{compact.label}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}

  <div class="table-lane lane-bottom" data-tour="tt-lanes">
    {#each seating.bottomSeats as seat (seat.seat)}
      {@const sLayout = layout.seats.get(seat.seat) ?? {
        seat: seat.seat,
        flexWeight: 1,
        minWidth: 0,
        shinglePermanents: false,
        permanentStacks: [],
        minionRows: 1 as const,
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
          {influenceSummary.cap != null
            ? t('tabletop.influenceBloodCap', {
                counters: influenceSummary.counters,
                cap: influenceSummary.cap,
              })
            : t('tabletop.influenceBlood', { counters: influenceSummary.counters })}
          {#if influenceSummary.transfersLeft > 0}
            · {t('tabletop.influenceTransfersLeft', { n: influenceSummary.transfersLeft })}
          {/if}
        </span>
      </div>
      <div class="bar-actions">
        {#if influenceSummary.actions.transferBack}
          {@const tbOpt = influenceSummary.actions.transferBack}
          <button
            type="button"
            class="danger inf-btn"
            title={t('tabletop.transferBackTitle')}
            onclick={() => controller.submitOption(tbOpt, undefined, true)}
          >
            {t('tabletop.transferBackLabel')}
          </button>
        {/if}
        {#each influenceSummary.addSteps as step}
          <button
            type="button"
            class="primary inf-btn"
            title={t('tabletop.transferPoolTitle', { n: step, name: influenceSummary.name })}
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
            {t('tabletop.influenceOut')}
          </button>
        {/if}
        {#if influenceSummary.actions.merge}
          {@const mergeOpt = influenceSummary.actions.merge}
          <button
            type="button"
            class="primary inf-out-btn"
            onclick={() => controller.submitOption(mergeOpt)}
          >
            {t('tabletop.merge')}
          </button>
        {/if}
        <button type="button" class="ghost inf-close" onclick={() => controller.clearStage()}>
          {t('ui.done')}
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
                    assets={CARD_ASSETS}
                  />
                {/each}
              </span>
            {/if}
            <span>{pill.label}</span>
          </button>
        {/each}
        <button type="button" class="ghost" onclick={() => controller.clearStage()}>
          {t('ui.cancel')}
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

  {#if !controller.over && inter.step !== 'search'}
    <RulesGuideCard bottomOffset={selfSeatView ? layout.dockHeight + 10 : 12} />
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
      onUndo={controller.canUndoOver ? () => controller.undo() : undefined}
      onResume={controller.fixtureMode ? undefined : () => void controller.resumeGame()}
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
    overflow: clip;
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
    overflow: clip;
  }

  .center-seam {
    position: relative;
    height: 1px;
    background: rgba(43, 39, 42, 0.7);
    flex-shrink: 0;
    z-index: 42;
  }

  .mandatory-cue {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    pointer-events: none;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    max-width: min(560px, 76%);
    padding: 5px 12px;
    border-radius: 999px;
    background: rgba(18, 15, 17, 0.94);
    border: 1px solid rgba(224, 152, 74, 0.85);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.78), 0 0 0 1px rgba(168, 28, 40, 0.35);
    color: var(--ink-primary);
    font-size: 12px;
    line-height: 1.25;
    white-space: nowrap;
  }

  .mandatory-cue.has-card {
    pointer-events: auto;
    cursor: help;
  }

  .mandatory-cue-badge {
    padding: 1px 6px;
    border-radius: 3px;
    background: rgba(168, 28, 40, 0.92);
    border: 1px solid rgba(244, 152, 160, 0.65);
    color: #fff;
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    flex-shrink: 0;
  }

  .mandatory-cue-source {
    font-weight: 700;
    color: var(--rim-staged);
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mandatory-cue-sep {
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .mandatory-cue-text {
    font-weight: 600;
    color: var(--ink-primary);
    overflow: hidden;
    text-overflow: ellipsis;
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
    display: flex;
    align-items: center;
    gap: 6px;
    pointer-events: none;
  }

  .pace-hold-shell {
    position: relative;
    overflow: hidden;
    border-color: var(--accent-border);
    min-width: 136px;
  }

  .pace-hold-shell.is-paused {
    border-color: var(--rim-staged);
  }

  .resolving-tag.tag-alert {
    color: var(--crimson-bright);
  }

  .pace-hold-caption {
    max-width: 150px;
    text-align: center;
    font-size: 10.5px;
    font-weight: 600;
    line-height: 1.25;
    color: var(--ink-primary);
  }

  .pace-progress-track {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: rgba(255, 255, 255, 0.1);
  }

  .pace-progress-bar {
    height: 100%;
    width: 100%;
    background: var(--accent-border);
    transform-origin: left center;
    animation-name: pace-shrink;
    animation-timing-function: linear;
    animation-fill-mode: forwards;
  }

  .pace-progress-bar.is-paused {
    animation-play-state: paused;
    background: var(--rim-staged);
  }

  @keyframes pace-shrink {
    from {
      transform: scaleX(1);
    }
    to {
      transform: scaleX(0);
    }
  }

  .action-played-tray {
    display: flex;
    align-items: center;
    gap: 5px;
    pointer-events: auto;
  }

  .played-mini-shell {
    position: relative;
    padding: 3px;
    border-radius: 5px;
    background: rgba(14, 12, 14, 0.86);
    border: 1px solid var(--border-strong);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.78);
  }

  .played-mini-shell.is-canceled {
    border-color: var(--crimson-bright);
  }

  .played-canceled-tag {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%) rotate(-10deg);
    z-index: 6;
    padding: 1px 5px;
    border-radius: 3px;
    background: rgba(168, 28, 40, 0.94);
    border: 1px solid rgba(255, 190, 196, 0.85);
    color: #fff;
    font-size: 8.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    pointer-events: none;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.75);
  }

  .played-mini-seat {
    position: absolute;
    top: -6px;
    left: 4px;
    z-index: 4;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-size: 9px;
    font-weight: 800;
    line-height: 1.25;
  }

  .played-mini-discs {
    position: absolute;
    top: -6px;
    right: 4px;
    z-index: 4;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px 3px;
    border-radius: 3px;
    background: rgba(14, 12, 14, 0.92);
    border: 1px solid var(--border-strong);
  }

  .played-mini-disc {
    display: inline-flex;
    align-items: center;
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

  .resolving-disc-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 4px;
  }

  .resolving-disc-badge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 5px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-secondary);
    font-size: 9px;
    font-weight: 800;
    letter-spacing: 0.05em;
    line-height: 1.2;
  }

  .resolving-disc-badge.disc-sup {
    background: rgba(248, 223, 166, 0.16);
    border-color: rgba(248, 223, 166, 0.72);
    color: var(--rim-staged);
  }

  .noncard-action-shell {
    min-width: 126px;
    max-width: 184px;
    padding: 7px 9px;
    gap: 4px;
    border-color: rgba(220, 226, 232, 0.55);
  }

  .noncard-action-title {
    font-family: var(--font-title);
    font-size: 13.5px;
    font-weight: 700;
    color: var(--ink-primary);
    text-align: center;
    line-height: 1.15;
  }

  .noncard-action-actor {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-secondary);
    text-align: center;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .noncard-action-stats {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 3px;
    margin-top: 2px;
  }

  .noncard-chip {
    font-size: 9.5px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .noncard-chip.chip-crimson {
    background: var(--crimson);
    border-color: var(--crimson-bright);
    color: #fff;
  }

  .noncard-chip.chip-block {
    border-color: var(--rim-candidate);
  }

  .noncard-chip.chip-muted {
    color: var(--ink-muted);
    border-color: var(--border-subtle);
  }

  .resolving-tag {
    font-size: 9px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: var(--rim-staged);
    line-height: 1;
  }

  .resolving-head {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .resolving-seat {
    font-size: 9.5px;
    font-weight: 800;
    padding: 1px 5px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    line-height: 1.1;
  }

  .resolving-seat.seat-alert {
    background: rgba(168, 28, 40, 0.9);
    border-color: var(--crimson-bright);
    color: #ffffff;
  }

  .resolving-terms {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 3px;
    max-width: 180px;
    margin-top: 2px;
  }

  .resolving-terms-k {
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-muted);
  }

  .resolving-term {
    font-size: 10px;
    font-weight: 700;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .resolving-term.term-target {
    background: rgba(205, 102, 36, 0.32);
    border-color: rgba(240, 148, 86, 0.88);
    color: #ffe8d6;
  }

  .resolving-term.term-alloc {
    background: rgba(34, 128, 92, 0.34);
    border-color: rgba(102, 206, 162, 0.85);
    color: #dcfff0;
  }

  .resolving-term.term-card {
    background: rgba(124, 96, 178, 0.34);
    border-color: rgba(182, 154, 232, 0.82);
    color: #f0e8ff;
  }

  .resolving-term.term-alert {
    background: rgba(168, 28, 40, 0.9);
    border-color: var(--crimson-bright);
    color: #fff;
  }

  .resolving-prompt {
    max-width: 210px;
    font-size: 10.5px;
    line-height: 1.25;
    font-weight: 600;
    color: var(--ink-secondary);
    text-align: center;
    margin-top: 2px;
  }

  .resolving-choices {
    display: flex;
    flex-direction: column;
    gap: 3px;
    width: 100%;
    max-width: 210px;
    max-height: 220px;
    overflow-y: auto;
    margin-top: 3px;
  }

  .resolving-choice-btn {
    width: 100%;
    flex-shrink: 0;
    justify-content: center;
    padding: 4px 7px;
    font-size: 11px;
    white-space: normal;
    text-align: center;
    line-height: 1.2;
  }

  .pill-discs {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
</style>
