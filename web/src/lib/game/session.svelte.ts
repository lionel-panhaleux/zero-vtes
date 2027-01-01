import {
  ZvtesClient,
  type Card,
  type ConnectionState,
  type Decision,
  type DecisionMessage,
  type Event,
  type EventsMessage,
  type GameSpec,
  type JoinedMessage,
  type OptionView,
  type OverMessage,
  type SlotRef,
  type TableView,
  type ZoneRef,
  type ZvtesSession,
} from '@krcg/zvtes-client'
import { CLIENT_TAG, ENGINE_SERVER_URL } from '../config'
import { getLocale, t } from '../i18n'
import { formatFeedbackExcerpt, saveFeedbackReceipt } from './feedback'
import {
  clickBoardCopy,
  clickHandCard,
  clickSeat,
  clickUncontrolledSlot,
  computeInteraction,
  createPendingRiderBurnPool,
  dropCardOnCopy,
  dropCardOnSeat,
  getInfluenceSlotActions,
  matchPendingRiderBurnPool,
  reconcileHandOrder,
  reorderHandOrder,
  resolveLoupeSubject,
  selectModePill,
  selectNonHandPlay,
  selectStoredPlay,
  toHandOrderEntries,
  updateActionCards,
  updateCombatPressState,
  type ActionPlayedCard,
  type CombatPressState,
  type HandOrderEntry,
  type InteractionHighlights,
  type LoupeSubject,
  type ModePill,
  type NarrowResult,
  type PendingRiderBurnPool,
  type StagedFilter,
} from './interaction'
import {
  ZERO_DECISION_BEAT_MS,
  appendEventsToLog,
  indexTableViewCopies,
  loadPlaybackSpeed,
  paceDelayForEvents,
  paceForEvents,
  savePlaybackSpeed,
  scalePaceDelay,
  type CopyDirectory,
  type LogEntry,
  type PaceFeatured,
  type PacePreserveScope,
  type PlaybackSpeed,
  type PlaybackSpeedStorageLike,
} from './log'

export type { LoupeSubject }

export interface ZonePopoverState {
  seat: number
  zone: 'ash_heap' | 'removed' | 'hand' | 'attachments' | 'stored'
  minionCopy?: number
  hostCopy?: number
}

export interface AnchorRect {
  left: number
  top: number
  width: number
  height: number
}

type QueuedFrame =
  | { kind: 'events'; msg: EventsMessage }
  | { kind: 'decision'; msg: DecisionMessage }
  | { kind: 'over'; msg: OverMessage }

function toAnchorRect(rect: DOMRect | AnchorRect | null | undefined): AnchorRect | null {
  if (!rect) return null
  return { left: rect.left, top: rect.top, width: rect.width, height: rect.height }
}

export class GameController {
  readonly client: ZvtesClient
  private session: ZvtesSession | null = null
  private lastCredentials: { game: string; token: string } | null = null
  private unsubs: Array<() => void> = []

  private frameQueue: QueuedFrame[] = []
  private paceTimer: ReturnType<typeof setTimeout> | null = null
  private pendingTransfers: { slot: SlotRef; remaining: number } | null = null
  private pendingRiderBurnPool: PendingRiderBurnPool | null = null
  private copyDirectory: CopyDirectory = new Map()

  connectionState = $state<ConnectionState>('idle')
  joined = $state<JoinedMessage | null>(null)
  view = $state<TableView | null>(null)
  decision = $state<Decision | null>(null)
  over = $state<OverMessage | null>(null)
  private logFrames = $state<Array<{ events: Event[]; pressContinue: boolean }>>([])
  private fixtureLog = $state<LogEntry[] | null>(null)
  readonly log: LogEntry[] = $derived.by(() => {
    void getLocale()
    if (this.fixtureLog !== null) return this.fixtureLog
    let entries: LogEntry[] = []
    for (const frame of this.logFrames) {
      entries = appendEventsToLog(entries, frame.events, {
        copies: this.copyDirectory,
        pressContinue: frame.pressContinue,
      })
    }
    return entries
  })
  actionCards = $state<ActionPlayedCard[]>([])
  lastEvents = $state<Event[]>([])
  combatPressState = $state<CombatPressState>('none')
  errorBanner = $state<string | null>(null)
  pacing = $state<boolean>(false)
  pacePaused = $state<boolean>(false)
  paceManualPaused = $state<boolean>(false)
  paceSuspended = $state<boolean>(false)
  private pacePauseReasons = new Set<string>()
  private paceSuspendReasons = new Set<string>()
  paceBeat = $state<{
    id: number
    durationMs: number
    remainingMs: number
    startedAt: number
    relevant: boolean
    preserveWhenResolved?: PacePreserveScope
    featured?: PaceFeatured
  } | null>(null)
  private nextPaceBeatId = 1

