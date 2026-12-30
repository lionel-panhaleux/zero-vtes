<script lang="ts">
  import {
    cardTypeSvgUrl,
    clanSvgUrl,
    disciplineSvgUrl,
    iconSvgUrl,
    isImbuedVirtue,
    pathSvgUrl,
    specialTypeIconUrl,
    type CardAssetConfig,
  } from './assets'
  import {
    fetchKrcgSvg,
    getCachedSvg,
    type ParsedSvg,
    type TightenMode,
  } from './svgCache'

  interface Props {
    kind:
      | 'disc'
      | 'clan'
      | 'path'
      | 'type'
      | 'directed'
      | 'flight'
      | 'merged'
      | 'adv'
      | 'burn'
      | 'conviction'
    code?: string
    count?: number
    superior?: boolean
    size?: string
    backed?: boolean
    halo?: boolean
    title?: string
    assets?: Partial<CardAssetConfig> | CardAssetConfig | null
  }

  let {
    kind,
    code = '',
    count = 1,
    superior = false,
    size = '1em',
    backed = false,
    halo = false,
    title = '',
    assets = null,
  }: Props = $props()

  let isFlight = $derived(
    kind === 'flight' ||
      (kind === 'disc' &&
        (code.toLowerCase() === 'fli' || code.toLowerCase() === 'flight')),
  )

  let isVirtue = $derived(kind === 'disc' && isImbuedVirtue(code))
  let isSquareGlyph = $derived(
    !isVirtue &&
      !isFlight &&
      ((kind === 'disc' && !superior) || kind === 'type' || kind === 'burn'),
  )
  let isDiamondGlyph = $derived(!isVirtue && !isFlight && superior && kind === 'disc')
  let specialTypeImg = $derived(
    kind === 'type' && (code === 'Event' || code === 'Conviction')
      ? specialTypeIconUrl(code, assets)
      : null,
  )

  let url = $derived.by((): string | null => {
    if (specialTypeImg) return null
    if (isFlight) return disciplineSvgUrl('flight', false, assets)
    if (kind === 'directed') return iconSvgUrl('directed', assets)
    if (kind === 'disc') return disciplineSvgUrl(code, superior, assets)
    if (kind === 'clan') return code ? clanSvgUrl(code, assets) : null
    if (kind === 'path') return code ? pathSvgUrl(code, assets) : null
    if (kind === 'type') return code ? cardTypeSvgUrl(code, assets) : null
    if (kind === 'conviction') return cardTypeSvgUrl('Conviction', assets)
    if (kind === 'adv' || kind === 'burn' || kind === 'merged') {
      return iconSvgUrl(kind, assets)
    }
    return null
  })

  let tightenSquare = $derived.by((): TightenMode => {
    // power.svg spans 82.5..917.5 (vs action's 113..887); use 54..946.
    if (kind === 'type' && code === 'Power') return 'power'
    if (kind === 'adv') return 'adv'
    return (
      (kind === 'disc' && !superior && !isVirtue && !isFlight) ||
      kind === 'type' ||
      kind === 'burn'
    )
  })

  let defaultTitle = $derived(
    isFlight
      ? 'Flight'
      : kind === 'directed'
        ? 'Directed action'
        : kind === 'adv'
          ? 'Advanced'
          : kind === 'burn'
            ? 'Burn option'
            : kind === 'merged'
              ? 'Merged'
              : code,
  )

  let parsed = $state<ParsedSvg | null>(null)

  $effect(() => {
    const target = url
    const tight = tightenSquare
    if (!target) {
      parsed = null
      return
    }
    const cached = getCachedSvg(target, tight)
    if (cached) {
      parsed = cached
      return
    }
    let active = true
    void fetchKrcgSvg(target, tight).then((res) => {
      if (active) parsed = res
    })
    return () => {
      active = false
    }
  })
</script>

