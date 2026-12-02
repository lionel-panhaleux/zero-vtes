import type { Event, OptionView } from '@krcg/zvtes-client'
import { cardDisplayName } from '../cards/catalog'
import { seatLetter } from './seating'

export type LogToken =
  | { kind: 'text'; text: string }
  | { kind: 'seat'; seat: number; letter: string }
  | { kind: 'card'; cardId: number; name: string }
  | { kind: 'disc'; code: string; superior: boolean }
  | { kind: 'delta'; text: string; tone: 'crimson' | 'silver' | 'muted' }

export interface LogEntry {
  id: number
  kind: 'turn' | 'phase' | 'action' | 'combat' | 'referendum' | 'system'
  tokens: LogToken[]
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

function formatDecided(seat: number, choice: OptionView): LogEntry | null {
  if (choice.kind === 'pass') return null
  const tokens: LogToken[] = [seatTok(seat), { kind: 'text', text: ' ' }]

  if (choice.kind === 'play' && choice.card?.id != null) {
    tokens.push({ kind: 'text', text: 'plays ' }, cardTok(choice.card.id))
    if (choice.mode?.disciplines && choice.mode.disciplines.length > 0) {
      tokens.push({ kind: 'text', text: ' ' })
      for (const d of choice.mode.disciplines) {
        tokens.push({ kind: 'disc', code: d.discipline, superior: d.superior })
      }
    }
    return { id: nextLogId++, kind: 'action', tokens }
  }

  if (choice.kind === 'declare_block') {
    tokens.push({ kind: 'text', text: 'attempts to block' })
    return { id: nextLogId++, kind: 'action', tokens }
  }

  if (choice.kind === 'transfer' || choice.kind === 'withdraw') {
    tokens.push({
      kind: 'text',
      text: choice.kind === 'transfer' ? 'transfers +1 blood' : 'withdraws -1 blood',
    })
    return { id: nextLogId++, kind: 'action', tokens }
  }

  if (choice.kind === 'influence_out') {
    tokens.push({ kind: 'text', text: 'influences out a vampire' })
    return { id: nextLogId++, kind: 'action', tokens }
  }

  if (choice.kind === 'cast_votes' || choice.kind === 'cast_edge' || choice.kind === 'cast_card_vote') {
    tokens.push({
      kind: 'text',
      text: `votes ${choice.favor ? 'FOR' : 'AGAINST'}`,
    })
    return { id: nextLogId++, kind: 'referendum', tokens }
  }

  if (choice.text) {
    tokens.push(...tokenizeTextWithDiscs(choice.text))
    return { id: nextLogId++, kind: 'action', tokens }
  }

  return null
}

export function formatEventsToLog(events: readonly Event[]): LogEntry[] {
  const entries: LogEntry[] = []

  for (const ev of events) {
    switch (ev.kind) {
      case 'turn':
        entries.push({
          id: nextLogId++,
          kind: 'turn',
          tokens: [
            { kind: 'text', text: `Turn ${ev.turn} · ` },
            seatTok(ev.active),
          ],
        })
        break
      case 'phase':
        entries.push({
          id: nextLogId++,
          kind: 'phase',
          tokens: [{ kind: 'text', text: `${ev.phase.toUpperCase()} PHASE` }],
        })
        break
      case 'decided': {
        const line = formatDecided(ev.seat, ev.choice)
        if (line) entries.push(line)
        break
      }
      case 'action_starts': {
        const tokens: LogToken[] = [
          seatTok(ev.seat),
          { kind: 'text', text: ' ' },
          cardTok(ev.acting.id),
          { kind: 'text', text: ` → ${ev.action.kind.replace(/_/g, ' ')}` },
        ]
        if (ev.action.card?.id != null) {
          tokens.push({ kind: 'text', text: ' (' }, cardTok(ev.action.card.id), { kind: 'text', text: ')' })
        }
        if (ev.action.target?.kind === 'seat') {
          tokens.push({ kind: 'text', text: ' @ ' }, seatTok(ev.action.target.seat))
        }
        entries.push({ id: nextLogId++, kind: 'action', tokens })
        break
      }
      case 'action_ends':
        entries.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: ` action ${ev.outcome}` },
          ],
        })
        break
      case 'pool': {
        const sign = ev.delta > 0 ? `+${ev.delta}` : String(ev.delta)
        entries.push({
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
        entries.push({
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
      case 'enters_play':
        entries.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: ' enters play: ' },
            cardTok(ev.card.id),
          ],
        })
        break
      case 'combat_begins':
        entries.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: 'Combat begins' }],
        })
        break
      case 'strikes': {
        const summary = ev.sides
          .map((s) => `${s.strike?.kind.replace(/_/g, ' ') ?? 'none'}${s.damage > 0 ? ` (${s.damage})` : ''}`)
          .join(' vs ')
        entries.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: `R${ev.round} (${ev.range}): ${summary}` }],
        })
        break
      }
      case 'combat_ends':
        entries.push({
          id: nextLogId++,
          kind: 'combat',
          tokens: [{ kind: 'text', text: 'Combat ends' }],
        })
        break
      case 'referendum_ends':
        entries.push({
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
        entries.push({
          id: nextLogId++,
          kind: 'system',
          tokens:
            ev.seat != null
              ? [seatTok(ev.seat), { kind: 'text', text: ' gains the Edge' }]
              : [{ kind: 'text', text: 'The Edge is burned' }],
        })
        break
      case 'ousted':
        entries.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [
            seatTok(ev.seat),
            { kind: 'delta', text: ' OUSTED', tone: 'crimson' },
          ],
        })
        break
      case 'withdrew':
        entries.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'text', text: ' withdrew from the game' }],
        })
        break
      case 'canceled':
        entries.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: ' canceled: ' },
            cardTok(ev.card.id),
          ],
        })
        break
      case 'revealed':
        entries.push({
          id: nextLogId++,
          kind: 'action',
          tokens: [
            seatTok(ev.seat),
            { kind: 'text', text: ' reveals ' },
            cardTok(ev.card.id),
          ],
        })
        break
      case 'looked': {
        const tokens: LogToken[] = [
          { kind: 'text', text: `Looked at ` },
          seatTok(ev.seat),
          { kind: 'text', text: ` ${ev.zone ?? 'hand'}: ` },
        ]
        ev.cards.forEach((c, idx) => {
          if (idx > 0) tokens.push({ kind: 'text', text: ', ' })
          tokens.push(cardTok(c.id))
        })
        entries.push({ id: nextLogId++, kind: 'system', tokens })
        break
      }
      case 'undone':
        entries.push({
          id: nextLogId++,
          kind: 'system',
          tokens: [seatTok(ev.seat), { kind: 'text', text: ' undid last move' }],
        })
        break
      default:
        break
    }
  }

  return entries
}
