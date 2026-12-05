import type {
  Card,
  Decision,
  DisciplineLevel,
  Event,
  Mode,
  OptionView,
  ReferendumView,
  SlotRef,
  TableView,
  Target,
} from '@krcg/zvtes-client'
import { formatClanId } from '../cards/assets'
import { cardDisplayName } from '../cards/catalog'
import { seatLetter } from './seating'

export interface StagedFilter {
  cardId?: number
  cardCopy?: number
  actorCopy?: number
  minionCopy?: number
  slot?: SlotRef
  modeKey?: string
  target?: Target
  anchorHandId?: number
  anchorHandIdx?: number
  anchorCopy?: number
}

export type PromptStepKind =
  | 'none'
  | 'actor'
  | 'mode'
  | 'target'
  | 'minion'
  | 'slot'
  | 'name_card'
  | 'search'
  | 'choices'

export type CardRim =
  | 'none'
  | 'usable'
  | 'block'
  | 'staged'
  | 'candidate'
  | 'target'

export type PillTone = 'default' | 'to-pool' | 'to-blood'

export interface ModePill {
  key: string
  label: string
  tone: PillTone
  disciplines: DisciplineLevel[]
  cardType?: string | null
  optionCount: number
  directOption?: OptionView
}

export interface SearchCandidate {
  option: OptionView
  cardId: number | null
  copy: number | null
  zoneLabel: string
  label: string
}

export interface InteractionHighlights {
  usableHandIds: Set<number>
  usableCopies: Set<number>
  blockCopies: Set<number>
  renderedCopies: Set<number>
  usableSlots: Set<string>
  usableSeats: Set<number>
  candidateCopies: Set<number>
  candidateSeats: Set<number>
  candidateSlots: Set<string>
  stagedHandId: number | null
  stagedHandIdx: number | null
  stagedCopy: number | null
  stagedSlot: string | null
  sourceCopy: number | null
  hasStage: boolean
  step: PromptStepKind
  remaining: OptionView[]
  modePills: ModePill[]
  searchCandidates: SearchCandidate[]
  passOption: OptionView | null
  nameCardOption: OptionView | null
  globalOptions: OptionView[]
}

const HAND_PLAY_KINDS = new Set([
  'play',
  'discard',
  'bottom',
  'employ_from_hand',
  'burn_for_vote',
])

const SEARCH_OPTION_KINDS = new Set([
  'find_card',
  'take_from',
  'ash_vampire',
  'draw_stored',
  'version',
])

export interface InfluenceSlotActions {
  transfer: OptionView | null
  withdraw: OptionView | null
  influenceOut: OptionView | null
  merge: OptionView | null
}

export function getInfluenceSlotActions(
  decision: Decision | null,
  slot: SlotRef | null,
): InfluenceSlotActions | null {
  if (!decision || !slot) return null
  let transfer: OptionView | null = null
  let withdraw: OptionView | null = null
  let influenceOut: OptionView | null = null
  let merge: OptionView | null = null
  for (const opt of decision.options) {
    if (!opt.slot || opt.slot.seat !== slot.seat || opt.slot.slot !== slot.slot) continue
    if (opt.kind === 'transfer') transfer = opt
    else if (opt.kind === 'withdraw') withdraw = opt
    else if (opt.kind === 'influence_out') influenceOut = opt
    else if (opt.kind === 'merge') merge = opt
  }
  if (!transfer && !withdraw && !influenceOut && !merge) return null
  return { transfer, withdraw, influenceOut, merge }
}

export function slotKey(slot: SlotRef): string {
  return `${slot.seat}:${slot.slot}`
}

export function modeSignature(opt: OptionView): string {
  const cardPart =
    opt.card?.id != null || opt.card?.copy != null || opt.card?.from != null
      ? `c:${opt.card.id ?? ''}:${opt.card.copy ?? ''}:${opt.card.from ?? ''}`
      : ''
  const zonePart = opt.zone ? `z:${opt.zone.seat}:${opt.zone.zone}` : ''

  if (opt.kind === 'take_action' && opt.action) {
    return `take_action:${opt.action}:${cardPart}`
  }
  if (opt.kind === 'use_ability') {
    return `use_ability:${cardPart}:ab${opt.ability ?? 0}`
  }
  if (opt.favor != null) {
    return `${opt.kind}:${cardPart}:fav:${opt.favor ? 'for' : 'against'}`
  }
  if (opt.mode) {
    const discs = (opt.mode.disciplines ?? [])
      .map((d) => (d.superior ? d.discipline.toUpperCase() : d.discipline.toLowerCase()))
      .join('+')
    return `${opt.kind}:${cardPart}:${zonePart}:m${opt.mode.index}:${opt.mode.card_type ?? ''}:${discs}`
  }
  return `${opt.kind}:${cardPart}:${zonePart}:${opt.amount ?? ''}:${opt.value ?? ''}`
}

function optionActorCopy(opt: OptionView): number | null {
  if (opt.actor != null) return opt.actor
  if (opt.user?.kind === 'minion') return opt.user.copy
  return null
}

function isHandCardOption(opt: OptionView): boolean {
  if (!HAND_PLAY_KINDS.has(opt.kind)) return false
  if (opt.card?.from != null) return false
  if (opt.zone && opt.zone.zone !== 'hand') return false
  if (opt.kind === 'play' && opt.card?.copy != null) return false
  return opt.card?.id != null
}

function isBoardCardOption(opt: OptionView): number | null {
  if (opt.card?.from != null) return opt.card.from
  if (opt.card?.copy != null) return opt.card.copy
  return null
}

function collectRenderedCopies(view: TableView | null): Set<number> {
  const copies = new Set<number>()
  if (!view) return copies
  for (const s of view.seats) {
    for (const m of s.ready) {
      if (m.card.copy != null) copies.add(m.card.copy)
      for (const att of m.cards) {
        if (att.card.copy != null) copies.add(att.card.copy)
      }
    }
    // Only ready minions render attachment chips; torpor/incapacitated attachments fall back to StagePanel.
    for (const m of [...s.torpor, ...(s.incapacitated ?? [])]) {
      if (m.card.copy != null) copies.add(m.card.copy)
    }
    for (const ip of s.in_play) {
      if (ip.card.copy != null) copies.add(ip.card.copy)
    }
  }
  return copies
}

