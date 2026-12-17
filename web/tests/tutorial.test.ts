import type { CatalogDeck, Decision, Event, TableView } from '@krcg/zvtes-client'
import { render } from 'svelte/server'
import { describe, expect, it, vi } from 'vitest'
import FrontDoor from '../src/components/frontdoor/FrontDoor.svelte'
import RightColumn from '../src/components/rail/RightColumn.svelte'
import FirstVisitPrompt from '../src/components/tutorial/FirstVisitPrompt.svelte'
import HelpMenu from '../src/components/tutorial/HelpMenu.svelte'
import QuickReferenceDrawer from '../src/components/tutorial/QuickReferenceDrawer.svelte'
import RulesGuideCard from '../src/components/tutorial/RulesGuideCard.svelte'
import TourSpotlight from '../src/components/tutorial/TourSpotlight.svelte'
import { buildFivePlayerChaosFixture } from '../src/lib/fixtures/stress'
import { buildV5BeginnerPreset } from '../src/lib/game/decks'
import { GameController } from '../src/lib/game/session.svelte'
import {
  FRONTDOOR_TOUR_STEPS,
  RULES_CONCEPTS,
  RULES_CONCEPT_IDS,
  TABLETOP_TOUR_STEPS,
  TUTORIAL_STORAGE_KEY,
  clampPopoverPosition,
  detectRulesConcept,
  type TutorialStorageLike,
} from '../src/lib/tutorial/engine'
import { createTutorialStore } from '../src/lib/tutorial/index.svelte'

function makeMemoryStorage(initial: Record<string, string> = {}): TutorialStorageLike & {
  dump(): Record<string, string>
} {
  const map = new Map<string, string>(Object.entries(initial))
  return {
    getItem(key: string): string | null {
      return map.get(key) ?? null
    },
    setItem(key: string, value: string): void {
      map.set(key, value)
    },
    dump(): Record<string, string> {
      return Object.fromEntries(map.entries())
    },
  }
}

