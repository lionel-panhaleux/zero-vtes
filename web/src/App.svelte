<script lang="ts">
  import { onMount } from 'svelte'
  import FrontDoor from './components/frontdoor/FrontDoor.svelte'
  import StressHarness from './components/harness/StressHarness.svelte'
  import RightColumn from './components/rail/RightColumn.svelte'
  import Tabletop from './components/tabletop/Tabletop.svelte'
  import QuickReferenceDrawer from './components/tutorial/QuickReferenceDrawer.svelte'
  import TourSpotlight from './components/tutorial/TourSpotlight.svelte'
  import { loadCardCatalog } from '@krcg/vtes-card/core'
  import { CARD_ASSETS } from './lib/config'
  import type { StressFixtureId } from './lib/fixtures/stress'
  import { GameController } from './lib/game/session.svelte'
  import { t } from './lib/i18n'
  import { tutorial } from './lib/tutorial/index.svelte'
  import { createUpdateChecker } from './lib/updateCheck'

  const controller = new GameController()

  function readFixtureParam(): StressFixtureId | null {
    if (typeof window === 'undefined') return null
    const val = new URLSearchParams(window.location.search).get('fixture')
    if (!val) return null
    if (
      val === '5p-chaos' ||
      val === 'combat' ||
      val === 'referendum' ||
      val === 'voltron' ||
      val === 'card-gallery'
    ) {
      return val
    }
    return '5p-chaos'
  }

  let initialFixture = readFixtureParam()
  let mode = $state<'frontdoor' | 'game' | 'harness'>(
    initialFixture ? 'harness' : 'frontdoor',
  )
  let catalogReady = $state(false)
  let catalogLoadError = $state<string | null>(null)
  let updateAvailable = $state(false)

  const updateChecker = createUpdateChecker({
    isGameActive: () => mode !== 'frontdoor',
    onUpdateAvailable: (available) => {
      updateAvailable = available
    },
  })

  onMount(() => {
    if (mode === 'frontdoor') {
      void updateChecker.check('lobby-mount')
    }
    const onFocus = () => {
      void updateChecker.check('focus')
    }
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void updateChecker.check('focus')
      }
    }
    window.addEventListener('focus', onFocus)
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      window.removeEventListener('focus', onFocus)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  })

  $effect(() => {
    void loadCardCatalog({ url: CARD_ASSETS.vtesJsonUrl })
      .then(() => {
        catalogReady = true
      })
      .catch((err) => {
        catalogLoadError = err instanceof Error ? err.message : t('app.catalogLoadError')
        catalogReady = true
      })
  })

  $effect(() => {
    if (mode === 'game' && controller.view) {
      tutorial.maybeStartTour('tabletop')
    }
  })

  $effect(() => {
    if (mode !== 'game' || !controller.view || controller.over) return
    tutorial.evaluateRulesGuide({
      view: controller.view,
      decision: controller.decision,
      events: controller.lastEvents,
    })
  })

  function handleKeyDown(ev: KeyboardEvent): void {
    if (tutorial.activeTourScope) {
      if (ev.key === 'Escape') {
        ev.preventDefault()
        tutorial.completeActiveTour()
      } else if (ev.key === 'ArrowRight' || ev.key === 'Enter') {
        ev.preventDefault()
        tutorial.nextTourStep()
      } else if (ev.key === 'ArrowLeft') {
        ev.preventDefault()
        tutorial.prevTourStep()
      }
      return
    }
    if (tutorial.quickRefOpen) {
      if (ev.key === 'Escape') {
        ev.preventDefault()
        tutorial.closeQuickRef()
      }
      return
    }
    if (mode === 'frontdoor') return
    if (controller.feedbackOpen) {
      if (ev.key === 'Escape') {
        ev.preventDefault()
        controller.feedbackOpen = false
      }
      return
    }
    if (controller.loupeZoomed) {
      if (
        ev.key === 'Escape' ||
        ((ev.key === 'z' || ev.key === 'Z') &&
          !ev.repeat &&
          !ev.metaKey &&
          !ev.ctrlKey &&
          !ev.altKey)
      ) {
        ev.preventDefault()
        controller.closeLoupeZoom()
      } else if (ev.key === ' ' || ev.key === 'Enter') {
        const zoomTarget = ev.target as Element | null
        if (!zoomTarget?.closest?.('.loupe-zoom-scrim button, .loupe-zoom-scrim a')) {
          ev.preventDefault()
        }
      }
      return
    }
    const target = ev.target as HTMLElement | null
    if (
      target &&
      (target.tagName === 'INPUT' ||
        target.tagName === 'TEXTAREA' ||
        target.tagName === 'SELECT' ||
        target.isContentEditable)
    ) {
      if (ev.key === 'Escape') target.blur()
      return
    }

    if (ev.key === 'Escape') {
      if (controller.popover) {
        controller.closePopover()
      } else {
        controller.clearStage()
      }
      return
    }

    if (ev.key === ' ' && !ev.repeat) {
      if (controller.pacing || controller.interaction.passOption) {
        ev.preventDefault()
        controller.pass()
      }
      return
    }

    if (
      (ev.key === 'p' || ev.key === 'P') &&
      !ev.repeat &&
      !ev.metaKey &&
      !ev.ctrlKey &&
      !ev.altKey
    ) {
      if (controller.pacing) {
        ev.preventDefault()
        controller.toggleManualPause()
      }
      return
    }

    if ((ev.key === 'f' || ev.key === 'F') && !ev.repeat && !ev.metaKey && !ev.ctrlKey && !ev.altKey) {
      ev.preventDefault()
      if (ev.shiftKey) {
        controller.feedbackOpen = !controller.feedbackOpen
      } else if (typeof document !== 'undefined') {
        if (document.fullscreenElement) {
          void document.exitFullscreen?.().catch(() => {})
        } else {
          void document.documentElement.requestFullscreen?.().catch(() => {})
        }
      }
      return
    }

    if (
      (ev.key === 'z' || ev.key === 'Z') &&
      !ev.repeat &&
      !ev.metaKey &&
      !ev.ctrlKey &&
      !ev.altKey
    ) {
      if (controller.loupeSubject) {
        ev.preventDefault()
        controller.toggleLoupeZoom()
      }
      return
    }

    if (ev.key === 'Backspace' && !ev.repeat) {
      if (controller.decision?.undo) {
        ev.preventDefault()
        controller.undo()
      }
    }
  }

  function exitToFrontDoor(): void {
    controller.abandonGame()
    mode = 'frontdoor'
    if (typeof window !== 'undefined' && window.location.search.includes('fixture=')) {
      const url = new URL(window.location.href)
      url.searchParams.delete('fixture')
      window.history.replaceState({}, '', url.toString())
    }
    void updateChecker.check('lobby-return')
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if !catalogReady}
  <div class="boot-screen">
    <div class="boot-title">{t('app.title')}</div>
    <div class="boot-sub">{t('app.loadingCatalog')}</div>
  </div>
{:else if mode === 'harness'}
  <StressHarness
    initialFixture={initialFixture ?? '5p-chaos'}
    {controller}
    onExit={exitToFrontDoor}
  />
{:else if mode === 'game' && controller.view}
  <div class="game-shell">
    <Tabletop
      view={controller.view}
      {controller}
      onReturnFrontDoor={exitToFrontDoor}
    />
    <RightColumn
      view={controller.view}
      {controller}
      onLeave={exitToFrontDoor}
    />
  </div>
{:else}
  {#if catalogLoadError}
    <div class="catalog-warn">{t('app.catalogOffline', { error: catalogLoadError })}</div>
  {/if}
  <FrontDoor
    {controller}
    {updateAvailable}
    onReloadUpdate={() => updateChecker.reloadNow()}
    onGameStarted={() => {
      mode = 'game'
    }}
  />
{/if}

<TourSpotlight
  onPausePacing={(reason) => controller.suspendPacing(reason)}
  onResumePacing={(reason) => controller.unsuspendPacing(reason)}
/>

<QuickReferenceDrawer
  view={mode === 'game' ? controller.view : null}
  viewerSeat={controller.joined?.seat ?? controller.view?.viewer ?? null}
  onHoverCard={(cardId) => {
    controller.hovered = cardId != null ? { cardId } : null
  }}
  onInspectCard={(cardId) => {
    controller.openLoupeZoom({ cardId })
  }}
  onPausePacing={(reason) => controller.suspendPacing(reason)}
  onResumePacing={(reason) => controller.unsuspendPacing(reason)}
/>

<style>
  .boot-screen {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    background: var(--bg-void);
  }

  .boot-title {
    font-family: var(--font-title);
    font-size: 26px;
    font-weight: 700;
    color: var(--ink-primary);
  }

  .boot-sub {
    font-size: 12px;
    color: var(--ink-muted);
  }

  .game-shell {
    width: 100%;
    height: 100%;
    display: flex;
    overflow: clip;
    background: var(--bg-void);
  }

  .catalog-warn {
    position: fixed;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 95;
    padding: 6px 12px;
    background: rgba(168, 28, 40, 0.9);
    border: 1px solid #f0c0c5;
    border-radius: 3px;
    color: #fff;
    font-size: 12px;
  }
</style>