function optionMatchesStage(
  opt: OptionView,
  stage: StagedFilter,
  renderedCopies?: Set<number>,
): boolean {
  if (stage.cardId != null) {
    if (!isHandCardOption(opt) || opt.card?.id !== stage.cardId) return false
  }
  if (stage.cardCopy != null) {
    // Board-card clicks never play hand cards or other rendered owners.
    if (stage.cardId == null && isHandCardOption(opt)) return false
    const boardCopy = isBoardCardOption(opt)
    const actor = optionActorCopy(opt)
    const minion = opt.minion ?? null
    const targetCopy = opt.target?.kind === 'card' ? opt.target.copy : null
    if (stage.cardId == null) {
      const hasRenderedBoard =
        boardCopy != null && (!renderedCopies || renderedCopies.has(boardCopy))
      if (hasRenderedBoard && boardCopy !== stage.cardCopy) {
        return false
      }
      const hasRenderedActor =
        actor != null && (!renderedCopies || renderedCopies.has(actor))
      const hasRenderedMinion =
        minion != null && (!renderedCopies || renderedCopies.has(minion))
      if (
        !hasRenderedBoard &&
        (hasRenderedActor || hasRenderedMinion) &&
        actor !== stage.cardCopy &&
        minion !== stage.cardCopy
      ) {
        return false
      }
    }
    if (
      boardCopy !== stage.cardCopy &&
      actor !== stage.cardCopy &&
      minion !== stage.cardCopy &&
      targetCopy !== stage.cardCopy
    ) {
      return false
    }
  }
  if (stage.actorCopy != null) {
    if (stage.cardId == null && isHandCardOption(opt)) return false
    if (optionActorCopy(opt) !== stage.actorCopy) return false
  }
  if (stage.minionCopy != null) {
    if (stage.cardId == null && isHandCardOption(opt)) return false
    if (opt.minion !== stage.minionCopy) return false
  }
  if (stage.slot) {
    if (
      !opt.slot ||
      opt.slot.seat !== stage.slot.seat ||
      opt.slot.slot !== stage.slot.slot
    ) {
      return false
    }
  }
  if (stage.modeKey != null) {
    if (modeSignature(opt) !== stage.modeKey) return false
  }
  if (stage.target) {
    if (!opt.target) return false
    if (stage.target.kind === 'seat') {
      if (opt.target.kind !== 'seat' || opt.target.seat !== stage.target.seat) return false
    } else {
      if (opt.target.kind !== 'card' || opt.target.copy !== stage.target.copy) return false
    }
  }
  return true
}

export function findCardByCopy(
  view: TableView | null,
  copy: number | null | undefined,
): {
  id: number | null
  name: string
  seat: number | null
} | null {
  if (!view || copy == null) return null
  for (const s of view.seats) {
    for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
      if (m.card.copy === copy) {
        const suffix = m.card.numbered && m.card.numbered > 1 ? ` (${m.card.numbered})` : ''
        return { id: m.card.id ?? null, name: `${m.name}${suffix}`, seat: s.seat }
      }
      for (const c of m.cards) {
        if (c.card.copy === copy) {
          return {
            id: c.card.id ?? null,
            name: cardDisplayName(c.card.id),
            seat: s.seat,
          }
        }
      }
    }
    for (const c of s.in_play) {
      if (c.card.copy === copy) {
        return {
          id: c.card.id ?? null,
          name: cardDisplayName(c.card.id),
          seat: s.seat,
        }
      }
    }
    for (const u of s.uncontrolled) {
      if (u.card.copy === copy) {
        return {
          id: u.card.id ?? null,
          name: cardDisplayName(u.card.id, 'Uncontrolled'),
          seat: s.seat,
        }
      }
    }
  }
  return null
}

export function resolveActionCardId(view: TableView | null): number | null {
  if (!view?.action) return null
  if (view.action.card?.id != null) return view.action.card.id
  if (view.action.source != null) {
    return findCardByCopy(view, view.action.source)?.id ?? null
  }
  return null
}

export function resolveActionLabel(view: TableView | null): string {
  if (!view?.action) return ''
  if (view.action.card?.id != null) return cardDisplayName(view.action.card.id)
  if (view.action.source != null) {
    const src = findCardByCopy(view, view.action.source)
    if (src) return src.name
  }
  return formatActionKind(view.action.kind)
}

export function resolveReferendumCardId(view: TableView | null): number | null {
  return view?.referendum?.card ?? null
}

function formatActionKind(kind: string): string {
  const labels: Record<string, string> = {
    bleed: 'Bleed',
    hunt: 'Hunt',
    leave_torpor: 'Leave Torpor',
    rescue: 'Rescue from Torpor',
    diablerie: 'Diablerie',
    employ: 'Employ',
    recruit: 'Recruit',
    political: 'Political Action',
    burn_card: 'Burn Card',
    steal_card: 'Steal Card',
    equip: 'Equip',
    become_anarch: 'Become Anarch',
    red_list_hunt: 'Hunt Red List',
    burn_imbued: 'Burn Imbued',
  }
  return labels[kind] ?? kind.replace(/_/g, ' ')
}

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

function capitalizeFirst(s: string): string {
  if (!s) return s
  return s[0]!.toUpperCase() + s.slice(1)
}

export function stripRedundantNames(
  text: string,
  names: readonly (string | null | undefined)[],
): string {
  const unique = Array.from(
    new Set(names.filter((n): n is string => Boolean(n && n.trim()))),
  ).sort((a, b) => b.length - a.length)
  let out = text.trim()
  for (let pass = 0; pass < unique.length; pass++) {
    const before = out
    for (const name of unique) {
      const esc = escapeRegExp(name)
      out = out
        .replace(new RegExp(`^Use\\s+${esc}'s\\s+`, 'i'), '')
        .replace(new RegExp(`^Use\\s+${esc}\\s*:\\s*`, 'i'), '')
        .replace(new RegExp(`^Use\\s+${esc}\\s+on\\s+`, 'i'), '')
        .replace(new RegExp(`^Use\\s+${esc}\\s+`, 'i'), '')
        .replace(new RegExp(`^Use\\s+${esc}$`, 'i'), '')
        .replace(new RegExp(`^${esc}\\s*:\\s*`, 'i'), '')
        .replace(
          new RegExp(`(?:^|\\s+)with\\s+${esc}(?=$|[:,(]|\\s+on\\b)`, 'i'),
          '',
        )
        .replace(new RegExp(`\\s*\\(${esc}\\)$`, 'i'), '')
        .replace(/^:\s*/, '')
        .trim()
    }
    if (out === before) break
  }
  return capitalizeFirst(out)
}

export type CombatPressState = 'none' | 'continue' | 'canceled'

