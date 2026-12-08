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

function selfOutTrayWidth(seat: SeatView, cardW: number): number {
  const unc = seat.uncontrolled.length
  const torp = seat.torpor.length
  const inc = seat.incapacitated?.length ?? 0
  const total = unc + torp + inc
  if (total === 0) return 0
  const outW = selfOutCardWidth(cardW)
  const outH = Math.round((outW * 7) / 5)
  const groups = (unc > 0 ? 1 : 0) + (torp > 0 ? 1 : 0) + (inc > 0 ? 1 : 0)
  return (unc + inc) * (outW + 5) + torp * (outH + 5) + Math.max(0, groups - 1) * 10 + 12
}

function outStripMinWidth(seat: SeatView, isSelf: boolean, cardW: number): number {
  const badgesW =
    112 +
    (seat.edge ? 56 : 0) +
    (seat.vp_halves > 0 ? 44 : 0) +
    112
  if (isSelf) {
    return Math.max(seat.edge ? 310 : 250, badgesW + selfOutTrayWidth(seat, cardW))
  }
  const unc = seat.uncontrolled.length
  const torp = seat.torpor.length
  const inc = seat.incapacitated?.length ?? 0
  const outCount = unc + torp + inc
  const groups = (unc > 0 ? 1 : 0) + (torp > 0 ? 1 : 0) + (inc > 0 ? 1 : 0)
  const outW = oppOutCardWidth(cardW)
  const outH = Math.round((outW * 7) / 5)
  const cardsW =
    outCount > 0 ? (unc + inc) * (outW + 8) + torp * (outH + 8) + groups * 32 + 12 : 0
  return badgesW + cardsW
}

function seatWidthNeeded(
  seat: SeatView,
  isSelf: boolean,
  cardW: number,
  cardH: number,
  stacks: readonly PermanentStack[],
): number {
  const minionCount = seat.ready.length
  let minionRowW =
    minionCount > 0 ? minionCount * cardH + (minionCount - 1) * SLOT_GAP : 0

  if (isSelf) {
    // Self's tray tucks into bottom-right; reserve horizontal clearance.
    const trayW = selfOutTrayWidth(seat, cardW)
    if (trayW > 0) {
      minionRowW = minionRowW > 0 ? minionRowW + 10 + trayW : trayW
    }
  }

  // Singleton permanents sit inside `cardH x cardH` lockable CardSlots; shingled stacks occupy `cardW`.
  let permRowW = 0
  for (let i = 0; i < stacks.length; i++) {
    if (i > 0) permRowW += SLOT_GAP
    permRowW += stacks[i]!.cards.length === 1 ? cardH : cardW
  }
  const playW = Math.max(minionRowW, permRowW) + SEAT_PAD_X
  return Math.max(playW, outStripMinWidth(seat, isSelf, cardW))
}

function laneFitsWidth(
  seats: SeatView[],
  selfSeat: number,
  clothW: number,
  cardW: number,
  cardH: number,
  shingleLevel: 0 | 1 | 2,
): boolean {
  let total = 0
  for (const s of seats) {
    const stacks = groupPermanents(s.in_play, shingleLevel)
    total += seatWidthNeeded(s, s.seat === selfSeat, cardW, cardH, stacks)
  }
  return total <= clothW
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
): number {
  let maxMinionsH = 0
  let maxPermsH = 0
  for (const s of seats) {
    if (s.ready.length > 0) {
      const maxAtts = s.ready.reduce(
        (m, u) => Math.max(m, Math.min(MAX_VISIBLE_ATTACHMENTS, u.cards.length)),
        0,
      )
      maxMinionsH = Math.max(maxMinionsH, cardH + maxAtts * ATTACHMENT_STEP_PX)
    }
    if (
      s.seat === selfSeat &&
      (s.uncontrolled.length > 0 ||
        s.torpor.length > 0 ||
        (s.incapacitated?.length ?? 0) > 0)
    ) {
      const outH = Math.round((selfOutCardWidth(cardW) * 7) / 5) + 14
      maxMinionsH = Math.max(maxMinionsH, outH)
    }
    const stacks = groupPermanents(s.in_play, shingleLevel)
    if (stacks.length > 0) {
      const deepest = stacks.reduce((m, st) => Math.max(m, st.cards.length), 1)
      maxPermsH = Math.max(maxPermsH, cardH + (deepest - 1) * 15)
    }
  }
  const innerGap = maxMinionsH > 0 && maxPermsH > 0 ? 6 : 0
  // Reserve two in-play lines + 2–3 stacked cards so card size stays stable.
  const reservedTwoLinesH = 2 * cardH + 2 * ATTACHMENT_STEP_PX + 6
  const activeH = Math.max(reservedTwoLinesH, maxMinionsH + maxPermsH + innerGap)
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
  ): { fits: boolean; dockH: number } => {
    const cardH = Math.round((cardW * 7) / 5)
    const dockH = Math.max(fixedDockH, Math.min(132, Math.round(cardH * 0.64)))
    // Top and Bottom lanes share `flex: 1` equally (`availH / 2` each).
    const eachLaneH = (safeH - dockH - LANE_SEAM_H) / 2
    const topH = laneNeedsHeight(topSeats, selfSeat, cardW, cardH, shingle)
    const botH = laneNeedsHeight(bottomSeats, selfSeat, cardW, cardH, shingle)
    if (topH > eachLaneH || botH > eachLaneH) return { fits: false, dockH }
    if (!laneFitsWidth(topSeats, selfSeat, safeW, cardW, cardH, shingle)) {
      return { fits: false, dockH }
    }
    if (!laneFitsWidth(bottomSeats, selfSeat, safeW, cardW, cardH, shingle)) {
      return { fits: false, dockH }
    }
    return { fits: true, dockH }
  }

  let chosenW = MIN_CARD_W
  let chosenShingle: 0 | 1 | 2 = 2
  let chosenDockH = fixedDockH

  let found = false
  for (let w = MAX_CARD_W; w >= MIN_CARD_W && !found; w -= 2) {
    for (const sh of [0, 1, 2] as const) {
      const res = solveFor(w, sh)
      if (res.fits) {
        chosenW = w
        chosenShingle = sh
        chosenDockH = res.dockH
        found = true
        break
      }
    }
  }

  const cardHeight = Math.round((chosenW * 7) / 5)
  const handCardWidth = Math.max(baseHandW, Math.min(chosenW, MAX_HAND_W, maxHandByW))
  const handCardHeight = Math.round((handCardWidth * 7) / 5)
  const maxMiniForDock = Math.floor(((chosenDockH - 18) * 5) / 7)
  const miniWidth = Math.max(36, Math.min(maxMiniForDock, Math.round(handCardWidth * 0.62)))
  const handLiftPx = Math.max(0, handCardHeight - chosenDockH + HAND_DOCK_TOP_PAD)

  const seatsMap = new Map<number, SeatLayout>()
  for (const lane of [topSeats, bottomSeats]) {
    for (const s of lane) {
      const isSelf = s.seat === selfSeat
      const stacks = groupPermanents(s.in_play, chosenShingle)
      const needed = seatWidthNeeded(s, isSelf, chosenW, cardHeight, stacks)
      const minW = Math.round(outStripMinWidth(s, isSelf, chosenW))
      seatsMap.set(s.seat, {
        seat: s.seat,
        flexWeight: Math.max(1, Math.round(needed)),
        minWidth: isSelf ? 0 : minW,
        shinglePermanents: chosenShingle > 0,
        permanentStacks: stacks,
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
