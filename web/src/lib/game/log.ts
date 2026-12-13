import type {
  CardRef,
  DisciplineLevel,
  Event,
  OptionView,
  TableView,
} from '@krcg/zvtes-client'
import { cardDisplayName } from '@krcg/vtes-card/core'
import {
  DISCIPLINE_NAMES,
  formatDisciplineName,
  formatValueId,
  formatVoteAmounts,
  isCombatPressChoice,
} from './interaction'
import { seatLetter } from './seating'

export interface CopyInfo {
  cardId: number | null
  name: string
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
        const suffix =
          m.card.numbered && m.card.numbered > 1 ? ` (${m.card.numbered})` : ''
        dir.set(m.card.copy, {
          cardId: m.card.id ?? null,
          name: `${m.name}${suffix}`,
          seat: s.seat,
        })
      }
      for (const att of m.cards) {
        if (att.card.copy != null) {
          dir.set(att.card.copy, {
            cardId: att.card.id ?? null,
            name: cardDisplayName(att.card.id),
            seat: s.seat,
          })
        }
      }
    }
    for (const ip of s.in_play) {
      if (ip.card.copy != null) {
        dir.set(ip.card.copy, {
          cardId: ip.card.id ?? null,
          name: cardDisplayName(ip.card.id),
          seat: s.seat,
        })
      }
    }
    for (const u of s.uncontrolled) {
      if (u.card.copy != null) {
        dir.set(u.card.copy, {
          cardId: u.card.id ?? null,
          name: cardDisplayName(u.card.id, 'Uncontrolled'),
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
    return { kind: 'card', cardId, name: cardDisplayName(cardId, fallback) }
  }
  return { kind: 'text', text: fallback ?? 'card' }
}

function transferTokens(
  seat: number,
  dir: 'in' | 'out',
  count: number,
  poolAfter?: number,
): LogToken[] {
  const verb = dir === 'in' ? 'transfers' : 'transfers back'
  const deltaText = dir === 'in' ? `+${count} blood` : `-${count} blood`
  const tokens: LogToken[] = [
    seatTok(seat),
    { kind: 'text', text: ` ${verb} ` },
    { kind: 'delta', text: deltaText, tone: dir === 'in' ? 'silver' : 'crimson' },
  ]
  if (poolAfter != null) {
    tokens.push({ kind: 'text', text: ` (pool ${poolAfter})` })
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

export interface PaceFeatured {
  cardId: number | null
  seat: number | null
  tag: string
  caption: string
  disciplines?: DisciplineLevel[]
  canceled?: boolean
}

export interface PaceBeat {
  delayMs: number
  relevant: boolean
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

  for (const ev of events) {
    if (ev.kind === 'decided' && ev.seat !== selfSeat && ev.choice.kind === 'play' && ev.choice.card?.id != null) {
      const targetsSelf =
        (ev.choice.target?.kind === 'seat' && ev.choice.target.seat === selfSeat) ||
        (ev.choice.target?.kind === 'card' &&
          (seatOwnsCopy(ev.choice.target.copy, selfSeat, viewBefore, copies) ||
            seatOwnsCopy(ev.choice.target.copy, selfSeat, viewAfter, copies)))
      if (inInteraction || targetsSelf || onSelfTurn) {
        const name = cardDisplayName(ev.choice.card.id)
        const typeNote = ev.choice.mode?.card_type
          ? ` (${ev.choice.mode.card_type.replace(/_/g, ' ')})`
          : ''
        const discs =
          ev.choice.mode?.disciplines?.filter((d) => Boolean(d.discipline)) ?? []
        featured = {
          cardId: ev.choice.card.id,
          seat: ev.seat,
          tag: 'PLAYED',
          caption: `${seatLetter(ev.seat)} plays ${name}${typeNote}`,
          ...(discs.length > 0 ? { disciplines: discs } : {}),
        }
      }
    } else if (ev.kind === 'canceled' && (ev.seat === selfSeat || inInteraction)) {
      const name = cardDisplayName(ev.card.id)
      featured = {
        cardId: ev.card.id ?? null,
        seat: ev.seat,
        tag: 'CANCELED',
        caption: `${name} canceled`,
        canceled: true,
      }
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
        tag: 'BLOCK FAILS',
        caption: `${info?.name ?? 'Minion'} block fails`,
      }
    } else if (ev.kind === 'strikes' && inInteraction) {
      const summary = ev.sides
        .map((s) => {
          const kind = s.strike?.kind.replace(/_/g, ' ') ?? 'none'
          const agg = s.strike?.aggravated ? ' agg' : ''
          return `${kind}${s.damage > 0 ? ` (${s.damage}${agg})` : agg}`
        })
        .join(' vs ')
      featured = {
        cardId: null,
        seat: null,
        tag: `COMBAT R${ev.round}`,
        caption: `${ev.range}: ${summary}`,
      }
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
        tag: 'TORPOR',
        caption: `${info?.name ?? 'Minion'} goes to torpor`,
      }
    } else if (
      ev.kind === 'leaves_play' &&
      ev.minion != null &&
      ev.to === 'ash_heap' &&
      !ev.effect &&
      (inInteraction ||
        seatOwnsCopy(ev.card.copy, selfSeat, viewBefore, copies))
    ) {
      const name =
        (ev.card.copy != null ? copies?.get(ev.card.copy)?.name : null) ??
        cardDisplayName(ev.card.id)
      featured = {
        cardId: ev.card.id ?? null,
        seat: ev.seat ?? null,
        tag: 'BURNED',
        caption: `${name} burned`,
      }
    }
  }

  if (featured) {
    return { delayMs: RELEVANT_HOLD_MS, relevant: true, featured }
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
        return { kind: 'card', cardId: info.cardId, name: info.name }
      }
      return { kind: 'text', text: info.name }
    }
  }
  return { kind: 'text', text: fallback ?? (copy != null ? `#${copy}` : 'card') }
}