export function classifyCompactOption(
  rawText: string,
  opt: OptionView,
  omitNames: readonly (string | null | undefined)[] = [],
  combatPressState: CombatPressState = 'none',
): { label: string; tone: PillTone } {
  const cleaned = rawText.replace(/\s*\[[A-Za-z]{3}\]/g, '').trim()
  const lower = cleaned.toLowerCase()

  // Compact blood <-> pool exchanges (Vessel, Blood Doll, Villein, etc.).
  const bloodToPool =
    /(?:move|burn|transfer|remove)\s+(\d+|x)?\s*blood\b.*\b(?:to|for|gain)\b.*\bpool\b/i.exec(
      cleaned,
    ) || (lower.includes('blood') && lower.includes('to pool'))
  if (bloodToPool) {
    const n = Array.isArray(bloodToPool) ? bloodToPool[1] : undefined
    const label = n && n !== '1' ? `${n} Blood → Pool` : 'Blood → Pool'
    return { label, tone: 'to-pool' }
  }

  const poolToBlood =
    /(?:move|burn|transfer|pay)\s+(\d+|x)?\s*pool\b.*\b(?:to|for|put|add|gain)\b.*\bblood\b/i.exec(
      cleaned,
    ) ||
    /move\s+(\d+)?\s*blood\s+from\s+(?:your\s+)?pool\b/i.exec(cleaned) ||
    (lower.includes('pool') && lower.includes('to blood'))
  if (poolToBlood) {
    const n = Array.isArray(poolToBlood) ? poolToBlood[1] : undefined
    const label = n && n !== '1' ? `${n} Pool → Blood` : 'Pool → Blood'
    return { label, tone: 'to-blood' }
  }

  if (opt.kind === 'hand_strike') {
    return { label: 'Hand Strike', tone: 'to-pool' }
  }
  if (opt.kind === 'strike_combat_ends') {
    return { label: 'Combat Ends', tone: 'to-blood' }
  }
  if (opt.kind === 'use_maneuver') {
    const range = opt.effects?.find((e) => e.range)?.range
    if (range === 'long' || lower.includes('long range')) {
      return { label: 'Maneuver → Long', tone: 'to-blood' }
    }
    if (range === 'close' || lower.includes('close range')) {
      return { label: 'Maneuver → Close', tone: 'to-blood' }
    }
    return { label: 'Maneuver', tone: 'to-blood' }
  }
  if (opt.kind === 'use_press') {
    return {
      label:
        combatPressState === 'continue' ? 'Press to End' : 'Press to Continue',
      tone: combatPressState === 'continue' ? 'to-pool' : 'to-blood',
    }
  }
  if (opt.kind === 'use_prevent') {
    const n = opt.amount ?? opt.effects?.find((e) => e.n != null)?.n ?? 1
    return { label: `Prevent ${n}`, tone: 'to-blood' }
  }
  if (opt.kind === 'pay_block_toll') {
    return { label: 'Pay block toll', tone: 'to-pool' }
  }
  if (opt.kind === 'pay_to_cancel') {
    return { label: 'Pay to cancel', tone: 'to-pool' }
  }
  if (opt.kind === 'take_damage_after_resolution') {
    return { label: 'Take damage', tone: 'to-pool' }
  }
  if (opt.kind === 'torpor_after_resolution') {
    return { label: 'Go to torpor', tone: 'to-pool' }
  }
  if (opt.kind === 'transfer') return { label: '+1 Blood', tone: 'to-blood' }
  if (opt.kind === 'withdraw') return { label: '-1 Blood', tone: 'to-pool' }
  if (opt.kind === 'set_x') {
    if (!cleaned && opt.amount != null) {
      return { label: `X = ${opt.amount}`, tone: 'default' }
    }
    const bloodTarget = /^(\d+\s+blood)\s+(?:from|on)\s+(.+)$/i.exec(cleaned)
    if (bloodTarget) {
      const targetName = bloodTarget[2]!.trim().toLowerCase()
      if (omitNames.some((n) => n?.trim().toLowerCase() === targetName)) {
        return { label: bloodTarget[1]!, tone: 'default' }
      }
    }
  }
  if (opt.favor != null) {
    return formatVoteOption(opt, omitNames)
  }

  let short =
    omitNames.length > 0 ? stripRedundantNames(cleaned, omitNames) : cleaned
  if (opt.kind === 'use_ability' && opt.target != null) {
    // Rewrite "<target>: <effect>" from "Use <card> on <target>: <effect>".
    const targetColon = /^([^:]+):\s*(.+)$/.exec(short)
    if (targetColon) {
      const left = targetColon[1]!.trim()
      const right = targetColon[2]!.trim()
      const isUncontrolledPlaceholder = /^uncontrolled\b/i.test(left)
      const isOmitted = omitNames.some(
        (n) => n?.trim().toLowerCase() === left.toLowerCase(),
      )
      short =
        isOmitted || isUncontrolledPlaceholder
          ? capitalizeFirst(right)
          : `${capitalizeFirst(right)} (${left})`
    }
  }
  const fallback = opt.kind === 'use_ability' ? 'Use ability' : cleaned
  return { label: short || fallback, tone: 'default' }
}

function formatVoteOption(
  opt: OptionView,
  omitNames: readonly (string | null | undefined)[],
): { label: string; tone: PillTone } {
  const side = opt.favor ? 'For' : 'Against'
  const tone: PillTone = opt.favor ? 'to-blood' : 'to-pool'
  if (opt.kind === 'cast_edge') {
    return { label: `Edge: ${side}`, tone }
  }
  if (opt.kind === 'cast_granted_votes') {
    return { label: `Granted: ${side}`, tone }
  }
  if (opt.kind === 'cast_card_vote') {
    const burnsPool = opt.effects?.some(
      (e) => e.kind === 'pool' && (e.n ?? 0) < 0,
    )
    return { label: burnsPool ? `1 Pool → ${side}` : `Card: ${side}`, tone }
  }
  if (opt.kind === 'burn_for_vote') {
    const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null
    const omitted =
      cardName != null &&
      omitNames.some((n) => n?.toLowerCase() === cardName.toLowerCase())
    const label =
      cardName && !omitted ? `Burn ${cardName}: ${side}` : `Burn: ${side}`
    return { label, tone }
  }
  return { label: side, tone }
}

