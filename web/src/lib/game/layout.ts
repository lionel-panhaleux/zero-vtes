import type { InPlayView, SeatView, TableView } from '@krcg/zvtes-client'
import { computeTableSeating } from './seating'

export interface PermanentStack {
  key: string
  cards: InPlayView[]
}

export type OutStripMode = 'normal' | 'compact' | 'tight'

export interface OutStripStyle {
  mode: OutStripMode
  uncOverlapPx: number
  torporOverlapPx: number
  incapOverlapPx: number
  attOverlapPx: number
  attLeadOverlapPx: number
  maxOutAtts: 1 | 2
}

export interface SeatLayout {
  seat: number
  flexWeight: number
  minWidth: number
  shinglePermanents: boolean
  permanentStacks: PermanentStack[]
  minionRows: 1 | 2
  outStrip?: OutStripStyle
}

export interface BoardLayoutMetrics {
  cardWidth: number
  cardHeight: number
  handCardWidth: number
  handCardHeight: number
  miniWidth: number
  dockHeight: number
  handLiftPx: number
  seats: Map<number, SeatLayout>
}

const MAX_CARD_W = 148
const MAX_HAND_W = 136
const MIN_CARD_W = 46
const SLOT_GAP = 4
// Matches SeatArea `.play-field` (5px*2) + `.sublane` (2px*2) X padding.
const SEAT_PAD_X = 14
const LANE_SEAM_H = 1
// Matches HandDock `.hand-dock` (4px) + `.hand-row` (4px) top padding so lifted cards sit flush at viewport bottom.
export const HAND_DOCK_TOP_PAD = 8
export const MAX_VISIBLE_ATTACHMENTS = 3
export const ATTACHMENT_STEP_PX = 14
export const RAIL_MIN_WIDTH = 244
export const RAIL_MAX_WIDTH = 320
export const LOUPE_ZOOM_MAX_WIDTH = 420

const RAIL_WIDTH_RATIO = 0.18
// Keeps the 1366x768 Log + Stage + Footer vertical budget (768 - 342).
const RAIL_BELOW_LOUPE_MIN_H = 426
const ZOOM_MARGIN_PX = 64

export function computeRailWidth(viewportW: number, viewportH: number): number {
  const byW = Math.floor(viewportW * RAIL_WIDTH_RATIO)
  const byH = Math.floor(((viewportH - RAIL_BELOW_LOUPE_MIN_H) * 5) / 7)
  return Math.max(RAIL_MIN_WIDTH, Math.min(RAIL_MAX_WIDTH, Math.min(byW, byH)))
}

export function computeLoupeZoomWidth(viewportW: number, viewportH: number): number {
  const byW = viewportW - ZOOM_MARGIN_PX
  const byH = Math.floor(((viewportH - ZOOM_MARGIN_PX) * 5) / 7)
  const cap = Math.max(RAIL_MIN_WIDTH, Math.min(byW, byH))
  return Math.min(LOUPE_ZOOM_MAX_WIDTH, cap)
}

export function selfOutCardWidth(cardW: number): number {
  return Math.max(46, Math.min(72, Math.round(cardW * 0.72)))
}

export function oppOutCardWidth(cardW: number): number {
  return Math.max(32, Math.min(44, Math.round(cardW * 0.42)))
}

export function groupPermanents(
  inPlay: readonly InPlayView[],
  level: 0 | 1 | 2,
): PermanentStack[] {
  if (inPlay.length === 0) return []
  if (level === 0) {
    return inPlay.map((item, idx) => ({
      key: `single-${item.card.copy ?? idx}`,
      cards: [item],
    }))
  }

  const byId = new Map<string, InPlayView[]>()
  const order: string[] = []
  for (let i = 0; i < inPlay.length; i++) {
    const item = inPlay[i]!
    const k = item.card.id != null ? `id-${item.card.id}` : `copy-${item.card.copy ?? i}`
    let list = byId.get(k)
    if (!list) {
      list = []
      byId.set(k, list)
      order.push(k)
    }
    list.push(item)
  }

  let stacks: PermanentStack[] = order.map((k) => ({ key: k, cards: byId.get(k)! }))

  if (level === 2 && stacks.length > 5) {
    const grouped: PermanentStack[] = []
    let bucket: InPlayView[] = []
    for (const st of stacks) {
      if (st.cards.length > 1) {
        grouped.push(st)
      } else {
        bucket.push(st.cards[0]!)
        if (bucket.length === 3) {
          grouped.push({ key: `grp-${grouped.length}`, cards: bucket })
          bucket = []
        }
      }
    }
    if (bucket.length > 0) {
      grouped.push({ key: `grp-${grouped.length}`, cards: bucket })
    }
    stacks = grouped
  }

  return stacks
}

