import type {
  CardRef,
  DisciplineLevel,
  Event,
  OptionKind,
  OptionView,
  TableView,
  Zone,
} from '@krcg/zvtes-client'
import { localizedCardName, localizedMinionName, rawTemplate, t } from '../i18n'
import {
  DISCIPLINE_KEYS,
  formatActionOutcome,
  formatCardType,
  formatCauseRule,
  formatPhase,
  formatRange,
  formatReferendumOutcome,
  formatStrikeKind,
  formatZoneLower,
} from '../i18n/enums'
import {
  formatActionKind,
  formatDisciplineName,
  formatValueId,
  formatVoteAmounts,
  isCombatPressChoice,
} from './interaction'
import { seatLetter } from './seating'

export interface CopyInfo {
  cardId: number | null
  name: string
  baseName?: string
  numbered?: number | null
  uncontrolled?: boolean
  seat: number | null
}

export type CopyDirectory = Map<number, CopyInfo>

export function indexTableViewCopies(
  dir: CopyDirectory,
  view: TableView | null | undefined,
): void {
  if (!view) return
  for (const s of view.seats) {
    for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
      if (m.card.copy != null) {
        dir.set(m.card.copy, {
          cardId: m.card.id ?? null,
          name: localizedMinionName(m.card.id, m.name, m.card.numbered),
          baseName: m.name,
          numbered: m.card.numbered ?? null,
          seat: s.seat,
        })
      }
      for (const att of m.cards) {
        if (att.card.copy != null) {
          dir.set(att.card.copy, {
            cardId: att.card.id ?? null,
            name: localizedCardName(att.card.id),
            seat: s.seat,
          })
        }
      }
    }
    for (const ip of s.in_play) {
      if (ip.card.copy != null) {
        dir.set(ip.card.copy, {
          cardId: ip.card.id ?? null,
          name: localizedCardName(ip.card.id),
          seat: s.seat,
        })
      }
    }
    for (const u of s.uncontrolled) {
      if (u.card.copy != null) {
        dir.set(u.card.copy, {
          cardId: u.card.id ?? null,
          name: u.card.id != null ? localizedCardName(u.card.id) : '',
          uncontrolled: true,
          seat: s.seat,
        })
      }
    }
  }
}

export interface AppendLogOptions {
  copies?: CopyDirectory
  pressContinue?: boolean
}

export type LogToken =
  | { kind: 'text'; text: string }
  | { kind: 'seat'; seat: number; letter: string }
  | { kind: 'card'; cardId: number; name: string }
  | { kind: 'disc'; code: string; superior: boolean }
  | { kind: 'delta'; text: string; tone: 'crimson' | 'silver' | 'muted' }

export type LogMergeMeta =
  | { kind: 'transfer'; seat: number; dir: 'in' | 'out'; count: number; poolAfter?: number }
  | { kind: 'influence_out'; seat: number }
  | { kind: 'play'; seat: number; cardId: number }
  | {
      kind: 'use_ability'
      seat: number
      cardId: number | null
      cardCopy: number | null
      minion: number | null
    }
  | { kind: 'action_starts'; seat: number; cardId?: number | null }
  | { kind: 'blood'; minion: number; delta: number; causeCardId: number | null }

export interface LogEntry {
  id: number
  kind: 'turn' | 'phase' | 'action' | 'combat' | 'referendum' | 'system'
  tokens: LogToken[]
  meta?: LogMergeMeta
}

let nextLogId = 1

function seatTok(seat: number): LogToken {
  return { kind: 'seat', seat, letter: seatLetter(seat) }
}

function cardTok(cardId: number | null | undefined, fallback?: string): LogToken {
  if (cardId != null) {
    return { kind: 'card', cardId, name: localizedCardName(cardId, fallback) }
  }
  return { kind: 'text', text: fallback ?? t('card.genericLower') }
}

function transferTokens(
  seat: number,
  dir: 'in' | 'out',
  count: number,
  poolAfter?: number,
): LogToken[] {
  const verb = dir === 'in' ? t('log.transfersIn') : t('log.transfersOut')
  const deltaText =
    dir === 'in'
      ? t('log.bloodDeltaPos', { n: count })
      : t('log.bloodDeltaNeg', { n: count })
  const tokens: LogToken[] = [
    seatTok(seat),
    { kind: 'text', text: verb },
    { kind: 'delta', text: deltaText, tone: dir === 'in' ? 'silver' : 'crimson' },
  ]
  if (poolAfter != null) {
    tokens.push({ kind: 'text', text: t('log.poolAfter', { pool: poolAfter }) })
  }
  return tokens
}

export function tokenizeTextWithDiscs(text: string): LogToken[] {
  const out: LogToken[] = []
  const re = /\[([A-Za-z]{3})\]/g
  let last = 0
  let m: RegExpExecArray | null
  while ((m = re.exec(text)) !== null) {
    if (m.index > last) {
      out.push({ kind: 'text', text: text.slice(last, m.index) })
    }
    const raw = m[1]!
    const lower = raw.toLowerCase()
    const superior = raw === raw.toUpperCase() && raw !== lower
    out.push({ kind: 'disc', code: lower, superior })
    last = m.index + m[0].length
  }
  if (last < text.length) {
    out.push({ kind: 'text', text: text.slice(last) })
  }
  return out
}

export const RELEVANT_HOLD_MS = 2000
export const ZERO_DECISION_BEAT_MS = 1200

export const PLAYBACK_SPEED_STORAGE_KEY = 'zvtes.web.playbackSpeed'
export const PLAYBACK_SPEEDS = ['fast', 'normal', 'slow'] as const
export type PlaybackSpeed = (typeof PLAYBACK_SPEEDS)[number]

export const PLAYBACK_SPEED_MULTIPLIERS: Readonly<Record<PlaybackSpeed, number>> = {
  fast: 0.5,
  normal: 1,
  slow: 1.75,
}

export interface PlaybackSpeedStorageLike {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
}

export function scalePaceDelay(delayMs: number, speed: PlaybackSpeed): number {
  if (delayMs <= 0) return 0
  return Math.max(40, Math.round(delayMs * PLAYBACK_SPEED_MULTIPLIERS[speed]))
}

export function loadPlaybackSpeed(
  storage?: PlaybackSpeedStorageLike | null,
): PlaybackSpeed {
  const store =
    storage !== undefined
      ? storage
      : typeof localStorage !== 'undefined'
        ? localStorage
        : null
  if (!store) return 'normal'
  try {
    const raw = store.getItem(PLAYBACK_SPEED_STORAGE_KEY)
    if (raw === 'fast' || raw === 'normal' || raw === 'slow') return raw
    return 'normal'
  } catch {
    return 'normal'
  }
}

export function savePlaybackSpeed(
  speed: PlaybackSpeed,
  storage?: PlaybackSpeedStorageLike | null,
): void {
  const store =
    storage !== undefined
      ? storage
      : typeof localStorage !== 'undefined'
        ? localStorage
        : null
  if (!store) return
  try {
    store.setItem(PLAYBACK_SPEED_STORAGE_KEY, speed)
  } catch {
    // Ignore storage quota errors.
  }
}

export type PacePreserveScope = 'combat' | 'action'

export interface PaceFeatured {
  cardId: number | null
  seat: number | null
  tag: string
  caption: string
  disciplines?: DisciplineLevel[]
  canceled?: boolean
  alert?: boolean
}