function formatModePill(
  mode: Mode | null | undefined,
  opt: OptionView,
  includeCardName: boolean,
  omitNames: readonly (string | null | undefined)[],
  hasDisciplineMode: boolean,
  grouped: boolean,
): { label: string; tone: PillTone } {
  const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null
  const cardPrefix = includeCardName && cardName ? `${cardName}: ` : ''
  const pillOmit = cardName ? [cardName, ...omitNames] : omitNames

  if (opt.kind === 'take_action' && opt.action) {
    return {
      label: `${cardPrefix}${formatActionKind(opt.action)}`,
      tone: 'default',
    }
  }
  if (opt.kind === 'use_ability') {
    if (opt.text) {
      let abilityText = opt.text
      if (grouped) {
        // Strip card prefix first so colon-named cards don't split on ": ".
        const withoutCard = cardName
          ? stripRedundantNames(abilityText, [cardName])
          : abilityText
        const onTarget = /^Use\s+.+?\s+on\s+[^:]+:\s*(.+)$/i.exec(withoutCard)
        if (onTarget) {
          abilityText = onTarget[1]!.trim()
        } else {
          const colonIdx = withoutCard.indexOf(': ')
          if (
            colonIdx > 0 &&
            (withoutCard !== abilityText || !/^Use\s+/i.test(withoutCard))
          ) {
            abilityText = withoutCard.slice(colonIdx + 2).trim()
          }
        }
      }
      const compact = classifyCompactOption(abilityText, opt, pillOmit)
      const needsPrefix =
        includeCardName &&
        cardName != null &&
        !compact.label.includes('→') &&
        !compact.label.toLowerCase().startsWith(cardName.toLowerCase())
      return {
        label: needsPrefix ? `${cardPrefix}${compact.label}` : compact.label,
        tone: compact.tone,
      }
    }
    return {
      label: `${cardPrefix}Ability ${(opt.ability ?? 0) + 1}`,
      tone: 'default',
    }
  }
  if (opt.favor != null) {
    return formatVoteOption(opt, includeCardName ? omitNames : pillOmit)
  }
  if (
    opt.kind === 'hand_strike' ||
    opt.kind === 'strike_combat_ends' ||
    opt.kind === 'use_maneuver' ||
    opt.kind === 'use_press' ||
    opt.kind === 'use_prevent' ||
    opt.kind === 'round_strike'
  ) {
    return classifyCompactOption(
      opt.text ?? opt.kind.replace(/_/g, ' '),
      opt,
      omitNames,
    )
  }
  if (opt.kind === 'transfer') return { label: '+1 Blood', tone: 'to-blood' }
  if (opt.kind === 'withdraw') return { label: '-1 Blood', tone: 'to-pool' }
  if (opt.kind === 'influence_out') {
    return { label: 'Influence Out', tone: 'to-blood' }
  }
  if (opt.kind === 'merge') return { label: 'Merge', tone: 'default' }
  if (opt.kind === 'discard' && !includeCardName) {
    return { label: 'Discard', tone: 'to-pool' }
  }
  if (!mode) {
    if (opt.text) return classifyCompactOption(opt.text, opt, omitNames)
    return {
      label: `${cardPrefix}${opt.kind.replace(/_/g, ' ')}`,
      tone: 'default',
    }
  }
  const parts: string[] = []
  if (mode.card_type) parts.push(mode.card_type.replace(/_/g, ' '))
  if (mode.disciplines && mode.disciplines.length > 0) {
    parts.push(
      mode.disciplines
        .map((d) =>
          d.superior ? d.discipline.toUpperCase() : d.discipline.toLowerCase(),
        )
        .join(' '),
    )
  } else if (parts.length === 0) {
    parts.push(hasDisciplineMode ? 'Basic' : 'Play')
  }
  if (mode.apart && mode.apart.length > 0) {
    const first = mode.apart[0]!
    const nStr =
      first.n != null ? ` ${first.n > 0 ? `+${first.n}` : first.n}` : ''
    parts.push(`${first.kind.replace(/_/g, ' ')}${nStr}`)
  }
  return { label: `${cardPrefix}${parts.join(' · ')}`, tone: 'default' }
}

export function describeOption(opt: OptionView, view: TableView | null): string {
  if (opt.text) return opt.text
  const actor = findCardByCopy(view, optionActorCopy(opt))
  const minion = findCardByCopy(view, opt.minion)
  const targetLabel =
    opt.target?.kind === 'seat'
      ? `Seat ${seatLetter(opt.target.seat)}`
      : opt.target?.kind === 'card'
        ? (findCardByCopy(view, opt.target.copy)?.name ?? `Card #${opt.target.copy}`)
        : null
  const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null

  switch (opt.kind) {
    case 'pass':
      return 'Pass'
    case 'play':
      return [cardName ?? 'Play', actor ? `with ${actor.name}` : null, targetLabel ? `→ ${targetLabel}` : null]
        .filter(Boolean)
        .join(' ')
    case 'take_action':
      return [
        actor?.name,
        formatActionKind(opt.action ?? 'action'),
        targetLabel ? `→ ${targetLabel}` : null,
      ]
        .filter(Boolean)
        .join(' ')
    case 'declare_block':
      return `Block with ${minion?.name ?? 'minion'}`
    case 'use_ability':
      return `${cardName ?? actor?.name ?? 'Ability'}${targetLabel ? ` → ${targetLabel}` : ''}`
    case 'transfer':
      return `Transfer +1 blood (slot ${(opt.slot?.slot ?? 0) + 1})`
    case 'withdraw':
      return `Withdraw -1 blood (slot ${(opt.slot?.slot ?? 0) + 1})`
    case 'influence_out':
      return `Influence out (slot ${(opt.slot?.slot ?? 0) + 1})`
    case 'draw_crypt':
      return 'Draw Crypt (+1 pool)'
    case 'hand_strike':
      return `Hand strike (${actor?.name ?? 'minion'})`
    case 'strike_combat_ends':
      return 'Strike: Combat Ends'
    case 'use_maneuver':
      return `Maneuver (${actor?.name ?? ''})`
    case 'use_press':
      return `Press (${actor?.name ?? ''})`
    case 'use_prevent':
      return `Prevent damage`
    case 'cast_votes':
      return `${minion?.name ?? 'Minion'}: ${opt.favor ? 'FOR' : 'AGAINST'}`
    case 'cast_edge':
      return `Edge: ${opt.favor ? 'FOR' : 'AGAINST'}`
    case 'cast_card_vote':
      return `Card vote: ${opt.favor ? 'FOR' : 'AGAINST'}`
    case 'edge_pool':
      return 'Burn Edge for +1 pool'
    case 'set_x':
      return `X = ${opt.amount ?? 0}`
    case 'pay_rescue':
      return `Pay ${opt.amount ?? 0} blood`
    case 'choose_seat':
      return targetLabel ?? 'Choose seat'
    case 'choose_minion':
      return minion?.name ?? 'Choose minion'
    case 'choose_clan':
    case 'choose_circle':
    case 'choose_discipline':
      return (opt.value ?? opt.kind).replace(/_/g, ' ')
    case 'name_card':
      return 'Name a library card…'
    case 'discard':
      return `Discard ${cardName ?? 'card'}`
    case 'bottom':
      return `Bottom ${cardName ?? 'card'}`
    case 'find_card':
    case 'take_from':
    case 'ash_vampire':
      return cardName ?? 'Take card'
    case 'diablerise':
      return `Diablerize ${minion?.name ?? 'vampire'}`
    case 'skip_turn':
      return 'Skip turn'
    case 'withdraw_from_game':
      return 'Withdraw from game'
    default:
      return [
        opt.kind.replace(/_/g, ' '),
        cardName,
        actor?.name ?? minion?.name,
        targetLabel,
        opt.amount != null ? String(opt.amount) : null,
        opt.value,
      ]
        .filter(Boolean)
        .join(' · ')
  }
}

function collectStageOmitNames(
  view: TableView | null,
  stage: StagedFilter,
): string[] {
  const names: string[] = []
  if (stage.cardId != null) names.push(cardDisplayName(stage.cardId))
  const copyName = findCardByCopy(view, stage.cardCopy)?.name
  if (copyName) names.push(copyName)
  const actorName = findCardByCopy(view, stage.actorCopy)?.name
  if (actorName) names.push(actorName)
  const anchorName = findCardByCopy(view, stage.anchorCopy)?.name
  if (anchorName) names.push(anchorName)
  return names
}

