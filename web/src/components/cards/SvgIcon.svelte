<script lang="ts">
  import {
    cardTypeSvgUrl,
    clanSvgUrl,
    disciplineSvgUrl,
    iconSvgUrl,
    isImbuedVirtue,
    specialTypeIconUrl,
  } from '../../lib/cards/assets'
  import { fetchKrcgSvg, getCachedSvg, type ParsedSvg } from '../../lib/cards/svgCache'

  interface Props {
    kind:
      | 'disc'
      | 'clan'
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
  }: Props = $props()

  let isFlight = $derived(
    kind === 'flight' ||
      (kind === 'disc' && (code.toLowerCase() === 'fli' || code.toLowerCase() === 'flight')),
  )

  let isVirtue = $derived(kind === 'disc' && isImbuedVirtue(code))
  let isSquareGlyph = $derived(
    !isVirtue && !isFlight && ((kind === 'disc' && !superior) || kind === 'type'),
  )
  let isDiamondGlyph = $derived(!isVirtue && !isFlight && superior && kind === 'disc')
  let specialTypeImg = $derived(
    kind === 'type' && (code === 'Event' || code === 'Conviction')
      ? specialTypeIconUrl(code)
      : null,
  )

  let url = $derived.by((): string | null => {
    if (specialTypeImg) return null
    if (isFlight) return disciplineSvgUrl('flight', false)
    if (kind === 'directed') return iconSvgUrl('directed')
    if (kind === 'disc') return disciplineSvgUrl(code, superior)
    if (kind === 'clan') return code ? clanSvgUrl(code) : null
    if (kind === 'type') return code ? cardTypeSvgUrl(code) : null
    if (kind === 'conviction') return cardTypeSvgUrl('Conviction')
    if (kind === 'adv' || kind === 'burn' || kind === 'merged') return iconSvgUrl(kind)
    return null
  })

  let tightenSquare = $derived(
    (kind === 'disc' && !superior && !isVirtue && !isFlight) || kind === 'type',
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

  // Unique filter id per clan halo instance avoids SVG DOM id collisions.
  const filterId = `clan-halo-${Math.random().toString(36).slice(2, 9)}`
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
    class:clan-halo={halo && kind === 'clan'}
    style:width={size}
    style:height={size}
    title={title || (isFlight ? 'Flight' : kind === 'directed' ? 'Directed action' : code)}
  >
    <svg viewBox={parsed.viewBox} class="icon-svg" aria-hidden="true">
      {#if kind === 'directed'}
        <circle cx="499" cy="496" r="420" fill="#ffffff" />
      {/if}
      {#if halo && kind === 'clan'}
        <defs>
          <filter id={filterId} x="-18%" y="-18%" width="136%" height="136%">
            <feMorphology in="SourceAlpha" operator="dilate" radius="20" result="dilated" />
            <feFlood flood-color="#ffffff" flood-opacity="0.96" result="white" />
            <feComposite in="white" in2="dilated" operator="in" result="halo" />
            <feMerge>
              <feMergeNode in="halo" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>
        <g filter={`url(#${filterId})`} style="color: #0b0a0c">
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
    font-family: var(--font-number);
    font-weight: 800;
    font-size: 0.92em;
    line-height: 1;
  }

  .backed-square {
    background: #ffffff;
    color: #0b0a0c;
    border-radius: 1px;
    padding: 0.05em;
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

  .inline-diamond {
    color: #0b0a0c;
    padding: 0.05em;
    filter:
      drop-shadow(0 0 0.8px #ffffff)
      drop-shadow(0 0 0.8px #ffffff);
  }

  .inline-diamond::before {
    content: '';
    position: absolute;
    inset: 14%;
    background: #ffffff;
    transform: rotate(45deg);
    z-index: 0;
  }

  .inline-diamond .icon-svg {
    position: relative;
    z-index: 1;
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
    padding: 0.06em;
    box-shadow: 0 0 0 0.7px rgba(11, 10, 12, 0.8);
  }

  .backed-diamond {
    color: #0b0a0c;
    padding: 0.06em;
    filter:
      drop-shadow(0 0 0.8px #ffffff)
      drop-shadow(0 0 0.8px #ffffff)
      drop-shadow(0 0 0.5px rgba(11, 10, 12, 0.7));
  }

  .backed-diamond::before {
    content: '';
    position: absolute;
    inset: 12%;
    background: #ffffff;
    transform: rotate(45deg);
    z-index: 0;
  }

  .backed-diamond .icon-svg {
    position: relative;
    z-index: 1;
  }

  .clan-halo {
    color: #0b0a0c;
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
