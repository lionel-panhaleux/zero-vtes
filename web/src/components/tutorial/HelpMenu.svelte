<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from '../../lib/i18n'
  import {
    RULES_CONCEPT_IDS,
    clampPopoverPosition,
    type TourScope,
  } from '../../lib/tutorial/engine'
  import { tutorial as defaultTutorial, type TutorialStore } from '../../lib/tutorial/index.svelte'

  interface Props {
    scope: TourScope
    compact?: boolean
    canApplyBeginnerPreset?: boolean
    onApplyBeginnerPreset?: () => void
    store?: TutorialStore
  }

  let {
    scope,
    compact = false,
    canApplyBeginnerPreset = false,
    onApplyBeginnerPreset,
    store = defaultTutorial,
  }: Props = $props()

  let open = $state(false)
  let triggerEl = $state<HTMLButtonElement | null>(null)
  let menuEl = $state<HTMLDivElement | null>(null)
  let menuPos = $state<{ left: number; top: number }>({ left: 12, top: 12 })

  const MENU_W = 264
  const MENU_H = 268

  function positionMenu(): void {
    if (!triggerEl || typeof window === 'undefined') return
    const rect = triggerEl.getBoundingClientRect()
    const placement = scope === 'frontdoor' ? 'bottom' : 'top'
    const measuredH = menuEl?.offsetHeight || MENU_H
    menuPos = clampPopoverPosition(
      { left: rect.left, top: rect.top, width: rect.width, height: rect.height },
      MENU_W,
      measuredH,
      placement,
      window.innerWidth,
      window.innerHeight,
      10,
      8,
    )
  }

  function toggleMenu(): void {
    open = !open
    if (open) {
      positionMenu()
      if (typeof window !== 'undefined') {
        window.requestAnimationFrame(positionMenu)
      }
    }
  }

  function closeMenu(): void {
    open = false
  }

  onMount(() => {
    const onDocPointerDown = (ev: MouseEvent) => {
      if (!open) return
      const target = ev.target as Node | null
      if (!target) return
      if (triggerEl?.contains(target) || menuEl?.contains(target)) return
      open = false
    }
    const onKeyDown = (ev: KeyboardEvent) => {
      if (open && ev.key === 'Escape') {
        ev.stopPropagation()
        open = false
      }
    }
    const onResize = () => {
      if (open) positionMenu()
    }
    document.addEventListener('mousedown', onDocPointerDown)
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('resize', onResize)
    return () => {
      document.removeEventListener('mousedown', onDocPointerDown)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('resize', onResize)
    }
  })
</script>

<button
  bind:this={triggerEl}
  type="button"
  class="help-trigger"
  class:is-compact={compact}
  class:is-open={open}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-label={t('tutorial.help.aria')}
  title={t('tutorial.help.title')}
  onclick={(e) => {
    e.stopPropagation()
    toggleMenu()
  }}
>
  ?
</button>

