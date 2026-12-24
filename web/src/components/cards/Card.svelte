<script lang="ts">
  import {
    cardDisplayName,
    formatClanId,
    gainedSectBadge,
    getCard,
    getLocalizedCard,
    resolveEffectiveDisciplines,
    type CardDiscipline,
    type KrcgCard,
  } from '@krcg/vtes-card/core'
  import { CardFace, SvgIcon } from '@krcg/vtes-card/svelte'
  import type { DisciplineLevel, Marker, MinionKind, Mode, Sect, Title, Trait } from '@krcg/zvtes-client'
  import { CARD_ASSETS } from '../../lib/config'
  import type { CardRim } from '../../lib/game/interaction'
  import { seatLetter } from '../../lib/game/seating'
  import {
    formatCardType,
    formatDiscipline,
    formatMarkerKind,
    formatSect,
    formatTitle,
    formatTrait,
    getLocale,
    t,
  } from '../../lib/i18n'

  interface Props {
    cardId?: number | null
    card?: KrcgCard | null
    lang?: string
    width?: number
    faceDown?: boolean
    cryptBack?: boolean
    rim?: CardRim
    blood?: number | null
    capacity?: number | null
    strength?: number | null
    bleed?: number | null
    mode?: Mode | null
    counters?: number | null
    vandal?: number | null
    contested?: boolean
    minionKind?: MinionKind | null
    createdClan?: string | null
    sect?: Sect | null
    title?: Title | null
    traits?: Trait[]
    disciplines?: DisciplineLevel[] | null
    markers?: Marker[]
    nth?: number | null
    numbered?: number | null
    loupe?: boolean
    dimmed?: boolean
    onclick?: (ev: MouseEvent) => void
    onmouseenter?: () => void
    onmouseleave?: () => void
    oncontextmenu?: (ev: MouseEvent) => void
    draggable?: boolean
    ondragstart?: (ev: DragEvent) => void
    ondragover?: (ev: DragEvent) => void
    ondrop?: (ev: DragEvent) => void
  }

  let {
    cardId = null,
    card: cardProp = null,
    lang,
    width = 100,
    faceDown = false,
    cryptBack = false,
    rim = 'none',
    blood = null,
    capacity = null,
    strength = null,
    bleed = null,
    mode = null,
    counters = null,
    vandal = null,
    contested = false,
    minionKind = null,
    createdClan = null,
    sect = null,
    title = null,
    traits = [],
    disciplines = null,
    markers = [],
    nth = null,
    numbered = null,
    loupe = false,
    dimmed = false,
    onclick,
    onmouseenter,
    onmouseleave,
    oncontextmenu,
    draggable = false,
    ondragstart,
    ondragover,
    ondrop,
  }: Props = $props()

  let resolved = $derived(cardProp ?? getCard(cardId))
  let resolvedLang = $derived(lang ?? getLocale())
  let height = $derived(Math.round((width * 7) / 5))
  let isCrypt = $derived(resolved?.kind === 'Crypt')

  let cryptDisciplines = $derived(
    isCrypt ? resolveEffectiveDisciplines(resolved?.disciplines, disciplines, contested) : null,
  )
  let liveMinionDisciplines = $derived(
    !isCrypt && minionKind != null && disciplines && disciplines.length > 0 && !contested
      ? resolveEffectiveDisciplines(undefined, disciplines, false)
      : [],
  )

  let isCreatedVampire = $derived(minionKind === 'created' && !isCrypt)
  let isToken = $derived(minionKind === 'token' && !resolved)
  let createdSectLabel = $derived(sect ? formatSect(sect) : null)
  let gainedSect = $derived.by(() => {
    if (isCreatedVampire || !sect) return null
    return gainedSectBadge(sect, resolved) ? formatSect(sect) : null
  })

  let gainedTitleBadge = $derived.by(() => {
    if (!title) return null
    const printedTitle = (resolved?.title ?? '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '_')
      .replace(/^_|_$/g, '')
    const textLower = (resolved?.text ?? '').toLowerCase()
    const liveId = title.id.toLowerCase()
    const ofLower = title.of?.toLowerCase() ?? null
    const isPrinted =
      liveId === 'votes'
        ? /\b\d+\s+votes?\b/.test(textLower) || /^\d+_votes?$/.test(printedTitle)
        : liveId === 'camarilla' || liveId === 'independent' || liveId === 'laibon'
          ? ofLower != null &&
            (printedTitle === ofLower.replace(/[^a-z0-9]+/g, '_') ||
              textLower.includes(ofLower))
          : printedTitle === liveId && (ofLower == null || textLower.includes(ofLower))
    if (isPrinted) return null
    return formatTitle(title)
  })

  let ariaLabel = $derived.by(() => {
    if (faceDown) {
      return cryptBack ? t('card.cryptCard') : t('card.libraryCard')
    }
    if (resolved) {
      return getLocalizedCard(resolved, resolvedLang).name
    }
    if (cardId != null) {
      return cardDisplayName(cardId, t('card.vtesCard'), resolvedLang)
    }
    return t('card.vtesCard')
  })

  let gainedTraits = $derived.by(() => {
    const textLower = (resolved?.text ?? '').toLowerCase()
    const printedPath = (resolved?.path ?? '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '_')
      .replace(/^_|_$/g, '')
    return traits.filter((tr) => {
      if (tr.startsWith('path_')) {
        const suffix = tr.replace(/^path_(?:of_)?/, '')
        if (!printedPath) return true
        return printedPath !== suffix && !printedPath.startsWith(`${suffix}_`)
      }
      const phrase = tr.replace(/_/g, ' ').toLowerCase()
      return !textLower.includes(phrase)
    })
  })

  interface TabletopMarkerBadge {
    kind: Marker['kind']
    label: string
    total: number
    tooltip: string
  }

  const MAX_TABLETOP_MARKER_BADGES = 2

  let activeMarkers = $derived(markers.filter((m) => m.kind !== 'effect').slice(0, 3))

  let countedMarkers = $derived.by((): TabletopMarkerBadge[] => {
    if (loupe || faceDown || markers.length === 0) return []
    const groups = new Map<Marker['kind'], { total: number; bySeat: Map<number, number> }>()
    for (const mk of markers) {
      if (mk.kind === 'effect' || mk.n == null || mk.n <= 0) continue
      let g = groups.get(mk.kind)
      if (!g) {
        g = { total: 0, bySeat: new Map() }
        groups.set(mk.kind, g)
      }
      g.total += mk.n
      if (mk.seat != null) {
        g.bySeat.set(mk.seat, (g.bySeat.get(mk.seat) ?? 0) + mk.n)
      }
    }
    const out: TabletopMarkerBadge[] = []
    for (const [kind, g] of groups) {
      const label = formatMarkerKind(kind)
      const tooltip =
        g.bySeat.size > 0
          ? [...g.bySeat.entries()]
              .map(([seat, n]) =>
                t('card.markerSeatTooltip', { label, seat: seatLetter(seat), n }),
              )
              .join(' · ')
          : t('card.markerTooltip', { label, n: g.total })
      out.push({ kind, label, total: g.total, tooltip })
    }
    return out
  })

  let visibleCountedMarkers = $derived(countedMarkers.slice(0, MAX_TABLETOP_MARKER_BADGES))
  let overflowCountedMarkers = $derived(countedMarkers.slice(MAX_TABLETOP_MARKER_BADGES))

  let capacityTooltip = $derived.by(() => {
    const live = capacity ?? resolved?.capacity ?? null
    if (live == null) return null
    if (capacity != null && resolved?.capacity != null && capacity !== resolved.capacity) {
      return t('card.capacityModifiedTooltip', { live: capacity, printed: resolved.capacity })
    }
    return t('card.capacityTooltip', { n: live })
  })

  function formatDiscTooltip(d: CardDiscipline): string {
    const name = formatDiscipline(d.code)
    const level = d.superior ? t('discipline.superior') : t('discipline.inferior')
    if (d.upgraded) return t('discipline.titleUpgraded', { name, level })
    if (d.gained) return t('discipline.titleGained', { name, level })
    return t('discipline.titleWithLevel', { name, level })
  }

  let overrideLabels = $derived({
    strength: t('card.statStrength'),
    bleed: t('card.statBleed'),
  })
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="vtes-card"
  class:rim-usable={rim === 'usable'}
  class:rim-low-impact={rim === 'low-impact'}
  class:rim-block={rim === 'block'}
  class:rim-staged={rim === 'staged'}
  class:rim-candidate={rim === 'candidate'}
  class:rim-target={rim === 'target'}
  class:is-dimmed={dimmed}
  class:is-contested={contested}
  class:is-interactive={Boolean(onclick)}
  style:width={`${width}px`}
  style:height={`${height}px`}
  role={onclick ? 'button' : 'img'}
  tabindex={onclick ? 0 : undefined}
  aria-label={ariaLabel}
  {onclick}
  onkeydown={(e) => {
    // Only Enter activates a focused card; Space is reserved globally for Pass (`docs/web-ui.md` §1).
    if (onclick && e.key === 'Enter') {
      e.preventDefault()
      e.stopPropagation()
      onclick(e as unknown as MouseEvent)
    }
  }}
  {onmouseenter}
  {onmouseleave}
  {oncontextmenu}
  {draggable}
  {ondragstart}
  {ondragover}
  {ondrop}
>
  {#if isToken && !faceDown}
    <div class="token-face">
      <div class="token-title">{t('card.ghoulToken')}</div>
      <div class="token-sub">{formatCardType('Ally')}</div>
    </div>
  {:else}
    <CardFace
      card={resolved ?? null}
      {cardId}
      lang={resolvedLang}
      {width}
      {faceDown}
      {cryptBack}
      detail={loupe ? 'full' : 'auto'}
      assets={CARD_ASSETS}
      capacityOverride={capacity}
      {capacityTooltip}
      disciplinesOverride={cryptDisciplines}
      disciplineTooltip={formatDiscTooltip}
      activeModeLine={loupe ? (mode?.line ?? null) : null}
      strengthOverride={loupe ? strength : null}
      bleedOverride={loupe ? bleed : null}
      {overrideLabels}
    />
  {/if}

  {#if isCreatedVampire}
    <div class="created-chip">
      {#if createdClan || createdSectLabel}
        {#if createdClan}{formatClanId(createdClan)}{/if}{#if createdClan && createdSectLabel} · {/if}{#if createdSectLabel}{createdSectLabel}{/if}
      {:else}
        {t('card.createdVampire')}
      {/if}
    </div>
  {/if}

  {#if liveMinionDisciplines.length > 0}
    <div class="live-minion-discs">
      {#each liveMinionDisciplines as d}
        {@const tip = formatDiscTooltip(d)}
        <div class="live-minion-disc-item" class:disc-sup={d.superior} title={tip}>
          <SvgIcon
            kind="disc"
            code={d.code}
            superior={d.superior}
            backed={true}
            size="100%"
            title={tip}
            assets={CARD_ASSETS}
          />
        </div>
      {/each}
    </div>
  {/if}

  {#if !loupe && gainedSect}
    <div class="live-sect-badge" title={t('card.sectTooltip', { sect: gainedSect })}>{gainedSect}</div>
  {/if}

  {#if blood != null}
    <div
      class="live-blood"
      title={minionKind === 'ally' || minionKind === 'imbued'
        ? t('card.lifeTooltip', { n: blood })
        : t('card.bloodTooltip', { n: blood })}
    >
      {blood}
    </div>
  {/if}

  {#if visibleCountedMarkers.length > 0}
    <div class="live-marker-counters">
      {#each visibleCountedMarkers as mk (mk.kind)}
        <div class="live-marker-badge" data-marker={mk.kind} title={mk.tooltip}>
          <span class="live-marker-label">{mk.label}</span>
          <span class="live-marker-count">{mk.total}</span>
        </div>
      {/each}
      {#if overflowCountedMarkers.length > 0}
        <div
          class="live-marker-badge live-marker-more"
          title={overflowCountedMarkers.map((m) => m.tooltip).join(' · ')}
        >
          +{overflowCountedMarkers.length}
        </div>
      {/if}
    </div>
  {/if}

  {#if counters != null && counters > 0}
    <div class="live-counters" title={t('card.countersTooltip', { n: counters })}>
      {counters}
    </div>
  {/if}

  {#if vandal != null && vandal > 0}
    <div class="live-vandal" title={t('card.vandalTooltip', { n: vandal })}>
      {t('card.vandalBadge', { n: vandal })}
    </div>
  {/if}

  {#if numbered != null && numbered > 1}
    <div class="live-nth">({numbered})</div>
  {:else if nth != null && nth > 1}
    <div class="live-nth">#{nth}</div>
  {/if}

  {#if contested}
    <div class="live-contested">{t('card.contested')}</div>
  {:else if rim === 'target' && !loupe}
    <div class="live-target-tag">{t('card.target')}</div>
  {/if}

  {#if loupe &&
    (gainedSect || gainedTitleBadge || gainedTraits.length > 0 || activeMarkers.length > 0)}
    <div class="loupe-badges">
      {#if gainedSect}
        <span class="badge-pill badge-sect">{gainedSect}</span>
      {/if}
      {#if gainedTitleBadge}
        <span class="badge-pill">{gainedTitleBadge}</span>
      {/if}
      {#each gainedTraits as tr}
        <span class="badge-pill">{formatTrait(tr)}</span>
      {/each}
      {#each activeMarkers as mk}
        <span class="badge-pill badge-marker">
          {formatMarkerKind(mk.kind)}{mk.n != null ? ` ${mk.n}` : ''}
        </span>
      {/each}
    </div>
  {/if}
</div>

<style>
  .vtes-card {
    position: relative;
    border-radius: 5.0% / 3.6%;
    overflow: hidden;
    background: #060507;
    container-type: inline-size;
    flex-shrink: 0;
    transition: transform 150ms ease, box-shadow 120ms ease, opacity 120ms ease;
    box-shadow:
      0 2px 6px rgba(0, 0, 0, 0.62),
      inset 0 0 0 1px rgba(255, 255, 255, 0.08);
  }

  .vtes-card.is-interactive {
    cursor: pointer;
  }

  /* Scoped rim selectors beat `.vtes-card`'s default shadow so card glows never vanish. */
  .vtes-card.rim-usable {
    box-shadow:
      0 0 0 2.5px var(--rim-usable),
      0 0 12px rgba(108, 199, 232, 0.78),
      0 0 22px rgba(108, 199, 232, 0.34);
  }

  .vtes-card.rim-low-impact {
    box-shadow:
      0 0 0 1.5px var(--rim-low-impact),
      0 0 7px rgba(122, 138, 150, 0.34);
  }

  .vtes-card.rim-block {
    box-shadow:
      0 0 0 2.5px var(--rim-block),
      0 0 14px rgba(232, 69, 85, 0.88),
      0 0 24px rgba(232, 69, 85, 0.38);
  }

  .vtes-card.rim-staged {
    box-shadow:
      0 0 0 3px var(--rim-staged),
      0 0 16px rgba(248, 223, 166, 0.9),
      0 0 26px rgba(248, 223, 166, 0.38);
  }

  .vtes-card.rim-candidate {
    box-shadow:
      0 0 0 3px var(--rim-candidate),
      0 0 18px rgba(242, 185, 80, 0.92),
      0 0 28px rgba(242, 185, 80, 0.42);
    animation: candidate-pulse 1.3s ease-in-out infinite;
  }

  .vtes-card.rim-target {
    box-shadow:
      0 0 0 2.5px #f08a4b,
      0 0 14px rgba(240, 138, 75, 0.78),
      0 0 24px rgba(240, 138, 75, 0.32);
  }

  .live-target-tag {
    position: absolute;
    left: 50%;
    top: 10%;
    transform: translateX(-50%);
    z-index: 6;
    padding: max(1px, 2cqw) max(3px, 6cqw);
    border-radius: 999px;
    background: rgba(180, 62, 22, 0.92);
    border: 1px solid rgba(255, 198, 150, 0.85);
    color: #fff6ee;
    font-family: var(--font-body);
    font-size: clamp(7.5px, 9cqw, 11px);
    font-weight: 800;
    letter-spacing: 0.08em;
    pointer-events: none;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.75);
  }

  @keyframes candidate-pulse {
    0%, 100% {
      box-shadow:
        0 0 0 3px var(--rim-candidate),
        0 0 16px rgba(242, 185, 80, 0.88),
        0 0 26px rgba(242, 185, 80, 0.36);
    }
    50% {
      box-shadow:
        0 0 0 3.5px #ffd47a,
        0 0 22px rgba(255, 212, 122, 1),
        0 0 34px rgba(242, 185, 80, 0.52);
    }
  }

  .vtes-card.is-dimmed {
    opacity: 0.48;
  }

  .vtes-card.is-contested {
    filter: saturate(0.45) brightness(0.82);
  }

  .token-face {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: #1a1719;
    border: 1px solid var(--border-strong);
    color: var(--ink-secondary);
    font-size: 11cqw;
    padding: 6%;
    text-align: center;
  }

  .token-title {
    font-family: var(--font-title);
    font-weight: 700;
    color: var(--ink-primary);
  }

  .token-sub {
    font-size: 8.5cqw;
    color: var(--ink-muted);
    margin-top: 4%;
  }

  .live-minion-discs {
    position: absolute;
    left: 2.5%;
    bottom: 22%;
    width: 10.0%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2.4cqw;
    z-index: 6;
    pointer-events: none;
  }

  .live-minion-disc-item {
    width: 96%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    filter: drop-shadow(0 0 2.5px rgba(242, 185, 80, 0.92));
    pointer-events: auto;
  }

  .created-chip {
    position: absolute;
    left: 19%;
    top: 47%;
    z-index: 5;
    background: rgba(16, 14, 15, 0.9);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-size: 6.4cqw;
    font-weight: 700;
    padding: 1.2cqw 3.0cqw;
    border-radius: 3px;
    max-width: 76%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .live-blood {
    position: absolute;
    right: 4%;
    top: 11%;
    z-index: 6;
    min-width: max(20px, 26cqw);
    height: max(20px, 26cqw);
    padding: 0 3px;
    border-radius: 999px;
    background: radial-gradient(
      circle at 35% 30%,
      var(--crimson-bright),
      var(--crimson) 68%,
      #640c14
    );
    border: 1.5px solid #16090a;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
    color: #fff;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: max(12px, 15cqw);
    font-variant-numeric: tabular-nums;
    display: flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
  }

  .live-marker-counters {
    position: absolute;
    right: 4%;
    top: calc(11% + max(20px, 26cqw) + 3px);
    max-width: 78%;
    z-index: 6;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    pointer-events: none;
  }

  .live-marker-badge {
    display: inline-flex;
    align-items: center;
    gap: 2.5px;
    max-width: 100%;
    padding: 1.5px 4px;
    border-radius: 3px;
    background: rgba(20, 16, 14, 0.94);
    border: 1px solid #f2b950;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
    color: #f8dfa6;
    font-family: var(--font-body);
    font-size: clamp(8px, 8.2cqw, 11px);
    font-weight: 700;
    line-height: 1.15;
    pointer-events: auto;
  }

  .live-marker-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .live-marker-count,
  .live-marker-more {
    flex-shrink: 0;
    color: #f2b950;
    font-family: var(--font-number);
    font-weight: 800;
    font-variant-numeric: tabular-nums;
  }

  .live-counters {
    position: absolute;
    right: 4%;
    top: 11%;
    z-index: 6;
    min-width: max(22px, 28cqw);
    height: max(22px, 28cqw);
    padding: 0 4px;
    border-radius: 999px;
    background: rgba(168, 28, 40, 0.96);
    border: 1.5px solid #f6e7e9;
    box-shadow: 0 1px 5px rgba(0, 0, 0, 0.9);
    color: #ffffff;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: max(13px, 17cqw);
    font-variant-numeric: tabular-nums;
    display: flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
  }

  .live-vandal {
    position: absolute;
    right: 4%;
    top: 34%;
    z-index: 6;
    padding: 1cqw 3cqw;
    border-radius: 3px;
    background: rgba(168, 28, 40, 0.92);
    border: 1px solid #f2c9cd;
    color: #fff;
    font-weight: 700;
    font-size: 9.5cqw;
    line-height: 1.1;
  }

  .live-nth {
    position: absolute;
    left: 4%;
    bottom: 4%;
    z-index: 6;
    padding: 0.8cqw 2.4cqw;
    border-radius: 2px;
    background: rgba(10, 9, 10, 0.86);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
    font-weight: 700;
    font-size: 9cqw;
    line-height: 1.1;
  }

  .live-contested {
    position: absolute;
    inset-inline: 6%;
    top: 44%;
    z-index: 7;
    text-align: center;
    background: rgba(168, 28, 40, 0.92);
    color: #fff;
    font-weight: 700;
    font-size: 8.5cqw;
    letter-spacing: 0.08em;
    padding: 2cqw 0;
    border-radius: 2px;
  }

  .live-sect-badge {
    position: absolute;
    left: 17%;
    top: 10.5%;
    max-width: 52%;
    z-index: 6;
    padding: 0.9cqw 2.8cqw;
    border-radius: 2px;
    background: rgba(16, 14, 15, 0.92);
    border: 1px solid var(--accent-border);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.85);
    color: var(--ink-primary);
    font-weight: 700;
    font-size: max(8px, 8.2cqw);
    line-height: 1.15;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    pointer-events: none;
  }

  .loupe-badges {
    position: absolute;
    left: 17%;
    right: 32%;
    top: 10.5%;
    z-index: 7;
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    pointer-events: none;
  }

  .badge-pill {
    font-size: 10px;
    font-weight: 700;
    text-transform: capitalize;
    padding: 1px 5px;
    border-radius: 2px;
    background: rgba(16, 14, 15, 0.9);
    border: 1px solid var(--border-strong);
    color: var(--ink-primary);
  }

  .badge-sect {
    border-color: var(--accent-border);
  }

  .badge-marker {
    border-color: var(--crimson);
    color: #f6cfd3;
  }
</style>
