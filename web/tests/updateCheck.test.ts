import { describe, expect, it, vi } from 'vitest'
import {
  BUILD_META_NAME,
  RELOAD_GUARD_KEY,
  createUpdateChecker,
  parseVersionPayload,
  readCurrentBuildId,
  type StorageLike,
} from '../src/lib/updateCheck'

function memoryStorage(initial: Record<string, string> = {}): StorageLike {
  const map = new Map<string, string>(Object.entries(initial))
  return {
    getItem: (k) => map.get(k) ?? null,
    setItem: (k, v) => {
      map.set(k, v)
    },
  }
}

function jsonResponse(body: unknown, ok = true): Response {
  return {
    ok,
    json: async () => body,
  } as unknown as Response
}

describe('updateCheck helpers', () => {
  it('parses valid build stamps and rejects malformed payloads', () => {
    expect(parseVersionPayload({ build: 'abc12345' })).toBe('abc12345')
    expect(parseVersionPayload({ build: '  deadbeef  ' })).toBe('deadbeef')
    expect(parseVersionPayload({ build: '' })).toBeNull()
    expect(parseVersionPayload({ build: '   ' })).toBeNull()
    expect(parseVersionPayload({ build: 42 })).toBeNull()
    expect(parseVersionPayload({})).toBeNull()
    expect(parseVersionPayload(null)).toBeNull()
    expect(parseVersionPayload('<html></html>')).toBeNull()
  })

  it('reads build id from meta tag and returns null when absent or blank', () => {
    const withMeta = {
      querySelector: (sel: string) =>
        sel === `meta[name="${BUILD_META_NAME}"]`
          ? ({ getAttribute: () => '0123456789abcdef' } as unknown as Element)
          : null,
    }
    const emptyMeta = {
      querySelector: () => ({ getAttribute: () => '   ' } as unknown as Element),
    }
    const noMeta = { querySelector: () => null }

    expect(readCurrentBuildId(withMeta)).toBe('0123456789abcdef')
    expect(readCurrentBuildId(emptyMeta)).toBeNull()
    expect(readCurrentBuildId(noMeta)).toBeNull()
    expect(readCurrentBuildId(null)).toBeNull()
  })
})

