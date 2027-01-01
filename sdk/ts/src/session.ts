import {
    GameGoneError,
    SeatTakenError,
    WireProtocolError,
    ZvtesError,
} from './errors.js'
import type {
    Command,
    DecisionMessage,
    ErrorMessage,
    EventsMessage,
    In,
    JoinedMessage,
    NotedMessage,
    Out,
    OverMessage,
    PresenceMessage,
    ReplayMessage,
    SettingsPatch,
    TableView,
} from './protocol.js'

export type ConnectionState =
    | 'idle'
    | 'connecting'
    | 'open'
    | 'reconnecting'
    | 'closed'

export interface SessionEventMap {
    message: Out
    joined: JoinedMessage
    events: EventsMessage
    decision: DecisionMessage
    over: OverMessage
    noted: NotedMessage
    presence: PresenceMessage
    replay: ReplayMessage
    protocol_error: ErrorMessage
    error: globalThis.Error
    connection: { state: ConnectionState; attempt?: number }
    close: { reason?: globalThis.Error }
}

export type SessionEventName = keyof SessionEventMap
export type SessionListener<K extends SessionEventName> = (
    payload: SessionEventMap[K],
) => void

export interface SessionOptions {
    /** Resume after a previously received `seq` instead of starting fresh. */
    after?: number
    /** Automatically reconnect on unexpected socket drops (default: true). */
    reconnect?: boolean
    /** Backoff schedule in ms for reconnect attempts. */
    reconnectDelaysMs?: readonly number[]
    /** Delay in ms before retrying a rate-limited command (default: 1000). */
    rateLimitRetryMs?: number
    /** Timeout in ms waiting for `noted` on `feedback()` (default: 10000). */
    feedbackTimeoutMs?: number
    /** Custom WebSocket constructor (defaults to `globalThis.WebSocket`). */
    WebSocket?: typeof globalThis.WebSocket
    /** Checks whether the game returned 404 (wired by `ZvtesClient`). */
    checkGone?: () => Promise<boolean>
}

const DEFAULT_RECONNECT_DELAYS_MS: readonly number[] = [
    500, 1000, 2000, 4000, 8000, 15000, 30000,
]
const DEFAULT_RATE_LIMIT_RETRY_MS = 1000
const DEFAULT_FEEDBACK_TIMEOUT_MS = 10_000

interface ReconnectCommand {
    id: number
    type: 'answer' | 'allocate' | 'vote_all' | 'undo' | 'leave'
    decision?: number
    wire: string
    sent: boolean
}

interface PendingCommand {
    id: number
    type: Command['type']
    decision?: number
    wire: string
    expectsReply: boolean
}

const RECOVERABLE_DECISION_ERRORS = new Set([
    'option',
    'card',
    'allocation',
    'no_undo',
    'no_votes',
    'malformed',
])

export interface FeedbackNoted {
    decision: number
    receipt: string | null
}

interface PendingFeedback {
    resolve: (noted: FeedbackNoted) => void
    reject: (error: globalThis.Error) => void
    timer: ReturnType<typeof setTimeout>
}

/**
 * Stateful WebSocket session for one interactive seat or public spectator
 * (`docs/protocol.md` §2, §4, §5).
 */
export class ZvtesSession implements AsyncIterable<Out> {
    readonly game: string
    private readonly wsUrl: string
    private readonly token: string
    private readonly initialAfter: number | undefined
    private readonly reconnectEnabled: boolean
    private readonly reconnectDelaysMs: readonly number[]
    private readonly rateLimitRetryMs: number
    private readonly feedbackTimeoutMs: number
    private readonly WebSocketImpl: typeof globalThis.WebSocket
    private readonly checkGone: (() => Promise<boolean>) | undefined

