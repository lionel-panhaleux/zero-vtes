import { createCardAssets, type CardAssetConfig } from '@krcg/vtes-card/core'
import { DEFAULT_SERVER_URL } from '@krcg/zvtes-client'

export const ENGINE_SERVER_URL =
  (import.meta.env.VITE_ENGINE_SERVER as string | undefined)?.replace(/\/+$/, '') ||
  DEFAULT_SERVER_URL

export const KRCG_API_URL =
  (import.meta.env.VITE_KRCG_API as string | undefined)?.replace(/\/+$/, '') ||
  'https://api.krcg.org'

export const KRCG_STATIC_URL =
  (import.meta.env.VITE_KRCG_STATIC as string | undefined)?.replace(/\/+$/, '') ||
  'https://static.krcg.org'

const envFrameBase = (import.meta.env.VITE_FRAME_BASE_URL as string | undefined)?.replace(/\/+$/, '')
const envIconBase = (import.meta.env.VITE_ICON_BASE_URL as string | undefined)?.replace(/\/+$/, '')
const envArtBase = import.meta.env.VITE_ART_BASE_URL as string | undefined

export const CARD_ASSETS: CardAssetConfig = createCardAssets({
  staticBaseUrl: KRCG_STATIC_URL,
  ...(envFrameBase ? { frameBaseUrl: envFrameBase } : {}),
  ...(envIconBase ? { iconBaseUrl: envIconBase } : {}),
  ...(envArtBase !== undefined ? { artBaseUrl: envArtBase.replace(/\/+$/, '') } : {}),
})

export const CLIENT_TAG = 'zvtes-web 0.1.0'
