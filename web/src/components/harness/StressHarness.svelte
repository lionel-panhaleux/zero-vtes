<script lang="ts">
  import { getCard } from '../../lib/cards/catalog'
  import {
    getStressFixture,
    PARITY_GALLERY_CARDS,
    type StressFixtureId,
  } from '../../lib/fixtures/stress'
  import type { GameController } from '../../lib/game/session.svelte'
  import Card from '../cards/Card.svelte'
  import RightColumn from '../rail/RightColumn.svelte'
  import Tabletop from '../tabletop/Tabletop.svelte'

  interface Props {
    initialFixture: StressFixtureId
    controller: GameController
    onExit: () => void
  }

  let { initialFixture, controller, onExit }: Props = $props()

  let activeId = $state<StressFixtureId>('5p-chaos')
  let viewportW = $state(typeof window !== 'undefined' ? window.innerWidth : 1366)
  let viewportH = $state(typeof window !== 'undefined' ? window.innerHeight : 768)

  $effect(() => {
    activeId = initialFixture
  })

  $effect(() => {
    if (typeof window === 'undefined') return
    const onResize = () => {
      viewportW = window.innerWidth
      viewportH = window.innerHeight
    }
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
  })

  $effect(() => {
    if (activeId !== 'card-gallery') {
      const fx = getStressFixture(activeId)
      controller.loadFixture({
        view: fx.view,
        decision: fx.decision,
        log: fx.log,
      })
    }
  })

  function toggleAllLocks(): void {
    const v = controller.view
    if (!v) return
    const cloned = structuredClone($state.snapshot(v))
    for (const s of cloned.seats) {
      for (const m of s.ready) m.locked = !m.locked
    }
    controller.view = cloned
  }

  const TABS: Array<{ id: StressFixtureId; label: string }> = [
    { id: '5p-chaos', label: '5p Chaos (22 Minions)' },
    { id: 'combat', label: 'Combat Duel' },
    { id: 'referendum', label: '5-Way Referendum' },
    { id: 'voltron', label: 'Voltron & Shingles' },
    { id: 'card-gallery', label: '4-Layer Card Parity' },
  ]
</script>

<div class="harness-shell">
  <header class="harness-bar">
    <span class="harness-brand">Stress Harness</span>
    <div class="harness-tabs">
      {#each TABS as t}
        <button
          type="button"
          class="h-tab"
          class:is-active={activeId === t.id}
          onclick={() => { activeId = t.id }}
        >
          {t.label}
        </button>
      {/each}
    </div>
    <div class="harness-meta">
      {#if activeId !== 'card-gallery'}
        <button type="button" class="ghost h-btn" onclick={toggleAllLocks}>
          Toggle 90° Locks
        </button>
      {/if}
      <span class="vp-readout">{viewportW}×{viewportH}</span>
      <button type="button" class="ghost h-btn" onclick={onExit}>Front Door</button>
    </div>
  </header>

  {#if activeId === 'card-gallery'}
    <div class="gallery-scroll">
      <div class="gallery-grid">
        {#each PARITY_GALLERY_CARDS as item (item.id)}
          {@const info = getCard(item.id)}
          <div class="parity-pair">
            <div class="pair-note">{item.note}</div>
            <div class="pair-cards">
              <div class="pair-col">
                <span class="col-cap">4-Layer (244px Loupe)</span>
                <Card
                  cardId={item.id}
                  width={244}
                  loupe={true}
                  minionKind={item.created ? 'created' : null}
                  createdClan={item.created ? 'toreador' : null}
                  createdSect={item.created ? 'Camarilla' : null}
                  blood={item.created ? 1 : null}
                />
              </div>
              <div class="pair-col">
                <span class="col-cap">Miniature (84px)</span>
                <Card
                  cardId={item.id}
                  width={84}
                  minionKind={item.created ? 'created' : null}
                  createdClan={item.created ? 'toreador' : null}
                  createdSect={item.created ? 'Camarilla' : null}
                  blood={item.created ? 1 : null}
                />
              </div>
              {#if info?.url}
                <div class="pair-col">
                  <span class="col-cap">KRCG Scan</span>
                  <img src={info.url} alt={info.printed_name} class="ref-scan" />
                </div>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>
  {:else if controller.view}
    <div class="harness-table">
      <Tabletop view={controller.view} {controller} onReturnFrontDoor={onExit} />
      <RightColumn view={controller.view} {controller} onLeave={onExit} />
    </div>
  {/if}
</div>

<style>
  .harness-shell {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .harness-bar {
    height: 36px;
    padding: 0 10px;
    background: var(--bg-void);
    border-bottom: 1px solid var(--border-strong);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-shrink: 0;
  }

  .harness-brand {
    font-family: var(--font-title);
    font-weight: 700;
    color: var(--silver);
    font-size: 13px;
  }

  .harness-tabs {
    display: flex;
    gap: 4px;
  }

  .h-tab {
    padding: 3px 9px;
    font-size: 11.5px;
    background: transparent;
    border-color: var(--border-subtle);
    color: var(--ink-secondary);
  }

  .h-tab.is-active {
    background: var(--accent-bg);
    border-color: var(--accent-border);
    color: #fff;
    font-weight: 700;
  }

  .harness-meta {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .h-btn {
    padding: 3px 8px;
    font-size: 11px;
  }

  .vp-readout {
    font-family: monospace;
    font-size: 11px;
    color: var(--ink-secondary);
  }

  .harness-table {
    flex: 1;
    min-height: 0;
    display: flex;
    overflow: hidden;
  }

  .gallery-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 18px;
    background: var(--bg-cloth);
  }

  .gallery-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(600px, 1fr));
    gap: 18px;
  }

  .parity-pair {
    background: var(--bg-rail);
    border: 1px solid var(--border-subtle);
    border-radius: 4px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .pair-note {
    font-size: 12px;
    font-weight: 700;
    color: var(--silver);
  }

  .pair-cards {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    flex-wrap: wrap;
  }

  .pair-col {
    display: flex;
    flex-direction: column;
    gap: 4px;
    align-items: center;
  }

  .col-cap {
    font-size: 10.5px;
    color: var(--ink-muted);
  }

  .ref-scan {
    width: 244px;
    height: 342px;
    border-radius: 4.2% / 3%;
    object-fit: cover;
    display: block;
  }
</style>