    private ws: WebSocket | null = null
    private _state: ConnectionState = 'idle'
    private _joined: JoinedMessage | null = null
    private _view: TableView | null = null
    private _decision: DecisionMessage | null = null
    private _over: OverMessage | null = null
    private _seq = 0
    private _failure: globalThis.Error | null = null
    private closing = false
    private nextCommandId = 0
    private reconnectCommand: ReconnectCommand | null = null
    private queuedSettings: { id: number; wire: string }[] = []
    private pendingCommands: PendingCommand[] = []
    private rateLimitWatermark = 0
    private readonly clearedDecisions = new Map<number, DecisionMessage>()
    private readonly clearedOvers = new Map<number, OverMessage>()
    private readonly resentIds = new Set<number>()
    private rateLimitTimer: ReturnType<typeof setTimeout> | null = null
    private reconnectCancel: (() => void) | null = null
    private reconnectAttempt = 0
    private readonly pendingFeedback = new Map<number, PendingFeedback>()
    private readonly listeners = new Map<
        SessionEventName,
        Set<(payload: never) => void>
    >()

    constructor(
        game: string,
        wsUrl: string,
        token: string,
        options: SessionOptions = {},
    ) {
        this.game = game
        this.wsUrl = wsUrl
        this.token = token
        this.initialAfter = options.after
        this.reconnectEnabled = options.reconnect ?? true
        this.reconnectDelaysMs =
            options.reconnectDelaysMs ?? DEFAULT_RECONNECT_DELAYS_MS
        this.rateLimitRetryMs =
            options.rateLimitRetryMs ?? DEFAULT_RATE_LIMIT_RETRY_MS
        this.feedbackTimeoutMs =
            options.feedbackTimeoutMs ?? DEFAULT_FEEDBACK_TIMEOUT_MS
        this.WebSocketImpl = options.WebSocket ?? globalThis.WebSocket
        this.checkGone = options.checkGone
        if (options.after != null && options.after > 0) {
            this._seq = options.after
        }
    }

    get state(): ConnectionState {
        return this._state
    }

    get joined(): JoinedMessage | null {
        return this._joined
    }

    get view(): TableView | null {
        return this._view
    }

    get decision(): DecisionMessage | null {
        return this._decision
    }

    get over(): OverMessage | null {
        return this._over
    }

    get seat(): number | null {
        return this._joined?.seat ?? null
    }

    get spectator(): boolean {
        return this._joined?.spectator ?? false
    }

    get seq(): number {
        return this._seq
    }

    get failure(): globalThis.Error | null {
        return this._failure
    }

    on<K extends SessionEventName>(
        event: K,
        listener: SessionListener<K>,
    ): () => void {
        let set = this.listeners.get(event)
        if (!set) {
            set = new Set()
            this.listeners.set(event, set)
        }
        const fn = listener as (payload: never) => void
        set.add(fn)
        return () => {
            set.delete(fn)
        }
    }

    once<K extends SessionEventName>(
        event: K,
        listener: SessionListener<K>,
    ): () => void {
        const off = this.on(event, payload => {
            off()
            listener(payload)
        })
        return off
    }

    /**
     * Opens the WebSocket and sends `join`. Resolves with `JoinedMessage` on a
     * fresh join, or `null` when `after` was supplied (the server sends zero
     * messages when nothing was missed, `docs/protocol.md` §2).
     */
    async connect(): Promise<JoinedMessage | null> {
        if (this._state !== 'idle') {
            throw new ZvtesError(
                `Cannot connect session in state '${this._state}'`,
            )
        }
        this.setState('connecting')
        let ws: WebSocket
        try {
            ws = await this.openSocket()
        } catch (err) {
            if (this.checkGone && (await this.checkGone())) {
                const gone = new GameGoneError(this.game)
                this.terminate(gone)
                throw gone
            }
            const failure =
                err instanceof globalThis.Error ?
                    err
                :   new ZvtesError('Failed to connect to game WebSocket')
            this.terminate(failure)
            throw failure
        }

        if (this.closing) {
            ws.close()
            throw new ZvtesError('Session closed while connecting')
        }

        if (this.initialAfter != null) {
            this.attach(ws, this.initialAfter)
            this.setState('open')
            return null
        }

        const joinedPromise = new Promise<JoinedMessage>((resolve, reject) => {
            const offJoined = this.once('joined', msg => {
                cleanup()
                resolve(msg)
            })
            const offClose = this.once('close', ({ reason }) => {
                cleanup()
                reject(
                    reason ?? new ZvtesError('WebSocket closed before joined'),
                )
            })
            const cleanup = () => {
                offJoined()
                offClose()
            }
        })

        this.attach(ws, undefined)
        this.setState('open')
        return joinedPromise
    }

