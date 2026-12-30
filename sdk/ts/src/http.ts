import { ClaimError, HttpError, SpecRefusedError, ZvtesError } from './errors.js'
import {
    PROTOCOL_VERSION,
    type CardEntry,
    type CatalogDeck,
    type CatalogEntry,
    type ClaimRequest,
    type ClaimResponse,
    type CreatedGame,
    type DeckCheckResult,
    type DeckList,
    type FeedbackRepliesRequest,
    type FeedbackRepliesResponse,
    type FeedbackReply,
    type GameRecord,
    type GameSpec,
    type SpecError,
    type TaughtDecks,
    type ServerVersion,
} from './protocol.js'
import { ZvtesSession, type SessionOptions } from './session.js'

export const PROTOCOL_MAJOR = PROTOCOL_VERSION.split('.')[0]!
export const DEFAULT_SERVER_URL = `https://engine.krcg.org/v${PROTOCOL_MAJOR}`

export interface ClientOptions {
    /** Server base URL (defaults to `https://engine.krcg.org/v3`). */
    baseUrl?: string
    /** Custom `fetch` implementation (defaults to `globalThis.fetch`). */
    fetch?: typeof globalThis.fetch
    /** Custom `WebSocket` constructor (defaults to `globalThis.WebSocket`). */
    WebSocket?: typeof globalThis.WebSocket
}

export interface CreateGameOptions {
    /** Operator admin token; only admin requests keep `spec.seed`. */
    adminToken?: string
    signal?: AbortSignal
}

export interface ClaimAndConnectOptions extends SessionOptions {
    signal?: AbortSignal
}

export interface CreateAndJoinOptions extends ClaimAndConnectOptions {
    /** Index into `created.seats` to claim (defaults to `0`). */
    claimIndex?: number
    /** Operator admin token; only admin requests keep `spec.seed`. */
    adminToken?: string
}

/**
 * Typed HTTP + WebSocket client for `zvtes-server` (`docs/protocol.md` §10).
 */
export class ZvtesClient {
    readonly baseUrl: string
    private readonly fetchImpl: typeof globalThis.fetch
    private readonly WebSocketImpl: typeof globalThis.WebSocket

    constructor(options: ClientOptions = {}) {
        this.baseUrl = (options.baseUrl ?? DEFAULT_SERVER_URL).replace(
            /\/+$/,
            '',
        )
        // Wrap `fetch` so `this` is never bound to `ZvtesClient` (browsers
        // throw `TypeError: Illegal invocation` on `Window.fetch`).
        const customFetch = options.fetch
        this.fetchImpl =
            customFetch ?
                (input, init) => customFetch(input, init)
            :   (input, init) => globalThis.fetch(input, init)
        this.WebSocketImpl = options.WebSocket ?? globalThis.WebSocket
    }

    /** `GET /health` -> true when the server responds 200 OK. */
    async health(signal?: AbortSignal): Promise<boolean> {
        const res = await this.fetchImpl(`${this.baseUrl}/health`, { signal })
        return res.ok
    }

    /** `GET /version`: protocol version, engine commit, profiles, limits. */
    async version(signal?: AbortSignal): Promise<ServerVersion> {
        return this.getJson<ServerVersion>('/version', signal)
    }

    /** `GET /catalog` (with `?seats=2` for VEKN two-player lists). */
    async catalog(
        seats?: number,
        signal?: AbortSignal,
    ): Promise<CatalogEntry[]> {
        const query = seats === undefined ? '' : `?seats=${seats}`
        return this.getJson<CatalogEntry[]>(`/catalog${query}`, signal)
    }

    /** `GET /catalog/decks`: metadata and lists for every catalog deck. */
    async catalogDecks(signal?: AbortSignal): Promise<CatalogDeck[]> {
        return this.getJson<CatalogDeck[]>('/catalog/decks', signal)
    }