  // Protocol `prompt_mode: 'smart'` hides noise (Smart pass ON).
  smartPass = $state<boolean>(true)
  private speedStorage: PlaybackSpeedStorageLike | null
  playbackSpeed = $state<PlaybackSpeed>('normal')

  stage = $state<StagedFilter>({})
  anchorRect = $state<AnchorRect | null>(null)
  influenceSlot = $state<SlotRef | null>(null)
  private _hovered = $state<LoupeSubject | null>(null)
  private lastHovered = $state<LoupeSubject | null>(null)
  loupeZoomed = $state<LoupeSubject | null>(null)
  popover = $state<ZonePopoverState | null>(null)
  feedbackOpen = $state<boolean>(false)
  feedbackNotice = $state<string | null>(null)
  serverCards = $state<Array<[number, string]>>([])
  fixtureMode = $state<boolean>(false)
  handOrder = $state<HandOrderEntry[]>([])
  private handOrderGameKey: string | null = null

  get hovered(): LoupeSubject | null {
    return this._hovered
  }

  set hovered(value: LoupeSubject | null) {
    this._hovered = value
    if (value && (value.cardId != null || value.faceDown)) {
      this.lastHovered = value
    }
  }

  readonly interaction: InteractionHighlights = $derived(
    computeInteraction(this.decision, this.view, this.stage),
  )

  readonly loupeSubject: LoupeSubject | null = $derived.by(() =>
    resolveLoupeSubject({
      hovered: this._hovered,
      lastHovered: this.lastHovered,
      paceFeaturedCardId:
        this.paceBeat?.relevant ? (this.paceBeat.featured?.cardId ?? null) : null,
      stagedHandId:
        this.interaction.stagedHandId ?? this.interaction.stagedPlayCardId,
      decision: this.decision,
      view: this.view,
      viewerSeat: this.joined?.seat ?? this.view?.viewer ?? null,
    }),
  )

  constructor(
    baseUrl: string = ENGINE_SERVER_URL,
    speedStorage?: PlaybackSpeedStorageLike | null,
  ) {
    this.client = new ZvtesClient({ baseUrl })
    this.speedStorage =
      speedStorage !== undefined
        ? speedStorage
        : typeof localStorage !== 'undefined'
          ? localStorage
          : null
    this.playbackSpeed = loadPlaybackSpeed(this.speedStorage)
  }

  setPlaybackSpeed(speed: PlaybackSpeed): void {
    this.playbackSpeed = speed
    savePlaybackSpeed(speed, this.speedStorage)
  }

  async ensureServerCards(): Promise<void> {
    if (this.serverCards.length > 0) return
    try {
      this.serverCards = await this.client.cards()
    } catch {
      // Falls back to KRCG catalog if server cards endpoint is unreachable.
    }
  }

  async startGame(spec: GameSpec): Promise<void> {
    this.disconnect()
    this.fixtureMode = false
    this.errorBanner = null
    this.logFrames = []
    this.fixtureLog = null
    this.over = null
    this.decision = null
    this.stage = {}
    this.anchorRect = null
    this.influenceSlot = null
    this.popover = null

    const seats = spec.seats.map((s) =>
      s.player.type === 'human'
        ? {
            ...s,
            player: {
              ...s.player,
              settings: {
                prompt_mode: this.smartPass ? ('smart' as const) : ('all' as const),
                views: 'steps' as const,
                text: true,
                ...s.player.settings,
              },
            },
          }
        : s,
    )

    const created = await this.client.createGame({
      ...spec,
      client: CLIENT_TAG,
      seats,
    })
    const seatClaim = created.seats[0]
    if (!seatClaim) {
      throw new Error(t('error.noSeatClaim'))
    }
    const claimed = await this.client.claimSeat(created.game, seatClaim.claim)
    this.lastCredentials = { game: created.game, token: claimed.token }
    // Attach listeners before connect() so opening events and first decision are never missed.
    const session = this.client.session(created.game, claimed.token)
    this.attachSession(session)
    await session.connect()
    void this.ensureServerCards()
  }

  async resumeGame(): Promise<void> {
    if (!this.lastCredentials) return
    const { game, token } = this.lastCredentials
    const prevHandOrder = this.handOrder
    const prevHandOrderGameKey = this.handOrderGameKey
    this.disconnect()
    this.handOrder = prevHandOrder
    this.handOrderGameKey = prevHandOrderGameKey
    this.over = null
    this.decision = null
    this.errorBanner = null
    this.stage = {}
    const session = this.client.session(game, token)
    this.attachSession(session)
    try {
      await session.connect()
    } catch (err) {
      this.errorBanner = err instanceof Error ? err.message : t('error.resumeFailed')
    }
  }