    /** Sends a typed command payload, returning its assigned client `id`. */
    send(command: Command): number {
        if (this._state !== 'open' && this._state !== 'reconnecting') {
            throw new ZvtesError(
                `Cannot send '${command.type}' while session is ${this._state}`,
            )
        }
        const socketOpen =
            this.ws !== null && this.ws.readyState === this.WebSocketImpl.OPEN
        if (
            !socketOpen &&
            (command.type === 'feedback' || command.type === 'join')
        ) {
            throw new ZvtesError(
                `Cannot send '${command.type}' while socket is not open`,
            )
        }
        const id = ++this.nextCommandId
        const envelope: In = { ...command, id }
        const wire = JSON.stringify(envelope)

        if (
            (command.type === 'answer' ||
                command.type === 'allocate' ||
                command.type === 'vote_all' ||
                command.type === 'undo') &&
            this._decision?.decision === command.decision
        ) {
            this.clearedDecisions.set(id, this._decision)
            this._decision = null
        } else if (
            command.type === 'undo' &&
            this._over?.undo &&
            this._over.decision === command.decision
        ) {
            this.clearedOvers.set(id, this._over)
            this._over = null
        }

        if (
            command.type === 'answer' ||
            command.type === 'allocate' ||
            command.type === 'vote_all' ||
            command.type === 'undo' ||
            command.type === 'leave'
        ) {
            const decision =
                'decision' in command ? command.decision : undefined
            this.reconnectCommand = {
                id,
                type: command.type,
                decision,
                wire,
                sent: socketOpen,
            }
        }

        if (socketOpen) {
            if (command.type !== 'join') {
                const decision =
                    command.type === 'settings' ?
                        this._decision?.decision
                    : 'decision' in command ?
                        command.decision
                    :   undefined
                this.recordPending({
                    id,
                    type: command.type,
                    decision,
                    wire,
                    expectsReply:
                        command.type !== 'settings' || this._decision !== null,
                })
            }
            this.ws!.send(wire)
        } else if (command.type === 'settings') {
            this.queuedSettings.push({ id, wire })
        }
        return id
    }

    answer(decision: number, option: number, card?: number): number {
        return this.send(
            card === undefined ?
                { type: 'answer', decision, option }
            :   { type: 'answer', decision, option, card },
        )
    }

    allocate(decision: number, amounts: number[]): number {
        return this.send({ type: 'allocate', decision, amounts })
    }

    voteAll(decision: number, favor: boolean): number {
        return this.send({ type: 'vote_all', decision, favor })
    }

    undo(decision?: number): number {
        const target =
            decision ??
            this._decision?.decision ??
            (this._over?.undo ? (this._over.decision ?? undefined) : undefined)
        if (target === undefined) {
            throw new ZvtesError('No pending decision to undo')
        }
        return this.send({ type: 'undo', decision: target })
    }

    settings(patch: SettingsPatch): number {
        return this.send({ type: 'settings', ...patch })
    }

    /** Sends `leave` to abandon the game (`docs/protocol.md` §4). */
    leave(): number {
        return this.send({ type: 'leave' })
    }

    /**
     * Sends `feedback` and resolves with the `decision` number echoed by
     * `noted` (`docs/protocol.md` §4). Valid even after `over`.
     */
    feedback(text: string): Promise<number> {
        return this.feedbackWithReceipt(text).then(n => n.decision)
    }

    /**
     * Sends `feedback` and resolves with both the echoed `decision` and the
     * server's anonymous per-report `receipt` token (`docs/protocol.md` §4, §5).
     */
    feedbackWithReceipt(text: string): Promise<FeedbackNoted> {
        if (!this.ws || this.ws.readyState !== this.WebSocketImpl.OPEN) {
            return Promise.reject(
                new ZvtesError('Cannot send feedback: socket is not open'),
            )
        }
        const id = ++this.nextCommandId
        const envelope: In = { id, type: 'feedback', text }
        const wire = JSON.stringify(envelope)
        const ws = this.ws
        return new Promise<FeedbackNoted>((resolve, reject) => {
            const timer = setTimeout(() => {
                this.pendingFeedback.delete(id)
                this.dropPendingById(id)
                reject(new ZvtesError('Timed out waiting for feedback noted'))
            }, this.feedbackTimeoutMs)
            this.pendingFeedback.set(id, { resolve, reject, timer })
            this.recordPending({
                id,
                type: 'feedback',
                wire,
                expectsReply: true,
            })
            ws.send(wire)
        })
    }