function buildModePills(
  options: OptionView[],
  view: TableView | null,
  stage: StagedFilter,
): ModePill[] {
  const stagedOnHandCard = stage.cardId != null
  const distinctCardIds = new Set(options.map((o) => o.card?.id ?? null))
  const omitNames = collectStageOmitNames(view, stage)

  const map = new Map<string, OptionView[]>()
  for (const opt of options) {
    const sig = modeSignature(opt)
    const list = map.get(sig) ?? []
    list.push(opt)
    map.set(sig, list)
  }
  const hasDisciplineMode = options.some(
    (o) => (o.mode?.disciplines?.length ?? 0) > 0,
  )
  const pills: ModePill[] = []
  for (const [key, group] of map.entries()) {
    const first = group[0]!
    const sameBoardCard =
      stage.cardCopy != null && first.card?.copy === stage.cardCopy
    const includeCardName =
      !stagedOnHandCard && !sameBoardCard && distinctCardIds.size > 1
    const groupOmit = [...omitNames]
    if (group.length > 1) {
      if (first.target?.kind === 'card') {
        const tgt = findCardByCopy(view, first.target.copy)?.name
        if (tgt) groupOmit.push(tgt)
      }
      if (first.minion != null) {
        const mn = findCardByCopy(view, first.minion)?.name
        if (mn) groupOmit.push(mn)
      }
    }
    const fmt = formatModePill(
      first.mode,
      first,
      includeCardName,
      groupOmit,
      hasDisciplineMode,
      group.length > 1,
    )
    pills.push({
      key,
      label: fmt.label,
      tone: fmt.tone,
      disciplines: first.mode?.disciplines ?? [],
      cardType: first.mode?.card_type ?? null,
      optionCount: group.length,
      directOption: group.length === 1 ? first : undefined,
    })
  }
  return pills
}

export function computeInteraction(
  decision: Decision | null,
  view: TableView | null,
  stage: StagedFilter,
): InteractionHighlights {
  const usableHandIds = new Set<number>()
  const usableCopies = new Set<number>()
  const blockCopies = new Set<number>()
  const renderedCopies = collectRenderedCopies(view)
  const usableSlots = new Set<string>()
  const usableSeats = new Set<number>()
  const candidateCopies = new Set<number>()
  const candidateSeats = new Set<number>()
  const candidateSlots = new Set<string>()

  if (!decision) {
    return {
      usableHandIds,
      usableCopies,
      blockCopies,
      renderedCopies,
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
      sourceCopy: null,
      hasStage: false,
      step: 'none',
      remaining: [],
      modePills: [],
      searchCandidates: [],
      passOption: null,
      nameCardOption: null,
      globalOptions: [],
    }
  }

  const passOption = decision.options.find((o) => o.kind === 'pass') ?? null
  const nameCardOption = decision.options.find((o) => o.kind === 'name_card') ?? null
  const nonPass = decision.options.filter((o) => o.kind !== 'pass')

  const isSearchWindow =
    decision.window === 'library_search' ||
    (nonPass.length > 0 && nonPass.every((o) => SEARCH_OPTION_KINDS.has(o.kind)))

  const searchCandidates: SearchCandidate[] = isSearchWindow
    ? nonPass.map((opt) => ({
        option: opt,
        cardId: opt.card?.id ?? null,
        copy: opt.card?.copy ?? null,
        zoneLabel: opt.zone
          ? `${seatLetter(opt.zone.seat)} ${opt.zone.zone.replace(/_/g, ' ')}`
          : decision.window.replace(/_/g, ' '),
        label: describeOption(opt, view),
      }))
    : []

  const hasStage =
    stage.cardId != null ||
    stage.cardCopy != null ||
    stage.actorCopy != null ||
    stage.minionCopy != null ||
    stage.slot != null ||
    stage.modeKey != null ||
    stage.target != null

  const hasView = view !== null
  const globalOptions: OptionView[] = []

  for (const opt of nonPass) {
    let boundToTable = false
    if (isHandCardOption(opt) && opt.card?.id != null) {
      usableHandIds.add(opt.card.id)
      boundToTable = true
    }
    const boardCopy = isBoardCardOption(opt)
    if (boardCopy != null && (!hasView || renderedCopies.has(boardCopy))) {
      usableCopies.add(boardCopy)
      boundToTable = true
    }
    const actor = optionActorCopy(opt)
    const ownedByOtherBoard =
      boardCopy != null &&
      boardCopy !== actor &&
      (!hasView || renderedCopies.has(boardCopy))
    if (
      actor != null &&
      !isHandCardOption(opt) &&
      !ownedByOtherBoard &&
      (!hasView || renderedCopies.has(actor))
    ) {
      usableCopies.add(actor)
      boundToTable = true
    }
    if (
      opt.minion != null &&
      !ownedByOtherBoard &&
      (!hasView || renderedCopies.has(opt.minion))
    ) {
      usableCopies.add(opt.minion)
      if (opt.kind === 'declare_block') blockCopies.add(opt.minion)
      boundToTable = true
    }
    if (opt.slot) {
      usableSlots.add(slotKey(opt.slot))
      boundToTable = true
    }
    if (!boundToTable && opt.target?.kind === 'seat') {
      usableSeats.add(opt.target.seat)
      boundToTable = true
    }
    if (
      !boundToTable &&
      opt.target?.kind === 'card' &&
      (!hasView || renderedCopies.has(opt.target.copy))
    ) {
      usableCopies.add(opt.target.copy)
      boundToTable = true
    }
    if (!boundToTable && hasView && (opt.kind === 'draw_crypt' || opt.kind === 'draw_library')) {
      boundToTable = true
    }
    if (!boundToTable && hasView && opt.kind === 'edge_pool') {
      const hasEdge = view.seats.some((s) => s.edge)
      if (hasEdge) boundToTable = true
    }
    if (!boundToTable && opt.kind !== 'name_card') {
      globalOptions.push(opt)
    }
  }

  if (nameCardOption && nonPass.length === 1) {
    return {
      usableHandIds,
      usableCopies,
      blockCopies,
      renderedCopies,
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
      sourceCopy: null,
      hasStage: false,
      step: 'name_card',
      remaining: nonPass,
      modePills: [],
      searchCandidates: [],
      passOption,
      nameCardOption,
      globalOptions,
    }
  }

  if (isSearchWindow && !hasStage) {
    return {
      usableHandIds,
      usableCopies,
      blockCopies,
      renderedCopies,
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
      sourceCopy: null,
      hasStage: false,
      step: 'search',
      remaining: nonPass,
      modePills: [],
      searchCandidates,
      passOption,
      nameCardOption,
      globalOptions,
    }
  }

  const remaining = hasStage
    ? nonPass.filter((o) =>
        optionMatchesStage(o, stage, hasView ? renderedCopies : undefined),
      )
    : nonPass

  const sourceCopy =
    decision.source?.copy != null &&
    (!hasView || renderedCopies.has(decision.source.copy))
      ? decision.source.copy
      : null

  if (!hasStage) {
    return {
      usableHandIds,
      usableCopies,
      blockCopies,
      renderedCopies,
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
      sourceCopy,
      hasStage: false,
      step:
        globalOptions.length > 0 &&
        usableHandIds.size === 0 &&
        usableCopies.size === 0 &&
        usableSlots.size === 0 &&
        usableSeats.size === 0
          ? 'choices'
          : 'none',
      remaining,
      modePills: [],
      searchCandidates,
      passOption,
      nameCardOption,
      globalOptions,
    }
  }

  const distinctActors = new Set<number>()
  const distinctModes = new Set<string>()
  const distinctTargetSeats = new Set<number>()
  const distinctTargetCopies = new Set<number>()
  const distinctSlots = new Set<string>()
  const distinctMinions = new Set<number>()

  for (const opt of remaining) {
    const a = optionActorCopy(opt)
    if (a != null && (!hasView || renderedCopies.has(a))) distinctActors.add(a)
    distinctModes.add(modeSignature(opt))
    if (opt.target?.kind === 'seat') distinctTargetSeats.add(opt.target.seat)
    if (opt.target?.kind === 'card' && (!hasView || renderedCopies.has(opt.target.copy))) {
      distinctTargetCopies.add(opt.target.copy)
    }
    if (opt.slot) distinctSlots.add(slotKey(opt.slot))
    if (opt.minion != null && (!hasView || renderedCopies.has(opt.minion))) {
      distinctMinions.add(opt.minion)
    }
  }

  let step: PromptStepKind = 'choices'
  let modePills: ModePill[] = []

  const isMinionActionMenu =
    stage.cardCopy != null &&
    stage.cardId == null &&
    stage.target == null &&
    stage.modeKey == null &&
    remaining.some((o) => optionActorCopy(o) === stage.cardCopy)

  const directCardTargets = isMinionActionMenu
    ? remaining.filter(
        (o) =>
          o.target?.kind === 'card' &&
          o.target.copy !== stage.cardCopy &&
          (!hasView || renderedCopies.has(o.target.copy)),
      )
    : []
  const baseMinionOptions = isMinionActionMenu
    ? remaining.filter((o) => !directCardTargets.includes(o))
    : []

  if (stage.actorCopy == null && distinctActors.size > 1) {
    step = 'actor'
    for (const a of distinctActors) candidateCopies.add(a)
  } else if (isMinionActionMenu && directCardTargets.length > 0) {
    for (const o of directCardTargets) {
      if (o.target?.kind === 'card') candidateCopies.add(o.target.copy)
    }
    if (baseMinionOptions.length > 0) {
      step = 'mode'
      modePills = buildModePills(baseMinionOptions, view, stage)
    } else {
      step = 'target'
    }
  } else if (
    stage.modeKey == null &&
    (distinctModes.size > 1 ||
      (remaining.length === 1 && remaining[0]!.kind === 'hand_strike'))
  ) {
    step = 'mode'
    modePills = buildModePills(remaining, view, stage)
  } else if (stage.slot == null && distinctSlots.size > 1) {
    // Check uncontrolled slots before target copies: face-up uncontrolled targets carry both `slot` and `target.copy`.
    step = 'slot'
    for (const sk of distinctSlots) candidateSlots.add(sk)
  } else if (
    stage.target == null &&
    distinctTargetSeats.size + distinctTargetCopies.size > 1
  ) {
    step = 'target'
    for (const s of distinctTargetSeats) candidateSeats.add(s)
    for (const c of distinctTargetCopies) candidateCopies.add(c)
  } else if (stage.minionCopy == null && distinctMinions.size > 1) {
    step = 'minion'
    for (const m of distinctMinions) candidateCopies.add(m)
  } else if (remaining.length > 0 && remaining.every((o) => o.kind === 'name_card')) {
    step = 'name_card'
  } else {
    step = 'choices'
  }

  return {
    usableHandIds,
    usableCopies,
    blockCopies,
    renderedCopies,
    usableSlots,
    usableSeats,
    candidateCopies,
    candidateSeats,
    candidateSlots,
    stagedHandId: stage.anchorHandId ?? stage.cardId ?? null,
    stagedHandIdx: stage.anchorHandIdx ?? null,
    stagedCopy: stage.anchorCopy ?? stage.cardCopy ?? stage.actorCopy ?? null,
    stagedSlot: stage.slot ? slotKey(stage.slot) : null,
    sourceCopy,
    hasStage,
    step,
    remaining,
    modePills,
    searchCandidates,
    passOption,
    nameCardOption,
    globalOptions,
  }
}

