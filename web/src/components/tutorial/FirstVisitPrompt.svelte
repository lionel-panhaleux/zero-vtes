<script lang="ts">
  import { t } from '../../lib/i18n'
  import { tutorial as defaultTutorial, type TutorialStore } from '../../lib/tutorial/index.svelte'

  interface Props {
    canApplyBeginnerPreset?: boolean
    onApplyBeginnerPreset?: () => void
    store?: TutorialStore
  }

  let {
    canApplyBeginnerPreset = false,
    onApplyBeginnerPreset,
    store = defaultTutorial,
  }: Props = $props()

  let wantTour = $state(true)
  let wantRules = $state(false)
</script>

{#if store.showFirstVisitPrompt}
  <aside class="first-visit-bar" aria-label={t('tutorial.firstVisit.aria')}>
    <div class="fv-copy">
      <span class="fv-title">{t('tutorial.firstVisit.title')}</span>
      <span class="fv-sub">{t('tutorial.firstVisit.subtitle')}</span>
    </div>

    <div class="fv-toggles">
      <label class="fv-check">
        <input type="checkbox" bind:checked={wantTour} />
        <span>{t('tutorial.firstVisit.tourOption')}</span>
      </label>
      <label class="fv-check">
        <input type="checkbox" bind:checked={wantRules} />
        <span>{t('tutorial.firstVisit.rulesOption')}</span>
      </label>
    </div>

    <div class="fv-actions">
      {#if onApplyBeginnerPreset}
        <button
          type="button"
          class="fv-preset-btn"
          disabled={!canApplyBeginnerPreset}
          onclick={() => {
            onApplyBeginnerPreset()
          }}
        >
          {t('tutorial.firstVisit.beginnerPreset')}
        </button>
      {/if}
      <button
        type="button"
        class="primary fv-start-btn"
        onclick={() => {
          store.acceptFirstVisit({
            interfaceTour: wantTour,
            rulesGuide: wantRules,
            startScope: wantTour ? 'frontdoor' : undefined,
          })
        }}
      >
        {t('tutorial.firstVisit.start')}
      </button>
      <button
        type="button"
        class="ghost fv-dismiss-btn"
        aria-label={t('tutorial.firstVisit.dismissAria')}
        title={t('tutorial.firstVisit.dismissAria')}
        onclick={() => store.dismissFirstVisit()}
      >
        ×
      </button>
    </div>
  </aside>
{/if}

<style>
  .first-visit-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 14px;
    padding: 8px 12px;
    background: rgba(33, 30, 32, 0.92);
    border: 1px solid var(--accent-border);
    border-radius: 4px;
  }

  .fv-copy {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 4px 8px;
  }

  .fv-title {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-primary);
  }

  .fv-sub {
    font-size: 11.5px;
    color: var(--ink-secondary);
  }

  .fv-toggles {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .fv-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    color: var(--ink-primary);
    cursor: pointer;
    user-select: none;
  }

  .fv-check input {
    margin: 0;
    accent-color: var(--accent-bg);
  }

  .fv-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .fv-preset-btn,
  .fv-start-btn {
    padding: 4px 9px;
    font-size: 11.5px;
    font-weight: 600;
  }

  .fv-dismiss-btn {
    padding: 2px 7px;
    font-size: 14px;
    line-height: 1.1;
    color: var(--ink-muted);
  }

  .fv-dismiss-btn:hover {
    color: var(--ink-primary);
  }
</style>
