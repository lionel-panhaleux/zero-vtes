import type {
  ActionKind,
  ActionStep,
  ActiveEffectView,
  Allocation,
  Card,
  Decision,
  DisciplineLevel,
  DueKind,
  Effect,
  Event,
  InPlayView,
  MinionView,
  Mode,
  OptionView,
  PlayView,
  ReferendumView,
  SlotRef,
  StatPart,
  Strike,
  TableView,
  Target,
  UnplayableActorCard,
  UnplayableCard,
  UnplayableCondition,
  UnplayableInPlay,
  UnplayableReason,
  VoteTotals,
  Window,
  ZoneRef,
} from '@krcg/zvtes-client'
import {
  formatClanId,
  getCard,
  resolveEffectiveDisciplines,
  stripCardMarkup,
  type KrcgCard,
} from '@krcg/vtes-card/core'
import {
  formatOrdinal,
  localizedCardName,
  localizedMinionName,
  t,
  tp,
} from '../i18n'
import {
  ACTION_KIND_KEYS,
  ACTION_STEP_KEYS,
  ACTIVE_EFFECT_KIND_KEYS,
  COMBAT_WINDOW_KEYS,
  DISCIPLINE_KEYS,
  CARD_TYPE_KEYS,
  DUE_KIND_KEYS,
  DUE_KIND_REQUIRED_KEYS,
  TITLE_ID_KEYS,
  UNPLAYABLE_CONDITION_KEYS,
  UNPLAYABLE_REASON_KEYS,
  UNPLAYABLE_SUBTYPE_KEYS,
  formatActiveEffectScope,
  formatCardType,
  formatDiscipline,
  formatExpectedWindow,
  formatPhase,
  formatSect,
  formatStatSourceKind,
  formatStrikeKind,
  formatValue,
  formatZone,
  formatZoneLower,
  type CombatWindow,
} from '../i18n/enums'
import { seatLetter } from './seating'

export function formatDisciplineName(code: string | null | undefined): string {
  return formatDiscipline(code)
}