  private willPauseOnDecision(msg: DecisionMessage): boolean {
    if (this.pendingTransfers && this.pendingTransfers.remaining > 0 && this.session) {
      const target = this.pendingTransfers.slot
      const hasTransfer = msg.options.some(
        (o) =>
          o.kind === 'transfer' &&
          o.slot?.seat === target.seat &&
          o.slot?.slot === target.slot,
      )
      if (hasTransfer) return false
    }
    if (
      this.pendingRiderBurnPool &&
      this.session &&
      matchPendingRiderBurnPool(this.pendingRiderBurnPool, msg)
    ) {
      return false
    }
    const canSend =
      this.session != null &&
      (this.session.state === 'open' || this.session.state === 'reconnecting')
    if (
      this.smartPass &&
      canSend &&
      msg.options.length === 1 &&
      msg.options[0]!.kind === 'pass'
    ) {
      return false
    }
    return true
  }

  private nextPlayerDecision(selfSeat: number | null): DecisionMessage | null {
    for (const frame of this.frameQueue) {
      if (frame.kind === 'decision') {
        return this.willPauseOnDecision(frame.msg) ? frame.msg : null
      }
      if (frame.kind === 'over') {
        return null
      }
      if (paceDelayForEvents(frame.msg.events, selfSeat) > 0) {
        return null
      }
    }
    return null
  }

  private beatResolvedInDecision(
    scope: PacePreserveScope | undefined,
    decision: DecisionMessage,
  ): boolean {
    if (!scope) return false
    if (scope === 'combat') {
      return decision.view.combat == null && !decision.window.startsWith('combat_')
    }
    return decision.view.action == null && !decision.window.startsWith('action_')
  }

  private enqueueFrame(frame: QueuedFrame): void {
    this.frameQueue.push(frame)
    const selfSeat = this.joined?.seat ?? this.view?.viewer ?? null
    const upcoming = this.nextPlayerDecision(selfSeat)
    if (
      this.pacing &&
      !this.pacePaused &&
      !this.paceSuspended &&
      upcoming != null
    ) {
      const keepBrief =
        this.paceBeat?.relevant &&
        this.beatResolvedInDecision(this.paceBeat.preserveWhenResolved, upcoming)
      if (keepBrief && this.paceBeat) {
        const capMs = scalePaceDelay(ZERO_DECISION_BEAT_MS, this.playbackSpeed)
        const elapsed = Date.now() - this.paceBeat.startedAt
        const rem = Math.max(0, this.paceBeat.remainingMs - elapsed)
        if (rem > capMs && this.paceTimer != null && !this.pacePaused) {
          clearTimeout(this.paceTimer)
          this.paceBeat = {
            ...this.paceBeat,
            id: this.nextPaceBeatId++,
            durationMs: capMs,
            remainingMs: capMs,
            startedAt: Date.now(),
          }
          this.paceTimer = setTimeout(() => {
            this.paceTimer = null
            this.paceBeat = null
            this.pacePaused = false
            this.pacePauseReasons.delete('hold')
            this.drainQueue()
          }, capMs)
        }
      } else {
        if (this.paceTimer != null) {
          clearTimeout(this.paceTimer)
          this.paceTimer = null
        }
        this.paceBeat = null
        this.pacePaused = false
        this.pacePauseReasons.delete('hold')
      }
    }
    this.drainQueue()
  }

  private applyDecisionFrame(msg: DecisionMessage): void {
    const prevRound = this.view?.combat?.round ?? null
    const nextRound = msg.view.combat?.round ?? null
    if (nextRound !== prevRound) {
      this.combatPressState = 'none'
    }
    this.setView(msg.view)
    indexTableViewCopies(this.copyDirectory, msg.view)
    this.over = null
    this.errorBanner = null

    if (this.pendingTransfers && this.pendingTransfers.remaining > 0 && this.session) {
      const target = this.pendingTransfers.slot
      const opt = msg.options.find(
        (o) =>
          o.kind === 'transfer' &&
          o.slot?.seat === target.seat &&
          o.slot?.slot === target.slot,
      )
      if (opt) {
        this.pendingTransfers = {
          slot: target,
          remaining: this.pendingTransfers.remaining - 1,
        }
        if (this.pendingTransfers.remaining === 0) {
          this.pendingTransfers = null
        }
        this.decision = null
        this.session.answer(msg.decision, opt.index)
        return
      }
      this.pendingTransfers = null
    }

    if (this.pendingRiderBurnPool && this.session) {
      const matched = matchPendingRiderBurnPool(this.pendingRiderBurnPool, msg)
      if (matched) {
        this.pendingRiderBurnPool = matched.next
        this.decision = null
        this.session.answer(msg.decision, matched.option.index)
        return
      }
      this.pendingRiderBurnPool = null
    }

    const canSend =
      this.session != null &&
      (this.session.state === 'open' || this.session.state === 'reconnecting')
    if (
      this.smartPass &&
      canSend &&
      msg.options.length === 1 &&
      msg.options[0]!.kind === 'pass'
    ) {
      this.decision = null
      this.session!.answer(msg.decision, msg.options[0]!.index)
      return
    }

    this.decision = msg
    this.stage = {}
    if (this.influenceSlot && !getInfluenceSlotActions(msg, this.influenceSlot)) {
      this.influenceSlot = null
      this.anchorRect = null
    }
  }

