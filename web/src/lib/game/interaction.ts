import type {
  Allocation,
  Card,
  Decision,
  DisciplineLevel,
  Effect,
  Event,
  InPlayView,
  MinionView,
  Mode,
  OptionView,
  ReferendumView,
  SlotRef,
  Strike,
  TableView,
  Target,
  VoteTotals,
  Window,
  ZoneRef,
} from '@krcg/zvtes-client'
import { cardDisplayName, formatClanId } from '@krcg/vtes-card/core'
import { seatLetter } from './seating'

export const DISCIPLINE_NAMES: Record<string, string> = {
  abo: 'Abombwe',
  ani: 'Animalism',
  aus: 'Auspex',
  cel: 'Celerity',
  chi: 'Chimerstry',
  dai: 'Daimoinon',
  dem: 'Dementation',
  dom: 'Dominate',
  fli: 'Flight',
  flight: 'Flight',
  for: 'Fortitude',
  mal: 'Maleficia',
  mel: 'Melpominee',
  myt: 'Mytherceria',
  nec: 'Necromancy',
  obe: 'Obeah',
  obf: 'Obfuscate',
  obl: 'Oblivion',
  obt: 'Obtenebration',
  pot: 'Potence',
  pre: 'Presence',
  pro: 'Protean',
  qui: 'Quietus',
  san: 'Sanguinus',
  ser: 'Serpentis',
  spi: 'Spiritus',
  str: 'Striga',
  tem: 'Temporis',
  tha: 'Blood Sorcery',
  thn: 'Thanatosis',
  val: 'Valeren',
  vic: 'Vicissitude',
  vis: 'Visceratika',
  def: 'Defense',
  inn: 'Innocence',
  jud: 'Judgment',
  jus: 'Judgment',
  mar: 'Martyrdom',
  red: 'Redemption',
  ven: 'Vengeance',
  vin: 'Vision',
  viz: 'Vision',
}

export function formatDisciplineName(code: string | null | undefined): string {
  if (!code) return ''
  const key = code.toLowerCase()
  return DISCIPLINE_NAMES[key] ?? formatValueId(code)
}

export function optionDisciplineIcons(opt: OptionView): DisciplineLevel[] {
  if (opt.mode?.disciplines && opt.mode.disciplines.length > 0) {
    return opt.mode.disciplines
  }
  if (
    (opt.kind === 'choose_discipline' || opt.kind === 'slot') &&
    opt.value &&
    DISCIPLINE_NAMES[opt.value.toLowerCase()]
  ) {
    return [{ discipline: opt.value.toLowerCase(), superior: false }]
  }
  return []
}

export interface StagedFilter {
  cardId?: number
  cardCopy?: number
  actorCopy?: number
  minionCopy?: number
  slot?: SlotRef
  zone?: ZoneRef
  modeKey?: string
  target?: Target
  anchorHandId?: number
  anchorHandIdx?: number
  anchorCopy?: number
}

export type PromptStepKind =
  | 'none'
  | 'actor'
  | 'hand'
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
  | 'low-impact'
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
  zone?: ZoneRef | null
  zoneLabel: string
  label: string
  count: number
  modePills?: ModePill[]
}

export interface SearchDisplayItem {
  key: string
  option: OptionView
  cardId: number | null
  copy: number | null
  zone?: ZoneRef | null
  zoneLabel: string
  label: string
  badgeCount: number | null
  modePills?: ModePill[]
}

export interface SearchDisplay {
  totalCards: number
  matchingCards: number
  showFilter: boolean
  items: SearchDisplayItem[]
}

export const SEARCH_EXPAND_THRESHOLD = 6

export function buildSearchDisplay(
  candidates: readonly SearchCandidate[],
  query = '',
): SearchDisplay {
  const totalCards = candidates.reduce((sum, c) => sum + Math.max(1, c.count), 0)
  const showFilter = totalCards >= SEARCH_EXPAND_THRESHOLD
  const q = showFilter ? query.trim().toLowerCase() : ''
  const matching = q
    ? candidates.filter((c) => c.label.toLowerCase().includes(q))
    : candidates
  const matchingCards = matching.reduce((sum, c) => sum + Math.max(1, c.count), 0)
  const items: SearchDisplayItem[] = []
  for (const c of matching) {
    const count = Math.max(1, c.count)
    if (!showFilter && count > 1) {
      for (let i = 0; i < count; i++) {
        items.push({
          key: `${c.option.index}-${i}`,
          option: c.option,
          cardId: c.cardId,
          copy: c.copy,
          zone: c.zone ?? null,
          zoneLabel: c.zoneLabel,
          label: c.label,
          badgeCount: null,
          modePills: c.modePills,
        })
      }
    } else {
      items.push({
        key: `${c.option.index}`,
        option: c.option,
        cardId: c.cardId,
        copy: c.copy,
        zone: c.zone ?? null,
        zoneLabel: c.zoneLabel,
        label: c.label,
        badgeCount: count > 1 ? count : null,
        modePills: c.modePills,
      })
    }
  }
  return { totalCards, matchingCards, showFilter, items }
}

export interface InteractionHighlights {
  usableHandIds: Set<number>
  lowImpactHandIds: Set<number>
  usableCopies: Set<number>
  lowImpactCopies: Set<number>
  blockCopies: Set<number>
  renderedCopies: Set<number>
  readyCopies: Set<number>
  attachmentHosts: Map<number, number>
  usableSlots: Set<string>
  usableSeats: Set<number>
  candidateHandIds: Set<number>
  candidateCopies: Set<number>
  candidateSeats: Set<number>
  candidateSlots: Set<string>
  stagedHandId: number | null
  stagedHandIdx: number | null
  stagedPlayCardId: number | null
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
  transferBack: OptionView | null
  influenceOut: OptionView | null
  merge: OptionView | null
}

export function getInfluenceSlotActions(
  decision: Decision | null,
  slot: SlotRef | null,
): InfluenceSlotActions | null {
  if (!decision || !slot) return null
  let transfer: OptionView | null = null
  let transferBack: OptionView | null = null
  let influenceOut: OptionView | null = null
  let merge: OptionView | null = null
  for (const opt of decision.options) {
    if (!opt.slot || opt.slot.seat !== slot.seat || opt.slot.slot !== slot.slot) continue
    if (opt.kind === 'transfer') transfer = opt
    else if (opt.kind === 'transfer_back') transferBack = opt
    else if (opt.kind === 'influence_out') influenceOut = opt
    else if (opt.kind === 'merge') merge = opt
  }
  if (!transfer && !transferBack && !influenceOut && !merge) return null
  return { transfer, transferBack, influenceOut, merge }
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

export function isNonHandPlayOption(opt: OptionView): boolean {
  return opt.kind === 'play' && opt.zone != null && opt.zone.zone !== 'hand'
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
    for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
      if (m.card.copy != null) copies.add(m.card.copy)
      for (const att of m.cards) {
        if (att.card.copy != null) copies.add(att.card.copy)
      }
    }
    for (const ip of s.in_play) {
      if (ip.card.copy != null) copies.add(ip.card.copy)
    }
  }
  return copies
}

function collectReadyMinionCopies(view: TableView | null): Set<number> {
  const copies = new Set<number>()
  if (!view) return copies
  for (const s of view.seats) {
    for (const m of s.ready) {
      if (m.card.copy != null) copies.add(m.card.copy)
    }
  }
  return copies
}

function collectAttachmentHosts(view: TableView | null): Map<number, number> {
  const hosts = new Map<number, number>()
  if (!view) return hosts
  for (const s of view.seats) {
    for (const m of [...s.ready, ...s.torpor, ...(s.incapacitated ?? [])]) {
      const hostCopy = m.card.copy
      if (hostCopy == null) continue
      for (const att of m.cards) {
        if (att.card.copy != null) hosts.set(att.card.copy, hostCopy)
      }
    }
  }
  return hosts
}

function isEquipFromOption(opt: OptionView): boolean {
  return opt.kind === 'take_action' && opt.action === 'equip_from'
}