export function splitMinionRows<T>(minions: readonly T[], rows: 1 | 2): T[][] {
  if (minions.length === 0) return []
  if (rows === 1 || minions.length < 2) return [Array.from(minions)]
  const split = Math.ceil(minions.length / 2)
  return [minions.slice(0, split), minions.slice(split)]
}

export function partitionVisibleAttachments<T>(
  cards: readonly T[],
  maxVisible: number,
): { visible: T[]; hidden: T[] } {
  const cap = Math.max(0, maxVisible)
  const hiddenCount = Math.max(0, cards.length - cap)
  return {
    visible: cards.slice(hiddenCount),
    hidden: cards.slice(0, hiddenCount),
  }
}

function selfOutTrayWidth(seat: SeatView, cardW: number): number {
  const unc = seat.uncontrolled.length
  const torp = seat.torpor.length
  const inc = seat.incapacitated?.length ?? 0
  const total = unc + torp + inc
  if (total === 0) return 0
  const outW = selfOutCardWidth(cardW)
  const outH = Math.round((outW * 7) / 5)
  const groups = (unc > 0 ? 1 : 0) + (torp > 0 ? 1 : 0) + (inc > 0 ? 1 : 0)
  return unc * (outW + 5) + (torp + inc) * (outH + 5) + Math.max(0, groups - 1) * 10 + 12
}

export function buildOutStripStyle(
  mode: OutStripMode,
  cardW: number,
  squeeze = 0,
): OutStripStyle {
  if (mode === 'normal') {
    return {
      mode,
      uncOverlapPx: 0,
      torporOverlapPx: 0,
      incapOverlapPx: 0,
      attOverlapPx: 0,
      attLeadOverlapPx: 0,
      maxOutAtts: 2,
    }
  }
  const outW = oppOutCardWidth(cardW)
  const outH = Math.round((outW * 7) / 5)
  if (mode === 'compact') {
    return {
      mode,
      uncOverlapPx: -Math.round(outW * 0.52),
      torporOverlapPx: -Math.round(outH * 0.28),
      incapOverlapPx: -Math.round(outW * 0.38),
      attOverlapPx: -Math.round(outW * 0.56),
      attLeadOverlapPx: -Math.round(outW * 0.24),
      maxOutAtts: 2,
    }
  }
  const t = Math.max(0, Math.min(1, squeeze))
  const lerpNeg = (lo: number, hi: number) => -Math.round(lo + (hi - lo) * t)
  return {
    mode: 'tight',
    uncOverlapPx: lerpNeg(outW * 0.68, Math.max(0, outW - 6)),
    torporOverlapPx: lerpNeg(outH * 0.46, Math.max(0, outH - 12)),
    incapOverlapPx: lerpNeg(outW * 0.54, Math.max(0, outW - 8)),
    attOverlapPx: lerpNeg(outW * 0.68, Math.max(0, outW - 8)),
    attLeadOverlapPx: lerpNeg(outW * 0.36, Math.max(0, outW - 10)),
    maxOutAtts: 1,
  }
}

