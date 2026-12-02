import type { InPlayView, SeatView, TableView } from '@krcg/zvtes-client'
import { computeTableSeating } from './seating'

export interface PermanentStack {
  key: string
  cards: InPlayView[]
}

export interface SeatLayout {
  seat: number
  flexWeight: number
  shinglePermanents: boolean
  permanentStacks: PermanentStack[]
}

export interface BoardLayoutMetrics {
  cardWidth: number
  cardHeight: number
  miniWidth: number
  dockHeight: number
  handLiftPx: number
  seats: Map<number, SeatLayout>
}

const MAX_CARD_W = 86
const MIN_CARD_W = 46
const SLOT_GAP = 6
// Matches SeatArea `.play-field` (8px*2) + `.sublane` (4px*2) horizontal padding.
const SEAT_PAD_X = 24
const LANE_SEAM_H = 1
// Matches HandDock `.hand-dock` (4px) + `.hand-row` (4px) top padding so lifted cards sit flush at viewport bottom.
export const HAND_DOCK_TOP_PAD = 8
export const MAX_VISIBLE_ATTACHMENTS = 3
export const ATTACHMENT_STEP_PX = 14

export function selfOutCardWidth(cardW: number): number {
  return Math.max(48, Math.round(cardW * 0.84))
}

export function oppOutCardWidth(cardW: number): number {
  return Math.max(34, Math.round(cardW * 0.52))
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

function outStripMinWidth(seat: SeatView, isSelf: boolean, cardW: number): number {
  if (isSelf) {
    return seat.edge ? 310 : 250
  }
  const outCount =
    seat.uncontrolled.length + seat.torpor.length + (seat.incapacitated?.length ?? 0)
  const outW = oppOutCardWidth(cardW)
  const cardsW = outCount > 0 ? outCount * (outW + 8) + 28 : 0
  return 185 + cardsW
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
    const outCount =
      seat.uncontrolled.length + seat.torpor.length + (seat.incapacitated?.length ?? 0)
    if (outCount > 0) {
      const outW = selfOutCardWidth(cardW)
      const outGroupW = outCount * outW + Math.max(0, outCount - 1) * 5 + 16
      minionRowW = minionRowW > 0 ? minionRowW + 14 + outGroupW : outGroupW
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
  const activeH = Math.max(cardH * 0.7, maxMinionsH + maxPermsH + innerGap)
  // Include `.play-field` vertical padding (8px) + two `.sublane` paddings (16px).
  return outStripHeight(seats, selfSeat, cardW) + activeH + 24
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

  const solveFor = (
    cardW: number,
    shingle: 0 | 1 | 2,
  ): { fits: boolean; dockH: number } => {
    const cardH = Math.round((cardW * 7) / 5)
    const dockH = Math.max(66, Math.min(92, Math.round(cardH * 0.72)))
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
    const self = view.seats[selfSeat]
    const handCount = self ? Math.max(self.hand.length, 7) : 7
    const pilesW = Math.round(cardW * 0.66) * 3 + 32 + 96
    const handW = handCount * (cardW + 4) + 32
    if (handW + pilesW > safeW && cardW > 64) {
      const overlappedHandW = cardW + (handCount - 1) * Math.round(cardW * 0.72) + 32
      if (overlappedHandW + pilesW > safeW) return { fits: false, dockH }
    }
    return { fits: true, dockH }
  }

  let chosenW = MIN_CARD_W
  let chosenShingle: 0 | 1 | 2 = 2
  let chosenDockH = 74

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
  const miniWidth = Math.max(36, Math.round(chosenW * 0.66))
  const handLiftPx = Math.max(0, cardHeight - chosenDockH + HAND_DOCK_TOP_PAD)

  const seatsMap = new Map<number, SeatLayout>()
  for (const lane of [topSeats, bottomSeats]) {
    for (const s of lane) {
      const isSelf = s.seat === selfSeat
      const stacks = groupPermanents(s.in_play, chosenShingle)
      const needed = seatWidthNeeded(s, isSelf, chosenW, cardHeight, stacks)
      seatsMap.set(s.seat, {
        seat: s.seat,
        flexWeight: Math.max(1, Math.round(needed)),
        shinglePermanents: chosenShingle > 0,
        permanentStacks: stacks,
      })
    }
  }

  return {
    cardWidth: chosenW,
    cardHeight,
    miniWidth,
    dockHeight: chosenDockH,
    handLiftPx,
    seats: seatsMap,
  }
}
