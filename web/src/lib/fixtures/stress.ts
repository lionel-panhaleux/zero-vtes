import type {
  Card,
  Decision,
  InPlayView,
  MinionView,
  SeatView,
  TableView,
} from '@krcg/zvtes-client'
import type { LogEntry } from '../game/log'

export const CARD_IDS = {
  // Library
  govern: 100845,
  deflection: 100518,
  dreams: 100588,
  embrace: 100633,
  ashur: 100106,
  vessel: 102113,
  villein: 102121,
  krc: 101056,
  parityShift: 101353,
  magnum: 100001,
  ivoryBow: 101014,
  kevlarVest: 101040,
  heart: 100903,
  carlton: 100298,
  ravenSpy: 101550,
  taste: 101945,
  majesty: 101144,
  grapple: 100959,
  signpost: 101993,
  freakDrive: 100788,
  abandoning: 100005,
  sniperRifle: 101816,
  bowl: 100243,
  sportBike: 101856,
  bloodDoll: 100199,
  giantsBlood: 100824,
  infoHighway: 100984,
  zillahs: 102207,
  reactWithConviction: 101557,
  rejuvenate: 101592,
  absimiliardsArmy: 100011,
  // Crypt
  arika: 200135,
  stanislava: 201312,
  lutz: 200890,
  nergal: 201048,
  cybele: 200305,
  enkidu: 200424,
  anson: 200107,
  anna: 200102,
  theoBell: 201362,
  fanchon: 200999,
  nakhthorheb: 201033,
  tupdog: 201393,
  anarchConvert: 200076,
  gwenBrand: 200553,
  valkyrie: 201423,
  countGermaine: 200292,
  aaradhya: 201733,
} as const

export type StressFixtureId = '5p-chaos' | 'combat' | 'referendum' | 'voltron' | 'card-gallery'

export interface StressFixtureData {
  id: StressFixtureId
  label: string
  view: TableView
  decision: Decision | null
  log: LogEntry[]
}

let copySeq = 100
function nextCopy(): number {
  return ++copySeq
}

function makeCard(id: number, crypt = false, nth?: number): Card {
  return { copy: nextCopy(), id, crypt, ...(nth ? { nth } : {}) }
}

function makeInPlay(id: number, opts: Partial<InPlayView> = {}): InPlayView {
  return {
    card: makeCard(id, false),
    controller: opts.controller ?? 0,
    counters: opts.counters ?? 0,
    locked: opts.locked ?? false,
    contested: opts.contested ?? false,
    ...(opts.vandal != null ? { vandal: opts.vandal } : {}),
    stored: opts.stored ?? [],
  }
}

function makeMinion(
  id: number,
  name: string,
  blood: number,
  capacity: number,
  opts: Partial<MinionView> = {},
): MinionView {
  return {
    blood,
    capacity,
    card: makeCard(id, id >= 200000),
    cards: opts.cards ?? [],
    contested: opts.contested ?? false,
    kind: opts.kind ?? 'vampire',
    locked: opts.locked ?? false,
    markers: opts.markers ?? [],
    name,
    sect: opts.sect ?? null,
    title: opts.title ?? null,
    traits: opts.traits ?? [],
  }
}

function makeEmptySeat(seat: number, name: string, pool: number, n: number): SeatView {
  return {
    seat,
    name,
    pool,
    vp_halves: 0,
    ousted: false,
    edge: false,
    prey: (seat + 1) % n,
    predator: (seat - 1 + n) % n,
    hand: Array.from({ length: 7 }, () => ({})),
    library: Array.from({ length: 58 }, () => ({})),
    crypt: Array.from({ length: 8 }, () => ({ crypt: true })),
    ash_heap: [makeCard(CARD_IDS.deflection), makeCard(CARD_IDS.govern), makeCard(CARD_IDS.villein)],
    removed: [],
    limbo: [],
    in_play: [],
    uncontrolled: [
      { card: { crypt: true }, counters: 3 },
      { card: { crypt: true }, counters: 1 },
    ],
    ready: [],
    torpor: [],
  }
}