function oppOutMinionAttsWidth(
  m: SeatView['ready'][number],
  outW: number,
  style: OutStripStyle,
): number {
  if (m.cards.length === 0) return 0
  const shown = Math.min(style.maxOutAtts, m.cards.length)
  const extra = m.cards.length > style.maxOutAtts
  const firstW = Math.max(10, outW + style.attLeadOverlapPx)
  const nextStep = Math.max(8, outW + style.attOverlapPx + (style.mode === 'normal' ? 2 : 0))
  const moreW = extra ? (style.mode === 'normal' ? 24 : 20) : 0
  return firstW + Math.max(0, shown - 1) * nextStep + moreW + 4
}

function oppOutMinionGroupWidth(
  minions: readonly SeatView['ready'][number][],
  slotW: number,
  outW: number,
  overlapPx: number,
  style: OutStripStyle,
): number {
  if (minions.length === 0) return 0
  const isNormal = style.mode === 'normal'
  const tagW = isNormal ? 24 : style.mode === 'compact' ? 20 : 18
  const wrapPad = isNormal ? 8 : 2
  const itemGap = isNormal ? 4 : 0
  let width = tagW
  for (let i = 0; i < minions.length; i++) {
    const itemW = slotW + wrapPad + oppOutMinionAttsWidth(minions[i]!, outW, style)
    if (i === 0) {
      width += itemW
    } else {
      width += Math.max(12, itemW + itemGap + overlapPx)
    }
  }
  return width
}

function outStripBadgesWidth(
  seat: SeatView,
  isSelf: boolean,
  isActive: boolean,
  mode: OutStripMode,
): number {
  if (isSelf) {
    if (seat.ousted) {
      return 140 + (seat.vp_halves > 0 ? 40 : 0)
    }
    return (
      112 +
      (isActive ? 44 : 0) +
      (seat.edge ? 56 : 0) +
      (seat.vp_halves > 0 ? 44 : 0) +
      112
    )
  }
  if (seat.ousted) {
    const base = seat.withdrew ? 124 : 112
    return (
      base +
      (seat.vp_halves > 0 ? 38 : 0) +
      (seat.ash_heap.length > 0 ? 28 : 0) +
      (seat.removed.length > 0 ? 28 : 0)
    )
  }
  if (mode === 'normal') {
    return (
      112 +
      (isActive ? 42 : 0) +
      (seat.edge ? 48 : 0) +
      (seat.vp_halves > 0 ? 40 : 0) +
      108 +
      (seat.removed.length > 0 ? 26 : 0)
    )
  }
  if (mode === 'compact') {
    return (
      82 +
      (isActive ? 38 : 0) +
      (seat.edge ? 44 : 0) +
      (seat.vp_halves > 0 ? 38 : 0) +
      92 +
      (seat.removed.length > 0 ? 24 : 0)
    )
  }
  return (
    64 +
    (isActive ? 36 : 0) +
    (seat.edge ? 42 : 0) +
    (seat.vp_halves > 0 ? 36 : 0) +
    86 +
    (seat.removed.length > 0 ? 22 : 0)
  )
}

function oppOutStripCardsWidth(seat: SeatView, cardW: number, style: OutStripStyle): number {
  const unc = seat.uncontrolled.length
  const torp = seat.torpor.length
  const incList = seat.incapacitated ?? []
  const inc = incList.length
  if (unc + torp + inc === 0) return 0

  const outW = oppOutCardWidth(cardW)
  const outH = Math.round((outW * 7) / 5)
  const isNormal = style.mode === 'normal'
  const wrapPad = isNormal ? 8 : 2
  const itemGap = isNormal ? 4 : 0
  const groupGap = isNormal ? 8 : 4

  const uncW =
    unc === 0
      ? 0
      : (isNormal ? 24 : 0) +
        (outW + wrapPad) +
        Math.max(0, unc - 1) * Math.max(8, outW + wrapPad + itemGap + style.uncOverlapPx)
  const torpW = oppOutMinionGroupWidth(seat.torpor, outH, outW, style.torporOverlapPx, style)
  const incW = oppOutMinionGroupWidth(incList, outW, outW, style.incapOverlapPx, style)
  const nonEmptyGroups = (unc > 0 ? 1 : 0) + (torp > 0 ? 1 : 0) + (inc > 0 ? 1 : 0)
  return uncW + torpW + incW + Math.max(0, nonEmptyGroups - 1) * groupGap + 4
}