    /**
     * Resolves with the pending decision immediately if one is already open,
     * the next `decision` message, or `null` when the game is over.
     */
    waitForDecision(timeoutMs?: number): Promise<DecisionMessage | null> {
        if (this._decision) {
            return Promise.resolve(this._decision)
        }
        if (this._over) {
            return Promise.resolve(null)
        }
        if (this._state === 'closed') {
            return Promise.reject(
                this._failure ?? new ZvtesError('Session closed'),
            )
        }
        return new Promise<DecisionMessage | null>((resolve, reject) => {
            let timer: ReturnType<typeof setTimeout> | undefined
            const cleanup = () => {
                offDecision()
                offOver()
                offClose()
                if (timer !== undefined) {
                    clearTimeout(timer)
                }
            }
            const offDecision = this.once('decision', msg => {
                cleanup()
                resolve(msg)
            })
            const offOver = this.once('over', () => {
                cleanup()
                resolve(null)
            })
            const offClose = this.once('close', ({ reason }) => {
                cleanup()
                reject(reason ?? new ZvtesError('Session closed'))
            })
            if (timeoutMs !== undefined) {
                timer = setTimeout(() => {
                    cleanup()
                    reject(new ZvtesError('Timed out waiting for decision'))
                }, timeoutMs)
            }
        })
    }

    /** Waits for the next `Out` message matching `predicate`. */
    waitFor<T extends Out>(
        predicate: (msg: Out) => msg is T,
        timeoutMs?: number,
    ): Promise<T>
    waitFor(
        predicate: (msg: Out) => boolean,
        timeoutMs?: number,
    ): Promise<Out>
    waitFor(
        predicate: (msg: Out) => boolean,
        timeoutMs?: number,
    ): Promise<Out> {
        if (this._state === 'closed') {
            return Promise.reject(
                this._failure ?? new ZvtesError('Session closed'),
            )
        }
        return new Promise<Out>((resolve, reject) => {
            let timer: ReturnType<typeof setTimeout> | undefined
            const cleanup = () => {
                offMessage()
                offClose()
                if (timer !== undefined) {
                    clearTimeout(timer)
                }
            }
            const offMessage = this.on('message', msg => {
                if (predicate(msg)) {
                    cleanup()
                    resolve(msg)
                }
            })
            const offClose = this.once('close', ({ reason }) => {
                cleanup()
                reject(reason ?? new ZvtesError('Session closed'))
            })
            if (timeoutMs !== undefined) {
                timer = setTimeout(() => {
                    cleanup()
                    reject(new ZvtesError('Timed out waiting for message'))
                }, timeoutMs)
            }
        })
    }

    /** Closes this WebSocket without sending `leave` and stops reconnecting. */
    close(): void {
        if (this.closing) {
            return
        }
        this.closing = true
        this.terminate(undefined)
    }

    [Symbol.asyncIterator](): AsyncIterableIterator<Out> {
        const buffer: Out[] = []
        let waiting: {
            resolve: (r: IteratorResult<Out>) => void
            reject: (e: globalThis.Error) => void
        } | null = null
        let ended = this._state === 'closed'
        let endError: globalThis.Error | undefined = this._failure ?? undefined

        const offMessage = this.on('message', msg => {
            if (waiting) {
                const w = waiting
                waiting = null
                w.resolve({ value: msg, done: false })
            } else {
                buffer.push(msg)
            }
        })

        const offClose = this.once('close', ({ reason }) => {
            ended = true
            endError = reason
            if (waiting) {
                const w = waiting
                waiting = null
                if (reason) {
                    w.reject(reason)
                } else {
                    w.resolve({ value: undefined, done: true })
                }
            }
        })

        const detach = () => {
            offMessage()
            offClose()
        }

        const iterator: AsyncIterableIterator<Out> = {
            [Symbol.asyncIterator]() {
                return iterator
            },
            next(): Promise<IteratorResult<Out>> {
                if (buffer.length > 0) {
                    return Promise.resolve({
                        value: buffer.shift() as Out,
                        done: false,
                    })
                }
                if (ended) {
                    detach()
                    if (endError) {
                        return Promise.reject(endError)
                    }
                    return Promise.resolve({ value: undefined, done: true })
                }
                return new Promise<IteratorResult<Out>>((resolve, reject) => {
                    waiting = { resolve, reject }
                })
            },
            return(): Promise<IteratorResult<Out>> {
                ended = true
                detach()
                return Promise.resolve({ value: undefined, done: true })
            },
        }
        return iterator
    }

