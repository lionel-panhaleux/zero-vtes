<script lang="ts">
  import type { TableView } from '@krcg/zvtes-client'
  import { formatActiveEffect } from '../../lib/game/interaction'
  import { t } from '../../lib/i18n'
  import { RULES_CONCEPTS } from '../../lib/tutorial/engine'
  import { tutorial as defaultTutorial, type TutorialStore } from '../../lib/tutorial/index.svelte'

  interface Props {
    view?: TableView | null
    viewerSeat?: number | null
    onHoverCard?: (cardId: number | null) => void
    onInspectCard?: (cardId: number) => void
    onPausePacing?: (reason: string) => void
    onResumePacing?: (reason: string) => void
    store?: TutorialStore
  }

  let {
    view = null,
    viewerSeat = null,
    onHoverCard,
    onInspectCard,
    onPausePacing,
    onResumePacing,
    store = defaultTutorial,
  }: Props = $props()

  let tab = $state<'rules' | 'rims' | 'keys' | 'effects'>('rules')

  let activeEffects = $derived(
    view?.active_effects?.map((eff) => formatActiveEffect(eff, view, viewerSeat)) ?? [],
  )

  $effect(() => {
    if (!view && tab === 'effects') {
      tab = 'rules'
    }
  })

  $effect(() => {
    if (!store.quickRefOpen) return
    onPausePacing?.('quick-ref')
    return () => {
      onResumePacing?.('quick-ref')
    }
  })
</script>