const SILENT_DECIDED_KINDS = new Set<string>([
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
  if (SILENT_DECIDED_KINDS.has(choice.kind)) return

  if (choice.kind === 'use_press') {
    pressState.continue = !pressState.continue
    out.push({
      id: nextLogId++,
      kind: 'combat',
      tokens: [
        seatTok(seat),
        { kind: 'text', text: ' ' },
        pressState.continue
          ? { kind: 'delta', text: 'presses to continue', tone: 'silver' }
          : {
              kind: 'delta',
              text: 'presses to end (cancels press)',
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
    tokens.push({ kind: 'text', text: 'plays ' }, cardTok(choice.card.id))
    if (choice.mode?.disciplines && choice.mode.disciplines.length > 0) {
      tokens.push({ kind: 'text', text: ' ' })
      for (const d of choice.mode.disciplines) {
        tokens.push({ kind: 'disc', code: d.discipline, superior: d.superior })
      }
    }
    if (choice.mode?.card_type) {
      tokens.push({
        kind: 'text',
        text: ` (${choice.mode.card_type.replace(/_/g, ' ')})`,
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
    tokens.push({ kind: 'text', text: 'attempts to block' })
    if (choice.minion != null && copies?.has(choice.minion)) {
      tokens.push({ kind: 'text', text: ' with ' }, copyTok(choice.minion, copies))
    }
    out.push({ id: nextLogId++, kind: 'action', tokens })
    return
  }

  if (choice.kind === 'influence_out') {
    tokens.push({ kind: 'text', text: 'influences out a vampire' })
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
    const side = choice.favor ? 'FOR' : 'AGAINST'
    const amount = formatVoteAmounts(choice)
    if (choice.kind === 'cast_votes') {
      if (choice.minion != null && copies?.has(choice.minion)) {
        tokens.push(copyTok(choice.minion, copies), { kind: 'text', text: ': ' })
      }
      tokens.push({
        kind: 'text',
        text: amount ? `casts ${amount} ${side}` : `votes ${side}`,
      })
    } else if (choice.kind === 'cast_edge') {
      tokens.push({
        kind: 'text',
        text: amount ? `burns Edge (${amount}) ${side}` : `burns Edge ${side}`,
      })
    } else if (choice.kind === 'cast_granted_votes') {
      tokens.push({
        kind: 'text',
        text: amount ? `casts granted ${amount} ${side}` : `casts granted votes ${side}`,
      })
    } else if (choice.kind === 'cast_card_vote') {
      const burnsPool = choice.effects?.some(
        (e) => e.kind === 'pool' && (e.n ?? 0) < 0,
      )
      tokens.push({
        kind: 'text',
        text: burnsPool
          ? `burns 1 pool for ${amount ?? 'votes'} ${side}`
          : amount
            ? `casts card vote (${amount}) ${side}`
            : `casts card vote ${side}`,
      })
    } else {
      if (choice.card?.id != null) {
        tokens.push(
          { kind: 'text', text: 'burns ' },
          cardTok(choice.card.id),
          { kind: 'text', text: ` for ${amount ?? '1 vote'} ${side}` },
        )
      } else {
        tokens.push({
          kind: 'text',
          text: `burns a card for ${amount ?? '1 vote'} ${side}`,
        })
      }
    }
    out.push({ id: nextLogId++, kind: 'referendum', tokens })
    return
  }

  if (
    (choice.kind === 'slot' || choice.kind === 'choose_discipline') &&
    choice.value &&
    DISCIPLINE_NAMES[choice.value.toLowerCase()]
  ) {
    const code = choice.value.toLowerCase()
    tokens.push(
      { kind: 'text', text: 'chooses ' },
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
        tokens.push({ kind: 'text', text: 'swaps ' }, cardTok(choice.card.id))
        if (storeEff.card != null) {
          tokens.push({ kind: 'text', text: ' with stored on ' }, cardTok(storeEff.card))
        }
      } else if (storeEff?.detail === 'on_source') {
        tokens.push({ kind: 'text', text: 'stores ' }, cardTok(choice.card.id))
      } else {
        tokens.push({ kind: 'text', text: 'discards ' }, cardTok(choice.card.id))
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
      tokens.push({ kind: 'text', text: 'uses ' }, srcTok)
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
      tokens.push({ kind: 'text', text: 'pays to cancel' })
      if (source?.id != null) {
        tokens.push({ kind: 'text', text: ' ' }, cardTok(source.id))
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'pay_block_toll':
      tokens.push({ kind: 'text', text: 'pays block toll' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'resolve_rider': {
      const tok = cardRefTok(choice.card, copies) ?? cardRefTok(source, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: 'resolves ' }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'resolve_printed': {
      if (choice.minion == null) return
      tokens.push({ kind: 'text', text: 'resolves ' }, copyTok(choice.minion, copies))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'burn_in_play': {
      const tok = cardRefTok(choice.card, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: 'burns ' }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'pay_contest':
    case 'yield_contest': {
      const verb = choice.kind === 'pay_contest' ? 'keeps contesting ' : 'yields '
      const tok =
        cardRefTok(choice.card, copies) ??
        (choice.minion != null ? copyTok(choice.minion, copies) : null)
      if (!tok) return
      tokens.push({ kind: 'text', text: verb }, tok)
      if (choice.value === 'title') {
        tokens.push({ kind: 'text', text: "'s title" })
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'name_card':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'names ' }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'find_card':
    case 'take_from':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'takes ' }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'ash_vampire':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'picks ' }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'take_equipment': {
      const tok = cardRefTok(choice.card, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: 'takes ' }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'bottom':
      if (choice.card?.id == null) return
      tokens.push(
        { kind: 'text', text: 'puts ' },
        cardTok(choice.card.id),
        { kind: 'text', text: ' on bottom of library' },
      )
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'draw_stored':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'draws ' }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'employ_from_hand':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'employs ' }, cardTok(choice.card.id))
      out.push({
        id: nextLogId++,
        kind: 'action',
        tokens,
        meta: { kind: 'play', seat, cardId: choice.card.id },
      })
      return
    case 'version':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'chooses ' }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_seat':
      if (choice.target?.kind !== 'seat') return
      tokens.push({ kind: 'text', text: 'chooses ' }, seatTok(choice.target.seat))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_minion':
      if (choice.minion == null) return
      tokens.push({ kind: 'text', text: 'chooses ' }, copyTok(choice.minion, copies))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'choose_card': {
      const tok = cardRefTok(choice.card, copies)
      if (!tok) return
      tokens.push({ kind: 'text', text: 'chooses ' }, tok)
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    }
    case 'choose_clan':
    case 'choose_circle':
      if (!choice.value) return
      tokens.push({ kind: 'text', text: `chooses ${formatValueId(choice.value)}` })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'slot':
      if (choice.card?.id == null) return
      tokens.push({ kind: 'text', text: 'chooses ' }, cardTok(choice.card.id))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'use_maneuver': {
      const range = choice.effects?.find((e) => e.range)?.range
      tokens.push({
        kind: 'text',
        text: range ? `maneuvers to ${range}` : 'maneuvers',
      })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    }
    case 'use_prevent':
      tokens.push({ kind: 'text', text: 'prevents damage' })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'gain_strength': {
      const bonus = choice.effects?.find((e) => e.kind === 'strength' && e.n != null)?.n
      tokens.push({
        kind: 'text',
        text: bonus != null ? `gains +${bonus} strength` : 'gains strength',
      })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    }
    case 'continue_action':
      tokens.push({ kind: 'text', text: 'continues action' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'unlock_for_blood':
    case 'unlock_infernal':
    case 'burn_corruption_to_unlock':
      if (choice.minion == null) return
      tokens.push({ kind: 'text', text: 'unlocks ' }, copyTok(choice.minion, copies))
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'burn_blood_for_intercept':
      tokens.push({ kind: 'text', text: 'burns blood for +1 intercept' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'burn_corruption_to_fail':
      tokens.push({ kind: 'text', text: 'burns corruption to fail block' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'burn_blood_to_avoid':
      tokens.push({ kind: 'text', text: 'burns blood to avoid damage' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'diablerise':
      tokens.push({ kind: 'text', text: 'diablerizes' })
      if (choice.minion != null) {
        tokens.push({ kind: 'text', text: ' ' }, copyTok(choice.minion, copies))
      }
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'cancel_combat':
      tokens.push({ kind: 'text', text: 'cancels combat' })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'end_combat':
      tokens.push({ kind: 'text', text: 'ends combat' })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'take_damage_after_resolution':
      tokens.push({ kind: 'text', text: 'takes after-resolution damage' })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'torpor_after_resolution':
      tokens.push({ kind: 'text', text: 'goes to torpor' })
      out.push({ id: nextLogId++, kind: 'combat', tokens })
      return
    case 'merge':
      tokens.push({ kind: 'text', text: 'merges' })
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
          { kind: 'text', text: ` follows Path of ${formatValueId(choice.value)}` },
        )
      } else {
        tokens.push({
          kind: 'text',
          text: `follows Path of ${formatValueId(choice.value)}`,
        })
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'meet_as':
      if (!choice.value) return
      tokens.push({
        kind: 'text',
        text: `meets requirement as ${formatValueId(choice.value)}`,
      })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'skip_turn':
      tokens.push({ kind: 'text', text: 'skips turn' })
      out.push({ id: nextLogId++, kind: 'system', tokens })
      return
    case 'withdraw_from_game':
      tokens.push({ kind: 'text', text: 'announces withdrawal' })
      out.push({ id: nextLogId++, kind: 'system', tokens })
      return
    case 'draw_library':
      tokens.push({ kind: 'text', text: 'draws from library' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'draw_crypt':
      tokens.push({ kind: 'text', text: 'draws a crypt card' })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'pay_rescue':
      if (choice.amount == null) return
      tokens.push({ kind: 'text', text: `pays ${choice.amount} blood for rescue` })
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    case 'allocate_to':
      if (choice.amount == null || choice.target?.kind !== 'seat') return
      tokens.push(
        { kind: 'text', text: `allocates ${choice.amount} → ` },
        seatTok(choice.target.seat),
      )
      out.push({ id: nextLogId++, kind: 'referendum', tokens })
      return
    case 'allocate_to_card':
      if (choice.amount == null || choice.target?.kind !== 'card') return
      tokens.push(
        { kind: 'text', text: `allocates ${choice.amount} → ` },
        copyTok(choice.target.copy, copies),
      )
      out.push({ id: nextLogId++, kind: 'referendum', tokens })
      return
    case 'set_x':
      if (choice.amount == null) return
      tokens.push({ kind: 'text', text: `chooses ${choice.amount}` })
      if (source?.id != null) {
        tokens.push({ kind: 'text', text: ' · ' }, cardTok(source.id))
      }
      out.push({ id: nextLogId++, kind: 'action', tokens })
      return
    default: {
      const fallbackText = choice.text ?? eventText
      if (fallbackText) {
        tokens.push(...tokenizeTextWithDiscs(fallbackText))
        out.push({ id: nextLogId++, kind: 'action', tokens })
      }
      return
    }
  }
}

export function appendEventsToLog(
  prev: readonly LogEntry[],
  events: readonly Event[],
  opts?: AppendLogOptions,
): LogEntry[] {
  const out = prev.slice(-260)
  const copies = opts?.copies
  const pressState = { continue: opts?.pressContinue ?? false }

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
            { kind: 'text', text: `Turn ${ev.turn} · ` },
            seatTok(ev.active),
          ],
        })
        break
      case 'phase':
        dropTrailingEmptyPhase()
        out.push({
          id: nextLogId++,
          kind: 'phase',
          tokens: [{ kind: 'text', text: `${ev.phase.toUpperCase()} PHASE` }],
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
            text: ` → ${ev.action.kind.replace(/_/g, ' ')}`,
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
        if (last?.meta?.kind === 'action_starts' && last.meta.seat === ev.seat) {
          const badge: LogToken =
            ev.outcome === 'succeeds'
              ? { kind: 'delta', text: ' ✓', tone: 'silver' }
              : { kind: 'delta', text: ` · ${ev.outcome}`, tone: 'crimson' }
          out[out.length - 1] = {
            ...last,
            tokens: [...last.tokens, badge],
            meta: undefined,
          }
        } else {
          out.push({
            id: nextLogId++,
            kind: 'action',
            tokens: [seatTok(ev.seat), { kind: 'text', text: ` action ${ev.outcome}` }],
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
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: ' pool ' },
            { kind: 'delta', text: `${sign} (${ev.pool})`, tone: ev.delta < 0 ? 'crimson' : 'silver' },
          ],
        })
        break
      }
      case 'blood': {
        if (ev.delta === 0) break
        const causeCardId = ev.cause?.card?.id ?? null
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
              { kind: 'delta', text: `${moved} blood`, tone: 'silver' },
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
          : [{ kind: 'text', text: 'Blood ' }]
        tokens.push({
          kind: 'delta',
          text: `${sign} (${ev.blood})`,
          tone: ev.delta < 0 ? 'crimson' : 'silver',
        })
        if (causeCardId != null) {
          tokens.push({ kind: 'text', text: ' · ' }, cardTok(causeCardId))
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
          const suffix =
            ev.card.numbered && ev.card.numbered > 1
              ? ` (${ev.card.numbered})`
              : ''
          copies?.set(ev.card.copy, {
            cardId: ev.card.id,
            name: `${cardDisplayName(ev.card.id)}${suffix}`,
            seat: ev.seat,
          })
        }
        const last = out[out.length - 1]
        if (last?.meta?.kind === 'influence_out' && last.meta.seat === ev.seat) {
          out[out.length - 1] = {
            ...last,
            tokens: [
              seatTok(ev.seat),
              { kind: 'text', text: ' influences out ' },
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
            { kind: 'text', text: ' puts ' },
            cardTok(ev.card.id),
            { kind: 'text', text: ' in play' },
          ],
        })
        break
      }
      case 'combat_begins':
        pressState.continue = false
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: 'Combat begins' }],
        })
        break
      case 'strikes': {
        pressState.continue = false
        const summary = ev.sides
          .map((s) => {
            const kind = s.strike?.kind.replace(/_/g, ' ') ?? 'none'
            const agg = s.strike?.aggravated ? ' agg' : ''
            return `${kind}${s.damage > 0 ? ` (${s.damage}${agg})` : agg}`
          })
          .join(' vs ')
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: `R${ev.round} (${ev.range}): ${summary}` }],
        })
        break
      }
      case 'block_fails':
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            copyTok(ev.minion, copies),
            { kind: 'delta', text: ' block fails', tone: 'crimson' },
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
              text: ev.enters ? ' goes to torpor' : ' leaves torpor',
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
              text: ev.enters ? ' incapacitated' : ' leaves incapacitated',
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
              { kind: 'delta', text: ' burned', tone: 'crimson' },
            ],
          })
        }
        break
      case 'combat_ends':
        pressState.continue = false
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: 'Combat ends' }],
        })
        break
      case 'referendum_ends':
        out.push({
          id: nextLogId++,
          kind: 'referendum',
          tokens: [
            {
              kind: 'text',
              text: `Referendum ${ev.outcome} (${ev.votes_for}–${ev.votes_against})`,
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
              ? [seatTok(ev.seat), { kind: 'text', text: ' gains the Edge' }]
              : [{ kind: 'text', text: 'The Edge is burned' }],
        })
        break
      case 'ousted':
        out.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'delta', text: ' OUSTED', tone: 'crimson' }],
        })
        break
      case 'withdrew':
        out.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'text', text: ' withdrew from the game' }],
        })
        break
      case 'canceled':
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [seatTok(ev.seat), { kind: 'text', text: ' canceled: ' }, cardTok(ev.card.id)],
        })
        break
      case 'revealed':
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [seatTok(ev.seat), { kind: 'text', text: ' reveals ' }, cardTok(ev.card.id)],
        })
        break
      case 'looked': {
        const tokens: LogToken[] = [
          { kind: 'text', text: 'Looked at ' },
          seatTok(ev.seat),
          { kind: 'text', text: ` ${ev.zone ?? 'hand'}: ` },
        ]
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
          tokens: [seatTok(ev.seat), { kind: 'text', text: ' undid last move' }],
        })
        break
      default:
        break
    }
  }

  return out
}

export function formatEventsToLog(events: readonly Event[]): LogEntry[] {
  return appendEventsToLog([], events)
}
