export * from '../../../crates/api/protocol.js'

import type { In, Out, SpecError } from '../../../crates/api/protocol.js'

/** Card id or name to copy count (`docs/protocol.md` §10). */
export type DeckList = Record<string, number>

/** Limits reported by `GET /version`. */
export interface ServerLimits {
    seats: [number, number]
    humans: [number, number]
    time_limit: number
    idle_timeout: number
    games_per_hour: number
}

/** Response body of `GET /version`. */
export interface ServerVersion {
    protocol: string
    engine: string
    profiles: string[]
    weights: string | null
    limits: ServerLimits
}

/** One `[name, deck]` entry of `GET /catalog`. */
export type CatalogEntry = [name: string, deck: DeckList]

/** One `[id, name]` entry of `GET /cards`. */
export type CardEntry = [id: number, name: string]

/** Outcome of `POST /decks/check`. */
export type DeckCheckResult =
    | { playable: true }
    | { playable: false; refusal: SpecError }

type DistributiveOmit<T, K extends PropertyKey> =
    T extends unknown ? Omit<T, K> : never

/** Client command payload without the envelope `id`. */
export type Command = DistributiveOmit<In, 'id'>

export type JoinedMessage = Extract<Out, { type: 'joined' }>
export type EventsMessage = Extract<Out, { type: 'events' }>
export type DecisionMessage = Extract<Out, { type: 'decision' }>
export type OverMessage = Extract<Out, { type: 'over' }>
export type ErrorMessage = Extract<Out, { type: 'error' }>
export type NotedMessage = Extract<Out, { type: 'noted' }>
export type PresenceMessage = Extract<Out, { type: 'presence' }>
export type ReplayMessage = Extract<Out, { type: 'replay' }>
