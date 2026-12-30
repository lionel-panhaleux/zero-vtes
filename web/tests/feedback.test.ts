import { afterEach, describe, expect, it } from 'vitest'
import { render } from 'svelte/server'
import FrontDoor from '../src/components/frontdoor/FrontDoor.svelte'
import {
  activeReceiptTokens,
  dismissFeedbackReply,
  FEEDBACK_RECEIPTS_KEY,
  formatFeedbackExcerpt,
  loadFeedbackReceipts,
  MAX_STORED_RECEIPTS,
  mergeUnreadFeedbackReplies,
  RECEIPT_TTL_MS,
  saveFeedbackReceipt,
  type ReceiptStorage,
  type StoredFeedbackReceipt,
  type UnreadFeedbackReply,
} from '../src/lib/game/feedback'
import type { GameController } from '../src/lib/game/session.svelte'
import { LOCALES, setLocale, t } from '../src/lib/i18n'

function memoryStorage(): ReceiptStorage & { map: Map<string, string> } {
  const map = new Map<string, string>()
  return {
    map,
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => {
      map.set(k, v)
    },
  }
}

describe('anonymous feedback receipt storage and unread reply merging', () => {
  it('normalizes whitespace and truncates long feedback excerpts', () => {
    expect(formatFeedbackExcerpt('  Card\n\tdid  not trigger  ')).toBe(
      'Card did not trigger',
    )
    const long = 'a'.repeat(140)
    const excerpt = formatFeedbackExcerpt(long)
    expect(excerpt.length).toBeLessThanOrEqual(96)
    expect(excerpt.endsWith('…')).toBe(true)
  })

  it('persists, caps, deduplicates, and expires feedback receipts after 90 days', () => {
    const store = memoryStorage()
    const t0 = 1_700_000_000_000

    saveFeedbackReceipt(
      { receipt: 'old-expired', sentAt: t0 - RECEIPT_TTL_MS - 1, decision: 1, excerpt: 'old' },
      store,
      t0,
    )
    expect(loadFeedbackReceipts(store, t0)).toEqual([])

    for (let i = 0; i < MAX_STORED_RECEIPTS + 4; i++) {
      saveFeedbackReceipt(
        {
          receipt: `tok-${i}`,
          sentAt: t0 + i * 1000,
          decision: i,
          excerpt: `report ${i}`,
        },
        store,
        t0 + i * 1000,
      )
    }
    const loaded = loadFeedbackReceipts(store, t0 + 100_000)
    expect(loaded).toHaveLength(MAX_STORED_RECEIPTS)
    expect(loaded[0]!.receipt).toBe(`tok-${MAX_STORED_RECEIPTS + 3}`)

    // Re-saving an existing receipt deduplicates it to the front.
    const deduped = saveFeedbackReceipt(
      { receipt: 'tok-10', sentAt: t0 + 200_000, decision: 10, excerpt: 'updated' },
      store,
      t0 + 200_000,
    )
    expect(deduped).toHaveLength(MAX_STORED_RECEIPTS)
    expect(deduped[0]!.receipt).toBe('tok-10')
    expect(deduped.filter((e) => e.receipt === 'tok-10')).toHaveLength(1)

    // Corrupt storage degrades safely to an empty list.
    store.map.set(FEEDBACK_RECEIPTS_KEY, '{not-json')
    expect(loadFeedbackReceipts(store, t0)).toEqual([])
  })

  it('merges replies newest first, filters dismissed receipts, and persists dismissal', () => {
    const store = memoryStorage()
    const t0 = 1_700_000_000_000
    const entries: StoredFeedbackReceipt[] = [
      { receipt: 'r-older', sentAt: t0, decision: 4, excerpt: 'First report' },
      { receipt: 'r-newer', sentAt: t0 + 1000, decision: 9, excerpt: 'Second report' },
      { receipt: 'r-unreplied', sentAt: t0 + 2000, decision: 12, excerpt: 'Pending' },
    ]

    expect(activeReceiptTokens(entries)).toEqual(['r-older', 'r-newer', 'r-unreplied'])

    const unread = mergeUnreadFeedbackReplies(entries, [
      { receipt: 'r-older', reply: 'Fixed older', replied_at: t0 + 5000, decision: 4 },
      { receipt: 'r-newer', reply: 'Fixed newer', replied_at: t0 + 9000, decision: 9 },
      { receipt: 'unknown', reply: 'Ignored', replied_at: t0 + 9999, decision: 1 },
    ])
    expect(unread.map((u) => [u.receipt, u.reply, u.excerpt])).toEqual([
      ['r-newer', 'Fixed newer', 'Second report'],
      ['r-older', 'Fixed older', 'First report'],
    ])

    // Simulate a receipt saved concurrently in another tab before dismissing.
    saveFeedbackReceipt(
      { receipt: 'r-other-tab', sentAt: t0 + 8000, decision: 15, excerpt: 'Other tab' },
      store,
      t0 + 8000,
    )
    const afterDismiss = dismissFeedbackReply(
      entries,
      'r-newer',
      t0 + 9000,
      store,
      t0 + 9000,
    )
    expect(activeReceiptTokens(afterDismiss)).toEqual([
      'r-other-tab',
      'r-older',
      'r-unreplied',
    ])
    expect(
      loadFeedbackReceipts(store, t0 + 10_000).find((e) => e.receipt === 'r-newer')
        ?.dismissedAt,
    ).toBe(t0 + 9000)
    expect(
      loadFeedbackReceipts(store, t0 + 10_000).some((e) => e.receipt === 'r-other-tab'),
    ).toBe(true)

    // Dismissed reply stays hidden unless a strictly newer reply timestamp arrives.
    expect(
      mergeUnreadFeedbackReplies(afterDismiss, [
        { receipt: 'r-newer', reply: 'Fixed newer', replied_at: t0 + 9000, decision: 9 },
      ]),
    ).toEqual([])
    expect(
      mergeUnreadFeedbackReplies(afterDismiss, [
        { receipt: 'r-newer', reply: 'Follow-up fix', replied_at: t0 + 12_000, decision: 9 },
      ]),
    ).toHaveLength(1)
  })
})