export type NarrowResult =
  | { kind: 'noop' }
  | { kind: 'stage'; stage: StagedFilter }
  | { kind: 'submit'; option: OptionView }

function finalizeNarrow(
  decision: Decision,
  nextStage: StagedFilter,
  renderedCopies?: Set<number>,
): NarrowResult {
  const nonPass = decision.options.filter((o) => o.kind !== 'pass')
  const matches = nonPass.filter((o) =>
    optionMatchesStage(o, nextStage, renderedCopies),
  )
  if (matches.length === 0) return { kind: 'noop' }
  // Stage Hand Strike as an anchored button instead of auto-submitting.
  if (
    matches.length === 1 &&
    matches[0]!.kind !== 'name_card' &&
    matches[0]!.kind !== 'hand_strike'
  ) {
    return { kind: 'submit', option: matches[0]! }
  }
  return { kind: 'stage', stage: nextStage }
}

export function clickHandCard(
  decision: Decision | null,
  card: Card,
  handIdx: number,
  currentStage: StagedFilter,
): NarrowResult {
  if (!decision || card.id == null) return { kind: 'noop' }
  if (currentStage.cardId === card.id && currentStage.anchorHandIdx === handIdx) {
    return { kind: 'stage', stage: {} }
  }
  return finalizeNarrow(decision, {
    cardId: card.id,
    anchorHandId: card.id,
    anchorHandIdx: handIdx,
  })
}

export function clickBoardCopy(
  decision: Decision | null,
  copy: number | null | undefined,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
): NarrowResult {
  if (!decision || copy == null) return { kind: 'noop' }
  const rendered =
    highlights.renderedCopies.size > 0 ? highlights.renderedCopies : undefined

  if (highlights.step === 'actor' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(
      decision,
      { ...currentStage, actorCopy: copy },
      rendered,
    )
  }
  if (
    (highlights.step === 'target' || highlights.step === 'mode') &&
    highlights.candidateCopies.has(copy)
  ) {
    return finalizeNarrow(
      decision,
      { ...currentStage, target: { kind: 'card', copy } },
      rendered,
    )
  }
  if (highlights.step === 'minion' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(
      decision,
      { ...currentStage, minionCopy: copy },
      rendered,
    )
  }

  if (currentStage.cardCopy === copy || currentStage.anchorCopy === copy) {
    return { kind: 'stage', stage: {} }
  }
  const direct = finalizeNarrow(
    decision,
    { cardCopy: copy, anchorCopy: copy },
    rendered,
  )
  if (direct.kind !== 'noop') return direct
  // Fall back to usable attached abilities when host has no own actions.
  const attached = decision.options.filter(
    (o) =>
      o.kind === 'use_ability' && !isHandCardOption(o) && o.minion === copy,
  )
  if (attached.length === 0) return { kind: 'noop' }
  const attachedCopies = new Set(
    attached
      .map((o) => isBoardCardOption(o))
      .filter((c): c is number => c != null),
  )
  if (attachedCopies.size === 1) {
    const onlyCopy = [...attachedCopies][0]!
    return finalizeNarrow(
      decision,
      { cardCopy: onlyCopy, anchorCopy: copy },
      rendered,
    )
  }
  return finalizeNarrow(
    decision,
    { minionCopy: copy, anchorCopy: copy },
    rendered,
  )
}

