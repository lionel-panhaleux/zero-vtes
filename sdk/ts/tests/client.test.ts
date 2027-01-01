import assert from 'node:assert/strict'
import { spawn, type ChildProcess } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { after, before, describe, it } from 'node:test'
import { fileURLToPath } from 'node:url'

import {
    ClaimError,
    DEFAULT_SERVER_URL,
    GameGoneError,
    HttpError,
    PROTOCOL_MAJOR,
    PROTOCOL_VERSION,
    SeatTakenError,
    SpecRefusedError,
    WireProtocolError,
    ZvtesClient,
    type CatalogEntry,
    type ConnectionState,
    type DecisionMessage,
    type GameSpec,
    type Out,
} from '@krcg/zvtes-client'

const HERE = dirname(fileURLToPath(import.meta.url))
const REPO_ROOT = resolve(HERE, '../../..')
const ADMIN_TOKEN = 'sdk-ts-test-admin-token'
const ADMIN_SHA256 = createHash('sha256').update(ADMIN_TOKEN).digest('hex')

function findServerBinary(): string {
    if (process.env.ZVTES_SERVER_BIN) {
        return process.env.ZVTES_SERVER_BIN
    }
    const candidates = [
        join(REPO_ROOT, 'target/ci/zvtes-server'),
        join(REPO_ROOT, 'target/debug/zvtes-server'),
        join(REPO_ROOT, 'target/release/zvtes-server'),
    ]
    for (const candidate of candidates) {
        if (existsSync(candidate)) {
            return candidate
        }
    }
    throw new Error(
        'zvtes-server binary not found; build with `cargo build -p zvtes-server --profile ci`',
    )
}

async function freePort(): Promise<number> {
    return new Promise<number>((resolvePort, reject) => {
        const srv = createServer()
        srv.unref()
        srv.on('error', reject)
        srv.listen(0, '127.0.0.1', () => {
            const addr = srv.address()
            if (!addr || typeof addr === 'string') {
                srv.close()
                reject(new Error('Failed to allocate ephemeral port'))
                return
            }
            const port = addr.port
            srv.close(() => resolvePort(port))
        })
    })
}

async function waitForHealth(client: ZvtesClient, child: ChildProcess): Promise<void> {
    const deadline = Date.now() + 15_000
    while (Date.now() < deadline) {
        if (child.exitCode !== null) {
            throw new Error(`zvtes-server exited early with code ${child.exitCode}`)
        }
        try {
            if (await client.health()) {
                return
            }
        } catch {
            // Server still binding.
        }
        await new Promise(r => setTimeout(r, 100))
    }
    throw new Error('Timed out waiting for local zvtes-server /health')
}

function soloSpec(decks: CatalogEntry[], overrides: Partial<GameSpec> = {}): GameSpec {
    return {
        time_limit: 8,
        client: '@krcg/zvtes-client test',
        seats: [0, 1, 2, 3].map(i => ({
            name: i === 0 ? 'Me' : `Bot ${i}`,
            deck: decks[(i * 4) % decks.length]![1],
            player:
                i === 0 ?
                    { type: 'human', settings: { text: true } }
                :   { type: 'bot', profile: 'aggro_bleed' },
        })),
        ...overrides,
    }
}