function outStripMinWidth(
  seat: SeatView,
  isSelf: boolean,
  isActive: boolean,
  cardW: number,
  style: OutStripStyle,
): number {
  const badgesW = outStripBadgesWidth(seat, isSelf, isActive, style.mode)
  if (isSelf) {
    const floorW = seat.ousted ? badgesW : seat.edge ? 310 : 250
    return Math.max(floorW, badgesW + selfOutTrayWidth(seat, cardW))
  }
  return badgesW + oppOutStripCardsWidth(seat, cardW, style)
}

function rowMaxAttachments(row: readonly SeatView['ready'][number][]): number {
  return row.reduce(
    (m, u) => Math.max(m, Math.min(MAX_VISIBLE_ATTACHMENTS, u.cards.length)),
    0,
  )
}

function seatMinionsMetrics(
  seat: SeatView,
  isSelf: boolean,
  cardW: number,
  cardH: number,
  minionRows: 1 | 2,
): { width: number; height: number } {
  const trayW = isSelf ? selfOutTrayWidth(seat, cardW) : 0
  const selfOutMinions = [...seat.torpor, ...(seat.incapacitated ?? [])]
  const selfOutH =
    isSelf && (seat.uncontrolled.length > 0 || selfOutMinions.length > 0)
      ? Math.round((selfOutCardWidth(cardW) * 7) / 5) +
        rowMaxAttachments(selfOutMinions) * ATTACHMENT_STEP_PX +
        14
      : 0

  if (seat.ready.length === 0) {
    return { width: trayW, height: selfOutH }
  }

  const rows = splitMinionRows(seat.ready, minionRows)
  if (rows.length === 1) {
    const r0 = rows[0]!
    const rowW = r0.length * cardH + (r0.length - 1) * SLOT_GAP
    const width = trayW > 0 ? rowW + 10 + trayW : rowW
    const height = Math.max(selfOutH, cardH + rowMaxAttachments(r0) * ATTACHMENT_STEP_PX)
    return { width, height }
  }

  const r0 = rows[0]!
  const r1 = rows[1]!
  const r0W = r0.length * cardH + Math.max(0, r0.length - 1) * SLOT_GAP
  const r1W = r1.length * cardH + Math.max(0, r1.length - 1) * SLOT_GAP
  // Self's tray sits in the bottom-right corner beside the lower minion row.
  const r1TotalW = trayW > 0 ? r1W + 10 + trayW : r1W
  const r0H = cardH + rowMaxAttachments(r0) * ATTACHMENT_STEP_PX
  const r1H = Math.max(selfOutH, cardH + rowMaxAttachments(r1) * ATTACHMENT_STEP_PX)
  return {
    width: Math.max(r0W, r1TotalW),
    height: r0H + r1H + SLOT_GAP,
  }
}

function seatPlayWidthNeeded(
  seat: SeatView,
  isSelf: boolean,
  cardW: number,
  cardH: number,
  stacks: readonly PermanentStack[],
  minionRows: 1 | 2,
): number {
  const minionRowW = seatMinionsMetrics(seat, isSelf, cardW, cardH, minionRows).width

  // Singleton permanents sit inside `cardH x cardH` lockable CardSlots; shingled stacks occupy `cardW`.
  let permRowW = 0
  for (let i = 0; i < stacks.length; i++) {
    if (i > 0) permRowW += SLOT_GAP
    permRowW += stacks[i]!.cards.length === 1 ? cardH : cardW
  }
  return Math.max(minionRowW, permRowW) + SEAT_PAD_X
}

type OutStripCap = 'baseline' | 'compact' | 'tight'

interface LaneSolveResult {
  rows: Map<number, 1 | 2>
  outStyle: OutStripStyle
  stripWidths: Map<number, number>
  neededWidths: Map<number, number>
  totalW: number
}