    /**
     * `GET /catalog/taught`: served weights' deck measure weakest-first, or
     * `null` when the server has no measure (404).
     */
    async taughtDecks(signal?: AbortSignal): Promise<TaughtDecks | null> {
        const res = await this.fetchImpl(`${this.baseUrl}/catalog/taught`, {
            signal,
        })
        if (res.status === 404) {
            return null
        }
        if (!res.ok) {
            throw new HttpError(res.status, await res.text())
        }
        return (await res.json()) as TaughtDecks
    }

    /** `GET /cards`: `[krcgId, name]` pairs for every implemented card. */
    async cards(signal?: AbortSignal): Promise<CardEntry[]> {
        return this.getJson<CardEntry[]>('/cards', signal)
    }

    /** `POST /decks/check`: validates a deck without creating a game. */
    async checkDeck(
        deck: DeckList,
        seats?: number,
        signal?: AbortSignal,
    ): Promise<DeckCheckResult> {
        const query = seats === undefined ? '' : `?seats=${seats}`
        const res = await this.fetchImpl(`${this.baseUrl}/decks/check${query}`, {
            method: 'POST',
            headers: { 'content-type': 'application/json' },
            body: JSON.stringify(deck),
            signal,
        })
        if (res.ok) {
            return { playable: true }
        }
        const text = await res.text()
        if (res.status === 400) {
            const refusal = parseSpecError(text)
            if (refusal) {
                return { playable: false, refusal }
            }
        }
        throw new HttpError(res.status, text)
    }

    /**
     * `POST /feedback/replies`: batch-fetches operator replies for per-report
     * `receipt` tokens returned in `noted` messages (tokens ride in the JSON
     * body so they stay out of access logs).
     */
    async feedbackReplies(
        receipts: readonly string[],
        signal?: AbortSignal,
    ): Promise<FeedbackReply[]> {
        if (receipts.length === 0) {
            return []
        }
        const body: FeedbackRepliesRequest = { receipts: [...receipts] }
        const res = await this.fetchImpl(`${this.baseUrl}/feedback/replies`, {
            method: 'POST',
            headers: { 'content-type': 'application/json' },
            body: JSON.stringify(body),
            signal,
        })
        if (!res.ok) {
            throw new HttpError(res.status, await res.text())
        }
        const parsed = (await res.json()) as FeedbackRepliesResponse
        return parsed.replies
    }

    /** `POST /games`: deals a game and returns one-time seat claims. */
    async createGame(
        spec: GameSpec,
        options: CreateGameOptions = {},
    ): Promise<CreatedGame> {
        const headers: Record<string, string> = {
            'content-type': 'application/json',
        }
        if (options.adminToken) {
            headers['authorization'] = `Bearer ${options.adminToken}`
        }
        const res = await this.fetchImpl(`${this.baseUrl}/games`, {
            method: 'POST',
            headers,
            body: JSON.stringify(spec),
            signal: options.signal,
        })
        if (res.ok) {
            return (await res.json()) as CreatedGame
        }
        const text = await res.text()
        if (res.status === 400) {
            const refusal = parseSpecError(text)
            if (refusal) {
                throw new SpecRefusedError(refusal, text)
            }
        }
        throw new HttpError(res.status, text)
    }

    /** `POST /games/{game}/claim`: redeems a one-time claim for a seat token. */
    async claimSeat(
        game: string,
        claim: string,
        signal?: AbortSignal,
    ): Promise<ClaimResponse> {
        const body: ClaimRequest = { claim }
        const res = await this.fetchImpl(
            `${this.baseUrl}/games/${encodeURIComponent(game)}/claim`,
            {
                method: 'POST',
                headers: { 'content-type': 'application/json' },
                body: JSON.stringify(body),
                signal,
            },
        )
        if (res.ok) {
            return (await res.json()) as ClaimResponse
        }
        const text = await res.text()
        if (res.status === 404) {
            throw new ClaimError(404, 'not_found', text)
        }
        if (res.status === 401) {
            throw new ClaimError(401, 'invalid', text)
        }
        if (res.status === 409) {
            throw new ClaimError(409, 'already_claimed', text)
        }
        throw new HttpError(res.status, text)
    }

