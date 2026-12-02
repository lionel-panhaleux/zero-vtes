import {
  ZvtesClient,
  type Card,
  type ConnectionState,
  type Decision,
  type GameSpec,
  type InPlayView,
  type JoinedMessage,
  type MinionView,
  type OptionView,
  type OverMessage,
  type SlotRef,
  type TableView,
  type ZvtesSession,
} from '@krcg/zvtes-client'
import { CLIENT_TAG, ENGINE_SERVER_URL } from '../config'
import {
  clickBoardCopy,
  clickHandCard,
  clickSeat,
  clickUncontrolledSlot,
  computeInteraction,
  dropCardOnCopy,
  dropCardOnSeat,
  selectModePill,
  type InteractionHighlights,
  type ModePill,
  type NarrowResult,
  type StagedFilter,
} from './interaction'
import { formatEventsToLog, type LogEntry } from './log'

export interface LoupeSubject {
  cardId: number | null
  minion?: MinionView | null
  inPlay?: InPlayView | null
  faceDown?: boolean
  cryptBack?: boolean
}

export interface ZonePopoverState {
  seat: number
  zone: 'ash_heap' | 'removed' | 'hand' | 'attachments'
  minionCopy?: number
}

export class GameController {
  readonly client: ZvtesClient
  private session: ZvtesSession | null = null
  private unsubs: Array<() => void> = []

  connectionState = $state<ConnectionState>('idle')
  joined = $state<JoinedMessage | null>(null)
  view = $state<TableView | null>(null)
  decision = $state<Decision | null>(null)
  over = $state<OverMessage | null>(null)
  log = $state<LogEntry[]>([])
  errorBanner = $state<string | null>(null)

  // Protocol `opportunities: false` hides out-of-moment prompts (Smart pass ON).
  smartPass = $state<boolean>(true)

  stage = $state<StagedFilter>({})
  hovered = $state<LoupeSubject | null>(null)
  popover = $state<ZonePopoverState | null>(null)
  feedbackOpen = $state<boolean>(false)
  feedbackNotice = $state<string | null>(null)
  serverCards = $state<Array<[number, string]>>([])
  fixtureMode = $state<boolean>(false)

  readonly interaction: InteractionHighlights = $derived(
    computeInteraction(this.decision, this.view, this.stage),
  )

  readonly loupeSubject: LoupeSubject | null = $derived.by(() => {
    if (this.hovered) return this.hovered
    if (this.interaction.stagedHandId != null) {
      return { cardId: this.interaction.stagedHandId }
    }
    if (this.view?.action?.card?.id != null) {
      return { cardId: this.view.action.card.id }
    }
    if (this.view?.referendum?.card != null) {
      return { cardId: this.view.referendum.card }
    }
    if (this.decision?.source?.id != null) {
      return { cardId: this.decision.source.id }
    }
    return null
  })