export function optionDisciplineIcons(opt: OptionView): DisciplineLevel[] {
  if (opt.mode?.disciplines && opt.mode.disciplines.length > 0) {
    return opt.mode.disciplines
  }
  if (
    (opt.kind === 'choose_discipline' || opt.kind === 'slot') &&
    opt.value &&
    DISCIPLINE_KEYS[opt.value.toLowerCase()]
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
  shortZoneLabel: string
  zoneKind: string | null
  label: string
  badgeCount: number | null
  modePills?: ModePill[]
}

export interface SearchDisplayGroup {
  key: string
  zone: string | null
  seat: number | null
  label: string
  cardCount: number
  items: SearchDisplayItem[]
}

export interface SearchDisplay {
  totalCards: number
  matchingCards: number
  showFilter: boolean
  multiZone: boolean
  groups: SearchDisplayGroup[]
  items: SearchDisplayItem[]
}

export interface SearchStepBadge {
  step: string
  destination: string
  tone: 'hand' | 'library'
}

export function getSearchStepBadge(decision: Decision | null): SearchStepBadge | null {
  if (!decision || decision.purpose !== 'ashur_picks') return null
  if (decision.about?.detail === 'to_library') {
    const n = decision.about.n
    return {
      step: t('search.ashur.stepLibrary'),
      destination:
        n != null
          ? t('search.ashur.destLibraryN', { cards: tp('unit.card', n) })
          : t('search.ashur.destLibrary'),
      tone: 'library',
    }
  }
  return {
    step: t('search.ashur.stepHand'),
    destination: t('search.ashur.destHand'),
    tone: 'hand',
  }
}

export const SEARCH_EXPAND_THRESHOLD = 6

const SEARCH_ZONE_ORDER: Record<string, number> = {
  hand: 0,
  library: 1,
  ash_heap: 2,
  crypt: 3,
  uncontrolled: 4,
}

function searchZoneGroupKey(zone: ZoneRef | null | undefined, fallback: string): string {
  return zone ? `${zone.seat}:${zone.zone}` : `label:${fallback}`
}

function formatSearchZoneHeading(
  zone: ZoneRef | null | undefined,
  fallback: string,
  viewerSeat: number | null,
): string {
  if (!zone) return fallback
  const zName = formatZone(zone.zone)
  if (viewerSeat != null && zone.seat === viewerSeat) return zName
  return `${seatLetter(zone.seat)} ${zName}`
}

export function buildSearchDisplay(
  candidates: readonly SearchCandidate[],
  query = '',
  viewerSeat: number | null = null,
): SearchDisplay {
  const totalCards = candidates.reduce((sum, c) => sum + Math.max(1, c.count), 0)
  const distinctZones = new Set(
    candidates.map((c) => searchZoneGroupKey(c.zone, c.zoneLabel)),
  )
  const multiZone = distinctZones.size > 1
  const showFilter = totalCards >= SEARCH_EXPAND_THRESHOLD
  const q = showFilter ? query.trim().toLowerCase() : ''
  const matching = q
    ? candidates.filter((c) => c.label.toLowerCase().includes(q))
    : candidates
  const matchingCards = matching.reduce((sum, c) => sum + Math.max(1, c.count), 0)
  const items: SearchDisplayItem[] = []
  for (const c of matching) {
    const count = Math.max(1, c.count)
    const shortZoneLabel = formatSearchZoneHeading(c.zone, c.zoneLabel, viewerSeat)
    const zoneKind = c.zone?.zone ?? null
    if (!showFilter && count > 1) {
      for (let i = 0; i < count; i++) {
        items.push({
          key: `${c.option.index}-${i}`,
          option: c.option,
          cardId: c.cardId,
          copy: c.copy,
          zone: c.zone ?? null,
          zoneLabel: c.zoneLabel,
          shortZoneLabel,
          zoneKind,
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
        shortZoneLabel,
        zoneKind,
        label: c.label,
        badgeCount: count > 1 ? count : null,
        modePills: c.modePills,
      })
    }
  }
  const groupMap = new Map<string, SearchDisplayGroup>()
  for (const item of items) {
    const gKey = searchZoneGroupKey(item.zone, item.zoneLabel)
    let group = groupMap.get(gKey)
    if (!group) {
      group = {
        key: gKey,
        zone: item.zoneKind,
        seat: item.zone?.seat ?? null,
        label: item.shortZoneLabel,
        cardCount: 0,
        items: [],
      }
      groupMap.set(gKey, group)
    }
    group.items.push(item)
    group.cardCount += item.badgeCount ?? 1
  }
  const groups = [...groupMap.values()]
  if (multiZone) {
    groups.sort((a, b) => {
      const aRank = a.zone != null ? (SEARCH_ZONE_ORDER[a.zone] ?? 9) : 10
      const bRank = b.zone != null ? (SEARCH_ZONE_ORDER[b.zone] ?? 9) : 10
      if (aRank !== bRank) return aRank - bRank
      return (a.seat ?? 99) - (b.seat ?? 99)
    })
  }
  return { totalCards, matchingCards, showFilter, multiZone, groups, items }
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

function collectOwnTorporCopies(
  view: TableView | null,
  seat: number | null | undefined,
): Set<number> {
  const copies = new Set<number>()
  if (!view || seat == null) return copies
  const s = view.seats.find((sv) => sv.seat === seat)
  if (!s) return copies
  for (const m of s.torpor) {
    if (m.card.copy != null) copies.add(m.card.copy)
  }
  return copies
}

function collectOwnInPlayCopies(
  view: TableView | null,
  seat: number | null | undefined,
): Set<number> {
  const copies = new Set<number>()
  if (!view || seat == null) return copies
  const s = view.seats.find((sv) => sv.seat === seat)
  if (!s) return copies
  for (const ip of s.in_play) {
    if (ip.card.copy != null) copies.add(ip.card.copy)
  }
  return copies
}

function isOwnPermanentPureBurnOption(
  opt: OptionView,
  view: TableView | null,
  seat?: number | null,
  ownInPlayCopies?: Set<number>,
): boolean {
  if (opt.kind !== 'use_ability' || opt.target != null) return false
  const boardCopy = isBoardCardOption(opt)
  if (boardCopy == null) return false
  const own = ownInPlayCopies ?? collectOwnInPlayCopies(view, seat ?? view?.viewer)
  if (!own.has(boardCopy)) return false
  const effects = opt.effects ?? []
  if (!effects.some((e) => e.kind === 'action' && e.action === 'burn_card')) {
    return false
  }
  let hasSelfBurn = false
  for (const e of effects) {
    if (
      e.kind === 'burn' &&
      !e.cost &&
      !e.detail &&
      (e.on == null || e.on === 'card') &&
      (e.copy == null || e.copy === boardCopy)
    ) {
      hasSelfBurn = true
      continue
    }
    if (e.cost) continue
    if (e.kind === 'action' && e.action === 'burn_card') continue
    if (e.kind === 'stealth') continue
    if (e.kind === 'damage' && e.on === 'acting') continue
    return false
  }
  return hasSelfBurn
}

function isEquipFromOption(opt: OptionView): boolean {
  return opt.kind === 'take_action' && opt.action === 'equip_from'
}

function isRescueOption(opt: OptionView): boolean {
  return opt.kind === 'take_action' && opt.action === 'rescue'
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
    } else if (stage.cardCopy != null) {
      if (opt.card?.from !== stage.cardCopy || opt.card?.id !== stage.cardId) {
        return false
      }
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
    if (
      stage.cardId == null &&
      stage.zone == null &&
      (isHandCardOption(opt) || isNonHandPlayOption(opt))
    ) {
      return false
    }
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
          return {
            id: m.card.id ?? null,
            name: localizedMinionName(m.card.id, m.name, m.card.numbered),
            seat: s.seat,
            zone,
            minion: m,
          }
        }
        for (const c of m.cards) {
          if (c.card.copy === copy) {
            return {
              id: c.card.id ?? null,
              name: localizedCardName(c.card.id),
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
          name: localizedCardName(c.card.id),
          seat: s.seat,
          zone: 'in_play',
        }
      }
    }
    for (const u of s.uncontrolled) {
      if (u.card.copy === copy) {
        return {
          id: u.card.id ?? null,
          name: localizedCardName(u.card.id, t('card.uncontrolled')),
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
          return {
            minion: m,
            name: localizedMinionName(m.card.id, m.name, m.card.numbered),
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
      label: isViewer ? t('seat.youCaps') : t('seat.label', { seat: seatLetter(a.bleed_target) }),
      shortLabel: isViewer ? t('seat.youCaps') : seatLetter(a.bleed_target),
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
      label: isViewer ? t('seat.youCaps') : t('seat.label', { seat: seatLetter(a.target.seat) }),
      shortLabel: isViewer ? t('seat.youCaps') : seatLetter(a.target.seat),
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

export function resolvePlaySlotLabel(
  slot: SlotRef,
  view: TableView | null,
  viewerSeat: number | null,
): string {
  const seatView = view?.seats.find((s) => s.seat === slot.seat)
  const entry = seatView?.uncontrolled[slot.slot]
  if (entry?.card.id != null) {
    return localizedCardName(entry.card.id, t('card.uncontrolled'))
  }
  if (slot.seat === viewerSeat) {
    return t('playTerm.yourUncontrolledSlot', { n: slot.slot + 1 })
  }
  return t('playTerm.uncontrolledSlot', {
    seat: seatLetter(slot.seat),
    n: slot.slot + 1,
  })
}

export function resolvePlayTarget(
  play: PlayView | null | undefined,
  view: TableView | null,
  viewerSeat: number | null,
): ActionTargetInfo | null {
  if (!play) return null
  if (play.target?.kind === 'seat') {
    const isViewer = play.target.seat === viewerSeat
    return {
      label: isViewer ? t('seat.youCaps') : t('seat.label', { seat: seatLetter(play.target.seat) }),
      shortLabel: isViewer ? t('seat.youCaps') : seatLetter(play.target.seat),
      alert: isViewer && play.seat !== viewerSeat,
      cardId: null,
      copy: null,
      minion: null,
      inTorpor: false,
    }
  }
  if (play.target?.kind === 'card') {
    const found = findCardByCopy(view, play.target.copy)
    const baseName = found?.name ?? `#${play.target.copy}`
    const inTorpor = found?.zone === 'torpor' || found?.zone === 'incapacitated'
    const label = found
      ? found.seat != null && found.seat !== viewerSeat
        ? `${found.name} (${seatLetter(found.seat)})`
        : found.name
      : baseName
    return {
      label,
      shortLabel: baseName,
      alert: found?.seat === viewerSeat && play.seat !== viewerSeat,
      cardId: found?.id ?? null,
      copy: play.target.copy,
      minion: found?.minion ?? null,
      inTorpor,
    }
  }
  if (play.slot != null) {
    const slotLabel = resolvePlaySlotLabel(play.slot, view, viewerSeat)
    const entry = view?.seats.find((s) => s.seat === play.slot!.seat)?.uncontrolled[play.slot.slot]
    return {
      label: slotLabel,
      shortLabel: slotLabel,
      alert: play.slot.seat === viewerSeat && play.seat !== viewerSeat,
      cardId: entry?.card.id ?? null,
      copy: entry?.card.copy ?? null,
      minion: null,
      inTorpor: false,
    }
  }
  return null
}

export function formatPlayedTerms(
  play: PlayView | null | undefined,
  view: TableView | null,
  viewerSeat: number | null,
): ReferendumTermChip[] {
  if (!play) return []
  const chips: ReferendumTermChip[] = []
  const detail = play.detail ?? null

  if (play.actor != null) {
    const found = findCardByCopy(view, play.actor)
    const actor = found?.name ?? `#${play.actor}`
    chips.push({ label: t('playTerm.byActor', { actor }), tone: 'card', alert: false })
  }

  if (play.x != null) {
    const n = play.x
    let label: string
    switch (detail) {
      case 'blood_range':
      case 'up_to_target_blood':
      case 'x_blood':
      case 'blood_on_target':
      case 'chosen_blood':
      case 'life_from_target':
      case 'actor_gain':
      case 'command_picks':
      case 'ash_heap_vampire':
      case 'name_played_combat':
        label = t('effect.blood.costN', { n })
        break
      case 'equipment':
        label = t('playTerm.xBloodPaid', { n })
        break
      case 'x_pool':
      case 'boon_pool':
      case 'steal_pool':
        label = tp('playTerm.xPool', n)
        break
      case 'x_counters':
        label = tp('unit.counter', n)
        break
      case 'x_convictions':
        label = tp('playTerm.xConviction', n)
        break
      case 'x_held':
        label = t('playTerm.xLocked', { n })
        break
      case 'x_hand_cards':
      case 'hand_cards':
      case 'x_animals_in_hand':
      case 'hand_to_bottom':
      case 'discard_at_random':
        label = tp('unit.card', n)
        break
      case 'x_own_ash_cards':
        label = tp('unit.ashCard', n)
        break
      case 'up_to_margin':
        label = t('playTerm.xBloodToPool', { n })
        break
      case 'target_capacity':
        label = t('deck.preview.capacity', { n })
        break
      case 'copies_controlled':
        label = tp('unit.copy', n)
        break
      default:
        label = t('playTerm.xEq', { n })
        break
    }
    chips.push({ label, tone: 'alloc', alert: false })
  }

  if (play.minions && play.minions.length > 0) {
    const pts = play.points ?? []
    const hasPts = pts.length === play.minions.length
    let alert = false
    const names = play.minions.map((copy, idx) => {
      const found = findCardByCopy(view, copy)
      if (found?.seat === viewerSeat && play.seat !== viewerSeat) alert = true
      const base = found?.name ?? `#${copy}`
      return hasPts ? `${base} (${pts[idx]})` : base
    })
    const joined = names.join(', ')
    let label: string
    switch (detail) {
      case 'black_hand_vampire':
        label = t('playTerm.blackHand', { names: joined })
        break
      case 'second_unblockable_non_bleed':
        label = t('playTerm.unblockable', { names: joined })
        break
      case 'second_chosen':
      case 'second_target':
      case 'optional_second_target':
        label = t('playTerm.secondTarget', { names: joined })
        break
      case 'hold_target':
      case 'card_destination':
        label = t('playTerm.recipient', { names: joined })
        break
      case 'contested_vampire':
        label = t('playTerm.contested', { names: joined })
        break
      default:
        label = t('playTerm.chosen', { names: joined })
        break
    }
    chips.push({ label, tone: 'target', alert })
  }

  if (play.slots && play.slots.length > 0) {
    const alert = play.slots.some((s) => s.seat === viewerSeat && play.seat !== viewerSeat)
    const names = play.slots.map((s) => resolvePlaySlotLabel(s, view, viewerSeat)).join(', ')
    chips.push({ label: t('playTerm.chosen', { names }), tone: 'target', alert })
  }

  if (play.cards && play.cards.length > 0) {
    let alert = false
    const names = play.cards
      .map((c) => {
        if (c.copy != null) {
          const found = findCardByCopy(view, c.copy)
          if (found?.seat === viewerSeat && play.seat !== viewerSeat) alert = true
          if (found) return found.name
        }
        return c.id != null ? localizedCardName(c.id) : t('card.generic')
      })
      .join(', ')
    const withSeat =
      play.term_seat != null
        ? t('playTerm.ashOf', { names, seat: seatLetter(play.term_seat) })
        : names
    let label: string
    switch (detail) {
      case 'burn_named':
        label = t('playTerm.burn', { names: withSeat })
        break
      case 'name_card':
      case 'named_referendum':
        label = t('playTerm.named', { names: withSeat })
        break
      case 'equipment':
      case 'put_in_play':
        label = t('playTerm.fromHand', { names: withSeat })
        break
      case 'contested_card':
        label = t('playTerm.contested', { names: withSeat })
        break
      default:
        label = withSeat
        break
    }
    chips.push({ label, tone: 'card', alert })
  }

  if (play.discipline) {
    chips.push({
      label: formatDisciplineName(play.discipline),
      tone: 'card',
      alert: false,
    })
  }
  if (play.clan) {
    chips.push({
      label: formatClanId(play.clan),
      tone: 'card',
      alert: false,
    })
  }

  return chips
}

export function isAsPlayedTargetSlot(
  slot: SlotRef,
  decision: Decision | null | undefined,
): boolean {
  if (decision?.window !== 'card_as_played' || !decision.play) return false
  const p = decision.play
  if (p.slot && p.slot.seat === slot.seat && p.slot.slot === slot.slot) return true
  return (p.slots ?? []).some((s) => s.seat === slot.seat && s.slot === slot.slot)
}

export function isAsPlayedTargetSeat(
  seat: number,
  decision: Decision | null | undefined,
): boolean {
  if (decision?.window !== 'card_as_played' || !decision.play) return false
  return decision.play.target?.kind === 'seat' && decision.play.target.seat === seat
}

export function getCardRim(
  copy: number | null | undefined,
  inter: InteractionHighlights,
  view: TableView | null,
  decision?: Decision | null,
): CardRim {
  if (copy == null) return 'none'
  if (inter.stagedCopy === copy) return 'staged'
  if (!inter.hasStage && inter.sourceCopy === copy) return 'staged'
  if (inter.candidateCopies.has(copy)) return 'candidate'
  if (inter.step === 'none' && inter.blockCopies.has(copy)) return 'block'
  if (inter.step === 'none' && inter.usableCopies.has(copy)) {
    return inter.lowImpactCopies.has(copy) ? 'low-impact' : 'usable'
  }
  if (decision?.window === 'card_as_played' && decision.play != null) {
    const p = decision.play
    if (p.target?.kind === 'card' && p.target.copy === copy) return 'target'
    if (p.minions?.includes(copy)) return 'target'
    if (p.cards?.some((c) => c.copy === copy)) return 'target'
  }
  const actTarget = view?.action?.target
  if (actTarget?.kind === 'card' && actTarget.copy === copy) return 'target'
  if (view?.referendum?.terms?.cards?.includes(copy)) {
    return 'target'
  }
  return 'none'
}

export function getHiddenAttachmentRim(
  hiddenAtts: readonly InPlayView[],
  rimForCopy: (copy: number | null | undefined) => CardRim,
): Exclude<CardRim, 'block'> {
  let best: Exclude<CardRim, 'block'> = 'none'
  for (const att of hiddenAtts) {
    const r = rimForCopy(att.card.copy)
    if (r === 'staged') return 'staged'
    if (r === 'candidate') best = 'candidate'
    else if (r === 'usable' && (best === 'none' || best === 'low-impact' || best === 'target')) {
      best = 'usable'
    } else if (r === 'target' && (best === 'none' || best === 'low-impact')) {
      best = 'target'
    } else if (r === 'low-impact' && best === 'none') {
      best = 'low-impact'
    }
  }
  return best
}

export function handCardKey(card: Card, idx: number): string {
  return card.copy != null ? `c-${card.copy}` : `h-${card.id ?? 'x'}-${idx}`
}

export interface HandOrderEntry {
  key: string
  copy: number | null
  id: number | null
}

export interface OrderedHandCard {
  card: Card
  handIdx: number
  key: string
}

export interface HandDropTarget {
  key: string
  placeAfter: boolean
}

export interface HandSlotBounds {
  key: string
  left: number
  right: number
}

function nextSyntheticHandKey(usedKeys: Set<string>, id: number | null): string {
  const prefix = `s-${id ?? 'x'}-`
  let n = 0
  while (usedKeys.has(`${prefix}${n}`)) n++
  const key = `${prefix}${n}`
  usedKeys.add(key)
  return key
}

export function toHandOrderEntries(
  ordered: readonly OrderedHandCard[],
): HandOrderEntry[] {
  return ordered.map((item) => ({
    key: item.key,
    copy: item.card.copy ?? null,
    id: item.card.id ?? null,
  }))
}

export function reconcileHandOrder(
  prevOrder: readonly HandOrderEntry[],
  hand: readonly Card[],
): OrderedHandCard[] {
  const used = new Array<boolean>(hand.length).fill(false)
  const copyBuckets = new Map<number, number[]>()
  for (let i = 0; i < hand.length; i++) {
    const c = hand[i]!.copy
    if (c != null) {
      let bucket = copyBuckets.get(c)
      if (!bucket) {
        bucket = []
        copyBuckets.set(c, bucket)
      }
      bucket.push(i)
    }
  }

  const preMatched = new Map<number, number>()
  const reservedIndices = new Set<number>()
  for (let p = 0; p < prevOrder.length; p++) {
    const entry = prevOrder[p]!
    if (entry.copy == null) continue
    const bucket = copyBuckets.get(entry.copy)
    if (!bucket) continue
    const idx = bucket.find((i) => !reservedIndices.has(i))
    if (idx !== undefined) {
      preMatched.set(p, idx)
      reservedIndices.add(idx)
    }
  }

  const usedKeys = new Set<string>()
  const out: OrderedHandCard[] = []

  for (let p = 0; p < prevOrder.length; p++) {
    const entry = prevOrder[p]!
    if (entry.copy != null) {
      const idx = preMatched.get(p)
      if (idx === undefined || used[idx]) continue
      used[idx] = true
      const card = hand[idx]!
      const key = usedKeys.has(entry.key)
        ? nextSyntheticHandKey(usedKeys, card.id ?? null)
        : entry.key
      usedKeys.add(key)
      out.push({ card, handIdx: idx, key })
    } else {
      let idx = -1
      for (let i = 0; i < hand.length; i++) {
        if (used[i] || reservedIndices.has(i)) continue
        if ((hand[i]!.id ?? null) === entry.id) {
          idx = i
          break
        }
      }
      if (idx === -1) continue
      used[idx] = true
      const card = hand[idx]!
      const preferred = card.copy != null ? `c-${card.copy}` : entry.key
      const key = usedKeys.has(preferred)
        ? nextSyntheticHandKey(usedKeys, card.id ?? null)
        : preferred
      usedKeys.add(key)
      out.push({ card, handIdx: idx, key })
    }
  }

  for (let i = 0; i < hand.length; i++) {
    if (used[i]) continue
    const card = hand[i]!
    const preferred = card.copy != null ? `c-${card.copy}` : null
    const key =
      preferred != null && !usedKeys.has(preferred)
        ? preferred
        : nextSyntheticHandKey(usedKeys, card.id ?? null)
    usedKeys.add(key)
    out.push({ card, handIdx: i, key })
  }

  return out
}

export function reorderHandOrder(
  order: readonly HandOrderEntry[],
  fromKey: string,
  targetKey: string,
  placeAfter: boolean,
): HandOrderEntry[] {
  if (fromKey === targetKey) return [...order]
  const fromIdx = order.findIndex((e) => e.key === fromKey)
  const rawTargetIdx = order.findIndex((e) => e.key === targetKey)
  if (fromIdx === -1 || rawTargetIdx === -1) return [...order]
  if (
    (rawTargetIdx === fromIdx + 1 && !placeAfter) ||
    (rawTargetIdx === fromIdx - 1 && placeAfter)
  ) {
    return [...order]
  }
  const next = [...order]
  const [moved] = next.splice(fromIdx, 1)
  const targetIdx = next.findIndex((e) => e.key === targetKey)
  if (targetIdx === -1 || !moved) return [...order]
  next.splice(placeAfter ? targetIdx + 1 : targetIdx, 0, moved)
  return next
}

export function resolveHandRowDropTarget(
  clientX: number,
  slots: readonly HandSlotBounds[],
  draggingKey: string,
): HandDropTarget | null {
  if (slots.length <= 1) return null
  const fromIdx = slots.findIndex((s) => s.key === draggingKey)
  if (fromIdx === -1) return null

  const accept = (targetIdx: number, placeAfter: boolean): HandDropTarget | null => {
    if (
      targetIdx === fromIdx ||
      (targetIdx === fromIdx + 1 && !placeAfter) ||
      (targetIdx === fromIdx - 1 && placeAfter)
    ) {
      return null
    }
    return { key: slots[targetIdx]!.key, placeAfter }
  }

  if (clientX <= slots[0]!.left) {
    return accept(0, false)
  }
  const lastIdx = slots.length - 1
  if (clientX >= slots[lastIdx]!.right) {
    return accept(lastIdx, true)
  }

  for (let i = 0; i < slots.length; i++) {
    const slot = slots[i]!
    if (clientX >= slot.left && clientX <= slot.right) {
      const mid = (slot.left + slot.right) / 2
      return accept(i, clientX >= mid)
    }
    if (i < lastIdx && clientX > slot.right && clientX < slots[i + 1]!.left) {
      return accept(i, true)
    }
  }
  return null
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

export function hasContinueActionDecision(decision: Decision | null | undefined): boolean {
  return (
    decision?.window === 'action_after_resolution' &&
    decision.options.some((o) => o.kind === 'continue_action')
  )
}

export function formatActionStep(step: string, decision?: Decision | null): string {
  if (hasContinueActionDecision(decision)) {
    return t('actionStep.continueAvailable')
  }
  const key = ACTION_STEP_KEYS[step as ActionStep]
  return key ? t(key) : step.replace(/_/g, ' ')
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
  decision?: Decision | null,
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
    step: formatActionStep(a.step, decision),
  }
}

export function resolveActionLabel(view: TableView | null): string {
  if (!view?.action) return ''
  if (view.action.card?.id != null) return localizedCardName(view.action.card.id)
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
  const key = ACTION_KIND_KEYS[kind as ActionKind]
  return key ? t(key) : kind.replace(/_/g, ' ')
}

function capitalizeFirst(s: string): string {
  if (!s) return s
  return s[0]!.toUpperCase() + s.slice(1)
}

export function formatValueId(value: string | null | undefined): string {
  return formatValue(value)
}

function formatStrikeShort(s: Strike | null | undefined): string {
  if (!s) return t('strike.generic')
  const agg = s.aggravated ? ` ${t('strike.aggTag')}` : ''
  const rng = s.ranged ? ` ${t('strike.rangedTag')}` : ''
  switch (s.kind) {
    case 'hand':
      return s.n != null
        ? `${t('strike.handN', { n: s.n })}${agg}`
        : `${t('strike.hand')}${agg}`
    case 'melee':
      return s.n != null
        ? `${t('strike.meleeN', { n: s.n })}${agg}`
        : `${t('strike.melee')}${agg}`
    case 'damage':
      return s.n != null
        ? t('strike.damageN', { n: s.n, flags: `${rng}${agg}` })
        : t('strike.damage', { flags: `${rng}${agg}` })
    case 'dodge':
      return t('strike.dodge')
    case 'combat_ends':
      return t('strike.combatEnds')
    case 'steal_blood':
      return s.n != null
        ? t('strike.stealBloodN', { n: s.n })
        : t('strike.stealBlood')
    default:
      return capitalizeFirst(formatStrikeKind(s.kind))
  }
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
        ? localizedCardName(e.card)
        : null

  switch (e.kind) {
    case 'action':
      if (d === 'discard_phase') {
        return n < 0 ? t('effect.action.discardPhaseNeg') : t('effect.action.discardPhasePos')
      }
      if (d === 'master_phase') {
        return n > 0 ? t('effect.action.masterPhasePos') : t('effect.action.masterPhase')
      }
      if (d === 'out_of_turn_master') return t('effect.action.outOfTurnMaster')
      if (d === 'continue_after_resolution') return t('effect.action.continueAfterResolution')
      if (d === 'any_action') return t('effect.action.anyAction')
      if (d === 'play_library_aim') return t('effect.action.playLibraryAim')
      return e.action && e.action !== 'card' && e.action !== 'ability'
        ? formatActionKind(e.action)
        : t('effect.action.default')
    case 'transfers':
      if (d === 'none_next_influence') return t('effect.transfers.noneNext')
      return n < 0
        ? tp('unit.transfer', a)
        : t('effect.transfers.plus', { transfers: tp('unit.transfer', n) })
    case 'pool':
      if (d === 'from_counter') return t('effect.pool.fromCounter')
      if (d === 'all_counters') return t('effect.pool.allCounters')
      if (d === 'from_blood') return t('effect.pool.fromBlood', { n })
      if (d === 'allocated') return t('effect.pool.allocated')
      if (e.cost && e.x) return t('effect.pool.payX')
      if (e.cost) return t('effect.pool.payN', { n: a })
      if (e.when === 'successful') return t('effect.pool.gainIfSuccessful', { n })
      if (on === 'prey' && n < 0) return t('effect.pool.preyLoss', { n: a })
      return n < 0 ? t('effect.pool.burnN', { n: a }) : t('effect.pool.gainN', { n })
    case 'blood':
      if (d === 'to_pool') {
        return a > 1 ? t('effect.blood.toPoolN', { n: a }) : t('effect.blood.toPoolOne')
      }
      if (d === 'from_pool') {
        return a > 1 ? t('effect.blood.fromPoolN', { n: a }) : t('effect.blood.fromPoolOne')
      }
      if (d === 'from_host') return t('effect.blood.fromHost', { n })
      if (d === 'from_target') {
        return e.x ? t('effect.blood.stealX') : t('effect.blood.stealN', { n })
      }
      if (d === 'to_start') return t('effect.blood.toStart')
      if (d === 'per_hostage') return t('effect.blood.perHostage')
      if (d === 'two_oldest') return t('effect.blood.twoOldest')
      if (d === 'from_counter') return t('effect.blood.fromCounter')
      if (d === 'all_counters') return t('effect.blood.allCounters')
      if (d === 'ash_ally') return t('effect.blood.gainN', { n })
      if (d === 'ash_ally_unlock') return t('effect.blood.ashAllyUnlock', { n })
      if (d === 'target_host') return t('effect.blood.hostLoss', { n: a })
      if (d === 'each_ready_vampire') return t('effect.blood.eachReadyLoss', { n: a })
      if (d === 'own_clan') return t('effect.blood.ownClan')
      if (d === 'own_anarch') return t('effect.blood.ownAnarch')
      if (d === 'others') return t('effect.blood.others')
      if (d === 'circle_move') return t('effect.blood.circleMove')
      if (d === 'to_clan') return t('effect.blood.moveN', { n: a })
      if (d === 'uncontrolled_to_pool') return t('effect.blood.uncontrolledToPool')
      if (d === 'hunt_bonus') return t('effect.blood.huntBonus', { n })
      if (d === 'host_burns') return t('effect.blood.hostLoss', { n: a })
      if (d === 'host' && on === 'target') {
        return n < 0 ? t('effect.blood.hostLoss', { n: a }) : t('effect.blood.hostGain', { n })
      }
      if (e.cost && e.x) return t('effect.blood.burnX')
      if (e.cost) return t('effect.blood.costN', { n: a })
      if (on === 'uncontrolled') return t('effect.blood.onUncontrolled', { n })
      if (on === 'card') return t('effect.blood.onCard', { n })
      return n < 0 ? t('effect.blood.lossN', { n: a }) : t('effect.blood.gainN', { n })
    case 'life':
      if (d === 'ash_ally') return t('effect.life.gainN', { n })
      return n < 0 ? t('effect.life.lossN', { n: a }) : t('effect.life.gainN', { n })
    case 'steal':
      if (d === 'pool') return n > 0 ? t('effect.steal.poolN', { n }) : t('effect.steal.pool')
      if (d === 'ally') return t('effect.steal.ally')
      if (d === 'card') return t('effect.steal.card')
      if (d === 'location') return t('effect.steal.location')
      if (d === 'control' || d === 'take_control') return t('effect.steal.takeControl')
      if (d === 'vampire') return t('effect.steal.vampire')
      return n > 0 ? t('effect.steal.bloodN', { n }) : t('effect.steal.default')
    case 'burn':
      if (d === 'conviction') return t('effect.burn.conviction', { n })
      if (d === 'edge') return t('effect.burn.edge')
      if (d === 'library_top') return t('effect.burn.libraryTop', { n })
      if (d === 'own_locations_for_pool') return t('effect.burn.ownLocationsForPool')
      if (d === 'copies') return t('effect.burn.copies')
      if (d === 'unless_pool') return t('effect.burn.unlessPool', { n })
      if (d === 'ally') return t('effect.burn.ally')
      if (d === 'retainer') return t('effect.burn.retainer')
      if (d === 'all_boons') return t('effect.burn.allBoons')
      if (d === 'hand_at_random') return t('effect.burn.handAtRandom', { n })
      if (on === 'card') return t('effect.burn.card')
      if (d === 'card') return t('effect.burn.card')
      return targetName ? t('effect.burn.named', { target: targetName }) : t('effect.burn.target')
    case 'stealth':
      if (d === 'on_hunts') return t('effect.stealth.onHunts', { n })
      if (d === 'next_action') return t('effect.stealth.nextAction', { n })
      if (d === 'burn_blood') return t('effect.stealth.burnBlood')
      if (d === 'named_pays') return t('effect.stealth.namedPays')
      return n < 0 ? t('effect.stealth.lossN', { n: a }) : t('effect.stealth.gainN', { n })
    case 'intercept':
      if (d === 'burn_blood') return t('effect.intercept.burnBlood')
      return e.x ? t('effect.intercept.plusX') : t('effect.intercept.plusN', { n })
    case 'strike':
      if (d === 'commit') return t('effect.strike.commit')
      if (d === 'additional') return t('effect.strike.additional', { n })
      if (d === 'aggravated_hands') return t('effect.strike.aggravatedHands')
      if (d === 'retainer_weapon') return t('effect.strike.retainerWeapon')
      return formatStrikeShort(e.strike)
    case 'damage':
      if (d === 'weapon_strike') return t('effect.damage.weaponStrike', { n })
      if (d === 'opponent_strength') return t('effect.damage.opponentStrength')
      if (d === 'environmental') return t('effect.damage.environmental', { n })
      if (d === 'after_prevention') return t('effect.damage.afterPrevention', { n })
      if (d === 'per_counter') return t('effect.damage.perCounter')
      if (d === 'by_votes') return t('effect.damage.byVotes')
      return t('effect.damage.n', { n })
    case 'strength':
      if (d === 'by_votes') return t('effect.strength.byVotes')
      return t('effect.strength.plusN', { n })
    case 'prevent':
      if (d === 'guns') return t('effect.prevent.guns', { n })
      if (d === 'not_guns') return t('effect.prevent.notGuns', { n })
      if (d === 'non_aggravated') return t('effect.prevent.nonAgg', { n })
      if (d === 'aggravated_to_normal') return t('effect.prevent.aggToNormal', { n })
      if (d === 'heal_aggravated') return t('effect.prevent.healAgg', { n })
      if (d === 'mend_aggravated') return t('effect.prevent.mendAgg')
      if (d === 'mend_damage') return t('effect.prevent.mendDamage')
      if (d === 'strike') return t('effect.prevent.strike', { n })
      if (d === 'strike_all') return t('effect.prevent.strikeAll')
      if (d === 'strike_non_aggravated') return t('effect.prevent.nonAgg', { n })
      if (d === 'x_plus') return t('effect.prevent.xPlus', { n })
      if (d === 'beyond_first') return t('effect.prevent.beyondFirst')
      if (d === 'beyond_first_non_aggravated') return t('effect.prevent.beyondFirstNonAgg')
      return e.x ? t('effect.prevent.x') : t('effect.prevent.n', { n })
    case 'immune':
      return d === 'strike' ? t('effect.immune.strike') : t('effect.immune.effects')
    case 'press':
      if (d === 'continue') return t('effect.press.continue')
      if (d === 'end') return t('effect.press.end')
      return t('effect.press.default')
    case 'maneuver':
      if (d === 'optional') return t('effect.maneuver.optional')
      if (e.range === 'long') return t('effect.maneuver.long')
      if (e.range === 'close') return t('effect.maneuver.close')
      return t('effect.maneuver.default')
    case 'range':
      return e.range === 'long' ? t('effect.range.long') : t('effect.range.close')
    case 'end_combat':
      return t('effect.endCombat')
    case 'enter_combat':
      return e.clan
        ? t('effect.enterCombat.clan', { clan: formatClanId(e.clan) })
        : t('effect.enterCombat.default')
    case 'unlock':
      if (d === 'burn_blood') return t('effect.unlock.burnBlood')
      if (d === 'wake') return t('effect.unlock.wake')
      if (e.when === 'successful') return t('effect.unlock.ifSuccessful')
      return on === 'target' ? t('effect.unlock.target') : t('effect.unlock.default')
    case 'lock':
      if (d === 'held') return e.x ? t('effect.lock.heldX') : t('effect.lock.heldN', { n })
      if (d === 'toggle') return t('effect.lock.toggle')
      if (on === 'card') return t('effect.lock.card')
      if (on === 'actor') return t('effect.lock.actor')
      if (on === 'prey') return t('effect.lock.prey', { n })
      if (on === 'host') return t('effect.lock.host')
      return e.clan
        ? t('effect.lock.clan', { clan: formatClanId(e.clan) })
        : t('effect.lock.target')
    case 'fails':
      if (d === 'referendum') return t('effect.fails.referendum')
      if (d === 'end_blocked_action') return t('effect.fails.endBlockedAction')
      return t('effect.fails.action')
    case 'cancel':
      return d === 'votes' ? t('effect.cancel.votes') : t('effect.cancel.card')
    case 'move':
      if (d === 'leaves_torpor') return t('effect.move.leavesTorpor')
      if (d === 'leaves_incapacitated') return t('effect.move.leavesIncapacitated')
      if (d === 'give') return t('effect.move.givePrey')
      if (d === 'from_ash_heap') return t('effect.move.fromAshHeap')
      if (d === 'political_from_ash_heap') return t('effect.move.politicalFromAsh')
      if (d === 'action_card') return t('effect.move.actionCardToHand')
      if (d === 'hand_to_bottom') {
        return n > 0 ? t('effect.move.handToBottomN', { n }) : t('effect.move.handToBottom')
      }
      if (d === 'crypt_top') return t('effect.move.cryptTop')
      if (d === 'equip_from_hand') return t('effect.move.equipFromHand')
      if (d === 'employ_from_hand') return t('effect.move.employFromHand')
      if (d === 'equip_stored') return t('effect.move.equipStored', { n: n + 1 })
      if (d === 'reorder_library_top') return t('effect.move.reorderTop', { n })
      if (d === 'store_from_hand') return t('effect.move.storeFromHand')
      if (d === 'store_top') return t('effect.move.storeTop', { n })
      if (d === 'swap_stored') return t('effect.move.swapStored')
      if (d === 'between_vampires') return t('effect.move.betweenVampires')
      if (d === 'return_unlocked') return t('effect.move.returnUnlocked')
      if (d === 'return_to_play') return t('effect.move.returnToPlay')
      if (d === 'remove_for_pool') return t('effect.move.removeForPool')
      if (d === 'ash_to_bottom') return t('effect.move.ashToBottom')
      if (d === 'ash_to_top') return t('effect.move.ashToTop', { n })
      if (d === 'ash_at_random') return t('effect.move.ashAtRandom', { n })
      if (d === 'load_gun') return t('effect.move.loadGun')
      if (d === 'uncontrolled_to_ready') return t('effect.move.uncontrolledToReady')
      if (d === 'ally_from_ash') return t('effect.move.allyFromAsh')
      if (d === 'ghoul_from_library') return t('effect.move.ghoulFromLibrary')
      if (d === 'represent_uncontrolled') return t('effect.move.representUncontrolled')
      if (d === 'card_to_vampire') return t('effect.move.cardToVampire')
      if (d === 'equipment') return t('effect.move.equipment')
      if (d === 'hire') return t('effect.move.hire')
      if (e.to === 'library' && on === 'host') return t('effect.move.shuffleIntoLibrary')
      if (e.to === 'in_play' && on === 'target') return t('effect.move.attachToTarget')
      if (e.to === 'removed') {
        return d === 'remove' ? t('effect.move.removeFromGame') : t('effect.move.banish')
      }
      if (e.card != null) return t('effect.move.fetch', { card: localizedCardName(e.card) })
      return t('effect.move.default')
    case 'votes': {
      if (d === 'cast') return e.favor ? t('effect.votes.castFor') : t('effect.votes.castAgainst')
      if (d === 'change') {
        return e.favor ? t('effect.votes.changeFor') : t('effect.votes.changeAgainst')
      }
      if (d === 'non_camarilla') return t('effect.votes.nonCamarilla', { n: a })
      if (d === 'per_counter') return t('effect.votes.perCounter')
      if (d === 'abstain') return t('effect.votes.abstain')
      if (d === 'grant') return t('effect.votes.grant')
      if (d === 'per_ready_clan') {
        return e.favor == null
          ? t('effect.votes.perClan')
          : e.favor
            ? t('effect.votes.perClanFor')
            : t('effect.votes.perClanAgainst')
      }
      if (e.x) {
        const mult = n > 1 ? String(n) : ''
        return e.favor == null
          ? t('effect.votes.plusX', { mult })
          : e.favor
            ? t('effect.votes.plusXFor', { mult })
            : t('effect.votes.plusXAgainst', { mult })
      }
      const votes = tp('unit.vote', n)
      return e.favor == null
        ? t('effect.votes.plusN', { votes })
        : e.favor
          ? t('effect.votes.plusNFor', { votes })
          : t('effect.votes.plusNAgainst', { votes })
    }
    case 'referendum':
      return t('effect.referendum')
    case 'hunt':
      return t('effect.hunt')
    case 'hand_size':
      return d === 'others_smaller'
        ? t('effect.handSize.othersSmaller', { n: a })
        : t('effect.handSize.plusN', { n })
    case 'search':
      if (d === 'library_top') return t('effect.search.libraryTop', { n })
      if (d === 'library_top_per_gehenna') return t('effect.search.libraryTopGehenna')
      if (d === 'peek_hand') return t('effect.search.peekHand')
      if (d === 'peek_uncontrolled') return t('effect.search.peekUncontrolled')
      if (d === 'library') return t('effect.search.library')
      if (d === 'discipline_master') return t('effect.search.disciplineMaster')
      if (d === 'employ') return t('effect.search.employ')
      if (d === 'reveal_top') return t('effect.search.revealTop')
      return t('effect.search.equipment')
    case 'discard':
      if (d === 'at_random') {
        return n > 0 ? t('effect.discard.randomN', { n }) : t('effect.discard.random')
      }
      if (d === 'replace_from_ash') return t('effect.discard.replaceFromAsh')
      if (e.x) return t('effect.discard.x')
      return t('effect.discard.n', { cards: tp('unit.card', Math.max(a, 1)) })
    case 'draw':
      if (d === 'then_bottom') {
        return n > 0 ? t('effect.draw.thenBottomN', { n }) : t('effect.draw.thenBottom')
      }
      if (d === 'then_away') return t('effect.draw.thenAway')
      if (d === 'crypt_then_remove') return t('effect.draw.cryptThenRemove')
      if (d === 'crypt_black_hand') return t('effect.draw.cryptBlackHand')
      return n > 0 ? t('effect.draw.n', { n }) : t('effect.draw.default')
    case 'bleed':
      if (d === 'redirect') return t('effect.bleed.redirect')
      if (d === 'toll') return t('effect.bleed.toll')
      if (e.x) return n < 0 ? t('effect.bleed.minusX') : t('effect.bleed.plusX')
      return n < 0 ? t('effect.bleed.minusN', { n: a }) : t('effect.bleed.plusN', { n })
    case 'counters':
      if (d === 'bank') return t('effect.counters.bank', { n })
      if (d === 'from_pool') {
        return on === 'uncontrolled'
          ? t('effect.counters.fromPoolUncontrolled', { n })
          : t('effect.counters.fromPool', { n })
      }
      if (d === 'from_prey_pool') return t('effect.counters.fromPreyPool', { n })
      if (d === 'remove_all') return t('effect.counters.removeAll')
      if (d === 'conviction') return t('effect.counters.conviction')
      if (d === 'taint') return t('effect.counters.taint')
      if (d === 'seduction' && n < 0) return t('effect.counters.burnSeduction')
      if (d === 'counter' && on === 'target') return t('effect.counters.onTarget')
      if (e.x) return e.cost ? t('effect.counters.xCost') : t('effect.counters.burnX')
      if (on === 'target') return t('effect.counters.plusOneOnTarget')
      if (on === 'uncontrolled') return t('effect.counters.onUncontrolled')
      return n < 0
        ? t('effect.counters.burnN', { counters: tp('unit.counter', a) })
        : t('effect.counters.plusN', { counters: tp('unit.counter', n) })
    case 'corruption':
      return t('effect.corruption.plusN', { n: n || 1 })
    case 'keep':
      return targetName ? t('effect.keep.named', { target: targetName }) : t('effect.keep.default')
    case 'role':
      if (e.role === 'does_not_unlock') return t('effect.role.doesNotUnlock')
      if (e.role === 'unblockable_non_bleed') return t('effect.role.unblockableNonBleed')
      if (e.role === 'anarch') return t('effect.role.becomesAnarch')
      if (e.role === 'camarilla') return t('effect.role.becomesCamarilla')
      if (e.role === 'expelled') return t('effect.role.expelled')
      if (d === 'title') return t('effect.role.gainTitle')
      if (d?.startsWith('title_')) {
        return t('effect.role.gainSpecificTitle', { title: formatValueId(d.slice(6)) })
      }
      if (d === 'clan') {
        return e.clan
          ? t('effect.role.becomeClan', { clan: formatClanId(e.clan) })
          : t('effect.role.changeClan')
      }
      if (d === 'sect') return t('effect.role.changeSect')
      if (d === 'gain_edge') return t('effect.role.gainEdge')
      if (d === 'marked') return t('effect.role.markTarget')
      if (d === 'chosen_for_card') return t('effect.role.chooseTarget')
      if (d === 'action_target') return t('effect.role.actionTarget')
      if (d === 'superior_discipline') return t('effect.role.superiorDiscipline')
      if (d === 'represents') return t('effect.role.represents')
      if (d === 'new_archbishop') return t('effect.role.becomesArchbishop')
      if (d === 'prince_loses_title') return t('effect.role.losesTitle')
      return null
    case 'cost':
      if (a === 0) {
        return d === 'blood'
          ? t('effect.cost.bloodAny')
          : t('effect.cost.genericAny')
      }
      return d === 'blood'
        ? t('effect.cost.blood', { n: a })
        : t('effect.cost.generic', { n: a })
    case 'end_phase':
      return d
        ? t('effect.endPhase.named', { phase: formatPhase(d).toLowerCase() })
        : t('effect.endPhase.default')
    case 'block':
      if (d === 'resigned') return t('effect.block.resigned')
      if (d === 'declines') return t('effect.block.declines')
      if (d === 'rider') return t('effect.block.rider')
      return t('effect.block.keep')
    case 'unknown':
      return null
    default: {
      const _exhaustive: never = e.kind
      void _exhaustive
      return null
    }
  }
}

function classifyBloodPoolExchange(
  effects: readonly Effect[] | undefined,
): { label: string; tone: PillTone } | null {
  if (!effects || effects.length === 0) return null
  for (const e of effects) {
    if (e.kind === 'blood' && e.detail === 'to_pool') {
      const a = Math.abs(e.n ?? 1)
      return {
        label: a > 1 ? t('effect.blood.toPoolN', { n: a }) : t('effect.blood.toPoolOne'),
        tone: 'to-pool',
      }
    }
    if (e.kind === 'blood' && e.detail === 'from_pool') {
      const a = Math.abs(e.n ?? 1)
      return {
        label: a > 1 ? t('effect.blood.fromPoolN', { n: a }) : t('effect.blood.fromPoolOne'),
        tone: 'to-blood',
      }
    }
  }
  const bloodLoss = effects.find((e) => e.kind === 'blood' && (e.n ?? 0) < 0)
  const poolGain = effects.find((e) => e.kind === 'pool' && (e.n ?? 0) > 0)
  if (bloodLoss && poolGain && effects.length === 2) {
    const a = Math.abs(bloodLoss.n ?? 1)
    return {
      label: a > 1 ? t('effect.blood.toPoolN', { n: a }) : t('effect.blood.toPoolOne'),
      tone: 'to-pool',
    }
  }
  const poolLoss = effects.find((e) => e.kind === 'pool' && (e.n ?? 0) < 0)
  const bloodGain = effects.find((e) => e.kind === 'blood' && (e.n ?? 0) > 0)
  if (poolLoss && bloodGain && effects.length === 2) {
    const a = Math.abs(poolLoss.n ?? 1)
    return {
      label: a > 1 ? t('effect.blood.fromPoolN', { n: a }) : t('effect.blood.fromPoolOne'),
      tone: 'to-blood',
    }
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
  includeTargetName?: boolean
  preferApart?: boolean
}

export function formatCompactOption(
  opt: OptionView,
  view: TableView | null,
  ctx: CompactOptionContext = {},
): { label: string; tone: PillTone } {
  const decision = ctx.decision ?? null
  const combatPressState = ctx.combatPressState ?? 'none'
  const cardName = opt.card?.id != null ? localizedCardName(opt.card.id) : null
  const minionName = opt.minion != null ? findCardByCopy(view, opt.minion)?.name ?? null : null
  const targetName =
    opt.target?.kind === 'seat'
      ? t('seat.label', { seat: seatLetter(opt.target.seat) })
      : opt.target?.kind === 'card'
        ? findCardByCopy(view, opt.target.copy)?.name ?? `#${opt.target.copy}`
        : null

  if (opt.kind === 'hand_strike') {
    const strikeDmg = opt.effects?.find((e) => e.strike?.n != null)?.strike?.n
    return {
      label: strikeDmg != null ? t('opt.handStrikeN', { n: strikeDmg }) : t('opt.handStrike'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'strike_combat_ends') return { label: t('opt.combatEnds'), tone: 'to-blood' }
  if (opt.kind === 'committed_strike') return { label: t('opt.committedStrike'), tone: 'to-pool' }
  if (opt.kind === 'burn_weapon_strike') {
    return {
      label: cardName ? t('opt.burnNamed', { card: cardName }) : t('opt.burnWeaponStrike'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'round_strike') {
    const strikeEff = opt.effects?.find((e) => e.strike)?.strike
    const label = strikeEff
      ? formatStrikeShort(strikeEff)
      : cardName
        ? t('opt.strikeNamed', { card: cardName })
        : t('opt.roundStrike')
    return { label, tone: 'to-pool' }
  }
  if (opt.kind === 'use_maneuver') {
    const range = opt.effects?.find((e) => e.range)?.range
    if (range === 'long') return { label: t('effect.maneuver.long'), tone: 'to-blood' }
    if (range === 'close') return { label: t('effect.maneuver.close'), tone: 'to-blood' }
    return { label: t('effect.maneuver.default'), tone: 'to-blood' }
  }
  if (opt.kind === 'use_press') {
    return {
      label:
        combatPressState === 'continue'
          ? t('effect.press.end')
          : t('effect.press.continue'),
      tone: combatPressState === 'continue' ? 'to-pool' : 'to-blood',
    }
  }
  if (opt.kind === 'use_prevent') {
    const n = opt.amount ?? opt.effects?.find((e) => e.n != null)?.n ?? 1
    return { label: t('opt.preventN', { n }), tone: 'to-blood' }
  }
  if (opt.kind === 'pay_block_toll') return { label: t('opt.payBlockToll'), tone: 'to-pool' }
  if (opt.kind === 'pay_to_cancel') {
    const poolCost = opt.effects?.find((e) => e.cost && e.kind === 'pool')?.n
    const label =
      poolCost != null
        ? t('effect.pool.payN', { n: Math.abs(poolCost) })
        : t('opt.payToCancel')
    return { label, tone: 'to-pool' }
  }
  if (opt.kind === 'take_damage_after_resolution') {
    return { label: t('opt.takeDamage'), tone: 'to-pool' }
  }
  if (opt.kind === 'torpor_after_resolution') {
    return { label: t('opt.goToTorpor'), tone: 'to-pool' }
  }
  if (opt.kind === 'continue_action') {
    const bloodEff = opt.effects?.find((e) => e.kind === 'blood' && e.n != null && e.n < 0)
    const stealthEff = opt.effects?.find((e) => e.kind === 'stealth' && (e.n ?? 0) > 0)
    const blood = bloodEff ? Math.abs(bloodEff.n!) : 0
    const stealth = stealthEff?.n ?? 0
    const label =
      blood > 0 && stealth > 0
        ? t('opt.continueActionBloodStealth', { blood, stealth })
        : blood > 0
          ? t('opt.continueActionBlood', { blood })
          : stealth > 0
            ? t('opt.continueActionStealth', { stealth })
            : t('opt.continueAction')
    return { label, tone: 'to-blood' }
  }
  if (opt.kind === 'gain_strength') {
    const bonus = opt.effects?.find((e) => e.kind === 'strength' && e.n != null)?.n
    const base = bonus != null ? t('opt.gainStrengthN', { n: bonus }) : t('opt.gainStrength')
    return {
      label: ctx.includeCardName && cardName ? t('opt.withCard', { base, card: cardName }) : base,
      tone: 'to-blood',
    }
  }
  if (opt.kind === 'diablerise') {
    return {
      label: minionName ? t('opt.diablerizeNamed', { minion: minionName }) : t('opt.diablerize'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'cancel_combat') return { label: t('opt.cancelCombat'), tone: 'to-blood' }
  if (opt.kind === 'end_combat') return { label: t('opt.endCombat'), tone: 'to-blood' }
  if (opt.kind === 'transfer') return { label: t('opt.transferIn'), tone: 'to-blood' }
  if (opt.kind === 'transfer_back') return { label: t('opt.transferOut'), tone: 'to-pool' }
  if (opt.kind === 'influence_out') return { label: t('tabletop.influenceOut'), tone: 'to-blood' }
  if (opt.kind === 'merge') return { label: t('tabletop.merge'), tone: 'default' }
  if (opt.kind === 'edge_pool') return { label: t('opt.edgePool'), tone: 'to-blood' }
  if (opt.kind === 'draw_crypt') return { label: t('opt.drawCrypt'), tone: 'default' }
  if (opt.kind === 'draw_library') return { label: t('opt.drawLibrary'), tone: 'to-blood' }
  if (opt.kind === 'take_from') {
    const base = cardName ?? t('opt.takeCard')
    return {
      label: opt.zone ? t('opt.fromZone', { card: base, zone: formatZone(opt.zone.zone) }) : base,
      tone: 'default',
    }
  }
  if (opt.kind === 'skip_turn') return { label: t('opt.skipTurn'), tone: 'to-pool' }
  if (opt.kind === 'withdraw_from_game') return { label: t('opt.withdraw'), tone: 'to-pool' }
  if (opt.kind === 'burn_pool') {
    const n =
      decision?.purpose === 'blood_or_pool'
        ? (decision?.about?.m ?? 1)
        : (decision?.about?.n ?? 1)
    return { label: t('opt.burnPoolN', { n }), tone: 'to-pool' }
  }
  if (opt.kind === 'burn_blood_from') {
    return {
      label: minionName
        ? t('opt.burnBloodFromNamed', { minion: minionName })
        : t('opt.burnBloodOne'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'burn_blood_to_avoid') {
    const costEff = opt.effects?.find((e) => e.kind === 'blood' && e.n != null)
    const n = costEff ? Math.abs(costEff.n!) : (decision?.about?.n ?? 1)
    return { label: t('opt.burnBloodN', { n }), tone: 'to-pool' }
  }
  if (opt.kind === 'follow_path') {
    return { label: t('opt.followPath', { path: formatValueId(opt.value) }), tone: 'default' }
  }
  if (opt.kind === 'meet_as') {
    return { label: t('opt.meetAs', { value: formatValueId(opt.value) }), tone: 'default' }
  }
  if (opt.kind === 'pay_contest') {
    const what = cardName ?? minionName
    return {
      label:
        ctx.includeCardName && what
          ? t('opt.contestPayNamed', { name: what })
          : t('opt.contestPay'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'yield_contest') {
    const what = cardName ?? minionName
    return {
      label:
        ctx.includeCardName && what
          ? t('opt.contestYieldNamed', { name: what })
          : t('opt.contestYield'),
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
    return { label: t('opt.payBloodN', { n: opt.amount ?? 0 }), tone: 'to-pool' }
  }
  if (opt.kind === 'pass') {
    return formatPassOption(opt, view, decision)
  }
  if (opt.kind === 'play') {
    const zoneTag =
      opt.zone && opt.zone.zone !== 'hand'
        ? `${seatLetter(opt.zone.seat)} ${opt.zone.zone === 'ash_heap' ? t('zone.short.ash_heap') : formatZoneLower(opt.zone.zone)}`
        : null
    const modeParts: string[] = []
    if (opt.mode?.card_type) modeParts.push(formatCardType(opt.mode.card_type).toLowerCase())
    if (opt.mode?.apart && opt.mode.apart.length > 0) {
      const apartSummary = formatEffectsSummary(opt.mode.apart, view)
      if (apartSummary) modeParts.push(apartSummary)
    }
    const actorName =
      opt.actor != null ? findCardByCopy(view, opt.actor)?.name ?? null : null
    const pieces = [
      cardName ?? t('opt.playCard'),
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
    const targetSuffix =
      ctx.includeTargetName && targetName ? ` → ${targetName}` : ''
    if (summary) {
      return { label: `${prefix}${summary}${targetSuffix}`, tone: 'default' }
    }
    const abFallback =
      (opt.abilities ?? 1) > 1 || (opt.ability ?? 0) > 0
        ? t('opt.abilityN', { n: (opt.ability ?? 0) + 1 })
        : cardName
          ? t('opt.useNamed', { card: cardName })
          : t('opt.useAbility')
    const alreadyNamed =
      cardName != null &&
      (abFallback.startsWith(cardName) || abFallback === t('opt.useNamed', { card: cardName }))
    return {
      label: `${prefix && !alreadyNamed ? `${prefix}${abFallback}` : abFallback}${targetSuffix}`,
      tone: 'default',
    }
  }
  if (opt.kind === 'discard') {
    const swapStored = opt.effects?.find((e) => e.detail === 'swap_with_stored')
    if (swapStored) {
      return {
        label: cardName ? t('opt.swapNamed', { card: cardName }) : t('opt.swapWithStored'),
        tone: 'default',
      }
    }
    const onSrc = opt.effects?.find((e) => e.detail === 'on_source')
    if (onSrc) {
      return {
        label: cardName ? t('opt.putNamedOnCard', { card: cardName }) : t('opt.putOnCard'),
        tone: 'default',
      }
    }
    return {
      label:
        ctx.includeCardName && cardName
          ? t('opt.discardNamed', { card: cardName })
          : t('opt.discard'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'bottom') {
    const isTop = decision?.purpose === 'bottom' && decision?.about?.detail === 'top'
    return {
      label: isTop
        ? cardName
          ? t('opt.topNamed', { card: cardName })
          : t('opt.putOnTop')
        : cardName
          ? t('opt.bottomNamed', { card: cardName })
          : t('opt.bottom'),
      tone: 'default',
    }
  }
  if (opt.kind === 'choose_discipline') {
    return { label: formatDisciplineName(opt.value) || t('discipline.label'), tone: 'default' }
  }
  if (opt.kind === 'slot' && opt.value) {
    return { label: formatDisciplineName(opt.value), tone: 'default' }
  }
  if (opt.kind === 'choose_clan' || opt.kind === 'choose_circle') {
    return { label: formatValueId(opt.value), tone: 'default' }
  }
  if (opt.kind === 'choose_seat') {
    return { label: targetName ?? t('opt.chooseSeat'), tone: 'default' }
  }
  if (opt.kind === 'choose_minion') {
    const roleSummary = formatEffectsSummary(opt.effects, view)
    const label =
      minionName && roleSummary
        ? `${minionName} (${roleSummary})`
        : minionName ?? roleSummary ?? t('opt.chooseMinion')
    return { label, tone: 'default' }
  }
  if (opt.kind === 'choose_card' || opt.kind === 'burn_in_play' || opt.kind === 'take_equipment') {
    const name = cardName ?? targetName ?? t('card.genericLower')
    if (opt.kind === 'burn_in_play') {
      return { label: t('opt.burnNamed', { card: name }), tone: 'to-pool' }
    }
    if (opt.kind === 'take_equipment') {
      return { label: t('opt.takeNamed', { name }), tone: 'default' }
    }
    return { label: name, tone: 'default' }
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
        label: detail ? `${subject}: ${detail}` : t('opt.resolveNamed', { subject }),
        tone,
      }
    }
    if (detail) return { label: detail, tone }
    return {
      label: subject ? t('opt.resolveNamed', { subject }) : t('opt.resolve'),
      tone,
    }
  }
  if (opt.kind === 'declare_block') {
    return {
      label: minionName ? t('opt.blockNamed', { minion: minionName }) : t('opt.block'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'unlock_infernal') {
    return {
      label: minionName
        ? t('opt.unlockInfernalNamed', { minion: minionName })
        : t('opt.unlockInfernal'),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'unlock_for_blood') {
    const bloodEff = opt.effects?.find((e) => e.kind === 'blood')
    const hasExplicitFreeUnlock =
      !bloodEff && Boolean(opt.effects?.some((e) => e.kind === 'unlock'))
    const unlockTarget = minionName
      ? t('opt.unlockNamed', { minion: minionName })
      : t('opt.unlock')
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
      label: t('opt.burnBloodToUnlock', { n: cost, unlock: unlockTarget }),
      tone: 'to-pool',
    }
  }
  if (opt.kind === 'burn_blood_for_intercept') {
    return { label: t('opt.burnBloodForIntercept'), tone: 'to-pool' }
  }
  if (opt.kind === 'allocate_to' || opt.kind === 'allocate_to_card') {
    return {
      label: t('opt.allocateTarget', {
        target: targetName ?? t('opt.targetFallback'),
        n: opt.amount ?? 0,
      }),
      tone: 'default',
    }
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
      const rps = a === 1 ? t('setx.rock') : a === 2 ? t('setx.paper') : t('setx.scissors')
      return { label: rps, tone: 'default' }
    }
    case 'may_set_next_range':
      return {
        label: a === 0 ? t('effect.range.close') : t('effect.range.long'),
        tone: 'to-blood',
      }
    case 'may_prevent_out_of_combat':
      return {
        label: a === 0 ? t('setx.preventZero') : t('setx.preventCounter', { n: a }),
        tone: a > 0 ? 'to-blood' : 'default',
      }
    case 'cut_library':
      return { label: t('setx.cutN', { n: a }), tone: 'default' }
    case 'buy_title': {
      const title = opt.effects?.find((e) => e.kind === 'role')?.detail
      const label = title
        ? t('setx.poolToTitle', { n: a, title: formatValueId(title) })
        : t('setx.poolN', { n: a })
      return { label, tone: 'to-pool' }
    }
    case 'move_between':
      return a === 0
        ? { label: t('setx.bloodZeroEquipFollow'), tone: 'default' }
        : { label: t('setx.bloodN', { n: a }), tone: 'to-blood' }
    case 'circle_blood':
      return { label: t('setx.bloodN', { n: a }), tone: 'to-blood' }
    case 'move_blood_up_to':
    case 'blood_to_card_up_to':
      return { label: t('setx.bloodN', { n: a }), tone: a > 0 ? 'to-blood' : 'default' }
    case 'steal_up_to':
      return { label: t('setx.stealBloodN', { n: a }), tone: 'to-blood' }
    case 'steal_from_slot':
      return a === 0
        ? { label: t('setx.bloodN', { n: 0 }), tone: 'default' }
        : { label: t('setx.stealBloodN', { n: a }), tone: 'to-blood' }
    case 'burn_blood_up_to':
      return { label: t('setx.burnBloodN', { n: a }), tone: 'to-pool' }
    case 'pool_to_vampires':
      return { label: t('setx.poolToBloodN', { n: a }), tone: 'to-blood' }
    case 'draw_up_to':
      return a === 0
        ? { label: t('setx.drawZero'), tone: 'default' }
        : { label: t('setx.drawN', { n: a }), tone: 'to-blood' }
    case 'take_counters_up_to':
      return a === 0
        ? { label: t('setx.takeZero'), tone: 'default' }
        : { label: t('setx.takeCounters', { counters: tp('unit.counter', a) }), tone: 'to-blood' }
    case 'bid':
    case 'boon_auction':
    case 'time_auction':
      return { label: t('setx.bidPool', { n: a }), tone: 'to-pool' }
    case 'favor_auction':
      return { label: t('setx.favorAuction', { n: a }), tone: 'to-blood' }
    case 'secret_number':
    case 'guess_number':
      return { label: `${a}`, tone: 'default' }
    case 'named_x':
      return { label: t('setx.xBlood', { n: a }), tone: 'default' }
    case 'action_x':
      return {
        label: t('setx.xCounters', { n: a, counters: tp('unit.counter', a) }),
        tone: 'default',
      }
    default:
      break
  }
  const first = opt.effects?.[0]
  if (!first) {
    if (decision?.window === 'referendum_terms' && decision.about?.detail === 'next_oust_pool') {
      return { label: t('setx.poolN', { n: a }), tone: 'default' }
    }
    if (decision?.window === 'rider_terms' && decision.about?.n != null) {
      const rest = Math.max(0, decision.about.n - a)
      if (decision.about.detail === 'pool_or_hand_cards') {
        return { label: t('setx.handAndPool', { a, rest }), tone: 'to-pool' }
      }
      if (decision.about.detail === 'pool_or_ash_cards') {
        return { label: t('setx.ashAndPool', { a, rest }), tone: 'to-pool' }
      }
      if (decision.about.detail === 'pool_or_blood') {
        return { label: t('setx.bloodAndPool', { a, rest }), tone: 'to-pool' }
      }
    }
    return { label: t('setx.xEq', { n: a }), tone: 'default' }
  }
  if (first.detail === 'hand_at_random') {
    const pool = Math.abs(opt.effects?.find((e) => e.cost && e.kind === 'pool')?.n ?? 0)
    return { label: t('setx.handAndPool', { a, rest: pool }), tone: 'to-pool' }
  }
  if (first.detail === 'ash_at_random') {
    const pool = Math.abs(opt.effects?.find((e) => e.cost && e.kind === 'pool')?.n ?? 0)
    return { label: t('setx.ashAndPool', { a, rest: pool }), tone: 'to-pool' }
  }
  if (first.x) {
    if (first.kind === 'blood') return { label: t('setx.xBlood', { n: a }), tone: 'default' }
    if (first.kind === 'pool') return { label: t('setx.xPool', { n: a }), tone: 'default' }
    return { label: t('setx.xCountersShort', { n: a }), tone: 'default' }
  }
  switch (first.kind) {
    case 'blood':
      return { label: t('setx.bloodN', { n: a }), tone: 'default' }
    case 'pool':
      return {
        label:
          first.detail === 'from_blood'
            ? t('setx.bloodToPoolN', { n: a })
            : t('setx.poolN', { n: a }),
        tone: 'default',
      }
    case 'counters':
      return { label: tp('unit.counter', a), tone: 'default' }
    case 'draw':
      return {
        label:
          first.detail === 'then_bottom'
            ? t('setx.drawThenBottom', { n: a })
            : t('setx.drawN', { n: a }),
        tone: 'default',
      }
    case 'move':
      return {
        label:
          first.detail === 'hand_to_bottom'
            ? t('setx.bottomN', { n: a })
            : t('setx.moveN', { n: a }),
        tone: 'default',
      }
    case 'discard':
      return { label: t('setx.discardN', { n: a }), tone: 'to-pool' }
    case 'steal':
      return { label: t('setx.stealPoolN', { n: a }), tone: 'to-blood' }
    default:
      return { label: t('setx.xEq', { n: a }), tone: 'default' }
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
      ? localizedCardName(a.card.id)
      : a?.card?.copy != null
        ? findCardByCopy(view, a.card.copy)?.name ?? null
        : null
  switch (p) {
    case 'anarch_convert':
      return a?.detail === 'chosen' ? null : { label: t('pass.keepInPlay'), tone: 'default' }
    case 'pay_or_burn':
      return {
        label: cardName ? t('pass.letBurnNamed', { what: cardName }) : t('pass.letItBurn'),
        tone: 'to-pool',
      }
    case 'pool_or_minion_burned':
      return {
        label: mName ? t('pass.letBurnNamed', { what: mName }) : t('pass.letItBurn'),
        tone: 'to-pool',
      }
    case 'blood_or_burned':
      return {
        label: cardName
          ? t('pass.letBurnNamed', { what: cardName })
          : mName
            ? t('pass.letBurnNamed', { what: mName })
            : t('pass.letItBurn'),
        tone: 'to-pool',
      }
    case 'move_off_burned_bearer':
      return { label: t('pass.letItBurn'), tone: 'to-pool' }
    case 'lock_or_discard':
      return {
        label: mName ? t('pass.lockNamed', { what: mName }) : t('pass.lock'),
        tone: 'to-pool',
      }
    case 'avoid_damage':
      return a?.m != null ? { label: t('pass.takeDamage', { n: a.m }), tone: 'to-pool' } : null
    case 'blood_or_camarilla':
      return { label: t('pass.becomeCamarilla'), tone: 'default' }
    case 'pool_or_no_transfers':
      return { label: t('pass.loseNextTransfers'), tone: 'to-pool' }
    case 'named_onto_or_damage':
      return a?.n != null ? { label: t('pass.takeDamage', { n: a.n }), tone: 'to-pool' } : null
    case 'take_chosen':
      return { label: t('pass.burnIt'), tone: 'to-pool' }
    case 'clot_fate':
      return { label: t('opt.goToTorpor'), tone: 'to-pool' }
    case 'burn_or_fail':
      return { label: t('pass.actionFails'), tone: 'to-pool' }
    case 'blood_or_no_strike':
      return { label: t('pass.noStrike'), tone: 'to-pool' }
    case 'master_from_hand_or_burn':
      return {
        label: t('pass.burnNamed', { what: mName ?? t('card.minionLower') }),
        tone: 'to-pool',
      }
    case 'minion_of':
      if (a?.detail === 'lock' || a?.detail === 'lock_vampires') {
        return { label: t('pass.lockNoMore'), tone: 'default' }
      }
      if (a?.detail === 'unlock_anarch') {
        return { label: t('pass.unlockNone'), tone: 'default' }
      }
      return { label: t('pass.chooseNone'), tone: 'default' }
    case 'ashur_picks':
      return a?.detail === 'to_library'
        ? { label: t('pass.noMore'), tone: 'default' }
        : { label: t('pass.noneToHand'), tone: 'default' }
    case 'x_convictions':
      return { label: t('pass.noMore'), tone: 'default' }
    case 'margin_blood':
      return mName ? { label: t('pass.noBloodTo', { minion: mName }), tone: 'default' } : null
    case 'diablerie_equipment':
      return { label: t('pass.takeNothingMore'), tone: 'default' }
    case 'distribute_from':
      return { label: t('pass.moveNoMoreBlood'), tone: 'default' }
    case 'crypt_search':
    case 'base_search':
    case 'crypt_to_ready':
    case 'library_to_top':
      return { label: t('pass.findNone'), tone: 'default' }
    case 'choose_circle':
      return { label: t('pass.keepOwnCircle'), tone: 'default' }
    case 'store_search':
    case 'discipline_search':
    case 'research_search':
      return { label: t('pass.stopSearching'), tone: 'default' }
    case 'ally_search':
    case 'retainer_search':
      return { label: t('pass.findNothing'), tone: 'default' }
    case 'redraw':
      return {
        label: cardName ? t('pass.keepNamed', { card: cardName }) : t('pass.keepCard'),
        tone: 'default',
      }
    case 'put_found_on':
      return {
        label: cardName ? t('pass.keepInHandNamed', { card: cardName }) : t('pass.keepInHand'),
        tone: 'default',
      }
    case 'ash_to_library_bottom':
      return { label: t('pass.moveNoMoreCards'), tone: 'default' }
    case 'store_up_to':
      return { label: t('pass.putNoMore'), tone: 'default' }
    case 'store_own_hand':
      return { label: t('pass.putNone'), tone: 'default' }
    case 'burn_from_library_top':
      return { label: t('pass.burnNone'), tone: 'default' }
    case 'second_copy_onto':
      return { label: t('pass.putNoSecondCopy'), tone: 'default' }
    case 'damage_voter_for_blood':
      return { label: t('pass.inflictNoDamage'), tone: 'default' }
    case 'represent_picks':
      return { label: t('pass.putNoMoreInPlay'), tone: 'default' }
    case 'extra_hires':
      return { label: t('pass.bringNoMore'), tone: 'default' }
    case 'search_onto':
      return { label: t('pass.takeNothing'), tone: 'default' }
    case 'exchange_looked':
      return { label: t('pass.exchangeNothing'), tone: 'default' }
    case 'cancel_attempt':
      return { label: t('pass.keepAttempt'), tone: 'default' }
    case 'steal_for_corruption':
      return { label: t('pass.dontSteal'), tone: 'default' }
    case 'burn_blood_to_anarch':
      return { label: t('pass.noAnarch'), tone: 'default' }
    case 'burn_locations_for_pool':
      return { label: t('pass.stopBurningLocations'), tone: 'default' }
    case 'swap_equip_from_prey':
      return { label: t('pass.keepEquipment'), tone: 'default' }
    case 'gain_victim_discipline':
      return { label: t('pass.gainNoDiscipline'), tone: 'default' }
    case 'award_trophy':
      return { label: t('pass.awardNoTrophy'), tone: 'default' }
    case 'move_for_blood':
      return { label: t('pass.dontMoveIt'), tone: 'default' }
    case 'looked_to_hand':
      return { label: t('pass.takeNoMore'), tone: 'default' }
    case 'masters_from_hand':
      return { label: t('pass.putNoMore'), tone: 'default' }
    case 'name_own_ash_card':
      return { label: t('pass.nameNone'), tone: 'default' }
    case 'put_in_play_search':
      return { label: t('pass.putNothingInPlay'), tone: 'default' }
    case 'ready_titled_left':
      return { label: t('pass.playNoCard'), tone: 'default' }
    case 'search_equip_for':
      return { label: t('pass.findNoEquipment'), tone: 'default' }
    case 'uncontrolled_blood':
      return { label: t('pass.addNoBlood'), tone: 'default' }
    case 'may_bottom_top':
    case 'may_bottom_looked':
      return { label: t('pass.leaveOnTop'), tone: 'default' }
    case 'may_add_counter':
      return { label: t('pass.noCounter'), tone: 'default' }
    case 'may_store_aim':
    case 'may_recycle_canceled':
      return { label: t('pass.leaveInAsh'), tone: 'default' }
    case 'may_put_on':
      return {
        label: cardName ? t('pass.leaveInAshNamed', { card: cardName }) : t('pass.leaveInAsh'),
        tone: 'default',
      }
    case 'may_torture':
      return { label: t('pass.noTortureCounter'), tone: 'default' }
    case 'may_lock_for_blood':
    case 'may_lock_for_discipline_search':
      return { label: t('pass.leaveUnlocked'), tone: 'default' }
    case 'may_burn_looked_master':
    case 'may_lock_to_discard_looked':
      return { label: t('pass.leaveOnLibrary'), tone: 'default' }
    case 'may_gain_pool':
    case 'may_gain_pool_for_card':
    case 'pool_for_card':
    case 'lock_for_pool':
      return { label: t('pass.gainNoPool'), tone: 'default' }
    case 'may_lock_card_for_block':
      return {
        label: t('pass.lockNamed', { what: mName ?? t('card.blockerLower') }),
        tone: 'to-pool',
      }
    case 'may_discard_for_block':
      return {
        label: t('pass.lockNamed', { what: mName ?? t('card.blockerLower') }),
        tone: 'to-pool',
      }
    case 'may_new_combat':
      return { label: t('pass.endCombat'), tone: 'default' }
    case 'may_cancel_combat':
      return { label: t('pass.continueCombat'), tone: 'default' }
    case 'may_join_combat':
      return { label: t('pass.stayOutOfCombat'), tone: 'default' }
    case 'may_ready_chosen':
      return { label: t('pass.leaveUncontrolled'), tone: 'default' }
    case 'may_take_title':
      return { label: t('pass.keepCard'), tone: 'default' }
    case 'may_cancel_hunting_ground':
      return { label: t('pass.letItResolve'), tone: 'default' }
    case 'may_gain_blood':
      return { label: t('pass.gainNoBlood'), tone: 'default' }
    case 'may_gain_hand_size':
      return { label: t('pass.keepHandSize'), tone: 'default' }
    case 'may_burn_edge_for_pool':
      return { label: t('pass.keepEdge'), tone: 'default' }
    case 'may_take_edge':
      return { label: t('pass.leaveEdge'), tone: 'default' }
    case 'may_skip_turn':
      return { label: t('pass.playYourTurn'), tone: 'default' }
    case 'may_burn_instead_of_unlock':
      return { label: t('pass.unlockAsNormal'), tone: 'default' }
    case 'may_burn_ally_for_location':
    case 'may_save_empty_location':
      return { label: t('pass.letLocationBurn'), tone: 'to-pool' }
    case 'may_burn_weapon':
      return { label: t('pass.burnNoWeapon'), tone: 'default' }
    case 'may_discard_to_keep':
      return { label: t('pass.letThemTakeIt'), tone: 'to-pool' }
    case 'may_draw_extra':
      return { label: t('pass.drawNoMore'), tone: 'default' }
    case 'may_join_sect':
      return { label: t('pass.keepSect'), tone: 'default' }
    case 'may_put_discarded_on_actor':
      return { label: t('pass.putNoneOnIt'), tone: 'default' }
    case 'may_prevent_out_of_combat':
      return { label: t('pass.preventNoDamage'), tone: 'to-pool' }
    case 'block_would_succeed':
      return { label: t('pass.letBlockSucceed'), tone: 'to-pool' }
    case 'retainer_burns_weapon_or_damage':
      return { label: t('pass.inflictDamage'), tone: 'default' }
    case 'burn_replacement':
      return { label: t('pass.letItBurn'), tone: 'to-pool' }
    case 'keep_spent_blood':
      return { label: t('pass.burnBloodNormally'), tone: 'default' }
    case 'remove_clan_vampire_or_burn':
      return { label: t('pass.burnCard'), tone: 'to-pool' }
    case 'entry_remove_or_burn':
      return {
        label: t('pass.burnNamed', { what: mName ?? t('card.minionLower') }),
        tone: 'to-pool',
      }
    case 'entry_remove_for_life':
      return { label: t('pass.removeNoMore'), tone: 'default' }
    case 'equip_from_hand_on_entry':
      return { label: t('pass.equipNothing'), tone: 'default' }
    case 'torpor_massacre':
      return { label: t('pass.burnNoVampire'), tone: 'default' }
    case 'may_burn_blood_to_burn_pool':
    case 'may_burn_blood_to_peek':
    case 'may_prevent_for_blood':
      return { label: t('pass.burnNoBlood'), tone: 'default' }
    case 'may_move_edge_pool':
      return { label: t('pass.gainOnePool'), tone: 'to-blood' }
    case 'may_hunt_blood_to_pool':
      return { label: t('pass.keepBlood'), tone: 'default' }
    case 'may_unlock':
      return { label: t('pass.stayLocked'), tone: 'default' }
    case 'may_move_blood':
      return { label: t('pass.moveNoBlood'), tone: 'default' }
    case 'may_fail_action':
      return { label: t('pass.letActionContinue'), tone: 'default' }
    case 'may_lock_to_fight':
      return { label: t('pass.stayOutOfCombat'), tone: 'default' }
    case 'may_burn_for_block':
      return { label: t('pass.lockForBlock'), tone: 'to-pool' }
    case 'may_return_discards':
      return { label: t('pass.keepInAsh'), tone: 'default' }
    case 'may_take_aggravated_as_normal':
      return { label: t('pass.takeAllAgg'), tone: 'to-pool' }
    case 'may_mill_copy':
      return { label: t('pass.dontSearch'), tone: 'default' }
    case 'make_anarch':
      return { label: t('pass.noAnarch'), tone: 'default' }
    case 'return_before_burn':
      return { label: t('pass.burnFirstSpared'), tone: 'default' }
    case 'drain_before_steals':
      return { label: t('pass.stealsFirst'), tone: 'default' }
    case 'combat_stand_in':
      return {
        label: t('pass.minionFights', { minion: mName ?? t('card.minion') }),
        tone: 'default',
      }
    case 'move_clot':
      return { label: t('pass.keepCounter'), tone: 'default' }
    case 'reduction_at_resolution':
      return { label: t('pass.letCardFizzle'), tone: 'to-pool' }
    case 'move_between':
    case 'circle_blood':
      return { label: t('pass.moveNothingMore'), tone: 'default' }
    case 'pool_to_vampires':
      return { label: t('pass.moveNoMorePool'), tone: 'default' }
    case 'bid':
    case 'boon_auction':
    case 'time_auction':
      return { label: t('pass.bidNoMore'), tone: 'default' }
    case 'favor_auction':
      return { label: t('pass.decline'), tone: 'default' }
    case 'coerced_side':
      return { label: t('pass.abstain'), tone: 'default' }
    case 'cut_library':
      return { label: t('pass.doNotCut'), tone: 'default' }
    case 'buy_title':
      return { label: t('pass.buyNoTitle'), tone: 'default' }
    case 'may_set_next_range':
      return { label: t('pass.leaveRange'), tone: 'default' }
    case 'library_to_hand':
      return a?.detail === 'may_search'
        ? { label: t('pass.dontSearch'), tone: 'default' }
        : { label: t('pass.findNone'), tone: 'default' }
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
      return { label: isOpponent ? t('pass.default') : t('pass.endTurn'), tone: 'default' }
    }
    return {
      label: endPhase.detail
        ? t('pass.endPhase', { phase: formatPhase(endPhase.detail).toLowerCase() })
        : t('effect.endPhase.default'),
      tone: 'default',
    }
  }
  const blockEff = opt.effects?.find((e) => e.kind === 'block')
  if (blockEff) {
    if (blockEff.detail === 'resigned') return { label: t('pass.resignBlock'), tone: 'to-pool' }
    if (blockEff.detail === 'declines') {
      return view?.action?.blocker != null
        ? { label: t('pass.default'), tone: 'default' }
        : { label: t('pass.declineBlock'), tone: 'default' }
    }
    return { label: t('pass.keepBlock'), tone: 'to-blood' }
  }
  const burnEff = opt.effects?.find((e) => e.kind === 'burn')
  if (burnEff) {
    const what =
      burnEff.card != null
        ? localizedCardName(burnEff.card)
        : burnEff.copy != null
          ? findCardByCopy(view, burnEff.copy)?.name ?? t('card.genericLower')
          : null
    return {
      label: what ? t('pass.burnNamed', { what }) : t('pass.burnIt'),
      tone: 'to-pool',
    }
  }
  const lockEff = opt.effects?.find((e) => e.kind === 'lock')
  if (lockEff) {
    const what = lockEff.copy != null ? findCardByCopy(view, lockEff.copy)?.name : null
    return {
      label: what ? t('pass.lockNamed', { what }) : t('pass.lock'),
      tone: 'to-pool',
    }
  }
  const dmgEff = opt.effects?.find((e) => e.kind === 'damage')
  if (dmgEff && dmgEff.n != null) {
    return { label: t('pass.takeDamage', { n: dmgEff.n }), tone: 'to-pool' }
  }
  const poolEff = opt.effects?.find((e) => e.kind === 'pool' && (e.n ?? 0) > 0)
  if (poolEff) {
    return { label: t('pass.gainPool', { n: poolEff.n! }), tone: 'to-blood' }
  }
  if (opt.effects?.some((e) => e.kind === 'transfers' && e.detail === 'none_next_influence')) {
    return { label: t('pass.loseNextTransfers'), tone: 'to-pool' }
  }
  if (opt.effects?.some((e) => e.kind === 'role' && e.role === 'camarilla')) {
    return { label: t('pass.becomeCamarilla'), tone: 'default' }
  }
  if (decision?.window === 'torpor_block') {
    return { label: t('pass.leaveInTorpor'), tone: 'default' }
  }
  if (
    decision?.window === 'play_terms' &&
    (decision.about?.detail === 'cost_counters' ||
      decision.about?.detail === 'cost_reductions')
  ) {
    return { label: t('pass.noReduction'), tone: 'default' }
  }
  if (decision?.window === 'rider_terms' && decision.about?.detail === 'pool_or_burn') {
    const src =
      decision.source?.id != null
        ? localizedCardName(decision.source.id)
        : t('card.genericLower')
    return { label: t('pass.burnNamed', { what: src }), tone: 'to-pool' }
  }
  if (decision) {
    const byPurpose = formatPurposePassOption(decision, view)
    if (byPurpose) return byPurpose
    if (hasContinueActionDecision(decision)) {
      return { label: t('pass.endBlockedAction'), tone: 'default' }
    }
    if (
      (decision.window === 'referendum_polling' || decision.window === 'blood_hunt_polling') &&
      decision.votes &&
      (decision.votes.favor > 0 ||
        decision.votes.against > 0 ||
        (decision.votes.ballots_favor ?? 0) > 0 ||
        (decision.votes.ballots_against ?? 0) > 0)
    ) {
      return { label: t('pass.abstain'), tone: 'default' }
    }
    if (
      decision.window === 'discard_phase' &&
      decision.options.some((o) => o.kind === 'discard')
    ) {
      return { label: t('pass.endTurn'), tone: 'default' }
    }
  }
  return { label: t('pass.default'), tone: 'default' }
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
      return n != null ? t('purposeAction.gainPoolN', { n }) : t('purposeAction.gainPool')
    case 'may_gain_blood':
      return n != null ? t('purposeAction.gainBloodN', { n }) : t('purposeAction.gainBlood')
    case 'may_burn_edge_for_pool':
      return n != null
        ? t('purposeAction.burnEdgeForPoolN', { n })
        : t('purposeAction.burnEdgeForPool')
    case 'may_unlock':
      return t('purposeAction.unlock')
    case 'may_fail_action':
      return t('purposeAction.actionFails')
    case 'may_lock_to_fight':
      return t('purposeAction.lockToFight')
    case 'may_burn_for_block':
      return t('purposeAction.burnForBlock')
    case 'may_prevent_for_blood':
      return n != null
        ? t('purposeAction.preventForBloodN', { n })
        : t('purposeAction.preventDamage')
    case 'may_take_aggravated_as_normal':
      return t('purposeAction.aggAsNormal')
    case 'may_move_blood':
      return n != null ? t('purposeAction.moveBloodN', { n }) : t('purposeAction.moveBlood')
    case 'may_hunt_blood_to_pool':
      return t('purposeAction.huntBloodToPool')
    case 'may_move_edge_pool':
      return t('purposeAction.edgePoolToBlood')
    case 'may_add_counter':
      return t('purposeAction.addCounter')
    case 'may_lock_for_blood':
      return t('purposeAction.lockForBlood')
    case 'may_burn_blood_to_peek':
      return t('purposeAction.burnBloodToPeek')
    case 'may_burn_blood_to_burn_pool':
      return a?.m != null && n != null
        ? t('purposeAction.burnBloodToBurnPool', { blood: a.m, pool: n })
        : t('purposeAction.burnBloodToPoolFallback')
    case 'may_gain_hand_size':
      return n != null ? t('purposeAction.handSizeN', { n }) : t('purposeAction.handSize')
    case 'lock_or_pay': {
      const c =
        a?.card?.id != null ? localizedCardName(a.card.id) : t('card.genericLower')
      return t('purposeAction.lockCard', { card: c })
    }
    case 'may_burn_looked_master':
      return n != null
        ? t('purposeAction.burnLookedMasterN', { n })
        : t('purposeAction.burnMaster')
    case 'may_lock_to_discard_looked':
      return t('purposeAction.lockToDiscard')
    case 'may_lock_card_for_block':
      return t('purposeAction.lockCardInstead')
    case 'may_return_discards':
      return t('purposeAction.shuffleToLibrary')
    case 'may_bottom_top':
      return t('purposeAction.moveToBottom')
    case 'may_bottom_looked':
      return n != null
        ? t('purposeAction.burnBloodToBottom', { n })
        : t('purposeAction.moveToBottom')
    case 'may_store_aim': {
      const c =
        a?.card?.id != null ? localizedCardName(a.card.id) : t('purposeAction.aimCard')
      return t('purposeAction.storeAim', { card: c })
    }
    case 'may_torture':
      return t('purposeAction.torture')
    case 'may_new_combat':
      return t('purposeAction.newCombat')
    case 'may_ready_chosen':
      return t('purposeAction.moveToReady')
    case 'may_take_title':
      return t('purposeAction.takeTitle')
    case 'may_cancel_hunting_ground':
      return t('purposeAction.cancelHuntingGround')
    case 'may_recycle_canceled':
      return t('purposeAction.shuffleIntoLibrary')
    case 'may_mill_copy':
      return t('purposeAction.millCopy')
    case 'make_anarch': {
      const mName = findCardByCopy(view, a?.minion)?.name
      return mName
        ? t('purposeAction.makeAnarchNamed', { minion: mName })
        : t('purposeAction.makeAnarch')
    }
    case 'return_before_burn':
      return t('purposeAction.returnFirst')
    case 'drain_before_steals':
      return t('purposeAction.drainFirst')
    case 'take_chosen': {
      const mName = findCardByCopy(view, a?.minion)?.name
      return mName
        ? t('purposeAction.minionTakesIt', { minion: mName })
        : t('purposeAction.takeCard')
    }
    case 'move_clot':
      return t('purposeAction.moveClot')
    case 'library_to_hand':
      return t('purposeAction.searchLibrary')
    case 'reduction_at_resolution':
      return t('purposeAction.bloodCostReduction')
    case 'combat_stand_in':
      return t('purposeAction.lockToFightInstead')
    default: {
      const mName = findCardByCopy(view, a?.minion)?.name
      return mName ? t('purposeAction.resolveMinion', { minion: mName }) : null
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
    return { ballotsFor, ballotsAgainst, leader: 'for', blockLabel: t('vote.prisciFor') }
  }
  if (ballotsAgainst > ballotsFor) {
    return {
      ballotsFor,
      ballotsAgainst,
      leader: 'against',
      blockLabel: t('vote.prisciAgainst'),
    }
  }
  return { ballotsFor, ballotsAgainst, leader: 'tied', blockLabel: t('vote.prisciTied') }
}

export interface VoteAllButtons {
  canFavor: boolean
  canAgainst: boolean
  favorLabel: string
  againstLabel: string
}

function formatVoteTotalsCount(votes: number, ballots: number): string {
  if (ballots <= 0) return String(votes)
  const bText = t('vote.priscusCount', { n: ballots })
  return votes > 0 ? `${votes} + ${bText}` : bText
}

export function formatVoteAllButtons(votes: VoteTotals): VoteAllButtons {
  const bf = votes.ballots_favor ?? 0
  const ba = votes.ballots_against ?? 0
  return {
    canFavor: votes.favor > 0 || bf > 0,
    canAgainst: votes.against > 0 || ba > 0,
    favorLabel: t('vote.allFor', { count: formatVoteTotalsCount(votes.favor, bf) }),
    againstLabel: t('vote.allAgainst', { count: formatVoteTotalsCount(votes.against, ba) }),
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
    parts.push(tp('unit.vote', votes))
  }
  if (ballots > 0) {
    parts.push(tp('unit.priscusBallot', ballots))
  }
  if (parts.length > 0) return parts.join(' + ')
  if (votes === 0) return t('vote.zeroVotes')
  return null
}

function formatVoteOption(
  opt: OptionView,
  includeCardName: boolean,
): { label: string; tone: PillTone } {
  const side = opt.favor ? t('vote.for') : t('vote.against')
  const tone: PillTone = opt.favor ? 'to-blood' : 'to-pool'
  const detail = formatVoteAmounts(opt)
  if (opt.kind === 'cast_edge') {
    return {
      label: detail ? t('vote.burnEdgeDetail', { side, detail }) : t('vote.burnEdge', { side }),
      tone,
    }
  }
  if (opt.kind === 'cast_granted_votes') {
    return {
      label: detail ? t('vote.grantedDetail', { side, detail }) : t('vote.granted', { side }),
      tone,
    }
  }
  if (opt.kind === 'cast_card_vote') {
    const burnsPool = opt.effects?.some(
      (e) => e.kind === 'pool' && (e.n ?? 0) < 0,
    )
    return {
      label: burnsPool
        ? detail
          ? t('vote.poolForSideDetail', { side, detail })
          : t('vote.poolForSide', { side })
        : detail
          ? t('vote.cardVoteDetail', { side, detail })
          : t('vote.cardVote', { side }),
      tone,
    }
  }
  if (opt.kind === 'burn_for_vote') {
    const cardName = opt.card?.id != null ? localizedCardName(opt.card.id) : null
    if (cardName && includeCardName) {
      return {
        label: detail
          ? t('vote.burnCardDetail', { card: cardName, side, detail })
          : t('vote.burnCard', { card: cardName, side }),
        tone,
      }
    }
    return {
      label: detail ? t('vote.burnShortDetail', { side, detail }) : t('vote.burnShort', { side }),
      tone,
    }
  }
  return {
    label: detail ? t('vote.sideDetail', { side, detail }) : side,
    tone,
  }
}

function formatModePill(
  mode: Mode | null | undefined,
  opt: OptionView,
  view: TableView | null,
  includeCardName: boolean,
  hasDisciplineMode: boolean,
): { label: string; tone: PillTone } {
  const cardName = opt.card?.id != null ? localizedCardName(opt.card.id) : null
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
  if (opt.kind === 'transfer') return { label: t('opt.transferIn'), tone: 'to-blood' }
  if (opt.kind === 'transfer_back') return { label: t('opt.transferOut'), tone: 'to-pool' }
  if (opt.kind === 'influence_out') {
    return { label: t('tabletop.influenceOut'), tone: 'to-blood' }
  }
  if (opt.kind === 'merge') return { label: t('tabletop.merge'), tone: 'default' }
  if (opt.kind === 'discard' && !includeCardName) {
    return { label: t('opt.discard'), tone: 'to-pool' }
  }
  if (!mode) {
    return formatCompactOption(opt, view, { includeCardName })
  }
  const parts: string[] = []
  if (mode.card_type) parts.push(formatCardType(mode.card_type).toLowerCase())
  if (mode.disciplines && mode.disciplines.length > 0) {
    parts.push(
      mode.disciplines
        .map((d) =>
          d.superior ? d.discipline.toUpperCase() : d.discipline.toLowerCase(),
        )
        .join(' '),
    )
  } else if (parts.length === 0) {
    parts.push(hasDisciplineMode ? t('opt.basic') : t('opt.play'))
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
      ? t('seat.label', { seat: seatLetter(opt.target.seat) })
      : opt.target?.kind === 'card'
        ? (findCardByCopy(view, opt.target.copy)?.name ?? t('card.numbered', { n: opt.target.copy }))
        : null
  const cardName = opt.card?.id != null ? localizedCardName(opt.card.id) : null

  switch (opt.kind) {
    case 'pass':
      return formatPassOption(opt, view, decision).label
    case 'play':
      return [
        cardName ?? t('opt.play'),
        actor ? t('opt.playWith', { actor: actor.name }) : null,
        targetLabel ? `→ ${targetLabel}` : null,
      ]
        .filter(Boolean)
        .join(' ')
    case 'take_action':
      return [
        actor?.name,
        formatActionKind(opt.action ?? 'card'),
        targetLabel ? `→ ${targetLabel}` : null,
      ]
        .filter(Boolean)
        .join(' ')
    case 'declare_block':
      return t('opt.blockWith', { minion: minion?.name ?? t('card.minionLower') })
    case 'use_ability': {
      const compact = formatCompactOption(opt, view, { includeCardName: true })
      return targetLabel ? `${compact.label} → ${targetLabel}` : compact.label
    }
    case 'transfer':
      return t('opt.transferInSlot', { slot: (opt.slot?.slot ?? 0) + 1 })
    case 'transfer_back':
      return t('opt.transferOutSlot', { slot: (opt.slot?.slot ?? 0) + 1 })
    case 'influence_out':
      return t('opt.influenceOutSlot', { slot: (opt.slot?.slot ?? 0) + 1 })
    case 'draw_crypt':
      return t('opt.drawCryptPool')
    case 'hand_strike':
      return t('opt.handStrikeActor', { actor: actor?.name ?? t('card.minionLower') })
    case 'strike_combat_ends':
      return t('opt.strikeCombatEnds')
    case 'use_maneuver':
      return formatCompactOption(opt, view).label
    case 'use_press':
      return t('opt.pressActor', { actor: actor?.name ?? '' })
    case 'use_prevent':
      return t('opt.preventDamage')
    case 'cast_votes': {
      const side = opt.favor ? t('vote.forCaps') : t('vote.againstCaps')
      const detail = formatVoteAmounts(opt)
      const who = minion?.name ?? t('card.minion')
      return detail
        ? t('vote.describeMinionDetail', { minion: who, side, detail })
        : t('vote.describeMinion', { minion: who, side })
    }
    case 'cast_edge': {
      const side = opt.favor ? t('vote.forCaps') : t('vote.againstCaps')
      const detail = formatVoteAmounts(opt)
      return detail
        ? t('vote.describeEdgeDetail', { side, detail })
        : t('vote.describeEdge', { side })
    }
    case 'cast_card_vote': {
      const side = opt.favor ? t('vote.forCaps') : t('vote.againstCaps')
      const detail = formatVoteAmounts(opt)
      const burnsPool = opt.effects?.some((e) => e.kind === 'pool' && (e.n ?? 0) < 0)
      if (burnsPool) {
        return detail
          ? t('vote.describePoolDetail', { side, detail })
          : t('vote.describePool', { side })
      }
      return detail
        ? t('vote.describeCardVoteDetail', { side, detail })
        : t('vote.describeCardVote', { side })
    }
    case 'cast_granted_votes': {
      const side = opt.favor ? t('vote.forCaps') : t('vote.againstCaps')
      const detail = formatVoteAmounts(opt)
      return detail
        ? t('vote.describeGrantedDetail', { side, detail })
        : t('vote.describeGranted', { side })
    }
    case 'burn_for_vote': {
      const side = opt.favor ? t('vote.forCaps') : t('vote.againstCaps')
      const detail = formatVoteAmounts(opt)
      const card = cardName ?? t('card.genericLower')
      return detail
        ? t('vote.describeBurnCardDetail', { card, side, detail })
        : t('vote.describeBurnCard', { card, side })
    }
    case 'edge_pool':
      return t('opt.edgePoolLong')
    case 'set_x':
      return formatSetXOption(opt, decision).label
    case 'pay_rescue':
      return t('opt.payBloodN', { n: opt.amount ?? 0 })
    case 'choose_seat':
      return targetLabel ?? t('opt.chooseSeat')
    case 'choose_minion':
      return minion?.name ?? t('opt.chooseMinion')
    case 'choose_clan':
    case 'choose_circle':
      return formatValueId(opt.value) || opt.kind.replace(/_/g, ' ')
    case 'choose_discipline':
      return formatDisciplineName(opt.value) || t('opt.chooseDiscipline')
    case 'slot':
      return opt.value ? formatDisciplineName(opt.value) : (cardName ?? t('opt.chooseSlot'))
    case 'name_card':
      return t('opt.nameCard')
    case 'discard':
      return t('opt.discardNamed', { card: cardName ?? t('card.genericLower') })
    case 'bottom':
      return t('opt.bottomVerb', { card: cardName ?? t('card.genericLower') })
    case 'find_card':
    case 'ash_vampire':
      return cardName ?? t('opt.takeCard')
    case 'take_from': {
      const base = cardName ?? t('opt.takeCard')
      return opt.zone ? t('opt.fromZone', { card: base, zone: formatZone(opt.zone.zone) }) : base
    }
    case 'diablerise':
      return t('opt.diablerizeNamed', { minion: minion?.name ?? t('card.vampireLower') })
    case 'skip_turn':
      return t('opt.skipTurn')
    case 'withdraw_from_game':
      return t('opt.withdrawLong')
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
  const ownTorporCopies = collectOwnTorporCopies(view, decision?.seat)
  const ownInPlayCopies = collectOwnInPlayCopies(view, decision?.seat)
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

  const isOptionalOwnAshPlay = (opt: OptionView): boolean =>
    passOption != null &&
    isNonHandPlayOption(opt) &&
    opt.zone?.zone === 'ash_heap' &&
    opt.zone.seat === decision.seat

  const isOptionalOwnAshPlayOnly =
    nonPass.length > 0 && nonPass.every((o) => isOptionalOwnAshPlay(o))

  const isNonHandPlayWindow =
    nonPass.length > 0 &&
    nonPass.every((o) => isNonHandPlayOption(o)) &&
    !isOptionalOwnAshPlayOnly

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
            zoneLabel: `${seatLetter(z.seat)} ${formatZoneLower(z.zone)}`,
            label: cardId != null ? localizedCardName(cardId) : describeOption(first, view, decision),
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
            ? `${seatLetter(opt.zone.seat)} ${formatZoneLower(opt.zone.zone)}`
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
    const isMeaningful =
      !opt.low_impact &&
      !isOwnPermanentPureBurnOption(opt, view, decision.seat, ownInPlayCopies)
    if (isNonHandPlayOption(opt)) {
      if (!isNonHandPlayWindow && !isOptionalOwnAshPlay(opt)) {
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
    if (
      isRescueOption(opt) &&
      opt.target?.kind === 'card' &&
      ownTorporCopies.has(opt.target.copy) &&
      (!hasView || renderedCopies.has(opt.target.copy))
    ) {
      usableCopies.add(opt.target.copy)
      if (isMeaningful) meaningfulCopies.add(opt.target.copy)
    }
    if (!boundToTable && hasView && opt.kind === 'draw_crypt') {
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
  const hasMenuChoices =
    isMinionActionMenu &&
    (distinctModes.size > 1 ||
      remaining.some((o) => !directCardTargets.includes(o)))
  const menuPillOptions = hasMenuChoices
    ? remaining.filter(
        (o) =>
          !directCardTargets.includes(o) ||
          isEquipFromOption(o) ||
          isRescueOption(o) ||
          o.kind === 'use_ability',
      )
    : []

  const targetFirstModeChoice =
    stage.target != null &&
    stage.cardId == null &&
    stage.modeKey == null &&
    distinctModes.size > 1

  if (targetFirstModeChoice) {
    step = 'mode'
    modePills = buildModePills(remaining, view, stage)
  } else if (stage.actorCopy == null && distinctActors.size > 1) {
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
        (remaining[0]!.kind === 'hand_strike' ||
          candidateHandIds.size > 0 ||
          shouldStageInferiorPlay(remaining[0]!, view) ||
          isOwnPermanentPureBurnOption(
            remaining[0]!,
            view,
            decision.seat,
            ownInPlayCopies,
          ))))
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
    stagedHandId:
      stage.zone || (stage.cardCopy != null && stage.cardId != null)
        ? null
        : (stage.anchorHandId ?? stage.cardId ?? null),
    stagedHandIdx:
      stage.zone || (stage.cardCopy != null && stage.cardId != null)
        ? null
        : (stage.anchorHandIdx ?? null),
    stagedPlayCardId:
      stage.zone || (stage.cardCopy != null && stage.cardId != null)
        ? (stage.cardId ?? null)
        : null,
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

const MODE_LINE_PREFIX_RE = /^((?:\[[^\]]+\]:?\s*(?:or\s+(?=\[))?)+)/

interface PrintedDisciplineMode {
  disciplines: DisciplineLevel[]
  choice: boolean
}

function printedDisciplineModes(card: KrcgCard): PrintedDisciplineMode[] {
  const modes: PrintedDisciplineMode[] = []
  for (const rawLine of stripCardMarkup(card.text).split(/\r?\n/)) {
    const line = rawLine.trim()
    if (!line) continue
    const prefix = line.match(MODE_LINE_PREFIX_RE)
    if (!prefix) continue
    const discs: DisciplineLevel[] = []
    for (const m of prefix[1]!.matchAll(/\[([A-Za-z]{3})\]/g)) {
      const raw = m[1]!
      const lower = raw.toLowerCase()
      if (!DISCIPLINE_KEYS[lower] || lower === 'fli') continue
      const superior = raw === raw.toUpperCase() && raw !== lower
      discs.push({ discipline: lower, superior })
    }
    if (discs.length > 0) {
      modes.push({ disciplines: discs, choice: /\bor\b/i.test(prefix[1]!) })
    }
  }
  return modes
}

function shouldStageInferiorPlay(
  opt: OptionView,
  view: TableView | null,
): boolean {
  if (opt.kind !== 'play' || !isHandCardOption(opt)) return false
  const played = opt.mode?.disciplines
  if (!played || played.length === 0) return false
  const playedInf = new Set(
    played.filter((d) => !d.superior).map((d) => d.discipline.toLowerCase()),
  )
  if (playedInf.size === 0) return false
  const card = getCard(opt.card?.id)
  if (!card || card.kind !== 'Library' || !card.text) return false
  const actorMinion = findCardByCopy(view, optionActorCopy(opt))?.minion
  if (!actorMinion) return false
  const effective = resolveEffectiveDisciplines(
    getCard(actorMinion.card.id)?.disciplines,
    actorMinion.disciplines,
    actorMinion.contested,
  )
  const actorInf = new Set<string>()
  const actorSup = new Set<string>()
  for (const d of effective) {
    const code = d.code.toLowerCase()
    actorInf.add(code)
    if (d.superior) actorSup.add(code)
  }
  if (![...playedInf].some((code) => actorSup.has(code))) return false
  const playedCodes = new Set(played.map((d) => d.discipline.toLowerCase()))
  return printedDisciplineModes(card).some((mode) => {
    if (mode.disciplines.length !== playedCodes.size) return false
    if (!mode.disciplines.every((d) => playedCodes.has(d.discipline))) {
      return false
    }
    if (mode.choice) {
      return mode.disciplines.some(
        (d) => d.superior && playedInf.has(d.discipline) && actorSup.has(d.discipline),
      )
    }
    let upgrades = false
    for (const d of mode.disciplines) {
      if (d.superior) {
        if (!actorSup.has(d.discipline)) return false
        if (playedInf.has(d.discipline)) upgrades = true
      } else if (!actorInf.has(d.discipline)) {
        return false
      }
    }
    return upgrades
  })
}

function finalizeNarrow(
  decision: Decision,
  nextStage: StagedFilter,
  renderedCopies?: Set<number>,
  view?: TableView | null,
): NarrowResult {
  const nonPass = decision.options.filter((o) => o.kind !== 'pass')
  const matches = nonPass.filter((o) =>
    optionMatchesStage(o, nextStage, renderedCopies),
  )
  if (matches.length === 0) return { kind: 'noop' }
  // Stage Hand Strike, single-option inferior plays (when actor holds
  // superior), and own-permanent pure self-burns as anchored pills instead of
  // 1-click auto-submitting.
  if (
    matches.length === 1 &&
    matches[0]!.kind !== 'name_card' &&
    matches[0]!.kind !== 'hand_strike' &&
    !(
      nextStage.modeKey == null &&
      (shouldStageInferiorPlay(matches[0]!, view ?? null) ||
        isOwnPermanentPureBurnOption(matches[0]!, view ?? null, decision.seat))
    )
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
  view: TableView | null = null,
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
    const withActor = finalizeNarrow(
      decision,
      {
        cardId: card.id,
        actorCopy: stagedActor,
        anchorHandId: card.id,
        anchorHandIdx: handIdx,
      },
      undefined,
      view,
    )
    if (withActor.kind !== 'noop') return withActor
  }
  return finalizeNarrow(
    decision,
    {
      cardId: card.id,
      anchorHandId: card.id,
      anchorHandIdx: handIdx,
    },
    undefined,
    view,
  )
}

export function clickBoardCopy(
  decision: Decision | null,
  copy: number | null | undefined,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
  view: TableView | null = null,
): NarrowResult {
  if (!decision || copy == null) return { kind: 'noop' }
  const rendered =
    highlights.renderedCopies.size > 0 ? highlights.renderedCopies : undefined

  if (highlights.step === 'actor' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(
      decision,
      { ...currentStage, actorCopy: copy },
      rendered,
      view,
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
      view,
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
        view,
      )
    }
  }
  if (highlights.step === 'minion' && highlights.candidateCopies.has(copy)) {
    return finalizeNarrow(
      decision,
      { ...currentStage, minionCopy: copy },
      rendered,
      view,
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
  const direct = finalizeNarrow(decision, directStage, rendered, view)
  if (direct.kind !== 'noop') {
    return hasPlayableHand ? { kind: 'stage', stage: directStage } : direct
  }
  // Fall back to usable attached abilities when host has no own actions.
  const attached = decision.options.filter(
    (o) =>
      o.kind === 'use_ability' && !isHandCardOption(o) && o.minion === copy,
  )
  if (attached.length === 0) {
    if (hasPlayableHand) return { kind: 'stage', stage: directStage }
    if (highlights.usableCopies.has(copy)) {
      return finalizeNarrow(
        decision,
        { target: { kind: 'card', copy }, anchorCopy: copy },
        rendered,
        view,
      )
    }
    return { kind: 'noop' }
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
      view,
    )
  }
  return finalizeNarrow(
    decision,
    { minionCopy: copy, anchorCopy: copy },
    rendered,
    view,
  )
}

export function clickSeat(
  decision: Decision | null,
  seat: number,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
  view: TableView | null = null,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  const rendered =
    highlights.renderedCopies.size > 0 ? highlights.renderedCopies : undefined
  if (highlights.step === 'target' && highlights.candidateSeats.has(seat)) {
    return finalizeNarrow(
      decision,
      { ...currentStage, target: { kind: 'seat', seat } },
      rendered,
      view,
    )
  }
  if (highlights.usableSeats.has(seat)) {
    return finalizeNarrow(decision, { target: { kind: 'seat', seat } }, rendered, view)
  }
  return { kind: 'noop' }
}

export function clickUncontrolledSlot(
  decision: Decision | null,
  slot: SlotRef,
  currentStage: StagedFilter,
  highlights: InteractionHighlights,
  view: TableView | null = null,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  const rendered =
    highlights.renderedCopies.size > 0 ? highlights.renderedCopies : undefined
  const key = slotKey(slot)
  if (highlights.step === 'slot' && highlights.candidateSlots.has(key)) {
    return finalizeNarrow(decision, { ...currentStage, slot }, rendered, view)
  }
  if (highlights.usableSlots.has(key)) {
    return finalizeNarrow(decision, { slot }, rendered, view)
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

export function selectStoredPlay(
  decision: Decision | null,
  cardId: number,
  hostCopy: number,
  renderedCopies?: Set<number>,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  return finalizeNarrow(
    decision,
    { cardId, cardCopy: hostCopy },
    renderedCopies,
  )
}

export function getPlayableAshCardIds(
  decision: Decision | null,
  seat: number,
): { usable: Set<number>; lowImpact: Set<number> } {
  const usable = new Set<number>()
  const meaningful = new Set<number>()
  const lowImpact = new Set<number>()
  if (!decision) return { usable, lowImpact }
  for (const opt of decision.options) {
    if (
      isNonHandPlayOption(opt) &&
      opt.zone?.zone === 'ash_heap' &&
      opt.zone.seat === seat &&
      opt.card?.id != null
    ) {
      usable.add(opt.card.id)
      if (!opt.low_impact) meaningful.add(opt.card.id)
    }
  }
  for (const id of usable) {
    if (!meaningful.has(id)) lowImpact.add(id)
  }
  return { usable, lowImpact }
}

export function getAshPileRim(
  decision: Decision | null,
  seat: number,
): 'none' | 'usable' | 'low-impact' {
  const { usable, lowImpact } = getPlayableAshCardIds(decision, seat)
  if (usable.size === 0) return 'none'
  for (const id of usable) {
    if (!lowImpact.has(id)) return 'usable'
  }
  return 'low-impact'
}

export function getPlayableStoredCardIds(
  decision: Decision | null,
  hostCopy: number,
): { usable: Set<number>; lowImpact: Set<number> } {
  const usable = new Set<number>()
  const meaningful = new Set<number>()
  const lowImpact = new Set<number>()
  if (!decision) return { usable, lowImpact }
  for (const opt of decision.options) {
    if (
      (opt.kind === 'play' || opt.kind === 'draw_stored') &&
      opt.card?.from === hostCopy &&
      opt.card.id != null
    ) {
      usable.add(opt.card.id)
      if (!opt.low_impact) meaningful.add(opt.card.id)
    }
  }
  for (const id of usable) {
    if (!meaningful.has(id)) lowImpact.add(id)
  }
  return { usable, lowImpact }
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
  view: TableView | null = null,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  const asActor = finalizeNarrow(
    decision,
    {
      cardId,
      actorCopy: targetCopy,
      anchorCopy: targetCopy,
    },
    undefined,
    view,
  )
  if (asActor.kind !== 'noop') return asActor
  return finalizeNarrow(
    decision,
    {
      cardId,
      target: { kind: 'card', copy: targetCopy },
      anchorCopy: targetCopy,
    },
    undefined,
    view,
  )
}

export function dropCardOnSeat(
  decision: Decision | null,
  cardId: number,
  seat: number,
  view: TableView | null = null,
): NarrowResult {
  if (!decision) return { kind: 'noop' }
  return finalizeNarrow(
    decision,
    {
      cardId,
      target: { kind: 'seat', seat },
      anchorHandId: cardId,
    },
    undefined,
    view,
  )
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
  hoverSource?: 'board' | 'hand'
  handIdx?: number | null
  faceDown?: boolean
  cryptBack?: boolean
}

export interface HoverActionHint {
  action: 'submit' | 'stage' | 'blocked'
  label: string
  tone: 'usable' | 'low-impact' | 'block' | 'candidate' | 'muted'
}

function formatUnplayableDisciplineList(detail: string): string {
  return detail
    .split('/')
    .map((raw) => {
      const code = raw.trim()
      if (!code) return ''
      const name = formatDiscipline(code)
      const isSup = code === code.toUpperCase() && code !== code.toLowerCase()
      return isSup ? `${name} (${t('discipline.supShort')})` : name
    })
    .filter(Boolean)
    .join(' / ')
}

export type UnplayableEntry =
  | UnplayableCard
  | UnplayableActorCard
  | UnplayableInPlay
  | {
      reason: UnplayableReason
      expected?: UnplayableCard['expected']
      condition?: UnplayableCondition | null
      source?: number | null
      detail?: string | null
      n?: number | null
    }

function formatDetailList(
  detail: string | null | undefined,
  kind: 'sect' | 'title' | 'clan' | 'path' | 'cardKind',
): string | null {
  if (!detail) return null
  if (kind === 'path') {
    const label = formatValue(detail)
    return label || null
  }
  const parts = detail
    .split('/')
    .map((raw) => raw.trim())
    .filter(Boolean)
    .map((part) => {
      if (kind === 'sect') return formatSect(part) ?? part
      if (kind === 'title') {
        const key = TITLE_ID_KEYS[part.toLowerCase()]
        return key ? t(key) : part.replace(/_/g, ' ')
      }
      if (kind === 'clan') return formatValue(part)
      const subKey = UNPLAYABLE_SUBTYPE_KEYS[part.toLowerCase()]
      if (subKey) return t(subKey)
      const typeKey = CARD_TYPE_KEYS[part.toLowerCase()]
      if (typeKey) return t(typeKey)
      return formatCardType(part)
    })
    .filter(Boolean)
  return parts.length > 0 ? parts.join(' / ') : null
}

function formatUnplayableCondition(entry: UnplayableEntry): string | null {
  const cond = entry.condition
  if (!cond || cond === 'unknown') return null
  const n = entry.n ?? undefined

  switch (cond) {
    case 'not_enough_other_methuselahs':
      return t('unplayable.cond.not_enough_other_methuselahs', { n: n ?? 2 })
    case 'not_enough_methuselahs':
      return t('unplayable.cond.not_enough_methuselahs', { n: n ?? 2 })
    case 'no_methuselah_without_high_cap':
      return t('unplayable.cond.no_methuselah_without_high_cap', { n: n ?? 0 })
    case 'not_enough_eligible_minions':
      return (n ?? 1) <= 1
        ? t('unplayable.cond.no_eligible_minion')
        : t('unplayable.cond.not_enough_eligible_minions', { n: n! })
    case 'not_enough_ash_cards': {
      const kind = formatDetailList(entry.detail, 'cardKind')
      const count = n ?? 1
      if (kind) {
        return count > 1
          ? t('unplayable.cond.not_enough_ash_cards_of_n', { n: count, kind })
          : t('unplayable.cond.not_enough_ash_cards_of', { kind })
      }
      return count > 1
        ? t('unplayable.cond.not_enough_ash_cards_n', { n: count })
        : t('unplayable.cond.not_enough_ash_cards')
    }
    case 'no_eligible_card_in_play': {
      const kind = formatDetailList(entry.detail, 'cardKind')
      return kind
        ? t('unplayable.cond.no_eligible_card_in_play_of', { kind })
        : t('unplayable.cond.no_eligible_card_in_play')
    }
    case 'no_employable_in_hand': {
      const kind = formatDetailList(entry.detail, 'cardKind')
      return kind
        ? t('unplayable.cond.no_employable_in_hand_of', { kind })
        : t('unplayable.cond.no_employable_in_hand')
    }
    case 'no_eligible_vampire_of_clan': {
      const clan = formatDetailList(entry.detail, 'clan')
      return clan
        ? t('unplayable.cond.no_eligible_vampire_of_clan', { clan })
        : t('unplayable.cond.no_target_vampire')
    }
    case 'not_enough_discard_cards': {
      const count = n ?? 1
      return count > 1
        ? t('unplayable.cond.not_enough_discard_cards_n', { n: count })
        : t('unplayable.cond.not_enough_discard_cards')
    }
    case 'no_matching_ash_card': {
      const kind = formatDetailList(entry.detail, 'cardKind')
      return kind
        ? t('unplayable.cond.no_matching_ash_card_of', { kind })
        : t('unplayable.cond.no_matching_ash_card')
    }
    case 'requires_sect': {
      const sect = formatDetailList(entry.detail, 'sect')
      return sect
        ? t('unplayable.cond.requires_sect', { sect })
        : t('unplayable.missing_requirement')
    }
    case 'requires_title': {
      const title = formatDetailList(entry.detail, 'title')
      return title
        ? t('unplayable.cond.requires_title_of', { title })
        : t('unplayable.cond.requires_title')
    }
    case 'requires_clan': {
      const clan = formatDetailList(entry.detail, 'clan')
      return clan
        ? t('unplayable.cond.requires_clan', { clan })
        : t('unplayable.missing_requirement')
    }
    case 'requires_not_clan': {
      const clan = formatDetailList(entry.detail, 'clan')
      return clan
        ? t('unplayable.cond.requires_not_clan', { clan })
        : t('unplayable.missing_requirement')
    }
    case 'requires_path': {
      const path = formatDetailList(entry.detail, 'path')
      return path
        ? t('unplayable.cond.requires_path', { path })
        : t('unplayable.missing_requirement')
    }
    case 'requires_capacity_at_least':
      return t('unplayable.cond.requires_capacity_at_least', { n: n ?? 1 })
    case 'requires_capacity_at_most':
      return t('unplayable.cond.requires_capacity_at_most', { n: n ?? 1 })
    case 'requires_control_sect': {
      const sect = formatDetailList(entry.detail, 'sect')
      if (!sect) return t('unplayable.missing_requirement')
      return (n ?? 1) > 1
        ? t('unplayable.cond.requires_control_sect_n', { n: n!, sect })
        : t('unplayable.cond.requires_control_sect', { sect })
    }
    case 'requires_control_title': {
      const title = formatDetailList(entry.detail, 'title')
      return title
        ? t('unplayable.cond.requires_control_title_of', { title })
        : t('unplayable.cond.requires_control_title')
    }
    case 'requires_control_clan': {
      const clan = formatDetailList(entry.detail, 'clan')
      if (!clan) return t('unplayable.missing_requirement')
      return (n ?? 1) > 1
        ? t('unplayable.cond.requires_control_clan_n', { n: n!, clan })
        : t('unplayable.cond.requires_control_clan', { clan })
    }
    case 'already_has_copy':
      return entry.source != null
        ? t('unplayable.cond.already_has_copy_of', {
            card: localizedCardName(entry.source),
          })
        : t('unplayable.cond.already_has_copy')
    case 'requires_counters': {
      const count = n ?? 1
      return count > 1
        ? t('unplayable.cond.requires_counters_n', { n: count })
        : t('unplayable.cond.requires_counters')
    }
    case 'requires_library_cards': {
      const count = n ?? 1
      return count > 1
        ? t('unplayable.cond.requires_library_cards_n', { n: count })
        : t('unplayable.cond.requires_library_cards')
    }
    case 'requires_gehenna_in_play':
      return (n ?? 1) > 1
        ? t('unplayable.cond.requires_gehenna_in_play_n', { n: n! })
        : t('unplayable.cond.requires_gehenna_in_play')
    case 'requires_hand_cards':
      return (n ?? 1) > 1
        ? t('unplayable.cond.requires_hand_cards_n', { n: n! })
        : t('unplayable.cond.requires_hand_cards')
    case 'no_target_card_in_play': {
      const kind = formatDetailList(entry.detail, 'cardKind')
      return kind
        ? t('unplayable.cond.no_target_card_in_play_of', { kind })
        : t('unplayable.cond.no_target_card_in_play')
    }
    default: {
      const key = UNPLAYABLE_CONDITION_KEYS[cond]
      return key ? t(key) : null
    }
  }
}

export function formatUnplayableReason(entry: UnplayableEntry): string {
  const condLabel = formatUnplayableCondition(entry)
  if (condLabel) return condLabel
  const expected = 'expected' in entry ? entry.expected : undefined
  if (entry.reason === 'wrong_window' && expected) {
    const win = formatExpectedWindow(expected)
    if (win) return t('unplayable.wrong_window_expected', { window: win })
  }
  if (entry.reason === 'barred' && entry.source != null) {
    return t('unplayable.barred_by', { card: localizedCardName(entry.source) })
  }
  if (entry.reason === 'missing_discipline' && entry.detail) {
    const disc = formatUnplayableDisciplineList(entry.detail)
    if (disc) return t('unplayable.missing_discipline_detail', { disc })
  }
  const key = UNPLAYABLE_REASON_KEYS[entry.reason]
  return key ? t(key) : t('unplayable.unknown')
}

export function formatStatBreakdown(
  parts: readonly StatPart[] | undefined,
  total: number,
): string | null {
  if (!parts || parts.length === 0) return null
  if (parts.length === 1 && parts[0]!.kind === 'base') return null
  const display =
    parts.length > 1
      ? parts.filter((p) => !(p.kind === 'base' && p.n === 0))
      : parts
  if (display.length === 0) return null

  const labelFor = (p: StatPart): string =>
    p.kind === 'card' && p.card != null
      ? localizedCardName(p.card)
      : formatStatSourceKind(p.kind)

  const segments = display.map((p, idx) => {
    const lbl = labelFor(p)
    if (idx === 0) return `${p.n} ${lbl}`
    const sign = p.n >= 0 ? '+' : '−'
    return `${sign} ${Math.abs(p.n)} ${lbl}`
  })
  const expr = segments.join(' ')
  return display.length > 1 ? `${expr} = ${total}` : expr
}

export interface FormattedActiveEffect {
  scopeLabel: string
  summary: string
  cardId: number | null
}

function formatSignedNumber(n: number): string {
  return n >= 0 ? `+${n}` : `−${Math.abs(n)}`
}

export function formatActiveEffect(
  effect: ActiveEffectView,
  view: TableView | null,
  viewerSeat: number | null = null,
): FormattedActiveEffect {
  let scopeLabel = formatActiveEffectScope(effect.scope)
  if (effect.minion != null) {
    const found = findCardByCopy(view, effect.minion)
    if (found) scopeLabel = found.name
  } else if (effect.seat != null) {
    scopeLabel =
      viewerSeat != null && effect.seat === viewerSeat
        ? t('seat.you')
        : t('seat.label', { seat: seatLetter(effect.seat) })
  }

  const cardId = effect.card ?? null
  let summary: string
  switch (effect.kind) {
    case 'card_barred':
      summary =
        cardId != null
          ? t('activeEffect.card_barred_named', { card: localizedCardName(cardId) })
          : t('activeEffect.card_barred')
      break
    case 'clan_block_ban':
      summary = effect.detail
        ? t('activeEffect.clan_block_ban_named', { clan: formatClanId(effect.detail) })
        : t('activeEffect.clan_block_ban')
      break
    case 'blocker_clan_ban':
      summary = effect.detail
        ? t('activeEffect.blocker_clan_ban_named', { clan: formatClanId(effect.detail) })
        : t('activeEffect.blocker_clan_ban')
      break
    case 'modifier_bar':
      summary = effect.detail
        ? t('activeEffect.modifier_bar_detail', {
            detail: DISCIPLINE_KEYS[effect.detail.toLowerCase()]
              ? formatDiscipline(effect.detail)
              : formatValue(effect.detail),
          })
        : t('activeEffect.modifier_bar')
      break
    case 'block_restriction':
      if (effect.detail === 'allies') summary = t('activeEffect.block_restriction_allies')
      else if (effect.detail === 'vampires') summary = t('activeEffect.block_restriction_vampires')
      else if (effect.detail === 'titled') summary = t('activeEffect.block_restriction_titled')
      else summary = t('activeEffect.block_restriction')
      break
    case 'lasting_effect':
      if (cardId != null) {
        const name = localizedCardName(cardId)
        summary =
          effect.n != null && effect.n > 0
            ? t('activeEffect.lasting_effect_counters', {
                card: name,
                counters: tp('unit.counter', effect.n),
              })
            : name
      } else {
        summary = t('activeEffect.lasting_effect')
      }
      break
    case 'timed_modifier': {
      const d = effect.detail ?? ''
      const signed = effect.n != null ? formatSignedNumber(effect.n) : ''
      if (d === 'hand_size' && effect.n != null) {
        summary = t('activeEffect.timed.hand_size', { signed })
      } else if (d === 'hunt_stealth' && effect.n != null) {
        summary = t('activeEffect.timed.hunt_stealth', { signed })
      } else if (d === 'extra_draws' && effect.n != null) {
        summary = t('activeEffect.timed.extra_draws', { signed })
      } else if (d === 'minion_stealth' && effect.n != null) {
        summary = t('activeEffect.timed.minion_stealth', { signed })
      } else if (d === 'vampire_stealth' && effect.n != null) {
        summary = t('activeEffect.timed.vampire_stealth', { signed })
      } else if (d === 'no_transfers') {
        summary = t('activeEffect.timed.no_transfers')
      } else if (d === 'stealth' && effect.n != null) {
        summary = t('activeEffect.timed.stealth', { signed })
      } else if (d === 'strength' && effect.n != null) {
        summary = t('activeEffect.timed.strength', { signed })
      } else if (d === 'bleed' && effect.n != null) {
        summary = t('activeEffect.timed.bleed', { signed })
      } else if (d === 'votes' && effect.n != null) {
        summary = t('activeEffect.timed.votes', { signed })
      } else if (d === 'aggravated_hands') {
        summary = t('activeEffect.timed.aggravated_hands')
      } else if (d && DISCIPLINE_KEYS[d.toLowerCase()]) {
        summary = t('activeEffect.timed.superior_disc', { disc: formatDiscipline(d) })
      } else if (effect.n != null) {
        summary = t('activeEffect.timed_modifier_n', { signed })
      } else {
        summary = t('activeEffect.timed_modifier')
      }
      break
    }
    default: {
      const key = ACTIVE_EFFECT_KIND_KEYS[effect.kind]
      summary = key ? t(key) : t('activeEffect.unknown')
      break
    }
  }

  return { scopeLabel, summary, cardId }
}

function formatHoverPlayMode(
  opt: OptionView,
  view: TableView | null,
): string | null {
  const mode = opt.mode
  if (!mode) return null
  const parts: string[] = []
  if (mode.card_type) parts.push(formatCardType(mode.card_type).toLowerCase())
  if (mode.disciplines && mode.disciplines.length > 0) {
    parts.push(
      mode.disciplines
        .map((d) =>
          d.superior ? d.discipline.toUpperCase() : d.discipline.toLowerCase(),
        )
        .join(' '),
    )
  }
  if (parts.length === 0 && mode.apart && mode.apart.length > 0) {
    const apart = formatEffectsSummary(mode.apart, view)
    if (apart) parts.push(apart)
  }
  return parts.length > 0 ? parts.join(' · ') : null
}

function formatHoverTargetLabel(
  opt: OptionView,
  view: TableView | null,
): string | null {
  if (!opt.target) return null
  if (opt.target.kind === 'seat') {
    return t('seat.label', { seat: seatLetter(opt.target.seat) })
  }
  return (
    findCardByCopy(view, opt.target.copy)?.name ??
    t('card.numbered', { n: opt.target.copy })
  )
}

function formatHoverActionVerb(
  opt: OptionView,
  view: TableView | null,
  decision: Decision,
  combatPressState: CombatPressState,
  fromHand: boolean,
): string | null {
  if (opt.kind === 'play') {
    const modeStr = formatHoverPlayMode(opt, view)
    if (fromHand) {
      return modeStr ? t('loupe.hint.playMode', { mode: modeStr }) : t('opt.play')
    }
    const cardName = opt.card?.id != null ? localizedCardName(opt.card.id) : null
    if (cardName) {
      return modeStr
        ? `${t('loupe.hint.playNamed', { card: cardName })} (${modeStr})`
        : t('loupe.hint.playNamed', { card: cardName })
    }
    return modeStr ? t('loupe.hint.playMode', { mode: modeStr }) : t('opt.play')
  }
  if (opt.kind === 'take_action' && opt.action) {
    return formatActionKind(opt.action)
  }
  if (opt.kind === 'use_ability') {
    return formatCompactOption(opt, view, {
      decision,
      combatPressState,
      includeCardName: false,
    }).label
  }
  return null
}

function formatHoverSubmitLabel(
  opt: OptionView,
  view: TableView | null,
  decision: Decision,
  stage: StagedFilter,
  highlights: InteractionHighlights,
  combatPressState: CombatPressState,
  hoveredCopy: number | null,
  fromHand: boolean,
  isCandidate: boolean,
): string {
  const targetLabel = formatHoverTargetLabel(opt, view)
  if (opt.kind === 'play') {
    const modeStr = formatHoverPlayMode(opt, view)
    if (fromHand) {
      const base = modeStr
        ? t('loupe.hint.playMode', { mode: modeStr })
        : t('opt.play')
      if (targetLabel) return `${base} → ${targetLabel}`
      const actorName =
        opt.actor != null &&
        stage.actorCopy == null &&
        stage.cardCopy == null &&
        stage.minionCopy == null
          ? findCardByCopy(view, opt.actor)?.name ?? null
          : null
      return actorName ? `${base} — ${actorName}` : base
    }
    const cardName = opt.card?.id != null ? localizedCardName(opt.card.id) : null
    const base = cardName
      ? modeStr
        ? `${t('loupe.hint.playNamed', { card: cardName })} (${modeStr})`
        : t('loupe.hint.playNamed', { card: cardName })
      : modeStr
        ? t('loupe.hint.playMode', { mode: modeStr })
        : t('opt.play')
    if (
      targetLabel &&
      (opt.target?.kind !== 'card' || opt.target.copy !== hoveredCopy)
    ) {
      return `${base} → ${targetLabel}`
    }
    return base
  }
  if (opt.kind === 'bottom') {
    const isTop =
      decision.purpose === 'bottom' && decision.about?.detail === 'top'
    return isTop ? t('opt.putOnTop') : t('opt.bottom')
  }
  if (opt.kind === 'burn_for_vote') {
    return formatVoteOption(opt, false).label
  }
  if (opt.kind === 'declare_block') {
    return t('opt.block')
  }
  if (opt.kind === 'take_action') {
    const base = opt.action ? formatActionKind(opt.action) : t('opt.play')
    if (
      targetLabel &&
      (!isCandidate || opt.action === 'equip_from') &&
      (opt.target?.kind !== 'card' || opt.target.copy !== hoveredCopy)
    ) {
      return `${base} → ${targetLabel}`
    }
    return base
  }
  if (opt.kind === 'use_ability') {
    const otherSource =
      isCandidate ||
      (opt.card?.copy != null &&
        hoveredCopy != null &&
        opt.card.copy !== hoveredCopy)
    const base = formatCompactOption(opt, view, {
      decision,
      combatPressState,
      includeCardName: otherSource,
    }).label
    if (
      !isCandidate &&
      targetLabel &&
      (opt.target?.kind !== 'card' || opt.target.copy !== hoveredCopy)
    ) {
      return `${base} → ${targetLabel}`
    }
    return base
  }
  if (opt.kind === 'resolve_rider' || opt.kind === 'resolve_printed') {
    const detail =
      formatPurposeActionLabel(decision, view) ??
      formatEffectsSummary(opt.effects, view)
    return detail ?? t('loupe.hint.resolveEffect')
  }
  if (opt.kind === 'choose_minion' || opt.kind === 'choose_card') {
    return formatEffectsSummary(opt.effects, view) ?? t('loupe.hint.choose')
  }
  if (opt.kind === 'burn_in_play') return t('loupe.hint.burnCard')
  if (opt.kind === 'take_equipment') return t('loupe.hint.takeEquipment')
  if (opt.kind === 'burn_blood_from') return t('opt.burnBloodOne')
  if (opt.kind === 'unlock_infernal') return t('opt.unlockInfernal')
  if (opt.kind === 'unlock_for_blood') {
    const bloodEff = opt.effects?.find((e) => e.kind === 'blood')
    const hasExplicitFreeUnlock =
      !bloodEff && Boolean(opt.effects?.some((e) => e.kind === 'unlock'))
    if (hasExplicitFreeUnlock) return t('opt.unlock')
    const cost =
      bloodEff?.n != null
        ? Math.abs(bloodEff.n)
        : opt.amount != null
          ? Math.abs(opt.amount)
          : 1
    return t('opt.burnBloodToUnlock', { n: cost, unlock: t('opt.unlock') })
  }
  if (opt.kind === 'pay_contest') return t('opt.contestPay')
  if (opt.kind === 'yield_contest') return t('opt.contestYield')
  if (opt.kind === 'diablerise') return t('opt.diablerize')
  if (highlights.step === 'target' && isCandidate && !opt.effects?.length) {
    return t('opt.targetFallback')
  }
  return formatCompactOption(opt, view, {
    decision,
    combatPressState,
    includeCardName: false,
  }).label
}

function formatHoverStageLabel(
  nextInter: InteractionHighlights,
  view: TableView | null,
  decision: Decision,
  combatPressState: CombatPressState,
  fromHand: boolean,
): string {
  const firstOpt = nextInter.remaining[0]
  const sharedVerb = (() => {
    if (!firstOpt) return null
    const first = formatHoverActionVerb(
      firstOpt,
      view,
      decision,
      combatPressState,
      fromHand,
    )
    if (!first) return null
    const allMatch = nextInter.remaining.every(
      (o) =>
        formatHoverActionVerb(o, view, decision, combatPressState, fromHand) ===
        first,
    )
    return allMatch ? first : null
  })()

  if (nextInter.step === 'mode') {
    const labels: string[] = []
    for (const p of nextInter.modePills) {
      if (p.label && !labels.includes(p.label)) labels.push(p.label)
    }
    if (nextInter.candidateCopies.size > 0) {
      for (const o of nextInter.remaining) {
        if (
          o.target?.kind === 'card' &&
          nextInter.candidateCopies.has(o.target.copy)
        ) {
          const lbl = formatHoverActionVerb(
            o,
            view,
            decision,
            combatPressState,
            fromHand,
          )
          if (lbl && !labels.includes(lbl)) labels.push(lbl)
        }
      }
    }
    const handCount = nextInter.candidateHandIds.size
    if (labels.length === 1) {
      if (handCount > 0) {
        return t('loupe.hint.modePlusHand', { mode: labels[0]!, n: handCount })
      }
      return labels[0]!
    }
    if (labels.length === 2) {
      if (handCount > 0) {
        return `${labels[0]!} / ${labels[1]!} · +${handCount}`
      }
      return `${labels[0]!} / ${labels[1]!}`
    }
    if (labels.length >= 3) {
      return `${labels[0]!} / ${labels[1]!} · +${labels.length - 2 + handCount}`
    }
    return t('loupe.hint.chooseMode')
  }
  if (nextInter.step === 'target') {
    return sharedVerb
      ? t('loupe.hint.actionChooseTarget', { action: sharedVerb })
      : t('loupe.hint.chooseTarget')
  }
  if (nextInter.step === 'actor' || nextInter.step === 'minion') {
    return sharedVerb
      ? t('loupe.hint.actionChooseMinion', { action: sharedVerb })
      : t('opt.chooseMinion')
  }
  if (nextInter.step === 'slot') {
    return sharedVerb
      ? t('loupe.hint.actionChooseSlot', { action: sharedVerb })
      : t('loupe.hint.chooseSlot')
  }
  if (nextInter.step === 'hand') {
    return tp('loupe.hint.chooseHandCard', nextInter.candidateHandIds.size)
  }
  if (nextInter.step === 'name_card') {
    return t('loupe.hint.nameCard')
  }
  const choiceLabels: string[] = []
  for (const o of nextInter.remaining) {
    const lbl = formatCompactOption(o, view, {
      decision,
      combatPressState,
      includeCardName: false,
    }).label
    if (lbl && !choiceLabels.includes(lbl)) choiceLabels.push(lbl)
  }
  if (choiceLabels.length === 2) {
    return `${choiceLabels[0]!} / ${choiceLabels[1]!}`
  }
  if (choiceLabels.length >= 3) {
    return `${choiceLabels[0]!} / ${choiceLabels[1]!} · +${choiceLabels.length - 2}`
  }
  return tp('loupe.hint.chooseOption', Math.max(1, nextInter.remaining.length))
}

export function getHoverActionHint(
  hovered: LoupeSubject | null,
  decision: Decision | null,
  view: TableView | null,
  stage: StagedFilter,
  highlights: InteractionHighlights,
  combatPressState: CombatPressState = 'none',
): HoverActionHint | null {
  if (!hovered || !decision) return null

  if (hovered.hoverSource === 'hand') {
    if (hovered.cardId == null) return null
    const handIdx = hovered.handIdx ?? 0
    const rim = getHandCardRim(hovered.cardId, handIdx, highlights)
    if (rim !== 'usable' && rim !== 'low-impact' && rim !== 'candidate') {
      if (rim === 'none') {
        const stagedMinion =
          stage.actorCopy ??
          stage.minionCopy ??
          (stage.cardId == null ? (stage.cardCopy ?? null) : null)
        if (highlights.hasStage && stagedMinion != null) {
          const actorBlocked = decision.unplayable_by_actor?.find(
            (u) => u.minion === stagedMinion && u.id === hovered.cardId,
          )
          if (actorBlocked) {
            return {
              action: 'blocked',
              label: formatUnplayableReason(actorBlocked),
              tone: 'muted',
            }
          }
        }
        const blocked = decision.unplayable?.find((u) => u.id === hovered.cardId)
        if (blocked) {
          return {
            action: 'blocked',
            label: formatUnplayableReason(blocked),
            tone: 'muted',
          }
        }
      }
      return null
    }
    const result = clickHandCard(decision, { id: hovered.cardId }, handIdx, stage, view)
    if (result.kind === 'noop') return null
    const tone: HoverActionHint['tone'] =
      rim === 'candidate'
        ? 'candidate'
        : rim === 'low-impact'
          ? 'low-impact'
          : 'usable'
    if (result.kind === 'submit') {
      return {
        action: 'submit',
        label: formatHoverSubmitLabel(
          result.option,
          view,
          decision,
          stage,
          highlights,
          combatPressState,
          null,
          true,
          rim === 'candidate',
        ),
        tone,
      }
    }
    if (Object.keys(result.stage).length === 0) return null
    const nextInter = computeInteraction(decision, view, result.stage)
    return {
      action: 'stage',
      label: formatHoverStageLabel(
        nextInter,
        view,
        decision,
        combatPressState,
        true,
      ),
      tone,
    }
  }

  if (hovered.hoverSource === 'board') {
    const copy = hovered.minion?.card.copy ?? hovered.inPlay?.card.copy ?? null
    if (copy == null || highlights.stagedCopy === copy) return null
    const hostCopy = highlights.attachmentHosts.get(copy)
    const isEquipFromAttachment =
      (highlights.step === 'target' || highlights.step === 'mode') &&
      hostCopy != null &&
      highlights.candidateCopies.has(hostCopy) &&
      highlights.remaining.some(
        (o) =>
          isEquipFromOption(o) &&
          o.target?.kind === 'card' &&
          o.target.copy === hostCopy,
      )
    const isCandidate =
      highlights.candidateCopies.has(copy) || isEquipFromAttachment
    const isUsable =
      highlights.step === 'none' && highlights.usableCopies.has(copy)
    const attachedFallback =
      highlights.step === 'none' && !isUsable
        ? decision.options.filter(
            (o) =>
              o.kind === 'use_ability' &&
              !isHandCardOption(o) &&
              o.minion === copy,
          )
        : []
    if (!isCandidate && !isUsable && attachedFallback.length === 0) {
      if (!highlights.hasStage) {
        const blocked = decision.unplayable_in_play?.find((u) => u.copy === copy)
        if (blocked) {
          return {
            action: 'blocked',
            label: formatUnplayableReason(blocked),
            tone: 'muted',
          }
        }
      }
      return null
    }
    const result = clickBoardCopy(decision, copy, stage, highlights, view)
    if (result.kind === 'noop') return null
    const attachedCopies = attachedFallback
      .map((o) => isBoardCardOption(o))
      .filter((c): c is number => c != null)
    const attachedLowImpact =
      attachedFallback.length > 0 &&
      (attachedCopies.length > 0
        ? attachedCopies.every((c) => highlights.lowImpactCopies.has(c))
        : attachedFallback.every((o) => Boolean(o.low_impact)))
    const tone: HoverActionHint['tone'] = isCandidate
      ? 'candidate'
      : highlights.blockCopies.has(copy)
        ? 'block'
        : isUsable
          ? highlights.lowImpactCopies.has(copy)
            ? 'low-impact'
            : 'usable'
          : attachedLowImpact
            ? 'low-impact'
            : 'usable'
    if (result.kind === 'submit') {
      return {
        action: 'submit',
        label: formatHoverSubmitLabel(
          result.option,
          view,
          decision,
          stage,
          highlights,
          combatPressState,
          copy,
          false,
          isCandidate,
        ),
        tone,
      }
    }
    if (Object.keys(result.stage).length === 0) return null
    const nextInter = computeInteraction(decision, view, result.stage)
    return {
      action: 'stage',
      label: formatHoverStageLabel(
        nextInter,
        view,
        decision,
        combatPressState,
        false,
      ),
      tone,
    }
  }

  return null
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
  if (params.decision?.window === 'card_as_played') {
    if (params.decision.play != null && params.decision.source?.id != null) {
      return { cardId: params.decision.source.id }
    }
    if (limboCard != null) {
      return { cardId: limboCard.id }
    }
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
  tag: string
  seat?: number
  disciplines?: DisciplineLevel[]
}

export function getResolvingCard(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
): ResolvingCardSource | null {
  const limbo = resolveLimboCard(view)
  if (decision?.window === 'card_as_played') {
    if (decision.play != null && decision.source?.id != null) {
      const discs = decision.play.mode?.disciplines ?? []
      return {
        id: decision.source.id,
        tag: t('resolving.tag.as_played'),
        seat: decision.play.seat,
        ...(discs.length > 0 ? { disciplines: discs } : {}),
      }
    }
    if (limbo != null) {
      return {
        id: limbo.id,
        tag: t('resolving.tag.as_played'),
        seat: limbo.seat,
      }
    }
  }
  const srcId = decision?.source?.id ?? null
  const refId = resolveReferendumCardId(view)
  const actId = resolveActionCardId(view)
  const actionDiscs = resolveActionDisciplines(view)
  if (srcId != null) {
    return {
      id: srcId,
      tag: t('resolving.tag.resolving'),
      ...(srcId === actId && actionDiscs.length > 0
        ? { disciplines: actionDiscs }
        : {}),
    }
  }
  if (refId != null) return { id: refId, tag: t('resolving.tag.vote') }
  if (actId != null) {
    return {
      id: actId,
      tag: t('resolving.tag.action'),
      ...(actionDiscs.length > 0 ? { disciplines: actionDiscs } : {}),
    }
  }
  if (limbo != null) {
    return {
      id: limbo.id,
      tag: t('resolving.tag.playing'),
      seat: limbo.seat,
    }
  }
  const stagedId = inter.stagedHandId ?? inter.stagedPlayCardId ?? null
  if (stagedId != null) return { id: stagedId, tag: t('resolving.tag.playing') }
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
  const key = COMBAT_WINDOW_KEYS[window as CombatWindow]
  return key ? t(key) : window.replace(/^combat_/, '').replace(/_/g, ' ')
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
    if (o.kind !== 'use_ability') return false
    const combatantCopy =
      o.minion != null && combatCopies.has(o.minion)
        ? o.minion
        : o.actor != null && combatCopies.has(o.actor)
          ? o.actor
          : o.card?.copy != null && combatCopies.has(o.card.copy)
            ? o.card.copy
            : null
    if (combatantCopy == null) return false
    if (o.target == null) return true
    return (
      decision.window === 'combat_strike' &&
      o.target.kind === 'card' &&
      inter.attachmentHosts.get(o.target.copy) === combatantCopy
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
  if (hasContinueActionDecision(decision)) {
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
  if (decision.window === 'draw') return []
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
      decision.window === 'torpor_block' ||
      hasContinueActionDecision(decision)) &&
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
  if (resolveTabletopAction(view, null, decision) == null) return []
  if (inter.step !== 'none') return []
  const isContinue = hasContinueActionDecision(decision)
  if (decision.window !== 'torpor_block' && !isContinue) return []
  const list = isContinue
    ? inter.globalOptions.filter((o) => !isNonHandPlayOption(o))
    : decision.options.filter(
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
      const who = isViewer ? t('seat.youCaps') : t('seat.label', { seat: seatLetter(seat) })
      let label = hasBothSeatsAndAlloc ? t('refTerm.target', { who }) : who
      let tone: ReferendumTermChip['tone'] = 'target'
      if (chosenEff?.kind === 'pool') {
        if ((chosenEff.n ?? 0) > 0) {
          label = t('refTerm.gainN', { who, n: chosenEff.n! })
          tone = 'alloc'
        } else if (chosenEff.detail === 'allocated') {
          label =
            chosenEff.n != null && chosenEff.n < 0
              ? t('refTerm.loseN', { who, n: Math.abs(chosenEff.n) })
              : t('refTerm.lose', { who })
          tone = 'target'
        } else if ((chosenEff.n ?? 0) < 0) {
          label = t('refTerm.burnN', { who, n: Math.abs(chosenEff.n!) })
          tone = 'target'
        }
      } else if (chosenEff?.kind === 'discard') {
        label = t('refTerm.discard', { who })
        tone = 'target'
      } else if (chosenEff?.kind === 'steal') {
        label = t('refTerm.takesCard', { who })
        tone = 'alloc'
      } else if (chosenEff?.kind === 'role' && chosenEff.detail === 'edge') {
        label = t('refTerm.edge', { who })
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
      const who = isViewer ? t('seat.youCaps') : t('seat.label', { seat: seatLetter(entry.to.seat) })
      if (ptEff?.kind === 'pool' && (ptEff.n ?? 0) < 0) {
        chips.push({
          label: t('refTerm.burnN', { who, n: entry.points }),
          tone: 'target',
          alert: isViewer,
        })
      } else if (ptEff?.kind === 'pool' && (ptEff.n ?? 0) > 0) {
        chips.push({
          label: t('refTerm.gainN', { who, n: entry.points }),
          tone: 'alloc',
          alert: isViewer,
        })
      } else {
        chips.push({
          label: t('refTerm.points', { who, n: entry.points }),
          tone: 'alloc',
          alert: isViewer,
        })
      }
    } else {
      const found = findCardByCopy(view, entry.to.copy)
      const who = found?.name ?? `#${entry.to.copy}`
      const isBurn = ptEff?.kind === 'burn'
      chips.push({
        label: isBurn
          ? t('refTerm.burn', { who })
          : t('refTerm.points', { who, n: entry.points }),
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
    const tTarget = view.action.target
    if (tTarget.kind === 'seat') {
      const isViewer = tTarget.seat === viewerSeat
      const who = isViewer
        ? t('seat.youCaps')
        : t('seat.label', { seat: seatLetter(tTarget.seat) })
      chips.push({
        label: t('refTerm.target', { who }),
        tone: 'target',
        alert: isViewer,
      })
    } else {
      const found = findCardByCopy(view, tTarget.copy)
      chips.push({
        label: found?.name ?? `#${tTarget.copy}`,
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
  return t('alloc.minNonzeroHint', { min: alloc.min_nonzero, nonzero })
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
      ? allSeats
        ? t('alloc.minPlayers', { n: alloc.min_nonzero })
        : t('alloc.minTargets', { n: alloc.min_nonzero })
      : ''
  if (firstEff?.kind === 'pool' && (firstEff.n ?? 0) > 0) {
    const fromSeat = decision?.about?.seat
    if (fromSeat != null) {
      return fromSeat === viewerSeat
        ? t('alloc.poolGainedFromYou', { points: alloc.points, minNote })
        : t('alloc.poolGainedFromSeat', {
            points: alloc.points,
            seat: seatLetter(fromSeat),
            minNote,
          })
    }
    return t('alloc.poolGained', { points: alloc.points, minNote })
  }
  if (firstEff?.kind === 'pool' && (firstEff.n ?? 0) < 0) {
    const hasCardBurn = alloc.recipients.some((r) =>
      r.effects?.some((e) => e.kind === 'burn'),
    )
    return hasCardBurn
      ? t('alloc.poolAndCardsBurned', { points: alloc.points, minNote })
      : t('alloc.poolBurned', { points: alloc.points, minNote })
  }
  if (firstEff?.kind === 'burn') {
    return t('alloc.cardsBurned', { points: alloc.points, minNote })
  }
  return t('alloc.points', { points: alloc.points, minNote })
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
  const targetNoun = clan ? formatClanId(clan) : t('prompt.stagedTargetNoun')
  const locks = onTarget.some((e) => e.kind === 'lock')
  const doesNotUnlock = onTarget.some(
    (e) => e.kind === 'role' && e.role === 'does_not_unlock',
  )
  if (locks && doesNotUnlock) {
    return t('prompt.stagedLockNoUnlock', { target: targetNoun })
  }
  if (locks) {
    return t('prompt.stagedLock', { target: targetNoun })
  }
  const summary = formatEffectsSummary(onTarget, view)
  if (summary) return t('prompt.stagedEffect', { target: targetNoun, summary })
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

function seatOwnerKind(
  seat: number | null | undefined,
  viewerSeat: number | null,
): 'self' | 'seat' | 'any' {
  if (seat == null) return 'any'
  return seat === viewerSeat ? 'self' : 'seat'
}

function formatTermsPrompt(
  decision: Decision,
  view: TableView | null,
  viewerSeat: number | null,
): string | null {
  const a = decision.about
  const d = a?.detail ?? null
  const clan = a?.clan ? formatClanId(a.clan) : t('card.vampireLower')
  const mName =
    a?.minion != null ? findCardByCopy(view, a.minion)?.name ?? t('card.minionLower') : null
  const toName = a?.to != null ? findCardByCopy(view, a.to)?.name ?? null : null
  const owner = seatOwnerKind(a?.seat, viewerSeat)
  const seatChar = a?.seat != null ? seatLetter(a.seat) : ''

  if (decision.window === 'action_terms') return t('window.mandatory.action_terms')

  if (decision.window === 'rider_terms') {
    const left = a?.n ?? 1
    if (d === 'pool_or_blood') return t('terms.rider.poolOrBlood', { n: left })
    if (d === 'pool_or_hand_cards') return t('terms.rider.poolOrHand', { n: left })
    if (d === 'pool_or_ash_cards') return t('terms.rider.poolOrAsh', { n: left })
    if (d === 'pool_or_burn') return t('terms.rider.poolOrBurn', { n: left })
    return t('terms.rider.pay', { n: left })
  }

  if (decision.window === 'referendum_terms') {
    switch (d) {
      case 'gains_pool':
        return t('terms.ref.gainsPool', { n: a?.n ?? 1 })
      case 'discards_up_to':
        return t('terms.ref.discardsUpTo', { n: a?.n ?? 1 })
      case 'gives_pool':
        return t('terms.ref.givesPool')
      case 'takes_card':
        return t('terms.ref.takesCard')
      case 'card_changes_control':
        return t('terms.ref.cardChangesControl')
      case 'burn_card':
        return t('terms.ref.burnCard')
      case 'burn_cards_burn_pool':
        return t('terms.ref.burnCardsBurnPool', { n: a?.n ?? 1 })
      case 'burn_chosen':
      case 'burn_chosen_big':
      case 'burn_chosen_titled':
        return t('terms.ref.burnChosenRange', { n: a?.n ?? 1, m: a?.m ?? a?.n ?? 1 })
      case 'burn_others_gain':
        return t('terms.ref.burnOthersGain', { n: a?.n ?? 1 })
      case 'burns_pool':
        return t('terms.ref.burnsPool', { n: a?.n ?? 1 })
      case 'burn_extra_pool':
        return t('terms.ref.burnExtraPool', { m: a?.m ?? 2, n: a?.n ?? 1 })
      case 'burn_pool_or_card':
        return t('terms.ref.burnPoolOrCard', { n: a?.n ?? 1 })
      case 'gains_edge':
        return t('terms.ref.gainsEdge')
      case 'lock_all_skip_unlock':
        return t('terms.ref.lockAllSkipUnlock')
      case 'shuffle_from_ash':
        return t('terms.ref.shuffleFromAsh', { n: a?.n ?? 1 })
      case 'counter_against_seat':
      case 'lasting_against_seat':
      case 'chosen_for_card':
        return t('terms.ref.chooseSeats')
      case 'burn_allocated':
        return t('terms.ref.burnAllocated')
      case 'move_allocated':
        return owner === 'self'
          ? t('terms.ref.moveAllocatedSelf')
          : owner === 'seat'
            ? t('terms.ref.moveAllocatedSeat', { seat: seatChar })
            : t('terms.ref.moveAllocated')
      case 'lock_burn_allocated':
        return t('terms.ref.lockBurnAllocated')
      case 'banish':
        return t('terms.ref.banish')
      case 'remove_chosen':
        return t('terms.ref.removeChosen')
      case 'blood_hunt':
        return t('terms.ref.bloodHunt')
      case 'burn_minion':
        return t('terms.ref.burnMinion')
      case 'burn_edge_untitle':
        return t('terms.ref.burnEdgeUntitle')
      case 'contest_title':
        return t('terms.ref.contestTitle')
      case 'damage_by_votes':
        return t('terms.ref.damageByVotes')
      case 'gain_blood':
        return t('terms.ref.gainBlood', { n: a?.n ?? 1 })
      case 'burn_blood':
        return t('terms.ref.burnBlood', { n: a?.n ?? 1 })
      case 'lose_title':
        return t('terms.ref.loseTitle')
      case 'lasting_on_chosen':
        return t('terms.ref.lastingOnChosen')
      case 'pool_or_burn_chosen':
        return t('terms.ref.poolOrBurnChosen')
      case 'new_archbishop':
        return t('terms.ref.newArchbishop')
      case 'prince_loses_title':
        return t('terms.ref.princeLosesTitle')
      case 'blood_source':
        return t('terms.ref.bloodSource')
      case 'move_blood_from_first':
        return mName
          ? t('terms.ref.moveBloodFromFirstNamed', { minion: mName })
          : t('terms.ref.moveBloodFromFirst')
      case 'unlock_chosen':
        return t('terms.ref.unlockChosen')
      case 'ash_to_hand':
        return t('terms.ref.ashToHand', { n: a?.n ?? 1 })
      case 'damage_chosen':
        return t('terms.ref.damageChosen', { n: a?.n ?? 1 })
      case 'expel':
        return t('terms.ref.expel', { n: a?.n ?? 1 })
      case 'put_on_chosen':
        return t('terms.ref.putOnChosen')
      case 'lock_chosen':
        return t('terms.ref.lockChosen')
      case 'gain_per_clan':
        return t('terms.ref.gainPerClan')
      case 'lock_clan':
        return t('terms.ref.lockClan')
      case 'next_oust_pool':
        return t('terms.ref.nextOustPool')
      case 'yields_contest': {
        const cardName =
          a?.card?.id != null ? localizedCardName(a.card.id) : t('card.genericLower')
        return t('terms.ref.yieldsContest', { card: cardName })
      }
      default:
        return t('window.mandatory.referendum_terms')
    }
  }

  if (decision.window === 'play_terms') {
    switch (d) {
      case 'second_unblockable_non_bleed':
        return t('terms.play.secondUnblockable', { clan })
      case 'second_chosen':
        return t('terms.play.secondChosen', { clan })
      case 'second_target':
        return t('terms.play.secondTarget')
      case 'optional_second_target':
        return t('terms.play.optionalSecondTarget')
      case 'meet_as':
        return mName ? t('terms.play.meetAsNamed', { minion: mName }) : t('terms.play.meetAs')
      case 'grant_payer':
        return t('terms.play.grantPayer')
      case 'title_grant':
        return t('terms.play.titleGrant')
      case 'blood_range':
        if (mName && toName) return t('terms.play.bloodRangeTo', { from: mName, to: toName })
        if (mName) return t('terms.play.bloodRangePool', { from: mName })
        return t('terms.play.chooseBloodAmount')
      case 'up_to_target_blood':
        return mName
          ? t('terms.play.upToTargetBlood', { minion: mName })
          : t('terms.play.chooseBloodAmount')
      case 'x_blood':
        return t('terms.play.xBlood')
      case 'x_pool':
        return t('terms.play.xPool')
      case 'x_counters':
        return t('terms.play.xCounters')
      case 'x_convictions':
        return t('terms.play.xConvictions')
      case 'up_to_margin':
        return t('terms.play.upToMargin')
      case 'boon_pool':
        return t('terms.play.boonPool')
      case 'burn_named':
        return a?.card?.id != null
          ? t('terms.play.burnNamed', { card: localizedCardName(a.card.id) })
          : t('terms.play.chooseCardToBurn')
      case 'discard':
        return t('terms.play.discardN', { cards: tp('unit.card', a?.n ?? 1) })
      case 'discard_any':
        return t('terms.play.discardAny')
      case 'put_on_source':
        return t('terms.play.putOnSource')
      case 'swap_with_stored':
        return t('terms.play.swapWithStored')
      case 'count':
        return t('terms.play.countDrawBottom')
      case 'blood_on_target':
        return mName
          ? t('terms.play.bloodOnTargetNamed', { minion: mName })
          : t('terms.play.bloodOnTarget')
      case 'hand_to_bottom':
        return t('terms.play.handToBottom')
      case 'discard_at_random':
        return owner === 'self'
          ? t('terms.play.discardRandomSelf')
          : owner === 'seat'
            ? t('terms.play.discardRandomSeat', { seat: seatChar })
            : t('terms.play.discardRandom')
      case 'chosen_blood':
        return t('terms.play.chosenBlood')
      case 'steal_pool':
        return t('terms.play.stealPool')
      case 'life_from_target':
        return mName
          ? t('terms.play.lifeFromTarget', { minion: mName })
          : t('terms.play.chooseBloodAmount')
      case 'cost_reductions':
        return t('terms.play.costReductions')
      case 'cost_counters':
        return a?.card?.id != null
          ? t('terms.play.costCountersNamed', { card: localizedCardName(a.card.id) })
          : t('terms.play.costCounters')
      case 'equipment':
        return t('terms.play.equipment')
      case 'equipment_cost':
        return t('terms.play.equipmentCost')
      case 'put_in_play':
        return t('terms.play.putInPlay')
      case 'ash_heap_ally':
      case 'ash_heap_pick':
      case 'ash_heap_vampire':
      case 'remove_ash_heap':
        return t('terms.play.ashHeap')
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
        return t('terms.play.ashCard')
      case 'hand_card':
      case 'hand_cards':
      case 'x_hand_cards':
      case 'x_animals_in_hand':
        return t('terms.play.handCard')
      case 'hold_target':
      case 'card_destination':
        return t('terms.play.vampireReceivingCard')
      case 'discipline':
        return t('terms.play.discipline')
      case 'choose_clan':
        return t('terms.play.clan')
      case 'choose_minions':
      case 'own_other_minions':
      case 'circle_picks':
        return t('terms.play.minions')
      case 'own_ready_clan':
      case 'vampire_of_clan':
        return t('terms.play.chooseClanVamp', { clan })
      case 'own_ally':
        return t('terms.play.ally')
      case 'black_hand_vampire':
        return t('terms.play.blackHandVampire')
      case 'own_uncontrolled':
      case 'uncontrolled_slot':
      case 'uncontrolled_source':
      case 'prey_slot':
      case 'command_picks':
        return t('terms.play.uncontrolledVampire')
      case 'uncontrolled_seat':
        return t('terms.play.methuselah')
      case 'contested_vampire':
      case 'contested_card':
        return t('terms.play.contestedCard')
      case 'name_card':
        return t('terms.play.nameCard')
      case 'name_played_combat':
        return t('terms.play.namePlayedCombat')
      case 'named_referendum':
        return t('terms.play.namedReferendum')
      case 'discard_same_name':
        return t('terms.play.discardSameName')
      case 'hold_card':
        return t('terms.play.holdCard')
      case 'x_held':
        return t('terms.play.xHeld')
      case 'x_points_minions':
        return t('terms.play.xPointsMinions')
      case 'copies_controlled':
        return t('terms.play.copiesControlled')
      case 'actor_gain':
        return t('terms.play.actorGain')
      case 'target_capacity':
        return t('terms.play.targetCapacity')
      default:
        return d ? capitalizeFirst(d.replace(/_/g, ' ')) : t('window.mandatory.play_terms')
    }
  }

  return null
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
  const mName =
    a?.minion != null ? findCardByCopy(view, a.minion)?.name ?? t('card.minionLower') : null
  const toName = a?.to != null ? findCardByCopy(view, a.to)?.name ?? null : null
  const cardName =
    a?.card?.id != null
      ? localizedCardName(a.card.id)
      : a?.card?.copy != null
        ? findCardByCopy(view, a.card.copy)?.name ?? null
        : null
  const owner = seatOwnerKind(a?.seat, viewerSeat)
  const seatChar = a?.seat != null ? seatLetter(a.seat) : ''

  switch (p) {
    case 'discard_chosen':
      if (d === 'combat') {
        return t('purpose.discardChosen', { cards: tp('unit.combatCard', a?.n ?? 1) })
      }
      return t('purpose.discardChosen', { cards: tp('unit.card', a?.n ?? 1) })
    case 'pursuit_discard':
      return t('purpose.discardChosen', { cards: tp('unit.card', a?.n ?? 1) })
    case 'pursuit_draw':
      return t('purpose.pursuitDraw', { card: cardName ?? t('card.generic') })
    case 'discard_from_hand_of':
      return owner === 'self'
        ? t('purpose.discardHandSelf')
        : owner === 'seat'
          ? t('purpose.discardHandSeat', { seat: seatChar })
          : t('purpose.discardHandAny')
    case 'bottom':
      return d === 'top'
        ? t('purpose.bottomTop', { cards: tp('unit.card', a?.n ?? 1) })
        : t('purpose.bottomBottom', { cards: tp('unit.card', a?.n ?? 1) })
    case 'reorder': {
      const pos = (a?.m ?? 0) + 1
      if (pos === 1) {
        return a?.n != null
          ? t('purpose.reorderTopNFirst', { n: a.n })
          : t('purpose.reorderTopFirst')
      }
      const ord = formatOrdinal(pos)
      return a?.n != null
        ? t('purpose.reorderTopNPos', { n: a.n, ordinal: ord })
        : t('purpose.reorderTopPos', { ordinal: ord })
    }
    case 'may_bottom_top':
      return t('purpose.mayBottomTop')
    case 'may_add_counter':
      return t('purpose.mayAddCounter', { card: cardName ?? t('purpose.thisCard') })
    case 'may_store_aim':
      return t('purpose.mayStoreAim', { card: cardName ?? t('purposeAction.aimCard') })
    case 'may_torture':
      return t('purpose.mayTorture', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'may_lock_for_blood':
      return t('purpose.mayLockForBlood', { card: cardName ?? t('card.genericLower') })
    case 'may_burn_looked_master':
      return t('purpose.mayBurnLookedMaster', {
        card: cardName ?? t('card.generic'),
        n: a?.n ?? 1,
      })
    case 'may_lock_to_discard_looked': {
      const card = cardName ?? t('card.genericLower')
      return owner === 'self'
        ? t('purpose.mayLockDiscardLookedSelf', { card })
        : owner === 'seat'
          ? t('purpose.mayLockDiscardLookedSeat', { card, seat: seatChar })
          : t('purpose.mayLockDiscardLookedAny', { card })
    }
    case 'may_gain_pool_for_card':
      return t('purpose.mayGainPoolForCard', {
        card: cardName ?? t('card.generic'),
        n: a?.n ?? 1,
      })
    case 'may_lock_card_for_block':
      return t('purpose.mayLockCardForBlock', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.blockerLower'),
      })
    case 'may_new_combat':
      return t('purpose.mayNewCombat', { card: cardName ?? t('card.genericLower') })
    case 'may_ready_chosen':
      return t('purpose.mayReadyChosen', { card: cardName ?? t('card.generic') })
    case 'may_take_title':
      return t('purpose.mayTakeTitle', { card: cardName ?? t('card.genericLower') })
    case 'may_cancel_hunting_ground':
      return t('purpose.mayCancelHuntingGround', { minion: mName ?? t('card.minion') })
    case 'may_gain_pool':
      return t('purpose.mayGainPool', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'may_gain_blood':
      return t('purpose.mayGainBlood', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'may_gain_hand_size':
      return t('purpose.mayGainHandSize', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'may_burn_edge_for_pool':
      return t('purpose.mayBurnEdgeForPool', { n: a?.n ?? 1 })
    case 'may_burn_blood_to_burn_pool': {
      const minion = mName ?? t('card.minion')
      const blood = a?.m ?? 1
      const pool = a?.n ?? 1
      return owner === 'self'
        ? t('purpose.mayBurnBloodToBurnPoolSelf', { minion, blood, pool })
        : owner === 'seat'
          ? t('purpose.mayBurnBloodToBurnPoolSeat', { minion, blood, pool, seat: seatChar })
          : t('purpose.mayBurnBloodToBurnPoolAny', { minion, blood, pool })
    }
    case 'may_burn_blood_to_peek': {
      const minion = mName ?? t('card.minion')
      return owner === 'self'
        ? t('purpose.mayBurnBloodToPeekSelf', { minion })
        : owner === 'seat'
          ? t('purpose.mayBurnBloodToPeekSeat', { minion, seat: seatChar })
          : t('purpose.mayBurnBloodToPeekAny', { minion })
    }
    case 'may_move_edge_pool':
      return t('purpose.mayMoveEdgePool', { minion: mName ?? t('card.minion') })
    case 'may_hunt_blood_to_pool':
      return t('purpose.mayHuntBloodToPool', { minion: mName ?? t('card.minion') })
    case 'may_prevent_for_blood':
      return t('purpose.mayPreventForBlood', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'may_unlock':
      return t('purpose.mayUnlock', { minion: mName ?? t('card.minionLower') })
    case 'may_move_blood':
      return t('purpose.mayMoveBlood', {
        n: a?.n ?? 1,
        from: mName ?? t('card.minionLower'),
        to: toName ?? t('prompt.stagedTargetNoun'),
      })
    case 'may_fail_action':
      return t('purpose.mayFailAction', { minion: mName ?? t('card.minionLower') })
    case 'may_lock_to_fight':
      return t('purpose.mayLockToFight', {
        minion: mName ?? t('card.minionLower'),
        to: toName ?? t('purpose.actingMinion'),
      })
    case 'may_burn_for_block':
      return t('purpose.mayBurnForBlock', { minion: mName ?? t('card.minion') })
    case 'may_return_discards':
      return t('purpose.mayReturnDiscards')
    case 'may_bottom_looked':
      return t('purpose.mayBottomLooked', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'may_take_aggravated_as_normal':
      return t('purpose.mayAggAsNormal', { minion: mName ?? t('card.minion') })
    case 'may_recycle_canceled':
      return t('purpose.mayRecycleCanceled', { card: cardName ?? t('card.genericLower') })
    case 'may_mill_copy':
      return t('purpose.mayMillCopy', { card: cardName ?? t('card.genericLower') })
    case 'make_anarch':
      return t('purpose.makeAnarch', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'lock_for_pool':
      return t('purpose.lockForPool', {
        card: cardName ?? t('card.genericLower'),
        n: a?.n ?? 1,
      })
    case 'pool_for_card':
      return t('purpose.poolForCard', {
        card: cardName ?? t('card.genericLower'),
        n: a?.n ?? 1,
      })
    case 'return_before_burn':
      return t('purpose.returnBeforeBurn', { card: cardName ?? t('card.generic') })
    case 'drain_before_steals':
      return t('purpose.drainBeforeSteals')
    case 'combat_stand_in':
      return t('purpose.combatStandIn', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'take_chosen':
      return t('purpose.takeChosen', {
        minion: mName ?? t('card.minion'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'move_clot':
      return t('purpose.moveClot', { minion: mName ?? t('card.minionLower') })
    case 'reduction_at_resolution':
      return t('purpose.reductionAtResolution', { minion: mName ?? t('card.minion') })
    case 'move_between':
      if (d == null) {
        return mName
          ? t('purpose.moveBetweenFrom', { minion: mName })
          : t('purpose.moveBetween')
      }
      if (d === 'blood') {
        return mName && toName
          ? t('purpose.moveBetweenBlood', { from: mName, to: toName })
          : t('purpose.moveBetweenBloodGeneric')
      }
      return mName && toName
        ? t('purpose.moveBetweenEquip', { from: mName, to: toName })
        : t('purpose.moveBetweenEquipGeneric')
    case 'circle_blood':
      if (mName && toName) return t('purpose.circleBloodMove', { from: mName, to: toName })
      if (mName) return t('purpose.circleBloodFrom', { minion: mName })
      if (cardName) return t('purpose.circleBloodCard', { card: cardName })
      return t('purpose.circleBloodGeneric')
    case 'move_blood_up_to':
      return mName && toName
        ? t('purpose.circleBloodMove', { from: mName, to: toName })
        : t('purpose.chooseBloodToMove')
    case 'blood_to_card_up_to':
      return a?.n != null
        ? t('purpose.bloodToCardUpToN', {
            n: a.n,
            minion: mName ?? t('card.minionLower'),
            card: cardName ?? t('card.genericLower'),
          })
        : t('purpose.bloodToCard', {
            minion: mName ?? t('card.minionLower'),
            card: cardName ?? t('card.genericLower'),
          })
    case 'steal_up_to':
      return toName && mName
        ? t('purpose.stealUpToPair', { to: toName, from: mName })
        : t('purpose.stealUpToGeneric')
    case 'burn_blood_up_to':
      return mName
        ? t('purpose.burnBloodUpToNamed', { minion: mName })
        : t('purpose.burnBloodUpTo')
    case 'steal_from_slot':
      if (d === 'burn') {
        const n = a?.n ?? 1
        return owner === 'self'
          ? t('purpose.stealSlotBurnSelf', { n })
          : owner === 'seat'
            ? t('purpose.stealSlotBurnSeat', { seat: seatChar, n })
            : t('purpose.stealSlotBurnAny', { n })
      }
      if (d != null) {
        return a?.n != null
          ? t('purpose.stealSlotAmountN', { minion: mName ?? t('card.minionLower'), n: a.n })
          : t('purpose.stealSlotAmount', { minion: mName ?? t('card.minionLower') })
      }
      return owner === 'self'
        ? t('purpose.stealSlotSelf', { n: a?.n ?? 1 })
        : owner === 'seat'
          ? t('purpose.stealSlotSeat', { seat: seatChar, n: a?.n ?? 1 })
          : t('purpose.stealSlotAny', { n: a?.n ?? 1 })
    case 'pool_to_vampires':
      return toName
        ? t('purpose.poolToVampiresNamed', { to: toName })
        : t('purpose.poolToVampires')
    case 'draw_up_to':
      return a?.n != null
        ? t('purpose.drawUpToN', { cards: tp('unit.card', a.n) })
        : t('purpose.drawUpTo')
    case 'take_counters_up_to':
      return t('purpose.takeCountersUpTo', {
        counters: tp('unit.counter', a?.n ?? 1),
        card: cardName ?? t('card.genericLower'),
      })
    case 'named_x':
      return mName ? t('purpose.namedXMinion', { minion: mName }) : t('purpose.namedX')
    case 'action_x':
      return mName ? t('purpose.actionXMinion', { minion: mName }) : t('purpose.actionX')
    case 'cut_library':
      return t('purpose.cutLibrary')
    case 'buy_title':
      return mName ? t('purpose.buyTitleMinion', { minion: mName }) : t('purpose.buyTitle')
    case 'may_set_next_range':
      return t('purpose.maySetNextRange')
    case 'may_prevent_out_of_combat':
      return t('purpose.mayPreventOutOfCombat', {
        n: a?.n ?? 1,
        minion: mName ?? t('card.minionLower'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'library_to_hand':
      return d === 'may_search' ? t('purpose.libraryToHandMay') : t('purpose.libraryToHand')
    case 'library_to_top':
      return t('purpose.libraryToTop')
    case 'choose_for_card': {
      const targetClan = clan ?? t('card.vampireLower')
      if (d === 'unblockable_non_bleed') {
        return t('purpose.chooseForCardUnblockable', { clan: targetClan })
      }
      if (d === 'does_not_unlock') return t('purpose.chooseForCardNoUnlock', { clan: targetClan })
      return t('purpose.chooseForCard', { clan: targetClan })
    }
    case 'minion_of': {
      switch (d) {
        case 'lock':
          return owner === 'self'
            ? t('purpose.minionOf.lockSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.lockSeat', { seat: seatChar })
              : t('purpose.minionOf.lockAny')
        case 'move_onto_any':
          return t('purpose.minionOf.moveOntoAny', { card: cardName ?? t('card.genericLower') })
        case 'move_to_younger_locked':
          return t('purpose.minionOf.moveToYoungerLocked', {
            card: cardName ?? t('card.genericLower'),
          })
        case 'heal_host':
          return t('purpose.minionOf.healHost')
        case 'burn_ally_up_to':
          return owner === 'self'
            ? t('purpose.minionOf.burnAllySelf')
            : owner === 'seat'
              ? t('purpose.minionOf.burnAllySeat', { seat: seatChar })
              : t('purpose.minionOf.burnAllyAny')
        case 'lock_other_anarch':
          return t('purpose.minionOf.lockOtherAnarch')
        case 'blind_spot':
          return owner === 'self'
            ? t('purpose.minionOf.blindSpotSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.blindSpotSeat', { seat: seatChar })
              : t('purpose.minionOf.blindSpotAny')
        case 'corrupt':
          return owner === 'self'
            ? t('purpose.minionOf.corruptSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.corruptSeat', { seat: seatChar })
              : t('purpose.minionOf.corruptAny')
        case 'lock_vampires':
          return owner === 'self'
            ? t('purpose.minionOf.lockVampiresSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.lockVampiresSeat', { seat: seatChar })
              : t('purpose.minionOf.lockVampiresAny')
        case 'lock_younger':
          return owner === 'self'
            ? t('purpose.minionOf.lockYoungerSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.lockYoungerSeat', { seat: seatChar })
              : t('purpose.minionOf.lockYoungerAny')
        case 'siphon':
          return t('purpose.minionOf.siphon', { n: a?.n ?? 1 })
        case 'equip_found_on':
          return owner === 'self'
            ? t('purpose.minionOf.equipFoundSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.equipFoundSeat', { seat: seatChar })
              : t('purpose.minionOf.equipFoundAny')
        case 'rearrange': {
          const card = cardName ?? t('card.genericLower')
          return owner === 'self'
            ? t('purpose.minionOf.rearrangeSelf', { card })
            : owner === 'seat'
              ? t('purpose.minionOf.rearrangeSeat', { seat: seatChar, card })
              : t('purpose.minionOf.rearrangeAny', { card })
        }
        case 'blood_to_acting':
          return owner === 'self'
            ? t('purpose.minionOf.bloodToActingSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.bloodToActingSeat', { seat: seatChar })
              : t('purpose.minionOf.bloodToActingAny')
        case 'unlock_anarch':
          return t('purpose.minionOf.unlockAnarch')
        case 'burn_blood':
          return t('purpose.minionOf.burnBlood', { clan: clan ?? t('card.vampireLower') })
        case 'host_card': {
          const card = cardName ?? t('card.genericLower')
          return owner === 'self'
            ? t('purpose.minionOf.hostCardSelf', { card })
            : owner === 'seat'
              ? t('purpose.minionOf.hostCardSeat', { seat: seatChar, card })
              : t('purpose.minionOf.hostCardAny', { card })
        }
        case 'lock_oldest': {
          const group = clan ?? t('purpose.minionOf.vampires')
          return owner === 'self'
            ? t('purpose.minionOf.lockOldestSelf', { clan: group })
            : owner === 'seat'
              ? t('purpose.minionOf.lockOldestSeat', { clan: group, seat: seatChar })
              : t('purpose.minionOf.lockOldestAny', { clan: group })
        }
        case 'hunt_blood_to':
          return t('purpose.minionOf.huntBloodTo', { n: a?.n ?? 1 })
        case 'oldest_gain_blood':
          return t('purpose.minionOf.oldestGainBlood')
        case 'gain_blood':
          return t('purpose.minionOf.gainBlood', { n: a?.n ?? 1 })
        case 'burn_crowded_clan':
          return t('purpose.minionOf.burnCrowdedClan')
        case 'burn_self_contested':
          return t('purpose.minionOf.burnSelfContested')
        case 'damage':
          return t('purpose.minionOf.damage', { n: a?.n ?? 1 })
        case 'damage_imbued':
          return t('purpose.minionOf.damageImbued', { n: a?.n ?? 1 })
        case 'block_mark':
          return t('purpose.minionOf.blockMark')
        case 'baron_city':
          return t('purpose.minionOf.baronCity', { card: cardName ?? t('purpose.thisCard') })
        case 'joint_blocker':
          return t('purpose.minionOf.jointBlocker')
        case 'become_combatant':
          return t('purpose.minionOf.becomeCombatant')
        case 'guess_chosen':
          return t('purpose.minionOf.guessChosen', {
            n: a?.n ?? 1,
            card: cardName ?? t('card.genericLower'),
          })
        case 'blood_from_to':
          return t('purpose.minionOf.bloodFromTo', {
            clan: clan ?? t('card.vampireLower'),
            n: a?.n ?? 1,
          })
        case 'blood_to_bishop':
          return t('purpose.minionOf.bloodToBishop', { n: a?.n ?? 1 })
        case 'cancel_maneuver':
          return t('purpose.minionOf.cancelManeuver')
        case 'burn':
          return owner === 'self'
            ? t('purpose.minionOf.burnSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.burnSeat', { seat: seatChar })
              : t('purpose.minionOf.burnAny')
        case 'unlock':
          return owner === 'self'
            ? t('purpose.minionOf.unlockSelf')
            : owner === 'seat'
              ? t('purpose.minionOf.unlockSeat', { seat: seatChar })
              : t('purpose.minionOf.unlockAny')
        default: {
          const detail = d ? d.replace(/_/g, ' ') : t('card.minionLower')
          return owner === 'self'
            ? t('purpose.minionOf.defaultSelf', { detail })
            : owner === 'seat'
              ? t('purpose.minionOf.defaultSeat', { seat: seatChar, detail })
              : t('purpose.minionOf.defaultAny', { detail })
        }
      }
    }
    case 'pay_or_burn':
      return t('purpose.payOrBurn', { card: cardName ?? t('card.generic'), n: a?.n ?? 1 })
    case 'pool_or_minion_burned':
      return t('purpose.poolOrMinionBurned', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'blood_or_burned':
      if (cardName) {
        return t('purpose.bloodOrBurnedCard', {
          minion: mName ?? t('card.minion'),
          n: a?.n ?? 1,
          card: cardName,
        })
      }
      return t('purpose.bloodOrBurned', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'lock_or_discard':
      return t('purpose.lockOrDiscard', { minion: mName ?? t('card.minion') })
    case 'avoid_damage':
      return t('purpose.avoidDamage', {
        minion: mName ?? t('card.minion'),
        blood: a?.n ?? 1,
        damage: a?.m ?? 1,
      })
    case 'block_toll':
      return t('purpose.blockToll', { minion: mName ?? t('card.minion') })
    case 'entry_burn':
      return mName ? t('purpose.entryBurnNamed', { minion: mName }) : t('purpose.entryBurn')
    case 'remove_uncontrolled':
      return t('purpose.removeUncontrolled')
    case 'remove_from_ash': {
      const cards = tp('unit.card', a?.n ?? 1)
      return owner === 'self'
        ? t('purpose.removeFromAshSelf', { cards })
        : owner === 'seat'
          ? t('purpose.removeFromAshSeat', { cards, seat: seatChar })
          : t('purpose.removeFromAshAny', { cards })
    }
    case 'give_blood':
      return mName
        ? t('terms.ref.moveBloodFromFirstNamed', { minion: mName })
        : t('terms.ref.moveBloodFromFirst')
    case 'burn_order':
      return t('purpose.burnOrder')
    case 'give_card_to':
      return t('purpose.giveCardTo', { card: cardName ?? t('purpose.theCard') })
    case 'rock_paper_scissors':
      return t('purpose.rockPaperScissors')
    case 'secret_number':
      return t('purpose.secretNumber')
    case 'guess_number':
      if (a?.n == null) return t('purpose.guessNumberFallback')
      return owner === 'self'
        ? t('purpose.guessNumberSelf', { n: a.n })
        : owner === 'seat'
          ? t('purpose.guessNumberSeat', { n: a.n, seat: seatChar })
          : t('purpose.guessNumberAny', { n: a.n })
    case 'anarch_convert':
      return d === 'chosen' ? t('purpose.anarchConvertChosen') : t('purpose.anarchConvert')
    case 'ashur_picks':
      return d === 'to_library'
        ? a?.n != null
          ? t('purpose.ashurToLibraryN', { cards: tp('unit.card', a.n) })
          : t('purpose.ashurToLibrary')
        : t('purpose.ashurToHand')
    case 'beast_disciplines':
      return t('purpose.beastDisciplines')
    case 'favor_auction':
      return t('purpose.favorAuction', { n: a?.n ?? 1 })
    case 'coerced_side':
      return mName
        ? t('purpose.coercedSideNamed', { minion: mName })
        : t('purpose.coercedSide')
    case 'bid': {
      if (owner === 'self' && a?.n != null) {
        return mName
          ? t('purpose.bidSelfFor', { n: a.n, lot: mName })
          : t('purpose.bidSelf', { n: a.n })
      }
      if (owner === 'seat' && a?.n != null) {
        return mName
          ? t('purpose.bidSeatFor', { seat: seatChar, n: a.n, lot: mName })
          : t('purpose.bidSeat', { seat: seatChar, n: a.n })
      }
      if (a?.n != null) {
        return mName
          ? t('purpose.bidMoreFor', { n: a.n, lot: mName })
          : t('purpose.bidMore', { n: a.n })
      }
      return mName ? t('purpose.bidFor', { lot: mName }) : t('purpose.bid')
    }
    case 'boon_auction':
      if (a?.n != null) {
        return owner === 'self'
          ? t('purpose.boonAuctionMoreSelf', { n: a.n })
          : owner === 'seat'
            ? t('purpose.boonAuctionMoreSeat', { n: a.n, seat: seatChar })
            : t('purpose.boonAuctionMoreAny', { n: a.n })
      }
      return owner === 'self'
        ? t('purpose.boonAuctionSelf')
        : owner === 'seat'
          ? t('purpose.boonAuctionSeat', { seat: seatChar })
          : t('purpose.boonAuctionAny')
    case 'time_auction': {
      const lot = mName ?? cardName
      if (owner === 'self' && a?.n != null) {
        return lot
          ? t('purpose.bidSelfFor', { n: a.n, lot })
          : t('purpose.bidSelf', { n: a.n })
      }
      if (owner === 'seat' && a?.n != null) {
        return lot
          ? t('purpose.bidSeatFor', { seat: seatChar, n: a.n, lot })
          : t('purpose.bidSeat', { seat: seatChar, n: a.n })
      }
      if (a?.n != null) {
        return lot
          ? t('purpose.bidMoreFor', { n: a.n, lot })
          : t('purpose.bidMore', { n: a.n })
      }
      return lot ? t('purpose.bidFor', { lot }) : t('purpose.bid')
    }
    case 'may_skip_turn':
      return t('purpose.maySkipTurn')
    case 'may_take_edge':
      return t('purpose.mayTakeEdge')
    case 'may_join_combat':
      return t('purpose.mayJoinCombat', { minion: mName ?? t('card.minionLower') })
    case 'may_cancel_combat':
      return mName
        ? t('purpose.mayCancelCombatNamed', { minion: mName })
        : t('purpose.mayCancelCombat')
    case 'may_burn_instead_of_unlock':
      return t('purpose.mayBurnInsteadOfUnlock', {
        minion: mName ?? t('card.minion'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'may_burn_ally_for_location':
      return t('purpose.mayBurnAllyForLocation', { card: cardName ?? t('purpose.theLocation') })
    case 'may_save_empty_location':
      return t('purpose.maySaveEmptyLocation', { card: cardName ?? t('purpose.theLocation') })
    case 'may_burn_weapon':
      return t('purpose.mayBurnWeapon', { minion: mName ?? t('card.minionLower') })
    case 'may_discard_for_block':
      return t('purpose.mayDiscardForBlock', { minion: mName ?? t('card.blockerLower') })
    case 'may_discard_to_keep':
      return t('purpose.mayDiscardToKeep', { card: cardName ?? t('card.genericLower') })
    case 'may_draw_extra':
      return a?.n != null && a.n > 1
        ? t('purpose.mayDrawExtraN', { n: a.n })
        : t('purpose.mayDrawExtraOne')
    case 'may_join_sect':
      return t('purpose.mayJoinSect', {
        minion: mName ?? t('card.minion'),
        sect: d ? formatValueId(d) : t('sect.unknown').toLowerCase(),
      })
    case 'may_lock_for_discipline_search':
      return t('purpose.mayLockForDisciplineSearch', { card: cardName ?? t('card.genericLower') })
    case 'may_put_discarded_on_actor':
      return t('purpose.mayPutDiscardedOnActor', { minion: mName ?? t('purpose.actingMinion') })
    case 'may_put_on':
      return t('purpose.mayPutOn', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'ally_from_ash':
      return t('purpose.allyFromAsh')
    case 'ally_search':
      return t('purpose.allySearch', { minion: mName ?? t('card.minion') })
    case 'ash_to_library_bottom':
      return t('purpose.ashToLibraryBottom', { cards: tp('unit.ashCard', a?.n ?? 1) })
    case 'ash_to_library_top':
      return t('purpose.ashToLibraryTop', { cards: tp('unit.imbuedAshCard', a?.n ?? 1) })
    case 'avenge_imbued':
      return t('purpose.avengeImbued', {
        minion: mName ?? t('card.minion'),
        to: toName ?? t('prompt.stagedTargetNoun'),
      })
    case 'award_trophy':
      return t('purpose.awardTrophy', { minion: mName ?? t('card.minionLower') })
    case 'base_search':
      return t('purpose.baseSearch', { minion: mName ?? t('card.vampireLower') })
    case 'becomes_anarch':
      return t('purpose.becomesAnarch')
    case 'bind_location':
      return t('purpose.bindLocation', { minion: mName ?? t('card.minionLower') })
    case 'block_would_succeed':
      return t('purpose.blockWouldSucceed', { minion: mName ?? t('card.blocker') })
    case 'blood_for_votes':
      return a?.n != null && a?.m != null
        ? t('purpose.bloodForVotesCaps', { n: a.n, m: a.m })
        : t('purpose.bloodForVotes')
    case 'blood_or_camarilla':
      return t('purpose.bloodOrCamarilla', { minion: mName ?? t('card.vampire') })
    case 'blood_or_no_strike':
      return t('purpose.bloodOrNoStrike', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'blood_or_pool':
      return t('purpose.bloodOrPool', { blood: a?.n ?? 1, pool: a?.m ?? 1 })
    case 'burn_blood_to_anarch':
      return t('purpose.burnBloodToAnarch', { minion: mName ?? t('card.vampire') })
    case 'burn_convictions':
      return t('purpose.burnConvictions', { minion: mName ?? t('card.imbued') })
    case 'burn_copies_pick':
      return t('purpose.burnCopiesPick', {
        card: cardName ?? t('card.genericLower'),
        n: a?.n ?? 1,
      })
    case 'burn_from_library_top': {
      const n = a?.n ?? 1
      return owner === 'self'
        ? t('purpose.burnFromLibraryTopSelf', { n })
        : owner === 'seat'
          ? t('purpose.burnFromLibraryTopSeat', { n, seat: seatChar })
          : t('purpose.burnFromLibraryTopAny', { n })
    }
    case 'burn_locations_for_pool':
      return t('purpose.burnLocationsForPool', { n: a?.n ?? 0 })
    case 'burn_or_fail':
      return cardName
        ? t('purpose.burnOrFailCard', { minion: mName ?? t('card.minion'), card: cardName })
        : t('purpose.burnOrFail', { minion: mName ?? t('card.minion') })
    case 'burn_over_capacity':
      return t('purpose.burnOverCapacity', { minion: mName ?? t('card.vampire') })
    case 'burn_replacement':
      return t('purpose.burnReplacement', { minion: mName ?? t('card.minion') })
    case 'cancel_attempt':
      return t('purpose.cancelAttempt', { minion: mName ?? t('card.blocker') })
    case 'choose_card_circle':
      return t('purpose.chooseCardCircle', { card: cardName ?? t('card.genericLower') })
    case 'choose_circle':
      return t('purpose.chooseCircle', { minion: mName ?? t('card.vampireLower') })
    case 'choose_uncontrolled_for_card':
      return t('purpose.chooseUncontrolledForCard', { card: cardName ?? t('card.generic') })
    case 'clot_fate':
      return t('purpose.clotFate', { minion: mName ?? t('card.vampire') })
    case 'contest_payment':
      return t('purpose.contestPayment', { minion: mName ?? t('card.vampireLower') })
    case 'corruption_owner':
      return t('purpose.corruptionOwner', { minion: mName ?? t('card.minionLower') })
    case 'counter_destination':
      return t('purpose.counterDestination')
    case 'crypt_search':
      return t('purpose.cryptSearch', { clan: clan ?? t('card.vampireLower') })
    case 'crypt_to_ready':
      return a?.n != null && a?.m != null
        ? t('purpose.cryptToReadyCaps', { cap: a.n, blood: a.m })
        : t('purpose.cryptToReady')
    case 'crypt_top_pick':
      return t('purpose.cryptTopPick', { n: a?.n ?? 1 })
    case 'damage_voter_for_blood':
      return t('purpose.damageVoterForBlood', { minion: mName ?? t('card.vampire'), n: a?.n ?? 1 })
    case 'diablerie_equipment':
      return t('purpose.diablerieEquipment', {
        diablerist: toName ?? t('purpose.diablerist'),
        victim: mName ?? t('purpose.victim'),
      })
    case 'discipline_search':
      return t('purpose.disciplineSearch', { minion: mName ?? t('card.vampireLower') })
    case 'distribute_from':
      return t('purpose.distributeFrom', {
        minion: mName ?? t('card.vampireLower'),
        clan: clan ?? t('card.vampireLower'),
        n: a?.n ?? 1,
      })
    case 'draw_up':
      return t('purpose.drawUp')
    case 'draws':
      return t('purpose.draws', { cards: tp('unit.moreCard', a?.n ?? 1) })
    case 'dual_form_kept':
      return t('purpose.dualFormKept', { minion: mName ?? t('card.vampire') })
    case 'entry_remove_for_life':
      return t('purpose.entryRemoveForLife', { minion: mName ?? t('card.minion') })
    case 'entry_remove_or_burn':
      return t('purpose.entryRemoveOrBurn', { minion: mName ?? t('card.minion') })
    case 'equip_from_hand_on_entry':
      return t('purpose.equipFromHandOnEntry', { minion: mName ?? t('card.minion') })
    case 'exchange_anarch':
      return cardName
        ? t('purpose.exchangeAnarchCard', { card: cardName })
        : t('purpose.exchangeAnarch')
    case 'exchange_looked':
      return t('purpose.exchangeLooked', { minion: mName ?? t('card.minion') })
    case 'extra_hires':
      return t('purpose.extraHires', { minion: mName ?? t('card.minion'), n: a?.n ?? 1 })
    case 'found_version':
      return t('purpose.foundVersion', {
        minion: mName ?? t('card.minion'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'gain_conviction':
      return t('purpose.gainConviction', { minion: mName ?? t('card.imbued') })
    case 'gain_victim_discipline':
      return t('purpose.gainVictimDiscipline', { minion: mName ?? t('card.vampire') })
    case 'hand_card_away':
      return t('purpose.handCardAway')
    case 'hide_one_card':
      return owner === 'self'
        ? t('purpose.hideOneCardSelf')
        : owner === 'seat'
          ? t('purpose.hideOneCardSeat', { seat: seatChar })
          : t('purpose.hideOneCardAny')
    case 'keep_spent_blood':
      return t('purpose.keepSpentBlood', {
        minion: mName ?? t('card.vampireLower'),
        n: a?.n ?? 1,
      })
    case 'lock_or_pay':
      return t('purpose.lockOrPay', {
        card: cardName ?? t('card.genericLower'),
        n: a?.n ?? 1,
      })
    case 'look_prey_slot':
      return owner === 'self'
        ? t('purpose.lookPreySlotSelf')
        : owner === 'seat'
          ? t('purpose.lookPreySlotSeat', { seat: seatChar })
          : t('purpose.lookPreySlotAny')
    case 'looked_to_hand':
      return t('purpose.lookedToHand', {
        cards: tp('unit.moreLookedCard', a?.m ?? a?.n ?? 1),
      })
    case 'margin_blood':
      return t('purpose.marginBlood', {
        n: a?.n ?? 1,
        clan: clan ?? t('purpose.minionOf.vampires'),
      })
    case 'margin_pool':
      return t('purpose.marginPool', { n: a?.n ?? 1, cap: a?.cap ?? a?.n ?? 1 })
    case 'master_from_hand_or_burn':
      return t('purpose.masterFromHandOrBurn', { minion: mName ?? t('card.vampireLower') })
    case 'masters_from_hand':
      return t('purpose.mastersFromHand', {
        n: a?.n ?? 1,
        minion: mName ?? t('card.vampireLower'),
      })
    case 'move_card_to_oldest':
      return t('purpose.moveCardToOldest', { card: cardName ?? t('card.genericLower') })
    case 'move_card_to_titled':
      return t('purpose.moveCardToTitled', { card: cardName ?? t('card.genericLower') })
    case 'move_for_blood':
      return t('purpose.moveForBlood', {
        minion: mName ?? t('card.minion'),
        n: a?.n ?? 1,
        to: toName ?? t('prompt.stagedTargetNoun'),
      })
    case 'move_off_burned_bearer':
      return t('purpose.moveOffBurnedBearer', {
        minion: mName ?? t('card.minion'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'name_action_discipline':
      return t('purpose.nameActionDiscipline', { minion: mName ?? t('card.minion') })
    case 'name_any_ash_minion':
      return owner === 'self'
        ? t('purpose.nameAnyAshMinionSelf')
        : owner === 'seat'
          ? t('purpose.nameAnyAshMinionSeat', { seat: seatChar })
          : t('purpose.nameAnyAshMinionAny')
    case 'name_ash_equipment':
      if (d != null) {
        return owner === 'self'
          ? t('purpose.nameAshEquipSelf')
          : owner === 'seat'
            ? t('purpose.nameAshEquipSeat', { seat: seatChar })
            : t('purpose.nameAshEquipAny')
      }
      return t('purpose.nameAshEquipChoose', { minion: mName ?? t('card.minion') })
    case 'name_ash_pair':
      return t('purpose.nameAshPair')
    case 'name_ash_retainer':
      return t('purpose.nameAshRetainer', { minion: mName ?? t('card.minion') })
    case 'name_ash_vampire':
      return t('purpose.nameAshVampire')
    case 'name_clan':
      return t('purpose.nameClan', { minion: mName ?? t('card.vampire') })
    case 'name_conviction':
      return t('purpose.nameConviction', { minion: mName ?? t('card.imbued') })
    case 'name_master_discipline':
      return t('purpose.nameMasterDiscipline')
    case 'name_own_ash_card':
      return t('purpose.nameOwnAshCard')
    case 'name_slot_pair':
      if (d != null) return t('purpose.nameSlotPairReceive')
      return owner === 'self'
        ? t('purpose.nameSlotPairFromSelf')
        : owner === 'seat'
          ? t('purpose.nameSlotPairFromSeat', { seat: seatChar })
          : t('purpose.nameSlotPairFromAny')
    case 'name_target_ash_card':
      return t('purpose.nameTargetAshCard')
    case 'name_uncontrolled':
      return t('purpose.nameUncontrolled')
    case 'named_onto_or_damage':
      return t('purpose.namedOntoOrDamage', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
        n: a?.n ?? 1,
      })
    case 'placed_clan':
      return t('purpose.placedClan', { card: cardName ?? t('card.generic') })
    case 'placed_discipline':
      return t('purpose.placedDiscipline', { card: cardName ?? t('card.generic') })
    case 'played_card_to_hand':
      return t('purpose.playedCardToHand', { minion: mName ?? t('card.minionLower') })
    case 'pool_or_no_transfers':
      return t('purpose.poolOrNoTransfers', { n: a?.n ?? 1 })
    case 'pool_or_vampire':
      return t('purpose.poolOrVampire', {
        n: a?.n ?? 1,
        cap: a?.cap ?? 1,
        card: cardName ?? t('card.genericLower'),
      })
    case 'power_search':
      return t('purpose.powerSearch', { minion: mName ?? t('card.imbued') })
    case 'prey_replacement':
      return t('purpose.preyReplacement')
    case 'prey_slot_half':
      return t('purpose.preySlotHalf')
    case 'prey_slot_to_pool':
      return owner === 'self'
        ? t('purpose.preySlotToPoolSelf')
        : owner === 'seat'
          ? t('purpose.preySlotToPoolSeat', { seat: seatChar })
          : t('purpose.preySlotToPoolAny')
    case 'purge_pick': {
      const minion = mName ?? t('card.vampireLower')
      return owner === 'self'
        ? t('purpose.purgePickSelf', { minion })
        : owner === 'seat'
          ? t('purpose.purgePickSeat', { seat: seatChar, minion })
          : t('purpose.purgePickAny', { minion })
    }
    case 'put_found_on':
      return t('purpose.putFoundOn', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'put_in_play_search':
      return t('purpose.putInPlaySearch', {
        n: a?.n ?? 0,
        minion: mName ?? t('card.minionLower'),
      })
    case 'ready_titled_left':
      return owner === 'self'
        ? t('purpose.readyTitledLeftSelf')
        : owner === 'seat'
          ? t('purpose.readyTitledLeftSeat', { seat: seatChar })
          : t('purpose.readyTitledLeftAny')
    case 'redirect_first':
      return t('purpose.redirectFirst')
    case 'redraw':
      return t('purpose.redraw', {
        minion: mName ?? t('card.minion'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'remove_clan_vampire_or_burn':
      return t('purpose.removeClanVampireOrBurn', {
        card: cardName ?? t('card.generic'),
        n: a?.n ?? 1,
      })
    case 'replace_from_ash':
      return t('purpose.replaceFromAsh')
    case 'replace_from_research':
      return t('purpose.replaceFromResearch')
    case 'replacement':
      return t('purpose.replacement')
    case 'represent_picks':
      return t('purpose.representPicks', { n: a?.n ?? 1 })
    case 'research_search':
      return t('purpose.researchSearch', { n: a?.n ?? 1 })
    case 'retainer_burns_weapon_or_damage':
      return t('purpose.retainerBurnsWeaponOrDamage', {
        card: cardName ?? t('card.retainer'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'retainer_damage_order':
      return t('purpose.retainerDamageOrder', {
        minion: mName ?? t('card.minion'),
        card: cardName ?? t('card.retainerLower'),
      })
    case 'retainer_search':
      return t('purpose.retainerSearch', { minion: mName ?? t('card.minion') })
    case 'retake_from_ash':
      return t('purpose.retakeFromAsh', { card: cardName ?? t('card.generic') })
    case 'search_equip_for':
      return t('purpose.searchEquipFor', { minion: mName ?? t('card.minionLower') })
    case 'search_onto':
      return t('purpose.searchOnto', { minion: mName ?? t('card.minionLower') })
    case 'second_copy_onto':
      return t('purpose.secondCopyOnto', {
        card: cardName ?? t('card.genericLower'),
        minion: mName ?? t('card.minionLower'),
      })
    case 'shortfall_picks':
      return t('purpose.shortfallPicks', { minion: mName ?? t('card.vampire') })
    case 'steal_for_corruption':
      return t('purpose.stealForCorruption', { minion: mName ?? t('card.minionLower') })
    case 'store_from_ash_of': {
      const card = cardName ?? t('card.genericLower')
      return owner === 'self'
        ? t('purpose.storeFromAshSelf', { card })
        : owner === 'seat'
          ? t('purpose.storeFromAshSeat', { seat: seatChar, card })
          : t('purpose.storeFromAshAny', { card })
    }
    case 'store_own_ash':
      return t('purpose.storeOwnAsh', { card: cardName ?? t('card.genericLower') })
    case 'store_own_hand':
      return t('purpose.storeOwnHand', { card: cardName ?? t('card.genericLower') })
    case 'store_prey_ash':
      return t('purpose.storePreyAsh')
    case 'store_search':
      return t('purpose.storeSearch', {
        card: cardName ?? t('card.genericLower'),
        n: a?.n ?? 1,
      })
    case 'store_up_to':
      return t('purpose.storeUpTo', {
        n: a?.n ?? 1,
        card: cardName ?? t('card.genericLower'),
      })
    case 'stored_to_library_top':
      return t('purpose.storedToLibraryTop', { card: cardName ?? t('card.genericLower') })
    case 'swap_equip_from_prey':
      return t('purpose.swapEquipFromPrey', { minion: mName ?? t('card.minion') })
    case 'torpor_massacre':
      return t('purpose.torporMassacre')
    case 'uncontrolled_blood':
      return clan
        ? t('purpose.uncontrolledBloodClan', { n: a?.n ?? 1, clan })
        : t('purpose.uncontrolledBlood', { n: a?.n ?? 1 })
    case 'x_convictions':
      return t('purpose.xConvictions', {
        minion: mName ?? t('card.imbued'),
        card: cardName ?? t('card.genericLower'),
      })
    case 'unknown':
      return null
    default: {
      const _exhaustive: never = p
      return capitalizeFirst(String(_exhaustive).replace(/_/g, ' '))
    }
  }
}

export function formatDecisionPrompt(
  decision: Decision | null,
  view: TableView | null,
  inter: InteractionHighlights,
  viewerSeat: number | null,
): string | null {
  if (!decision) return null
  if (inter.step === 'actor') return t('prompt.pickActor')
  if (inter.step === 'hand') return t('prompt.pickHand')
  if (inter.step === 'target') {
    return formatStagedTargetHint(inter.remaining, view) ?? t('prompt.pickTarget')
  }
  if (inter.step === 'minion') return t('prompt.pickActor')
  if (inter.step === 'slot') return t('prompt.pickSlot')
  if (inter.step === 'mode') {
    if (inter.candidateHandIds.size > 0) return t('prompt.chooseActionOrHand')
    return inter.stagedHandId == null && inter.stagedPlayCardId == null
      ? t('prompt.chooseAction')
      : t('prompt.chooseMode')
  }

  if (decision.allocation) {
    return formatAllocationSummary(decision.allocation, decision, viewerSeat)
  }
  if (decision.due && decision.due.length > 0) {
    const first = decision.due[0]!
    const who = findCardByCopy(view, first.copy)?.name
    const kind = first.kind as DueKind
    if (who) {
      const dueKey = DUE_KIND_KEYS[kind] ?? DUE_KIND_KEYS.unknown
      return `${who} ${t(dueKey)}`
    }
    const reqKey = DUE_KIND_REQUIRED_KEYS[kind] ?? DUE_KIND_REQUIRED_KEYS.unknown
    return t(reqKey)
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
      const owner = seatOwnerKind(onlySeat, viewerSeat)
      const seatChar = onlySeat != null ? seatLetter(onlySeat) : ''
      if (zones.size === 1 && zones.has('library')) {
        return owner === 'self'
          ? t('prompt.playFromLibrarySelf')
          : owner === 'seat'
            ? t('prompt.playFromLibrarySeat', { seat: seatChar })
            : t('prompt.playFromLibraryAny')
      }
      if (zones.size === 1 && zones.has('ash_heap')) {
        return owner === 'self'
          ? t('prompt.playFromAshSelf')
          : owner === 'seat'
            ? t('prompt.playFromAshSeat', { seat: seatChar })
            : t('prompt.playFromAshAny')
      }
      return t('prompt.playFromAshOrLibrary')
    }
  }

  if (decision.window === 'action_block' && inter.step === 'none') {
    if (view?.action?.blocker != null) {
      const need = view.action.stealth - (view.action.intercept ?? 0)
      return need > 0
        ? t('prompt.needIntercept', { n: need })
        : t('prompt.blockingReactOrPass')
    }
    if (inter.blockCopies.size > 0) {
      return t('prompt.clickBlocker')
    }
    if (inter.usableHandIds.size > 0) {
      return t('prompt.playWakeOrPass')
    }
  }
  if (decision.window === 'action_after_resolution') {
    const cont = decision.options.find((o) => o.kind === 'continue_action')
    if (cont) {
      const actorCopy = cont.actor ?? view?.action?.acting ?? null
      const actor = actorCopy != null ? findCardByCopy(view, actorCopy)?.name ?? null : null
      const bloodEff = cont.effects?.find((e) => e.kind === 'blood' && e.n != null && e.n < 0)
      const stealthEff = cont.effects?.find((e) => e.kind === 'stealth' && (e.n ?? 0) > 0)
      const blood = bloodEff ? Math.abs(bloodEff.n!) : 0
      const stealth = stealthEff?.n ?? 0
      if (blood > 0 && stealth > 0) {
        return actor
          ? t('prompt.continueActionBloodStealthNamed', { actor, blood, stealth })
          : t('prompt.continueActionBloodStealth', { blood, stealth })
      }
      if (blood > 0) {
        return actor
          ? t('prompt.continueActionBloodNamed', { actor, blood })
          : t('prompt.continueActionBlood', { blood })
      }
      if (stealth > 0) {
        return actor
          ? t('prompt.continueActionStealthNamed', { actor, stealth })
          : t('prompt.continueActionStealth', { stealth })
      }
      return actor
        ? t('prompt.continueActionFreeNamed', { actor })
        : t('prompt.continueActionFree')
    }
  }
  if (decision.window === 'torpor_block') {
    const diab = decision.options.find((o) => o.kind === 'diablerise')
    const victimCopy = diab?.minion ?? view?.action?.acting ?? null
    const victim = victimCopy != null ? findCardByCopy(view, victimCopy)?.name ?? null : null
    return victim
      ? t('prompt.torporBlockNamed', { victim })
      : t('window.mandatory.torpor_block')
  }
  if (decision.window === 'rescue_cost') {
    const target = resolveActionTarget(view, viewerSeat)
    return target
      ? t('prompt.rescueTarget', { target: target.shortLabel })
      : t('window.mandatory.rescue_cost')
  }
  if (decision.window === 'discard_down') {
    return t('window.mandatory.discard_down')
  }
  if (decision.window === 'action_exchange') {
    return decision.options.some((o) => o.kind === 'discard')
      ? t('window.mandatory.action_exchange.discard')
      : t('window.mandatory.action_exchange.ash')
  }
  if (decision.window === 'discard_phase') {
    if (!inter.passOption) {
      return (
        formatPendingMandatoryResolvers(decision, view) ?? t('window.mandatory.discard_phase')
      )
    }
    if (decision.options.some((o) => o.kind === 'discard')) {
      return t('prompt.discardPhaseOptional')
    }
  }
  if (decision.window === 'combat_strike' && !inter.passOption) {
    return t('window.mandatory.combat_strike')
  }
  if (!inter.passOption) {
    const pending = formatPendingMandatoryResolvers(decision, view)
    if (pending) return pending
  }
  if (decision.window === 'combat_before_range') {
    const gs = decision.options.find((o) => o.kind === 'gain_strength')
    if (gs) {
      const bonus = gs.effects?.find((e) => e.kind === 'strength' && e.n != null)?.n
      const src = gs.card?.id != null ? localizedCardName(gs.card.id) : null
      const gain =
        bonus != null
          ? t('prompt.beforeRangeGainN', { n: bonus })
          : t('prompt.beforeRangeGain')
      const tail = !inter.passOption
        ? ''
        : inter.usableHandIds.size > 0
          ? t('prompt.beforeRangeTailCards')
          : t('prompt.beforeRangeTailPass')
      return src
        ? t('prompt.beforeRangeGainStrengthSrc', { src, gain, tail })
        : t('prompt.beforeRangeGainStrength', { gain, tail })
    }
    return inter.passOption
      ? t('prompt.beforeRangeOptional')
      : t('window.mandatory.combat_before_range')
  }
  if (decision.window === 'combat_determine_range') {
    return inter.passOption
      ? t('prompt.determineRangeOptional')
      : t('window.mandatory.combat_determine_range')
  }
  if (decision.window === 'combat_before_strikes') {
    return inter.passOption
      ? t('prompt.beforeStrikesOptional')
      : t('window.mandatory.combat_before_strikes')
  }
  if (decision.window === 'combat_press') {
    return inter.passOption
      ? t('prompt.pressOptional')
      : t('window.mandatory.combat_press')
  }
  if (decision.window === 'combat_end_of_round') {
    return inter.passOption
      ? t('prompt.endOfRoundOptional')
      : t('window.mandatory.combat_end_of_round')
  }
  if (decision.window === 'combat_prevention_allocation') {
    return t('window.mandatory.combat_prevention_allocation')
  }
  if (decision.window === 'distribution') {
    return t('window.mandatory.distribution')
  }
  if (!inter.passOption) {
    const contests = formatPendingMandatoryContests(decision, view)
    if (contests) return contests
    const mandatoryFallback = formatMandatoryWindowPrompt(decision)
    if (mandatoryFallback) return mandatoryFallback
  }
  if (decision.window === 'card_as_played') {
    if (decision.play != null && decision.source?.id != null) {
      const play = decision.play
      const discs = play.mode?.disciplines ?? []
      const discTag =
        discs.length > 0
          ? ` [${discs.map((d) => (d.superior ? d.discipline.toUpperCase() : d.discipline.toLowerCase())).join('][')}]`
          : ''
      const cardName = `${localizedCardName(decision.source.id)}${discTag}`
      const targetInfo = resolvePlayTarget(play, view, viewerSeat)
      const head = targetInfo
        ? `${seatLetter(play.seat)} → ${targetInfo.shortLabel}`
        : seatLetter(play.seat)
      const termLabels = formatPlayedTerms(play, view, viewerSeat).map((c) => c.label)
      const details = [head, ...termLabels].join(' · ')
      return t('prompt.asPlayedDetail', { card: cardName, details })
    }
    const limbo = resolveLimboCard(view)
    if (limbo) {
      return t('prompt.asPlayed', { card: localizedCardName(limbo.id) })
    }
  }
  if (decision.source?.id != null) {
    return localizedCardName(decision.source.id)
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
      return t('prompt.useOrPass', { names: names.join(' / ') })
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
        ? localizedCardName(opt.card.id)
        : opt.card?.copy != null
          ? findCardByCopy(view, opt.card.copy)?.name ?? null
          : null
    const host =
      opt.card?.copy != null ? findAttachmentHost(view, opt.card.copy) : null
    const minionName =
      opt.minion != null ? findCardByCopy(view, opt.minion)?.name ?? null : null
    const base = cardName
      ? host
        ? t('prompt.cardOnHost', { card: cardName, host: host.name })
        : cardName
      : minionName
        ? t('prompt.minionEffect', { minion: minionName })
        : null
    if (!base) continue
    const effSummary = formatEffectsSummary(opt.effects, view)
    const entry = effSummary ? `${base} (${effSummary})` : base
    if (!entries.includes(entry)) entries.push(entry)
  }
  if (entries.length === 0) return null
  if (entries.length <= 3) return t('prompt.resolveList', { entries: entries.join(', ') })
  return t('prompt.resolveListMore', {
    entries: entries.slice(0, 3).join(', '),
    more: entries.length - 3,
  })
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
        ? localizedCardName(opt.card.id)
        : opt.card?.copy != null
          ? findCardByCopy(view, opt.card.copy)?.name ?? null
          : opt.minion != null
            ? findCardByCopy(view, opt.minion)?.name ?? null
            : null
    if (name && !names.includes(name)) names.push(name)
  }
  if (!sawContest) return null
  if (names.length === 0) return t('prompt.payOrYieldContest')
  if (names.length <= 3) return t('prompt.payOrYieldContestList', { names: names.join(', ') })
  return t('prompt.payOrYieldContestMore', {
    names: names.slice(0, 3).join(', '),
    more: names.length - 3,
  })
}

function formatMandatoryWindowPrompt(decision: Decision): string | null {
  const w: Window = decision.window
  switch (w) {
    case 'discard_down':
      return t('window.mandatory.discard_down')
    case 'discard_phase':
      return t('window.mandatory.discard_phase')
    case 'action_exchange':
      return decision.options.some((o) => o.kind === 'discard')
        ? t('window.mandatory.action_exchange.discard')
        : t('window.mandatory.action_exchange.ash')
    case 'action_after_resolution': {
      const hasDamage = decision.options.some((o) => o.kind === 'take_damage_after_resolution')
      const hasTorpor = decision.options.some((o) => o.kind === 'torpor_after_resolution')
      if (hasDamage && hasTorpor) return t('window.mandatory.action_after_resolution.both')
      if (hasDamage) return t('window.mandatory.action_after_resolution.damage')
      if (hasTorpor) return t('window.mandatory.action_after_resolution.torpor')
      return t('window.mandatory.action_after_resolution')
    }
    case 'unlock_abilities':
      return t('window.mandatory.unlock_abilities')
    case 'master_phase':
      return t('window.mandatory.master_phase')
    case 'minion_phase':
      return t('window.mandatory.minion_phase')
    case 'influence_transfers':
      return t('window.mandatory.influence_transfers')
    case 'phase_impulse':
      return t('window.mandatory.phase_impulse')
    case 'action_as_announced':
      return t('window.mandatory.action_as_announced')
    case 'action_block':
      return t('window.mandatory.action_block')
    case 'action_blocks_declined':
      return t('window.mandatory.action_blocks_declined')
    case 'action_would_be_successful':
      return t('window.mandatory.action_would_be_successful')
    case 'action_blocked':
      return t('window.mandatory.action_blocked')
    case 'action_after_combat':
      return t('window.mandatory.action_after_combat')
    case 'torpor_block':
      return t('window.mandatory.torpor_block')
    case 'rescue_cost':
      return t('window.mandatory.rescue_cost')
    case 'entry_effect':
      return t('window.mandatory.entry_effect')
    case 'block_toll':
      return t('window.mandatory.block_toll')
    case 'distribution':
      return t('window.mandatory.distribution')
    case 'blood_hunt_polling':
      return t('window.mandatory.blood_hunt_polling')
    case 'referendum_terms':
      return t('window.mandatory.referendum_terms')
    case 'referendum_polling':
      return t('window.mandatory.referendum_polling')
    case 'action_terms':
      return t('window.mandatory.action_terms')
    case 'library_search':
      return t('window.mandatory.library_search')
    case 'draw':
      return t('window.mandatory.draw')
    case 'bottom_cards':
      return t('window.mandatory.bottom_cards')
    case 'combat_before_range':
      return t('window.mandatory.combat_before_range')
    case 'combat_determine_range':
      return t('window.mandatory.combat_determine_range')
    case 'combat_before_strikes':
      return t('window.mandatory.combat_before_strikes')
    case 'combat_strike':
      return t('window.mandatory.combat_strike')
    case 'combat_before_resolution':
      return t('window.mandatory.combat_before_resolution')
    case 'combat_prevention':
      return t('window.mandatory.combat_prevention')
    case 'combat_prevention_allocation':
      return t('window.mandatory.combat_prevention_allocation')
    case 'combat_additional_strikes':
      return t('window.mandatory.combat_additional_strikes')
    case 'combat_press':
      return t('window.mandatory.combat_press')
    case 'combat_end_of_round':
      return t('window.mandatory.combat_end_of_round')
    case 'play_terms':
      return t('window.mandatory.play_terms')
    case 'rider_terms':
      return t('window.mandatory.rider_terms')
    case 'card_as_played':
      return t('window.mandatory.card_as_played')
    case 'resolution_choice':
      return t('window.mandatory.resolution_choice')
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
  if (decision.allocation) return t('mandatory.badge.allocate')
  if (
    decision.purpose === 'discard_chosen' ||
    decision.purpose === 'pursuit_discard' ||
    decision.purpose === 'discard_from_hand_of' ||
    decision.purpose === 'hand_card_away' ||
    decision.about?.detail === 'discard' ||
    decision.about?.detail === 'discard_any' ||
    decision.about?.detail === 'discard_same_name'
  ) {
    return t('mandatory.badge.discard')
  }
  const w: Window = decision.window
  switch (w) {
    case 'discard_down':
      return t('mandatory.badge.discard')
    case 'discard_phase':
      return hasPendingResolvers ? t('mandatory.badge.required') : t('mandatory.badge.discard')
    case 'action_exchange':
      return decision.options.some((o) => o.kind === 'discard')
        ? t('mandatory.badge.discard')
        : t('mandatory.badge.choose')
    case 'distribution':
    case 'combat_prevention_allocation':
      return t('mandatory.badge.allocate')
    case 'combat_strike':
    case 'combat_additional_strikes':
      return t('mandatory.badge.strike')
    case 'combat_press':
      return t('mandatory.badge.press')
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
      return hasPendingResolvers ? t('mandatory.badge.required') : t('mandatory.badge.choose')
    case 'unlock_abilities':
      return !hasPendingResolvers && hasPendingContests
        ? t('mandatory.badge.choose')
        : t('mandatory.badge.required')
    case 'master_phase':
    case 'minion_phase':
    case 'influence_transfers':
    case 'phase_impulse':
    case 'action_after_resolution':
    case 'unknown':
      return t('mandatory.badge.required')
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
    decision.source?.id != null ? localizedCardName(decision.source.id) : null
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
      : formatMandatoryWindowPrompt(decision) ?? t('mandatory.fallback')

  const badge = mandatoryWindowBadge(decision, hasPendingResolvers, hasPendingContests)
  return {
    badge,
    sourceName,
    ...(cardId != null ? { cardId } : {}),
    text,
  }
}