export function buildFivePlayerChaosFixture(): StressFixtureData {
  copySeq = 100
  const seats: SeatView[] = [
    makeEmptySeat(0, 'A · Ventrue', 18, 5),
    makeEmptySeat(1, 'B · Gangrel', 14, 5),
    makeEmptySeat(2, 'You (C)', 22, 5),
    makeEmptySeat(3, 'D · Malkavian', 11, 5),
    makeEmptySeat(4, 'E · Swarm', 9, 5),
  ]

  const voltronAttachments: InPlayView[] = [
    makeInPlay(CARD_IDS.magnum),
    makeInPlay(CARD_IDS.ivoryBow),
    makeInPlay(CARD_IDS.kevlarVest),
    makeInPlay(CARD_IDS.heart),
    makeInPlay(CARD_IDS.bowl),
    makeInPlay(CARD_IDS.sportBike),
    makeInPlay(CARD_IDS.ravenSpy, { counters: 1 }),
    makeInPlay(CARD_IDS.sniperRifle),
    makeInPlay(CARD_IDS.bloodDoll, { counters: 2 }),
    makeInPlay(CARD_IDS.vessel, { counters: 1 }),
  ]
  seats[0]!.ready = [
    makeMinion(CARD_IDS.arika, 'Arika', 11, 11, {
      cards: voltronAttachments,
      title: { id: 'inner_circle', of: 'Ventrue' },
    }),
    makeMinion(CARD_IDS.anson, 'Anson', 6, 8, { locked: true, title: { id: 'prince', of: 'Seattle' } }),
    makeMinion(CARD_IDS.carlton, 'Carlton Van Wyk', 3, 0, { kind: 'ally' }),
    makeMinion(CARD_IDS.gwenBrand, 'Gwen Brand', 3, 3),
  ]
  seats[0]!.in_play = [
    makeInPlay(CARD_IDS.dreams, { counters: 2 }),
    makeInPlay(CARD_IDS.infoHighway),
    makeInPlay(CARD_IDS.giantsBlood),
  ]

  seats[1]!.ready = [
    makeMinion(CARD_IDS.stanislava, 'Stanislava', 9, 11, { title: { id: 'inner_circle', of: 'Gangrel' } }),
    makeMinion(CARD_IDS.enkidu, 'Enkidu, The Noah', 8, 11, { locked: true, traits: ['red_list'] }),
    makeMinion(CARD_IDS.valkyrie, 'Valkyrie', 4, 4),
    makeMinion(CARD_IDS.tupdog, 'Tupdog', 1, 1, { locked: true }),
  ]
  seats[1]!.in_play = [
    makeInPlay(CARD_IDS.dreams, { counters: 1 }),
    makeInPlay(CARD_IDS.dreams, { counters: 2 }),
    makeInPlay(CARD_IDS.bloodDoll),
    makeInPlay(CARD_IDS.bloodDoll),
    makeInPlay(CARD_IDS.bloodDoll),
    makeInPlay(CARD_IDS.vessel),
    makeInPlay(CARD_IDS.vessel),
    makeInPlay(CARD_IDS.ashur),
    makeInPlay(CARD_IDS.ashur),
    makeInPlay(CARD_IDS.infoHighway),
    makeInPlay(CARD_IDS.zillahs),
    makeInPlay(CARD_IDS.giantsBlood),
  ]

  const selfFanchon = makeMinion(CARD_IDS.fanchon, 'Mistress Fanchon', 10, 11, {
    title: { id: 'inner_circle', of: 'Tremere' },
  })
  const selfTheo = makeMinion(CARD_IDS.theoBell, 'Theo Bell', 5, 7, { locked: true })
  const selfNergal = makeMinion(CARD_IDS.nergal, 'Nergal', 9, 10, { traits: ['infernal'] })
  const selfAnna = makeMinion(CARD_IDS.anna, 'Anna "Dictatrix11" Suljic', 4, 6, { kind: 'imbued' })
  seats[2]!.ready = [selfFanchon, selfTheo, selfNergal, selfAnna]
  seats[2]!.torpor = [makeMinion(CARD_IDS.countGermaine, 'Count Germaine', 0, 8)]
  seats[2]!.uncontrolled = [
    { card: makeCard(CARD_IDS.cybele, true), counters: 4 },
    { card: makeCard(CARD_IDS.nakhthorheb, true), counters: 2 },
  ]
  seats[2]!.in_play = [
    makeInPlay(CARD_IDS.dreams, { counters: 3 }),
    makeInPlay(CARD_IDS.ashur),
    makeInPlay(CARD_IDS.ashur),
    makeInPlay(CARD_IDS.vessel),
  ]
  seats[2]!.hand = [
    makeCard(CARD_IDS.govern),
    makeCard(CARD_IDS.deflection),
    makeCard(CARD_IDS.dreams),
    makeCard(CARD_IDS.majesty),
    makeCard(CARD_IDS.taste),
    makeCard(CARD_IDS.freakDrive),
    makeCard(CARD_IDS.embrace),
  ]
  seats[2]!.vp_halves = 2

  seats[3]!.edge = true
  seats[3]!.ready = [
    makeMinion(CARD_IDS.lutz, 'Lutz von Hohenzollern', 8, 11, { title: { id: 'inner_circle', of: 'Malkavian' } }),
    makeMinion(CARD_IDS.nakhthorheb, 'Nakhthorheb', 7, 10, { locked: true }),
    makeMinion(CARD_IDS.cybele, 'Cybele', 8, 10),
    makeMinion(CARD_IDS.anarchConvert, 'Anarch Convert', 1, 1),
  ]
  seats[3]!.in_play = [
    makeInPlay(CARD_IDS.infoHighway),
    makeInPlay(CARD_IDS.bloodDoll),
  ]

  seats[4]!.ready = Array.from({ length: 6 }, (_, i) =>
    makeMinion(CARD_IDS.embrace, 'The Embrace', 1, 1, {
      kind: 'created',
      locked: i % 2 === 1,
      card: { copy: nextCopy(), id: CARD_IDS.embrace, crypt: false, numbered: i + 1 },
    }),
  )
  seats[4]!.in_play = [makeInPlay(CARD_IDS.ashur), makeInPlay(CARD_IDS.ashur)]

  const view: TableView = {
    turn: 9,
    active: 2,
    phase: 'minion',
    decision: 142,
    viewer: 2,
    seats,
    action: null,
    combat: null,
    referendum: null,
  }

  const decision: Decision = {
    decision: 142,
    seat: 2,
    window: 'minion_phase',
    undo: true,
    view,
    options: [
      { index: 0, kind: 'pass', text: 'End minion phase' },
      {
        index: 1,
        kind: 'play',
        card: { id: CARD_IDS.govern },
        actor: selfFanchon.card.copy!,
        mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
        target: { kind: 'seat', seat: 3 },
        text: 'Govern the Unaligned [dom]: Fanchon bleeds Seat D (+2 bleed)',
      },
      {
        index: 2,
        kind: 'play',
        card: { id: CARD_IDS.govern },
        actor: selfFanchon.card.copy!,
        mode: { index: 1, line: 1, disciplines: [{ discipline: 'dom', superior: true }] },
        text: 'Govern the Unaligned [DOM]: Fanchon adds 3 blood to younger uncontrolled',
      },
      {
        index: 3,
        kind: 'play',
        card: { id: CARD_IDS.govern },
        actor: selfNergal.card.copy!,
        mode: { index: 0, line: 0, disciplines: [{ discipline: 'dom', superior: false }] },
        target: { kind: 'seat', seat: 3 },
        text: 'Govern the Unaligned [dom]: Nergal bleeds Seat D (+2 bleed)',
      },
      {
        index: 4,
        kind: 'take_action',
        actor: selfFanchon.card.copy!,
        action: 'bleed',
        target: { kind: 'seat', seat: 3 },
        text: 'Mistress Fanchon bleeds Seat D',
      },
      {
        index: 5,
        kind: 'take_action',
        actor: selfFanchon.card.copy!,
        action: 'hunt',
        text: 'Mistress Fanchon hunts',
      },
      {
        index: 6,
        kind: 'play',
        card: { id: CARD_IDS.embrace },
        actor: selfFanchon.card.copy!,
        text: 'Mistress Fanchon plays The Embrace',
      },
    ],
  }

  const log: LogEntry[] = [
    { id: 1, kind: 'turn', tokens: [{ kind: 'text', text: 'Turn 9 · ' }, { kind: 'seat', seat: 2, letter: 'C' }] },
    { id: 2, kind: 'phase', tokens: [{ kind: 'text', text: 'MASTER PHASE' }] },
    {
      id: 3,
      kind: 'action',
      tokens: [
        { kind: 'seat', seat: 2, letter: 'C' },
        { kind: 'text', text: ' plays ' },
        { kind: 'card', cardId: CARD_IDS.dreams, name: 'Dreams of the Sphinx' },
      ],
    },
    { id: 4, kind: 'phase', tokens: [{ kind: 'text', text: 'MINION PHASE' }] },
    {
      id: 5,
      kind: 'action',
      tokens: [
        { kind: 'seat', seat: 0, letter: 'A' },
        { kind: 'text', text: ' played ' },
        { kind: 'card', cardId: CARD_IDS.govern, name: 'Govern the Unaligned' },
        { kind: 'text', text: ' ' },
        { kind: 'disc', code: 'dom', superior: true },
      ],
    },
  ]

  return { id: '5p-chaos', label: '5p · 22 Minions · Swarm · Voltron · 12 Masters', view, decision, log }
}

