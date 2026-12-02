export const ENGINE_SERVER_URL =
  (import.meta.env.VITE_ENGINE_SERVER as string | undefined)?.replace(/\/+$/, '') ||
  'https://engine.krcg.org'

export const KRCG_API_URL =
  (import.meta.env.VITE_KRCG_API as string | undefined)?.replace(/\/+$/, '') ||
  'https://api.krcg.org'

export const KRCG_STATIC_URL =
  (import.meta.env.VITE_KRCG_STATIC as string | undefined)?.replace(/\/+$/, '') ||
  'https://static.krcg.org'

export const FRAME_BASE_URL =
  (import.meta.env.VITE_FRAME_BASE_URL as string | undefined)?.replace(/\/+$/, '') ||
  '/frames'

export const ICON_BASE_URL =
  (import.meta.env.VITE_ICON_BASE_URL as string | undefined)?.replace(/\/+$/, '') ||
  '/icons'

/**
 * Optional pre-cropped art dataset base URL (e.g. `https://static.krcg.org/art`).
 * When empty, Layer 0 aligns and clips the standard `static.krcg.org/card/*.jpg`
 * scan behind the transparent frame window (`docs/web-ui.md` §3).
 */
export const ART_BASE_URL =
  (import.meta.env.VITE_ART_BASE_URL as string | undefined)?.replace(/\/+$/, '') ||
  ''

export const CLIENT_TAG = 'zvtes-web 0.1.0'
