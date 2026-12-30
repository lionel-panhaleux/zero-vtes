// @vitest-environment happy-dom
import { tick } from 'svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  ADV_VIEWBOX,
  clearCardCatalog,
  clearSvgCache,
  setCardCatalog,
  TIGHT_SQUARE_VIEWBOX,
  type KrcgCard,
} from '../src/element'

const THEO_BELL: KrcgCard = {
  id: 201362,
  printed_name: 'Theo Bell',
  suffix: 'G2',
  kind: 'Crypt',
  url: 'https://static.krcg.org/card/theobellg2.jpg',
  types: ['Vampire'],
  clan: 'Brujah',
  capacity: 7,
  group: '2',
  disciplines: ['cel', 'dom', 'pre', 'POT'],
  text: 'Camarilla: Theo may enter combat with any minion controlled by another Methuselah as a (D) action.',
  artists: ['John Van Fleet'],
  i18n: {
    fr: {
      name: 'Théo Bell',
      text: 'Camarilla : Théo peut entrer en combat avec un serviteur.',
    },
  },
}

const AID_FROM_BATS: KrcgCard = {
  id: 100029,
  printed_name: 'Aid from Bats',
  kind: 'Library',
  url: 'https://static.krcg.org/card/aidfrombats.jpg',
  types: ['Combat'],
  text: '[ani] Strike: 1R damage, with 1 optional maneuver.\n[ANI] As above, with 1 optional press.',
  discipline_requirement: { type: 'Mono', disciplines: ['ani'] },
  cost: { type: 'Blood', value: 1 },
  artists: ['Eric Lofgren'],
  i18n: {
    fr: {
      name: 'Aide des chauves-souris',
      text: '[ani] Frapper à toute portée : 1 point de dégâts.',
    },
  },
}

beforeEach(() => {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: string | URL) => {
      const url = String(input)
      if (url.endsWith('.svg')) {
        return new Response('<svg viewBox="-10 0 1010 1000"><circle r="10"/></svg>', {
          status: 200,
        })
      }
      if (url.endsWith('vtes.json')) {
        const cards = url.startsWith('https://second.example.org/')
          ? [{ ...THEO_BELL, printed_name: 'Second Origin Card' }]
          : [THEO_BELL, AID_FROM_BATS]
        return new Response(JSON.stringify(cards), {
          status: 200,
          headers: { 'content-type': 'application/json' },
        })
      }
      return new Response('', { status: 404 })
    }),
  )
})

afterEach(() => {
  document.body.innerHTML = ''
  clearCardCatalog()
  clearSvgCache()
  vi.unstubAllGlobals()
})