function optionMatchesStage(
  opt: OptionView,
  stage: StagedFilter,
  renderedCopies?: Set<number>,
): boolean {
  if (stage.zone != null) {
    if (
      !opt.zone ||
      opt.zone.seat !== stage.zone.seat ||
      opt.zone.zone !== stage.zone.zone
    ) {
      return false
    }
  }
  if (stage.cardId != null) {
    if (stage.zone != null) {
      if (opt.card?.id !== stage.cardId) return false
    } else if (!isHandCardOption(opt) || opt.card?.id !== stage.cardId) {
      return false
    }
  }
  if (stage.cardCopy != null) {
    // Board clicks never play hand cards, non-hand zone plays, or other owners.
    if (
      stage.cardId == null &&
      stage.zone == null &&
      (isHandCardOption(opt) || isNonHandPlayOption(opt))
    ) {
      return false
    }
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
    if (
      stage.cardId == null &&
      stage.zone == null &&
      (isHandCardOption(opt) || isNonHandPlayOption(opt))
    ) {
      return false
    }
    if (optionActorCopy(opt) !== stage.actorCopy) return false
  }
  if (stage.minionCopy != null) {
    if (
      stage.cardId == null &&
      stage.zone == null &&
      (isHandCardOption(opt) || isNonHandPlayOption(opt))
    ) {
      return false
    }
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
  zone: 'ready' | 'torpor' | 'incapacitated' | 'in_play' | 'uncontrolled'
  minion?: MinionView
} | null {
  if (!view || copy == null) return null
  for (const s of view.seats) {
    const minionGroups: readonly [readonly MinionView[], 'ready' | 'torpor' | 'incapacitated'][] = [
      [s.ready, 'ready'],
      [s.torpor, 'torpor'],
      [s.incapacitated ?? [], 'incapacitated'],
    ]
    for (const [list, zone] of minionGroups) {
      for (const m of list) {
        if (m.card.copy === copy) {
          const suffix = m.card.numbered && m.card.numbered > 1 ? ` (${m.card.numbered})` : ''
          return {
            id: m.card.id ?? null,
            name: `${m.name}${suffix}`,
            seat: s.seat,
            zone,
            minion: m,
          }
        }
        for (const c of m.cards) {
          if (c.card.copy === copy) {
            return {
              id: c.card.id ?? null,
              name: cardDisplayName(c.card.id),
              seat: s.seat,
              zone: 'in_play',
            }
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
          zone: 'in_play',
        }
      }
    }
    for (const u of s.uncontrolled) {
      if (u.card.copy === copy) {
        return {
          id: u.card.id ?? null,
          name: cardDisplayName(u.card.id, 'Uncontrolled'),
          seat: s.seat,
          zone: 'uncontrolled',
        }
      }
    }
  }
  return null
}

export function findAttachmentHost(
  view: TableView | null,
  copy: number | null | undefined,
): {
  minion: MinionView
  name: string
  seat: number
  zone: 'ready' | 'torpor' | 'incapacitated'
} | null {
  if (!view || copy == null) return null
  for (const s of view.seats) {
    const groups: readonly [readonly MinionView[], 'ready' | 'torpor' | 'incapacitated'][] = [
      [s.ready, 'ready'],
      [s.torpor, 'torpor'],
      [s.incapacitated ?? [], 'incapacitated'],
    ]
    for (const [list, zone] of groups) {
      for (const m of list) {
        if (m.cards.some((c) => c.card.copy === copy)) {
          const suffix = m.card.numbered && m.card.numbered > 1 ? ` (${m.card.numbered})` : ''
          return {
            minion: m,
            name: `${m.name}${suffix}`,
            seat: s.seat,
            zone,
          }
        }
      }
    }
  }
  return null
}

export interface ActionTargetInfo {
  label: string
  shortLabel: string
  alert: boolean
  cardId: number | null
  copy: number | null
  minion: MinionView | null
  inTorpor: boolean
}

export function resolveActionTarget(
  view: TableView | null,
  viewerSeat: number | null,
): ActionTargetInfo | null {
  const a = view?.action
  if (!a) return null
  if (a.bleed_target != null) {
    const isViewer = a.bleed_target === viewerSeat
    return {
      label: isViewer ? 'YOU' : `Seat ${seatLetter(a.bleed_target)}`,
      shortLabel: isViewer ? 'YOU' : seatLetter(a.bleed_target),
      alert: isViewer,
      cardId: null,
      copy: null,
      minion: null,
      inTorpor: false,
    }
  }
  if (a.target?.kind === 'seat') {
    const isViewer = a.target.seat === viewerSeat
    return {
      label: isViewer ? 'YOU' : `Seat ${seatLetter(a.target.seat)}`,
      shortLabel: isViewer ? 'YOU' : seatLetter(a.target.seat),
      alert: isViewer && a.seat !== viewerSeat,
      cardId: null,
      copy: null,
      minion: null,
      inTorpor: false,
    }
  }
  if (a.target?.kind === 'card') {
    const found = findCardByCopy(view, a.target.copy)
    const baseName = found?.name ?? `#${a.target.copy}`
    const inTorpor =
      found?.zone === 'torpor' || found?.zone === 'incapacitated'
    const label = found
      ? found.seat != null && found.seat !== viewerSeat
        ? `${found.name} (${seatLetter(found.seat)})`
        : found.name
      : baseName
    return {
      label,
      shortLabel: baseName,
      alert: found?.seat === viewerSeat && a.seat !== viewerSeat,
      cardId: found?.id ?? null,
      copy: a.target.copy,
      minion: found?.minion ?? null,
      inTorpor,
    }
  }
  return null
}

export function getCardRim(
  copy: number | null | undefined,
  inter: InteractionHighlights,
  view: TableView | null,
): CardRim {
  if (copy == null) return 'none'
  if (inter.stagedCopy === copy) return 'staged'
  if (!inter.hasStage && inter.sourceCopy === copy) return 'staged'
  if (inter.candidateCopies.has(copy)) return 'candidate'
  if (inter.step === 'none' && inter.blockCopies.has(copy)) return 'block'
  if (inter.step === 'none' && inter.usableCopies.has(copy)) {
    return inter.lowImpactCopies.has(copy) ? 'low-impact' : 'usable'
  }
  const actTarget = view?.action?.target
  if (actTarget?.kind === 'card' && actTarget.copy === copy) return 'target'
  if (view?.referendum?.terms?.cards?.includes(copy)) {
    return 'target'
  }
  return 'none'
}

export function handCardKey(card: Card, idx: number): string {
  return card.copy != null ? `c-${card.copy}` : `h-${card.id ?? 'x'}-${idx}`
}

export function reconcileHandHoverKey(
  hoveredKey: string | null,
  prevHand: readonly Card[],
  nextHand: readonly Card[],
): string | null {
  if (hoveredKey == null) return null
  if (hoveredKey.startsWith('c-')) {
    return nextHand.some((c, i) => handCardKey(c, i) === hoveredKey)
      ? hoveredKey
      : null
  }
  if (
    prevHand.length !== nextHand.length ||
    prevHand.some((c, i) => c.id !== nextHand[i]?.id)
  ) {
    return null
  }
  return hoveredKey
}

export function getHandCardRim(
  cardId: number | null | undefined,
  idx: number,
  inter: InteractionHighlights,
): CardRim {
  if (cardId == null) return 'none'
  if (
    inter.stagedHandId === cardId &&
    (inter.stagedHandIdx == null || inter.stagedHandIdx === idx)
  ) {
    return 'staged'
  }
  if (inter.candidateHandIds.has(cardId)) return 'candidate'
  if (inter.step === 'none' && inter.usableHandIds.has(cardId)) {
    return inter.lowImpactHandIds.has(cardId) ? 'low-impact' : 'usable'
  }
  return 'none'
}

export function resolveActionCardId(view: TableView | null): number | null {
  if (!view?.action) return null
  if (view.action.card?.id != null) return view.action.card.id
  if (view.action.source != null) {
    return findCardByCopy(view, view.action.source)?.id ?? null
  }
  return null
}

export function resolveActionDisciplines(
  view: TableView | null,
): DisciplineLevel[] {
  return (
    view?.action?.mode?.disciplines?.filter((d) => Boolean(d.discipline)) ?? []
  )
}

export interface LimboCardInfo {
  id: number
  copy: number | null
  seat: number
}

export function findLimboCards(view: TableView | null): LimboCardInfo[] {
  if (!view || view.seats.length === 0) return []
  const n = view.seats.length
  const start = ((view.active % n) + n) % n
  const actCard = view.action?.card ?? null
  const actSeat = view.action?.seat ?? null
  const out: LimboCardInfo[] = []
  for (let offset = 0; offset < n; offset++) {
    const seat = view.seats[(start + offset) % n]
    if (!seat || !seat.limbo || seat.limbo.length === 0) continue
    for (const c of seat.limbo) {
      if (c.id == null) continue
      const isActionCard =
        actCard?.id != null &&
        (c.copy != null && actCard.copy != null
          ? c.copy === actCard.copy
          : seat.seat === actSeat && c.id === actCard.id)
      if (isActionCard) continue
      out.push({ id: c.id, copy: c.copy ?? null, seat: seat.seat })
    }
  }
  return out
}

export function resolveLimboCard(view: TableView | null): LimboCardInfo | null {
  return findLimboCards(view)[0] ?? null
}

export function formatActionStep(step: string): string {
  const map: Record<string, string> = {
    announced: 'As announced',
    open: 'Block window',
    attempt: 'Block attempt',
    declined: 'Blocks declined',
    would_succeed: 'Succeeding',
    blocked: 'Blocked',
    after_combat: 'After combat',
    resolved: 'After resolution',
    diablerie: 'Diablerie',
  }
  return map[step] ?? step.replace(/_/g, ' ')
}

export interface TabletopNonCardAction {
  label: string
  seat: number
  actingName: string
  actingCardId: number | null
  actingMinion: MinionView | null
  targetShortLabel: string | null
  isTargetingViewer: boolean
  bleed: number | null
  stealth: number
  intercept: number | null
  step: string
}

export function resolveTabletopAction(
  view: TableView | null,
  viewerSeat: number | null,
): TabletopNonCardAction | null {
  if (!view?.action) return null
  if (resolveActionCardId(view) != null) return null
  const a = view.action
  const actor = findCardByCopy(view, a.acting)
  const targetInfo = resolveActionTarget(view, viewerSeat)
  return {
    label: resolveActionLabel(view),
    seat: a.seat,
    actingName: actor?.name ?? `#${a.acting}`,
    actingCardId: actor?.id ?? null,
    actingMinion: actor?.minion ?? null,
    targetShortLabel: targetInfo?.shortLabel ?? null,
    isTargetingViewer: targetInfo?.alert ?? false,
    bleed: a.bleed ?? null,
    stealth: a.stealth,
    intercept: a.blocker != null ? (a.intercept ?? 0) : null,
    step: formatActionStep(a.step),
  }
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

export function formatActionKind(kind: string): string {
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
    equip_from: 'Equip from',
    become_anarch: 'Become Anarch',
    red_list_hunt: 'Hunt Red List',
    burn_imbued: 'Burn Imbued',
  }
  return labels[kind] ?? kind.replace(/_/g, ' ')
}

function capitalizeFirst(s: string): string {
  if (!s) return s
  return s[0]!.toUpperCase() + s.slice(1)
}

export function formatValueId(value: string | null | undefined): string {
  if (!value) return ''
  const pathNames: Record<string, string> = {
    caine: 'Caine',
    cathari: 'Cathari',
    death_and_the_soul: 'Death and the Soul',
    power_and_the_inner_voice: 'Power and the Inner Voice',
  }
  if (pathNames[value]) return pathNames[value]!
  return formatClanId(value)
}

function formatStrikeShort(s: Strike | null | undefined): string {
  if (!s) return 'Strike'
  const agg = s.aggravated ? ' AGG' : ''
  const rng = s.ranged ? ' R' : ''
  switch (s.kind) {
    case 'hand':
      return s.n != null ? `Hand ${s.n}${agg}` : `Hand Strike${agg}`
    case 'melee':
      return s.n != null ? `Melee ${s.n}${agg}` : `Melee${agg}`
    case 'damage':
      return s.n != null ? `${s.n}${rng}${agg} dmg` : `Damage${rng}${agg}`
    case 'dodge':
      return 'Dodge'
    case 'combat_ends':
      return 'Combat Ends'
    case 'steal_blood':
      return s.n != null ? `Steal ${s.n} blood` : 'Steal blood'
    default:
      return capitalizeFirst(s.kind.replace(/_/g, ' '))
  }
}

function plural(n: number, one: string, many: string): string {
  return Math.abs(n) === 1 ? `${Math.abs(n)} ${one}` : `${Math.abs(n)} ${many}`
}

function formatEffectPart(e: Effect, view: TableView | null): string | null {
  const n = e.n ?? 0
  const a = Math.abs(n)
  const d = e.detail ?? null
  const on = e.on ?? null
  const targetName =
    e.copy != null
      ? findCardByCopy(view, e.copy)?.name ?? null
      : e.card != null
        ? cardDisplayName(e.card)
        : null

  switch (e.kind) {
    case 'action':
      if (d === 'discard_phase') return n < 0 ? 'Discard action' : '+1 discard action'
      if (d === 'master_phase') return n > 0 ? '+1 master action' : 'Master action'
      if (d === 'out_of_turn_master') return 'Out-of-turn master'
      if (d === 'continue_after_resolution') return 'Continue action'
      if (d === 'any_action') return 'Take action'
      if (d === 'play_library_aim') return 'Play aim'
      return e.action && e.action !== 'card' && e.action !== 'ability'
        ? formatActionKind(e.action)
        : 'Action'
    case 'transfers':
      if (d === 'none_next_influence') return 'Lose next transfers'
      return n < 0 ? plural(a, 'transfer', 'transfers') : `+${plural(n, 'transfer', 'transfers')}`
    case 'pool':
      if (d === 'from_counter') return 'Counter → Pool'
      if (d === 'all_counters') return 'All counters → Pool'
      if (d === 'from_blood') return `${n} Blood → Pool`
      if (d === 'allocated') return 'Gives pool'
      if (e.cost && e.x) return 'Pay X pool'
      if (e.cost) return `Pay ${a} pool`
      if (e.when === 'successful') return `+${n} pool if successful`
      if (on === 'prey' && n < 0) return `Prey -${a} pool`
      return n < 0 ? `Burn ${a} pool` : `+${n} pool`
    case 'blood':
      if (d === 'to_pool') return a > 1 ? `${a} Blood → Pool` : 'Blood → Pool'
      if (d === 'from_pool') return a > 1 ? `${a} Pool → Blood` : 'Pool → Blood'
      if (d === 'from_host') return `Give ${n} blood`
      if (d === 'from_target') return e.x ? 'Steal X blood' : `Steal ${n} blood`
      if (d === 'to_start') return '+Blood'
      if (d === 'per_hostage') return '+1 blood / hostage'
      if (d === 'two_oldest') return '+1 blood (2 oldest)'
      if (d === 'from_counter') return 'Counter → Blood'
      if (d === 'all_counters') return 'Counters → Blood'
      if (d === 'ash_ally') return `+${n} blood`
      if (d === 'ash_ally_unlock') return `+${n} blood & unlock`
      if (d === 'target_host') return `Host -${a} blood`
      if (d === 'each_ready_vampire') return `Each ready -${a} blood`
      if (d === 'own_clan') return 'Clan -1 blood'
      if (d === 'own_anarch') return '+1 blood (own Anarch)'
      if (d === 'others') return 'Give blood'
      if (d === 'circle_move') return 'Move circle blood'
      if (d === 'to_clan') return `Move ${a} blood`
      if (d === 'uncontrolled_to_pool') return 'Uncontrolled → Pool'
      if (d === 'hunt_bonus') return `+${n} hunt blood`
      if (d === 'host_burns') return `Host -${a} blood`
      if (d === 'host' && on === 'target') return n < 0 ? `Host -${a} blood` : `+${n} blood to host`
      if (e.cost && e.x) return 'Burn X blood'
      if (e.cost) return `${a} blood`
      if (on === 'uncontrolled') return `+${n} blood (uncontrolled)`
      if (on === 'card') return `+${n} blood on card`
      return n < 0 ? `-${a} blood` : `+${n} blood`
    case 'life':
      if (d === 'ash_ally') return `+${n} life`
      return n < 0 ? `-${a} life` : `+${n} life`
    case 'steal':
      if (d === 'pool') return n > 0 ? `Steal ${n} pool` : 'Steal pool'
      if (d === 'ally') return 'Steal ally'
      if (d === 'card') return 'Steal card'
      if (d === 'location') return 'Steal location'
      if (d === 'control' || d === 'take_control') return 'Take control'
      if (d === 'vampire') return 'Steal vampire'
      return n > 0 ? `Steal ${n} blood` : 'Steal'
    case 'burn':
      if (d === 'conviction') return `Burn ${n} conviction`
      if (d === 'edge') return 'Burn Edge'
      if (d === 'library_top') return `Burn top ${n}`
      if (d === 'own_locations_for_pool') return 'Burn locations → Pool'
      if (d === 'copies') return 'Burn copies'
      if (d === 'unless_pool') return `Burn unless ${n} pool`
      if (d === 'ally') return 'Burn ally'
      if (d === 'retainer') return 'Burn retainer'
      if (d === 'all_boons') return 'Burn all boons'
      if (d === 'hand_at_random') return `Burn ${n} hand`
      if (on === 'card') return 'Burn card'
      if (d === 'card') return 'Burn card'
      return targetName ? `Burn ${targetName}` : 'Burn target'
    case 'stealth':
      if (d === 'on_hunts') return `+${n} stealth (hunts)`
      if (d === 'next_action') return `+${n} stealth (next)`
      if (d === 'burn_blood') return 'Burn X blood → Stealth'
      if (d === 'named_pays') return 'Pay for stealth'
      return n < 0 ? `-${a} stealth` : `+${n} stealth`
    case 'intercept':
      if (d === 'burn_blood') return 'Burn blood → Intercept'
      return e.x ? '+X intercept' : `+${n} intercept`
    case 'strike':
      if (d === 'commit') return 'Commit strike'
      if (d === 'additional') return `+${n} strike`
      if (d === 'aggravated_hands') return 'AGG hand strikes'
      if (d === 'retainer_weapon') return 'Retainer weapon'
      return formatStrikeShort(e.strike)
    case 'damage':
      if (d === 'weapon_strike') return `Weapon +${n} dmg`
      if (d === 'opponent_strength') return 'Opponent strength dmg'
      if (d === 'environmental') return `${n} env. dmg`
      if (d === 'after_prevention') return `+${n} dmg`
      if (d === 'per_counter') return '1 dmg / counter'
      if (d === 'by_votes') return 'Dmg by votes'
      return `${n} damage`
    case 'strength':
      if (d === 'by_votes') return 'Strength by votes'
      return `+${n} strength`
    case 'prevent':
      if (d === 'guns') return `Prevent ${n} (guns)`
      if (d === 'not_guns') return `Prevent ${n} (non-gun)`
      if (d === 'non_aggravated') return `Prevent ${n} non-agg.`
      if (d === 'aggravated_to_normal') return `${n} agg. → normal`
      if (d === 'heal_aggravated') return `Heal agg. (${n}B)`
      if (d === 'mend_aggravated') return 'Mend agg.'
      if (d === 'mend_damage') return 'Mend damage'
      if (d === 'strike') return `Prevent ${n} (strike)`
      if (d === 'strike_all') return 'Prevent strike'
      if (d === 'strike_non_aggravated') return `Prevent ${n} non-agg.`
      if (d === 'x_plus') return `Prevent X+${n}`
      if (d === 'beyond_first') return 'Prevent >1 dmg'
      if (d === 'beyond_first_non_aggravated') return 'Prevent >1 non-agg.'
      return e.x ? 'Prevent X' : `Prevent ${n}`
    case 'immune':
      return d === 'strike' ? 'Immune: strike' : 'Immune: effects'
    case 'press':
      if (d === 'continue') return 'Press to Continue'
      if (d === 'end') return 'Press to End'
      return 'Press'
    case 'maneuver':
      if (d === 'optional') return 'Optional maneuver'
      if (e.range === 'long') return 'Maneuver → Long'
      if (e.range === 'close') return 'Maneuver → Close'
      return 'Maneuver'
    case 'range':
      return e.range === 'long' ? 'Long range' : 'Close range'
    case 'end_combat':
      return 'End combat'
    case 'enter_combat':
      return e.clan ? `Fight ${formatClanId(e.clan)}` : 'Enter combat'
    case 'unlock':
      if (d === 'burn_blood') return '1 blood → Unlock'
      if (d === 'wake') return 'Wake'
      if (e.when === 'successful') return 'Unlock if successful'
      return on === 'target' ? 'Unlock target' : 'Unlock'
    case 'lock':
      if (d === 'held') return e.x ? 'Lock X held' : `Lock ${n} held`
      if (d === 'toggle') return 'Lock / unlock'
      if (on === 'card') return 'Lock card'
      if (on === 'actor') return 'Lock minion'
      if (on === 'prey') return `Lock ${n} prey`
      if (on === 'host') return 'Lock host'
      return e.clan ? `Lock ${formatClanId(e.clan)}` : 'Lock target'
    case 'fails':
      if (d === 'referendum') return 'Referendum fails'
      if (d === 'end_blocked_action') return 'End blocked action'
      return 'Action fails'
    case 'cancel':
      return d === 'votes' ? 'Cancel votes' : 'Cancel card'
    case 'move':
      if (d === 'leaves_torpor') return 'Leave torpor'
      if (d === 'leaves_incapacitated') return 'Leave incapacitated'
      if (d === 'give') return 'Give to prey'
      if (d === 'from_ash_heap') return 'From ash heap'
      if (d === 'political_from_ash_heap') return 'Political from ash'
      if (d === 'action_card') return 'Action card to hand'
      if (d === 'hand_to_bottom') return n > 0 ? `Bottom ${n} card(s)` : 'Hand → bottom'
      if (d === 'crypt_top') return 'Remove crypt top'
      if (d === 'equip_from_hand') return 'Equip from hand'
      if (d === 'employ_from_hand') return 'Employ from hand'
      if (d === 'equip_stored') return `Equip stored #${n + 1}`
      if (d === 'reorder_library_top') return `Reorder top ${n}`
      if (d === 'store_from_hand') return 'Store from hand'
      if (d === 'store_top') return `Store top ${n}`
      if (d === 'swap_stored') return 'Swap stored'
      if (d === 'between_vampires') return 'Move between vampires'
      if (d === 'return_unlocked') return 'Return unlocked'
      if (d === 'return_to_play') return 'Return to play'
      if (d === 'remove_for_pool') return 'Remove → Pool'
      if (d === 'ash_to_bottom') return 'Ash → bottom'
      if (d === 'ash_to_top') return `Ash → top (${n})`
      if (d === 'ash_at_random') return `Remove ${n} ash`
      if (d === 'load_gun') return 'Load gun'
      if (d === 'uncontrolled_to_ready') return 'Uncontrolled → ready'
      if (d === 'ally_from_ash') return 'Ally from ash'
      if (d === 'ghoul_from_library') return 'Ghoul from library'
      if (d === 'represent_uncontrolled') return 'Represent uncontrolled'
      if (d === 'card_to_vampire') return 'Move card'
      if (d === 'equipment') return 'Move equipment'
      if (d === 'hire') return 'Hire X'
      if (e.to === 'library' && on === 'host') return 'Shuffle into library'
      if (e.to === 'in_play' && on === 'target') return 'Attach to target'
      if (e.to === 'removed') return d === 'remove' ? 'Remove from game' : 'Banish'
      if (e.card != null) return `Fetch ${cardDisplayName(e.card)}`
      return 'Move'
    case 'votes': {
      if (d === 'cast') return e.favor ? 'Cast chosen For' : 'Cast chosen Against'
      if (d === 'change') return e.favor ? 'Change chosen For' : 'Change chosen Against'
      if (d === 'non_camarilla') return `Non-Camarilla -${a} vote`
      if (d === 'per_counter') return '+1 vote / counter'
      if (d === 'abstain') return 'Abstain'
      if (d === 'grant') return 'Grant votes'
      const side = e.favor == null ? '' : e.favor ? ' For' : ' Against'
      if (d === 'per_ready_clan') return `Votes / clan${side}`
      if (e.x) return `+${n > 1 ? n : ''}X votes${side}`
      return `+${plural(n, 'vote', 'votes')}${side}`
    }
    case 'referendum':
      return 'Call referendum'
    case 'hunt':
      return 'Hunt'
    case 'hand_size':
      return d === 'others_smaller' ? `Others -${a} hand size` : `+${n} hand size`
    case 'search':
      if (d === 'library_top') return `Look at top ${n}`
      if (d === 'library_top_per_gehenna') return 'Look at library top'
      if (d === 'peek_hand') return 'Look at hand'
      if (d === 'peek_uncontrolled') return 'Look at uncontrolled'
      if (d === 'library') return 'Search library'
      if (d === 'discipline_master') return 'Search Discipline'
      if (d === 'employ') return 'Search to employ'
      if (d === 'reveal_top') return 'Reveal top'
      return 'Search equipment'
    case 'discard':
      if (d === 'at_random') return n > 0 ? `Discard ${n} random` : 'Discard random'
      if (d === 'replace_from_ash') return 'Replace from ash'
      if (e.x) return 'Discard X'
      return `Discard ${plural(Math.max(a, 1), 'card', 'cards')}`
    case 'draw':
      if (d === 'then_bottom') return n > 0 ? `Draw ${n}, bottom ${n}` : 'Draw, then bottom'
      if (d === 'then_away') return 'Draw & set aside'
      if (d === 'crypt_then_remove') return 'Crypt draw & remove'
      if (d === 'crypt_black_hand') return 'Crypt draw'
      return n > 0 ? `Draw ${n}` : 'Draw'
    case 'bleed':
      if (d === 'redirect') return 'Redirect bleed'
      if (d === 'toll') return 'Bleed toll'
      if (e.x) return n < 0 ? '-X bleed' : '+X bleed'
      return n < 0 ? `-${a} bleed` : `+${n} bleed`
    case 'counters':
      if (d === 'bank') return `Bank ${n} pool`
      if (d === 'from_pool') return on === 'uncontrolled' ? `${n} Pool → Uncontrolled` : `${n} Pool → Counter`
      if (d === 'from_prey_pool') return `${n} Prey pool → Counter`
      if (d === 'remove_all') return 'Remove counters'
      if (d === 'conviction') return '+1 conviction'
      if (d === 'taint') return 'Taint target'
      if (d === 'seduction' && n < 0) return 'Burn seduction counter'
      if (d === 'counter' && on === 'target') return 'Counter on target'
      if (e.x) return e.cost ? 'X counters' : 'Burn X counters'
      if (on === 'target') return '+1 counter on target'
      if (on === 'uncontrolled') return 'Counters → Uncontrolled'
      return n < 0 ? `Burn ${plural(a, 'counter', 'counters')}` : `+${plural(n, 'counter', 'counters')}`
    case 'corruption':
      return `+${n || 1} corruption`
    case 'keep':
      return targetName ? `Keep ${targetName}` : 'Keep'
    case 'role':
      if (e.role === 'does_not_unlock') return 'Does not unlock'
      if (e.role === 'unblockable_non_bleed') return 'Unblockable (non-bleed)'
      if (e.role === 'anarch') return 'Becomes Anarch'
      if (e.role === 'camarilla') return 'Becomes Camarilla'
      if (e.role === 'expelled') return 'Expelled'
      if (d === 'title') return 'Gain title'
      if (d?.startsWith('title_')) return `Gain ${capitalizeFirst(d.slice(6).replace(/_/g, ' '))}`
      if (d === 'clan') return e.clan ? `Become ${formatClanId(e.clan)}` : 'Change clan'
      if (d === 'sect') return 'Change sect'
      if (d === 'gain_edge') return 'Gain Edge'
      if (d === 'marked') return 'Mark target'
      if (d === 'chosen_for_card') return 'Choose target'
      if (d === 'action_target') return 'Action target'
      if (d === 'superior_discipline') return 'Gain superior Disc.'
      if (d === 'represents') return 'Represents'
      if (d === 'new_archbishop') return 'Becomes Archbishop'
      if (d === 'prince_loses_title') return 'Loses title'
      return null
    case 'cost':
      return d === 'blood' ? `-${a} blood cost` : `-${a} cost`
    case 'end_phase':
      return d ? `End ${d} phase` : 'End phase'
    case 'block':
      if (d === 'resigned') return 'Resign block'
      if (d === 'declines') return 'Decline block'
      if (d === 'rider') return 'Block rider'
      return 'Keep block'
    default:
      return null
  }
}

function classifyBloodPoolExchange(
  effects: readonly Effect[] | undefined,
): { label: string; tone: PillTone } | null {
  if (!effects || effects.length === 0) return null
  for (const e of effects) {
    if (e.kind === 'blood' && e.detail === 'to_pool') {
      const a = Math.abs(e.n ?? 1)
      return { label: a > 1 ? `${a} Blood → Pool` : 'Blood → Pool', tone: 'to-pool' }
    }
    if (e.kind === 'blood' && e.detail === 'from_pool') {
      const a = Math.abs(e.n ?? 1)
      return { label: a > 1 ? `${a} Pool → Blood` : 'Pool → Blood', tone: 'to-blood' }
    }
  }
  const bloodLoss = effects.find((e) => e.kind === 'blood' && (e.n ?? 0) < 0)
  const poolGain = effects.find((e) => e.kind === 'pool' && (e.n ?? 0) > 0)
  if (bloodLoss && poolGain && effects.length === 2) {
    const a = Math.abs(bloodLoss.n ?? 1)
    return { label: a > 1 ? `${a} Blood → Pool` : 'Blood → Pool', tone: 'to-pool' }
  }
  const poolLoss = effects.find((e) => e.kind === 'pool' && (e.n ?? 0) < 0)
  const bloodGain = effects.find((e) => e.kind === 'blood' && (e.n ?? 0) > 0)
  if (poolLoss && bloodGain && effects.length === 2) {
    const a = Math.abs(poolLoss.n ?? 1)
    return { label: a > 1 ? `${a} Pool → Blood` : 'Pool → Blood', tone: 'to-blood' }
  }
  return null
}

function formatEffectsSummary(
  effects: readonly Effect[] | undefined,
  view: TableView | null,
): string | null {
  if (!effects || effects.length === 0) return null
  const costs: string[] = []
  const main: string[] = []
  for (const e of effects) {
    const part = formatEffectPart(e, view)
    if (!part) continue
    if (e.cost) {
      if (!costs.some((c) => c.toLowerCase() === part.toLowerCase())) costs.push(part)
    } else if (!main.some((m) => m.toLowerCase() === part.toLowerCase())) {
      main.push(part)
    }
  }
  if (costs.length > 0 && main.length > 0) {
    return `${costs.join(', ')} → ${main.join(', ')}`
  }
  if (main.length > 0) return main.join(', ')
  if (costs.length > 0) return costs.join(', ')
  return null
}

export type CombatPressState = 'none' | 'continue' | 'canceled'

export interface CompactOptionContext {
  decision?: Decision | null
  combatPressState?: CombatPressState
  includeCardName?: boolean
  preferApart?: boolean
}

export function formatCompactOption(
  opt: OptionView,
  view: TableView | null,
  ctx: CompactOptionContext = {},
): { label: string; tone: PillTone } {
  const decision = ctx.decision ?? null
  const combatPressState = ctx.combatPressState ?? 'none'
  const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null
  const minionName = opt.minion != null ? findCardByCopy(view, opt.minion)?.name ?? null : null
  const targetName =
    opt.target?.kind === 'seat'
      ? `Seat ${seatLetter(opt.target.seat)}`
      : opt.target?.kind === 'card'
        ? findCardByCopy(view, opt.target.copy)?.name ?? `#${opt.target.copy}`
        : null

  if (opt.kind === 'hand_strike') {
    const strikeDmg = opt.effects?.find((e) => e.strike?.n != null)?.strike?.n
    return { label: strikeDmg != null ? `Hand Strike (${strikeDmg})` : 'Hand Strike', tone: 'to-pool' }
  }
  if (opt.kind === 'strike_combat_ends') return { label: 'Combat Ends', tone: 'to-blood' }
  if (opt.kind === 'committed_strike') return { label: 'Committed Strike', tone: 'to-pool' }
  if (opt.kind === 'burn_weapon_strike') {
    return { label: cardName ? `Burn ${cardName}` : 'Burn weapon strike', tone: 'to-pool' }
  }
  if (opt.kind === 'round_strike') {
    const strikeEff = opt.effects?.find((e) => e.strike)?.strike
    const label = strikeEff
      ? formatStrikeShort(strikeEff)
      : cardName
        ? `Strike (${cardName})`
        : 'Round Strike'
    return { label, tone: 'to-pool' }
  }
  if (opt.kind === 'use_maneuver') {
    const range = opt.effects?.find((e) => e.range)?.range
    if (range === 'long') return { label: 'Maneuver → Long', tone: 'to-blood' }
    if (range === 'close') return { label: 'Maneuver → Close', tone: 'to-blood' }
    return { label: 'Maneuver', tone: 'to-blood' }
  }
  if (opt.kind === 'use_press') {
    return {
      label: combatPressState === 'continue' ? 'Press to End' : 'Press to Continue',
      tone: combatPressState === 'continue' ? 'to-pool' : 'to-blood',
    }
  }
  if (opt.kind === 'use_prevent') {
    const n = opt.amount ?? opt.effects?.find((e) => e.n != null)?.n ?? 1
    return { label: `Prevent ${n}`, tone: 'to-blood' }
  }
  if (opt.kind === 'pay_block_toll') return { label: 'Pay block toll', tone: 'to-pool' }
  if (opt.kind === 'pay_to_cancel') {
    const poolCost = opt.effects?.find((e) => e.cost && e.kind === 'pool')?.n
    const label = poolCost != null ? `Pay ${Math.abs(poolCost)} pool` : 'Pay to cancel'
    return { label, tone: 'to-pool' }
  }
  if (opt.kind === 'take_damage_after_resolution') return { label: 'Take damage', tone: 'to-pool' }
  if (opt.kind === 'torpor_after_resolution') return { label: 'Go to torpor', tone: 'to-pool' }
  if (opt.kind === 'continue_action') return { label: 'Continue action', tone: 'to-blood' }
  if (opt.kind === 'gain_strength') {
    const bonus = opt.effects?.find((e) => e.kind === 'strength' && e.n != null)?.n
    const base = bonus != null ? `Gain +${bonus} strength` : 'Gain strength'
    return {
      label: ctx.includeCardName && cardName ? `${base} (${cardName})` : base,
      tone: 'to-blood',
    }
  }
  if (opt.kind === 'diablerise') {
    return {
      label: minionName ? `Diablerize ${minionName}` : 'Diablerize',
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'cancel_combat') return { label: 'Cancel combat', tone: 'to-blood' }
  if (opt.kind === 'end_combat') return { label: 'End combat', tone: 'to-blood' }
  if (opt.kind === 'transfer') return { label: '+1 Blood', tone: 'to-blood' }
  if (opt.kind === 'transfer_back') return { label: '-1 Blood', tone: 'to-pool' }
  if (opt.kind === 'influence_out') return { label: 'Influence Out', tone: 'to-blood' }
  if (opt.kind === 'merge') return { label: 'Merge', tone: 'default' }
  if (opt.kind === 'edge_pool') return { label: '+1 Pool (Edge)', tone: 'to-blood' }
  if (opt.kind === 'draw_crypt') return { label: 'Draw Crypt', tone: 'default' }
  if (opt.kind === 'draw_library') return { label: 'Draw Library', tone: 'default' }
  if (opt.kind === 'skip_turn') return { label: 'Skip turn', tone: 'to-pool' }
  if (opt.kind === 'withdraw_from_game') return { label: 'Withdraw', tone: 'to-pool' }
  if (opt.kind === 'burn_pool') {
    const n =
      decision?.purpose === 'blood_or_pool'
        ? (decision?.about?.m ?? 1)
        : (decision?.about?.n ?? 1)
    return { label: `Burn ${n} pool`, tone: 'to-pool' }
  }
  if (opt.kind === 'burn_blood_from') {
    return {
      label: minionName ? `Burn 1 blood (${minionName})` : 'Burn 1 blood',
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'burn_blood_to_avoid') {
    const costEff = opt.effects?.find((e) => e.kind === 'blood' && e.n != null)
    const n = costEff ? Math.abs(costEff.n!) : (decision?.about?.n ?? 1)
    return { label: `Burn ${n} blood`, tone: 'to-pool' }
  }
  if (opt.kind === 'follow_path') {
    return { label: `Path of ${formatValueId(opt.value)}`, tone: 'default' }
  }
  if (opt.kind === 'meet_as') {
    return { label: `Meet as ${formatValueId(opt.value)}`, tone: 'default' }
  }
  if (opt.kind === 'pay_contest') {
    const what = cardName ?? minionName
    return {
      label: ctx.includeCardName && what ? `Contest: Pay (${what})` : 'Contest: Pay',
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'yield_contest') {
    const what = cardName ?? minionName
    return {
      label: ctx.includeCardName && what ? `Contest: Yield (${what})` : 'Contest: Yield',
      tone: 'default',
    }
  }
  if (opt.favor != null) {
    return formatVoteOption(opt, Boolean(ctx.includeCardName))
  }
  if (opt.kind === 'set_x') {
    return formatSetXOption(opt, decision)
  }
  if (opt.kind === 'pay_rescue') {
    return { label: `Pay ${opt.amount ?? 0} blood`, tone: 'to-pool' }
  }
  if (opt.kind === 'pass') {
    return formatPassOption(opt, view, decision)
  }
  if (opt.kind === 'play') {
    const zoneTag =
      opt.zone && opt.zone.zone !== 'hand'
        ? `${seatLetter(opt.zone.seat)} ${opt.zone.zone === 'ash_heap' ? 'ash' : opt.zone.zone.replace(/_/g, ' ')}`
        : null
    const modeParts: string[] = []
    if (opt.mode?.card_type) modeParts.push(opt.mode.card_type.replace(/_/g, ' '))
    if (opt.mode?.apart && opt.mode.apart.length > 0) {
      const apartSummary = formatEffectsSummary(opt.mode.apart, view)
      if (apartSummary) modeParts.push(apartSummary)
    }
    const actorName =
      opt.actor != null ? findCardByCopy(view, opt.actor)?.name ?? null : null
    const pieces = [
      cardName ?? 'Play card',
      modeParts.length > 0 ? `(${modeParts.join(' · ')})` : null,
      actorName ? `— ${actorName}` : null,
      targetName ? `→ ${targetName}` : null,
      zoneTag ? `[${zoneTag}]` : null,
    ].filter(Boolean)
    return { label: pieces.join(' '), tone: 'default' }
  }
  if (opt.kind === 'take_action' && opt.action) {
    return { label: formatActionKind(opt.action), tone: 'default' }
  }
  if (opt.kind === 'use_ability') {
    const exchange = classifyBloodPoolExchange(opt.effects)
    if (exchange) return exchange
    const sourceEffects =
      ctx.preferApart && opt.apart && opt.apart.length > 0 ? opt.apart : opt.effects
    const summary = formatEffectsSummary(sourceEffects, view)
    const prefix = ctx.includeCardName && cardName ? `${cardName}: ` : ''
    if (summary) {
      return { label: `${prefix}${summary}`, tone: 'default' }
    }
    const abFallback =
      (opt.abilities ?? 1) > 1 || (opt.ability ?? 0) > 0
        ? `Ability ${(opt.ability ?? 0) + 1}`
        : cardName
          ? `Use ${cardName}`
          : 'Use ability'
    return {
      label:
        prefix && !abFallback.startsWith(cardName!) && !abFallback.startsWith(`Use ${cardName!}`)
          ? `${prefix}${abFallback}`
          : abFallback,
      tone: 'default',
    }
  }
  if (opt.kind === 'discard') {
    const swapStored = opt.effects?.find((e) => e.detail === 'swap_with_stored')
    if (swapStored) {
      return {
        label: cardName ? `Swap ${cardName}` : 'Swap with stored',
        tone: 'default',
      }
    }
    const onSrc = opt.effects?.find((e) => e.detail === 'on_source')
    if (onSrc) {
      return {
        label: cardName ? `Put ${cardName} on card` : 'Put on card',
        tone: 'default',
      }
    }
    return {
      label: ctx.includeCardName && cardName ? `Discard ${cardName}` : 'Discard',
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'bottom') {
    const isTop = decision?.purpose === 'bottom' && decision?.about?.detail === 'top'
    return {
      label: isTop
        ? cardName ? `Top: ${cardName}` : 'Put on top'
        : cardName ? `Bottom: ${cardName}` : 'Bottom',
      tone: 'default',
    }
  }
  if (opt.kind === 'choose_discipline') {
    return { label: formatDisciplineName(opt.value) || 'Discipline', tone: 'default' }
  }
  if (opt.kind === 'slot' && opt.value) {
    return { label: formatDisciplineName(opt.value), tone: 'default' }
  }
  if (opt.kind === 'choose_clan' || opt.kind === 'choose_circle') {
    return { label: formatValueId(opt.value), tone: 'default' }
  }
  if (opt.kind === 'choose_seat') {
    return { label: targetName ?? 'Choose seat', tone: 'default' }
  }
  if (opt.kind === 'choose_minion') {
    const roleSummary = formatEffectsSummary(opt.effects, view)
    const label =
      minionName && roleSummary
        ? `${minionName} (${roleSummary})`
        : minionName ?? roleSummary ?? 'Choose minion'
    return { label, tone: 'default' }
  }
  if (opt.kind === 'choose_card' || opt.kind === 'burn_in_play' || opt.kind === 'take_equipment') {
    const verb =
      opt.kind === 'burn_in_play'
        ? 'Burn'
        : opt.kind === 'take_equipment'
          ? 'Take'
          : null
    const name = cardName ?? targetName ?? 'card'
    return { label: verb ? `${verb} ${name}` : name, tone: opt.kind === 'burn_in_play' ? 'to-pool' : 'default' }
  }
  if (opt.kind === 'resolve_rider' || opt.kind === 'resolve_printed') {
    const summary = formatEffectsSummary(opt.effects, view)
    const fromPurpose = formatPurposeActionLabel(decision, view)
    const hasLoss = opt.effects?.some(
      (e) =>
        e.kind === 'burn' ||
        e.kind === 'damage' ||
        ((e.kind === 'pool' || e.kind === 'blood') && (e.n ?? 0) < 0),
    )
    const hasGain = opt.effects?.some(
      (e) => (e.kind === 'pool' || e.kind === 'blood') && (e.n ?? 0) > 0,
    )
    const tone: PillTone = hasLoss ? 'to-pool' : hasGain ? 'to-blood' : 'default'
    const host = opt.card?.copy != null ? findAttachmentHost(view, opt.card.copy) : null
    const subject = cardName
      ? host
        ? `${cardName} (${host.name})`
        : cardName
      : minionName
    const showSubject =
      subject != null &&
      fromPurpose == null &&
      (ctx.includeCardName ||
        decision?.source == null ||
        (opt.card?.id != null && decision.source.id !== opt.card.id))
    const detail = fromPurpose ?? summary
    if (showSubject) {
      return {
        label: detail ? `${subject}: ${detail}` : `Resolve ${subject}`,
        tone,
      }
    }
    if (detail) return { label: detail, tone }
    return {
      label: subject ? `Resolve ${subject}` : 'Resolve',
      tone,
    }
  }
  if (opt.kind === 'declare_block') {
    return { label: minionName ? `Block (${minionName})` : 'Block', tone: 'to-pool' }
  }
  if (opt.kind === 'unlock_infernal') {
    return { label: minionName ? `1 Pool → Unlock ${minionName}` : 'Unlock (1 pool)', tone: 'to-pool' }
  }
  if (opt.kind === 'unlock_for_blood') {
    const bloodEff = opt.effects?.find((e) => e.kind === 'blood')
    const hasExplicitFreeUnlock =
      !bloodEff && Boolean(opt.effects?.some((e) => e.kind === 'unlock'))
    const unlockTarget = minionName ? `Unlock ${minionName}` : 'Unlock'
    if (hasExplicitFreeUnlock) {
      return { label: unlockTarget, tone: 'to-blood' }
    }
    const cost =
      bloodEff?.n != null
        ? Math.abs(bloodEff.n)
        : opt.amount != null
          ? Math.abs(opt.amount)
          : 1
    return {
      label: `Burn ${cost} blood → ${unlockTarget}`,
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'burn_blood_for_intercept') {
    return { label: '1 Blood → +1 Intercept', tone: 'to-pool' }
  }
  if (opt.kind === 'allocate_to' || opt.kind === 'allocate_to_card') {
    return { label: `${targetName ?? 'Target'}: ${opt.amount ?? 0}`, tone: 'default' }
  }
  const effSummary = formatEffectsSummary(opt.effects, view)
  if (effSummary) return { label: effSummary, tone: 'default' }
  return {
    label: cardName ?? minionName ?? targetName ?? capitalizeFirst(opt.kind.replace(/_/g, ' ')),
    tone: 'default',
  }
}

function formatSetXOption(
  opt: OptionView,
  decision: Decision | null,
): { label: string; tone: PillTone } {
  const a = opt.amount ?? 0
  switch (decision?.purpose) {
    case 'rock_paper_scissors': {
      const rps = a === 1 ? 'Rock' : a === 2 ? 'Paper' : 'Scissors'
      return { label: rps, tone: 'default' }
    }
    case 'may_set_next_range':
      return { label: a === 0 ? 'Close range' : 'Long range', tone: 'to-blood' }
    case 'may_prevent_out_of_combat':
      return {
        label: a === 0 ? 'Prevent 0' : `Prevent ${a} (${a} counter)`,
        tone: a > 0 ? 'to-blood' : 'default',
      }
    case 'cut_library':
      return { label: `Cut ${a}`, tone: 'default' }
    case 'buy_title': {
      const title = opt.effects?.find((e) => e.kind === 'role')?.detail
      const label = title ? `${a} pool → ${formatValueId(title)}` : `${a} pool`
      return { label, tone: 'to-pool' }
    }
    case 'move_between':
      return a === 0
        ? { label: '0 blood (equipment/retainers follow)', tone: 'default' }
        : { label: `${a} blood`, tone: 'to-blood' }
    case 'circle_blood':
      return { label: `${a} blood`, tone: 'to-blood' }
    case 'move_blood_up_to':
    case 'blood_to_card_up_to':
      return { label: `${a} blood`, tone: a > 0 ? 'to-blood' : 'default' }
    case 'steal_up_to':
      return { label: `Steal ${a} blood`, tone: 'to-blood' }
    case 'steal_from_slot':
      return a === 0
        ? { label: '0 blood', tone: 'default' }
        : { label: `Steal ${a} blood`, tone: 'to-blood' }
    case 'burn_blood_up_to':
      return { label: `Burn ${a} blood`, tone: 'to-pool' }
    case 'pool_to_vampires':
      return { label: `${a} Pool → Blood`, tone: 'to-blood' }
    case 'draw_up_to':
      return a === 0
        ? { label: 'Draw 0', tone: 'default' }
        : { label: `Draw ${a}`, tone: 'to-blood' }
    case 'take_counters_up_to':
      return a === 0
        ? { label: 'Take 0', tone: 'default' }
        : { label: `Take ${plural(a, 'counter', 'counters')}`, tone: 'to-blood' }
    case 'bid':
    case 'boon_auction':
    case 'time_auction':
      return { label: `Bid ${a} pool`, tone: 'to-pool' }
    case 'favor_auction':
      return { label: `Accept +${a} pool (All For)`, tone: 'to-blood' }
    case 'secret_number':
    case 'guess_number':
      return { label: `${a}`, tone: 'default' }
    case 'named_x':
      return { label: `X = ${a} (${a} blood)`, tone: 'default' }
    case 'action_x':
      return { label: `X = ${a} (${plural(a, 'counter', 'counters')})`, tone: 'default' }
    default:
      break
  }
  const first = opt.effects?.[0]
  if (!first) {
    if (decision?.window === 'referendum_terms' && decision.about?.detail === 'next_oust_pool') {
      return { label: `${a} pool`, tone: 'default' }
    }
    if (decision?.window === 'rider_terms' && decision.about?.n != null) {
      const rest = Math.max(0, decision.about.n - a)
      if (decision.about.detail === 'pool_or_hand_cards') {
        return { label: `${a} hand + ${rest} pool`, tone: 'to-pool' }
      }
      if (decision.about.detail === 'pool_or_ash_cards') {
        return { label: `${a} ash + ${rest} pool`, tone: 'to-pool' }
      }
      if (decision.about.detail === 'pool_or_blood') {
        return { label: `${a} blood + ${rest} pool`, tone: 'to-pool' }
      }
    }
    return { label: `X = ${a}`, tone: 'default' }
  }
  if (first.detail === 'hand_at_random') {
    const pool = Math.abs(opt.effects?.find((e) => e.cost && e.kind === 'pool')?.n ?? 0)
    return { label: `${a} hand + ${pool} pool`, tone: 'to-pool' }
  }
  if (first.detail === 'ash_at_random') {
    const pool = Math.abs(opt.effects?.find((e) => e.cost && e.kind === 'pool')?.n ?? 0)
    return { label: `${a} ash + ${pool} pool`, tone: 'to-pool' }
  }
  if (first.x) {
    const unit =
      first.kind === 'blood' ? 'blood' : first.kind === 'pool' ? 'pool' : 'counters'
    return { label: `X = ${a} (${a} ${unit})`, tone: 'default' }
  }
  switch (first.kind) {
    case 'blood':
      return { label: `${a} blood`, tone: 'default' }
    case 'pool':
      return { label: first.detail === 'from_blood' ? `${a} Blood → Pool` : `${a} pool`, tone: 'default' }
    case 'counters':
      return { label: plural(a, 'counter', 'counters'), tone: 'default' }
    case 'draw':
      return {
        label: first.detail === 'then_bottom' ? `Draw ${a}, bottom ${a}` : `Draw ${a}`,
        tone: 'default',
      }
    case 'move':
      return {
        label: first.detail === 'hand_to_bottom' ? `Bottom ${a}` : `Move ${a}`,
        tone: 'default',
      }
    case 'discard':
      return { label: `Discard ${a}`, tone: 'to-pool' }
    case 'steal':
      return { label: `Steal ${a} pool`, tone: 'to-blood' }
    default:
      return { label: `X = ${a}`, tone: 'default' }
  }
}

function formatPurposePassOption(
  decision: Decision,
  view: TableView | null,
): { label: string; tone: PillTone } | null {
  const p = decision.purpose
  if (!p) return null
  const a = decision.about
  const mName = a?.minion != null ? findCardByCopy(view, a.minion)?.name ?? null : null
  const cardName =
    a?.card?.id != null
      ? cardDisplayName(a.card.id)
      : a?.card?.copy != null
        ? findCardByCopy(view, a.card.copy)?.name ?? null
        : null
  switch (p) {
    case 'anarch_convert':
      return a?.detail === 'chosen' ? null : { label: 'Keep him in play', tone: 'default' }
    case 'pay_or_burn':
      return { label: cardName ? `Let ${cardName} burn` : 'Let it burn', tone: 'to-pool' }
    case 'pool_or_minion_burned':
      return { label: mName ? `Let ${mName} burn` : 'Let it burn', tone: 'to-pool' }
    case 'blood_or_burned':
      return {
        label: cardName ? `Let ${cardName} burn` : mName ? `Let ${mName} burn` : 'Let it burn',
        tone: 'to-pool',
      }
    case 'move_off_burned_bearer':
      return { label: 'Let it burn', tone: 'to-pool' }
    case 'lock_or_discard':
      return { label: mName ? `Lock ${mName}` : 'Lock', tone: 'to-pool' }
    case 'avoid_damage':
      return a?.m != null ? { label: `Take ${a.m} damage`, tone: 'to-pool' } : null
    case 'blood_or_camarilla':
      return { label: 'Become Camarilla', tone: 'default' }
    case 'pool_or_no_transfers':
      return { label: 'Lose next transfers', tone: 'to-pool' }
    case 'named_onto_or_damage':
      return a?.n != null ? { label: `Take ${a.n} damage`, tone: 'to-pool' } : null
    case 'take_chosen':
      return { label: 'Burn it', tone: 'to-pool' }
    case 'clot_fate':
      return { label: 'Go to torpor', tone: 'to-pool' }
    case 'burn_or_fail':
      return { label: 'Action fails', tone: 'to-pool' }
    case 'blood_or_no_strike':
      return { label: 'No strike', tone: 'to-pool' }
    case 'master_from_hand_or_burn':
      return { label: `Burn ${mName ?? 'minion'}`, tone: 'to-pool' }
    case 'minion_of':
      if (a?.detail === 'lock' || a?.detail === 'lock_vampires') {
        return { label: 'Lock no more', tone: 'default' }
      }
      if (a?.detail === 'unlock_anarch') {
        return { label: 'Unlock none', tone: 'default' }
      }
      return { label: 'Choose none', tone: 'default' }
    case 'ashur_picks':
      return a?.detail === 'to_library'
        ? { label: 'No more', tone: 'default' }
        : { label: 'None to your hand', tone: 'default' }
    case 'x_convictions':
      return { label: 'No more', tone: 'default' }
    case 'margin_blood':
      return mName ? { label: `No blood to ${mName}`, tone: 'default' } : null
    case 'diablerie_equipment':
      return { label: 'Take nothing more', tone: 'default' }
    case 'distribute_from':
      return { label: 'Move no more blood', tone: 'default' }
    case 'crypt_search':
    case 'base_search':
    case 'crypt_to_ready':
    case 'library_to_top':
      return { label: 'Find none', tone: 'default' }
    case 'choose_circle':
      return { label: 'Keep own circle', tone: 'default' }
    case 'store_search':
    case 'discipline_search':
    case 'research_search':
      return { label: 'Stop searching', tone: 'default' }
    case 'ally_search':
    case 'retainer_search':
      return { label: 'Find nothing', tone: 'default' }
    case 'redraw':
      return { label: cardName ? `Keep ${cardName}` : 'Keep card', tone: 'default' }
    case 'put_found_on':
      return {
        label: cardName ? `Keep ${cardName} in hand` : 'Keep in hand',
        tone: 'default',
      }
    case 'ash_to_library_bottom':
      return { label: 'Move no more cards', tone: 'default' }
    case 'store_up_to':
      return { label: 'Put no more', tone: 'default' }
    case 'store_own_hand':
      return { label: 'Put none', tone: 'default' }
    case 'burn_from_library_top':
      return { label: 'Burn none', tone: 'default' }
    case 'second_copy_onto':
      return { label: 'Put no second copy', tone: 'default' }
    case 'damage_voter_for_blood':
      return { label: 'Inflict no damage', tone: 'default' }
    case 'represent_picks':
      return { label: 'Put no more in play', tone: 'default' }
    case 'extra_hires':
      return { label: 'Bring no more', tone: 'default' }
    case 'search_onto':
      return { label: 'Take nothing', tone: 'default' }
    case 'exchange_looked':
      return { label: 'Exchange nothing', tone: 'default' }
    case 'cancel_attempt':
      return { label: 'Keep attempt', tone: 'default' }
    case 'steal_for_corruption':
      return { label: "Don't steal", tone: 'default' }
    case 'burn_blood_to_anarch':
      return { label: 'No Anarch', tone: 'default' }
    case 'burn_locations_for_pool':
      return { label: 'Stop burning locations', tone: 'default' }
    case 'swap_equip_from_prey':
      return { label: 'Keep equipment', tone: 'default' }
    case 'gain_victim_discipline':
      return { label: 'Gain no Discipline', tone: 'default' }
    case 'award_trophy':
      return { label: 'Award no trophy', tone: 'default' }
    case 'move_for_blood':
      return { label: "Don't move it", tone: 'default' }
    case 'looked_to_hand':
      return { label: 'Take no more', tone: 'default' }
    case 'masters_from_hand':
      return { label: 'Put no more', tone: 'default' }
    case 'name_own_ash_card':
      return { label: 'Name none', tone: 'default' }
    case 'put_in_play_search':
      return { label: 'Put nothing in play', tone: 'default' }
    case 'ready_titled_left':
      return { label: 'Play no card', tone: 'default' }
    case 'search_equip_for':
      return { label: 'Find no equipment', tone: 'default' }
    case 'uncontrolled_blood':
      return { label: 'Add no blood', tone: 'default' }
    case 'may_bottom_top':
    case 'may_bottom_looked':
      return { label: 'Leave on top', tone: 'default' }
    case 'may_add_counter':
      return { label: 'No counter', tone: 'default' }
    case 'may_store_aim':
    case 'may_recycle_canceled':
      return { label: 'Leave in ash heap', tone: 'default' }
    case 'may_put_on':
      return {
        label: cardName ? `Leave ${cardName} in ash heap` : 'Leave in ash heap',
        tone: 'default',
      }
    case 'may_torture':
      return { label: 'No torture counter', tone: 'default' }
    case 'may_lock_for_blood':
    case 'may_lock_for_discipline_search':
      return { label: 'Leave unlocked', tone: 'default' }
    case 'may_burn_looked_master':
    case 'may_lock_to_discard_looked':
      return { label: 'Leave on library', tone: 'default' }
    case 'may_gain_pool':
    case 'may_gain_pool_for_card':
    case 'pool_for_card':
    case 'lock_for_pool':
      return { label: 'Gain no pool', tone: 'default' }
    case 'may_lock_card_for_block':
      return { label: `Lock ${mName ?? 'blocker'}`, tone: 'to-pool' }
    case 'may_discard_for_block':
      return { label: `Lock ${mName ?? 'blocker'}`, tone: 'to-pool' }
    case 'may_new_combat':
      return { label: 'End combat', tone: 'default' }
    case 'may_cancel_combat':
      return { label: 'Continue combat', tone: 'default' }
    case 'may_join_combat':
      return { label: 'Stay out of combat', tone: 'default' }
    case 'may_ready_chosen':
      return { label: 'Leave uncontrolled', tone: 'default' }
    case 'may_take_title':
      return { label: 'Keep card', tone: 'default' }
    case 'may_cancel_hunting_ground':
      return { label: 'Let it resolve', tone: 'default' }
    case 'may_gain_blood':
      return { label: 'Gain no blood', tone: 'default' }
    case 'may_gain_hand_size':
      return { label: 'Keep hand size', tone: 'default' }
    case 'may_burn_edge_for_pool':
      return { label: 'Keep the Edge', tone: 'default' }
    case 'may_take_edge':
      return { label: 'Leave the Edge', tone: 'default' }
    case 'may_skip_turn':
      return { label: 'Play your turn', tone: 'default' }
    case 'may_burn_instead_of_unlock':
      return { label: 'Unlock as normal', tone: 'default' }
    case 'may_burn_ally_for_location':
      return { label: 'Let location burn', tone: 'to-pool' }
    case 'may_burn_weapon':
      return { label: 'Burn no weapon', tone: 'default' }
    case 'may_discard_to_keep':
      return { label: 'Let them take it', tone: 'to-pool' }
    case 'may_draw_extra':
      return { label: 'Draw no more', tone: 'default' }
    case 'may_join_sect':
      return { label: 'Keep its sect', tone: 'default' }
    case 'may_put_discarded_on_actor':
      return { label: 'Put none on it', tone: 'default' }
    case 'may_prevent_out_of_combat':
      return { label: 'Prevent no damage', tone: 'to-pool' }
    case 'block_would_succeed':
      return { label: 'Let block succeed', tone: 'to-pool' }
    case 'retainer_burns_weapon_or_damage':
      return { label: 'Inflict damage', tone: 'default' }
    case 'burn_replacement':
      return { label: 'Let it burn', tone: 'to-pool' }
    case 'keep_spent_blood':
      return { label: 'Burn blood normally', tone: 'default' }
    case 'remove_clan_vampire_or_burn':
      return { label: 'Burn card', tone: 'to-pool' }
    case 'entry_remove_or_burn':
      return { label: `Burn ${mName ?? 'minion'}`, tone: 'to-pool' }
    case 'entry_remove_for_life':
      return { label: 'Remove no more', tone: 'default' }
    case 'equip_from_hand_on_entry':
      return { label: 'Equip nothing', tone: 'default' }
    case 'torpor_massacre':
      return { label: 'Burn no vampire', tone: 'default' }
    case 'may_burn_blood_to_burn_pool':
    case 'may_burn_blood_to_peek':
    case 'may_prevent_for_blood':
      return { label: 'Burn no blood', tone: 'default' }
    case 'may_move_edge_pool':
      return { label: 'Gain 1 pool', tone: 'to-blood' }
    case 'may_hunt_blood_to_pool':
      return { label: 'Keep blood', tone: 'default' }
    case 'may_unlock':
      return { label: 'Stay locked', tone: 'default' }
    case 'may_move_blood':
      return { label: 'Move no blood', tone: 'default' }
    case 'may_fail_action':
      return { label: 'Let action continue', tone: 'default' }
    case 'may_lock_to_fight':
      return { label: 'Stay out of combat', tone: 'default' }
    case 'may_burn_for_block':
      return { label: 'Lock for block', tone: 'to-pool' }
    case 'may_return_discards':
      return { label: 'Keep in ash heap', tone: 'default' }
    case 'may_take_aggravated_as_normal':
      return { label: 'Take all aggravated', tone: 'to-pool' }
    case 'may_mill_copy':
      return { label: "Don't search", tone: 'default' }
    case 'make_anarch':
      return { label: 'No Anarch', tone: 'default' }
    case 'return_before_burn':
      return { label: 'Burn first (spared)', tone: 'default' }
    case 'drain_before_steals':
      return { label: 'Steals first', tone: 'default' }
    case 'combat_stand_in':
      return { label: `${mName ?? 'Minion'} fights`, tone: 'default' }
    case 'move_clot':
      return { label: 'Keep counter', tone: 'default' }
    case 'reduction_at_resolution':
      return { label: 'Let card fizzle', tone: 'to-pool' }
    case 'move_between':
    case 'circle_blood':
      return { label: 'Move nothing more', tone: 'default' }
    case 'pool_to_vampires':
      return { label: 'Move no more pool', tone: 'default' }
    case 'bid':
    case 'boon_auction':
    case 'time_auction':
      return { label: 'Bid no more', tone: 'default' }
    case 'favor_auction':
      return { label: 'Decline', tone: 'default' }
    case 'coerced_side':
      return { label: 'Abstain', tone: 'default' }
    case 'cut_library':
      return { label: 'Do not cut', tone: 'default' }
    case 'buy_title':
      return { label: 'Buy no title', tone: 'default' }
    case 'may_set_next_range':
      return { label: 'Leave range', tone: 'default' }
    case 'library_to_hand':
      return a?.detail === 'may_search'
        ? { label: "Don't search", tone: 'default' }
        : { label: 'Find none', tone: 'default' }
    default:
      return null
  }
}

export function formatPassOption(
  opt: OptionView,
  view: TableView | null,
  decision: Decision | null,
): { label: string; tone: PillTone } {
  const endPhase = opt.effects?.find((e) => e.kind === 'end_phase')
  if (endPhase) {
    if (endPhase.detail === 'discard') {
      const isOpponent =
        view != null && view.viewer != null && view.active !== view.viewer
      return { label: isOpponent ? 'Pass' : 'End Turn', tone: 'default' }
    }
    return { label: `End ${endPhase.detail ?? ''}`.trim(), tone: 'default' }
  }
  const blockEff = opt.effects?.find((e) => e.kind === 'block')
  if (blockEff) {
    if (blockEff.detail === 'resigned') return { label: 'Resign block', tone: 'to-pool' }
    if (blockEff.detail === 'declines') {
      return view?.action?.blocker != null
        ? { label: 'Pass', tone: 'default' }
        : { label: 'Decline block', tone: 'default' }
    }
    return { label: 'Keep block', tone: 'to-blood' }
  }
  const burnEff = opt.effects?.find((e) => e.kind === 'burn')
  if (burnEff) {
    const what =
      burnEff.card != null
        ? cardDisplayName(burnEff.card)
        : burnEff.copy != null
          ? findCardByCopy(view, burnEff.copy)?.name ?? 'card'
          : 'it'
    return { label: `Burn ${what}`, tone: 'to-pool' }
  }
  const lockEff = opt.effects?.find((e) => e.kind === 'lock')
  if (lockEff) {
    const what = lockEff.copy != null ? findCardByCopy(view, lockEff.copy)?.name : null
    return { label: what ? `Lock ${what}` : 'Lock', tone: 'to-pool' }
  }
  const dmgEff = opt.effects?.find((e) => e.kind === 'damage')
  if (dmgEff && dmgEff.n != null) {
    return { label: `Take ${dmgEff.n} damage`, tone: 'to-pool' }
  }
  const poolEff = opt.effects?.find((e) => e.kind === 'pool' && (e.n ?? 0) > 0)
  if (poolEff) {
    return { label: `Gain ${poolEff.n} pool`, tone: 'to-blood' }
  }
  if (opt.effects?.some((e) => e.kind === 'transfers' && e.detail === 'none_next_influence')) {
    return { label: 'Lose next transfers', tone: 'to-pool' }
  }
  if (opt.effects?.some((e) => e.kind === 'role' && e.role === 'camarilla')) {
    return { label: 'Become Camarilla', tone: 'default' }
  }
  if (decision?.window === 'torpor_block') {
    return { label: 'Leave in torpor', tone: 'default' }
  }
  if (
    decision?.window === 'play_terms' &&
    (decision.about?.detail === 'cost_counters' ||
      decision.about?.detail === 'cost_reductions')
  ) {
    return { label: 'No reduction', tone: 'default' }
  }
  if (decision?.window === 'rider_terms' && decision.about?.detail === 'pool_or_burn') {
    const src = decision.source?.id != null ? cardDisplayName(decision.source.id) : 'card'
    return { label: `Burn ${src}`, tone: 'to-pool' }
  }
  if (decision) {
    const byPurpose = formatPurposePassOption(decision, view)
    if (byPurpose) return byPurpose
    if (
      (decision.window === 'referendum_polling' || decision.window === 'blood_hunt_polling') &&
      decision.votes &&
      (decision.votes.favor > 0 ||
        decision.votes.against > 0 ||
        (decision.votes.ballots_favor ?? 0) > 0 ||
        (decision.votes.ballots_against ?? 0) > 0)
    ) {
      return { label: 'Abstain', tone: 'default' }
    }
    if (
      decision.window === 'discard_phase' &&
      decision.options.some((o) => o.kind === 'discard')
    ) {
      return { label: 'End Turn', tone: 'default' }
    }
  }
  return { label: 'Pass', tone: 'default' }
}

function formatPurposeActionLabel(
  decision: Decision | null,
  view: TableView | null,
): string | null {
  if (!decision?.purpose) return null
  const a = decision.about
  const n = a?.n
  switch (decision.purpose) {
    case 'may_gain_pool':
    case 'may_gain_pool_for_card':
    case 'pool_for_card':
    case 'lock_for_pool':
      return n != null ? `Gain ${n} pool` : 'Gain pool'
    case 'may_gain_blood':
      return n != null ? `Gain ${n} blood` : 'Gain blood'
    case 'may_burn_edge_for_pool':
      return n != null ? `Burn Edge → +${n} pool` : 'Burn Edge → Pool'
    case 'may_unlock':
      return 'Unlock'
    case 'may_fail_action':
      return 'Action fails'
    case 'may_lock_to_fight':
      return 'Lock & enter combat'
    case 'may_burn_for_block':
      return 'Burn 1 blood (no lock)'
    case 'may_prevent_for_blood':
      return n != null ? `Burn ${n} blood to prevent` : 'Prevent damage'
    case 'may_take_aggravated_as_normal':
      return 'Treat 1 agg. as normal'
    case 'may_move_blood':
      return n != null ? `Move ${n} blood` : 'Move blood'
    case 'may_hunt_blood_to_pool':
      return '1 Blood → Pool'
    case 'may_move_edge_pool':
      return 'Edge pool → Blood'
    case 'may_add_counter':
      return '+1 counter'
    case 'may_lock_for_blood':
      return 'Lock → +1 blood'
    case 'may_burn_blood_to_peek':
      return '1 Blood → Look at hand'
    case 'may_burn_blood_to_burn_pool':
      return a?.m != null && n != null ? `${a.m} Blood → Burn ${n} pool` : 'Burn blood → pool'
    case 'may_gain_hand_size':
      return n != null ? `+${n} hand size` : '+Hand size'
    case 'lock_or_pay': {
      const c = a?.card?.id != null ? cardDisplayName(a.card.id) : 'card'
      return `Lock ${c}`
    }
    case 'may_burn_looked_master':
      return n != null ? `Burn ${n} blood → Burn master` : 'Burn master'
    case 'may_lock_to_discard_looked':
      return 'Lock → Discard'
    case 'may_lock_card_for_block':
      return 'Lock card instead'
    case 'may_return_discards':
      return 'Shuffle to library'
    case 'may_bottom_top':
      return 'Move to bottom'
    case 'may_bottom_looked':
      return n != null ? `Burn ${n} blood → Bottom` : 'Move to bottom'
    case 'may_store_aim': {
      const c = a?.card?.id != null ? cardDisplayName(a.card.id) : 'aim card'
      return `Store ${c}`
    }
    case 'may_torture':
      return 'Lock → Torture counter'
    case 'may_new_combat':
      return 'Burn → New combat'
    case 'may_ready_chosen':
      return 'Move to ready region'
    case 'may_take_title':
      return 'Burn → Take title'
    case 'may_cancel_hunting_ground':
      return 'Cancel hunting ground'
    case 'may_recycle_canceled':
      return 'Shuffle into library'
    case 'may_mill_copy':
      return 'Mill another copy'
    case 'make_anarch': {
      const mName = findCardByCopy(view, a?.minion)?.name
      return mName ? `Make ${mName} Anarch` : 'Make Anarch'
    }
    case 'return_before_burn':
      return 'Return first (burns)'
    case 'drain_before_steals':
      return 'Drain first'
    case 'take_chosen': {
      const mName = findCardByCopy(view, a?.minion)?.name
      return mName ? `${mName} takes it` : 'Take card'
    }
    case 'move_clot':
      return 'Move clot counter'
    case 'library_to_hand':
      return 'Search library'
    case 'reduction_at_resolution':
      return '-1 blood cost'
    case 'combat_stand_in':
      return 'Lock to fight instead'
    default: {
      const mName = findCardByCopy(view, a?.minion)?.name
      return mName ? `Resolve (${mName})` : null
    }
  }
}

export interface PrisciTally {
  ballotsFor: number
  ballotsAgainst: number
  leader: 'for' | 'against' | 'tied'
  blockLabel: string
}

export function formatPrisciTally(
  ref: ReferendumView | null | undefined,
): PrisciTally | null {
  if (!ref) return null
  const ballotsFor = ref.ballots_for ?? 0
  const ballotsAgainst = ref.ballots_against ?? 0
  if (ballotsFor === 0 && ballotsAgainst === 0) return null
  if (ballotsFor > ballotsAgainst) {
    return { ballotsFor, ballotsAgainst, leader: 'for', blockLabel: '+3 FOR' }
  }
  if (ballotsAgainst > ballotsFor) {
    return {
      ballotsFor,
      ballotsAgainst,
      leader: 'against',
      blockLabel: '+3 AGAINST',
    }
  }
  return { ballotsFor, ballotsAgainst, leader: 'tied', blockLabel: 'tied (+0)' }
}

export interface VoteAllButtons {
  canFavor: boolean
  canAgainst: boolean
  favorLabel: string
  againstLabel: string
}

function formatVoteTotalsCount(votes: number, ballots: number): string {
  if (ballots <= 0) return String(votes)
  const bText = `${ballots} Priscus`
  return votes > 0 ? `${votes} + ${bText}` : bText
}

export function formatVoteAllButtons(votes: VoteTotals): VoteAllButtons {
  const bf = votes.ballots_favor ?? 0
  const ba = votes.ballots_against ?? 0
  return {
    canFavor: votes.favor > 0 || bf > 0,
    canAgainst: votes.against > 0 || ba > 0,
    favorLabel: `Vote All For (${formatVoteTotalsCount(votes.favor, bf)})`,
    againstLabel: `Against (${formatVoteTotalsCount(votes.against, ba)})`,
  }
}

export function formatVoteAmounts(opt: OptionView): string | null {
  const voteEff = opt.effects?.find(
    (e) => e.kind === 'votes' && e.detail !== 'prisci_ballot',
  )
  const ballotEff = opt.effects?.find(
    (e) => e.kind === 'votes' && e.detail === 'prisci_ballot',
  )
  const votes = voteEff?.n ?? null
  const ballots = ballotEff?.n ?? 0
  const parts: string[] = []
  if (votes != null && votes > 0) {
    parts.push(plural(votes, 'vote', 'votes'))
  }
  if (ballots > 0) {
    parts.push(plural(ballots, 'Priscus ballot', 'Priscus ballots'))
  }
  if (parts.length > 0) return parts.join(' + ')
  if (votes === 0) return '0 votes'
  return null
}

function formatVoteOption(
  opt: OptionView,
  includeCardName: boolean,
): { label: string; tone: PillTone } {
  const side = opt.favor ? 'For' : 'Against'
  const tone: PillTone = opt.favor ? 'to-blood' : 'to-pool'
  const detail = formatVoteAmounts(opt)
  const suffix = detail ? ` (${detail})` : ''
  if (opt.kind === 'cast_edge') {
    return { label: `Burn Edge: ${side}${suffix}`, tone }
  }
  if (opt.kind === 'cast_granted_votes') {
    return { label: `Granted: ${side}${suffix}`, tone }
  }
  if (opt.kind === 'cast_card_vote') {
    const burnsPool = opt.effects?.some(
      (e) => e.kind === 'pool' && (e.n ?? 0) < 0,
    )
    return {
      label: burnsPool
        ? `1 Pool → ${side}${suffix}`
        : `Card vote: ${side}${suffix}`,
      tone,
    }
  }
  if (opt.kind === 'burn_for_vote') {
    const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null
    const base =
      cardName && includeCardName ? `Burn ${cardName}: ${side}` : `Burn: ${side}`
    return { label: `${base}${suffix}`, tone }
  }
  return { label: `${side}${suffix}`, tone }
}

function formatModePill(
  mode: Mode | null | undefined,
  opt: OptionView,
  view: TableView | null,
  includeCardName: boolean,
  hasDisciplineMode: boolean,
): { label: string; tone: PillTone } {
  const cardName = opt.card?.id != null ? cardDisplayName(opt.card.id) : null
  const cardPrefix = includeCardName && cardName ? `${cardName}: ` : ''

  if (opt.kind === 'take_action' && opt.action) {
    return {
      label: `${cardPrefix}${formatActionKind(opt.action)}`,
      tone: 'default',
    }
  }
  if (opt.kind === 'use_ability') {
    return formatCompactOption(opt, view, {
      includeCardName,
      preferApart: (opt.abilities ?? 1) > 1,
    })
  }
  if (opt.favor != null) {
    return formatVoteOption(opt, includeCardName)
  }
  if (
    opt.kind === 'hand_strike' ||
    opt.kind === 'strike_combat_ends' ||
    opt.kind === 'use_maneuver' ||
    opt.kind === 'use_press' ||
    opt.kind === 'use_prevent' ||
    opt.kind === 'round_strike'
  ) {
    return formatCompactOption(opt, view)
  }
  if (opt.kind === 'transfer') return { label: '+1 Blood', tone: 'to-blood' }
  if (opt.kind === 'transfer_back') return { label: '-1 Blood', tone: 'to-pool' }
  if (opt.kind === 'influence_out') {
    return { label: 'Influence Out', tone: 'to-blood' }
  }
  if (opt.kind === 'merge') return { label: 'Merge', tone: 'default' }
  if (opt.kind === 'discard' && !includeCardName) {
    return { label: 'Discard', tone: 'to-pool' }
  }
  if (!mode) {
    return formatCompactOption(opt, view, { includeCardName })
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
    const apartSummary = formatEffectsSummary(mode.apart, view)
    if (apartSummary) parts.push(apartSummary)
  }
  return { label: `${cardPrefix}${parts.join(' · ')}`, tone: 'default' }
}

export function describeOption(
  opt: OptionView,
  view: TableView | null,
  decision: Decision | null = null,
): string {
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
      return formatPassOption(opt, view, decision).label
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
    case 'use_ability': {
      const compact = formatCompactOption(opt, view, { includeCardName: true })
      return targetLabel ? `${compact.label} → ${targetLabel}` : compact.label
    }
    case 'transfer':
      return `Transfer +1 blood (slot ${(opt.slot?.slot ?? 0) + 1})`
    case 'transfer_back':
      return `Transfer -1 blood (slot ${(opt.slot?.slot ?? 0) + 1})`
    case 'influence_out':
      return `Influence out (slot ${(opt.slot?.slot ?? 0) + 1})`
    case 'draw_crypt':
      return 'Draw Crypt (+1 pool)'
    case 'hand_strike':
      return `Hand strike (${actor?.name ?? 'minion'})`
    case 'strike_combat_ends':
      return 'Strike: Combat Ends'
    case 'use_maneuver':
      return formatCompactOption(opt, view).label
    case 'use_press':
      return `Press (${actor?.name ?? ''})`
    case 'use_prevent':
      return 'Prevent damage'
    case 'cast_votes': {
      const detail = formatVoteAmounts(opt)
      return `${minion?.name ?? 'Minion'}: ${opt.favor ? 'FOR' : 'AGAINST'}${detail ? ` (${detail})` : ''}`
    }
    case 'cast_edge': {
      const detail = formatVoteAmounts(opt)
      return `Edge: ${opt.favor ? 'FOR' : 'AGAINST'}${detail ? ` (${detail})` : ''}`
    }
    case 'cast_card_vote': {
      const detail = formatVoteAmounts(opt)
      const burnsPool = opt.effects?.some((e) => e.kind === 'pool' && (e.n ?? 0) < 0)
      const prefix = burnsPool ? '1 Pool' : 'Card vote'
      return `${prefix}: ${opt.favor ? 'FOR' : 'AGAINST'}${detail ? ` (${detail})` : ''}`
    }
    case 'cast_granted_votes': {
      const detail = formatVoteAmounts(opt)
      return `Granted: ${opt.favor ? 'FOR' : 'AGAINST'}${detail ? ` (${detail})` : ''}`
    }
    case 'burn_for_vote': {
      const detail = formatVoteAmounts(opt)
      return `Burn ${cardName ?? 'card'}: ${opt.favor ? 'FOR' : 'AGAINST'}${detail ? ` (${detail})` : ''}`
    }
    case 'edge_pool':
      return 'Burn Edge for +1 pool'
    case 'set_x':
      return formatSetXOption(opt, decision).label
    case 'pay_rescue':
      return `Pay ${opt.amount ?? 0} blood`
    case 'choose_seat':
      return targetLabel ?? 'Choose seat'
    case 'choose_minion':
      return minion?.name ?? 'Choose minion'
    case 'choose_clan':
    case 'choose_circle':
      return formatValueId(opt.value) || opt.kind.replace(/_/g, ' ')
    case 'choose_discipline':
      return formatDisciplineName(opt.value) || 'Choose discipline'
    case 'slot':
      return opt.value ? formatDisciplineName(opt.value) : (cardName ?? 'Choose slot')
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
      return formatCompactOption(opt, view, { decision, includeCardName: true }).label
  }
}

function buildModePills(
  options: OptionView[],
  view: TableView | null,
  stage: StagedFilter,
): ModePill[] {
  const stagedOnHandCard = stage.cardId != null
  const distinctCardIds = new Set(options.map((o) => o.card?.id ?? null))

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
    const fmt = formatModePill(
      first.mode,
      first,
      view,
      includeCardName,
      hasDisciplineMode,
    )
    pills.push({
      key,
      label: fmt.label,
      tone: fmt.tone,
      disciplines: optionDisciplineIcons(first),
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
  const meaningfulHandIds = new Set<number>()
  const usableCopies = new Set<number>()
  const meaningfulCopies = new Set<number>()
  const lowImpactHandIds = new Set<number>()
  const lowImpactCopies = new Set<number>()
  const blockCopies = new Set<number>()
  const renderedCopies = collectRenderedCopies(view)
  const readyCopies = collectReadyMinionCopies(view)
  const attachmentHosts = collectAttachmentHosts(view)
  const usableSlots = new Set<string>()
  const usableSeats = new Set<number>()
  const candidateHandIds = new Set<number>()
  const candidateCopies = new Set<number>()
  const candidateSeats = new Set<number>()
  const candidateSlots = new Set<string>()

  if (!decision) {
    return {
      usableHandIds,
      lowImpactHandIds,
      usableCopies,
      lowImpactCopies,
      blockCopies,
      renderedCopies,
      readyCopies,
      attachmentHosts,
      usableSlots,
      usableSeats,
      candidateHandIds,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedPlayCardId: null,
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

  const isNonHandPlayWindow =
    nonPass.length > 0 && nonPass.every((o) => isNonHandPlayOption(o))

  const isSearchWindow =
    decision.window === 'library_search' ||
    (nonPass.length > 0 && nonPass.every((o) => SEARCH_OPTION_KINDS.has(o.kind)))

  const searchCandidates: SearchCandidate[] = isNonHandPlayWindow
    ? (() => {
        const grouped = new Map<string, OptionView[]>()
        for (const opt of nonPass) {
          const z = opt.zone!
          const key = `${opt.card?.id ?? opt.index}:${z.seat}:${z.zone}`
          const list = grouped.get(key) ?? []
          list.push(opt)
          grouped.set(key, list)
        }
        const out: SearchCandidate[] = []
        for (const group of grouped.values()) {
          const first = group[0]!
          const z = first.zone!
          const cardId = first.card?.id ?? null
          out.push({
            option: first,
            cardId,
            copy: first.card?.copy ?? null,
            zone: z,
            zoneLabel: `${seatLetter(z.seat)} ${z.zone.replace(/_/g, ' ')}`,
            label: cardId != null ? cardDisplayName(cardId) : describeOption(first, view, decision),
            count: 1,
            modePills: buildModePills(group, view, {
              ...(cardId != null ? { cardId } : {}),
              zone: z,
            }),
          })
        }
        return out
      })()
    : isSearchWindow
      ? nonPass.map((opt) => ({
          option: opt,
          cardId: opt.card?.id ?? null,
          copy: opt.card?.copy ?? null,
          zone: opt.zone ?? null,
          zoneLabel: opt.zone
            ? `${seatLetter(opt.zone.seat)} ${opt.zone.zone.replace(/_/g, ' ')}`
            : decision.window.replace(/_/g, ' '),
          label: describeOption(opt, view),
          count: Math.max(1, opt.count ?? 1),
        }))
      : []

  const hasStage =
    stage.cardId != null ||
    stage.cardCopy != null ||
    stage.actorCopy != null ||
    stage.minionCopy != null ||
    stage.slot != null ||
    stage.zone != null ||
    stage.modeKey != null ||
    stage.target != null

  const hasView = view !== null
  const globalOptions: OptionView[] = []

  for (const opt of nonPass) {
    const isMeaningful = !opt.low_impact
    if (isNonHandPlayOption(opt)) {
      if (!isNonHandPlayWindow) {
        globalOptions.push(opt)
      }
      continue
    }
    let boundToTable = false
    if (isHandCardOption(opt) && opt.card?.id != null) {
      usableHandIds.add(opt.card.id)
      if (isMeaningful) meaningfulHandIds.add(opt.card.id)
      boundToTable = true
    }
    const boardCopy = isBoardCardOption(opt)
    if (boardCopy != null && (!hasView || renderedCopies.has(boardCopy))) {
      usableCopies.add(boardCopy)
      if (isMeaningful) meaningfulCopies.add(boardCopy)
      boundToTable = true
    }
    const actor = optionActorCopy(opt)
    const ownedByOtherBoard =
      boardCopy != null &&
      boardCopy !== actor &&
      (!hasView || renderedCopies.has(boardCopy))
    if (
      actor != null &&
      (!isHandCardOption(opt) || !hasView || readyCopies.has(actor)) &&
      !ownedByOtherBoard &&
      (!hasView || renderedCopies.has(actor))
    ) {
      usableCopies.add(actor)
      if (isMeaningful) meaningfulCopies.add(actor)
      boundToTable = true
    }
    if (
      opt.minion != null &&
      !ownedByOtherBoard &&
      (!hasView || renderedCopies.has(opt.minion))
    ) {
      usableCopies.add(opt.minion)
      if (isMeaningful) meaningfulCopies.add(opt.minion)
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
      if (isMeaningful) meaningfulCopies.add(opt.target.copy)
      boundToTable = true
    }
    if (!boundToTable && hasView && (opt.kind === 'draw_crypt' || opt.kind === 'draw_library')) {
      boundToTable = true
    }
    if (!boundToTable && hasView && opt.kind === 'edge_pool') {
      const hasEdge = view.seats.some((s) => s.edge)
      if (hasEdge) boundToTable = true
    }
    if (
      (!boundToTable ||
        opt.kind === 'continue_action' ||
        opt.kind === 'unlock_for_blood' ||
        opt.kind === 'diablerise' ||
        opt.kind === 'resolve_rider' ||
        opt.kind === 'resolve_printed') &&
      opt.kind !== 'name_card'
    ) {
      globalOptions.push(opt)
    }
  }

  for (const id of usableHandIds) {
    if (!meaningfulHandIds.has(id)) lowImpactHandIds.add(id)
  }
  for (const copy of usableCopies) {
    if (!meaningfulCopies.has(copy)) lowImpactCopies.add(copy)
  }

  if (nameCardOption && nonPass.length === 1) {
    return {
      usableHandIds,
      lowImpactHandIds,
      usableCopies,
      lowImpactCopies,
      blockCopies,
      renderedCopies,
      readyCopies,
      attachmentHosts,
      usableSlots,
      usableSeats,
      candidateHandIds,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedPlayCardId: null,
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

  if ((isSearchWindow || isNonHandPlayWindow) && !hasStage) {
    return {
      usableHandIds,
      lowImpactHandIds,
      usableCopies,
      lowImpactCopies,
      blockCopies,
      renderedCopies,
      readyCopies,
      attachmentHosts,
      usableSlots,
      usableSeats,
      candidateHandIds,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedPlayCardId: null,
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
      lowImpactHandIds,
      usableCopies,
      lowImpactCopies,
      blockCopies,
      renderedCopies,
      readyCopies,
      attachmentHosts,
      usableSlots,
      usableSeats,
      candidateHandIds,
      candidateCopies,
      candidateSeats,
      candidateSlots,
      stagedHandId: null,
      stagedHandIdx: null,
      stagedPlayCardId: null,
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

  const stagedReadyCopy =
    stage.cardId == null && stage.target == null && stage.modeKey == null
      ? (stage.cardCopy ?? stage.minionCopy ?? null)
      : null
  if (stagedReadyCopy != null && (!hasView || readyCopies.has(stagedReadyCopy))) {
    for (const opt of nonPass) {
      if (
        isHandCardOption(opt) &&
        opt.card?.id != null &&
        optionActorCopy(opt) === stagedReadyCopy
      ) {
        candidateHandIds.add(opt.card.id)
      }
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
  const menuPillOptions = isMinionActionMenu
    ? remaining.filter(
        (o) => !directCardTargets.includes(o) || isEquipFromOption(o),
      )
    : []

  if (stage.actorCopy == null && distinctActors.size > 1) {
    step = 'actor'
    for (const a of distinctActors) candidateCopies.add(a)
  } else if (isMinionActionMenu && directCardTargets.length > 0) {
    for (const o of directCardTargets) {
      if (o.target?.kind === 'card') candidateCopies.add(o.target.copy)
    }
    if (menuPillOptions.length > 0) {
      step = 'mode'
      modePills = buildModePills(menuPillOptions, view, stage)
    } else {
      step = 'target'
    }
  } else if (
    stage.modeKey == null &&
    (distinctModes.size > 1 ||
      (remaining.length === 1 &&
        (remaining[0]!.kind === 'hand_strike' || candidateHandIds.size > 0)))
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
  } else if (remaining.length === 0 && candidateHandIds.size > 0) {
    step = 'hand'
  } else {
    step = 'choices'
  }

  return {
    usableHandIds,
    lowImpactHandIds,
    usableCopies,
    lowImpactCopies,
    blockCopies,
    renderedCopies,
    readyCopies,
    attachmentHosts,
    usableSlots,
    usableSeats,
    candidateHandIds,
    candidateCopies,
    candidateSeats,
    candidateSlots,
    stagedHandId: stage.zone ? null : (stage.anchorHandId ?? stage.cardId ?? null),
    stagedHandIdx: stage.zone ? null : (stage.anchorHandIdx ?? null),
    stagedPlayCardId: stage.zone ? (stage.cardId ?? null) : null,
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
  const stagedActor =
    currentStage.cardId == null
      ? (currentStage.cardCopy ?? currentStage.minionCopy ?? currentStage.actorCopy ?? null)
      : null
  if (stagedActor != null) {
    const withActor = finalizeNarrow(decision, {
      cardId: card.id,
      actorCopy: stagedActor,
      anchorHandId: card.id,
      anchorHandIdx: handIdx,
    })
    if (withActor.kind !== 'noop') return withActor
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
  const hostCopy = highlights.attachmentHosts.get(copy)
  if (
    (highlights.step === 'target' || highlights.step === 'mode') &&
    hostCopy != null &&
    highlights.candidateCopies.has(hostCopy)
  ) {
    const equipFromMatches = highlights.remaining.filter(
      (o) =>
        isEquipFromOption(o) &&
        o.target?.kind === 'card' &&
        o.target.copy === hostCopy,
    )
    if (equipFromMatches.length > 0) {
      return finalizeNarrow(
        decision,
        {
          ...currentStage,
          modeKey: modeSignature(equipFromMatches[0]!),
          target: { kind: 'card', copy: hostCopy },
        },
        rendered,
      )
    }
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
  const directStage: StagedFilter = { cardCopy: copy, anchorCopy: copy }
  const isReadyMinion =
    highlights.renderedCopies.size === 0 || highlights.readyCopies.has(copy)
  const hasPlayableHand =
    isReadyMinion &&
    decision.options.some(
      (o) =>
        o.kind !== 'pass' &&
        isHandCardOption(o) &&
        optionActorCopy(o) === copy,
    )
  const direct = finalizeNarrow(decision, directStage, rendered)
  if (direct.kind !== 'noop') {
    return hasPlayableHand ? { kind: 'stage', stage: directStage } : direct
  }
  // Fall back to usable attached abilities when host has no own actions.
  const attached = decision.options.filter(
    (o) =>
      o.kind === 'use_ability' && !isHandCardOption(o) && o.minion === copy,
  )
  if (attached.length === 0) {
    return hasPlayableHand ? { kind: 'stage', stage: directStage } : { kind: 'noop' }
  }
  if (hasPlayableHand) {
    return { kind: 'stage', stage: { minionCopy: copy, anchorCopy: copy } }
  }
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

export function selectNonHandPlay(
  decision: Decision | null,
  cardId: number,
  zone: ZoneRef,
  modePill?: ModePill,
  renderedCopies?: Set<number>,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  if (modePill?.directOption && modePill.directOption.kind !== 'name_card') {
    return { kind: 'submit', option: modePill.directOption }
  }
  return finalizeNarrow(
    decision,
    {
      cardId,
      zone,
      ...(modePill ? { modeKey: modePill.key } : {}),
    },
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

export interface PendingRiderBurnPool {
  remaining: number
  sourceCopy: number | null
  detail: string | null
}

export function createPendingRiderBurnPool(
  decision: Decision | null | undefined,
  option: OptionView,
): PendingRiderBurnPool | null {
  if (
    option.kind !== 'burn_pool' ||
    decision?.window !== 'rider_terms' ||
    decision.purpose != null
  ) {
    return null
  }
  const total = decision.about?.n ?? 1
  if (total <= 1) return null
  return {
    remaining: total - 1,
    sourceCopy: decision.source?.copy ?? null,
    detail: decision.about?.detail ?? null,
  }
}

export function matchPendingRiderBurnPool(
  pending: PendingRiderBurnPool | null,
  decision: Decision,
): { option: OptionView; next: PendingRiderBurnPool | null } | null {
  if (!pending || pending.remaining <= 0) return null
  if (decision.window !== 'rider_terms' || decision.purpose != null) return null
  if (pending.sourceCopy != null && decision.source?.copy !== pending.sourceCopy) {
    return null
  }
  if (pending.detail != null && decision.about?.detail !== pending.detail) {
    return null
  }
  const option = decision.options.find((o) => o.kind === 'burn_pool')
  if (!option) return null
  const leftAfter = Math.min(
    pending.remaining - 1,
    (decision.about?.n ?? pending.remaining) - 1,
  )
  return {
    option,
    next: leftAfter > 0 ? { ...pending, remaining: leftAfter } : null,
  }
}

export interface LoupeSubject {
  cardId: number | null
  minion?: MinionView | null
  inPlay?: InPlayView | null
  faceDown?: boolean
  cryptBack?: boolean
}

export function refreshLoupeSubject(
  subject: LoupeSubject,
  view: TableView | null,
): LoupeSubject {
  if (subject.minion) {
    const copy = subject.minion.card.copy
    if (view && copy != null) {
      for (const s of view.seats) {
        for (const list of [s.ready, s.torpor, s.incapacitated ?? []]) {
          for (const m of list) {
            if (m.card.copy === copy) {
              return { cardId: m.card.id ?? subject.cardId, minion: m }
            }
          }
        }
      }
    }
    return { cardId: subject.cardId }
  }
  if (subject.inPlay) {
    const copy = subject.inPlay.card.copy
    if (view && copy != null) {
      for (const s of view.seats) {
        for (const c of s.in_play) {
          if (c.card.copy === copy) {
            return { cardId: c.card.id ?? subject.cardId, inPlay: c }
          }
        }
        for (const list of [s.ready, s.torpor, s.incapacitated ?? []]) {
          for (const m of list) {
            for (const c of m.cards) {
              if (c.card.copy === copy) {
                return { cardId: c.card.id ?? subject.cardId, inPlay: c }
              }
            }
          }
        }
      }
    }
    return { cardId: subject.cardId }
  }
  return subject
}

export function resolveLoupeSubject(params: {
  hovered: LoupeSubject | null
  lastHovered?: LoupeSubject | null
  paceFeaturedCardId: number | null
  stagedHandId: number | null
  decision: Decision | null
  view: TableView | null
  viewerSeat: number | null
}): LoupeSubject | null {
  if (params.hovered) return params.hovered
  if (params.paceFeaturedCardId != null) {
    return { cardId: params.paceFeaturedCardId }
  }
  if (params.stagedHandId != null) {
    return { cardId: params.stagedHandId }
  }
  const limboCard = resolveLimboCard(params.view)
  if (params.decision?.window === 'card_as_played' && limboCard != null) {
    return { cardId: limboCard.id }
  }
  const actionCardId = resolveActionCardId(params.view)
  if (actionCardId != null) {
    return { cardId: actionCardId }
  }
  const refCardId = resolveReferendumCardId(params.view)
  if (refCardId != null) {
    return { cardId: refCardId }
  }
  if (params.decision?.source?.id != null) {
    return { cardId: params.decision.source.id }
  }
  if (limboCard) {
    return { cardId: limboCard.id }
  }
  const nonCardAction = resolveTabletopAction(params.view, params.viewerSeat)
  if (nonCardAction?.actingCardId != null) {
    return {
      cardId: nonCardAction.actingCardId,
      ...(nonCardAction.actingMinion ? { minion: nonCardAction.actingMinion } : {}),
    }
  }
  if (params.lastHovered) {
    return refreshLoupeSubject(params.lastHovered, params.view)
  }
  return null
}

export interface ResolvingCardSource {
  id: number
  tag: 'RESOLVING' | 'VOTE' | 'ACTION' | 'AS PLAYED' | 'PLAYING'
  seat?: number
  disciplines?: DisciplineLevel[]
}

export function getResolvingCard(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): ResolvingCardSource | null {
  const limbo = resolveLimboCard(view)
  if (decision?.window === 'card_as_played' && limbo != null) {
    return {
      id: limbo.id,
      tag: 'AS PLAYED',
      seat: limbo.seat,
    }
  }
  const srcId = decision?.source?.id ?? null
  const refId = resolveReferendumCardId(view)
  const actId = resolveActionCardId(view)
  const actionDiscs = resolveActionDisciplines(view)
  if (srcId != null) {
    return {
      id: srcId,
      tag: 'RESOLVING',
      ...(srcId === actId && actionDiscs.length > 0
        ? { disciplines: actionDiscs }
        : {}),
    }
  }
  if (refId != null) return { id: refId, tag: 'VOTE' }
  if (actId != null) {
    return {
      id: actId,
      tag: 'ACTION',
      ...(actionDiscs.length > 0 ? { disciplines: actionDiscs } : {}),
    }
  }
  if (limbo != null) {
    return {
      id: limbo.id,
      tag: 'PLAYING',
      seat: limbo.seat,
    }
  }
  const stagedId = inter.stagedHandId ?? inter.stagedPlayCardId ?? null
  if (stagedId != null) return { id: stagedId, tag: 'PLAYING' }
  return null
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
  'gain_strength',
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
  const combatCopies = new Set(view.combat.sides.map((s) => s.minion))
  return decision.options.filter((o) => {
    if (DIRECT_COMBAT_OPTION_KINDS.has(o.kind)) return true
    if (o.kind !== 'use_ability' || o.target != null) return false
    return (
      (o.card?.copy != null && combatCopies.has(o.card.copy)) ||
      (o.minion != null && combatCopies.has(o.minion)) ||
      (o.actor != null && combatCopies.has(o.actor))
    )
  })
}

function hasSubstantivePass(
  passOpt: OptionView | null,
  decision: Decision,
): boolean {
  if (!passOpt) return false
  if (decision.window === 'torpor_block') return true
  if (
    passOpt.effects?.some((e) => e.kind !== 'end_phase' && e.kind !== 'block')
  ) {
    return true
  }
  if (
    decision.window === 'rider_terms' &&
    decision.about?.detail === 'pool_or_burn'
  ) {
    return true
  }
  if (
    decision.window === 'play_terms' &&
    (decision.about?.detail === 'cost_counters' ||
      decision.about?.detail === 'cost_reductions')
  ) {
    return true
  }
  if (formatPurposePassOption(decision, null) != null) {
    return true
  }
  return decision.purpose === 'block_toll'
}

export function getBoardCardChoices(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): OptionView[] {
  if (!decision || decision.allocation) return []
  const resolvingCard = getResolvingCard(decision, view, inter)
  if (!resolvingCard) return []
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
      ? inter.remaining.filter((o) => !isNonHandPlayOption(o))
      : isResolvingMix
        ? decision.options.filter(
            (o) =>
              o.kind !== 'pass' &&
              o.kind !== 'name_card' &&
              !isNonHandPlayOption(o),
          )
        : inter.globalOptions.length > 0 && inter.step === 'none'
          ? inter.globalOptions.filter((o) => !isNonHandPlayOption(o))
          : []
  const filtered =
    combatShown.size > 0
      ? list.filter((o) => !combatShown.has(o.index))
      : list
  const actionCardChoices =
    inter.step === 'none'
      ? decision.options.filter(
          (o) =>
            o.kind === 'gain_strength' &&
            o.card?.id === resolvingCard.id &&
            !filtered.some((f) => f.index === o.index),
        )
      : []
  const combined =
    actionCardChoices.length > 0 ? [...filtered, ...actionCardChoices] : filtered
  if (
    combined.length > 0 &&
    (decision.source?.id != null ||
      decision.window === 'resolution_choice' ||
      decision.window === 'torpor_block') &&
    hasSubstantivePass(inter.passOption, decision) &&
    !combined.some((o) => o.index === inter.passOption!.index)
  ) {
    return [...combined, inter.passOption!]
  }
  return combined
}

export function getNonCardActionChoices(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): OptionView[] {
  if (!decision || decision.allocation) return []
  if (getResolvingCard(decision, view, inter) != null) return []
  if (resolveTabletopAction(view, null) == null) return []
  if (inter.step !== 'none') return []
  if (decision.window !== 'torpor_block') return []
  const list = decision.options.filter(
    (o) => o.kind !== 'pass' && o.kind !== 'name_card' && !isNonHandPlayOption(o),
  )
  if (list.length === 0) return []
  if (inter.passOption && !list.some((o) => o.index === inter.passOption!.index)) {
    return [...list, inter.passOption]
  }
  return list
}

export function getStageChoices(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): OptionView[] {
  if (!decision || decision.allocation) return []
  if (inter.step === 'search' || inter.step === 'name_card') return []
  const boardShown = new Set(
    getBoardCardChoices(decision, view, inter).map((o) => o.index),
  )
  const nonCardShown = new Set(
    getNonCardActionChoices(decision, view, inter).map((o) => o.index),
  )
  const combatShown = new Set(
    getCombatDirectChoices(decision, view, inter).map((o) => o.index),
  )
  const raw =
    inter.step === 'choices'
      ? inter.remaining
      : inter.globalOptions.length > 0 && inter.step === 'none'
        ? inter.globalOptions
        : []
  const filtered = raw.filter(
    (o) => !boardShown.has(o.index) && !nonCardShown.has(o.index) && !combatShown.has(o.index),
  )
  if (
    filtered.length > 0 &&
    boardShown.size === 0 &&
    nonCardShown.size === 0 &&
    hasSubstantivePass(inter.passOption, decision) &&
    !filtered.some((o) => o.index === inter.passOption!.index)
  ) {
    return [...filtered, inter.passOption!]
  }
  return filtered
}

export interface ActionPlayedCard {
  key: number
  cardId: number
  seat: number
  canceled?: boolean
  sticky?: boolean
  disciplines?: DisciplineLevel[]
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
      const discs =
        ev.choice.mode?.disciplines?.filter((d) => Boolean(d.discipline)) ?? []
      next.push({
        key: ev.decision,
        cardId: ev.choice.card.id,
        seat: ev.seat,
        ...(sticky ? { sticky: true } : {}),
        ...(discs.length > 0 ? { disciplines: discs } : {}),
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
    choice.effects?.some((e) => e.kind === 'press' && !e.detail)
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
      ev.kind === 'undone' ||
      (ev.kind === 'combat_state' && ev.combat.range == null)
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
  const { allocated, seats, cards, clan, effects: termEffects } = ref.terms
  const chips: ReferendumTermChip[] = []
  const positiveAlloc = (allocated ?? []).filter((e) => e.points > 0)
  const hasSeats = (seats?.length ?? 0) > 0
  const hasBothSeatsAndAlloc = hasSeats && positiveAlloc.length > 0
  const chosenEff = termEffects?.find((e) => e.on === 'chosen') ?? termEffects?.[0]

  if (seats && seats.length > 0) {
    for (const seat of seats) {
      const isViewer = seat === viewerSeat
      const who = isViewer ? 'YOU' : `Seat ${seatLetter(seat)}`
      let label = hasBothSeatsAndAlloc ? `Target: ${who}` : who
      let tone: ReferendumTermChip['tone'] = 'target'
      if (chosenEff?.kind === 'pool') {
        if ((chosenEff.n ?? 0) > 0) {
          label = `Gain: ${who} +${chosenEff.n}`
          tone = 'alloc'
        } else if (chosenEff.detail === 'allocated') {
          label =
            chosenEff.n != null && chosenEff.n < 0
              ? `Lose: ${who} -${Math.abs(chosenEff.n)}`
              : `Lose: ${who}`
          tone = 'target'
        } else if ((chosenEff.n ?? 0) < 0) {
          label = `Burn: ${who} -${Math.abs(chosenEff.n!)}`
          tone = 'target'
        }
      } else if (chosenEff?.kind === 'discard') {
        label = `Discard: ${who}`
        tone = 'target'
      } else if (chosenEff?.kind === 'steal') {
        label = `Takes card: ${who}`
        tone = 'alloc'
      } else if (chosenEff?.kind === 'role' && chosenEff.detail === 'edge') {
        label = `Edge: ${who}`
        tone = 'alloc'
      }
      chips.push({
        label,
        tone,
        alert: isViewer,
      })
    }
  }

  for (const entry of positiveAlloc) {
    const ptEff = entry.effects?.[0]
    if (entry.to.kind === 'seat') {
      const isViewer = entry.to.seat === viewerSeat
      const who = isViewer ? 'YOU' : `Seat ${seatLetter(entry.to.seat)}`
      if (ptEff?.kind === 'pool' && (ptEff.n ?? 0) < 0) {
        chips.push({
          label: `Burn: ${who} -${entry.points}`,
          tone: 'target',
          alert: isViewer,
        })
      } else if (ptEff?.kind === 'pool' && (ptEff.n ?? 0) > 0) {
        chips.push({
          label: `Gain: ${who} +${entry.points}`,
          tone: 'alloc',
          alert: isViewer,
        })
      } else {
        chips.push({
          label: `${who}: ${entry.points}`,
          tone: 'alloc',
          alert: isViewer,
        })
      }
    } else {
      const found = findCardByCopy(view, entry.to.copy)
      const who = found?.name ?? `#${entry.to.copy}`
      const isBurn = ptEff?.kind === 'burn'
      chips.push({
        label: isBurn ? `Burn: ${who}` : `${who}: ${entry.points}`,
        tone: isBurn ? 'target' : 'alloc',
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

export function maxAllocationForRecipient(
  alloc: Allocation,
  amounts: readonly number[],
  idx: number,
): number {
  const rec = alloc.recipients[idx]
  if (!rec) return 0
  const cur = amounts[idx] ?? 0
  const spent = amounts.reduce((a, b) => a + b, 0)
  const remaining = Math.max(0, alloc.points - spent)
  const otherNonzero = amounts.reduce(
    (acc, n, i) => acc + (i !== idx && n > 0 ? 1 : 0),
    0,
  )
  const reservedForOthers = Math.max(0, alloc.min_nonzero - (otherNonzero + 1))
  const maxByMinNonzero = cur + Math.max(0, remaining - reservedForOthers)
  return rec.cap != null ? Math.min(rec.cap, maxByMinNonzero) : maxByMinNonzero
}

export function canIncrementAllocation(
  alloc: Allocation,
  amounts: readonly number[],
  idx: number,
): boolean {
  const cur = amounts[idx] ?? 0
  return cur < maxAllocationForRecipient(alloc, amounts, idx)
}

export function isAllocationValid(
  alloc: Allocation,
  amounts: readonly number[],
): boolean {
  const spent = amounts.reduce((a, b) => a + b, 0)
  if (spent !== alloc.points) return false
  const nonzero = amounts.filter((n) => n > 0).length
  if (nonzero < alloc.min_nonzero) return false
  for (let i = 0; i < alloc.recipients.length; i++) {
    const val = amounts[i] ?? 0
    if (val < 0) return false
    const cap = alloc.recipients[i]!.cap
    if (cap != null && val > cap) return false
  }
  return true
}

export function allocationMinNonzeroHint(
  alloc: Allocation,
  amounts: readonly number[],
): string | null {
  if (alloc.min_nonzero <= 1) return null
  const nonzero = amounts.filter((n) => n > 0).length
  if (nonzero >= alloc.min_nonzero) return null
  return `At least ${alloc.min_nonzero} recipients required (${nonzero}/${alloc.min_nonzero})`
}

export function formatAllocationSummary(
  alloc: Allocation,
  decision: Decision | null,
  viewerSeat: number | null,
): string {
  const firstEff = alloc.recipients.find((r) => (r.effects?.length ?? 0) > 0)?.effects?.[0]
  const allSeats = alloc.recipients.length > 0 && alloc.recipients.every((r) => r.to.kind === 'seat')
  const minNote =
    alloc.min_nonzero > 1
      ? ` (min ${alloc.min_nonzero} ${allSeats ? 'players' : 'targets'})`
      : ''
  if (firstEff?.kind === 'pool' && (firstEff.n ?? 0) > 0) {
    const fromSeat = decision?.about?.seat
    const fromWho =
      fromSeat != null
        ? fromSeat === viewerSeat
          ? ' from YOU'
          : ` from Seat ${seatLetter(fromSeat)}`
        : ''
    return `Allocate ${alloc.points} pool gained${fromWho}${minNote}`
  }
  if (firstEff?.kind === 'pool' && (firstEff.n ?? 0) < 0) {
    const hasCardBurn = alloc.recipients.some((r) =>
      r.effects?.some((e) => e.kind === 'burn'),
    )
    return hasCardBurn
      ? `Allocate ${alloc.points} pool burned / cards burned${minNote}`
      : `Allocate ${alloc.points} pool burned${minNote}`
  }
  if (firstEff?.kind === 'burn') {
    return `Allocate ${alloc.points} cards burned${minNote}`
  }
  return `Allocate ${alloc.points} points${minNote}`
}

function formatStagedTargetHint(
  remaining: readonly OptionView[],
  view: TableView | null,
): string | null {
  const sample = remaining[0]
  if (!sample?.effects || sample.effects.length === 0) return null
  const onTarget = sample.effects.filter((e) => e.on === 'target')
  if (onTarget.length === 0) return null
  const clan = onTarget.find((e) => e.clan)?.clan
  const targetNoun = clan ? formatClanId(clan) : 'target'
  const locks = onTarget.some((e) => e.kind === 'lock')
  const doesNotUnlock = onTarget.some(
    (e) => e.kind === 'role' && e.role === 'does_not_unlock',
  )
  if (locks && doesNotUnlock) {
    return `Pick ${targetNoun} to lock (does not unlock)`
  }
  if (locks) {
    return `Pick ${targetNoun} to lock`
  }
  const summary = formatEffectsSummary(onTarget, view)
  if (summary) return `Pick ${targetNoun}: ${summary}`
  return null
}

function stripLeadingSourcePrefix(text: string, sourceName: string | null): string {
  if (!sourceName) return text
  const prefix = `${sourceName}: `
  if (text.toLowerCase().startsWith(prefix.toLowerCase())) {
    const rest = text.slice(prefix.length).trim()
    if (rest) return capitalizeFirst(rest)
  }
  return text
}

function formatTermsPrompt(
  decision: Decision,
  view: TableView | null,
  viewerSeat: number | null,
): string | null {
  const a = decision.about
  const d = a?.detail ?? null
  const clan = a?.clan ? formatClanId(a.clan) : 'vampire'
  const mName = a?.minion != null ? findCardByCopy(view, a.minion)?.name ?? 'minion' : null
  const toName = a?.to != null ? findCardByCopy(view, a.to)?.name ?? null : null
  const seatWho =
    a?.seat != null
      ? a.seat === viewerSeat
        ? 'your'
        : `Seat ${seatLetter(a.seat)}'s`
      : null

  if (decision.window === 'action_terms') return 'Choose equipment to move'

  if (decision.window === 'rider_terms') {
    const left = a?.n ?? 1
    if (d === 'pool_or_blood') return `Pay ${left}: 1 pool or 1 blood per unit`
    if (d === 'pool_or_hand_cards') return `Pay ${left}: hand cards at random, rest in pool`
    if (d === 'pool_or_ash_cards') return `Pay ${left}: ash cards at random, rest in pool`
    if (d === 'pool_or_burn') return `Pay ${left} pool or burn it`
    return `Pay ${left}`
  }

  if (decision.window === 'referendum_terms') {
    switch (d) {
      case 'gains_pool':
        return `Choose seat who gains ${a?.n ?? 1} pool`
      case 'discards_up_to':
        return `Choose seat who discards up to ${a?.n ?? 1} card(s)`
      case 'gives_pool':
        return 'Choose seat whose pool is given away'
      case 'takes_card':
        return 'Choose who takes control of the card'
      case 'card_changes_control':
        return 'Choose card that changes control'
      case 'burn_card':
        return 'Choose card to burn'
      case 'burn_cards_burn_pool':
        return `Choose cards to burn (controllers burn ${a?.n ?? 1} pool)`
      case 'burn_chosen':
      case 'burn_chosen_big':
      case 'burn_chosen_titled':
        return `Choose seats who burn ${a?.n ?? 1}–${a?.m ?? a?.n ?? 1} pool`
      case 'burn_others_gain':
        return `Choose half or more seats to burn ${a?.n ?? 1} pool`
      case 'burns_pool':
        return `Choose seat who burns ${a?.n ?? 1} pool`
      case 'burn_extra_pool':
        return `Choose seat who burns ${a?.m ?? 2} pool (others ${a?.n ?? 1})`
      case 'burn_pool_or_card':
        return `Choose seat (-${a?.n ?? 1} pool) or card to burn`
      case 'gains_edge':
        return 'Choose seat who gains the Edge'
      case 'lock_all_skip_unlock':
        return 'Choose seat whose minions lock'
      case 'shuffle_from_ash':
        return `Choose seats to shuffle ${a?.n ?? 1} from ash`
      case 'counter_against_seat':
      case 'lasting_against_seat':
      case 'chosen_for_card':
        return 'Choose seat(s)'
      case 'burn_allocated':
        return 'Allocate pool burned'
      case 'move_allocated':
        return seatWho ? `Allocate ${seatWho} pool` : 'Allocate pool moved'
      case 'lock_burn_allocated':
        return 'Allocate pool & card burns'
      case 'banish':
        return 'Choose vampire to banish'
      case 'remove_chosen':
        return 'Choose vampire to remove'
      case 'blood_hunt':
        return 'Choose vampire for blood hunt'
      case 'burn_minion':
        return 'Choose minion to burn'
      case 'burn_edge_untitle':
        return 'Choose titled vampire to untitle'
      case 'contest_title':
        return 'Choose prince whose title to contest'
      case 'damage_by_votes':
        return 'Choose vampire damaged by its votes'
      case 'gain_blood':
        return `Choose vampire(s) to gain ${a?.n ?? 1} blood`
      case 'burn_blood':
        return `Choose vampire(s) to burn ${a?.n ?? 1} blood`
      case 'lose_title':
        return 'Choose vampire who loses title'
      case 'lasting_on_chosen':
        return 'Choose vampire affected'
      case 'pool_or_burn_chosen':
        return 'Choose vampire (pay pool or burn)'
      case 'new_archbishop':
        return 'Choose vampire to become Archbishop'
      case 'prince_loses_title':
        return 'Choose prince who loses the city'
      case 'blood_source':
        return 'Choose vampire whose blood is moved'
      case 'move_blood_from_first':
        return mName ? `Choose vampire receiving blood from ${mName}` : 'Choose vampire receiving blood'
      case 'unlock_chosen':
        return 'Choose minions to unlock'
      case 'ash_to_hand':
        return `Name ${a?.n ?? 1} ash minion card(s)`
      case 'damage_chosen':
        return `Choose minion for ${a?.n ?? 1} unpreventable damage`
      case 'expel':
        return `Choose up to ${a?.n ?? 1} minion(s) to expel`
      case 'put_on_chosen':
        return 'Choose vampire who gets the card'
      case 'lock_chosen':
        return 'Choose minions to lock'
      case 'gain_per_clan':
        return 'Choose clan (+1 pool per vampire)'
      case 'lock_clan':
        return 'Choose clan (all lock)'
      case 'next_oust_pool':
        return 'Choose pool for next oust'
      case 'yields_contest': {
        const cardName = a?.card?.id != null ? cardDisplayName(a.card.id) : 'card'
        return `Choose seat who yields ${cardName}`
      }
      default:
        return 'Choose referendum term'
    }
  }

  if (decision.window === 'play_terms') {
    switch (d) {
      case 'second_unblockable_non_bleed':
        return `Choose ${clan} (non-bleed unblockable)`
      case 'second_chosen':
        return `Choose second ${clan}`
      case 'second_target':
        return 'Choose second target'
      case 'optional_second_target':
        return 'Choose optional second target'
      case 'meet_as':
        return mName ? `Choose requirement ${mName} meets` : 'Choose requirement met'
      case 'grant_payer':
        return 'Choose Discipline grant payer'
      case 'title_grant':
        return 'Choose title grant payment'
      case 'blood_range':
        if (mName && toName) return `Blood from ${mName} → ${toName}`
        if (mName) return `Blood from ${mName} → Pool`
        return 'Choose blood amount'
      case 'up_to_target_blood':
        return mName ? `Blood to take from ${mName}` : 'Choose blood amount'
      case 'x_blood':
        return 'Choose X (blood)'
      case 'x_pool':
        return 'Choose X (pool)'
      case 'x_counters':
        return 'Choose X (counters)'
      case 'x_convictions':
        return 'Choose X (convictions)'
      case 'up_to_margin':
        return 'Blood to move to pool'
      case 'boon_pool':
        return 'Pool to give'
      case 'burn_named':
        return a?.card?.id != null ? `Choose ${cardDisplayName(a.card.id)} to burn` : 'Choose card to burn'
      case 'discard':
        return `Discard ${plural(a?.n ?? 1, 'card', 'cards')}`
      case 'discard_any':
        return 'Discard card(s)'
      case 'put_on_source':
        return 'Choose card to put on it'
      case 'swap_with_stored':
        return 'Choose card from hand to swap with stored'
      case 'count':
        return 'Cards to draw (then bottom)'
      case 'blood_on_target':
        return mName ? `Blood to put on ${mName}` : 'Blood to put on target'
      case 'hand_to_bottom':
        return 'Cards to bottom of library'
      case 'discard_at_random':
        return seatWho ? `Cards discarded from ${seatWho} hand` : 'Cards to discard at random'
      case 'chosen_blood':
        return 'Blood to move between chosen vampires'
      case 'steal_pool':
        return 'Pool to steal'
      case 'life_from_target':
        return mName ? `Blood from ${mName}` : 'Choose blood amount'
      case 'cost_reductions':
        return 'Choose cost reduction'
      case 'cost_counters':
        return a?.card?.id != null ? `Counters from ${cardDisplayName(a.card.id)}` : 'Choose counters to spend'
      case 'equipment':
        return 'Choose equipment from hand'
      case 'equipment_cost':
        return 'Choose blood share of cost'
      case 'put_in_play':
        return 'Choose card to put in play'
      case 'ash_heap_ally':
      case 'ash_heap_pick':
      case 'ash_heap_vampire':
      case 'remove_ash_heap':
        return 'Choose ash heap'
      case 'ally':
      case 'ash_pick':
      case 'ash_card':
      case 'ash_vampire':
      case 'own_ash_vampire':
      case 'own_ash_minion':
      case 'ash_cards':
      case 'x_own_ash_cards':
      case 'prey_ash_card':
      case 'prey_ash_pair':
      case 'remove_from_ash':
      case 'remove_from_prey_ash':
        return 'Choose card in ash heap'
      case 'hand_card':
      case 'hand_cards':
      case 'x_hand_cards':
      case 'x_animals_in_hand':
        return 'Choose card from hand'
      case 'hold_target':
      case 'card_destination':
        return 'Choose vampire receiving card'
      case 'discipline':
        return 'Choose Discipline'
      case 'choose_clan':
        return 'Choose clan'
      case 'choose_minions':
      case 'own_other_minions':
      case 'circle_picks':
        return 'Choose minion(s)'
      case 'own_ready_clan':
      case 'vampire_of_clan':
        return `Choose ${clan}`
      case 'own_ally':
        return 'Choose ally'
      case 'black_hand_vampire':
        return 'Choose Black Hand vampire'
      case 'own_uncontrolled':
      case 'uncontrolled_slot':
      case 'uncontrolled_source':
      case 'prey_slot':
      case 'command_picks':
        return 'Choose uncontrolled vampire'
      case 'uncontrolled_seat':
        return 'Choose Methuselah'
      case 'contested_vampire':
      case 'contested_card':
        return 'Choose contested card'
      case 'name_card':
        return 'Name a library card'
      case 'name_played_combat':
        return 'Name card played this combat'
      case 'named_referendum':
        return 'Choose referendum card'
      case 'discard_same_name':
        return 'Discard matching cards'
      case 'hold_card':
        return 'Choose ash heap card to put on Hold'
      case 'x_held':
        return 'Choose held cards to lock'
      case 'x_points_minions':
        return 'Choose X points to allocate among minions'
      case 'copies_controlled':
        return 'Choose controlled copies'
      case 'actor_gain':
        return 'Choose blood gain'
      case 'target_capacity':
        return 'Choose target capacity'
      default:
        return d ? capitalizeFirst(d.replace(/_/g, ' ')) : 'Choose terms'
    }
  }

  return null
}

function ordinal(n: number): string {
  const mod100 = n % 100
  if (mod100 >= 11 && mod100 <= 13) return `${n}th`
  switch (n % 10) {
    case 1:
      return `${n}st`
    case 2:
      return `${n}nd`
    case 3:
      return `${n}rd`
    default:
      return `${n}th`
  }
}

function formatPurposePrompt(
  decision: Decision,
  view: TableView | null,
  viewerSeat: number | null,
): string | null {
  const p = decision.purpose
  if (!p) return null
  const a = decision.about
  const d = a?.detail ?? null
  const clan = a?.clan ? formatClanId(a.clan) : null
  const mName = a?.minion != null ? findCardByCopy(view, a.minion)?.name ?? 'minion' : null
  const toName = a?.to != null ? findCardByCopy(view, a.to)?.name ?? null : null
  const cardName =
    a?.card?.id != null
      ? cardDisplayName(a.card.id)
      : a?.card?.copy != null
        ? findCardByCopy(view, a.card.copy)?.name ?? null
        : null
  const seatLabel =
    a?.seat != null
      ? a.seat === viewerSeat
        ? 'you'
        : `Seat ${seatLetter(a.seat)}`
      : null
  const seatWho =
    a?.seat != null
      ? a.seat === viewerSeat
        ? 'your'
        : `Seat ${seatLetter(a.seat)}'s`
      : null
  const seatOf =
    a?.seat != null
      ? a.seat === viewerSeat
        ? 'of yours'
        : `of Seat ${seatLetter(a.seat)}`
      : null

  switch (p) {
    case 'discard_chosen':
      if (d === 'combat') return `Discard ${plural(a?.n ?? 1, 'combat card', 'combat cards')}`
      return `Discard ${plural(a?.n ?? 1, 'card', 'cards')}`
    case 'pursuit_discard':
      return `Discard ${plural(a?.n ?? 1, 'card', 'cards')}`
    case 'pursuit_draw':
      return `${cardName ?? 'Card'}: replace a card and draw more`
    case 'discard_from_hand_of':
      return seatWho ? `Discard from ${seatWho} hand` : 'Choose hand to discard from'
    case 'bottom':
      return d === 'top'
        ? `Put ${plural(a?.n ?? 1, 'card', 'cards')} on top of library`
        : `Put ${plural(a?.n ?? 1, 'card', 'cards')} on bottom of library`
    case 'reorder': {
      const pos = (a?.m ?? 0) + 1
      const countText = a?.n != null ? `top ${a.n} library cards` : 'top library cards'
      return pos === 1
        ? `Reorder ${countText} (top to bottom): pick 1st (top, drawn next)`
        : `Reorder ${countText} (top to bottom): pick ${ordinal(pos)} from top`
    }
    case 'may_bottom_top':
      return 'Move the reordered cards to the bottom of your library?'
    case 'may_add_counter':
      return `Add 1 counter to ${cardName ?? 'this card'}?`
    case 'may_store_aim':
      return `Move ${cardName ?? 'aim card'} onto this card?`
    case 'may_torture':
      return `Lock ${cardName ?? 'card'} to put a torture counter on ${mName ?? 'minion'}?`
    case 'may_lock_for_blood':
      return `Lock ${cardName ?? 'card'} for 1 blood?`
    case 'may_burn_looked_master':
      return `${cardName ?? 'Card'}: burn ${a?.n ?? 1} blood to burn looked-at master?`
    case 'may_lock_to_discard_looked':
      return `Lock ${cardName ?? 'card'} to discard top card of ${seatWho ?? 'their'} library?`
    case 'may_gain_pool_for_card':
      return `${cardName ?? 'Card'}: gain ${a?.n ?? 1} pool?`
    case 'may_lock_card_for_block':
      return `Lock ${cardName ?? 'card'} instead of ${mName ?? 'blocker'} for the block?`
    case 'may_new_combat':
      return `Burn ${cardName ?? 'card'} to start another combat?`
    case 'may_ready_chosen':
      return `${cardName ?? 'Card'}: move chosen vampire to your ready region?`
    case 'may_take_title':
      return `Burn ${cardName ?? 'card'} to take the torpid prince's title?`
    case 'may_cancel_hunting_ground':
      return `${mName ?? 'Minion'}: cancel prey's hunting ground?`
    case 'may_gain_pool':
      return `${mName ?? 'Minion'}: gain ${a?.n ?? 1} pool?`
    case 'may_gain_blood':
      return `${mName ?? 'Minion'}: gain ${a?.n ?? 1} blood?`
    case 'may_gain_hand_size':
      return `${mName ?? 'Minion'}: get +${a?.n ?? 1} hand size this turn?`
    case 'may_burn_edge_for_pool':
      return `Burn the Edge to gain ${a?.n ?? 1} pool?`
    case 'may_burn_blood_to_burn_pool':
      return `${mName ?? 'Minion'}: burn ${a?.m ?? 1} blood to burn ${a?.n ?? 1} of ${seatWho ?? 'their'} pool?`
    case 'may_burn_blood_to_peek':
      return `${mName ?? 'Minion'}: burn 1 blood to look at ${seatWho ?? 'their'} hand?`
    case 'may_move_edge_pool':
      return `${mName ?? 'Minion'}: move Edge pool to blood?`
    case 'may_hunt_blood_to_pool':
      return `${mName ?? 'Minion'}: move 1 hunt blood to your pool?`
    case 'may_prevent_for_blood':
      return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood to prevent damage?`
    case 'may_unlock':
      return `Unlock ${mName ?? 'minion'}?`
    case 'may_move_blood':
      return `Move ${a?.n ?? 1} blood from ${mName ?? 'minion'} to ${toName ?? 'target'}?`
    case 'may_fail_action':
      return `Make ${mName ?? 'minion'}'s action fail?`
    case 'may_lock_to_fight':
      return `Lock ${mName ?? 'minion'} to enter combat with ${toName ?? 'acting minion'}?`
    case 'may_burn_for_block':
      return `${mName ?? 'Minion'}: burn 1 blood instead of locking for block?`
    case 'may_return_discards':
      return 'Shuffle discarded cards into your library?'
    case 'may_bottom_looked':
      return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood to put looked-at card on bottom?`
    case 'may_take_aggravated_as_normal':
      return `${mName ?? 'Minion'}: treat 1 aggravated damage as normal?`
    case 'may_recycle_canceled':
      return `Shuffle canceled ${cardName ?? 'card'} into your library?`
    case 'may_mill_copy':
      return `Move another ${cardName ?? 'card'} from library to ash heap?`
    case 'make_anarch':
      return `Burn 1 blood from ${cardName ?? 'card'} to make ${mName ?? 'minion'} Anarch?`
    case 'lock_for_pool':
      return `Lock ${cardName ?? 'card'} to gain ${a?.n ?? 1} pool?`
    case 'pool_for_card':
      return `Burn ${cardName ?? 'card'} to gain ${a?.n ?? 1} pool?`
    case 'return_before_burn':
      return `${cardName ?? 'Card'} returns and burns: choose order`
    case 'drain_before_steals':
      return 'Resolve drain before blood steals?'
    case 'combat_stand_in':
      return `Lock ${cardName ?? 'card'} to fight in ${mName ?? 'minion'}'s place?`
    case 'take_chosen':
      return `${mName ?? 'Minion'} takes ${cardName ?? 'card'}, or burn it?`
    case 'move_clot':
      return `Move a clot counter to ${mName ?? 'minion'}?`
    case 'reduction_at_resolution':
      return `${mName ?? 'Minion'}: pay 1 blood less?`
    case 'move_between':
      if (d == null) {
        return mName
          ? `Choose vampire receiving blood, equipment, or retainers from ${mName}`
          : 'Choose vampire receiving blood, equipment, or retainers'
      }
      if (d === 'blood') {
        return mName && toName
          ? `Move blood from ${mName} to ${toName} (equipment/retainers follow)`
          : 'Move blood (equipment/retainers follow)'
      }
      return mName && toName
        ? `Move equipment or retainers from ${mName} to ${toName}`
        : 'Move equipment or retainers'
    case 'circle_blood':
      if (mName && toName) return `Move blood from ${mName} to ${toName}`
      if (mName) return `Choose vampire receiving blood from ${mName}`
      if (cardName) return `Choose vampire receiving ${cardName}`
      return 'Move blood or equipment between vampires'
    case 'move_blood_up_to':
      return mName && toName
        ? `Move blood from ${mName} to ${toName}`
        : 'Choose blood to move'
    case 'blood_to_card_up_to':
      return a?.n != null
        ? `Move up to ${a.n} blood from ${mName ?? 'minion'} onto ${cardName ?? 'card'}`
        : `Move blood from ${mName ?? 'minion'} onto ${cardName ?? 'card'}`
    case 'steal_up_to':
      return toName && mName
        ? `Steal blood: ${toName} from ${mName}`
        : 'Choose blood to steal'
    case 'burn_blood_up_to':
      return mName ? `Choose blood ${mName} burns` : 'Choose blood to burn'
    case 'steal_from_slot':
      if (d === 'burn') {
        return `Choose ${seatWho ?? 'an'} uncontrolled vampire to burn ${a?.n ?? 1} blood from`
      }
      if (d != null) {
        return a?.n != null
          ? `Choose blood ${mName ?? 'minion'} steals (up to ${a.n})`
          : `Choose blood ${mName ?? 'minion'} steals`
      }
      return `Choose ${seatWho ?? 'an'} uncontrolled vampire to steal up to ${a?.n ?? 1} blood from`
    case 'pool_to_vampires':
      return toName
        ? `Move pool to ${toName} as blood`
        : 'Choose vampire to move pool to as blood'
    case 'draw_up_to':
      return a?.n != null
        ? `Draw up to ${plural(a.n, 'card', 'cards')}`
        : 'Choose cards to draw'
    case 'take_counters_up_to':
      return `Take up to ${plural(a?.n ?? 1, 'counter', 'counters')} from ${cardName ?? 'card'} to pool`
    case 'named_x':
      return mName
        ? `Choose X for ${mName}'s called political card`
        : 'Choose X for called political card'
    case 'action_x':
      return mName ? `Choose X for ${mName}'s action` : 'Choose X for action'
    case 'cut_library':
      return 'Cut your library?'
    case 'buy_title':
      return mName ? `${mName}: pay pool for a title?` : 'Pay pool for a title?'
    case 'may_set_next_range':
      return 'Set range for next round?'
    case 'may_prevent_out_of_combat':
      return `Prevent ${a?.n ?? 1} damage on ${mName ?? 'minion'} with ${cardName ?? 'card'}?`
    case 'library_to_hand':
      return d === 'may_search' ? 'Search your library?' : 'Search library for a card'
    case 'library_to_top':
      return 'Choose a card in your library to put on top'
    case 'choose_for_card': {
      const targetClan = clan ?? 'vampire'
      if (d === 'unblockable_non_bleed') return `Choose ${targetClan} (non-bleed unblockable)`
      if (d === 'does_not_unlock') return `Choose ${targetClan} (does not unlock)`
      return `Choose ${targetClan}`
    }
    case 'minion_of': {
      const of = seatOf ? ` ${seatOf}` : ''
      switch (d) {
        case 'lock':
          return `Lock a minion${of}`
        case 'move_onto_any':
          return `Choose any minion to get ${cardName ?? 'card'}`
        case 'move_to_younger_locked':
          return `Choose a younger locked vampire to get ${cardName ?? 'card'}`
        case 'heal_host':
          return 'Have a ready Anarch burn 1 blood to add 1 life?'
        case 'burn_ally_up_to':
          return `Burn an ally${of}`
        case 'lock_other_anarch':
          return 'Choose another ready Anarch of yours to lock'
        case 'blind_spot':
          return `Choose a minion${of} that cannot block or react`
        case 'corrupt':
          return `Choose a minion${of} for a corruption counter`
        case 'lock_vampires':
          return `Lock up to two vampires${of}`
        case 'lock_younger':
          return `Lock an unlocked ready vampire${of} younger than the acting vampire`
        case 'siphon':
          return `Choose a vampire in torpor to steal ${a?.n ?? 1} blood from`
        case 'equip_found_on':
          return `Choose a ready minion${of} to equip the card found`
        case 'rearrange':
          return `Choose a ready minion${of} to take ${cardName ?? 'card'}`
        case 'blood_to_acting':
          return `Choose a non-blocking vampire${of} to move blood to the acting vampire`
        case 'unlock_anarch':
          return 'Unlock a ready Anarch?'
        case 'burn_blood':
          return `Choose a ready ${clan ?? 'vampire'} of yours to burn 1 blood`
        case 'host_card':
          return `Choose the minion${of} who gets ${cardName ?? 'card'}`
        case 'lock_oldest':
          return `Choose one of the oldest ${clan ?? 'vampires'}${of} to lock`
        case 'hunt_blood_to':
          return `Move ${a?.n ?? 1} hunt blood to another vampire of yours`
        case 'oldest_gain_blood':
          return 'Choose one of your two oldest ready vampires to gain 1 blood'
        case 'gain_blood':
          return `Choose a ready vampire of yours to gain ${a?.n ?? 1} blood`
        case 'burn_crowded_clan':
          return 'Choose a vampire to burn (clan with 3+ controlled)'
        case 'burn_self_contested':
          return 'Choose which copy of this vampire to burn'
        case 'damage':
          return `Choose a ready minion of yours to take ${a?.n ?? 1} unpreventable damage`
        case 'damage_imbued':
          return `Choose another ready imbued of yours to take ${a?.n ?? 1} unpreventable damage`
        case 'block_mark':
          return 'Choose a ready minion to get intercept against'
        case 'baron_city':
          return `Choose a vampire whose city ${cardName ?? 'this card'} claims`
        case 'joint_blocker':
          return 'Choose which of your two vampires blocks'
        case 'become_combatant':
          return 'Choose a Blood Brother to become your combatant'
        case 'guess_chosen':
          return `Burn ${a?.n ?? 1} pool to guess ${cardName ?? 'card'}'s vampire?`
        case 'blood_from_to':
          return `Choose a ready ${clan ?? 'vampire'} to receive ${a?.n ?? 1} blood`
        case 'blood_to_bishop':
          return `Choose a bishop of your predator to receive ${a?.n ?? 1} blood`
        case 'cancel_maneuver':
          return "Cancel the opposing minion's maneuver?"
        case 'burn':
          return `Choose a minion${of} to burn`
        case 'unlock':
          return `Choose a minion${of} to unlock`
        default: {
          const targetDetail = d ? d.replace(/_/g, ' ') : 'minion'
          return `Choose a minion${of} (${targetDetail})`
        }
      }
    }
    case 'pay_or_burn':
      return `${cardName ?? 'Card'}: pay ${a?.n ?? 1} pool or burn`
    case 'pool_or_minion_burned':
      return `${mName ?? 'Minion'}: pay ${a?.n ?? 1} pool or burn`
    case 'blood_or_burned':
      if (cardName) {
        return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood or ${cardName} is burned`
      }
      return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood or burn`
    case 'lock_or_discard':
      return `${mName ?? 'Minion'}: discard or lock`
    case 'avoid_damage':
      return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood or take ${a?.m ?? 1} damage`
    case 'block_toll':
      return `${mName ?? 'Minion'}: pay block toll or resign`
    case 'entry_burn':
      return mName
        ? `${mName} entered play: burn an ally or retainer you control`
        : 'Burn an ally or retainer you control'
    case 'remove_uncontrolled':
      return 'Choose uncontrolled vampire to remove'
    case 'remove_from_ash':
      return seatWho
        ? `Remove ${plural(a?.n ?? 1, 'card', 'cards')} from ${seatWho} ash heap`
        : `Remove ${plural(a?.n ?? 1, 'card', 'cards')} from ash heap`
    case 'give_blood':
      return mName ? `Choose vampire receiving blood from ${mName}` : 'Choose vampire receiving blood'
    case 'burn_order':
      return 'Choose who burns pool next'
    case 'give_card_to':
      return `Choose who takes ${cardName ?? 'the card'}`
    case 'rock_paper_scissors':
      return 'Choose Rock, Paper, or Scissors'
    case 'secret_number':
      return 'Choose a secret number'
    case 'guess_number':
      return a?.n != null
        ? `Guess the number 1–${a.n} held by ${seatLabel ?? 'opponent'}`
        : 'Guess the number'
    case 'anarch_convert':
      return d === 'chosen'
        ? 'Gain 1 pool or draw 1 card from your crypt'
        : 'Choose a vampire to become Anarch, or keep him in play'
    case 'ashur_picks':
      return d === 'to_library'
        ? a?.n != null
          ? `Choose up to ${plural(a.n, 'card', 'cards')} to shuffle into library`
          : 'Choose card to shuffle into library'
        : 'Choose 1 card for your hand'
    case 'beast_disciplines':
      return 'Choose a discipline for The Great Beast'
    case 'favor_auction':
      return `Igoli's Loyalty: cast all vampires' votes & ballots FOR for ${a?.n ?? 1} pool?`
    case 'coerced_side':
      return mName
        ? `Choose side for ${mName}'s votes & ballots`
        : 'Choose side for coerced votes & ballots'
    case 'bid':
      if (seatWho && a?.n != null) {
        return `Bid more than ${seatWho} ${a.n} pool${mName ? ` for ${mName}` : ''}`
      }
      if (a?.n != null) {
        return `Bid more than ${a.n} pool${mName ? ` for ${mName}` : ''}`
      }
      return mName ? `Bid pool for ${mName}` : 'Bid pool'
    case 'boon_auction':
      return a?.n != null
        ? `Bid more than ${a.n} pool to keep ${seatLabel ?? 'player'} in the game`
        : `Bid pool to keep ${seatLabel ?? 'player'} in the game`
    case 'time_auction': {
      const lot = mName ?? cardName
      if (seatWho && a?.n != null) {
        return `Bid more than ${seatWho} ${a.n} pool${lot ? ` for ${lot}` : ''}`
      }
      if (a?.n != null) {
        return `Bid more than ${a.n} pool${lot ? ` for ${lot}` : ''}`
      }
      return lot ? `Bid pool for ${lot}` : 'Bid pool'
    }
    case 'may_skip_turn':
      return 'Skip your turn?'
    case 'may_take_edge':
      return 'Take control of the Edge?'
    case 'may_join_combat':
      return `Lock ${mName ?? 'minion'} to join combat?`
    case 'may_cancel_combat':
      return mName ? `${mName}: cancel the combat?` : 'Cancel the combat?'
    case 'may_burn_instead_of_unlock':
      return `${mName ?? 'Minion'}: burn ${cardName ?? 'card'} instead of unlocking?`
    case 'may_burn_ally_for_location':
      return `Burn an ally instead of ${cardName ?? 'the location'}?`
    case 'may_burn_weapon':
      return `Burn a weapon ${mName ?? 'minion'} has?`
    case 'may_discard_for_block':
      return `Discard a card instead of locking ${mName ?? 'blocker'}?`
    case 'may_discard_to_keep':
      return `Discard a master card to keep ${cardName ?? 'card'}?`
    case 'may_draw_extra':
      return a?.n != null && a.n > 1
        ? `Draw ${a.n} extra cards (discard afterward)?`
        : 'Draw an additional card (discard afterward)?'
    case 'may_join_sect':
      return `${mName ?? 'Minion'}: become ${d ? capitalizeFirst(d) : 'sect'}?`
    case 'may_lock_for_discipline_search':
      return `Lock ${cardName ?? 'card'} to search for a Discipline?`
    case 'may_put_discarded_on_actor':
      return `Put a discarded equipment on ${mName ?? 'acting minion'}?`
    case 'may_put_on':
      return `Put ${cardName ?? 'card'} on ${mName ?? 'minion'}?`
    case 'ally_from_ash':
      return 'Choose ally from your ash heap to move to ready region'
    case 'ally_search':
      return `${mName ?? 'Minion'}: search for an ally to put in play`
    case 'ash_to_library_bottom':
      return `Put up to ${plural(a?.n ?? 1, 'ash card', 'ash cards')} on bottom of library`
    case 'ash_to_library_top':
      return `Put ${plural(a?.n ?? 1, 'imbued ash card', 'imbued ash cards')} on top of library`
    case 'avenge_imbued':
      return `${mName ?? 'Minion'}: burn a conviction to inflict 1 damage on ${toName ?? 'target'}?`
    case 'award_trophy':
      return `Award a trophy to ${mName ?? 'minion'}?`
    case 'base_search':
      return `Choose base version of ${mName ?? 'vampire'} to merge with`
    case 'becomes_anarch':
      return 'Choose a non-titled vampire of yours to become Anarch'
    case 'bind_location':
      return `Choose a location you control to bind ${mName ?? 'minion'} to`
    case 'block_would_succeed':
      return `${mName ?? 'Blocker'}'s block is about to succeed`
    case 'blood_for_votes':
      return a?.n != null && a?.m != null
        ? `Burn 1 blood (cap >${a.n} / >${a.m}) for votes, or pass`
        : 'Burn 1 blood for votes, or pass'
    case 'blood_or_camarilla':
      return `${mName ?? 'Vampire'}: burn 1 blood or become Camarilla`
    case 'blood_or_no_strike':
      return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood or no strike this round`
    case 'blood_or_pool':
      return `Burn ${a?.n ?? 1} blood from another ready vampire, or burn ${a?.m ?? 1} pool`
    case 'burn_blood_to_anarch':
      return `${mName ?? 'Vampire'}: burn 1 blood to become Anarch?`
    case 'burn_convictions':
      return `${mName ?? 'Imbued'}: choose conviction to burn`
    case 'burn_copies_pick':
      return `Choose a copy of ${cardName ?? 'card'} in play to burn (${a?.n ?? 1} more)`
    case 'burn_from_library_top':
      return `Burn one of the top ${a?.n ?? 1} cards of ${seatWho ?? 'their'} library?`
    case 'burn_locations_for_pool':
      return `Burn a location you control for 1 pool (${a?.n ?? 0} burned)`
    case 'burn_or_fail':
      return cardName
        ? `${mName ?? 'Minion'}: burn blood or ${cardName} burns`
        : `${mName ?? 'Minion'}: burn blood or the action fails`
    case 'burn_over_capacity':
      return `${mName ?? 'Vampire'} exceeds capacity in Orun/Aye: choose which burns`
    case 'burn_replacement':
      return `${mName ?? 'Minion'} would burn: choose replacement`
    case 'cancel_attempt':
      return `${mName ?? 'Blocker'}: cancel block attempt?`
    case 'choose_card_circle':
      return `Choose a circle for ${cardName ?? 'card'}`
    case 'choose_circle':
      return `Choose circle for ${mName ?? 'vampire'}`
    case 'choose_uncontrolled_for_card':
      return `${cardName ?? 'Card'}: choose an uncontrolled vampire`
    case 'clot_fate':
      return `${mName ?? 'Vampire'} burns or goes to torpor`
    case 'contest_payment':
      return `Pay contest for ${mName ?? 'vampire'}: 1 pool or 1 blood`
    case 'corruption_owner':
      return `Choose whose corruption counter on ${mName ?? 'minion'} burns`
    case 'counter_destination':
      return 'Choose the card receiving the counter'
    case 'crypt_search':
      return `Choose a ${clan ?? 'vampire'} in your crypt for uncontrolled region`
    case 'crypt_to_ready':
      return a?.n != null && a?.m != null
        ? `Put crypt vampire (cap <${a.n}) in play with ${a.m} blood`
        : 'Choose crypt vampire to put in play'
    case 'crypt_top_pick':
      return `Choose one of top ${a?.n ?? 1} crypt cards for uncontrolled region`
    case 'damage_voter_for_blood':
      return `${mName ?? 'Vampire'}: burn 1 blood to inflict ${a?.n ?? 1} damage on opposing voter?`
    case 'diablerie_equipment':
      return `Choose equipment ${toName ?? 'diablerist'} takes from ${mName ?? 'victim'}`
    case 'discipline_search':
      return `Search for a Discipline master card for ${mName ?? 'vampire'}`
    case 'distribute_from':
      return `Move 1 blood from ${mName ?? 'vampire'} to uncontrolled ${clan ?? 'vampire'} (${a?.n ?? 1} left)`
    case 'draw_up':
      return 'Draw up to hand size: choose card source'
    case 'draws':
      return `Draw ${plural(a?.n ?? 1, 'more card', 'more cards')} (then bottom that many)`
    case 'dual_form_kept':
      return `${mName ?? 'Vampire'} Dual Form left ready: choose which copy stays`
    case 'entry_remove_for_life':
      return `${mName ?? 'Minion'}: remove ally, retainer, or vampire cards for 1 life each`
    case 'entry_remove_or_burn':
      return `${mName ?? 'Minion'} burns unless you remove an ally or vampire from your ash heap`
    case 'equip_from_hand_on_entry':
      return `${mName ?? 'Minion'}: equip a weapon from hand (cost paid)?`
    case 'exchange_anarch':
      return cardName
        ? `Choose hand card to exchange for ${cardName}`
        : 'Choose Anarch card in ash heap to exchange with hand'
    case 'exchange_looked':
      return `${mName ?? 'Minion'}: exchange the looked-at card?`
    case 'extra_hires':
      return `${mName ?? 'Minion'}: recruit or employ up to ${a?.n ?? 1} more from hand`
    case 'found_version':
      return `${mName ?? 'Minion'}: choose version ${cardName ?? 'card'} enters play at`
    case 'gain_conviction':
      return `${mName ?? 'Imbued'}: give a conviction?`
    case 'gain_victim_discipline':
      return `${mName ?? 'Vampire'}: gain a level of a victim's Discipline?`
    case 'hand_card_away':
      return 'Move a hand card to your ash heap or library'
    case 'hide_one_card':
      return `Choose hand card to keep hidden from ${seatLabel ?? 'opponent'}`
    case 'keep_spent_blood':
      return `Choose card on ${mName ?? 'vampire'} keeping the ${a?.n ?? 1} blood spent`
    case 'lock_or_pay':
      return `Lock ${cardName ?? 'card'} or burn ${a?.n ?? 1} pool`
    case 'look_prey_slot':
      return `Choose ${seatWho ?? 'prey'} uncontrolled card to look at`
    case 'looked_to_hand':
      return `Move up to ${plural(a?.m ?? a?.n ?? 1, 'more looked card', 'more looked cards')} to hand`
    case 'margin_blood':
      return `${a?.n ?? 1} blood to ready ${clan ?? 'vampires'} below capacity: pick next`
    case 'margin_pool':
      return `Of ${a?.n ?? 1} blood, choose how much goes to pool (max ${a?.cap ?? a?.n ?? 1})`
    case 'master_from_hand_or_burn':
      return `Put a Discipline master from hand on ${mName ?? 'vampire'}, or burn it`
    case 'masters_from_hand':
      return `Put up to ${a?.n ?? 1} more Discipline master(s) from hand on ${mName ?? 'vampire'}`
    case 'move_card_to_oldest':
      return `Move ${cardName ?? 'card'} to an oldest ready untitled vampire`
    case 'move_card_to_titled':
      return `Move ${cardName ?? 'card'} to another Justicar or Inner Circle`
    case 'move_for_blood':
      return `${mName ?? 'Minion'}: burn ${a?.n ?? 1} blood to move ${toName ?? 'target'} to ready region?`
    case 'move_off_burned_bearer':
      return `${mName ?? 'Minion'} is burning: move ${cardName ?? 'card'} to another minion?`
    case 'name_action_discipline':
      return `${mName ?? 'Minion'}: choose Discipline the action gains`
    case 'name_any_ash_minion':
      return seatWho
        ? `Choose minion card in ${seatWho} ash heap`
        : 'Choose ash heap of minion to put in play'
    case 'name_ash_equipment':
      return d != null
        ? `Choose equipment in ${seatWho ?? 'target'} ash heap`
        : `${mName ?? 'Minion'}: choose ash heap to equip from`
    case 'name_ash_pair':
      return "Name card (2 copies in prey's ash heap) to remove"
    case 'name_ash_retainer':
      return `${mName ?? 'Minion'}: name retainer in your ash heap to employ`
    case 'name_ash_vampire':
      return 'Name vampire in your ash heap for uncontrolled region'
    case 'name_clan':
      return `${mName ?? 'Vampire'}: name clan to change to`
    case 'name_conviction':
      return `${mName ?? 'Imbued'}: choose conviction paying for the action`
    case 'name_master_discipline':
      return 'Choose master Discipline card to become fledgling'
    case 'name_own_ash_card':
      return 'Name library card in your ash heap to take back'
    case 'name_slot_pair':
      return d != null
        ? 'Choose your uncontrolled vampire receiving the blood'
        : `Choose ${seatWho ?? 'their'} uncontrolled vampire to move 1 blood from`
    case 'name_target_ash_card':
      return 'Name library card in their ash heap to exchange'
    case 'name_uncontrolled':
      return 'Choose uncontrolled vampire to remove from the game'
    case 'named_onto_or_damage':
      return `Move ${cardName ?? 'card'} from hand/ash onto ${mName ?? 'minion'}, or take ${a?.n ?? 1} damage`
    case 'placed_clan':
      return `${cardName ?? 'Card'}: choose clan`
    case 'placed_discipline':
      return `${cardName ?? 'Card'}: choose Discipline`
    case 'played_card_to_hand':
      return `Move a card ${mName ?? 'minion'} played this action to your hand`
    case 'pool_or_no_transfers':
      return `Burn ${a?.n ?? 1} pool, or lose all transfers next influence phase`
    case 'pool_or_vampire':
      return `Burn ${a?.n ?? 1} pool, or burn a cap ${a?.cap ?? 1}+ vampire to burn ${cardName ?? 'card'}`
    case 'power_search':
      return `${mName ?? 'Imbued'}: search for a power to put on them`
    case 'prey_replacement':
      return "Draw replacement from your library or face up from prey's"
    case 'prey_slot_half':
      return "Choose prey's uncontrolled vampire to burn half its blood"
    case 'prey_slot_to_pool':
      return `Choose ${seatWho ?? 'prey'} uncontrolled vampire whose blood goes to pool`
    case 'purge_pick':
      return `Choose ${seatWho ?? 'their'} ready vampire not older than ${mName ?? 'vampire'} for torpor`
    case 'put_found_on':
      return `Put ${cardName ?? 'card'} on ${mName ?? 'minion'} instead (paying cost)?`
    case 'put_in_play_search':
      return `Search for card (cost/cap ≤${a?.n ?? 0}) to put in play for ${mName ?? 'minion'}`
    case 'ready_titled_left':
      return `Titled vampire of ${seatLabel ?? 'player'} left ready: play a card?`
    case 'redirect_first':
      return 'Both strikes redirect to new combat: choose which resolves first'
    case 'redraw':
      return `${mName ?? 'Minion'}: bottom ${cardName ?? 'card'} and draw a new card?`
    case 'remove_clan_vampire_or_burn':
      return `${cardName ?? 'Card'}: remove vampire (ash, or uncontrolled for ${a?.n ?? 1} pool), or burn`
    case 'replace_from_ash':
      return 'Replace discarded card with another library card from ash heap'
    case 'replace_from_research':
      return 'Replace with a card from research area, or draw'
    case 'replacement':
      return 'Replace card: burn a counter instead, or draw from a store'
    case 'represent_picks':
      return `Put uncontrolled vampire in play as a mummy (${a?.n ?? 1} left)`
    case 'research_search':
      return `Search library for card to put in research area (${a?.n ?? 1} left)`
    case 'retainer_burns_weapon_or_damage':
      return `${cardName ?? 'Retainer'}: burn a weapon on ${mName ?? 'minion'}, or inflict damage`
    case 'retainer_damage_order':
      return `${mName ?? 'Minion'} and ${cardName ?? 'retainer'} take damage: choose which first`
    case 'retainer_search':
      return `${mName ?? 'Minion'}: search for a retainer to employ`
    case 'retake_from_ash':
      return `${cardName ?? 'Card'}: take back from ash heap to replace, or draw`
    case 'search_equip_for':
      return `Search library for equipment to put on ${mName ?? 'minion'}`
    case 'search_onto':
      return `Search for a card to put on ${mName ?? 'minion'}`
    case 'second_copy_onto':
      return `Put another ${cardName ?? 'card'} on ${mName ?? 'minion'} from hand or ash?`
    case 'shortfall_picks':
      return `${mName ?? 'Vampire'} is short of blood: choose who receives next`
    case 'steal_for_corruption':
      return `Burn corruption counters on ${mName ?? 'minion'} to steal it?`
    case 'store_from_ash_of':
      return `Choose card from ${seatWho ?? 'their'} ash heap to move onto ${cardName ?? 'card'}`
    case 'store_own_ash':
      return `Choose library card from your ash heap to move onto ${cardName ?? 'card'}`
    case 'store_own_hand':
      return `Choose hand card to put face down on ${cardName ?? 'card'}`
    case 'store_prey_ash':
      return "Choose library card from prey's ash heap to store"
    case 'store_search':
      return `Search library for non-unique equipment for ${cardName ?? 'card'} (${a?.n ?? 1} left)`
    case 'store_up_to':
      return `Put up to ${a?.n ?? 1} more equipment (hand then ash) face down on ${cardName ?? 'card'}`
    case 'stored_to_library_top':
      return `Choose card on ${cardName ?? 'card'} to put on top of library`
    case 'swap_equip_from_prey':
      return `${mName ?? 'Minion'}: take an equipment from prey's hand instead?`
    case 'torpor_massacre':
      return 'Burn a torpid vampire, or burn all (lock werewolf / discard copy)'
    case 'uncontrolled_blood':
      return clan
        ? `Add ${a?.n ?? 1} blood to an uncontrolled ${clan} vampire`
        : `Add ${a?.n ?? 1} blood to an uncontrolled vampire`
    case 'x_convictions':
      return `${mName ?? 'Imbued'}: burn a conviction to add 1 to ${cardName ?? 'card'}'s X?`
    default:
      return capitalizeFirst(p.replace(/_/g, ' '))
  }
}

export function formatDecisionPrompt(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
  viewerSeat: number | null,
): string | null {
  if (!decision) return null
  if (inter.step === 'actor') return 'Pick glowing minion'
  if (inter.step === 'hand') return 'Pick glowing hand card'
  if (inter.step === 'target') {
    return formatStagedTargetHint(inter.remaining, view) ?? 'Pick glowing target'
  }
  if (inter.step === 'minion') return 'Pick glowing minion'
  if (inter.step === 'slot') return 'Pick glowing uncontrolled'
  if (inter.step === 'mode') {
    if (inter.candidateHandIds.size > 0) return 'Choose action or glowing hand card'
    return inter.stagedHandId == null && inter.stagedPlayCardId == null
      ? 'Choose action'
      : 'Choose mode'
  }

  if (decision.allocation) {
    return formatAllocationSummary(decision.allocation, decision, viewerSeat)
  }
  if (decision.due && decision.due.length > 0) {
    const first = decision.due[0]!
    const who = findCardByCopy(view, first.copy)?.name
    const verbs: Record<string, string> = {
      hunt: 'must hunt',
      action: 'must act',
      bleed: 'must bleed',
      take_control: 'must take control',
    }
    const verb = verbs[first.kind] ?? 'must act'
    return who ? `${who} ${verb}` : `Required: ${first.kind.replace(/_/g, ' ')}`
  }
  const fromPurpose = formatPurposePrompt(decision, view, viewerSeat)
  if (fromPurpose) return fromPurpose
  const fromTerms = formatTermsPrompt(decision, view, viewerSeat)
  if (fromTerms) return fromTerms

  if (inter.step === 'search') {
    const nonPass = decision.options.filter((o) => o.kind !== 'pass')
    if (nonPass.length > 0 && nonPass.every((o) => isNonHandPlayOption(o))) {
      const zones = new Set(nonPass.map((o) => o.zone!.zone))
      const seats = new Set(nonPass.map((o) => o.zone!.seat))
      const onlySeat = seats.size === 1 ? [...seats][0]! : null
      const seatPrefix =
        onlySeat != null
          ? onlySeat === viewerSeat
            ? 'your'
            : `Seat ${seatLetter(onlySeat)}'s`
          : null
      if (zones.size === 1 && zones.has('library')) {
        return seatPrefix
          ? `Play a card from ${seatPrefix} library`
          : 'Play a card from a library'
      }
      if (zones.size === 1 && zones.has('ash_heap')) {
        return seatPrefix
          ? `Play a card from ${seatPrefix} ash heap`
          : 'Play a card from an ash heap'
      }
      return 'Play a card from ash heap or library'
    }
  }

  if (decision.window === 'action_block' && inter.step === 'none') {
    if (view?.action?.blocker != null) {
      const need = view.action.stealth - (view.action.intercept ?? 0)
      return need > 0
        ? `Need +${need} intercept to block`
        : 'Blocking — play reactions or pass'
    }
    if (inter.blockCopies.size > 0) {
      return 'Click a highlighted minion to block'
    }
    if (inter.usableHandIds.size > 0) {
      return 'Play a wake reaction to block, or pass'
    }
  }
  if (decision.window === 'torpor_block') {
    const diab = decision.options.find((o) => o.kind === 'diablerise')
    const victimCopy = diab?.minion ?? view?.action?.acting ?? null
    const victim = victimCopy != null ? findCardByCopy(view, victimCopy)?.name ?? null : null
    return victim
      ? `Block succeeded — diablerize ${victim} or leave in torpor?`
      : 'Block succeeded — diablerize or leave in torpor?'
  }
  if (decision.window === 'rescue_cost') {
    const target = resolveActionTarget(view, viewerSeat)
    return target
      ? `Rescue ${target.shortLabel}: choose blood split`
      : 'Choose rescue blood split'
  }
  if (decision.window === 'discard_down') {
    return 'Discard down to hand size'
  }
  if (decision.window === 'action_exchange') {
    return decision.options.some((o) => o.kind === 'discard')
      ? 'Discard a hand card to complete exchange'
      : 'Choose an ash heap card to exchange'
  }
  if (decision.window === 'discard_phase') {
    if (!inter.passOption) {
      return formatPendingMandatoryResolvers(decision, view) ?? 'Discard a card from your hand'
    }
    if (decision.options.some((o) => o.kind === 'discard')) {
      return 'Discard phase — click a card to discard, or end turn'
    }
  }
  if (decision.window === 'combat_strike' && !inter.passOption) {
    return 'Choose strike'
  }
  if (!inter.passOption) {
    const pending = formatPendingMandatoryResolvers(decision, view)
    if (pending) return pending
  }
  if (decision.window === 'combat_before_range') {
    const gs = decision.options.find((o) => o.kind === 'gain_strength')
    if (gs) {
      const bonus = gs.effects?.find((e) => e.kind === 'strength' && e.n != null)?.n
      const src = gs.card?.id != null ? cardDisplayName(gs.card.id) : null
      const gainText = bonus != null ? `gain +${bonus} strength` : 'gain strength'
      const tail = !inter.passOption
        ? ''
        : inter.usableHandIds.size > 0
          ? ', play cards, or pass'
          : ' or pass'
      return src
        ? `Before range — ${src}: ${gainText}${tail}`
        : `Before range — ${gainText}${tail}`
    }
    return inter.passOption
      ? 'Before range — play cards or pass'
      : 'Before range — choose combat option'
  }
  if (decision.window === 'combat_determine_range') {
    return inter.passOption
      ? 'Determine range — maneuver or pass'
      : 'Determine range — choose maneuver'
  }
  if (decision.window === 'combat_before_strikes') {
    return inter.passOption
      ? 'Before strikes — play cards or pass'
      : 'Before strikes — choose combat option'
  }
  if (decision.window === 'combat_press') {
    return inter.passOption
      ? 'Press to continue, or pass to end combat'
      : 'Mandatory press — press to continue combat'
  }
  if (decision.window === 'combat_end_of_round') {
    return inter.passOption
      ? 'End of round — play cards or pass'
      : 'End of round — resolve combat effect'
  }
  if (decision.window === 'combat_prevention_allocation') {
    return 'Allocate damage prevention'
  }
  if (decision.window === 'distribution') {
    return 'Distribute points'
  }
  if (!inter.passOption) {
    const contests = formatPendingMandatoryContests(decision, view)
    if (contests) return contests
    const mandatoryFallback = formatMandatoryWindowPrompt(decision)
    if (mandatoryFallback) return mandatoryFallback
  }
  if (decision.window === 'card_as_played') {
    const limbo = resolveLimboCard(view)
    if (limbo) {
      return `As played: ${cardDisplayName(limbo.id)}`
    }
  }
  if (decision.source?.id != null) {
    return cardDisplayName(decision.source.id)
  }
  if (
    inter.step === 'none' &&
    inter.passOption != null &&
    view &&
    !view.action &&
    !view.combat &&
    !view.referendum &&
    inter.usableCopies.size > 0 &&
    inter.usableHandIds.size === 0 &&
    inter.usableSlots.size === 0 &&
    (view.active !== viewerSeat || view.phase === 'unlock' || view.phase === 'discard')
  ) {
    const names: string[] = []
    for (const copy of inter.usableCopies) {
      const name = findCardByCopy(view, copy)?.name
      if (name && !names.includes(name)) names.push(name)
      if (names.length >= 2) break
    }
    if (names.length > 0) {
      return `Use ${names.join(' / ')} or pass`
    }
  }
  return null
}

export interface MandatoryPromptCue {
  badge: string
  sourceName: string | null
  cardId?: number
  text: string
}

function formatPendingMandatoryResolvers(
  decision: Decision,
  view: TableView | null,
): string | null {
  const entries: string[] = []
  for (const opt of decision.options) {
    if (opt.kind !== 'resolve_rider' && opt.kind !== 'resolve_printed') continue
    const cardName =
      opt.card?.id != null
        ? cardDisplayName(opt.card.id)
        : opt.card?.copy != null
          ? findCardByCopy(view, opt.card.copy)?.name ?? null
          : null
    const host =
      opt.card?.copy != null ? findAttachmentHost(view, opt.card.copy) : null
    const minionName =
      opt.minion != null ? findCardByCopy(view, opt.minion)?.name ?? null : null
    const base = cardName
      ? host
        ? `${cardName} on ${host.name}`
        : cardName
      : minionName
        ? `${minionName}'s effect`
        : null
    if (!base) continue
    const effSummary = formatEffectsSummary(opt.effects, view)
    const entry = effSummary ? `${base} (${effSummary})` : base
    if (!entries.includes(entry)) entries.push(entry)
  }
  if (entries.length === 0) return null
  if (entries.length <= 3) return `Resolve ${entries.join(', ')}`
  return `Resolve ${entries.slice(0, 3).join(', ')} (+${entries.length - 3} more)`
}

function formatPendingMandatoryContests(
  decision: Decision,
  view: TableView | null,
): string | null {
  const names: string[] = []
  let sawContest = false
  for (const opt of decision.options) {
    if (opt.kind !== 'pay_contest' && opt.kind !== 'yield_contest') continue
    sawContest = true
    const name =
      opt.card?.id != null
        ? cardDisplayName(opt.card.id)
        : opt.card?.copy != null
          ? findCardByCopy(view, opt.card.copy)?.name ?? null
          : opt.minion != null
            ? findCardByCopy(view, opt.minion)?.name ?? null
            : null
    if (name && !names.includes(name)) names.push(name)
  }
  if (!sawContest) return null
  if (names.length === 0) return 'Pay or yield contest'
  if (names.length <= 3) return `Pay or yield contest: ${names.join(', ')}`
  return `Pay or yield contest: ${names.slice(0, 3).join(', ')} (+${names.length - 3} more)`
}

function formatMandatoryWindowPrompt(decision: Decision): string | null {
  const w: Window = decision.window
  switch (w) {
    case 'discard_down':
      return 'Discard down to hand size'
    case 'discard_phase':
      return 'Discard a card from your hand'
    case 'action_exchange':
      return decision.options.some((o) => o.kind === 'discard')
        ? 'Discard a hand card to complete exchange'
        : 'Choose an ash heap card to exchange'
    case 'action_after_resolution': {
      const hasDamage = decision.options.some((o) => o.kind === 'take_damage_after_resolution')
      const hasTorpor = decision.options.some((o) => o.kind === 'torpor_after_resolution')
      if (hasDamage && hasTorpor) return 'Order after-resolution damage and torpor'
      if (hasDamage) return 'Take after-resolution damage'
      if (hasTorpor) return 'Go to torpor after resolution'
      return 'Resolve after-resolution effect'
    }
    case 'unlock_abilities':
      return 'Resolve unlock-phase effect'
    case 'master_phase':
      return 'Resolve master-phase effect'
    case 'minion_phase':
      return 'Take mandatory minion-phase action'
    case 'influence_transfers':
      return 'Resolve influence-phase effect'
    case 'phase_impulse':
      return 'Resolve phase-end effect'
    case 'action_as_announced':
      return 'Respond to announced action'
    case 'action_block':
      return 'Choose blocker or reaction'
    case 'action_blocks_declined':
      return 'Respond after blocks declined'
    case 'action_would_be_successful':
      return 'Respond before action resolves'
    case 'action_blocked':
      return 'Respond to blocked action'
    case 'action_after_combat':
      return 'Respond after combat'
    case 'torpor_block':
      return 'Block succeeded — diablerize or leave in torpor?'
    case 'rescue_cost':
      return 'Choose rescue blood split'
    case 'entry_effect':
      return 'Resolve entry effect'
    case 'block_toll':
      return 'Pay block toll or decline block'
    case 'distribution':
      return 'Distribute points'
    case 'blood_hunt_polling':
      return 'Cast blood hunt votes'
    case 'referendum_terms':
      return 'Choose referendum term'
    case 'referendum_polling':
      return 'Cast referendum votes'
    case 'action_terms':
      return 'Choose equipment to move'
    case 'library_search':
      return 'Search library for a card'
    case 'draw':
      return 'Choose where to draw from'
    case 'bottom_cards':
      return 'Put a card from your hand on bottom of library'
    case 'combat_before_range':
      return 'Before range — choose combat option'
    case 'combat_determine_range':
      return 'Determine range — choose maneuver'
    case 'combat_before_strikes':
      return 'Before strikes — choose combat option'
    case 'combat_strike':
      return 'Choose strike'
    case 'combat_before_resolution':
      return 'Before strike resolution — choose combat option'
    case 'combat_prevention':
      return 'Prevent combat damage'
    case 'combat_prevention_allocation':
      return 'Allocate damage prevention'
    case 'combat_additional_strikes':
      return 'Choose additional strike'
    case 'combat_press':
      return 'Mandatory press — press to continue combat'
    case 'combat_end_of_round':
      return 'End of round — resolve combat effect'
    case 'play_terms':
      return 'Choose terms'
    case 'rider_terms':
      return 'Pay required cost'
    case 'card_as_played':
      return 'Respond to played card'
    case 'resolution_choice':
      return 'Resolve effect choice'
    case 'unknown':
      return null
    default: {
      const _exhaustive: never = w
      return _exhaustive
    }
  }
}

function mandatoryWindowBadge(
  decision: Decision,
  hasPendingResolvers: boolean,
  hasPendingContests: boolean,
): string {
  if (decision.allocation) return 'ALLOCATE'
  if (
    decision.purpose === 'discard_chosen' ||
    decision.purpose === 'pursuit_discard' ||
    decision.purpose === 'discard_from_hand_of' ||
    decision.purpose === 'hand_card_away' ||
    decision.about?.detail === 'discard' ||
    decision.about?.detail === 'discard_any' ||
    decision.about?.detail === 'discard_same_name'
  ) {
    return 'DISCARD'
  }
  const w: Window = decision.window
  switch (w) {
    case 'discard_down':
      return 'DISCARD'
    case 'discard_phase':
      return hasPendingResolvers ? 'REQUIRED' : 'DISCARD'
    case 'action_exchange':
      return decision.options.some((o) => o.kind === 'discard') ? 'DISCARD' : 'CHOOSE'
    case 'distribution':
    case 'combat_prevention_allocation':
      return 'ALLOCATE'
    case 'combat_strike':
    case 'combat_additional_strikes':
      return 'STRIKE'
    case 'combat_press':
      return 'PRESS'
    case 'referendum_terms':
    case 'play_terms':
    case 'action_terms':
    case 'rider_terms':
    case 'rescue_cost':
    case 'torpor_block':
    case 'entry_effect':
    case 'block_toll':
    case 'library_search':
    case 'draw':
    case 'bottom_cards':
    case 'resolution_choice':
    case 'blood_hunt_polling':
    case 'referendum_polling':
    case 'action_as_announced':
    case 'action_block':
    case 'action_blocks_declined':
    case 'action_would_be_successful':
    case 'action_blocked':
    case 'action_after_combat':
    case 'card_as_played':
    case 'combat_before_range':
    case 'combat_determine_range':
    case 'combat_before_strikes':
    case 'combat_before_resolution':
    case 'combat_prevention':
    case 'combat_end_of_round':
      return hasPendingResolvers ? 'REQUIRED' : 'CHOOSE'
    case 'unlock_abilities':
      return !hasPendingResolvers && hasPendingContests ? 'CHOOSE' : 'REQUIRED'
    case 'master_phase':
    case 'minion_phase':
    case 'influence_transfers':
    case 'phase_impulse':
    case 'action_after_resolution':
    case 'unknown':
      return 'REQUIRED'
    default: {
      const _exhaustive: never = w
      return _exhaustive
    }
  }
}

export function getMandatoryPromptCue(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
  viewerSeat: number | null,
): MandatoryPromptCue | null {
  if (!decision || inter.passOption != null) return null
  const sourceName =
    decision.source?.id != null ? cardDisplayName(decision.source.id) : null
  const resolverIds = new Set<number>()
  const contestIds = new Set<number>()
  let hasPendingResolvers = false
  let hasPendingContests = false
  for (const opt of decision.options) {
    if (opt.kind === 'resolve_rider' || opt.kind === 'resolve_printed') {
      hasPendingResolvers = true
      const id =
        opt.card?.id ??
        (opt.card?.copy != null ? findCardByCopy(view, opt.card.copy)?.id ?? null : null) ??
        (opt.minion != null ? findCardByCopy(view, opt.minion)?.id ?? null : null)
      if (id != null) resolverIds.add(id)
    } else if (opt.kind === 'pay_contest' || opt.kind === 'yield_contest') {
      hasPendingContests = true
      const id =
        opt.card?.id ??
        (opt.card?.copy != null ? findCardByCopy(view, opt.card.copy)?.id ?? null : null) ??
        (opt.minion != null ? findCardByCopy(view, opt.minion)?.id ?? null : null)
      if (id != null) contestIds.add(id)
    }
  }
  const cardId =
    decision.source?.id ??
    (resolverIds.size === 1 ? [...resolverIds][0]! : null) ??
    (contestIds.size === 1 ? [...contestIds][0]! : null)
  const rawText = formatDecisionPrompt(decision, view, inter, viewerSeat)
  const cleaned = rawText ? stripLeadingSourcePrefix(rawText, sourceName) : null
  const text =
    cleaned && cleaned !== sourceName
      ? cleaned
      : formatMandatoryWindowPrompt(decision) ?? 'Choose an option'

  const badge = mandatoryWindowBadge(decision, hasPendingResolvers, hasPendingContests)
  return {
    badge,
    sourceName,
    ...(cardId != null ? { cardId } : {}),
    text,
  }
}
