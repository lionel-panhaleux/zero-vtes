export const BUILD_META_NAME = 'zvtes-build'
export const VERSION_URL = '/version.json'
export const RELOAD_GUARD_KEY = 'zvtes.web.reloadedBuild'
export const DEFAULT_MIN_INTERVAL_MS = 15_000

export type UpdateTrigger = 'lobby-mount' | 'lobby-return' | 'focus'

export type UpdateCheckOutcome =
  | 'disabled'
  | 'throttled'
  | 'current'
  | 'error'
  | 'suppressed'
  | 'reloading'
  | 'available'

export interface StorageLike {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
}

export interface UpdateCheckerOptions {
  currentBuild?: string | null
  versionUrl?: string
  minIntervalMs?: number
  isGameActive: () => boolean
  onUpdateAvailable?: (available: boolean) => void
  fetchImpl?: typeof fetch
  reload?: () => void
  storage?: StorageLike | null
  now?: () => number
}

export interface UpdateChecker {
  readonly currentBuild: string | null
  check(trigger: UpdateTrigger): Promise<UpdateCheckOutcome>
  reloadNow(): void
}

export function readCurrentBuildId(doc?: Pick<Document, 'querySelector'> | null): string | null {
  const target = doc === undefined ? (typeof document !== 'undefined' ? document : null) : doc
  const content = target
    ?.querySelector(`meta[name="${BUILD_META_NAME}"]`)
    ?.getAttribute('content')
    ?.trim()
  return content ? content : null
}

export function parseVersionPayload(data: unknown): string | null {
  if (typeof data !== 'object' || data === null) return null
  const build = (data as { build?: unknown }).build
  if (typeof build !== 'string') return null
  const trimmed = build.trim()
  return trimmed.length > 0 ? trimmed : null
}

function defaultStorage(): StorageLike | null {
  try {
    return typeof sessionStorage !== 'undefined' ? sessionStorage : null
  } catch {
    return null
  }
}

function readGuard(storage: StorageLike | null): string | null {
  if (!storage) return null
  try {
    return storage.getItem(RELOAD_GUARD_KEY)
  } catch {
    return null
  }
}

function writeGuard(storage: StorageLike | null, build: string): void {
  if (!storage) return
  try {
    storage.setItem(RELOAD_GUARD_KEY, build)
  } catch {
    // Ignore storage quota or private-mode failures.
  }
}

export function createUpdateChecker(options: UpdateCheckerOptions): UpdateChecker {
  const currentBuild =
    options.currentBuild !== undefined ? options.currentBuild : readCurrentBuildId()
  const versionUrl = options.versionUrl ?? VERSION_URL
  const minIntervalMs = options.minIntervalMs ?? DEFAULT_MIN_INTERVAL_MS
  const fetchImpl =
    options.fetchImpl ??
    (typeof fetch !== 'undefined' ? fetch.bind(globalThis) : undefined)
  const reload =
    options.reload ??
    (() => {
      if (typeof window !== 'undefined') window.location.reload()
    })
  const storage = options.storage !== undefined ? options.storage : defaultStorage()
  const now = options.now ?? (() => Date.now())

  let lastCheckedAt = -Infinity
  let inflight: Promise<string | null> | null = null

  async function fetchRemoteBuild(): Promise<string | null> {
    if (!fetchImpl) return null
    if (inflight) return inflight
    const run = (async () => {
      try {
        const res = await fetchImpl(versionUrl, { cache: 'no-store' })
        if (!res.ok) return null
        const data: unknown = await res.json()
        return parseVersionPayload(data)
      } catch {
        return null
      } finally {
        inflight = null
      }
    })()
    inflight = run
    return run
  }

  async function check(trigger: UpdateTrigger): Promise<UpdateCheckOutcome> {
    if (!currentBuild) return 'disabled'
    if (trigger === 'focus' && options.isGameActive()) return 'suppressed'

    const ts = now()
    if (trigger === 'focus' && ts - lastCheckedAt < minIntervalMs) {
      return 'throttled'
    }
    lastCheckedAt = ts

    const remoteBuild = await fetchRemoteBuild()
    if (!remoteBuild) return 'error'
    if (remoteBuild === currentBuild) {
      options.onUpdateAvailable?.(false)
      return 'current'
    }

    if (options.isGameActive()) return 'suppressed'

    if (trigger === 'lobby-mount' || trigger === 'lobby-return') {
      if (readGuard(storage) !== remoteBuild) {
        writeGuard(storage, remoteBuild)
        reload()
        return 'reloading'
      }
    }

    options.onUpdateAvailable?.(true)
    return 'available'
  }

  function reloadNow(): void {
    reload()
  }

  return {
    currentBuild,
    check,
    reloadNow,
  }
}
