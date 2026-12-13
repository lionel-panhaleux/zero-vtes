import type { InPlayView, SeatView, TableView } from '@krcg/zvtes-client'
import { computeTableSeating } from './seating'

export interface PermanentStack {
  key: string
  cards: InPlayView[]
}

export interface SeatLayout {
  seat: number
  flexWeight: number
  minWidth: number
  shinglePermanents: boolean
  permanentStacks: PermanentStack[]
  minionRows: 1 | 2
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

function oppOutAttachmentsWidth(
  minions: readonly SeatView['ready'][number][],
  outW: number,
): number {
  let total = 0
  for (const m of minions) {
    if (m.cards.length === 0) continue
    const shown = Math.min(2, m.cards.length)
    total += shown * (outW + 2) + (m.cards.length > 2 ? 24 : 0) + 4
  }
  return total
}

function outStripMinWidth(
  seat: SeatView,
  isSelf: boolean,
  isActive: boolean,
  cardW: number,
  compactStrip = false,
): number {
  const badgesW =
    (compactStrip ? 138 : 112) +
    (isActive && !seat.ousted ? 44 : 0) +
    (seat.edge ? 56 : 0) +
    (seat.vp_halves > 0 ? 44 : 0) +
    (compactStrip ? 92 : 112)
  if (isSelf) {
    return Math.max(seat.edge ? 310 : 250, badgesW + selfOutTrayWidth(seat, cardW))
  }
  const unc = seat.uncontrolled.length
  const torp = seat.torpor.length
  const incList = seat.incapacitated ?? []
  const inc = incList.length
  const outCount = unc + torp + inc
  const groups = (unc > 0 && !compactStrip ? 1 : 0) + (torp > 0 ? 1 : 0) + (inc > 0 ? 1 : 0)
  const outW = oppOutCardWidth(cardW)
  const outH = Math.round((outW * 7) / 5)
  const uncW =
    unc === 0
      ? 0
      : compactStrip
        ? outW + 2 + Math.max(0, unc - 1) * Math.max(16, outW - 12)
        : unc * (outW + 8)
  const outAttsW =
    oppOutAttachmentsWidth(seat.torpor, outW) + oppOutAttachmentsWidth(incList, outW)
  const cardsW =
    outCount > 0 ? uncW + inc * (outW + 8) + torp * (outH + 8) + outAttsW + groups * 28 + 8 : 0
  return badgesW + cardsW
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

function seatWidthNeeded(
  seat: SeatView,
  isSelf: boolean,
  isActive: boolean,
  cardW: number,
  cardH: number,
  stacks: readonly PermanentStack[],
  minionRows: 1 | 2,
  compactStrip = false,
): number {
  const minionRowW = seatMinionsMetrics(seat, isSelf, cardW, cardH, minionRows).width

  // Singleton permanents sit inside `cardH x cardH` lockable CardSlots; shingled stacks occupy `cardW`.
  let permRowW = 0
  for (let i = 0; i < stacks.length; i++) {
    if (i > 0) permRowW += SLOT_GAP
    permRowW += stacks[i]!.cards.length === 1 ? cardH : cardW
  }
  const playW = Math.max(minionRowW, permRowW) + SEAT_PAD_X
  return Math.max(playW, outStripMinWidth(seat, isSelf, isActive, cardW, compactStrip))
}

function chooseLaneMinionRows(
  seats: SeatView[],
  selfSeat: number,
  activeSeat: number,
  clothW: number,
  cardW: number,
  cardH: number,
  shingleLevel: 0 | 1 | 2,
  allowWrap: boolean,
): { rows: Map<number, 1 | 2>; totalW: number } {
  const rows = new Map<number, 1 | 2>()
  const stacksBySeat = new Map<number, PermanentStack[]>()
  const widthBySeat = new Map<number, number>()
  let totalW = 0

  const compactStrip = seats.length >= 3
  for (const s of seats) {
    const stacks = groupPermanents(s.in_play, shingleLevel)
    stacksBySeat.set(s.seat, stacks)
    rows.set(s.seat, 1)
    const w = seatWidthNeeded(
      s,
      s.seat === selfSeat,
      s.seat === activeSeat,
      cardW,
      cardH,
      stacks,
      1,
      compactStrip,
    )
    widthBySeat.set(s.seat, w)
    totalW += w
  }

  while (allowWrap && totalW > clothW) {
    let bestSeat: number | null = null
    let bestSavings = 0
    let bestNewW = 0
    for (const s of seats) {
      if (rows.get(s.seat) === 2 || s.ready.length < 2) continue
      const curW = widthBySeat.get(s.seat)!
      const nextW = seatWidthNeeded(
        s,
        s.seat === selfSeat,
        s.seat === activeSeat,
        cardW,
        cardH,
        stacksBySeat.get(s.seat)!,
        2,
        compactStrip,
      )
      const savings = curW - nextW
      if (savings > bestSavings) {
        bestSavings = savings
        bestSeat = s.seat
        bestNewW = nextW
      }
    }
    if (bestSeat == null) break
    rows.set(bestSeat, 2)
    widthBySeat.set(bestSeat, bestNewW)
    totalW -= bestSavings
  }

  return { rows, totalW }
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
  ): {
    fits: boolean
    dockH: number
    topRows: Map<number, 1 | 2>
    botRows: Map<number, 1 | 2>
  } => {
    const cardH = Math.round((cardW * 7) / 5)
    const dockH = Math.max(fixedDockH, Math.min(132, Math.round(cardH * 0.64)))
    // Top and Bottom lanes share `flex: 1` equally (`availH / 2` each).
    const eachLaneH = (safeH - dockH - LANE_SEAM_H) / 2
    const topRes = chooseLaneMinionRows(
      topSeats,
      selfSeat,
      activeSeat,
      safeW,
      cardW,
      cardH,
      shingle,
      allowWrap,
    )
    const botRes = chooseLaneMinionRows(
      bottomSeats,
      selfSeat,
      activeSeat,
      safeW,
      cardW,
      cardH,
      shingle,
      allowWrap,
    )
    if (topRes.totalW > safeW || botRes.totalW > safeW) {
      return { fits: false, dockH, topRows: topRes.rows, botRows: botRes.rows }
    }
    const topH = laneNeedsHeight(topSeats, selfSeat, cardW, cardH, shingle, topRes.rows)
    const botH = laneNeedsHeight(bottomSeats, selfSeat, cardW, cardH, shingle, botRes.rows)
    if (topH > eachLaneH || botH > eachLaneH) {
      return { fits: false, dockH, topRows: topRes.rows, botRows: botRes.rows }
    }
    return { fits: true, dockH, topRows: topRes.rows, botRows: botRes.rows }
  }

  let chosenW = MIN_CARD_W
  let chosenShingle: 0 | 1 | 2 = 2
  let chosenDockH = fixedDockH
  let chosenTopRows = new Map<number, 1 | 2>()
  let chosenBotRows = new Map<number, 1 | 2>()

  let found = false
  for (let w = MAX_CARD_W; w >= MIN_CARD_W && !found; w -= 2) {
    for (const allowWrap of [false, true] as const) {
      for (const sh of [0, 1, 2] as const) {
        const res = solveFor(w, sh, allowWrap)
        if (res.fits) {
          chosenW = w
          chosenShingle = sh
          chosenDockH = res.dockH
          chosenTopRows = res.topRows
          chosenBotRows = res.botRows
          found = true
          break
        }
      }
      if (found) break
    }
  }

  const cardHeight = Math.round((chosenW * 7) / 5)
  if (!found) {
    chosenTopRows = chooseLaneMinionRows(
      topSeats,
      selfSeat,
      activeSeat,
      safeW,
      chosenW,
      cardHeight,
      chosenShingle,
      true,
    ).rows
    chosenBotRows = chooseLaneMinionRows(
      bottomSeats,
      selfSeat,
      activeSeat,
      safeW,
      chosenW,
      cardHeight,
      chosenShingle,
      true,
    ).rows
  }
  const handCardWidth = Math.max(baseHandW, Math.min(chosenW, MAX_HAND_W, maxHandByW))
  const handCardHeight = Math.round((handCardWidth * 7) / 5)
  const maxMiniForDock = Math.floor(((chosenDockH - 18) * 5) / 7)
  const miniWidth = Math.max(36, Math.min(maxMiniForDock, Math.round(handCardWidth * 0.62)))
  const handLiftPx = Math.max(0, handCardHeight - chosenDockH + HAND_DOCK_TOP_PAD)

  const seatsMap = new Map<number, SeatLayout>()
  for (const [lane, laneRows] of [
    [topSeats, chosenTopRows],
    [bottomSeats, chosenBotRows],
  ] as const) {
    const compactStrip = lane.length >= 3
    for (const s of lane) {
      const isSelf = s.seat === selfSeat
      const isActive = s.seat === activeSeat
      const minionRows = laneRows.get(s.seat) ?? 1
      const stacks = groupPermanents(s.in_play, chosenShingle)
      const needed = seatWidthNeeded(
        s,
        isSelf,
        isActive,
        chosenW,
        cardHeight,
        stacks,
        minionRows,
        compactStrip,
      )
      const minW = Math.round(outStripMinWidth(s, isSelf, isActive, chosenW, compactStrip))
      seatsMap.set(s.seat, {
        seat: s.seat,
        flexWeight: Math.max(1, Math.round(needed)),
        minWidth: isSelf ? 0 : minW,
        shinglePermanents: chosenShingle > 0,
        permanentStacks: stacks,
        minionRows,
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