export function buildCombatFixture(): StressFixtureData {
  const base = buildFivePlayerChaosFixture()
  const selfMinion = base.view.seats[2]!.ready[0]!
  const blocker = base.view.seats[3]!.ready[0]!
  const view: TableView = {
    ...base.view,
    action: {
      acting: selfMinion.card.copy!,
      seat: 2,
      kind: 'bleed',
      bleed: 3,
      bleed_target: 3,
      stealth: 1,
      blocker: blocker.card.copy!,
      intercept: 2,
      step: 'blocked',
      card: { id: CARD_IDS.govern },
    },
    combat: {
      minions: [selfMinion.card.copy!, blocker.card.copy!],
      round: 2,
      range: 'close',
      sides: [
        { minion: selfMinion.card.copy!, maneuvers: 1, presses: 0, strike: null },
        {
          minion: blocker.card.copy!,
          maneuvers: 0,
          presses: 1,
          strike: { kind: 'hand', n: 2, aggravated: false },
        },
      ],
    },
  }

  const decision: Decision = {
    decision: 155,
    seat: 2,
    window: 'combat_strike',
    undo: true,
    view,
    prompt: 'Choose strike for Mistress Fanchon (Close range)',
    options: [
      { index: 0, kind: 'hand_strike', actor: selfMinion.card.copy!, text: 'Hand strike (1 damage)' },
      {
        index: 1,
        kind: 'play',
        card: { id: CARD_IDS.majesty },
        actor: selfMinion.card.copy!,
        mode: { index: 0, line: 0, disciplines: [{ discipline: 'pre', superior: false }] },
        text: 'Majesty [pre]: Strike: combat ends',
      },
      {
        index: 2,
        kind: 'play',
        card: { id: CARD_IDS.majesty },
        actor: selfMinion.card.copy!,
        mode: { index: 1, line: 1, disciplines: [{ discipline: 'pre', superior: true }] },
        text: 'Majesty [PRE]: Strike: combat ends, unlock (+1 blood)',
      },
    ],
  }

  return {
    id: 'combat',
    label: 'Active Combat Duel (R2 Close)',
    view,
    decision,
    log: [
      ...base.log,
      { id: 10, kind: 'combat', tokens: [{ kind: 'text', text: 'Combat begins · R2 (close)' }] },
    ],
  }
}