describe('Zero VTES interface tour and contextual VTES rules guide', () => {
  it('defaults to first-visit prompt, dismisses cleanly to zero chrome, and persists toggles across reload', () => {
    const storage = makeMemoryStorage()
    const store = createTutorialStore(storage)

    expect(store.showFirstVisitPrompt).toBe(true)
    expect(store.interfaceTourEnabled).toBe(false)
    expect(store.rulesGuideEnabled).toBe(false)
    expect(store.activeTourScope).toBeNull()
    expect(store.activeRulesConcept).toBeNull()

    store.dismissFirstVisit()
    expect(store.showFirstVisitPrompt).toBe(false)
    expect(store.interfaceTourEnabled).toBe(false)
    expect(store.rulesGuideEnabled).toBe(false)
    expect(storage.getItem(TUTORIAL_STORAGE_KEY)).not.toBeNull()

    const reloaded = createTutorialStore(storage)
    expect(reloaded.showFirstVisitPrompt).toBe(false)
    expect(reloaded.interfaceTourEnabled).toBe(false)
    expect(reloaded.rulesGuideEnabled).toBe(false)
  })

  it('runs interface tour once per scope, advances/backs/completes, and restarts on demand', () => {
    const storage = makeMemoryStorage()
    const store = createTutorialStore(storage)

    store.acceptFirstVisit({
      interfaceTour: true,
      rulesGuide: false,
      startScope: 'frontdoor',
    })
    expect(store.showFirstVisitPrompt).toBe(false)
    expect(store.interfaceTourEnabled).toBe(true)
    expect(store.rulesGuideEnabled).toBe(false)
    expect(store.activeTourScope).toBe('frontdoor')
    expect(store.activeTourStepIdx).toBe(0)

    store.nextTourStep()
    expect(store.activeTourStepIdx).toBe(1)
    store.prevTourStep()
    expect(store.activeTourStepIdx).toBe(0)

    for (let i = 0; i < FRONTDOOR_TOUR_STEPS.length; i++) {
      store.nextTourStep()
    }
    expect(store.activeTourScope).toBeNull()
    expect(store.hasSeenTour('frontdoor')).toBe(true)
    expect(store.maybeStartTour('frontdoor')).toBe(false)

    // Tabletop tour still runs once when entering a game.
    expect(store.maybeStartTour('tabletop')).toBe(true)
    expect(store.activeTourScope).toBe('tabletop')
    expect(TABLETOP_TOUR_STEPS.map((s) => s.target)).toEqual([
      'tt-seating',
      'tt-seat-strip',
      'tt-lanes',
      'tt-hand-dock',
      'tt-loupe',
      'tt-log-stage',
      'tt-footer',
    ])
    store.completeActiveTour()
    expect(store.hasSeenTour('tabletop')).toBe(true)
    expect(store.maybeStartTour('tabletop')).toBe(false)

    // Persists seen scopes across reload.
    const reloaded = createTutorialStore(storage)
    expect(reloaded.hasSeenTour('frontdoor')).toBe(true)
    expect(reloaded.hasSeenTour('tabletop')).toBe(true)
    expect(reloaded.maybeStartTour('tabletop')).toBe(false)

    // Restarting clears that scope and reopens step 0.
    reloaded.restartTour('tabletop')
    expect(reloaded.activeTourScope).toBe('tabletop')
    expect(reloaded.activeTourStepIdx).toBe(0)
    expect(reloaded.hasSeenTour('tabletop')).toBe(false)

    // Turning off closes active tour immediately.
    reloaded.setInterfaceTourEnabled(false)
    expect(reloaded.activeTourScope).toBeNull()
    expect(reloaded.interfaceTourEnabled).toBe(false)
  })

  it('triggers each VTES rules concept once from live TableView/Decision/Event state, honors toggle and reset', () => {
    const storage = makeMemoryStorage()
    const store = createTutorialStore(storage)
    const fx = buildFivePlayerChaosFixture()

    const baseView: TableView = {
      ...fx.view,
      phase: 'unlock',
      action: undefined,
      combat: undefined,
      referendum: undefined,
      seats: fx.view.seats.map((s) => ({ ...s, torpor: [] })),
    }

    // Opt-in: stays silent while disabled.
    expect(store.evaluateRulesGuide({ view: baseView, decision: null, events: [] })).toBeNull()
    expect(store.activeRulesConcept).toBeNull()

    store.setRulesGuideEnabled(true)

    // 1. General turn 1 -> predator_prey first, then phases after dismissal.
    expect(store.evaluateRulesGuide({ view: baseView, decision: null, events: [] })).toBe(
      'predator_prey',
    )
    store.dismissRulesConcept()
    expect(store.rulesGuideSeen).toEqual(['predator_prey'])

    expect(store.evaluateRulesGuide({ view: baseView, decision: null, events: [] })).toBe('phases')
    store.dismissRulesConcept()

    // 2. Influence transfers.
    const infView: TableView = { ...baseView, phase: 'influence' }
    expect(store.evaluateRulesGuide({ view: infView, decision: null, events: [] })).toBe('transfers')
    store.dismissRulesConcept()

    // 3. Bleed action.
    const bleedView: TableView = {
      ...baseView,
      phase: 'minion',
      action: {
        seat: 2,
        acting: baseView.seats[2]!.ready[0]!.card.copy!,
        kind: 'bleed',
        step: 'announced',
        stealth: 0,
      },
    }
    expect(store.evaluateRulesGuide({ view: bleedView, decision: null, events: [] })).toBe('bleed')
    store.dismissRulesConcept()

    // 4. Block window -> stealth_intercept.
    const blockView: TableView = {
      ...bleedView,
      action: { ...bleedView.action!, step: 'open' },
    }
    expect(store.evaluateRulesGuide({ view: blockView, decision: null, events: [] })).toBe(
      'stealth_intercept',
    )
    store.dismissRulesConcept()

    // 5. Combat.
    const combatEv: Event[] = [
      {
        kind: 'combat_begins',
        minions: [
          baseView.seats[2]!.ready[0]!.card.copy!,
          baseView.seats[3]!.ready[0]!.card.copy!,
        ],
      },
    ]
    expect(store.evaluateRulesGuide({ view: baseView, decision: null, events: combatEv })).toBe(
      'combat',
    )
    store.dismissRulesConcept()

    // 6. Torpor.
    const torporDec: Decision = {
      decision: 10,
      seat: 2,
      window: 'torpor_block',
      undo: false,
      view: baseView,
      options: [{ index: 0, kind: 'pass' }],
    }
    expect(store.evaluateRulesGuide({ view: baseView, decision: torporDec, events: [] })).toBe(
      'torpor',
    )
    store.dismissRulesConcept()

    // 7. Politics.
    const refDec: Decision = { ...torporDec, window: 'referendum_polling' }
    expect(store.evaluateRulesGuide({ view: baseView, decision: refDec, events: [] })).toBe(
      'politics',
    )
    store.dismissRulesConcept()

    // 8. Discard phase.
    const discView: TableView = { ...baseView, phase: 'discard' }
    expect(store.evaluateRulesGuide({ view: discView, decision: null, events: [] })).toBe(
      'discard_hand',
    )
    store.dismissRulesConcept()

    // All 9 concepts seen — nothing fires again until reset.
    expect(store.rulesGuideSeen).toHaveLength(RULES_CONCEPT_IDS.length)
    expect(store.evaluateRulesGuide({ view: discView, decision: refDec, events: combatEv })).toBeNull()

    // Reset allows concepts to trigger again.
    store.resetRulesGuide()
    expect(store.rulesGuideSeen).toEqual([])
    expect(detectRulesConcept({ view: baseView, decision: null, seen: new Set() })).toBe(
      'predator_prey',
    )

    // Tour active suppresses rules guide popups.
    store.restartTour('tabletop')
    expect(store.evaluateRulesGuide({ view: baseView, decision: null, events: [] })).toBeNull()
  })

  it('suspends and resumes GameController pacing cleanly while an overlay tutorial is active', () => {
    vi.useFakeTimers()
    try {
      const fx = buildFivePlayerChaosFixture()
      const ctrl = new GameController('http://localhost:0')
      const listeners = new Map<string, (msg: unknown) => void>()
      const fakeSession = {
        state: 'open',
        decision: null,
        view: fx.view,
        on(event: string, fn: (msg: unknown) => void) {
          listeners.set(event, fn)
          return () => listeners.delete(event)
        },
        close() {},
      }
      ctrl.attachSession(fakeSession as never)
      listeners.get('joined')?.({
        type: 'joined',
        seat: 2,
        view: fx.view,
        settings: { prompt_mode: 'smart', views: 'steps', hand_open: false },
      })

      ctrl.suspendPacing('tutorial')
      expect(ctrl.paceSuspended).toBe(true)

      const updatedView: TableView = { ...fx.view, turn: fx.view.turn + 1 }
      listeners.get('events')?.({
        type: 'events',
        events: [{ kind: 'turn', turn: updatedView.turn, seat: 0 }],
        view: updatedView,
      })

      // Queued frame waits while tutorial suspends pacing.
      expect(ctrl.view?.turn).toBe(fx.view.turn)

      ctrl.unsuspendPacing('tutorial')
      expect(ctrl.paceSuspended).toBe(false)
      expect(ctrl.view?.turn).toBe(updatedView.turn)
      vi.advanceTimersByTime(500)

      // pausePacing -> suspendPacing -> resumePacing must NOT expire the beat while suspended.
      const cardPlayEv: Event[] = [
        {
          kind: 'decided',
          decision: 99,
          window: 'master_phase',
          seat: 0,
          choice: { index: 0, kind: 'play', card: { id: 100856 }, target: { kind: 'seat', seat: 2 } },
        },
      ]
      const view2: TableView = { ...updatedView, turn: updatedView.turn + 1 }
      const view3: TableView = { ...view2, turn: view2.turn + 1 }
      listeners.get('events')?.({ type: 'events', events: cardPlayEv, view: view2 })
      listeners.get('events')?.({
        type: 'events',
        events: [{ kind: 'turn', turn: view3.turn, seat: 1 }],
        view: view3,
      })
      expect(ctrl.paceBeat?.relevant).toBe(true)
      ctrl.pausePacing('loupe')
      ctrl.suspendPacing('tutorial')
      ctrl.resumePacing('loupe')
      expect(ctrl.pacePaused).toBe(false)
      expect(ctrl.paceSuspended).toBe(true)
      vi.advanceTimersByTime(5000)
      // Still suspended on view2; view3 must not have drained prematurely.
      expect(ctrl.view?.turn).toBe(view2.turn)

      ctrl.unsuspendPacing('tutorial')
      vi.advanceTimersByTime(5000)
      expect(ctrl.view?.turn).toBe(view3.turn)
    } finally {
      vi.useRealTimers()
    }
  })

  it('builds a 1-click V5 Precon beginner table preset with distinct starters and graceful fallback', () => {
    const mk = (name: string, kind: 'precon' | 'twda' = 'precon'): CatalogDeck => ({
      name,
      title: name.replace(/ \(Fifth Edition.*\)$/, ''),
      kind,
      list: { '100001': 1 },
    })
    const catalog: CatalogDeck[] = [
      mk('Lasombra (Fifth Edition)'),
      mk('Toreador (Fifth Edition)'),
      mk('Ventrue (Fifth Edition)'),
      mk('Tremere (Fifth Edition)'),
      mk('Malkavian (Fifth Edition)'),
      mk('Nosferatu (Fifth Edition)'),
      mk('Some TWDA', 'twda'),
    ]

    const preset4 = buildV5BeginnerPreset(catalog, 4)
    expect(preset4).not.toBeNull()
    expect(preset4!.seatCount).toBe(4)
    expect(preset4!.humanDeck.name).toBe('Ventrue (Fifth Edition)')
    expect(preset4!.botDecks.map((d) => d.name)).toEqual([
      'Malkavian (Fifth Edition)',
      'Toreador (Fifth Edition)',
      'Tremere (Fifth Edition)',
    ])

    const preset5 = buildV5BeginnerPreset(catalog, 5)
    expect(preset5!.botDecks).toHaveLength(4)
    expect(new Set([preset5!.humanDeck.name, ...preset5!.botDecks.map((d) => d.name)]).size).toBe(5)

    expect(buildV5BeginnerPreset([], 4)).toBeNull()
  })

  it('clamps spotlight and menu popovers cleanly within a 1366x768 desktop viewport', () => {
    const rightEdge = clampPopoverPosition(
      { left: 1200, top: 680, width: 150, height: 70 },
      320,
      200,
      'right',
      1366,
      768,
    )
    expect(rightEdge.left).toBeGreaterThanOrEqual(12)
    expect(rightEdge.left + 320).toBeLessThanOrEqual(1366 - 12)
    expect(rightEdge.top).toBeGreaterThanOrEqual(12)
    expect(rightEdge.top + 200).toBeLessThanOrEqual(768 - 12)

    const topEdge = clampPopoverPosition(
      { left: 10, top: 4, width: 100, height: 30 },
      264,
      268,
      'top',
      1366,
      768,
    )
    expect(topEdge.left).toBeGreaterThanOrEqual(12)
    expect(topEdge.top).toBeGreaterThanOrEqual(12)
    expect(topEdge.top + 268).toBeLessThanOrEqual(768 - 12)
  })

  it('renders tutorial components with zero chrome when off and full localized content when active', () => {
    const store = createTutorialStore(makeMemoryStorage())

    // First-visit prompt renders before dismissal.
    const fvHtml = render(FirstVisitPrompt, {
      props: { store, canApplyBeginnerPreset: true, onApplyBeginnerPreset() {} },
    }).body
    expect(fvHtml).toContain('New to Zero VTES?')
    expect(fvHtml).toContain('Interface tour')
    expect(fvHtml).toContain('VTES rules guide')

    // Dismissed + both off -> zero chrome from FirstVisitPrompt, TourSpotlight, RulesGuideCard, QuickReferenceDrawer.
    store.dismissFirstVisit()
    expect(render(FirstVisitPrompt, { props: { store } }).body).not.toContain('first-visit-bar')
    expect(render(TourSpotlight, { props: { store } }).body).not.toContain('tour-card')
    expect(render(RulesGuideCard, { props: { store } }).body).not.toContain('rules-guide-card')
    expect(render(QuickReferenceDrawer, { props: { store } }).body).not.toContain('qr-drawer')

    // Compact ? trigger renders cleanly.
    const helpHtml = render(HelpMenu, { props: { scope: 'tabletop', compact: true, store } }).body
    expect(helpHtml).toContain('help-trigger')
    expect(helpHtml).toContain('>?<')

    // Active spotlight renders step 1/7.
    store.restartTour('tabletop')
    const tourHtml = render(TourSpotlight, { props: { store } }).body
    expect(tourHtml).toContain('Tour 1 / 7')
    expect(tourHtml).toContain('Clockwise seating')

    // Active rules guide renders concept card offset above HandDock once tour finishes.
    store.completeActiveTour()
    store.setRulesGuideEnabled(true)
    const fx = buildFivePlayerChaosFixture()
    store.evaluateRulesGuide({ view: fx.view, decision: null, events: [] })
    const rulesHtml = render(RulesGuideCard, { props: { store, bottomOffset: 136 } }).body
    expect(rulesHtml).toContain('rules-guide-card')
    expect(rulesHtml).toContain('bottom: 136px;')
    expect(rulesHtml).toContain('Got it')

    // Quick Reference drawer renders all 9 concepts.
    store.openQuickRef()
    const qrHtml = render(QuickReferenceDrawer, { props: { store } }).body
    expect(qrHtml).toContain('Quick Reference')
    expect(qrHtml.match(/<section class="qr-item\b/g)).toHaveLength(RULES_CONCEPTS.length)

    // FrontDoor and RightColumn include data-tour anchors and ? help button.
    const fdHtml = render(FrontDoor, {
      props: {
        controller: new GameController('http://127.0.0.1:0'),
        onGameStarted() {},
      },
    }).body
    expect(fdHtml).toContain('data-tour="fd-deck"')
    expect(fdHtml).toContain('data-tour="fd-opponents"')
    expect(fdHtml).toContain('data-tour="fd-start"')
    expect(fdHtml).toContain('help-trigger')

    const realCtrl = new GameController('http://127.0.0.1:0')
    realCtrl.loadFixture({ view: fx.view, decision: null, log: [] })
    const rcHtml = render(RightColumn, {
      props: {
        view: fx.view,
        railWidth: 244,
        onLeave() {},
        controller: realCtrl,
      },
    }).body
    expect(rcHtml).toContain('data-tour="tt-loupe"')
    expect(rcHtml).toContain('data-tour="tt-log-stage"')
    expect(rcHtml).toContain('data-tour="tt-footer"')
    expect(rcHtml).toContain('help-trigger')
  })
})