    private emit<K extends SessionEventName>(
        event: K,
        payload: SessionEventMap[K],
    ): void {
        const set = this.listeners.get(event)
        if (!set || set.size === 0) {
            return
        }
        for (const fn of Array.from(set)) {
            ;(fn as SessionListener<K>)(payload)
        }
    }

    private setState(state: ConnectionState, attempt?: number): void {
        this._state = state
        this.emit('connection', attempt === undefined ? { state } : { state, attempt })
    }

    private openSocket(): Promise<WebSocket> {
        return new Promise<WebSocket>((resolve, reject) => {
            const ws = new this.WebSocketImpl(this.wsUrl)
            let settled = false
            ws.onopen = () => {
                if (settled) {
                    return
                }
                settled = true
                resolve(ws)
            }
            ws.onerror = () => {
                if (settled) {
                    return
                }
                settled = true
                reject(new ZvtesError(`WebSocket error connecting to ${this.wsUrl}`))
            }
            ws.onclose = () => {
                if (settled) {
                    return
                }
                settled = true
                reject(
                    new ZvtesError(
                        `WebSocket closed before opening ${this.wsUrl}`,
                    ),
                )
            }
        })
    }

    private attach(ws: WebSocket, after: number | undefined): void {
        this.ws = ws
        ws.onmessage = event => {
            if (ws !== this.ws) {
                return
            }
            const raw =
                typeof event.data === 'string' ?
                    event.data
                :   String(event.data)
            let msg: Out
            try {
                msg = JSON.parse(raw) as Out
            } catch (err) {
                this.emit(
                    'error',
                    new ZvtesError('Malformed JSON frame from server', {
                        cause: err,
                    }),
                )
                return
            }
            this.handleMessage(msg)
        }
        ws.onerror = () => {
            // Close always follows an unexpected error; handled in onclose.
        }
        ws.onclose = () => {
            if (ws !== this.ws) {
                return
            }
            this.ws = null
            this.pendingCommands = []
            this.rateLimitWatermark = 0
            if (this.closing || this._failure || this._over) {
                if (this._state !== 'closed') {
                    this.terminate(this._failure ?? undefined)
                }
                return
            }
            if (!this._joined && this.initialAfter == null) {
                this.terminate(new ZvtesError('WebSocket closed before joined'))
                return
            }
            if (!this.reconnectEnabled) {
                this.terminate(new ZvtesError('WebSocket connection closed'))
                return
            }
            void this.rejoinLoop()
        }
        const joinCmd: In =
            after === undefined ?
                { type: 'join', token: this.token }
            :   { type: 'join', token: this.token, after }
        ws.send(JSON.stringify(joinCmd))
    }

