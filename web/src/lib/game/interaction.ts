import type {
  Card,
  Decision,
  DisciplineLevel,
  Mode,
  OptionView,
  SlotRef,
  TableView,
  Target,
} from '@krcg/zvtes-client'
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

export type CardRim = 'none' | 'usable' | 'block' | 'staged' | 'candidate'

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
  usableSlots: Set<string>
  usableSeats: Set<number>
  candidateCopies: Set<number>
  candidateSeats: Set<number>
  candidateSlots: Set<string>
  stagedHandId: number | null
  stagedHandIdx: number | null
  stagedCopy: number | null
  stagedSlot: string | null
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

function optionMatchesStage(opt: OptionView, stage: StagedFilter): boolean {
  if (stage.cardId != null) {
    if (opt.card?.id !== stage.cardId) return false
  }
  if (stage.cardCopy != null) {
    // Board-card clicks never play hand cards; hand plays start in hand.
    if (stage.cardId == null && isHandCardOption(opt)) return false
    const boardCopy = isBoardCardOption(opt)
    const actor = optionActorCopy(opt)
    const minion = opt.minion ?? null
    const targetCopy = opt.target?.kind === 'card' ? opt.target.copy : null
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
    if (optionActorCopy(opt) !== stage.actorCopy) return false
  }
  if (stage.minionCopy != null) {
    if (opt.minion !== stage.minionCopy && optionActorCopy(opt) !== stage.minionCopy) return false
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

function findCardByCopy(view: TableView | null, copy: number | null | undefined): {
  name: string
  seat: number | null
} | null {
  if (!view || copy == null) return null
  for (const s of view.seats) {
    for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
      if (m.card.copy === copy) {
        const suffix = m.card.numbered && m.card.numbered > 1 ? ` (${m.card.numbered})` : ''
        return { name: `${m.name}${suffix}`, seat: s.seat }
      }
      for (const c of m.cards) {
        if (c.card.copy === copy) {
          return { name: cardDisplayName(c.card.id), seat: s.seat }
        }
      }
    }
    for (const c of s.in_play) {
      if (c.card.copy === copy) {
        return { name: cardDisplayName(c.card.id), seat: s.seat }
      }
    }
    for (const u of s.uncontrolled) {
      if (u.card.copy === copy) {
        return { name: cardDisplayName(u.card.id, 'Uncontrolled'), seat: s.seat }
      }
    }
  }
  return null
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

export function classifyCompactOption(
  rawText: string,
  opt: OptionView,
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

  if (opt.kind === 'hand_strike') return { label: 'Hand Strike', tone: 'to-pool' }
  if (opt.kind === 'strike_combat_ends') return { label: 'Combat Ends', tone: 'to-blood' }
  if (opt.kind === 'transfer') return { label: '+1 Blood', tone: 'to-blood' }
  if (opt.kind === 'withdraw') return { label: '-1 Blood', tone: 'to-pool' }
  if (opt.kind === 'set_x' && opt.amount != null) {
    return { label: `X = ${opt.amount}`, tone: 'default' }
  }
  if (opt.favor != null) {
    return { label: opt.favor ? 'For' : 'Against', tone: opt.favor ? 'to-blood' : 'to-pool' }
  }

  // Trim redundant "CardName: " or " (CardName)" on staged card buttons.
  const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null
  let short = cleaned
  if (cardName) {
    const esc = cardName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    short = short
      .replace(new RegExp(`^${esc}\\s*:\\s*`, 'i'), '')
      .replace(new RegExp(`\\s*\\(${esc}\\)$`, 'i'), '')
      .trim()
  }
  return { label: short || cleaned, tone: 'default' }
}

function formatModePill(
  mode: Mode | null | undefined,
  opt: OptionView,
  includeCardName: boolean,
): { label: string; tone: PillTone } {
  const cardPrefix =
    includeCardName && opt.card?.id != null ? `${cardDisplayName(opt.card.id)}: ` : ''

  if (opt.kind === 'take_action' && opt.action) {
    return { label: `${cardPrefix}${formatActionKind(opt.action)}`, tone: 'default' }
  }
  if (opt.kind === 'use_ability') {
    if (opt.text) {
      const compact = classifyCompactOption(opt.text, opt)
      return {
        label: includeCardName && !compact.label.includes('→')
          ? `${cardPrefix}${compact.label}`
          : compact.label,
        tone: compact.tone,
      }
    }
    return { label: `${cardPrefix}Ability ${(opt.ability ?? 0) + 1}`, tone: 'default' }
  }
  if (opt.favor != null) {
    return {
      label: `${cardPrefix}${opt.favor ? 'For' : 'Against'}`,
      tone: opt.favor ? 'to-blood' : 'to-pool',
    }
  }
  if (opt.kind === 'hand_strike') return { label: 'Hand Strike', tone: 'to-pool' }
  if (opt.kind === 'strike_combat_ends') return { label: 'Combat Ends', tone: 'to-blood' }
  if (opt.kind === 'transfer') return { label: '+1 Blood', tone: 'to-blood' }
  if (opt.kind === 'withdraw') return { label: '-1 Blood', tone: 'to-pool' }
  if (opt.kind === 'influence_out') return { label: 'Influence Out', tone: 'to-blood' }
  if (opt.kind === 'merge') return { label: 'Merge', tone: 'default' }
  if (!mode) {
    if (opt.text) return classifyCompactOption(opt.text, opt)
    return { label: `${cardPrefix}${opt.kind.replace(/_/g, ' ')}`, tone: 'default' }
  }
  const parts: string[] = []
  if (mode.card_type) parts.push(mode.card_type.replace(/_/g, ' '))
  if (mode.disciplines && mode.disciplines.length > 0) {
    parts.push(
      mode.disciplines
        .map((d) => (d.superior ? d.discipline.toUpperCase() : d.discipline.toLowerCase()))
        .join(' '),
    )
  } else if (parts.length === 0) {
    parts.push('Basic')
  }
  if (mode.apart && mode.apart.length > 0) {
    const first = mode.apart[0]!
    const nStr = first.n != null ? ` ${first.n > 0 ? `+${first.n}` : first.n}` : ''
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

function buildModePills(options: OptionView[], stagedOnHandCard: boolean): ModePill[] {
  const distinctCardIds = new Set(options.map((o) => o.card?.id ?? null))
  const includeCardName = !stagedOnHandCard || distinctCardIds.size > 1

  const map = new Map<string, OptionView[]>()
  for (const opt of options) {
    const sig = modeSignature(opt)
    const list = map.get(sig) ?? []
    list.push(opt)
    map.set(sig, list)
  }
  const pills: ModePill[] = []
  for (const [key, group] of map.entries()) {
    const first = group[0]!
    const fmt = formatModePill(first.mode, first, includeCardName)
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
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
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

  const renderedCopies = collectRenderedCopies(view)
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
    if (actor != null && !isHandCardOption(opt) && (!hasView || renderedCopies.has(actor))) {
      usableCopies.add(actor)
      boundToTable = true
    }
    if (opt.minion != null && (!hasView || renderedCopies.has(opt.minion))) {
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
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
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
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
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
    ? nonPass.filter((o) => optionMatchesStage(o, stage))
    : nonPass

  if (!hasStage) {
    return {
      usableHandIds,
      usableCopies,
      blockCopies,
      usableSlots,
      usableSeats,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedCopy: null,
      stagedSlot: null,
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

  if (stage.actorCopy == null && distinctActors.size > 1) {
    step = 'actor'
    for (const a of distinctActors) candidateCopies.add(a)
  } else if (
    stage.modeKey == null &&
    (distinctModes.size > 1 ||
      (remaining.length === 1 && remaining[0]!.kind === 'hand_strike'))
  ) {
    step = 'mode'
    modePills = buildModePills(remaining, stage.cardId != null)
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
    usableSlots,
    usableSeats,
    candidateCopies,
    candidateSeats,
    candidateSlots,
    stagedHandId: stage.anchorHandId ?? stage.cardId ?? null,
    stagedHandIdx: stage.anchorHandIdx ?? null,
    stagedCopy: stage.anchorCopy ?? stage.cardCopy ?? stage.actorCopy ?? null,
    stagedSlot: stage.slot ? slotKey(stage.slot) : null,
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

function finalizeNarrow(decision: Decision, nextStage: StagedFilter): NarrowResult {
  const nonPass = decision.options.filter((o) => o.kind !== 'pass')
  const matches = nonPass.filter((o) => optionMatchesStage(o, nextStage))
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

  if (highlights.step === 'actor' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(decision, { ...currentStage, actorCopy: copy })
  }
  if (highlights.step === 'target' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(decision, {
      ...currentStage,
      target: { kind: 'card', copy },
    })
  }
  if (highlights.step === 'minion' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(decision, { ...currentStage, minionCopy: copy })
  }

  if (currentStage.cardCopy === copy) {
    return { kind: 'stage', stage: {} }
  }
  return finalizeNarrow(decision, {
    cardCopy: copy,
    anchorCopy: copy,
  })
}

export function clickSeat(
  decision: Decision | null,
  seat: number,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  if (highlights.step === 'target' && highlights.candidateSeats.has(seat)) {
    return finalizeNarrow(decision, {
      ...currentStage,
      target: { kind: 'seat', seat },
    })
  }
  if (highlights.usableSeats.has(seat)) {
    return finalizeNarrow(decision, { target: { kind: 'seat', seat } })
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
  const key = slotKey(slot)
  if (highlights.step === 'slot' && highlights.candidateSlots.has(key)) {
    return finalizeNarrow(decision, { ...currentStage, slot })
  }
  if (highlights.usableSlots.has(key)) {
    return finalizeNarrow(decision, { slot })
  }
  return { kind: 'noop' }
}

export function selectModePill(
  decision: Decision | null,
  pill: ModePill,
  currentStage: StagedFilter,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  if (pill.directOption && pill.directOption.kind !== 'name_card') {
    return { kind: 'submit', option: pill.directOption }
  }
  return finalizeNarrow(decision, { ...currentStage, modeKey: pill.key })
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
  const refId = view?.referendum?.card ?? null
  const actId = view?.action?.card?.id ?? null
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

export function getBoardCardChoices(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): OptionView[] {
  if (!decision || decision.allocation) return []
  if (!getResolvingCard(decision, view, inter)) return []
  if (inter.step === 'search' || inter.step === 'name_card') return []
  if (inter.step === 'choices') return inter.remaining
  if (inter.globalOptions.length > 0 && inter.step === 'none') {
    return inter.globalOptions
  }
  return []
}