describe('<vtes-card> custom element', () => {
  it('registers <vtes-card> and renders a crypt card with overrides, i18n, and default footer', async () => {
    expect(customElements.get('vtes-card')).toBeDefined()

    const el = document.createElement('vtes-card') as HTMLElement & {
      card: KrcgCard | null
      capacity: number | null
      disciplines: Array<{ code: string; superior: boolean; gained?: boolean }> | null
    }
    el.setAttribute('width', '244')
    el.card = THEO_BELL
    document.body.appendChild(el)
    await tick()

    const shadow = el.shadowRoot
    expect(shadow).not.toBeNull()
    expect(shadow!.querySelector('.title-text')?.textContent).toBe('Theo Bell')
    expect(shadow!.querySelector('.capacity-num')?.textContent).toBe('7')
    expect(shadow!.querySelector('.crypt-group')?.textContent).toBe('2')
    expect(shadow!.querySelector('.layer-frame')?.getAttribute('src')).toBe(
      'https://static.krcg.org/frame/crypt_brujah.webp',
    )
    expect(shadow!.querySelector('.art-img')?.getAttribute('src')).toBe(
      'https://static.krcg.org/art/theobellg2.webp',
    )
    expect(shadow!.querySelector('.footer-illus')?.textContent?.trim()).toBe(
      'Illus. John Van Fleet',
    )
    expect(shadow!.querySelector('.footer-copy')?.textContent).toBe(
      '© Paradox Interactive AB',
    )
    const shadowCss = Array.from(shadow!.querySelectorAll('style'))
      .map((s) => s.textContent ?? '')
      .join('\n')
    expect(shadowCss).toContain('.card-face-frame')
    expect(shadowCss).toContain('.icon-wrap')

    // Live capacity + gained discipline overrides.
    el.capacity = 9
    el.disciplines = [
      { code: 'cel', superior: false, gained: false },
      { code: 'for', superior: true, gained: true },
    ]
    await tick()
    expect(shadow!.querySelector('.capacity-num')?.textContent).toBe('9')
    expect(shadow!.querySelectorAll('.disc-item.disc-gained')).toHaveLength(1)

    // Localization + no-footer toggle.
    el.setAttribute('lang', 'fr')
    el.setAttribute('no-footer', '')
    await tick()
    expect(shadow!.querySelector('.title-text')?.textContent).toBe('Théo Bell')
    expect(shadow!.querySelector('.card-footer')).toBeNull()
  })

  it('resolves by name/card-id, supports face-down, miniature detail, static-base, and slot overlays', async () => {
    setCardCatalog([THEO_BELL, AID_FROM_BATS], 'https://cdn.example.org/data/v5/vtes.json')

    const el = document.createElement('vtes-card')
    el.setAttribute('name', 'Aid from Bats')
    el.setAttribute('width', '120')
    el.setAttribute('static-base', 'https://cdn.example.org')
    const badge = document.createElement('span')
    badge.className = 'my-counter'
    badge.textContent = '3'
    el.appendChild(badge)
    document.body.appendChild(el)
    await tick()

    const shadow = el.shadowRoot!
    expect(shadow.querySelector('.title-text')?.textContent).toBe('Aid from Bats')
    expect(shadow.querySelector('.vtes-card-face')?.classList.contains('is-miniature')).toBe(true)
    expect(shadow.querySelector('.layer-frame')?.getAttribute('src')).toBe(
      'https://cdn.example.org/frame/lib_combat.webp',
    )
    expect(shadow.querySelector('.art-img')?.getAttribute('src')).toBe(
      'https://cdn.example.org/art/aidfrombats.webp',
    )
    expect(shadow.querySelector('.vtes-slot-overlay slot')).not.toBeNull()

    // Explicit detail="full" overrides width < 175.
    el.setAttribute('detail', 'full')
    await tick()
    expect(shadow.querySelector('.vtes-card-face')?.classList.contains('is-miniature')).toBe(false)

    // Face-down crypt vs library card backs.
    el.setAttribute('face-down', '')
    el.setAttribute('crypt-back', '')
    await tick()
    expect(shadow.querySelector('.card-back-img')?.getAttribute('src')).toBe(
      'https://cdn.example.org/card/cardbackcrypt.webp',
    )
  })

  it('lazily fetches vtes.json and isolates catalogs across static-base origins', async () => {
    // Seed the default static.krcg.org catalog with a different card name to
    // prove a custom static-base fetches its own origin instead of leaking it.
    setCardCatalog([{ ...THEO_BELL, printed_name: 'Default Origin Card' }])

    const el = document.createElement('vtes-card')
    el.setAttribute('card-id', '201362')
    el.setAttribute('static-base', 'https://lazy.example.org')
    document.body.appendChild(el)
    await vi.waitFor(() => {
      expect(el.shadowRoot?.querySelector('.title-text')?.textContent).toBe('Theo Bell')
    })

    // Switching static-base to an uncached origin drops the previous catalog
    // and refetches.
    el.setAttribute('static-base', 'https://second.example.org')
    await vi.waitFor(() => {
      expect(el.shadowRoot?.querySelector('.title-text')?.textContent).toBe(
        'Second Origin Card',
      )
    })
  })

  it('localizes side-column card-type labels in CardFace only when localized card text exists', async () => {
    const political: KrcgCard = {
      id: 100038,
      printed_name: 'Alastor',
      kind: 'Library',
      url: 'https://static.krcg.org/card/alastor.jpg',
      types: ['Political Action'],
      text: 'Requires a justicar or Inner Circle member.',
      i18n: {
        fr: { name: 'Alastor', text: 'Requiert un justicar ou un membre du Cercle intérieur.' },
        es: { name: 'Alastor', text: 'Requiere a un justicar o miembro del Círculo Interior.' },
        pt: { name: 'Alastor', text: 'Requer um justicar ou membro do Círculo Interno.' },
        it: { name: 'Alastor', text: '' },
      },
    }

    const el = document.createElement('vtes-card') as HTMLElement & { card: KrcgCard | null }
    el.setAttribute('width', '244')
    el.card = political
    document.body.appendChild(el)
    await tick()

    const shadow = el.shadowRoot!
    const sideLines = () =>
      Array.from(shadow.querySelectorAll('.lib-type-text > span:not(.vote-sub)')).map(
        (s) => s.textContent,
      )
    const voteSub = () => shadow.querySelector('.vote-sub')?.textContent ?? null

    expect(sideLines()).toEqual(['POLITICAL', 'ACTION'])
    expect(voteSub()).toBe('1 Vote')

    el.setAttribute('lang', 'fr')
    await tick()
    expect(sideLines()).toEqual(['ACTION', 'POLITIQUE'])
    expect(voteSub()).toBe('1 voix')

    el.setAttribute('lang', 'es')
    await tick()
    expect(sideLines()).toEqual(['ACCIÓN', 'POLÍTICA'])
    expect(voteSub()).toBe('1 voto')

    el.setAttribute('lang', 'pt-BR')
    await tick()
    expect(sideLines()).toEqual(['AÇÃO', 'POLÍTICA'])
    expect(voteSub()).toBe('1 Voto')

    // Empty localized text for 'it' falls back to English card text and
    // English side-column labels.
    el.setAttribute('lang', 'it')
    await tick()
    expect(sideLines()).toEqual(['POLITICAL', 'ACTION'])
    expect(voteSub()).toBe('1 Vote')
  })

  it('renders unified warm-amber cues for modified capacity, gained/upgraded disciplines, and Loupe-only ally mode/stat overrides', async () => {
    const stray: KrcgCard = {
      id: 102065,
      printed_name: 'Underbridge Stray',
      kind: 'Library',
      url: 'https://static.krcg.org/card/underbridgestray.jpg',
      types: ['Ally'],
      cost: { type: 'Blood', value: 1 },
      discipline_requirement: { type: 'Mono', disciplines: ['ani'] },
      text: '[ani] Animal with 1 life. 0 strength, 0 bleed.\n[ANI] As above, but this ally has 2 life and 1 strength.',
    }

    const vampEl = document.createElement('vtes-card') as HTMLElement & {
      card: KrcgCard | null
      capacity: number | null
      disciplines: Array<{ code: string; superior: boolean; gained?: boolean; upgraded?: boolean }> | null
    }
    vampEl.setAttribute('width', '244')
    vampEl.card = THEO_BELL
    document.body.appendChild(vampEl)
    await tick()

    const vShadow = vampEl.shadowRoot!
    expect(vShadow.querySelector('.capacity-num-slot.is-modified')).toBeNull()
    expect(vShadow.querySelector('.capacity-num-slot')?.getAttribute('title')).toBe('Capacity 7')

    vampEl.capacity = 9
    vampEl.disciplines = [
      { code: 'cel', superior: false, gained: false, upgraded: false },
      { code: 'pot', superior: true, gained: true, upgraded: true },
      { code: 'for', superior: false, gained: true, upgraded: false },
    ]
    await tick()
    const capSlot = vShadow.querySelector('.capacity-num-slot')
    expect(capSlot?.classList.contains('is-modified')).toBe(true)
    expect(capSlot?.getAttribute('title')).toBe('Capacity 9 (printed 7)')
    const gainedItems = Array.from(vShadow.querySelectorAll('.disc-item.disc-gained'))
    expect(gainedItems).toHaveLength(2)
    expect(gainedItems.map((n) => n.getAttribute('title'))).toEqual([
      'POT (upgraded)',
      'for (gained)',
    ])

    const strayEl = document.createElement('vtes-card') as HTMLElement & {
      card: KrcgCard | null
      activeModeLine: number | null
      strength: number | null
      bleed: number | null
    }
    strayEl.setAttribute('width', '244')
    strayEl.setAttribute('detail', 'full')
    strayEl.card = stray
    strayEl.activeModeLine = 1
    strayEl.strength = 1
    document.body.appendChild(strayEl)
    await tick()

    const sShadow = strayEl.shadowRoot!
    const paras = Array.from(sShadow.querySelectorAll('.lib-para:not(.live-stat-override)'))
    expect(paras).toHaveLength(2)
    expect(paras[0]?.classList.contains('para-mode-inactive')).toBe(true)
    expect(paras[1]?.classList.contains('para-mode-active')).toBe(true)
    const statLine = sShadow.querySelector('.live-stat-override')
    expect(statLine?.textContent?.trim()).toBe('1 strength')

    // Miniature tabletop cards never show mode muting or inline stat overrides.
    strayEl.setAttribute('detail', 'miniature')
    await tick()
    expect(sShadow.querySelector('.para-mode-active')).toBeNull()
    expect(sShadow.querySelector('.para-mode-inactive')).toBeNull()
    expect(sShadow.querySelector('.live-stat-override')).toBeNull()
  })

  it('renders the KRCG adv SVG icon instead of literal ADV text and keeps sibling symbol icons legible', async () => {
    const fetchMock = vi.mocked(globalThis.fetch)
    const advVamp: KrcgCard = {
      ...THEO_BELL,
      id: 201363,
      advanced: true,
      text: 'Advanced, Camarilla: Theo may enter combat as a (D) action.\n[MERGED] +1 strength.',
    }
    const burnCard: KrcgCard = {
      ...AID_FROM_BATS,
      id: 100999,
      printed_name: 'Burn Option Test',
      burn_option: true,
    }

    const vampEl = document.createElement('vtes-card') as HTMLElement & { card: KrcgCard | null }
    vampEl.setAttribute('width', '244')
    vampEl.card = advVamp
    document.body.appendChild(vampEl)

    await vi.waitFor(() => {
      expect(vampEl.shadowRoot?.querySelector('.adv-icon svg')).not.toBeNull()
    })

    const vShadow = vampEl.shadowRoot!
    expect(vShadow.querySelector('.adv-tag')).toBeNull()
    expect(vShadow.querySelector('.card-title')?.textContent?.trim()).toBe('Theo Bell')
    const advWrap = vShadow.querySelector('.adv-icon .icon-wrap')
    expect(advWrap?.classList.contains('adv-halo')).toBe(true)
    expect(advWrap?.getAttribute('title')).toBe('Advanced')
    expect(vShadow.querySelector('.adv-icon svg')?.getAttribute('viewBox')).toBe(ADV_VIEWBOX)
    expect(vShadow.querySelector('.adv-icon .adv-halo-group')).not.toBeNull()
    expect(
      fetchMock.mock.calls.some(([url]) => String(url).endsWith('/svg/icon/adv.svg')),
    ).toBe(true)

    // Directed (D) pins dark ink over its white circle; [MERGED] loads
    // merged.svg.
    const directed = vShadow.querySelector('.icon-directed')
    expect(directed).not.toBeNull()
    expect(directed?.querySelector('circle[fill="#ffffff"]')).not.toBeNull()
    expect(
      fetchMock.mock.calls.some(([url]) => String(url).endsWith('/svg/icon/merged.svg')),
    ).toBe(true)

    // Miniature advanced vampires also render the SVG icon with no literal ADV
    // text.
    vampEl.setAttribute('width', '120')
    await tick()
    expect(vShadow.querySelector('.vtes-card-face')?.classList.contains('is-miniature')).toBe(true)
    expect(vShadow.querySelector('.adv-icon svg')).not.toBeNull()
    expect(vShadow.querySelector('.card-title')?.textContent?.trim()).toBe('Theo Bell')

    // Burn option renders backed square with tightened viewBox matching
    // disciplines.
    const burnEl = document.createElement('vtes-card') as HTMLElement & { card: KrcgCard | null }
    burnEl.setAttribute('width', '244')
    burnEl.card = burnCard
    document.body.appendChild(burnEl)

    await vi.waitFor(() => {
      expect(burnEl.shadowRoot?.querySelector('.lib-mid-col [title="Burn option"] svg')).not.toBeNull()
    })

    const burnWrap = burnEl.shadowRoot!.querySelector('.lib-mid-col [title="Burn option"]')
    expect(burnWrap?.classList.contains('backed-square')).toBe(true)
    expect(burnWrap?.querySelector('svg')?.getAttribute('viewBox')).toBe(TIGHT_SQUARE_VIEWBOX)
    expect(
      fetchMock.mock.calls.some(([url]) => String(url).endsWith('/svg/icon/burn.svg')),
    ).toBe(true)
  })
})
