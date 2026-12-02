import type { Event, OptionView } from '@krcg/zvtes-client'
import { cardDisplayName } from '../cards/catalog'
import { seatLetter } from './seating'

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
  | { kind: 'action_starts'; seat: number; cardId?: number | null }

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
  const verb = dir === 'in' ? 'transfers' : 'withdraws'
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

function appendDecided(out: LogEntry[], seat: number, choice: OptionView): void {
  if (choice.kind === 'pass') return

  if (choice.kind === 'transfer' || choice.kind === 'withdraw') {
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

  if (choice.kind === 'play' && choice.card?.id != null) {
    tokens.push({ kind: 'text', text: 'plays ' }, cardTok(choice.card.id))
    if (choice.mode?.disciplines && choice.mode.disciplines.length > 0) {
      tokens.push({ kind: 'text', text: ' ' })
      for (const d of choice.mode.disciplines) {
        tokens.push({ kind: 'disc', code: d.discipline, superior: d.superior })
      }
    }
    if (choice.target?.kind === 'seat') {
      tokens.push({ kind: 'text', text: ' → ' }, seatTok(choice.target.seat))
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
    choice.kind === 'cast_card_vote'
  ) {
    tokens.push({
      kind: 'text',
      text: `votes ${choice.favor ? 'FOR' : 'AGAINST'}`,
    })
    out.push({ id: nextLogId++, kind: 'referendum', tokens })
    return
  }

  if (choice.text) {
    tokens.push(...tokenizeTextWithDiscs(choice.text))
    out.push({ id: nextLogId++, kind: 'action', tokens })
  }
}

export function appendEventsToLog(
  prev: readonly LogEntry[],
  events: readonly Event[],
): LogEntry[] {
  const out = prev.slice(-260)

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
        appendDecided(out, ev.seat, ev.choice)
        break
      case 'action_starts': {
        const tokens: LogToken[] = [
          seatTok(ev.seat),
          { kind: 'text', text: ' ' },
          cardTok(ev.acting.id),
          { kind: 'text', text: ` → ${ev.action.kind.replace(/_/g, ' ')}` },
        ]
        if (ev.action.card?.id != null) {
          tokens.push(
            { kind: 'text', text: ' (' },
            cardTok(ev.action.card.id),
            { kind: 'text', text: ')' },
          )
        }
        if (ev.action.target?.kind === 'seat') {
          tokens.push({ kind: 'text', text: ' @ ' }, seatTok(ev.action.target.seat))
        }
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens,
          meta: { kind: 'action_starts', seat: ev.seat, cardId: ev.action.card?.id ?? null },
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
        const sign = ev.delta > 0 ? `+${ev.delta}` : String(ev.delta)
        out.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            { kind: 'text', text: 'Blood ' },
            { kind: 'delta', text: `${sign} (${ev.blood})`, tone: ev.delta < 0 ? 'crimson' : 'silver' },
            ...(ev.cause?.card?.id != null
              ? [{ kind: 'text', text: ' · ' } as LogToken, cardTok(ev.cause.card.id)]
              : []),
          ],
        })
        break
      }
      case 'enters_play': {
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
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: 'Combat begins' }],
        })
        break
      case 'strikes': {
        const summary = ev.sides
          .map(
            (s) =>
              `${s.strike?.kind.replace(/_/g, ' ') ?? 'none'}${s.damage > 0 ? ` (${s.damage})` : ''}`,
          )
          .join(' vs ')
        out.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: `R${ev.round} (${ev.range}): ${summary}` }],
        })
        break
      }
      case 'combat_ends':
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