function solveLaneWithStyle(
  seats: SeatView[],
  selfSeat: number,
  activeSeat: number,
  clothW: number,
  cardW: number,
  cardH: number,
  shingleLevel: 0 | 1 | 2,
  allowWrap: boolean,
  style: OutStripStyle,
  allowCapOutStrips: boolean,
): LaneSolveResult {
  const rows = new Map<number, 1 | 2>()
  const stacksBySeat = new Map<number, PermanentStack[]>()
  const playBySeat = new Map<number, number>()
  const stripBySeat = new Map<number, number>()
  const widthBySeat = new Map<number, number>()
  let totalW = 0

  for (const s of seats) {
    const isSelf = s.seat === selfSeat
    const isActive = s.seat === activeSeat
    const stacks = groupPermanents(s.in_play, shingleLevel)
    stacksBySeat.set(s.seat, stacks)
    rows.set(s.seat, 1)
    const playW = seatPlayWidthNeeded(s, isSelf, cardW, cardH, stacks, 1)
    const stripW = outStripMinWidth(s, isSelf, isActive, cardW, style)
    playBySeat.set(s.seat, playW)
    stripBySeat.set(s.seat, stripW)
    const w = Math.max(playW, stripW)
    widthBySeat.set(s.seat, w)
    totalW += w
  }

  const computeFloor = (s: SeatView): number => {
    const playW = playBySeat.get(s.seat)!
    const stripW = stripBySeat.get(s.seat)!
    if (s.seat === selfSeat) return Math.max(playW, stripW)
    const badgesW = outStripBadgesWidth(s, false, s.seat === activeSeat, style.mode)
    const cardsW = Math.max(0, stripW - badgesW)
    return Math.max(playW, badgesW + Math.min(cardsW, 44))
  }

  while (allowWrap && totalW > clothW) {
    let bestSeat: number | null = null
    let bestSavings = 0
    let bestNextPlayW = 0
    let bestNewW = 0
    for (const s of seats) {
      if (rows.get(s.seat) === 2 || s.ready.length < 2) continue
      const curW = widthBySeat.get(s.seat)!
      const nextPlayW = seatPlayWidthNeeded(
        s,
        s.seat === selfSeat,
        cardW,
        cardH,
        stacksBySeat.get(s.seat)!,
        2,
      )
      const nextW = Math.max(nextPlayW, stripBySeat.get(s.seat)!)
      const savings = curW - nextW
      if (savings > bestSavings) {
        bestSavings = savings
        bestSeat = s.seat
        bestNextPlayW = nextPlayW
        bestNewW = nextW
      }
    }
    if (bestSeat == null) break
    rows.set(bestSeat, 2)
    playBySeat.set(bestSeat, bestNextPlayW)
    totalW -= bestSavings
    widthBySeat.set(bestSeat, bestNewW)
  }

  if (allowCapOutStrips && totalW > clothW) {
    let floorTotal = seats.reduce((acc, s) => acc + computeFloor(s), 0)
    while (allowWrap && floorTotal > clothW) {
      let bestSeat: number | null = null
      let bestSavings = 0
      let bestNextPlayW = 0
      for (const s of seats) {
        if (rows.get(s.seat) === 2 || s.ready.length < 2) continue
        const curFloor = computeFloor(s)
        const nextPlayW = seatPlayWidthNeeded(
          s,
          s.seat === selfSeat,
          cardW,
          cardH,
          stacksBySeat.get(s.seat)!,
          2,
        )
        const stripW = stripBySeat.get(s.seat)!
        const nextFloor =
          s.seat === selfSeat
            ? Math.max(nextPlayW, stripW)
            : Math.max(
                nextPlayW,
                outStripBadgesWidth(s, false, s.seat === activeSeat, style.mode) +
                  Math.min(
                    Math.max(0, stripW - outStripBadgesWidth(s, false, s.seat === activeSeat, style.mode)),
                    44,
                  ),
              )
        const savings = curFloor - nextFloor
        if (savings > bestSavings) {
          bestSavings = savings
          bestSeat = s.seat
          bestNextPlayW = nextPlayW
        }
      }
      if (bestSeat == null) break
      rows.set(bestSeat, 2)
      playBySeat.set(bestSeat, bestNextPlayW)
      const nextW = Math.max(bestNextPlayW, stripBySeat.get(bestSeat)!)
      totalW -= widthBySeat.get(bestSeat)! - nextW
      widthBySeat.set(bestSeat, nextW)
      floorTotal -= bestSavings
    }

    if (floorTotal <= clothW && totalW > clothW) {
      const floorBySeat = new Map<number, number>()
      for (const s of seats) floorBySeat.set(s.seat, computeFloor(s))
      const budget = clothW - floorTotal
      let totalExcess = 0
      for (const s of seats) {
        totalExcess += Math.max(0, widthBySeat.get(s.seat)! - floorBySeat.get(s.seat)!)
      }
      let nextTotal = 0
      for (const s of seats) {
        const floorW = floorBySeat.get(s.seat)!
        const curW = widthBySeat.get(s.seat)!
        const excess = Math.max(0, curW - floorW)
        const share = totalExcess > 0 ? Math.floor((budget * excess) / totalExcess) : 0
        const cappedW = floorW + Math.min(excess, share)
        widthBySeat.set(s.seat, cappedW)
        if (s.seat !== selfSeat) {
          stripBySeat.set(s.seat, Math.min(stripBySeat.get(s.seat)!, cappedW))
        }
        nextTotal += cappedW
      }
      totalW = nextTotal
    }
  }

  return {
    rows,
    outStyle: style,
    stripWidths: stripBySeat,
    neededWidths: widthBySeat,
    totalW,
  }
}

