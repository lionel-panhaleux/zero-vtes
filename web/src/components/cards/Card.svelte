<script lang="ts">
  import type { Marker, MinionKind, Title, Trait } from '@krcg/zvtes-client'
  import {
    artUrlForCard,
    cardBackUrl,
    costBadgeUrl,
    formatClanId,
    frameHasBakedClanCrest,
    frameUrlForCard,
  } from '../../lib/cards/assets'
  import { computeTextMetrics, parseCardText } from '../../lib/cards/cardText'
  import { getCard, sortCryptDisciplines, type KrcgCard } from '../../lib/cards/catalog'
  import SvgIcon from './SvgIcon.svelte'

  interface Props {
    cardId?: number | null
    card?: KrcgCard | null
    width?: number
    faceDown?: boolean
    cryptBack?: boolean
    rim?: 'none' | 'usable' | 'staged' | 'candidate'
    blood?: number | null
    capacity?: number | null
    counters?: number | null
    vandal?: number | null
    contested?: boolean
    minionKind?: MinionKind | null
    createdClan?: string | null
    createdSect?: string | null
    title?: Title | null
    traits?: Trait[]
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
    createdSect = null,
    title = null,
    traits = [],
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
    isCrypt ? sortCryptDisciplines(resolved?.disciplines) : [],
  )
  let libraryReqDisciplines = $derived.by(() => {
    if (!resolved || isCrypt) return []
    const req = resolved.discipline_requirement?.disciplines ?? []
    return req.map((raw) => ({
      code: raw.toLowerCase(),
      superior: raw === raw.toUpperCase() && raw !== raw.toLowerCase(),
    }))
  })

  let libraryTypeIcons = $derived.by((): string[] => {
    if (!resolved || isCrypt) return []
    const types = resolved.types
    if (types.length === 1 && types[0] === 'Master') return []
    const icons: string[] = []
    for (const t of types) {
      if (t === 'Master') continue
      if (t === 'Political Action') {
        if (!icons.includes('Action')) icons.push('Action')
        icons.push('Political Action')
      } else if (t === 'Power') {
        if (!icons.includes('Action')) icons.push('Action')
        icons.push('Power')
      } else {
        icons.push(t)
      }
    }
    return icons
  })

  let libraryTypeLines = $derived.by((): string[] => {
    if (!resolved || isCrypt) return []
    const lines: string[] = []
    for (const t of resolved.types) {
      if (t === 'Political Action') {
        lines.push('POLITICAL', 'ACTION')
      } else if (t === 'Action Modifier') {
        lines.push('ACTION', 'MODIFIER')
      } else if (t === 'Power') {
        lines.push('POWER', 'ACTION')
      } else {
        lines.push(t.toUpperCase())
      }
    }
    return lines
  })

  let isPolitical = $derived(Boolean(resolved?.types.includes('Political Action')))

  let paragraphs = $derived(
    resolved ? parseCardText(resolved.text, resolved.kind) : [],
  )
  let metrics = $derived(
    resolved
      ? computeTextMetrics(resolved.text, resolved.kind)
      : { fontScale: 1, padXPct: 4.8, padYPct: 4.2, dense: false },
  )

  let displayCapacity = $derived(capacity ?? resolved?.capacity ?? null)
  let capStartsWithOne = $derived(
    displayCapacity != null && String(displayCapacity).startsWith('1'),
  )
  let isCreatedVampire = $derived(minionKind === 'created' && !isCrypt)
  let isToken = $derived(minionKind === 'token' && !resolved)

  let groupLabel = $derived.by(() => {
    const g = resolved?.group
    if (!g) return ''
    if (g.toLowerCase() === 'any') return 'ANY'
    return g.replace(/^G/i, '')
  })

  let titleBadgeText = $derived.by(() => {
    if (!title) return null
    if (title.of) return `${title.id.replace(/_/g, ' ')} (${title.of})`
    return title.id.replace(/_/g, ' ')
  })

  let activeMarkers = $derived(
    markers.filter((m) => m.kind !== 'effect').slice(0, 3),
  )
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="vtes-card"
  class:rim-usable={rim === 'usable'}
  class:rim-staged={rim === 'staged'}
  class:rim-candidate={rim === 'candidate'}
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
      <div class="card-title">
        <span class="title-text">{resolved.printed_name}</span>
        {#if resolved.advanced}
          <span class="adv-tag">ADV</span>
        {/if}
      </div>

      {#if isCrypt}
        {#if showOverlayClanCrest && resolved.clan}
          <div class="crypt-clan">
            <SvgIcon kind="clan" code={resolved.clan} halo={true} size="100%" title={resolved.clan} />
          </div>
        {/if}

        {#if groupLabel}
          <div class="crypt-group" title={`Group ${groupLabel}`}>{groupLabel}</div>
        {/if}

        {#if cryptDisciplines.length > 0}
          <div
            class="crypt-discs"
            class:discs-compact={cryptDisciplines.length >= 6}
          >
            {#each cryptDisciplines as d}
              <div class="disc-item" class:disc-sup={d.superior}>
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
          style:--font-scale={metrics.fontScale}
          style:--pad-x={`${metrics.padXPct}%`}
          style:--pad-y={`${metrics.padYPct}%`}
        >
          <div class="cap-float-spacer"></div>
          <div class="cap-float-clearance"></div>
          {#each paragraphs as para}
            <p class="rules-para crypt-para">
              {#each para.tokens as tok}
                {#if tok.kind === 'directed'}
                  <SvgIcon kind="directed" />
                {:else if tok.kind === 'disc'}
                  <SvgIcon kind="disc" code={tok.code} superior={tok.superior} backed={true} size="1.06em" />
                {:else if tok.kind === 'icon'}
                  <SvgIcon kind={tok.icon} size="1.05em" />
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
            <span class="capacity-num" class:cap-one={capStartsWithOne}>{displayCapacity}</span>
          </div>
        {/if}
      {:else}
        <div class="lib-type-col">
          {#each libraryTypeIcons as cardType}
            <div class="lib-icon-item">
              <SvgIcon kind="type" code={cardType} backed={true} size="100%" title={cardType} />
            </div>
          {/each}

          {#if !isMiniature}
            <div class="lib-type-text">
              {#each libraryTypeLines as line}
                <span>{line}</span>
              {/each}
              {#if isPolitical}
                <span class="vote-sub">1 Vote</span>
              {/if}
            </div>
          {/if}
        </div>

        {#if libraryReqDisciplines.length > 0 || (resolved.clan_requirement?.length ?? 0) > 0 || resolved.burn_option}
          <div class="lib-mid-col">
            {#if resolved.clan_requirement && resolved.clan_requirement.length > 0}
              {#each resolved.clan_requirement.slice(0, 2) as reqClan}
                <div class="lib-icon-item">
                  <SvgIcon kind="clan" code={reqClan} halo={true} size="100%" title={reqClan} />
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
          style:--font-scale={metrics.fontScale}
          style:--pad-x={`${metrics.padXPct}%`}
          style:--pad-y={`${metrics.padYPct}%`}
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
                  <SvgIcon kind="directed" />
                {:else if tok.kind === 'disc'}
                  <SvgIcon kind="disc" code={tok.code} superior={tok.superior} backed={true} size="1.08em" />
                {:else if tok.kind === 'icon'}
                  <SvgIcon kind={tok.icon} size="1.06em" />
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
        <div class="card-footer" class:footer-crypt={isCrypt}>
          <span class="footer-illus">
            {#if resolved.artists && resolved.artists.length > 0}Illus. {resolved.artists[0]}{/if}
          </span>
          <span class="footer-copy">© 2025 Paradox Interactive AB</span>
        </div>
      {/if}
    </div>
  {:else}
    <div class="card-loading">
      <span>#{cardId ?? '?'}</span>
    </div>
  {/if}

  {#if isCreatedVampire}
    <div class="created-chip">
      {#if createdClan || createdSect}
        {#if createdClan}{formatClanId(createdClan)}{/if}{#if createdClan && createdSect} · {/if}{#if createdSect}{createdSect}{/if}
      {:else}
        Created Vampire
      {/if}
    </div>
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
  {/if}

  {#if loupe && (titleBadgeText || traits.length > 0 || activeMarkers.length > 0)}
    <div class="loupe-badges">
      {#if titleBadgeText}
        <span class="badge-pill">{titleBadgeText}</span>
      {/if}
      {#each traits as tr}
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
    border-radius: 4.2% / 3%;
    overflow: hidden;
    background: #0b0a0c;
    container-type: inline-size;
    flex-shrink: 0;
    transition: transform 150ms ease, box-shadow 120ms ease, opacity 120ms ease;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.55);
  }

  .vtes-card.is-interactive {
    cursor: pointer;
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
    left: 4.2%;
    right: 6%;
    top: 2.2%;
    height: 5.4%;
    display: flex;
    align-items: center;
    gap: 2cqw;
    font-family: var(--font-title);
    font-weight: 700;
    font-size: 6.4cqw;
    line-height: 1;
    color: #f8f5ef;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.98),
      0 0 3px rgba(0, 0, 0, 0.9);
    white-space: nowrap;
    overflow: hidden;
  }

  .title-text {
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

  /* Left marble column spans 0..14.5% (silver bar starts at 14.5%); keep all left icons inside 1.6%..12.8%. */
  .crypt-clan {
    position: absolute;
    left: 1.8%;
    top: 10.6%;
    width: 11.0%;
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
    left: 1.4%;
    top: 22%;
    bottom: 5.5%;
    width: 9.6%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 1.8cqw;
  }

  .crypt-discs.discs-compact {
    gap: 0.9cqw;
  }

  .disc-item {
    width: 96%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .disc-item.disc-sup {
    width: 100%;
  }

  .crypt-textbox {
    position: absolute;
    left: 18.8%;
    right: 4.5%;
    top: 79.4%;
    bottom: 3.4%;
    padding: var(--pad-y) var(--pad-x);
    color: #0e0c0d;
    font-family: var(--font-body);
    font-size: calc(4.15cqw * var(--font-scale));
    font-weight: 600;
    line-height: 1.12;
    text-align: left;
    overflow: hidden;
  }

  /* Bottom-line-only right float clearance (56% + 32% = 88% < 100%) around Capacity orb */
  .cap-float-spacer {
    float: right;
    width: 0;
    height: 56%;
  }

  .cap-float-clearance {
    float: right;
    clear: right;
    width: 16%;
    height: 32%;
  }

  /* Fits numeral directly inside the frame's baked glossy red/green orb (x 85.4..99.3%, y 90.8..98.3%). */
  .capacity-num-slot {
    position: absolute;
    left: 85.4%;
    top: 90.4%;
    width: 13.8%;
    height: 7.8%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .capacity-num {
    font-family: var(--font-number);
    font-weight: 900;
    font-size: 7.8cqw;
    line-height: 1;
    color: #ffffff;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 2px rgba(0, 0, 0, 0.85);
    font-variant-numeric: tabular-nums;
  }

  .capacity-num.cap-one {
    transform: translateX(0.35cqw);
  }

  .lib-type-col {
    position: absolute;
    left: 1.6%;
    top: 10.6%;
    width: 11.2%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1.8cqw;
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

  .lib-type-text {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    font-family: var(--font-body);
    font-weight: 700;
    font-size: 2.6cqw;
    line-height: 1.15;
    letter-spacing: 0.02em;
    color: #f0ebe3;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.98),
      0 0 2px rgba(0, 0, 0, 0.95);
    margin-top: 0.6cqw;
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
    position: relative;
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

  .lib-cost.cost-blood .cost-num {
    transform: translateY(20%);
  }

  .lib-cost.cost-pool .cost-num {
    font-size: 4.8cqw;
    color: #121011;
    text-shadow: none;
    transform: translateY(-4%);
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
    top: 61.5%;
    bottom: 4.0%;
    padding: var(--pad-y) var(--pad-x);
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    color: #0e0c0d;
    font-family: var(--font-body);
    font-size: calc(5.25cqw * var(--font-scale));
    line-height: 1.18;
    overflow: hidden;
    gap: 0.34em;
  }

  .rules-para {
    margin: 0;
    width: 100%;
    font-weight: 600;
  }

  .rules-para.para-req {
    font-weight: 700;
  }

  .rules-para.para-inf {
    font-weight: 600;
  }

  .rules-para.para-sup {
    font-weight: 700;
  }

  .rules-para strong {
    font-weight: 700;
  }

  .rules-para em {
    font-style: italic;
    font-weight: 500;
  }

  .card-footer {
    position: absolute;
    left: 18.5%;
    right: 4.4%;
    bottom: 0.7%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4cqw;
    font-size: 2.8cqw;
    font-weight: 600;
    color: rgba(242, 238, 232, 0.85);
    text-shadow: 0 1px 1px #000;
    white-space: nowrap;
  }

  .card-footer.footer-crypt {
    right: 16%;
  }

  .footer-illus {
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }

  .footer-copy {
    flex-shrink: 0;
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

  .loupe-badges {
    position: absolute;
    left: 4%;
    right: 4%;
    bottom: 4%;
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

  .badge-marker {
    border-color: var(--crimson);
    color: #f6cfd3;
  }
</style>