{#if store.quickRefOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="qr-backdrop"
    role="dialog"
    aria-modal="true"
    aria-label={t('tutorial.quickRef.dialogAria')}
    tabindex="-1"
    onclick={() => store.closeQuickRef()}
  >
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <aside class="qr-drawer" onclick={(e) => e.stopPropagation()}>
      <header class="qr-head">
        <h3 class="qr-title">{t('tutorial.quickRef.title')}</h3>
        <button
          type="button"
          class="ghost qr-close"
          aria-label={t('ui.dismiss')}
          onclick={() => store.closeQuickRef()}
        >
          ×
        </button>
      </header>

      <div class="qr-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'rules'}
          class="qr-tab"
          class:is-active={tab === 'rules'}
          onclick={() => { tab = 'rules' }}
        >
          {t('tutorial.quickRef.tabRules')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'rims'}
          class="qr-tab"
          class:is-active={tab === 'rims'}
          onclick={() => { tab = 'rims' }}
        >
          {t('tutorial.quickRef.tabRims')}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'keys'}
          class="qr-tab"
          class:is-active={tab === 'keys'}
          onclick={() => { tab = 'keys' }}
        >
          {t('tutorial.quickRef.tabKeys')}
        </button>
        {#if view}
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'effects'}
            class="qr-tab"
            class:is-active={tab === 'effects'}
            onclick={() => { tab = 'effects' }}
          >
            {activeEffects.length > 0
              ? t('tutorial.quickRef.tabActiveEffectsCount', { n: activeEffects.length })
              : t('tutorial.quickRef.tabActiveEffects')}
          </button>
        {/if}
      </div>

      <div class="qr-body">
        {#if tab === 'effects' && view}
          {#if activeEffects.length === 0}
            <p class="qr-item-body">{t('tutorial.quickRef.activeEffectsEmpty')}</p>
          {:else}
            <div class="qr-effect-list">
              {#each activeEffects as item, idx (`${idx}-${item.scopeLabel}-${item.summary}`)}
                <div class="qr-effect-row">
                  <span class="qr-effect-scope">{item.scopeLabel}</span>
                  {#if item.cardId != null}
                    <button
                      type="button"
                      class="qr-effect-card"
                      onclick={() => {
                        store.closeQuickRef()
                        onInspectCard?.(item.cardId!)
                      }}
                      onmouseenter={() => onHoverCard?.(item.cardId!)}
                      onmouseleave={() => onHoverCard?.(null)}
                    >
                      {item.summary}
                    </button>
                  {:else}
                    <span class="qr-effect-summary">{item.summary}</span>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        {:else if tab === 'rules'}
          {#each RULES_CONCEPTS as concept (concept.id)}
            <section class="qr-item">
              <h4 class="qr-item-title">{t(concept.titleKey)}</h4>
              <p class="qr-item-body">{t(concept.bodyKey)}</p>
            </section>
          {/each}
        {:else if tab === 'rims'}
          <div class="qr-rim-list">
            <div class="qr-rim-row">
              <span class="qr-swatch swatch-usable"></span>
              <div>
                <div class="qr-item-title">{t('tutorial.quickRef.rimUsable.title')}</div>
                <p class="qr-item-body">{t('tutorial.quickRef.rimUsable.body')}</p>
              </div>
            </div>
            <div class="qr-rim-row">
              <span class="qr-swatch swatch-low"></span>
              <div>
                <div class="qr-item-title">{t('tutorial.quickRef.rimLowImpact.title')}</div>
                <p class="qr-item-body">{t('tutorial.quickRef.rimLowImpact.body')}</p>
              </div>
            </div>
            <div class="qr-rim-row">
              <span class="qr-swatch swatch-gold"></span>
              <div>
                <div class="qr-item-title">{t('tutorial.quickRef.rimCandidate.title')}</div>
                <p class="qr-item-body">{t('tutorial.quickRef.rimCandidate.body')}</p>
              </div>
            </div>
            <div class="qr-rim-row">
              <span class="qr-swatch swatch-block"></span>
              <div>
                <div class="qr-item-title">{t('tutorial.quickRef.rimBlock.title')}</div>
                <p class="qr-item-body">{t('tutorial.quickRef.rimBlock.body')}</p>
              </div>
            </div>
          </div>
        {:else}
          <div class="qr-key-list">
            <div class="qr-key-row">
              <kbd>{t('key.space')}</kbd>
              <span>{t('tutorial.quickRef.keySpace')}</span>
            </div>
            <div class="qr-key-row">
              <kbd>{t('tutorial.quickRef.kbdP')}</kbd>
              <span>{t('tutorial.quickRef.keyP')}</span>
            </div>
            <div class="qr-key-row">
              <kbd>{t('tutorial.quickRef.kbdZ')}</kbd>
              <span>{t('tutorial.quickRef.keyZ')}</span>
            </div>
            <div class="qr-key-row">
              <kbd>{t('tutorial.quickRef.kbdBackspace')}</kbd>
              <span>{t('tutorial.quickRef.keyBackspace')}</span>
            </div>
            <div class="qr-key-row">
              <kbd>{t('tutorial.quickRef.kbdF')}</kbd>
              <span>{t('tutorial.quickRef.keyF')}</span>
            </div>
            <div class="qr-key-row">
              <kbd>{t('tutorial.quickRef.kbdShiftF')}</kbd>
              <span>{t('tutorial.quickRef.keyShiftF')}</span>
            </div>
            <div class="qr-key-row">
              <kbd>{t('tutorial.quickRef.kbdEsc')}</kbd>
              <span>{t('tutorial.quickRef.keyEsc')}</span>
            </div>
          </div>
        {/if}
      </div>
    </aside>
  </div>
{/if}

<style>
  .qr-backdrop {
    position: fixed;
    inset: 0;
    z-index: 94;
    background: rgba(8, 7, 9, 0.65);
    display: flex;
    justify-content: flex-end;
    padding: 12px;
  }

  .qr-drawer {
    width: min(390px, calc(100vw - 24px));
    max-height: calc(100vh - 24px);
    display: flex;
    flex-direction: column;
    background: rgba(23, 21, 22, 0.98);
    border: 1px solid var(--accent-border);
    border-radius: 4px;
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.9);
    overflow: hidden;
  }

  .qr-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .qr-title {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--ink-primary);
  }

  .qr-close {
    padding: 2px 7px;
    font-size: 16px;
    line-height: 1.1;
    color: var(--ink-muted);
  }

  .qr-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 4px;
    padding: 8px 12px 0;
    border-bottom: 1px solid var(--border-subtle);
  }

  .qr-tab {
    padding: 5px 8px 7px;
    font-size: 11px;
    font-weight: 700;
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    color: var(--ink-muted);
    white-space: nowrap;
  }

  .qr-tab.is-active {
    color: var(--ink-primary);
    border-bottom-color: var(--accent-border);
  }

  .qr-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .qr-item {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding-bottom: 9px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .qr-item:last-child {
    border-bottom: none;
    padding-bottom: 0;
  }

  .qr-item-title {
    margin: 0;
    font-size: 12px;
    font-weight: 700;
    color: var(--silver);
  }

  .qr-item-body {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--ink-secondary);
  }

  .qr-rim-list,
  .qr-key-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .qr-rim-row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .qr-swatch {
    width: 14px;
    height: 20px;
    border-radius: 2px;
    margin-top: 2px;
    background: var(--bg-void);
    flex-shrink: 0;
  }

  .swatch-usable {
    box-shadow: 0 0 0 2px var(--rim-usable), 0 0 8px rgba(108, 199, 232, 0.55);
  }

  .swatch-low {
    box-shadow: 0 0 0 1.5px var(--rim-low-impact);
  }

  .swatch-gold {
    box-shadow: 0 0 0 2px var(--rim-candidate), 0 0 8px rgba(240, 180, 72, 0.5);
  }

  .swatch-block {
    box-shadow: 0 0 0 2px var(--rim-block), 0 0 8px rgba(232, 69, 85, 0.6);
  }

  .qr-key-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 5px 0;
    border-bottom: 1px solid var(--border-subtle);
    font-size: 11.5px;
    color: var(--ink-secondary);
  }

  .qr-key-row:last-child {
    border-bottom: none;
  }

  .qr-key-row kbd {
    padding: 2px 6px;
    border-radius: 3px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 700;
    flex-shrink: 0;
  }

  .qr-effect-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .qr-effect-row {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding-bottom: 7px;
    border-bottom: 1px solid var(--border-subtle);
    font-size: 11.5px;
  }

  .qr-effect-row:last-child {
    border-bottom: none;
    padding-bottom: 0;
  }

  .qr-effect-scope {
    padding: 1px 5px;
    border-radius: 2px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--silver);
    font-size: 10px;
    font-weight: 700;
    flex-shrink: 0;
  }

  .qr-effect-summary {
    color: var(--ink-primary);
    line-height: 1.4;
  }

  .qr-effect-card {
    padding: 0;
    margin: 0;
    background: none;
    border: none;
    color: var(--ink-primary);
    font-size: 11.5px;
    font-weight: 600;
    text-align: left;
    text-decoration: underline dotted rgba(168, 159, 152, 0.55);
    cursor: pointer;
  }

  .qr-effect-card:hover {
    color: var(--silver);
    background: none;
  }
</style>
