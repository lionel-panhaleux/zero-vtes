<script lang="ts">
  import { t } from '../../lib/i18n'
  import { getRulesConcept } from '../../lib/tutorial/engine'
  import { tutorial as defaultTutorial, type TutorialStore } from '../../lib/tutorial/index.svelte'

  interface Props {
    bottomOffset?: number
    store?: TutorialStore
  }

  let { bottomOffset = 12, store = defaultTutorial }: Props = $props()

  let concept = $derived(
    store.rulesGuideEnabled &&
      store.activeRulesConcept != null &&
      store.activeTourScope == null &&
      !store.quickRefOpen
      ? getRulesConcept(store.activeRulesConcept)
      : null,
  )
</script>

{#if concept}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <aside
    class="rules-guide-card"
    style:bottom={`${bottomOffset}px`}
    aria-label={t('tutorial.rules.cardAria')}
    onclick={(e) => e.stopPropagation()}
  >
    <div class="rg-head">
      <span class="rg-tag">{t('tutorial.rules.badge')}</span>
      <button
        type="button"
        class="ghost rg-close"
        aria-label={t('tutorial.rules.gotIt')}
        onclick={() => store.dismissRulesConcept(concept.id)}
      >
        ×
      </button>
    </div>

    <h4 class="rg-title">{t(concept.titleKey)}</h4>
    <p class="rg-body">{t(concept.bodyKey)}</p>

    <div class="rg-actions">
      <button
        type="button"
        class="primary rg-btn"
        onclick={() => store.dismissRulesConcept(concept.id)}
      >
        {t('tutorial.rules.gotIt')}
      </button>
      <button
        type="button"
        class="ghost rg-btn"
        onclick={() => store.openQuickRef()}
      >
        {t('tutorial.help.quickRef')}
      </button>
      <button
        type="button"
        class="ghost rg-btn rg-off"
        onclick={() => store.setRulesGuideEnabled(false)}
      >
        {t('tutorial.rules.turnOff')}
      </button>
    </div>
  </aside>
{/if}

<style>
  .rules-guide-card {
    position: absolute;
    left: 12px;
    bottom: 12px;
    z-index: 58;
    width: min(320px, calc(100% - 24px));
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: rgba(23, 21, 22, 0.96);
    border: 1px solid var(--accent-border);
    border-radius: 4px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.82);
  }

  .rg-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .rg-tag {
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--silver);
  }

  .rg-close {
    padding: 0 5px;
    font-size: 14px;
    line-height: 1.1;
    color: var(--ink-muted);
  }

  .rg-title {
    margin: 0;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-primary);
  }

  .rg-body {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.42;
    color: var(--ink-secondary);
  }

  .rg-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    padding-top: 2px;
  }

  .rg-btn {
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 600;
  }

  .rg-off {
    margin-left: auto;
    color: var(--ink-muted);
  }
</style>