    private async rejoinLoop(): Promise<void> {
        this.clearRateLimitTimer()
        while (this.reconnectAttempt < this.reconnectDelaysMs.length) {
            const delay =
                this.reconnectDelaysMs[this.reconnectAttempt] ?? 1000
            this.reconnectAttempt++
            const attempt = this.reconnectAttempt
            this.setState('reconnecting', attempt)
            const waited = await this.sleepAbortable(delay)
            if (!waited || this.closing || this._over || this._failure) {
                return
            }
            let ws: WebSocket
            try {
                ws = await this.openSocket()
            } catch {
                if (this.checkGone && (await this.checkGone())) {
                    this.terminate(new GameGoneError(this.game))
                    return
                }
                continue
            }
            if (this.closing || this._over || this._failure) {
                ws.close()
                return
            }
            // Joined sessions (including spectators at `seq === 0`) resume via
            // `after` so missed broadcasts replay (`docs/protocol.md` §2).
            this.attach(ws, this._seq)
            if (
                this.queuedSettings.length > 0 &&
                ws.readyState === this.WebSocketImpl.OPEN
            ) {
                const queued = this.queuedSettings
                this.queuedSettings = []
                for (const { id, wire } of queued) {
                    this.recordPending({
                        id,
                        type: 'settings',
                        decision: this._decision?.decision,
                        wire,
                        expectsReply: this._decision !== null,
                    })
                    ws.send(wire)
                }
            }
            if (
                this.reconnectCommand &&
                ws.readyState === this.WebSocketImpl.OPEN
            ) {
                if (this.reconnectCommand.sent) {
                    this.resentIds.add(this.reconnectCommand.id)
                }
                this.reconnectCommand.sent = true
                this.recordPending({
                    id: this.reconnectCommand.id,
                    type: this.reconnectCommand.type,
                    decision: this.reconnectCommand.decision,
                    wire: this.reconnectCommand.wire,
                    expectsReply: true,
                })
                ws.send(this.reconnectCommand.wire)
            }
            if (this.ws === ws && !this.closing) {
                this.setState('open', attempt)
            }
            return
        }
        this.terminate(
            new ZvtesError('Connection lost: reconnect attempts exhausted'),
        )
    }

    private sleepAbortable(ms: number): Promise<boolean> {
        return new Promise<boolean>(resolve => {
            const timer = setTimeout(() => {
                this.reconnectCancel = null
                resolve(true)
            }, ms)
            this.reconnectCancel = () => {
                clearTimeout(timer)
                this.reconnectCancel = null
                resolve(false)
            }
        })
    }