  private drainQueue(): void {
    if (this.paceTimer != null || this.pacePaused || this.paceSuspended) return
    const selfSeat = this.joined?.seat ?? this.view?.viewer ?? null

    while (this.frameQueue.length > 0) {
      const frame = this.frameQueue.shift()!
      if (frame.kind === 'events') {
        const viewBefore = this.view
        this.lastEvents = frame.msg.events
        if (frame.msg.events.some((ev) => ev.kind === 'undone')) {
          this.over = null
        }
        if (frame.msg.view) {
          const prevRound = this.view?.combat?.round ?? null
          const nextRound = frame.msg.view.combat?.round ?? null
          if (nextRound !== prevRound) {
            this.combatPressState = 'none'
          }
          this.setView(frame.msg.view)
          indexTableViewCopies(this.copyDirectory, frame.msg.view)
        }
        this.logFrames = [
          ...this.logFrames.slice(-260),
          {
            events: frame.msg.events,
            pressContinue: this.combatPressState === 'continue',
          },
        ]
        this.combatPressState = updateCombatPressState(
          this.combatPressState,
          frame.msg.events,
          this.view,
        )
        this.actionCards = updateActionCards(
          this.actionCards,
          frame.msg.events,
          this.view,
          selfSeat,
        )
        const rawBeat = this.fixtureMode
          ? { delayMs: 0, relevant: false }
          : paceForEvents(
              frame.msg.events,
              selfSeat,
              viewBefore,
              this.view,
              this.copyDirectory,
            )
        const upcoming = this.nextPlayerDecision(selfSeat)
        let baseDelayMs = rawBeat.delayMs
        if (upcoming != null) {
          if (
            rawBeat.relevant &&
            this.beatResolvedInDecision(rawBeat.preserveWhenResolved, upcoming)
          ) {
            baseDelayMs = Math.min(rawBeat.delayMs, ZERO_DECISION_BEAT_MS)
          } else {
            baseDelayMs = 0
          }
        }
        if (baseDelayMs > 0) {
          const queuedDelay =
            this.playbackSpeed === 'fast' &&
            !rawBeat.relevant &&
            this.frameQueue.length > 16
              ? Math.round(baseDelayMs * 0.6)
              : baseDelayMs
          const delay = scalePaceDelay(queuedDelay, this.playbackSpeed)
          this.pacing = true
          this.pacePauseReasons.delete('hold')
          this.paceBeat = {
            id: this.nextPaceBeatId++,
            durationMs: delay,
            remainingMs: delay,
            startedAt: Date.now(),
            relevant: rawBeat.relevant,
            ...(rawBeat.preserveWhenResolved
              ? { preserveWhenResolved: rawBeat.preserveWhenResolved }
              : {}),
            ...(rawBeat.featured ? { featured: rawBeat.featured } : {}),
          }
          if (this.pacePauseReasons.size > 0) {
            this.pacePaused = true
            return
          }
          this.pacePaused = false
          this.paceTimer = setTimeout(() => {
            this.paceTimer = null
            this.paceBeat = null
            this.pacePaused = false
            this.pacePauseReasons.delete('hold')
            this.drainQueue()
          }, delay)
          return
        }
      } else if (frame.kind === 'decision') {
        this.applyDecisionFrame(frame.msg)
      } else {
        this.over = frame.msg
        this.setView(frame.msg.view)
        this.decision = null
        this.stage = {}
        this.anchorRect = null
        this.influenceSlot = null
        this.pendingTransfers = null
        this.pendingRiderBurnPool = null
        this.actionCards = []
        this.combatPressState = 'none'
      }
    }

    this.pacing = false
    this.pacePaused = false
    this.paceManualPaused = false
    this.pacePauseReasons.delete('hold')
    this.pacePauseReasons.delete('manual')
    this.paceBeat = null
  }

