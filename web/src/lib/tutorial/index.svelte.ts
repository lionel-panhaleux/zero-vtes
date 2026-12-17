import {
  detectRulesConcept,
  loadTutorialState,
  saveTutorialState,
  stepsForTourScope,
  type RulesConceptId,
  type RulesDetectionContext,
  type TourScope,
  type TutorialPersistedState,
  type TutorialStorageLike,
} from './engine'

export class TutorialStore {
  private storage: TutorialStorageLike | null
  firstVisitDismissed = $state<boolean>(false)
  interfaceTourEnabled = $state<boolean>(false)
  interfaceTourSeen = $state<TourScope[]>([])
  rulesGuideEnabled = $state<boolean>(false)
  rulesGuideSeen = $state<RulesConceptId[]>([])

  activeTourScope = $state<TourScope | null>(null)
  activeTourStepIdx = $state<number>(0)
  activeRulesConcept = $state<RulesConceptId | null>(null)
  quickRefOpen = $state<boolean>(false)

  constructor(storage?: TutorialStorageLike | null) {
    this.storage =
      storage !== undefined
        ? storage
        : typeof localStorage !== 'undefined'
          ? localStorage
          : null
    this.hydrate()
  }

  private snapshot(): TutorialPersistedState {
    return {
      firstVisitDismissed: this.firstVisitDismissed,
      interfaceTourEnabled: this.interfaceTourEnabled,
      interfaceTourSeen: [...this.interfaceTourSeen],
      rulesGuideEnabled: this.rulesGuideEnabled,
      rulesGuideSeen: [...this.rulesGuideSeen],
    }
  }

  private persist(): void {
    saveTutorialState(this.storage, this.snapshot())
  }

  private hydrate(): void {
    const loaded = loadTutorialState(this.storage)
    this.firstVisitDismissed = loaded.firstVisitDismissed
    this.interfaceTourEnabled = loaded.interfaceTourEnabled
    this.interfaceTourSeen = loaded.interfaceTourSeen
    this.rulesGuideEnabled = loaded.rulesGuideEnabled
    this.rulesGuideSeen = loaded.rulesGuideSeen
  }

  readonly showFirstVisitPrompt: boolean = $derived(!this.firstVisitDismissed)

  acceptFirstVisit(opts: {
    interfaceTour: boolean
    rulesGuide: boolean
    startScope?: TourScope
  }): void {
    this.firstVisitDismissed = true
    this.interfaceTourEnabled = opts.interfaceTour
    this.rulesGuideEnabled = opts.rulesGuide
    this.persist()
    if (opts.interfaceTour && opts.startScope) {
      this.maybeStartTour(opts.startScope)
    }
  }

  dismissFirstVisit(): void {
    this.firstVisitDismissed = true
    this.interfaceTourEnabled = false
    this.rulesGuideEnabled = false
    this.activeTourScope = null
    this.activeRulesConcept = null
    this.persist()
  }

  setInterfaceTourEnabled(enabled: boolean, autoScope?: TourScope): void {
    this.firstVisitDismissed = true
    this.interfaceTourEnabled = enabled
    if (!enabled) {
      this.activeTourScope = null
      this.activeTourStepIdx = 0
    }
    this.persist()
    if (enabled && autoScope) {
      this.maybeStartTour(autoScope)
    }
  }

  setRulesGuideEnabled(enabled: boolean): void {
    this.firstVisitDismissed = true
    this.rulesGuideEnabled = enabled
    if (!enabled) {
      this.activeRulesConcept = null
    }
    this.persist()
  }

  hasSeenTour(scope: TourScope): boolean {
    return this.interfaceTourSeen.includes(scope)
  }

  maybeStartTour(scope: TourScope): boolean {
    if (!this.interfaceTourEnabled) return false
    if (this.hasSeenTour(scope)) return false
    if (this.activeTourScope === scope) return true
    this.activeTourScope = scope
    this.activeTourStepIdx = 0
    this.activeRulesConcept = null
    return true
  }

  restartTour(scope: TourScope): void {
    this.firstVisitDismissed = true
    this.interfaceTourEnabled = true
    this.interfaceTourSeen = this.interfaceTourSeen.filter((s) => s !== scope)
    this.activeTourScope = scope
    this.activeTourStepIdx = 0
    this.activeRulesConcept = null
    this.quickRefOpen = false
    this.persist()
  }

  nextTourStep(): void {
    if (!this.activeTourScope) return
    const steps = stepsForTourScope(this.activeTourScope)
    if (this.activeTourStepIdx + 1 < steps.length) {
      this.activeTourStepIdx += 1
    } else {
      this.completeActiveTour()
    }
  }

  prevTourStep(): void {
    if (!this.activeTourScope) return
    if (this.activeTourStepIdx > 0) {
      this.activeTourStepIdx -= 1
    }
  }

  completeActiveTour(): void {
    const scope = this.activeTourScope
    if (!scope) return
    if (!this.interfaceTourSeen.includes(scope)) {
      this.interfaceTourSeen = [...this.interfaceTourSeen, scope]
    }
    this.activeTourScope = null
    this.activeTourStepIdx = 0
    this.persist()
  }

  evaluateRulesGuide(ctx: Omit<RulesDetectionContext, 'seen'>): RulesConceptId | null {
    if (!this.rulesGuideEnabled) {
      if (this.activeRulesConcept !== null) this.activeRulesConcept = null
      return null
    }
    if (this.activeTourScope !== null || this.quickRefOpen) return null
    if (this.activeRulesConcept !== null) return this.activeRulesConcept
    const seen = new Set(this.rulesGuideSeen)
    const next = detectRulesConcept({ ...ctx, seen })
    if (next) {
      this.activeRulesConcept = next
    }
    return next
  }

  dismissRulesConcept(id?: RulesConceptId): void {
    const target = id ?? this.activeRulesConcept
    if (target && !this.rulesGuideSeen.includes(target)) {
      this.rulesGuideSeen = [...this.rulesGuideSeen, target]
      this.persist()
    }
    if (this.activeRulesConcept === target || id == null) {
      this.activeRulesConcept = null
    }
  }

  resetRulesGuide(): void {
    this.rulesGuideSeen = []
    this.activeRulesConcept = null
    this.persist()
  }

  openQuickRef(): void {
    this.quickRefOpen = true
  }

  closeQuickRef(): void {
    this.quickRefOpen = false
  }
}

export function createTutorialStore(storage?: TutorialStorageLike | null): TutorialStore {
  return new TutorialStore(storage)
}

export const tutorial = createTutorialStore()
