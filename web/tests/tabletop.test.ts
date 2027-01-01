import { readFileSync } from 'node:fs'
import type {
  Card as WireCard,
  Decision,
  DecisionMessage,
  EventsMessage,
  JoinedMessage,
  OverMessage,
  TableView,
  Window,
  ZvtesSession,
} from '@krcg/zvtes-client'
import { render } from 'svelte/server'
import { describe, expect, it, vi } from 'vitest'
import MinionStack from '../src/components/cards/MinionStack.svelte'
import RightColumn from '../src/components/rail/RightColumn.svelte'
import GameOverOverlay from '../src/components/tabletop/GameOverOverlay.svelte'
import HandDock from '../src/components/tabletop/HandDock.svelte'
import SearchOverlay from '../src/components/tabletop/SearchOverlay.svelte'
import SeatArea from '../src/components/tabletop/SeatArea.svelte'
import Tabletop from '../src/components/tabletop/Tabletop.svelte'
import StagePanel from '../src/components/rail/StagePanel.svelte'
import QuickReferenceDrawer from '../src/components/tutorial/QuickReferenceDrawer.svelte'
import ZonePopover from '../src/components/tabletop/ZonePopover.svelte'
import { createTutorialStore } from '../src/lib/tutorial/index.svelte'
import { GameController } from '../src/lib/game/session.svelte'
import { setLocale } from '../src/lib/i18n'
import {
  cardDisplayName,
  clearCardCatalog,
  setCardCatalog,
  type KrcgCard,
} from '@krcg/vtes-card/core'
import { detectDeckProvider } from '../src/lib/game/decks'
import {
  buildCombatFixture,
  buildFivePlayerChaosFixture,
  buildReferendumFixture,
  CARD_IDS,
} from '../src/lib/fixtures/stress'
import {
  allocationMinNonzeroHint,
  buildSearchDisplay,
  canIncrementAllocation,
  clickBoardCopy,
  clickHandCard,
  clickUncontrolledSlot,
  computeInteraction,
  createPendingRiderBurnPool,
  describeOption,
  dropCardOnCopy,
  findLimboCards,
  formatActionKind,
  formatActionStep,
  formatActiveEffect,
  formatAllocationSummary,
  formatCombatWindow,
  formatCompactOption,
  formatDecisionPrompt,
  formatPassOption,
  formatPlayedTerms,
  formatPrisciTally,
  formatReferendumTerms,
  formatStatBreakdown,
  formatUnplayableReason,
  formatVoteAllButtons,
  formatVoteAmounts,
  getAshPileRim,
  getBoardCardChoices,
  getCardRim,
  getCombatDirectChoices,
  getHandCardRim,
  getHiddenAttachmentRim,
  getHoverActionHint,
  getInfluenceSlotActions,
  getMandatoryPromptCue,
  getNonCardActionChoices,
  getPlayableAshCardIds,
  getPlayableStoredCardIds,
  getResolvingCard,
  getSearchStepBadge,
  getStageChoices,
  hasContinueActionDecision,
  handCardKey,
  isAllocationValid,
  isAsPlayedTargetSeat,
  isAsPlayedTargetSlot,
  isCombatPressChoice,
  isNonHandPlayOption,
  matchPendingRiderBurnPool,
  maxAllocationForRecipient,
  modeSignature,
  optionDisciplineIcons,
  reconcileHandHoverKey,
  reconcileHandOrder,
  reorderHandOrder,
  resolveActionDisciplines,
  resolveActionLabel,
  resolveActionTarget,
  resolveHandRowDropTarget,
  resolveLimboCard,
  resolveLoupeSubject,
  resolvePlayTarget,
  resolveReferendumCardId,
  resolveTabletopAction,
  selectModePill,
  selectNonHandPlay,
  selectStoredPlay,
  slotKey,
  toHandOrderEntries,
  updateActionCards,
  updateCombatPressState,
} from '../src/lib/game/interaction'
import {
  buildOutStripStyle,
  computeBoardLayout,
  computeLoupeZoomWidth,
  computeRailWidth,
  groupPermanents,
  HAND_DOCK_TOP_PAD,
  LOUPE_ZOOM_MAX_WIDTH,
  partitionVisibleAttachments,
  RAIL_MAX_WIDTH,
  RAIL_MIN_WIDTH,
  splitMinionRows,
} from '../src/lib/game/layout'
import {
  appendEventsToLog,
  type CopyDirectory,
  formatEventsToLog,
  indexTableViewCopies,
  loadPlaybackSpeed,
  paceDelayForEvents,
  paceForEvents,
  PLAYBACK_SPEED_MULTIPLIERS,
  PLAYBACK_SPEED_STORAGE_KEY,
  RELEVANT_HOLD_MS,
  savePlaybackSpeed,
  scalePaceDelay,
  tokenizeTextWithDiscs,
  ZERO_DECISION_BEAT_MS,
} from '../src/lib/game/log'
import { computeTableSeating, seatLetter, seatRelation } from '../src/lib/game/seating'

describe('clockwise seating and global A-E lettering', () => {
  it('places Prey on bottom-left, Self on bottom-right, and wraps Top Lane clockwise', () => {
    const fx = buildFivePlayerChaosFixture()
    const seating = computeTableSeating(fx.view, 2)
    expect(seating.bottomSeats.map((s) => seatLetter(s.seat))).toEqual(['D', 'C'])
    expect(seating.topSeats.map((s) => seatLetter(s.seat))).toEqual(['E', 'A', 'B'])
  })

  it('keeps global A-E lettering identical regardless of viewer perspective', () => {
    const fx = buildFivePlayerChaosFixture()
    const asA = computeTableSeating(fx.view, 0)
    expect(asA.bottomSeats.map((s) => seatLetter(s.seat))).toEqual(['B', 'A'])
    expect(asA.topSeats.map((s) => seatLetter(s.seat))).toEqual(['C', 'D', 'E'])
  })
})

describe('flat-board crowding escalation across desktop viewports', () => {
  it('shingles identical Masters and computes bounded uniform cardWidth at 1366x768, 1440x900, 1920x1080', () => {
    const fx = buildFivePlayerChaosFixture()
    const seatB = fx.view.seats[1]!
    expect(seatB.in_play).toHaveLength(12)
    const shingled = groupPermanents(seatB.in_play, 1)
    expect(shingled.length).toBeLessThan(seatB.in_play.length)

    for (const [w, h] of [
      [1366 - 244, 768],
      [1440 - 244, 900],
      [1920 - 244, 1080],
    ] as const) {
      const layout = computeBoardLayout(fx.view, w, h, 2)
      expect(layout.cardWidth).toBeGreaterThanOrEqual(46)
      expect(layout.cardWidth).toBeLessThanOrEqual(148)
      expect(layout.cardHeight).toBe(Math.round((layout.cardWidth * 7) / 5))
      expect(layout.handCardWidth).toBeGreaterThanOrEqual(layout.cardWidth)
      expect(layout.handCardWidth).toBeLessThanOrEqual(136)
      expect(layout.handLiftPx).toBe(
        Math.max(0, layout.handCardHeight - layout.dockHeight + HAND_DOCK_TOP_PAD),
      )
      const seatELayout = layout.seats.get(4)!
      expect(seatELayout.flexWeight).toBeGreaterThanOrEqual(1)
      if (layout.cardWidth > 46) {
        const seating = computeTableSeating(fx.view, 2)
        const topSum = seating.topSeats.reduce(
          (acc, s) => acc + (layout.seats.get(s.seat)?.flexWeight ?? 0),
          0,
        )
        const botSum = seating.bottomSeats.reduce(
          (acc, s) => acc + (layout.seats.get(s.seat)?.flexWeight ?? 0),
          0,
        )
        expect(topSum).toBeLessThanOrEqual(w)
        expect(botSum).toBeLessThanOrEqual(w)
      }
    }

    const edgeFx = buildFivePlayerChaosFixture()
    edgeFx.view.seats[2]!.ready = []
    edgeFx.view.seats[2]!.uncontrolled = []
    edgeFx.view.seats[2]!.torpor = []
    edgeFx.view.seats[2]!.in_play = []
    edgeFx.view.seats[2]!.edge = true
    const edgeLayout = computeBoardLayout(edgeFx.view, 1366 - 244, 768, 2)
    expect(edgeLayout.seats.get(2)!.flexWeight).toBeGreaterThanOrEqual(310)

    // Typical mid-game board maximizes card width while fitting 2 lines.
    const normalFx = buildFivePlayerChaosFixture()
    for (const s of normalFx.view.seats) {
      s.ready = s.ready.slice(0, 2).map((m) => ({ ...m, cards: m.cards.slice(0, 2) }))
      s.in_play = s.in_play.slice(0, 2)
      s.uncontrolled = s.uncontrolled.slice(0, 2)
    }
    expect(computeBoardLayout(normalFx.view, 1440 - 244, 900, 2).cardWidth).toBeGreaterThanOrEqual(96)
    expect(computeBoardLayout(normalFx.view, 1920 - 244, 1080, 2).cardWidth).toBeGreaterThanOrEqual(120)
  })
})

describe('natural-move option narrowing', () => {
  it('narrows Govern the Unaligned across hand click -> actor -> mode pills -> auto-submit', () => {
    const fx = buildFivePlayerChaosFixture()
    const dec = fx.decision!
    const fanchonCopy = fx.view.seats[2]!.ready[0]!.card.copy!

    const initial = computeInteraction(dec, fx.view, {})
    expect(initial.usableHandIds.has(CARD_IDS.govern)).toBe(true)
    expect(initial.passOption?.index).toBe(0)

    const step1 = clickHandCard(dec, { id: CARD_IDS.govern }, 0, {})
    expect(step1.kind).toBe('stage')
    if (step1.kind !== 'stage') return

    const afterHand = computeInteraction(dec, fx.view, step1.stage)
    expect(afterHand.step).toBe('actor')
    expect(afterHand.stagedHandIdx).toBe(0)
    expect(afterHand.candidateCopies.has(fanchonCopy)).toBe(true)

    const step2 = clickBoardCopy(dec, fanchonCopy, step1.stage, afterHand)
    expect(step2.kind).toBe('stage')
    if (step2.kind !== 'stage') return

    const afterActor = computeInteraction(dec, fx.view, step2.stage)
    expect(afterActor.step).toBe('mode')
    expect(afterActor.modePills).toHaveLength(2)
    expect(afterActor.modePills[0]!.disciplines[0]?.discipline).toBe('dom')

    const supPill = afterActor.modePills.find((p) => p.disciplines[0]?.superior)!
    const step3 = selectModePill(dec, supPill, step2.stage)
    expect(step3.kind).toBe('submit')
    if (step3.kind === 'submit') {
      expect(step3.option.index).toBe(2)
    }
  })

  it('supports minion-first hand-card play alongside card-first play, formats compact Vessel pills, and keeps mode signatures distinct', () => {
    const fx = buildFivePlayerChaosFixture()
    const dec = fx.decision!
    const fanchonCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const nergalCopy = fx.view.seats[2]!.ready[2]!.card.copy!
    const initial = computeInteraction(dec, fx.view, {})

    // Clicking Fanchon stages board actions and highlights playable hand cards.
    const staged = clickBoardCopy(dec, fanchonCopy, {}, initial)
    expect(staged.kind).toBe('stage')
    if (staged.kind !== 'stage') return
    const afterMinion = computeInteraction(dec, fx.view, staged.stage)
    expect(afterMinion.step).toBe('mode')
    expect(afterMinion.modePills.map((p) => p.label)).toEqual(['Bleed', 'Hunt'])
    expect(afterMinion.candidateHandIds.has(CARD_IDS.govern)).toBe(true)
    expect(afterMinion.candidateHandIds.has(CARD_IDS.dreams)).toBe(false)
    expect(formatDecisionPrompt(dec, fx.view, afterMinion, 2)).toBe(
      'Choose action or glowing hand card',
    )

    // Clicking a playable hand card narrows directly to that minion's modes.
    const handNext = clickHandCard(dec, { id: CARD_IDS.govern }, 0, staged.stage)
    expect(handNext.kind).toBe('stage')
    if (handNext.kind !== 'stage') return
    const afterHand = computeInteraction(dec, fx.view, handNext.stage)
    expect(afterHand.step).toBe('mode')
    expect(afterHand.stagedCopy).toBe(fanchonCopy)
    expect(afterHand.stagedHandId).toBe(CARD_IDS.govern)
    expect(afterHand.modePills).toHaveLength(2)

    // Single-mode minion-first hand play auto-submits on the hand card click.
    const nergalStaged = clickBoardCopy(dec, nergalCopy, {}, initial)
    expect(nergalStaged.kind).toBe('stage')
    if (nergalStaged.kind !== 'stage') return
    const nergalPlay = clickHandCard(dec, { id: CARD_IDS.govern }, 0, nergalStaged.stage)
    expect(nergalPlay.kind).toBe('submit')
    if (nergalPlay.kind === 'submit') {
      expect(nergalPlay.option.index).toBe(3)
    }

    // Unplayable hand card falls back cleanly to card-first play.
    const dreamsDec = {
      ...dec,
      options: [
        ...dec.options,
        { index: 99, kind: 'play' as const, card: { id: CARD_IDS.dreams } },
      ],
    }
    const dreamsFallback = clickHandCard(dreamsDec, { id: CARD_IDS.dreams }, 1, staged.stage)
    expect(dreamsFallback.kind).toBe('submit')
    if (dreamsFallback.kind === 'submit') {
      expect(dreamsFallback.option.index).toBe(99)
    }

    // One board action + playable hand card stages instead of auto-submitting.
    const singleBoardDec = {
      ...dec,
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'take_action' as const, action: 'bleed' as const, actor: fanchonCopy },
        {
          index: 2,
          kind: 'play' as const,
          card: { id: CARD_IDS.govern },
          actor: fanchonCopy,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
        },
      ],
    }
    const sbInit = computeInteraction(singleBoardDec, fx.view, {})
    const sbClick = clickBoardCopy(singleBoardDec, fanchonCopy, {}, sbInit)
    expect(sbClick.kind).toBe('stage')
    if (sbClick.kind === 'stage') {
      const sbAfter = computeInteraction(singleBoardDec, fx.view, sbClick.stage)
      expect(sbAfter.step).toBe('mode')
      expect(sbAfter.modePills.map((p) => p.label)).toEqual(['Bleed'])
      expect(sbAfter.candidateHandIds.has(CARD_IDS.govern)).toBe(true)
    }

    // Freak Drive: ready minion can stage to highlight playable hand cards.
    const freakDec = {
      ...dec,
      window: 'action_after_resolution' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'play' as const,
          card: { id: CARD_IDS.freakDrive },
          actor: fanchonCopy,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'for', superior: false }] },
        },
      ],
    }
    const freakInter = computeInteraction(freakDec, fx.view, {})
    expect(freakInter.usableHandIds.has(CARD_IDS.freakDrive)).toBe(true)
    expect(freakInter.usableCopies.has(fanchonCopy)).toBe(true)
    const freakCardFirst = clickHandCard(freakDec, { id: CARD_IDS.freakDrive }, 0, {})
    expect(freakCardFirst.kind).toBe('submit')
    const freakMinionFirst = clickBoardCopy(freakDec, fanchonCopy, {}, freakInter)
    expect(freakMinionFirst.kind).toBe('stage')
    if (freakMinionFirst.kind === 'stage') {
      const freakAfter = computeInteraction(freakDec, fx.view, freakMinionFirst.stage)
      expect(freakAfter.step).toBe('hand')
      expect(freakAfter.candidateHandIds.has(CARD_IDS.freakDrive)).toBe(true)
      expect(formatDecisionPrompt(freakDec, fx.view, freakAfter, 2)).toBe(
        'Pick glowing hand card',
      )
      const freakSubmit = clickHandCard(
        freakDec,
        { id: CARD_IDS.freakDrive },
        0,
        freakMinionFirst.stage,
      )
      expect(freakSubmit.kind).toBe('submit')
      if (freakSubmit.kind === 'submit') {
        expect(freakSubmit.option.index).toBe(1)
      }
    }

    // Compact blood <-> pool labels derive from structured effects.
    expect(
      formatCompactOption(
        {
          index: 1,
          kind: 'use_ability',
          card: { id: CARD_IDS.vessel, copy: 300 },
          text: 'IGNORED_NON_ENGLISH_TEXT',
          effects: [{ kind: 'blood', n: -1, detail: 'to_pool' }],
        },
        fx.view,
      ),
    ).toEqual({ label: 'Blood → Pool', tone: 'to-pool' })
    expect(
      formatCompactOption(
        {
          index: 2,
          kind: 'use_ability',
          card: { id: CARD_IDS.vessel, copy: 300 },
          text: 'IGNORED_NON_ENGLISH_TEXT',
          effects: [{ kind: 'blood', n: 1, detail: 'from_pool' }],
        },
        fx.view,
      ),
    ).toEqual({ label: 'Pool → Blood', tone: 'to-blood' })

    // Block minions highlight in blockCopies; Hand Strike stages a button.
    const blockDec = {
      ...dec,
      window: 'action_block' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'declare_block' as const, minion: fanchonCopy },
      ],
    }
    expect(computeInteraction(blockDec, fx.view, {}).blockCopies.has(fanchonCopy)).toBe(true)

    const strikeDec = {
      ...dec,
      window: 'combat_strike' as const,
      options: [
        { index: 0, kind: 'hand_strike' as const, actor: fanchonCopy },
      ],
    }
    const strikeInter = computeInteraction(strikeDec, fx.view, {})
    const strikeClick = clickBoardCopy(strikeDec, fanchonCopy, {}, strikeInter)
    expect(strikeClick.kind).toBe('stage')
    if (strikeClick.kind === 'stage') {
      const pills = computeInteraction(
        strikeDec,
        fx.view,
        strikeClick.stage,
      ).modePills
      expect(pills.map((p) => p.label)).toEqual(['Hand Strike'])
      const chosen = selectModePill(strikeDec, pills[0]!, strikeClick.stage)
      expect(chosen.kind).toBe('submit')
      if (chosen.kind === 'submit') {
        expect(chosen.option.kind).toBe('hand_strike')
      }
    }

    // Resolving card choices route once via getBoardCardChoices.
    const riderDec = {
      ...dec,
      source: { id: CARD_IDS.dreams },
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'choose_discipline' as const, value: 'obf' },
        { index: 2, kind: 'choose_discipline' as const, value: 'nec' },
      ],
    }
    const riderInter = computeInteraction(riderDec, fx.view, {})
    expect(
      getBoardCardChoices(riderDec, fx.view, riderInter).map((o) => o.index),
    ).toEqual([1, 2])

    // Distinct cards with no disciplines must produce distinct modeSignatures.
    const sigA = modeSignature({
      index: 10,
      kind: 'play',
      card: { id: CARD_IDS.embrace },
      mode: { index: 0, line: 0 },
    })
    const sigB = modeSignature({
      index: 11,
      kind: 'play',
      card: { id: CARD_IDS.dreams },
      mode: { index: 0, line: 0 },
    })
    expect(sigA).not.toBe(sigB)

    // Distinct abilities on different attachment copies must not collide.
    const abA = modeSignature({
      index: 12,
      kind: 'use_ability',
      card: { id: CARD_IDS.magnum, copy: 201 },
      ability: 0,
    })
    const abB = modeSignature({
      index: 13,
      kind: 'use_ability',
      card: { id: CARD_IDS.ivoryBow, copy: 202 },
      ability: 0,
    })
    expect(abA).not.toBe(abB)
  })

  it('supports direct drag-and-drop onto a single-mode minion to submit immediately', () => {
    const fx = buildFivePlayerChaosFixture()
    const dec = fx.decision!
    const nergalCopy = fx.view.seats[2]!.ready[2]!.card.copy!
    const res = dropCardOnCopy(dec, CARD_IDS.govern, nergalCopy)
    expect(res.kind).toBe('submit')
    if (res.kind === 'submit') {
      expect(res.option.index).toBe(3)
    }
  })

  it('narrows multi-actor, multi-uncontrolled-slot plays without resetting stage when both target.copy and slot are present', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchonCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const nergalCopy = fx.view.seats[2]!.ready[2]!.card.copy!
    const unc0Copy = fx.view.seats[2]!.uncontrolled[0]!.card.copy!
    const unc1Copy = fx.view.seats[2]!.uncontrolled[1]!.card.copy!

    const dec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'play' as const,
          card: { id: CARD_IDS.govern },
          actor: fanchonCopy,
          mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
          target: { kind: 'card' as const, copy: unc0Copy },
          slot: { seat: 2, slot: 0 },
        },
        {
          index: 2,
          kind: 'play' as const,
          card: { id: CARD_IDS.govern },
          actor: fanchonCopy,
          mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
          target: { kind: 'card' as const, copy: unc1Copy },
          slot: { seat: 2, slot: 1 },
        },
        {
          index: 3,
          kind: 'play' as const,
          card: { id: CARD_IDS.govern },
          actor: nergalCopy,
          mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
          target: { kind: 'card' as const, copy: unc0Copy },
          slot: { seat: 2, slot: 0 },
        },
      ],
    }

    const s1 = clickHandCard(dec, { id: CARD_IDS.govern }, 0, {})
    expect(s1.kind).toBe('stage')
    if (s1.kind !== 'stage') return

    const h1 = computeInteraction(dec, fx.view, s1.stage)
    expect(h1.step).toBe('actor')

    const s2 = clickBoardCopy(dec, fanchonCopy, s1.stage, h1)
    expect(s2.kind).toBe('stage')
    if (s2.kind !== 'stage') return

    const h2 = computeInteraction(dec, fx.view, s2.stage)
    expect(h2.step).toBe('slot')
    expect(h2.candidateSlots.has(slotKey({ seat: 2, slot: 0 }))).toBe(true)
    expect(h2.candidateSlots.has(slotKey({ seat: 2, slot: 1 }))).toBe(true)

    const s3 = clickUncontrolledSlot(dec, { seat: 2, slot: 1 }, s2.stage, h2)
    expect(s3.kind).toBe('submit')
    if (s3.kind === 'submit') {
      expect(s3.option.index).toBe(2)
    }
  })

  it('routes options referencing unrendered copies to globalOptions, keeps torpor attachments clickable on board, and tracks hasStage on uncontrolled slots', () => {
    const fx = buildFivePlayerChaosFixture()
    const unrenderedCopy = 999999
    const torporAttCopy = 888888
    fx.view.seats[2]!.torpor[0]!.cards = [
      { card: { copy: torporAttCopy, id: CARD_IDS.vessel }, controller: 2, counters: 0, locked: false },
    ]
    const dec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'use_ability' as const, card: { id: CARD_IDS.dreams, copy: unrenderedCopy } },
        { index: 2, kind: 'use_ability' as const, card: { id: CARD_IDS.vessel, copy: torporAttCopy } },
        { index: 3, kind: 'transfer' as const, slot: { seat: 2, slot: 0 } },
        { index: 4, kind: 'transfer_back' as const, slot: { seat: 2, slot: 0 } },
      ],
    }

    const h0 = computeInteraction(dec, fx.view, {})
    expect(h0.globalOptions.map((o) => o.index)).toEqual([1])
    expect(h0.usableCopies.has(torporAttCopy)).toBe(true)

    const staged = clickUncontrolledSlot(dec, { seat: 2, slot: 0 }, {}, h0)
    expect(staged.kind).toBe('stage')
    if (staged.kind !== 'stage') return
    const h1 = computeInteraction(dec, fx.view, staged.stage)
    expect(h1.hasStage).toBe(true)
    expect(h1.stagedSlot).toBe(slotKey({ seat: 2, slot: 0 }))
  })
})

describe('engine log formatting and deckbuilder link detection', () => {
  it('replaces discipline trigrams with SVG tokens, uses global seat letters, and logs looked/revealed', () => {
    const tokens = tokenizeTextWithDiscs('Plays Govern [DOM] for +2 bleed')
    expect(tokens.some((t) => t.kind === 'disc' && t.code === 'dom' && t.superior)).toBe(true)
    expect(tokens.some((t) => t.kind === 'text' && t.text.includes('[DOM]'))).toBe(false)

    const entries = formatEventsToLog([
      { kind: 'turn', turn: 3, active: 4 },
      { kind: 'pool', seat: 4, delta: -2, pool: 28 },
      { kind: 'revealed', seat: 1, card: { id: CARD_IDS.govern } },
      {
        kind: 'looked',
        seat: 2,
        zone: 'library',
        cards: [{ id: CARD_IDS.deflection }, { id: CARD_IDS.dreams }],
      },
    ])
    expect(entries).toHaveLength(4)
    expect(entries[0]!.tokens.some((t) => t.kind === 'seat' && t.letter === 'E')).toBe(true)
    expect(entries[2]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.govern)).toBe(
      true,
    )
    expect(
      entries[3]!.tokens.filter((t) => t.kind === 'card').map((t) => t.cardId),
    ).toEqual([CARD_IDS.deflection, CARD_IDS.dreams])
  })

  it('detects vdb.im, amaranth.vtes.co.nz, and vtesdecks.com deckbuilder links', () => {
    expect(detectDeckProvider('https://vdb.im/decks/b798e734f')).toBe('vdb')
    expect(
      detectDeckProvider('https://amaranth.vtes.co.nz/#deck/4d3aa426-70da-44b7-8cb7-92377a1a0dbd'),
    ).toBe('amaranth')
    expect(
      detectDeckProvider('https://vtesdecks.com/deck/user-lionelpx-bf26e06e078348e8b5852d4e86dbdf6c'),
    ).toBe('vtesdecks')
    expect(detectDeckProvider('https://example.com/deck/123')).toBeNull()
  })

  it('merges consecutive transfers, merges influence_out + enters_play, dedupes play + enters_play, and drops empty phases', () => {
    const entries = appendEventsToLog([], [
      { kind: 'phase', phase: 'unlock' },
      { kind: 'phase', phase: 'master' },
      { kind: 'decided', decision: 1, window: 'master_phase', seat: 2, choice: { index: 1, kind: 'play', card: { id: CARD_IDS.dreams } } },
      { kind: 'enters_play', seat: 2, card: { id: CARD_IDS.dreams, copy: 101 } },
      { kind: 'phase', phase: 'minion' },
      { kind: 'phase', phase: 'influence' },
      { kind: 'decided', decision: 2, window: 'influence_transfers', seat: 2, choice: { index: 2, kind: 'transfer', slot: { seat: 2, slot: 0 } } },
      { kind: 'pool', seat: 2, delta: -1, pool: 29 },
      { kind: 'decided', decision: 3, window: 'influence_transfers', seat: 2, choice: { index: 2, kind: 'transfer', slot: { seat: 2, slot: 0 } } },
      { kind: 'pool', seat: 2, delta: -1, pool: 28 },
      { kind: 'decided', decision: 4, window: 'influence_transfers', seat: 2, choice: { index: 2, kind: 'transfer', slot: { seat: 2, slot: 0 } } },
      { kind: 'pool', seat: 2, delta: -1, pool: 27 },
      { kind: 'decided', decision: 5, window: 'influence_transfers', seat: 2, choice: { index: 3, kind: 'influence_out', slot: { seat: 2, slot: 0 } } },
      { kind: 'enters_play', seat: 2, card: { id: CARD_IDS.arika, copy: 201 } },
      { kind: 'phase', phase: 'discard' },
      { kind: 'turn', turn: 2, active: 3 },
    ])

    expect(entries.map((e) => e.kind)).toEqual([
      'phase',
      'action',
      'phase',
      'action',
      'action',
      'turn',
    ])
    const transferLine = entries[3]!.tokens.map((t) => ('text' in t ? t.text : t.kind === 'seat' ? t.letter : '')).join('')
    expect(transferLine).toContain('+3 blood')
    expect(transferLine).toContain('pool 27')
    expect(entries[4]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.arika)).toBe(true)
  })

  it('paces opponent plays (750ms), minor opponent beats (250ms), and keeps self plays at 0ms', () => {
    expect(
      paceDelayForEvents(
        [{ kind: 'decided', decision: 1, window: 'master_phase', seat: 2, choice: { index: 1, kind: 'play', card: { id: CARD_IDS.dreams } } }],
        2,
      ),
    ).toBe(0)
    expect(
      paceDelayForEvents(
        [{ kind: 'decided', decision: 1, window: 'master_phase', seat: 1, choice: { index: 1, kind: 'play', card: { id: CARD_IDS.dreams } } }],
        2,
      ),
    ).toBe(750)
    expect(
      paceDelayForEvents(
        [{ kind: 'decided', decision: 2, window: 'influence_transfers', seat: 1, choice: { index: 2, kind: 'transfer', slot: { seat: 1, slot: 0 } } }],
        2,
      ),
    ).toBe(250)
  })

  it('collects direct influence slot actions, binds draw_crypt/edge_pool to the table, and surfaces draw_library in globalOptions', () => {
    const fx = buildFivePlayerChaosFixture()
    const dec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'transfer' as const, slot: { seat: 2, slot: 0 } },
        { index: 2, kind: 'transfer_back' as const, slot: { seat: 2, slot: 0 } },
        { index: 3, kind: 'influence_out' as const, slot: { seat: 2, slot: 0 } },
        { index: 4, kind: 'draw_crypt' as const },
        { index: 5, kind: 'draw_library' as const },
      ],
    }
    const actions = getInfluenceSlotActions(dec, { seat: 2, slot: 0 })
    expect(actions?.transfer?.index).toBe(1)
    expect(actions?.transferBack?.index).toBe(2)
    expect(actions?.influenceOut?.index).toBe(3)
    const inter = computeInteraction(dec, fx.view, {})
    expect(inter.globalOptions.map((o) => o.kind)).toEqual(['draw_library'])

    const backEntries = appendEventsToLog([], [
      { kind: 'decided', decision: 6, window: 'influence_transfers', seat: 2, choice: { index: 2, kind: 'transfer_back', slot: { seat: 2, slot: 0 } } },
      { kind: 'pool', seat: 2, delta: 1, pool: 28 },
    ])
    const backLine = backEntries[0]!.tokens.map((t) => ('text' in t ? t.text : t.kind === 'seat' ? t.letter : '')).join('')
    expect(backLine).toContain('transfers back')
    expect(backLine).toContain('-1 blood')
    expect(backLine).toContain('pool 28')
  })

  it('logs seat targets on play choices such as Deflection', () => {
    const entries = formatEventsToLog([
      {
        kind: 'decided',
        decision: 134,
        window: 'action_blocks_declined',
        seat: 2,
        choice: {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          target: { kind: 'seat', seat: 3 },
        },
      },
    ])
    expect(entries).toHaveLength(1)
    const tokens = entries[0]!.tokens
    expect(
      tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.deflection),
    ).toBe(true)
    expect(
      tokens.some((t) => t.kind === 'text' && t.text.includes('→')),
    ).toBe(true)
    expect(
      tokens.some((t) => t.kind === 'seat' && t.seat === 3 && t.letter === 'D'),
    ).toBe(true)
  })

  it('isolates hand plays, glows minion targets, and strips actor names', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchon = fx.view.seats[2]!.ready[0]!
    const fanchonCopy = fanchon.card.copy!
    const otherCopy = fx.view.seats[2]!.in_play[0]!.card.copy!
    const targetCopy = fx.view.seats[3]!.ready[0]!.card.copy!

    const dupDec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'play' as const,
          card: { id: CARD_IDS.dreams },
          actor: fanchonCopy,
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.dreams, copy: otherCopy },
          actor: otherCopy,
        },
      ],
    }
    const handRes = clickHandCard(dupDec, { id: CARD_IDS.dreams }, 0, {})
    expect(handRes.kind).toBe('submit')
    if (handRes.kind === 'submit') expect(handRes.option.index).toBe(1)

    const minionDec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'take_action' as const,
          action: 'bleed' as const,
          actor: fanchonCopy,
          target: { kind: 'seat' as const, seat: 3 },
        },
        {
          index: 2,
          kind: 'take_action' as const,
          action: 'hunt' as const,
          actor: fanchonCopy,
        },
        {
          index: 3,
          kind: 'take_action' as const,
          action: 'burn_card' as const,
          actor: fanchonCopy,
          target: { kind: 'card' as const, copy: targetCopy },
        },
        {
          index: 4,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.dreams, copy: otherCopy },
          actor: fanchonCopy,
          text: `Use Dreams of the Sphinx with ${fanchon.name}`,
        },
      ],
    }
    const init = computeInteraction(minionDec, fx.view, {})
    expect(init.usableCopies.has(otherCopy)).toBe(true)
    const clicked = clickBoardCopy(minionDec, fanchonCopy, {}, init)
    expect(clicked.kind).toBe('stage')
    if (clicked.kind === 'stage') {
      const staged = computeInteraction(minionDec, fx.view, clicked.stage)
      expect(staged.step).toBe('mode')
      expect(staged.modePills.map((p) => p.label)).toEqual(['Bleed', 'Hunt'])
      expect(staged.candidateCopies.has(targetCopy)).toBe(true)
      const directTarget = clickBoardCopy(
        minionDec,
        targetCopy,
        clicked.stage,
        staged,
      )
      expect(directTarget.kind).toBe('submit')
      if (directTarget.kind === 'submit') {
        expect(directTarget.option.index).toBe(3)
      }
    }

    expect(
      formatCompactOption(
        {
          index: 9,
          kind: 'use_ability',
          card: { id: CARD_IDS.dreams, copy: otherCopy },
          effects: [{ kind: 'stealth', n: 1 }],
        },
        fx.view,
      ).label,
    ).toBe('+1 stealth')
    expect(
      formatCompactOption(
        {
          index: 10,
          kind: 'use_ability',
          card: { id: CARD_IDS.dreams, copy: otherCopy },
        },
        fx.view,
      ).label,
    ).toContain('Use ')
  })

  it('formats combat steps, combat actions, and dedupes board choices', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchonCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const oppCopy = fx.view.seats[3]!.ready[0]!.card.copy!
    const combatView = {
      ...fx.view,
      combat: {
        round: 1,
        range: null,
        minions: [fanchonCopy, oppCopy],
        sides: [
          { minion: fanchonCopy, maneuvers: 1, presses: 1, strike: null },
          { minion: oppCopy, maneuvers: 0, presses: 0, strike: null },
        ],
      },
    }
    expect(formatCombatWindow('combat_before_range')).toBe('Before Range')
    expect(formatCombatWindow('combat_determine_range')).toBe('Determine Range')
    expect(formatCombatWindow('combat_press')).toBe('Press')

    const combatDec = {
      ...fx.decision!,
      window: 'combat_determine_range' as const,
      source: { id: CARD_IDS.dreams },
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_maneuver' as const,
          effects: [{ kind: 'maneuver' as const, range: 'long' as const }],
          text: 'IGNORED',
        },
        { index: 2, kind: 'use_press' as const, text: 'IGNORED' },
      ],
    }
    const inter = computeInteraction(combatDec, combatView, {})
    const direct = getCombatDirectChoices(combatDec, combatView, inter)
    expect(direct.map((o) => o.index)).toEqual([1, 2])
    expect(formatCompactOption(direct[0]!, combatView).label).toBe('Maneuver → Long')
    expect(formatCompactOption(direct[1]!, combatView).label).toBe('Press to Continue')
    expect(getBoardCardChoices(combatDec, combatView, inter)).toEqual([])
  })

  it('formats referendum terms with structured polarity and labels Edge, Card, and Pool votes', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchon = fx.view.seats[2]!.ready[0]!
    const refTerms = formatReferendumTerms(
      {
        caller: 0,
        card: CARD_IDS.krc,
        step: 'polling',
        votes_for: 2,
        votes_against: 0,
        votes: [],
        terms: {
          allocated: [
            {
              to: { kind: 'seat', seat: 2 },
              points: 2,
              effects: [{ kind: 'pool', n: -1 }],
            },
            {
              to: { kind: 'seat', seat: 3 },
              points: 2,
              effects: [{ kind: 'pool', n: -1 }],
            },
          ],
          seats: [2],
          cards: [fanchon.card.copy!],
          clan: 'banu_haqim',
          effects: [{ kind: 'pool', n: 1, on: 'chosen' }],
        },
      },
      fx.view,
      2,
    )
    expect(refTerms).toEqual([
      { label: 'Gain: YOU +1', tone: 'alloc', alert: true },
      { label: 'Burn: YOU -2', tone: 'target', alert: true },
      { label: 'Burn: Seat D -2', tone: 'target', alert: false },
      { label: fanchon.name, tone: 'card', alert: true },
      { label: 'Banu Haqim', tone: 'neutral', alert: false },
    ])

    expect(
      formatCompactOption(
        {
          index: 1,
          kind: 'cast_edge',
          favor: true,
        },
        fx.view,
      ).label,
    ).toBe('Burn Edge: For')
    expect(
      formatCompactOption(
        {
          index: 2,
          kind: 'cast_card_vote',
          favor: false,
        },
        fx.view,
      ).label,
    ).toBe('Card vote: Against')
    expect(
      formatCompactOption(
        {
          index: 3,
          kind: 'cast_card_vote',
          favor: true,
          effects: [{ kind: 'pool', n: -1, cost: true }],
        },
        fx.view,
      ).label,
    ).toBe('1 Pool → For')
  })

  it('formats set_x from structured context, host attachment fallback, and action cards', () => {
    const fx = buildFivePlayerChaosFixture()
    const equipped = fx.view.seats
      .flatMap((s) => s.ready)
      .find((m) => m.cards.length >= 2)!
    const hostCopy = equipped.card.copy!
    const att1 = equipped.cards[0]!.card.copy!
    const att2 = equipped.cards[1]!.card.copy!

    const riderHandDec = {
      ...fx.decision!,
      window: 'rider_terms' as const,
      about: { detail: 'pool_or_hand_cards', n: 1 },
      options: [{ index: 1, kind: 'set_x' as const, amount: 1 }],
    }
    expect(
      formatCompactOption(
        { index: 1, kind: 'set_x', amount: 1, text: 'IGNORED' },
        fx.view,
        { decision: riderHandDec },
      ).label,
    ).toBe('1 hand + 0 pool')
    expect(
      formatCompactOption({ index: 2, kind: 'set_x', amount: 2 }, fx.view).label,
    ).toBe('X = 2')

    const singleAttOnlyDec = {
      ...fx.decision!,
      window: 'action_block' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.magnum, copy: att1 },
          minion: hostCopy,
          text: 'Use Feral Hound: +1 intercept',
        },
      ],
    }
    const interOnly = computeInteraction(singleAttOnlyDec, fx.view, {})
    const clickOnly = clickBoardCopy(singleAttOnlyDec, hostCopy, {}, interOnly)
    expect(clickOnly.kind).toBe('submit')
    if (clickOnly.kind === 'submit') expect(clickOnly.option.index).toBe(1)

    const singleAttDec = {
      ...singleAttOnlyDec,
      options: [
        ...singleAttOnlyDec.options,
        {
          index: 2,
          kind: 'play' as const,
          card: { id: CARD_IDS.freakDrive },
          actor: hostCopy,
        },
      ],
    }
    const inter1 = computeInteraction(singleAttDec, fx.view, {})
    const click1 = clickBoardCopy(singleAttDec, hostCopy, {}, inter1)
    expect(click1.kind).toBe('stage')
    if (click1.kind === 'stage') {
      const staged1 = computeInteraction(singleAttDec, fx.view, click1.stage)
      expect(staged1.step).toBe('mode')
      expect(staged1.modePills).toHaveLength(1)
      expect(staged1.candidateHandIds.has(CARD_IDS.freakDrive)).toBe(true)
      const handPlay = clickHandCard(
        singleAttDec,
        { id: CARD_IDS.freakDrive },
        0,
        click1.stage,
      )
      expect(handPlay.kind).toBe('submit')
      if (handPlay.kind === 'submit') expect(handPlay.option.index).toBe(2)
    }

    const multiAttDec = {
      ...singleAttDec,
      options: [
        ...singleAttDec.options,
        {
          index: 3,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.ivoryBow, copy: att2 },
          minion: hostCopy,
          text: 'Use Bowl of Convergence: +1 intercept',
        },
      ],
    }
    const inter2 = computeInteraction(multiAttDec, fx.view, {})
    const click2 = clickBoardCopy(multiAttDec, hostCopy, {}, inter2)
    expect(click2.kind).toBe('stage')
    if (click2.kind === 'stage') {
      const staged = computeInteraction(multiAttDec, fx.view, click2.stage)
      expect(staged.step).toBe('mode')
      expect(staged.modePills).toHaveLength(2)
      expect(staged.candidateHandIds.has(CARD_IDS.freakDrive)).toBe(true)
      const toggleOff = clickBoardCopy(
        multiAttDec,
        hostCopy,
        click2.stage,
        staged,
      )
      expect(toggleOff).toEqual({ kind: 'stage', stage: {} })
    }

    const upkeepDec = {
      ...fx.decision!,
      window: 'rider_terms' as const,
      source: { id: CARD_IDS.dreams },
      about: { detail: 'pool_or_burn', n: 1 },
      options: [
        { index: 0, kind: 'burn_pool' as const },
        {
          index: 1,
          kind: 'pass' as const,
          effects: [{ kind: 'burn' as const, card: CARD_IDS.dreams }],
        },
      ],
    }
    const upkeepInter = computeInteraction(upkeepDec, fx.view, {})
    expect(
      getBoardCardChoices(upkeepDec, fx.view, upkeepInter).map((o) => o.index),
    ).toEqual([0, 1])

    const actionView = {
      ...fx.view,
      action: {
        seat: 0,
        acting: hostCopy,
        kind: 'bleed' as const,
        step: 'open' as const,
        stealth: 1,
        bleed: 1,
        bleed_target: 1,
      },
    }
    const played = updateActionCards(
      [],
      [
        {
          kind: 'decided',
          decision: 50,
          window: 'action_block',
          seat: 3,
          choice: { index: 1, kind: 'play', card: { id: CARD_IDS.deflection } },
        },
      ],
      actionView,
    )
    expect(played).toEqual([{ key: 50, cardId: CARD_IDS.deflection, seat: 3 }])
    const cleared = updateActionCards(
      played,
      [{ kind: 'action_ends', outcome: 'blocked' } as never],
      actionView,
    )
    expect(cleared).toEqual([])
    expect(updateActionCards(played, [], fx.view)).toEqual([])
  })

  it('handles pass-6 feedback: play vs basic, Dreams/Villein copy, source/target resolution, sticky cancels, Blood Trade merge, press state, and rider_terms', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const m1 = selfSeat.ready[0]!
    const m2 = fx.view.seats[3]!.ready[0]!
    const inPlayCard = selfSeat.in_play[0]!
    const inPlayCopy = inPlayCard.card.copy!

    const eventDec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'play' as const,
          card: { id: CARD_IDS.absimiliardsArmy },
          mode: { index: 0, line: 0 },
        },
        {
          index: 2,
          kind: 'discard' as const,
          card: { id: CARD_IDS.absimiliardsArmy },
          text: "Discard Absimiliard's Army",
        },
      ],
    }
    const evStaged = computeInteraction(eventDec, fx.view, {
      cardId: CARD_IDS.absimiliardsArmy,
      anchorHandId: CARD_IDS.absimiliardsArmy,
    })
    expect(evStaged.modePills.map((p) => p.label)).toEqual([
      'Play',
      'Discard',
    ])

    const unc0 = selfSeat.uncontrolled[0]!
    const unc1 = selfSeat.uncontrolled[1]!
    const dreamsDec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.dreams, copy: inPlayCopy },
          ability: 0,
          abilities: 3,
          effects: [{ kind: 'hand_size' as const, n: 2 }],
          apart: [{ kind: 'hand_size' as const, n: 2 }],
          text: 'IGNORED',
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.dreams, copy: inPlayCopy },
          ability: 2,
          abilities: 3,
          target: { kind: 'card' as const, copy: unc0.card.copy! },
          slot: { seat: 2, slot: 0 },
          effects: [{ kind: 'blood' as const, n: 1, on: 'uncontrolled' as const }],
          apart: [{ kind: 'blood' as const, n: 1, on: 'uncontrolled' as const }],
          text: 'IGNORED',
        },
        {
          index: 3,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.dreams, copy: inPlayCopy },
          ability: 2,
          abilities: 3,
          target: { kind: 'card' as const, copy: unc1.card.copy! },
          slot: { seat: 2, slot: 1 },
          effects: [{ kind: 'blood' as const, n: 1, on: 'uncontrolled' as const }],
          apart: [{ kind: 'blood' as const, n: 1, on: 'uncontrolled' as const }],
          text: 'IGNORED',
        },
      ],
    }
    const dreamsInter = computeInteraction(dreamsDec, fx.view, {
      cardCopy: inPlayCopy,
      anchorCopy: inPlayCopy,
    })
    expect(dreamsInter.modePills.map((p) => p.label)).toContain(
      '+1 blood (uncontrolled)',
    )

    const colonDec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: 100713, copy: inPlayCopy },
          ability: 0,
          target: { kind: 'card' as const, copy: m1.card.copy! },
          effects: [{ kind: 'referendum' as const }],
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          card: { id: 100713, copy: inPlayCopy },
          ability: 0,
          target: { kind: 'card' as const, copy: m2.card.copy! },
          effects: [{ kind: 'referendum' as const }],
        },
      ],
    }
    const colonInter = computeInteraction(colonDec, fx.view, {
      cardCopy: inPlayCopy,
      anchorCopy: inPlayCopy,
    })
    expect(colonInter.modePills).toHaveLength(0)
    expect(colonInter.step).toBe('target')
    const colonMulti = {
      ...colonDec,
      options: [
        ...colonDec.options,
        {
          index: 3,
          kind: 'use_ability' as const,
          card: { id: 100713, copy: inPlayCopy },
          ability: 1,
          text: 'Use Fee Stake: Corte: Other ability',
        },
      ],
    }
    const colonMultiInter = computeInteraction(colonMulti, fx.view, {
      cardCopy: inPlayCopy,
      anchorCopy: inPlayCopy,
    })
    expect(colonMultiInter.modePills[0]?.label).toBe('Call referendum')

    const villeinDec = {
      ...fx.decision!,
      window: 'play_terms' as const,
      source: { id: CARD_IDS.villein },
      options: [
        {
          index: 0,
          kind: 'set_x' as const,
          amount: 2,
          text: 'IGNORED',
          effects: [{ kind: 'blood' as const, n: -2, copy: m1.card.copy! }],
        },
        {
          index: 1,
          kind: 'set_x' as const,
          amount: 3,
          text: 'IGNORED',
          effects: [{ kind: 'blood' as const, n: -3, copy: m1.card.copy! }],
        },
      ],
    }
    expect(
      formatCompactOption(villeinDec.options[0]!, fx.view, {
        decision: villeinDec,
      }).label,
    ).toBe('2 blood')

    // Parity Shift terms distinguish Lose seat vs Gain allocation.
    const parityTerms = formatReferendumTerms(
      {
        caller: 3,
        card: CARD_IDS.parityShift,
        step: 'polling',
        votes_for: 1,
        votes_against: 0,
        votes: [],
        terms: {
          seats: [0],
          allocated: [
            {
              to: { kind: 'seat', seat: 3 },
              points: 3,
              effects: [{ kind: 'pool', n: 1 }],
            },
          ],
          effects: [{ kind: 'pool', n: -3, on: 'chosen', detail: 'allocated' }],
        },
      },
      fx.view,
      1,
    )
    expect(parityTerms).toEqual([
      { label: 'Lose: Seat A -3', tone: 'target', alert: false },
      { label: 'Gain: Seat D +3', tone: 'alloc', alert: false },
    ])

    const srcActionView = {
      ...fx.view,
      action: {
        seat: 2,
        acting: m1.card.copy!,
        kind: 'political' as const,
        step: 'resolved' as const,
        source: inPlayCopy,
        target: { kind: 'card' as const, copy: m2.card.copy! },
        stealth: 0,
      },
      referendum: {
        caller: 2,
        calling: m1.card.copy!,
        card: 100713,
        step: 'polling' as const,
        votes_for: 0,
        votes_against: 0,
        votes: [],
        terms: {},
      },
    }
    expect(resolveReferendumCardId(srcActionView)).toBe(100713)
    expect(resolveActionLabel(srcActionView)).not.toBe('Political Action')
    expect(
      getResolvingCard(null, srcActionView, computeInteraction(null, srcActionView, {})),
    ).toEqual({ id: 100713, tag: 'VOTE' })
    expect(
      formatReferendumTerms(srcActionView.referendum, srcActionView, 2),
    ).toEqual([{ label: m2.name, tone: 'card', alert: false }])

    const bloodHuntView = {
      ...fx.view,
      action: {
        seat: 2,
        acting: m1.card.copy!,
        kind: 'diablerie' as const,
        step: 'diablerie' as const,
        source: inPlayCopy,
        target: { kind: 'card' as const, copy: m2.card.copy! },
        stealth: 0,
      },
      referendum: {
        caller: 2,
        calling: null,
        step: 'polling' as const,
        votes_for: 0,
        votes_against: 0,
        votes: [],
        terms: {},
      },
    }
    expect(resolveReferendumCardId(bloodHuntView)).toBeNull()
    expect(
      formatReferendumTerms(bloodHuntView.referendum, bloodHuntView, 2),
    ).toEqual([])

    const anteDec = {
      ...fx.decision!,
      window: 'rider_terms' as const,
      source: { id: inPlayCard.card.id!, copy: inPlayCopy },
      options: [
        { index: 0, kind: 'burn_pool' as const, text: 'Burn 1 pool' },
        {
          index: 1,
          kind: 'choose_minion' as const,
          minion: m1.card.copy!,
          text: `Burn ${m1.name} to burn Antediluvian Awakening`,
        },
      ],
    }
    const anteInter = computeInteraction(anteDec, fx.view, {})
    expect(anteInter.sourceCopy).toBe(inPlayCopy)
    expect(
      getBoardCardChoices(anteDec, fx.view, anteInter).map((o) => o.index),
    ).toEqual([0, 1])

    const canceledTray = updateActionCards(
      [],
      [
        {
          kind: 'decided',
          decision: 14,
          window: 'card_as_played',
          seat: 0,
          choice: { index: 1, kind: 'play', card: { id: CARD_IDS.deflection } },
        },
        {
          kind: 'canceled',
          seat: 2,
          card: { id: CARD_IDS.dreams },
        },
      ],
      fx.view,
      2,
    )
    expect(canceledTray).toHaveLength(2)
    expect(canceledTray[1]!.canceled).toBe(true)
    const afterHumanAct = updateActionCards(
      canceledTray,
      [
        {
          kind: 'decided',
          decision: 15,
          window: 'influence_transfers',
          seat: 2,
          choice: { index: 1, kind: 'transfer', slot: { seat: 2, slot: 0 } },
        },
      ],
      fx.view,
      2,
    )
    expect(afterHumanAct).toEqual([])

    const dir = new Map()
    indexTableViewCopies(dir, fx.view)
    const bloodLog = appendEventsToLog(
      [],
      [
        {
          kind: 'blood',
          minion: m1.card.copy!,
          delta: -1,
          blood: 4,
          cause: { kind: 'effect', card: { id: CARD_IDS.dreams } },
        },
        {
          kind: 'blood',
          minion: m2.card.copy!,
          delta: 1,
          blood: 5,
          cause: { kind: 'effect', card: { id: CARD_IDS.dreams } },
        },
      ],
      { copies: dir },
    )
    expect(bloodLog).toHaveLength(1)
    expect(
      bloodLog[0]!.tokens.some((t) => t.kind === 'card' && t.name === m1.name),
    ).toBe(true)
    expect(
      bloodLog[0]!.tokens.some((t) => t.kind === 'card' && t.name === m2.name),
    ).toBe(true)

    const bloodLogRev = appendEventsToLog(
      [],
      [
        {
          kind: 'blood',
          minion: m2.card.copy!,
          delta: 1,
          blood: 5,
          cause: { kind: 'effect', card: { id: CARD_IDS.dreams } },
        },
        {
          kind: 'blood',
          minion: m1.card.copy!,
          delta: -1,
          blood: 4,
          cause: { kind: 'effect', card: { id: CARD_IDS.dreams } },
        },
      ],
      { copies: dir },
    )
    expect(bloodLogRev).toHaveLength(1)
    expect(bloodLogRev[0]!.tokens[0]).toMatchObject({ kind: 'card', name: m1.name })
    expect(bloodLogRev[0]!.tokens[2]).toMatchObject({ kind: 'card', name: m2.name })

    const pCard = updateCombatPressState(
      'none',
      [
        {
          kind: 'decided',
          decision: 211,
          window: 'combat_press',
          seat: 1,
          choice: {
            index: 2,
            kind: 'play',
            card: { id: CARD_IDS.grapple },
            effects: [{ kind: 'press' }],
          },
        },
      ],
      null,
    )
    expect(pCard).toBe('continue')
    expect(
      updateCombatPressState(pCard, [{ kind: 'undone', seat: 1, to: 210 }], null),
    ).toBe('none')

    const p1 = updateCombatPressState(
      'none',
      [
        {
          kind: 'decided',
          decision: 212,
          window: 'combat_press',
          seat: 1,
          choice: { index: 1, kind: 'use_press' },
        },
      ],
      null,
    )
    expect(p1).toBe('continue')
    const p2 = updateCombatPressState(
      p1,
      [
        {
          kind: 'decided',
          decision: 213,
          window: 'combat_press',
          seat: 2,
          choice: { index: 1, kind: 'use_press' },
        },
      ],
      null,
    )
    expect(p2).toBe('canceled')
    expect(
      formatCompactOption(
        { index: 1, kind: 'use_press' },
        fx.view,
        { combatPressState: p1 },
      ).label,
    ).toBe('Press to End')
    expect(
      formatCompactOption(
        { index: 1, kind: 'use_press' },
        fx.view,
        { combatPressState: 'none' },
      ).label,
    ).toBe('Press to Continue')
  })

  it('renders Louvre abilities, Iron Fist polarity, Grand Ball slots, and mandatory prompt cues without opt.text', () => {
    const fx = buildFivePlayerChaosFixture()
    const m1 = fx.view.seats[2]!.ready[0]!
    const m2 = fx.view.seats[2]!.ready[1]!
    const louvreCopy = fx.view.seats[2]!.in_play[0]!.card.copy!

    // The Louvre, Paris: mode pills distinguish Toreador vs any target.
    const louvreDec = {
      ...fx.decision!,
      window: 'minion_phase' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: 101134, copy: louvreCopy },
          ability: 0,
          abilities: 3,
          target: { kind: 'card' as const, copy: m1.card.copy! },
          text: 'IGNORED_TEXT_1',
          effects: [
            { kind: 'lock' as const, on: 'card' as const, cost: true },
            { kind: 'lock' as const, on: 'target' as const },
          ],
          apart: [{ kind: 'lock' as const, on: 'target' as const }],
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          card: { id: 101134, copy: louvreCopy },
          ability: 1,
          abilities: 3,
          target: { kind: 'card' as const, copy: m2.card.copy! },
          text: 'IGNORED_TEXT_2',
          effects: [
            { kind: 'lock' as const, on: 'card' as const, cost: true },
            { kind: 'lock' as const, on: 'target' as const, clan: 'toreador' },
          ],
          apart: [{ kind: 'lock' as const, on: 'target' as const, clan: 'toreador' }],
        },
      ],
    }
    const louvreInit = computeInteraction(louvreDec, fx.view, {})
    const louvreClick = clickBoardCopy(louvreDec, louvreCopy, {}, louvreInit)
    expect(louvreClick.kind).toBe('stage')
    if (louvreClick.kind === 'stage') {
      const staged = computeInteraction(louvreDec, fx.view, louvreClick.stage)
      expect(staged.step).toBe('mode')
      expect(staged.modePills.map((p) => p.label)).toEqual([
        'Lock target',
        'Lock Toreador',
      ])
    }

    // Camarilla's Iron Fist: allocation polarity and chosen gain vs burn.
    const ironFistAllocDec = {
      ...fx.decision!,
      window: 'referendum_terms' as const,
      source: { id: 100287 },
      options: [],
      allocation: {
        points: 3,
        min_nonzero: 1,
        recipients: [
          { to: { kind: 'seat' as const, seat: 0 }, effects: [{ kind: 'pool' as const, n: -1 }] },
          { to: { kind: 'seat' as const, seat: 1 }, effects: [{ kind: 'pool' as const, n: -1 }] },
        ],
      },
    }
    expect(formatAllocationSummary(ironFistAllocDec.allocation, ironFistAllocDec, 2)).toBe(
      'Allocate 3 pool burned',
    )
    const ironFistInter = computeInteraction(ironFistAllocDec, fx.view, {})
    expect(getMandatoryPromptCue(ironFistAllocDec, fx.view, ironFistInter, 2)).toMatchObject({
      badge: 'ALLOCATE',
      text: 'Allocate 3 pool burned',
    })

    // Parity Shift allocation summary states pool gained from chosen seat.
    const parityAllocDec = {
      ...fx.decision!,
      window: 'referendum_terms' as const,
      source: { id: CARD_IDS.parityShift },
      about: { seat: 0 },
      options: [],
      allocation: {
        points: 3,
        min_nonzero: 1,
        recipients: [
          { to: { kind: 'seat' as const, seat: 2 }, effects: [{ kind: 'pool' as const, n: 1 }] },
        ],
      },
    }
    expect(formatAllocationSummary(parityAllocDec.allocation, parityAllocDec, 2)).toBe(
      'Allocate 3 pool gained from Seat A',
    )

    // Toreador Grand Ball step 1 (target lock) vs step 2 (play_terms).
    const grandBallStep1 = {
      ...fx.decision!,
      window: 'master_phase' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'play' as const,
          card: { id: 101988 },
          target: { kind: 'card' as const, copy: m1.card.copy! },
          effects: [
            { kind: 'lock' as const, on: 'target' as const, clan: 'toreador' },
            { kind: 'role' as const, role: 'does_not_unlock' as const, on: 'target' as const },
          ],
        },
        {
          index: 2,
          kind: 'play' as const,
          card: { id: 101988 },
          target: { kind: 'card' as const, copy: m2.card.copy! },
          effects: [
            { kind: 'lock' as const, on: 'target' as const, clan: 'toreador' },
            { kind: 'role' as const, role: 'does_not_unlock' as const, on: 'target' as const },
          ],
        },
      ],
    }
    const gbStaged = computeInteraction(grandBallStep1, fx.view, { cardId: 101988 })
    expect(gbStaged.step).toBe('target')
    expect(formatDecisionPrompt(grandBallStep1, fx.view, gbStaged, 2)).toBe(
      'Pick Toreador to lock (does not unlock)',
    )

    const grandBallStep2 = {
      ...fx.decision!,
      window: 'play_terms' as const,
      source: { id: 101988 },
      about: { detail: 'second_unblockable_non_bleed', clan: 'toreador' },
      options: [
        { index: 0, kind: 'choose_minion' as const, minion: m1.card.copy! },
        { index: 1, kind: 'choose_minion' as const, minion: m2.card.copy! },
      ],
    }
    const gbStep2Inter = computeInteraction(grandBallStep2, fx.view, {})
    expect(getMandatoryPromptCue(grandBallStep2, fx.view, gbStep2Inter, 2)).toMatchObject({
      badge: 'CHOOSE',
      text: 'Choose Toreador (non-bleed unblockable)',
    })

    // Camarilla's Iron Fist step 1 target selection (who gains 1 pool).
    const ironFistStep1 = {
      ...fx.decision!,
      window: 'referendum_terms' as const,
      source: { id: 100287 },
      about: { detail: 'gains_pool', n: 1 },
      options: [
        { index: 0, kind: 'choose_seat' as const, target: { kind: 'seat' as const, seat: 0 } },
        { index: 1, kind: 'choose_seat' as const, target: { kind: 'seat' as const, seat: 1 } },
      ],
    }
    const ifStep1Inter = computeInteraction(ironFistStep1, fx.view, {})
    expect(getMandatoryPromptCue(ironFistStep1, fx.view, ifStep1Inter, 2)).toMatchObject({
      badge: 'CHOOSE',
      text: 'Choose seat who gains 1 pool',
    })

    // Mandatory discard shows DISCARD cue; optional passable shows null.
    const mandatoryDiscard = {
      ...fx.decision!,
      window: 'discard_phase' as const,
      options: [{ index: 0, kind: 'discard' as const, card: { id: CARD_IDS.govern } }],
    }
    const discInter = computeInteraction(mandatoryDiscard, fx.view, {})
    expect(getMandatoryPromptCue(mandatoryDiscard, fx.view, discInter, 2)).toEqual({
      badge: 'DISCARD',
      sourceName: null,
      text: 'Discard a card from your hand',
    })

    const optionalInter = computeInteraction(fx.decision!, fx.view, {})
    expect(optionalInter.passOption).not.toBeNull()
    expect(getMandatoryPromptCue(fx.decision!, fx.view, optionalInter, 2)).toBeNull()
  })

  it('keeps vampire ability targets glowing when another own vampire targets that vampire', () => {
    const fx = buildFivePlayerChaosFixture()
    const villonCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const modiusCopy = fx.view.seats[2]!.ready[1]!.card.copy!
    const silvianCopy = fx.view.seats[2]!.ready[2]!.card.copy!
    const alineCopy = fx.view.seats[3]!.ready[0]!.card.copy!

    const dec = {
      ...fx.decision!,
      window: 'unlock_abilities' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_ability' as const,
          minion: villonCopy,
          ability: 0,
          user: { kind: 'minion' as const, copy: villonCopy },
          target: { kind: 'card' as const, copy: alineCopy },
          text: 'Use François Villon on Aline Gädeke',
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          minion: villonCopy,
          ability: 0,
          user: { kind: 'minion' as const, copy: villonCopy },
          target: { kind: 'card' as const, copy: modiusCopy },
          text: 'Use François Villon on Modius',
        },
        {
          index: 3,
          kind: 'use_ability' as const,
          minion: villonCopy,
          ability: 0,
          user: { kind: 'minion' as const, copy: villonCopy },
          target: { kind: 'card' as const, copy: silvianCopy },
          text: 'Use François Villon on Silvian Popescu',
        },
        {
          index: 4,
          kind: 'use_ability' as const,
          minion: silvianCopy,
          ability: 0,
          user: { kind: 'minion' as const, copy: silvianCopy },
          target: { kind: 'card' as const, copy: villonCopy },
          text: 'Use Silvian Popescu on François Villon',
        },
      ],
    }

    const init = computeInteraction(dec, fx.view, {})
    expect(init.usableCopies.has(villonCopy)).toBe(true)
    expect(init.usableCopies.has(silvianCopy)).toBe(true)
    expect(init.usableCopies.has(alineCopy)).toBe(false)

    // Clicking Villon stages only Villon's ability, not Silvian's.
    const stagedVillon = clickBoardCopy(dec, villonCopy, {}, init)
    expect(stagedVillon.kind).toBe('stage')
    if (stagedVillon.kind !== 'stage') return

    const afterVillon = computeInteraction(dec, fx.view, stagedVillon.stage)
    expect(afterVillon.step).toBe('target')
    expect(afterVillon.candidateCopies.has(alineCopy)).toBe(true)
    expect(afterVillon.candidateCopies.has(modiusCopy)).toBe(true)
    expect(afterVillon.candidateCopies.has(silvianCopy)).toBe(true)
    expect(afterVillon.candidateCopies.has(villonCopy)).toBe(false)

    const pickAline = clickBoardCopy(dec, alineCopy, stagedVillon.stage, afterVillon)
    expect(pickAline.kind).toBe('submit')
    if (pickAline.kind === 'submit') {
      expect(pickAline.option.index).toBe(1)
    }

    const pickSilvianAsTarget = clickBoardCopy(dec, silvianCopy, stagedVillon.stage, afterVillon)
    expect(pickSilvianAsTarget.kind).toBe('submit')
    if (pickSilvianAsTarget.kind === 'submit') {
      expect(pickSilvianAsTarget.option.index).toBe(3)
    }

    // Clicking Silvian directly submits Silvian's own ability alone.
    const clickSilvian = clickBoardCopy(dec, silvianCopy, {}, init)
    expect(clickSilvian.kind).toBe('submit')
    if (clickSilvian.kind === 'submit') {
      expect(clickSilvian.option.index).toBe(4)
    }
  })

  it('names and highlights torporized targets on Rescue and other torpor-targeted actions', () => {
    const fx = buildFivePlayerChaosFixture()
    const oppSeat = fx.view.seats[1]!
    const selfSeat = fx.view.seats[2]!
    const rescuer = oppSeat.ready[0]!
    const oppTorpor = oppSeat.torpor[0] ?? {
      ...oppSeat.ready[1]!,
      card: { ...oppSeat.ready[1]!.card, copy: 901 },
    }
    const selfBlocker = selfSeat.ready[0]!
    const selfTorpor = selfSeat.torpor[0]!

    const viewWithOppTorpor = {
      ...fx.view,
      seats: fx.view.seats.map((s) =>
        s.seat === oppSeat.seat
          ? {
              ...s,
              ready: s.ready.filter((m) => m.card.copy !== oppTorpor.card.copy),
              torpor: [oppTorpor],
            }
          : s,
      ),
      action: {
        seat: oppSeat.seat,
        acting: rescuer.card.copy!,
        kind: 'rescue' as const,
        step: 'open' as const,
        target: { kind: 'card' as const, copy: oppTorpor.card.copy! },
        stealth: 1,
      },
    }

    const blockDec = {
      ...fx.decision!,
      seat: selfSeat.seat,
      window: 'action_block' as const,
      options: [
        { index: 0, kind: 'pass' as const, text: 'Pass' },
        {
          index: 1,
          kind: 'declare_block' as const,
          minion: selfBlocker.card.copy!,
          text: `Block with ${selfBlocker.name}`,
        },
      ],
    }

    const blockInter = computeInteraction(blockDec, viewWithOppTorpor, {})
    expect(resolveActionLabel(viewWithOppTorpor)).toBe('Rescue from Torpor')
    const oppTarget = resolveActionTarget(viewWithOppTorpor, selfSeat.seat)
    expect(oppTarget).toEqual({
      label: `${oppTorpor.name} (${seatLetter(oppSeat.seat)})`,
      shortLabel: oppTorpor.name,
      alert: false,
      cardId: oppTorpor.card.id ?? null,
      copy: oppTorpor.card.copy!,
      minion: oppTorpor,
      inTorpor: true,
    })
    expect(getCardRim(oppTorpor.card.copy!, blockInter, viewWithOppTorpor)).toBe('target')
    expect(getCardRim(selfBlocker.card.copy!, blockInter, viewWithOppTorpor)).toBe('block')

    // Target highlight persists during resolution when no decision is active.
    const resolvingView = {
      ...viewWithOppTorpor,
      action: { ...viewWithOppTorpor.action, step: 'resolved' as const },
    }
    const resolvedInter = computeInteraction(null, resolvingView, {})
    expect(getCardRim(oppTorpor.card.copy!, resolvedInter, resolvingView)).toBe('target')
    expect(resolveActionTarget(resolvingView, selfSeat.seat)?.shortLabel).toBe(oppTorpor.name)

    // Event log names the rescued vampire when ActionStarts carries target.
    const copies: CopyDirectory = new Map()
    indexTableViewCopies(copies, viewWithOppTorpor)
    const logEntries = appendEventsToLog(
      [],
      [
        {
          kind: 'action_starts',
          seat: oppSeat.seat,
          acting: rescuer.card,
          minion: 'vampire',
          action: {
            kind: 'rescue',
            target: { kind: 'card', copy: oppTorpor.card.copy! },
          },
        },
      ],
      { copies },
    )
    expect(logEntries).toHaveLength(1)
    expect(
      logEntries[0]!.tokens
        .map((t) => (t.kind === 'card' ? t.name : t.kind === 'text' ? t.text : ''))
        .join(''),
    ).toContain(`@ ${oppTorpor.name}`)

    // Self Rescue during rescue_cost: non-alert target, prompt names target.
    const selfRescueView = {
      ...fx.view,
      action: {
        seat: selfSeat.seat,
        acting: selfBlocker.card.copy!,
        kind: 'rescue' as const,
        step: 'announced' as const,
        target: { kind: 'card' as const, copy: selfTorpor.card.copy! },
        stealth: 1,
      },
    }
    const rescueCostDec = {
      ...fx.decision!,
      seat: selfSeat.seat,
      window: 'rescue_cost' as const,
      options: [
        { index: 0, kind: 'pay_rescue' as const, amount: 2, text: 'The rescuer pays 2 blood' },
        { index: 1, kind: 'pay_rescue' as const, amount: 1, text: 'The rescuer pays 1 blood' },
      ],
    }
    const costInter = computeInteraction(rescueCostDec, selfRescueView, {})
    expect(resolveActionTarget(selfRescueView, selfSeat.seat)).toEqual({
      label: selfTorpor.name,
      shortLabel: selfTorpor.name,
      alert: false,
      cardId: selfTorpor.card.id ?? null,
      copy: selfTorpor.card.copy!,
      minion: selfTorpor,
      inTorpor: true,
    })
    expect(formatDecisionPrompt(rescueCostDec, selfRescueView, costInter, selfSeat.seat)).toBe(
      `Rescue ${selfTorpor.name}: choose blood split`,
    )
    expect(getMandatoryPromptCue(rescueCostDec, selfRescueView, costInter, selfSeat.seat)?.text).toBe(
      `Rescue ${selfTorpor.name}: choose blood split`,
    )

    // Opponent Diablerie on viewer's torporized vampire alerts and glows.
    const diablerieView = {
      ...fx.view,
      action: {
        seat: oppSeat.seat,
        acting: rescuer.card.copy!,
        kind: 'diablerie' as const,
        step: 'open' as const,
        target: { kind: 'card' as const, copy: selfTorpor.card.copy! },
        stealth: 0,
      },
    }
    const diablerieTarget = resolveActionTarget(diablerieView, selfSeat.seat)
    expect(diablerieTarget?.alert).toBe(true)
    expect(diablerieTarget?.inTorpor).toBe(true)
    expect(getCardRim(selfTorpor.card.copy!, blockInter, diablerieView)).toBe('target')
  })

  it('caps per-recipient allocation increments to preserve min_nonzero and reports the requirement', () => {
    const krcAlloc = {
      points: 4,
      min_nonzero: 2,
      recipients: [
        { to: { kind: 'seat' as const, seat: 0 }, cap: null, effects: [{ kind: 'pool' as const, n: -1 }] },
        { to: { kind: 'seat' as const, seat: 1 }, cap: null, effects: [{ kind: 'pool' as const, n: -1 }] },
        { to: { kind: 'seat' as const, seat: 2 }, cap: 2, effects: [{ kind: 'pool' as const, n: -1 }] },
        { to: { kind: 'seat' as const, seat: 3 }, cap: null, effects: [{ kind: 'pool' as const, n: -1 }] },
      ],
    }

    // With 0 nonzero and min_nonzero=2, uncapped seats cap at points - 1 = 3.
    expect(maxAllocationForRecipient(krcAlloc, [0, 0, 0, 0], 0)).toBe(3)
    expect(maxAllocationForRecipient(krcAlloc, [0, 0, 0, 0], 2)).toBe(2)
    expect(allocationMinNonzeroHint(krcAlloc, [0, 0, 0, 0])).toBe(
      'At least 2 recipients required (0/2)',
    )

    // At 3 points, seat 0 cannot take the last point, while other seats can.
    expect(canIncrementAllocation(krcAlloc, [3, 0, 0, 0], 0)).toBe(false)
    expect(canIncrementAllocation(krcAlloc, [3, 0, 0, 0], 1)).toBe(true)
    expect(isAllocationValid(krcAlloc, [3, 0, 0, 0])).toBe(false)
    expect(allocationMinNonzeroHint(krcAlloc, [3, 0, 0, 0])).toBe(
      'At least 2 recipients required (1/2)',
    )

    // Giving seat 1 a point satisfies min_nonzero=2 and enables Confirm.
    expect(isAllocationValid(krcAlloc, [3, 1, 0, 0])).toBe(true)
    expect(allocationMinNonzeroHint(krcAlloc, [3, 1, 0, 0])).toBeNull()

    // With min_nonzero=3 and 4 points, first caps at 2 and second at 1.
    const threeWayAlloc = {
      points: 4,
      min_nonzero: 3,
      recipients: [
        { to: { kind: 'seat' as const, seat: 0 }, cap: null },
        { to: { kind: 'seat' as const, seat: 1 }, cap: null },
        { to: { kind: 'seat' as const, seat: 2 }, cap: null },
        { to: { kind: 'seat' as const, seat: 3 }, cap: null },
      ],
    }
    expect(maxAllocationForRecipient(threeWayAlloc, [0, 0, 0, 0], 0)).toBe(2)
    expect(canIncrementAllocation(threeWayAlloc, [2, 0, 0, 0], 0)).toBe(false)
    expect(canIncrementAllocation(threeWayAlloc, [2, 0, 0, 0], 1)).toBe(true)
    expect(canIncrementAllocation(threeWayAlloc, [2, 1, 0, 0], 0)).toBe(false)
    expect(canIncrementAllocation(threeWayAlloc, [2, 1, 0, 0], 1)).toBe(false)
    expect(canIncrementAllocation(threeWayAlloc, [2, 1, 0, 0], 2)).toBe(true)
    expect(isAllocationValid(threeWayAlloc, [2, 1, 1, 0])).toBe(true)
    expect(allocationMinNonzeroHint(threeWayAlloc, [2, 1, 1, 0])).toBeNull()

    // min_nonzero <= 1 imposes no split cap or requirement hint.
    const singleAlloc = {
      points: 3,
      min_nonzero: 1,
      recipients: [
        { to: { kind: 'seat' as const, seat: 0 }, cap: null },
        { to: { kind: 'seat' as const, seat: 1 }, cap: null },
      ],
    }
    expect(maxAllocationForRecipient(singleAlloc, [0, 0], 0)).toBe(3)
    expect(canIncrementAllocation(singleAlloc, [2, 0], 0)).toBe(true)
    expect(isAllocationValid(singleAlloc, [3, 0])).toBe(true)
    expect(allocationMinNonzeroHint(singleAlloc, [0, 0])).toBeNull()
  })

  it('renders low-impact rim only when all legal options for a card are low_impact while keeping full glow for meaningful, block, staged, and choice cards', () => {
    const fixture = buildFivePlayerChaosFixture()
    const view = fixture.view
    const seatIdx = fixture.decision!.seat
    const selfSeat = view.seats[seatIdx]!
    const m0 = selfSeat.ready[0]!
    const m1 = selfSeat.ready[1]!
    const m0Copy = m0.card.copy!
    const m1Copy = m1.card.copy!
    const lowHandId = CARD_IDS.deflection
    const mixedHandId = CARD_IDS.govern
    const meaningfulHandId = CARD_IDS.dreams

    const decision = {
      decision: 99,
      seat: seatIdx,
      window: 'action_block' as const,
      undo: false,
      view,
      options: [
        // Hand card with only a low_impact option (e.g. Scobax [str] /
        // Elder Imp [OBF] / out-of-moment wake).
        {
          index: 0,
          kind: 'play' as const,
          card: { id: lowHandId },
          actor: m0Copy,
          low_impact: true,
        },
        // Hand card with both a low_impact mode and a meaningful mode stays
        // 'usable'.
        {
          index: 1,
          kind: 'play' as const,
          card: { id: mixedHandId },
          actor: m1Copy,
          mode: { index: 0, line: 0, disciplines: [] },
          low_impact: true,
        },
        {
          index: 2,
          kind: 'play' as const,
          card: { id: mixedHandId },
          actor: m1Copy,
          mode: { index: 1, line: 1, disciplines: [] },
        },
        // Meaningful hand card
        {
          index: 3,
          kind: 'play' as const,
          card: { id: meaningfulHandId },
          actor: m1Copy,
        },
        { index: 4, kind: 'pass' as const },
      ],
    }

    const base = computeInteraction(decision, view, {})
    expect(base.usableHandIds.has(lowHandId)).toBe(true)
    expect(base.lowImpactHandIds.has(lowHandId)).toBe(true)
    expect(base.lowImpactHandIds.has(mixedHandId)).toBe(false)
    expect(base.lowImpactHandIds.has(meaningfulHandId)).toBe(false)
    expect(getHandCardRim(lowHandId, 0, base)).toBe('low-impact')
    expect(getHandCardRim(mixedHandId, 1, base)).toBe('usable')
    expect(getHandCardRim(meaningfulHandId, 2, base)).toBe('usable')

    // m0 only has a low_impact play -> 'low-impact'; m1 has meaningful plays
    // -> 'usable'.
    expect(getCardRim(m0Copy, base, view)).toBe('low-impact')
    expect(getCardRim(m1Copy, base, view)).toBe('usable')

    // Staging m0 keeps 'staged' on m0 and 'candidate' glow on choice hand
    // cards even if low_impact.
    const stagedM0 = computeInteraction(decision, view, { cardCopy: m0Copy })
    expect(getCardRim(m0Copy, stagedM0, view)).toBe('staged')
    expect(getHandCardRim(lowHandId, 0, stagedM0)).toBe('candidate')

    // Staging the low-impact hand card itself keeps 'staged' glow
    const stagedHand = computeInteraction(decision, view, { cardId: lowHandId, anchorHandId: lowHandId, anchorHandIdx: 0 })
    expect(getHandCardRim(lowHandId, 0, stagedHand)).toBe('staged')

    // Adding a declare_block option on m0 gives it 'block' rim even alongside
    // a low_impact play.
    const withBlock = computeInteraction(
      {
        ...decision,
        options: [
          ...decision.options,
          { index: 5, kind: 'declare_block' as const, minion: m0Copy },
        ],
      },
      view,
      {},
    )
    expect(getCardRim(m0Copy, withBlock, view)).toBe('block')
  })

  it('excludes press-granting abilities like Mob Connections from isCombatPressChoice so use_press shows Press to Continue', () => {
    const mobConnectionsChoice = {
      index: 0,
      kind: 'use_ability' as const,
      card: { id: 101222, copy: 77, crypt: false },
      effects: [
        { kind: 'lock' as const },
        { kind: 'press' as const, detail: 'continue' },
      ],
    }
    const endBankChoice = {
      index: 1,
      kind: 'play' as const,
      card: { id: 100001, copy: 78, crypt: false },
      effects: [{ kind: 'press' as const, detail: 'end' }],
    }
    const directCardPress = {
      index: 2,
      kind: 'play' as const,
      card: { id: 100002, copy: 79, crypt: false },
      effects: [{ kind: 'press' as const }],
    }
    const usePress = { index: 3, kind: 'use_press' as const }

    expect(isCombatPressChoice('combat_press', mobConnectionsChoice)).toBe(false)
    expect(isCombatPressChoice('combat_press', endBankChoice)).toBe(false)
    expect(isCombatPressChoice('combat_press', directCardPress)).toBe(true)
    expect(isCombatPressChoice('combat_press', usePress)).toBe(true)

    // Using Mob Connections in combat_press keeps state at 'none'.
    const afterGrant = updateCombatPressState(
      'none',
      [{ kind: 'decided', decision: 80, seat: 0, window: 'combat_press', choice: mobConnectionsChoice }],
      null,
    )
    expect(afterGrant).toBe('none')
    expect(
      formatCompactOption(usePress, null, { combatPressState: afterGrant }).label,
    ).toBe('Press to Continue')

    // Log also reports 'presses to continue' after Mob Connections + use_press.
    const log = formatEventsToLog([
      { kind: 'decided', decision: 80, seat: 0, window: 'combat_press', choice: mobConnectionsChoice },
      { kind: 'decided', decision: 81, seat: 0, window: 'combat_press', choice: usePress },
    ])
    const pressLine = log.find((e) => e.kind === 'combat')
    expect(pressLine?.tokens.some((t) => t.kind === 'delta' && t.text === 'presses to continue')).toBe(true)

    // Direct Effect::Press still flips state to 'continue'.
    const afterDirect = updateCombatPressState(
      'none',
      [{ kind: 'decided', decision: 82, seat: 0, window: 'combat_press', choice: directCardPress }],
      null,
    )
    expect(afterDirect).toBe('continue')
    expect(
      formatCompactOption(usePress, null, { combatPressState: afterDirect }).label,
    ).toBe('Press to End')
  })

  it('formats Choice::Slot discipline picks with icons and names in interaction and log', () => {
    const fx = buildFivePlayerChaosFixture()
    const slotOpt = { index: 0, kind: 'slot' as const, value: 'ani' }
    const dec = {
      decision: 286,
      seat: 0,
      window: 'resolution_choice' as const,
      purpose: 'beast_disciplines' as const,
      undo: false,
      view: fx.view,
      options: [slotOpt, { index: 1, kind: 'slot' as const, value: 'for' }],
    }
    expect(formatCompactOption(slotOpt, null, { decision: dec }).label).toBe('Animalism')
    expect(describeOption(slotOpt, null, dec)).toBe('Animalism')
    expect(optionDisciplineIcons(slotOpt)).toEqual([{ discipline: 'ani', superior: false }])
    expect(formatDecisionPrompt(dec, null, computeInteraction(dec, null, {}), 0)).toBe(
      'Choose a discipline for The Great Beast',
    )

    const log = formatEventsToLog([
      { kind: 'decided', decision: 286, seat: 0, window: 'resolution_choice', choice: slotOpt },
    ])
    expect(log).toHaveLength(1)
    expect(log[0]!.tokens).toContainEqual({ kind: 'disc', code: 'ani', superior: false })
    expect(log[0]!.tokens.some((t) => t.kind === 'text' && t.text.includes('Animalism'))).toBe(true)
  })

  it('labels Pass dynamically for Anarch Convert entry and surfaces clear prompts', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const targetMinion = selfSeat.ready[0]!

    // d174: choose vampire to become Anarch, or keep Anarch Convert in play.
    const d174 = {
      decision: 174,
      seat: selfSeat.seat,
      window: 'resolution_choice' as const,
      purpose: 'anarch_convert' as const,
      source: { id: 200076, copy: 990, crypt: true },
      about: { minion: 990 },
      undo: false,
      view: fx.view,
      options: [
        {
          index: 0,
          kind: 'choose_minion' as const,
          minion: targetMinion.card.copy!,
          effects: [{ kind: 'role' as const, role: 'anarch' as const, on: 'chosen' as const }],
        },
        { index: 1, kind: 'pass' as const },
      ],
    }
    const inter174 = computeInteraction(d174, fx.view, {})
    expect(formatPassOption(inter174.passOption!, fx.view, d174).label).toBe('Keep him in play')
    expect(formatDecisionPrompt(d174, fx.view, inter174, selfSeat.seat)).toBe(
      'Choose a vampire to become Anarch, or keep him in play',
    )

    // d175: move blood to a vampire, or pass to gain 1 pool.
    const d175 = {
      decision: 175,
      seat: selfSeat.seat,
      window: 'resolution_choice' as const,
      purpose: 'anarch_convert' as const,
      source: { id: 200076, copy: 990, crypt: true },
      about: { minion: 990, detail: 'chosen' },
      undo: false,
      view: fx.view,
      options: [
        { index: 0, kind: 'choose_minion' as const, minion: targetMinion.card.copy! },
        {
          index: 1,
          kind: 'pass' as const,
          effects: [{ kind: 'pool' as const, n: 1 }],
        },
      ],
    }
    const inter175 = computeInteraction(d175, fx.view, {})
    expect(formatPassOption(inter175.passOption!, fx.view, d175).label).toBe('Gain 1 pool')
    expect(formatDecisionPrompt(d175, fx.view, inter175, selfSeat.seat)).toBe(
      'Gain 1 pool or draw 1 card from your crypt',
    )
  })

  it('surfaces continue_action in globalOptions/resolving card and shortens on-card contest labels', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const actor = selfSeat.ready[0]!
    const viewWithAction = {
      ...fx.view,
      action: {
        seat: selfSeat.seat,
        acting: actor.card.copy!,
        kind: 'bleed' as const,
        step: 'after_combat' as const,
        card: { id: CARD_IDS.govern, copy: 912, crypt: false },
        stealth: 1,
      },
    }
    const contOpt = {
      index: 0,
      kind: 'continue_action' as const,
      actor: actor.card.copy!,
    }
    const dec = {
      decision: 152,
      seat: selfSeat.seat,
      window: 'action_after_combat' as const,
      undo: false,
      view: viewWithAction,
      options: [contOpt, { index: 1, kind: 'pass' as const }],
    }
    const inter = computeInteraction(dec, viewWithAction, {})
    expect(inter.globalOptions.map((o) => o.kind)).toContain('continue_action')
    expect(getBoardCardChoices(dec, viewWithAction, inter).map((o) => o.kind)).toContain(
      'continue_action',
    )

    // Concise on-card contest labels vs card-named stage labels.
    const payOpt = {
      index: 0,
      kind: 'pay_contest' as const,
      card: { id: CARD_IDS.dreams, copy: 500, crypt: false },
    }
    const yieldOpt = {
      index: 1,
      kind: 'yield_contest' as const,
      card: { id: CARD_IDS.dreams, copy: 500, crypt: false },
    }
    expect(formatCompactOption(payOpt, fx.view).label).toBe('Contest: Pay')
    expect(formatCompactOption(yieldOpt, fx.view).label).toBe('Contest: Yield')
    expect(formatCompactOption(payOpt, fx.view, { includeCardName: true }).label).toMatch(
      /^Contest: Pay \(/,
    )
    expect(formatCompactOption(yieldOpt, fx.view, { includeCardName: true }).label).toMatch(
      /^Contest: Yield \(/,
    )
  })

  it('reserves square lock-slot width for torpor cards in board layout', () => {
    const fx = buildFivePlayerChaosFixture()
    const withoutTorpor = {
      ...fx.view,
      seats: fx.view.seats.map((s) => ({ ...s, torpor: [] })),
    }
    const withLockedTorpor = {
      ...fx.view,
      seats: fx.view.seats.map((s, idx) =>
        idx === 0
          ? {
              ...s,
              torpor: [
                {
                  card: { id: 200100, copy: 777, crypt: true },
                  kind: 'vampire' as const,
                  name: 'Torpor Vamp',
                  blood: 0,
                  capacity: 5,
                  locked: true,
                  cards: [],
                },
              ],
            }
          : { ...s, torpor: [] },
      ),
    }
    const layWithout = computeBoardLayout(withoutTorpor, 2, 1440, 900)
    const layWith = computeBoardLayout(withLockedTorpor, 2, 1440, 900)
    expect(layWith.seats.get(0)!.minWidth).toBeGreaterThan(layWithout.seats.get(0)!.minWidth)
  })

  it('surfaces unlock_for_blood in globalOptions alongside board glow with minion name and blood cost', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const targetMinion = selfSeat.ready[0]!
    const unlockOpt = {
      index: 0,
      kind: 'unlock_for_blood' as const,
      minion: targetMinion.card.copy!,
    }
    const dec = {
      decision: 153,
      seat: selfSeat.seat,
      window: 'action_after_resolution' as const,
      undo: false,
      view: fx.view,
      options: [unlockOpt, { index: 1, kind: 'pass' as const }],
    }
    const inter = computeInteraction(dec, fx.view, {})
    expect(inter.usableCopies.has(targetMinion.card.copy!)).toBe(true)
    expect(inter.globalOptions.map((o) => o.kind)).toContain('unlock_for_blood')

    const afterResLabel = formatCompactOption(unlockOpt, fx.view, { decision: dec })
    expect(afterResLabel).toEqual({
      label: `Burn 1 blood → Unlock ${targetMinion.name}`,
      tone: 'to-pool',
    })

    const paidTwoLabel = formatCompactOption(
      {
        ...unlockOpt,
        effects: [
          { kind: 'blood', n: -2, cost: true },
          { kind: 'unlock', copy: targetMinion.card.copy! },
        ],
      },
      fx.view,
      { decision: dec },
    )
    expect(paidTwoLabel).toEqual({
      label: `Burn 2 blood → Unlock ${targetMinion.name}`,
      tone: 'to-pool',
    })

    const freeUnlockLabel = formatCompactOption(
      {
        ...unlockOpt,
        effects: [{ kind: 'unlock', copy: targetMinion.card.copy! }],
      },
      fx.view,
      { decision: dec },
    )
    expect(freeUnlockLabel).toEqual({
      label: `Unlock ${targetMinion.name}`,
      tone: 'to-blood',
    })
  })

  it('wraps crowded minion lanes onto two rows before shrinking board cardWidth to minimum', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseMinion = fx.view.seats[0]!.ready[0]!
    const crowdedView = {
      ...fx.view,
      seats: fx.view.seats.map((s, idx) =>
        idx === 0
          ? {
              ...s,
              ready: Array.from({ length: 12 }, (_, i) => ({
                ...baseMinion,
                card: { ...baseMinion.card, copy: 900 + i },
                name: `Ally ${i + 1}`,
                cards: [],
              })),
              in_play: s.in_play.slice(0, 1),
              uncontrolled: [],
              torpor: [],
            }
          : {
              ...s,
              ready: s.ready.slice(0, 2).map((m) => ({ ...m, cards: [] })),
              in_play: s.in_play.slice(0, 1),
              uncontrolled: [],
              torpor: [],
            },
      ),
    }

    for (const [w, h, minExpectedCardW] of [
      [1366 - 244, 768, 60],
      [1440 - 244, 900, 72],
      [1920 - 244, 1080, 90],
    ] as const) {
      const layout = computeBoardLayout(crowdedView, w, h, 2)
      expect(layout.cardWidth).toBeGreaterThanOrEqual(minExpectedCardW)
      expect(layout.seats.get(0)!.minionRows).toBe(2)
      expect(layout.seats.get(1)!.minionRows).toBe(1)
      expect(layout.seats.get(2)!.minionRows).toBe(1)
      const split = splitMinionRows(crowdedView.seats[0]!.ready, layout.seats.get(0)!.minionRows)
      expect(split).toHaveLength(2)
      expect(split[0]).toHaveLength(6)
      expect(split[1]).toHaveLength(6)
    }
  })

  it('renders a clear active-turn indicator and wrapped two-row minions in SeatArea', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseMinion = fx.view.seats[0]!.ready[0]!
    const seat0 = {
      ...fx.view.seats[0]!,
      ready: Array.from({ length: 12 }, (_, i) => ({
        ...baseMinion,
        card: { ...baseMinion.card, copy: 950 + i },
        name: `Swarm ${i + 1}`,
        cards: [],
      })),
      in_play: fx.view.seats[0]!.in_play.slice(0, 1),
      ousted: false,
    }
    const stubController = {
      view: fx.view,
      decision: null,
      interaction: computeInteraction(null, fx.view, {}),
      influenceSlot: null,
      hovered: null,
      onBoardCopyClick: () => {},
      onSeatClick: () => {},
      onUncontrolledClick: () => {},
      onDropHandCardOnCopy: () => {},
      onDropHandCardOnSeat: () => {},
      openPopover: () => {},
      submitOption: () => {},
    } as never
    const wrappedLayout = {
      seat: seat0.seat,
      flexWeight: 600,
      minWidth: 260,
      shinglePermanents: false,
      permanentStacks: groupPermanents(seat0.in_play, 0),
      minionRows: 2 as const,
    }

    const activeOpp = render(SeatArea, {
      props: {
        seat: seat0,
        lane: 'top',
        isSelf: false,
        isActive: true,
        cardWidth: 74,
        seatLayout: wrappedLayout,
        controller: stubController,
      },
    }).body
    expect(activeOpp).toContain('strip-active')
    expect(activeOpp).toContain('turn-pill')
    expect(activeOpp).toContain('>TURN<')
    expect(activeOpp).toMatch(/class="[^"]*minions-lane[^"]*is-wrapped[^"]*"/)
    expect(activeOpp).toContain('data-minion-rows="2"')
    expect(activeOpp.match(/class="minions-row/g)).toHaveLength(2)

    const activeSelf = render(SeatArea, {
      props: {
        seat: { ...seat0, seat: 2 },
        lane: 'bottom',
        isSelf: true,
        isActive: true,
        cardWidth: 74,
        seatLayout: { ...wrappedLayout, seat: 2, minionRows: 1 as const },
        controller: stubController,
      },
    }).body
    expect(activeSelf).toContain('strip-active')
    expect(activeSelf).toMatch(/class="[^"]*seat-letter[^"]*is-self[^"]*is-active[^"]*"/)
    expect(activeSelf).toContain('>TURN<')
    expect(activeSelf).toContain('data-minion-rows="1"')
    expect(activeSelf.match(/class="minions-row/g)).toHaveLength(1)

    const inactive = render(SeatArea, {
      props: {
        seat: seat0,
        lane: 'top',
        isSelf: false,
        isActive: false,
        cardWidth: 74,
        seatLayout: { ...wrappedLayout, minionRows: 1 as const },
        controller: stubController,
      },
    }).body
    expect(inactive).not.toContain('strip-active')
    expect(inactive).not.toContain('turn-pill')
  })

  it('surfaces limbo cards, non-card actions, and played discipline levels on tabletop and stage', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseView = { ...fx.view, action: null, combat: null, referendum: null }
    const actor = baseView.seats[0]!.ready[0]!

    // 1. Limbo card during card_as_played surfaces on tabletop + prompt.
    const limboView = {
      ...baseView,
      active: 0,
      seats: baseView.seats.map((s) =>
        s.seat === 0
          ? { ...s, limbo: [{ id: CARD_IDS.dreams, copy: 9901 }] }
          : s.seat === 1
            ? { ...s, limbo: [{ id: CARD_IDS.deflection, copy: 9902 }] }
            : { ...s, limbo: [] },
      ),
    }
    const cancelDec = {
      ...fx.decision!,
      window: 'card_as_played' as const,
      source: null,
      options: [{ index: 0, kind: 'pass' as const, text: 'Pass' }],
    }
    const limboInter = computeInteraction(cancelDec, limboView, {})
    expect(findLimboCards(limboView)).toEqual([
      { id: CARD_IDS.dreams, copy: 9901, seat: 0 },
      { id: CARD_IDS.deflection, copy: 9902, seat: 1 },
    ])
    expect(resolveLimboCard(limboView)).toEqual({
      id: CARD_IDS.dreams,
      copy: 9901,
      seat: 0,
    })
    expect(getResolvingCard(cancelDec, limboView, limboInter)).toEqual({
      id: CARD_IDS.dreams,
      tag: 'AS PLAYED',
      seat: 0,
    })
    expect(formatDecisionPrompt(cancelDec, limboView, limboInter, 2)).toContain('As played:')

    const makeController = (view: typeof fx.view, decision: typeof fx.decision, actionCards: ReturnType<typeof updateActionCards> = []) =>
      ({
        view,
        decision,
        joined: { seat: 2 },
        interaction: computeInteraction(decision, view, {}),
        influenceSlot: null,
        anchorRect: null,
        hovered: null,
        popover: null,
        errorBanner: null,
        over: null,
        fixtureMode: true,
        combatPressState: 'none',
        actionCards,
        serverCards: [],
        clearStage() {},
        closePopover() {},
        submitOption() {},
        onModePillClick() {},
        queueTransfers() {},
      }) as never

    const limboHtml = render(Tabletop, {
      props: {
        view: limboView,
        controller: makeController(limboView, cancelDec),
        onReturnFrontDoor() {},
      },
    }).body
    expect(limboHtml).toContain('resolving-card-stage')
    expect(limboHtml).toContain('>AS PLAYED<')
    expect(limboHtml).toContain('action-played-tray')

    // 2. Non-card action (Hunt) surfaces a tabletop action plaque.
    const huntView = {
      ...baseView,
      active: 0,
      action: {
        seat: 0,
        acting: actor.card.copy!,
        kind: 'hunt' as const,
        step: 'open' as const,
        stealth: 1,
      },
    }
    expect(getResolvingCard(null, huntView, computeInteraction(null, huntView, {}))).toBeNull()
    expect(resolveTabletopAction(huntView, 2)).toMatchObject({
      label: 'Hunt',
      seat: 0,
      actingName: actor.name,
      stealth: 1,
      step: 'Block window',
    })
    const huntHtml = render(Tabletop, {
      props: {
        view: huntView,
        controller: makeController(huntView, null),
        onReturnFrontDoor() {},
      },
    }).body
    expect(huntHtml).toContain('noncard-action-shell')
    expect(huntHtml).toContain('>Hunt<')
    expect(huntHtml).toContain(actor.name)
    expect(huntHtml).toContain('Stealth 1')

    // Limbo card from another seat during a non-card bleed targeting viewer
    // uses the limbo card's own seat badge, not the action's target alert.
    const bleedWithOppLimbo = {
      ...baseView,
      active: 0,
      action: {
        seat: 0,
        acting: actor.card.copy!,
        kind: 'bleed' as const,
        step: 'open' as const,
        bleed: 1,
        bleed_target: 2,
        stealth: 0,
      },
      seats: baseView.seats.map((s) =>
        s.seat === 1
          ? { ...s, limbo: [{ id: CARD_IDS.deflection, copy: 9903 }] }
          : { ...s, limbo: [] },
      ),
    }
    const bleedLimboHtml = render(Tabletop, {
      props: {
        view: bleedWithOppLimbo,
        controller: makeController(bleedWithOppLimbo, cancelDec),
        onReturnFrontDoor() {},
      },
    }).body
    expect(bleedLimboHtml).toContain('>AS PLAYED<')
    expect(bleedLimboHtml).toContain('>B<')
    expect(bleedLimboHtml).not.toContain('seat-alert')
    expect(bleedLimboHtml).not.toContain('A → YOU')

    // 3. Action discipline level shows on card, stage panel, and tray.
    const supActionView = {
      ...baseView,
      active: 0,
      action: {
        seat: 0,
        acting: actor.card.copy!,
        kind: 'bleed' as const,
        step: 'open' as const,
        card: { id: CARD_IDS.govern, copy: 9910 },
        mode: {
          index: 1,
          line: 1,
          disciplines: [{ discipline: 'dom', superior: true }],
        },
        bleed: 3,
        bleed_target: 2,
        stealth: 0,
      },
    }
    expect(resolveActionDisciplines(supActionView)).toEqual([
      { discipline: 'dom', superior: true },
    ])
    expect(
      getResolvingCard(null, supActionView, computeInteraction(null, supActionView, {})),
    ).toEqual({
      id: CARD_IDS.govern,
      tag: 'ACTION',
      disciplines: [{ discipline: 'dom', superior: true }],
    })
    const playedWithDisc = updateActionCards(
      [],
      [
        {
          kind: 'decided',
          decision: 42,
          window: 'action_block',
          seat: 0,
          choice: {
            index: 1,
            kind: 'play',
            card: { id: CARD_IDS.deflection },
            mode: {
              index: 0,
              line: 0,
              disciplines: [{ discipline: 'dom', superior: false }],
            },
          },
        },
      ],
      supActionView,
      2,
    )
    expect(playedWithDisc[0]!.disciplines).toEqual([
      { discipline: 'dom', superior: false },
    ])

    const supTableHtml = render(Tabletop, {
      props: {
        view: supActionView,
        controller: makeController(supActionView, null, playedWithDisc),
        onReturnFrontDoor() {},
      },
    }).body
    expect(supTableHtml).toContain('resolving-disc-badge')
    expect(supTableHtml).toContain('disc-sup')
    expect(supTableHtml).toContain('>SUP<')
    expect(supTableHtml).toContain('played-mini-discs')

    const supStageHtml = render(StagePanel, {
      props: {
        view: supActionView,
        controller: makeController(supActionView, null),
      },
    }).body
    expect(supStageHtml).toContain('stat-disc')
    expect(supStageHtml).toContain('stat-disc-sup')
    expect(supStageHtml).toContain('>SUP<')

    const infActionView = {
      ...supActionView,
      action: {
        ...supActionView.action,
        mode: {
          index: 0,
          line: 0,
          disciplines: [{ discipline: 'dom', superior: false }],
        },
      },
    }
    const infStageHtml = render(StagePanel, {
      props: {
        view: infActionView,
        controller: makeController(infActionView, null),
      },
    }).body
    expect(infStageHtml).toContain('stat-disc')
    expect(infStageHtml).not.toContain('stat-disc-sup')
    expect(infStageHtml).toContain('>INF<')
  })

  it('includes combatant use_ability embedded strikes and damage prevention in getCombatDirectChoices and StagePanel', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfMinion = fx.view.seats[2]!.ready[0]!
    const oppMinion = fx.view.seats[3]!.ready[0]!
    const bystander = fx.view.seats[2]!.ready[1]!
    const combatView = {
      ...fx.view,
      combat: {
        round: 1,
        range: 'close' as const,
        minions: [selfMinion.card.copy!, oppMinion.card.copy!],
        sides: [
          { minion: selfMinion.card.copy!, maneuvers: 0, presses: 0 },
          { minion: oppMinion.card.copy!, maneuvers: 0, presses: 0 },
        ],
      },
    }

    const preventDec = {
      ...fx.decision!,
      window: 'combat_prevention' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.carlton, copy: selfMinion.card.copy! },
          actor: selfMinion.card.copy!,
          effects: [{ kind: 'prevent' as const, n: 1 }],
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.dreams, copy: 9001 },
          actor: bystander.card.copy!,
          effects: [{ kind: 'draw' as const, n: 1 }],
        },
        {
          index: 3,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.carlton, copy: selfMinion.card.copy! },
          actor: selfMinion.card.copy!,
          target: { kind: 'card' as const, copy: oppMinion.card.copy! },
          effects: [{ kind: 'burn' as const }],
        },
      ],
    }
    const preventInter = computeInteraction(preventDec, combatView, {})
    const preventDirect = getCombatDirectChoices(preventDec, combatView, preventInter)
    expect(preventDirect.map((o) => o.index)).toEqual([1])

    const stagePreventHtml = render(StagePanel, {
      props: {
        view: combatView,
        controller: {
          view: combatView,
          decision: preventDec,
          joined: { seat: 2 },
          interaction: preventInter,
          influenceSlot: null,
          hovered: null,
          combatPressState: 'none',
          serverCards: [],
          clearStage() {},
          submitOption() {},
          submitAllocation() {},
          voteAll() {},
        } as never,
      },
    }).body
    expect(stagePreventHtml).toContain('combat-action-btn')
    expect(stagePreventHtml).toContain(`${cardDisplayName(CARD_IDS.carlton)}: Prevent 1`)

    const strikeDec = {
      ...fx.decision!,
      window: 'combat_strike' as const,
      options: [
        { index: 0, kind: 'hand_strike' as const, actor: selfMinion.card.copy! },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.magnum, copy: 9002 },
          minion: selfMinion.card.copy!,
          actor: selfMinion.card.copy!,
          effects: [{ kind: 'strike' as const, strike: { kind: 'damage' as const, n: 2, ranged: true } }],
        },
        {
          index: 2,
          kind: 'use_ability' as const,
          minion: selfMinion.card.copy!,
          effects: [{ kind: 'strike' as const, strike: { kind: 'damage' as const, n: 1, aggravated: true } }],
        },
      ],
    }
    const strikeInter = computeInteraction(strikeDec, combatView, {})
    const strikeDirect = getCombatDirectChoices(strikeDec, combatView, strikeInter)
    expect(strikeDirect.map((o) => o.index)).toEqual([0, 1, 2])
    const stageStrikeHtml = render(StagePanel, {
      props: {
        view: combatView,
        controller: {
          view: combatView,
          decision: strikeDec,
          joined: { seat: 2 },
          interaction: strikeInter,
          influenceSlot: null,
          hovered: null,
          combatPressState: 'none',
          serverCards: [],
          clearStage() {},
          submitOption() {},
          submitAllocation() {},
          voteAll() {},
        } as never,
      },
    }).body
    expect(stageStrikeHtml).toContain('Hand Strike')
    expect(stageStrikeHtml).toContain(`${cardDisplayName(CARD_IDS.magnum)}:`)
  })

  it('distinguishes ashur_picks hand pick from remaining library shuffles in formatDecisionPrompt', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseAshur = {
      ...fx.decision!,
      window: 'resolution_choice' as const,
      purpose: 'ashur_picks' as const,
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'find_card' as const, card: { id: CARD_IDS.govern } },
      ],
    }

    const handPick = { ...baseAshur, about: { n: 3 } }
    const handInter = computeInteraction(handPick, fx.view, {})
    expect(formatDecisionPrompt(handPick, fx.view, handInter, 2)).toBe(
      'Choose 1 card for your hand',
    )

    const libPickTwo = { ...baseAshur, about: { n: 2, detail: 'to_library' } }
    const libInterTwo = computeInteraction(libPickTwo, fx.view, {})
    expect(formatDecisionPrompt(libPickTwo, fx.view, libInterTwo, 2)).toBe(
      'Choose up to 2 cards to shuffle into library',
    )

    const libPickOne = { ...baseAshur, about: { n: 1, detail: 'to_library' } }
    const libInterOne = computeInteraction(libPickOne, fx.view, {})
    expect(formatDecisionPrompt(libPickOne, fx.view, libInterOne, 2)).toBe(
      'Choose up to 1 card to shuffle into library',
    )
  })

  it('surfaces mandatory resolve_rider and resolve_printed card names instead of Choose an option', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfMinion = fx.view.seats[2]!.ready[0]!
    const fameId = 100718
    const unlockMandatoryDec = {
      ...fx.decision!,
      window: 'unlock_abilities' as const,
      purpose: undefined,
      source: undefined,
      due: undefined,
      options: [
        {
          index: 0,
          kind: 'resolve_rider' as const,
          card: { id: fameId, copy: 9101 },
          effects: [{ kind: 'pool' as const, n: -1 }],
        },
        {
          index: 1,
          kind: 'use_ability' as const,
          card: { id: CARD_IDS.vessel, copy: 9102 },
          effects: [{ kind: 'blood' as const, n: -1, detail: 'to_pool' }],
        },
      ],
    }
    const unlockInter = computeInteraction(unlockMandatoryDec, fx.view, {})
    const expectedSingle = `Resolve ${cardDisplayName(fameId)} (Burn 1 pool)`
    expect(formatDecisionPrompt(unlockMandatoryDec, fx.view, unlockInter, 2)).toBe(
      expectedSingle,
    )
    expect(getMandatoryPromptCue(unlockMandatoryDec, fx.view, unlockInter, 2)).toEqual({
      badge: 'REQUIRED',
      sourceName: null,
      cardId: fameId,
      text: expectedSingle,
    })

    const dualMandatoryDec = {
      ...unlockMandatoryDec,
      options: [
        unlockMandatoryDec.options[0]!,
        {
          index: 1,
          kind: 'resolve_printed' as const,
          minion: selfMinion.card.copy!,
          effects: [{ kind: 'blood' as const, n: -1 }],
        },
      ],
    }
    const dualInter = computeInteraction(dualMandatoryDec, fx.view, {})
    const expectedDual = `Resolve ${cardDisplayName(fameId)} (Burn 1 pool), ${selfMinion.name}'s effect (-1 blood)`
    expect(formatDecisionPrompt(dualMandatoryDec, fx.view, dualInter, 2)).toBe(
      expectedDual,
    )
    expect(getMandatoryPromptCue(dualMandatoryDec, fx.view, dualInter, 2)).toEqual({
      badge: 'REQUIRED',
      sourceName: null,
      text: expectedDual,
    })

    const optionalDec = {
      ...unlockMandatoryDec,
      options: [{ index: 0, kind: 'pass' as const }, ...unlockMandatoryDec.options.map((o, i) => ({ ...o, index: i + 1 }))],
    }
    const optionalInter = computeInteraction(optionalDec, fx.view, {})
    expect(formatDecisionPrompt(optionalDec, fx.view, optionalInter, 2)).toBeNull()
    expect(getMandatoryPromptCue(optionalDec, fx.view, optionalInter, 2)).toBeNull()
  })

  it('formats equip_from labels and surfaces equip_from on staged minions for single-giver and multi-giver selection', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfReady = fx.view.seats[2]!.ready
    const actor = selfReady[0]!
    const giverA = selfReady[1]!
    const giverB = selfReady[2]!
    const actorCopy = actor.card.copy!
    const giverACopy = giverA.card.copy!
    const giverBCopy = giverB.card.copy!
    const opponentCopy = fx.view.seats[3]!.ready[0]!.card.copy!

    const equipACopy = 9501
    const equipBCopy = 9502
    giverA.cards = [
      { card: { copy: equipACopy, id: CARD_IDS.sniperRifle }, controller: 2, counters: 0, locked: false },
    ]
    giverB.cards = [
      { card: { copy: equipBCopy, id: CARD_IDS.magnum }, controller: 2, counters: 0, locked: false },
    ]

    // Label formatting for equip_from
    expect(formatActionKind('equip_from')).toBe('Equip from')
    const sampleOpt = {
      index: 3,
      kind: 'take_action' as const,
      action: 'equip_from' as const,
      actor: actorCopy,
      target: { kind: 'card' as const, copy: giverACopy },
    }
    expect(formatCompactOption(sampleOpt, fx.view)).toEqual({
      label: 'Equip from',
      tone: 'default',
    })
    expect(describeOption(sampleOpt, fx.view)).toBe(
      `${actor.name} Equip from → ${giverA.name}`,
    )
    expect(
      resolveActionLabel({
        ...fx.view,
        action: {
          acting: actorCopy,
          seat: 2,
          kind: 'equip_from',
          target: { kind: 'card', copy: giverACopy },
          stealth: 0,
          step: 'announced',
        },
      }),
    ).toBe('Equip from')

    // Single-giver equip_from: pill direct-submits; giver and attachment clicks
    // both submit.
    const singleDec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        {
          index: 1,
          kind: 'take_action' as const,
          action: 'bleed' as const,
          actor: actorCopy,
          target: { kind: 'seat' as const, seat: 3 },
        },
        {
          index: 2,
          kind: 'take_action' as const,
          action: 'hunt' as const,
          actor: actorCopy,
        },
        sampleOpt,
      ],
    }
    const singleInit = computeInteraction(singleDec, fx.view, {})
    const singleStageRes = clickBoardCopy(singleDec, actorCopy, {}, singleInit)
    expect(singleStageRes.kind).toBe('stage')
    if (singleStageRes.kind !== 'stage') return

    const singleStaged = computeInteraction(singleDec, fx.view, singleStageRes.stage)
    expect(singleStaged.step).toBe('mode')
    expect(singleStaged.modePills.map((p) => p.label)).toEqual([
      'Bleed',
      'Hunt',
      'Equip from',
    ])
    expect(singleStaged.candidateCopies.has(giverACopy)).toBe(true)

    const equipPillSingle = singleStaged.modePills.find((p) => p.label === 'Equip from')!
    expect(equipPillSingle.directOption?.index).toBe(3)
    const pillSubmit = selectModePill(
      singleDec,
      equipPillSingle,
      singleStageRes.stage,
      singleStaged.renderedCopies,
    )
    expect(pillSubmit).toEqual({ kind: 'submit', option: sampleOpt })

    const directGiver = clickBoardCopy(
      singleDec,
      giverACopy,
      singleStageRes.stage,
      singleStaged,
    )
    expect(directGiver).toEqual({ kind: 'submit', option: sampleOpt })

    const attClickSingle = clickBoardCopy(
      singleDec,
      equipACopy,
      singleStageRes.stage,
      singleStaged,
    )
    expect(attClickSingle).toEqual({ kind: 'submit', option: sampleOpt })

    // Multi-giver equip_from: pill narrows to step='target' highlighting only
    // givers; direct giver & attachment clicks resolve.
    const equipFromB = {
      index: 4,
      kind: 'take_action' as const,
      action: 'equip_from' as const,
      actor: actorCopy,
      target: { kind: 'card' as const, copy: giverBCopy },
    }
    const burnOpp = {
      index: 5,
      kind: 'take_action' as const,
      action: 'burn_card' as const,
      actor: actorCopy,
      target: { kind: 'card' as const, copy: opponentCopy },
    }
    const multiDec = {
      ...singleDec,
      options: [...singleDec.options, equipFromB, burnOpp],
    }
    const multiInit = computeInteraction(multiDec, fx.view, {})
    const multiStageRes = clickBoardCopy(multiDec, actorCopy, {}, multiInit)
    expect(multiStageRes.kind).toBe('stage')
    if (multiStageRes.kind !== 'stage') return

    const multiStaged = computeInteraction(multiDec, fx.view, multiStageRes.stage)
    expect(multiStaged.step).toBe('mode')
    expect(multiStaged.modePills.map((p) => p.label)).toEqual([
      'Bleed',
      'Hunt',
      'Equip from',
    ])
    expect(multiStaged.candidateCopies.has(giverACopy)).toBe(true)
    expect(multiStaged.candidateCopies.has(giverBCopy)).toBe(true)
    expect(multiStaged.candidateCopies.has(opponentCopy)).toBe(true)

    // Direct click on giver or its attached equipment in mode step submits.
    expect(
      clickBoardCopy(multiDec, giverBCopy, multiStageRes.stage, multiStaged),
    ).toEqual({ kind: 'submit', option: equipFromB })
    expect(
      clickBoardCopy(multiDec, equipACopy, multiStageRes.stage, multiStaged),
    ).toEqual({ kind: 'submit', option: sampleOpt })

    // Clicking the Equip from pill narrows to step='target' with only givers.
    const equipPillMulti = multiStaged.modePills.find((p) => p.label === 'Equip from')!
    expect(equipPillMulti.directOption).toBeUndefined()
    expect(equipPillMulti.optionCount).toBe(2)
    const narrowed = selectModePill(
      multiDec,
      equipPillMulti,
      multiStageRes.stage,
      multiStaged.renderedCopies,
    )
    expect(narrowed.kind).toBe('stage')
    if (narrowed.kind !== 'stage') return

    const targetStep = computeInteraction(multiDec, fx.view, narrowed.stage)
    expect(targetStep.step).toBe('target')
    expect([...targetStep.candidateCopies].sort((a, b) => a - b)).toEqual(
      [giverACopy, giverBCopy].sort((a, b) => a - b),
    )
    expect(targetStep.candidateCopies.has(opponentCopy)).toBe(false)

    // From step='target', clicking a giver or its attached equipment submits.
    expect(
      clickBoardCopy(multiDec, giverBCopy, narrowed.stage, targetStep),
    ).toEqual({ kind: 'submit', option: equipFromB })
    expect(
      clickBoardCopy(multiDec, equipACopy, narrowed.stage, targetStep),
    ).toEqual({ kind: 'submit', option: sampleOpt })

    // If an attachment is itself a direct card target, clicking it targets it.
    const burnEquipA = {
      index: 6,
      kind: 'take_action' as const,
      action: 'burn_card' as const,
      actor: actorCopy,
      target: { kind: 'card' as const, copy: equipACopy },
    }
    const directAttDec = {
      ...singleDec,
      options: [...singleDec.options, burnEquipA],
    }
    const directAttStaged = computeInteraction(
      directAttDec,
      fx.view,
      singleStageRes.stage,
    )
    expect(directAttStaged.candidateCopies.has(equipACopy)).toBe(true)
    expect(
      clickBoardCopy(directAttDec, equipACopy, singleStageRes.stage, directAttStaged),
    ).toEqual({ kind: 'submit', option: burnEquipA })
  })

  it('clarifies reorder top-to-bottom direction and surfaces may_bottom_top and sibling may_* resolve_rider/resolve_printed controls in Stage/on-card', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const actor = selfSeat.ready[0]!
    const targetMinion = fx.view.seats[3]!.ready[0]!
    const boardCard = selfSeat.in_play[0]!
    const boardCopy = boardCard.card.copy!
    const boardId = boardCard.card.id!

    // Reorder explicitly states top-to-bottom placement (1st = top/drawn next).
    const reorderBase = {
      ...fx.decision!,
      window: 'resolution_choice' as const,
      purpose: 'reorder' as const,
      options: [
        { index: 0, kind: 'find_card' as const, card: { id: CARD_IDS.govern } },
        { index: 1, kind: 'find_card' as const, card: { id: CARD_IDS.deflection } },
        { index: 2, kind: 'find_card' as const, card: { id: CARD_IDS.dreams } },
      ],
    }
    const reorder1 = { ...reorderBase, about: { n: 3, m: 0 } }
    const reorder1Inter = computeInteraction(reorder1, fx.view, {})
    expect(reorder1Inter.step).toBe('search')
    expect(formatDecisionPrompt(reorder1, fx.view, reorder1Inter, selfSeat.seat)).toBe(
      'Reorder top 3 library cards (top to bottom): pick 1st (top, drawn next)',
    )

    const reorder2 = { ...reorderBase, about: { n: 3, m: 1 } }
    const reorder2Inter = computeInteraction(reorder2, fx.view, {})
    expect(formatDecisionPrompt(reorder2, fx.view, reorder2Inter, selfSeat.seat)).toBe(
      'Reorder top 3 library cards (top to bottom): pick 2nd from top',
    )

    const reorder3 = { ...reorderBase, about: { n: 4, m: 2 } }
    const reorder3Inter = computeInteraction(reorder3, fx.view, {})
    expect(formatDecisionPrompt(reorder3, fx.view, reorder3Inter, selfSeat.seat)).toBe(
      'Reorder top 4 library cards (top to bottom): pick 3rd from top',
    )

    // may_bottom_top (St. Patrick's Cathedral, New York): clear prompt and
    // explicit Move to bottom / Leave on top controls in Stage (no resolving
    // card) and on-card (active action card), while keeping board glow intact.
    const noActionView = { ...fx.view, action: null, referendum: null }
    const bottomTopDec = {
      ...fx.decision!,
      window: 'resolution_choice' as const,
      purpose: 'may_bottom_top' as const,
      source: null,
      about: { card: { id: boardId, copy: boardCopy } },
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'resolve_rider' as const, card: { id: boardId, copy: boardCopy } },
      ],
    }
    const bottomTopInter = computeInteraction(bottomTopDec, noActionView, {})
    expect(bottomTopInter.usableCopies.has(boardCopy)).toBe(true)
    expect(bottomTopInter.globalOptions.map((o) => o.kind)).toEqual(['resolve_rider'])
    expect(formatDecisionPrompt(bottomTopDec, noActionView, bottomTopInter, selfSeat.seat)).toBe(
      'Move the reordered cards to the bottom of your library?',
    )
    expect(formatPassOption(bottomTopInter.passOption!, noActionView, bottomTopDec).label).toBe(
      'Leave on top',
    )

    const stageBtns = getStageChoices(bottomTopDec, noActionView, bottomTopInter)
    expect(stageBtns.map((o) => o.kind)).toEqual(['resolve_rider', 'pass'])
    expect(
      stageBtns.map((o) => formatCompactOption(o, noActionView, { decision: bottomTopDec }).label),
    ).toEqual(['Move to bottom', 'Leave on top'])
    expect(getBoardCardChoices(bottomTopDec, noActionView, bottomTopInter)).toEqual([])

    // With an active action card on the cloth, route to on-card choices.
    const actionView = {
      ...noActionView,
      action: {
        seat: selfSeat.seat,
        acting: actor.card.copy!,
        kind: 'bleed' as const,
        step: 'resolved' as const,
        card: { id: CARD_IDS.govern, copy: 912 },
        stealth: 0,
      },
    }
    const bottomTopOnActionInter = computeInteraction(bottomTopDec, actionView, {})
    const onCardBtns = getBoardCardChoices(bottomTopDec, actionView, bottomTopOnActionInter)
    expect(onCardBtns.map((o) => o.kind)).toEqual(['resolve_rider', 'pass'])
    expect(
      onCardBtns.map((o) => formatCompactOption(o, actionView, { decision: bottomTopDec }).label),
    ).toEqual(['Move to bottom', 'Leave on top'])
    expect(getStageChoices(bottomTopDec, actionView, bottomTopOnActionInter)).toEqual([])

    // Audited sibling may_* resolve_rider and resolve_printed interrupts:
    // none fall through to raw purpose text, bare "Pass", or missing Stage.
    const auditedRiders: Array<{
      purpose: NonNullable<Decision['purpose']>
      kind: 'resolve_rider' | 'resolve_printed'
      about: NonNullable<Decision['about']>
    }> = [
      { purpose: 'may_bottom_top', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy } } },
      { purpose: 'may_add_counter', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy } } },
      { purpose: 'may_store_aim', kind: 'resolve_rider', about: { card: { id: CARD_IDS.govern } } },
      { purpose: 'may_torture', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy }, minion: targetMinion.card.copy! } },
      { purpose: 'may_lock_for_blood', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy } } },
      { purpose: 'may_burn_looked_master', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy }, n: 1 } },
      { purpose: 'may_lock_to_discard_looked', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy }, seat: 3 } },
      { purpose: 'may_gain_pool_for_card', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy }, n: 1 } },
      { purpose: 'may_lock_card_for_block', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy }, minion: actor.card.copy! } },
      { purpose: 'may_new_combat', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy } } },
      { purpose: 'may_ready_chosen', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy } } },
      { purpose: 'may_take_title', kind: 'resolve_rider', about: { card: { id: boardId, copy: boardCopy } } },
      { purpose: 'may_cancel_hunting_ground', kind: 'resolve_rider', about: { minion: actor.card.copy! } },
      { purpose: 'may_gain_pool', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 1 } },
      { purpose: 'may_gain_blood', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 1 } },
      { purpose: 'may_gain_hand_size', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 1 } },
      { purpose: 'may_burn_edge_for_pool', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 2 } },
      { purpose: 'may_burn_blood_to_burn_pool', kind: 'resolve_printed', about: { minion: actor.card.copy!, m: 1, n: 1, seat: 3 } },
      { purpose: 'may_burn_blood_to_peek', kind: 'resolve_printed', about: { minion: actor.card.copy!, seat: 3 } },
      { purpose: 'may_move_edge_pool', kind: 'resolve_printed', about: { minion: actor.card.copy! } },
      { purpose: 'may_hunt_blood_to_pool', kind: 'resolve_printed', about: { minion: actor.card.copy! } },
      { purpose: 'may_prevent_for_blood', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 1 } },
      { purpose: 'may_unlock', kind: 'resolve_printed', about: { minion: actor.card.copy! } },
      { purpose: 'may_move_blood', kind: 'resolve_printed', about: { minion: actor.card.copy!, to: targetMinion.card.copy!, n: 1 } },
      { purpose: 'may_fail_action', kind: 'resolve_printed', about: { minion: targetMinion.card.copy! } },
      { purpose: 'may_lock_to_fight', kind: 'resolve_printed', about: { minion: actor.card.copy!, to: targetMinion.card.copy! } },
      { purpose: 'may_burn_for_block', kind: 'resolve_printed', about: { minion: actor.card.copy! } },
      { purpose: 'may_return_discards', kind: 'resolve_printed', about: { minion: actor.card.copy! } },
      { purpose: 'may_bottom_looked', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 1 } },
      { purpose: 'may_take_aggravated_as_normal', kind: 'resolve_printed', about: { minion: actor.card.copy!, n: 2 } },
      { purpose: 'may_recycle_canceled', kind: 'resolve_printed', about: { card: { id: CARD_IDS.govern } } },
      { purpose: 'may_mill_copy', kind: 'resolve_printed', about: { card: { id: CARD_IDS.govern } } },
    ]

    for (const item of auditedRiders) {
      const opt =
        item.kind === 'resolve_rider'
          ? { index: 1, kind: 'resolve_rider' as const, card: { id: boardId, copy: boardCopy } }
          : { index: 1, kind: 'resolve_printed' as const, minion: actor.card.copy! }
      const dec = {
        ...fx.decision!,
        window: 'resolution_choice' as const,
        purpose: item.purpose,
        source: null,
        about: item.about,
        options: [{ index: 0, kind: 'pass' as const }, opt],
      }
      const inter = computeInteraction(dec, noActionView, {})
      const prompt = formatDecisionPrompt(dec, noActionView, inter, selfSeat.seat)
      const rawFallback = item.purpose[0]!.toUpperCase() + item.purpose.slice(1).replace(/_/g, ' ')
      expect(prompt, `prompt for ${item.purpose}`).not.toBeNull()
      expect(prompt, `prompt fallback for ${item.purpose}`).not.toBe(rawFallback)

      const actionLabel = formatCompactOption(opt, noActionView, { decision: dec }).label
      expect(actionLabel, `action label for ${item.purpose}`).not.toBe('Resolve')

      const passLabel = formatPassOption(inter.passOption!, noActionView, dec).label
      expect(passLabel, `pass label for ${item.purpose}`).not.toBe('Pass')

      const stage = getStageChoices(dec, noActionView, inter)
      expect(stage.map((o) => o.kind), `stage routing for ${item.purpose}`).toEqual([
        item.kind,
        'pass',
      ])
    }
  })

  it('tracks live Prey/Predator relations, resets combat press state on new round, labels Abstain/block hint, and keeps end-phase concise', () => {
    const fx = buildFivePlayerChaosFixture()
    expect(seatRelation(fx.view, 2, 2)).toBe('self')
    expect(seatRelation(fx.view, 3, 2)).toBe('prey')
    expect(seatRelation(fx.view, 1, 2)).toBe('predator')
    expect(seatRelation(fx.view, 0, 2)).toBeNull()

    // When Seat 3 is ousted, Seat 4 becomes live Prey.
    const oustedView = {
      ...fx.view,
      seats: fx.view.seats.map((s) => (s.seat === 3 ? { ...s, ousted: true } : s)),
    }
    expect(seatRelation(oustedView, 3, 2)).toBeNull()
    expect(seatRelation(oustedView, 4, 2)).toBe('prey')

    // Combat press state resets when a new combat round begins (range == null).
    expect(
      updateCombatPressState(
        'continue',
        [
          {
            kind: 'combat_state',
            combat: { round: 2, range: null, minions: [], sides: [] },
          },
        ],
        fx.view,
      ),
    ).toBe('none')

    // End-phase pass labels stay concise without truncating next to Space.
    expect(
      formatPassOption(
        { index: 0, kind: 'pass', effects: [{ kind: 'end_phase', detail: 'influence' }] },
        fx.view,
        fx.decision!,
      ).label,
    ).toBe('End influence')

    // Referendum polling with uncast votes labels Pass as Abstain.
    const pollDec: Decision = {
      ...fx.decision!,
      window: 'referendum_polling',
      votes: { favor: 5, against: 5 },
      options: [{ index: 0, kind: 'pass' }],
    }
    expect(formatPassOption(pollDec.options[0]!, fx.view, pollDec).label).toBe('Abstain')

    // Block window gives an explicit 1-line cue for highlighted blockers.
    const blockerCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const noBlockerView = {
      ...fx.view,
      action: fx.view.action ? { ...fx.view.action, blocker: null } : null,
    }
    const blockDec: Decision = {
      ...fx.decision!,
      window: 'action_block',
      options: [
        { index: 0, kind: 'pass', effects: [{ kind: 'block', detail: 'declines' }] },
        { index: 1, kind: 'declare_block', minion: blockerCopy },
      ],
    }
    const blockInter = computeInteraction(blockDec, noBlockerView, {})
    expect(formatDecisionPrompt(blockDec, noBlockerView, blockInter, 2)).toBe(
      'Click a highlighted minion to block',
    )
    expect(formatPassOption(blockDec.options[0]!, noBlockerView, blockDec).label).toBe(
      'Decline block',
    )

    // After declaring a blocker, show needed intercept and Pass.
    const postBlockView = {
      ...fx.view,
      action: {
        ...fx.view.action!,
        seat: 1,
        acting: fx.view.seats[1]!.ready[0]!.card.copy!,
        kind: 'bleed' as const,
        stealth: 2,
        intercept: 1,
        blocker: blockerCopy,
      },
    }
    const postBlockInter = computeInteraction(blockDec, postBlockView, {})
    expect(formatDecisionPrompt(blockDec, postBlockView, postBlockInter, 2)).toBe(
      'Need +1 intercept to block',
    )
    expect(formatPassOption(blockDec.options[0]!, postBlockView, blockDec).label).toBe('Pass')

    // Anytime board cards explain pauses on opponent Discard / own Unlock.
    const barrensCopy = fx.view.seats[2]!.in_play[0]!.card.copy!
    const barrensName = cardDisplayName(fx.view.seats[2]!.in_play[0]!.card.id)
    const oppDiscardView = {
      ...fx.view,
      active: 1,
      phase: 'discard' as const,
      action: null,
      combat: null,
      referendum: null,
    }
    const pauseDec: Decision = {
      ...fx.decision!,
      window: 'discard_phase',
      source: null,
      purpose: null,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'use_ability', card: { copy: barrensCopy } },
      ],
    }
    const pauseInter = computeInteraction(pauseDec, oppDiscardView, {})
    expect(formatDecisionPrompt(pauseDec, oppDiscardView, pauseInter, 2)).toBe(
      `Use ${barrensName} or pass`,
    )

    // Locked-board wake window & combat sub-step hints.
    const wakeDec: Decision = {
      ...fx.decision!,
      window: 'action_block',
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'play', card: { id: CARD_IDS.deflection } },
      ],
    }
    const wakeInter = computeInteraction(wakeDec, noBlockerView, {})
    expect(formatDecisionPrompt(wakeDec, noBlockerView, wakeInter, 2)).toBe(
      'Play a wake reaction to block, or pass',
    )
    const rangeDec: Decision = {
      ...fx.decision!,
      window: 'combat_determine_range',
      options: [{ index: 0, kind: 'pass' }],
    }
    expect(
      formatDecisionPrompt(
        rangeDec,
        fx.view,
        computeInteraction(rangeDec, fx.view, {}),
        2,
      ),
    ).toBe('Determine range — maneuver or pass')

    // Combat & block log: blocker name, block_fails, agg strike, torpor, burn.
    const copies: CopyDirectory = new Map()
    indexTableViewCopies(copies, fx.view)
    const logged = appendEventsToLog(
      [],
      [
        {
          kind: 'decided',
          decision: 10,
          window: 'action_block',
          seat: 2,
          choice: { index: 1, kind: 'declare_block', minion: blockerCopy },
        },
        { kind: 'block_fails', minion: blockerCopy },
        {
          kind: 'strikes',
          pair: 1,
          round: 1,
          range: 'close',
          sides: [
            {
              minion: blockerCopy,
              strike: { kind: 'damage', n: 2, aggravated: true },
              damage: 2,
            },
          ],
        },
        { kind: 'torpor', minion: blockerCopy, enters: true },
        {
          kind: 'leaves_play',
          card: { copy: blockerCopy, id: fx.view.seats[2]!.ready[0]!.card.id },
          minion: 'ally',
          to: 'ash_heap',
        },
        {
          kind: 'action_blocked',
          seat: 0,
          acting: fx.view.seats[0]!.ready[0]!.card.copy!,
          action: { kind: 'bleed', target: { kind: 'seat', seat: 2 } },
          blocker: blockerCopy,
          joint_blocker: fx.view.seats[1]!.ready[0]!.card.copy!,
        },
      ],
      { copies },
    )
    const lines = logged.map((e) =>
      e.tokens
        .map((t) =>
          'text' in t ? t.text : t.kind === 'seat' ? t.letter : t.kind === 'card' ? t.name : '',
        )
        .join(''),
    )
    expect(lines[0]).toContain('attempts to block with ')
    expect(lines[1]).toContain('block fails')
    expect(lines[2]).toContain('(2 agg)')
    expect(lines[3]).toContain('goes to torpor')
    expect(lines[4]).toContain('burned')
    expect(lines[5]).toContain(' + ')
    expect(lines[5]).toContain(' blocks')

    // Relevance pacing: bot-vs-bot stays snappy, viewer-relevant holds 2s.
    const botVsBotView = {
      ...fx.view,
      active: 0,
      action: {
        ...fx.view.action!,
        seat: 0,
        acting: fx.view.seats[0]!.ready[0]!.card.copy!,
        blocker: null,
        target: { kind: 'seat' as const, seat: 1 },
      },
      combat: null,
    }
    const botBeat = paceForEvents(
      [
        {
          kind: 'decided',
          decision: 20,
          window: 'action_block',
          seat: 0,
          choice: { index: 1, kind: 'play', card: { id: CARD_IDS.govern } },
        },
      ],
      2,
      botVsBotView,
      botVsBotView,
      copies,
    )
    expect(botBeat.relevant).toBe(false)
    expect(botBeat.delayMs).toBe(750)

    const selfTargetedView = {
      ...botVsBotView,
      action: {
        ...botVsBotView.action,
        target: { kind: 'seat' as const, seat: 2 },
      },
    }
    const relBeat = paceForEvents(
      [
        {
          kind: 'decided',
          decision: 21,
          window: 'action_block',
          seat: 0,
          choice: { index: 1, kind: 'play', card: { id: CARD_IDS.govern } },
        },
      ],
      2,
      selfTargetedView,
      selfTargetedView,
      copies,
    )
    expect(relBeat.relevant).toBe(true)
    expect(relBeat.delayMs).toBe(RELEVANT_HOLD_MS)
    expect(relBeat.featured?.tag).toBe('PLAYED')
    expect(relBeat.featured?.cardId).toBe(CARD_IDS.govern)

    // Opponent reactions played during viewer's own turn also hold.
    const selfTurnView = {
      ...fx.view,
      active: 2,
      action: null,
      combat: null,
    }
    const selfTurnBeat = paceForEvents(
      [
        {
          kind: 'decided',
          decision: 22,
          window: 'action_after_combat',
          seat: 1,
          choice: { index: 1, kind: 'play', card: { id: CARD_IDS.deflection } },
        },
      ],
      2,
      selfTurnView,
      selfTurnView,
      copies,
    )
    expect(selfTurnBeat.relevant).toBe(true)
    expect(selfTurnBeat.delayMs).toBe(RELEVANT_HOLD_MS)
  })
})

describe('playtest UX fixes (GainStrength, SeatArea strip, SearchOverlay copy counts)', () => {
  it('surfaces GainStrength with source card, bonus, and explicit hint on action card and StagePanel', () => {
    const fx = buildFivePlayerChaosFixture()
    const actingCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const blockerCopy = fx.view.seats[3]!.ready[0]!.card.copy!
    const showOfForceId = 101750 // Show of Force
    const combatView = {
      ...fx.view,
      active: 2,
      action: {
        seat: 2,
        acting: actingCopy,
        kind: 'card' as const,
        step: 'blocked' as const,
        card: { id: showOfForceId },
        mode: { index: 0, line: 0, disciplines: [] },
        x: null,
        source: null,
        target: null,
        bleed_target: 3,
        bleed: 2,
        stealth: 0,
        blocker: blockerCopy,
        intercept: 0,
        joint_blocker: null,
        declined: [] as number[],
        declining: false,
      },
      combat: {
        minions: [actingCopy, blockerCopy] as [number, number],
        round: 1,
        range: null,
        sides: [
          { minion: actingCopy, strike: null, maneuvers: 0, presses: 0, second: null, second_strike: null },
          { minion: blockerCopy, strike: null, maneuvers: 0, presses: 0, second: null, second_strike: null },
        ],
      },
      referendum: null,
    }
    const dec: Decision = {
      ...fx.decision!,
      seat: 2,
      window: 'combat_before_range',
      source: null,
      purpose: null,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'gain_strength',
          actor: actingCopy,
          card: { id: showOfForceId },
          effects: [{ kind: 'strength', n: 1, on: 'actor', copy: actingCopy }],
        },
      ],
      view: combatView,
    }
    const inter = computeInteraction(dec, combatView, {})
    const combatChoices = getCombatDirectChoices(dec, combatView, inter)
    expect(combatChoices.map((o) => o.kind)).toEqual(['gain_strength'])

    const boardChoices = getBoardCardChoices(dec, combatView, inter)
    expect(boardChoices.map((o) => o.kind)).toEqual(['gain_strength'])

    expect(formatCompactOption(dec.options[1]!, combatView).label).toBe('Gain +1 strength')
    expect(
      formatCompactOption(dec.options[1]!, combatView, { includeCardName: true }).label,
    ).toBe(`Gain +1 strength (${cardDisplayName(showOfForceId)})`)

    const hint = formatDecisionPrompt(dec, combatView, inter, 2)
    expect(hint).toBe(
      `Before range — ${cardDisplayName(showOfForceId)}: gain +1 strength or pass`,
    )

    const stubController = {
      view: combatView,
      decision: dec,
      interaction: inter,
      joined: { seat: 2 },
      influenceSlot: null,
      combatPressState: 'none',
      hovered: null,
      submitOption: () => {},
      submitAllocation: () => {},
      submitVoteAll: () => {},
      submitNameCard: () => {},
      cancelStage: () => {},
    } as never
    const stageHtml = render(StagePanel, {
      props: { view: combatView, controller: stubController },
    }).body
    expect(stageHtml).toContain(`Gain +1 strength (${cardDisplayName(showOfForceId)})`)
    expect(stageHtml).toContain(
      `Before range — ${cardDisplayName(showOfForceId)}: gain +1 strength or pass`,
    )
  })

  it('omits PREY/PRED pills in SeatArea and places pool-pill in non-shrinking strip-core', () => {
    const fx = buildFivePlayerChaosFixture()
    const seat0 = fx.view.seats[0]!
    const seatLayout = {
      seat: seat0.seat,
      flexWeight: 1,
      minWidth: 140,
      shinglePermanents: false,
      permanentStacks: [],
      minionRows: 1 as const,
    }
    const stubController = {
      view: fx.view,
      decision: null,
      interaction: computeInteraction(null, fx.view, {}),
      hovered: null,
      openPopover: null,
      onSeatClick: () => {},
      submitOption: () => {},
      onBoardCopyClick: () => {},
      onUncontrolledClick: () => {},
      onCardDrop: () => {},
    } as never
    const html = render(SeatArea, {
      props: {
        seat: seat0,
        lane: 'top',
        isSelf: false,
        isActive: false,
        compactStrip: true,
        cardWidth: 74,
        seatLayout,
        controller: stubController,
      },
    }).body
    expect(html).not.toContain('relation-pill')
    expect(html).not.toContain('>PREY<')
    expect(html).not.toContain('>PRED<')
    expect(html).toContain('strip-core')
    const coreIdx = html.indexOf('strip-core')
    const poolIdx = html.indexOf('pool-pill')
    const identityIdx = html.indexOf('strip-identity')
    expect(coreIdx).toBeGreaterThan(-1)
    expect(poolIdx).toBeGreaterThan(coreIdx)
    expect(identityIdx).toBeGreaterThan(poolIdx)
  })

  it('expands duplicate find_card copies when < 6 cards are revealed, hides filter, and badges >= 6', () => {
    const fx = buildFivePlayerChaosFixture()
    const reorderDec: Decision = {
      ...fx.decision!,
      seat: 2,
      window: 'resolution_choice',
      purpose: 'reorder',
      about: { n: 1, m: 3 },
      options: [
        {
          index: 0,
          kind: 'find_card',
          card: { id: CARD_IDS.deflection },
          zone: { seat: 2, zone: 'library' },
          count: 2,
        },
        {
          index: 1,
          kind: 'find_card',
          card: { id: CARD_IDS.govern },
          zone: { seat: 2, zone: 'library' },
        },
      ],
    }
    const smallInter = computeInteraction(reorderDec, fx.view, {})
    expect(smallInter.step).toBe('search')
    const smallDisplay = buildSearchDisplay(smallInter.searchCandidates)
    expect(smallDisplay.totalCards).toBe(3)
    expect(smallDisplay.showFilter).toBe(false)
    expect(smallDisplay.items).toHaveLength(3)
    expect(smallDisplay.items.filter((i) => i.cardId === CARD_IDS.deflection)).toHaveLength(2)
    expect(smallDisplay.items.every((i) => i.badgeCount === null)).toBe(true)

    const smallHtml = render(SearchOverlay, {
      props: {
        controller: {
          view: fx.view,
          decision: reorderDec,
          interaction: smallInter,
          joined: { seat: 2 },
          hovered: null,
          submitOption: () => {},
        } as never,
      },
    }).body
    expect(smallHtml).not.toContain('search-filter')
    expect(smallHtml).not.toContain('search-copy-badge')
    expect(smallHtml).toContain('(3)')

    const bigDec: Decision = {
      ...reorderDec,
      window: 'library_search',
      purpose: null,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'find_card',
          card: { id: CARD_IDS.deflection },
          zone: { seat: 2, zone: 'library' },
          count: 4,
        },
        {
          index: 2,
          kind: 'find_card',
          card: { id: CARD_IDS.govern },
          zone: { seat: 2, zone: 'library' },
          count: 2,
        },
      ],
    }
    const bigInter = computeInteraction(bigDec, fx.view, {})
    const bigDisplay = buildSearchDisplay(bigInter.searchCandidates)
    expect(bigDisplay.totalCards).toBe(6)
    expect(bigDisplay.showFilter).toBe(true)
    expect(bigDisplay.items).toHaveLength(2)
    expect(bigDisplay.items[0]!.badgeCount).toBe(4)
    expect(bigDisplay.items[1]!.badgeCount).toBe(2)

    const governLabel = cardDisplayName(CARD_IDS.govern)
    const filteredDisplay = buildSearchDisplay(bigInter.searchCandidates, governLabel.slice(0, 6))
    expect(filteredDisplay.matchingCards).toBe(2)
    expect(filteredDisplay.items).toHaveLength(1)
    expect(filteredDisplay.items[0]!.badgeCount).toBe(2)

    const bigHtml = render(SearchOverlay, {
      props: {
        controller: {
          view: fx.view,
          decision: bigDec,
          interaction: bigInter,
          joined: { seat: 2 },
          hovered: null,
          submitOption: () => {},
        } as never,
      },
    }).body
    expect(bigHtml).toContain('search-filter')
    expect(bigHtml).toContain('search-copy-badge')
    expect(bigHtml).toContain('×4')
    expect(bigHtml).toContain('×2')
    expect(bigHtml).toContain('(6)')
  })
})

function createStubSession() {
  const handlers = new Map<string, Set<(payload: unknown) => void>>()
  const answers: Array<[number, number]> = []
  const session = {
    state: 'open' as const,
    on(event: string, fn: (payload: unknown) => void) {
      let set = handlers.get(event)
      if (!set) {
        set = new Set()
        handlers.set(event, set)
      }
      set.add(fn)
      return () => set!.delete(fn)
    },
    emit(event: string, payload: unknown) {
      for (const fn of handlers.get(event) ?? []) fn(payload)
    },
    answer(decision: number, option: number) {
      answers.push([decision, option])
    },
    close() {},
  }
  return { session, answers }
}

describe('opponent hold on own impulse and locked attachment visibility', () => {

  it('skips or cancels opponent hold when next impulse pauses on the viewer, and holds when fast-forwarding', () => {
    vi.useFakeTimers()
    try {
      const fx = buildFivePlayerChaosFixture()
      const selfTargetedView = {
        ...fx.view,
        active: 0,
        action: {
          ...fx.view.action!,
          seat: 0,
          acting: fx.view.seats[0]!.ready[0]!.card.copy!,
          blocker: null,
          target: { kind: 'seat' as const, seat: 2 },
        },
        combat: null,
      }
      const joinedMsg: JoinedMessage = {
        type: 'joined',
        seq: 1,
        game: 'test-game',
        engine: 'test',
        protocol: '3.9.0',
        seat: 2,
        seats: [],
        spectator: false,
        settings: { prompt_mode: 'smart', views: 'steps', text: true },
        view: selfTargetedView,
      }
      const relevantPlay = (seq: number, decision: number, cardId: number): EventsMessage => ({
        type: 'events',
        seq,
        view: selfTargetedView,
        events: [
          {
            kind: 'decided',
            decision,
            window: 'action_block',
            seat: 0,
            choice: { index: 1, kind: 'play', card: { id: cardId } },
          },
        ],
      })
      const silentPass = (seq: number, decision: number): EventsMessage => ({
        type: 'events',
        seq,
        view: selfTargetedView,
        events: [
          {
            kind: 'decided',
            decision,
            window: 'action_block',
            seat: 1,
            choice: { index: 0, kind: 'pass' },
          },
        ],
      })
      const viewerDecision = (seq: number, decision: number): DecisionMessage => ({
        type: 'decision',
        seq,
        ...fx.decision!,
        decision,
        view: selfTargetedView,
        options: [
          { index: 0, kind: 'pass' },
          { index: 1, kind: 'declare_block', actor: fx.view.seats[2]!.ready[0]!.card.copy! },
        ],
      })

      // Single opponent play + viewer decision: hold cancels immediately.
      const s1 = createStubSession()
      const c1 = new GameController('http://127.0.0.1:0')
      c1.attachSession(s1.session as unknown as ZvtesSession)
      s1.session.emit('joined', joinedMsg)
      s1.session.emit('events', relevantPlay(2, 10, CARD_IDS.govern))
      expect(c1.pacing).toBe(true)
      expect(c1.paceBeat?.relevant).toBe(true)

      s1.session.emit('decision', viewerDecision(3, 11))
      expect(c1.pacing).toBe(false)
      expect(c1.paceBeat).toBeNull()
      expect(c1.decision?.decision).toBe(11)
      c1.disconnect()

      // Relevant play + 0ms pass + viewer decision: cancels immediately.
      const s2 = createStubSession()
      const c2 = new GameController('http://127.0.0.1:0')
      c2.attachSession(s2.session as unknown as ZvtesSession)
      s2.session.emit('joined', joinedMsg)
      s2.session.emit('events', relevantPlay(2, 20, CARD_IDS.govern))
      s2.session.emit('events', silentPass(3, 21))
      expect(c2.pacing).toBe(true)
      s2.session.emit('decision', viewerDecision(4, 22))
      expect(c2.pacing).toBe(false)
      expect(c2.paceBeat).toBeNull()
      expect(c2.decision?.decision).toBe(22)
      c2.disconnect()

      // Multiple plays before viewer decision: holds first, skips second.
      const s3 = createStubSession()
      const c3 = new GameController('http://127.0.0.1:0')
      c3.attachSession(s3.session as unknown as ZvtesSession)
      s3.session.emit('joined', joinedMsg)
      s3.session.emit('events', relevantPlay(2, 30, CARD_IDS.govern))
      s3.session.emit('events', relevantPlay(3, 31, CARD_IDS.deflection))
      s3.session.emit('decision', viewerDecision(4, 32))
      expect(c3.pacing).toBe(true)
      expect(c3.paceBeat?.relevant).toBe(true)
      expect(c3.paceBeat?.featured?.cardId).toBe(CARD_IDS.govern)
      expect(c3.decision).toBeNull()

      vi.advanceTimersByTime(RELEVANT_HOLD_MS)
      expect(c3.pacing).toBe(false)
      expect(c3.paceBeat).toBeNull()
      expect(c3.decision?.decision).toBe(32)
      c3.disconnect()

      // Auto-passed single-pass decision keeps the hold (table fast-forwards).
      const s4 = createStubSession()
      const c4 = new GameController('http://127.0.0.1:0')
      c4.attachSession(s4.session as unknown as ZvtesSession)
      s4.session.emit('joined', joinedMsg)
      s4.session.emit('events', relevantPlay(2, 40, CARD_IDS.govern))
      const autoPassDecision: DecisionMessage = {
        ...viewerDecision(3, 41),
        options: [{ index: 0, kind: 'pass' }],
      }
      s4.session.emit('decision', autoPassDecision)
      expect(c4.pacing).toBe(true)
      expect(c4.paceBeat?.relevant).toBe(true)
      expect(s4.answers).toHaveLength(0)

      vi.advanceTimersByTime(RELEVANT_HOLD_MS)
      expect(c4.pacing).toBe(false)
      expect(s4.answers).toEqual([[41, 0]])
      c4.disconnect()
    } finally {
      vi.useRealTimers()
    }
  })

  it('renders locked attachments in MinionStack with unmistakable lock class, badge, and title', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseMinion = fx.view.seats[2]!.ready[0]!
    const minionWithAttachments = {
      ...baseMinion,
      cards: [
        {
          card: { id: CARD_IDS.ravenSpy, copy: 9001 },
          controller: 2,
          locked: true,
          counters: 1,
        },
        {
          card: { id: CARD_IDS.heart, copy: 9002 },
          controller: 2,
          locked: false,
          counters: 0,
        },
      ],
    }

    const html = render(MinionStack, {
      props: {
        minion: minionWithAttachments,
        cardWidth: 100,
        rim: 'none' as const,
        rimForCopy: () => 'none' as const,
        isActing: false,
        isBlocker: false,
        inCombat: false,
        onMinionClick: () => {},
        onAttachmentClick: () => {},
        onMoreAttachmentsClick: () => {},
        onHoverMinion: () => {},
        onHoverAttachment: () => {},
      },
    }).body

    expect(html).toMatch(/class="att-card-layer\b[^"]*\batt-locked\b/)
    expect(html).toContain('att-locked-badge')
    expect(html).toContain('>LOCKED<')
    expect(html).toContain('(Locked)')
    expect(html.match(/att-locked-badge/g)).toHaveLength(1)
    expect(html.match(/att-locked(?=["\s])/g)).toHaveLength(1)
  })

  it('surfaces Priscus ballots, Prisci +3 block tally, sibling vote counts, and Igoli auction in StagePanel and interaction', () => {
    const fx = buildFivePlayerChaosFixture()
    const minion = fx.view.seats[2]!.ready[0]!
    const mCopy = minion.card.copy!

    // Prisci sub-referendum tally states.
    expect(
      formatPrisciTally({
        caller: 0,
        step: 'polling',
        votes_for: 2,
        votes_against: 0,
        terms: {},
        votes: [],
      }),
    ).toBeNull()
    expect(
      formatPrisciTally({
        caller: 0,
        step: 'polling',
        votes_for: 3,
        votes_against: 0,
        ballots_for: 2,
        ballots_against: 1,
        terms: {},
        votes: [],
      }),
    ).toEqual({
      ballotsFor: 2,
      ballotsAgainst: 1,
      leader: 'for',
      blockLabel: '+3 FOR',
    })
    expect(
      formatPrisciTally({
        caller: 0,
        step: 'polling',
        votes_for: 0,
        votes_against: 3,
        ballots_for: 1,
        ballots_against: 2,
        terms: {},
        votes: [],
      }),
    ).toEqual({
      ballotsFor: 1,
      ballotsAgainst: 2,
      leader: 'against',
      blockLabel: '+3 AGAINST',
    })
    expect(
      formatPrisciTally({
        caller: 0,
        step: 'polling',
        votes_for: 0,
        votes_against: 0,
        ballots_for: 1,
        ballots_against: 1,
        terms: {},
        votes: [],
      }),
    ).toEqual({
      ballotsFor: 1,
      ballotsAgainst: 1,
      leader: 'tied',
      blockLabel: 'tied (+0)',
    })

    // VoteAll button formatting & enablement (including 0-vote Priscus).
    expect(formatVoteAllButtons({ favor: 4, against: 4 })).toEqual({
      canFavor: true,
      canAgainst: true,
      favorLabel: 'Vote All For (4)',
      againstLabel: 'Against (4)',
    })
    expect(
      formatVoteAllButtons({
        favor: 0,
        against: 0,
        ballots_favor: 1,
        ballots_against: 0,
      }),
    ).toEqual({
      canFavor: true,
      canAgainst: false,
      favorLabel: 'Vote All For (1 Priscus)',
      againstLabel: 'Against (0)',
    })
    expect(
      formatVoteAllButtons({
        favor: 2,
        against: 1,
        ballots_favor: 1,
        ballots_against: 2,
      }),
    ).toEqual({
      canFavor: true,
      canAgainst: true,
      favorLabel: 'Vote All For (2 + 1 Priscus)',
      againstLabel: 'Against (1 + 2 Priscus)',
    })

    // Pass relabels as Abstain even when only Priscus ballots are castable.
    const priscusDecision: Decision = {
      ...fx.decision!,
      window: 'referendum_polling',
      votes: { favor: 0, against: 0, ballots_favor: 1, ballots_against: 1 },
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'cast_votes',
          minion: mCopy,
          favor: true,
          effects: [
            { kind: 'votes', n: 0, favor: true },
            { kind: 'votes', n: 1, favor: true, detail: 'prisci_ballot' },
          ],
        },
        {
          index: 2,
          kind: 'cast_votes',
          minion: mCopy,
          favor: false,
          effects: [
            { kind: 'votes', n: 0, favor: false },
            { kind: 'votes', n: 1, favor: false, detail: 'prisci_ballot' },
          ],
        },
      ],
    }
    expect(formatPassOption({ index: 0, kind: 'pass' }, fx.view, priscusDecision).label).toBe(
      'Abstain',
    )

    // Individual vote option pills & describeOption across Prisci + siblings.
    const priscusOpt = priscusDecision.options[1]!
    expect(formatVoteAmounts(priscusOpt)).toBe('1 Priscus ballot')
    expect(formatCompactOption(priscusOpt, fx.view).label).toBe('For (1 Priscus ballot)')
    expect(describeOption(priscusOpt, fx.view)).toBe(`${minion.name}: FOR (1 Priscus ballot)`)

    const gratianoOpt = {
      index: 3,
      kind: 'cast_votes' as const,
      minion: mCopy,
      favor: false,
      effects: [
        { kind: 'votes' as const, n: 0, favor: false },
        { kind: 'votes' as const, n: 2, favor: false, detail: 'prisci_ballot' },
      ],
    }
    expect(formatCompactOption(gratianoOpt, fx.view).label).toBe('Against (2 Priscus ballots)')

    const genevieveOpt = {
      index: 4,
      kind: 'cast_votes' as const,
      minion: mCopy,
      favor: true,
      effects: [
        { kind: 'votes' as const, n: 1, favor: true },
        { kind: 'votes' as const, n: 1, favor: true, detail: 'prisci_ballot' },
      ],
    }
    expect(formatCompactOption(genevieveOpt, fx.view).label).toBe(
      'For (1 vote + 1 Priscus ballot)',
    )

    expect(
      formatCompactOption(
        {
          index: 5,
          kind: 'cast_edge',
          favor: true,
          effects: [{ kind: 'votes', n: 3, favor: true }],
        },
        fx.view,
      ).label,
    ).toBe('Burn Edge: For (3 votes)')
    expect(
      formatCompactOption(
        {
          index: 6,
          kind: 'cast_granted_votes',
          favor: false,
          effects: [{ kind: 'votes', n: 4, favor: false }],
        },
        fx.view,
      ).label,
    ).toBe('Granted: Against (4 votes)')
    expect(
      describeOption(
        {
          index: 6,
          kind: 'cast_granted_votes',
          favor: false,
          effects: [{ kind: 'votes', n: 4, favor: false }],
        },
        fx.view,
      ),
    ).toBe('Granted: AGAINST (4 votes)')
    expect(
      formatCompactOption(
        {
          index: 7,
          kind: 'cast_card_vote',
          favor: true,
          effects: [
            { kind: 'pool', n: -1, cost: true },
            { kind: 'votes', n: 2, favor: true },
          ],
        },
        fx.view,
      ).label,
    ).toBe('1 Pool → For (2 votes)')
    expect(
      formatCompactOption(
        {
          index: 8,
          kind: 'burn_for_vote',
          card: { id: CARD_IDS.krc },
          favor: false,
          effects: [{ kind: 'votes', n: 2, favor: false }],
        },
        fx.view,
        { includeCardName: true },
      ).label,
    ).toBe(`Burn ${cardDisplayName(CARD_IDS.krc)}: Against (2 votes)`)

    // Igoli's Loyalty (favor_auction) & coerced_side prompts and options.
    const igoliDec: Decision = {
      ...fx.decision!,
      window: 'resolution_choice',
      purpose: 'favor_auction',
      about: { n: 2, minion: mCopy },
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'set_x', amount: 2 },
      ],
    }
    const igoliInter = computeInteraction(igoliDec, fx.view, {})
    expect(formatDecisionPrompt(igoliDec, fx.view, igoliInter, 2)).toBe(
      "Igoli's Loyalty: cast all vampires' votes & ballots FOR for 2 pool?",
    )
    expect(formatCompactOption(igoliDec.options[1]!, fx.view, { decision: igoliDec }).label).toBe(
      'Accept +2 pool (All For)',
    )
    expect(formatPassOption(igoliDec.options[0]!, fx.view, igoliDec).label).toBe('Decline')

    // StagePanel renders live Prisci tally and enabled 0-vote Vote All.
    const refView = {
      ...fx.view,
      action: null,
      combat: null,
      referendum: {
        caller: 0,
        card: CARD_IDS.krc,
        step: 'polling' as const,
        votes_for: 3,
        votes_against: 0,
        ballots_for: 1,
        ballots_against: 0,
        terms: {},
        votes: [{ seat: 0, source: 'vampire' as const, favor: true, n: 0, ballots: 1 }],
      },
    }
    const priscusInter = computeInteraction(priscusDecision, refView, {})
    const stubController = {
      view: refView,
      decision: priscusDecision,
      interaction: priscusInter,
      joined: { seat: 2 },
      influenceSlot: null,
      combatPressState: 'none',
      hovered: null,
      submitOption: () => {},
      submitAllocation: () => {},
      voteAll: () => {},
      submitNameCard: () => {},
      cancelStage: () => {},
    } as never
    const stageHtml = render(StagePanel, {
      props: { view: refView, controller: stubController },
    }).body
    expect(stageHtml).toContain('FOR 3')
    expect(stageHtml).toContain('PRISCI')
    expect(stageHtml).toContain('+3 FOR')
    expect(stageHtml).toContain('Vote All For (1 Priscus)')
    expect(stageHtml).toContain('Against (1 Priscus)')
    expect(stageHtml).not.toContain('disabled')
  })

  it('formats vote and Priscus ballot casts in the game log across all vote kinds', () => {
    const fx = buildFivePlayerChaosFixture()
    const minion = fx.view.seats[2]!.ready[0]!
    const mCopy = minion.card.copy!
    const copies: CopyDirectory = new Map()
    indexTableViewCopies(copies, fx.view)

    const entries = appendEventsToLog(
      [],
      [
        {
          kind: 'decided',
          decision: 10,
          seat: 2,
          window: 'referendum_polling',
          choice: {
            index: 1,
            kind: 'cast_votes',
            minion: mCopy,
            favor: true,
            effects: [
              { kind: 'votes', n: 0, favor: true },
              { kind: 'votes', n: 1, favor: true, detail: 'prisci_ballot' },
            ],
          },
        },
        {
          kind: 'decided',
          decision: 11,
          seat: 2,
          window: 'referendum_polling',
          choice: {
            index: 2,
            kind: 'cast_votes',
            minion: mCopy,
            favor: false,
            effects: [
              { kind: 'votes', n: 1, favor: false },
              { kind: 'votes', n: 2, favor: false, detail: 'prisci_ballot' },
            ],
          },
        },
        {
          kind: 'decided',
          decision: 12,
          seat: 0,
          window: 'referendum_polling',
          choice: {
            index: 1,
            kind: 'cast_edge',
            favor: true,
            effects: [{ kind: 'votes', n: 2, favor: true }],
          },
        },
        {
          kind: 'decided',
          decision: 13,
          seat: 1,
          window: 'referendum_polling',
          choice: {
            index: 1,
            kind: 'cast_card_vote',
            favor: true,
            effects: [
              { kind: 'pool', n: -1, cost: true },
              { kind: 'votes', n: 2, favor: true },
            ],
          },
        },
        {
          kind: 'decided',
          decision: 14,
          seat: 3,
          window: 'referendum_polling',
          choice: {
            index: 1,
            kind: 'cast_granted_votes',
            favor: false,
            effects: [{ kind: 'votes', n: 4, favor: false }],
          },
        },
        {
          kind: 'decided',
          decision: 15,
          seat: 4,
          window: 'referendum_polling',
          choice: {
            index: 1,
            kind: 'burn_for_vote',
            card: { id: CARD_IDS.krc },
            favor: true,
            effects: [{ kind: 'votes', n: 2, favor: true }],
          },
        },
      ],
      { copies },
    )

    const flat = entries.map((e) =>
      e.tokens
        .map((t) =>
          t.kind === 'seat'
            ? t.letter
            : t.kind === 'card'
              ? t.name
              : t.kind === 'text' || t.kind === 'delta'
                ? t.text
                : '',
        )
        .join(''),
    )
    expect(entries.every((e) => e.kind === 'referendum')).toBe(true)
    expect(flat).toEqual([
      `C ${minion.name}: casts 1 Priscus ballot FOR`,
      `C ${minion.name}: casts 1 vote + 2 Priscus ballots AGAINST`,
      'A burns Edge (2 votes) FOR',
      'B burns 1 pool for 2 votes FOR',
      'D casts granted 4 votes AGAINST',
      `E burns ${cardDisplayName(CARD_IDS.krc)} for 2 votes FOR`,
    ])
  })
})

describe('move_between prompts, SetX sibling audit, and non-hand play presentation', () => {
  it('formats move_between prompts, 0/N blood set_x options, and Move nothing more pass across Heidelberg Castle and Communal Haven', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchon = fx.view.seats[2]!.ready[0]!
    const nergal = fx.view.seats[2]!.ready[2]!
    const fanchonCopy = fanchon.card.copy!
    const nergalCopy = nergal.card.copy!

    // Step 1: recipient pick (detail absent).
    const step1: Decision = {
      ...fx.decision!,
      window: 'resolution_choice',
      purpose: 'move_between',
      about: { minion: fanchonCopy },
      options: [{ index: 0, kind: 'choose_minion', minion: nergalCopy }],
    }
    const inter1 = computeInteraction(step1, fx.view, {})
    expect(formatDecisionPrompt(step1, fx.view, inter1, 2)).toBe(
      `Choose vampire to move blood, equipment, or retainers with ${fanchon.name}`,
    )

    // Step 2: blood amount (detail: 'blood'), 0 notes equipment/retainers.
    const step2: Decision = {
      ...fx.decision!,
      window: 'resolution_choice',
      purpose: 'move_between',
      about: { minion: fanchonCopy, to: nergalCopy, detail: 'blood' },
      options: [
        { index: 0, kind: 'set_x', amount: 0 },
        { index: 1, kind: 'set_x', amount: 1 },
        { index: 2, kind: 'set_x', amount: 3 },
      ],
    }
    const inter2 = computeInteraction(step2, fx.view, {})
    expect(formatDecisionPrompt(step2, fx.view, inter2, 2)).toBe(
      `Move blood from ${fanchon.name} to ${nergal.name} (equipment/retainers follow)`,
    )
    expect(
      formatCompactOption(step2.options[0]!, fx.view, { decision: step2 }),
    ).toEqual({
      label: '0 blood (equipment/retainers follow)',
      tone: 'default',
    })
    expect(
      formatCompactOption(step2.options[1]!, fx.view, { decision: step2 }),
    ).toEqual({
      label: '1 blood',
      tone: 'to-blood',
    })
    expect(
      formatCompactOption(step2.options[2]!, fx.view, { decision: step2 }),
    ).toEqual({
      label: '3 blood',
      tone: 'to-blood',
    })

    // Step 3: equipment/retainers move (detail: 'cards') + substantive pass.
    const step3: Decision = {
      ...fx.decision!,
      window: 'resolution_choice',
      purpose: 'move_between',
      about: { minion: fanchonCopy, to: nergalCopy, detail: 'cards' },
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'choose_card', card: { id: CARD_IDS.magnum, copy: 201 } },
      ],
    }
    const inter3 = computeInteraction(step3, fx.view, {})
    expect(formatDecisionPrompt(step3, fx.view, inter3, 2)).toBe(
      `Move equipment or retainers from ${fanchon.name} to ${nergal.name}`,
    )
    expect(formatPassOption(step3.options[0]!, fx.view, step3)).toEqual({
      label: 'Move nothing more',
      tone: 'default',
    })

    // Return leg (B -> A): prompts swap from/to cleanly.
    const leg2Blood: Decision = {
      ...step2,
      about: { minion: nergalCopy, to: fanchonCopy, detail: 'blood' },
    }
    const leg2Cards: Decision = {
      ...step3,
      about: { minion: nergalCopy, to: fanchonCopy, detail: 'cards' },
    }
    expect(
      formatDecisionPrompt(leg2Blood, fx.view, computeInteraction(leg2Blood, fx.view, {}), 2),
    ).toBe(`Move blood from ${nergal.name} to ${fanchon.name} (equipment/retainers follow)`)
    expect(
      formatDecisionPrompt(leg2Cards, fx.view, computeInteraction(leg2Cards, fx.view, {}), 2),
    ).toBe(`Move equipment or retainers from ${nergal.name} to ${fanchon.name}`)
  })

  it('formats audited sibling SetX purposes without falling through to raw X = N', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchon = fx.view.seats[2]!.ready[0]!
    const nergal = fx.view.seats[2]!.ready[2]!
    const fanchonCopy = fanchon.card.copy!
    const nergalCopy = nergal.card.copy!

    const cases: Array<{
      purpose: Decision['purpose']
      about?: Decision['about']
      amount: number
      expectedLabel: string
      expectedPromptPart: string
      passLabel?: string
    }> = [
      {
        purpose: 'circle_blood',
        about: { minion: fanchonCopy, to: nergalCopy },
        amount: 2,
        expectedLabel: '2 blood',
        expectedPromptPart: `Move blood from ${fanchon.name} to ${nergal.name}`,
        passLabel: 'Move nothing more',
      },
      {
        purpose: 'move_blood_up_to',
        about: { minion: fanchonCopy, to: nergalCopy },
        amount: 2,
        expectedLabel: '2 blood',
        expectedPromptPart: `Move blood from ${fanchon.name} to ${nergal.name}`,
      },
      {
        purpose: 'blood_to_card_up_to',
        about: { minion: fanchonCopy, card: { id: CARD_IDS.dreams }, n: 3 },
        amount: 2,
        expectedLabel: '2 blood',
        expectedPromptPart: `Move up to 3 blood from ${fanchon.name}`,
      },
      {
        purpose: 'steal_up_to',
        about: { minion: fanchonCopy, to: nergalCopy },
        amount: 2,
        expectedLabel: 'Steal 2 blood',
        expectedPromptPart: `Steal blood: ${nergal.name} from ${fanchon.name}`,
      },
      {
        purpose: 'burn_blood_up_to',
        about: { minion: fanchonCopy },
        amount: 2,
        expectedLabel: 'Burn 2 blood',
        expectedPromptPart: `Choose blood ${fanchon.name} burns`,
      },
      {
        purpose: 'steal_from_slot',
        about: { minion: fanchonCopy, n: 3, detail: 'named' },
        amount: 0,
        expectedLabel: '0 blood',
        expectedPromptPart: `Choose blood ${fanchon.name} steals (up to 3)`,
      },
      {
        purpose: 'steal_from_slot',
        about: { minion: fanchonCopy, n: 3, detail: 'named' },
        amount: 2,
        expectedLabel: 'Steal 2 blood',
        expectedPromptPart: `Choose blood ${fanchon.name} steals (up to 3)`,
      },
      {
        purpose: 'pool_to_vampires',
        about: { to: nergalCopy },
        amount: 3,
        expectedLabel: '3 Pool → Blood',
        expectedPromptPart: `Move pool to ${nergal.name} as blood`,
        passLabel: 'Move no more pool',
      },
      {
        purpose: 'draw_up_to',
        about: { n: 4 },
        amount: 0,
        expectedLabel: 'Draw 0',
        expectedPromptPart: 'Draw up to 4 cards',
      },
      {
        purpose: 'draw_up_to',
        about: { n: 4 },
        amount: 2,
        expectedLabel: 'Draw 2',
        expectedPromptPart: 'Draw up to 4 cards',
      },
      {
        purpose: 'take_counters_up_to',
        about: { n: 3, card: { id: CARD_IDS.dreams } },
        amount: 1,
        expectedLabel: 'Take 1 counter',
        expectedPromptPart: 'Take up to 3 counters',
      },
      {
        purpose: 'bid',
        about: { n: 2 },
        amount: 3,
        expectedLabel: 'Bid 3 pool',
        expectedPromptPart: 'Bid more than 2 pool',
        passLabel: 'Bid no more',
      },
      {
        purpose: 'boon_auction',
        about: { n: 1 },
        amount: 2,
        expectedLabel: 'Bid 2 pool',
        expectedPromptPart: 'Bid more than 1 pool',
        passLabel: 'Bid no more',
      },
      {
        purpose: 'time_auction',
        about: { n: 4 },
        amount: 5,
        expectedLabel: 'Bid 5 pool',
        expectedPromptPart: 'Bid more than 4 pool',
        passLabel: 'Bid no more',
      },
      {
        purpose: 'favor_auction',
        about: { n: 3 },
        amount: 3,
        expectedLabel: 'Accept +3 pool (All For)',
        expectedPromptPart: "Igoli's Loyalty: cast all vampires' votes & ballots FOR for 3 pool?",
        passLabel: 'Decline',
      },
      {
        purpose: 'secret_number',
        amount: 4,
        expectedLabel: '4',
        expectedPromptPart: 'Choose a secret number',
      },
      {
        purpose: 'guess_number',
        amount: 2,
        expectedLabel: '2',
        expectedPromptPart: 'Guess the number',
      },
      {
        purpose: 'named_x',
        about: { minion: fanchonCopy },
        amount: 3,
        expectedLabel: 'X = 3 (3 blood)',
        expectedPromptPart: `Choose X for ${fanchon.name}'s called political card`,
      },
      {
        purpose: 'action_x',
        about: { minion: fanchonCopy },
        amount: 2,
        expectedLabel: 'X = 2 (2 counters)',
        expectedPromptPart: `Choose X for ${fanchon.name}'s action`,
      },
    ]

    for (const c of cases) {
      const dec: Decision = {
        ...fx.decision!,
        window: 'resolution_choice',
        purpose: c.purpose,
        about: c.about,
        options: [
          ...(c.passLabel ? [{ index: 0, kind: 'pass' as const }] : []),
          { index: 1, kind: 'set_x' as const, amount: c.amount },
        ],
      }
      const inter = computeInteraction(dec, fx.view, {})
      const setX = dec.options.find((o) => o.kind === 'set_x')!
      expect(
        formatCompactOption(setX, fx.view, { decision: dec }).label,
        `${c.purpose} amount=${c.amount}`,
      ).toBe(c.expectedLabel)
      expect(
        formatDecisionPrompt(dec, fx.view, inter, 2),
        `${c.purpose} prompt`,
      ).toContain(c.expectedPromptPart)
      if (c.passLabel) {
        expect(formatPassOption(dec.options[0]!, fx.view, dec).label).toBe(
          c.passLabel,
        )
      }
    }

    // Referendum terms next_oust_pool also avoids raw X = N.
    const nextOustDec: Decision = {
      ...fx.decision!,
      window: 'referendum_terms',
      about: { detail: 'next_oust_pool' },
      options: [{ index: 0, kind: 'set_x', amount: 4 }],
    }
    expect(
      formatCompactOption(nextOustDec.options[0]!, fx.view, {
        decision: nextOustDec,
      }).label,
    ).toBe('4 pool')
  })

  it('presents pure non-hand play decisions (Spiritual Guidance, Reality Mirror, library_play_due) in SearchOverlay with card art and discipline/mode pills', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchonCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const targetCopyA = fx.view.seats[3]!.ready[0]!.card.copy!
    const targetCopyB = fx.view.seats[3]!.ready[1]!.card.copy!

    // Spiritual Guidance: own ash heap combat cards with multi-mode discs.
    const ashZone = { seat: 2, zone: 'ash_heap' as const }
    const spiritualDec: Decision = {
      ...fx.decision!,
      window: 'combat_strike',
      options: [
        {
          index: 0,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: fanchonCopy,
          zone: ashZone,
          mode: {
            index: 0,
            line: 0,
            disciplines: [{ discipline: 'dom', superior: false }],
          },
        },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: fanchonCopy,
          zone: ashZone,
          mode: {
            index: 1,
            line: 1,
            disciplines: [{ discipline: 'dom', superior: true }],
          },
        },
        {
          index: 2,
          kind: 'play',
          card: { id: CARD_IDS.freakDrive },
          actor: fanchonCopy,
          zone: ashZone,
          mode: {
            index: 0,
            line: 0,
            disciplines: [{ discipline: 'for', superior: false }],
          },
        },
      ],
    }

    const spInter = computeInteraction(spiritualDec, fx.view, {})
    expect(spInter.step).toBe('search')
    expect(spInter.usableCopies.size).toBe(0)
    expect(spInter.globalOptions).toHaveLength(0)
    expect(spInter.searchCandidates).toHaveLength(2)
    expect(spInter.searchCandidates[0]!.modePills).toHaveLength(2)
    expect(spInter.searchCandidates[0]!.modePills!.map((p) => p.label)).toEqual([
      'dom',
      'DOM',
    ])
    expect(spInter.searchCandidates[1]!.modePills).toHaveLength(1)
    expect(formatDecisionPrompt(spiritualDec, fx.view, spInter, 2)).toBe(
      'Play a card from your ash heap',
    )

    // Clicking a single-option discipline pill submits directly.
    const supPill = spInter.searchCandidates[0]!.modePills![1]!
    const spPicked = selectNonHandPlay(spiritualDec, CARD_IDS.govern, ashZone, supPill)
    expect(spPicked.kind).toBe('submit')
    if (spPicked.kind === 'submit') {
      expect(spPicked.option.index).toBe(1)
    }

    // SearchOverlay SSR renders card art, zone tag, and discipline/mode pills.
    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.loadFixture({ view: fx.view, decision: spiritualDec })
    const overlayHtml = render(SearchOverlay, { props: { controller: ctrl } }).body
    expect(overlayHtml).toContain('Play a card from your ash heap')
    expect(overlayHtml).toContain('search-mode-pill')
    expect(overlayHtml).toContain('>dom<')
    expect(overlayHtml).toContain('>DOM<')
    expect(overlayHtml).toContain('C ash heap')

    // Reality Mirror: opponent's ash heap names that seat's ash heap.
    const mirrorDec: Decision = {
      ...fx.decision!,
      window: 'combat_before_range',
      options: [
        {
          index: 0,
          kind: 'play',
          card: { id: CARD_IDS.freakDrive },
          actor: fanchonCopy,
          zone: { seat: 3, zone: 'ash_heap' },
          mode: {
            index: 0,
            line: 0,
            disciplines: [{ discipline: 'for', superior: false }],
          },
        },
      ],
    }
    const mirrorInter = computeInteraction(mirrorDec, fx.view, {})
    expect(mirrorInter.step).toBe('search')
    expect(formatDecisionPrompt(mirrorDec, fx.view, mirrorInter, 2)).toBe(
      "Play a card from Seat D's ash heap",
    )
    expect(mirrorInter.searchCandidates[0]!.zoneLabel).toBe('D ash heap')

    // library_play_due: multi-target library play stages into board targets.
    const libZone = { seat: 2, zone: 'library' as const }
    const libraryDueDec: Decision = {
      ...fx.decision!,
      window: 'combat_strike',
      options: [
        {
          index: 0,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          actor: fanchonCopy,
          zone: libZone,
          mode: { index: 0, line: 0 },
          target: { kind: 'card', copy: targetCopyA },
        },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          actor: fanchonCopy,
          zone: libZone,
          mode: { index: 0, line: 0 },
          target: { kind: 'card', copy: targetCopyB },
        },
      ],
    }
    const libInter = computeInteraction(libraryDueDec, fx.view, {})
    expect(libInter.step).toBe('search')
    expect(formatDecisionPrompt(libraryDueDec, fx.view, libInter, 2)).toBe(
      'Play a card from your library',
    )
    const libPill = libInter.searchCandidates[0]!.modePills![0]!
    const libStage = selectNonHandPlay(
      libraryDueDec,
      CARD_IDS.deflection,
      libZone,
      libPill,
      libInter.renderedCopies,
    )
    expect(libStage.kind).toBe('stage')
    if (libStage.kind !== 'stage') return
    const afterLibStage = computeInteraction(libraryDueDec, fx.view, libStage.stage)
    expect(afterLibStage.step).toBe('target')
    expect(afterLibStage.stagedHandId).toBeNull()
    expect(afterLibStage.stagedPlayCardId).toBe(CARD_IDS.deflection)
    expect(afterLibStage.candidateCopies.has(targetCopyA)).toBe(true)
    expect(afterLibStage.candidateCopies.has(targetCopyB)).toBe(true)
    expect(getResolvingCard(libraryDueDec, fx.view, afterLibStage)?.id).toBe(
      CARD_IDS.deflection,
    )
    const libSubmit = clickBoardCopy(
      libraryDueDec,
      targetCopyB,
      libStage.stage,
      afterLibStage,
    )
    expect(libSubmit.kind).toBe('submit')
    if (libSubmit.kind === 'submit') {
      expect(libSubmit.option.index).toBe(1)
    }
  })

  it('surfaces mixed-window non-hand play options in Stage instead of hiding them behind actor', () => {
    const fx = buildFivePlayerChaosFixture()
    const fanchon = fx.view.seats[2]!.ready[0]!
    const fanchonCopy = fanchon.card.copy!
    const nergalCopy = fx.view.seats[2]!.ready[2]!.card.copy!

    const mixedDec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'take_action',
          action: 'bleed',
          actor: fanchonCopy,
          target: { kind: 'seat', seat: 3 },
        },
        {
          index: 2,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: fanchonCopy,
          mode: {
            index: 0,
            line: 0,
            disciplines: [{ discipline: 'dom', superior: false }],
          },
        },
        {
          index: 3,
          kind: 'play',
          card: { id: CARD_IDS.freakDrive },
          actor: nergalCopy,
          zone: { seat: 3, zone: 'ash_heap' },
          mode: {
            index: 0,
            line: 0,
            disciplines: [{ discipline: 'for', superior: true }],
          },
        },
      ],
    }

    expect(isNonHandPlayOption(mixedDec.options[2]!)).toBe(false)
    expect(isNonHandPlayOption(mixedDec.options[3]!)).toBe(true)

    const inter = computeInteraction(mixedDec, fx.view, {})
    expect(inter.step).toBe('none')
    // Non-hand play surfaces in globalOptions & Stage, not behind actor.
    expect(inter.usableCopies.has(nergalCopy)).toBe(false)
    expect(inter.globalOptions.map((o) => o.index)).toEqual([3])
    expect(getStageChoices(mixedDec, fx.view, inter).map((o) => o.index)).toEqual([3])

    // With a resolving card visible, non-hand play stays in Stage.
    const withActionView = {
      ...fx.view,
      action: {
        seat: 2,
        acting: fanchonCopy,
        kind: 'card' as const,
        step: 'open' as const,
        card: { id: CARD_IDS.dreams },
        stealth: 0,
        declined: [],
      },
    }
    const interWithAction = computeInteraction(mixedDec, withActionView, {})
    expect(getBoardCardChoices(mixedDec, withActionView, interWithAction)).toHaveLength(0)
    expect(
      getStageChoices(mixedDec, withActionView, interWithAction).map((o) => o.index),
    ).toEqual([3])

    // Compact label includes card name, actor, and ash-heap zone tag.
    const compact = formatCompactOption(mixedDec.options[3]!, fx.view, {
      decision: mixedDec,
    })
    expect(compact.label).toContain(cardDisplayName(CARD_IDS.freakDrive))
    expect(compact.label).toContain('[D ash]')

    // Clicking actor does not mix non-hand plays into its minion action menu.
    const sameActorMixed: Decision = {
      ...mixedDec,
      options: [
        mixedDec.options[0]!,
        mixedDec.options[1]!,
        { ...mixedDec.options[3]!, actor: fanchonCopy },
      ],
    }
    const samInit = computeInteraction(sameActorMixed, fx.view, {})
    const samClick = clickBoardCopy(sameActorMixed, fanchonCopy, {}, samInit)
    expect(samClick.kind).toBe('submit')
    if (samClick.kind === 'submit') {
      expect(samClick.option.index).toBe(1)
    }

    // StagePanel SSR renders the non-hand play section and option directly.
    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.loadFixture({ view: fx.view, decision: mixedDec })
    const stageHtml = render(StagePanel, {
      props: { view: fx.view, controller: ctrl },
    }).body
    expect(stageHtml).toContain('PLAY FROM ASH HEAP')
    expect(stageHtml).toContain('[D ash]')
  })
})

describe('playtest defects and right-column order', () => {
  it('batch-sends burn_pool on per-counter riders for all N remaining counters and stops when the rider window ends', () => {
    const fx = buildFivePlayerChaosFixture()
    const actorCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const riderSource = { id: 101815, copy: 404 }
    const riderDecision = (seq: number, decision: number, left: number): DecisionMessage => ({
      type: 'decision',
      seq,
      decision,
      seat: 2,
      undo: true,
      window: 'rider_terms',
      source: riderSource,
      about: { detail: 'pool_or_blood', n: left },
      view: fx.view,
      options: [
        { index: 0, kind: 'burn_pool' },
        { index: 1, kind: 'burn_blood_from', minion: actorCopy },
      ],
    })
    const joinedMsg: JoinedMessage = {
      type: 'joined',
      seq: 1,
      game: 'rider-test',
      engine: 'test',
      protocol: '3.9.0',
      seat: 2,
      seats: [],
      spectator: false,
      settings: { prompt_mode: 'smart', views: 'steps', text: true },
      view: fx.view,
    }

    expect(
      formatCompactOption(
        { index: 0, kind: 'burn_pool' },
        fx.view,
        { decision: riderDecision(2, 267, 3) },
      ).label,
    ).toBe('Burn 3 pool')
    expect(
      formatCompactOption(
        { index: 0, kind: 'burn_pool' },
        fx.view,
        {
          decision: {
            ...riderDecision(2, 267, 1),
            purpose: 'blood_or_pool',
            about: { n: 1, m: 2 },
          },
        },
      ).label,
    ).toBe('Burn 2 pool')

    const s1 = createStubSession()
    const c1 = new GameController('http://127.0.0.1:0')
    c1.attachSession(s1.session as unknown as ZvtesSession)
    s1.session.emit('joined', joinedMsg)
    const d1 = riderDecision(2, 267, 3)
    s1.session.emit('decision', d1)
    c1.submitOption(d1.options[0]!)
    s1.session.emit('decision', riderDecision(3, 268, 2))
    s1.session.emit('decision', riderDecision(4, 269, 1))
    const afterRider: DecisionMessage = {
      type: 'decision',
      seq: 5,
      decision: 270,
      seat: 2,
      undo: true,
      window: 'unlock_abilities',
      view: fx.view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'use_ability', card: { id: CARD_IDS.dreams, copy: 500 }, ability: 0 },
      ],
    }
    s1.session.emit('decision', afterRider)
    expect(s1.answers).toEqual([
      [267, 0],
      [268, 0],
      [269, 0],
    ])
    expect(c1.decision?.decision).toBe(270)
    c1.disconnect()

    const s2 = createStubSession()
    const c2 = new GameController('http://127.0.0.1:0')
    c2.attachSession(s2.session as unknown as ZvtesSession)
    s2.session.emit('joined', joinedMsg)
    const dEarly = riderDecision(2, 300, 3)
    s2.session.emit('decision', dEarly)
    c2.submitOption(dEarly.options[0]!)
    const interrupted: DecisionMessage = {
      type: 'decision',
      seq: 3,
      decision: 301,
      seat: 2,
      undo: true,
      window: 'master_phase',
      view: fx.view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'play', card: { id: CARD_IDS.dreams } },
      ],
    }
    s2.session.emit('decision', interrupted)
    expect(s2.answers).toEqual([[300, 0]])
    expect(c2.decision?.decision).toBe(301)
    c2.disconnect()

    const s3 = createStubSession()
    const c3 = new GameController('http://127.0.0.1:0')
    c3.attachSession(s3.session as unknown as ZvtesSession)
    s3.session.emit('joined', joinedMsg)
    const interruptBurn: DecisionMessage = {
      ...riderDecision(2, 400, 2),
      purpose: 'lock_or_pay',
    }
    s3.session.emit('decision', interruptBurn)
    c3.submitOption(interruptBurn.options[0]!)
    s3.session.emit('decision', riderDecision(3, 401, 2))
    expect(s3.answers).toEqual([[400, 0]])
    expect(c3.decision?.decision).toBe(401)
    c3.disconnect()

    expect(createPendingRiderBurnPool(d1, d1.options[1]!)).toBeNull()
    const pending = createPendingRiderBurnPool(d1, d1.options[0]!)
    expect(pending).toEqual({ remaining: 2, sourceCopy: 404, detail: 'pool_or_blood' })
    expect(
      matchPendingRiderBurnPool(pending, {
        ...riderDecision(3, 268, 2),
        source: { id: 101815, copy: 999 },
      }),
    ).toBeNull()
  })

  it('logs non-hidden effect-resolution choices and skips hidden redacted choices', () => {
    const fx = buildFivePlayerChaosFixture()
    const copies: CopyDirectory = new Map()
    indexTableViewCopies(copies, fx.view)
    const actor = fx.view.seats[2]!.ready[0]!
    const targetMinion = fx.view.seats[1]!.ready[0]!

    const entries = appendEventsToLog(
      [],
      [
        {
          kind: 'decided',
          decision: 369,
          seat: 4,
          window: 'master_phase',
          choice: {
            index: 4,
            kind: 'use_ability',
            card: { id: CARD_IDS.dreams, copy: 501 },
            ability: 0,
          },
        },
        {
          kind: 'decided',
          decision: 370,
          seat: 4,
          window: 'play_terms',
          choice: {
            index: 2,
            kind: 'discard',
            card: { id: CARD_IDS.vessel },
          },
        },
        {
          kind: 'decided',
          decision: 371,
          seat: 3,
          window: 'resolution_choice',
          choice: {
            index: 3,
            kind: 'discard',
            card: { id: CARD_IDS.deflection },
          },
        },
        {
          kind: 'decided',
          decision: 372,
          seat: 2,
          window: 'card_as_played',
          source: { id: CARD_IDS.govern },
          choice: { index: 1, kind: 'pay_to_cancel' },
        },
        {
          kind: 'decided',
          decision: 373,
          seat: 1,
          window: 'resolution_choice',
          choice: { index: 1, kind: 'discard', card: { id: null, copy: null } },
        },
        {
          kind: 'decided',
          decision: 374,
          seat: 1,
          window: 'library_search',
          choice: { index: 1, kind: 'find_card', card: { id: null, copy: null } },
        },
        {
          kind: 'decided',
          decision: 375,
          seat: 1,
          window: 'resolution_choice',
          choice: { index: 1, kind: 'set_x', amount: null },
        },
        {
          kind: 'decided',
          decision: 376,
          seat: 2,
          window: 'combat_determine_range',
          choice: {
            index: 1,
            kind: 'use_maneuver',
            effects: [{ kind: 'maneuver', range: 'long' }],
          },
        },
        {
          kind: 'decided',
          decision: 377,
          seat: 2,
          window: 'resolution_choice',
          choice: { index: 1, kind: 'yield_contest', minion: targetMinion.card.copy! },
        },
        {
          kind: 'decided',
          decision: 378,
          seat: 2,
          window: 'minion_phase',
          choice: {
            index: 1,
            kind: 'use_ability',
            card: { id: CARD_IDS.heart, copy: 502 },
            ability: 0,
          },
        },
        {
          kind: 'action_starts',
          seat: 2,
          minion: 'vampire',
          acting: actor.card,
          action: { kind: 'ability', source: { id: CARD_IDS.heart, copy: 502 } },
        },
      ],
      { copies },
    )

    const lineText = (idx: number) =>
      entries[idx]!.tokens
        .map((t) => (t.kind === 'seat' ? t.letter : t.kind === 'card' ? t.name : t.kind === 'disc' ? `[${t.code}]` : t.text))
        .join('')

    expect(entries).toHaveLength(7)
    expect(lineText(0)).toContain('uses')
    expect(entries[0]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.dreams)).toBe(true)
    expect(lineText(1)).toContain('discards')
    expect(entries[1]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.vessel)).toBe(true)
    expect(lineText(2)).toContain('discards')
    expect(entries[2]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.deflection)).toBe(true)
    expect(lineText(3)).toContain('pays to cancel')
    expect(entries[3]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.govern)).toBe(true)
    expect(entries[4]!.kind).toBe('combat')
    expect(lineText(4)).toContain('maneuvers to long')
    expect(lineText(5)).toContain('yields')
    expect(entries[5]!.tokens.some((t) => t.kind === 'card' && t.cardId === targetMinion.card.id)).toBe(true)
    expect(entries[6]!.tokens.some((t) => t.kind === 'card' && t.cardId === actor.card.id)).toBe(true)
    expect(entries[6]!.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.heart)).toBe(true)
    expect(entries.some((e) => e.tokens.some((t) => t.kind === 'text' && t.text.includes('uses ')) && e.tokens.some((t) => t.kind === 'card' && t.cardId === CARD_IDS.heart))).toBe(false)
  })

  it('prioritizes resolveLimboCard over ongoing action and source during card_as_played in Stage and Loupe', () => {
    const fx = buildFivePlayerChaosFixture()
    const actionCardId = CARD_IDS.govern
    const limboCardId = CARD_IDS.deflection
    const sourceCardId = CARD_IDS.dreams
    const viewWithActionAndLimbo = {
      ...fx.view,
      active: 0,
      action: {
        ...fx.view.action!,
        seat: 0,
        card: { id: actionCardId, copy: 801 },
      },
      seats: fx.view.seats.map((s) =>
        s.seat === 0
          ? {
              ...s,
              limbo: [
                { id: actionCardId, copy: 801 },
                { id: limboCardId, copy: 802 },
              ],
            }
          : { ...s, limbo: [] },
      ),
    }
    const asPlayedDec: Decision = {
      decision: 76,
      seat: 2,
      undo: true,
      window: 'card_as_played',
      source: { id: sourceCardId, copy: 803 },
      view: viewWithActionAndLimbo,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'pay_to_cancel' },
      ],
    }
    const inter = computeInteraction(asPlayedDec, viewWithActionAndLimbo, {})

    expect(getResolvingCard(asPlayedDec, viewWithActionAndLimbo, inter)).toEqual({
      id: limboCardId,
      tag: 'AS PLAYED',
      seat: 0,
    })
    expect(formatDecisionPrompt(asPlayedDec, viewWithActionAndLimbo, inter, 2)).toBe(
      `As played: ${cardDisplayName(limboCardId)}`,
    )
    expect(
      resolveLoupeSubject({
        hovered: null,
        paceFeaturedCardId: null,
        stagedHandId: null,
        decision: asPlayedDec,
        view: viewWithActionAndLimbo,
        viewerSeat: 2,
      }),
    ).toEqual({ cardId: limboCardId })

    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.loadFixture({ view: viewWithActionAndLimbo, decision: asPlayedDec })
    expect(ctrl.loupeSubject).toEqual({ cardId: limboCardId })
    ctrl.disconnect()

    const blockDec: Decision = {
      ...asPlayedDec,
      window: 'action_block',
      source: null,
    }
    expect(getResolvingCard(blockDec, viewWithActionAndLimbo, inter)?.id).toBe(actionCardId)
    expect(
      resolveLoupeSubject({
        hovered: null,
        paceFeaturedCardId: null,
        stagedHandId: null,
        decision: blockDec,
        view: viewWithActionAndLimbo,
        viewerSeat: 2,
      }),
    ).toEqual({ cardId: actionCardId })
  })

  it('clears stale hand hover on play so shifted copies like Cold War are not highlighted at action_blocks_declined', () => {
    const COLD_WAR = 102312
    const UNTHINKABLE_HUMILIATION = 102346
    const handBefore = [
      { id: COLD_WAR, copy: 62 },
      { id: COLD_WAR, copy: 61 },
      { id: UNTHINKABLE_HUMILIATION, copy: 76 },
    ]
    const handAfter = [
      { id: COLD_WAR, copy: 61 },
      { id: UNTHINKABLE_HUMILIATION, copy: 76 },
      { id: CARD_IDS.deflection, copy: 99 },
    ]

    const hoveredPlayed = handCardKey(handBefore[0]!, 0)
    expect(hoveredPlayed).toBe('c-62')
    expect(reconcileHandHoverKey(hoveredPlayed, handBefore, handAfter)).toBeNull()

    const hoveredRemaining = handCardKey(handBefore[2]!, 2)
    expect(reconcileHandHoverKey(hoveredRemaining, handBefore, handAfter)).toBe('c-76')

    const noCopyBefore = [{ id: COLD_WAR }, { id: COLD_WAR }]
    const noCopyAfter = [{ id: COLD_WAR }, { id: UNTHINKABLE_HUMILIATION }]
    expect(
      reconcileHandHoverKey(handCardKey(noCopyBefore[0]!, 0), noCopyBefore, noCopyAfter),
    ).toBeNull()

    const fx = buildFivePlayerChaosFixture()
    const actorCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const dec165: Decision = {
      decision: 165,
      seat: 2,
      undo: true,
      window: 'action_blocks_declined',
      view: fx.view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'play', card: { id: UNTHINKABLE_HUMILIATION }, actor: actorCopy },
      ],
    }
    const inter = computeInteraction(dec165, fx.view, {})
    expect(getHandCardRim(COLD_WAR, 0, inter)).toBe('none')
    expect(getHandCardRim(UNTHINKABLE_HUMILIATION, 1, inter)).toBe('usable')

    const s = createStubSession()
    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.attachSession(s.session as unknown as ZvtesSession)
    s.session.emit('joined', {
      type: 'joined',
      seq: 1,
      game: 'hover-test',
      engine: 'test',
      protocol: '3.9.0',
      seat: 2,
      seats: [],
      spectator: false,
      settings: { prompt_mode: 'smart', views: 'steps', text: true },
      view: fx.view,
    } satisfies JoinedMessage)
    const playDec: DecisionMessage = {
      type: 'decision',
      seq: 2,
      decision: 161,
      seat: 2,
      undo: true,
      window: 'minion_phase',
      view: fx.view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'play', card: { id: COLD_WAR }, actor: actorCopy },
      ],
    }
    s.session.emit('decision', playDec)
    ctrl.hovered = { cardId: COLD_WAR }
    ctrl.submitOption(playDec.options[1]!)
    expect(ctrl.hovered).toBeNull()
    ctrl.disconnect()
  })

  it('orders RightColumn as Loupe, Log, Stage, then Pass footer', () => {
    const fx = buildFivePlayerChaosFixture()
    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.loadFixture({
      view: fx.view,
      decision: fx.decision,
      log: formatEventsToLog([{ kind: 'turn', turn: 1, active: 0 }]),
    })
    const html = render(RightColumn, {
      props: {
        view: fx.view,
        controller: ctrl,
        onLeave: () => {},
      },
    }).body

    const loupeIdx = html.indexOf('class="loupe-box')
    const logIdx = html.indexOf('class="engine-log')
    const stageIdx = html.indexOf('class="stage-panel')
    const footerIdx = html.indexOf('class="rail-footer')
    expect(loupeIdx).toBeGreaterThan(-1)
    expect(logIdx).toBeGreaterThan(loupeIdx)
    expect(stageIdx).toBeGreaterThan(logIdx)
    expect(footerIdx).toBeGreaterThan(stageIdx)
    ctrl.disconnect()
  })

  it('renders attachments on torpor and incapacitated minions in SeatArea and Loupe', () => {
    const FAME = 100698
    const HEART = 100903
    const VESSEL = 102113
    const fx = buildFivePlayerChaosFixture()
    const view = structuredClone(fx.view)

    const oppSeat = view.seats[1]!
    const oppTorp = {
      ...oppSeat.ready[0]!,
      name: 'Inyanga',
      card: { ...oppSeat.ready[0]!.card, copy: 701 },
      blood: 0,
      locked: false,
      cards: [
        { card: { id: FAME, copy: 702 }, controller: 1, locked: false, counters: 0 },
        { card: { id: HEART, copy: 703 }, controller: 1, locked: false, counters: 0 },
        { card: { id: VESSEL, copy: 704 }, controller: 1, locked: false, counters: 1 },
      ],
    }
    oppSeat.torpor = [oppTorp]

    const selfSeat = view.seats[2]!
    const selfTorp = {
      ...selfSeat.ready[0]!,
      name: 'Aitana, The Unholy',
      card: { ...selfSeat.ready[0]!.card, copy: 710 },
      blood: 0,
      locked: false,
      cards: [{ card: { id: FAME, copy: 711 }, controller: 2, locked: false, counters: 0 }],
    }
    selfSeat.torpor = [selfTorp]

    const dec: Decision = {
      decision: 593,
      seat: 2,
      undo: true,
      window: 'unlock_abilities',
      view,
      options: [
        {
          index: 0,
          kind: 'resolve_rider',
          card: { id: FAME, copy: 702 },
          effects: [{ kind: 'pool', n: -1 }],
        },
        {
          index: 1,
          kind: 'use_ability',
          card: { id: 100588, copy: 720 },
          ability: 0,
        },
      ],
    }

    const inter = computeInteraction(dec, view, {})
    expect(inter.renderedCopies.has(702)).toBe(true)
    expect(inter.renderedCopies.has(711)).toBe(true)
    expect(inter.globalOptions.some((o) => o.kind === 'resolve_rider' && o.index === 0)).toBe(true)

    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.loadFixture({ view, decision: dec, log: [] })

    const oppHtml = render(SeatArea, {
      props: {
        seat: oppSeat,
        lane: 'top',
        isSelf: false,
        isActive: false,
        cardWidth: 72,
        seatLayout: {
          seat: oppSeat.seat,
          flexWeight: 1,
          minWidth: 0,
          shinglePermanents: false,
          permanentStacks: [],
          minionRows: 1,
        },
        controller: ctrl,
      },
    }).body
    expect(oppHtml).toContain('Attachments on Inyanga')
    expect(oppHtml).toContain(cardDisplayName(HEART))
    expect(oppHtml).toContain(cardDisplayName(VESSEL))
    expect(oppHtml).not.toContain(cardDisplayName(FAME))
    expect(oppHtml).toContain('+1')

    const selfHtml = render(SeatArea, {
      props: {
        seat: selfSeat,
        lane: 'bottom',
        isSelf: true,
        isActive: true,
        cardWidth: 72,
        seatLayout: {
          seat: selfSeat.seat,
          flexWeight: 1,
          minWidth: 0,
          shinglePermanents: false,
          permanentStacks: [],
          minionRows: 1,
        },
        controller: ctrl,
      },
    }).body
    expect(selfHtml).toContain('aria-label="Aitana, The Unholy"')
    expect(selfHtml).toContain(cardDisplayName(FAME))

    ctrl.hovered = { cardId: oppTorp.card.id ?? null, minion: oppTorp }
    const rightHtml = render(RightColumn, {
      props: { view, controller: ctrl, onLeave: () => {} },
    }).body
    expect(rightHtml).toContain('loupe-att-strip')
    expect(rightHtml).toContain(cardDisplayName(FAME))
    expect(rightHtml).toContain(`${cardDisplayName(VESSEL)} (1)`)
    ctrl.disconnect()
  })

  it('wording pass names host/effect for mandatory resolvers and formats purposes structurally without reading server text', () => {
    const FAME = 100698
    const fameName = cardDisplayName(FAME)
    const fx = buildFivePlayerChaosFixture()
    const view = structuredClone(fx.view)
    const oppSeat = view.seats[1]!
    oppSeat.torpor = [
      {
        ...oppSeat.ready[0]!,
        name: 'Inyanga',
        card: { ...oppSeat.ready[0]!.card, copy: 801 },
        blood: 0,
        locked: false,
        cards: [{ card: { id: FAME, copy: 802 }, controller: 1, locked: false, counters: 0 }],
      },
    ]

    const fameDec: Decision = {
      decision: 593,
      seat: 2,
      undo: true,
      window: 'unlock_abilities',
      view,
      options: [
        {
          index: 0,
          kind: 'resolve_rider',
          card: { id: FAME, copy: 802 },
          effects: [{ kind: 'pool', n: -1 }],
        },
      ],
    }
    const fameInter = computeInteraction(fameDec, view, {})
    expect(formatDecisionPrompt(fameDec, view, fameInter, 2)).toBe(
      `Resolve ${fameName} on Inyanga (Burn 1 pool)`,
    )
    const cue = getMandatoryPromptCue(fameDec, view, fameInter, 2)
    expect(cue?.text).toBe(`Resolve ${fameName} on Inyanga (Burn 1 pool)`)
    expect(cue?.cardId).toBe(FAME)
    expect(
      formatCompactOption(fameDec.options[0]!, view, {
        decision: fameDec,
        includeCardName: true,
      }),
    ).toEqual({ label: `${fameName} (Inyanga): Burn 1 pool`, tone: 'to-pool' })

    const convertChosenDec: Decision = {
      decision: 10,
      seat: 2,
      undo: false,
      window: 'resolution_choice',
      purpose: 'anarch_convert',
      about: { detail: 'chosen' },
      prompt: 'IGNORED SERVER PROMPT',
      view,
      options: [
        { index: 0, kind: 'pass', text: 'IGNORED OPT TEXT', effects: [{ kind: 'pool', n: 1 }] },
        { index: 1, kind: 'draw_crypt' },
      ],
    }
    expect(
      formatDecisionPrompt(
        convertChosenDec,
        view,
        computeInteraction(convertChosenDec, view, {}),
        2,
      ),
    ).toBe('Gain 1 pool or draw 1 card from your crypt')
    expect(
      formatPassOption(convertChosenDec.options[0]!, view, convertChosenDec).label,
    ).toBe('Gain 1 pool')

    const bloodOrCardDec: Decision = {
      decision: 11,
      seat: 2,
      undo: false,
      window: 'resolution_choice',
      purpose: 'blood_or_burned',
      about: { minion: 801, card: { id: FAME }, n: 2 },
      prompt: 'IGNORED SERVER PROMPT',
      view,
      options: [
        { index: 0, kind: 'pass', text: 'IGNORED OPT TEXT', effects: [{ kind: 'burn', card: FAME }] },
        { index: 1, kind: 'burn_blood_to_avoid' },
      ],
    }
    expect(
      formatDecisionPrompt(
        bloodOrCardDec,
        view,
        computeInteraction(bloodOrCardDec, view, {}),
        2,
      ),
    ).toBe(`Inyanga: burn 2 blood or ${fameName} is burned`)

    // Structured purpose rendering never reads decision.prompt or opt.text.
    const dualFormDec: Decision = {
      decision: 12,
      seat: 2,
      undo: false,
      window: 'resolution_choice',
      purpose: 'dual_form_kept',
      about: { minion: 801 },
      source: { id: FAME },
      prompt: 'IGNORED SERVER PROMPT',
      view,
      options: [{ index: 0, kind: 'choose_minion', minion: 801, text: 'IGNORED OPT TEXT' }],
    }
    const dfInter = computeInteraction(dualFormDec, view, {})
    expect(formatDecisionPrompt(dualFormDec, view, dfInter, 2)).toBe(
      'Inyanga Dual Form left ready: choose which copy stays',
    )
    expect(getMandatoryPromptCue(dualFormDec, view, dfInter, 2)?.text).toBe(
      'Inyanga Dual Form left ready: choose which copy stays',
    )

    const structuredPurposeCases: Array<[Decision['purpose'], Decision['about'], string]> = [
      ['burn_replacement', { minion: 801 }, 'Inyanga would burn: choose replacement'],
      [
        'retainer_burns_weapon_or_damage',
        { card: { id: FAME }, minion: 801 },
        `${fameName}: burn a weapon on Inyanga, or inflict damage`,
      ],
      ['minion_of', { detail: 'siphon', n: 2 }, 'Choose a vampire in torpor to steal 2 blood from'],
      ['minion_of', { detail: 'unlock_anarch', seat: 2 }, 'Unlock a ready Anarch?'],
      [
        'may_save_empty_location',
        { card: { id: FAME } },
        `Add a counter to ${fameName} before it burns?`,
      ],
    ]
    for (const [purpose, about, expected] of structuredPurposeCases) {
      const d: Decision = {
        decision: 19,
        seat: 2,
        undo: false,
        window: 'resolution_choice',
        purpose,
        about,
        prompt: 'IGNORED SERVER PROMPT',
        view,
        options: [{ index: 0, kind: 'choose_minion', minion: 801 }],
      }
      expect(formatDecisionPrompt(d, view, computeInteraction(d, view, {}), 2)).toBe(expected)
    }

    const mayPassCases: Array<[Decision['purpose'], string]> = [
      ['may_skip_turn', 'Play your turn'],
      ['may_burn_ally_for_location', 'Let location burn'],
      ['may_save_empty_location', 'Let location burn'],
      ['may_discard_to_keep', 'Let them take it'],
      ['may_take_edge', 'Leave the Edge'],
      ['steal_for_corruption', "Don't steal"],
      ['swap_equip_from_prey', 'Keep equipment'],
    ]
    for (const [purpose, expected] of mayPassCases) {
      const d: Decision = {
        decision: 20,
        seat: 2,
        undo: false,
        window: 'resolution_choice',
        purpose,
        view,
        options: [{ index: 0, kind: 'pass', text: 'IGNORED OPT TEXT' }],
      }
      expect(formatPassOption(d.options[0]!, view, d).label).toBe(expected)
    }

    // End-to-end MaySaveEmptyLocation: highlights the saver in play,
    // submits use_ability in 1 click, and labels the substantive burn pass.
    const saveView = structuredClone(view)
    const selfSeat = saveView.seats[2]!
    const locCopy = 901
    const saverCopy = 902
    const locId = 101431 // Powerbase: Barranquilla
    const saverId = 100347 // Church of the Order of St. Blaise
    selfSeat.in_play = [
      ...selfSeat.in_play,
      { card: { id: locId, copy: locCopy }, controller: 2, locked: false, counters: 0 },
      { card: { id: saverId, copy: saverCopy }, controller: 2, locked: false, counters: 0 },
    ]
    const saveLocDec: Decision = {
      decision: 23,
      seat: 2,
      undo: true,
      window: 'resolution_choice',
      purpose: 'may_save_empty_location',
      about: { card: { id: locId, copy: locCopy } },
      view: saveView,
      options: [
        { index: 0, kind: 'pass', effects: [{ kind: 'burn', copy: locCopy }] },
        {
          index: 1,
          kind: 'use_ability',
          card: { id: saverId, copy: saverCopy },
          ability: 0,
          abilities: 1,
          target: { kind: 'card', copy: locCopy },
          effects: [{ kind: 'lock', copy: saverCopy }],
        },
      ],
    }
    const saveInter = computeInteraction(saveLocDec, saveView, {})
    expect(formatDecisionPrompt(saveLocDec, saveView, saveInter, 2)).toBe(
      `Add a counter to ${cardDisplayName(locId)} before it burns?`,
    )
    expect(formatPassOption(saveLocDec.options[0]!, saveView, saveLocDec)).toEqual({
      label: `Burn ${cardDisplayName(locId)}`,
      tone: 'to-pool',
    })
    expect(saveInter.usableCopies.has(saverCopy)).toBe(true)
    expect(clickBoardCopy(saveLocDec, saverCopy, {}, saveInter)).toEqual({
      kind: 'submit',
      option: saveLocDec.options[1],
    })

    const costRedDec: Decision = {
      decision: 22,
      seat: 2,
      undo: false,
      window: 'play_terms',
      about: { detail: 'cost_reductions' },
      prompt: 'IGNORED SERVER PROMPT',
      view,
      options: [
        { index: 0, kind: 'pass', text: 'IGNORED OPT TEXT' },
        {
          index: 1,
          kind: 'resolve_rider',
          card: { id: 101186, copy: 701 },
          effects: [{ kind: 'cost', n: -1, detail: 'blood' }],
        },
        {
          index: 2,
          kind: 'resolve_rider',
          card: { id: 102244, copy: 702 },
          effects: [{ kind: 'cost', n: -2 }],
        },
        {
          index: 3,
          kind: 'resolve_rider',
          card: { id: 101186, copy: 703 },
          effects: [{ kind: 'cost' }],
        },
        {
          index: 4,
          kind: 'resolve_rider',
          card: { id: 101186, copy: 704 },
          effects: [{ kind: 'cost', detail: 'blood' }],
        },
      ],
    }
    expect(formatPassOption(costRedDec.options[0]!, view, costRedDec).label).toBe('No reduction')
    expect(
      formatCompactOption(costRedDec.options[1]!, view, { decision: costRedDec }).label,
    ).toContain('-1 blood cost')
    expect(
      formatCompactOption(costRedDec.options[2]!, view, { decision: costRedDec }).label,
    ).toContain('-2 cost')
    expect(
      formatCompactOption(costRedDec.options[3]!, view, { decision: costRedDec }).label,
    ).toContain('Reduce cost')
    expect(
      formatCompactOption(costRedDec.options[3]!, view, { decision: costRedDec }).label,
    ).not.toContain('-0')
    expect(
      formatCompactOption(costRedDec.options[4]!, view, { decision: costRedDec }).label,
    ).toContain('Reduce blood cost')
    expect(
      formatCompactOption(costRedDec.options[4]!, view, { decision: costRedDec }).label,
    ).not.toContain('-0')

    const playTermsDec: Decision = {
      decision: 21,
      seat: 2,
      undo: false,
      window: 'play_terms',
      about: { detail: 'x_points_minions' },
      prompt: 'IGNORED SERVER PROMPT',
      view,
      options: [{ index: 0, kind: 'set_x', amount: 2 }],
    }
    expect(
      formatDecisionPrompt(playTermsDec, view, computeInteraction(playTermsDec, view, {}), 2),
    ).toBe('Choose X points to allocate among minions')
  })

  it('presents torpor_block with explicit prompt and paired Diablerize / Leave in torpor choices', () => {
    const fx = buildFivePlayerChaosFixture()
    const view = structuredClone(fx.view)
    const actingSeat = view.seats[1]!
    const victimCopy = 901
    const blockerCopy = view.seats[2]!.ready[0]!.card.copy!
    actingSeat.torpor = [
      {
        ...actingSeat.ready[0]!,
        name: 'Nikolaus Vermeulen',
        card: { ...actingSeat.ready[0]!.card, copy: victimCopy },
        blood: 1,
        locked: false,
        cards: [],
      },
    ]
    view.combat = null
    view.referendum = null
    view.action = {
      seat: 1,
      acting: victimCopy,
      kind: 'leave_torpor',
      stealth: 1,
      blocker: blockerCopy,
      intercept: 1,
      step: 'blocked',
    }

    const dec: Decision = {
      decision: 502,
      seat: 2,
      undo: true,
      window: 'torpor_block',
      view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'diablerise', actor: blockerCopy, minion: victimCopy },
      ],
    }

    const inter = computeInteraction(dec, view, {})
    expect(formatDecisionPrompt(dec, view, inter, 2)).toBe(
      'Block succeeded — diablerize Nikolaus Vermeulen or leave in torpor?',
    )
    expect(formatPassOption(dec.options[0]!, view, dec)).toEqual({
      label: 'Leave in torpor',
      tone: 'default',
    })
    expect(formatCompactOption(dec.options[1]!, view, { decision: dec })).toEqual({
      label: 'Diablerize Nikolaus Vermeulen',
      tone: 'to-pool',
    })

    const nonCardChoices = getNonCardActionChoices(dec, view, inter)
    expect(nonCardChoices.map((o) => o.kind)).toEqual(['diablerise', 'pass'])
    expect(getStageChoices(dec, view, inter)).toEqual([])

    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.loadFixture({ view, decision: dec, log: [] })
    const html = render(Tabletop, {
      props: { view, controller: ctrl, onReturnFrontDoor: () => {} },
    }).body
    expect(html).toContain('Block succeeded — diablerize Nikolaus Vermeulen or leave in torpor?')
    expect(html).toContain('Diablerize Nikolaus Vermeulen')
    expect(html).toContain('Leave in torpor')
    ctrl.disconnect()

    // Card-backed torpor_block (from_torpor action) pairs Leave in torpor.
    const cardActionView = structuredClone(view)
    cardActionView.action = {
      ...view.action,
      kind: 'card',
      card: { id: CARD_IDS.govern },
    }
    const cardActionDec: Decision = {
      ...dec,
      view: cardActionView,
    }
    const cardActionInter = computeInteraction(cardActionDec, cardActionView, {})
    expect(getResolvingCard(cardActionDec, cardActionView, cardActionInter)?.id).toBe(
      CARD_IDS.govern,
    )
    expect(getNonCardActionChoices(cardActionDec, cardActionView, cardActionInter)).toEqual([])
    expect(
      getBoardCardChoices(cardActionDec, cardActionView, cardActionInter).map((o) => o.kind),
    ).toEqual(['diablerise', 'pass'])
    expect(getStageChoices(cardActionDec, cardActionView, cardActionInter)).toEqual([])

    const cardCtrl = new GameController('http://127.0.0.1:0')
    cardCtrl.loadFixture({ view: cardActionView, decision: cardActionDec, log: [] })
    const cardHtml = render(Tabletop, {
      props: { view: cardActionView, controller: cardCtrl, onReturnFrontDoor: () => {} },
    }).body
    expect(cardHtml).toContain('Block succeeded — diablerize Nikolaus Vermeulen or leave in torpor?')
    expect(cardHtml).toContain('Diablerize Nikolaus Vermeulen')
    expect(cardHtml).toContain('Leave in torpor')
    cardCtrl.disconnect()

    // Without view.action, paired choices fall back cleanly to StagePanel.
    const noActionView = { ...view, action: null }
    const noActionDec = { ...dec, view: noActionView }
    const noActionInter = computeInteraction(noActionDec, noActionView, {})
    expect(getNonCardActionChoices(noActionDec, noActionView, noActionInter)).toEqual([])
    expect(getStageChoices(noActionDec, noActionView, noActionInter).map((o) => o.kind)).toEqual([
      'diablerise',
      'pass',
    ])
  })

  it('budgets layout width and height for torpor and incapacitated attachments', () => {
    const FAME = 100698
    const HEART = 100894
    const VESSEL = 102113
    const fx = buildFivePlayerChaosFixture()
    const baseView = structuredClone(fx.view)
    baseView.seats[1]!.torpor = [
      {
        ...baseView.seats[1]!.ready[0]!,
        card: { ...baseView.seats[1]!.ready[0]!.card, copy: 951 },
        cards: [],
      },
    ]
    baseView.seats[2]!.torpor = [
      {
        ...baseView.seats[2]!.ready[0]!,
        card: { ...baseView.seats[2]!.ready[0]!.card, copy: 961 },
        cards: [],
      },
    ]
    baseView.seats[2]!.incapacitated = []

    const attachedView = structuredClone(baseView)
    attachedView.seats[1]!.torpor[0]!.cards = [
      { card: { id: FAME, copy: 952 }, controller: 1, locked: false, counters: 0 },
      { card: { id: HEART, copy: 953 }, controller: 1, locked: false, counters: 0 },
      { card: { id: VESSEL, copy: 954 }, controller: 1, locked: false, counters: 0 },
    ]
    attachedView.seats[2]!.torpor[0]!.cards = [
      { card: { id: FAME, copy: 962 }, controller: 2, locked: false, counters: 0 },
      { card: { id: HEART, copy: 963 }, controller: 2, locked: false, counters: 0 },
    ]
    attachedView.seats[2]!.incapacitated = [
      {
        ...baseView.seats[2]!.ready[0]!,
        card: { ...baseView.seats[2]!.ready[0]!.card, copy: 964 },
        cards: [{ card: { id: VESSEL, copy: 965 }, controller: 2, locked: false, counters: 0 }],
      },
    ]

    const baseLayout = computeBoardLayout(baseView, 1280, 800, 2)
    const attachedLayout = computeBoardLayout(attachedView, 1280, 800, 2)

    expect(attachedLayout.seats.get(1)!.minWidth).toBeGreaterThan(
      baseLayout.seats.get(1)!.minWidth,
    )
    expect(attachedLayout.seats.get(2)!.flexWeight).toBeGreaterThan(
      baseLayout.seats.get(2)!.flexWeight,
    )

    // Verify self torpor shingle height shrinks cardWidth when height-tight.
    const shortBase = structuredClone(baseView)
    for (const s of shortBase.seats) {
      s.ready = []
      s.in_play = []
      s.torpor = []
      s.incapacitated = []
      s.uncontrolled = []
    }
    shortBase.seats[2]!.torpor = [
      {
        ...baseView.seats[2]!.torpor[0]!,
        cards: [],
      },
    ]
    shortBase.seats[2]!.in_play = [
      { card: { id: CARD_IDS.dreams, copy: 981 }, controller: 2, locked: false, counters: 0 },
      { card: { id: CARD_IDS.dreams, copy: 982 }, controller: 2, locked: false, counters: 0 },
      { card: { id: CARD_IDS.dreams, copy: 983 }, controller: 2, locked: false, counters: 0 },
      { card: { id: CARD_IDS.dreams, copy: 984 }, controller: 2, locked: false, counters: 0 },
    ]
    const shortAttached = structuredClone(shortBase)
    shortAttached.seats[2]!.torpor[0]!.cards = [
      { card: { id: FAME, copy: 971 }, controller: 2, locked: false, counters: 0 },
      { card: { id: HEART, copy: 972 }, controller: 2, locked: false, counters: 0 },
      { card: { id: VESSEL, copy: 973 }, controller: 2, locked: false, counters: 0 },
    ]
    expect(computeBoardLayout(shortAttached, 1400, 620, 2).cardWidth).toBeLessThan(
      computeBoardLayout(shortBase, 1400, 620, 2).cardWidth,
    )
  })
})

describe('responsive right-rail Loupe, on-demand zoom, single Pass/Skip CTA, and discard clarity', () => {
  it('scales right-rail Loupe width above the 244px floor up to 320px while respecting viewport height', () => {
    expect(computeRailWidth(1366, 768)).toBe(RAIL_MIN_WIDTH)
    expect(computeRailWidth(1280, 720)).toBe(RAIL_MIN_WIDTH)
    expect(computeRailWidth(1440, 900)).toBeGreaterThan(RAIL_MIN_WIDTH)
    expect(computeRailWidth(1440, 900)).toBeLessThan(RAIL_MAX_WIDTH)
    expect(computeRailWidth(1920, 1080)).toBe(RAIL_MAX_WIDTH)
    expect(computeRailWidth(1920, 768)).toBe(RAIL_MIN_WIDTH)

    const zoom1366 = computeLoupeZoomWidth(1366, 768)
    const zoom1920 = computeLoupeZoomWidth(1920, 1080)
    expect(zoom1366).toBeGreaterThanOrEqual(RAIL_MIN_WIDTH)
    expect(zoom1366).toBeLessThanOrEqual(LOUPE_ZOOM_MAX_WIDTH)
    expect(zoom1920).toBe(LOUPE_ZOOM_MAX_WIDTH)

    const fx = buildFivePlayerChaosFixture()
    const ctrl = new GameController()
    ctrl.loadFixture({ view: fx.view, decision: fx.decision })
    const html = render(RightColumn, {
      props: { view: fx.view, controller: ctrl, onLeave: () => {}, railWidth: 320 },
    }).body
    expect(html).toContain('--rail-width: 320px')
    expect(html).toContain('width: 320px; height: 448px;')
    ctrl.disconnect()
  })

  it('toggles on-demand Loupe zoom, retains last-hovered card when idle, and pauses pacing while hovered or zoomed', () => {
    vi.useFakeTimers()
    try {
      const fx = buildFivePlayerChaosFixture()
      const idleView = {
        ...fx.view,
        action: null,
        combat: null,
        referendum: null,
      }
      const idleDec: Decision = {
        ...fx.decision!,
        source: null,
        purpose: null,
        options: [{ index: 0, kind: 'pass' }],
      }
      const ctrl = new GameController()
      ctrl.loadFixture({ view: idleView, decision: idleDec })

      expect(ctrl.loupeSubject).toBeNull()
      ctrl.hovered = { cardId: CARD_IDS.dreams }
      expect(ctrl.loupeSubject).toEqual({ cardId: CARD_IDS.dreams })
      ctrl.hovered = null
      expect(ctrl.loupeSubject).toEqual({ cardId: CARD_IDS.dreams })

      // Active paced or staged card still overrides lastHovered.
      expect(
        resolveLoupeSubject({
          hovered: null,
          lastHovered: { cardId: CARD_IDS.dreams },
          paceFeaturedCardId: CARD_IDS.govern,
          stagedHandId: null,
          decision: idleDec,
          view: idleView,
          viewerSeat: 2,
        })?.cardId,
      ).toBe(CARD_IDS.govern)

      // Live re-resolution updates board state and drops stale minion/inPlay.
      const minion = idleView.seats[2]!.ready[0]!
      const updatedView = structuredClone(idleView)
      updatedView.seats[2]!.ready[0]!.blood = minion.blood + 2
      const refreshed = resolveLoupeSubject({
        hovered: null,
        lastHovered: { cardId: minion.card.id ?? null, minion },
        paceFeaturedCardId: null,
        stagedHandId: null,
        decision: idleDec,
        view: updatedView,
        viewerSeat: 2,
      })
      expect(refreshed?.minion?.blood).toBe(minion.blood + 2)

      const goneView = structuredClone(idleView)
      goneView.seats[2]!.ready = goneView.seats[2]!.ready.slice(1)
      const afterBurn = resolveLoupeSubject({
        hovered: null,
        lastHovered: { cardId: minion.card.id ?? null, minion },
        paceFeaturedCardId: null,
        stagedHandId: null,
        decision: idleDec,
        view: goneView,
        viewerSeat: 2,
      })
      expect(afterBurn).toEqual({ cardId: minion.card.id ?? null })

      // Toggle Loupe zoom on and verify overlay renders.
      ctrl.toggleLoupeZoom()
      expect(ctrl.loupeZoomed).toEqual({ cardId: CARD_IDS.dreams })
      const zoomedHtml = render(RightColumn, {
        props: { view: idleView, controller: ctrl, onLeave: () => {} },
      }).body
      expect(zoomedHtml).toContain('loupe-zoom-scrim')
      expect(zoomedHtml).toContain('loupe-trigger')
      ctrl.toggleLoupeZoom()
      expect(ctrl.loupeZoomed).toBeNull()

      // Hold hover + Loupe hover + Loupe zoom compose cleanly.
      ctrl.pacing = true
      ctrl.paceBeat = {
        id: 1,
        durationMs: RELEVANT_HOLD_MS,
        remainingMs: RELEVANT_HOLD_MS,
        startedAt: Date.now(),
        relevant: true,
        featured: {
          cardId: CARD_IDS.govern,
          seat: 1,
          tag: 'PLAYED',
          caption: 'Govern the Unaligned',
        },
      }
      ctrl.pausePacing('hold')
      expect(ctrl.pacePaused).toBe(true)
      ctrl.openLoupeZoom({ cardId: CARD_IDS.govern })
      ctrl.resumePacing('hold')
      expect(ctrl.pacePaused).toBe(true)
      ctrl.closeLoupeZoom()
      expect(ctrl.pacePaused).toBe(false)
      ctrl.disconnect()
    } finally {
      vi.useRealTimers()
    }
  })

  it('routes all skipping through the single right-rail Pass/Skip CTA and drops redundant skip micro-buttons', () => {
    const fx = buildFivePlayerChaosFixture()
    const ctrl = new GameController()
    ctrl.loadFixture({ view: fx.view, decision: fx.decision })
    ctrl.pacing = true
    ctrl.paceBeat = {
      id: 7,
      durationMs: RELEVANT_HOLD_MS,
      remainingMs: RELEVANT_HOLD_MS,
      startedAt: Date.now(),
      relevant: true,
      featured: {
        cardId: CARD_IDS.govern,
        seat: 1,
        tag: 'PLAYED',
        caption: 'Govern the Unaligned',
      },
    }

    const handHtml = render(HandDock, {
      props: {
        seat: fx.view.seats[2]!,
        cardWidth: 100,
        miniWidth: 60,
        dockHeight: 96,
        handLiftPx: 44,
        isFullscreen: false,
        onToggleFullscreen: () => {},
        controller: ctrl,
      },
    }).body
    expect(handHtml).not.toContain('hud-pace')
    expect(handHtml).not.toContain('Skip ▶▶')

    const tableHtml = render(Tabletop, {
      props: { view: fx.view, controller: ctrl, onReturnFrontDoor: () => {} },
    }).body
    expect(tableHtml).toContain('pace-hold-shell')
    expect(tableHtml).not.toContain('pace-icon-btn')

    const railHtml = render(RightColumn, {
      props: { view: fx.view, controller: ctrl, onLeave: () => {} },
    }).body
    expect(railHtml).toContain('Skip ▶▶')
    const actionsIdx = railHtml.indexOf('class="footer-actions')
    const controlsIdx = railHtml.indexOf('class="footer-controls')
    expect(actionsIdx).toBeGreaterThan(-1)
    expect(controlsIdx).toBeGreaterThan(actionsIdx)

    // Clicking the single Pass/Skip CTA clears the relevant pace beat.
    ctrl.pass()
    expect(ctrl.paceBeat).toBeNull()
    expect(ctrl.pacing).toBe(false)
    ctrl.disconnect()
  })

  it('surfaces optional discard_phase Stage prompt and End Turn Pass label while keeping 1-click discard', () => {
    const fx = buildFivePlayerChaosFixture()
    const ownDiscardView = {
      ...fx.view,
      viewer: 2,
      active: 2,
      phase: 'discard' as const,
      action: null,
      combat: null,
      referendum: null,
    }
    const discardCard = fx.view.seats[2]!.hand[0]!
    const optDiscardDec: Decision = {
      ...fx.decision!,
      window: 'discard_phase',
      source: null,
      purpose: null,
      options: [
        { index: 0, kind: 'pass', effects: [{ kind: 'end_phase', detail: 'discard' }] },
        { index: 1, kind: 'discard', card: { id: discardCard.id! } },
      ],
    }
    const inter = computeInteraction(optDiscardDec, ownDiscardView, {})
    expect(formatPassOption(inter.passOption!, ownDiscardView, optDiscardDec).label).toBe(
      'End Turn',
    )
    expect(formatDecisionPrompt(optDiscardDec, ownDiscardView, inter, 2)).toBe(
      'Discard phase — click a card to discard, or end turn',
    )
    expect(getMandatoryPromptCue(optDiscardDec, ownDiscardView, inter, 2)).toBeNull()

    // Fallback when pass omits end_phase effects.
    const plainPassDec: Decision = {
      ...optDiscardDec,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'discard', card: { id: discardCard.id! } },
      ],
    }
    expect(formatPassOption(plainPassDec.options[0]!, ownDiscardView, plainPassDec).label).toBe(
      'End Turn',
    )

    // Single click on a hand card still submits discard directly.
    const clickRes = clickHandCard(optDiscardDec, discardCard, 0, {})
    expect(clickRes).toEqual({ kind: 'submit', option: optDiscardDec.options[1] })

    // Opponent discard_phase pause keeps Pass and anytime-ability prompt.
    const oppDiscardView = { ...ownDiscardView, active: 1 }
    const barrensCopy = fx.view.seats[2]!.in_play[0]!.card.copy!
    const oppPauseDec: Decision = {
      ...fx.decision!,
      window: 'discard_phase',
      source: null,
      purpose: null,
      options: [
        { index: 0, kind: 'pass', effects: [{ kind: 'end_phase', detail: 'discard' }] },
        { index: 1, kind: 'use_ability', card: { copy: barrensCopy } },
      ],
    }
    expect(formatPassOption(oppPauseDec.options[0]!, oppDiscardView, oppPauseDec).label).toBe(
      'Pass',
    )
  })
})

describe('discard_down mandatory prompt, full Window audit, and crowded out-strip layout (a28e6648ad6aeadc)', () => {
  it('surfaces DISCARD badge and Discard down to hand size cue for mandatory discard_down with 1-click discard', () => {
    const fx = buildFivePlayerChaosFixture()
    const view = {
      ...fx.view,
      viewer: 2,
      active: 2,
      phase: 'discard' as const,
      action: null,
      combat: null,
      referendum: null,
    }
    const hand0 = view.seats[2]!.hand[0]!
    const hand1 = view.seats[2]!.hand[1]!
    const discardDownDec: Decision = {
      ...fx.decision!,
      window: 'discard_down',
      source: null,
      purpose: null,
      about: null,
      due: [],
      options: [
        { index: 0, kind: 'discard', card: { id: hand0.id! } },
        { index: 1, kind: 'discard', card: { id: hand1.id! } },
      ],
    }

    const inter = computeInteraction(discardDownDec, view, {})
    expect(inter.passOption).toBeNull()
    expect(inter.usableHandIds.has(hand0.id!)).toBe(true)
    expect(formatDecisionPrompt(discardDownDec, view, inter, 2)).toBe(
      'Discard from your hand down to hand size',
    )
    expect(getMandatoryPromptCue(discardDownDec, view, inter, 2)).toEqual({
      badge: 'DISCARD',
      sourceName: null,
      text: 'Discard from your hand down to hand size',
    })
    expect(clickHandCard(discardDownDec, hand0, 0, {})).toEqual({
      kind: 'submit',
      option: discardDownDec.options[0],
    })

    const ctrl = new GameController()
    ctrl.loadFixture({ view, decision: discardDownDec })
    const html = render(Tabletop, {
      props: { view, controller: ctrl, onReturnFrontDoor: () => {} },
    }).body
    expect(html).toContain('mandatory-cue-badge')
    expect(html).toContain('>DISCARD</span>')
    expect(html).toContain('Discard from your hand down to hand size')
    ctrl.disconnect()

    // Card-caused draws log with source; routine uncaused draws stay silent.
    const drawEntries = formatEventsToLog([
      { kind: 'draw', seat: 2, n: 1, crypt: false },
      {
        kind: 'draw',
        seat: 2,
        n: 1,
        crypt: false,
        cause: { kind: 'effect', card: { id: 100499 } },
      },
    ])
    expect(drawEntries).toHaveLength(1)
    expect(drawEntries[0]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('draws 1 card'))).toBe(true)
    expect(drawEntries[0]!.tokens.some((tok) => tok.kind === 'card' && tok.cardId === 100499)).toBe(true)

    // Hidden-to-public card_moves log elided discards, random discards, and
    // library/crypt burns/mills while deduplicating against explicit events.
    const bgId = 100238
    const masterId = 100199
    const millId = 100547
    const cryptId = 200105
    // Brothers Grimm take-control ability with elided 1-Master hand discard.
    const elidedBg = formatEventsToLog([
      {
        kind: 'decided',
        decision: 1,
        seat: 1,
        window: 'master_phase',
        choice: { index: 0, kind: 'use_ability', card: { id: bgId, copy: 500 } },
      },
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 11, crypt: false },
        from: { seat: 1, zone: 'hand' },
        to: { seat: 1, zone: 'ash_heap' },
      },
      { kind: 'controller', copy: 500, seat: 1 },
    ])
    expect(elidedBg).toHaveLength(2)
    expect(elidedBg[0]!.tokens.some((tok) => tok.kind === 'card' && tok.cardId === bgId)).toBe(true)
    expect(elidedBg[1]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('discards'))).toBe(true)
    expect(elidedBg[1]!.tokens.some((tok) => tok.kind === 'card' && tok.cardId === masterId)).toBe(true)

    // Elided-window play (play + resolved + hand -> ash_heap) deduplicates the
    // played copy while still logging an elided discard of a second copy.
    const playAndSecondDiscard = formatEventsToLog([
      {
        kind: 'decided',
        decision: 2,
        seat: 1,
        window: 'master_phase',
        choice: { index: 0, kind: 'play', card: { id: masterId } },
      },
      {
        kind: 'resolved',
        seat: 1,
        card: { id: masterId, copy: 10, crypt: false },
        effects: [],
      },
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 10, crypt: false },
        from: { seat: 1, zone: 'hand' },
        to: { seat: 1, zone: 'ash_heap' },
      },
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 19, crypt: false },
        from: { seat: 1, zone: 'hand' },
        to: { seat: 1, zone: 'ash_heap' },
      },
    ])
    expect(playAndSecondDiscard).toHaveLength(2)
    expect(playAndSecondDiscard[0]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('plays'))).toBe(true)
    expect(playAndSecondDiscard[1]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('discards'))).toBe(true)

    // Random hand discard, library mill, crypt burn, and removals all log.
    const unnarrated = formatEventsToLog([
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 12, crypt: false },
        from: { seat: 0, zone: 'hand' },
        to: { seat: 0, zone: 'ash_heap' },
      },
      {
        kind: 'card_moves',
        card: { id: millId, copy: 13, crypt: false },
        from: { seat: 0, zone: 'library' },
        to: { seat: 0, zone: 'ash_heap' },
      },
      {
        kind: 'card_moves',
        card: { id: cryptId, copy: 14, crypt: true },
        from: { seat: 0, zone: 'crypt' },
        to: { seat: 0, zone: 'removed' },
      },
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 15, crypt: false },
        from: { seat: 0, zone: 'stored' },
        to: { seat: 0, zone: 'ash_heap' },
      },
      // Hidden-to-hidden stays silent.
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 16, crypt: false },
        from: { seat: 0, zone: 'library' },
        to: { seat: 0, zone: 'hand' },
      },
    ])
    expect(unnarrated).toHaveLength(4)
    expect(unnarrated[0]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('discards'))).toBe(true)
    expect(unnarrated[1]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('burns'))).toBe(true)
    expect(unnarrated[1]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('library'))).toBe(true)
    expect(unnarrated[2]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('removes'))).toBe(true)
    expect(unnarrated[2]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('crypt'))).toBe(true)
    expect(unnarrated[3]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('stored'))).toBe(true)

    // Deduplication against explicit discard, played/canceled, revealed,
    // enters_play, and merge (advanced vampire uncontrolled -> ready).
    const deduped = formatEventsToLog([
      {
        kind: 'decided',
        decision: 2,
        seat: 0,
        window: 'discard_phase',
        choice: { index: 0, kind: 'discard', card: { id: masterId } },
      },
      {
        kind: 'card_moves',
        card: { id: masterId, copy: 20, crypt: false },
        from: { seat: 0, zone: 'hand' },
        to: { seat: 0, zone: 'ash_heap' },
      },
      {
        kind: 'decided',
        decision: 3,
        seat: 0,
        window: 'master_phase',
        choice: { index: 0, kind: 'play', card: { id: bgId } },
      },
      {
        kind: 'canceled',
        seat: 0,
        card: { id: bgId, copy: 24, crypt: false },
      },
      {
        kind: 'card_moves',
        card: { id: bgId, copy: 24, crypt: false },
        from: { seat: 0, zone: 'hand' },
        to: { seat: 0, zone: 'removed' },
      },
      {
        kind: 'revealed',
        seat: 0,
        card: { id: millId, crypt: false },
      },
      {
        kind: 'card_moves',
        card: { id: millId, copy: 21, crypt: false },
        from: { seat: 0, zone: 'library' },
        to: { seat: 0, zone: 'ash_heap' },
      },
      {
        kind: 'card_moves',
        card: { id: cryptId, copy: 22, crypt: true },
        from: { seat: 0, zone: 'uncontrolled' },
        to: { seat: 0, zone: 'ready' },
      },
      {
        kind: 'enters_play',
        seat: 0,
        card: { id: cryptId, copy: 22, crypt: true },
        minion: 'vampire',
      },
      {
        kind: 'decided',
        decision: 4,
        seat: 0,
        window: 'influence_transfers',
        choice: { index: 0, kind: 'merge' },
      },
      {
        kind: 'card_moves',
        card: { id: cryptId, copy: 23, crypt: true },
        from: { seat: 0, zone: 'uncontrolled' },
        to: { seat: 0, zone: 'ready' },
      },
      {
        kind: 'decided',
        decision: 5,
        seat: 0,
        window: 'influence_transfers',
        choice: { index: 0, kind: 'influence_out' },
      },
      {
        kind: 'card_moves',
        card: { id: cryptId, copy: 25, crypt: true },
        from: { seat: 0, zone: 'uncontrolled' },
        to: { seat: 0, zone: 'ready' },
      },
    ])
    expect(deduped).toHaveLength(7)
    expect(deduped[6]!.tokens.some((tok) => tok.kind === 'text' && tok.text.includes('influences out'))).toBe(true)
    expect(deduped[6]!.tokens.some((tok) => tok.kind === 'card' && tok.cardId === cryptId)).toBe(true)

    // Pursuit discard_down keeps its purpose prompt alongside DISCARD badge.
    const pursuitDec: Decision = {
      ...discardDownDec,
      purpose: 'pursuit_discard',
    }
    const pursuitInter = computeInteraction(pursuitDec, view, {})
    expect(getMandatoryPromptCue(pursuitDec, view, pursuitInter, 2)).toEqual({
      badge: 'DISCARD',
      sourceName: null,
      text: 'Discard 1 card',
    })

    const dragonboundId = 100584
    const discardDueDec: Decision = {
      ...discardDownDec,
      window: 'discard_phase',
      options: [
        {
          index: 0,
          kind: 'resolve_rider',
          card: { id: dragonboundId, copy: 9401 },
          effects: [{ kind: 'pool', n: -1 }],
        },
        { index: 1, kind: 'discard', card: { id: hand0.id! } },
      ],
    }
    const dueInter = computeInteraction(discardDueDec, view, {})
    expect(getMandatoryPromptCue(discardDueDec, view, dueInter, 2)).toEqual({
      badge: 'REQUIRED',
      sourceName: null,
      cardId: dragonboundId,
      text: `Resolve ${cardDisplayName(dragonboundId)} (Burn 1 pool)`,
    })
  })

  it('audits every Window variant so no mandatory decision falls through to REQUIRED / Choose an option', () => {
    const fx = buildFivePlayerChaosFixture()
    const view = {
      ...fx.view,
      viewer: 2,
      active: 2,
      action: null,
      combat: null,
      referendum: null,
    }

    const auditedWindowMap: Record<Exclude<Window, 'unknown'>, true> = {
      unlock_abilities: true,
      master_phase: true,
      minion_phase: true,
      action_as_announced: true,
      action_after_resolution: true,
      action_would_be_successful: true,
      action_blocks_declined: true,
      action_blocked: true,
      action_after_combat: true,
      torpor_block: true,
      rescue_cost: true,
      entry_effect: true,
      block_toll: true,
      distribution: true,
      blood_hunt_polling: true,
      referendum_terms: true,
      referendum_polling: true,
      discard_down: true,
      action_terms: true,
      library_search: true,
      action_exchange: true,
      draw: true,
      bottom_cards: true,
      influence_transfers: true,
      discard_phase: true,
      combat_before_range: true,
      combat_determine_range: true,
      combat_before_strikes: true,
      combat_strike: true,
      combat_before_resolution: true,
      combat_prevention: true,
      combat_prevention_allocation: true,
      combat_additional_strikes: true,
      combat_press: true,
      combat_end_of_round: true,
      play_terms: true,
      rider_terms: true,
      phase_impulse: true,
      card_as_played: true,
      action_block: true,
      resolution_choice: true,
    }

    const allWindows = Object.keys(auditedWindowMap) as Array<Exclude<Window, 'unknown'>>
    expect(allWindows).toHaveLength(41)

    for (const win of allWindows) {
      const dec: Decision = {
        ...fx.decision!,
        window: win,
        source: null,
        purpose: null,
        about: null,
        due: [],
        allocation: null,
        options: [{ index: 0, kind: 'set_x', amount: 1 }],
      }
      const inter = computeInteraction(dec, view, {})
      const cue = getMandatoryPromptCue(dec, view, inter, 2)
      expect(cue, `window ${win} should produce a cue`).not.toBeNull()
      expect(cue!.text, `window ${win} must not fall through to Choose an option`).not.toBe(
        'Choose an option',
      )
      expect(cue!.text.length, `window ${win} prompt must be non-empty`).toBeGreaterThan(0)
    }

    // Specific mandatory window wording and badges.
    const makeMandatory = (partial: Partial<Decision>): Decision => ({
      ...fx.decision!,
      source: null,
      purpose: null,
      about: null,
      due: [],
      allocation: null,
      ...partial,
    })

    const exchangeStep1 = makeMandatory({
      window: 'action_exchange',
      source: { id: CARD_IDS.ashur },
      options: [{ index: 0, kind: 'find_card', card: { id: CARD_IDS.deflection } }],
    })
    expect(
      getMandatoryPromptCue(exchangeStep1, view, computeInteraction(exchangeStep1, view, {}), 2),
    ).toMatchObject({
      badge: 'CHOOSE',
      text: 'Choose an ash heap card to exchange',
    })

    const exchangeStep2 = makeMandatory({
      window: 'action_exchange',
      source: { id: CARD_IDS.ashur },
      options: [{ index: 0, kind: 'discard', card: { id: CARD_IDS.govern } }],
    })
    expect(
      getMandatoryPromptCue(exchangeStep2, view, computeInteraction(exchangeStep2, view, {}), 2),
    ).toMatchObject({
      badge: 'DISCARD',
      text: 'Discard a hand card to complete exchange',
    })

    const mandatoryPress = makeMandatory({
      window: 'combat_press',
      options: [{ index: 0, kind: 'use_press' }],
    })
    expect(
      getMandatoryPromptCue(mandatoryPress, view, computeInteraction(mandatoryPress, view, {}), 2),
    ).toEqual({
      badge: 'PRESS',
      sourceName: null,
      text: 'Mandatory press — press to continue combat',
    })

    const prevAlloc = makeMandatory({
      window: 'combat_prevention_allocation',
      options: [{ index: 0, kind: 'set_x', amount: 1 }],
    })
    expect(
      getMandatoryPromptCue(prevAlloc, view, computeInteraction(prevAlloc, view, {}), 2),
    ).toEqual({
      badge: 'ALLOCATE',
      sourceName: null,
      text: 'Allocate damage prevention',
    })

    const riderTerms = makeMandatory({
      window: 'rider_terms',
      source: { id: CARD_IDS.dreams },
      about: { detail: 'pool_or_burn', n: 1 },
      options: [{ index: 0, kind: 'burn_pool', amount: 1 }],
    })
    expect(
      getMandatoryPromptCue(riderTerms, view, computeInteraction(riderTerms, view, {}), 2),
    ).toMatchObject({
      badge: 'CHOOSE',
      text: 'Pay 1 pool or burn it',
    })

    const rescueCost = makeMandatory({
      window: 'rescue_cost',
      options: [{ index: 0, kind: 'pay_rescue', amount: 2 }],
    })
    expect(
      getMandatoryPromptCue(rescueCost, view, computeInteraction(rescueCost, view, {}), 2),
    ).toEqual({
      badge: 'CHOOSE',
      sourceName: null,
      text: 'Choose rescue blood split',
    })

    const distNoAlloc = makeMandatory({
      window: 'distribution',
      options: [{ index: 0, kind: 'allocate_to', amount: 1 }],
    })
    expect(
      getMandatoryPromptCue(distNoAlloc, view, computeInteraction(distNoAlloc, view, {}), 2),
    ).toEqual({
      badge: 'ALLOCATE',
      sourceName: null,
      text: 'Distribute points',
    })

    const selfVamp = view.seats[2]!.ready[0]!
    const unlockContest = makeMandatory({
      window: 'unlock_abilities',
      options: [
        { index: 0, kind: 'pay_contest', minion: selfVamp.card.copy! },
        { index: 1, kind: 'yield_contest', minion: selfVamp.card.copy! },
      ],
    })
    expect(
      getMandatoryPromptCue(unlockContest, view, computeInteraction(unlockContest, view, {}), 2),
    ).toEqual({
      badge: 'CHOOSE',
      sourceName: null,
      cardId: selfVamp.card.id!,
      text: `Pay or yield contest: ${selfVamp.name}`,
    })

    const afterResBoth = makeMandatory({
      window: 'action_after_resolution',
      options: [
        { index: 0, kind: 'take_damage_after_resolution' },
        { index: 1, kind: 'torpor_after_resolution' },
      ],
    })
    expect(
      getMandatoryPromptCue(afterResBoth, view, computeInteraction(afterResBoth, view, {}), 2),
    ).toEqual({
      badge: 'REQUIRED',
      sourceName: null,
      text: 'Order after-resolution damage and torpor',
    })

    const combatRider = makeMandatory({
      window: 'combat_end_of_round',
      options: [
        {
          index: 0,
          kind: 'resolve_rider',
          card: { id: CARD_IDS.dreams, copy: 9411 },
          effects: [{ kind: 'blood', n: -1 }],
        },
      ],
    })
    expect(
      getMandatoryPromptCue(combatRider, view, computeInteraction(combatRider, view, {}), 2),
    ).toEqual({
      badge: 'REQUIRED',
      sourceName: null,
      cardId: CARD_IDS.dreams,
      text: `Resolve ${cardDisplayName(CARD_IDS.dreams)} (-1 blood)`,
    })
  })

  it('keeps crowded a28e6648ad6aeadc #712/#723 boards readable with 2-row minions across 1366x768–1512x982 without cliff-dropping to 46px', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseMinion = fx.view.seats[0]!.ready[0]!
    const makeAtts = (seat: number, baseCopy: number, count: number) =>
      Array.from({ length: count }, (_, i) => ({
        card: { id: i % 2 === 0 ? CARD_IDS.magnum : CARD_IDS.kevlarVest, copy: baseCopy + i },
        controller: seat,
        locked: false,
        counters: 0,
      }))
    const makeTorpor = (seat: number, baseCopy: number, count: number, attsEach: number) =>
      Array.from({ length: count }, (_, i) => ({
        ...baseMinion,
        card: { id: CARD_IDS.anson, copy: baseCopy + i * 10, crypt: true },
        name: `Torpid ${seat}-${i + 1}`,
        blood: 0,
        capacity: 6,
        locked: i % 2 === 0,
        cards: makeAtts(seat, baseCopy + i * 10 + 1, attsEach),
      }))
    const makeSwarm = (seat: number, baseCopy: number, count: number) =>
      Array.from({ length: count }, (_, i) => ({
        ...baseMinion,
        card: { id: CARD_IDS.embrace, copy: baseCopy + i, crypt: false, numbered: i + 1 },
        kind: 'created' as const,
        name: `Swarm ${i + 1}`,
        blood: 1,
        capacity: 1,
        locked: i % 2 === 1,
        cards: [],
      }))

    const buildLateGameBoard = (extraTorporAt723: boolean) => {
      const v = structuredClone(fx.view)
      v.viewer = 2
      v.active = 0
      // Seat 4 (top-left): ousted seat with ash heap and 1 VP.
      v.seats[4] = {
        ...v.seats[4]!,
        ousted: true,
        pool: 0,
        vp_halves: 2,
        edge: false,
        hand: [],
        library: [],
        crypt: [],
        ready: [],
        in_play: [],
        uncontrolled: [],
        torpor: [],
        incapacitated: [],
      }
      v.seats[0] = {
        ...v.seats[0]!,
        edge: true,
        vp_halves: 2,
        ready: makeSwarm(0, 7100, 8),
        in_play: v.seats[0]!.in_play.slice(0, 2),
        uncontrolled: Array.from({ length: 4 }, (_, i) => ({
          card: { crypt: true },
          counters: i + 1,
        })),
        torpor: makeTorpor(0, 7200, extraTorporAt723 ? 3 : 2, 2),
        incapacitated: extraTorporAt723 ? makeTorpor(0, 7290, 1, 1) : [],
      }
      v.seats[1] = {
        ...v.seats[1]!,
        ready: makeSwarm(1, 7300, 3),
        in_play: v.seats[1]!.in_play.slice(0, 3),
        uncontrolled: Array.from({ length: 3 }, () => ({ card: { crypt: true }, counters: 2 })),
        torpor: makeTorpor(1, 7400, extraTorporAt723 ? 2 : 1, 2),
        incapacitated: [],
      }
      v.seats[3] = {
        ...v.seats[3]!,
        edge: false,
        ready: makeSwarm(3, 7500, 3),
        in_play: v.seats[3]!.in_play.slice(0, 2),
        uncontrolled: Array.from({ length: 4 }, () => ({ card: { crypt: true }, counters: 1 })),
        torpor: makeTorpor(3, 7600, extraTorporAt723 ? 3 : 2, 2),
        incapacitated: makeTorpor(3, 7690, 1, 1),
      }
      v.seats[2] = {
        ...v.seats[2]!,
        ready: makeSwarm(2, 7700, 8),
        in_play: v.seats[2]!.in_play.slice(0, 2),
        uncontrolled: [{ card: { id: CARD_IDS.cybele, copy: 7790, crypt: true }, counters: 3 }],
        torpor: [],
        incapacitated: [],
      }
      return v
    }

    const board712 = buildLateGameBoard(false)
    const board723 = buildLateGameBoard(true)
    const seating = computeTableSeating(board723, 2)

    for (const [vw, vh, minCardW] of [
      [1366, 768, 56],
      [1440, 900, 66],
      [1512, 982, 72],
    ] as const) {
      const clothW = vw - computeRailWidth(vw, vh)
      const lay712 = computeBoardLayout(board712, clothW, vh, 2)
      const lay723 = computeBoardLayout(board723, clothW, vh, 2)

      // Never cliff-drop to MIN_CARD_W (46px) at either #712 or #723.
      expect(lay712.cardWidth).toBeGreaterThanOrEqual(minCardW)
      expect(lay723.cardWidth).toBeGreaterThanOrEqual(minCardW)
      expect(Math.abs(lay712.cardWidth - lay723.cardWidth)).toBeLessThanOrEqual(8)

      expect(lay712.seats.get(0)!.minionRows).toBe(2)
      expect(lay723.seats.get(0)!.minionRows).toBe(2)
      expect(lay712.seats.get(2)!.minionRows).toBe(2)
      expect(lay723.seats.get(2)!.minionRows).toBe(2)

      // Neither 3-seat top lane nor 2-seat bottom lane overflows clothW.
      const topMinSum = seating.topSeats.reduce(
        (acc, s) => acc + (lay723.seats.get(s.seat)?.minWidth ?? 0),
        0,
      )
      const botMinSum = seating.bottomSeats.reduce(
        (acc, s) => acc + (lay723.seats.get(s.seat)?.minWidth ?? 0),
        0,
      )
      expect(topMinSum).toBeLessThanOrEqual(clothW)
      expect(botMinSum).toBeLessThanOrEqual(clothW)

      // Ousted seat reservation stays tight.
      expect(lay723.seats.get(4)!.minWidth).toBeLessThanOrEqual(190)

      const preyOut = lay723.seats.get(3)!.outStrip!
      expect(preyOut.mode).not.toBe('normal')
      expect(preyOut.uncOverlapPx).toBeLessThan(0)
      expect(preyOut.torporOverlapPx).toBeLessThan(0)
      expect(preyOut.incapOverlapPx).toBeLessThan(0)
      expect(preyOut.attOverlapPx).toBeLessThan(0)
      expect(preyOut.attLeadOverlapPx).toBeLessThan(0)
    }

    const clothW1366 = 1366 - computeRailWidth(1366, 768)
    const lay1366 = computeBoardLayout(board723, clothW1366, 768, 2)
    const ctrl = new GameController()
    ctrl.loadFixture({ view: board723, decision: null })

    const preyHtml = render(SeatArea, {
      props: {
        seat: board723.seats[3]!,
        lane: 'bottom',
        isSelf: false,
        isActive: false,
        cardWidth: lay1366.cardWidth,
        seatLayout: lay1366.seats.get(3)!,
        controller: ctrl,
      },
    }).body
    expect(preyHtml).toContain('is-compact')
    expect(preyHtml).toContain('--out-unc-overlap: -')
    expect(preyHtml).toContain('--out-trp-overlap: -')
    expect(preyHtml).toContain('--out-inc-overlap: -')
    expect(preyHtml).toContain('--out-att-lead: -')
    expect(preyHtml).toContain('out-group out-incap')
    if (lay1366.seats.get(3)!.outStrip!.maxOutAtts === 1) {
      expect(preyHtml).toContain('out-att-more')
      expect(preyHtml).toContain('+1')
    }

    const oustedHtml = render(SeatArea, {
      props: {
        seat: board723.seats[4]!,
        lane: 'top',
        isSelf: false,
        isActive: false,
        cardWidth: lay1366.cardWidth,
        seatLayout: lay1366.seats.get(4)!,
        controller: ctrl,
      },
    }).body
    expect(oustedHtml).toContain('OUSTED')
    expect(oustedHtml).toContain('1 VP')
    expect(oustedHtml).toContain(`A${board723.seats[4]!.ash_heap.length}`)
    expect(oustedHtml).not.toContain('>H0<')
    expect(oustedHtml).not.toContain('>L0<')
    expect(oustedHtml).not.toContain('>C0<')
    ctrl.disconnect()

    const extremeView = structuredClone(board723)
    extremeView.seats[3]!.uncontrolled = Array.from({ length: 5 }, () => ({
      card: { crypt: true },
      counters: 1,
    }))
    extremeView.seats[3]!.torpor = makeTorpor(3, 8100, 5, 3)
    extremeView.seats[3]!.incapacitated = makeTorpor(3, 8200, 2, 2)
    const extremeLay = computeBoardLayout(extremeView, clothW1366, 768, 2)
    expect(extremeLay.cardWidth).toBeGreaterThanOrEqual(56)
    expect(extremeLay.seats.get(2)!.minionRows).toBe(2)
    expect(extremeLay.seats.get(3)!.outStrip!.mode).toBe('tight')
    expect(extremeLay.seats.get(3)!.outStrip!.maxOutAtts).toBe(1)
    expect(
      seating.bottomSeats.reduce((acc, s) => acc + (extremeLay.seats.get(s.seat)?.minWidth ?? 0), 0),
    ).toBeLessThanOrEqual(clothW1366)

    // Wrapping a 6-minion seat precedes capping Prey's out-strip at 1440x900.
    const wrapBeforeCapView = structuredClone(board712)
    wrapBeforeCapView.seats[0]!.ready = makeSwarm(0, 8300, 2)
    wrapBeforeCapView.seats[0]!.torpor = []
    wrapBeforeCapView.seats[0]!.uncontrolled = []
    wrapBeforeCapView.seats[1]!.torpor = []
    wrapBeforeCapView.seats[1]!.uncontrolled = []
    wrapBeforeCapView.seats[2]!.ready = makeSwarm(2, 8400, 6)
    wrapBeforeCapView.seats[2]!.in_play = []
    wrapBeforeCapView.seats[2]!.uncontrolled = []
    wrapBeforeCapView.seats[3]!.ready = makeSwarm(3, 8500, 1)
    wrapBeforeCapView.seats[3]!.in_play = []
    wrapBeforeCapView.seats[3]!.uncontrolled = Array.from({ length: 4 }, () => ({
      card: { crypt: true },
      counters: 1,
    }))
    wrapBeforeCapView.seats[3]!.torpor = makeTorpor(3, 8600, 5, 2)
    wrapBeforeCapView.seats[3]!.incapacitated = makeTorpor(3, 8690, 2, 1)
    const clothW1440 = 1440 - computeRailWidth(1440, 900)
    const wrapBeforeCapLay = computeBoardLayout(wrapBeforeCapView, clothW1440, 900, 2)
    expect(wrapBeforeCapLay.cardWidth).toBeGreaterThanOrEqual(76)
    expect(wrapBeforeCapLay.seats.get(2)!.minionRows).toBe(2)
    expect(wrapBeforeCapLay.seats.get(3)!.minWidth).toBeGreaterThan(420)
    expect(
      seating.bottomSeats.reduce(
        (acc, s) => acc + (wrapBeforeCapLay.seats.get(s.seat)?.minWidth ?? 0),
        0,
      ),
    ).toBeLessThanOrEqual(clothW1440)
  })

  it('computes concise hover action hints for glowing board and hand cards and renders the Loupe hint strip', () => {
    const fx = buildFivePlayerChaosFixture()
    const view = structuredClone(fx.view)
    const selfSeat = view.seats[2]!
    const actor = selfSeat.ready[0]!
    const actor2 = selfSeat.ready[1]!
    const actorCopy = actor.card.copy!
    const actor2Copy = actor2.card.copy!
    const torpid = selfSeat.torpor[0]!
    const torpidCopy = torpid.card.copy!
    const oppMinion = view.seats[3]!.ready[0]!
    const oppCopy = oppMinion.card.copy!
    const permanent = selfSeat.in_play[0]!
    const permCopy = permanent.card.copy!
    const attCopy = 9601
    actor.cards = [
      {
        card: { copy: attCopy, id: CARD_IDS.ravenSpy },
        controller: 2,
        counters: 0,
        locked: false,
      },
    ]
    const incapCopy = 9602
    selfSeat.incapacitated = [
      {
        card: { copy: incapCopy, id: actor.card.id },
        name: 'Incap Hunter',
        kind: 'imbued',
        blood: 0,
        capacity: 3,
        locked: false,
        contested: false,
        sect: null,
        title: null,
        traits: [],
        markers: [],
        cards: [],
      },
    ]
    const incapMinion = selfSeat.incapacitated[0]!
    const attView = actor.cards[0]!

    // 1. Single-submit board abilities + suppression on log/ash/non-glowing.
    const boardSubmitDec: Decision = {
      ...fx.decision!,
      window: 'action_block',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'use_ability',
          card: { id: permanent.card.id!, copy: permCopy },
          effects: [{ kind: 'blood', n: -1, detail: 'to_pool' }],
        },
        {
          index: 2,
          kind: 'use_ability',
          card: { id: CARD_IDS.ravenSpy, copy: attCopy },
          minion: actorCopy,
          effects: [{ kind: 'intercept', n: 1 }],
        },
        {
          index: 3,
          kind: 'use_ability',
          minion: incapCopy,
          effects: [{ kind: 'move', detail: 'leaves_incapacitated' }],
        },
        {
          index: 4,
          kind: 'declare_block',
          minion: actor2Copy,
        },
      ],
    }
    const boardSubmitInter = computeInteraction(boardSubmitDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: permanent.card.id ?? null, inPlay: permanent, hoverSource: 'board' },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toEqual({ action: 'submit', label: 'Blood → Pool', tone: 'usable' })
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.ravenSpy, inPlay: attView, hoverSource: 'board' },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toEqual({ action: 'submit', label: '+1 intercept', tone: 'usable' })
    // Host fallback: minion with no own action previews its attachment.
    expect(
      getHoverActionHint(
        { cardId: actor.card.id ?? null, minion: actor, hoverSource: 'board' },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toEqual({
      action: 'submit',
      label: `${cardDisplayName(CARD_IDS.ravenSpy)}: +1 intercept`,
      tone: 'usable',
    })
    expect(
      getHoverActionHint(
        { cardId: incapMinion.card.id ?? null, minion: incapMinion, hoverSource: 'board' },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toEqual({ action: 'submit', label: 'Leave incapacitated', tone: 'usable' })
    expect(
      getHoverActionHint(
        { cardId: actor2.card.id ?? null, minion: actor2, hoverSource: 'board' },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toEqual({ action: 'submit', label: 'Block', tone: 'block' })
    // Log or ash hover (no hoverSource) never shows an action hint.
    expect(
      getHoverActionHint(
        { cardId: permanent.card.id ?? null },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toBeNull()
    expect(
      getHoverActionHint(
        { cardId: permanent.card.id ?? null, inPlay: permanent },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toBeNull()
    // Non-glowing board card returns null.
    expect(
      getHoverActionHint(
        { cardId: oppMinion.card.id ?? null, minion: oppMinion, hoverSource: 'board' },
        boardSubmitDec,
        view,
        {},
        boardSubmitInter,
      ),
    ).toBeNull()

    // 2. Multi-mode board card (Blood Doll with Blood → Pool and Pool → Blood)
    const multiBoardDec: Decision = {
      ...fx.decision!,
      window: 'unlock_abilities',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'use_ability',
          card: { id: permanent.card.id!, copy: permCopy },
          ability: 0,
          abilities: 2,
          effects: [{ kind: 'blood', n: -1, detail: 'to_pool' }],
        },
        {
          index: 2,
          kind: 'use_ability',
          card: { id: permanent.card.id!, copy: permCopy },
          ability: 1,
          abilities: 2,
          effects: [{ kind: 'blood', n: 1, detail: 'from_pool' }],
        },
      ],
    }
    const multiBoardInter = computeInteraction(multiBoardDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: permanent.card.id ?? null, inPlay: permanent, hoverSource: 'board' },
        multiBoardDec,
        view,
        {},
        multiBoardInter,
      ),
    ).toEqual({
      action: 'stage',
      label: 'Blood → Pool / Pool → Blood',
      tone: 'usable',
    })

    // 3. Hand plays (single-submit, multi-mode, multi-target) and discard.
    const handDec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.bloodDoll },
          target: { kind: 'card', copy: actorCopy },
        },
        {
          index: 2,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: actorCopy,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
          target: { kind: 'seat', seat: 3 },
        },
        {
          index: 3,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: actorCopy,
          mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
          target: { kind: 'card', copy: actor2Copy },
        },
        {
          index: 4,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          actor: actorCopy,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
          target: { kind: 'card', copy: actorCopy },
        },
        {
          index: 5,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          actor: actorCopy,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
          target: { kind: 'card', copy: oppCopy },
        },
      ],
    }
    const handInter = computeInteraction(handDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.bloodDoll, hoverSource: 'hand', handIdx: 0 },
        handDec,
        view,
        {},
        handInter,
      ),
    ).toEqual({
      action: 'submit',
      label: `Play → ${actor.name}`,
      tone: 'usable',
    })
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.govern, hoverSource: 'hand', handIdx: 1 },
        handDec,
        view,
        {},
        handInter,
      ),
    ).toEqual({
      action: 'stage',
      label: 'dom / DOM',
      tone: 'usable',
    })
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.deflection, hoverSource: 'hand', handIdx: 2 },
        handDec,
        view,
        {},
        handInter,
      ),
    ).toEqual({
      action: 'stage',
      label: 'Play (dom) → choose target',
      tone: 'usable',
    })

    // 4. Staged hand card hovering a candidate target (single-submit).
    const stagedTargetStage = {
      cardId: CARD_IDS.deflection,
      anchorHandId: CARD_IDS.deflection,
      anchorHandIdx: 2,
    }
    const stagedTargetInter = computeInteraction(handDec, view, stagedTargetStage)
    expect(
      getHoverActionHint(
        { cardId: oppMinion.card.id ?? null, minion: oppMinion, hoverSource: 'board' },
        handDec,
        view,
        stagedTargetStage,
        stagedTargetInter,
      ),
    ).toEqual({
      action: 'submit',
      label: `Play ${cardDisplayName(CARD_IDS.deflection)} (dom)`,
      tone: 'candidate',
    })
    // Already-staged hand card returns null.
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.deflection, hoverSource: 'hand', handIdx: 2 },
        handDec,
        view,
        stagedTargetStage,
        stagedTargetInter,
      ),
    ).toBeNull()

    // 5. Discard phase single-submit hand discard + resolve_printed card.
    const discardDec: Decision = {
      ...fx.decision!,
      window: 'discard_phase',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'resolve_printed', minion: actorCopy },
        { index: 1, kind: 'discard', card: { id: CARD_IDS.govern } },
      ],
    }
    const discardInter = computeInteraction(discardDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.govern, hoverSource: 'hand', handIdx: 0 },
        discardDec,
        view,
        {},
        discardInter,
      ),
    ).toEqual({ action: 'submit', label: 'Discard', tone: 'usable' })
    expect(
      getHoverActionHint(
        { cardId: actor.card.id ?? null, minion: actor, hoverSource: 'board' },
        discardDec,
        view,
        {},
        discardInter,
      ),
    ).toEqual({ action: 'submit', label: 'Resolve effect', tone: 'usable' })

    // 6. Staged minion hovering a candidate torpid vampire for direct Rescue
    const rescueDec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'take_action', actor: actorCopy, action: 'bleed' },
        {
          index: 2,
          kind: 'take_action',
          actor: actorCopy,
          action: 'rescue',
          target: { kind: 'card', copy: torpidCopy },
        },
      ],
    }
    const stagedMinion = { cardCopy: actorCopy, anchorCopy: actorCopy }
    const stagedMinionInter = computeInteraction(rescueDec, view, stagedMinion)
    expect(
      getHoverActionHint(
        { cardId: torpid.card.id ?? null, minion: torpid, hoverSource: 'board' },
        rescueDec,
        view,
        stagedMinion,
        stagedMinionInter,
      ),
    ).toEqual({ action: 'submit', label: 'Rescue from Torpor', tone: 'candidate' })
    // Hovering unstaged minion folds direct-target Rescue into its mode hint.
    const rescueUnstagedInter = computeInteraction(rescueDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: actor.card.id ?? null, minion: actor, hoverSource: 'board' },
        rescueDec,
        view,
        {},
        rescueUnstagedInter,
      ),
    ).toEqual({
      action: 'stage',
      label: 'Bleed / Rescue from Torpor',
      tone: 'usable',
    })

    // Equipment on an equip_from candidate host shows the target host.
    const equipCopy = 9603
    actor2.cards = [
      {
        card: { copy: equipCopy, id: CARD_IDS.magnum },
        controller: 2,
        counters: 0,
        locked: false,
      },
    ]
    const equipFromDec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'take_action', actor: actorCopy, action: 'bleed' },
        {
          index: 2,
          kind: 'take_action',
          actor: actorCopy,
          action: 'equip_from',
          target: { kind: 'card', copy: actor2Copy },
        },
      ],
    }
    const equipInter = computeInteraction(equipFromDec, view, stagedMinion)
    expect(
      getHoverActionHint(
        { cardId: CARD_IDS.magnum, inPlay: actor2.cards[0]!, hoverSource: 'board' },
        equipFromDec,
        view,
        stagedMinion,
        equipInter,
      ),
    ).toEqual({
      action: 'submit',
      label: `Equip from → ${actor2.name}`,
      tone: 'candidate',
    })

    // 7. RightColumn SSR renders the 1-line hint strip only for board/hand.
    const hoveredBoard = {
      cardId: permanent.card.id ?? null,
      inPlay: permanent,
      hoverSource: 'board' as const,
    }
    const rightHtmlWithHint = render(RightColumn, {
      props: {
        view,
        railWidth: 260,
        onLeave() {},
        controller: {
          view,
          decision: boardSubmitDec,
          interaction: boardSubmitInter,
          stage: {},
          hovered: hoveredBoard,
          loupeSubject: hoveredBoard,
          loupeZoomed: null,
          log: [],
          pacing: false,
          combatPressState: 'none',
          smartPass: true,
          feedbackOpen: false,
          feedbackNotice: null,
          pausePacing() {},
          resumePacing() {},
          openLoupeZoom() {},
          closeLoupeZoom() {},
          undo() {},
          pass() {},
          toggleSmartPass() {},
          sendFeedback() {},
        } as never,
      },
    }).body
    expect(rightHtmlWithHint).toContain('loupe-action-hint')
    expect(rightHtmlWithHint).toContain('CLICK')
    expect(rightHtmlWithHint).toContain('Blood → Pool')

    const rightHtmlLogHover = render(RightColumn, {
      props: {
        view,
        railWidth: 260,
        onLeave() {},
        controller: {
          view,
          decision: boardSubmitDec,
          interaction: boardSubmitInter,
          stage: {},
          hovered: { cardId: permanent.card.id ?? null },
          loupeSubject: { cardId: permanent.card.id ?? null },
          loupeZoomed: null,
          log: [],
          pacing: false,
          combatPressState: 'none',
          smartPass: true,
          feedbackOpen: false,
          feedbackNotice: null,
          pausePacing() {},
          resumePacing() {},
          openLoupeZoom() {},
          closeLoupeZoom() {},
          undo() {},
          pass() {},
          toggleSmartPass() {},
          sendFeedback() {},
        } as never,
      },
    }).body
    expect(rightHtmlLogHover).not.toContain('loupe-action-hint')
  })
})

describe('decision and search UX fixes (draw CTA, multi-zone take_from, continue_action, ashur_picks, attachment counters)', () => {
  it('surfaces draw_library in StagePanel next to Draw no more for Learjet even during an action', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const actor = selfSeat.ready[0]!
    const viewWithAction = {
      ...fx.view,
      action: {
        seat: selfSeat.seat,
        acting: actor.card.copy!,
        kind: 'bleed' as const,
        step: 'resolved' as const,
        card: { id: CARD_IDS.govern, copy: 912, crypt: false },
        stealth: 1,
      },
    }
    const drawDec: Decision = {
      decision: 201,
      seat: selfSeat.seat,
      window: 'draw',
      purpose: 'may_draw_extra',
      about: { n: 1 },
      undo: false,
      view: viewWithAction,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'draw_library' },
      ],
    }
    const inter = computeInteraction(drawDec, viewWithAction, {})
    expect(inter.globalOptions.map((o) => o.kind)).toEqual(['draw_library'])
    expect(getBoardCardChoices(drawDec, viewWithAction, inter)).toEqual([])
    const stageChoices = getStageChoices(drawDec, viewWithAction, inter)
    expect(stageChoices.map((o) => o.kind)).toEqual(['draw_library', 'pass'])
    expect(formatCompactOption(stageChoices[0]!, viewWithAction, { decision: drawDec })).toEqual({
      label: 'Draw Library',
      tone: 'to-blood',
    })
    expect(formatPassOption(stageChoices[1]!, viewWithAction, drawDec).label).toBe('Draw no more')

    const stageHtml = render(StagePanel, {
      props: {
        view: viewWithAction,
        controller: {
          view: viewWithAction,
          decision: drawDec,
          interaction: inter,
          joined: { seat: selfSeat.seat },
          influenceSlot: null,
          combatPressState: 'none',
          hovered: null,
          submitOption() {},
          clearStage() {},
          voteAll() {},
          submitAllocation() {},
        } as never,
      },
    }).body
    expect(stageHtml).toContain('Draw Library')
    expect(stageHtml).toContain('Draw no more')
  })

  it('groups multi-zone take_from searches by Hand vs Library in SearchOverlay and includes zone in describeOption', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const takeDec: Decision = {
      decision: 202,
      seat: selfSeat.seat,
      window: 'library_search',
      purpose: 'ally_search',
      undo: false,
      view: fx.view,
      options: [
        {
          index: 0,
          kind: 'take_from',
          card: { id: CARD_IDS.govern },
          zone: { seat: selfSeat.seat, zone: 'library' },
          count: 2,
        },
        {
          index: 1,
          kind: 'take_from',
          card: { id: CARD_IDS.govern },
          zone: { seat: selfSeat.seat, zone: 'hand' },
          count: 1,
        },
        {
          index: 2,
          kind: 'take_from',
          card: { id: CARD_IDS.deflection },
          zone: { seat: selfSeat.seat, zone: 'library' },
          count: 1,
        },
        { index: 3, kind: 'pass' },
      ],
    }

    const fromLibOpt = takeDec.options[0]!
    const fromHandOpt = takeDec.options[1]!
    expect(describeOption(fromHandOpt, fx.view, takeDec)).toContain('(Hand)')
    expect(describeOption(fromLibOpt, fx.view, takeDec)).toContain('(Library)')
    expect(formatCompactOption(fromHandOpt, fx.view, { decision: takeDec }).label).toContain(
      '(Hand)',
    )

    const inter = computeInteraction(takeDec, fx.view, {})
    const display = buildSearchDisplay(inter.searchCandidates, '', selfSeat.seat)
    expect(display.multiZone).toBe(true)
    expect(display.groups.map((g) => g.zone)).toEqual(['hand', 'library'])
    expect(display.groups.map((g) => g.label)).toEqual(['Hand', 'Library'])
    expect(display.groups.map((g) => g.cardCount)).toEqual([1, 3])

    const html = render(SearchOverlay, {
      props: {
        controller: {
          view: fx.view,
          decision: takeDec,
          interaction: inter,
          joined: { seat: selfSeat.seat },
          hovered: null,
          submitOption() {},
          onNonHandPlaySelect() {},
        } as never,
      },
    }).body
    expect(html).toContain('search-zone-section')
    expect(html).toContain('search-zone-pill zone-hand')
    expect(html).toContain('search-zone-pill zone-library')
    expect(html).toContain('>Hand<')
    expect(html).toContain('>Library<')
  })

  it('makes Form of Mist continue_action unmistakable in action_after_resolution with blood cost, stealth, prompt, and Let action end', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const actor = selfSeat.ready[0]!
    const baseAction = {
      seat: selfSeat.seat,
      acting: actor.card.copy!,
      kind: 'bleed' as const,
      step: 'resolved' as const,
      stealth: 0,
    }
    const nonCardView = { ...fx.view, action: baseAction }
    const cardView = {
      ...fx.view,
      action: {
        ...baseAction,
        card: { id: CARD_IDS.govern, copy: 912, crypt: false },
      },
    }
    const formOfMistOpt = {
      index: 1,
      kind: 'continue_action' as const,
      actor: actor.card.copy!,
      effects: [
        { kind: 'blood' as const, n: -1, copy: actor.card.copy!, cost: true },
        { kind: 'stealth' as const, n: 1 },
      ],
    }
    const shadowBodyOpt = {
      index: 1,
      kind: 'continue_action' as const,
      actor: actor.card.copy!,
      effects: [{ kind: 'blood' as const, n: -1, copy: actor.card.copy!, cost: true }],
    }
    const cryptsSonsOpt = {
      index: 1,
      kind: 'continue_action' as const,
      actor: actor.card.copy!,
    }
    const dec: Decision = {
      decision: 203,
      seat: selfSeat.seat,
      window: 'action_after_resolution',
      undo: false,
      view: nonCardView,
      options: [{ index: 0, kind: 'pass' }, formOfMistOpt],
    }

    expect(hasContinueActionDecision(dec)).toBe(true)
    expect(formatActionStep('resolved', dec)).toBe('Continue?')
    expect(formatCompactOption(formOfMistOpt, nonCardView, { decision: dec })).toEqual({
      label: 'Burn 1 blood → Continue (+1 stealth)',
      tone: 'to-blood',
    })
    expect(formatCompactOption(shadowBodyOpt, nonCardView, { decision: dec }).label).toBe(
      'Burn 1 blood → Continue action',
    )
    expect(formatCompactOption(cryptsSonsOpt, nonCardView, { decision: dec }).label).toBe(
      'Continue action',
    )
    expect(formatPassOption(dec.options[0]!, nonCardView, dec).label).toBe('Let action end')

    const nonCardInter = computeInteraction(dec, nonCardView, {})
    const prompt = formatDecisionPrompt(dec, nonCardView, nonCardInter, selfSeat.seat)
    expect(prompt).toContain(actor.name)
    expect(prompt).toContain('Burn 1 blood')
    expect(prompt).toContain('+1 stealth')
    expect(getNonCardActionChoices(dec, nonCardView, nonCardInter).map((o) => o.kind)).toEqual([
      'continue_action',
      'pass',
    ])

    const cardDec: Decision = { ...dec, view: cardView }
    const cardInter = computeInteraction(cardDec, cardView, {})
    expect(getBoardCardChoices(cardDec, cardView, cardInter).map((o) => o.kind)).toEqual([
      'continue_action',
      'pass',
    ])

    const stageHtml = render(StagePanel, {
      props: {
        view: nonCardView,
        controller: {
          view: nonCardView,
          decision: dec,
          interaction: nonCardInter,
          joined: { seat: selfSeat.seat },
          influenceSlot: null,
          combatPressState: 'none',
          hovered: null,
          submitOption() {},
          clearStage() {},
          voteAll() {},
          submitAllocation() {},
        } as never,
      },
    }).body
    expect(stageHtml).toContain('Continue?')
    expect(stageHtml).not.toContain('After resolution')
  })

  it('displays distinct Pick 1 (To Hand) and Shuffle (To Library) badges for ashur_picks in SearchOverlay', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const pickHandDec: Decision = {
      decision: 204,
      seat: selfSeat.seat,
      window: 'library_search',
      purpose: 'ashur_picks',
      about: { n: 1 },
      undo: false,
      view: fx.view,
      options: [
        {
          index: 0,
          kind: 'find_card',
          card: { id: CARD_IDS.deflection },
          zone: { seat: selfSeat.seat, zone: 'ash_heap' },
        },
      ],
    }
    const pickLibDec: Decision = {
      ...pickHandDec,
      decision: 205,
      about: { n: 12, detail: 'to_library' },
      options: [...pickHandDec.options, { index: 1, kind: 'pass' }],
    }

    expect(getSearchStepBadge(pickHandDec)).toEqual({
      step: 'Pick 1',
      destination: 'To Hand',
      tone: 'hand',
    })
    expect(getSearchStepBadge(pickLibDec)).toEqual({
      step: 'Shuffle',
      destination: 'To Library (up to 12 cards)',
      tone: 'library',
    })

    const handHtml = render(SearchOverlay, {
      props: {
        controller: {
          view: fx.view,
          decision: pickHandDec,
          interaction: computeInteraction(pickHandDec, fx.view, {}),
          joined: { seat: selfSeat.seat },
          hovered: null,
          submitOption() {},
          onNonHandPlaySelect() {},
        } as never,
      },
    }).body
    expect(handHtml).toMatch(/class="search-step-badge\b[^"]*\bstep-hand\b/)
    expect(handHtml).toContain('Pick 1')
    expect(handHtml).toContain('To Hand')

    const libHtml = render(SearchOverlay, {
      props: {
        controller: {
          view: fx.view,
          decision: pickLibDec,
          interaction: computeInteraction(pickLibDec, fx.view, {}),
          joined: { seat: selfSeat.seat },
          hovered: null,
          submitOption() {},
          onNonHandPlaySelect() {},
        } as never,
      },
    }).body
    expect(libHtml).toMatch(/class="search-step-badge\b[^"]*\bstep-library\b/)
    expect(libHtml).toContain('Shuffle')
    expect(libHtml).toContain('To Library (up to 12 cards)')
  })

  it('positions tucked MinionStack attachment counters in the exposed top strip clear of the locked badge', () => {
    const fx = buildFivePlayerChaosFixture()
    const baseMinion = fx.view.seats[2]!.ready[0]!
    const minionWithCounters = {
      ...baseMinion,
      cards: [
        {
          card: { id: CARD_IDS.ravenSpy, copy: 9101 },
          controller: 2,
          locked: true,
          counters: 3,
        },
        {
          card: { id: CARD_IDS.heart, copy: 9102 },
          controller: 2,
          locked: false,
          counters: 0,
        },
      ],
    }

    const html = render(MinionStack, {
      props: {
        minion: minionWithCounters,
        cardWidth: 100,
        rim: 'none' as const,
        rimForCopy: () => 'none' as const,
        isActing: false,
        isBlocker: false,
        inCombat: false,
        onMinionClick: () => {},
        onAttachmentClick: () => {},
        onMoreAttachmentsClick: () => {},
        onHoverMinion: () => {},
        onHoverAttachment: () => {},
      },
    }).body

    expect(html).toMatch(/class="att-card-layer\b[^"]*\batt-locked\b[^"]*\batt-has-counters\b/)
    expect(html).toMatch(/class="live-counters\b/)
    expect(html).toContain('>3<')

    const src = readFileSync(
      new URL('../src/components/cards/MinionStack.svelte', import.meta.url).pathname,
      'utf8',
    )
    expect(src).toMatch(/\.att-card-layer\s+:global\(\.live-counters\)\s*\{[^}]*top:\s*1px;[^}]*height:\s*12px;/s)
    expect(src).toMatch(/\.att-card-layer\.att-has-counters\s+\.att-locked-badge\s*\{[^}]*right:\s*22px;/s)
  })
})

describe('adjustable bot playback speed and 0-decision human block/combat beats', () => {
  it('scales opponent pacing delays across Fast / Normal / Slow and persists playback speed', () => {
    expect(scalePaceDelay(0, 'slow')).toBe(0)
    expect(scalePaceDelay(750, 'fast')).toBe(250)
    expect(scalePaceDelay(750, 'normal')).toBe(750)
    expect(scalePaceDelay(750, 'slow')).toBe(1500)
    expect(scalePaceDelay(250, 'fast')).toBe(Math.round(250 * PLAYBACK_SPEED_MULTIPLIERS.fast))
    expect(scalePaceDelay(250, 'normal')).toBe(250)
    expect(scalePaceDelay(250, 'slow')).toBe(500)
    expect(scalePaceDelay(RELEVANT_HOLD_MS, 'fast')).toBe(800)
    expect(scalePaceDelay(RELEVANT_HOLD_MS, 'normal')).toBe(2400)
    expect(scalePaceDelay(RELEVANT_HOLD_MS, 'slow')).toBe(4800)
    expect(scalePaceDelay(ZERO_DECISION_BEAT_MS, 'fast')).toBe(500)
    expect(scalePaceDelay(ZERO_DECISION_BEAT_MS, 'normal')).toBe(1500)
    expect(scalePaceDelay(ZERO_DECISION_BEAT_MS, 'slow')).toBe(3000)

    const mem = new Map<string, string>()
    const storage = {
      getItem: (k: string) => mem.get(k) ?? null,
      setItem: (k: string, v: string) => {
        mem.set(k, v)
      },
    }
    expect(loadPlaybackSpeed(storage)).toBe('normal')
    savePlaybackSpeed('slow', storage)
    expect(mem.get(PLAYBACK_SPEED_STORAGE_KEY)).toBe('slow')
    expect(loadPlaybackSpeed(storage)).toBe('slow')

    mem.set(PLAYBACK_SPEED_STORAGE_KEY, 'invalid')
    expect(loadPlaybackSpeed(storage)).toBe('normal')

    const ctrl = new GameController('http://127.0.0.1:0', storage)
    expect(ctrl.playbackSpeed).toBe('normal')
    ctrl.setPlaybackSpeed('fast')
    expect(ctrl.playbackSpeed).toBe('fast')
    expect(mem.get(PLAYBACK_SPEED_STORAGE_KEY)).toBe('fast')

    const reloaded = new GameController('http://127.0.0.1:0', storage)
    expect(reloaded.playbackSpeed).toBe('fast')
  })

  it('applies playback speed multiplier to controller beats and keeps a readable beat on 0-decision human combat', () => {
    vi.useFakeTimers()
    try {
      const fx = buildFivePlayerChaosFixture()
      const selfCopy = fx.view.seats[2]!.ready[0]!.card.copy!
      const botCopy = fx.view.seats[3]!.ready[0]!.card.copy!
      const mem = new Map<string, string>([[PLAYBACK_SPEED_STORAGE_KEY, 'slow']])
      const storage = {
        getItem: (k: string) => mem.get(k) ?? null,
        setItem: (k: string, v: string) => {
          mem.set(k, v)
        },
      }
      const botView = { ...fx.view, active: 0, action: null, combat: null }
      const ctrl = new GameController('http://127.0.0.1:0', storage)
      const listeners = new Map<string, (msg: unknown) => void>()
      const fakeSession = {
        state: 'open',
        decision: null,
        view: botView,
        on(event: string, fn: (msg: unknown) => void) {
          listeners.set(event, fn)
          return () => listeners.delete(event)
        },
        close() {},
      }
      ctrl.attachSession(fakeSession as never)
      listeners.get('joined')?.({
        type: 'joined',
        seat: 2,
        view: botView,
        settings: { prompt_mode: 'smart', views: 'steps', hand_open: false },
      })

      // Slow multiplier scales bot-vs-bot beats (750ms * 2 = 1500ms).
      listeners.get('events')?.({
        type: 'events',
        events: [
          {
            kind: 'decided',
            decision: 10,
            window: 'master_phase',
            seat: 0,
            choice: { index: 1, kind: 'play', card: { id: CARD_IDS.govern } },
          },
        ],
        view: botView,
      })
      expect(ctrl.paceBeat?.durationMs).toBe(scalePaceDelay(750, 'slow'))
      vi.advanceTimersByTime(ctrl.paceBeat!.durationMs)
      expect(ctrl.paceBeat).toBeNull()

      // 0-decision human combat keeps a brief beat before post-combat decision.
      ctrl.setPlaybackSpeed('fast')
      const inCombatView = {
        ...fx.view,
        active: 2,
        action: {
          seat: 2,
          acting: selfCopy,
          kind: 'bleed' as const,
          step: 'blocked' as const,
          blocker: botCopy,
          stealth: 0,
          intercept: 1,
        },
        combat: {
          round: 1,
          minions: [selfCopy, botCopy],
          range: 'close' as const,
          sides: [
            { minion: selfCopy, press: 0 },
            { minion: botCopy, press: 0 },
          ],
        },
      }
      const afterCombatView = { ...fx.view, active: 2, action: null, combat: null }
      listeners.get('events')?.({
        type: 'events',
        events: [
          {
            kind: 'strikes',
            round: 1,
            pair: 0,
            range: 'close',
            sides: [
              { minion: selfCopy, strike: { kind: 'hand' }, damage: 1 },
              { minion: botCopy, strike: { kind: 'hand' }, damage: 1 },
            ],
          },
        ],
        view: inCombatView,
      })
      listeners.get('decision')?.({
        type: 'decision',
        seq: 5,
        decision: 50,
        seat: 2,
        window: 'minion_phase',
        undo: false,
        view: afterCombatView,
        options: [
          { index: 0, kind: 'pass' },
          { index: 1, kind: 'take_action', actor: selfCopy, action: 'bleed' },
        ],
      })

      // Beat stays at ZERO_DECISION_BEAT_MS * fast (500ms) instead of 0ms.
      const fastCap = scalePaceDelay(ZERO_DECISION_BEAT_MS, 'fast')
      expect(ctrl.pacing).toBe(true)
      expect(ctrl.paceBeat?.relevant).toBe(true)
      expect(ctrl.paceBeat?.durationMs).toBe(fastCap)
      expect(ctrl.paceBeat?.remainingMs).toBe(fastCap)
      expect(ctrl.decision).toBeNull()

      vi.advanceTimersByTime(fastCap)
      expect(ctrl.pacing).toBe(false)
      expect(ctrl.decision?.decision).toBe(50)

      // drainQueue path: queued burn + strikes frames before a decision still
      // preserve a readable beat even when viewBefore/viewAfter lack combat.
      const copies: CopyDirectory = new Map()
      indexTableViewCopies(copies, fx.view)
      const idleView = { ...fx.view, active: 0, action: null, combat: null }
      const strikeBeat = paceForEvents(
        [
          {
            kind: 'strikes',
            round: 1,
            pair: 0,
            range: 'close',
            sides: [
              { minion: selfCopy, strike: { kind: 'hand' }, damage: 1 },
              { minion: botCopy, strike: { kind: 'hand' }, damage: 1 },
            ],
          },
        ],
        2,
        idleView,
        idleView,
        copies,
      )
      expect(strikeBeat.relevant).toBe(true)
      expect(strikeBeat.preserveWhenResolved).toBe('combat')

      const burnBeat = paceForEvents(
        [
          {
            kind: 'leaves_play',
            seat: 2,
            minion: 'vampire',
            to: 'ash_heap',
            card: { id: fx.view.seats[2]!.ready[0]!.card.id, copy: selfCopy },
          },
        ],
        2,
        idleView,
        idleView,
        copies,
      )
      expect(burnBeat.relevant).toBe(true)
      expect(burnBeat.preserveWhenResolved).toBe('combat')

      // Queue an earlier beat, then a 0-decision block_fails frame + decision.
      ctrl.setPlaybackSpeed('normal')
      listeners.get('events')?.({
        type: 'events',
        events: [{ kind: 'turn', turn: fx.view.turn + 1, active: 0 }],
        view: idleView,
      })
      vi.advanceTimersByTime(250)
      listeners.get('events')?.({
        type: 'events',
        events: [
          {
            kind: 'decided',
            decision: 60,
            window: 'master_phase',
            seat: 0,
            choice: { index: 1, kind: 'play', card: { id: CARD_IDS.govern } },
          },
        ],
        view: idleView,
      })
      listeners.get('events')?.({
        type: 'events',
        events: [{ kind: 'block_fails', minion: selfCopy }],
        view: idleView,
      })
      listeners.get('decision')?.({
        type: 'decision',
        seq: 6,
        decision: 61,
        seat: 2,
        window: 'minion_phase',
        undo: false,
        view: afterCombatView,
        options: [
          { index: 0, kind: 'pass' },
          { index: 1, kind: 'take_action', actor: selfCopy, action: 'bleed' },
        ],
      })
      vi.advanceTimersByTime(750)
      expect(ctrl.pacing).toBe(true)
      expect(ctrl.paceBeat?.durationMs).toBe(ZERO_DECISION_BEAT_MS)
      expect(ctrl.decision?.decision).toBe(50)
      vi.advanceTimersByTime(ZERO_DECISION_BEAT_MS)
      expect(ctrl.pacing).toBe(false)
      expect(ctrl.decision?.decision).toBe(61)

      // action_blocked emits an alert beat (with joint blocker) and delay.
      const actingCopy = fx.view.seats[0]!.ready[0]!.card.copy!
      const jointCopy = fx.view.seats[1]!.ready[0]!.card.copy!
      const blockedEv = {
        kind: 'action_blocked' as const,
        seat: 0,
        acting: actingCopy,
        action: { kind: 'bleed' as const, target: { kind: 'seat' as const, seat: 2 } },
        blocker: selfCopy,
        joint_blocker: jointCopy,
      }
      const blockedBeat = paceForEvents(
        [blockedEv],
        2,
        idleView,
        idleView,
        copies,
      )
      expect(blockedBeat.relevant).toBe(true)
      expect(blockedBeat.preserveWhenResolved).toBe('action')
      expect(blockedBeat.featured?.tag).toBe('BLOCKED')
      expect(blockedBeat.featured?.alert).toBe(true)
      expect(blockedBeat.featured?.caption).toContain(' + ')
      expect(blockedBeat.delayMs).toBeGreaterThanOrEqual(240)
      expect(paceForEvents([blockedEv], 3, idleView, idleView, copies).delayMs).toBeGreaterThanOrEqual(240)
    } finally {
      vi.useRealTimers()
    }
  })

  it('renders the compact playback speed selector in RightColumn footer', () => {
    const fx = buildFivePlayerChaosFixture()
    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view: fx.view, decision: null, log: [] })
    const html = render(RightColumn, {
      props: {
        view: fx.view,
        railWidth: 244,
        onLeave() {},
        controller: ctrl,
      },
    }).body
    expect(html).toContain('speed-select')
    expect(html).toContain('Bot playback speed')
    expect(html).toContain('>Fast<')
    expect(html).toContain('>Normal<')
    expect(html).toContain('>Slow<')
    // Not pacing: Undo occupies the left slot and Pause is absent.
    expect(html).toContain('>Undo<')
    expect(html).not.toContain('pace-pause-btn')

    // Playing during pacing: Pause [P] replaces Undo and Skip occupies Space.
    ctrl.pacing = true
    ctrl.paceBeat = {
      id: 1,
      durationMs: 750,
      remainingMs: 750,
      startedAt: Date.now(),
      relevant: false,
    }
    const playingHtml = render(RightColumn, {
      props: {
        view: fx.view,
        railWidth: 244,
        onLeave() {},
        controller: ctrl,
      },
    }).body
    expect(playingHtml).toContain('pace-pause-btn')
    expect(playingHtml).toContain('Pause')
    expect(playingHtml).toContain('Skip ▶▶')
    expect(playingHtml).not.toContain('>Undo<')

    // Manually paused: Resume [P] and Step ▶ [Space] render in the footer.
    ctrl.toggleManualPause()
    const pausedHtml = render(RightColumn, {
      props: {
        view: fx.view,
        railWidth: 244,
        onLeave() {},
        controller: ctrl,
      },
    }).body
    expect(pausedHtml).toContain('aria-pressed="true"')
    expect(pausedHtml).toContain('is-paused')
    expect(pausedHtml).toContain('Resume')
    expect(pausedHtml).toContain('Step ▶')
    ctrl.disconnect()
  })

  it('disables backlog compression on Normal/Slow, holds Loupe/Zoom on bot-vs-bot ticks, and supports manual Pause/Resume/Step/Skip', () => {
    vi.useFakeTimers()
    try {
      const fx = buildFivePlayerChaosFixture()
      const botView = { ...fx.view, active: 0, action: null, combat: null }
      const selfCopy = fx.view.seats[2]!.ready[0]!.card.copy!

      const setupController = (speed: 'fast' | 'normal' | 'slow') => {
        const ctrl = new GameController('http://127.0.0.1:0', null)
        ctrl.setPlaybackSpeed(speed)
        const listeners = new Map<string, (msg: unknown) => void>()
        const fakeSession = {
          state: 'open',
          decision: null,
          view: botView,
          on(event: string, fn: (msg: unknown) => void) {
            listeners.set(event, fn)
            return () => listeners.delete(event)
          },
          close() {},
        }
        ctrl.attachSession(fakeSession as never)
        listeners.get('joined')?.({
          type: 'joined',
          seat: 2,
          view: botView,
          settings: { prompt_mode: 'smart', views: 'steps', hand_open: false },
        })
        return { ctrl, listeners }
      }

      const botCardEvent = (decision: number) => ({
        type: 'events',
        events: [
          {
            kind: 'decided',
            decision,
            window: 'master_phase',
            seat: 0,
            choice: { index: 1, kind: 'play', card: { id: CARD_IDS.govern } },
          },
        ],
        view: botView,
      })

      // 1. Backlog compression: disabled on Normal (750ms) and Slow (1500ms),
      // enabled only on Fast (250ms -> 150ms when >16 frames queued).
      for (const [speed, expected] of [
        ['normal', 750],
        ['slow', 1500],
        ['fast', Math.round(750 * 0.6 * PLAYBACK_SPEED_MULTIPLIERS.fast)],
      ] as const) {
        const { ctrl, listeners } = setupController(speed)
        for (let i = 0; i < 20; i++) {
          listeners.get('events')?.(botCardEvent(100 + i))
        }
        // Advance past frame 1 so drainQueue sees the 19-frame backlog.
        vi.advanceTimersByTime(ctrl.paceBeat!.durationMs)
        expect(ctrl.paceBeat?.durationMs).toBe(expected)
        ctrl.disconnect()
      }

      // 2. Loupe hover & Z-zoom pause bot-vs-bot ticks (relevant: false).
      {
        const { ctrl, listeners } = setupController('normal')
        listeners.get('events')?.(botCardEvent(201))
        listeners.get('events')?.(botCardEvent(202))
        expect(ctrl.pacing).toBe(true)
        expect(ctrl.paceBeat?.relevant).toBe(false)
        const firstBeatId = ctrl.paceBeat!.id

        vi.advanceTimersByTime(300)
        ctrl.pausePacing('loupe')
        expect(ctrl.pacePaused).toBe(true)
        vi.advanceTimersByTime(5000)
        expect(ctrl.paceBeat?.id).toBe(firstBeatId)

        // Z-zoom composes with Loupe hover; leaving Loupe keeps zoom pause.
        ctrl.openLoupeZoom({ cardId: CARD_IDS.govern })
        ctrl.resumePacing('loupe')
        expect(ctrl.pacePaused).toBe(true)
        vi.advanceTimersByTime(5000)
        expect(ctrl.paceBeat?.id).toBe(firstBeatId)

        // Arriving player decision does not break active zoom pause.
        listeners.get('decision')?.({
          type: 'decision',
          seq: 10,
          decision: 210,
          seat: 2,
          window: 'minion_phase',
          undo: false,
          view: botView,
          options: [
            { index: 0, kind: 'pass' },
            { index: 1, kind: 'take_action', actor: selfCopy, action: 'bleed' },
          ],
        })
        expect(ctrl.pacePaused).toBe(true)
        expect(ctrl.decision).toBeNull()

        ctrl.closeLoupeZoom()
        expect(ctrl.pacePaused).toBe(false)
        vi.advanceTimersByTime(ctrl.paceBeat!.remainingMs)
        // Second beat skips on player decision, landing cleanly.
        expect(ctrl.pacing).toBe(false)
        expect(ctrl.decision?.decision).toBe(210)
        ctrl.disconnect()
      }

      // 3. Manual Pause/Resume/Step (Space paused) and Skip (playing).
      {
        const { ctrl, listeners } = setupController('normal')
        listeners.get('events')?.(botCardEvent(301))
        listeners.get('events')?.(botCardEvent(302))
        listeners.get('events')?.(botCardEvent(303))
        listeners.get('decision')?.({
          type: 'decision',
          seq: 11,
          decision: 310,
          seat: 2,
          window: 'minion_phase',
          undo: false,
          view: botView,
          options: [
            { index: 0, kind: 'pass' },
            { index: 1, kind: 'take_action', actor: selfCopy, action: 'bleed' },
          ],
        })

        const id1 = ctrl.paceBeat!.id
        ctrl.toggleManualPause()
        expect(ctrl.paceManualPaused).toBe(true)
        expect(ctrl.pacePaused).toBe(true)

        vi.advanceTimersByTime(5000)
        expect(ctrl.paceBeat?.id).toBe(id1)

        // Space while manually paused steps one beat and stays paused.
        ctrl.pass()
        expect(ctrl.pacing).toBe(true)
        expect(ctrl.paceManualPaused).toBe(true)
        expect(ctrl.pacePaused).toBe(true)
        const id2 = ctrl.paceBeat!.id
        expect(id2).not.toBe(id1)
        expect(ctrl.decision).toBeNull()

        vi.advanceTimersByTime(5000)
        expect(ctrl.paceBeat?.id).toBe(id2)

        // Stepping past last paced beat reaches decision, clears pause.
        ctrl.pass()
        expect(ctrl.pacing).toBe(false)
        expect(ctrl.paceManualPaused).toBe(false)
        expect(ctrl.pacePaused).toBe(false)
        expect(ctrl.decision?.decision).toBe(310)
        ctrl.disconnect()
      }

      // 4. Resume + Space while playing fast-forwards bot-vs-bot beats.
      {
        const { ctrl, listeners } = setupController('normal')
        listeners.get('events')?.(botCardEvent(401))
        listeners.get('events')?.(botCardEvent(402))
        listeners.get('events')?.(botCardEvent(403))
        ctrl.toggleManualPause()
        expect(ctrl.paceManualPaused).toBe(true)
        ctrl.toggleManualPause()
        expect(ctrl.paceManualPaused).toBe(false)
        expect(ctrl.pacePaused).toBe(false)

        ctrl.pass()
        expect(ctrl.pacing).toBe(false)
        expect(ctrl.paceBeat).toBeNull()
        ctrl.disconnect()
      }

      // 5. Loupe hover active before a bot-vs-bot frame holds it immediately.
      {
        const { ctrl, listeners } = setupController('normal')
        ctrl.pausePacing('loupe')
        listeners.get('events')?.(botCardEvent(501))
        expect(ctrl.pacing).toBe(true)
        expect(ctrl.pacePaused).toBe(true)
        const beatId = ctrl.paceBeat!.id
        vi.advanceTimersByTime(5000)
        expect(ctrl.paceBeat?.id).toBe(beatId)
        ctrl.resumePacing('loupe')
        expect(ctrl.pacePaused).toBe(false)
        vi.advanceTimersByTime(750)
        expect(ctrl.pacing).toBe(false)
        ctrl.disconnect()
      }
    } finally {
      vi.useRealTimers()
    }
  })

  it('surfaces stored cards on permanents and minions via quiet badge, Loupe summary, and ZonePopover respecting face-down visibility', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const perm = selfSeat.in_play[0]!
    const minion = selfSeat.ready[0]!
    perm.stored = [{ id: CARD_IDS.deflection, copy: 9001 }, { copy: 9002 }]
    minion.stored = [{ copy: 9003 }]

    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view: fx.view, decision: null, log: [] })

    // Board quiet stored count badges render on both permanent and minion.
    const seatLayout = computeBoardLayout(fx.view, 2, 1366, 768).seats.get(2)!
    const seatHtml = render(SeatArea, {
      props: {
        seat: selfSeat,
        lane: 'bottom',
        isSelf: true,
        isActive: true,
        cardWidth: 96,
        seatLayout,
        controller: ctrl,
      },
    }).body
    expect(seatHtml).toContain('stored-count-badge')
    expect(seatHtml).toContain('2 stored cards — click to inspect')
    expect(seatHtml).toContain('1 stored card — click to inspect')

    // Loupe summary shows visible stored card + face-down count without leak.
    ctrl.hovered = { cardId: perm.card.id ?? null, inPlay: perm, hoverSource: 'board' }
    const loupeHtml = render(RightColumn, {
      props: { view: fx.view, railWidth: 244, onLeave() {}, controller: ctrl },
    }).body
    expect(loupeHtml).toContain('STORED')
    expect(loupeHtml).toContain(cardDisplayName(CARD_IDS.deflection))
    expect(loupeHtml).toContain('1 face-down')

    // ZonePopover ('stored') shows visible + face-down cards and plays stored.
    const storedDec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.deflection, from: perm.card.copy! },
          actor: minion.card.copy!,
          mode: { index: 0, line: 0 },
        },
      ],
    }
    ctrl.loadFixture({ view: fx.view, decision: storedDec, log: [] })
    expect(getPlayableStoredCardIds(storedDec, perm.card.copy!).usable.has(CARD_IDS.deflection)).toBe(true)
    const picked = selectStoredPlay(storedDec, CARD_IDS.deflection, perm.card.copy!)
    expect(picked.kind).toBe('submit')
    if (picked.kind === 'submit') expect(picked.option.index).toBe(1)

    // Multi-mode stored play stages with stagedPlayCardId set.
    const multiStoredDec: Decision = {
      ...storedDec,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.govern, from: perm.card.copy! },
          actor: minion.card.copy!,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
        },
        {
          index: 2,
          kind: 'play',
          card: { id: CARD_IDS.govern, from: perm.card.copy! },
          actor: minion.card.copy!,
          mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
        },
        {
          index: 3,
          kind: 'draw_stored',
          card: { id: CARD_IDS.deflection, from: perm.card.copy! },
        },
      ],
    }
    expect(getPlayableStoredCardIds(multiStoredDec, perm.card.copy!).usable.has(CARD_IDS.deflection)).toBe(true)
    const drawRes = selectStoredPlay(multiStoredDec, CARD_IDS.deflection, perm.card.copy!)
    expect(drawRes.kind).toBe('submit')
    if (drawRes.kind === 'submit') expect(drawRes.option.index).toBe(3)
    const stagedStored = selectStoredPlay(multiStoredDec, CARD_IDS.govern, perm.card.copy!)
    expect(stagedStored.kind).toBe('stage')
    if (stagedStored.kind === 'stage') {
      const stagedInter = computeInteraction(multiStoredDec, fx.view, stagedStored.stage)
      expect(stagedInter.stagedHandId).toBeNull()
      expect(stagedInter.stagedPlayCardId).toBe(CARD_IDS.govern)
      expect(stagedInter.step).toBe('mode')
    }

    // Opponent torpor and incap minions + attachments render stored badges.
    const oppSeat = fx.view.seats[3]!
    const oppTorpor = oppSeat.torpor[0] ?? {
      ...oppSeat.ready[0]!,
      card: { id: CARD_IDS.magnum, copy: 9051 },
    }
    oppTorpor.stored = [{ copy: 9052 }, { copy: 9053 }, { copy: 9054 }]
    oppTorpor.cards = [
      { card: { id: CARD_IDS.dreams, copy: 9055 }, controller: 3, locked: false, stored: [{ copy: 9056 }] },
    ]
    oppSeat.torpor = [oppTorpor]
    oppSeat.incapacitated = [
      {
        ...oppSeat.ready[0]!,
        card: { id: CARD_IDS.dreams, copy: 9057 },
        cards: [],
        stored: [{ copy: 9058 }, { copy: 9059 }],
      },
    ]
    const oppLayout = computeBoardLayout(fx.view, 2, 1366, 768).seats.get(3)!
    const oppHtml = render(SeatArea, {
      props: {
        seat: oppSeat,
        lane: 'top',
        isSelf: false,
        isActive: false,
        cardWidth: 96,
        seatLayout: oppLayout,
        controller: ctrl,
      },
    }).body
    expect(oppHtml).toContain('3 stored cards — click to inspect')
    expect(oppHtml).toContain('1 stored card — click to inspect')
    expect(oppHtml).toContain('2 stored cards — click to inspect')

    ctrl.openPopover(2, 'stored', undefined, perm.card.copy!)
    const popHtml = render(ZonePopover, {
      props: { popover: ctrl.popover!, view: fx.view, controller: ctrl },
    }).body
    expect(popHtml).toContain('Stored (2)')
    expect(popHtml).toContain('rim-usable')
    expect(popHtml).toContain('cardbacklibrary')
  })

  it('includes card-targeted use_ability modes in isMinionActionMenu alongside direct target-click shortcuts', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const actor = selfSeat.ready[0]!
    const actorCopy = actor.card.copy!
    const targetCopyA = fx.view.seats[3]!.ready[0]!.card.copy!
    const targetCopyB = fx.view.seats[3]!.ready[1]!.card.copy!

    const dec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'take_action',
          action: 'bleed',
          actor: actorCopy,
          target: { kind: 'seat', seat: 3 },
        },
        {
          index: 2,
          kind: 'use_ability',
          card: { id: actor.card.id, copy: actorCopy },
          actor: actorCopy,
          ability: 0,
          target: { kind: 'card', copy: targetCopyA },
          effects: [{ kind: 'damage', n: 1 }],
        },
        {
          index: 3,
          kind: 'use_ability',
          card: { id: actor.card.id, copy: actorCopy },
          actor: actorCopy,
          ability: 0,
          target: { kind: 'card', copy: targetCopyB },
          effects: [{ kind: 'damage', n: 1 }],
        },
      ],
    }

    const staged = computeInteraction(dec, fx.view, { cardCopy: actorCopy, anchorCopy: actorCopy })
    expect(staged.step).toBe('mode')
    // Both Bleed and the card-targeted printed ability appear in modePills.
    expect(staged.modePills).toHaveLength(2)
    const abPill = staged.modePills.find((p) => p.key.startsWith('use_ability:'))
    expect(abPill).toBeDefined()
    expect(abPill?.optionCount).toBe(2)
    // Direct target-click shortcuts stay highlighted in candidateCopies.
    expect(staged.candidateCopies.has(targetCopyA)).toBe(true)
    expect(staged.candidateCopies.has(targetCopyB)).toBe(true)

    // Clicking the ability pill narrows into target selection.
    const pillNarrow = selectModePill(dec, abPill!, { cardCopy: actorCopy, anchorCopy: actorCopy }, staged.renderedCopies)
    expect(pillNarrow.kind).toBe('stage')
    if (pillNarrow.kind === 'stage') {
      const targetStep = computeInteraction(dec, fx.view, pillNarrow.stage)
      expect(targetStep.step).toBe('target')
      expect(targetStep.candidateCopies.has(targetCopyA)).toBe(true)
      expect(targetStep.candidateCopies.has(targetCopyB)).toBe(true)
    }

    // Direct target-click shortcut submits immediately without clicking pill.
    const directClick = clickBoardCopy(dec, targetCopyB, { cardCopy: actorCopy, anchorCopy: actorCopy }, staged)
    expect(directClick.kind).toBe('submit')
    if (directClick.kind === 'submit') expect(directClick.option.index).toBe(3)

    // Vampire-printed use_ability (minion = actor) stays single-mode target.
    const vampOnlyDec: Decision = {
      ...dec,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'use_ability',
          minion: actorCopy,
          actor: actorCopy,
          ability: 0,
          target: { kind: 'card', copy: targetCopyA },
          effects: [{ kind: 'damage', n: 1 }],
        },
        {
          index: 2,
          kind: 'use_ability',
          minion: actorCopy,
          actor: actorCopy,
          ability: 0,
          target: { kind: 'card', copy: targetCopyB },
          effects: [{ kind: 'damage', n: 1 }],
        },
      ],
    }
    const singleModeInter = computeInteraction(vampOnlyDec, fx.view, { cardCopy: actorCopy, anchorCopy: actorCopy })
    expect(singleModeInter.step).toBe('target')
    expect(singleModeInter.candidateCopies.has(targetCopyA)).toBe(true)
    expect(singleModeInter.candidateCopies.has(targetCopyB)).toBe(true)
  })

  it('renders locked, counters, vandal, and contested indicators inside ZonePopover attachments view', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const minion = selfSeat.ready[0]!
    minion.cards = [
      {
        card: { id: CARD_IDS.magnum, copy: 9101 },
        controller: 2,
        locked: true,
        counters: 3,
        vandal: 2,
        contested: true,
      },
    ]

    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view: fx.view, decision: null, log: [] })
    ctrl.openPopover(2, 'attachments', minion.card.copy!)
    const html = render(ZonePopover, {
      props: { popover: ctrl.popover!, view: fx.view, controller: ctrl },
    }).body
    expect(html).toContain('pop-locked-badge')
    expect(html).toContain('LOCKED')
    expect(html).toContain('live-counters')
    expect(html).toContain('Counters: 3')
    expect(html).toContain('live-vandal')
    expect(html).toContain('V2')
    expect(html).toContain('live-contested')
    expect(html).toContain('CONTESTED')
  })

  it('includes self-hosted weapon-targeted combat_strike abilities in getCombatDirectChoices and labels target weapon', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const combatant = selfSeat.ready[0]!
    const combatantCopy = combatant.card.copy!
    const oppCopy = fx.view.seats[3]!.ready[0]!.card.copy!
    const weaponCopy = 9201
    const convictionCopy = 9202
    const oppEquipCopy = 9203
    combatant.cards = [
      { card: { id: CARD_IDS.magnum, copy: weaponCopy }, controller: 2, locked: false },
      { card: { id: CARD_IDS.dreams, copy: convictionCopy }, controller: 2, locked: false },
    ]
    fx.view.seats[3]!.ready[0]!.cards = [
      { card: { id: CARD_IDS.magnum, copy: oppEquipCopy }, controller: 3, locked: false },
    ]
    const combatView = {
      ...fx.view,
      combat: {
        round: 1,
        range: 'close' as const,
        minions: [combatantCopy, oppCopy],
        sides: [
          { minion: combatantCopy, maneuvers: 0, presses: 0 },
          { minion: oppCopy, maneuvers: 0, presses: 0 },
        ],
      },
    }
    const strikeDec: Decision = {
      ...fx.decision!,
      window: 'combat_strike',
      options: [
        { index: 0, kind: 'hand_strike' },
        {
          index: 1,
          kind: 'use_ability',
          card: { id: CARD_IDS.dreams, copy: convictionCopy },
          minion: combatantCopy,
          ability: 1,
          target: { kind: 'card', copy: weaponCopy },
          effects: [{ kind: 'strike', strike: { kind: 'damage', n: 2 } }],
        },
        {
          index: 2,
          kind: 'use_ability',
          card: { id: CARD_IDS.dreams, copy: convictionCopy },
          minion: combatantCopy,
          ability: 2,
          target: { kind: 'card', copy: oppEquipCopy },
          effects: [{ kind: 'burn' }],
        },
      ],
    }

    const inter = computeInteraction(strikeDec, combatView, {})
    const direct = getCombatDirectChoices(strikeDec, combatView, inter)
    // Self-hosted weapon strike included; opponent-hosted target excluded.
    expect(direct.map((o) => o.index)).toEqual([0, 1])

    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view: combatView, decision: strikeDec, log: [] })
    const stageHtml = render(StagePanel, { props: { view: combatView, controller: ctrl } }).body
    expect(stageHtml).toContain(`→ ${cardDisplayName(CARD_IDS.magnum)}`)
  })

  it('gives Ash Heap a quiet usable rim without auto-popup and lets playable ash-heap cards be clicked in ZonePopover', () => {
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    const imbuedCopy = selfSeat.ready[0]!.card.copy!
    selfSeat.ash_heap = [{ id: CARD_IDS.deflection }]

    const ashConvDec: Decision = {
      ...fx.decision!,
      window: 'unlock_abilities',
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          zone: { seat: 2, zone: 'ash_heap' },
          target: { kind: 'card', copy: imbuedCopy },
        },
      ],
    }

    // Quiet Optionality: no auto-popup SearchOverlay and no Stage nag buttons.
    const inter = computeInteraction(ashConvDec, fx.view, {})
    expect(inter.step).toBe('none')
    expect(inter.globalOptions).toHaveLength(0)
    expect(getAshPileRim(ashConvDec, 2)).toBe('usable')
    expect(getPlayableAshCardIds(ashConvDec, 2).usable.has(CARD_IDS.deflection)).toBe(true)

    // HandDock renders usable rim on the Ash Heap pile.
    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view: fx.view, decision: ashConvDec, log: [] })
    const dockHtml = render(HandDock, {
      props: {
        seat: selfSeat,
        cardWidth: 96,
        miniWidth: 52,
        dockHeight: 112,
        handLiftPx: 30,
        isFullscreen: false,
        onToggleFullscreen() {},
        controller: ctrl,
      },
    }).body
    expect(dockHtml).toContain('pile-clickable')
    expect(dockHtml).toContain('rim-usable')

    // Opening ZonePopover on ash_heap highlights playable card as a button.
    ctrl.openPopover(2, 'ash_heap')
    const popHtml = render(ZonePopover, {
      props: { popover: ctrl.popover!, view: fx.view, controller: ctrl },
    }).body
    expect(popHtml).toContain('rim-usable')
    expect(popHtml).toContain('role="button"')

    // Clicking playable ash-heap card selects/submits cleanly.
    const picked = selectNonHandPlay(ashConvDec, CARD_IDS.deflection, { seat: 2, zone: 'ash_heap' })
    expect(picked.kind).toBe('submit')
    if (picked.kind === 'submit') expect(picked.option.index).toBe(1)

    // Multi-target ash-heap Conviction stages target selection.
    const imbuedCopyB = selfSeat.ready[1]!.card.copy!
    const multiAshDec: Decision = {
      ...ashConvDec,
      options: [
        ...ashConvDec.options,
        {
          index: 2,
          kind: 'play',
          card: { id: CARD_IDS.deflection },
          zone: { seat: 2, zone: 'ash_heap' },
          target: { kind: 'card', copy: imbuedCopyB },
        },
      ],
    }
    const stagedAsh = selectNonHandPlay(multiAshDec, CARD_IDS.deflection, { seat: 2, zone: 'ash_heap' })
    expect(stagedAsh.kind).toBe('stage')
    if (stagedAsh.kind === 'stage') {
      const ashInter = computeInteraction(multiAshDec, fx.view, stagedAsh.stage)
      expect(ashInter.step).toBe('target')
      expect(ashInter.stagedHandId).toBeNull()
      expect(ashInter.stagedPlayCardId).toBe(CARD_IDS.deflection)
      expect(ashInter.candidateCopies.has(imbuedCopy)).toBe(true)
      expect(ashInter.candidateCopies.has(imbuedCopyB)).toBe(true)
    }
  })

  it('reorders hand cards and reconciles client-local order across draws, plays, and discards', () => {
    // 1. Copy-tracked cards (including duplicate card IDs) stay stable across
    //    manual reorders, plays/discards, and new draws.
    const hand0: WireCard[] = [
      { id: CARD_IDS.govern, copy: 10 },
      { id: CARD_IDS.deflection, copy: 11 },
      { id: CARD_IDS.govern, copy: 12 },
      { id: CARD_IDS.bloodDoll, copy: 13 },
    ]
    const init = reconcileHandOrder([], hand0)
    expect(init.map((x) => [x.key, x.handIdx])).toEqual([
      ['c-10', 0],
      ['c-11', 1],
      ['c-12', 2],
      ['c-13', 3],
    ])

    // Drag c-12 (second Govern) before c-11 (Deflection).
    let order = reorderHandOrder(toHandOrderEntries(init), 'c-12', 'c-11', false)
    expect(order.map((e) => e.key)).toEqual(['c-10', 'c-12', 'c-11', 'c-13'])

    // Drag c-10 after c-13 (move first card to end).
    order = reorderHandOrder(order, 'c-10', 'c-13', true)
    expect(order.map((e) => e.key)).toEqual(['c-12', 'c-11', 'c-13', 'c-10'])

    // Adjacent no-ops and self-drop do not mutate order.
    expect(reorderHandOrder(order, 'c-12', 'c-12', false).map((e) => e.key)).toEqual([
      'c-12',
      'c-11',
      'c-13',
      'c-10',
    ])
    expect(reorderHandOrder(order, 'c-12', 'c-11', false).map((e) => e.key)).toEqual([
      'c-12',
      'c-11',
      'c-13',
      'c-10',
    ])
    expect(reorderHandOrder(order, 'c-11', 'c-12', true).map((e) => e.key)).toEqual([
      'c-12',
      'c-11',
      'c-13',
      'c-10',
    ])

    // Play c-11 and discard c-10, draw c-20 (another Govern) and c-21.
    const hand1: WireCard[] = [
      { id: CARD_IDS.govern, copy: 12 },
      { id: CARD_IDS.bloodDoll, copy: 13 },
      { id: CARD_IDS.govern, copy: 20 },
      { id: CARD_IDS.vessel, copy: 21 },
    ]
    const afterPlayDraw = reconcileHandOrder(order, hand1)
    expect(afterPlayDraw.map((x) => [x.key, x.handIdx])).toEqual([
      ['c-12', 0],
      ['c-13', 1],
      ['c-20', 2],
      ['c-21', 3],
    ])
    // Even if server returns hand in reversed order, visual order stays stable
    // while `handIdx` tracks each card's real server index.
    const hand1Shuffled: WireCard[] = [hand1[3]!, hand1[1]!, hand1[2]!, hand1[0]!]
    const afterShuffle = reconcileHandOrder(toHandOrderEntries(afterPlayDraw), hand1Shuffled)
    expect(afterShuffle.map((x) => [x.key, x.handIdx])).toEqual([
      ['c-12', 3],
      ['c-13', 1],
      ['c-20', 2],
      ['c-21', 0],
    ])

    // 2. Uncopied fallback cards (copy == null), including duplicate IDs.
    const noCopy0: WireCard[] = [
      { id: CARD_IDS.govern },
      { id: CARD_IDS.deflection },
      { id: CARD_IDS.govern },
    ]
    const ncInit = reconcileHandOrder([], noCopy0)
    expect(new Set(ncInit.map((x) => x.key)).size).toBe(3)
    const ncMoved = reorderHandOrder(
      toHandOrderEntries(ncInit),
      ncInit[1]!.key,
      ncInit[0]!.key,
      false,
    )
    expect(ncMoved.map((e) => e.id)).toEqual([
      CARD_IDS.deflection,
      CARD_IDS.govern,
      CARD_IDS.govern,
    ])
    // Play one Govern and draw Vessel -> Deflection stays first, surviving
    // Govern stays second, new Vessel appends right.
    const ncAfter = reconcileHandOrder(ncMoved, [
      { id: CARD_IDS.govern },
      { id: CARD_IDS.deflection },
      { id: CARD_IDS.vessel },
    ])
    expect(ncAfter.map((x) => [x.card.id, x.handIdx])).toEqual([
      [CARD_IDS.deflection, 1],
      [CARD_IDS.govern, 0],
      [CARD_IDS.vessel, 2],
    ])

    // 3. Mixed copied + uncopied cards: reserved copy match is never stolen.
    const mixedPrev = [
      { key: 's-1-0', copy: null, id: CARD_IDS.govern },
      { key: 'c-99', copy: 99, id: CARD_IDS.govern },
    ]
    const mixedRes = reconcileHandOrder(mixedPrev, [
      { id: CARD_IDS.govern, copy: 99 },
      { id: CARD_IDS.govern },
    ])
    expect(mixedRes.map((x) => [x.key, x.handIdx])).toEqual([
      ['s-1-0', 1],
      ['c-99', 0],
    ])

    // 4. Horizontal drop-target geometry helper skips self and adjacent no-ops.
    const bounds = [
      { key: 'c-10', left: 100, right: 180 },
      { key: 'c-11', left: 186, right: 266 },
      { key: 'c-12', left: 272, right: 352 },
    ]
    // Dragging c-10: left of c-10 or left half of c-11 is a no-op; right half
    // of c-11 lands after c-11; right of c-12 lands after c-12.
    expect(resolveHandRowDropTarget(90, bounds, 'c-10')).toBeNull()
    expect(resolveHandRowDropTarget(140, bounds, 'c-10')).toBeNull()
    expect(resolveHandRowDropTarget(183, bounds, 'c-10')).toBeNull()
    expect(resolveHandRowDropTarget(200, bounds, 'c-10')).toBeNull()
    expect(resolveHandRowDropTarget(250, bounds, 'c-10')).toEqual({
      key: 'c-11',
      placeAfter: true,
    })
    expect(resolveHandRowDropTarget(269, bounds, 'c-10')).toEqual({
      key: 'c-11',
      placeAfter: true,
    })
    expect(resolveHandRowDropTarget(400, bounds, 'c-10')).toEqual({
      key: 'c-12',
      placeAfter: true,
    })
    // Dragging c-12 left of first card lands before c-10.
    expect(resolveHandRowDropTarget(80, bounds, 'c-12')).toEqual({
      key: 'c-10',
      placeAfter: false,
    })

    // 5. GameController + HandDock render in reordered order while keeping
    //    engine `handIdx`, staging, and draggable attributes accurate.
    const fx = buildFivePlayerChaosFixture()
    const selfSeat = fx.view.seats[2]!
    selfSeat.hand = [
      { id: CARD_IDS.govern, copy: 501 },
      { id: CARD_IDS.deflection, copy: 502 },
      { id: CARD_IDS.govern, copy: 503 },
    ]
    const playDec: Decision = {
      ...fx.decision!,
      window: 'minion_phase',
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: selfSeat.ready[0]!.card.copy!,
          mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
        },
        {
          index: 2,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: selfSeat.ready[0]!.card.copy!,
          mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
        },
      ],
    }
    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view: fx.view, decision: playDec, log: [] })
    // Move second Govern (c-503, handIdx 2) before first Govern (c-501).
    ctrl.reorderHand(selfSeat.hand, 'c-503', 'c-501', false)
    // Click the reordered card (still engine handIdx 2): stages handIdx 2.
    ctrl.onHandCardClick(selfSeat.hand[2]!, 2)

    const html = render(HandDock, {
      props: {
        seat: selfSeat,
        cardWidth: 96,
        miniWidth: 52,
        dockHeight: 112,
        handLiftPx: 30,
        isFullscreen: false,
        onToggleFullscreen() {},
        controller: ctrl,
      },
    }).body

    const keys = [...html.matchAll(/data-hand-key="([^"]+)"/g)].map((m) => m[1])
    const idxs = [...html.matchAll(/data-hand-idx="(\d+)"/g)].map((m) => Number(m[1]))
    expect(keys).toEqual(['c-503', 'c-501', 'c-502'])
    expect(idxs).toEqual([2, 0, 1])
    // All 3 cards (incl. unplayable Deflection) stay draggable when len > 1.
    const dragMatches = html.match(/class="vtes-card[^"]*"[^>]*draggable="true"/g) ?? []
    expect(dragMatches.length).toBe(3)
    // Only the clicked copy (c-503, handIdx 2) is staged.
    const firstSlot = html.slice(html.indexOf('data-hand-key="c-503"'), html.indexOf('data-hand-key="c-501"'))
    const secondSlot = html.slice(html.indexOf('data-hand-key="c-501"'), html.indexOf('data-hand-key="c-502"'))
    expect(firstSlot).toContain('rim-staged')
    expect(secondSlot).not.toContain('rim-staged')

    // Single unplayable card in hand is not draggable.
    const singleSeat = { ...selfSeat, hand: [{ id: CARD_IDS.deflection, copy: 600 }] }
    const singleHtml = render(HandDock, {
      props: {
        seat: singleSeat,
        cardWidth: 96,
        miniWidth: 52,
        dockHeight: 112,
        handLiftPx: 30,
        isFullscreen: false,
        onToggleFullscreen() {},
        controller: ctrl,
      },
    }).body
    const handRowHtml = singleHtml.slice(
      singleHtml.indexOf('hand-row'),
      singleHtml.indexOf('self-piles'),
    )
    expect(handRowHtml).toContain('draggable="false"')

    // Disconnect resets client-local hand order cleanly for the next game.
    ctrl.disconnect()
    expect(ctrl.handOrder).toEqual([])

    // Reconnecting to the same (game, seat) via `joined` preserves hand order,
    // while joining a different game resets it.
    const stub = createStubSession()
    const liveCtrl = new GameController('http://127.0.0.1:0', null)
    liveCtrl.attachSession(stub.session as unknown as ZvtesSession)
    const mkJoined = (seq: number, game: string, hand: WireCard[]): JoinedMessage => {
      const viewCopy = structuredClone(fx.view)
      viewCopy.seats[2]!.hand = hand
      return {
        type: 'joined',
        seq,
        game,
        engine: 'test',
        protocol: '3.14.0',
        seat: 2,
        seats: [],
        spectator: false,
        settings: { prompt_mode: 'smart', views: 'decisions', text: true },
        view: viewCopy,
      } satisfies JoinedMessage
    }
    const baseHand: WireCard[] = [
      { id: CARD_IDS.govern, copy: 701 },
      { id: CARD_IDS.deflection, copy: 702 },
      { id: CARD_IDS.bloodDoll, copy: 703 },
    ]
    stub.session.emit('joined', mkJoined(1, 'game-A', baseHand))
    liveCtrl.reorderHand(baseHand, 'c-703', 'c-701', false)
    expect(liveCtrl.handOrder.map((e) => e.key)).toEqual(['c-703', 'c-701', 'c-702'])
    // Reconnect on same (game-A, seat 2): order survives and reconciles draws.
    stub.session.emit(
      'joined',
      mkJoined(2, 'game-A', [baseHand[0]!, baseHand[2]!, { id: CARD_IDS.vessel, copy: 704 }]),
    )
    expect(liveCtrl.handOrder.map((e) => e.key)).toEqual(['c-703', 'c-701', 'c-704'])
    // New game-B resets hand order to server order.
    stub.session.emit('joined', mkJoined(3, 'game-B', baseHand))
    expect(liveCtrl.handOrder.map((e) => e.key)).toEqual(['c-701', 'c-702', 'c-703'])
  })
})

describe('stage single-option inferior hand plays when actor holds superior', () => {
  const TELEPATHIC_MISDIRECTION_ID = 101949
  const MY_ENEMYS_ENEMY_ID = 101259
  const EAGLES_SIGHT_ID = 100598
  const SWALLOWED_ID = 101913
  const ARMY_OF_RATS_ID = 100095
  const WAKE_ID = 102137
  const NIGHT_TERRORS_ID = 101297
  const SENSE_THE_SIN_ID = 101725
  const SENTRY_SIGNAL_ID = 102339
  const STREET_CRED_ID = 101882

  function mkLibCard(id: number, name: string, types: string[], text: string): KrcgCard {
    return {
      id,
      printed_name: name,
      kind: 'Library',
      url: '',
      types,
      text,
    }
  }

  function installCatalog(): void {
    setCardCatalog([
      mkLibCard(
        TELEPATHIC_MISDIRECTION_ID,
        'Telepathic Misdirection',
        ['Reaction'],
        '[aus] +1 intercept.\n[AUS] Only usable if a minion is bleeding you, after blocks are declined. Lock this reacting vampire. Change the target of the bleed to another Methuselah other than the acting minion\'s controller (that Methuselah can attempt to block).',
      ),
      mkLibCard(
        MY_ENEMYS_ENEMY_ID,
        "My Enemy's Enemy",
        ['Reaction'],
        '[aus] +1 intercept.\n[AUS] Only usable if a minion controlled by your predator is bleeding you, after blocks are declined. Change the target of the bleed to your predator\'s predator.',
      ),
      mkLibCard(
        EAGLES_SIGHT_ID,
        "Eagle's Sight",
        ['Reaction'],
        '[aus] +1 intercept.\n[AUS] This vampire attempts to block the current action, ignoring the normal prey, predator or target restrictions for blocking actions.',
      ),
      mkLibCard(
        SWALLOWED_ID,
        'Swallowed by the Night',
        ['Action Modifier', 'Combat'],
        '[obf] [ACTION MODIFIER] +1 stealth.\n[OBF] [COMBAT] Maneuver.',
      ),
      mkLibCard(
        CARD_IDS.govern,
        'Govern the Unaligned',
        ['Action'],
        '[dom] (D) Bleed with +2 bleed.\n[DOM] +1 stealth action. Add 3 blood to a younger vampire in your uncontrolled region.',
      ),
      mkLibCard(
        ARMY_OF_RATS_ID,
        'Army of Rats',
        ['Action'],
        '[ani] +1 stealth action. Put this card in play.',
      ),
      mkLibCard(
        WAKE_ID,
        "Wake with Evening's Freshness",
        ['Reaction'],
        'Only usable by a locked vampire. Do not replace until your next unlock phase.\nThis vampire wakes.',
      ),
      mkLibCard(
        NIGHT_TERRORS_ID,
        'Night Terrors',
        ['Action'],
        '[obf][pre] (D) Bleed.\n[OBF][PRE] +1 stealth action.',
      ),
      mkLibCard(
        SENSE_THE_SIN_ID,
        'Sense the Sin',
        ['Reaction'],
        '[aus] +1 intercept.\n[dai] Only usable when a minion is bleeding you. Reduce the bleed by 1.\n[DAI] As above, and reduce the bleed by 2 instead.',
      ),
      mkLibCard(
        SENTRY_SIGNAL_ID,
        'Sentry Signal',
        ['Reaction'],
        '[ani] or [tha] Only usable by a locked vampire. This vampire unlocks and attempts to block.\n[ANI] or [THA] Reduce a bleed against you by 3.',
      ),
      mkLibCard(
        STREET_CRED_ID,
        'Street Cred',
        ['Combat'],
        'Only usable at the end of a round of combat.\n[pot] Move 1 blood from the blood bank to a younger vampire in your uncontrolled region.\n[POT] As above, but move 2 blood.',
      ),
    ])
  }

  it('stages inferior Telepathic Misdirection for [AUS] actors, keeps [aus]-only and [AUS] plays 1-click', () => {
    installCatalog()
    try {
      const fx = buildFivePlayerChaosFixture()
      const view = structuredClone(fx.view)
      const selfSeat = view.seats[2]!
      const supVamp = selfSeat.ready[0]!
      const infVamp = selfSeat.ready[1]!
      supVamp.disciplines = [
        { discipline: 'aus', superior: true },
        { discipline: 'obf', superior: true },
        { discipline: 'dom', superior: true },
        { discipline: 'ani', superior: true },
      ]
      infVamp.disciplines = [
        { discipline: 'aus', superior: false },
        { discipline: 'obf', superior: false },
        { discipline: 'dom', superior: false },
      ]
      const supCopy = supVamp.card.copy!
      const infCopy = infVamp.card.copy!
      const tmCard: WireCard = { id: TELEPATHIC_MISDIRECTION_ID, copy: 901 }
      selfSeat.hand = [tmCard]

      // 1. Single inferior [aus] option in action_block with [AUS] actor.
      const blockDec: Decision = {
        ...fx.decision!,
        window: 'action_block',
        purpose: undefined,
        source: undefined,
        options: [
          { index: 0, kind: 'pass' },
          {
            index: 1,
            kind: 'play',
            card: { id: TELEPATHIC_MISDIRECTION_ID },
            actor: supCopy,
            mode: {
              index: 0,
              line: 0,
              disciplines: [{ discipline: 'aus', superior: false }],
            },
          },
        ],
      }
      const clickRes = clickHandCard(blockDec, tmCard, 0, {}, view)
      expect(clickRes.kind).toBe('stage')
      if (clickRes.kind !== 'stage') return

      const stagedInter = computeInteraction(blockDec, view, clickRes.stage)
      expect(stagedInter.step).toBe('mode')
      expect(stagedInter.stagedHandId).toBe(TELEPATHIC_MISDIRECTION_ID)
      expect(stagedInter.modePills).toHaveLength(1)
      expect(stagedInter.modePills[0]!.label).toBe('aus')
      expect(stagedInter.modePills[0]!.disciplines).toEqual([
        { discipline: 'aus', superior: false },
      ])
      expect(stagedInter.modePills[0]!.directOption?.index).toBe(1)

      // Clicking the anchored inferior pill submits immediately.
      const pillRes = selectModePill(blockDec, stagedInter.modePills[0]!, clickRes.stage)
      expect(pillRes).toEqual({ kind: 'submit', option: blockDec.options[1] })

      // Hover hint reflects staging (not 1-click submit).
      const baseInter = computeInteraction(blockDec, view, {})
      expect(
        getHoverActionHint(
          { cardId: TELEPATHIC_MISDIRECTION_ID, hoverSource: 'hand', handIdx: 0 },
          blockDec,
          view,
          {},
          baseInter,
        ),
      ).toEqual({ action: 'stage', label: 'aus', tone: 'usable' })

      // Minion-first click (staged [AUS] actor, then hand card) also stages.
      const minionFirst = clickHandCard(
        blockDec,
        tmCard,
        0,
        { cardCopy: supCopy, anchorCopy: supCopy },
        view,
      )
      expect(minionFirst.kind).toBe('stage')

      // Drag-and-drop onto [AUS] actor also stages.
      expect(
        dropCardOnCopy(blockDec, TELEPATHIC_MISDIRECTION_ID, supCopy, view).kind,
      ).toBe('stage')

      // GameController passes view on click and renders pill in HandDock.
      const stub = createStubSession()
      const ctrl = new GameController('http://127.0.0.1:0', null)
      ctrl.attachSession(stub.session as unknown as ZvtesSession)
      stub.session.emit('joined', {
        type: 'joined',
        seq: 1,
        game: 'g-inf',
        engine: 'test',
        protocol: '3.14.0',
        seat: 2,
        seats: [],
        spectator: false,
        settings: { prompt_mode: 'smart', views: 'steps', text: true },
        view,
      } satisfies JoinedMessage)
      stub.session.emit('decision', {
        type: 'decision',
        seq: 2,
        ...blockDec,
        view,
      } satisfies DecisionMessage)
      ctrl.onHandCardClick(tmCard, 0)
      expect(stub.answers).toEqual([])
      expect(ctrl.interaction.step).toBe('mode')
      expect(ctrl.interaction.modePills).toHaveLength(1)
      const dockHtml = render(HandDock, {
        props: {
          seat: selfSeat,
          cardWidth: 96,
          miniWidth: 52,
          dockHeight: 112,
          handLiftPx: 30,
          isFullscreen: false,
          onToggleFullscreen() {},
          controller: ctrl,
        },
      }).body
      expect(dockHtml).toContain('anchored-modes')
      expect(dockHtml).toContain('mode-pill')
      ctrl.onModePillClick(ctrl.interaction.modePills[0]!)
      expect(stub.answers).toEqual([[blockDec.decision, 1]])

      // 2. Multi-actor narrowing: [AUS] stages, [aus]-only submits.
      const twoActorDec: Decision = {
        ...blockDec,
        options: [
          { index: 0, kind: 'pass' },
          {
            index: 1,
            kind: 'play',
            card: { id: TELEPATHIC_MISDIRECTION_ID },
            actor: supCopy,
            mode: { index: 0, line: 0, disciplines: [{ discipline: 'aus', superior: false }] },
          },
          {
            index: 2,
            kind: 'play',
            card: { id: TELEPATHIC_MISDIRECTION_ID },
            actor: infCopy,
            mode: { index: 0, line: 0, disciplines: [{ discipline: 'aus', superior: false }] },
          },
        ],
      }
      const stepActor = clickHandCard(twoActorDec, tmCard, 0, {}, view)
      expect(stepActor.kind).toBe('stage')
      if (stepActor.kind === 'stage') {
        const actorInter = computeInteraction(twoActorDec, view, stepActor.stage)
        expect(actorInter.step).toBe('actor')
        expect(
          clickBoardCopy(twoActorDec, supCopy, stepActor.stage, actorInter, view).kind,
        ).toBe('stage')
        expect(
          clickBoardCopy(twoActorDec, infCopy, stepActor.stage, actorInter, view),
        ).toEqual({ kind: 'submit', option: twoActorDec.options[2] })
      }

      // 3. Inferior-only actor stays 1-click auto-submit.
      const infOnlyDec: Decision = {
        ...blockDec,
        options: [
          { index: 0, kind: 'pass' },
          {
            index: 1,
            kind: 'play',
            card: { id: TELEPATHIC_MISDIRECTION_ID },
            actor: infCopy,
            mode: { index: 0, line: 0, disciplines: [{ discipline: 'aus', superior: false }] },
          },
        ],
      }
      expect(clickHandCard(infOnlyDec, tmCard, 0, {}, view)).toEqual({
        kind: 'submit',
        option: infOnlyDec.options[1],
      })
      expect(
        getHoverActionHint(
          { cardId: TELEPATHIC_MISDIRECTION_ID, hoverSource: 'hand', handIdx: 0 },
          infOnlyDec,
          view,
          {},
          computeInteraction(infOnlyDec, view, {}),
        )?.action,
      ).toBe('submit')

      // 4. Superior [AUS] play (after blocks declined) stays 1-click.
      const supPlayDec: Decision = {
        ...blockDec,
        window: 'action_blocks_declined',
        options: [
          { index: 0, kind: 'pass' },
          {
            index: 1,
            kind: 'play',
            card: { id: TELEPATHIC_MISDIRECTION_ID },
            actor: supCopy,
            target: { kind: 'seat', seat: 3 },
            mode: { index: 1, line: 1, disciplines: [{ discipline: 'aus', superior: true }] },
          },
        ],
      }
      expect(clickHandCard(supPlayDec, tmCard, 0, {}, view)).toEqual({
        kind: 'submit',
        option: supPlayDec.options[1],
      })
    } finally {
      clearCardCatalog()
    }
  })

  it('handles sibling multi-mode, combo, and single-mode discipline cards accurately', () => {
    installCatalog()
    try {
      const fx = buildFivePlayerChaosFixture()
      const view = structuredClone(fx.view)
      const selfSeat = view.seats[2]!
      const supVamp = selfSeat.ready[0]!
      const infVamp = selfSeat.ready[1]!
      supVamp.disciplines = [
        { discipline: 'aus', superior: true },
        { discipline: 'obf', superior: true },
        { discipline: 'dom', superior: true },
        { discipline: 'ani', superior: true },
        { discipline: 'pre', superior: true },
        { discipline: 'pot', superior: true },
      ]
      infVamp.disciplines = [
        { discipline: 'aus', superior: false },
        { discipline: 'obf', superior: true },
        { discipline: 'pre', superior: false },
        { discipline: 'dom', superior: false },
        { discipline: 'ani', superior: false },
        { discipline: 'pot', superior: false },
      ]
      const supCopy = supVamp.card.copy!
      const infCopy = infVamp.card.copy!

      const mkSinglePlay = (
        cardId: number,
        actor: number,
        disciplines: Array<{ discipline: string; superior: boolean }>,
        cardType?: string,
        window: Window = 'action_block',
      ): Decision => ({
        ...fx.decision!,
        window,
        purpose: undefined,
        source: undefined,
        options: [
          { index: 0, kind: 'pass' },
          {
            index: 1,
            kind: 'play',
            card: { id: cardId },
            actor,
            mode: {
              index: 0,
              line: 0,
              disciplines,
              ...(cardType ? { card_type: cardType } : {}),
            },
          },
        ],
      })

      // My Enemy's Enemy & Eagle's Sight: stage for [AUS], 1-click for [aus].
      for (const cardId of [MY_ENEMYS_ENEMY_ID, EAGLES_SIGHT_ID]) {
        const supDec = mkSinglePlay(cardId, supCopy, [{ discipline: 'aus', superior: false }])
        expect(clickHandCard(supDec, { id: cardId }, 0, {}, view).kind).toBe('stage')
        const infDec = mkSinglePlay(cardId, infCopy, [{ discipline: 'aus', superior: false }])
        expect(clickHandCard(infDec, { id: cardId }, 0, {}, view).kind).toBe('submit')
      }

      // Swallowed by the Night: [obf] stages for [OBF], [OBF] 1-clicks.
      const swallowedInfDec = mkSinglePlay(
        SWALLOWED_ID,
        supCopy,
        [{ discipline: 'obf', superior: false }],
        'action_modifier',
        'action_block',
      )
      const swStage = clickHandCard(swallowedInfDec, { id: SWALLOWED_ID }, 0, {}, view)
      expect(swStage.kind).toBe('stage')
      if (swStage.kind === 'stage') {
        const swInter = computeInteraction(swallowedInfDec, view, swStage.stage)
        expect(swInter.step).toBe('mode')
        expect(swInter.modePills[0]!.label).toBe('action modifier · obf')
      }
      const swallowedSupDec = mkSinglePlay(
        SWALLOWED_ID,
        supCopy,
        [{ discipline: 'obf', superior: true }],
        'combat',
        'combat_determine_range',
      )
      expect(clickHandCard(swallowedSupDec, { id: SWALLOWED_ID }, 0, {}, view).kind).toBe('submit')

      // Govern: lone [dom] stages for [DOM], 1-clicks for [dom].
      const govSupDec = mkSinglePlay(
        CARD_IDS.govern,
        supCopy,
        [{ discipline: 'dom', superior: false }],
        undefined,
        'minion_phase',
      )
      expect(clickHandCard(govSupDec, { id: CARD_IDS.govern }, 0, {}, view).kind).toBe('stage')
      const govInfDec = mkSinglePlay(
        CARD_IDS.govern,
        infCopy,
        [{ discipline: 'dom', superior: false }],
        undefined,
        'minion_phase',
      )
      expect(clickHandCard(govInfDec, { id: CARD_IDS.govern }, 0, {}, view).kind).toBe('submit')

      // Combo card (Night Terrors [obf][pre] / [OBF][PRE]):
      // stages for [OBF][PRE], 1-clicks for [OBF][pre] (actor lacks [PRE]).
      const comboSupDec = mkSinglePlay(
        NIGHT_TERRORS_ID,
        supCopy,
        [
          { discipline: 'obf', superior: false },
          { discipline: 'pre', superior: false },
        ],
        undefined,
        'minion_phase',
      )
      expect(clickHandCard(comboSupDec, { id: NIGHT_TERRORS_ID }, 0, {}, view).kind).toBe('stage')
      const comboPartialDec = mkSinglePlay(
        NIGHT_TERRORS_ID,
        infCopy,
        [
          { discipline: 'obf', superior: false },
          { discipline: 'pre', superior: false },
        ],
        undefined,
        'minion_phase',
      )
      expect(clickHandCard(comboPartialDec, { id: NIGHT_TERRORS_ID }, 0, {}, view).kind).toBe('submit')

      // Multi-disc card whose [aus] mode has no [AUS] upgrade: 1-click.
      const senseDec = mkSinglePlay(
        SENSE_THE_SIN_ID,
        supCopy,
        [{ discipline: 'aus', superior: false }],
      )
      expect(clickHandCard(senseDec, { id: SENSE_THE_SIN_ID }, 0, {}, view).kind).toBe('submit')

      // Single-mode inferior-only card (Army of Rats [ani]): 1-click.
      const armyDec = mkSinglePlay(
        ARMY_OF_RATS_ID,
        supCopy,
        [{ discipline: 'ani', superior: false }],
        undefined,
        'minion_phase',
      )
      expect(clickHandCard(armyDec, { id: ARMY_OF_RATS_ID }, 0, {}, view).kind).toBe('submit')

      // Discipline-less card (Wake with Evening's Freshness): 1-click.
      const wakeDec = mkSinglePlay(WAKE_ID, supCopy, [])
      expect(clickHandCard(wakeDec, { id: WAKE_ID }, 0, {}, view).kind).toBe('submit')

      // Sabbat V5 `[ani] or [tha]` / `[ANI] or [THA]` (Sentry Signal):
      // actor with [ANI] only stages; actor with [ani] only 1-clicks.
      const sentrySupDec = mkSinglePlay(SENTRY_SIGNAL_ID, supCopy, [
        { discipline: 'ani', superior: false },
        { discipline: 'tha', superior: false },
      ])
      expect(clickHandCard(sentrySupDec, { id: SENTRY_SIGNAL_ID }, 0, {}, view).kind).toBe(
        'stage',
      )
      const sentryInfDec = mkSinglePlay(SENTRY_SIGNAL_ID, infCopy, [
        { discipline: 'ani', superior: false },
        { discipline: 'tha', superior: false },
      ])
      expect(clickHandCard(sentryInfDec, { id: SENTRY_SIGNAL_ID }, 0, {}, view).kind).toBe(
        'submit',
      )

      // Uncontrolled slot narrowing (Street Cred [pot]/[POT] with 2 slots):
      // picking a slot stages for [POT] actor, 1-clicks for [pot]-only actor.
      const mkStreetCredDec = (actor: number): Decision => ({
        ...fx.decision!,
        window: 'combat_end_of_round',
        purpose: undefined,
        source: undefined,
        options: [
          { index: 0, kind: 'pass' },
          {
            index: 1,
            kind: 'play',
            card: { id: STREET_CRED_ID },
            actor,
            slot: { seat: 2, slot: 0 },
            mode: { index: 0, line: 0, disciplines: [{ discipline: 'pot', superior: false }] },
          },
          {
            index: 2,
            kind: 'play',
            card: { id: STREET_CRED_ID },
            actor,
            slot: { seat: 2, slot: 1 },
            mode: { index: 0, line: 0, disciplines: [{ discipline: 'pot', superior: false }] },
          },
        ],
      })
      const scSupDec = mkStreetCredDec(supCopy)
      const scSupStage = clickHandCard(scSupDec, { id: STREET_CRED_ID }, 0, {}, view)
      expect(scSupStage.kind).toBe('stage')
      if (scSupStage.kind === 'stage') {
        const slotInter = computeInteraction(scSupDec, view, scSupStage.stage)
        expect(slotInter.step).toBe('slot')
        const afterSlot = clickUncontrolledSlot(
          scSupDec,
          { seat: 2, slot: 0 },
          scSupStage.stage,
          slotInter,
          view,
        )
        expect(afterSlot.kind).toBe('stage')
        if (afterSlot.kind === 'stage') {
          const modeInter = computeInteraction(scSupDec, view, afterSlot.stage)
          expect(modeInter.step).toBe('mode')
          expect(modeInter.modePills[0]!.label).toBe('pot')
        }
      }
      const scInfDec = mkStreetCredDec(infCopy)
      const scInfStage = clickHandCard(scInfDec, { id: STREET_CRED_ID }, 0, {}, view)
      expect(scInfStage.kind).toBe('stage')
      if (scInfStage.kind === 'stage') {
        const slotInter = computeInteraction(scInfDec, view, scInfStage.stage)
        expect(
          clickUncontrolledSlot(
            scInfDec,
            { seat: 2, slot: 0 },
            scInfStage.stage,
            slotInter,
            view,
          ).kind,
        ).toBe('submit')
      }
    } finally {
      clearCardCatalog()
    }
  })
})

describe('views: steps split scene-end cuts', () => {
  it('handles split views: steps scene-end cuts across pacing, view updates, and log', () => {
    vi.useFakeTimers()
    try {
      const fx = buildFivePlayerChaosFixture()
      const selfCopy = fx.view.seats[2]!.ready[0]!.card.copy!
      const oppCopy = fx.view.seats[0]!.ready[0]!.card.copy!
      const listeners = new Map<string, (msg: unknown) => void>()
      const emitJoined = (msg: JoinedMessage) => listeners.get('joined')?.(msg)
      const emitEvents = (msg: EventsMessage) => listeners.get('events')?.(msg)
      const emitDecision = (msg: DecisionMessage) => listeners.get('decision')?.(msg)
      const stub = {
        state: 'open',
        on: (ev: string, fn: (msg: unknown) => void) => {
          listeners.set(ev, fn)
          return () => listeners.delete(ev)
        },
        answer: () => {},
        disconnect: () => {},
      }
      const ctrl = new GameController('http://127.0.0.1:0', null)
      ctrl.attachSession(stub as never)

      const inCombatView: TableView = {
        ...fx.view,
        phase: 'minion',
        action: {
          seat: 0,
          acting: oppCopy,
          kind: 'bleed',
          step: 'blocked',
          stealth: 0,
          intercept: 1,
          blocker: selfCopy,
          declined: [],
          declining: false,
        },
        combat: {
          minions: [oppCopy, selfCopy],
          round: 1,
          range: 'close',
          sides: [
            { minion: oppCopy, maneuvers: 0, presses: 0 },
            { minion: selfCopy, maneuvers: 0, presses: 0 },
          ],
        },
        referendum: undefined,
      }
      const afterCombatView: TableView = {
        ...inCombatView,
        combat: undefined,
      }
      const afterActionView: TableView = {
        ...afterCombatView,
        action: undefined,
      }
      const influenceView: TableView = {
        ...afterActionView,
        phase: 'influence',
        transfers: 4,
      }

      emitJoined({
        type: 'joined',
        seq: 1,
        protocol: '3.0.0',
        engine: 'test',
        game: 'scene-cuts-web',
        seat: 2,
        spectator: false,
        seats: fx.view.seats.map((s, i) => ({
          name: s.name,
          kind: i === 2 ? 'human' : 'bot',
        })),
        settings: { prompt_mode: 'smart', views: 'steps', text: true },
        view: inCombatView,
      })

      // Play a combat card + press so combatPressState and actionCards
      // clear on their respective split scene-end frames.
      emitEvents({
        type: 'events',
        seq: 2,
        events: [
          {
            kind: 'decided',
            decision: 10,
            seat: 0,
            window: 'combat_press',
            choice: {
              index: 1,
              kind: 'use_press',
              effects: [{ kind: 'press' }],
            },
          },
          {
            kind: 'decided',
            decision: 11,
            seat: 0,
            window: 'combat_strike',
            choice: {
              index: 1,
              kind: 'play',
              card: { id: CARD_IDS.govern },
            },
          },
        ],
        view: inCombatView,
      })
      ctrl.flushPacing()
      expect(ctrl.combatPressState).toBe('continue')
      expect(ctrl.actionCards.length).toBe(1)

      // Split scene-end frames: combat_ends -> action_ends -> phase -> ask.
      emitEvents({
        type: 'events',
        seq: 3,
        events: [
          {
            kind: 'strikes',
            round: 1,
            pair: 0,
            range: 'close',
            sides: [
              { minion: oppCopy, strike: { kind: 'hand', n: 1 }, damage: 1 },
              { minion: selfCopy, strike: { kind: 'hand', n: 1 }, damage: 1 },
            ],
          },
          { kind: 'combat_ends' },
        ],
        view: afterCombatView,
      })
      emitEvents({
        type: 'events',
        seq: 4,
        events: [
          {
            kind: 'action_ends',
            seat: 0,
            acting: oppCopy,
            action: { kind: 'bleed' },
            outcome: 'blocked',
          },
        ],
        view: afterActionView,
      })
      emitEvents({
        type: 'events',
        seq: 5,
        events: [{ kind: 'phase', phase: 'influence' }],
      })
      emitDecision({
        type: 'decision',
        seq: 6,
        decision: 12,
        seat: 2,
        window: 'influence_transfers',
        undo: false,
        view: influenceView,
        options: [
          { index: 0, kind: 'pass' },
          { index: 1, kind: 'transfer', slot: { seat: 2, slot: 0 } },
        ],
      })

      // Frame 1 (combat_ends cut) clears view.combat and press state while
      // keeping actionCards and holding ZERO_DECISION_BEAT_MS across the
      // split action_ends + phase frames before the decision.
      expect(ctrl.view?.combat).toBeUndefined()
      expect(ctrl.view?.action).toBeDefined()
      expect(ctrl.combatPressState).toBe('none')
      expect(ctrl.actionCards.length).toBe(1)
      expect(ctrl.pacing).toBe(true)
      expect(ctrl.paceBeat?.durationMs).toBe(ZERO_DECISION_BEAT_MS)
      expect(ctrl.decision).toBeNull()

      // Advancing past the beat drains action_ends cut -> phase -> Decision.
      vi.advanceTimersByTime(ZERO_DECISION_BEAT_MS)
      expect(ctrl.pacing).toBe(false)
      expect(ctrl.view?.action).toBeUndefined()
      expect(ctrl.view?.phase).toBe('influence')
      expect(ctrl.actionCards).toEqual([])
      expect(ctrl.decision?.decision).toBe(12)

      // Split referendum_ends -> action_ends -> phase (no decision yet):
      // holds on referendum_ends, then applies action_ends and phase cleanly.
      const inRefView: TableView = {
        ...afterActionView,
        action: {
          seat: 0,
          acting: oppCopy,
          kind: 'political',
          step: 'resolved',
          stealth: 0,
          intercept: 0,
          declined: [],
          declining: false,
        },
        referendum: {
          caller: 0,
          step: 'polling',
          votes_for: 2,
          votes_against: 0,
          terms: { seats: [], cards: [], allocated: [], effects: [] },
          votes: [],
        },
      }
      const afterRefView: TableView = {
        ...inRefView,
        referendum: undefined,
      }
      emitEvents({
        type: 'events',
        seq: 7,
        events: [
          {
            kind: 'referendum_ends',
            outcome: 'passes',
            votes_for: 2,
            votes_against: 0,
          },
        ],
        view: afterRefView,
      })
      emitEvents({
        type: 'events',
        seq: 8,
        events: [
          {
            kind: 'action_ends',
            seat: 0,
            acting: oppCopy,
            action: { kind: 'political' },
            outcome: 'succeeds',
          },
        ],
        view: afterActionView,
      })
      emitEvents({
        type: 'events',
        seq: 9,
        events: [{ kind: 'phase', phase: 'influence' }],
        view: influenceView,
      })

      expect(ctrl.view?.referendum).toBeUndefined()
      expect(ctrl.view?.action).toBeDefined()
      expect(ctrl.pacing).toBe(true)

      vi.advanceTimersByTime(750)
      expect(ctrl.pacing).toBe(false)
      expect(ctrl.view?.action).toBeUndefined()
      expect(ctrl.view?.phase).toBe('influence')

      const logKinds = ctrl.log.map((e) => e.kind)
      expect(logKinds).toContain('combat')
      expect(logKinds).toContain('referendum')
      expect(logKinds.filter((k) => k === 'action').length).toBeGreaterThanOrEqual(2)
    } finally {
      vi.useRealTimers()
    }
  })

  it('surfaces source, target, mode disciplines, announced terms, and target highlights in card_as_played windows', async () => {
    const { setLocale } = await import('../src/lib/i18n')
    const fx = buildFivePlayerChaosFixture()
    const baseView: TableView = { ...fx.view, action: null, combat: null, referendum: null }
    const viewerSeat = 2
    const targetMinion = baseView.seats[viewerSeat]!.ready[0]!
    const chosenBlackHand = baseView.seats[0]!.ready[0]!
    const inPlayCard = baseView.seats[1]!.in_play[0]!
    const HAND_CONTRACT = 100880
    const VILLEIN = 102121
    const WASH = 102151
    const LIFE_BOON = 101103

    setCardCatalog([
      { id: HAND_CONTRACT, kind: 'Library', printed_name: 'Hand Contract', types: ['Master'], url: '', text: '' },
      { id: VILLEIN, kind: 'Library', printed_name: 'Villein', types: ['Master'], url: '', text: '' },
      { id: WASH, kind: 'Library', printed_name: 'Wash', types: ['Master'], url: '', text: '' },
      { id: LIFE_BOON, kind: 'Library', printed_name: 'Life Boon', types: ['Master'], url: '', text: '' },
      { id: CARD_IDS.govern, kind: 'Library', printed_name: 'Govern the Unaligned', types: ['Action'], url: '', text: '' },
    ])

    const makeCtrl = (view: TableView, decision: Decision) =>
      ({
        view,
        decision,
        joined: { seat: viewerSeat },
        interaction: computeInteraction(decision, view, {}),
        influenceSlot: null,
        anchorRect: null,
        hovered: null,
        popover: null,
        errorBanner: null,
        over: null,
        fixtureMode: true,
        combatPressState: 'none',
        actionCards: [],
        serverCards: [],
        clearStage() {},
        closePopover() {},
        submitOption() {},
        onModePillClick() {},
        queueTransfers() {},
      }) as never

    try {
      // Hand Contract countered by Wash: target + chosen Black Hand vampire.
      const hcView: TableView = {
        ...baseView,
        active: 0,
        seats: baseView.seats.map((s) =>
          s.seat === 0
            ? { ...s, limbo: [{ id: HAND_CONTRACT, copy: 9951 }] }
            : { ...s, limbo: [] },
        ),
      }
      const hcDec: Decision = {
        decision: 101,
        seat: viewerSeat,
        undo: false,
        window: 'card_as_played',
        source: { id: HAND_CONTRACT, copy: 9951 },
        play: {
          seat: 0,
          mode: { index: 0, line: 0 },
          target: { kind: 'card', copy: targetMinion.card.copy! },
          detail: 'black_hand_vampire',
          minions: [chosenBlackHand.card.copy!],
        },
        view: hcView,
        options: [
          { index: 0, kind: 'pass' },
          { index: 1, kind: 'play', card: { id: WASH }, mode: { index: 0, line: 0 } },
        ],
      }
      const hcInter = computeInteraction(hcDec, hcView, {})
      expect(getResolvingCard(hcDec, hcView, hcInter)).toEqual({
        id: HAND_CONTRACT,
        tag: 'AS PLAYED',
        seat: 0,
      })
      expect(
        resolveLoupeSubject({
          hovered: null,
          paceFeaturedCardId: null,
          stagedHandId: null,
          decision: hcDec,
          view: hcView,
          viewerSeat,
        }),
      ).toEqual({ cardId: HAND_CONTRACT })
      expect(resolvePlayTarget(hcDec.play, hcView, viewerSeat)).toMatchObject({
        shortLabel: targetMinion.name,
        alert: true,
      })
      expect(formatPlayedTerms(hcDec.play, hcView, viewerSeat)).toEqual([
        { label: `Black Hand: ${chosenBlackHand.name}`, tone: 'target', alert: false },
      ])
      expect(getCardRim(targetMinion.card.copy, hcInter, hcView, hcDec)).toBe('target')
      expect(getCardRim(chosenBlackHand.card.copy, hcInter, hcView, hcDec)).toBe('target')
      expect(formatDecisionPrompt(hcDec, hcView, hcInter, viewerSeat)).toBe(
        `As played: Hand Contract (A → ${targetMinion.name} · Black Hand: ${chosenBlackHand.name})`,
      )
      const hcHtml = render(Tabletop, {
        props: {
          view: hcView,
          controller: makeCtrl(hcView, hcDec),
          onReturnFrontDoor() {},
        },
      }).body
      expect(hcHtml).toContain('>AS PLAYED<')
      expect(hcHtml).toContain(`A → ${targetMinion.name}`)
      expect(hcHtml).toContain('seat-alert')
      expect(hcHtml).toContain(`Black Hand: ${chosenBlackHand.name}`)

      // 2. Villein countered by Wash: target vampire + X blood term.
      const vilDec: Decision = {
        ...hcDec,
        source: { id: VILLEIN, copy: 9952 },
        play: {
          seat: 0,
          mode: { index: 0, line: 0 },
          target: { kind: 'card', copy: chosenBlackHand.card.copy! },
          x: 5,
          detail: 'blood_range',
        },
      }
      const vilInter = computeInteraction(vilDec, hcView, {})
      expect(formatPlayedTerms(vilDec.play, hcView, viewerSeat)).toEqual([
        { label: '5 blood', tone: 'alloc', alert: false },
      ])
      expect(formatDecisionPrompt(vilDec, hcView, vilInter, viewerSeat)).toBe(
        `As played: Villein (A → ${chosenBlackHand.name} · 5 blood)`,
      )
      expect(getCardRim(chosenBlackHand.card.copy, vilInter, hcView, vilDec)).toBe('target')

      // Mode disciplines + face-down uncontrolled slot target (Govern [DOM]).
      const govView: TableView = {
        ...baseView,
        seats: baseView.seats.map((s) =>
          s.seat === 0
            ? {
                ...s,
                limbo: [{ id: CARD_IDS.govern, copy: 9953 }],
                uncontrolled: [{ card: { crypt: true }, counters: 2 }],
              }
            : { ...s, limbo: [] },
        ),
      }
      const govDec: Decision = {
        ...hcDec,
        source: { id: CARD_IDS.govern, copy: 9953 },
        play: {
          seat: 0,
          actor: chosenBlackHand.card.copy!,
          mode: {
            index: 1,
            line: 1,
            disciplines: [{ discipline: 'dom', superior: true }],
          },
          slot: { seat: 0, slot: 0 },
        },
        view: govView,
      }
      const govInter = computeInteraction(govDec, govView, {})
      expect(getResolvingCard(govDec, govView, govInter)).toEqual({
        id: CARD_IDS.govern,
        tag: 'AS PLAYED',
        seat: 0,
        disciplines: [{ discipline: 'dom', superior: true }],
      })
      expect(isAsPlayedTargetSlot({ seat: 0, slot: 0 }, govDec)).toBe(true)
      expect(isAsPlayedTargetSlot({ seat: 0, slot: 1 }, govDec)).toBe(false)
      expect(formatDecisionPrompt(govDec, govView, govInter, viewerSeat)).toBe(
        `As played: Govern the Unaligned [DOM] (A → A uncontrolled #1 · By ${chosenBlackHand.name})`,
      )
      const govHtml = render(Tabletop, {
        props: {
          view: govView,
          controller: makeCtrl(govView, govDec),
          onReturnFrontDoor() {},
        },
      }).body
      expect(govHtml).toContain('resolving-disc-badge')
      expect(govHtml).toContain('A → A uncontrolled #1')
      expect(govHtml).toContain('rim-target')

      // Seat target (Life Boon + pool term) highlights SeatArea read-only.
      const seatDec: Decision = {
        ...hcDec,
        source: { id: LIFE_BOON, copy: 9954 },
        play: {
          seat: 0,
          mode: { index: 0, line: 0 },
          target: { kind: 'seat', seat: viewerSeat },
          x: 3,
          detail: 'boon_pool',
        },
      }
      const seatInter = computeInteraction(seatDec, hcView, {})
      expect(isAsPlayedTargetSeat(viewerSeat, seatDec)).toBe(true)
      expect(isAsPlayedTargetSeat(1, seatDec)).toBe(false)
      expect(formatDecisionPrompt(seatDec, hcView, seatInter, viewerSeat)).toBe(
        'As played: Life Boon (A → YOU · 3 pool)',
      )
      const seatHtml = render(Tabletop, {
        props: {
          view: hcView,
          controller: makeCtrl(hcView, seatDec),
          onReturnFrontDoor() {},
        },
      }).body
      expect(seatHtml).toContain('seat-target')
      expect(seatHtml).toContain('strip-target')
      expect(seatHtml).toContain('A → YOU')

      // Card-in-play target and nested cancel precedence (Wash over HC).
      const cardTargetDec: Decision = {
        ...hcDec,
        source: { id: WASH, copy: 9955 },
        play: {
          seat: 1,
          mode: { index: 0, line: 0 },
          target: { kind: 'card', copy: inPlayCard.card.copy! },
        },
      }
      const cardTargetInter = computeInteraction(cardTargetDec, hcView, {})
      expect(getResolvingCard(cardTargetDec, hcView, cardTargetInter)).toEqual({
        id: WASH,
        tag: 'AS PLAYED',
        seat: 1,
      })
      expect(getCardRim(inPlayCard.card.copy, cardTargetInter, hcView, cardTargetDec)).toBe(
        'target',
      )

      // All five locales render Hand Contract + Villein prompts.
      const expectedByLocale: Record<'en' | 'fr' | 'es' | 'pt-BR' | 'it', [string, string]> = {
        en: ['Black Hand:', '5 blood'],
        fr: ['Main Noire', '5 sang'],
        es: ['Mano Negra:', '5 de sangre'],
        'pt-BR': ['Mão Negra:', '5 de sangue'],
        it: ['Mano Nera:', '5 sangue'],
      }
      for (const loc of ['en', 'fr', 'es', 'pt-BR', 'it'] as const) {
        setLocale(loc, { persist: false })
        const [bhSub, bloodSub] = expectedByLocale[loc]
        expect(formatDecisionPrompt(hcDec, hcView, hcInter, viewerSeat)).toContain(bhSub)
        expect(formatDecisionPrompt(vilDec, hcView, vilInter, viewerSeat)).toContain(bloodSub)
      }
    } finally {
      setLocale('en', { persist: false })
      clearCardCatalog()
    }
  })
})

describe('unlock_abilities hand plays', () => {
  it('allows playing Regarhagan’s Hold from hand during another Methuselah’s unlock_abilities window', () => {
    const REGARHAGANS_HOLD = 101584
    const fx = buildFivePlayerChaosFixture()
    const view = structuredClone(fx.view)
    view.active = 0
    view.phase = 'unlock'
    view.seats[2]!.hand = [{ id: REGARHAGANS_HOLD }]

    const dec: Decision = {
      decision: 624,
      seat: 2,
      undo: true,
      window: 'unlock_abilities',
      view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'play', card: { id: REGARHAGANS_HOLD } },
      ],
    }

    const inter = computeInteraction(dec, view, {})
    expect(inter.usableHandIds.has(REGARHAGANS_HOLD)).toBe(true)
    expect(inter.lowImpactHandIds.has(REGARHAGANS_HOLD)).toBe(false)
    expect(inter.passOption?.index).toBe(0)
    expect(getMandatoryPromptCue(dec, view, inter, 2)).toBeNull()
    expect(clickHandCard(dec, { id: REGARHAGANS_HOLD }, 0, {}, view)).toEqual({
      kind: 'submit',
      option: dec.options[1],
    })
  })
})

describe('player clarity Pass 1: log causes, Zoom Loupe rulings, and Stage step tooltips', () => {
  it('renders hoverable card causes and rule causes on pool/blood log events while suppressing minion self-echo', () => {
    const VILLEIN = 102113
    const MARCHESA = 201655
    setCardCatalog([
      {
        id: VILLEIN,
        printed_name: 'Villein',
        kind: 'Library',
        url: 'https://static.krcg.org/card/villein.jpg',
        types: ['Master'],
        text: 'Master: trifle.',
      },
      {
        id: MARCHESA,
        printed_name: 'Marchesa Liliana',
        suffix: 'G6',
        kind: 'Crypt',
        url: 'https://static.krcg.org/card/marchesalilianag6.jpg',
        types: ['Vampire'],
        text: 'Independent: +1 bleed.',
      },
    ])

    try {
      const copies = new Map([
        [41, { cardId: MARCHESA, name: 'Marchesa Liliana (G6)', seat: 0 }],
      ])
      const entries = appendEventsToLog(
        [],
        [
          {
            kind: 'pool',
            seat: 0,
            delta: 5,
            pool: 25,
            cause: { kind: 'effect', card: { id: VILLEIN, copy: 12, crypt: false } },
          },
          {
            kind: 'pool',
            seat: 0,
            delta: 1,
            pool: 26,
            cause: { kind: 'effect', rule: 'edge' },
          },
          {
            kind: 'pool',
            seat: 1,
            delta: 6,
            pool: 20,
            cause: { kind: 'effect', rule: 'oust' },
          },
          {
            kind: 'blood',
            minion: 41,
            delta: 1,
            blood: 5,
            cause: { kind: 'effect', card: { id: MARCHESA, copy: 41, crypt: true } },
          },
          {
            kind: 'blood',
            minion: 41,
            delta: -1,
            blood: 4,
            cause: { kind: 'effect', rule: 'disease' },
          },
          {
            kind: 'blood',
            minion: 41,
            delta: -1,
            blood: 3,
            cause: { kind: 'effect', rule: 'strikes' },
          },
        ],
        { copies },
      )

      const lines = entries.map((e) =>
        e.tokens
          .map((tok) => (tok.kind === 'seat' ? tok.letter : tok.kind === 'card' ? tok.name : tok.kind === 'disc' ? `[${tok.code}]` : tok.text))
          .join(''),
      )

      expect(lines[0]).toBe('A pool +5 (25) · Villein')
      expect(entries[0]!.tokens.some((tok) => tok.kind === 'card' && tok.cardId === VILLEIN)).toBe(true)
      expect(lines[1]).toBe('A pool +1 (26) · Edge')
      expect(lines[2]).toBe('B pool +6 (20) · Oust')
      // Self-caused blood change omits redundant self-echo.
      expect(lines[3]).toBe('Marchesa Liliana (G6) +1 (5)')
      // Non-strike rule cause is attributed; strikes stays quiet.
      expect(lines[4]).toBe('Marchesa Liliana (G6) -1 (4) · Disease')
      expect(lines[5]).toBe('Marchesa Liliana (G6) -1 (3)')

      // Self-ability blood transfer merges in both MinionId orders.
      const PARTNER = 201656
      copies.set(42, { cardId: PARTNER, name: 'Partner (G6)', seat: 0 })
      const selfFirst = appendEventsToLog(
        [],
        [
          {
            kind: 'blood',
            minion: 41,
            delta: -1,
            blood: 2,
            cause: { kind: 'effect', card: { id: MARCHESA, copy: 41, crypt: true } },
          },
          {
            kind: 'blood',
            minion: 42,
            delta: 1,
            blood: 3,
            cause: { kind: 'effect', card: { id: MARCHESA, copy: 41, crypt: true } },
          },
        ],
        { copies },
      )
      const selfSecond = appendEventsToLog(
        [],
        [
          {
            kind: 'blood',
            minion: 42,
            delta: 1,
            blood: 3,
            cause: { kind: 'effect', card: { id: MARCHESA, copy: 41, crypt: true } },
          },
          {
            kind: 'blood',
            minion: 41,
            delta: -1,
            blood: 2,
            cause: { kind: 'effect', card: { id: MARCHESA, copy: 41, crypt: true } },
          },
        ],
        { copies },
      )
      const renderLine = (entriesList: typeof selfFirst) =>
        entriesList.map((e) =>
          e.tokens
            .map((tok) => (tok.kind === 'seat' ? tok.letter : tok.kind === 'card' ? tok.name : tok.kind === 'disc' ? `[${tok.code}]` : tok.text))
            .join(''),
        )
      expect(renderLine(selfFirst)).toEqual([
        'Marchesa Liliana (G6) → Partner (G6) 1 blood · Marchesa Liliana (G6)',
      ])
      expect(renderLine(selfSecond)).toEqual([
        'Marchesa Liliana (G6) → Partner (G6) 1 blood · Marchesa Liliana (G6)',
      ])
    } finally {
      clearCardCatalog()
    }
  })

  it('renders a collapsed-by-default rulings toggle in the Z Zoom Loupe only when rulings exist', () => {
    const FREAK_DRIVE = 100790
    const PLAIN = 100001
    setCardCatalog([
      {
        id: FREAK_DRIVE,
        printed_name: 'Freak Drive',
        kind: 'Library',
        url: 'https://static.krcg.org/card/freakdrive.jpg',
        types: ['Action Modifier'],
        text: 'Only usable after action resolution.',
        rulings: [
          {
            text: 'Can be played after an action is blocked at [FOR]. [LSJ 20011022]',
            references: [
              {
                text: '[LSJ 20011022]',
                label: 'LSJ 20011022',
                url: 'https://usenet.krcg.org/t/example/#m1',
              },
            ],
          },
        ],
      },
      {
        id: PLAIN,
        printed_name: 'Plain Card',
        kind: 'Library',
        url: 'https://static.krcg.org/card/plain.jpg',
        types: ['Master'],
        text: 'Master.',
      },
    ])

    try {
      const fx = buildFivePlayerChaosFixture()
      const ctrl = new GameController('http://127.0.0.1:1')
      ctrl.loadFixture({ view: fx.view, decision: fx.decision })
      ctrl.loupeZoomed = { cardId: FREAK_DRIVE }

      const withRulings = render(RightColumn, {
        props: { view: fx.view, controller: ctrl, onLeave: () => {} },
      })
      expect(withRulings.body).toContain('Official ruling (1)')
      expect(withRulings.body).toContain('aria-expanded="false"')
      expect(withRulings.body).not.toContain('loupe-zoom-rulings')

      ctrl.loupeZoomed = { cardId: PLAIN }
      const withoutRulings = render(RightColumn, {
        props: { view: fx.view, controller: ctrl, onLeave: () => {} },
      })
      expect(withoutRulings.body).not.toContain('loupe-rulings-toggle')

      ctrl.loupeZoomed = { cardId: FREAK_DRIVE, faceDown: true }
      const faceDown = render(RightColumn, {
        props: { view: fx.view, controller: ctrl, onLeave: () => {} },
      })
      expect(faceDown.body).not.toContain('loupe-rulings-toggle')
    } finally {
      clearCardCatalog()
    }
  })

  it('attaches factual rulebook timing tooltips directly to existing Stage step pills', () => {
    const combatFx = buildCombatFixture()
    const ctrl = new GameController('http://127.0.0.1:1')
    ctrl.loadFixture({ view: combatFx.view, decision: combatFx.decision })

    const combatHtml = render(StagePanel, {
      props: { view: combatFx.view, controller: ctrl },
    })
    expect(combatHtml.body).toContain('has-tip')
    expect(combatHtml.body).toContain('Acting minion declares a strike first')

    const refFx = buildReferendumFixture()
    ctrl.loadFixture({ view: refFx.view, decision: refFx.decision })
    const refHtml = render(StagePanel, {
      props: { view: refFx.view, controller: ctrl },
    })
    expect(refHtml.body).toContain('strictly more votes For than Against')
  })

  it('surfaces unplayable hand-card reasons strictly on Loupe hover while keeping hand cards quiet at rest', () => {
    const CONDITIONING = 100401
    const PENTEX = 101395
    setCardCatalog([
      {
        id: CONDITIONING,
        printed_name: 'Conditioning',
        kind: 'Library',
        url: 'https://static.krcg.org/card/conditioning.jpg',
        types: ['Action Modifier'],
        text: '[dom] +2 bleed.',
      },
      {
        id: PENTEX,
        printed_name: 'Pentex™ Subversion',
        kind: 'Library',
        url: 'https://static.krcg.org/card/pentexsubversion.jpg',
        types: ['Master'],
        text: 'Master.',
      },
    ])

    try {
      const fx = buildFivePlayerChaosFixture()
      const decision: Decision = {
        ...fx.decision!,
        options: [{ index: 0, kind: 'pass' }],
        unplayable: [
          {
            id: CONDITIONING,
            reason: 'wrong_window',
            expected: 'block_window',
          },
          {
            id: CARD_IDS.deflection,
            reason: 'hidden_by_smart_pass',
          },
          {
            id: CARD_IDS.govern,
            reason: 'barred',
            source: PENTEX,
          },
          {
            id: CARD_IDS.dreams,
            reason: 'missing_discipline',
            detail: 'DOM',
          },
        ],
      }
      const inter = computeInteraction(decision, fx.view, {})

      // Unplayable cards keep zero rim glow at rest.
      expect(getHandCardRim(CONDITIONING, 0, inter)).toBe('none')
      expect(getHandCardRim(CARD_IDS.deflection, 1, inter)).toBe('none')

      // Hovering returns muted blocked Loupe hints with engine reasons.
      expect(
        getHoverActionHint(
          { cardId: CONDITIONING, hoverSource: 'hand', handIdx: 0 },
          decision,
          fx.view,
          {},
          inter,
        ),
      ).toEqual({
        action: 'blocked',
        tone: 'muted',
        label: 'Play during block attempts',
      })
      expect(
        getHoverActionHint(
          { cardId: CARD_IDS.deflection, hoverSource: 'hand', handIdx: 1 },
          decision,
          fx.view,
          {},
          inter,
        ),
      ).toEqual({
        action: 'blocked',
        tone: 'muted',
        label: 'Hidden by Smart Pass (low impact)',
      })
      expect(
        formatUnplayableReason({
          id: CARD_IDS.govern,
          reason: 'barred',
          source: PENTEX,
        }),
      ).toBe('Barred by Pentex™ Subversion')
      expect(
        formatUnplayableReason({
          id: CARD_IDS.dreams,
          reason: 'missing_discipline',
          detail: 'DOM',
        }),
      ).toBe('Requires Dominate (SUP)')

      // RightColumn renders the muted Loupe hint strip on hover.
      const ctrl = new GameController('http://127.0.0.1:1')
      ctrl.loadFixture({ view: fx.view, decision })
      ctrl.hovered = { cardId: CONDITIONING, hoverSource: 'hand', handIdx: 0 }
      const rcHtml = render(RightColumn, {
        props: { view: fx.view, controller: ctrl, onLeave: () => {} },
      })
      expect(rcHtml.body).toContain('is-muted')
      expect(rcHtml.body).toContain('UNPLAYABLE')
      expect(rcHtml.body).toContain('Play during block attempts')

      // Specific localized conditions (Camarilla's Iron Fist in a duel, Parity
      // Shift with no richer Methuselah or missing Prince/Justicar), staged
      // minion mismatch, and in-play blocked active ability.
      const IRON_FIST = 100290
      const PARITY_SHIFT = 101362
      const BARRENS_COPY = 42
      const stagedMinionCopy = fx.view.seats[0]!.ready[0]!.card.copy!
      const richDecision: Decision = {
        ...decision,
        unplayable: [
          {
            id: IRON_FIST,
            reason: 'condition_not_met',
            condition: 'not_enough_other_methuselahs',
            n: 2,
          },
          {
            id: PARITY_SHIFT,
            reason: 'condition_not_met',
            condition: 'no_methuselah_more_pool',
          },
        ],
        unplayable_by_actor: [
          {
            minion: stagedMinionCopy,
            id: CARD_IDS.govern,
            reason: 'missing_requirement',
            condition: 'requires_title',
            detail: 'prince/justicar',
          },
        ],
        unplayable_in_play: [
          {
            copy: BARRENS_COPY,
            reason: 'barred',
            condition: 'card_locked',
          },
        ],
      }

      // Hovering Iron Fist & Parity Shift across all 5 locales.
      const expectedByLocale: Record<string, [string, string, string]> = {
        en: [
          'Needs at least 2 other Methuselahs',
          'No Methuselah has more pool than you',
          'Requires Prince / Justicar',
        ],
        fr: [
          'Requiert au moins 2 autres Mathusalems',
          "Aucun Mathusalem n'a plus de réserve que vous",
          'Requiert : Prince / Justicar',
        ],
        es: [
          'Requiere al menos otros 2 Matusalenes',
          'Ningún Matusalén tiene más reserva que tú',
          'Requiere: Príncipe / Justicar',
        ],
        it: [
          'Richiede almeno altri 2 Matusalemme',
          'Nessun Matusalemme ha più risorse di te',
          'Richiede: Principe / Conciliatore',
        ],
        'pt-BR': [
          'Requer pelo menos outros 2 Matusaléns',
          'Nenhum Matusalém tem mais recursos que você',
          'Requer: Príncipe / Justicar',
        ],
      }
      for (const [loc, [fistText, parityText, titleText]] of Object.entries(expectedByLocale)) {
        setLocale(loc as 'en' | 'fr' | 'es' | 'it' | 'pt-BR', { persist: false })
        expect(formatUnplayableReason(richDecision.unplayable![0]!)).toBe(fistText)
        expect(formatUnplayableReason(richDecision.unplayable![1]!)).toBe(parityText)
        expect(formatUnplayableReason(richDecision.unplayable_by_actor![0]!)).toBe(titleText)
      }
      setLocale('en', { persist: false })

      // Staged-minion mismatch: clicking a ready minion sets `{ cardCopy,
      // anchorCopy }`; hovering a hand card while that minion is staged
      // surfaces `unplayable_by_actor`, and globally unplayable cards fall
      // back to `decision.unplayable`.
      const minionStage = { cardCopy: stagedMinionCopy, anchorCopy: stagedMinionCopy }
      const stagedInter = computeInteraction(richDecision, fx.view, minionStage)
      expect(
        getHoverActionHint(
          { cardId: CARD_IDS.govern, hoverSource: 'hand', handIdx: 0 },
          richDecision,
          fx.view,
          minionStage,
          stagedInter,
        ),
      ).toEqual({
        action: 'blocked',
        tone: 'muted',
        label: 'Requires Prince / Justicar',
      })
      expect(
        getHoverActionHint(
          { cardId: IRON_FIST, hoverSource: 'hand', handIdx: 1 },
          richDecision,
          fx.view,
          minionStage,
          stagedInter,
        ),
      ).toEqual({
        action: 'blocked',
        tone: 'muted',
        label: 'Needs at least 2 other Methuselahs',
      })

      // In-play blocked active ability surfaces on board hover (quiet at rest).
      expect(
        getHoverActionHint(
          {
            cardId: CARD_IDS.dreams,
            hoverSource: 'board',
            inPlay: {
              card: { copy: BARRENS_COPY, id: CARD_IDS.dreams },
              controller: 0,
              locked: true,
              contested: false,
              counters: 0,
              stored: [],
            },
          },
          richDecision,
          fx.view,
          {},
          inter,
        ),
      ).toEqual({
        action: 'blocked',
        tone: 'muted',
        label: 'Card is locked',
      })

      // Singular vs plural counts and snake_case clan ids format cleanly.
      expect(
        formatUnplayableReason({
          id: CARD_IDS.dreams,
          reason: 'condition_not_met',
          condition: 'not_enough_discard_cards',
          n: 1,
        }),
      ).toBe('Needs a matching card in hand to discard')
      expect(
        formatUnplayableReason({
          id: CARD_IDS.dreams,
          reason: 'condition_not_met',
          condition: 'not_enough_discard_cards',
          n: 2,
        }),
      ).toBe('Needs 2 matching cards in hand to discard')
      expect(
        formatUnplayableReason({
          id: CARD_IDS.dreams,
          reason: 'missing_requirement',
          condition: 'requires_clan',
          detail: 'banu_haqim',
        }),
      ).toBe('Requires Banu Haqim')
    } finally {
      setLocale('en', { persist: false })
      clearCardCatalog()
    }
  })

  it('formats live stat breakdowns and attaches them to Stage pills without extra chrome', () => {
    const CONDITIONING = 100401
    const CLOAK = 100371
    const ENHANCED = 100649
    const BOW = 100991
    setCardCatalog([
      {
        id: CONDITIONING,
        printed_name: 'Conditioning',
        kind: 'Library',
        url: 'https://static.krcg.org/card/conditioning.jpg',
        types: ['Action Modifier'],
        text: '',
      },
      {
        id: CLOAK,
        printed_name: 'Cloak the Gathering',
        kind: 'Library',
        url: 'https://static.krcg.org/card/cloak.jpg',
        types: ['Action Modifier'],
        text: '',
      },
      {
        id: ENHANCED,
        printed_name: 'Enhanced Senses',
        kind: 'Library',
        url: 'https://static.krcg.org/card/enhanced.jpg',
        types: ['Reaction'],
        text: '',
      },
      {
        id: BOW,
        printed_name: 'Ivory Bow',
        kind: 'Library',
        url: 'https://static.krcg.org/card/bow.jpg',
        types: ['Equipment'],
        text: '',
      },
    ])

    try {
      expect(formatStatBreakdown([{ n: 1, kind: 'base' }], 1)).toBeNull()
      expect(
        formatStatBreakdown(
          [
            { n: 1, kind: 'base' },
            { n: 2, kind: 'card', card: CONDITIONING },
          ],
          3,
        ),
      ).toBe('1 base + 2 Conditioning = 3')
      expect(
        formatStatBreakdown(
          [
            { n: 0, kind: 'base' },
            { n: 1, kind: 'card', card: ENHANCED },
          ],
          1,
        ),
      ).toBe('1 Enhanced Senses')

      const fx = buildFivePlayerChaosFixture()
      const actorCopy = fx.view.seats[2]!.ready[0]!.card.copy!
      const blockerCopy = fx.view.seats[3]!.ready[0]!.card.copy!
      const breakdownView: TableView = {
        ...fx.view,
        action: {
          seat: 2,
          acting: actorCopy,
          kind: 'bleed',
          step: 'attempt',
          bleed: 3,
          bleed_target: 3,
          bleed_breakdown: [
            { n: 1, kind: 'base' },
            { n: 2, kind: 'card', card: CONDITIONING },
          ],
          stealth: 1,
          stealth_breakdown: [
            { n: 0, kind: 'base' },
            { n: 1, kind: 'card', card: CLOAK },
          ],
          blocker: blockerCopy,
          intercept: 1,
          intercept_breakdown: [
            { n: 0, kind: 'base' },
            { n: 1, kind: 'card', card: ENHANCED },
          ],
        },
        combat: {
          round: 1,
          range: 'long',
          minions: [actorCopy, blockerCopy],
          sides: [
            {
              minion: actorCopy,
              maneuvers: 0,
              presses: 0,
              strike: {
                kind: 'damage',
                n: 2,
                aggravated: true,
                breakdown: [
                  { n: 1, kind: 'card', card: BOW },
                  { n: 1, kind: 'modifier' },
                ],
              },
            },
            { minion: blockerCopy, maneuvers: 0, presses: 0 },
          ],
        },
      }
      const ctrl = new GameController('http://127.0.0.1:1')
      ctrl.loadFixture({ view: breakdownView, decision: fx.decision })
      const html = render(StagePanel, {
        props: { view: breakdownView, controller: ctrl },
      }).body
      expect(html).toContain('1 base + 2 Conditioning = 3')
      expect(html).toContain('1 Cloak the Gathering')
      expect(html).toContain('1 Enhanced Senses')
      expect(html).toContain('1 Ivory Bow + 1 modifiers = 2')
    } finally {
      clearCardCatalog()
    }
  })

  it('formats active effects, handles active_effects log events silently, and shows the Active Effects tab only in-game', () => {
    const SMILING_JACK = 101808
    setCardCatalog([
      {
        id: SMILING_JACK,
        printed_name: 'Smiling Jack, The Anarch',
        kind: 'Library',
        url: 'https://static.krcg.org/card/smilingjack.jpg',
        types: ['Master'],
        text: '',
      },
    ])

    try {
      const fx = buildFivePlayerChaosFixture()
      const actor = fx.view.seats[2]!.ready[0]!
      const effectsView: TableView = {
        ...fx.view,
        active_effects: [
          { kind: 'turns_reversed', scope: 'table' },
          {
            kind: 'lasting_effect',
            scope: 'table',
            card: SMILING_JACK,
            n: 3,
          },
          {
            kind: 'timed_modifier',
            scope: 'minion',
            minion: actor.card.copy!,
            n: 1,
            detail: 'bleed',
          },
          {
            kind: 'block_restriction',
            scope: 'action',
            detail: 'allies',
          },
        ],
      }

      expect(formatActiveEffect(effectsView.active_effects![0]!, effectsView, 2)).toEqual({
        scopeLabel: 'Table',
        summary: 'Turn order is reversed',
        cardId: null,
      })
      expect(formatActiveEffect(effectsView.active_effects![1]!, effectsView, 2)).toEqual({
        scopeLabel: 'Table',
        summary: 'Smiling Jack, The Anarch (3 counters)',
        cardId: SMILING_JACK,
      })
      expect(formatActiveEffect(effectsView.active_effects![2]!, effectsView, 2)).toEqual({
        scopeLabel: actor.name,
        summary: '+1 bleed',
        cardId: null,
      })
      expect(formatActiveEffect(effectsView.active_effects![3]!, effectsView, 2)).toEqual({
        scopeLabel: 'Action',
        summary: 'Allies cannot block this action',
        cardId: null,
      })

      // Log silently ignores state-sync active_effects events.
      expect(
        appendEventsToLog([], [
          { kind: 'active_effects', effects: effectsView.active_effects! },
        ]),
      ).toEqual([])

      // QuickReferenceDrawer hides Active Effects on Front Door (view == null)
      // and exposes it in-game when view is present.
      const store = createTutorialStore(null)
      store.openQuickRef()

      const frontDoorHtml = render(QuickReferenceDrawer, {
        props: { view: null, store },
      }).body
      expect(frontDoorHtml).toContain('VTES Rules')
      expect(frontDoorHtml).not.toContain('Active Effects')

      const inGameHtml = render(QuickReferenceDrawer, {
        props: { view: effectsView, viewerSeat: 2, store },
      }).body
      expect(inGameHtml).toContain('Active Effects (4)')
    } finally {
      clearCardCatalog()
    }
  })
})

describe('own-torpor rescue affordance', () => {
  it('supports own 0-blood torpor rescue via both ready-first and torpor-first paths while honoring quiet optionality', () => {
    const fx = buildFivePlayerChaosFixture()
    const view: TableView = structuredClone(fx.view)
    view.active = 2
    view.phase = 'minion'
    view.action = undefined
    view.combat = undefined
    view.referendum = undefined

    const selfSeat = view.seats[2]!
    const oppSeat = view.seats[1]!
    const readyA = selfSeat.ready[0]!
    const readyB = selfSeat.ready[1]!
    const readyACopy = readyA.card.copy!
    const readyBCopy = readyB.card.copy!
    const ownTorpor = {
      ...selfSeat.torpor[0]!,
      blood: 0,
      locked: false,
    }
    const ownTorporCopy = ownTorpor.card.copy!
    selfSeat.torpor = [ownTorpor]

    const oppTorpor = {
      ...(oppSeat.torpor[0] ?? oppSeat.ready[0]!),
      card: { ...(oppSeat.torpor[0] ?? oppSeat.ready[0]!).card, copy: 9910 },
      blood: 0,
      locked: false,
    }
    const oppTorporCopy = oppTorpor.card.copy!
    oppSeat.torpor = [oppTorpor]

    const dec: Decision = {
      ...fx.decision!,
      seat: 2,
      window: 'minion_phase',
      purpose: undefined,
      source: undefined,
      options: [
        { index: 0, kind: 'pass' },
        {
          index: 1,
          kind: 'take_action',
          actor: readyACopy,
          action: 'bleed',
          target: { kind: 'seat', seat: 3 },
        },
        {
          index: 2,
          kind: 'take_action',
          actor: readyACopy,
          action: 'hunt',
        },
        {
          index: 3,
          kind: 'take_action',
          actor: readyACopy,
          action: 'rescue',
          target: { kind: 'card', copy: ownTorporCopy },
        },
        {
          index: 4,
          kind: 'take_action',
          actor: readyACopy,
          action: 'diablerie',
          target: { kind: 'card', copy: ownTorporCopy },
        },
        {
          index: 5,
          kind: 'take_action',
          actor: readyBCopy,
          action: 'bleed',
          target: { kind: 'seat', seat: 3 },
        },
        {
          index: 6,
          kind: 'take_action',
          actor: readyBCopy,
          action: 'rescue',
          target: { kind: 'card', copy: ownTorporCopy },
        },
        {
          index: 7,
          kind: 'take_action',
          actor: readyBCopy,
          action: 'diablerie',
          target: { kind: 'card', copy: ownTorporCopy },
        },
        {
          index: 8,
          kind: 'take_action',
          actor: readyACopy,
          action: 'rescue',
          target: { kind: 'card', copy: oppTorporCopy },
        },
        // Hand cards targeting own torpor must never trigger from board clicks.
        {
          index: 9,
          kind: 'play',
          card: { id: CARD_IDS.govern },
          actor: readyACopy,
          target: { kind: 'card', copy: ownTorporCopy },
        },
      ],
    }

    // Quiet optionality: own rescuable torpor gets a quiet rim + hover hint,
    // opponent torpor stays quiet, and Stage stays silent (no nagging banner).
    const rest = computeInteraction(dec, view, {})
    expect(rest.usableCopies.has(ownTorporCopy)).toBe(true)
    expect(rest.usableCopies.has(oppTorporCopy)).toBe(false)
    expect(getCardRim(ownTorporCopy, rest, view, dec)).toBe('usable')
    expect(getCardRim(oppTorporCopy, rest, view, dec)).toBe('none')
    expect(formatDecisionPrompt(dec, view, rest, 2)).toBeNull()
    expect(
      getHoverActionHint(
        { cardId: ownTorpor.card.id ?? null, minion: ownTorpor, hoverSource: 'board' },
        dec,
        view,
        {},
        rest,
      ),
    ).toEqual({
      action: 'stage',
      label: 'Rescue from Torpor / Diablerie',
      tone: 'usable',
    })
    expect(
      getHoverActionHint(
        { cardId: oppTorpor.card.id ?? null, minion: oppTorpor, hoverSource: 'board' },
        dec,
        view,
        {},
        rest,
      ),
    ).toBeNull()

    // Ready-first (multi-target A): Rescue pill narrows to torpor targets,
    // and direct click on own torpid vampire also works.
    const stageA = clickBoardCopy(dec, readyACopy, {}, rest, view)
    expect(stageA.kind).toBe('stage')
    if (stageA.kind !== 'stage') return
    const interA = computeInteraction(dec, view, stageA.stage)
    expect(interA.step).toBe('mode')
    expect(interA.modePills.map((p) => p.label)).toEqual([
      'Bleed',
      'Hunt',
      'Rescue from Torpor',
    ])
    expect(interA.candidateCopies.has(ownTorporCopy)).toBe(true)
    expect(interA.candidateCopies.has(oppTorporCopy)).toBe(true)
    expect(getCardRim(ownTorporCopy, interA, view, dec)).toBe('candidate')

    const rescuePillMulti = interA.modePills.find((p) => p.label === 'Rescue from Torpor')!
    expect(rescuePillMulti.directOption).toBeUndefined()
    expect(rescuePillMulti.optionCount).toBe(2)
    const narrowedTarget = selectModePill(dec, rescuePillMulti, stageA.stage, interA.renderedCopies)
    expect(narrowedTarget.kind).toBe('stage')
    if (narrowedTarget.kind !== 'stage') return
    const interRescueTargets = computeInteraction(dec, view, narrowedTarget.stage)
    expect(interRescueTargets.step).toBe('target')
    expect([...interRescueTargets.candidateCopies].sort((a, b) => a - b)).toEqual(
      [ownTorporCopy, oppTorporCopy].sort((a, b) => a - b),
    )
    const pickedOwnTarget = clickBoardCopy(
      dec,
      ownTorporCopy,
      narrowedTarget.stage,
      interRescueTargets,
      view,
    )
    expect(pickedOwnTarget).toEqual({ kind: 'submit', option: dec.options[3] })

    // Direct target click from ready-first opens Rescue / Diablerie on own.
    const directClickOwn = clickBoardCopy(dec, ownTorporCopy, stageA.stage, interA, view)
    expect(directClickOwn.kind).toBe('stage')
    if (directClickOwn.kind !== 'stage') return
    const interDirectOwn = computeInteraction(dec, view, directClickOwn.stage)
    expect(interDirectOwn.step).toBe('mode')
    expect(interDirectOwn.modePills.map((p) => p.label)).toEqual([
      'Rescue from Torpor',
      'Diablerie',
    ])
    const submitFromDirect = selectModePill(
      dec,
      interDirectOwn.modePills[0]!,
      directClickOwn.stage,
      interDirectOwn.renderedCopies,
    )
    expect(submitFromDirect).toEqual({ kind: 'submit', option: dec.options[3] })

    // Ready-first (single rescue target on B): Rescue pill submits directly.
    const stageB = clickBoardCopy(dec, readyBCopy, {}, rest, view)
    expect(stageB.kind).toBe('stage')
    if (stageB.kind !== 'stage') return
    const interB = computeInteraction(dec, view, stageB.stage)
    expect(interB.modePills.map((p) => p.label)).toEqual(['Bleed', 'Rescue from Torpor'])
    const rescuePillSingle = interB.modePills.find((p) => p.label === 'Rescue from Torpor')!
    expect(rescuePillSingle.directOption).toEqual(dec.options[6])
    expect(
      selectModePill(dec, rescuePillSingle, stageB.stage, interB.renderedCopies),
    ).toEqual({ kind: 'submit', option: dec.options[6] })

    // Torpor-first (2 rescuers + diablerie): clicking own 0-blood vampire
    // disambiguates Rescue vs Diablerie first, then picks rescuer.
    const stageTorpor = clickBoardCopy(dec, ownTorporCopy, {}, rest, view)
    expect(stageTorpor.kind).toBe('stage')
    if (stageTorpor.kind !== 'stage') return
    const interTorpor = computeInteraction(dec, view, stageTorpor.stage)
    expect(interTorpor.stagedCopy).toBe(ownTorporCopy)
    expect(getCardRim(ownTorporCopy, interTorpor, view, dec)).toBe('staged')
    expect(interTorpor.step).toBe('mode')
    expect(interTorpor.modePills.map((p) => p.label)).toEqual([
      'Rescue from Torpor',
      'Diablerie',
    ])
    // Clicking staged torpid vampire again cancels staging cleanly.
    expect(clickBoardCopy(dec, ownTorporCopy, stageTorpor.stage, interTorpor, view)).toEqual({
      kind: 'stage',
      stage: {},
    })

    const torporRescuePill = interTorpor.modePills[0]!
    const pickActorStage = selectModePill(
      dec,
      torporRescuePill,
      stageTorpor.stage,
      interTorpor.renderedCopies,
    )
    expect(pickActorStage.kind).toBe('stage')
    if (pickActorStage.kind !== 'stage') return
    const interPickActor = computeInteraction(dec, view, pickActorStage.stage)
    expect(interPickActor.step).toBe('actor')
    expect([...interPickActor.candidateCopies].sort((a, b) => a - b)).toEqual(
      [readyACopy, readyBCopy].sort((a, b) => a - b),
    )
    expect(
      getHoverActionHint(
        { cardId: readyA.card.id ?? null, minion: readyA, hoverSource: 'board' },
        dec,
        view,
        pickActorStage.stage,
        interPickActor,
      ),
    ).toEqual({ action: 'submit', label: 'Rescue from Torpor', tone: 'candidate' })
    expect(
      clickBoardCopy(dec, readyACopy, pickActorStage.stage, interPickActor, view),
    ).toEqual({ kind: 'submit', option: dec.options[3] })

    // Mixed blood: A rescues+diablerizes, B (1 blood) only diablerizes.
    // Torpor-first Rescue pill submits A's rescue without offering B.
    const mixedDec: Decision = {
      ...dec,
      options: dec.options.filter((o) => o.index !== 6 && o.index !== 8 && o.index !== 9),
    }
    const mixedRest = computeInteraction(mixedDec, view, {})
    const mixedTorpor = clickBoardCopy(mixedDec, ownTorporCopy, {}, mixedRest, view)
    expect(mixedTorpor.kind).toBe('stage')
    if (mixedTorpor.kind !== 'stage') return
    const mixedInter = computeInteraction(mixedDec, view, mixedTorpor.stage)
    expect(mixedInter.step).toBe('mode')
    const mixedRescuePill = mixedInter.modePills.find((p) => p.label === 'Rescue from Torpor')!
    expect(mixedRescuePill.directOption).toEqual(dec.options[3])
    expect(
      selectModePill(mixedDec, mixedRescuePill, mixedTorpor.stage, mixedInter.renderedCopies),
    ).toEqual({ kind: 'submit', option: dec.options[3] })

    // Rescue-only: 2 rescuers go to actor choice; 1 rescuer submits directly.
    const rescueOnlyTwoDec: Decision = {
      ...dec,
      options: [dec.options[0]!, dec.options[1]!, dec.options[3]!, dec.options[6]!],
    }
    const roTwoRest = computeInteraction(rescueOnlyTwoDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: ownTorpor.card.id ?? null, minion: ownTorpor, hoverSource: 'board' },
        rescueOnlyTwoDec,
        view,
        {},
        roTwoRest,
      ),
    ).toEqual({
      action: 'stage',
      label: 'Rescue from Torpor → choose minion',
      tone: 'usable',
    })
    const roTwoStage = clickBoardCopy(rescueOnlyTwoDec, ownTorporCopy, {}, roTwoRest, view)
    expect(roTwoStage.kind).toBe('stage')
    if (roTwoStage.kind !== 'stage') return
    const roTwoInter = computeInteraction(rescueOnlyTwoDec, view, roTwoStage.stage)
    expect(roTwoInter.step).toBe('actor')
    expect(
      clickBoardCopy(rescueOnlyTwoDec, readyBCopy, roTwoStage.stage, roTwoInter, view),
    ).toEqual({ kind: 'submit', option: dec.options[6] })

    const rescueOnlyOneDec: Decision = {
      ...dec,
      options: [dec.options[0]!, dec.options[1]!, dec.options[3]!],
    }
    const roOneRest = computeInteraction(rescueOnlyOneDec, view, {})
    expect(
      getHoverActionHint(
        { cardId: ownTorpor.card.id ?? null, minion: ownTorpor, hoverSource: 'board' },
        rescueOnlyOneDec,
        view,
        {},
        roOneRest,
      ),
    ).toEqual({
      action: 'submit',
      label: 'Rescue from Torpor',
      tone: 'usable',
    })
    expect(clickBoardCopy(rescueOnlyOneDec, ownTorporCopy, {}, roOneRest, view)).toEqual({
      kind: 'submit',
      option: dec.options[3],
    })

    // 2-blood own torpid vampire with leave_torpor keeps 1-click self-leave.
    const leaveTorporDec: Decision = {
      ...dec,
      options: [
        dec.options[0]!,
        dec.options[1]!,
        dec.options[3]!,
        { index: 10, kind: 'take_action', actor: ownTorporCopy, action: 'leave_torpor' },
      ],
    }
    const leaveRest = computeInteraction(leaveTorporDec, view, {})
    expect(clickBoardCopy(leaveTorporDec, ownTorporCopy, {}, leaveRest, view)).toEqual({
      kind: 'submit',
      option: leaveTorporDec.options[3],
    })
  })
})

describe('own-permanent pure-burn muting', () => {
  it('mutes viewer-controlled pure burn_card permanents and stages confirmation while keeping beneficial and opponent burns bright', () => {
    const { view: baseView } = buildFivePlayerChaosFixture()
    const viewerSeat = baseView.viewer!
    const oppSeat = baseView.seats.find((s) => s.seat !== viewerSeat)!.seat
    const selfSeat = baseView.seats.find((s) => s.seat === viewerSeat)!
    const readyA = selfSeat.ready[0]!
    const readyB = selfSeat.ready[1]!
    const readyACopy = readyA.card.copy!
    const readyBCopy = readyB.card.copy!

    const ownAnif = {
      card: { id: 102124, name: 'Wasserschloss Anif, Austria', copy: 9101 },
      controller: viewerSeat,
      locked: false,
      counters: 0,
      contested: false,
    }
    const ownPath = {
      card: { id: 101384, name: 'Path of Paradox, The', copy: 9102 },
      controller: viewerSeat,
      locked: false,
      counters: 0,
      contested: false,
    }
    const ownWiderView = {
      card: { id: 102162, name: 'Wider View', copy: 9103 },
      controller: viewerSeat,
      locked: false,
      counters: 0,
      contested: false,
    }
    const oppCreeping = {
      card: { id: 100446, name: 'Creeping Sabotage', copy: 9104 },
      controller: oppSeat,
      locked: false,
      counters: 0,
      contested: false,
    }
    const pentexOnOwn = {
      card: { id: 101406, name: 'Pentex(TM) Subversion', copy: 9105 },
      controller: oppSeat,
      locked: false,
      counters: 0,
      contested: false,
    }
    const ownFrozenObject = {
      card: { id: 100799, name: 'Frozen Object', copy: 9106 },
      controller: viewerSeat,
      locked: false,
      counters: 0,
      contested: false,
    }
    const ownMajorBoon = {
      card: { id: 101149, name: 'Major Boon', copy: 9107 },
      controller: viewerSeat,
      locked: false,
      counters: 0,
      contested: false,
    }

    const view: TableView = {
      ...baseView,
      seats: baseView.seats.map((s) => {
        if (s.seat === viewerSeat) {
          return {
            ...s,
            ready: s.ready.map((m, i) =>
              i === 0 ? { ...m, cards: [...m.cards, pentexOnOwn] } : m,
            ),
            in_play: [
              ...s.in_play,
              ownAnif,
              ownPath,
              ownWiderView,
              ownFrozenObject,
              ownMajorBoon,
            ],
          }
        }
        if (s.seat === oppSeat) {
          return { ...s, in_play: [...s.in_play, oppCreeping] }
        }
        return s
      }),
    }

    const burnOwnAnifOpt = {
      index: 1,
      kind: 'use_ability' as const,
      card: ownAnif.card,
      actor: readyACopy,
      abilities: 3,
      effects: [
        { kind: 'action' as const, action: 'burn_card' as const },
        { kind: 'burn' as const, on: 'card' as const, copy: ownAnif.card.copy },
      ],
    }
    const burnOwnPathOpt = {
      index: 2,
      kind: 'use_ability' as const,
      card: ownPath.card,
      actor: readyACopy,
      abilities: 1,
      effects: [
        { kind: 'action' as const, action: 'burn_card' as const },
        { kind: 'burn' as const, on: 'card' as const, copy: ownPath.card.copy },
        { kind: 'damage' as const, n: 1, on: 'acting' as const },
      ],
    }
    const burnOwnWiderViewOpt = {
      index: 3,
      kind: 'use_ability' as const,
      card: ownWiderView.card,
      abilities: 2,
      effects: [
        { kind: 'transfers' as const, n: -4, cost: true },
        { kind: 'burn' as const, on: 'card' as const, copy: ownWiderView.card.copy },
        { kind: 'pool' as const, n: 2 },
      ],
    }
    const burnOppCreepingOpt = {
      index: 4,
      kind: 'use_ability' as const,
      card: oppCreeping.card,
      actor: readyACopy,
      abilities: 1,
      effects: [
        { kind: 'action' as const, action: 'burn_card' as const },
        { kind: 'burn' as const, on: 'card' as const, copy: oppCreeping.card.copy },
      ],
    }
    const burnPentexOpt = {
      index: 5,
      kind: 'use_ability' as const,
      card: pentexOnOwn.card,
      actor: readyBCopy,
      abilities: 1,
      effects: [
        { kind: 'action' as const, action: 'burn_card' as const },
        { kind: 'burn' as const, on: 'card' as const, copy: pentexOnOwn.card.copy },
      ],
    }
    const frozenObjectOpt = {
      index: 6,
      kind: 'use_ability' as const,
      card: ownFrozenObject.card,
      abilities: 1,
      effects: [
        { kind: 'burn' as const, on: 'card' as const, copy: ownFrozenObject.card.copy },
        { kind: 'damage' as const, n: 2, on: 'acting' as const },
      ],
    }
    const majorBoonOpt = {
      index: 7,
      kind: 'use_ability' as const,
      card: ownMajorBoon.card,
      abilities: 1,
      effects: [
        { kind: 'burn' as const, on: 'card' as const, copy: ownMajorBoon.card.copy },
      ],
    }

    const dec: Decision = {
      decision: 120,
      seat: viewerSeat,
      window: 'minion_phase',
      prompt: 'Choose an action',
      undo: false,
      view,
      options: [
        { index: 0, kind: 'pass' },
        burnOwnAnifOpt,
        burnOwnPathOpt,
        burnOwnWiderViewOpt,
        burnOppCreepingOpt,
        burnPentexOpt,
        frozenObjectOpt,
        majorBoonOpt,
      ],
    }

    const rest = computeInteraction(dec, view, {})

    // Own pure burn_card self-burns get muted --rim-low-impact; beneficial
    // self-burns (including non-burn_card Frozen Object and unmapped-effect
    // Major Boon) and opponent/hostile attachment burns stay bright usable.
    expect(getCardRim(ownAnif.card.copy, rest, view, dec)).toBe('low-impact')
    expect(getCardRim(ownPath.card.copy, rest, view, dec)).toBe('low-impact')
    expect(getCardRim(ownWiderView.card.copy, rest, view, dec)).toBe('usable')
    expect(getCardRim(ownFrozenObject.card.copy, rest, view, dec)).toBe('usable')
    expect(getCardRim(ownMajorBoon.card.copy, rest, view, dec)).toBe('usable')
    expect(getCardRim(oppCreeping.card.copy, rest, view, dec)).toBe('usable')
    expect(getCardRim(pentexOnOwn.card.copy, rest, view, dec)).toBe('usable')

    // Own pure self-burn stages a confirmation pill instead of 1-click
    // auto-submitting; confirming the pill submits the legal move.
    const anifClick = clickBoardCopy(dec, ownAnif.card.copy, {}, rest, view)
    expect(anifClick.kind).toBe('stage')
    if (anifClick.kind !== 'stage') throw new Error('expected stage')
    const anifStaged = computeInteraction(dec, view, anifClick.stage)
    expect(anifStaged.step).toBe('mode')
    expect(anifStaged.modePills).toHaveLength(1)
    expect(
      selectModePill(dec, anifStaged.modePills[0]!, anifClick.stage, anifStaged.renderedCopies),
    ).toEqual({ kind: 'submit', option: burnOwnAnifOpt })

    // Hover hint on own pure self-burn reflects low-impact staging, not
    // 1-click submit.
    expect(
      getHoverActionHint(
        { cardId: ownAnif.card.id, inPlay: ownAnif, hoverSource: 'board' },
        dec,
        view,
        {},
        rest,
      ),
    ).toMatchObject({ action: 'stage', tone: 'low-impact' })

    // Beneficial own burn (Wider View), opponent permanent (Creeping Sabotage),
    // and hostile attachment on own minion (Pentex) stay 1-click usable.
    expect(clickBoardCopy(dec, ownWiderView.card.copy, {}, rest, view)).toEqual({
      kind: 'submit',
      option: burnOwnWiderViewOpt,
    })
    expect(clickBoardCopy(dec, ownFrozenObject.card.copy, {}, rest, view)).toEqual({
      kind: 'submit',
      option: frozenObjectOpt,
    })
    expect(clickBoardCopy(dec, ownMajorBoon.card.copy, {}, rest, view)).toEqual({
      kind: 'submit',
      option: majorBoonOpt,
    })
    expect(clickBoardCopy(dec, oppCreeping.card.copy, {}, rest, view)).toEqual({
      kind: 'submit',
      option: burnOppCreepingOpt,
    })
    expect(clickBoardCopy(dec, pentexOnOwn.card.copy, {}, rest, view)).toEqual({
      kind: 'submit',
      option: burnPentexOpt,
    })

    // With 2 ready minions able to burn own Anif, clicking picks actor then
    // stages confirmation before submitting.
    const burnOwnAnifByB = { ...burnOwnAnifOpt, index: 6, actor: readyBCopy }
    const multiActorDec: Decision = {
      ...dec,
      options: [{ index: 0, kind: 'pass' }, burnOwnAnifOpt, burnOwnAnifByB],
    }
    const multiRest = computeInteraction(multiActorDec, view, {})
    expect(getCardRim(ownAnif.card.copy, multiRest, view, multiActorDec)).toBe('low-impact')
    const pickActor = clickBoardCopy(multiActorDec, ownAnif.card.copy, {}, multiRest, view)
    expect(pickActor.kind).toBe('stage')
    if (pickActor.kind !== 'stage') throw new Error('expected actor stage')
    const actorInter = computeInteraction(multiActorDec, view, pickActor.stage)
    expect(actorInter.step).toBe('actor')
    const afterActor = clickBoardCopy(
      multiActorDec,
      readyBCopy,
      pickActor.stage,
      actorInter,
      view,
    )
    expect(afterActor.kind).toBe('stage')
    if (afterActor.kind !== 'stage') throw new Error('expected confirm stage')
    const confirmInter = computeInteraction(multiActorDec, view, afterActor.stage)
    expect(confirmInter.step).toBe('mode')
    expect(
      selectModePill(
        multiActorDec,
        confirmInter.modePills[0]!,
        afterActor.stage,
        confirmInter.renderedCopies,
      ),
    ).toEqual({ kind: 'submit', option: burnOwnAnifByB })

    // If the same own permanent also offers a beneficial ability in the same
    // window, it keeps its bright usable rim.
    const anifGoodOpt = {
      index: 7,
      kind: 'use_ability' as const,
      card: ownAnif.card,
      abilities: 3,
      effects: [{ kind: 'counters' as const, n: 1, on: 'card' as const, copy: ownAnif.card.copy }],
    }
    const mixedDec: Decision = {
      ...dec,
      options: [{ index: 0, kind: 'pass' }, burnOwnAnifOpt, anifGoodOpt],
    }
    const mixedRest = computeInteraction(mixedDec, view, {})
    expect(getCardRim(ownAnif.card.copy, mixedRest, view, mixedDec)).toBe('usable')
  })
})

describe('solo undo after game-over', () => {
  it('shows the Undo button on GameOverOverlay across all locales only when undoable and live', () => {
    const fx = buildFivePlayerChaosFixture()
    const overView: TableView = { ...structuredClone(fx.view), phase: 'over' }
    const undoableOver: OverMessage = {
      type: 'over',
      seq: 50,
      vp_halves: [0, 2, 0, 0, 0],
      winner: null,
      reason: { type: 'humans_ousted' },
      undo: true,
      decision: 42,
      view: overView,
    }

    const expectedUndoLabel: Record<'en' | 'fr' | 'es' | 'pt-BR' | 'it', string> = {
      en: 'Undo',
      fr: 'Annuler',
      es: 'Deshacer',
      'pt-BR': 'Desfazer',
      it: 'Annulla',
    }

    try {
      for (const loc of ['en', 'fr', 'es', 'pt-BR', 'it'] as const) {
        setLocale(loc, { persist: false })
        const html = render(GameOverOverlay, {
          props: {
            over: undoableOver,
            selfSeat: 2,
            onReturnFrontDoor() {},
            onReport() {},
            onUndo() {},
          },
        }).body
        expect(html).toContain(expectedUndoLabel[loc])
      }

      setLocale('en', { persist: false })
      // Hidden when undo is false/omitted (multi-human, abandoned, etc.).
      const noUndoHtml = render(GameOverOverlay, {
        props: {
          over: { ...undoableOver, undo: false, decision: undefined },
          selfSeat: 2,
          onReturnFrontDoor() {},
          onReport() {},
          onUndo() {},
        },
      }).body
      expect(noUndoHtml).not.toContain('>Undo<')

      // Hidden when onUndo is not provided (e.g. closed socket).
      const noHandlerHtml = render(GameOverOverlay, {
        props: {
          over: undoableOver,
          selfSeat: 2,
          onReturnFrontDoor() {},
          onReport() {},
        },
      }).body
      expect(noHandlerHtml).not.toContain('>Undo<')

      // Hidden when table is paused (`idle_timeout` + `onResume`).
      const pausedHtml = render(GameOverOverlay, {
        props: {
          over: { ...undoableOver, reason: { type: 'idle_timeout' } },
          selfSeat: 2,
          onReturnFrontDoor() {},
          onReport() {},
          onUndo() {},
          onResume() {},
        },
      }).body
      expect(pausedHtml).toContain('Resume Table')
      expect(pausedHtml).not.toContain('>Undo<')
    } finally {
      setLocale('en', { persist: false })
    }
  })

  it('tracks canUndoOver, sends undo(over.decision), clears over, and restores on recoverable error', () => {
    const fx = buildFivePlayerChaosFixture()
    const overView: TableView = { ...structuredClone(fx.view), phase: 'over' }
    const undoCalls: number[] = []
    const listeners = new Map<string, Set<(payload: unknown) => void>>()
    const stubSession = {
      state: 'open' as 'open' | 'closed',
      decision: null as DecisionMessage | null,
      over: null as OverMessage | null,
      view: fx.view as TableView | null,
      on(event: string, fn: (payload: unknown) => void) {
        let set = listeners.get(event)
        if (!set) {
          set = new Set()
          listeners.set(event, set)
        }
        set.add(fn)
        return () => set?.delete(fn)
      },
      emit(event: string, payload: unknown) {
        for (const fn of listeners.get(event) ?? []) fn(payload)
      },
      undo(decision: number) {
        undoCalls.push(decision)
        return 1
      },
      close() {},
    }

    const ctrl = new GameController('http://127.0.0.1:0')
    ctrl.attachSession(stubSession as unknown as ZvtesSession)
    const joined: JoinedMessage = {
      type: 'joined',
      seq: 1,
      protocol: '3.23.0',
      engine: 'test',
      game: 'g1',
      seat: 2,
      seats: [],
      spectator: false,
      settings: { prompt_mode: 'smart', views: 'steps', text: true },
      view: fx.view,
    }
    stubSession.emit('joined', joined)

    const overMsg: OverMessage = {
      type: 'over',
      seq: 10,
      vp_halves: [0, 2, 0, 0, 0],
      winner: null,
      reason: { type: 'humans_ousted' },
      undo: true,
      decision: 42,
      view: overView,
    }
    stubSession.over = overMsg
    stubSession.emit('over', overMsg)

    expect(ctrl.over).toEqual(overMsg)
    expect(ctrl.canUndoOver).toBe(true)
    expect(ctrl.canUndo).toBe(true)

    // Both Tabletop (overlay) and RightColumn (footer) enable Undo while live.
    const tabletopHtml = render(Tabletop, {
      props: { view: overView, controller: ctrl, onReturnFrontDoor() {} },
    }).body
    expect(tabletopHtml).toContain('gameover-card')
    expect(tabletopHtml).toContain('Undo')
    const railHtml = render(RightColumn, {
      props: { view: overView, controller: ctrl, onLeave() {} },
    }).body
    expect(railHtml).toMatch(/class="undo-btn[^"]*"[^>]*>/)
    expect(railHtml).not.toMatch(/class="undo-btn[^"]*"[^>]*disabled/)

    // Clicking Undo sends `session.undo(42)` and clears `ctrl.over`.
    ctrl.undo()
    expect(undoCalls).toEqual([42])
    expect(ctrl.over).toBeNull()

    // On recoverable error, `protocol_error` restores `over`.
    stubSession.over = overMsg
    stubSession.emit('protocol_error', {
      type: 'error',
      seq: 11,
      error: 'over',
      reply_to: 1,
    })
    expect(ctrl.over).toEqual(overMsg)

    // Receiving an `undone` event clears `over` even if not cleared locally.
    stubSession.over = null
    stubSession.emit('events', {
      type: 'events',
      seq: 12,
      events: [{ kind: 'undone', seat: 2, to: 40 }],
    } satisfies EventsMessage)
    expect(ctrl.over).toBeNull()

    // Once closed, `canUndoOver` becomes false and the overlay hides Undo.
    stubSession.over = overMsg
    stubSession.emit('over', overMsg)
    expect(ctrl.canUndoOver).toBe(true)
    stubSession.state = 'closed'
    stubSession.emit('close', {})
    expect(ctrl.canUndoOver).toBe(false)
    expect(ctrl.canUndo).toBe(false)

    ctrl.disconnect()
  })
})

describe('minion attachment shingle overflow', () => {
  it('keeps the newest minion attachments visible in MinionStack and SeatArea out-of-play strips while collapsing older ones into +N', () => {
    expect(partitionVisibleAttachments([], 3)).toEqual({ visible: [], hidden: [] })
    expect(partitionVisibleAttachments(['a', 'b', 'c'], 3)).toEqual({
      visible: ['a', 'b', 'c'],
      hidden: [],
    })
    expect(partitionVisibleAttachments(['a', 'b', 'c', 'd'], 3)).toEqual({
      visible: ['b', 'c', 'd'],
      hidden: ['a'],
    })
    expect(partitionVisibleAttachments(['a', 'b', 'c', 'd', 'e'], 2)).toEqual({
      visible: ['d', 'e'],
      hidden: ['a', 'b', 'c'],
    })
    expect(partitionVisibleAttachments(['a', 'b', 'c'], 1)).toEqual({
      visible: ['c'],
      hidden: ['a', 'b'],
    })
    expect(partitionVisibleAttachments(['a', 'b'], 0)).toEqual({
      visible: [],
      hidden: ['a', 'b'],
    })

    const fx = buildFivePlayerChaosFixture()
    const baseMinion = fx.view.seats[2]!.ready[0]!
    const villein = { card: { id: CARD_IDS.villein, copy: 9601 }, controller: 2, locked: false, counters: 0 }
    const bloodDoll = { card: { id: CARD_IDS.bloodDoll, copy: 9602 }, controller: 2, locked: false, counters: 0 }
    const vessel = { card: { id: CARD_IDS.vessel, copy: 9603 }, controller: 2, locked: false, counters: 1 }
    const magnum = { card: { id: CARD_IDS.magnum, copy: 9604 }, controller: 2, locked: false, counters: 0 }
    const ravenSpy = { card: { id: CARD_IDS.ravenSpy, copy: 9605 }, controller: 2, locked: false, counters: 1 }

    const renderStack = (
      cards: typeof baseMinion.cards,
      rimForCopy: (copy: number | null | undefined) => 'none' | 'low-impact' | 'usable' | 'staged' | 'candidate' | 'target' = () => 'none',
    ) =>
      render(MinionStack, {
        props: {
          minion: { ...baseMinion, cards },
          cardWidth: 100,
          rim: 'none' as const,
          rimForCopy,
          isActing: false,
          isBlocker: false,
          inCombat: false,
          onMinionClick: () => {},
          onAttachmentClick: () => {},
          onMoreAttachmentsClick: () => {},
          onHoverMinion: () => {},
          onHoverAttachment: () => {},
        },
      }).body

    // 3 attachments: all visible, no overflow badge.
    const html3 = renderStack([villein, bloodDoll, vessel])
    expect(html3).toContain(cardDisplayName(CARD_IDS.villein))
    expect(html3).toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(html3).toContain(cardDisplayName(CARD_IDS.vessel))
    expect(html3).not.toContain('att-overflow-badge')

    // 4th attachment (.44 Magnum): newest 3 stay visible, oldest in +1.
    const html4 = renderStack([villein, bloodDoll, vessel, magnum])
    expect(html4).not.toContain(cardDisplayName(CARD_IDS.villein))
    expect(html4).toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(html4).toContain(cardDisplayName(CARD_IDS.vessel))
    expect(html4).toContain(cardDisplayName(CARD_IDS.magnum))
    expect(html4).toContain('att-overflow-badge')
    expect(html4).toContain('+1')
    const bloodDollIdx = html4.indexOf(cardDisplayName(CARD_IDS.bloodDoll))
    const vesselIdx = html4.indexOf(cardDisplayName(CARD_IDS.vessel))
    const magnumIdx = html4.indexOf(cardDisplayName(CARD_IDS.magnum))
    expect(bloodDollIdx).toBeGreaterThan(-1)
    expect(vesselIdx).toBeGreaterThan(bloodDollIdx)
    expect(magnumIdx).toBeGreaterThan(vesselIdx)
    expect(html4).toMatch(
      new RegExp(`style="left: 20px; top: 0px; z-index: 1;"[\\s\\S]*?#${CARD_IDS.bloodDoll}`),
    )
    expect(html4).toMatch(
      new RegExp(`style="left: 20px; top: 14px; z-index: 2;"[\\s\\S]*?#${CARD_IDS.vessel}`),
    )
    expect(html4).toMatch(
      new RegExp(`style="left: 20px; top: 28px; z-index: 3;"[\\s\\S]*?#${CARD_IDS.magnum}`),
    )

    // 5th attachment (Raven Spy): oldest 2 in +2, newest 3 visible.
    const html5 = renderStack(
      [villein, bloodDoll, vessel, magnum, ravenSpy],
      (c) => (c === ravenSpy.card.copy ? 'usable' : 'none'),
    )
    expect(html5).not.toContain(cardDisplayName(CARD_IDS.villein))
    expect(html5).not.toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(html5).toContain(cardDisplayName(CARD_IDS.vessel))
    expect(html5).toContain(cardDisplayName(CARD_IDS.magnum))
    expect(html5).toContain(cardDisplayName(CARD_IDS.ravenSpy))
    expect(html5).toContain('+2')
    expect(html5).not.toMatch(/att-overflow-badge[^"]*\brim-usable\b/)

    // Hidden oldest attachment with an active rim highlights the +N badge.
    const htmlHiddenRim = renderStack(
      [villein, bloodDoll, vessel, magnum, ravenSpy],
      (c) => (c === villein.card.copy ? 'target' : c === bloodDoll.card.copy ? 'candidate' : 'none'),
    )
    expect(getHiddenAttachmentRim([villein, bloodDoll], (c) => (c === villein.card.copy ? 'target' : 'candidate'))).toBe('candidate')
    expect(htmlHiddenRim).toMatch(/att-overflow-badge[^"]*\brim-candidate\b/)

    // ZonePopover still exposes every attachment, including collapsed ones.
    const view = structuredClone(fx.view)
    const selfSeat = view.seats[2]!
    selfSeat.ready[0]!.cards = [villein, bloodDoll, vessel, magnum, ravenSpy]
    const ctrl = new GameController('http://127.0.0.1:0', null)
    ctrl.loadFixture({ view, decision: null, log: [] })
    ctrl.openPopover(2, 'attachments', selfSeat.ready[0]!.card.copy!)
    const popHtml = render(ZonePopover, {
      props: { popover: ctrl.popover!, view, controller: ctrl },
    }).body
    expect(popHtml).toContain(cardDisplayName(CARD_IDS.villein))
    expect(popHtml).toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(popHtml).toContain(cardDisplayName(CARD_IDS.ravenSpy))

    // Self torpor (via MinionStack) keeps newest 3 visible and oldest in +1.
    selfSeat.torpor = [
      {
        ...selfSeat.torpor[0]!,
        cards: [villein, bloodDoll, vessel, magnum],
      },
    ]
    const selfTorporHtml = render(SeatArea, {
      props: {
        seat: selfSeat,
        lane: 'bottom',
        isSelf: true,
        isActive: true,
        cardWidth: 92,
        seatLayout: {
          seat: selfSeat.seat,
          flexWeight: 1,
          minWidth: 0,
          shinglePermanents: false,
          permanentStacks: [],
          minionRows: 1,
        },
        controller: ctrl,
      },
    }).body
    const torporSection = selfTorporHtml.slice(selfTorporHtml.indexOf('self-out-tray'))
    expect(torporSection).not.toContain(cardDisplayName(CARD_IDS.villein))
    expect(torporSection).toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(torporSection).toContain(cardDisplayName(CARD_IDS.vessel))
    expect(torporSection).toContain(cardDisplayName(CARD_IDS.magnum))
    expect(torporSection).toContain('+1')

    // Opponent torpor/incap: newest 2 in normal, newest 1 in tight,
    // surfacing hidden oldest-attachment rims on `.out-att-more`.
    const oppSeat = view.seats[1]!
    const oppTorpAtts = [
      { card: { id: CARD_IDS.villein, copy: 9701 }, controller: 1, locked: false, counters: 0 },
      { card: { id: CARD_IDS.heart, copy: 9702 }, controller: 1, locked: false, counters: 0 },
      { card: { id: CARD_IDS.magnum, copy: 9703 }, controller: 1, locked: false, counters: 0 },
    ]
    const oppIncAtts = [
      { card: { id: CARD_IDS.bloodDoll, copy: 9704 }, controller: 1, locked: false, counters: 0 },
      { card: { id: CARD_IDS.vessel, copy: 9705 }, controller: 1, locked: false, counters: 0 },
      { card: { id: CARD_IDS.ravenSpy, copy: 9706 }, controller: 1, locked: false, counters: 1 },
    ]
    oppSeat.torpor = [{ ...oppSeat.ready[0]!, card: { ...oppSeat.ready[0]!.card, copy: 9710 }, cards: oppTorpAtts }]
    oppSeat.incapacitated = [{ ...oppSeat.ready[1]!, card: { ...oppSeat.ready[1]!.card, copy: 9711 }, cards: oppIncAtts }]

    const rimDec: Decision = {
      decision: 777,
      seat: 2,
      undo: true,
      window: 'minion_phase',
      view,
      options: [
        { index: 0, kind: 'pass' },
        { index: 1, kind: 'use_ability', card: oppTorpAtts[0]!.card, ability: 0 },
        { index: 2, kind: 'use_ability', card: oppIncAtts[0]!.card, ability: 0 },
      ],
    }
    ctrl.loadFixture({ view, decision: rimDec, log: [] })

    const oppNormalHtml = render(SeatArea, {
      props: {
        seat: oppSeat,
        lane: 'top',
        isSelf: false,
        isActive: false,
        cardWidth: 72,
        seatLayout: {
          seat: oppSeat.seat,
          flexWeight: 1,
          minWidth: 0,
          shinglePermanents: false,
          permanentStacks: [],
          minionRows: 1,
          outStrip: buildOutStripStyle('normal', 72),
        },
        controller: ctrl,
      },
    }).body
    expect(oppNormalHtml).not.toContain(cardDisplayName(CARD_IDS.villein))
    expect(oppNormalHtml).toContain(cardDisplayName(CARD_IDS.heart))
    expect(oppNormalHtml).toContain(cardDisplayName(CARD_IDS.magnum))
    expect(oppNormalHtml).not.toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(oppNormalHtml).toContain(cardDisplayName(CARD_IDS.vessel))
    expect(oppNormalHtml).toContain(cardDisplayName(CARD_IDS.ravenSpy))
    expect(oppNormalHtml.match(/out-att-more[^"]*\brim-usable\b/g)).toHaveLength(2)

    const oppTightHtml = render(SeatArea, {
      props: {
        seat: oppSeat,
        lane: 'top',
        isSelf: false,
        isActive: false,
        cardWidth: 72,
        seatLayout: {
          seat: oppSeat.seat,
          flexWeight: 1,
          minWidth: 0,
          shinglePermanents: false,
          permanentStacks: [],
          minionRows: 1,
          outStrip: buildOutStripStyle('tight', 72),
        },
        controller: ctrl,
      },
    }).body
    expect(oppTightHtml).not.toContain(cardDisplayName(CARD_IDS.villein))
    expect(oppTightHtml).not.toContain(cardDisplayName(CARD_IDS.heart))
    expect(oppTightHtml).toContain(cardDisplayName(CARD_IDS.magnum))
    expect(oppTightHtml).not.toContain(cardDisplayName(CARD_IDS.bloodDoll))
    expect(oppTightHtml).not.toContain(cardDisplayName(CARD_IDS.vessel))
    expect(oppTightHtml).toContain(cardDisplayName(CARD_IDS.ravenSpy))
    expect(oppTightHtml.match(/>\+2</g)).toHaveLength(2)

    const stackCss = readFileSync(
      new URL('../src/components/cards/MinionStack.svelte', import.meta.url).pathname,
      'utf8',
    )
    const overflowBadgeRule = stackCss.match(/\.att-overflow-badge\s*\{[^}]*\}/s)?.[0] ?? ''
    expect(overflowBadgeRule).not.toContain('box-shadow:')
    const appCss = readFileSync(
      new URL('../src/styles/app.css', import.meta.url).pathname,
      'utf8',
    )
    expect(appCss).toMatch(/\.rim-target\s*\{[^}]*box-shadow:/s)
    ctrl.disconnect()
  })
})
