<script lang="ts">
  import {
    buildSearchDisplay,
    formatDecisionPrompt,
    formatPassOption,
  } from '../../lib/game/interaction'
  import type { GameController } from '../../lib/game/session.svelte'
  import { t, tp } from '../../lib/i18n'
  import Card from '../cards/Card.svelte'
  import { SvgIcon } from '@krcg/vtes-card/svelte'
  import { CARD_ASSETS } from '../../lib/config'

  interface Props {
    controller: GameController
  }

  let { controller }: Props = $props()

  let query = $state('')
  let candidates = $derived(controller.interaction.searchCandidates)
  let display = $derived(buildSearchDisplay(candidates, query))
  let passOpt = $derived(controller.interaction.passOption)
  let viewerSeat = $derived(controller.joined?.seat ?? controller.view?.viewer ?? null)
  let searchTitle = $derived(
    formatDecisionPrompt(
      controller.decision,
      controller.view,
      controller.interaction,
      viewerSeat,
    ) ?? t('search.defaultTitle'),
  )
  let passLabel = $derived.by(() => {
    if (!passOpt) return ''
    const formatted = formatPassOption(passOpt, controller.view, controller.decision).label
    return formatted === t('pass.default') ? t('search.donePass') : formatted
  })
</script>

<div class="search-overlay" role="dialog" aria-label={t('search.dialogAria')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => { if (e.key === 'Escape' && passOpt) controller.submitOption(passOpt) }}>
  <header class="search-header">
    <div class="search-title">
      {searchTitle}
      <span class="search-count">({display.matchingCards})</span>
    </div>
    <div class="search-actions">
      {#if display.showFilter}
        <input
          type="text"
          class="search-filter"
          placeholder={t('search.filterPlaceholder')}
          bind:value={query}
        />
      {/if}
      {#if passOpt}
        <button type="button" class="primary" onclick={() => controller.submitOption(passOpt)}>
          {passLabel}
        </button>
      {/if}
    </div>
  </header>

  <div class="search-grid">
    {#each display.items as item (item.key)}
      {@const playPills = item.modePills && item.modePills.length > 0 ? item.modePills : null}
      <div class="search-card-wrap">
        {#if item.cardId != null}
          {@const cardId = item.cardId}
          <div class="search-card-box">
            <Card
              {cardId}
              width={106}
              rim="candidate"
              onclick={() => {
                if (playPills && item.zone) {
                  if (playPills.length === 1) {
                    controller.onNonHandPlaySelect(cardId, item.zone, playPills[0])
                  } else {
                    controller.hovered = { cardId }
                  }
                } else {
                  controller.submitOption(item.option)
                }
              }}
              onmouseenter={() => {
                controller.hovered = { cardId }
              }}
              onmouseleave={() => {
                controller.hovered = null
              }}
            />
            {#if item.badgeCount != null}
              <span class="search-copy-badge" title={tp('unit.copy', item.badgeCount)}>
                ×{item.badgeCount}
              </span>
            {/if}
          </div>
          {#if playPills && item.zone}
            {@const zone = item.zone}
            <div class="search-mode-pills">
              {#each playPills as pill (pill.key)}
                <button
                  type="button"
                  class="search-mode-pill"
                  class:tone-to-blood={pill.tone === 'to-blood'}
                  class:tone-to-pool={pill.tone === 'to-pool'}
                  onclick={() => controller.onNonHandPlaySelect(cardId, zone, pill)}
                  onmouseenter={() => {
                    controller.hovered = { cardId }
                  }}
                  onmouseleave={() => {
                    controller.hovered = null
                  }}
                >
                  {#if pill.disciplines.length > 0}
                    <span class="search-pill-discs">
                      {#each pill.disciplines as d}
                        <SvgIcon
                          kind="disc"
                          code={d.discipline}
                          superior={d.superior}
                          backed={true}
                          size="13px"
                          assets={CARD_ASSETS}
                        />
                      {/each}
                    </span>
                  {/if}
                  <span>{pill.label}</span>
                </button>
              {/each}
            </div>
          {/if}
        {:else}
          <button
            type="button"
            class="search-text-btn"
            onclick={() => controller.submitOption(item.option)}
          >
            {item.label}
          </button>
        {/if}
        <div class="search-zone-tag">{item.zoneLabel}</div>
      </div>
    {/each}
  </div>
</div>

<style>
  .search-overlay {
    position: absolute;
    left: 50%;
    top: 48%;
    transform: translate(-50%, -50%);
    z-index: 65;
    width: min(760px, 90%);
    max-height: 78%;
    display: flex;
    flex-direction: column;
    background: rgba(23, 21, 22, 0.97);
    border: 1px solid var(--accent-border);
    border-radius: 4px;
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.88);
  }

  .search-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .search-title {
    font-weight: 700;
    color: var(--ink-primary);
  }

  .search-count {
    color: var(--ink-muted);
    font-weight: 500;
    margin-left: 4px;
  }

  .search-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .search-filter {
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 4px 8px;
    width: 180px;
    color: var(--ink-primary);
  }

  .search-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 14px;
    overflow-y: auto;
    justify-content: flex-start;
  }

  .search-card-wrap {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }

  .search-card-box {
    position: relative;
    display: inline-flex;
  }

  .search-copy-badge {
    position: absolute;
    top: -6px;
    right: -6px;
    min-width: 22px;
    height: 20px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--accent-bg);
    border: 1px solid var(--accent-border);
    color: #ffffff;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    line-height: 18px;
    text-align: center;
    pointer-events: none;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.72);
  }

  .search-zone-tag {
    font-size: 10px;
    color: var(--ink-muted);
    text-transform: uppercase;
  }

  .search-mode-pills {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 4px;
    max-width: 132px;
  }

  .search-mode-pill {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 3px 6px;
    font-size: 11px;
    font-weight: 700;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .search-mode-pill:hover {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
  }

  .search-mode-pill.tone-to-blood {
    background: rgba(55, 102, 125, 0.34);
    border-color: var(--accent-border);
    color: #eef6fa;
  }

  .search-mode-pill.tone-to-pool {
    background: rgba(168, 28, 40, 0.28);
    border-color: var(--crimson);
    color: #f8dfe1;
  }

  .search-pill-discs {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }

  .search-text-btn {
    width: 106px;
    height: 148px;
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 8px;
  }
</style>