describe('createUpdateChecker', () => {
  it('is disabled in dev mode when no current build stamp exists', async () => {
    const fetchImpl = vi.fn<typeof fetch>()
    const reload = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: null,
      isGameActive: () => false,
      fetchImpl,
      reload,
      storage: memoryStorage(),
    })

    expect(await checker.check('lobby-mount')).toBe('disabled')
    expect(fetchImpl).not.toHaveBeenCalled()
    expect(reload).not.toHaveBeenCalled()
  })

  it('returns current without reloading when remote build matches current build', async () => {
    const fetchImpl = vi.fn<typeof fetch>().mockResolvedValue(jsonResponse({ build: 'build-a' }))
    const reload = vi.fn()
    const onUpdateAvailable = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: 'build-a',
      isGameActive: () => false,
      onUpdateAvailable,
      fetchImpl,
      reload,
      storage: memoryStorage(),
    })

    expect(await checker.check('lobby-mount')).toBe('current')
    expect(fetchImpl).toHaveBeenCalledWith('/version.json', { cache: 'no-store' })
    expect(reload).not.toHaveBeenCalled()
    expect(onUpdateAvailable).toHaveBeenCalledWith(false)
  })

  it('auto-reloads once on lobby entry when stale and falls back to pill if reload guard matches', async () => {
    const storage = memoryStorage()
    const fetchImpl = vi.fn<typeof fetch>().mockResolvedValue(jsonResponse({ build: 'build-b' }))
    const reload = vi.fn()
    const onUpdateAvailable = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: 'build-a',
      isGameActive: () => false,
      onUpdateAvailable,
      fetchImpl,
      reload,
      storage,
    })

    expect(await checker.check('lobby-mount')).toBe('reloading')
    expect(reload).toHaveBeenCalledTimes(1)
    expect(storage.getItem(RELOAD_GUARD_KEY)).toBe('build-b')
    expect(onUpdateAvailable).not.toHaveBeenCalled()

    // Same stale build after a cached reload falls back to the quiet pill instead of looping.
    expect(await checker.check('lobby-return')).toBe('available')
    expect(reload).toHaveBeenCalledTimes(1)
    expect(onUpdateAvailable).toHaveBeenCalledWith(true)

    // A newer build clears the old guard and auto-reloads once.
    fetchImpl.mockResolvedValueOnce(jsonResponse({ build: 'build-c' }))
    expect(await checker.check('lobby-return')).toBe('reloading')
    expect(reload).toHaveBeenCalledTimes(2)
    expect(storage.getItem(RELOAD_GUARD_KEY)).toBe('build-c')
  })

  it('offers the reload pill on lobby tab focus without auto-reloading and throttles rapid focus checks', async () => {
    let clock = 100_000
    const fetchImpl = vi.fn<typeof fetch>().mockResolvedValue(jsonResponse({ build: 'build-b' }))
    const reload = vi.fn()
    const onUpdateAvailable = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: 'build-a',
      minIntervalMs: 15_000,
      now: () => clock,
      isGameActive: () => false,
      onUpdateAvailable,
      fetchImpl,
      reload,
      storage: memoryStorage(),
    })

    expect(await checker.check('focus')).toBe('available')
    expect(reload).not.toHaveBeenCalled()
    expect(onUpdateAvailable).toHaveBeenCalledWith(true)
    expect(fetchImpl).toHaveBeenCalledTimes(1)

    // Within cooldown: focus is throttled, but returning from a game still checks immediately.
    clock += 5_000
    expect(await checker.check('focus')).toBe('throttled')
    expect(fetchImpl).toHaveBeenCalledTimes(1)

    expect(await checker.check('lobby-return')).toBe('reloading')
    expect(fetchImpl).toHaveBeenCalledTimes(2)
    expect(reload).toHaveBeenCalledTimes(1)
  })

  it('suppresses update checks and reloads during an active game, then auto-reloads on return to lobby', async () => {
    let inGame = true
    const fetchImpl = vi.fn<typeof fetch>().mockResolvedValue(jsonResponse({ build: 'build-b' }))
    const reload = vi.fn()
    const onUpdateAvailable = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: 'build-a',
      isGameActive: () => inGame,
      onUpdateAvailable,
      fetchImpl,
      reload,
      storage: memoryStorage(),
    })

    expect(await checker.check('focus')).toBe('suppressed')
    expect(fetchImpl).not.toHaveBeenCalled()
    expect(reload).not.toHaveBeenCalled()
    expect(onUpdateAvailable).not.toHaveBeenCalled()

    inGame = false
    expect(await checker.check('lobby-return')).toBe('reloading')
    expect(fetchImpl).toHaveBeenCalledTimes(1)
    expect(reload).toHaveBeenCalledTimes(1)
  })

  it('suppresses an in-flight lobby check if a game starts before the fetch resolves', async () => {
    let inGame = false
    let resolveFetch!: (res: Response) => void
    const fetchImpl = vi.fn<typeof fetch>(
      () =>
        new Promise<Response>((resolve) => {
          resolveFetch = resolve
        }),
    )
    const reload = vi.fn()
    const onUpdateAvailable = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: 'build-a',
      isGameActive: () => inGame,
      onUpdateAvailable,
      fetchImpl,
      reload,
      storage: memoryStorage(),
    })

    const pending = checker.check('lobby-mount')
    inGame = true
    resolveFetch(jsonResponse({ build: 'build-b' }))

    expect(await pending).toBe('suppressed')
    expect(reload).not.toHaveBeenCalled()
    expect(onUpdateAvailable).not.toHaveBeenCalled()
  })

  it('silently ignores network and HTTP errors and supports manual reloadNow', async () => {
    const fetchImpl = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(jsonResponse({ build: 'build-b' }, false))
      .mockRejectedValueOnce(new Error('offline'))
    const reload = vi.fn()
    const checker = createUpdateChecker({
      currentBuild: 'build-a',
      isGameActive: () => false,
      fetchImpl,
      reload,
      storage: memoryStorage(),
    })

    expect(await checker.check('lobby-mount')).toBe('error')
    expect(await checker.check('lobby-return')).toBe('error')
    expect(reload).not.toHaveBeenCalled()

    checker.reloadNow()
    expect(reload).toHaveBeenCalledTimes(1)
  })
})
