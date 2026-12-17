<script lang="ts">
  import { t } from '../../lib/i18n'
  import {
    clampPopoverPosition,
    stepsForTourScope,
    type RectLike,
  } from '../../lib/tutorial/engine'
  import { tutorial as defaultTutorial, type TutorialStore } from '../../lib/tutorial/index.svelte'

  interface Props {
    onPausePacing?: (reason: string) => void
    onResumePacing?: (reason: string) => void
    store?: TutorialStore
  }

  let { onPausePacing, onResumePacing, store = defaultTutorial }: Props = $props()

  let scope = $derived(store.activeTourScope)
  let steps = $derived(scope ? stepsForTourScope(scope) : [])
  let stepIdx = $derived(store.activeTourStepIdx)
  let currentStep = $derived(steps[stepIdx] ?? null)

  let targetRect = $state<RectLike | null>(null)
  let cardPos = $state<{ left: number; top: number }>({ left: 16, top: 16 })
  let cardEl = $state<HTMLDivElement | null>(null)

  const CARD_W = 320
  const CARD_H = 188

  function measureTarget(): void {
    if (!currentStep || typeof document === 'undefined' || typeof window === 'undefined') {
      targetRect = null
      return
    }
    const el = document.querySelector<HTMLElement>(`[data-tour="${currentStep.target}"]`)
    if (!el) {
      targetRect = null
      cardPos = clampPopoverPosition(
        null,
        CARD_W,
        CARD_H,
        currentStep.placement,
        window.innerWidth,
        window.innerHeight,
      )
      return
    }
    const r = el.getBoundingClientRect()
    if (r.width <= 0 || r.height <= 0) {
      targetRect = null
      cardPos = clampPopoverPosition(
        null,
        CARD_W,
        CARD_H,
        currentStep.placement,
        window.innerWidth,
        window.innerHeight,
      )
      return
    }
    const rect: RectLike = {
      left: Math.max(0, r.left),
      top: Math.max(0, r.top),
      width: Math.min(r.width, window.innerWidth - Math.max(0, r.left)),
      height: Math.min(r.height, window.innerHeight - Math.max(0, r.top)),
    }
    targetRect = rect
    const measuredH = cardEl?.offsetHeight || CARD_H
    cardPos = clampPopoverPosition(
      rect,
      CARD_W,
      measuredH,
      currentStep.placement,
      window.innerWidth,
      window.innerHeight,
      12,
      14,
    )
  }

  $effect(() => {
    if (!scope) return
    onPausePacing?.('tutorial')
    return () => {
      onResumePacing?.('tutorial')
    }
  })

  $effect(() => {
    void currentStep
    if (!currentStep || typeof window === 'undefined') return
    measureTarget()
    const raf = window.requestAnimationFrame(measureTarget)
    window.addEventListener('resize', measureTarget)
    window.addEventListener('scroll', measureTarget, true)
    return () => {
      window.cancelAnimationFrame(raf)
      window.removeEventListener('resize', measureTarget)
      window.removeEventListener('scroll', measureTarget, true)
    }
  })
</script>

{#if scope && currentStep}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="tour-layer"
    role="dialog"
    aria-modal="true"
    aria-label={t('tutorial.tour.dialogAria')}
    tabindex="-1"
    onclick={() => store.completeActiveTour()}
  >
    {#if targetRect}
      <div
        class="tour-spotlight"
        style:left={`${Math.max(2, targetRect.left - 4)}px`}
        style:top={`${Math.max(2, targetRect.top - 4)}px`}
        style:width={`${targetRect.width + 8}px`}
        style:height={`${targetRect.height + 8}px`}
      ></div>
    {:else}
      <div class="tour-backdrop"></div>
    {/if}

    <div
      bind:this={cardEl}
      class="tour-card"
      style:left={`${cardPos.left}px`}
      style:top={`${cardPos.top}px`}
      onclick={(e) => e.stopPropagation()}
    >
      <div class="tour-head">
        <span class="tour-badge">
          {t('tutorial.tour.stepCount', { current: stepIdx + 1, total: steps.length })}
        </span>
        <button
          type="button"
          class="ghost tour-close"
          aria-label={t('tutorial.tour.skip')}
          onclick={() => store.completeActiveTour()}
        >
          {t('tutorial.tour.skip')}
        </button>
      </div>

      <h3 class="tour-title">{t(currentStep.titleKey)}</h3>
      <p class="tour-body">{t(currentStep.bodyKey)}</p>

      <div class="tour-foot">
        <button
          type="button"
          class="ghost tour-nav-btn"
          disabled={stepIdx === 0}
          onclick={() => store.prevTourStep()}
        >
          {t('tutorial.tour.back')}
        </button>
        <button
          type="button"
          class="primary tour-nav-btn"
          onclick={() => store.nextTourStep()}
        >
          {stepIdx + 1 < steps.length ? t('tutorial.tour.next') : t('tutorial.tour.done')}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .tour-layer {
    position: fixed;
    inset: 0;
    z-index: 95;
  }

  .tour-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(8, 7, 9, 0.72);
  }

  .tour-spotlight {
    position: fixed;
    border-radius: 5px;
    border: 2px solid var(--rim-usable);
    box-shadow:
      0 0 0 9999px rgba(8, 7, 9, 0.7),
      0 0 18px rgba(108, 199, 232, 0.55);
    pointer-events: none;
    transition: left 140ms ease, top 140ms ease, width 140ms ease, height 140ms ease;
  }

  .tour-card {
    position: fixed;
    z-index: 96;
    width: 320px;
    max-width: calc(100vw - 24px);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: rgba(23, 21, 22, 0.98);
    border: 1px solid var(--accent-border);
    border-radius: 4px;
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.88);
  }

  .tour-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .tour-badge {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--rim-usable);
  }

  .tour-close {
    padding: 2px 6px;
    font-size: 11px;
    color: var(--ink-muted);
  }

  .tour-title {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--ink-primary);
  }

  .tour-body {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-secondary);
  }

  .tour-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-top: 4px;
  }

  .tour-nav-btn {
    padding: 5px 12px;
    font-size: 12px;
    font-weight: 700;
  }
</style>