export function clickSeat(
  decision: Decision | null,
  seat: number,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  const rendered =
    highlights.renderedCopies.size > 0 ? highlights.renderedCopies : undefined
  if (highlights.step === 'target' && highlights.candidateSeats.has(seat)) {
    return finalizeNarrow(
      decision,
      { ...currentStage, target: { kind: 'seat', seat } },
      rendered,
    )
  }
  if (highlights.usableSeats.has(seat)) {
    return finalizeNarrow(decision, { target: { kind: 'seat', seat } }, rendered)
  }
  return { kind: 'noop' }
}

export function clickUncontrolledSlot(
  decision: Decision | null,
  slot: SlotRef,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  const rendered =
    highlights.renderedCopies.size > 0 ? highlights.renderedCopies : undefined
  const key = slotKey(slot)
  if (highlights.step === 'slot' && highlights.candidateSlots.has(key)) {
    return finalizeNarrow(decision, { ...currentStage, slot }, rendered)
  }
  if (highlights.usableSlots.has(key)) {
    return finalizeNarrow(decision, { slot }, rendered)
  }
  return { kind: 'noop' }
}

export function selectModePill(
  decision: Decision | null,
  pill: ModePill,
  currentStage: StagedFilter,
  renderedCopies?: Set<number>,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  if (pill.directOption && pill.directOption.kind !== 'name_card') {
    return { kind: 'submit', option: pill.directOption }
  }
  return finalizeNarrow(
    decision,
    { ...currentStage, modeKey: pill.key },
    renderedCopies,
  )
}

export function dropCardOnCopy(
  decision: Decision | null,
  cardId: number,
  targetCopy: number,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  const asActor = finalizeNarrow(decision, {
    cardId,
    actorCopy: targetCopy,
    anchorCopy: targetCopy,
  })
  if (asActor.kind !== 'noop') return asActor
  return finalizeNarrow(decision, {
    cardId,
    target: { kind: 'card', copy: targetCopy },
    anchorCopy: targetCopy,
  })
}

export function dropCardOnSeat(
  decision: Decision | null,
  cardId: number,
  seat: number,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  return finalizeNarrow(decision, {
    cardId,
    target: { kind: 'seat', seat },
    anchorHandId: cardId,
  })
}

export interface ResolvingCardSource {
  id: number
  tag: 'RESOLVING' | 'VOTE' | 'ACTION' | 'PLAYING'
}

export function getResolvingCard(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): ResolvingCardSource | null {
  const srcId = decision?.source?.id ?? null
  const refId = resolveReferendumCardId(view)
  const actId = resolveActionCardId(view)
  const stagedId = inter.stagedHandId ?? null
  const id = srcId ?? refId ?? actId ?? stagedId
  if (id == null) return null
  const tag =
    srcId != null
      ? 'RESOLVING'
      : refId != null
        ? 'VOTE'
        : actId != null
          ? 'ACTION'
          : 'PLAYING'
  return { id, tag }
}

const DIRECT_COMBAT_OPTION_KINDS = new Set<string>([
  'hand_strike',
  'round_strike',
  'committed_strike',
  'burn_weapon_strike',
  'strike_combat_ends',
  'use_maneuver',
  'use_press',
  'use_prevent',
  'take_damage_after_resolution',
  'torpor_after_resolution',
])

export function formatCombatWindow(
  window: string | null | undefined,
): string | null {
  if (!window || !window.startsWith('combat_')) return null
  const labels: Record<string, string> = {
    combat_before_range: 'Before Range',
    combat_determine_range: 'Determine Range',
    combat_before_strikes: 'Before Strikes',
    combat_strike: 'Choose Strike',
    combat_before_resolution: 'Before Resolution',
    combat_prevention: 'Damage Prevention',
    combat_prevention_allocation: 'Allocate Prevention',
    combat_additional_strikes: 'Additional Strikes',
    combat_press: 'Press',
    combat_end_of_round: 'End of Round',
  }
  return labels[window] ?? window.replace(/^combat_/, '').replace(/_/g, ' ')
}

export function getCombatDirectChoices(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): OptionView[] {
  if (!decision || !view?.combat) return []
  if (!decision.window.startsWith('combat_')) return []
  if (decision.allocation) return []
  if (inter.step === 'search' || inter.step === 'name_card') return []
  return decision.options.filter((o) => DIRECT_COMBAT_OPTION_KINDS.has(o.kind))
}

export function getBoardCardChoices(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): OptionView[] {
  if (!decision || decision.allocation) return []
  if (!getResolvingCard(decision, view, inter)) return []
  if (inter.step === 'search' || inter.step === 'name_card') return []
  const combatShown = new Set(
    getCombatDirectChoices(decision, view, inter).map((o) => o.index),
  )
  const isResolvingMix =
    decision.source?.id != null &&
    inter.step === 'none' &&
    (inter.globalOptions.length > 0 ||
      decision.window === 'rider_terms' ||
      decision.window === 'resolution_choice')
  const list =
    inter.step === 'choices'
      ? inter.remaining
      : isResolvingMix
        ? decision.options.filter(
            (o) => o.kind !== 'pass' && o.kind !== 'name_card',
          )
        : inter.globalOptions.length > 0 && inter.step === 'none'
          ? inter.globalOptions
          : []
  const filtered =
    combatShown.size > 0
      ? list.filter((o) => !combatShown.has(o.index))
      : list
  if (
    filtered.length > 0 &&
    decision.source?.id != null &&
    inter.passOption?.text &&
    !/^pass$/i.test(inter.passOption.text.trim()) &&
    !filtered.some((o) => o.index === inter.passOption!.index)
  ) {
    return [...filtered, inter.passOption]
  }
  return filtered
}

export interface ActionPlayedCard {
  key: number
  cardId: number
  seat: number
  canceled?: boolean
  sticky?: boolean
}

let nextStickyKey = -1

const ACTION_PLAY_WINDOWS = new Set<string>([
  'action_as_announced',
  'action_block',
  'action_blocks_declined',
  'action_would_be_successful',
  'action_blocked',
  'action_after_combat',
  'action_after_resolution',
  'card_as_played',
  'block_toll',
  'torpor_block',
  'referendum_polling',
  'blood_hunt_polling',
])

