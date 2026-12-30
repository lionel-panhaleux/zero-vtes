import type { FeedbackReply } from '@krcg/zvtes-client'

export const FEEDBACK_RECEIPTS_KEY = 'zvtes.web.feedbackReceipts'
export const MAX_STORED_RECEIPTS = 32
export const RECEIPT_TTL_MS = 90 * 24 * 60 * 60 * 1000
const MAX_EXCERPT_CHARS = 96

export function formatFeedbackExcerpt(text: string): string {
  const flat = text.replace(/\s+/g, ' ').trim()
  if (flat.length <= MAX_EXCERPT_CHARS) return flat
  return `${flat.slice(0, MAX_EXCERPT_CHARS - 1).trimEnd()}…`
}

export interface StoredFeedbackReceipt {
  receipt: string
  sentAt: number
  decision: number
  excerpt: string
  dismissedAt?: number
}

export interface UnreadFeedbackReply {
  receipt: string
  reply: string
  repliedAt: number
  decision: number
  excerpt: string
}

export interface ReceiptStorage {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
}

function defaultStorage(): ReceiptStorage | null {
  return typeof localStorage !== 'undefined' ? localStorage : null
}

export function loadFeedbackReceipts(
  storage: ReceiptStorage | null = defaultStorage(),
  now: number = Date.now(),
): StoredFeedbackReceipt[] {
  if (!storage) return []
  try {
    const raw = storage.getItem(FEEDBACK_RECEIPTS_KEY)
    if (!raw) return []
    const parsed: unknown = JSON.parse(raw)
    if (!Array.isArray(parsed)) return []
    const cutoff = now - RECEIPT_TTL_MS
    const out: StoredFeedbackReceipt[] = []
    for (const item of parsed) {
      if (typeof item !== 'object' || item === null) continue
      const r = item as Record<string, unknown>
      if (
        typeof r.receipt !== 'string' ||
        r.receipt.length === 0 ||
        typeof r.sentAt !== 'number' ||
        typeof r.decision !== 'number' ||
        typeof r.excerpt !== 'string'
      ) {
        continue
      }
      if (r.sentAt < cutoff) continue
      const entry: StoredFeedbackReceipt = {
        receipt: r.receipt,
        sentAt: r.sentAt,
        decision: r.decision,
        excerpt: r.excerpt,
      }
      if (typeof r.dismissedAt === 'number') {
        entry.dismissedAt = r.dismissedAt
      }
      out.push(entry)
    }
    return out.slice(0, MAX_STORED_RECEIPTS)
  } catch {
    return []
  }
}

export function persistFeedbackReceipts(
  entries: readonly StoredFeedbackReceipt[],
  storage: ReceiptStorage | null = defaultStorage(),
): void {
  if (!storage) return
  try {
    storage.setItem(
      FEEDBACK_RECEIPTS_KEY,
      JSON.stringify(entries.slice(0, MAX_STORED_RECEIPTS)),
    )
  } catch {
    // Ignore storage quota or private-mode failures.
  }
}

export function saveFeedbackReceipt(
  entry: StoredFeedbackReceipt,
  storage: ReceiptStorage | null = defaultStorage(),
  now: number = Date.now(),
): StoredFeedbackReceipt[] {
  const existing = loadFeedbackReceipts(storage, now).filter(
    (e) => e.receipt !== entry.receipt,
  )
  const next = [entry, ...existing].slice(0, MAX_STORED_RECEIPTS)
  persistFeedbackReceipts(next, storage)
  return next
}

export function activeReceiptTokens(
  entries: readonly StoredFeedbackReceipt[],
): string[] {
  return entries
    .filter((e) => e.dismissedAt == null)
    .map((e) => e.receipt)
    .slice(0, 64)
}

export function mergeUnreadFeedbackReplies(
  entries: readonly StoredFeedbackReceipt[],
  replies: readonly FeedbackReply[],
): UnreadFeedbackReply[] {
  const byReceipt = new Map<string, StoredFeedbackReceipt>()
  for (const e of entries) {
    byReceipt.set(e.receipt, e)
  }
  const unread: UnreadFeedbackReply[] = []
  for (const r of replies) {
    const stored = byReceipt.get(r.receipt)
    if (!stored) continue
    if (stored.dismissedAt != null && r.replied_at <= stored.dismissedAt) {
      continue
    }
    unread.push({
      receipt: r.receipt,
      reply: r.reply,
      repliedAt: r.replied_at,
      decision: r.decision,
      excerpt: stored.excerpt,
    })
  }
  unread.sort((a, b) => b.repliedAt - a.repliedAt)
  return unread
}

export function dismissFeedbackReply(
  entries: readonly StoredFeedbackReceipt[],
  receipt: string,
  repliedAt: number,
  storage: ReceiptStorage | null = defaultStorage(),
  now: number = Date.now(),
): StoredFeedbackReceipt[] {
  const fromStorage = loadFeedbackReceipts(storage, now)
  const seen = new Set(fromStorage.map((e) => e.receipt))
  const merged = [
    ...fromStorage,
    ...entries.filter((e) => !seen.has(e.receipt)),
  ]
  const next = merged
    .map((e) =>
      e.receipt === receipt
        ? { ...e, dismissedAt: Math.max(e.dismissedAt ?? repliedAt, repliedAt) }
        : e,
    )
    .slice(0, MAX_STORED_RECEIPTS)
  persistFeedbackReceipts(next, storage)
  return next
}
