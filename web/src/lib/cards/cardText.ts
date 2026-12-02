export type InlineToken =
  | { kind: 'text'; text: string }
  | { kind: 'italic'; text: string }
  | { kind: 'directed' }
  | { kind: 'disc'; code: string; superior: boolean }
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
  // Imbued virtues
  'def', 'inn', 'jud', 'jus', 'mar', 'red', 'ven', 'vin', 'viz',
])

const REQUIREMENT_PREFIX =
  /^(Requires |Only usable |Master:|Unique |Trifle|Out-of-turn|Do not replace|Play when |Play during |Usable |You may play |Not usable |Put this card in play\.$|Gehenna\.|Inquisition\.|Anarch\.|Black Hand\.|Sabbat\.|Camarilla\.|Laibon\.|Independent\.|Red List\.)/

/**
 * Strips KRCG v5 card-reference angle brackets (`<Blood Doll>` -> `Blood Doll`)
 * without touching anything else.
 */
export function stripCardMarkup(raw: string): string {
  return raw.replace(/<([^<>]+)>/g, '$1')
}

function tokenizeInline(line: string): InlineToken[] {
  const tokens: InlineToken[] = []
  const regex = /(\[[A-Za-z]{3,6}\]|\(D\)|\u24b9|\([^()]{2,}\))/g
  let last = 0
  let match: RegExpExecArray | null
  while ((match = regex.exec(line)) !== null) {
    if (match.index > last) {
      tokens.push({ kind: 'text', text: line.slice(last, match.index) })
    }
    const raw = match[0]
    if (raw === '(D)' || raw === '\u24b9') {
      tokens.push({ kind: 'directed' })
    } else if (raw.startsWith('[') && raw.endsWith(']')) {
      const inner = raw.slice(1, -1)
      const lower = inner.toLowerCase()
      if (lower === 'fli' || lower === 'flight') {
        tokens.push({ kind: 'icon', icon: 'flight' })
      } else if (lower === 'merged') {
        tokens.push({ kind: 'icon', icon: 'merged' })
      } else if (KNOWN_DISCIPLINES.has(lower)) {
        const superior = inner === inner.toUpperCase() && inner !== lower
        tokens.push({ kind: 'disc', code: lower, superior })
      } else {
        tokens.push({ kind: 'text', text: raw })
      }
    } else if (raw.startsWith('(') && raw.endsWith(')')) {
      tokens.push({ kind: 'italic', text: raw })
    } else {
      tokens.push({ kind: 'text', text: raw })
    }
    last = match.index + raw.length
  }
  if (last < line.length) {
    tokens.push({ kind: 'text', text: line.slice(last) })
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
    const leadingDisc = line.match(/^((?:\[[A-Za-z]{3}\]\s*)+)/)
    let style: CardTextParagraph['style'] = 'normal'

    if (kind === 'Library') {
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
    }

    paragraphs.push({ style, tokens: tokenizeInline(line) })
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
    if (score > 110) fontScale = 0.92
    if (score > 160) fontScale = 0.84
    if (score > 220) fontScale = 0.76
    if (score > 290) fontScale = 0.68
    if (score > 370) fontScale = 0.61
    return {
      fontScale,
      padXPct: fontScale < 0.8 ? 2.4 : 3.2,
      padYPct: fontScale < 0.8 ? 1.4 : 2.0,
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
    padXPct: dense ? 2.4 : 4.8,
    padYPct: dense ? 1.8 : 4.2,
    dense,
  }
}