    private handleMessage(msg: Out): void {
        this.reconnectAttempt = 0
        if (msg.type === 'joined') {
            this._seq = msg.seq
        } else if (msg.seq > 0) {
            this._seq = msg.seq
        }

        if (msg.reply_to != null) {
            this.dropPendingById(msg.reply_to)
        }

        if (msg.reply_to != null && this.pendingFeedback.has(msg.reply_to)) {
            const pending = this.pendingFeedback.get(msg.reply_to)!
            this.pendingFeedback.delete(msg.reply_to)
            clearTimeout(pending.timer)
            if (msg.type === 'noted') {
                this.emit('message', msg)
                this.emit('noted', msg)
                pending.resolve({
                    decision: msg.decision,
                    receipt: msg.receipt ?? null,
                })
                return
            }
            if (msg.type === 'error') {
                this.emit('message', msg)
                this.emit('protocol_error', msg)
                pending.reject(new WireProtocolError(msg, msg.reply_to))
                return
            }
        }

        // Reconnect resent a command the host already applied before the drop.
        if (
            msg.type === 'error' &&
            msg.reply_to != null &&
            this.resentIds.delete(msg.reply_to)
        ) {
            if (
                msg.error === 'stale' ||
                msg.error === 'not_your_turn' ||
                (msg.error === 'over' && msg.seq > 0)
            ) {
                this.clearedDecisions.delete(msg.reply_to)
                this.clearedOvers.delete(msg.reply_to)
                if (this.reconnectCommand?.id === msg.reply_to) {
                    this.reconnectCommand = null
                }
                return
            }
        }

        if (msg.type === 'error' && msg.error === 'rate_limited') {
            this.emit('message', msg)
            this.emit('protocol_error', msg)
            this.scheduleRateLimitRetry()
            return
        }

        if (msg.type === 'error' && msg.reply_to != null) {
            const saved = this.clearedDecisions.get(msg.reply_to)
            this.clearedDecisions.delete(msg.reply_to)
            // Refused commands leave game state unchanged (protocol.md §2).
            if (
                saved &&
                this._decision === null &&
                RECOVERABLE_DECISION_ERRORS.has(msg.error)
            ) {
                this._decision = saved
            }
            const savedOver = this.clearedOvers.get(msg.reply_to)
            this.clearedOvers.delete(msg.reply_to)
            if (
                savedOver &&
                this._over === null &&
                this._decision === null &&
                (RECOVERABLE_DECISION_ERRORS.has(msg.error) ||
                    msg.error === 'over' ||
                    msg.error === 'stale')
            ) {
                this._over = savedOver
            }
            if (this.reconnectCommand?.id === msg.reply_to) {
                this.reconnectCommand = null
            }
        }

        switch (msg.type) {
            case 'joined':
                this._joined = msg
                this._view = msg.view
                this._decision = null
                this._over = null
                this.clearedDecisions.clear()
                this.clearedOvers.clear()
                this.emit('message', msg)
                this.emit('joined', msg)
                break

            case 'events':
                if (msg.view) {
                    this._view = msg.view
                }
                for (const ev of msg.events) {
                    if (ev.kind === 'undone') {
                        this._decision = null
                        this._over = null
                        this.clearedDecisions.clear()
                        this.clearedOvers.clear()
                        let maxUndoId = 0
                        for (const c of this.pendingCommands) {
                            if (c.type === 'undo' && c.id > maxUndoId) {
                                maxUndoId = c.id
                            }
                        }
                        this.pendingCommands = this.pendingCommands.filter(
                            c =>
                                c.type !== 'undo' &&
                                !(!c.expectsReply && c.id < maxUndoId),
                        )
                        if (this.reconnectCommand?.type === 'undo') {
                            this.reconnectCommand = null
                        }
                    } else if (
                        ev.kind === 'decided' ||
                        ev.kind === 'auto_passed'
                    ) {
                        if (this._decision?.decision === ev.decision) {
                            this._decision = null
                        }
                        for (const [id, d] of this.clearedDecisions) {
                            if (d.decision <= ev.decision) {
                                this.clearedDecisions.delete(id)
                            }
                        }
                        let maxAckId = 0
                        for (const c of this.pendingCommands) {
                            if (
                                c.decision !== undefined &&
                                ev.decision >= c.decision &&
                                c.id > maxAckId
                            ) {
                                maxAckId = c.id
                            }
                        }
                        this.pendingCommands = this.pendingCommands.filter(
                            c =>
                                (c.decision === undefined ||
                                    ev.decision < c.decision) &&
                                !(!c.expectsReply && c.id < maxAckId),
                        )
                        if (
                            this.reconnectCommand &&
                            this.reconnectCommand.decision !== undefined &&
                            ev.decision >= this.reconnectCommand.decision
                        ) {
                            this.reconnectCommand = null
                        }
                    }
                }
                this.emit('message', msg)
                this.emit('events', msg)
                break

            case 'decision': {
                this._view = msg.view
                this._decision = msg
                this._over = null
                this.clearedDecisions.clear()
                this.clearedOvers.clear()
                let ackSettingsId = 0
                let maxAckId = 0
                for (const c of this.pendingCommands) {
                    if (
                        ackSettingsId === 0 &&
                        c.type === 'settings' &&
                        c.expectsReply &&
                        c.decision !== undefined &&
                        msg.decision >= c.decision
                    ) {
                        ackSettingsId = c.id
                        if (c.id > maxAckId) {
                            maxAckId = c.id
                        }
                    } else if (
                        c.type !== 'settings' &&
                        c.decision !== undefined &&
                        msg.decision > c.decision &&
                        c.id > maxAckId
                    ) {
                        maxAckId = c.id
                    }
                }
                this.pendingCommands = this.pendingCommands.filter(
                    c =>
                        c.id !== ackSettingsId &&
                        (c.type === 'settings' ||
                            c.decision === undefined ||
                            msg.decision <= c.decision) &&
                        !(!c.expectsReply && c.id < maxAckId),
                )
                if (
                    this.reconnectCommand &&
                    this.reconnectCommand.decision !== undefined &&
                    msg.decision > this.reconnectCommand.decision
                ) {
                    this.reconnectCommand = null
                }
                this.emit('message', msg)
                this.emit('decision', msg)
                break
            }

            case 'over':
                this._over = msg
                this._view = msg.view
                this._decision = null
                this.reconnectCommand = null
                this.pendingCommands = this.pendingCommands.filter(
                    c => c.type === 'feedback',
                )
                this.clearedDecisions.clear()
                this.clearedOvers.clear()
                this.emit('message', msg)
                this.emit('over', msg)
                break

            case 'noted':
                this.emit('message', msg)
                this.emit('noted', msg)
                break

            case 'presence':
                if (this._joined && this._joined.seats[msg.seat]) {
                    const seats = this._joined.seats.map((s, i) =>
                        i === msg.seat ? { ...s, connected: msg.connected } : s,
                    )
                    this._joined = { ...this._joined, seats }
                }
                this.emit('message', msg)
                this.emit('presence', msg)
                break

            case 'replay':
                this.emit('message', msg)
                this.emit('replay', msg)
                break

            case 'error':
                this.emit('message', msg)
                this.emit('protocol_error', msg)
                if (msg.error === 'seat_taken') {
                    this.terminate(new SeatTakenError(this.game))
                } else if (msg.error === 'not_joined') {
                    this.terminate(
                        new WireProtocolError(msg, msg.reply_to ?? null),
                    )
                } else if (msg.error === 'over' && msg.seq === 0) {
                    this.terminate(new GameGoneError(this.game))
                }
                break
        }
    }