describe('@krcg/zvtes-client integration', () => {
    let serverProc: ChildProcess
    let recordsDir: string
    let client: ZvtesClient
    let decks: CatalogEntry[]
    let twoPlayerDecks: CatalogEntry[]

    before(async () => {
        const bin = findServerBinary()
        const port = await freePort()
        recordsDir = await mkdtemp(join(tmpdir(), 'zvtes-sdk-ts-'))
        const baseUrl = `http://127.0.0.1:${port}`
        serverProc = spawn(bin, [], {
            env: {
                ...process.env,
                ZVTES_LISTEN: `127.0.0.1:${port}`,
                ZVTES_RECORDS: recordsDir,
                ZVTES_GAMES_PER_HOUR: '1000',
                ZVTES_RATE: '200',
                ZVTES_ADMIN_SHA256: ADMIN_SHA256,
            },
            stdio: ['ignore', 'pipe', 'pipe'],
        })
        client = new ZvtesClient({ baseUrl })
        await waitForHealth(client, serverProc)
        decks = await client.catalog()
        twoPlayerDecks = await client.catalog(2)
    })

    after(async () => {
        if (serverProc && serverProc.exitCode === null) {
            serverProc.kill('SIGTERM')
            await new Promise<void>(resolveExit => {
                const timer = setTimeout(() => {
                    serverProc.kill('SIGKILL')
                    resolveExit()
                }, 3000)
                serverProc.once('exit', () => {
                    clearTimeout(timer)
                    resolveExit()
                })
            })
        }
        if (recordsDir) {
            await rm(recordsDir, { recursive: true, force: true })
        }
    })

    it('exposes server metadata, catalog, cards, and deck checks', async () => {
        // Verify fetch is never invoked with `this === ZvtesClient` (browsers
        // throw `TypeError: Illegal invocation` on bound `Window.fetch`).
        let sawReceiver: unknown = 'unset'
        const strictClient = new ZvtesClient({
            baseUrl: client.baseUrl,
            fetch: function (
                this: unknown,
                input: RequestInfo | URL,
                init?: RequestInit,
            ) {
                sawReceiver = this
                return globalThis.fetch(input, init)
            },
        })
        assert.equal(await strictClient.health(), true)
        assert.equal(sawReceiver, undefined)

        assert.equal(await client.health(), true)

        const ver = await client.version()
        assert.equal(ver.protocol, PROTOCOL_VERSION)
        assert.ok(ver.engine.length > 0)
        assert.ok(ver.profiles.includes('aggro_bleed'))
        assert.deepEqual(ver.limits.seats, [2, 5])
        assert.deepEqual(ver.limits.humans, [1, 5])

        assert.ok(decks.length > 0)
        assert.ok(twoPlayerDecks.length > 0)

        const described = await client.catalogDecks()
        assert.deepEqual(
            described.map(d => d.name),
            decks.map(([name]) => name),
        )
        const winners = described.filter(d => d.kind === 'twda')
        assert.ok(winners.length > 0)
        assert.ok(
            winners.every(
                d => d.twda && d.event && /^\d{4}-\d{2}-\d{2}$/.test(d.date ?? ''),
            ),
        )

        // No ZVTES_DECKS configured on the local test server -> 404 -> null.
        assert.equal(await client.taughtDecks(), null)

        const cards = await client.cards()
        assert.ok(cards.length > 4000)
        const nameById = new Map<number, string>(cards)
        const namedDeck: Record<string, number> = {}
        for (const [id, count] of Object.entries(decks[0]![1])) {
            const name = nameById.get(Number(id))
            assert.ok(name, `missing card name for ${id}`)
            namedDeck[name] = count
        }

        const ok = await client.checkDeck(namedDeck)
        assert.deepEqual(ok, { playable: true })

        const bad = await client.checkDeck({ ...namedDeck, '299999': 1 })
        assert.equal(bad.playable, false)
        assert.equal(bad.refusal.error, 'unsupported')
        assert.ok(bad.refusal.cards.includes('299999'))
    })

    it('rejects invalid specs, enforces one-time claims, and checks liveness', async () => {
        const base = soloSpec(decks)

        await assert.rejects(
            client.createGame({
                ...base,
                seats: base.seats.map(s => ({
                    ...s,
                    player: { type: 'bot', profile: 'aggro_bleed' },
                })),
            }),
            err => err instanceof SpecRefusedError && err.refusal.error === 'humans',
        )

        await assert.rejects(
            client.createGame({
                ...base,
                seats: [...base.seats, base.seats[1]!, base.seats[2]!],
            }),
            err => err instanceof SpecRefusedError && err.refusal.error === 'seats',
        )

        await assert.rejects(
            client.createGame({
                ...base,
                seats: base.seats.map((s, i) =>
                    i === 0 ? { ...s, deck: { ...s.deck, '299999': 1 } } : s,
                ),
            }),
            err =>
                err instanceof SpecRefusedError &&
                err.refusal.error === 'unsupported' &&
                err.refusal.cards.includes('299999'),
        )

        assert.equal(await client.isGameLive('no-such-game'), false)
        await assert.rejects(
            client.claimSeat('no-such-game', 'nope'),
            err => err instanceof ClaimError && err.reason === 'not_found',
        )
        await assert.rejects(
            client.connect('no-such-game', 'nope'),
            err => err instanceof GameGoneError && err.game === 'no-such-game',
        )

        const created = await client.createGame(base)
        assert.equal(await client.isGameLive(created.game), true)

        // Sending before connect() must throw rather than silently drop.
        const idleSession = client.session(created.game, 'unused')
        assert.throws(
            () => idleSession.settings({ prompt_mode: 'smart' }),
            /idle/,
        )

        await assert.rejects(
            client.claimSeat(created.game, 'wrong-claim'),
            err => err instanceof ClaimError && err.reason === 'invalid',
        )

        const claimed = await client.claimSeat(created.game, created.seats[0]!.claim)
        assert.equal(claimed.game, created.game)
        assert.equal(claimed.seat, 0)
        assert.ok(claimed.token.length > 0)

        await assert.rejects(
            client.claimSeat(created.game, created.seats[0]!.claim),
            err => err instanceof ClaimError && err.reason === 'already_claimed',
        )

        await assert.rejects(
            client.connect(created.game, 'wrong-token'),
            err =>
                err instanceof WireProtocolError &&
                err.wire.error === 'not_joined',
        )

        const session = await client.connect(created.game, claimed.token)
        session.leave()
        await session.waitFor(m => m.type === 'over', 5000)
        session.close()
    })

    it('plays a full solo game with settings, undo, feedback, and record fetch', async () => {
        const askedSeed = '00000000000000000000000000012345'
        const { created, claim, session } = await client.createAndJoin(
            soloSpec(decks, { seed: askedSeed, time_limit: 8 }),
        )

        assert.equal(session.joined?.protocol, PROTOCOL_VERSION)
        assert.equal(session.seat, 0)
        assert.equal(session.spectator, false)
        assert.ok(session.view !== null)

        // Mid-game record is refused with 409 to prevent reading hidden cards.
        await assert.rejects(
            client.gameRecord(created.game, claim.token),
            err => err instanceof HttpError && err.status === 409,
        )

        const first = await session.waitForDecision(5000)
        assert.ok(first !== null)
        assert.ok(first.options.length > 0)
        assert.ok(first.options[0]!.text, 'text setting should populate option text')

        // Settings patch resends the pending decision under the new settings.
        const resentPromise = session.waitFor(
            (m): m is DecisionMessage =>
                m.type === 'decision' && m.decision === first.decision,
            5000,
        )
        session.settings({
            prompt_mode: 'smart',
            stops: { minion_phase: 'stop' },
        })
        const resent = await resentPromise
        assert.equal(resent.decision, first.decision)

        // A refused command leaves game state unchanged and restores decision.
        const badOptionErr = session.waitFor(
            m => m.type === 'error' && m.error === 'option',
            5000,
        )
        session.answer(resent.decision, 999_999)
        await badOptionErr
        assert.equal(session.decision?.decision, resent.decision)
        const restored = await session.waitForDecision(1000)
        assert.equal(restored?.decision, resent.decision)

        // Answer one decision, then test undo when offered on the next.
        session.answer(resent.decision, resent.options[0]!.index)
        let pending = await session.waitForDecision(5000)
        let didUndo = false
        let notedMid: number | null = null
        let decisions = 1

        while (pending) {
            if (!didUndo && pending.undo) {
                const undonePromise = session.waitFor(
                    m =>
                        m.type === 'events' &&
                        m.events.some(e => e.kind === 'undone'),
                    5000,
                )
                session.undo(pending.decision)
                await undonePromise
                didUndo = true
                pending = await session.waitForDecision(5000)
                continue
            }
            if (notedMid === null && decisions === 2) {
                notedMid = await session.feedback('mid-game sdk feedback')
                assert.equal(notedMid, pending.decision)
            }
            session.answer(pending.decision, pending.options[0]!.index)
            decisions++
            pending = await session.waitForDecision(10_000)
        }

        assert.ok(session.over !== null)
        assert.equal(didUndo, true, 'expected at least one undoable decision')
        assert.ok(notedMid !== null)

        // Feedback remains valid after game over (docs/protocol.md §4) and
        // returns an anonymous per-report receipt for operator reply lookup.
        const notedAfter = await session.feedbackWithReceipt(
            'post-game sdk feedback',
        )
        assert.ok(notedAfter.decision >= notedMid)
        assert.ok(
            notedAfter.receipt !== null &&
                /^[0-9a-f]{32}$/.test(notedAfter.receipt),
            `expected 32-char hex receipt, got ${notedAfter.receipt}`,
        )

        session.close()

        const record = await client.gameRecord(created.game, claim.token)
        assert.ok(record.result !== null && record.result !== undefined)
        assert.notEqual(record.spec.seed, askedSeed)
        const feedbacks = record.entries.filter(e => e.type === 'feedback')
        assert.equal(feedbacks.length, 2)
        assert.equal(JSON.stringify(record).includes(notedAfter.receipt), false)

        // Batch reply lookup via sdk/ts: empty before reply, returns reply
        // after operator posts via POST /admin/feedback/{id}/reply.
        assert.deepEqual(await client.feedbackReplies([]), [])
        assert.deepEqual(
            await client.feedbackReplies([notedAfter.receipt, 'unknown']),
            [],
        )
        const adminListRes = await fetch(`${client.baseUrl}/admin/feedback`, {
            headers: { authorization: `Bearer ${ADMIN_TOKEN}` },
        })
        assert.equal(adminListRes.status, 200)
        const adminList = (await adminListRes.json()) as Array<{
            id: string
            game: string
            text: string
            has_receipt: boolean
            reply?: string
        }>
        const postRow = adminList.find(
            r => r.game === created.game && r.text === 'post-game sdk feedback',
        )
        assert.ok(postRow !== undefined && postRow.has_receipt === true)

        const postReplyRes = await fetch(
            `${client.baseUrl}/admin/feedback/${encodeURIComponent(postRow.id)}/reply`,
            {
                method: 'POST',
                headers: {
                    authorization: `Bearer ${ADMIN_TOKEN}`,
                    'content-type': 'application/json',
                },
                body: JSON.stringify({ reply: 'Thanks — fixed on main.' }),
            },
        )
        assert.equal(postReplyRes.status, 200)

        const replies = await client.feedbackReplies([
            notedAfter.receipt,
            'unknown',
        ])
        assert.equal(replies.length, 1)
        assert.equal(replies[0]!.receipt, notedAfter.receipt)
        assert.equal(replies[0]!.reply, 'Thanks — fixed on main.')
        assert.equal(replies[0]!.decision, notedAfter.decision)
        assert.ok(replies[0]!.replied_at > 0)

        const specRecord = await client.gameRecord(
            created.game,
            created.spectator_token,
        )
        assert.equal(specRecord.entries.length, record.entries.length)

        // Admin token keeps the requested seed.
        const fixed = await client.createAndJoin(
            soloSpec(decks, { seed: askedSeed, time_limit: 4 }),
            { adminToken: ADMIN_TOKEN },
        )
        fixed.session.leave()
        await fixed.session.waitFor(m => m.type === 'over', 5000)
        fixed.session.close()
        const fixedRecord = await client.gameRecord(
            fixed.created.game,
            fixed.claim.token,
        )
        assert.equal(fixedRecord.spec.seed, askedSeed)
    })

    it('supports after-seq resume, auto-reconnect on drop, and seat_taken', async () => {
        const { created, claim, session } = await client.createAndJoin(
            soloSpec(decks, { time_limit: 30 }),
        )

        for (let i = 0; i < 4; i++) {
            const d = await session.waitForDecision(5000)
            assert.ok(d !== null)
            session.answer(d.decision, d.options[0]!.index)
        }
        const pending = await session.waitForDecision(5000)
        assert.ok(pending !== null)
        const lastSeq = session.seq
        assert.ok(lastSeq > 4)
        session.close()

        // Resume with exact last seq: nothing resent, pending decision still open.
        const resumed = client.session(created.game, claim.token, {
            after: lastSeq,
        })
        const missed: Out[] = []
        resumed.on('message', m => missed.push(m))
        const joinedRes = await resumed.connect()
        assert.equal(joinedRes, null)
        await new Promise(r => setTimeout(r, 150))
        assert.equal(missed.length, 0)

        resumed.answer(pending.decision, pending.options[0]!.index)
        const nextDecision = await resumed.waitForDecision(5000)
        assert.ok(nextDecision !== null)
        assert.equal(missed[0]?.seq, lastSeq + 1)
        const afterResumeSeq = resumed.seq
        resumed.close()

        // Resume after an older seq: replays exactly the missed messages in order.
        const replayFrom = afterResumeSeq - 3
        const catchup = client.session(created.game, claim.token, {
            after: replayFrom,
        })
        const replayed: Out[] = []
        catchup.on('message', m => replayed.push(m))
        await catchup.connect()
        await catchup.waitFor(m => m.seq === afterResumeSeq, 5000)
        assert.deepEqual(
            replayed.map(m => m.seq),
            [replayFrom + 1, replayFrom + 2, replayFrom + 3],
        )
        catchup.close()

        // Auto-reconnect on an abrupt socket drop preserves seq continuity.
        let latestSocket: WebSocket | null = null
        class TrackingWebSocket extends globalThis.WebSocket {
            constructor(url: string | URL, protocols?: string | string[]) {
                super(url, protocols)
                latestSocket = this
            }
        }
        const auto = await client.connect(created.game, claim.token, {
            WebSocket: TrackingWebSocket,
            reconnectDelaysMs: [80, 150, 250],
        })
        const beforeDropDecision = await auto.waitForDecision(5000)
        assert.ok(beforeDropDecision !== null)
        const states: ConnectionState[] = []
        auto.on('connection', ({ state }) => states.push(state))
        const unexpectedErrors: string[] = []
        auto.on('protocol_error', err => unexpectedErrors.push(err.error))

        // Drop mid-flight after sending answer: host already applied it before
        // drop, reconnect resends it, and duplicate `stale` is suppressed.
        const reconnected1 = new Promise<void>(resolveReconnect => {
            const off = auto.on('connection', ({ state }) => {
                if (state === 'open') {
                    off()
                    resolveReconnect()
                }
            })
        })
        const afterDrop1Promise = auto.waitFor(
            (m): m is DecisionMessage =>
                m.type === 'decision' &&
                m.decision > beforeDropDecision.decision,
            5000,
        )
        auto.answer(
            beforeDropDecision.decision,
            beforeDropDecision.options[0]!.index,
        )
        assert.ok(latestSocket !== null)
        ;(latestSocket as WebSocket).close()
        await reconnected1
        const afterDrop1 = await afterDrop1Promise
        assert.ok(states.includes('reconnecting'))
        assert.equal(auto.state, 'open')
        assert.deepEqual(unexpectedErrors, [])

        // Commands queued while `reconnecting` (`settings` + `answer`) flush
        // automatically once the socket reopens.
        const enteredReconnecting = new Promise<void>(resolveRec => {
            const off = auto.on('connection', ({ state }) => {
                if (state === 'reconnecting') {
                    off()
                    resolveRec()
                }
            })
        })
        const reconnected2 = new Promise<void>(resolveReconnect => {
            const off = auto.on('connection', ({ state }) => {
                if (state === 'open') {
                    off()
                    resolveReconnect()
                }
            })
        })
        ;(latestSocket as WebSocket).close()
        await enteredReconnecting
        assert.throws(() => auto.send({ type: 'feedback', text: 'nope' }))
        auto.settings({ prompt_mode: 'smart' })
        auto.answer(afterDrop1.decision, afterDrop1.options[0]!.index)
        await reconnected2
        const afterDrop2 = await auto.waitFor(
            (m): m is DecisionMessage =>
                m.type === 'decision' && m.decision > afterDrop1.decision,
            5000,
        )
        assert.ok(afterDrop2.decision > afterDrop1.decision)
        assert.deepEqual(unexpectedErrors, [])

        // Second connection on the same seat evicts the first with SeatTakenError.
        const takenError = new Promise<globalThis.Error>(resolveErr => {
            auto.once('error', resolveErr)
        })
        const takeover = await client.connect(created.game, claim.token)
        const err = await takenError
        assert.ok(err instanceof SeatTakenError)
        assert.equal(auto.state, 'closed')
        assert.equal(takeover.state, 'open')

        takeover.leave()
        await takeover.waitFor(m => m.type === 'over', 5000)
        takeover.close()
    })

    it('delivers 3.1.0 presence notifications to seats and spectators and supports async iteration', async () => {
        const spec: GameSpec = {
            time_limit: 20,
            client: '@krcg/zvtes-client multi-human test',
            seats: [
                {
                    name: 'Alice',
                    deck: twoPlayerDecks[0]![1],
                    player: { type: 'human' },
                },
                {
                    name: 'Bob',
                    deck: twoPlayerDecks[1]![1],
                    player: { type: 'human' },
                },
            ],
        }
        const created = await client.createGame(spec)
        assert.equal(created.seats.length, 2)

        const claim0 = await client.claimSeat(created.game, created.seats[0]!.claim)
        const claim1 = await client.claimSeat(created.game, created.seats[1]!.claim)

        // Spectator joining before any broadcast (seq 0) drops and misses
        // seat 0's join, then auto-reconnects with `after: 0` to replay it.
        let specSocket: WebSocket | null = null
        class SpecTrackingSocket extends globalThis.WebSocket {
            constructor(url: string | URL, protocols?: string | string[]) {
                super(url, protocols)
                specSocket = this
            }
        }
        const spectator = await client.connect(
            created.game,
            created.spectator_token,
            {
                WebSocket: SpecTrackingSocket,
                reconnectDelaysMs: [120, 200],
            },
        )
        let seat0: Awaited<ReturnType<ZvtesClient['connect']>> | null = null
        let seat1: Awaited<ReturnType<ZvtesClient['connect']>> | null = null
        try {
            assert.equal(spectator.spectator, true)
            assert.equal(spectator.seat, null)
            assert.equal(spectator.seq, 0)
            assert.equal(spectator.joined?.seats[0]?.connected, false)
            assert.equal(spectator.joined?.seats[1]?.connected, false)

            const specSeesAliceJoin = spectator.waitFor(
                m =>
                    m.type === 'presence' &&
                    m.seat === 0 &&
                    m.connected === true,
                5000,
            )
            assert.ok(specSocket !== null)
            ;(specSocket as WebSocket).close()
            seat0 = await client.connect(created.game, claim0.token)
            await specSeesAliceJoin
            assert.equal(spectator.joined?.seats[0]?.connected, true)

            const specSeesBobJoin = spectator.waitFor(
                m =>
                    m.type === 'presence' &&
                    m.seat === 1 &&
                    m.connected === true,
                5000,
            )
            const seat0SeesBobJoin = seat0.waitFor(
                m =>
                    m.type === 'presence' &&
                    m.seat === 1 &&
                    m.connected === true,
                5000,
            )
            seat1 = await client.connect(created.game, claim1.token)
            await Promise.all([seat0SeesBobJoin, specSeesBobJoin])
            assert.equal(seat0.joined?.seats[1]?.connected, true)
            assert.equal(spectator.joined?.seats[1]?.connected, true)

            const seat0SeesBobLeave = seat0.waitFor(
                m =>
                    m.type === 'presence' &&
                    m.seat === 1 &&
                    m.connected === false,
                5000,
            )
            const specSeesBobLeave = spectator.waitFor(
                m =>
                    m.type === 'presence' &&
                    m.seat === 1 &&
                    m.connected === false,
                5000,
            )
            seat1.close()
            await Promise.all([seat0SeesBobLeave, specSeesBobLeave])
            assert.equal(seat0.joined?.seats[1]?.connected, false)

            // Async iterator receives live frames until over.
            const observed: Out[] = []
            const iterDone = (async () => {
                for await (const msg of spectator) {
                    observed.push(msg)
                    if (msg.type === 'over') {
                        break
                    }
                }
            })()
            seat0.leave()
            await iterDone
            assert.equal(observed.at(-1)?.type, 'over')
        } finally {
            seat1?.close()
            seat0?.close()
            spectator.close()
        }
    })

    it('retries commands transparently on rate_limited', async () => {
        const bin = findServerBinary()
        const port = await freePort()
        const dir = await mkdtemp(join(tmpdir(), 'zvtes-sdk-rate-'))
        const proc = spawn(bin, [], {
            env: {
                ...process.env,
                ZVTES_LISTEN: `127.0.0.1:${port}`,
                ZVTES_RECORDS: dir,
                ZVTES_GAMES_PER_HOUR: '100',
                ZVTES_RATE: '2',
                ZVTES_RATE_WINDOW_MS: '250',
            },
            stdio: ['ignore', 'pipe', 'pipe'],
        })
        let rateSession: { close(): void } | null = null
        try {
            const limited = new ZvtesClient({
                baseUrl: `http://127.0.0.1:${port}`,
            })
            await waitForHealth(limited, proc)
            const { created, claim, session } = await limited.createAndJoin(
                soloSpec(decks, { time_limit: 20 }),
                { rateLimitRetryMs: 280, reconnect: false },
            )
            rateSession = session
            let sawRateLimit = false
            session.on('protocol_error', err => {
                if (err.error === 'rate_limited') {
                    sawRateLimit = true
                }
            })

            // join (1) + answer 1 (2) + answer 2 (3 -> rate_limited -> retried).
            for (let i = 0; i < 3; i++) {
                const d = await session.waitForDecision(5000)
                assert.ok(d !== null)
                session.answer(d.decision, d.options[0]!.index)
            }
            const next = await session.waitForDecision(5000)
            assert.ok(next !== null)
            assert.equal(sawRateLimit, true)

            // Fresh window: settings (1) + answer (2) + feedback (3 -> rate_limited).
            await new Promise(r => setTimeout(r, 300))
            session.settings({ prompt_mode: 'smart' })
            const afterSettings = await session.waitForDecision(5000)
            assert.ok(afterSettings !== null)
            session.answer(
                afterSettings.decision,
                afterSettings.options[0]!.index,
            )
            const notedFirst = await session.feedback('rate-limited report')
            assert.ok(notedFirst >= afterSettings.decision)

            // Wait for fresh window, consume 2 slots with settings, then send
            // answer + feedback in the same tick so BOTH hit rate_limited.
            await new Promise(r => setTimeout(r, 300))
            const burstDecision = await session.waitForDecision(5000)
            assert.ok(burstDecision !== null)
            session.settings({ prompt_mode: 'all' })
            session.settings({ prompt_mode: 'smart' })
            session.answer(
                burstDecision.decision,
                burstDecision.options[0]!.index,
            )
            const burstFeedback = session.feedback('burst report')
            const [afterBurst, notedBurst] = await Promise.all([
                session.waitFor(
                    (m): m is DecisionMessage =>
                        m.type === 'decision' &&
                        m.decision > burstDecision.decision,
                    5000,
                ),
                burstFeedback,
            ])
            assert.ok(afterBurst.decision > burstDecision.decision)
            assert.ok(notedBurst >= burstDecision.decision)

            // Straddling-window case: answer hits rate_limited, then a later
            // feedback succeeds before the retry timer fires; FIFO tracking
            // must still retry the earlier answer rather than stalling.
            await new Promise(r => setTimeout(r, 300))
            const straddleDecision = await session.waitForDecision(5000)
            assert.ok(straddleDecision !== null)
            session.settings({ prompt_mode: 'all' })
            session.settings({ prompt_mode: 'smart' })
            const sawAnswerLimit = session.waitFor(
                m => m.type === 'error' && m.error === 'rate_limited',
                5000,
            )
            session.answer(
                straddleDecision.decision,
                straddleDecision.options[0]!.index,
            )
            await sawAnswerLimit
            const afterStraddlePromise = session.waitFor(
                (m): m is DecisionMessage =>
                    m.type === 'decision' &&
                    m.decision > straddleDecision.decision,
                5000,
            )
            const straddleNoted = await session.feedback('straddle report')
            const afterStraddle = await afterStraddlePromise
            assert.ok(straddleNoted >= straddleDecision.decision)
            assert.ok(afterStraddle.decision > straddleDecision.decision)

            // Superseded off-turn `settings` must be pruned when a later
            // on-turn `settings` is acknowledged by `decision`, so a later
            // `rate_limited` retry never reverts the newer setting.
            await new Promise(r => setTimeout(r, 300))
            const nextDecPromise = session.waitFor(
                (m): m is DecisionMessage =>
                    m.type === 'decision' &&
                    m.decision > afterStraddle.decision,
                5000,
            )
            session.answer(
                afterStraddle.decision,
                afterStraddle.options[0]!.index,
            )
            // Sent right after `answer` while `_decision === null` (off-turn).
            session.settings({ prompt_mode: 'smart' })
            const nextDec = await nextDecPromise

            await new Promise(r => setTimeout(r, 300))
            const newerAck = session.waitFor(
                (m): m is DecisionMessage =>
                    m.type === 'decision' && m.decision === nextDec.decision,
                5000,
            )
            session.settings({ prompt_mode: 'all' })
            await newerAck
            session.settings({ prompt_mode: 'all' })
            const afterSuperseded = await session.feedback('post-settings')
            assert.ok(afterSuperseded >= nextDec.decision)

            session.leave()
            await session.waitFor(m => m.type === 'over', 5000)

            const rec = await limited.gameRecord(created.game, claim.token)
            const settingsEntries = rec.entries.filter(
                e => e.type === 'settings',
            )
            assert.equal(
                settingsEntries.at(-1)?.settings.prompt_mode,
                'all',
                'superseded off-turn settings must not replay over newer setting',
            )
        } finally {
            rateSession?.close()
            if (proc.exitCode === null) {
                proc.kill('SIGTERM')
                await new Promise<void>(r => {
                    const timer = setTimeout(() => {
                        proc.kill('SIGKILL')
                        r()
                    }, 3000)
                    proc.once('exit', () => {
                        clearTimeout(timer)
                        r()
                    })
                })
            }
            await rm(dir, { recursive: true, force: true })
        }
    })

    it('supports pinned /v3 and unprefixed routes across HTTP, WebSocket, and contract endpoints', async () => {
        assert.equal(PROTOCOL_MAJOR, '3')
        assert.equal(DEFAULT_SERVER_URL, 'https://engine.krcg.org/v3')

        const prefix = `/v${PROTOCOL_MAJOR}`
        const v3 = new ZvtesClient({ baseUrl: `${client.baseUrl}${prefix}` })
        assert.equal(
            v3.wsUrl('g1'),
            `${client.baseUrl.replace(/^http/, 'ws')}${prefix}/games/g1/ws`,
        )

        // Root redirects stay within their mount (`/docs` vs `/v3/docs`).
        for (const [path, want] of [
            ['/', '/docs'],
            [prefix, `${prefix}/docs`],
            [`${prefix}/`, `${prefix}/docs`],
        ] as const) {
            const res = await fetch(`${client.baseUrl}${path}`, {
                redirect: 'manual',
            })
            assert.equal(res.status, 303, path)
            assert.equal(res.headers.get('location'), want, path)
        }

        // Docs, OpenAPI, JSON Schema, and TypeScript contract endpoints match
        // identically on both unprefixed and `/v3` mounts.
        for (const suffix of [
            '/docs',
            '/openapi.json',
            '/schema.json',
            '/protocol.ts',
        ]) {
            const [r0, r1] = await Promise.all([
                fetch(`${client.baseUrl}${suffix}`),
                fetch(`${client.baseUrl}${prefix}${suffix}`),
            ])
            assert.equal(r0.status, 200, suffix)
            assert.equal(r1.status, 200, `${prefix}${suffix}`)
            const [t0, t1] = await Promise.all([r0.text(), r1.text()])
            assert.equal(t0, t1, `${suffix} mismatch`)
        }

        const oa = (await (
            await fetch(`${client.baseUrl}${prefix}/openapi.json`)
        ).json()) as { servers: Array<{ url: string }> }
        assert.equal(oa.servers[0]?.url, 'https://engine.krcg.org/v3')
        assert.equal(oa.servers[1]?.url, 'https://engine.krcg.org')

        // Full HTTP + WebSocket + record flow through `/v3/...`.
        assert.equal(await v3.health(), true)
        const ver = await v3.version()
        assert.equal(ver.protocol, PROTOCOL_VERSION)
        const v3Decks = await v3.catalog()
        assert.equal(v3Decks.length, decks.length)
        assert.deepEqual(await v3.checkDeck(v3Decks[0]![1]), { playable: true })

        const { created, claim, session } = await v3.createAndJoin(
            soloSpec(v3Decks),
        )
        try {
            assert.equal(session.joined?.protocol, PROTOCOL_VERSION)
            const dec = await session.waitForDecision(5000)
            assert.ok(dec !== null)
            assert.equal(await v3.isGameLive(created.game), true)
            assert.equal(await client.isGameLive(created.game), true)
            session.leave()
            await session.waitFor(m => m.type === 'over', 5000)
        } finally {
            session.close()
        }

        const [recV3, recAlias] = await Promise.all([
            v3.gameRecord(created.game, claim.token),
            client.gameRecord(created.game, claim.token),
        ])
        assert.deepEqual(recV3, recAlias)
    })

    it('supports solo undo after natural game-over and continues playing', async () => {
        const { created, claim, session } = await client.createAndJoin(
            soloSpec(decks, { time_limit: 2 }),
        )
        try {
            let pending = await session.waitForDecision(5000)
            let lastHumanDecision: number | null = null
            while (pending) {
                lastHumanDecision = pending.decision
                session.answer(pending.decision, pending.options[0]!.index)
                pending = await session.waitForDecision(10_000)
            }
            assert.ok(lastHumanDecision !== null)
            assert.ok(session.over !== null)
            assert.equal(session.over.reason.type, 'time_limit')
            assert.equal(session.over.undo, true)
            assert.equal(typeof session.over.decision, 'number')

            // Undo without args uses `over.decision` and clears `over`.
            const undonePromise = session.waitFor(
                m =>
                    m.type === 'events' &&
                    m.events.some(e => e.kind === 'undone'),
                5000,
            )
            session.undo()
            assert.equal(session.over, null)
            await undonePromise
            const restored = await session.waitForDecision(5000)
            assert.ok(restored !== null)
            assert.equal(restored.decision, lastHumanDecision)

            // Reopened game refuses `/record` again with 409.
            await assert.rejects(
                client.gameRecord(created.game, claim.token),
                err => err instanceof HttpError && err.status === 409,
            )

            // Finish the reopened game and check `Entry::Undo` is recorded.
            let next: DecisionMessage | null = restored
            while (next) {
                session.answer(next.decision, next.options[0]!.index)
                next = await session.waitForDecision(10_000)
            }
            assert.ok(session.over !== null)
        } finally {
            session.close()
        }

        const record = await client.gameRecord(created.game, claim.token)
        assert.ok(record.result !== null && record.result !== undefined)
        assert.ok(record.entries.some(e => e.type === 'undo'))
    })
})
