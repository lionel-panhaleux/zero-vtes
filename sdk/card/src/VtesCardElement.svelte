<svelte:options
  customElement={{
    tag: 'vtes-card',
    shadow: 'open',
    props: {
      cardId: { attribute: 'card-id', type: 'Number' },
      name: { attribute: 'name', type: 'String' },
      width: { attribute: 'width', type: 'Number' },
      faceDown: { attribute: 'face-down', type: 'Boolean' },
      cryptBack: { attribute: 'crypt-back', type: 'Boolean' },
      detail: { attribute: 'detail', type: 'String' },
      lang: { attribute: 'lang', type: 'String' },
      noFooter: { attribute: 'no-footer', type: 'Boolean' },
      footer: { attribute: 'footer', type: 'String' },
      staticBase: { attribute: 'static-base', type: 'String' },
      card: { type: 'Object' },
      disciplines: { type: 'Array' },
      capacity: { type: 'Number' },
      activeModeLine: { attribute: 'active-mode-line', type: 'Number' },
      strength: { type: 'Number' },
      bleed: { type: 'Number' },
      assets: { type: 'Object' },
    },
  }}
/>

<script lang="ts">
  import { createCardAssets, type CardAssetConfig } from './assets'
  import {
    findCardByName,
    getCachedCatalog,
    getCard,
    loadCardCatalog,
    type CardCatalog,
    type CardDetail,
    type CardDiscipline,
    type KrcgCard,
  } from './catalog'
  import CardFace from './CardFace.svelte'

  interface Props {
    cardId?: number | null
    name?: string | null
    width?: number
    faceDown?: boolean
    cryptBack?: boolean
    detail?: CardDetail
    lang?: string | null
    noFooter?: boolean
    footer?: string | null
    staticBase?: string | null
    card?: KrcgCard | null
    disciplines?: readonly CardDiscipline[] | null
    capacity?: number | null
    activeModeLine?: number | null
    strength?: number | null
    bleed?: number | null
    assets?: Partial<CardAssetConfig> | null
  }

  let {
    cardId = null,
    name = null,
    width = 244,
    faceDown = false,
    cryptBack = false,
    detail = 'auto',
    lang = null,
    noFooter = false,
    footer = null,
    staticBase = null,
    card = null,
    disciplines = null,
    capacity = null,
    activeModeLine = null,
    strength = null,
    bleed = null,
    assets = null,
  }: Props = $props()

  let resolvedAssets = $derived(
    createCardAssets({
      ...(staticBase ? { staticBaseUrl: staticBase } : {}),
      ...(assets ?? {}),
    }),
  )

  let loadedCatalog = $state<CardCatalog | null>(null)

  $effect(() => {
    if (card || faceDown || (cardId == null && !name)) return
    const url = resolvedAssets.vtesJsonUrl
    const cached = getCachedCatalog(url)
    if (cached) {
      loadedCatalog = cached
      return
    }
    loadedCatalog = null
    let active = true
    void loadCardCatalog({ url })
      .then((cat) => {
        if (active) loadedCatalog = cat
      })
      .catch(() => {})
    return () => {
      active = false
    }
  })

  let resolvedCatalog = $derived(
    loadedCatalog ?? getCachedCatalog(resolvedAssets.vtesJsonUrl),
  )

  let resolvedCard = $derived.by((): KrcgCard | null => {
    if (card) return card
    if (cardId != null) return getCard(cardId, resolvedCatalog) ?? null
    if (name) return findCardByName(name, resolvedCatalog) ?? null
    return null
  })

  let resolvedFooter = $derived<boolean | string>(
    noFooter ? false : footer ? footer : true,
  )
</script>

<CardFace
  card={resolvedCard}
  {cardId}
  {name}
  width={width || 244}
  {faceDown}
  {cryptBack}
  detail={detail || 'auto'}
  {lang}
  assets={resolvedAssets}
  catalog={resolvedCatalog}
  capacityOverride={capacity}
  disciplinesOverride={disciplines}
  {activeModeLine}
  strengthOverride={strength}
  bleedOverride={bleed}
  footer={resolvedFooter}
>
  {#snippet overlay()}
    <div class="vtes-slot-overlay">
      <slot></slot>
    </div>
  {/snippet}
</CardFace>

<style>
  :host {
    display: inline-flex;
    vertical-align: top;
  }

  .vtes-slot-overlay {
    position: absolute;
    inset: 0;
    z-index: 5;
    pointer-events: none;
  }

  .vtes-slot-overlay :global(::slotted(*)) {
    pointer-events: auto;
  }
</style>