  pausePacing(reason: string = 'hold'): void {
    if (reason === 'hold' && !this.paceBeat) return
    this.pacePauseReasons.add(reason)
    if (!this.paceBeat) return
    if (this.pacePaused) return
    if (this.paceTimer != null) {
      clearTimeout(this.paceTimer)
      this.paceTimer = null
      const elapsed = Date.now() - this.paceBeat.startedAt
      const floor = Math.min(200, this.paceBeat.remainingMs)
      this.paceBeat = {
        ...this.paceBeat,
        remainingMs: Math.max(floor, this.paceBeat.remainingMs - elapsed),
      }
    }
    this.pacePaused = true
  }

  resumePacing(reason: string = 'hold'): void {
    this.pacePauseReasons.delete(reason)
    if (reason === 'manual') {
      this.paceManualPaused = false
    }
    if (!this.paceBeat || !this.pacePaused) return
    if (this.pacePauseReasons.size > 0) return
    this.pacePaused = false
    if (this.paceSuspended) return
    const rem = this.paceBeat.remainingMs
    this.paceBeat = { ...this.paceBeat, startedAt: Date.now() }
    this.paceTimer = setTimeout(() => {
      this.paceTimer = null
      this.paceBeat = null
      this.pacePaused = false
      this.pacePauseReasons.delete('hold')
      this.drainQueue()
    }, rem)
  }

  toggleManualPause(): void {
    if (!this.pacing) return
    if (this.paceManualPaused) {
      this.resumePacing('manual')
    } else {
      this.paceManualPaused = true
      this.pausePacing('manual')
    }
  }

  stepPaceBeat(): void {
    if (this.paceTimer != null) {
      clearTimeout(this.paceTimer)
      this.paceTimer = null
    }
    this.paceBeat = null
    this.pacePauseReasons.delete('hold')
    this.pacePaused = false
    this.drainQueue()
  }

  suspendPacing(reason: string): void {
    this.paceSuspendReasons.add(reason)
    if (this.paceSuspended) return
    this.paceSuspended = true
    if (this.paceTimer != null) {
      clearTimeout(this.paceTimer)
      this.paceTimer = null
      if (this.paceBeat) {
        const elapsed = Date.now() - this.paceBeat.startedAt
        this.paceBeat = {
          ...this.paceBeat,
          remainingMs: Math.max(200, this.paceBeat.remainingMs - elapsed),
        }
      }
    }
  }

  unsuspendPacing(reason: string): void {
    this.paceSuspendReasons.delete(reason)
    if (!this.paceSuspended || this.paceSuspendReasons.size > 0) return
    this.paceSuspended = false
    if (this.pacePaused) return
    if (this.paceBeat && this.paceTimer == null) {
      const rem = this.paceBeat.remainingMs
      this.paceBeat = { ...this.paceBeat, startedAt: Date.now() }
      this.paceTimer = setTimeout(() => {
        this.paceTimer = null
        this.paceBeat = null
        this.pacePaused = false
        this.pacePauseReasons.delete('hold')
        this.drainQueue()
      }, rem)
      return
    }
    this.drainQueue()
  }

  openLoupeZoom(subject?: LoupeSubject | null): void {
    const target = subject ?? this.loupeSubject
    if (!target || (target.cardId == null && !target.faceDown)) return
    this.loupeZoomed = target
    this.pausePacing('zoom')
  }

  closeLoupeZoom(): void {
    if (!this.loupeZoomed) return
    this.loupeZoomed = null
    this.resumePacing('zoom')
  }

  toggleLoupeZoom(subject?: LoupeSubject | null): void {
    if (this.loupeZoomed) {
      this.closeLoupeZoom()
    } else {
      this.openLoupeZoom(subject)
    }
  }

  skipPaceBeat(): void {
    if (this.paceTimer != null) {
      clearTimeout(this.paceTimer)
      this.paceTimer = null
    }
    this.paceBeat = null
    this.pacePaused = false
    this.paceManualPaused = false
    this.pacePauseReasons.delete('hold')
    this.pacePauseReasons.delete('manual')
    this.drainQueue()
  }

  flushPacing(): void {
    if (this.paceTimer != null) {
      clearTimeout(this.paceTimer)
      this.paceTimer = null
    }
    this.paceBeat = null
    this.pacePaused = false
    this.paceManualPaused = false
    this.pacePauseReasons.delete('hold')
    this.pacePauseReasons.delete('manual')
    const selfSeat = this.joined?.seat ?? this.view?.viewer ?? null
    while (this.frameQueue.length > 0) {
      const frame = this.frameQueue.shift()!
      if (frame.kind === 'events') {
        this.lastEvents = frame.msg.events
        if (frame.msg.events.some((ev) => ev.kind === 'undone')) {
          this.over = null
        }
        if (frame.msg.view) {
          const prevRound = this.view?.combat?.round ?? null
          const nextRound = frame.msg.view.combat?.round ?? null
          if (nextRound !== prevRound) {
            this.combatPressState = 'none'
          }
          this.setView(frame.msg.view)
          indexTableViewCopies(this.copyDirectory, frame.msg.view)
        }
        this.logFrames = [
          ...this.logFrames.slice(-260),
          {
            events: frame.msg.events,
            pressContinue: this.combatPressState === 'continue',
          },
        ]
        this.combatPressState = updateCombatPressState(
          this.combatPressState,
          frame.msg.events,
          this.view,
        )
        this.actionCards = updateActionCards(
          this.actionCards,
          frame.msg.events,
          this.view,
          selfSeat,
        )
      } else if (frame.kind === 'decision') {
        this.applyDecisionFrame(frame.msg)
      } else {
        this.over = frame.msg
        this.setView(frame.msg.view)
        this.decision = null
        this.stage = {}
        this.anchorRect = null
        this.influenceSlot = null
        this.pendingTransfers = null
        this.pendingRiderBurnPool = null
        this.actionCards = []
        this.combatPressState = 'none'
      }
    }
    this.pacing = false
  }