export interface PaceBeat {
  delayMs: number
  relevant: boolean
  preserveWhenResolved?: PacePreserveScope
  featured?: PaceFeatured
}

function seatOwnsCopy(
  copy: number | null | undefined,
  selfSeat: number,
  view: TableView | null | undefined,
  copies?: CopyDirectory,
): boolean {
  if (copy == null) return false
  const info = copies?.get(copy)
  if (info?.seat === selfSeat) return true
  const s = view?.seats[selfSeat]
  if (!s) return false
  for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
    if (m.card.copy === copy) return true
    if (m.cards.some((c) => c.card.copy === copy)) return true
  }
  return s.in_play.some((c) => c.card.copy === copy)
}

function viewInvolvesSeat(
  view: TableView | null | undefined,
  selfSeat: number,
  copies?: CopyDirectory,
): boolean {
  if (!view) return false
  if (view.combat?.minions.some((m) => seatOwnsCopy(m, selfSeat, view, copies))) {
    return true
  }
  const a = view.action
  if (a) {
    if (a.seat === selfSeat) return true
    if (a.target?.kind === 'seat' && a.target.seat === selfSeat) return true
    if (a.target?.kind === 'card' && seatOwnsCopy(a.target.copy, selfSeat, view, copies)) {
      return true
    }
    if (seatOwnsCopy(a.acting, selfSeat, view, copies)) return true
    if (seatOwnsCopy(a.blocker, selfSeat, view, copies)) return true
  }
  return false
}

/**
 * Compute pacing delay and optional featured stage card for an `events` frame.
 * Opponent plays that directly concern `selfSeat` hold for `RELEVANT_HOLD_MS`
 * (2s, auto-skipping with pause/skip controls); bot-vs-bot turns stay snappy.
 */
export function paceForEvents(
  events: readonly Event[],
  selfSeat: number | null,
  viewBefore: TableView | null | undefined,
  viewAfter: TableView | null | undefined,
  copies?: CopyDirectory,
): PaceBeat {
  const baseDelay = paceDelayForEvents(events, selfSeat)
  if (selfSeat == null || baseDelay === 0) {
    return { delayMs: baseDelay, relevant: false }
  }

  const inInteraction =
    viewInvolvesSeat(viewBefore, selfSeat, copies) ||
    viewInvolvesSeat(viewAfter, selfSeat, copies)
  const onSelfTurn =
    viewBefore?.active === selfSeat || viewAfter?.active === selfSeat

  let featured: PaceFeatured | undefined
  let preserveWhenResolved: PacePreserveScope | undefined

  const resolveCopyName = (info: CopyInfo | undefined, fallback: string): string => {
    if (!info) return fallback
    if (info.cardId != null) {
      return info.baseName != null
        ? localizedMinionName(info.cardId, info.baseName, info.numbered)
        : localizedCardName(info.cardId, info.name)
    }
    return info.uncontrolled ? t('card.uncontrolled') : info.name
  }

  for (const ev of events) {
    if (ev.kind === 'decided' && ev.seat !== selfSeat && ev.choice.kind === 'play' && ev.choice.card?.id != null) {
      const targetsSelf =
        (ev.choice.target?.kind === 'seat' && ev.choice.target.seat === selfSeat) ||
        (ev.choice.target?.kind === 'card' &&
          (seatOwnsCopy(ev.choice.target.copy, selfSeat, viewBefore, copies) ||
            seatOwnsCopy(ev.choice.target.copy, selfSeat, viewAfter, copies)))
      if (inInteraction || targetsSelf || onSelfTurn) {
        const name = localizedCardName(ev.choice.card.id)
        const cardType = ev.choice.mode?.card_type
          ? formatCardType(ev.choice.mode.card_type).toLowerCase()
          : null
        const discs =
          ev.choice.mode?.disciplines?.filter((d) => Boolean(d.discipline)) ?? []
        featured = {
          cardId: ev.choice.card.id,
          seat: ev.seat,
          tag: t('pace.tag.played'),
          caption: cardType
            ? t('pace.caption.playsType', { seat: seatLetter(ev.seat), card: name, type: cardType })
            : t('pace.caption.plays', { seat: seatLetter(ev.seat), card: name }),
          ...(discs.length > 0 ? { disciplines: discs } : {}),
        }
      }
    } else if (
      ev.kind === 'decided' &&
      ev.seat !== selfSeat &&
      ev.choice.kind === 'declare_block' &&
      (inInteraction || onSelfTurn)
    ) {
      const blockerCopy = ev.choice.minion ?? ev.choice.actor ?? null
      const info = blockerCopy != null ? copies?.get(blockerCopy) : undefined
      featured = {
        cardId: info?.cardId ?? null,
        seat: ev.seat,
        tag: t('pace.tag.blockAttempt'),
        caption: t('pace.caption.blockAttempt', {
          seat: seatLetter(ev.seat),
          name: resolveCopyName(info, t('card.minion')),
        }),
        alert: true,
      }
      preserveWhenResolved = 'action'
    } else if (ev.kind === 'canceled' && (ev.seat === selfSeat || inInteraction)) {
      const name = localizedCardName(ev.card.id)
      featured = {
        cardId: ev.card.id ?? null,
        seat: ev.seat,
        tag: t('pace.tag.canceled'),
        caption: t('pace.caption.canceled', { card: name }),
        canceled: true,
        alert: true,
      }
    } else if (
      ev.kind === 'action_blocked' &&
      (inInteraction ||
        ev.seat === selfSeat ||
        seatOwnsCopy(ev.blocker, selfSeat, viewBefore, copies) ||
        seatOwnsCopy(ev.blocker, selfSeat, viewAfter, copies) ||
        (ev.joint_blocker != null &&
          (seatOwnsCopy(ev.joint_blocker, selfSeat, viewBefore, copies) ||
            seatOwnsCopy(ev.joint_blocker, selfSeat, viewAfter, copies))))
    ) {
      const blockerInfo = copies?.get(ev.blocker)
      const jointInfo = ev.joint_blocker != null ? copies?.get(ev.joint_blocker) : undefined
      const actingInfo = copies?.get(ev.acting)
      const blockerName =
        jointInfo != null
          ? `${resolveCopyName(blockerInfo, t('card.minion'))} + ${resolveCopyName(jointInfo, t('card.minion'))}`
          : resolveCopyName(blockerInfo, t('card.minion'))
      featured = {
        cardId: blockerInfo?.cardId ?? null,
        seat: blockerInfo?.seat ?? null,
        tag: t('pace.tag.actionBlocked'),
        caption: t('pace.caption.actionBlocked', {
          blocker: blockerName,
          acting: resolveCopyName(actingInfo, t('card.minion')),
        }),
        alert: true,
      }
      preserveWhenResolved = 'action'
    } else if (
      ev.kind === 'block_fails' &&
      (inInteraction ||
        seatOwnsCopy(ev.minion, selfSeat, viewBefore, copies) ||
        seatOwnsCopy(ev.minion, selfSeat, viewAfter, copies))
    ) {
      const info = copies?.get(ev.minion)
      featured = {
        cardId: info?.cardId ?? null,
        seat: info?.seat ?? null,
        tag: t('pace.tag.blockFails'),
        caption: t('pace.caption.blockFails', { name: resolveCopyName(info, t('card.minion')) }),
        alert: true,
      }
      preserveWhenResolved = 'action'
    } else if (
      ev.kind === 'combat_begins' &&
      (inInteraction ||
        ev.minions.some(
          (m) =>
            seatOwnsCopy(m, selfSeat, viewBefore, copies) ||
            seatOwnsCopy(m, selfSeat, viewAfter, copies),
        ))
    ) {
      const a = resolveCopyName(
        ev.minions[0] != null ? copies?.get(ev.minions[0]) : undefined,
        t('card.minion'),
      )
      const b = resolveCopyName(
        ev.minions[1] != null ? copies?.get(ev.minions[1]) : undefined,
        t('card.minion'),
      )
      featured = {
        cardId: null,
        seat: null,
        tag: t('pace.tag.combatBegins'),
        caption: t('pace.caption.combatBegins', { a, b }),
        alert: true,
      }
      preserveWhenResolved = 'combat'
    } else if (
      ev.kind === 'strikes' &&
      (inInteraction ||
        ev.sides.some(
          (s) =>
            seatOwnsCopy(s.minion, selfSeat, viewBefore, copies) ||
            seatOwnsCopy(s.minion, selfSeat, viewAfter, copies),
        ))
    ) {
      const aggText = ` ${t('strike.aggLower')}`
      const summary = ev.sides
        .map((s) => {
          const kind = s.strike ? formatStrikeKind(s.strike.kind) : t('log.strikeNone')
          const agg = s.strike?.aggravated ? aggText : ''
          return `${kind}${s.damage > 0 ? ` (${s.damage}${agg})` : agg}`
        })
        .join(t('log.strikeVs'))
      featured = {
        cardId: null,
        seat: null,
        tag: t('pace.tag.combatRound', { round: ev.round }),
        caption: `${formatRange(ev.range).toLowerCase()}: ${summary}`,
      }
      preserveWhenResolved = 'combat'
    } else if (
      ev.kind === 'torpor' &&
      ev.enters &&
      (inInteraction ||
        seatOwnsCopy(ev.minion, selfSeat, viewBefore, copies) ||
        seatOwnsCopy(ev.minion, selfSeat, viewAfter, copies))
    ) {
      const info = copies?.get(ev.minion)
      featured = {
        cardId: info?.cardId ?? null,
        seat: info?.seat ?? null,
        tag: t('pace.tag.torpor'),
        caption: t('pace.caption.torpor', { name: resolveCopyName(info, t('card.minion')) }),
        alert: true,
      }
      preserveWhenResolved = 'combat'
    } else if (
      ev.kind === 'leaves_play' &&
      ev.minion != null &&
      ev.to === 'ash_heap' &&
      !ev.effect &&
      (inInteraction ||
        seatOwnsCopy(ev.card.copy, selfSeat, viewBefore, copies))
    ) {
      const info = ev.card.copy != null ? copies?.get(ev.card.copy) : undefined
      const name = info
        ? resolveCopyName(info, localizedCardName(ev.card.id))
        : localizedCardName(ev.card.id)
      featured = {
        cardId: ev.card.id ?? null,
        seat: ev.seat ?? null,
        tag: t('pace.tag.burned'),
        caption: t('pace.caption.burned', { name }),
        alert: true,
      }
      preserveWhenResolved = 'combat'
    }
  }

  if (featured) {
    return {
      delayMs: RELEVANT_HOLD_MS,
      relevant: true,
      ...(preserveWhenResolved ? { preserveWhenResolved } : {}),
      featured,
    }
  }
  return { delayMs: baseDelay, relevant: false }
}

