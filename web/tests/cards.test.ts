import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { artUrlForCard, cardBackUrl, createCardAssets, frameUrlForCard, type KrcgCard } from '@krcg/vtes-card/core'
import { render } from 'svelte/server'
import { afterEach, describe, expect, it, vi } from 'vitest'
import Card from '../src/components/cards/Card.svelte'
import { CARD_ASSETS, ENGINE_SERVER_URL } from '../src/lib/config'
import { setLocale } from '../src/lib/i18n'

afterEach(() => {
  vi.unstubAllEnvs()
  vi.resetModules()
})

describe('zvtes-web card asset configuration', () => {
  it('defaults ENGINE_SERVER_URL to https://engine.krcg.org/v3 and honors VITE_ENGINE_SERVER', async () => {
    expect(ENGINE_SERVER_URL).toBe('https://engine.krcg.org/v3')

    vi.stubEnv('VITE_ENGINE_SERVER', 'http://127.0.0.1:8040/v3/')
    vi.resetModules()
    const mod = await import('../src/lib/config')
    expect(mod.ENGINE_SERVER_URL).toBe('http://127.0.0.1:8040/v3')
  })

  it('defaults CARD_ASSETS to https://static.krcg.org', () => {
    expect(CARD_ASSETS.staticBaseUrl).toBe('https://static.krcg.org')
    expect(CARD_ASSETS.frameBaseUrl).toBe('https://static.krcg.org/frame')
    expect(CARD_ASSETS.iconBaseUrl).toBe('https://static.krcg.org/svg/icon')
    expect(CARD_ASSETS.artBaseUrl).toBe('https://static.krcg.org/art')
    expect(CARD_ASSETS.svgBaseUrl).toBe('https://static.krcg.org/svg')
    expect(cardBackUrl(true, CARD_ASSETS)).toBe(
      'https://static.krcg.org/card/cardbackcrypt.webp',
    )
    expect(cardBackUrl(false, CARD_ASSETS)).toBe(
      'https://static.krcg.org/card/cardbacklibrary.webp',
    )
    expect(
      frameUrlForCard({ kind: 'Crypt', clan: 'Brujah', types: ['Vampire'] }, CARD_ASSETS),
    ).toBe('https://static.krcg.org/frame/crypt_brujah.webp')
    expect(
      artUrlForCard({ url: 'https://static.krcg.org/card/theobellg2.jpg' }, CARD_ASSETS),
    ).toEqual({
      url: 'https://static.krcg.org/art/theobellg2.webp',
      preCropped: true,
    })
  })

  it('honors VITE_* overrides including empty VITE_ART_BASE_URL scan fallback', async () => {
    vi.stubEnv('VITE_KRCG_STATIC', 'http://127.0.0.1:8080/')
    vi.stubEnv('VITE_FRAME_BASE_URL', 'http://127.0.0.1:8080/custom-frames/')
    vi.stubEnv('VITE_ICON_BASE_URL', 'http://127.0.0.1:8080/custom-icons/')
    vi.stubEnv('VITE_ART_BASE_URL', '')
    vi.resetModules()

    const mod = await import('../src/lib/config')
    expect(mod.CARD_ASSETS).toEqual(
      createCardAssets({
        staticBaseUrl: 'http://127.0.0.1:8080',
        frameBaseUrl: 'http://127.0.0.1:8080/custom-frames',
        iconBaseUrl: 'http://127.0.0.1:8080/custom-icons',
        artBaseUrl: '',
      }),
    )
    expect(
      artUrlForCard({ url: 'https://static.krcg.org/card/theobellg2.jpg' }, mod.CARD_ASSETS),
    ).toEqual({
      url: 'https://static.krcg.org/card/theobellg2.jpg',
      preCropped: false,
    })
  })
})