  private clearPacingTimer(): void {
    if (this.paceTimer != null) {
      clearTimeout(this.paceTimer)
      this.paceTimer = null
    }
    this.frameQueue = []
    this.pacing = false
    this.pacePaused = false
    this.paceManualPaused = false
    this.pacePauseReasons.clear()
    this.paceBeat = null
  }

  attachSession(session: ZvtesSession): void {
    this.session = session
    this.connectionState = session.state

    this.unsubs.push(
      session.on('joined', (msg) => {
        this.clearPacingTimer()
        this.pendingTransfers = null
        this.pendingRiderBurnPool = null
        const gameKey = `${msg.game}:${msg.seat ?? ''}`
        if (this.handOrderGameKey !== gameKey) {
          this.handOrder = []
          this.handOrderGameKey = gameKey
        }
        this.joined = msg
        this.setView(msg.view)
        this.lastEvents = []
        this.copyDirectory = new Map()
        indexTableViewCopies(this.copyDirectory, msg.view)
        this.combatPressState = 'none'
        this.smartPass = msg.settings.prompt_mode === 'smart'
        this.errorBanner = null
      }),
      session.on('events', (msg) => {
        this.enqueueFrame({ kind: 'events', msg })
      }),
      session.on('decision', (msg) => {
        this.enqueueFrame({ kind: 'decision', msg })
      }),
      session.on('over', (msg) => {
        this.enqueueFrame({ kind: 'over', msg })
      }),
      session.on('protocol_error', (msg) => {
        this.pendingTransfers = null
        this.pendingRiderBurnPool = null
        this.flushPacing()
        // Restore pending decision or over state recovered by ZvtesSession
        // so recoverable errors never soft-lock.
        if (session.decision) {
          this.decision = session.decision
        }
        if (session.over) {
          this.over = session.over
        }
        if (session.view) {
          this.setView(session.view)
        }
        if (msg.error !== 'rate_limited') {
          this.errorBanner = t('error.commandRejected', { error: msg.error })
        }
      }),
      session.on('error', (err) => {
        this.pendingTransfers = null
        this.pendingRiderBurnPool = null
        this.errorBanner = err.message
      }),
      session.on('connection', ({ state }) => {
        this.connectionState = state
      }),
      session.on('close', ({ reason }) => {
        this.pendingTransfers = null
        this.pendingRiderBurnPool = null
        this.flushPacing()
        this.connectionState = 'closed'
        if (reason && !this.over) {
          this.errorBanner = reason.message
        }
      }),
    )
  }

  loadFixture(data: {
    view: TableView
    decision?: Decision | null
    log?: LogEntry[]
    over?: OverMessage | null
  }): void {
    this.disconnect()
    this.fixtureMode = true
    this.connectionState = 'open'
    this.joined = null
    this.setView(data.view)
    indexTableViewCopies(this.copyDirectory, data.view)
    this.decision = data.decision ?? null
    this.over = data.over ?? null
    this.lastEvents = []
    this.logFrames = []
    this.fixtureLog = data.log ?? []
    this.stage = {}
    this.anchorRect = null
    this.influenceSlot = null
    this.popover = null
    this.errorBanner = null
  }

  disconnect(): void {
    this.clearPacingTimer()
    this.pendingTransfers = null
    this.pendingRiderBurnPool = null
    for (const off of this.unsubs) off()
    this.unsubs = []
    if (this.session) {
      this.session.close()
      this.session = null
    }
    this.connectionState = 'idle'
    this.joined = null
    this.view = null
    this.decision = null
    this.over = null
    this.stage = {}
    this.anchorRect = null
    this.influenceSlot = null
    this._hovered = null
    this.lastHovered = null
    this.loupeZoomed = null
    this.popover = null
    this.actionCards = []
    this.combatPressState = 'none'
    this.copyDirectory = new Map()
    this.handOrder = []
    this.handOrderGameKey = null
  }