function solveLane(
  seats: SeatView[],
  selfSeat: number,
  activeSeat: number,
  clothW: number,
  cardW: number,
  cardH: number,
  shingleLevel: 0 | 1 | 2,
  allowWrap: boolean,
  outCap: OutStripCap,
): LaneSolveResult {
  const isThreeSeat = seats.length >= 3
  const candidates: Array<{ mode: OutStripMode; squeeze: number; cap: boolean }> = isThreeSeat
    ? outCap === 'tight'
      ? [
          { mode: 'compact', squeeze: 0, cap: false },
          { mode: 'tight', squeeze: 0, cap: false },
          { mode: 'tight', squeeze: 0.5, cap: false },
          { mode: 'tight', squeeze: 1, cap: false },
          ...(allowWrap ? [{ mode: 'tight' as const, squeeze: 1, cap: true }] : []),
        ]
      : [{ mode: 'compact', squeeze: 0, cap: false }]
    : outCap === 'baseline'
      ? [{ mode: 'normal', squeeze: 0, cap: false }]
      : outCap === 'compact'
        ? [
            { mode: 'normal', squeeze: 0, cap: false },
            { mode: 'compact', squeeze: 0, cap: false },
          ]
        : [
            { mode: 'normal', squeeze: 0, cap: false },
            { mode: 'compact', squeeze: 0, cap: false },
            { mode: 'tight', squeeze: 0, cap: false },
            { mode: 'tight', squeeze: 0.5, cap: false },
            { mode: 'tight', squeeze: 1, cap: false },
            ...(allowWrap ? [{ mode: 'tight' as const, squeeze: 1, cap: true }] : []),
          ]

  let last!: LaneSolveResult
  for (const cand of candidates) {
    const style = buildOutStripStyle(cand.mode, cardW, cand.squeeze)
    last = solveLaneWithStyle(
      seats,
      selfSeat,
      activeSeat,
      clothW,
      cardW,
      cardH,
      shingleLevel,
      allowWrap,
      style,
      cand.cap,
    )
    if (last.totalW <= clothW) return last
  }
  return last
}

function outStripHeight(seats: SeatView[], selfSeat: number, cardW: number): number {
  const hasOppStripCards = seats.some(
    (s) =>
      s.seat !== selfSeat &&
      (s.uncontrolled.length > 0 ||
        s.torpor.length > 0 ||
        (s.incapacitated?.length ?? 0) > 0),
  )
  if (!hasOppStripCards) return 34
  const stripCardW = oppOutCardWidth(cardW)
  const stripCardH = Math.round((stripCardW * 7) / 5)
  return Math.max(36, stripCardH + 10)
}