    private recordPending(cmd: PendingCommand): void {
        this.pendingCommands.push(cmd)
        if (this.pendingCommands.length > 16) {
            this.pendingCommands.shift()
        }
    }

    private dropPendingById(id: number): void {
        this.pendingCommands = this.pendingCommands.filter(
            c => c.id !== id && !(!c.expectsReply && c.id < id),
        )
    }

    private scheduleRateLimitRetry(): void {
        // Server rejects `rate_limited` synchronously on the WS task, which can
        // overtake async game-thread replies for earlier accepted commands;
        // defer retry selection until the window elapses so accepted commands
        // have already drained from `pendingCommands`.
        const latest = this.pendingCommands.at(-1)
        if (latest && latest.id > this.rateLimitWatermark) {
            this.rateLimitWatermark = latest.id
        }
        if (this.rateLimitTimer !== null) {
            return
        }
        this.rateLimitTimer = setTimeout(() => {
            this.rateLimitTimer = null
            const watermark = this.rateLimitWatermark
            this.rateLimitWatermark = 0
            if (
                watermark === 0 ||
                !this.ws ||
                this.ws.readyState !== this.WebSocketImpl.OPEN
            ) {
                return
            }
            const toRetry = this.pendingCommands.filter(c => c.id <= watermark)
            this.pendingCommands = this.pendingCommands.filter(
                c => c.expectsReply || c.id > watermark,
            )
            for (const cmd of toRetry) {
                this.ws.send(cmd.wire)
            }
        }, this.rateLimitRetryMs)
    }

    private clearRateLimitTimer(): void {
        if (this.rateLimitTimer !== null) {
            clearTimeout(this.rateLimitTimer)
            this.rateLimitTimer = null
        }
    }

    private terminate(reason: globalThis.Error | undefined): void {
        this.closing = true
        this.reconnectCommand = null
        this.queuedSettings = []
        this.pendingCommands = []
        this.rateLimitWatermark = 0
        this.clearedDecisions.clear()
        this.clearedOvers.clear()
        this.resentIds.clear()
        this.clearRateLimitTimer()
        if (this.reconnectCancel) {
            this.reconnectCancel()
        }
        if (reason && !this._failure) {
            this._failure = reason
        }
        const ws = this.ws
        this.ws = null
        if (ws) {
            ws.onopen = null
            ws.onmessage = null
            ws.onerror = null
            ws.onclose = null
            try {
                ws.close()
            } catch {
                // Socket already closed.
            }
        }
        for (const [id, pending] of this.pendingFeedback) {
            clearTimeout(pending.timer)
            this.pendingFeedback.delete(id)
            pending.reject(reason ?? new ZvtesError('Session closed'))
        }
        if (this._state !== 'closed') {
            this.setState('closed')
            if (reason) {
                this.emit('error', reason)
            }
            this.emit('close', reason === undefined ? {} : { reason })
        }
    }
}
