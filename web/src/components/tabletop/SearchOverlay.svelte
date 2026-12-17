<script lang="ts">
  import {
    buildSearchDisplay,
    formatDecisionPrompt,
    formatPassOption,
    getSearchStepBadge,
    type SearchDisplayItem,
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
  let viewerSeat = $derived(controller.joined?.seat ?? controller.view?.viewer ?? null)
  let display = $derived(buildSearchDisplay(candidates, query, viewerSeat))
  let passOpt = $derived(controller.interaction.passOption)
  let stepBadge = $derived(getSearchStepBadge(controller.decision))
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

  function zoneBadgeClass(zone: string | null | undefined): string {
    if (zone === 'hand') return 'zone-hand'
    if (zone === 'library') return 'zone-library'
    if (zone === 'ash_heap') return 'zone-ash'
    return 'zone-other'
  }
</script>

{#snippet searchCardItem(item: SearchDisplayItem)}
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
    <div
      class="search-zone-tag"
      class:is-pill={display.multiZone}
      class:zone-hand={display.multiZone && item.zoneKind === 'hand'}
      class:zone-library={display.multiZone && item.zoneKind === 'library'}
      class:zone-ash={display.multiZone && item.zoneKind === 'ash_heap'}
    >
      {display.multiZone ? item.shortZoneLabel : item.zoneLabel}
    </div>
  </div>
{/snippet}

<div class="search-overlay" role="dialog" aria-label={t('search.dialogAria')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => { if (e.key === 'Escape' && passOpt) controller.submitOption(passOpt) }}>
  <header class="search-header">
    <div class="search-title-wrap">
      {#if stepBadge}
        <span
          class="search-step-badge"
          class:step-hand={stepBadge.tone === 'hand'}
          class:step-library={stepBadge.tone === 'library'}
        >
          <span class="search-step-num">{stepBadge.step}</span>
          <span class="search-step-dest">{stepBadge.destination}</span>
        </span>
      {/if}
      <div class="search-title">
        {searchTitle}
        <span class="search-count">({display.matchingCards})</span>
      </div>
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

  {#if display.multiZone}
    <div class="search-groups">
      {#each display.groups as group (group.key)}
        <section class="search-zone-section">
          <div class="search-zone-head">
            <span class="search-zone-pill {zoneBadgeClass(group.zone)}">{group.label}</span>
            <span class="search-zone-count">({group.cardCount})</span>
          </div>
          <div class="search-grid search-grid-grouped">
            {#each group.items as item (item.key)}
              {@render searchCardItem(item)}
            {/each}
          </div>
        </section>
      {/each}
    </div>
  {:else}
    <div class="search-grid">
      {#each display.items as item (item.key)}
        {@render searchCardItem(item)}
      {/each}
    </div>
  {/if}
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

  .search-title-wrap {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .search-step-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    align-self: flex-start;
    padding: 2px 7px;
    border-radius: 3px;
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .search-step-badge.step-hand {
    background: rgba(240, 168, 72, 0.2);
    border: 1px solid rgba(248, 223, 166, 0.72);
    color: var(--rim-staged);
  }

  .search-step-badge.step-library {
    background: rgba(55, 102, 125, 0.36);
    border: 1px solid var(--accent-border);
    color: #e6f5fc;
  }

  .search-step-num {
    opacity: 0.85;
  }

  .search-step-dest {
    font-weight: 800;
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

  .search-groups {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 14px;
    overflow-y: auto;
  }

  .search-zone-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .search-zone-head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--border-subtle);
  }

  .search-zone-pill {
    display: inline-flex;
    align-items: center;
    padding: 2px 7px;
    border-radius: 3px;
    font-size: 10.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .search-zone-pill.zone-hand,
  .search-zone-tag.is-pill.zone-hand {
    background: rgba(240, 168, 72, 0.2);
    border-color: rgba(248, 223, 166, 0.72);
    color: var(--rim-staged);
  }

  .search-zone-pill.zone-library,
  .search-zone-tag.is-pill.zone-library {
    background: rgba(55, 102, 125, 0.36);
    border-color: var(--accent-border);
    color: #e6f5fc;
  }

  .search-zone-pill.zone-ash,
  .search-zone-tag.is-pill.zone-ash {
    background: rgba(168, 28, 40, 0.26);
    border-color: rgba(207, 42, 56, 0.65);
    color: #f8dfe1;
  }

  .search-zone-count {
    font-size: 11px;
    color: var(--ink-muted);
    font-weight: 600;
  }

  .search-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 14px;
    overflow-y: auto;
    justify-content: flex-start;
  }

  .search-grid-grouped {
    padding: 2px 0 0;
    overflow-y: visible;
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

  .search-zone-tag.is-pill {
    padding: 1px 6px;
    border-radius: 3px;
    font-size: 9.5px;
    font-weight: 800;
    letter-spacing: 0.05em;
    border: 1px solid var(--border-strong);
    background: var(--bg-elevated);
    color: var(--ink-secondary);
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