  constructor(baseUrl: string = ENGINE_SERVER_URL) {
    this.client = new ZvtesClient({ baseUrl })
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
    this.log = []
    this.over = null
    this.decision = null
    this.stage = {}
    this.popover = null

    const seats = spec.seats.map((s) =>
      s.player.type === 'human'
        ? {
            ...s,
            player: {
              ...s.player,
              settings: {
                opportunities: !this.smartPass,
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
      throw new Error('Server returned no interactive seat claim')
    }
    const claimed = await this.client.claimSeat(created.game, seatClaim.claim)
    // Attach listeners before connect() so opening events and first decision are never missed.
    const session = this.client.session(created.game, claimed.token)
    this.attachSession(session)
    await session.connect()
    void this.ensureServerCards()
  }

  private attachSession(session: ZvtesSession): void {
    this.session = session
    this.connectionState = session.state

    this.unsubs.push(
      session.on('joined', (msg) => {
        this.joined = msg
        this.view = msg.view
        this.smartPass = !(msg.settings.opportunities ?? true)
        this.errorBanner = null
      }),
      session.on('events', (msg) => {
        if (msg.view) this.view = msg.view
        const next = formatEventsToLog(msg.events)
        if (next.length > 0) {
          this.log = [...this.log.slice(-260), ...next]
        }
      }),
      session.on('decision', (msg) => {
        this.decision = msg
        this.view = msg.view
        this.stage = {}
        this.errorBanner = null
      }),
      session.on('over', (msg) => {
        this.over = msg
        this.view = msg.view
        this.decision = null
        this.stage = {}
      }),
      session.on('protocol_error', (msg) => {
        // Restore pending decision recovered by ZvtesSession so recoverable errors never soft-lock.
        if (session.decision) {
          this.decision = session.decision
        }
        if (session.view) {
          this.view = session.view
        }
        if (msg.error !== 'rate_limited') {
          this.errorBanner = `Server rejected command: ${msg.error}`
        }
      }),
      session.on('error', (err) => {
        this.errorBanner = err.message
      }),
      session.on('connection', ({ state }) => {
        this.connectionState = state
      }),
      session.on('close', ({ reason }) => {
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
    this.view = data.view
    this.decision = data.decision ?? null
    this.over = data.over ?? null
    this.log = data.log ?? []
    this.stage = {}
    this.popover = null
    this.errorBanner = null
  }

  disconnect(): void {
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
    this.popover = null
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
  }

  toggleSmartPass(): void {
    this.smartPass = !this.smartPass
    if (this.session && this.connectionState === 'open') {
      this.session.settings({ opportunities: !this.smartPass })
    }
  }

  submitOption(option: OptionView, namedCardId?: number): void {
    if (!this.decision) return
    if (this.fixtureMode) {
      this.stage = {}
      return
    }
    if (!this.session) return
    const decisionNo = this.decision.decision
    this.stage = {}
    this.decision = null
    this.session.answer(decisionNo, option.index, namedCardId)
  }

  pass(): void {
    const p = this.interaction.passOption
    if (p) this.submitOption(p)
  }

  undo(): void {
    if (!this.decision?.undo || this.fixtureMode || !this.session) return
    const decisionNo = this.decision.decision
    this.stage = {}
    this.decision = null
    this.session.undo(decisionNo)
  }

  voteAll(favor: boolean): void {
    if (!this.decision?.votes || this.fixtureMode || !this.session) return
    const decisionNo = this.decision.decision
    this.stage = {}
    this.decision = null
    this.session.voteAll(decisionNo, favor)
  }

  submitAllocation(amounts: number[]): void {
    if (!this.decision?.allocation || this.fixtureMode || !this.session) return
    const decisionNo = this.decision.decision
    this.stage = {}
    this.decision = null
    this.session.allocate(decisionNo, amounts)
  }

  async sendFeedback(text: string): Promise<void> {
    const trimmed = text.trim()
    if (!trimmed) return
    if (this.fixtureMode || !this.session) {
      this.feedbackNotice = 'Feedback recorded (fixture mode).'
      this.feedbackOpen = false
      return
    }
    const dec = await this.session.feedback(trimmed)
    this.feedbackNotice = `Report noted at decision #${dec}.`
    this.feedbackOpen = false
    setTimeout(() => {
      this.feedbackNotice = null
    }, 4000)
  }

  private applyNarrow(result: NarrowResult): void {
    if (result.kind === 'submit') {
      this.submitOption(result.option)
    } else if (result.kind === 'stage') {
      this.stage = result.stage
    }
  }

  onHandCardClick(card: Card, handIdx: number): void {
    this.popover = null
    this.applyNarrow(clickHandCard(this.decision, card, handIdx, this.stage))
  }

  onBoardCopyClick(copy: number | null | undefined): void {
    this.popover = null
    this.applyNarrow(clickBoardCopy(this.decision, copy, this.stage, this.interaction))
  }

  onSeatClick(seat: number): void {
    this.popover = null
    this.applyNarrow(clickSeat(this.decision, seat, this.stage, this.interaction))
  }

  onUncontrolledClick(slot: SlotRef): void {
    this.popover = null
    this.applyNarrow(
      clickUncontrolledSlot(this.decision, slot, this.stage, this.interaction),
    )
  }

  onModePillClick(pill: ModePill): void {
    this.applyNarrow(selectModePill(this.decision, pill, this.stage))
  }

  onDropHandCardOnCopy(cardId: number, copy: number): void {
    this.popover = null
    this.applyNarrow(dropCardOnCopy(this.decision, cardId, copy))
  }

  onDropHandCardOnSeat(cardId: number, seat: number): void {
    this.popover = null
    this.applyNarrow(dropCardOnSeat(this.decision, cardId, seat))
  }

  openPopover(seat: number, zone: ZonePopoverState['zone'], minionCopy?: number): void {
    if (
      this.popover &&
      this.popover.seat === seat &&
      this.popover.zone === zone &&
      this.popover.minionCopy === minionCopy
    ) {
      this.popover = null
    } else {
      this.popover = { seat, zone, ...(minionCopy != null ? { minionCopy } : {}) }
    }
  }

  closePopover(): void {
    this.popover = null
  }
}