  private setView(view: TableView): void {
    this.view = view
    const selfSeat = this.joined?.seat ?? view.viewer
    if (selfSeat == null) return
    const hand = view.seats[selfSeat]?.hand
    if (!hand) return
    this.handOrder = toHandOrderEntries(reconcileHandOrder(this.handOrder, hand))
  }

  reorderHand(
    hand: readonly Card[],
    fromKey: string,
    targetKey: string,
    placeAfter: boolean,
  ): void {
    const current = toHandOrderEntries(reconcileHandOrder(this.handOrder, hand))
    this.handOrder = reorderHandOrder(current, fromKey, targetKey, placeAfter)
  }

  abandonGame(): void {
    if (this.session && !this.over && this.connectionState === 'open') {
      try {
        this.session.leave()
      } catch {
        // Ignore if already closing.
      }
    }
    this.disconnect()
  }

  clearStage(): void {
    this.stage = {}
    this.influenceSlot = null
    this.anchorRect = null
    this.pendingTransfers = null
    this.pendingRiderBurnPool = null
  }

  toggleSmartPass(): void {
    this.smartPass = !this.smartPass
    if (this.session && this.connectionState === 'open') {
      this.session.settings({ prompt_mode: this.smartPass ? 'smart' : 'all' })
    }
  }

  submitOption(option: OptionView, namedCardId?: number, keepInfluenceOpen = false): void {
    if (!this.decision) return
    const currentDecision = this.decision
    if (this.fixtureMode) {
      this.pendingRiderBurnPool = null
      this.stage = {}
      if (!keepInfluenceOpen) {
        this.influenceSlot = null
        this.anchorRect = null
      }
      return
    }
    if (!this.session) return
    const decisionNo = currentDecision.decision
    this.pendingRiderBurnPool = createPendingRiderBurnPool(currentDecision, option)
    this.stage = {}
    this.hovered = null
    if (!keepInfluenceOpen) {
      this.influenceSlot = null
      this.anchorRect = null
    }
    this.decision = null
    this.session.answer(decisionNo, option.index, namedCardId)
  }

  queueTransfers(slot: SlotRef, count: number): void {
    if (!this.decision || count <= 0) return
    const actions = getInfluenceSlotActions(this.decision, slot)
    if (!actions?.transfer) return
    this.pendingRiderBurnPool = null
    this.pendingTransfers = count > 1 ? { slot, remaining: count - 1 } : null
    this.submitOption(actions.transfer, undefined, true)
  }

  pass(): void {
    if (this.pacing) {
      if (this.paceManualPaused) {
        this.stepPaceBeat()
      } else if (this.paceBeat?.relevant) {
        this.skipPaceBeat()
      } else {
        this.flushPacing()
      }
      return
    }
    const p = this.interaction.passOption
    if (p) this.submitOption(p)
  }

  get canUndoOver(): boolean {
    if (!this.over?.undo || this.over.decision == null) return false
    if (this.fixtureMode) return true
    return (
      this.session != null &&
      (this.connectionState === 'open' || this.connectionState === 'reconnecting')
    )
  }

  get canUndo(): boolean {
    return Boolean(this.decision?.undo) || this.canUndoOver
  }

  undo(): void {
    this.pendingTransfers = null
    this.pendingRiderBurnPool = null
    this.flushPacing()
    const decisionNo = this.decision?.undo
      ? this.decision.decision
      : this.canUndoOver
        ? (this.over?.decision ?? null)
        : null
    if (decisionNo == null || this.fixtureMode || !this.session) return
    this.stage = {}
    this.hovered = null
    this.influenceSlot = null
    this.anchorRect = null
    this.decision = null
    this.over = null
    this.actionCards = []
    this.combatPressState = 'none'
    this.session.undo(decisionNo)
  }

  voteAll(favor: boolean): void {
    if (!this.decision?.votes || this.fixtureMode || !this.session) return
    const decisionNo = this.decision.decision
    this.stage = {}
    this.hovered = null
    this.influenceSlot = null
    this.anchorRect = null
    this.decision = null
    this.session.voteAll(decisionNo, favor)
  }

  submitAllocation(amounts: number[]): void {
    if (!this.decision?.allocation || this.fixtureMode || !this.session) return
    const decisionNo = this.decision.decision
    this.stage = {}
    this.hovered = null
    this.influenceSlot = null
    this.anchorRect = null
    this.decision = null
    this.session.allocate(decisionNo, amounts)
  }