/** Milliseconds to hold after an `events` frame so opponent plays stay readable without slowing human moves. */
export function paceDelayForEvents(
  events: readonly Event[],
  selfSeat: number | null,
): number {
  let delay = 0
  for (const ev of events) {
    switch (ev.kind) {
      case 'decided':
        if (ev.seat !== selfSeat && ev.choice.kind !== 'pass') {
          delay = Math.max(delay, ev.choice.kind === 'play' ? 250 : 85)
        }
        break
      case 'action_starts':
      case 'enters_play':
      case 'canceled':
        if (ev.seat !== selfSeat) {
          delay = Math.max(delay, 240)
        }
        break
      case 'action_blocked':
      case 'combat_begins':
      case 'block_fails':
        delay = Math.max(delay, 240)
        break
      case 'torpor':
        if (ev.enters) {
          delay = Math.max(delay, 240)
        }
        break
      case 'leaves_play':
        if (ev.minion != null && ev.to === 'ash_heap' && !ev.effect) {
          delay = Math.max(delay, 240)
        }
        break
      case 'strikes':
      case 'referendum_ends':
      case 'ousted':
        delay = Math.max(delay, 250)
        break
      case 'turn':
        if (ev.active !== selfSeat) {
          delay = Math.max(delay, 90)
        }
        break
      case 'edge':
        if (ev.seat !== selfSeat) {
          delay = Math.max(delay, 85)
        }
        break
      default:
        break
    }
  }
  return delay
}

function copyTok(
  copy: number | null | undefined,
  copies?: CopyDirectory,
  fallback?: string,
): LogToken {
  if (copy != null) {
    const info = copies?.get(copy)
    if (info) {
      if (info.cardId != null) {
        const name =
          info.baseName != null
            ? localizedMinionName(info.cardId, info.baseName, info.numbered)
            : localizedCardName(info.cardId, info.name)
        return { kind: 'card', cardId: info.cardId, name }
      }
      return { kind: 'text', text: info.uncontrolled ? t('card.uncontrolled') : info.name }
    }
  }
  return { kind: 'text', text: fallback ?? (copy != null ? `#${copy}` : t('card.genericLower')) }
}

function pushTextToken(tokens: LogToken[], text: string): void {
  if (!text) return
  const prev = tokens[tokens.length - 1]
  if (prev?.kind === 'text') {
    prev.text += text
  } else {
    tokens.push({ kind: 'text', text })
  }
}

function pushTemplateTokens(
  tokens: LogToken[],
  template: string,
  slots: Record<string, LogToken | string>,
): void {
  const re = /\{([a-zA-Z0-9_]+)\}/g
  let last = 0
  for (const m of template.matchAll(re)) {
    const idx = m.index ?? 0
    if (idx > last) {
      pushTextToken(tokens, template.slice(last, idx))
    }
    const slot = slots[m[1]!]
    if (slot === undefined) {
      pushTextToken(tokens, m[0])
    } else if (typeof slot === 'string') {
      pushTextToken(tokens, slot)
    } else {
      tokens.push(slot)
    }
    last = idx + m[0].length
  }
  if (last < template.length) {
    pushTextToken(tokens, template.slice(last))
  }
}

type SilentDecidedKind =
  | 'pass'
  | 'take_action'
  | 'hand_strike'
  | 'round_strike'
  | 'committed_strike'
  | 'burn_weapon_strike'
  | 'strike_combat_ends'
  | 'burn_pool'
  | 'burn_blood_from'
  | 'edge_pool'

const SILENT_DECIDED_KINDS: ReadonlySet<string> = new Set<SilentDecidedKind>([
  'pass',
  'take_action',
  'hand_strike',
  'round_strike',
  'committed_strike',
  'burn_weapon_strike',
  'strike_combat_ends',
  'burn_pool',
  'burn_blood_from',
  'edge_pool',
])

function isSilentDecidedKind(kind: OptionKind): kind is SilentDecidedKind {
  return SILENT_DECIDED_KINDS.has(kind)
}

