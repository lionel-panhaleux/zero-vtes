<script lang="ts">
  import {
    cardTypeSvgUrl,
    clanSvgUrl,
    disciplineSvgUrl,
    iconSvgUrl,
    isImbuedVirtue,
  } from '../../lib/cards/assets'
  import { fetchKrcgSvg, getCachedSvg, type ParsedSvg } from '../../lib/cards/svgCache'

  interface Props {
    kind: 'disc' | 'clan' | 'type' | 'directed' | 'flight' | 'merged' | 'adv' | 'burn'
    code?: string
    superior?: boolean
    size?: string
    backed?: boolean
    halo?: boolean
    title?: string
  }

  let {
    kind,
    code = '',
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

  let url = $derived.by((): string | null => {
    if (isFlight) return null
    if (kind === 'disc') return disciplineSvgUrl(code, superior)
    if (kind === 'clan') return code ? clanSvgUrl(code) : null
    if (kind === 'type') return code ? cardTypeSvgUrl(code) : null
    if (kind === 'adv' || kind === 'burn' || kind === 'merged') return iconSvgUrl(kind)
    return null
  })

  let tightenSquare = $derived(
    (kind === 'disc' && !superior && !isVirtue) || kind === 'type',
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

{#if kind === 'directed'}
  <span class="directed-wrap" title={title || 'Directed action'} aria-label="Directed">
    <svg viewBox="0 0 100 100" class="directed-svg" aria-hidden="true">
      <circle cx="50" cy="50" r="45" fill="#ffffff" stroke="#0b0a0c" stroke-width="8" />
      <text
        x="50"
        y="72"
        text-anchor="middle"
        fill="#0b0a0c"
        font-family="Georgia, 'Times New Roman', serif"
        font-weight="700"
        font-size="66"
      >D</text>
    </svg>
  </span>
{:else if isFlight}
  <span class="icon-wrap" style:width={size} style:height={size} title={title || 'Flight'}>
    <svg viewBox="0 0 100 100" class="icon-svg" aria-hidden="true">
      <circle cx="50" cy="50" r="46" fill="#ffffff" stroke="#0b0a0c" stroke-width="5" />
      <path
        d="M16 62 C26 30, 52 20, 84 26 C68 38, 60 48, 56 64 C48 54, 34 52, 16 62 Z M28 74 C40 62, 58 60, 78 66 C62 72, 46 78, 28 74 Z"
        fill="#0b0a0c"
      />
    </svg>
  </span>
{:else if parsed}
  <span
    class="icon-wrap"
    class:backed-circle={backed && isVirtue}
    class:backed-square={backed && !isVirtue && !superior && (kind === 'disc' || kind === 'type')}
    class:backed-diamond={backed && !isVirtue && superior && kind === 'disc'}
    class:clan-halo={halo && kind === 'clan'}
    style:width={size}
    style:height={size}
    title={title || code}
  >
    <svg viewBox={parsed.viewBox} class="icon-svg" aria-hidden="true">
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
  .directed-wrap {
    display: inline-block;
    width: 0.96em;
    height: 0.96em;
    vertical-align: -0.12em;
    margin: 0 0.06em;
    line-height: 0;
  }

  .directed-svg {
    display: block;
    width: 100%;
    height: 100%;
  }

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

  .backed-square {
    background: #ffffff;
    color: #0b0a0c;
    border-radius: 1px;
    padding: 0.05em;
    box-shadow: 0 0 0 0.5px rgba(11, 10, 12, 0.7);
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
