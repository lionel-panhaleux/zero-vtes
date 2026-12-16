import { artUrlForCard, cardBackUrl, createCardAssets, frameUrlForCard } from '@krcg/vtes-card/core'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { CARD_ASSETS, ENGINE_SERVER_URL } from '../src/lib/config'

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
