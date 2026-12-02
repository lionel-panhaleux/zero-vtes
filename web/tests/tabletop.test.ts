import { describe, expect, it } from 'vitest'
import { detectDeckProvider } from '../src/lib/game/decks'
import {
  buildFivePlayerChaosFixture,
  CARD_IDS,
} from '../src/lib/fixtures/stress'
import {
  classifyCompactOption,
  clickBoardCopy,
  clickHandCard,
  clickUncontrolledSlot,
  computeInteraction,
  dropCardOnCopy,
  formatCombatWindow,
  formatReferendumTerms,
  getBoardCardChoices,
  getCombatDirectChoices,
  getInfluenceSlotActions,
  modeSignature,
  selectModePill,
  slotKey,
  stripRedundantNames,
  updateActionCards,
} from '../src/lib/game/interaction'
import { computeBoardLayout, groupPermanents, HAND_DOCK_TOP_PAD } from '../src/lib/game/layout'
import {
  appendEventsToLog,
  formatEventsToLog,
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

    // Compact blood <-> pool labels match Influence color tones.
    expect(
      classifyCompactOption('Move 1 blood from Fanchon to your pool (Vessel)', {
        index: 1,
        kind: 'use_ability',
        card: { id: CARD_IDS.vessel, copy: 300 },
      }),
    ).toEqual({ label: 'Blood → Pool', tone: 'to-pool' })
    expect(
      classifyCompactOption('Move 1 blood from your pool to Fanchon (Vessel)', {
        index: 2,
        kind: 'use_ability',
        card: { id: CARD_IDS.vessel, copy: 300 },
      }),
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
      stripRedundantNames('Use Kasim Bayar: +1 stealth', ['Kasim Bayar']),
    ).toBe('+1 stealth')
    expect(
      stripRedundantNames('Bleed with Kasim Bayar', ['Kasim Bayar']),
    ).toBe('Bleed')
    expect(
      stripRedundantNames(
        "Use Kasim Bayar's Resist Earth's Grasp: press",
        ['Kasim Bayar'],
      ),
    ).toBe("Resist Earth's Grasp: press")
    expect(
      stripRedundantNames(
        'Use Dreams of the Sphinx with Kasim Bayar: +1 stealth',
        ['Dreams of the Sphinx', 'Kasim Bayar'],
      ),
    ).toBe('+1 stealth')
    expect(
      stripRedundantNames(
        "Use Kasim Bayar's Resist Earth's Grasp: press",
        ["Resist Earth's Grasp", 'Kasim Bayar'],
      ),
    ).toBe('Press')
    expect(
      stripRedundantNames('Use The Coven on Kasim Bayar', ['The Coven']),
    ).toBe('Kasim Bayar')
    expect(
      stripRedundantNames('Burn 1 blood from Kasim Bayar', ['Kasim Bayar']),
    ).toBe('Burn 1 blood from Kasim Bayar')
    expect(
      classifyCompactOption('Use Dreams of the Sphinx', {
        index: 9,
        kind: 'use_ability',
        card: { id: CARD_IDS.dreams, copy: otherCopy },
      }).label,
    ).toBe('Use Dreams of the Sphinx')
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
          text: 'Use a maneuver to long range',
        },
        { index: 2, kind: 'use_press' as const, text: 'Use a press' },
      ],
    }
    const inter = computeInteraction(combatDec, combatView, {})
    const direct = getCombatDirectChoices(combatDec, combatView, inter)
    expect(direct.map((o) => o.index)).toEqual([1, 2])
    expect(
      classifyCompactOption(direct[0]!.text!, direct[0]!).label,
    ).toBe('Maneuver → Long')
    expect(
      classifyCompactOption(direct[1]!.text!, direct[1]!).label,
    ).toBe('Press')
    expect(getBoardCardChoices(combatDec, combatView, inter)).toEqual([])
  })

  it('formats referendum terms and labels Edge, Card, and Pool votes', () => {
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
            { to: { kind: 'seat', seat: 2 }, points: 2 },
            { to: { kind: 'seat', seat: 3 }, points: 2 },
          ],
          seats: [2],
          cards: [fanchon.card.copy!],
          clan: 'banu_haqim',
        },
      },
      fx.view,
      2,
    )
    expect(refTerms).toEqual([
      { label: 'YOU: 2', alert: true },
      { label: 'Seat D: 2', alert: false },
      { label: 'YOU', alert: true },
      { label: fanchon.name, alert: true },
      { label: 'Banu Haqim', alert: false },
    ])

    expect(
      classifyCompactOption('Burn the Edge: 1 vote in favor', {
        index: 1,
        kind: 'cast_edge',
        favor: true,
      }).label,
    ).toBe('Edge: For')
    expect(
      classifyCompactOption('Cast 1 vote against', {
        index: 2,
        kind: 'cast_card_vote',
        favor: false,
      }).label,
    ).toBe('Card: Against')
    expect(
      classifyCompactOption('Burn 1 pool for 2 votes in favor', {
        index: 3,
        kind: 'cast_card_vote',
        favor: true,
        effects: [{ kind: 'pool', n: -1, cost: true }],
      }).label,
    ).toBe('1 Pool → For')
  })

  it('preserves set_x text, host attachment fallback, and action cards', () => {
    const fx = buildFivePlayerChaosFixture()
    const equipped = fx.view.seats
      .flatMap((s) => s.ready)
      .find((m) => m.cards.length >= 2)!
    const hostCopy = equipped.card.copy!
    const att1 = equipped.cards[0]!.card.copy!
    const att2 = equipped.cards[1]!.card.copy!

    expect(
      classifyCompactOption(
        'Burn 1 card(s) at random from your hand and 0 pool',
        { index: 1, kind: 'set_x', amount: 1 },
      ).label,
    ).toBe('Burn 1 card(s) at random from your hand and 0 pool')
    expect(
      classifyCompactOption('', { index: 2, kind: 'set_x', amount: 2 }).label,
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
      options: [
        { index: 0, kind: 'burn_pool' as const, text: 'Burn 1 pool' },
        { index: 1, kind: 'pass' as const, text: 'Burn Spectral Servitor' },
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
})
