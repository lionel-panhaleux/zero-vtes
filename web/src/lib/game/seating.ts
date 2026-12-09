import type { SeatView, TableView } from '@krcg/zvtes-client'

export function seatLetter(seat: number): string {
  if (seat < 0 || seat > 25) return '?'
  return String.fromCharCode(65 + seat)
}

export interface TableSeating {
  selfSeat: number
  /** Top lane left-to-right (clockwise around the top: 2 or 3 seats for 4p/5p). */
  topSeats: SeatView[]
  /** Bottom lane left-to-right: `[Prey, Self]` (Prey on LEFT, Self on RIGHT). */
  bottomSeats: SeatView[]
}

export function computeTableSeating(view: TableView, viewerSeat?: number | null): TableSeating {
  const n = view.seats.length
  const selfSeat =
    viewerSeat != null && viewerSeat >= 0 && viewerSeat < n
      ? viewerSeat
      : view.viewer != null && view.viewer >= 0 && view.viewer < n
        ? view.viewer
        : 0

  if (n === 0) {
    return { selfSeat: 0, topSeats: [], bottomSeats: [] }
  }
  if (n === 1) {
    return { selfSeat, topSeats: [], bottomSeats: [view.seats[0]!] }
  }

  const preySeat = (selfSeat + 1) % n
  const bottomSeats: SeatView[] = [view.seats[preySeat]!, view.seats[selfSeat]!]
  const topSeats: SeatView[] = []
  for (let offset = 2; offset < n; offset++) {
    topSeats.push(view.seats[(selfSeat + offset) % n]!)
  }

  return { selfSeat, topSeats, bottomSeats }
}

export function formatVp(vpHalves: number): string {
  if (vpHalves % 2 === 0) return String(vpHalves / 2)
  return (vpHalves / 2).toFixed(1)
}

export type SeatRelation = 'self' | 'prey' | 'predator'

/**
 * Live VTES table relationship of `seat` relative to `selfSeat`, skipping
 * ousted seats (so Prey and Predator update automatically as players are ousted).
 */
export function seatRelation(
  view: TableView | null | undefined,
  seat: number,
  selfSeat: number | null | undefined,
): SeatRelation | null {
  if (!view || selfSeat == null) return null
  if (seat === selfSeat) return 'self'
  const n = view.seats.length
  if (n < 2) return null
  const target = view.seats[seat]
  if (!target || target.ousted) return null
  const self = view.seats[selfSeat]
  if (!self || self.ousted) return null

  for (let offset = 1; offset < n; offset++) {
    const idx = (selfSeat + offset) % n
    if (!view.seats[idx]?.ousted) {
      if (idx === seat) return 'prey'
      break
    }
  }
  for (let offset = 1; offset < n; offset++) {
    const idx = (selfSeat - offset + n) % n
    if (!view.seats[idx]?.ousted) {
      if (idx === seat) return 'predator'
      break
    }
  }
  return null
}