  async sendFeedback(text: string): Promise<void> {
    const trimmed = text.trim()
    if (!trimmed) return
    if (this.fixtureMode || !this.session) {
      this.feedbackNotice = t('feedback.recordedFixture')
      this.feedbackOpen = false
      return
    }
    const noted = await this.session.feedbackWithReceipt(trimmed)
    if (noted.receipt) {
      saveFeedbackReceipt({
        receipt: noted.receipt,
        sentAt: Date.now(),
        decision: noted.decision,
        excerpt: formatFeedbackExcerpt(trimmed),
      })
    }
    this.feedbackNotice = t('feedback.noted', { decision: noted.decision })
    this.feedbackOpen = false
    setTimeout(() => {
      this.feedbackNotice = null
    }, 4000)
  }

  private applyNarrow(result: NarrowResult, anchor?: DOMRect | AnchorRect | null): void {
    if (result.kind === 'submit') {
      this.submitOption(result.option)
    } else if (result.kind === 'stage') {
      this.stage = result.stage
      this.influenceSlot = null
      if (result.stage.cardId != null) {
        this.hovered = null
      }
      const hasAny = Object.keys(result.stage).length > 0
      this.anchorRect = hasAny ? toAnchorRect(anchor) : null
    }
  }

  onHandCardClick(card: Card, handIdx: number): void {
    this.popover = null
    this.influenceSlot = null
    this.anchorRect = null
    this.applyNarrow(clickHandCard(this.decision, card, handIdx, this.stage, this.view))
  }

  onBoardCopyClick(copy: number | null | undefined, anchor?: DOMRect | null): void {
    this.popover = null
    this.influenceSlot = null
    this.applyNarrow(
      clickBoardCopy(this.decision, copy, this.stage, this.interaction, this.view),
      anchor,
    )
  }

  onSeatClick(seat: number): void {
    this.popover = null
    this.influenceSlot = null
    this.applyNarrow(
      clickSeat(this.decision, seat, this.stage, this.interaction, this.view),
    )
  }

  onUncontrolledClick(slot: SlotRef, anchor?: DOMRect | null): void {
    this.popover = null
    if (!this.interaction.hasStage && getInfluenceSlotActions(this.decision, slot)) {
      if (
        this.influenceSlot &&
        this.influenceSlot.seat === slot.seat &&
        this.influenceSlot.slot === slot.slot
      ) {
        this.influenceSlot = null
        this.anchorRect = null
      } else {
        this.stage = {}
        this.influenceSlot = slot
        this.anchorRect = toAnchorRect(anchor)
      }
      return
    }
    this.influenceSlot = null
    this.applyNarrow(
      clickUncontrolledSlot(this.decision, slot, this.stage, this.interaction, this.view),
      anchor,
    )
  }

  onModePillClick(pill: ModePill): void {
    const rendered =
      this.interaction.renderedCopies.size > 0
        ? this.interaction.renderedCopies
        : undefined
    this.applyNarrow(
      selectModePill(this.decision, pill, this.stage, rendered),
      this.anchorRect,
    )
  }

  onNonHandPlaySelect(cardId: number, zone: ZoneRef, modePill?: ModePill): void {
    this.popover = null
    this.influenceSlot = null
    this.anchorRect = null
    const rendered =
      this.interaction.renderedCopies.size > 0
        ? this.interaction.renderedCopies
        : undefined
    this.applyNarrow(
      selectNonHandPlay(this.decision, cardId, zone, modePill, rendered),
    )
  }

  onStoredCardSelect(cardId: number, hostCopy: number): void {
    this.popover = null
    this.influenceSlot = null
    this.anchorRect = null
    const rendered =
      this.interaction.renderedCopies.size > 0
        ? this.interaction.renderedCopies
        : undefined
    this.applyNarrow(
      selectStoredPlay(this.decision, cardId, hostCopy, rendered),
    )
  }

  onDropHandCardOnCopy(cardId: number, copy: number): void {
    this.popover = null
    this.influenceSlot = null
    this.applyNarrow(dropCardOnCopy(this.decision, cardId, copy, this.view))
  }

  onDropHandCardOnSeat(cardId: number, seat: number): void {
    this.popover = null
    this.influenceSlot = null
    this.applyNarrow(dropCardOnSeat(this.decision, cardId, seat, this.view))
  }

  openPopover(
    seat: number,
    zone: ZonePopoverState['zone'],
    minionCopy?: number,
    hostCopy?: number,
  ): void {
    if (
      this.popover &&
      this.popover.seat === seat &&
      this.popover.zone === zone &&
      this.popover.minionCopy === minionCopy &&
      this.popover.hostCopy === hostCopy
    ) {
      this.popover = null
    } else {
      this.popover = {
        seat,
        zone,
        ...(minionCopy != null ? { minionCopy } : {}),
        ...(hostCopy != null ? { hostCopy } : {}),
      }
    }
  }

  closePopover(): void {
    this.popover = null
  }
}
