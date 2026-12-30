<script lang="ts">
  import type { Snippet } from 'svelte'
  import {
    artUrlForCard,
    cardBackUrl,
    costBadgeUrl,
    createCardAssets,
    frameHasBakedClanCrest,
    frameUrlForCard,
    isImbuedCard,
    type CardAssetConfig,
  } from './assets'
  import {
    computeTextMetrics,
    libraryTypeGroupsForCard,
    parseCardText,
  } from './cardText'
  import {
    findCardByName,
    getCachedCatalog,
    getCard,
    getLocalizedCard,
    sortCryptDisciplines,
    type CardCatalog,
    type CardDetail,
    type CardDiscipline,
    type KrcgCard,
  } from './catalog'
  import SvgIcon from './SvgIcon.svelte'

  interface Props {
    card?: KrcgCard | null
    cardId?: number | null
    name?: string | null
    width?: number
    faceDown?: boolean
    cryptBack?: boolean
    detail?: CardDetail
    lang?: string | null
    assets?: Partial<CardAssetConfig> | CardAssetConfig | null
    catalog?: CardCatalog | null
    capacityOverride?: number | null
    capacityTooltip?: string | null
    disciplinesOverride?: readonly CardDiscipline[] | null
    disciplineTooltip?: ((d: CardDiscipline) => string) | null
    activeModeLine?: number | null
    strengthOverride?: number | null
    bleedOverride?: number | null
    overrideLabels?: { strength?: string; bleed?: string } | null
    footer?: boolean | string
    overlay?: Snippet
  }

  let {
    card: cardProp = null,
    cardId = null,
    name = null,
    width = 244,
    faceDown = false,
    cryptBack = false,
    detail = 'auto',
    lang = null,
    assets: assetsProp = null,
    catalog = undefined,
    capacityOverride = null,
    capacityTooltip = null,
    disciplinesOverride = null,
    disciplineTooltip = null,
    activeModeLine = null,
    strengthOverride = null,
    bleedOverride = null,
    overrideLabels = null,
    footer = true,
    overlay,
  }: Props = $props()

  let assets = $derived(createCardAssets(assetsProp))
  let effectiveCatalog = $derived(
    catalog === undefined ? getCachedCatalog() : catalog,
  )
  let resolved = $derived(
    cardProp ??
      (effectiveCatalog
        ? (getCard(cardId, effectiveCatalog) ??
          (name ? findCardByName(name, effectiveCatalog) : undefined))
        : undefined) ??
      null,
  )
  let height = $derived(Math.round((width * 7) / 5))
  let isMiniature = $derived(
    detail === 'miniature' || (detail === 'auto' && width < 175),
  )
  let isCrypt = $derived(resolved?.kind === 'Crypt')
  let isImbued = $derived(resolved ? isImbuedCard(resolved) : false)

  let localized = $derived(
    resolved ? getLocalizedCard(resolved, lang) : { name: '', text: '' },
  )

  let frameUrl = $derived(resolved ? frameUrlForCard(resolved, assets) : '')
  let art = $derived(resolved ? artUrlForCard(resolved, assets) : null)
  let showOverlayClanCrest = $derived(
    Boolean(
      resolved && isCrypt && resolved.clan && !frameHasBakedClanCrest(resolved),
    ),
  )

  let cryptDisciplines = $derived.by((): CardDiscipline[] => {
    if (!isCrypt) return []
    if (disciplinesOverride) return [...disciplinesOverride]
    return sortCryptDisciplines(resolved?.disciplines).map((d) => ({
      ...d,
      gained: false,
    }))
  })

  let libraryReqDisciplines = $derived.by(() => {
    if (!resolved || isCrypt) return []
    const req = resolved.discipline_requirement?.disciplines ?? []
    return req.map((raw) => ({
      code: raw.toLowerCase(),
      superior: raw === raw.toUpperCase() && raw !== raw.toLowerCase(),
    }))
  })

  let isMasterOnly = $derived(
    Boolean(
      resolved &&
        !isCrypt &&
        resolved.types.length === 1 &&
        resolved.types[0] === 'Master',
    ),
  )

  let libraryTypeGroups = $derived(
    resolved && !isCrypt ? libraryTypeGroupsForCard(resolved, lang) : [],
  )

  let paragraphs = $derived(
    resolved ? parseCardText(localized.text, resolved.kind) : [],
  )
  let metrics = $derived(
    resolved
      ? computeTextMetrics(localized.text, resolved.kind)
      : { fontScale: 1, padXPct: 4.8, padYPct: 4.2, dense: false },
  )

  let displayCapacity = $derived(capacityOverride ?? resolved?.capacity ?? null)
  let capacityModified = $derived(
    capacityOverride != null &&
      resolved?.capacity != null &&
      capacityOverride !== resolved.capacity,
  )
  let capacityTitle = $derived.by(() => {
    if (capacityTooltip) return capacityTooltip
    if (displayCapacity == null) return ''
    if (capacityModified && resolved?.capacity != null) {
      return `Capacity ${displayCapacity} (printed ${resolved.capacity})`
    }
    return `Capacity ${displayCapacity}`
  })
  let hasMultiModes = $derived(
    !isCrypt && paragraphs.filter((p) => p.modeLine !== undefined).length >= 2,
  )
  let showModeCue = $derived(
    !isMiniature && activeModeLine != null && hasMultiModes,
  )
  let showStatOverride = $derived(
    !isMiniature && (strengthOverride != null || bleedOverride != null),
  )

  function discTitle(d: CardDiscipline): string {
    if (disciplineTooltip) return disciplineTooltip(d)
    const tag = d.superior ? d.code.toUpperCase() : d.code
    if (d.upgraded) return `${tag} (upgraded)`
    if (d.gained) return `${tag} (gained)`
    return tag
  }

  let groupLabel = $derived.by(() => {
    const g = resolved?.group
    if (!g) return ''
    if (g.toLowerCase() === 'any') return 'ANY'
    return g.replace(/^G/i, '')
  })

  let showFooter = $derived(!isMiniature && footer !== false)
  let footerCopyright = $derived(
    typeof footer === 'string' ? footer : '© Paradox Interactive AB',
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
    const displayName = localized.name
    const w = width
    const mini = isMiniature
    if (!el || !textEl || !displayName || w <= 0) {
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
    const textKey = localized.text
    const w = width
    void activeModeLine
    void strengthOverride
    void bleedOverride
    void overrideLabels
    if (!el || isMiniature || !cardKey || !textKey || w < 150) {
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
      // Flex justify-content: center hides top overflow from scrollHeight;
      // measure top-aligned.
      const prevJustify = el.style.justifyContent
      if (!isCrypt) el.style.justifyContent = 'flex-start'
      for (let i = 0; i < 9; i++) {
        const mid = (lo + hi) / 2
        el.style.fontSize = `${mid.toFixed(3)}cqw`
        if (
          el.scrollHeight <= el.clientHeight &&
          el.scrollWidth <= el.clientWidth
        ) {
          lo = mid
        } else {
          hi = mid
        }
      }
      if (!isCrypt) el.style.justifyContent = prevJustify
      const best = Math.floor(Math.max(minCqw, lo - 0.14) * 100) / 100
      el.style.fontSize = `${best}cqw`
      if (isCrypt) fittedCryptCqw = best
      else fittedLibCqw = best
    }
    fit()
    if (typeof document !== 'undefined' && document.fonts?.ready) {
      void document.fonts.ready.then(fit)
    }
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

<div
  class="vtes-card-face"
  class:is-miniature={isMiniature}
  style:width={`${width}px`}
  style:height={`${height}px`}
>
  {#if faceDown}
    <img
      src={cardBackUrl(cryptBack, assets)}
      alt={cryptBack ? 'Crypt card back' : 'Library card back'}
      class="card-back-img"
      draggable="false"
      decoding="async"
    />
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
          <span class="title-text" bind:this={titleTextEl}>{localized.name}</span>
          {#if resolved.advanced}
            <span class="adv-icon" bind:this={advTagEl}>
              <SvgIcon kind="adv" halo={true} size="100%" title="Advanced" {assets} />
            </span>
          {/if}
        </div>

        {#if isCrypt}
          {#if showOverlayClanCrest && resolved.clan}
            <div class="crypt-clan">
              <SvgIcon
                kind="clan"
                code={resolved.clan}
                halo={true}
                size="100%"
                title={resolved.clan}
                {assets}
              />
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
                {assets}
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
                {@const tip = discTitle(d)}
                <div
                  class="disc-item"
                  class:disc-sup={d.superior}
                  class:disc-gained={Boolean(d.gained)}
                  title={tip}
                >
                  <SvgIcon
                    kind="disc"
                    code={d.code}
                    superior={d.superior}
                    backed={true}
                    size="100%"
                    title={tip}
                    {assets}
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
                    <SvgIcon kind="directed" size="1.06em" {assets} />
                  {:else if tok.kind === 'disc'}
                    <SvgIcon
                      kind="disc"
                      code={tok.code}
                      superior={tok.superior}
                      size="1.06em"
                      {assets}
                    />
                  {:else if tok.kind === 'type'}
                    <SvgIcon kind="type" code={tok.code} size="1.06em" {assets} />
                  {:else if tok.kind === 'conviction'}
                    <SvgIcon
                      kind="conviction"
                      count={tok.count}
                      size="1.15em"
                      {assets}
                    />
                  {:else if tok.kind === 'icon'}
                    <SvgIcon
                      kind={tok.icon}
                      size={tok.icon === 'flight' ? '1.32em' : '1.05em'}
                      {assets}
                    />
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
            {#if showStatOverride}
              <p class="rules-para crypt-para live-stat-override">
                {#if strengthOverride != null}
                  <span class="live-stat-val">{strengthOverride} {overrideLabels?.strength ?? 'strength'}</span>
                {/if}
                {#if strengthOverride != null && bleedOverride != null}
                  <span class="live-stat-sep"> · </span>
                {/if}
                {#if bleedOverride != null}
                  <span class="live-stat-val">{bleedOverride} {overrideLabels?.bleed ?? 'bleed'}</span>
                {/if}
              </p>
            {/if}
          </div>

          {#if displayCapacity != null}
            <div
              class="capacity-num-slot"
              class:is-imbued={isImbued}
              class:is-modified={capacityModified}
              title={capacityTitle}
            >
              <span class="capacity-num">{displayCapacity}</span>
            </div>
          {/if}
        {:else}
          <div class="lib-type-col" class:is-master-only={isMasterOnly}>
            {#each libraryTypeGroups as grp}
              <div class="lib-type-group">
                {#each grp.icons as cardType}
                  <div
                    class="lib-icon-item"
                    class:is-event-icon={cardType === 'Event'}
                  >
                    <SvgIcon
                      kind="type"
                      code={cardType}
                      backed={true}
                      size="100%"
                      title={cardType}
                      {assets}
                    />
                  </div>
                {/each}
                {#if !isMiniature}
                  <div
                    class="lib-type-text"
                    class:type-label-long={grp.lines.some((l) => l.length >= 9)}
                    class:type-label-xlong={grp.lines.some((l) => l.length >= 11)}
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
                    <SvgIcon
                      kind="clan"
                      code={reqClan}
                      halo={true}
                      size="100%"
                      title={reqClan}
                      {assets}
                    />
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
                      {assets}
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
                    {assets}
                  />
                </div>
              {/each}

              {#if resolved.burn_option}
                <div class="lib-icon-item">
                  <SvgIcon
                    kind="burn"
                    backed={true}
                    size="100%"
                    title="Burn option"
                    {assets}
                  />
                </div>
              {/if}
            </div>
          {/if}

          {#if resolved.cost && (resolved.cost.type === 'Blood' || resolved.cost.type === 'Pool' || resolved.cost.type === 'Conviction')}
            <div
              class="lib-cost"
              class:cost-blood={resolved.cost.type === 'Blood'}
              class:cost-pool={resolved.cost.type === 'Pool'}
              class:cost-conviction={resolved.cost.type === 'Conviction'}
              title={`${resolved.cost.value} ${resolved.cost.type}`}
            >
              <img
                src={costBadgeUrl(resolved.cost.type, assets)}
                alt=""
                class="cost-bg"
                draggable="false"
              />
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
                class:para-mode-active={showModeCue && para.modeLine === activeModeLine}
                class:para-mode-inactive={showModeCue && para.modeLine !== undefined && para.modeLine !== activeModeLine}
              >
                {#each para.tokens as tok}
                  {#if tok.kind === 'directed'}
                    <SvgIcon kind="directed" size="1.08em" {assets} />
                  {:else if tok.kind === 'disc'}
                    <SvgIcon
                      kind="disc"
                      code={tok.code}
                      superior={tok.superior}
                      size="1.08em"
                      {assets}
                    />
                  {:else if tok.kind === 'type'}
                    <SvgIcon kind="type" code={tok.code} size="1.08em" {assets} />
                  {:else if tok.kind === 'conviction'}
                    <SvgIcon
                      kind="conviction"
                      count={tok.count}
                      size="1.18em"
                      {assets}
                    />
                  {:else if tok.kind === 'icon'}
                    <SvgIcon
                      kind={tok.icon}
                      size={tok.icon === 'flight' ? '1.32em' : '1.06em'}
                      {assets}
                    />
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
            {#if showStatOverride}
              <p class="rules-para lib-para live-stat-override">
                {#if strengthOverride != null}
                  <span class="live-stat-val">{strengthOverride} {overrideLabels?.strength ?? 'strength'}</span>
                {/if}
                {#if strengthOverride != null && bleedOverride != null}
                  <span class="live-stat-sep"> · </span>
                {/if}
                {#if bleedOverride != null}
                  <span class="live-stat-val">{bleedOverride} {overrideLabels?.bleed ?? 'bleed'}</span>
                {/if}
              </p>
            {/if}
          </div>
        {/if}

        {#if showFooter}
          <div class="card-footer">
            <span class="footer-illus">
              {#if resolved.artists && resolved.artists.length > 0}Illus. {resolved.artists[resolved.artists.length - 1]}{/if}
            </span>
            <span class="footer-copy">{footerCopyright}</span>
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="card-loading">
      <span>{name ?? (cardId != null ? `#${cardId}` : '?')}</span>
    </div>
  {/if}

  {#if overlay}
    {@render overlay()}
  {/if}
</div>

<style>
  .vtes-card-face {
    position: relative;
    border-radius: 5.0% / 3.6%;
    overflow: hidden;
    background: #060507;
    container-type: inline-size;
    flex-shrink: 0;
  }

  .card-face-frame {
    position: absolute;
    inset: 2.3% 3.2%;
    border-radius: 2.4% / 1.7%;
    overflow: hidden;
    background: #0b0a0c;
    container-type: inline-size;
  }

  .card-back-img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }

  .card-loading {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: #1a1719;
    border: 1px solid #463f43;
    color: #a89f98;
    font-family: var(--vtes-font-body, var(--font-body, 'Cabin', system-ui, sans-serif));
    font-size: 11cqw;
    padding: 6%;
    text-align: center;
    box-sizing: border-box;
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
    font-family: var(--vtes-font-title, var(--font-title, 'Philosopher', Georgia, serif));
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

  .vtes-card-face.is-miniature .card-title {
    font-size: 8.6cqw;
  }

  .title-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .adv-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 4.5cqw;
    height: 7.2cqw;
    flex-shrink: 0;
  }

  .vtes-card-face.is-miniature .adv-icon {
    width: 5.0cqw;
    height: 8.0cqw;
  }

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
    font-family: var(--vtes-font-number, var(--font-number, 'Poppins', system-ui, sans-serif));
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
    pointer-events: auto;
  }

  .crypt-textbox {
    position: absolute;
    left: 18.6%;
    right: 4.5%;
    top: 80.8%;
    bottom: 3.6%;
    padding: var(--pad-y) var(--pad-x);
    color: #050405;
    font-family: var(--vtes-font-body, var(--font-body, 'Cabin', system-ui, sans-serif));
    font-size: calc(4.75cqw * var(--font-scale));
    font-weight: 500;
    line-height: 1.12;
    text-align: left;
    overflow: hidden;
    -webkit-font-smoothing: auto;
    box-sizing: border-box;
  }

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

  .capacity-num-slot {
    position: absolute;
    left: 87.2%;
    top: 90.85%;
    width: 12.6%;
    height: 7.4%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .capacity-num-slot.is-imbued {
    left: 87.0%;
    top: 90.3%;
  }

  .capacity-num-slot.is-modified {
    pointer-events: auto;
  }

  .capacity-num-slot.is-modified .capacity-num {
    color: #f2b950;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.98),
      0 0 4px rgba(242, 185, 80, 0.72);
  }

  .capacity-num {
    font-family: var(--vtes-font-number, var(--font-number, 'Poppins', system-ui, sans-serif));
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
    font-family: var(--vtes-font-body, var(--font-body, 'Cabin', system-ui, sans-serif));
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

  .lib-type-text.type-label-xlong {
    font-size: 1.5cqw;
    letter-spacing: -0.03em;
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
    font-family: var(--vtes-font-number, var(--font-number, 'Poppins', system-ui, sans-serif));
    font-weight: 900;
    font-size: 6.2cqw;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: #ffffff;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 2px rgba(0, 0, 0, 0.9);
  }

  .lib-cost.cost-blood {
    left: 1.9%;
    bottom: 4.5%;
    width: 10.6%;
  }

  .lib-cost.cost-blood .cost-num {
    top: 67%;
    font-size: 6.9cqw;
    font-weight: 900;
  }

  .lib-cost.cost-pool {
    left: 0.7%;
    bottom: 3.4%;
    width: 13.4%;
    aspect-ratio: 0.51;
  }

  .lib-cost.cost-pool .cost-num {
    top: 71.5%;
    font-size: 5.9cqw;
    font-weight: 900;
    color: #0b0a0c;
    text-shadow: none;
  }

  .lib-cost.cost-conviction {
    left: 0.7%;
    bottom: 4.4%;
    width: 13.4%;
    aspect-ratio: 1;
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.9));
  }

  .lib-cost.cost-conviction .cost-num {
    left: 44.8%;
    top: 51.4%;
    font-size: 5.8cqw;
    font-weight: 900;
    color: #0b0a0c;
    text-shadow: none;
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
    font-family: var(--vtes-font-body, var(--font-body, 'Cabin', system-ui, sans-serif));
    font-size: calc(5.25cqw * var(--font-scale));
    line-height: 1.18;
    overflow: hidden;
    gap: 0.34em;
    -webkit-font-smoothing: auto;
    box-sizing: border-box;
  }

  .rules-para {
    margin: 0;
    width: 100%;
    font-weight: 500;
    color: #050405;
    text-shadow: 0 0 0.12px rgba(0, 0, 0, 0.3);
  }

  .rules-para.para-req,
  .rules-para.para-sup,
  .rules-para strong {
    font-weight: 700;
    text-shadow:
      0 0 0.4px rgba(0, 0, 0, 0.72),
      0.22px 0 0 rgba(0, 0, 0, 0.55);
  }

  .rules-para.para-inf {
    font-weight: 500;
  }

  .rules-para em {
    font-style: italic;
    font-weight: 500;
  }

  .rules-para.para-mode-active {
    border-left: 2px solid #f2b950;
    padding-left: 2.2cqw;
    background: rgba(242, 185, 80, 0.14);
    border-radius: 0 2px 2px 0;
    text-align: left;
    box-sizing: border-box;
  }

  .rules-para.para-mode-inactive {
    opacity: 0.45;
  }

  .rules-para.live-stat-override {
    color: #8a5200;
    font-weight: 700;
    border-left: 2px solid #f2b950;
    padding-left: 2.2cqw;
    background: rgba(242, 185, 80, 0.14);
    border-radius: 0 2px 2px 0;
    text-align: left;
    box-sizing: border-box;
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
    font-family: var(--vtes-font-body, var(--font-body, 'Cabin', system-ui, sans-serif));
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
</style>
