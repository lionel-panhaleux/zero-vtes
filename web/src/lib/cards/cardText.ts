export type InlineToken =
  | { kind: 'text'; text: string }
  | { kind: 'bold'; text: string }
  | { kind: 'italic'; text: string }
  | { kind: 'directed' }
  | { kind: 'disc'; code: string; superior: boolean }
  | { kind: 'type'; code: string }
  | { kind: 'conviction'; count: number }
  | { kind: 'icon'; icon: 'flight' | 'merged' }

export interface CardTextParagraph {
  style: 'requirement' | 'inferior' | 'superior' | 'normal'
  tokens: InlineToken[]
}

export interface CardTextMetrics {
  fontScale: number
  padXPct: number
  padYPct: number
  dense: boolean
}

const KNOWN_DISCIPLINES = new Set([
  'abo', 'ani', 'aus', 'cel', 'chi', 'dai', 'dem', 'dom', 'for', 'mal',
  'mel', 'myt', 'nec', 'obe', 'obf', 'obl', 'obt', 'pot', 'pre', 'pro',
  'qui', 'san', 'ser', 'spi', 'str', 'tem', 'tha', 'thn', 'val', 'vic',
  'vis',
  'def', 'inn', 'jud', 'jus', 'mar', 'red', 'ven', 'vin', 'viz',
])

const INLINE_TYPE_TOKENS: Record<string, string> = {
  ACTION: 'Action',
  'ACTION MODIFIER': 'Action Modifier',
  COMBAT: 'Combat',
  'POLITICAL ACTION': 'Political Action',
  REACTION: 'Reaction',
  REFLEX: 'Reflex',
}

const REQUIREMENT_PREFIX =
  /^(Requires |Only usable |Master:|Unique[.,:]|Trifle|Out-of-turn|Do not replace|Play when |Play during |Usable |You may play |Not usable |Gehenna\.|Inquisition\.|Anarch\.|Black Hand\.|Sabbat\.|Camarilla\.|Laibon\.|Independent\.|Red List\.|\+\d+ stealth action\.)/

const CRYPT_LEAD_COLON =
  /^((?:Camarilla|Sabbat|Anarch|Independent|Laibon)[^:]{0,65}:)(?=\s|$)/

const CRYPT_LEAD_PERIOD =
  /^((?:Camarilla|Sabbat|Anarch|Independent|Laibon)[^.]{0,55}\.)(?=\s|$)/

// Standalone stat bonuses only; skips mid-sentence "+1 stealth action".
const CRYPT_BONUS_RE =
  /(?:(?<=^)|(?<=^\s)|(?<=[.:;]\s))(\+\d+\s+(?:bleed|strength|stealth|intercept|hand size)\.(?=\s|$))|(\b\d+\s+votes?\.|\b(?:Red List|Black Hand|Blood cursed|Scarce|Sterile|Infernal|Non-unique|Seraph|Slave|Flight|Merged)\.?)/g

export function stripCardMarkup(raw: string): string {
  return raw.replace(/<([^<>]+)>/g, '$1')
}

function tokenizeInline(line: string, highlightCryptBonuses = false): InlineToken[] {
  const tokens: InlineToken[] = []
  const regex = /(\[[A-Za-z0-9 ]{3,20}\]|\(D\)|\u24b9|\([^()]{2,}\))/g
  let last = 0
  let match: RegExpExecArray | null

  const pushPlain = (segment: string) => {
    if (!segment) return
    if (!highlightCryptBonuses) {
      tokens.push({ kind: 'text', text: segment })
      return
    }
    CRYPT_BONUS_RE.lastIndex = 0
    let pLast = 0
    let bm: RegExpExecArray | null
    while ((bm = CRYPT_BONUS_RE.exec(segment)) !== null) {
      if (bm.index > pLast) {
        tokens.push({ kind: 'text', text: segment.slice(pLast, bm.index) })
      }
      tokens.push({ kind: 'bold', text: bm[0] })
      pLast = bm.index + bm[0].length
    }
    if (pLast < segment.length) {
      tokens.push({ kind: 'text', text: segment.slice(pLast) })
    }
  }

  while ((match = regex.exec(line)) !== null) {
    if (match.index > last) {
      pushPlain(line.slice(last, match.index))
    }
    const raw = match[0]
    if (raw === '(D)' || raw === '\u24b9') {
      tokens.push({ kind: 'directed' })
    } else if (raw.startsWith('[') && raw.endsWith(']')) {
      const inner = raw.slice(1, -1).trim()
      const lower = inner.toLowerCase()
      const upper = inner.toUpperCase()
      const convMatch = upper.match(/^(\d+)\s+CONVICTION$/)
      if (lower === 'fli' || lower === 'flight') {
        tokens.push({ kind: 'icon', icon: 'flight' })
      } else if (lower === 'merged') {
        tokens.push({ kind: 'icon', icon: 'merged' })
      } else if (convMatch) {
        tokens.push({ kind: 'conviction', count: Number(convMatch[1]) })
      } else if (INLINE_TYPE_TOKENS[upper]) {
        tokens.push({ kind: 'type', code: INLINE_TYPE_TOKENS[upper]! })
      } else if (KNOWN_DISCIPLINES.has(lower)) {
        const superior = inner === inner.toUpperCase() && inner !== lower
        tokens.push({ kind: 'disc', code: lower, superior })
      } else {
        pushPlain(raw)
      }
    } else if (raw.startsWith('(') && raw.endsWith(')')) {
      tokens.push({ kind: 'italic', text: raw })
    } else {
      pushPlain(raw)
    }
    last = match.index + raw.length
  }
  if (last < line.length) {
    pushPlain(line.slice(last))
  }
  return tokens
}