{#if specialTypeImg}
  <span
    class="icon-wrap special-type"
    style:width={size}
    style:height={size}
    title={title || code}
  >
    <img src={specialTypeImg} alt="" class="special-type-img" draggable="false" />
  </span>
{:else if kind === 'conviction'}
  <span
    class="conviction-inline"
    title={title || `${count} Conviction`}
    aria-label={`${count} Conviction`}
  >
    {#if count > 1}
      <span class="conv-count">{count}</span>
    {/if}
    {#if parsed}
      <span class="icon-wrap" style:width={size} style:height={size}>
        <svg viewBox={parsed.viewBox} class="icon-svg" aria-hidden="true">
          {@html parsed.inner}
        </svg>
      </span>
    {:else}
      <span class="conv-count">C</span>
    {/if}
  </span>
{:else if parsed}
  <span
    class="icon-wrap"
    class:backed-circle={backed && isVirtue}
    class:inline-circle={!backed && isVirtue}
    class:backed-flight={backed && isFlight}
    class:backed-square={backed && isSquareGlyph}
    class:inline-square={!backed && isSquareGlyph}
    class:backed-diamond={backed && isDiamondGlyph}
    class:inline-diamond={!backed && isDiamondGlyph}
    class:icon-directed={kind === 'directed'}
    class:clan-halo={halo && (kind === 'clan' || kind === 'path')}
    class:adv-halo={halo && kind === 'adv'}
    style:width={size}
    style:height={size}
    title={title || defaultTitle}
  >
    <svg viewBox={parsed.viewBox} class="icon-svg" aria-hidden="true">
      {#if kind === 'directed'}
        <circle cx="499" cy="496" r="420" fill="#ffffff" />
      {/if}
      {#if isDiamondGlyph}
        <!-- Inset white fill + stroke-behind-fill centers all 30 sup SVGs. -->
        <polygon points="500,36 962,498 500,960 38,498" fill="#ffffff" />
        <g
          style={`color: #0b0a0c; stroke: #ffffff; stroke-width: ${backed ? 104 : 84}; stroke-linejoin: miter; stroke-miterlimit: 2; paint-order: stroke fill;`}
        >
          {@html parsed.inner}
        </g>
      {:else if halo && (kind === 'clan' || kind === 'path')}
        <g
          class="clan-halo-group"
          style="color: #0b0a0c; stroke: #ffffff; stroke-width: 110; stroke-linejoin: round; stroke-linecap: round; paint-order: stroke fill;"
        >
          {@html parsed.inner}
        </g>
      {:else if halo && kind === 'adv'}
        <g
          class="adv-halo-group"
          style="color: #faf7f2; stroke: #0b0a0c; stroke-width: 80; stroke-linejoin: round; stroke-linecap: round; paint-order: stroke fill;"
        >
          {@html parsed.inner}
        </g>
      {:else}
        {@html parsed.inner}
      {/if}
    </svg>
  </span>
{:else if code}
  <span
    class="icon-fallback"
    style:width={size}
    style:height={size}
    title={title || code}
  >
    {code.slice(0, 3)}
  </span>
{/if}

<style>
  .icon-wrap {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    vertical-align: -0.15em;
    line-height: 0;
    flex-shrink: 0;
    position: relative;
    box-sizing: border-box;
  }

  .icon-svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  .special-type {
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.9));
  }

  .special-type-img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
  }

  .conviction-inline {
    display: inline-flex;
    align-items: center;
    gap: 0.08em;
    vertical-align: -0.1em;
    color: #0b0a0c;
  }

  .conv-count {
    font-family: var(--vtes-font-number, var(--font-number, 'Poppins', system-ui, sans-serif));
    font-weight: 800;
    font-size: 0.92em;
    line-height: 1;
  }

  .backed-square {
    background: #ffffff;
    color: #0b0a0c;
    border-radius: 1px;
    padding: 4%;
  }

  .inline-square {
    background: #ffffff;
    color: #0b0a0c;
  }

  .inline-circle {
    background: #ffffff;
    color: #0b0a0c;
    border-radius: 50%;
  }

  .backed-flight {
    color: #0b0a0c;
    filter: drop-shadow(0 0 0.7px rgba(11, 10, 12, 0.75));
  }

  .backed-flight::before {
    content: '';
    position: absolute;
    inset: 20% 4%;
    background: #ffffff;
    z-index: 0;
  }

  .backed-flight .icon-svg {
    position: relative;
    z-index: 1;
  }

  .backed-circle {
    background: #ffffff;
    color: #0b0a0c;
    border-radius: 50%;
    padding: 4%;
    box-shadow: 0 0 0 0.7px rgba(11, 10, 12, 0.8);
  }

  .backed-diamond,
  .inline-diamond {
    color: #0b0a0c;
  }

  .icon-directed {
    color: #0b0a0c;
  }

  .clan-halo {
    color: #0b0a0c;
  }

  .adv-halo {
    color: #faf7f2;
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.95));
  }

  .icon-fallback {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 0.65em;
    font-weight: 700;
    text-transform: uppercase;
    background: #1b191b;
    color: #ede8e0;
    border: 1px solid #463f43;
    border-radius: 2px;
    line-height: 1;
  }
</style>
