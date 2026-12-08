<script lang="ts">
  import type { DisciplineLevel, Marker, MinionKind, Sect, Title, Trait } from '@krcg/zvtes-client'
  import {
    artUrlForCard,
    cardBackUrl,
    costBadgeUrl,
    formatClanId,
    frameHasBakedClanCrest,
    frameUrlForCard,
  } from '../../lib/cards/assets'
  import {
    computeTextMetrics,
    formatSectLabel,
    gainedSectBadge,
    parseCardText,
  } from '../../lib/cards/cardText'
  import {
    getCard,
    resolveEffectiveDisciplines,
    type KrcgCard,
  } from '../../lib/cards/catalog'
  import type { CardRim } from '../../lib/game/interaction'
  import SvgIcon from './SvgIcon.svelte'

  interface Props {
    cardId?: number | null
    card?: KrcgCard | null
    width?: number
    faceDown?: boolean
    cryptBack?: boolean
    rim?: CardRim
    blood?: number | null
    capacity?: number | null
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
    width = 100,
    faceDown = false,
    cryptBack = false,
    rim = 'none',
    blood = null,
    capacity = null,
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
  let height = $derived(Math.round((width * 7) / 5))
  let isMiniature = $derived(!loupe && width < 175)
  let isCrypt = $derived(resolved?.kind === 'Crypt')

  let frameUrl = $derived(resolved ? frameUrlForCard(resolved) : '')
  let art = $derived(resolved ? artUrlForCard(resolved) : null)
  let showOverlayClanCrest = $derived(
    Boolean(resolved && isCrypt && resolved.clan && !frameHasBakedClanCrest(resolved)),
  )

  let cryptDisciplines = $derived(
    isCrypt ? resolveEffectiveDisciplines(resolved?.disciplines, disciplines, contested) : [],
  )
  let liveMinionDisciplines = $derived(
    !isCrypt && minionKind != null && disciplines && disciplines.length > 0 && !contested
      ? resolveEffectiveDisciplines(undefined, disciplines, false)
      : [],
  )
  let libraryReqDisciplines = $derived.by(() => {
    if (!resolved || isCrypt) return []
    const req = resolved.discipline_requirement?.disciplines ?? []
    return req.map((raw) => ({
      code: raw.toLowerCase(),
      superior: raw === raw.toUpperCase() && raw !== raw.toLowerCase(),
    }))
  })

  interface LibraryTypeGroup {
    icons: string[]
    lines: string[]
    sub?: string
  }

  let isMasterOnly = $derived(
    Boolean(resolved && !isCrypt && resolved.types.length === 1 && resolved.types[0] === 'Master'),
  )

  let libraryTypeGroups = $derived.by((): LibraryTypeGroup[] => {
    if (!resolved || isCrypt) return []
    const groups: LibraryTypeGroup[] = []
    for (const t of resolved.types) {
      if (t === 'Master') {
        groups.push({ icons: [], lines: ['MASTER'] })
      } else if (t === 'Political Action') {
        groups.push({
          icons: ['Action', 'Political Action'],
          lines: ['POLITICAL', 'ACTION'],
          sub: '1 Vote',
        })
      } else if (t === 'Power') {
        groups.push({ icons: ['Action', 'Power'], lines: ['POWER', 'ACTION'] })
      } else if (t === 'Action Modifier') {
        groups.push({ icons: ['Action Modifier'], lines: ['ACTION', 'MODIFIER'] })
      } else {
        groups.push({ icons: [t], lines: [t.toUpperCase()] })
      }
    }
    return groups
  })

  let paragraphs = $derived(
    resolved ? parseCardText(resolved.text, resolved.kind) : [],
  )
  let metrics = $derived(
    resolved
      ? computeTextMetrics(resolved.text, resolved.kind)
      : { fontScale: 1, padXPct: 4.8, padYPct: 4.2, dense: false },
  )

  let displayCapacity = $derived(capacity ?? resolved?.capacity ?? null)
  let isCreatedVampire = $derived(minionKind === 'created' && !isCrypt)
  let isToken = $derived(minionKind === 'token' && !resolved)
  let createdSectLabel = $derived(formatSectLabel(sect))
  let gainedSect = $derived(isCreatedVampire ? null : gainedSectBadge(sect, resolved))

  let groupLabel = $derived.by(() => {
    const g = resolved?.group
    if (!g) return ''
    if (g.toLowerCase() === 'any') return 'ANY'
    return g.replace(/^G/i, '')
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
        ? /\b\d+\s+votes?\b/.test(textLower) ||
          /^\d+_votes?$/.test(printedTitle)
        : liveId === 'camarilla' ||
            liveId === 'independent' ||
            liveId === 'laibon'
          ? ofLower != null &&
            (printedTitle === ofLower.replace(/[^a-z0-9]+/g, '_') ||
              textLower.includes(ofLower))
          : printedTitle === liveId &&
            (ofLower == null || textLower.includes(ofLower))
    if (isPrinted) return null
    if (title.of) return `${title.id.replace(/_/g, ' ')} (${title.of})`
    return title.id.replace(/_/g, ' ')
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

  let activeMarkers = $derived(
    markers.filter((m) => m.kind !== 'effect').slice(0, 3),
  )

  let titleEl = $state<HTMLDivElement | null>(null)
  let titleTextEl = $state<HTMLSpanElement | null>(null)
  let advTagEl = $state<HTMLSpanElement | null>(null)
  let fittedTitleCqw = $state<number | null>(null)

  let cryptTextboxEl = $state<HTMLDivElement | null>(null)
  let libTextboxEl = $state<HTMLDivElement | null>(null)
  let fittedCryptCqw = $state<number | null>(null)
  let fittedLibCqw = $state<number | null>(null)

  $effect(() => {
    const el = titleEl
    const textEl = titleTextEl
    const advEl = advTagEl
    const name = resolved?.printed_name ?? ''
    const w = width
    const mini = isMiniature
    if (!el || !textEl || !name || w <= 0) {
      fittedTitleCqw = null
      return
    }
    let cancelled = false
    const fit = () => {
      if (cancelled || !el || !textEl || el.clientWidth <= 0) return
      const maxCqw = mini ? 8.6 : 7.8
      const minCqw = mini ? 4.6 : 4.2
      const gapPx = advEl ? parseFloat(getComputedStyle(el).columnGap) || 0 : 0
      // Measure against container space, not shrink-wrapped textEl.clientWidth.
      const avail = el.clientWidth - (advEl ? advEl.offsetWidth + gapPx : 0)
      if (avail <= 0) return
      el.style.fontSize = `${maxCqw}cqw`
      if (textEl.scrollWidth <= avail) {
        fittedTitleCqw = maxCqw
        return
      }
      let lo = minCqw
      let hi = maxCqw
      for (let i = 0; i < 8; i++) {
        const mid = (lo + hi) / 2
        el.style.fontSize = `${mid.toFixed(3)}cqw`
        if (textEl.scrollWidth <= avail) {
          lo = mid
        } else {
          hi = mid
        }
      }
      const best = Math.floor(Math.max(minCqw, lo - 0.08) * 100) / 100
      el.style.fontSize = `${best}cqw`
      fittedTitleCqw = best
    }
    fit()
    if (typeof document !== 'undefined' && document.fonts?.ready) {
      void document.fonts.ready.then(fit)
    }
    return () => {
      cancelled = true
    }
  })

  $effect(() => {
    const el = isCrypt ? cryptTextboxEl : libTextboxEl
    const cardKey = resolved?.id ?? null
    const w = width
    if (!el || isMiniature || !cardKey || w < 150) {
      fittedCryptCqw = null
      fittedLibCqw = null
      return
    }
    let cancelled = false
    const fit = () => {
      if (cancelled || !el || el.clientHeight <= 0) return
      const minCqw = isCrypt ? 2.4 : 2.8
      let lo = minCqw
      let hi = 5.6
      // Flex justify-content: center hides top overflow from scrollHeight; measure top-aligned.
      const prevJustify = el.style.justifyContent
      if (!isCrypt) el.style.justifyContent = 'flex-start'
      for (let i = 0; i < 9; i++) {
        const mid = (lo + hi) / 2
        el.style.fontSize = `${mid.toFixed(3)}cqw`
        if (el.scrollHeight <= el.clientHeight && el.scrollWidth <= el.clientWidth) {
          lo = mid
        } else {
          hi = mid
        }
      }
      if (!isCrypt) el.style.justifyContent = prevJustify
      // Step down slightly so subpixel rounding never clips the last descender.
      const best = Math.floor(Math.max(minCqw, lo - 0.14) * 100) / 100
      el.style.fontSize = `${best}cqw`
      if (isCrypt) fittedCryptCqw = best
      else fittedLibCqw = best
    }
    fit()
    if (typeof document !== 'undefined' && document.fonts?.ready) {
      void document.fonts.ready.then(fit)
    }
    // Re-fit when async inline KRCG SVGs swap into the rules text and change line wrapping.
    const mo =
      typeof MutationObserver !== 'undefined'
        ? new MutationObserver(() => {
            fit()
          })
        : null
    mo?.observe(el, { childList: true, subtree: true })
    return () => {
      cancelled = true
      mo?.disconnect()
    }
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
  class:is-miniature={isMiniature}
  class:is-loupe={loupe}
  class:is-dimmed={dimmed}
  class:is-contested={contested}
  class:is-interactive={Boolean(onclick)}
  style:width={`${width}px`}
  style:height={`${height}px`}
  role={onclick ? 'button' : 'img'}
  tabindex={onclick ? 0 : undefined}
  aria-label={faceDown ? (cryptBack ? 'Crypt card' : 'Library card') : (resolved?.printed_name ?? 'VTES Card')}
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
  {#if faceDown}
    <img
      src={cardBackUrl(cryptBack)}
      alt={cryptBack ? 'Crypt card back' : 'Library card back'}
      class="card-back-img"
      draggable="false"
      decoding="async"
    />
  {:else if isToken}
    <div class="token-face">
      <div class="token-title">Ghoul Token</div>
      <div class="token-sub">Ally</div>
    </div>
  {:else if resolved}
    <div class="card-face-frame">
    <div class="layer-art" class:art-crypt={isCrypt} class:art-library={!isCrypt}>
      {#if art?.url}
        <img
          src={art.url}
          alt=""
          class="art-img"
          class:art-precrop={art.preCropped}
          class:art-scan-crypt={!art.preCropped && isCrypt}
          class:art-scan-lib={!art.preCropped && !isCrypt}
          loading="lazy"
          decoding="async"
        />
      {/if}
    </div>

    <img
      src={frameUrl}
      alt=""
      class="layer-frame"
      draggable="false"
      decoding="async"
    />

    <div class="layer-overlay">
      <div
        class="card-title"
        bind:this={titleEl}
        style:font-size={fittedTitleCqw != null ? `${fittedTitleCqw}cqw` : undefined}
      >
        <span class="title-text" bind:this={titleTextEl}>{resolved.printed_name}</span>
        {#if resolved.advanced}
          <span class="adv-tag" bind:this={advTagEl}>ADV</span>
        {/if}
      </div>

      {#if isCrypt}
        {#if showOverlayClanCrest && resolved.clan}
          <div class="crypt-clan">
            <SvgIcon kind="clan" code={resolved.clan} halo={true} size="100%" title={resolved.clan} />
          </div>
        {/if}

        {#if resolved.path}
          <div class="crypt-path">
            <SvgIcon
              kind="path"
              code={resolved.path}
              halo={true}
              size="100%"
              title={`Path of ${resolved.path}`}
            />
          </div>
        {/if}

        {#if groupLabel}
          <div class="crypt-group" title={`Group ${groupLabel}`}>{groupLabel}</div>
        {/if}

        {#if cryptDisciplines.length > 0}
          <div
            class="crypt-discs"
            class:has-path={Boolean(resolved.path)}
            class:discs-compact={cryptDisciplines.length >= 6}
          >
            {#each cryptDisciplines as d}
              <div class="disc-item" class:disc-sup={d.superior} class:disc-gained={d.gained}>
                <SvgIcon
                  kind="disc"
                  code={d.code}
                  superior={d.superior}
                  backed={true}
                  size="100%"
                  title={d.superior ? d.code.toUpperCase() : d.code}
                />
              </div>
            {/each}
          </div>
        {/if}

        <div
          class="crypt-textbox"
          bind:this={cryptTextboxEl}
          style:--font-scale={metrics.fontScale}
          style:--pad-x={`${metrics.padXPct}%`}
          style:--pad-y={`${metrics.padYPct}%`}
          style:font-size={fittedCryptCqw != null ? `${fittedCryptCqw}cqw` : undefined}
        >
          <div class="cap-float-spacer"></div>
          <div class="cap-float-clearance"></div>
          {#each paragraphs as para}
            <p class="rules-para crypt-para">
              {#each para.tokens as tok}
                {#if tok.kind === 'directed'}
                  <SvgIcon kind="directed" size="1.06em" />
                {:else if tok.kind === 'disc'}
                  <SvgIcon kind="disc" code={tok.code} superior={tok.superior} size="1.06em" />
                {:else if tok.kind === 'type'}
                  <SvgIcon kind="type" code={tok.code} size="1.06em" />
                {:else if tok.kind === 'conviction'}
                  <SvgIcon kind="conviction" count={tok.count} size="1.15em" />
                {:else if tok.kind === 'icon'}
                  <SvgIcon kind={tok.icon} size={tok.icon === 'flight' ? '1.32em' : '1.05em'} />
                {:else if tok.kind === 'bold'}
                  <strong>{tok.text}</strong>
                {:else if tok.kind === 'italic'}
                  <em>{tok.text}</em>
                {:else}
                  {tok.text}
                {/if}
              {/each}
            </p>
          {/each}
        </div>

        {#if displayCapacity != null}
          <div class="capacity-num-slot" title={`Capacity ${displayCapacity}`}>
            <span class="capacity-num">{displayCapacity}</span>
          </div>
        {/if}
      {:else}
        <div class="lib-type-col" class:is-master-only={isMasterOnly}>
          {#each libraryTypeGroups as grp}
            <div class="lib-type-group">
              {#each grp.icons as cardType}
                <div class="lib-icon-item" class:is-event-icon={cardType === 'Event'}>
                  <SvgIcon kind="type" code={cardType} backed={true} size="100%" title={cardType} />
                </div>
              {/each}
              {#if !isMiniature}
                <div
                  class="lib-type-text"
                  class:type-label-long={grp.lines.some((l) => l.length >= 9)}
                >
                  {#each grp.lines as line}
                    <span>{line}</span>
                  {/each}
                  {#if grp.sub}
                    <span class="vote-sub">{grp.sub}</span>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>

        {#if libraryReqDisciplines.length > 0 ||
          (resolved.clan_requirement?.length ?? 0) > 0 ||
          (resolved.path_requirement?.length ?? 0) > 0 ||
          resolved.burn_option}
          <div class="lib-mid-col">
            {#if resolved.clan_requirement && resolved.clan_requirement.length > 0}
              {#each resolved.clan_requirement.slice(0, 2) as reqClan}
                <div class="lib-icon-item">
                  <SvgIcon kind="clan" code={reqClan} halo={true} size="100%" title={reqClan} />
                </div>
              {/each}
            {/if}

            {#if resolved.path_requirement &&
              resolved.path_requirement.length > 0}
              {#each resolved.path_requirement.slice(0, 2) as reqPath}
                <div class="lib-icon-item">
                  <SvgIcon
                    kind="path"
                    code={reqPath}
                    halo={true}
                    size="100%"
                    title={`Path of ${reqPath}`}
                  />
                </div>
              {/each}
            {/if}

            {#each libraryReqDisciplines as d}
              <div class="lib-icon-item">
                <SvgIcon
                  kind="disc"
                  code={d.code}
                  superior={d.superior}
                  backed={true}
                  size="100%"
                  title={d.code}
                />
              </div>
            {/each}

            {#if resolved.burn_option}
              <div class="lib-icon-item">
                <SvgIcon kind="burn" size="100%" title="Burn option" />
              </div>
            {/if}
          </div>
        {/if}

        {#if resolved.cost && (resolved.cost.type === 'Blood' || resolved.cost.type === 'Pool')}
          <div
            class="lib-cost"
            class:cost-blood={resolved.cost.type === 'Blood'}
            class:cost-pool={resolved.cost.type === 'Pool'}
            title={`${resolved.cost.value} ${resolved.cost.type}`}
          >
            <img
              src={costBadgeUrl(resolved.cost.type)}
              alt=""
              class="cost-bg"
              draggable="false"
            />
            <span class="cost-num">{resolved.cost.value}</span>
          </div>
        {:else if resolved.cost && resolved.cost.type === 'Conviction'}
          <div class="lib-cost cost-conviction" title={`${resolved.cost.value} Conviction`}>
            <span class="cost-num">{resolved.cost.value}</span>
          </div>
        {/if}

        <div
          class="lib-textbox"
          bind:this={libTextboxEl}
          style:--font-scale={metrics.fontScale}
          style:--pad-x={`${metrics.padXPct}%`}
          style:--pad-y={`${metrics.padYPct}%`}
          style:font-size={fittedLibCqw != null ? `${fittedLibCqw}cqw` : undefined}
        >
          {#each paragraphs as para}
            <p
              class="rules-para lib-para"
              class:para-req={para.style === 'requirement'}
              class:para-inf={para.style === 'inferior'}
              class:para-sup={para.style === 'superior'}
            >
              {#each para.tokens as tok}
                {#if tok.kind === 'directed'}
                  <SvgIcon kind="directed" size="1.08em" />
                {:else if tok.kind === 'disc'}
                  <SvgIcon kind="disc" code={tok.code} superior={tok.superior} size="1.08em" />
                {:else if tok.kind === 'type'}
                  <SvgIcon kind="type" code={tok.code} size="1.08em" />
                {:else if tok.kind === 'conviction'}
                  <SvgIcon kind="conviction" count={tok.count} size="1.18em" />
                {:else if tok.kind === 'icon'}
                  <SvgIcon kind={tok.icon} size={tok.icon === 'flight' ? '1.32em' : '1.06em'} />
                {:else if tok.kind === 'bold'}
                  <strong>{tok.text}</strong>
                {:else if tok.kind === 'italic'}
                  <em>{tok.text}</em>
                {:else}
                  {tok.text}
                {/if}
              {/each}
            </p>
          {/each}
        </div>
      {/if}

      {#if !isMiniature}
        <div class="card-footer">
          <span class="footer-illus">
            {#if resolved.artists && resolved.artists.length > 0}Illus. {resolved.artists[resolved.artists.length - 1]}{/if}
          </span>
          <span class="footer-copy">© 2025 Paradox Interactive AB</span>
        </div>
      {/if}
    </div>
    </div>
  {:else}
    <div class="card-loading">
      <span>#{cardId ?? '?'}</span>
    </div>
  {/if}

  {#if isCreatedVampire}
    <div class="created-chip">
      {#if createdClan || createdSectLabel}
        {#if createdClan}{formatClanId(createdClan)}{/if}{#if createdClan && createdSectLabel} · {/if}{#if createdSectLabel}{createdSectLabel}{/if}
      {:else}
        Created Vampire
      {/if}
    </div>
  {/if}

  {#if liveMinionDisciplines.length > 0}
    <div class="live-minion-discs">
      {#each liveMinionDisciplines as d}
        <div class="live-minion-disc-item" class:disc-sup={d.superior}>
          <SvgIcon
            kind="disc"
            code={d.code}
            superior={d.superior}
            backed={true}
            size="100%"
            title={d.superior ? d.code.toUpperCase() : d.code}
          />
        </div>
      {/each}
    </div>
  {/if}

  {#if !loupe && gainedSect}
    <div class="live-sect-badge" title={`Sect: ${gainedSect}`}>{gainedSect}</div>
  {/if}

  {#if blood != null}
    <div class="live-blood" title={minionKind === 'ally' || minionKind === 'imbued' ? `Life: ${blood}` : `Blood: ${blood}`}>
      {blood}
    </div>
  {/if}

  {#if counters != null && counters > 0}
    <div class="live-counters" title={`Counters: ${counters}`}>
      {counters}
    </div>
  {/if}

  {#if vandal != null && vandal > 0}
    <div class="live-vandal" title={`Vandal counters: ${vandal}`}>V{vandal}</div>
  {/if}

  {#if numbered != null && numbered > 1}
    <div class="live-nth">({numbered})</div>
  {:else if nth != null && nth > 1}
    <div class="live-nth">#{nth}</div>
  {/if}

  {#if contested}
    <div class="live-contested">CONTESTED</div>
  {:else if rim === 'target' && !loupe}
    <div class="live-target-tag">TARGET</div>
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
        <span class="badge-pill">{tr.replace(/_/g, ' ')}</span>
      {/each}
      {#each activeMarkers as mk}
        <span class="badge-pill badge-marker">
          {mk.kind.replace(/_/g, ' ')}{mk.n != null ? ` ${mk.n}` : ''}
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

  /* Authentic VTES black outer card border; keeps all inner % and cqw geometry unchanged. */
  .card-face-frame {
    position: absolute;
    inset: 2.3% 3.2%;
    border-radius: 2.4% / 1.7%;
    overflow: hidden;
    background: #0b0a0c;
    container-type: inline-size;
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

  .card-back-img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }

  .token-face,
  .card-loading {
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

  .layer-art {
    position: absolute;
    overflow: hidden;
    background: #141214;
    z-index: 1;
  }

  .layer-art.art-crypt {
    left: 18.4%;
    top: 8.5%;
    width: 77.8%;
    height: 70.8%;
  }

  .layer-art.art-library {
    left: 17.6%;
    top: 8.3%;
    width: 79.8%;
    height: 49.2%;
  }

  .art-img {
    display: block;
    position: absolute;
    pointer-events: none;
  }

  .art-img.art-precrop {
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  /* Exact geometric alignment for uncropped 358x500 static.krcg.org/card/*.jpg scans */
  .art-img.art-scan-crypt {
    width: 138.76%;
    height: 154.32%;
    left: -28.29%;
    top: -17.59%;
    max-width: none;
  }

  .art-img.art-scan-lib {
    width: 138.76%;
    height: 223.21%;
    left: -28.68%;
    top: -25.45%;
    max-width: none;
  }

  .layer-frame {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: fill;
    z-index: 2;
    pointer-events: none;
  }

  .layer-overlay {
    position: absolute;
    inset: 0;
    z-index: 3;
    pointer-events: none;
  }

  .card-title {
    position: absolute;
    left: 2.8%;
    right: 1.8%;
    top: 1.0%;
    height: 7.2%;
    display: flex;
    align-items: center;
    gap: 1.6cqw;
    font-family: var(--font-title);
    font-weight: 700;
    font-size: 7.8cqw;
    line-height: 1.12;
    color: #faf7f2;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.98),
      0 0 3px rgba(0, 0, 0, 0.92);
    white-space: nowrap;
    overflow: hidden;
  }

  .vtes-card.is-miniature .card-title {
    font-size: 8.6cqw;
  }

  .title-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .adv-tag {
    font-family: var(--font-body);
    font-size: 4.2cqw;
    font-weight: 700;
    padding: 0.4cqw 1.4cqw;
    border-radius: 2px;
    background: rgba(168, 28, 40, 0.9);
    color: #fff;
    flex-shrink: 0;
  }

  /* Left marble column spans 0..15% (midpoint 7.5%); center all left icons on 7.5%. */
  .crypt-clan {
    position: absolute;
    left: 2.0%;
    top: 10.6%;
    width: 11.0%;
    aspect-ratio: 1;
  }

  .crypt-path {
    position: absolute;
    left: 0.7%;
    top: 23.8%;
    width: 13.6%;
    aspect-ratio: 1;
  }

  .crypt-group {
    position: absolute;
    left: 18.6%;
    top: 75.4%;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 5.0cqw;
    line-height: 1;
    color: #f6f2ea;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 2px rgba(0, 0, 0, 0.9);
  }

  .crypt-discs {
    position: absolute;
    left: 2.5%;
    top: 22%;
    bottom: 9.2%;
    width: 10.0%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 2.8cqw;
  }

  .crypt-discs.has-path {
    top: 35.5%;
  }

  .crypt-discs.discs-compact {
    gap: 2.0cqw;
  }

  .disc-item {
    width: 96%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .disc-item.disc-sup {
    width: 96%;
    margin: 0.45cqw 0;
  }

  .disc-item.disc-gained {
    filter: drop-shadow(0 0 2.5px rgba(242, 185, 80, 0.92));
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
  }

  .crypt-textbox {
    position: absolute;
    left: 18.6%;
    right: 4.5%;
    top: 80.8%;
    bottom: 3.6%;
    padding: var(--pad-y) var(--pad-x);
    color: #050405;
    font-family: var(--font-body);
    font-size: calc(4.75cqw * var(--font-scale));
    font-weight: 500;
    line-height: 1.12;
    text-align: left;
    overflow: hidden;
    -webkit-font-smoothing: auto;
  }

  /* Bottom-line-only right float clearance around Capacity orb (11.5% wide × 28% tall). */
  .cap-float-spacer {
    float: right;
    width: 0;
    height: 68%;
  }

  .cap-float-clearance {
    float: right;
    clear: right;
    width: 11.5%;
    height: 28%;
  }

  /* Fits numeral directly inside the frame's baked glossy red/green orb (center ~93.1%, 93.7%). */
  .capacity-num-slot {
    position: absolute;
    left: 86.8%;
    top: 90.0%;
    width: 12.6%;
    height: 7.4%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .capacity-num {
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 6.5cqw;
    letter-spacing: -0.04em;
    line-height: 1;
    color: #ffffff;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 2px rgba(0, 0, 0, 0.85);
    font-variant-numeric: tabular-nums;
  }

  .lib-type-col {
    position: absolute;
    left: 1.6%;
    top: 12.6%;
    width: 11.2%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2.2cqw;
  }

  .lib-type-col.is-master-only {
    top: 15.8%;
  }

  .lib-type-group {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1.2cqw;
  }

  .lib-mid-col {
    position: absolute;
    left: 1.6%;
    top: 50%;
    transform: translateY(-50%);
    width: 11.2%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2.0cqw;
  }

  .lib-icon-item {
    width: 96%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .lib-icon-item.is-event-icon {
    width: 100%;
    height: 15.8cqw;
    aspect-ratio: auto;
  }

  .lib-type-text {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    font-family: var(--font-body);
    font-weight: 700;
    font-size: 2.35cqw;
    line-height: 1.15;
    letter-spacing: 0.01em;
    color: #f0ebe3;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.98),
      0 0 2px rgba(0, 0, 0, 0.95);
    margin-top: 0.6cqw;
    max-width: 100%;
  }

  .lib-type-text.type-label-long {
    font-size: 1.8cqw;
    letter-spacing: -0.02em;
  }

  .vote-sub {
    font-size: 2.8cqw;
    font-weight: 700;
    margin-top: 1.4cqw;
    color: #ffffff;
  }

  .lib-cost {
    position: absolute;
    left: 1.6%;
    bottom: 4.2%;
    width: 11.2%;
    aspect-ratio: 0.56;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .cost-bg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .cost-num {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    z-index: 1;
    font-family: var(--font-number);
    font-weight: 900;
    font-size: 6.2cqw;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: #ffffff;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 2px rgba(0, 0, 0, 0.9);
  }

  /* Blood drop belly centers at y=68%; pool lower diamond below skull centers at y=71.5%. */
  .lib-cost.cost-blood .cost-num {
    top: 68%;
    font-size: 7.2cqw;
    font-weight: 800;
  }

  .lib-cost.cost-pool {
    left: 0.7%;
    bottom: 3.4%;
    width: 13.4%;
    aspect-ratio: 0.51;
  }

  .lib-cost.cost-pool .cost-num {
    top: 71.5%;
    font-size: 5.4cqw;
    font-weight: 800;
    color: #0b0a0c;
    text-shadow: none;
  }

  .lib-cost.cost-conviction {
    aspect-ratio: 1;
    border-radius: 50%;
    background: radial-gradient(circle, #d6b669 0%, #806328 100%);
    border: 1px solid #121011;
  }

  .lib-textbox {
    position: absolute;
    left: 18.6%;
    right: 4.4%;
    top: 63.2%;
    bottom: 4.0%;
    padding: var(--pad-y) var(--pad-x);
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    color: #050405;
    font-family: var(--font-body);
    font-size: calc(5.25cqw * var(--font-scale));
    line-height: 1.18;
    overflow: hidden;
    gap: 0.34em;
    -webkit-font-smoothing: auto;
  }

  .rules-para {
    margin: 0;
    width: 100%;
    font-weight: 500;
    color: #050405;
    text-shadow: 0 0 0.12px rgba(0, 0, 0, 0.3);
  }

  .rules-para.para-req {
    font-weight: 700;
    text-shadow:
      0 0 0.4px rgba(0, 0, 0, 0.72),
      0.22px 0 0 rgba(0, 0, 0, 0.55);
  }

  .rules-para.para-inf {
    font-weight: 500;
  }

  .rules-para.para-sup {
    font-weight: 700;
    text-shadow:
      0 0 0.4px rgba(0, 0, 0, 0.72),
      0.22px 0 0 rgba(0, 0, 0, 0.55);
  }

  .rules-para strong {
    font-weight: 700;
    text-shadow:
      0 0 0.4px rgba(0, 0, 0, 0.72),
      0.22px 0 0 rgba(0, 0, 0, 0.55);
  }

  .rules-para em {
    font-style: italic;
    font-weight: 500;
  }

  .card-footer {
    position: absolute;
    left: 18.5%;
    right: 4.4%;
    bottom: 0.45%;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 4cqw;
    font-size: 2.8cqw;
    line-height: 1;
    font-weight: 600;
    color: rgba(242, 238, 232, 0.85);
    text-shadow: 0 1px 1px #000;
    white-space: nowrap;
  }

  .footer-illus {
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }

  .footer-copy {
    flex-shrink: 0;
    font-size: 2.15cqw;
    text-align: right;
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
    background: radial-gradient(circle at 35% 30%, var(--crimson-bright), var(--crimson) 68%, #640c14);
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