    /**
     * `GET /games/{game}/record`: fetches the completed game's record using a
     * claimed seat token or `spectator_token` (409 while still live).
     */
    async gameRecord(
        game: string,
        token: string,
        signal?: AbortSignal,
    ): Promise<GameRecord> {
        const res = await this.fetchImpl(
            `${this.baseUrl}/games/${encodeURIComponent(game)}/record`,
            {
                headers: { authorization: `Bearer ${token}` },
                signal,
            },
        )
        if (!res.ok) {
            throw new HttpError(res.status, await res.text())
        }
        return (await res.json()) as GameRecord
    }

    /**
     * Probes `GET /games/{game}/ws` without upgrading: 404 means the game is
     * gone, while 400/426 means the game is still live (`docs/protocol.md` §10).
     */
    async isGameLive(game: string, signal?: AbortSignal): Promise<boolean> {
        const res = await this.fetchImpl(
            `${this.baseUrl}/games/${encodeURIComponent(game)}/ws`,
            { signal },
        )
        return res.status !== 404
    }

    /** Builds the WebSocket URL for `/games/{game}/ws`. */
    wsUrl(game: string): string {
        const wsBase = this.baseUrl.replace(/^http/, 'ws')
        return `${wsBase}/games/${encodeURIComponent(game)}/ws`
    }

    /**
     * Constructs an unconnected `ZvtesSession` so listeners can be attached
     * before calling `session.connect()`.
     */
    session(
        game: string,
        token: string,
        options: SessionOptions = {},
    ): ZvtesSession {
        return new ZvtesSession(game, this.wsUrl(game), token, {
            WebSocket: this.WebSocketImpl,
            checkGone: async () => {
                try {
                    return !(await this.isGameLive(game))
                } catch {
                    return false
                }
            },
            ...options,
        })
    }

    /** Opens and joins a session (claimed seat token or `spectator_token`). */
    async connect(
        game: string,
        token: string,
        options: SessionOptions = {},
    ): Promise<ZvtesSession> {
        const session = this.session(game, token, options)
        await session.connect()
        return session
    }

    /** Claims a seat once and connects its WebSocket session. */
    async claimAndConnect(
        game: string,
        claim: string,
        options: ClaimAndConnectOptions = {},
    ): Promise<{ claim: ClaimResponse; session: ZvtesSession }> {
        const { signal, ...sessionOpts } = options
        const claimed = await this.claimSeat(game, claim, signal)
        const session = await this.connect(game, claimed.token, sessionOpts)
        return { claim: claimed, session }
    }

    /** Creates a game, claims one interactive seat, and connects its session. */
    async createAndJoin(
        spec: GameSpec,
        options: CreateAndJoinOptions = {},
    ): Promise<{
        created: CreatedGame
        claim: ClaimResponse
        session: ZvtesSession
    }> {
        const { claimIndex = 0, adminToken, signal, ...sessionOpts } = options
        const created = await this.createGame(spec, { adminToken, signal })
        const seatClaim = created.seats[claimIndex]
        if (!seatClaim) {
            throw new ZvtesError(
                `No seat claim at index ${claimIndex} (${created.seats.length} returned)`,
            )
        }
        const { claim, session } = await this.claimAndConnect(
            created.game,
            seatClaim.claim,
            { ...sessionOpts, signal },
        )
        return { created, claim, session }
    }

    private async getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
        const res = await this.fetchImpl(`${this.baseUrl}${path}`, { signal })
        if (!res.ok) {
            throw new HttpError(res.status, await res.text())
        }
        return (await res.json()) as T
    }
}

function parseSpecError(text: string): SpecError | null {
    try {
        const parsed: unknown = JSON.parse(text)
        if (
            typeof parsed === 'object' &&
            parsed !== null &&
            typeof (parsed as { error?: unknown }).error === 'string'
        ) {
            return parsed as SpecError
        }
        return null
    } catch {
        return null
    }
}
