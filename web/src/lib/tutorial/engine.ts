import type { Decision, Event, TableView } from '@krcg/zvtes-client'
import type { MessageKey } from '../i18n'

export const TUTORIAL_STORAGE_KEY = 'zvtes.web.tutorial.v1'

export type TourScope = 'frontdoor' | 'tabletop'

export interface TourStepDef {
  id: string
  target: string
  titleKey: MessageKey
  bodyKey: MessageKey
  placement: 'bottom' | 'top' | 'left' | 'right'
}

export const FRONTDOOR_TOUR_STEPS: readonly TourStepDef[] = [
  {
    id: 'fd-deck',
    target: 'fd-deck',
    titleKey: 'tutorial.tour.fdDeck.title',
    bodyKey: 'tutorial.tour.fdDeck.body',
    placement: 'right',
  },
  {
    id: 'fd-opponents',
    target: 'fd-opponents',
    titleKey: 'tutorial.tour.fdOpponents.title',
    bodyKey: 'tutorial.tour.fdOpponents.body',
    placement: 'left',
  },
  {
    id: 'fd-start',
    target: 'fd-start',
    titleKey: 'tutorial.tour.fdStart.title',
    bodyKey: 'tutorial.tour.fdStart.body',
    placement: 'top',
  },
]

export const TABLETOP_TOUR_STEPS: readonly TourStepDef[] = [
  {
    id: 'tt-seating',
    target: 'tt-seating',
    titleKey: 'tutorial.tour.ttSeating.title',
    bodyKey: 'tutorial.tour.ttSeating.body',
    placement: 'bottom',
  },
  {
    id: 'tt-seat-strip',
    target: 'tt-seat-strip',
    titleKey: 'tutorial.tour.ttSeatStrip.title',
    bodyKey: 'tutorial.tour.ttSeatStrip.body',
    placement: 'top',
  },
  {
    id: 'tt-lanes',
    target: 'tt-lanes',
    titleKey: 'tutorial.tour.ttLanes.title',
    bodyKey: 'tutorial.tour.ttLanes.body',
    placement: 'bottom',
  },
  {
    id: 'tt-hand-dock',
    target: 'tt-hand-dock',
    titleKey: 'tutorial.tour.ttHandDock.title',
    bodyKey: 'tutorial.tour.ttHandDock.body',
    placement: 'top',
  },
  {
    id: 'tt-loupe',
    target: 'tt-loupe',
    titleKey: 'tutorial.tour.ttLoupe.title',
    bodyKey: 'tutorial.tour.ttLoupe.body',
    placement: 'left',
  },
  {
    id: 'tt-log-stage',
    target: 'tt-log-stage',
    titleKey: 'tutorial.tour.ttLogStage.title',
    bodyKey: 'tutorial.tour.ttLogStage.body',
    placement: 'left',
  },
  {
    id: 'tt-footer',
    target: 'tt-footer',
    titleKey: 'tutorial.tour.ttFooter.title',
    bodyKey: 'tutorial.tour.ttFooter.body',
    placement: 'left',
  },
]

export function stepsForTourScope(scope: TourScope): readonly TourStepDef[] {
  return scope === 'frontdoor' ? FRONTDOOR_TOUR_STEPS : TABLETOP_TOUR_STEPS
}

export const RULES_CONCEPT_IDS = [
  'predator_prey',
  'phases',
  'transfers',
  'bleed',
  'stealth_intercept',
  'combat',
  'torpor',
  'politics',
  'discard_hand',
] as const

export type RulesConceptId = (typeof RULES_CONCEPT_IDS)[number]

export interface RulesConceptDef {
  id: RulesConceptId
  titleKey: MessageKey
  bodyKey: MessageKey
}

