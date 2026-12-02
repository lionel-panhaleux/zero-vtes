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