export function updateActionCards(
  prev: readonly ActionPlayedCard[],
  events: readonly Event[],
  viewAfter: TableView | null,
  selfSeat: number | null = null,
): ActionPlayedCard[] {
  let next = [...prev]
  for (const ev of events) {
    if (ev.kind === 'action_starts' || ev.kind === 'turn' || ev.kind === 'undone') {
      next = []
      continue
    }
    if (ev.kind === 'action_ends') {
      next = next.filter((c) => c.sticky)
      continue
    }
    if (
      ev.kind === 'decided' &&
      selfSeat != null &&
      ev.seat === selfSeat &&
      ev.choice.kind !== 'pass'
    ) {
      next = next.filter((c) => !c.sticky)
    }
    if (
      ev.kind === 'decided' &&
      ev.choice.kind === 'play' &&
      ev.choice.card?.id != null &&
      (ACTION_PLAY_WINDOWS.has(ev.window) || ev.window.startsWith('combat_'))
    ) {
      const sticky = ev.window === 'card_as_played'
      next.push({
        key: ev.decision,
        cardId: ev.choice.card.id,
        seat: ev.seat,
        ...(sticky ? { sticky: true } : {}),
      })
      if (next.length > 4) next = next.slice(-4)
      continue
    }
    if (ev.kind === 'canceled' && ev.card?.id != null) {
      const existingIdx = next.findIndex(
        (c) => c.cardId === ev.card.id && c.seat === ev.seat && !c.canceled,
      )
      if (existingIdx >= 0) {
        next[existingIdx] = {
          ...next[existingIdx]!,
          canceled: true,
          sticky: true,
        }
      } else {
        next.push({
          key: nextStickyKey--,
          cardId: ev.card.id,
          seat: ev.seat,
          canceled: true,
          sticky: true,
        })
        if (next.length > 4) next = next.slice(-4)
      }
    }
  }
  if (
    viewAfter &&
    !viewAfter.action &&
    !viewAfter.combat &&
    !viewAfter.referendum
  ) {
    return next.filter((c) => c.sticky)
  }
  return next
}

export function isCombatPressChoice(
  window: string,
  choice: OptionView,
): boolean {
  if (choice.kind === 'use_press') return true
  if (
    window === 'combat_press' &&
    (choice.kind === 'play' || choice.kind === 'use_ability') &&
    choice.effects?.some((e) => e.kind === 'press')
  ) {
    return true
  }
  return false
}

export function updateCombatPressState(
  prev: CombatPressState,
  events: readonly Event[],
  viewAfter: TableView | null,
): CombatPressState {
  let state = prev
  for (const ev of events) {
    if (
      ev.kind === 'combat_begins' ||
      ev.kind === 'strikes' ||
      ev.kind === 'combat_ends' ||
      ev.kind === 'undone'
    ) {
      state = 'none'
    } else if (
      ev.kind === 'decided' &&
      isCombatPressChoice(ev.window, ev.choice)
    ) {
      state = state === 'continue' ? 'canceled' : 'continue'
    }
  }
  if (viewAfter && !viewAfter.combat) return 'none'
  return state
}

export function collectContextOmitNames(
  decision: Decision | null,
  view: TableView | null,
  viewerSeat: number | null,
): string[] {
  const names: string[] = []
  if (decision?.source?.id != null) {
    names.push(cardDisplayName(decision.source.id))
  }
  if (!view) return names
  if (decision?.about?.minion != null) {
    const aboutMinion = findCardByCopy(view, decision.about.minion)?.name
    if (aboutMinion) names.push(aboutMinion)
  }
  if (decision?.about?.card?.copy != null) {
    const aboutCard = findCardByCopy(view, decision.about.card.copy)?.name
    if (aboutCard) names.push(aboutCard)
  }
  if (decision) {
    const setXOpts = decision.options.filter((o) => o.kind === 'set_x')
    if (setXOpts.length > 0) {
      const copies = new Set<number>()
      for (const o of setXOpts) {
        const c = o.effects?.find((e) => e.copy != null)?.copy
        if (c != null) copies.add(c)
      }
      if (copies.size === 1) {
        const only = findCardByCopy(view, [...copies][0])?.name
        if (only) names.push(only)
      }
    }
  }
  if (view.action?.acting != null) {
    const acting = findCardByCopy(view, view.action.acting)?.name
    if (acting) names.push(acting)
  }
  if (view.combat && viewerSeat != null) {
    const seatView = view.seats.find((s) => s.seat === viewerSeat)
    const ownCopies = new Set(
      [
        ...(seatView?.ready ?? []),
        ...(seatView?.torpor ?? []),
        ...(seatView?.incapacitated ?? []),
      ]
        .map((m) => m.card.copy)
        .filter((c): c is number => c != null),
    )
    for (const side of view.combat.sides) {
      if (ownCopies.has(side.minion)) {
        const name = findCardByCopy(view, side.minion)?.name
        if (name) names.push(name)
      }
    }
  }
  return names
}

export interface ReferendumTermChip {
  label: string
  tone: 'target' | 'alloc' | 'card' | 'neutral'
  alert: boolean
}

export function formatReferendumTerms(
  ref: ReferendumView | null | undefined,
  view: TableView | null,
  viewerSeat: number | null,
): ReferendumTermChip[] {
  if (!ref?.terms) return []
  const { allocated, seats, cards, clan } = ref.terms
  const chips: ReferendumTermChip[] = []
  const positiveAlloc = (allocated ?? []).filter((e) => e.points > 0)
  const hasSeats = (seats?.length ?? 0) > 0
  const hasBothSeatsAndAlloc = hasSeats && positiveAlloc.length > 0

  if (seats && seats.length > 0) {
    for (const seat of seats) {
      const isViewer = seat === viewerSeat
      const who = isViewer ? 'YOU' : `Seat ${seatLetter(seat)}`
      chips.push({
        label: hasBothSeatsAndAlloc ? `Target: ${who}` : who,
        tone: 'target',
        alert: isViewer,
      })
    }
  }

  for (const entry of positiveAlloc) {
    if (entry.to.kind === 'seat') {
      const isViewer = entry.to.seat === viewerSeat
      const who = isViewer ? 'YOU' : `Seat ${seatLetter(entry.to.seat)}`
      chips.push({
        label: hasBothSeatsAndAlloc
          ? `Gain: ${who} +${entry.points}`
          : `${who}: ${entry.points}`,
        tone: 'alloc',
        alert: isViewer,
      })
    } else {
      const found = findCardByCopy(view, entry.to.copy)
      const who = found?.name ?? `#${entry.to.copy}`
      chips.push({
        label: `${who}: ${entry.points}`,
        tone: 'alloc',
        alert: found?.seat === viewerSeat,
      })
    }
  }

  if (cards && cards.length > 0) {
    for (const copy of cards) {
      const found = findCardByCopy(view, copy)
      chips.push({
        label: found?.name ?? `#${copy}`,
        tone: 'card',
        alert: found?.seat === viewerSeat,
      })
    }
  }

  if (clan) {
    chips.push({ label: formatClanId(clan), tone: 'neutral', alert: false })
  }

  // Ability referendums (e.g. Fee Stake) carry their target on action.target.
  if (
    chips.length === 0 &&
    ref.calling != null &&
    view?.action?.kind === 'political' &&
    view.action.target
  ) {
    const t = view.action.target
    if (t.kind === 'seat') {
      const isViewer = t.seat === viewerSeat
      chips.push({
        label: isViewer ? 'Target: YOU' : `Target: Seat ${seatLetter(t.seat)}`,
        tone: 'target',
        alert: isViewer,
      })
    } else {
      const found = findCardByCopy(view, t.copy)
      chips.push({
        label: found?.name ?? `#${t.copy}`,
        tone: 'card',
        alert: found?.seat === viewerSeat,
      })
    }
  }

  return chips
}