export const RULES_CONCEPTS: readonly RulesConceptDef[] = [
  {
    id: 'predator_prey',
    titleKey: 'tutorial.rules.predatorPrey.title',
    bodyKey: 'tutorial.rules.predatorPrey.body',
  },
  {
    id: 'phases',
    titleKey: 'tutorial.rules.phases.title',
    bodyKey: 'tutorial.rules.phases.body',
  },
  {
    id: 'transfers',
    titleKey: 'tutorial.rules.transfers.title',
    bodyKey: 'tutorial.rules.transfers.body',
  },
  {
    id: 'bleed',
    titleKey: 'tutorial.rules.bleed.title',
    bodyKey: 'tutorial.rules.bleed.body',
  },
  {
    id: 'stealth_intercept',
    titleKey: 'tutorial.rules.stealthIntercept.title',
    bodyKey: 'tutorial.rules.stealthIntercept.body',
  },
  {
    id: 'combat',
    titleKey: 'tutorial.rules.combat.title',
    bodyKey: 'tutorial.rules.combat.body',
  },
  {
    id: 'torpor',
    titleKey: 'tutorial.rules.torpor.title',
    bodyKey: 'tutorial.rules.torpor.body',
  },
  {
    id: 'politics',
    titleKey: 'tutorial.rules.politics.title',
    bodyKey: 'tutorial.rules.politics.body',
  },
  {
    id: 'discard_hand',
    titleKey: 'tutorial.rules.discardHand.title',
    bodyKey: 'tutorial.rules.discardHand.body',
  },
]

const RULES_CONCEPT_MAP: Readonly<Record<RulesConceptId, RulesConceptDef>> = Object.fromEntries(
  RULES_CONCEPTS.map((c) => [c.id, c]),
) as Readonly<Record<RulesConceptId, RulesConceptDef>>

export function getRulesConcept(id: RulesConceptId): RulesConceptDef {
  return RULES_CONCEPT_MAP[id]
}

export interface RulesDetectionContext {
  view: TableView | null
  decision: Decision | null
  events?: readonly Event[]
  seen: ReadonlySet<RulesConceptId>
}

export function detectRulesConcept(ctx: RulesDetectionContext): RulesConceptId | null {
  const { view, decision, events = [], seen } = ctx
  if (!view) return null

  const hasEvent = (pred: (ev: Event) => boolean): boolean => events.some(pred)

  if (
    !seen.has('combat') &&
    (view.combat != null ||
      (decision?.window.startsWith('combat_') ?? false) ||
      hasEvent((e) => e.kind === 'combat_begins' || e.kind === 'combat_state'))
  ) {
    return 'combat'
  }

  if (
    !seen.has('politics') &&
    (view.referendum != null ||
      decision?.window === 'referendum_polling' ||
      decision?.window === 'referendum_terms' ||
      decision?.window === 'blood_hunt_polling' ||
      hasEvent((e) => e.kind === 'referendum_state'))
  ) {
    return 'politics'
  }

  if (
    !seen.has('stealth_intercept') &&
    ((view.action != null &&
      (view.action.step === 'open' ||
        view.action.step === 'attempt' ||
        view.action.blocker != null)) ||
      decision?.window === 'action_block')
  ) {
    return 'stealth_intercept'
  }

  if (
    !seen.has('bleed') &&
    (view.action?.kind === 'bleed' ||
      hasEvent((e) => e.kind === 'action_starts' && e.action.kind === 'bleed'))
  ) {
    return 'bleed'
  }

  if (
    !seen.has('torpor') &&
    (view.seats.some((s) => s.torpor.length > 0) ||
      decision?.window === 'torpor_block' ||
      decision?.window === 'rescue_cost' ||
      hasEvent((e) => e.kind === 'torpor'))
  ) {
    return 'torpor'
  }

  if (
    !seen.has('transfers') &&
    (view.phase === 'influence' || decision?.window === 'influence_transfers')
  ) {
    return 'transfers'
  }

  if (
    !seen.has('discard_hand') &&
    (view.phase === 'discard' ||
      decision?.window === 'discard_phase' ||
      decision?.window === 'discard_down')
  ) {
    return 'discard_hand'
  }

  if (!seen.has('predator_prey')) {
    return 'predator_prey'
  }

  if (
    !seen.has('phases') &&
    (view.phase === 'unlock' || view.phase === 'master' || view.phase === 'minion')
  ) {
    return 'phases'
  }

  return null
}

export interface TutorialStorageLike {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
}

export interface TutorialPersistedState {
  firstVisitDismissed: boolean
  interfaceTourEnabled: boolean
  interfaceTourSeen: TourScope[]
  rulesGuideEnabled: boolean
  rulesGuideSeen: RulesConceptId[]
}