describe('FrontDoor anonymous feedback reply notice', () => {
  afterEach(() => {
    setLocale('en', { persist: false })
  })

  it('renders zero reply chrome when no unread replies exist', () => {
    const stubController = {} as GameController
    setLocale('en', { persist: false })
    const html = render(FrontDoor, {
      props: { controller: stubController, onGameStarted: () => {} },
    }).body
    expect(html).not.toContain('reply-notice')
    expect(html).not.toContain('Feedback reply')
  })

  it('renders a compact dismissible notice with quoted excerpt and operator reply across locales', () => {
    const stubController = {} as GameController
    const replies: UnreadFeedbackReply[] = [
      {
        receipt: '0123456789abcdef0123456789abcdef',
        reply: 'Fixed in today’s update — Heidelberg Castle now opens between actions.',
        repliedAt: 1_700_000_050_000,
        decision: 18,
        excerpt: 'Heidelberg Castle did not prompt between actions',
      },
    ]

    setLocale('en', { persist: false })
    const enHtml = render(FrontDoor, {
      props: {
        controller: stubController,
        onGameStarted: () => {},
        initialFeedbackReplies: replies,
      },
    }).body
    expect(enHtml).toMatch(/class="reply-notice\b/)
    expect(enHtml).toContain('Reply to your report')
    expect(enHtml).toContain('“Heidelberg Castle did not prompt between actions”')
    expect(enHtml).toContain('Heidelberg Castle now opens between actions.')
    expect(enHtml).toContain('aria-label="Dismiss"')

    setLocale('fr', { persist: false })
    const frHtml = render(FrontDoor, {
      props: {
        controller: stubController,
        onGameStarted: () => {},
        initialFeedbackReplies: replies,
      },
    }).body
    expect(frHtml).toContain('Réponse à votre signalement')
    expect(frHtml).toContain('« Heidelberg Castle did not prompt between actions »')
    expect(frHtml).toContain('aria-label="Fermer"')

    for (const locale of LOCALES) {
      setLocale(locale.code, { persist: false })
      expect(t('frontdoor.feedbackReply.aria').length).toBeGreaterThan(0)
      expect(t('frontdoor.feedbackReply.badge').length).toBeGreaterThan(0)
      expect(t('frontdoor.feedbackReply.quote', { excerpt: 'Test' })).toContain('Test')
    }
  })
})
