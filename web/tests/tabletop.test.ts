import { describe, expect, it } from 'vitest'
import { detectDeckProvider } from '../src/lib/game/decks'
import {
  buildFivePlayerChaosFixture,
  CARD_IDS,
} from '../src/lib/fixtures/stress'
import {
  clickBoardCopy,
  clickHandCard,
  clickUncontrolledSlot,
  computeInteraction,
  dropCardOnCopy,
  formatAllocationSummary,
  formatCombatWindow,
  formatCompactOption,
  formatDecisionPrompt,
  formatReferendumTerms,
  getBoardCardChoices,
  getCardRim,
  getCombatDirectChoices,
  getInfluenceSlotActions,
  getMandatoryPromptCue,
  getResolvingCard,
  modeSignature,
  resolveActionLabel,
  resolveActionTarget,
  resolveReferendumCardId,
  selectModePill,
  slotKey,
  updateActionCards,
  updateCombatPressState,
} from '../src/lib/game/interaction'
import { computeBoardLayout, groupPermanents, HAND_DOCK_TOP_PAD } from '../src/lib/game/layout'
import {
  appendEventsToLog,
  type CopyDirectory,
  formatEventsToLog,
  indexTableViewCopies,
  paceDelayForEvents,
  tokenizeTextWithDiscs,
} from '../src/lib/game/log'
import { computeTableSeating, seatLetter } from '../src/lib/game/seating'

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

  it('keeps hand plays card-first, formats compact Vessel pills, and keeps mode signatures distinct', () => {
    const fx = buildFivePlayerChaosFixture()
    const dec = fx.decision!
    const fanchonCopy = fx.view.seats[2]!.ready[0]!.card.copy!
    const initial = computeInteraction(dec, fx.view, {})

    // Clicking Fanchon stages board actions only, never hand plays.
    const staged = clickBoardCopy(dec, fanchonCopy, {}, initial)
    expect(staged.kind).toBe('stage')
    if (staged.kind !== 'stage') return
    const afterMinion = computeInteraction(dec, fx.view, staged.stage)
    expect(afterMinion.step).toBe('mode')
    expect(afterMinion.modePills.map((p) => p.label)).toEqual(['Bleed', 'Hunt'])

    // Freak Drive window: hand card glows, clicking minion is a no-op.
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
    expect(freakInter.usableCopies.has(fanchonCopy)).toBe(false)
    expect(clickBoardCopy(freakDec, fanchonCopy, {}, freakInter).kind).toBe('noop')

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

  it('routes options referencing unrendered copies and torpor attachments to globalOptions and tracks hasStage on uncontrolled slots', () => {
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
        { index: 4, kind: 'withdraw' as const, slot: { seat: 2, slot: 0 } },
      ],
    }

    const h0 = computeInteraction(dec, fx.view, {})
    expect(h0.globalOptions.map((o) => o.index)).toEqual([1, 2])
    expect(h0.usableCopies.has(torporAttCopy)).toBe(false)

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

  it('paces opponent plays (~240-250ms), quick opponent beats (~85ms), and keeps self plays at 0ms', () => {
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
    ).toBe(250)
    expect(
      paceDelayForEvents(
        [{ kind: 'decided', decision: 2, window: 'influence_transfers', seat: 1, choice: { index: 2, kind: 'transfer', slot: { seat: 1, slot: 0 } } }],
        2,
      ),
    ).toBe(85)
  })

  it('collects direct influence slot actions and binds draw_crypt/draw_library/edge_pool to the table', () => {
    const fx = buildFivePlayerChaosFixture()
    const dec = {
      ...fx.decision!,
      options: [
        { index: 0, kind: 'pass' as const },
        { index: 1, kind: 'transfer' as const, slot: { seat: 2, slot: 0 } },
        { index: 2, kind: 'withdraw' as const, slot: { seat: 2, slot: 0 } },
        { index: 3, kind: 'influence_out' as const, slot: { seat: 2, slot: 0 } },
        { index: 4, kind: 'draw_crypt' as const },
        { index: 5, kind: 'draw_library' as const },
      ],
    }
    const actions = getInfluenceSlotActions(dec, { seat: 2, slot: 0 })
    expect(actions?.transfer?.index).toBe(1)
    expect(actions?.withdraw?.index).toBe(2)
    expect(actions?.influenceOut?.index).toBe(3)
    const inter = computeInteraction(dec, fx.view, {})
    expect(inter.globalOptions).toHaveLength(0)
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
    ).toBe('Edge: For')
    expect(
      formatCompactOption(
        {
          index: 2,
          kind: 'cast_card_vote',
          favor: false,
        },
        fx.view,
      ).label,
    ).toBe('Card: Against')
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

    const singleAttDec = {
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
    expect(click1.kind).toBe('submit')
    if (click1.kind === 'submit') expect(click1.option.index).toBe(1)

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
})