{#if open}
  <div
    bind:this={menuEl}
    class="help-menu"
    role="menu"
    tabindex="-1"
    aria-label={t('tutorial.help.menuAria')}
    style:left={`${menuPos.left}px`}
    style:top={`${menuPos.top}px`}
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') {
        e.stopPropagation()
        closeMenu()
      }
    }}
  >
    <div class="help-head">{t('tutorial.help.heading')}</div>

    <div class="help-row">
      <div class="help-row-info">
        <span class="help-row-title">{t('tutorial.help.interfaceTour')}</span>
        <span class="help-row-sub">{t('tutorial.help.interfaceTourSub')}</span>
      </div>
      <button
        type="button"
        role="switch"
        class="hm-switch"
        class:is-on={store.interfaceTourEnabled}
        aria-checked={store.interfaceTourEnabled}
        aria-label={t('tutorial.help.interfaceTour')}
        onclick={() => {
          store.setInterfaceTourEnabled(!store.interfaceTourEnabled, scope)
          if (store.activeTourScope) closeMenu()
        }}
      >
        <span class="hm-knob"></span>
      </button>
    </div>

    <div class="help-sub-actions">
      <button
        type="button"
        class="ghost hm-link-btn"
        onclick={() => {
          closeMenu()
          store.restartTour(scope)
        }}
      >
        {t('tutorial.help.restartTour')}
      </button>
    </div>

    <div class="help-sep"></div>

    <div class="help-row">
      <div class="help-row-info">
        <span class="help-row-title">{t('tutorial.help.rulesGuide')}</span>
        <span class="help-row-sub">
          {t('tutorial.help.rulesGuideCount', {
            seen: store.rulesGuideSeen.length,
            total: RULES_CONCEPT_IDS.length,
          })}
        </span>
      </div>
      <button
        type="button"
        role="switch"
        class="hm-switch"
        class:is-on={store.rulesGuideEnabled}
        aria-checked={store.rulesGuideEnabled}
        aria-label={t('tutorial.help.rulesGuide')}
        onclick={() => {
          store.setRulesGuideEnabled(!store.rulesGuideEnabled)
        }}
      >
        <span class="hm-knob"></span>
      </button>
    </div>

    <div class="help-sub-actions">
      <button
        type="button"
        class="ghost hm-link-btn"
        disabled={store.rulesGuideSeen.length === 0}
        onclick={() => {
          store.resetRulesGuide()
        }}
      >
        {t('tutorial.help.resetRules')}
      </button>
    </div>

    <div class="help-sep"></div>

    <button
      type="button"
      class="hm-action-btn"
      onclick={() => {
        closeMenu()
        store.openQuickRef()
      }}
    >
      {t('tutorial.help.quickRef')}
    </button>

    {#if scope === 'frontdoor' && onApplyBeginnerPreset}
      <button
        type="button"
        class="hm-action-btn hm-preset-btn"
        disabled={!canApplyBeginnerPreset}
        onclick={() => {
          closeMenu()
          onApplyBeginnerPreset()
        }}
      >
        {t('tutorial.help.beginnerPreset')}
      </button>
    {/if}
  </div>
{/if}

<style>
  .help-trigger {
    width: 26px;
    height: 26px;
    padding: 0;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    font-weight: 800;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--silver);
    flex-shrink: 0;
  }

  .help-trigger.is-compact {
    width: 22px;
    height: 22px;
    font-size: 11px;
  }

  .help-trigger:hover,
  .help-trigger.is-open {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .help-menu {
    position: fixed;
    z-index: 92;
    width: 264px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: rgba(23, 21, 22, 0.98);
    border: 1px solid var(--accent-border);
    border-radius: 4px;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.85);
  }

  .help-head {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--silver);
    padding-bottom: 4px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .help-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .help-row-info {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .help-row-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-primary);
  }

  .help-row-sub {
    font-size: 10.5px;
    color: var(--ink-muted);
  }

  .help-sub-actions {
    display: flex;
    justify-content: flex-start;
  }

  .hm-link-btn {
    padding: 2px 6px;
    font-size: 10.5px;
    color: var(--silver);
  }

  .hm-link-btn:disabled {
    opacity: 0.45;
  }

  .help-sep {
    height: 1px;
    background: var(--border-subtle);
    margin: 2px 0;
  }

  .hm-switch {
    position: relative;
    width: 34px;
    height: 18px;
    padding: 0;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    flex-shrink: 0;
  }

  .hm-switch.is-on {
    background: var(--accent-bg);
    border-color: var(--accent-border);
  }

  .hm-knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--ink-primary);
    transition: transform 140ms ease;
  }

  .hm-switch.is-on .hm-knob {
    transform: translateX(16px);
  }

  .hm-action-btn {
    width: 100%;
    padding: 5px 8px;
    font-size: 11.5px;
    font-weight: 600;
    text-align: left;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .hm-action-btn:hover:not(:disabled) {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .hm-preset-btn {
    border-color: rgba(90, 148, 176, 0.55);
  }
</style>
