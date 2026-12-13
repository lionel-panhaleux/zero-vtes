<script lang="ts">
  import { getLocale, LOCALES, setLocale, t, type LocaleCode } from '../../lib/i18n'

  interface Props {
    compact?: boolean
  }

  let { compact = false }: Props = $props()

  let current = $derived(getLocale())
</script>

<select
  class="locale-select"
  class:is-compact={compact}
  aria-label={t('ui.language')}
  title={t('ui.language')}
  value={current}
  onchange={(e) => {
    setLocale((e.currentTarget as HTMLSelectElement).value as LocaleCode)
  }}
>
  {#each LOCALES as loc (loc.code)}
    <option value={loc.code}>
      {compact ? loc.shortLabel : loc.nativeName}
    </option>
  {/each}
</select>

<style>
  .locale-select {
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    color: var(--ink-secondary);
    font-family: var(--font-body);
    font-size: 12px;
    font-weight: 600;
    padding: 5px 8px;
    cursor: pointer;
    line-height: 1.25;
  }

  .locale-select:hover,
  .locale-select:focus-visible {
    border-color: var(--accent-border);
    color: var(--ink-primary);
  }

  .locale-select.is-compact {
    background: var(--bg-elevated);
    border-color: var(--border-subtle);
    font-size: 10.5px;
    padding: 2px 4px;
    letter-spacing: 0.03em;
  }
</style>