function laneNeedsHeight(
  seats: SeatView[],
  selfSeat: number,
  cardW: number,
  cardH: number,
  shingleLevel: 0 | 1 | 2,
  minionRows: Map<number, 1 | 2>,
): number {
  let maxSeatActiveH = 0
  for (const s of seats) {
    const minionsH = seatMinionsMetrics(
      s,
      s.seat === selfSeat,
      cardW,
      cardH,
      minionRows.get(s.seat) ?? 1,
    ).height
    const stacks = groupPermanents(s.in_play, shingleLevel)
    const permsH =
      stacks.length > 0
        ? cardH + (stacks.reduce((m, st) => Math.max(m, st.cards.length), 1) - 1) * 15
        : 0
    const innerGap = minionsH > 0 ? 6 : 0
    maxSeatActiveH = Math.max(maxSeatActiveH, minionsH + permsH + innerGap)
  }
  // Reserve two in-play lines + 2–3 stacked cards so card size stays stable.
  const reservedTwoLinesH = 2 * cardH + 2 * ATTACHMENT_STEP_PX + 6
  const activeH = Math.max(reservedTwoLinesH, maxSeatActiveH)
  // Include `.play-field` Y padding (8px) + two `.sublane` paddings (8px).
  return outStripHeight(seats, selfSeat, cardW) + activeH + 16
}