export function defaultTutorialPersistedState(): TutorialPersistedState {
  return {
    firstVisitDismissed: false,
    interfaceTourEnabled: false,
    interfaceTourSeen: [],
    rulesGuideEnabled: false,
    rulesGuideSeen: [],
  }
}

const VALID_SCOPES = new Set<string>(['frontdoor', 'tabletop'])
const VALID_CONCEPTS = new Set<string>(RULES_CONCEPT_IDS)

export function loadTutorialState(
  storage: TutorialStorageLike | null | undefined,
): TutorialPersistedState {
  const def = defaultTutorialPersistedState()
  if (!storage) return def
  try {
    const raw = storage.getItem(TUTORIAL_STORAGE_KEY)
    if (!raw) return def
    const parsed = JSON.parse(raw) as Partial<TutorialPersistedState> | null
    if (!parsed || typeof parsed !== 'object') return def
    const interfaceTourSeen = Array.isArray(parsed.interfaceTourSeen)
      ? Array.from(new Set(parsed.interfaceTourSeen.filter((s): s is TourScope => VALID_SCOPES.has(s))))
      : []
    const rulesGuideSeen = Array.isArray(parsed.rulesGuideSeen)
      ? Array.from(
          new Set(parsed.rulesGuideSeen.filter((c): c is RulesConceptId => VALID_CONCEPTS.has(c))),
        )
      : []
    return {
      firstVisitDismissed: Boolean(parsed.firstVisitDismissed),
      interfaceTourEnabled: Boolean(parsed.interfaceTourEnabled),
      interfaceTourSeen,
      rulesGuideEnabled: Boolean(parsed.rulesGuideEnabled),
      rulesGuideSeen,
    }
  } catch {
    return def
  }
}

export function saveTutorialState(
  storage: TutorialStorageLike | null | undefined,
  state: TutorialPersistedState,
): void {
  if (!storage) return
  try {
    storage.setItem(TUTORIAL_STORAGE_KEY, JSON.stringify(state))
  } catch {
    // Ignore storage quota errors.
  }
}

export interface RectLike {
  left: number
  top: number
  width: number
  height: number
}

export interface PopoverPos {
  left: number
  top: number
}

export function clampPopoverPosition(
  anchor: RectLike | null,
  popoverWidth: number,
  popoverHeight: number,
  placement: TourStepDef['placement'],
  viewportWidth: number,
  viewportHeight: number,
  margin = 12,
  gap = 12,
): PopoverPos {
  if (!anchor) {
    return {
      left: Math.max(margin, Math.round((viewportWidth - popoverWidth) / 2)),
      top: Math.max(margin, Math.round((viewportHeight - popoverHeight) / 2)),
    }
  }
  let left: number
  let top: number
  if (placement === 'right') {
    left = anchor.left + anchor.width + gap
    top = anchor.top + (anchor.height - popoverHeight) / 2
    if (left + popoverWidth + margin > viewportWidth) {
      left = anchor.left - popoverWidth - gap
    }
  } else if (placement === 'left') {
    left = anchor.left - popoverWidth - gap
    top = anchor.top + (anchor.height - popoverHeight) / 2
    if (left < margin) {
      left = anchor.left + anchor.width + gap
    }
  } else if (placement === 'top') {
    left = anchor.left + (anchor.width - popoverWidth) / 2
    top = anchor.top - popoverHeight - gap
    if (top < margin) {
      top = anchor.top + anchor.height + gap
    }
  } else {
    left = anchor.left + (anchor.width - popoverWidth) / 2
    top = anchor.top + anchor.height + gap
    if (top + popoverHeight + margin > viewportHeight) {
      top = anchor.top - popoverHeight - gap
    }
  }
  const maxLeft = Math.max(margin, viewportWidth - popoverWidth - margin)
  const maxTop = Math.max(margin, viewportHeight - popoverHeight - margin)
  return {
    left: Math.round(Math.min(Math.max(margin, left), maxLeft)),
    top: Math.round(Math.min(Math.max(margin, top), maxTop)),
  }
}