export function buildReferendumFixture(): StressFixtureData {
  const base = buildFivePlayerChaosFixture()
  const callerMinion = base.view.seats[2]!.ready[0]!
  const view: TableView = {
    ...base.view,
    action: {
      acting: callerMinion.card.copy!,
      seat: 2,
      kind: 'political',
      stealth: 2,
      step: 'declined',
      card: { id: CARD_IDS.krc },
    },
    referendum: {
      caller: 2,
      calling: callerMinion.card.copy!,
      card: CARD_IDS.krc,
      step: 'polling',
      terms: { seats: [3, 4], allocated: [{ to: { kind: 'seat', seat: 3 }, points: 2 }, { to: { kind: 'seat', seat: 4 }, points: 2 }] },
      votes_for: 7,
      votes_against: 5,
      votes: [
        { seat: 0, source: 'vampire', favor: false, n: 4 },
        { seat: 1, source: 'vampire', favor: false, n: 1 },
        { seat: 2, source: 'vampire', favor: true, n: 4 },
        { seat: 4, source: 'vampire', favor: true, n: 3 },
      ],
    },
  }

  const decision: Decision = {
    decision: 168,
    seat: 2,
    window: 'referendum_polling',
    undo: true,
    view,
    votes: { favor: 5, against: 5 },
    prompt: 'Referendum polling: Kine Resources Contested',
    options: [
      { index: 0, kind: 'pass', text: 'Pass polling' },
      { index: 1, kind: 'cast_votes', minion: callerMinion.card.copy!, favor: true, text: 'Fanchon: 4 votes FOR' },
      { index: 2, kind: 'cast_votes', minion: callerMinion.card.copy!, favor: false, text: 'Fanchon: 4 votes AGAINST' },
    ],
  }

  return {
    id: 'referendum',
    label: '5-Way Referendum Polling (KRC)',
    view,
    decision,
    log: [
      ...base.log,
      {
        id: 11,
        kind: 'referendum',
        tokens: [
          { kind: 'seat', seat: 2, letter: 'C' },
          { kind: 'text', text: ' calls ' },
          { kind: 'card', cardId: CARD_IDS.krc, name: 'Kine Resources Contested' },
        ],
      },
    ],
  }
}