export function parseCardText(
  rawText: string,
  kind: 'Crypt' | 'Library',
): CardTextParagraph[] {
  const cleaned = stripCardMarkup(rawText).trim()
  if (!cleaned) return []

  const rawLines = cleaned.split(/\r?\n/).map((l) => l.trim()).filter(Boolean)
  const paragraphs: CardTextParagraph[] = []

  for (let i = 0; i < rawLines.length; i++) {
    const line = rawLines[i]!
    if (kind === 'Crypt') {
      const tokens: InlineToken[] = []
      let rest = line
      if (i === 0) {
        const lead = line.match(CRYPT_LEAD_COLON) ?? line.match(CRYPT_LEAD_PERIOD)
        if (lead) {
          tokens.push({ kind: 'bold', text: lead[1]! })
          rest = line.slice(lead[1]!.length)
        }
      }
      tokens.push(...tokenizeInline(rest, true))
      paragraphs.push({ style: 'normal', tokens })
      continue
    }

    const leadingDisc = line.match(/^((?:\[[A-Za-z]{3}\]\s*)+)/)
    let style: CardTextParagraph['style'] = 'normal'

    if (leadingDisc) {
      const tags = leadingDisc[1]!.match(/\[([A-Za-z]{3})\]/g) ?? []
      const allSup =
        tags.length > 0 &&
        tags.every((t) => {
          const inner = t.slice(1, -1)
          return inner === inner.toUpperCase() && inner !== inner.toLowerCase()
        })
      style = allSup ? 'superior' : 'inferior'
    } else if (i === 0 && rawLines.length > 1 && !line.startsWith('[')) {
      style = 'requirement'
    } else if (i === 0 && REQUIREMENT_PREFIX.test(line)) {
      style = 'requirement'
    }

    paragraphs.push({ style, tokens: tokenizeInline(line, false) })
  }

  return paragraphs
}

export function computeTextMetrics(
  rawText: string,
  kind: 'Crypt' | 'Library',
): CardTextMetrics {
  const cleaned = stripCardMarkup(rawText).trim()
  const chars = cleaned.length
  const lines = cleaned ? cleaned.split(/\r?\n/).length : 1

  if (kind === 'Crypt') {
    const score = chars + (lines - 1) * 32
    let fontScale = 1.0
    if (score > 115) fontScale = 0.90
    if (score > 150) fontScale = 0.84
    if (score > 195) fontScale = 0.77
    if (score > 250) fontScale = 0.70
    if (score > 315) fontScale = 0.62
    if (score > 390) fontScale = 0.55
    return {
      fontScale,
      padXPct: fontScale < 0.8 ? 2.0 : 2.8,
      padYPct: fontScale < 0.8 ? 1.0 : 1.6,
      dense: fontScale < 0.8,
    }
  }

  const score = chars + (lines - 1) * 38
  let fontScale = 1.0
  if (score > 135) fontScale = 0.92
  if (score > 195) fontScale = 0.84
  if (score > 260) fontScale = 0.76
  if (score > 335) fontScale = 0.69
  if (score > 420) fontScale = 0.62
  if (score > 520) fontScale = 0.56
  if (score > 640) fontScale = 0.50

  const dense = fontScale < 0.8
  return {
    fontScale,
    padXPct: dense ? 2.2 : 4.8,
    padYPct: dense ? 1.0 : 4.2,
    dense,
  }
}

const PRINTED_SECT_RE = /^(?:Advanced,\s*)?(Camarilla|Anarch|Independent|Sabbat|Laibon)\b/i

const SECT_LABELS: Record<string, string> = {
  camarilla: 'Camarilla',
  anarch: 'Anarch',
  independent: 'Independent',
  sabbat: 'Sabbat',
  laibon: 'Laibon',
}

export function printedSectOf(
  card: { kind: string; text: string } | null | undefined,
): string | null {
  if (!card || card.kind !== 'Crypt') return null
  const m = card.text.trim().match(PRINTED_SECT_RE)
  return m ? m[1]!.toLowerCase() : null
}

export function formatSectLabel(sect: string | null | undefined): string | null {
  if (!sect || sect === 'unknown') return null
  return SECT_LABELS[sect.toLowerCase()] ?? sect
}

export function gainedSectBadge(
  liveSect: string | null | undefined,
  card: { kind: string; text: string } | null | undefined,
): string | null {
  const label = formatSectLabel(liveSect)
  if (!label || !liveSect) return null
  if (card?.kind === 'Crypt' && printedSectOf(card) === liveSect.toLowerCase()) {
    return null
  }
  return label
}
