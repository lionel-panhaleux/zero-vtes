import type { Error as WireError, SpecError } from './protocol.js'

/** Base error for `@krcg/zvtes-client`. */
export class ZvtesError extends globalThis.Error {
    constructor(message: string, options?: ErrorOptions) {
        super(message, options)
        this.name = 'ZvtesError'
    }
}

/** Non-2xx HTTP response from `zvtes-server`. */
export class HttpError extends ZvtesError {
    readonly status: number
    readonly body: string

    constructor(status: number, body: string, message?: string) {
        super(message ?? `HTTP ${status}: ${body || 'request failed'}`)
        this.name = 'HttpError'
        this.status = status
        this.body = body
    }
}

/** `POST /games` rejected the spec with a `SpecError` (400). */
export class SpecRefusedError extends HttpError {
    readonly refusal: SpecError

    constructor(refusal: SpecError, body: string) {
        super(400, body, `Game spec refused (${refusal.error}): ${body}`)
        this.name = 'SpecRefusedError'
        this.refusal = refusal
    }
}

export type ClaimErrorReason = 'not_found' | 'invalid' | 'already_claimed'

/** `POST /games/{game}/claim` rejected the claim code (401, 404, or 409). */
export class ClaimError extends HttpError {
    readonly reason: ClaimErrorReason

    constructor(status: number, reason: ClaimErrorReason, body: string) {
        super(status, body, `Seat claim rejected (${reason}, HTTP ${status})`)
        this.name = 'ClaimError'
        this.reason = reason
    }
}

/** The server no longer holds the game (404 on `/games/{game}/ws`). */
export class GameGoneError extends ZvtesError {
    readonly game: string

    constructor(game: string) {
        super(`Game ${game} is no longer active on the server`)
        this.name = 'GameGoneError'
        this.game = game
    }
}

/**
 * Another connection took this seat (`error: 'seat_taken'`).
 * Clients must not reconnect from this session (`docs/protocol.md` §2).
 */
export class SeatTakenError extends ZvtesError {
    readonly game: string

    constructor(game: string) {
        super(`Seat in game ${game} was taken by another connection`)
        this.name = 'SeatTakenError'
        this.game = game
    }
}

/** A command was refused by the host over the WebSocket (`Out` `error`). */
export class WireProtocolError extends ZvtesError {
    readonly wire: WireError
    readonly replyTo: number | null

    constructor(wire: WireError, replyTo: number | null = null) {
        super(`Protocol error: ${wire.error}`)
        this.name = 'WireProtocolError'
        this.wire = wire
        this.replyTo = replyTo
    }
}