export function buildVoltronFixture(): StressFixtureData {
  const base = buildFivePlayerChaosFixture()
  const view: TableView = { ...base.view, viewer: 0 }
  return {
    id: 'voltron',
    label: '10-Attachment Voltron + 12 Shingled Masters',
    view,
    decision: null,
    log: base.log,
  }
}

export const PARITY_GALLERY_CARDS: Array<{ id: number; note: string; created?: boolean }> = [
  { id: CARD_IDS.govern, note: 'V5 Action · (D) symbol · [dom]/[DOM] · Blood cost' },
  { id: CARD_IDS.deflection, note: 'Dense Reaction · adaptive padding' },
  { id: CARD_IDS.dreams, note: 'Dense Master · Pool cost · adaptive padding' },
  { id: CARD_IDS.abandoning, note: 'Twin-type Combat/Reaction · dense text' },
  { id: CARD_IDS.embrace, note: 'Created Vampire overlay (Clan/Sect + blood)', created: true },
  { id: CARD_IDS.arika, note: 'V5 Ventrue · Capacity 11 optical offset · inf/sup order' },
  {
    id: CARD_IDS.aaradhya,
    note: 'V5 Sabbat Ventrue · Path icon below clan · 5 sup discs',
  },
  { id: CARD_IDS.stanislava, note: 'V5 Gangrel · Capacity 11 · multi-discipline' },
  { id: CARD_IDS.nergal, note: 'Legacy VTES-MSE Baali frame · trimmed bleed' },
  { id: CARD_IDS.enkidu, note: 'Legacy VTES-MSE Gangrel antitribu · dense text' },
  { id: CARD_IDS.tupdog, note: 'Legacy VTES-MSE Gargoyle · Capacity 1' },
  { id: CARD_IDS.anna, note: 'Imbued Martyr · Virtues (mar/red/viz)' },
  { id: CARD_IDS.rejuvenate, note: 'Imbued Power · authentic flame frame' },
  { id: CARD_IDS.reactWithConviction, note: 'Imbued Conviction · official starburst icon' },
  { id: CARD_IDS.absimiliardsArmy, note: 'Event · official crescent moon icon' },
  { id: CARD_IDS.krc, note: 'Political Action frame · 1 vote' },
]

export function getStressFixture(id: StressFixtureId): StressFixtureData {
  switch (id) {
    case 'combat':
      return buildCombatFixture()
    case 'referendum':
      return buildReferendumFixture()
    case 'voltron':
      return buildVoltronFixture()
    case '5p-chaos':
    default:
      return buildFivePlayerChaosFixture()
  }
}
