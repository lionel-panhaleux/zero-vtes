<script lang="ts">
  import type { Marker, MinionKind, Title, Trait } from '@krcg/zvtes-client'
  import {
    artUrlForCard,
    costBadgeUrl,
    formatClanId,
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
    <div class="card-back" class:crypt-back={cryptBack}>
      <div class="back-frame">
        <div class="back-sigil">{cryptBack ? 'CRYPT' : 'VTES'}</div>
      </div>
    </div>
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
      <div class="card-title" class:title-crypt={isCrypt} class:title-lib={!isCrypt}>
        <span class="title-text">{resolved.printed_name}</span>
        {#if resolved.advanced}
          <span class="adv-tag">ADV</span>
        {/if}
      </div>

      {#if isCrypt}
        {#if resolved.clan}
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
          <div class="capacity-orb" title={`Capacity ${displayCapacity}`}>
            <span class="capacity-num" class:cap-one={capStartsWithOne}>{displayCapacity}</span>
          </div>
        {/if}
      {:else}
        <div class="lib-left-col">
          {#each resolved.types as cardType}
            <div class="lib-icon-item">
              <SvgIcon kind="type" code={cardType} backed={true} size="100%" title={cardType} />
            </div>
          {/each}

          {#if resolved.clan_requirement && resolved.clan_requirement.length > 0}
            {#each resolved.clan_requirement.slice(0, 2) as reqClan}
              <div class="lib-icon-item lib-clan-req">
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

        {#if !isMiniature}
          <div class="lib-type-label">{resolved.types.join(' / ').toUpperCase()}</div>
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

      {#if !isMiniature && resolved.artists && resolved.artists.length > 0}
        <div class="card-footer">Illus. {resolved.artists[0]}</div>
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

  .card-back {
    width: 100%;
    height: 100%;
    background: radial-gradient(circle at 50% 42%, #24191b 0%, #100c0d 72%, #080708 100%);
    padding: 7%;
    display: flex;
  }

  .card-back.crypt-back {
    background: radial-gradient(circle at 50% 42%, #2a1718 0%, #140b0c 72%, #090607 100%);
  }

  .back-frame {
    flex: 1;
    border: 1px solid rgba(168, 159, 152, 0.25);
    border-radius: 3px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .back-sigil {
    font-family: var(--font-title);
    font-weight: 700;
    font-size: 14cqw;
    letter-spacing: 0.14em;
    color: rgba(237, 232, 224, 0.32);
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
    top: 3.0%;
    height: 5.4%;
    display: flex;
    align-items: center;
    gap: 2cqw;
    font-family: var(--font-title);
    font-weight: 700;
    font-size: 6.2cqw;
    line-height: 1;
    color: #f6f2ea;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 3px rgba(0, 0, 0, 0.85);
    white-space: nowrap;
    overflow: hidden;
  }

  .card-title.title-crypt {
    left: 20.5%;
    right: 12%;
  }

  .card-title.title-lib {
    left: 18.5%;
    right: 5%;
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

  .crypt-clan {
    position: absolute;
    left: 2.8%;
    top: 2.2%;
    width: 13.4%;
    aspect-ratio: 1;
  }

  .crypt-group {
    position: absolute;
    right: 4.4%;
    top: 3.2%;
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 5.8cqw;
    line-height: 1;
    color: #f5efe6;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.95);
  }

  .crypt-discs {
    position: absolute;
    left: 3.6%;
    top: 16.5%;
    bottom: 6%;
    width: 12.2%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 1.5cqw;
  }

  .crypt-discs.discs-compact {
    gap: 0.7cqw;
  }

  .disc-item {
    width: 100%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .disc-item.disc-sup {
    width: 112%;
  }

  .crypt-textbox {
    position: absolute;
    left: 18.8%;
    right: 4.5%;
    top: 79.4%;
    bottom: 3.2%;
    padding: var(--pad-y) var(--pad-x);
    color: #121011;
    font-family: var(--font-body);
    font-size: calc(4.25cqw * var(--font-scale));
    line-height: 1.15;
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
    width: 18%;
    height: 32%;
  }

  .capacity-orb {
    position: absolute;
    right: 3.6%;
    bottom: 2.6%;
    width: 16.2%;
    aspect-ratio: 1;
    border-radius: 50%;
    background: radial-gradient(circle at 36% 30%, #d93442 0%, #a81c28 58%, #5e0c13 100%);
    border: 1.4cqw solid #120d0e;
    box-shadow:
      inset 0 1px 2px rgba(255, 220, 220, 0.35),
      0 1px 3px rgba(0, 0, 0, 0.75);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .capacity-num {
    font-family: var(--font-number);
    font-weight: 900;
    font-size: 9.2cqw;
    line-height: 1;
    color: #fbf7f2;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.85);
  }

  .capacity-num.cap-one {
    transform: translateX(0.45cqw);
  }

  .lib-left-col {
    position: absolute;
    left: 3.4%;
    top: 10.5%;
    width: 12.2%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2.2cqw;
  }

  .lib-icon-item {
    width: 100%;
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .lib-cost {
    position: absolute;
    left: 2.6%;
    bottom: 4.0%;
    width: 13.8%;
    aspect-ratio: 0.62;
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
    font-size: 7.4cqw;
    line-height: 1;
    color: #ffffff;
    text-shadow:
      0 1px 2px rgba(0, 0, 0, 0.95),
      0 0 2px rgba(0, 0, 0, 0.9);
  }

  .lib-cost.cost-blood .cost-num {
    transform: translateY(18%);
  }

  .lib-cost.cost-pool .cost-num {
    color: #111011;
    text-shadow: 0 0 2px rgba(255, 255, 255, 0.8);
    transform: translateY(8%);
  }

  .lib-cost.cost-conviction {
    aspect-ratio: 1;
    border-radius: 50%;
    background: radial-gradient(circle, #d6b669 0%, #806328 100%);
    border: 1px solid #121011;
  }

  .lib-type-label {
    position: absolute;
    left: 18.5%;
    right: 5%;
    top: 57.6%;
    font-family: var(--font-title);
    font-weight: 700;
    font-size: 4.0cqw;
    letter-spacing: 0.08em;
    color: #ece6dd;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.95);
    text-align: center;
    line-height: 1;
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
    color: #141213;
    font-family: var(--font-body);
    font-size: calc(5.15cqw * var(--font-scale));
    line-height: 1.18;
    overflow: hidden;
    gap: 0.34em;
  }

  .rules-para {
    margin: 0;
    width: 100%;
    font-weight: 500;
  }

  .rules-para.para-req {
    font-weight: 700;
  }

  .rules-para.para-inf {
    font-weight: 500;
  }

  .rules-para.para-sup {
    font-weight: 700;
  }

  .rules-para em {
    font-style: italic;
    font-weight: 400;
  }

  .card-footer {
    position: absolute;
    left: 18.5%;
    right: 5%;
    bottom: 0.9%;
    font-size: 3.1cqw;
    color: rgba(237, 232, 224, 0.72);
    text-shadow: 0 1px 1px #000;
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
    min-width: 24cqw;
    height: 24cqw;
    padding: 0 3cqw;
    border-radius: 999px;
    background: radial-gradient(circle at 35% 30%, var(--crimson-bright), var(--crimson) 68%, #640c14);
    border: 1.5px solid #16090a;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.8);
    color: #fff;
    font-family: var(--font-number);
    font-weight: 900;
    font-size: 13cqw;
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
    min-width: 22cqw;
    height: 22cqw;
    padding: 0 3cqw;
    border-radius: 4px;
    background: rgba(23, 21, 22, 0.92);
    border: 1.5px solid var(--silver);
    color: var(--silver);
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 12cqw;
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