function cardRefTok(
  ref: CardRef | null | undefined,
  copies?: CopyDirectory,
): LogToken | null {
  if (ref?.id != null) return cardTok(ref.id)
  if (ref?.copy != null) return copyTok(ref.copy, copies)
  return null
}

function appendDecided(
  out: LogEntry[],
  seat: number,
  window: string,
  choice: OptionView,
  pressState: { continue: boolean },
  copies?: CopyDirectory,
  source?: CardRef | null,
  eventText?: string | null,
): void {
  if (isSilentDecidedKind(choice.kind)) return

  if (choice.kind === 'use_press') {
    pressState.continue = !pressState.continue
    out.push({
      id: nextLogId++,
      kind: 'combat',
      tokens: [
        seatTok(seat),
        { kind: 'text', text: ' ' },
        pressState.continue
          ? { kind: 'delta', text: t('log.pressContinue'), tone: 'silver' }
          : {
              kind: 'delta',
              text: t('log.pressEnd'),
              tone: 'crimson',
            },
      ],
    })
    return
  }

  const isCardPress = isCombatPressChoice(window, choice)
  if (isCardPress) {
    pressState.continue = !pressState.continue
  }

  if (choice.kind === 'transfer' || choice.kind === 'transfer_back') {
    const dir = choice.kind === 'transfer' ? 'in' : 'out'
    const last = out[out.length - 1]
    if (last?.meta?.kind === 'transfer' && last.meta.seat === seat && last.meta.dir === dir) {
      const nextCount = last.meta.count + 1
      out[out.length - 1] = {
        ...last,
        tokens: transferTokens(seat, dir, nextCount, last.meta.poolAfter),
        meta: { kind: 'transfer', seat, dir, count: nextCount, poolAfter: last.meta.poolAfter },
      }
      return
    }
    out.push({
      id: nextLogId++,
      kind: 'action',
      tokens: transferTokens(seat, dir, 1),
      meta: { kind: 'transfer', seat, dir, count: 1 },
    })
    return
  }

  const tokens: LogToken[] = [seatTok(seat), { kind: 'text', text: ' ' }]

  if (choice.kind === 'play') {
    if (choice.card?.id == null) return
    tokens.push({ kind: 'text', text: t('log.plays') }, cardTok(choice.card.id))
    if (choice.mode?.disciplines && choice.mode.disciplines.length > 0) {
      tokens.push({ kind: 'text', text: ' ' })
      for (const d of choice.mode.disciplines) {
        tokens.push({ kind: 'disc', code: d.discipline, superior: d.superior })
      }
    }
    if (choice.mode?.card_type) {
      tokens.push({
        kind: 'text',
        text: ` (${formatCardType(choice.mode.card_type).toLowerCase()})`,
      })
    }
    if (choice.target?.kind === 'seat') {
      tokens.push({ kind: 'text', text: ' → ' }, seatTok(choice.target.seat))
    } else if (choice.target?.kind === 'card' && copies?.has(choice.target.copy)) {
      tokens.push(
        { kind: 'text', text: ' → ' },
        copyTok(choice.target.copy, copies),
      )
    }
    out.push({
      id: nextLogId++,
      kind: 'action',
      tokens,
      meta: { kind: 'play', seat, cardId: choice.card.id },
    })
    return
  }

  if (choice.kind === 'declare_block') {
    tokens.push({ kind: 'text', text: t('log.attemptsToBlock') })
    if (choice.minion != null && copies?.has(choice.minion)) {
      tokens.push({ kind: 'text', text: t('log.with') }, copyTok(choice.minion, copies))
    }
    out.push({ id: nextLogId++, kind: 'action', tokens })
    return
  }

  if (choice.kind === 'influence_out') {
    tokens.push({ kind: 'text', text: t('log.influencesOutVampire') })
    out.push({
      id: nextLogId++,
      kind: 'action',
      tokens,
      meta: { kind: 'influence_out', seat },
    })
    return
  }

  if (
    choice.kind === 'cast_votes' ||
    choice.kind === 'cast_edge' ||
    choice.kind === 'cast_card_vote' ||
    choice.kind === 'cast_granted_votes' ||
    choice.kind === 'burn_for_vote'
  ) {
    const side = choice.favor ? t('vote.forCaps') : t('vote.againstCaps')
    const amount = formatVoteAmounts(choice)
    if (choice.kind === 'cast_votes') {
      if (choice.minion != null && copies?.has(choice.minion)) {
        tokens.push(copyTok(choice.minion, copies), { kind: 'text', text: ': ' })
      }
      tokens.push({
        kind: 'text',
        text: amount
          ? t('log.castsAmountSide', { amount, side })
          : t('log.votesSide', { side }),
      })
    } else if (choice.kind === 'cast_edge') {
      tokens.push({
        kind: 'text',
        text: amount
          ? t('log.burnsEdgeAmountSide', { amount, side })
          : t('log.burnsEdgeSide', { side }),
      })
    } else if (choice.kind === 'cast_granted_votes') {
      tokens.push({
        kind: 'text',
        text: amount
          ? t('log.castsGrantedAmountSide', { amount, side })
          : t('log.castsGrantedSide', { side }),
      })
    } else if (choice.kind === 'cast_card_vote') {
      const burnsPool = choice.effects?.some(
        (e) => e.kind === 'pool' && (e.n ?? 0) < 0,
      )
      tokens.push({
        kind: 'text',
        text: burnsPool
          ? t('log.burnsPoolForVotesSide', { amount: amount ?? t('log.votesWord'), side })
          : amount
            ? t('log.castsCardVoteAmountSide', { amount, side })
            : t('log.castsCardVoteSide', { side }),
      })
    } else {
      if (choice.card?.id != null) {
        tokens.push(
          { kind: 'text', text: t('log.burns') },
          cardTok(choice.card.id),
          {
            kind: 'text',
            text: t('log.forVoteSide', { amount: amount ?? t('log.oneVoteWord'), side }),
          },
        )
      } else {
        tokens.push({
          kind: 'text',
          text: t('log.burnsACardForVoteSide', { amount: amount ?? t('log.oneVoteWord'), side }),
        })
      }
    }
    out.push({ id: nextLogId++, kind: 'referendum', tokens })
    return
  }

  if (
    (choice.kind === 'slot' || choice.kind === 'choose_discipline') &&
    choice.value &&
    DISCIPLINE_KEYS[choice.value.toLowerCase()]
  ) {
    const code = choice.value.toLowerCase()
    tokens.push(
      { kind: 'text', text: t('log.chooses') },
      { kind: 'disc', code, superior: false },
      { kind: 'text', text: ` ${formatDisciplineName(code)}` },
    )
    out.push({ id: nextLogId++, kind: 'action', tokens })
    return
  }

  switch (choice.kind) {
    case 'discard': {
      // Hidden-zone discards redact card.id in host `narrated`.
      if (choice.card?.id == null) return
      const storeEff = choice.effects?.find(
        (e) => e.detail === 'swap_with_stored' || e.detail === 'on_source',
      )
      if (storeEff?.detail === 'swap_with_stored') {
        tokens.push({ kind: 'text', text: t('log.swaps') }, cardTok(choice.card.id))
        if (storeEff.card != null) {
          tokens.push({ kind: 'text', text: t('log.withStoredOn') }, cardTok(storeEff.card))
        }
      } else if (storeEff?.detail === 'on_source') {
        tokens.push({ kind: 'text', text: t('log.stores') }, cardTok(choice.card.id))
      } else {
        tokens.push({ kind: 'text', text: t('log.discards') }, cardTok(choice.card.id))
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'use_ability': {
      const srcTok =
        cardRefTok(choice.card, copies) ??
        (choice.minion != null ? copyTok(choice.minion, copies) : null) ??
        cardRefTok(source, copies)
      if (!srcTok) return
      tokens.push({ kind: 'text', text: t('log.uses') }, srcTok)
      if (choice.target?.kind === 'seat') {
        tokens.push({ kind: 'text', text: ' → ' }, seatTok(choice.target.seat))
      } else if (choice.target?.kind === 'card' && copies?.has(choice.target.copy)) {
        tokens.push({ kind: 'text', text: ' → ' }, copyTok(choice.target.copy, copies))
      }
      out.push({
        id: nextLogId++,
        kind: 'action',
        tokens,
        meta: {
          kind: 'use_ability',
          seat,
          cardId: choice.card?.id ?? null,
          cardCopy: choice.card?.copy ?? null,
          minion: choice.minion ?? null,
        },
      })
      return
    }
    case 'pay_to_cancel': {
      tokens.push({ kind: 'text', text: t('log.paysToCancel') })
      if (source?.id != null) {
        tokens.push({ kind: 'text', text: ' ' }, cardTok(source.id))
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'pay_block_toll':
      tokens.push({ kind: 'text', text: t('log.paysBlockToll') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'resolve_rider': {
      const tok = cardRefTok(choice.card, copies) ?? cardRefTok(source, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: t('log.resolves') }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'resolve_printed': {
      if (choice.minion == null) return
      tokens.push({ kind: 'text', text: t('log.resolves') }, copyTok(choice.minion, copies))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'burn_in_play': {
      const tok = cardRefTok(choice.card, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: t('log.burns') }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'pay_contest':
    case 'yield_contest': {
      const tok =
        cardRefTok(choice.card, copies) ??
        (choice.minion != null ? copyTok(choice.minion, copies) : null)
      if (!tok) return
      if (choice.value === 'title') {
        pushTemplateTokens(
          tokens,
          rawTemplate(
            choice.kind === 'pay_contest' ? 'log.keepsContestingTitle' : 'log.yieldsTitle',
          ),
          { target: tok },
        )
      } else {
        const verb =
          choice.kind === 'pay_contest' ? t('log.keepsContesting') : t('log.yields')
        tokens.push({ kind: 'text', text: verb }, tok)
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'name_card':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.names') }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'find_card':
    case 'take_from':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.takes') }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'ash_vampire':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.picks') }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'take_equipment': {
      const tok = cardRefTok(choice.card, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: t('log.takes') }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'bottom':
      if (choice.card?.id == null) return
      tokens.push(
        { kind: 'text', text: t('log.puts') },
        cardTok(choice.card.id),
        { kind: 'text', text: t('log.onBottomOfLibrary') },
      )
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'draw_stored':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.draws') }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'employ_from_hand':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.employs') }, cardTok(choice.card.id))
      out.push({
        id: nextLogId++,
        kind: 'action',
        tokens,
        meta: { kind: 'play', seat, cardId: choice.card.id },
      })
      return
    case 'version':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.chooses') }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_seat':
      if (choice.target?.kind !== 'seat') return
      tokens.push({ kind: 'text', text: t('log.chooses') }, seatTok(choice.target.seat))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_minion':
      if (choice.minion == null) return
      tokens.push({ kind: 'text', text: t('log.chooses') }, copyTok(choice.minion, copies))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_card': {
      const tok = cardRefTok(choice.card, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: t('log.chooses') }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'choose_clan':
    case 'choose_circle':
      if (!choice.value) return
      tokens.push({
        kind: 'text',
        text: t('log.choosesValue', { value: formatValueId(choice.value) }),
      })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'slot':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: t('log.chooses') }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'use_maneuver': {
      const range = choice.effects?.find((e) => e.range)?.range
      tokens.push({
        kind: 'text',
        text: range
          ? t('log.maneuversTo', { range: formatRange(range).toLowerCase() })
          : t('log.maneuvers'),
      })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    }
    case 'use_prevent':
      tokens.push({ kind: 'text', text: t('log.preventsDamage') })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'gain_strength': {
      const bonus = choice.effects?.find((e) => e.kind === 'strength' && e.n != null)?.n
      tokens.push({
        kind: 'text',
        text: bonus != null ? t('log.gainsStrengthN', { n: bonus }) : t('log.gainsStrength'),
      })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    }
    case 'continue_action':
      tokens.push({ kind: 'text', text: t('log.continuesAction') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'unlock_for_blood':
    case 'unlock_infernal':
    case 'burn_corruption_to_unlock':
      if (choice.minion == null) return
      tokens.push({ kind: 'text', text: t('log.unlocks') }, copyTok(choice.minion, copies))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'burn_blood_for_intercept':
      tokens.push({ kind: 'text', text: t('log.burnsBloodForIntercept') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'burn_corruption_to_fail':
      tokens.push({ kind: 'text', text: t('log.burnsCorruptionToFail') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'burn_blood_to_avoid':
      tokens.push({ kind: 'text', text: t('log.burnsBloodToAvoid') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'diablerise':
      tokens.push({ kind: 'text', text: t('log.diablerizes') })
      if (choice.minion != null) {
        tokens.push({ kind: 'text', text: ' ' }, copyTok(choice.minion, copies))
      }
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'cancel_combat':
      tokens.push({ kind: 'text', text: t('log.cancelsCombat') })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'end_combat':
      tokens.push({ kind: 'text', text: t('log.endsCombat') })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'take_damage_after_resolution':
      tokens.push({ kind: 'text', text: t('log.takesAfterResolutionDamage') })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'torpor_after_resolution':
      tokens.push({ kind: 'text', text: t('log.goesToTorpor') })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'merge':
      tokens.push({ kind: 'text', text: t('log.merges') })
      if (choice.target?.kind === 'card' && copies?.has(choice.target.copy)) {
        tokens.push({ kind: 'text', text: ' ' }, copyTok(choice.target.copy, copies))
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'follow_path':
      if (!choice.value) return
      if (choice.minion != null && copies?.has(choice.minion)) {
        tokens.push(
          copyTok(choice.minion, copies),
          {
            kind: 'text',
            text: t('log.minionFollowsPath', { path: formatValueId(choice.value) }),
          },
        )
      } else {
        tokens.push({
          kind: 'text',
          text: t('log.followsPath', { path: formatValueId(choice.value) }),
        })
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'meet_as':
      if (!choice.value) return
      tokens.push({
        kind: 'text',
        text: t('log.meetsAs', { value: formatValueId(choice.value) }),
      })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'skip_turn':
      tokens.push({ kind: 'text', text: t('log.skipsTurn') })
      out.push({ id: nextLogId++, kind: 'system', tokens })
      return
    case 'withdraw_from_game':
      tokens.push({ kind: 'text', text: t('log.announcesWithdrawal') })
      out.push({ id: nextLogId++, kind: 'system', tokens })
      return
    case 'draw_library':
      tokens.push({ kind: 'text', text: t('log.drawsFromLibrary') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'draw_crypt':
      tokens.push({ kind: 'text', text: t('log.drawsCryptCard') })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'pay_rescue':
      if (choice.amount == null) return
      tokens.push({ kind: 'text', text: t('log.paysRescue', { n: choice.amount }) })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'allocate_to':
      if (choice.amount == null || choice.target?.kind !== 'seat') return
      tokens.push(
        { kind: 'text', text: t('log.allocates', { n: choice.amount }) },
        seatTok(choice.target.seat),
      )
      out.push({ id: nextLogId++, kind: 'referendum', tokens })
      return
    case 'allocate_to_card':
      if (choice.amount == null || choice.target?.kind !== 'card') return
      tokens.push(
        { kind: 'text', text: t('log.allocates', { n: choice.amount }) },
        copyTok(choice.target.copy, copies),
      )
      out.push({ id: nextLogId++, kind: 'referendum', tokens })
      return
    case 'set_x':
      if (choice.amount == null) return
      tokens.push({ kind: 'text', text: t('log.choosesValue', { value: choice.amount }) })
      if (source?.id != null) {
        tokens.push({ kind: 'text', text: ' · ' }, cardTok(source.id))
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_discipline':
    case 'unknown': {
      const fallbackText = choice.text ?? eventText
      if (fallbackText) {
        tokens.push(...tokenizeTextWithDiscs(fallbackText))
        out.push({ id: nextLogId++, kind: 'action', tokens })
      }
      return
    }
    default: {
      const _exhaustive: never = choice.kind
      void _exhaustive
      const fallbackText = choice.text ?? eventText
      if (fallbackText) {
        tokens.push(...tokenizeTextWithDiscs(fallbackText))
        out.push({ id: nextLogId++, kind: 'action', tokens })
      }
      return
    }
  }
}

const HIDDEN_MOVE_SOURCES: ReadonlySet<Zone> = new Set<Zone>([
  'hand',
  'library',
  'crypt',
  'uncontrolled',
  'stored',
  'research',
])

const PLAY_MOVE_DESTS: ReadonlySet<Zone> = new Set<Zone>([
  'ready',
  'torpor',
  'in_play',
  'incapacitated',
])

const PUBLIC_MOVE_DESTS: ReadonlySet<Zone> = new Set<Zone>([
  'ash_heap',
  'removed',
  ...PLAY_MOVE_DESTS,
])

function incCount(map: Map<number, number>, key: number): void {
  map.set(key, (map.get(key) ?? 0) + 1)
}

function consumeCount(map: Map<number, number>, key: number): boolean {
  const n = map.get(key) ?? 0
  if (n <= 0) return false
  map.set(key, n - 1)
  return true
}

export function appendEventsToLog(
  prev: readonly LogEntry[],
  events: readonly Event[],
  opts?: AppendLogOptions,
): LogEntry[] {
  const out = prev.slice(-260)
  const copies = opts?.copies
  const pressState = { continue: opts?.pressContinue ?? false }

  // Frame-wide copies and counts already narrated by explicit events so
  // hidden-to-public `card_moves` never double-log.
  const narratedAny = new Map<number, number>()
  const narratedPlay = new Map<number, number>()
  const narratedCopies = new Set<number>()
  let hasMerge = false
  for (const ev of events) {
    if (ev.kind === 'decided') {
      const c = ev.choice
      if (c.kind === 'merge') {
        hasMerge = true
      } else if (
        (c.kind === 'play' || c.kind === 'employ_from_hand') &&
        c.card?.id != null
      ) {
        incCount(narratedPlay, c.card.id)
      } else if (c.kind === 'discard' && c.card?.id != null) {
        const stored = c.effects?.some(
          (e) => e.detail === 'swap_with_stored' || e.detail === 'on_source',
        )
        if (!stored) incCount(narratedAny, c.card.id)
      } else if (
        (c.kind === 'burn_for_vote' ||
          c.kind === 'find_card' ||
          c.kind === 'take_from' ||
          c.kind === 'ash_vampire' ||
          c.kind === 'version' ||
          c.kind === 'slot') &&
        c.card?.id != null
      ) {
        incCount(narratedAny, c.card.id)
      }
    } else if (
      ev.kind === 'resolved' ||
      ev.kind === 'canceled' ||
      ev.kind === 'revealed'
    ) {
      if (ev.card.copy != null) {
        narratedCopies.add(ev.card.copy)
      } else if (ev.card.id != null) {
        incCount(narratedAny, ev.card.id)
      }
    } else if (ev.kind === 'enters_play') {
      if (ev.card.copy != null) {
        narratedCopies.add(ev.card.copy)
      } else if (ev.card.id != null) {
        incCount(narratedPlay, ev.card.id)
      }
    }
  }

  const dropTrailingEmptyPhase = () => {
    if (out.length > 0 && out[out.length - 1]!.kind === 'phase') {
      out.pop()
    }
  }

  for (const ev of events) {
    switch (ev.kind) {
      case 'turn':
        dropTrailingEmptyPhase()
        out.push({
          id: nextLogId++,
          kind: 'turn',
          tokens: [
            { kind: 'text', text: t('log.turn', { turn: ev.turn }) },
            seatTok(ev.active),
          ],
        })
        break
      case 'phase':
        dropTrailingEmptyPhase()
        out.push({
          id: nextLogId++,
          kind: 'phase',
          tokens: [
            { kind: 'text', text: t('log.phase', { phase: formatPhase(ev.phase).toUpperCase() }) },
          ],
        })
        break
      case 'decided':
        appendDecided(
          out,
          ev.seat,
          ev.window,
          ev.choice,
          pressState,
          copies,
          ev.source,
          ev.text,
        )
        break
      case 'action_starts': {
        const rawSrc = ev.action.card?.id == null ? ev.action.source : null
        const sameAsActing =
          rawSrc != null &&
          ((rawSrc.copy != null && rawSrc.copy === ev.acting.copy) ||
            (rawSrc.copy == null && rawSrc.id != null && rawSrc.id === ev.acting.id))
        const srcCard = sameAsActing ? null : rawSrc
        const sourceId =
          srcCard?.id ??
          (srcCard?.copy != null ? copies?.get(srcCard.copy)?.cardId ?? null : null)
        const sourceName =
          srcCard?.copy != null ? copies?.get(srcCard.copy)?.name ?? null : null
        const prev = out[out.length - 1]
        if (
          prev?.meta?.kind === 'use_ability' &&
          prev.meta.seat === ev.seat &&
          ((sourceId != null && prev.meta.cardId === sourceId) ||
            (prev.meta.cardCopy != null &&
              (prev.meta.cardCopy === rawSrc?.copy || prev.meta.cardCopy === ev.acting.copy)) ||
            (rawSrc?.copy != null && prev.meta.minion === rawSrc.copy) ||
            (prev.meta.cardId == null && prev.meta.minion === ev.acting.copy))
        ) {
          out.pop()
        }
        const tokens: LogToken[] = [
          seatTok(ev.seat),
          { kind: 'text', text: ' ' },
          cardTok(ev.acting.id),
        ]
        if (sourceId != null || sourceName != null) {
          tokens.push(
            { kind: 'text', text: ' → ' },
            sourceId != null
              ? cardTok(sourceId, sourceName ?? undefined)
              : { kind: 'text', text: sourceName! },
          )
        } else {
          tokens.push({
            kind: 'text',
            text: ` → ${formatActionKind(ev.action.kind).toLowerCase()}`,
          })
          if (ev.action.card?.id != null) {
            tokens.push(
              { kind: 'text', text: ' (' },
              cardTok(ev.action.card.id),
              { kind: 'text', text: ')' },
            )
          }
        }
        if (ev.action.target?.kind === 'seat') {
          tokens.push({ kind: 'text', text: ' @ ' }, seatTok(ev.action.target.seat))
        } else if (ev.action.target?.kind === 'card') {
          tokens.push(
            { kind: 'text', text: ' @ ' },
            copyTok(ev.action.target.copy, copies),
          )
        }
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens,
          meta: {
            kind: 'action_starts',
            seat: ev.seat,
            cardId: ev.action.card?.id ?? sourceId ?? null,
          },
        })
        break
      }
      case 'action_ends': {
        const last = out[out.length - 1]
        const outcomeText = formatActionOutcome(ev.outcome)
        if (last?.meta?.kind === 'action_starts' && last.meta.seat === ev.seat) {
          const badge: LogToken =
            ev.outcome === 'succeeds'
              ? { kind: 'delta', text: ' ✓', tone: 'silver' }
              : { kind: 'delta', text: ` · ${outcomeText}`, tone: 'crimson' }
          out[out.length - 1] = {
            ...last,
            tokens: [...last.tokens, badge],
            meta: undefined,
          }
        } else {
          out.push({
            id: nextLogId++,
            kind: 'action',
            tokens: [seatTok(ev.seat), { kind: 'text', text: t('log.actionOutcome', { outcome: outcomeText }) }],
          })
        }
        break
      }
      case 'pool': {
        const last = out[out.length - 1]
        if (
          last?.meta?.kind === 'transfer' &&
          last.meta.seat === ev.seat &&
          ((last.meta.dir === 'in' && ev.delta === -1) ||
            (last.meta.dir === 'out' && ev.delta === 1))
        ) {
          out[out.length - 1] = {
            ...last,
            tokens: transferTokens(ev.seat, last.meta.dir, last.meta.count, ev.pool),
            meta: { ...last.meta, poolAfter: ev.pool },
          }
          break
        }
        const sign = ev.delta > 0 ? `+${ev.delta}` : String(ev.delta)
        const tokens: LogToken[] = [
          seatTok(ev.seat),
          { kind: 'text', text: t('log.poolWord') },
          { kind: 'delta', text: `${sign} (${ev.pool})`, tone: ev.delta < 0 ? 'crimson' : 'silver' },
        ]
        const causeCardId = ev.cause?.card?.id ?? null
        if (causeCardId != null) {
          tokens.push({ kind: 'text', text: ' · ' }, cardTok(causeCardId))
        } else if (ev.cause?.rule && ev.cause.rule !== 'transfer') {
          const ruleLabel = formatCauseRule(ev.cause.rule)
          if (ruleLabel) {
            tokens.push({ kind: 'text', text: ` · ${ruleLabel}` })
          }
        }
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens,
        })
        break
      }
      case 'blood': {
        if (ev.delta === 0) break
        const causeCardId = ev.cause?.card?.id ?? null
        const isSelfCause =
          ev.cause?.card?.copy != null && ev.cause.card.copy === ev.minion
        const last = out[out.length - 1]
        // Host narrates Event::Blood in MinionId order, so +n can precede -n.
        if (
          last?.meta?.kind === 'blood' &&
          last.meta.delta !== 0 &&
          ev.delta === -last.meta.delta &&
          last.meta.causeCardId != null &&
          last.meta.causeCardId === causeCardId &&
          last.meta.minion !== ev.minion
        ) {
          const fromMinion = last.meta.delta < 0 ? last.meta.minion : ev.minion
          const toMinion = last.meta.delta > 0 ? last.meta.minion : ev.minion
          const moved = Math.abs(ev.delta)
          out[out.length - 1] = {
            ...last,
            tokens: [
              copyTok(fromMinion, copies),
              { kind: 'text', text: ' → ' },
              copyTok(toMinion, copies),
              { kind: 'text', text: ' ' },
              { kind: 'delta', text: t('log.bloodCount', { n: moved }), tone: 'silver' },
              { kind: 'text', text: ' · ' },
              cardTok(causeCardId),
            ],
            meta: undefined,
          }
          break
        }
        const sign = ev.delta > 0 ? `+${ev.delta}` : String(ev.delta)
        const minionInfo = copies?.get(ev.minion)
        const tokens: LogToken[] = minionInfo
          ? [copyTok(ev.minion, copies), { kind: 'text', text: ' ' }]
          : [{ kind: 'text', text: t('log.bloodWord') }]
        tokens.push({
          kind: 'delta',
          text: `${sign} (${ev.blood})`,
          tone: ev.delta < 0 ? 'crimson' : 'silver',
        })
        if (causeCardId != null && !isSelfCause) {
          tokens.push({ kind: 'text', text: ' · ' }, cardTok(causeCardId))
        } else if (
          causeCardId == null &&
          ev.cause?.rule &&
          ev.cause.rule !== 'strikes' &&
          ev.cause.rule !== 'transfer'
        ) {
          const ruleLabel = formatCauseRule(ev.cause.rule)
          if (ruleLabel) {
            tokens.push({ kind: 'text', text: ` · ${ruleLabel}` })
          }
        }
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens,
          meta: {
            kind: 'blood',
            minion: ev.minion,
            delta: ev.delta,
            causeCardId,
          },
        })
        break
      }
      case 'enters_play': {
        if (
          ev.card.copy != null &&
          ev.card.id != null &&
          !copies?.has(ev.card.copy)
        ) {
          const baseName = localizedCardName(ev.card.id)
          const suffix =
            ev.card.numbered && ev.card.numbered > 1
              ? ` (${ev.card.numbered})`
              : ''
          copies?.set(ev.card.copy, {
            cardId: ev.card.id,
            name: `${baseName}${suffix}`,
            numbered: ev.card.numbered ?? null,
            seat: ev.seat,
          })
        }
        const last = out[out.length - 1]
        if (last?.meta?.kind === 'influence_out' && last.meta.seat === ev.seat) {
          out[out.length - 1] = {
            ...last,
            tokens: [
              seatTok(ev.seat),
              { kind: 'text', text: t('log.influencesOut') },
              cardTok(ev.card.id),
            ],
            meta: undefined,
          }
          break
        }
        const recentPlayIdx = out.length - 1
        const recentPlay = out[recentPlayIdx]
        const prevPlay = out[recentPlayIdx - 1]
        if (
          ev.card.id != null &&
          ((recentPlay?.meta?.kind === 'play' &&
            recentPlay.meta.seat === ev.seat &&
            recentPlay.meta.cardId === ev.card.id) ||
            (prevPlay?.meta?.kind === 'play' &&
              prevPlay.meta.seat === ev.seat &&
              prevPlay.meta.cardId === ev.card.id))
        ) {
          break
        }
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: t('log.putsInPlayLead') },
            cardTok(ev.card.id),
            { kind: 'text', text: t('log.putsInPlayTail') },
          ],
        })
        break
      }
      case 'combat_begins':
        pressState.continue = false
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: t('log.combatBegins') }],
        })
        break
      case 'strikes': {
        pressState.continue = false
        const aggText = ` ${t('strike.aggLower')}`
        const summary = ev.sides
          .map((s) => {
            const kind = s.strike ? formatStrikeKind(s.strike.kind) : t('log.strikeNone')
            const agg = s.strike?.aggravated ? aggText : ''
            return `${kind}${s.damage > 0 ? ` (${s.damage}${agg})` : agg}`
          })
          .join(t('log.strikeVs'))
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [
            {
              kind: 'text',
              text: t('log.strikeRound', {
                round: ev.round,
                range: formatRange(ev.range).toLowerCase(),
                summary,
              }),
            },
          ],
        })
        break
      }
      case 'action_blocked': {
        const tokens: LogToken[] = [copyTok(ev.blocker, copies)]
        if (ev.joint_blocker != null) {
          tokens.push({ kind: 'text', text: ' + ' }, copyTok(ev.joint_blocker, copies))
        }
        tokens.push({ kind: 'delta', text: t('log.actionBlocked'), tone: 'crimson' })
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens,
        })
        break
      }
      case 'block_fails':
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            copyTok(ev.minion, copies),
            { kind: 'delta', text: t('log.blockFails'), tone: 'crimson' },
          ],
        })
        break
      case 'torpor':
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [
            copyTok(ev.minion, copies),
            {
              kind: 'delta',
              text: ev.enters ? t('log.entersTorpor') : t('log.leavesTorpor'),
              tone: ev.enters ? 'crimson' : 'silver',
            },
          ],
        })
        break
      case 'incapacitated':
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [
            copyTok(ev.minion, copies),
            {
              kind: 'delta',
              text: ev.enters ? t('log.entersIncapacitated') : t('log.leavesIncapacitated'),
              tone: ev.enters ? 'crimson' : 'silver',
            },
          ],
        })
        break
      case 'leaves_play':
        if (ev.minion != null && ev.to === 'ash_heap' && !ev.effect) {
          out.push({
            id: nextLogId++,
            kind: 'combat',
            tokens: [
              ev.card.copy != null && copies?.has(ev.card.copy)
                ? copyTok(ev.card.copy, copies)
                : cardTok(ev.card.id),
              { kind: 'delta', text: t('log.burned'), tone: 'crimson' },
            ],
          })
        }
        break
      case 'combat_ends':
        pressState.continue = false
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: t('log.combatEnds') }],
        })
        break
      case 'referendum_ends':
        out.push({
          id: nextLogId++,
          kind: 'referendum',
          tokens: [
            {
              kind: 'text',
              text: t('log.referendumEnds', {
                outcome: formatReferendumOutcome(ev.outcome),
                for: ev.votes_for,
                against: ev.votes_against,
              }),
            },
          ],
        })
        break
      case 'edge':
        out.push({
          id: nextLogId++,
          kind: 'system',
          tokens:
            ev.seat != null
              ? [seatTok(ev.seat), { kind: 'text', text: t('log.gainsEdge') }]
              : [{ kind: 'text', text: t('log.edgeBurned') }],
        })
        break
      case 'ousted':
        out.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'delta', text: t('log.ousted'), tone: 'crimson' }],
        })
        break
      case 'withdrew':
        out.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'text', text: t('log.withdrew') }],
        })
        break
      case 'canceled':
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [seatTok(ev.seat), { kind: 'text', text: t('log.canceled') }, cardTok(ev.card.id)],
        })
        break
      case 'revealed':
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [seatTok(ev.seat), { kind: 'text', text: t('log.reveals') }, cardTok(ev.card.id)],
        })
        break
      case 'looked': {
        const tokens: LogToken[] = []
        pushTemplateTokens(tokens, rawTemplate('log.lookedAt'), {
          seat: seatTok(ev.seat),
          zone: formatZoneLower(ev.zone ?? 'hand'),
        })
        ev.cards.forEach((c, idx) => {
          if (idx > 0) tokens.push({ kind: 'text', text: ', ' })
          tokens.push(cardTok(c.id))
        })
        out.push({ id: nextLogId++, kind: 'system', tokens })
        break
      }
      case 'undone':
        pressState.continue = false
        out.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'text', text: t('log.undidLastMove') }],
        })
        break
      case 'draw': {
        const causeCardId = ev.cause?.card?.id ?? null
        if (causeCardId == null) break
        const key = ev.crypt
          ? ev.n === 1
            ? 'log.drawsCryptCard'
            : 'log.drawsCryptCards'
          : ev.n === 1
            ? 'log.drawsCard'
            : 'log.drawsCards'
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: ' ' + t(key, { n: ev.n }) },
            { kind: 'text', text: ' · ' },
            cardTok(causeCardId),
          ],
        })
        break
      }
      case 'card_moves': {
        if (
          ev.face_down ||
          ev.card.id == null ||
          !HIDDEN_MOVE_SOURCES.has(ev.from.zone) ||
          !PUBLIC_MOVE_DESTS.has(ev.to.zone)
        ) {
          break
        }
        if (ev.card.copy != null && narratedCopies.has(ev.card.copy)) {
          narratedCopies.delete(ev.card.copy)
          break
        }
        const cardId = ev.card.id
        if (PLAY_MOVE_DESTS.has(ev.to.zone)) {
          const last = out[out.length - 1]
          if (
            ev.from.zone === 'uncontrolled' &&
            last?.meta?.kind === 'influence_out' &&
            last.meta.seat === ev.to.seat
          ) {
            out[out.length - 1] = {
              ...last,
              tokens: [
                seatTok(ev.to.seat),
                { kind: 'text', text: t('log.influencesOut') },
                cardTok(cardId),
              ],
              meta: undefined,
            }
            break
          }
          if (hasMerge && ev.card.crypt && ev.from.zone === 'uncontrolled') break
          if (consumeCount(narratedPlay, cardId) || consumeCount(narratedAny, cardId)) {
            break
          }
          out.push({
            id: nextLogId++,
            kind: 'action',
            tokens: [
              seatTok(ev.to.seat),
              { kind: 'text', text: t('log.putsInPlayLead') },
              cardTok(cardId),
              { kind: 'text', text: t('log.putsInPlayTail') },
            ],
          })
          break
        }
        if (consumeCount(narratedAny, cardId)) break
        if (ev.from.zone === 'hand' && ev.to.zone === 'ash_heap') {
          out.push({
            id: nextLogId++,
            kind: 'action',
            tokens: [
              seatTok(ev.from.seat),
              { kind: 'text', text: ' ' + t('log.discards') },
              cardTok(cardId),
            ],
          })
        } else {
          const tokens: LogToken[] = []
          pushTemplateTokens(
            tokens,
            rawTemplate(
              ev.to.zone === 'removed' ? 'log.removesFromZone' : 'log.burnsFromZone',
            ),
            {
              seat: seatTok(ev.from.seat),
              card: cardTok(cardId),
              zone: formatZoneLower(ev.from.zone),
            },
          )
          out.push({ id: nextLogId++, kind: 'action', tokens })
        }
        break
      }
      case 'auto_passed':
      case 'turn_order':
      case 'transfers':
      case 'hand':
      case 'resolved':
      case 'moves':
      case 'locked':
      case 'counters':
      case 'vandal_counters':
      case 'controller':
      case 'capacity':
      case 'markers':
      case 'traits':
      case 'disciplines':
      case 'minion_stats':
      case 'victory_points':
      case 'title':
      case 'sect':
      case 'withdrawal_announced':
      case 'withdrawal_broken':
      case 'acting_changes':
      case 'action_state':
      case 'referendum_state':
      case 'combat_state':
      case 'strike_declared':
      case 'active_effects':
        break
      default: {
        const _exhaustive: never = ev
        void _exhaustive
        break
      }
    }
  }

  return out
}

export function formatEventsToLog(events: readonly Event[]): LogEntry[] {
  return appendEventsToLog([], events)
}