describe('Card.svelte unified live-override styling', () => {
  afterEach(() => {
    setLocale('en', { persist: false })
  })

  const THEO: KrcgCard = {
    id: 201362,
    printed_name: 'Theo Bell',
    kind: 'Crypt',
    url: 'https://static.krcg.org/card/theobellg2.jpg',
    types: ['Vampire'],
    clan: 'Brujah',
    capacity: 7,
    group: '2',
    disciplines: ['cel', 'dom', 'POT', 'pre'],
    text: 'Camarilla. +1 strength.',
  }

  const STRAY: KrcgCard = {
    id: 102065,
    printed_name: 'Underbridge Stray',
    kind: 'Library',
    url: 'https://static.krcg.org/card/underbridgestray.jpg',
    types: ['Ally'],
    cost: { type: 'Blood', value: 1 },
    discipline_requirement: { type: 'Mono', disciplines: ['ani'] },
    text: '[ani] Animal with 1 life. 0 strength, 0 bleed.\n[ANI] As above, but this ally has 2 life and 1 strength.',
  }

  it('renders localized modified-capacity and gained/upgraded-discipline tooltips', () => {
    setLocale('en', { persist: false })
    const enHtml = render(Card, {
      props: {
        card: THEO,
        width: 244,
        loupe: true,
        capacity: 9,
        disciplines: [
          { discipline: 'cel', superior: true },
          { discipline: 'dom', superior: false },
          { discipline: 'for', superior: false },
          { discipline: 'pot', superior: true },
          { discipline: 'pre', superior: false },
        ],
      },
    }).body
    expect(enHtml).toContain('is-modified')
    expect(enHtml).toContain('title="Capacity 9 (printed 7)"')
    expect(enHtml).toContain('title="Celerity (Superior, upgraded)"')
    expect(enHtml).toContain('title="Fortitude (Inferior, gained)"')

    setLocale('fr', { persist: false })
    const frHtml = render(Card, {
      props: {
        card: THEO,
        width: 244,
        loupe: true,
        capacity: 9,
        disciplines: [
          { discipline: 'cel', superior: true },
          { discipline: 'for', superior: false },
        ],
      },
    }).body
    expect(frHtml).toContain('title="Capacité 9 (imprimée 7)"')
    expect(frHtml).toContain('title="Célérité (Supérieure, améliorée)"')
    expect(frHtml).toContain(`title="Force d'âme (Inférieure, gagnée)"`)
  })

  it('renders [ANI] Underbridge Stray active-mode cue and inline strength override in Loupe only', () => {
    const supMode = {
      index: 1,
      line: 1,
      disciplines: [{ discipline: 'ani', superior: true }],
    }

    setLocale('en', { persist: false })
    const loupeHtml = render(Card, {
      props: {
        card: STRAY,
        width: 244,
        loupe: true,
        blood: 2,
        strength: 1,
        mode: supMode,
      },
    }).body
    expect(loupeHtml).toContain('para-mode-active')
    expect(loupeHtml).toContain('para-mode-inactive')
    expect(loupeHtml).toContain('live-stat-override')
    expect(loupeHtml).toContain('1 strength')

    const tableHtml = render(Card, {
      props: {
        card: STRAY,
        width: 96,
        loupe: false,
        blood: 2,
        strength: 1,
        mode: supMode,
      },
    }).body
    expect(tableHtml).not.toContain('para-mode-active')
    expect(tableHtml).not.toContain('para-mode-inactive')
    expect(tableHtml).not.toContain('live-stat-override')
  })

  it('renders tabletop counter badges for Nightmare and sibling counted markers with localized tooltips', () => {
    setLocale('en', { persist: false })
    const enHtml = render(Card, {
      props: {
        card: THEO,
        width: 96,
        loupe: false,
        blood: 5,
        minionKind: 'vampire',
        markers: [
          { kind: 'nightmare', n: 2 },
          { kind: 'corruption', seat: 0, n: 2 },
          { kind: 'corruption', seat: 1, n: 1 },
          { kind: 'disease' },
          { kind: 'effect', n: 3 },
        ],
      },
    }).body
    expect(enHtml).toContain('class="live-blood')
    expect(enHtml).toContain('class="live-marker-counters')
    expect(enHtml).toContain('data-marker="nightmare"')
    expect(enHtml).toContain('title="Nightmare: 2"')
    expect(enHtml).toContain('data-marker="corruption"')
    expect(enHtml).toContain('title="Corruption (A): 2 · Corruption (B): 1"')
    expect(enHtml).toContain('>3</span>')
    expect(enHtml).not.toContain('data-marker="disease"')
    expect(enHtml).not.toContain('data-marker="effect"')
    expect(enHtml).not.toContain('live-marker-more')

    setLocale('fr', { persist: false })
    const frHtml = render(Card, {
      props: {
        card: THEO,
        width: 72,
        loupe: false,
        blood: 4,
        minionKind: 'vampire',
        markers: [
          { kind: 'nightmare', n: 1 },
          { kind: 'burn_counters', n: 2 },
          { kind: 'hostage', n: 1 },
          { kind: 'seduction_counters', n: 3 },
        ],
      },
    }).body
    expect(frHtml).toContain('title="Cauchemar\u00a0: 1"')
    expect(frHtml).toContain('title="Compteurs brûlure\u00a0: 2"')
    expect(frHtml).toContain('live-marker-more')
    expect(frHtml).toContain('+2')
    expect(frHtml).toContain('title="Otage\u00a0: 1 · Compteurs séduction\u00a0: 3"')
  })

  it('omits tabletop marker badges in Loupe, face-down, or for uncounted/zero markers and stays clear of .live-blood', () => {
    setLocale('en', { persist: false })
    const loupeHtml = render(Card, {
      props: {
        card: THEO,
        width: 244,
        loupe: true,
        blood: 5,
        markers: [{ kind: 'nightmare', n: 2 }],
      },
    }).body
    expect(loupeHtml).not.toContain('live-marker-counters')
    expect(loupeHtml).toContain('loupe-badges')
    expect(loupeHtml).toContain('Nightmare 2')

    const faceDownHtml = render(Card, {
      props: {
        card: THEO,
        width: 96,
        faceDown: true,
        markers: [{ kind: 'nightmare', n: 2 }],
      },
    }).body
    expect(faceDownHtml).not.toContain('live-marker-counters')

    const uncountedHtml = render(Card, {
      props: {
        card: THEO,
        width: 96,
        blood: 5,
        markers: [
          { kind: 'red_list_mark', seat: 1 },
          { kind: 'torture', n: 0 },
          { kind: 'effect', n: 2 },
        ],
      },
    }).body
    expect(uncountedHtml).not.toContain('live-marker-counters')

    const cardSource = readFileSync(
      fileURLToPath(new URL('../src/components/cards/Card.svelte', import.meta.url)),
      'utf8',
    )
    const bloodBlock = cardSource.match(/\.live-blood\s*\{[^}]+\}/)?.[0] ?? ''
    const markersBlock = cardSource.match(/\.live-marker-counters\s*\{[^}]+\}/)?.[0] ?? ''
    const badgeBlock = cardSource.match(/\.live-marker-badge\s*\{[^}]+\}/)?.[0] ?? ''
    expect(bloodBlock).toContain('top: 11%;')
    expect(bloodBlock).toContain('height: max(20px, 26cqw);')
    expect(bloodBlock).toContain('border-radius: 999px;')
    expect(markersBlock).toContain('top: calc(11% + max(20px, 26cqw) + 3px);')
    expect(badgeBlock).toContain('border-radius: 3px;')
    expect(badgeBlock).toContain('border: 1px solid #f2b950;')
  })
})