export function computeBoardLayout(
  view: TableView,
  clothWidth: number,
  clothHeight: number,
  viewerSeat?: number | null,
): BoardLayoutMetrics {
  const safeW = Math.max(600, clothWidth)
  const safeH = Math.max(420, clothHeight)
  const { topSeats, bottomSeats, selfSeat } = computeTableSeating(view, viewerSeat)
  const activeSeat = view.active

  const self = view.seats[selfSeat]
  const handCount = self ? Math.max(self.hand.length, 7) : 7
  const maxHandByH = Math.floor(Math.min(MAX_HAND_W, (safeH * 0.21) * (5 / 7)))
  const pilesReserve = 96 + 32 + 3 * Math.min(72, Math.max(46, Math.round(maxHandByH * 0.62)))
  const availHandW = Math.max(240, safeW - pilesReserve)
  const maxHandByW = Math.floor((availHandW - (handCount - 1) * 6 - 16) / handCount)
  const baseHandW = Math.max(MIN_CARD_W, Math.min(MAX_HAND_W, Math.min(maxHandByH, maxHandByW)))
  const baseHandH = Math.round((baseHandW * 7) / 5)
  const fixedDockH = Math.max(74, Math.min(126, Math.round(baseHandH * 0.64)))

  const solveFor = (
    cardW: number,
    shingle: 0 | 1 | 2,
    allowWrap: boolean,
    outCap: OutStripCap,
  ): {
    fits: boolean
    dockH: number
    top: LaneSolveResult
    bot: LaneSolveResult
  } => {
    const cardH = Math.round((cardW * 7) / 5)
    const dockH = Math.max(fixedDockH, Math.min(132, Math.round(cardH * 0.64)))
    // Top and Bottom lanes share `flex: 1` equally (`availH / 2` each).
    const eachLaneH = (safeH - dockH - LANE_SEAM_H) / 2
    const top = solveLane(
      topSeats,
      selfSeat,
      activeSeat,
      safeW,
      cardW,
      cardH,
      shingle,
      allowWrap,
      outCap,
    )
    const bot = solveLane(
      bottomSeats,
      selfSeat,
      activeSeat,
      safeW,
      cardW,
      cardH,
      shingle,
      allowWrap,
      outCap,
    )
    if (top.totalW > safeW || bot.totalW > safeW) {
      return { fits: false, dockH, top, bot }
    }
    const topH = laneNeedsHeight(topSeats, selfSeat, cardW, cardH, shingle, top.rows)
    const botH = laneNeedsHeight(bottomSeats, selfSeat, cardW, cardH, shingle, bot.rows)
    if (topH > eachLaneH || botH > eachLaneH) {
      return { fits: false, dockH, top, bot }
    }
    return { fits: true, dockH, top, bot }
  }

  let chosenW = MIN_CARD_W
  let chosenShingle: 0 | 1 | 2 = 2
  let chosenDockH = fixedDockH
  let chosenTop: LaneSolveResult | null = null
  let chosenBot: LaneSolveResult | null = null

  let found = false
  for (let w = MAX_CARD_W; w >= MIN_CARD_W && !found; w -= 2) {
    for (const allowWrap of [false, true] as const) {
      for (const outCap of ['baseline', 'compact', 'tight'] as const) {
        for (const sh of [0, 1, 2] as const) {
          const res = solveFor(w, sh, allowWrap, outCap)
          if (res.fits) {
            chosenW = w
            chosenShingle = sh
            chosenDockH = res.dockH
            chosenTop = res.top
            chosenBot = res.bot
            found = true
            break
          }
        }
        if (found) break
      }
      if (found) break
    }
  }

  const cardHeight = Math.round((chosenW * 7) / 5)
  if (!found || !chosenTop || !chosenBot) {
    chosenTop = solveLane(
      topSeats,
      selfSeat,
      activeSeat,
      safeW,
      chosenW,
      cardHeight,
      chosenShingle,
      true,
      'tight',
    )
    chosenBot = solveLane(
      bottomSeats,
      selfSeat,
      activeSeat,
      safeW,
      chosenW,
      cardHeight,
      chosenShingle,
      true,
      'tight',
    )
  }
  const handCardWidth = Math.max(baseHandW, Math.min(chosenW, MAX_HAND_W, maxHandByW))
  const handCardHeight = Math.round((handCardWidth * 7) / 5)
  const maxMiniForDock = Math.floor(((chosenDockH - 18) * 5) / 7)
  const miniWidth = Math.max(36, Math.min(maxMiniForDock, Math.round(handCardWidth * 0.62)))
  const handLiftPx = Math.max(0, handCardHeight - chosenDockH + HAND_DOCK_TOP_PAD)

  const seatsMap = new Map<number, SeatLayout>()
  for (const [lane, laneRes] of [
    [topSeats, chosenTop],
    [bottomSeats, chosenBot],
  ] as const) {
    const rawMinBySeat = new Map<number, number>()
    let oppMinSum = 0
    let selfReserve = 0
    for (const s of lane) {
      const isSelf = s.seat === selfSeat
      const needed = laneRes.neededWidths.get(s.seat) ?? 1
      if (isSelf) {
        selfReserve = Math.min(Math.round(safeW * 0.5), Math.round(needed))
        rawMinBySeat.set(s.seat, 0)
      } else {
        const minW = Math.round(laneRes.stripWidths.get(s.seat) ?? 0)
        rawMinBySeat.set(s.seat, minW)
        oppMinSum += minW
      }
    }
    const oppBudget = Math.max(0, safeW - selfReserve)
    const minScale = oppMinSum > oppBudget && oppMinSum > 0 ? oppBudget / oppMinSum : 1

    for (const s of lane) {
      const isSelf = s.seat === selfSeat
      const minionRows = laneRes.rows.get(s.seat) ?? 1
      const stacks = groupPermanents(s.in_play, chosenShingle)
      const needed = laneRes.neededWidths.get(s.seat) ?? 1
      const rawMinW = rawMinBySeat.get(s.seat) ?? 0
      const minW = isSelf ? 0 : Math.floor(rawMinW * minScale)
      seatsMap.set(s.seat, {
        seat: s.seat,
        flexWeight: Math.max(1, Math.round(needed)),
        minWidth: minW,
        shinglePermanents: chosenShingle > 0,
        permanentStacks: stacks,
        minionRows,
        outStrip: laneRes.outStyle,
      })
    }
  }

  return {
    cardWidth: chosenW,
    cardHeight,
    handCardWidth,
    handCardHeight,
    miniWidth,
    dockHeight: chosenDockH,
    handLiftPx,
    seats: seatsMap,
  }
}
