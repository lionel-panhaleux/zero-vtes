import { resolvedCardTextLang, type KrcgCard, type KrcgRuling } from './catalog'

export interface LibraryTypeGroup {
  icons: string[]
  lines: string[]
  sub?: string
}

interface LibraryTypeLabel {
  lines: string[]
  sub?: string
}

const LIBRARY_TYPE_LABELS: Record<string, Record<string, LibraryTypeLabel>> = {
  en: {
    Master: { lines: ['MASTER'] },
    Action: { lines: ['ACTION'] },
    'Political Action': { lines: ['POLITICAL', 'ACTION'], sub: '1 Vote' },
    'Action Modifier': { lines: ['MODIFIER'] },
    Combat: { lines: ['COMBAT'] },
    Reaction: { lines: ['REACTION'] },
    Ally: { lines: ['RECRUIT', 'ACTION'] },
    Equipment: { lines: ['EQUIP', 'ACTION'] },
    Retainer: { lines: ['EMPLOY', 'ACTION'] },
    Event: { lines: ['EVENT'] },
    Power: { lines: ['POWER', 'ACTION'] },
    Conviction: { lines: ['CONVICTION'] },
    Reflex: { lines: ['REFLEX'] },
  },
  fr: {
    Master: { lines: ['MAÎTRE'] },
    Action: { lines: ['ACTION'] },
    'Political Action': { lines: ['ACTION', 'POLITIQUE'], sub: '1 voix' },
    'Action Modifier': { lines: ['MODIFICATEUR'] },
    Combat: { lines: ['COMBAT'] },
    Reaction: { lines: ['RÉACTION'] },
    Ally: { lines: ['ACTION', 'RECRUTEMENT'] },
    Equipment: { lines: ['ACTION', 'ÉQUIPEMENT'] },
    Retainer: { lines: ['ACTION', 'EMPLOI'] },
    Event: { lines: ['ÉVÉNEMENT'] },
    Power: { lines: ['ACTION', 'POUVOIR'] },
    Conviction: { lines: ['CONVICTION'] },
    Reflex: { lines: ['RÉFLEXE'] },
  },
  es: {
    Master: { lines: ['HERIL'] },
    Action: { lines: ['ACCIÓN'] },
    'Political Action': { lines: ['ACCIÓN', 'POLÍTICA'], sub: '1 voto' },
    'Action Modifier': { lines: ['MODIFICADOR'] },
    Combat: { lines: ['COMBATE'] },
    Reaction: { lines: ['REACCIÓN'] },
    Ally: { lines: ['ACCIÓN DE', 'RECLUTAR'] },
    Equipment: { lines: ['ACCIÓN DE', 'EQUIPARSE'] },
    Retainer: { lines: ['ACCIÓN DE', 'EMPLEAR'] },
    Event: { lines: ['EVENTO'] },
    Power: { lines: ['ACCIÓN DE', 'PODER'] },
    Conviction: { lines: ['CONVICCIÓN'] },
    Reflex: { lines: ['REFLEJOS'] },
  },
  pt: {
    Master: { lines: ['MESTRE'] },
    Action: { lines: ['AÇÃO'] },
    'Political Action': { lines: ['AÇÃO', 'POLÍTICA'], sub: '1 Voto' },
    'Action Modifier': { lines: ['MODIFICADOR'] },
    Combat: { lines: ['COMBATE'] },
    Reaction: { lines: ['REAÇÃO'] },
    Ally: { lines: ['AÇÃO DE', 'RECRUTAR'] },
    Equipment: { lines: ['AÇÃO DE', 'EQUIPAR'] },
    Retainer: { lines: ['AÇÃO DE', 'EMPREGAR'] },
    Event: { lines: ['EVENTO'] },
    Power: { lines: ['AÇÃO DE', 'PODER'] },
    Conviction: { lines: ['CONVICÇÃO'] },
    Reflex: { lines: ['REFLEXO'] },
  },
  it: {
    Master: { lines: ['DOMINUS'] },
    Action: { lines: ['AZIONE'] },
    'Political Action': { lines: ['AZIONE', 'POLITICA'], sub: '1 voto' },
    'Action Modifier': { lines: ['MODIFICATORE'] },
    Combat: { lines: ['COMBATTIMENTO'] },
    Reaction: { lines: ['REAZIONE'] },
    Ally: { lines: ['AZIONE DI', 'RECLUTARE'] },
    Equipment: { lines: ['AZIONE DI', 'EQUIPAGGIARE'] },
    Retainer: { lines: ['AZIONE DI', 'IMPIEGARE'] },
    Event: { lines: ['EVENTO'] },
    Power: { lines: ['AZIONE DI', 'POTERE'] },
    Conviction: { lines: ['CONVINZIONE'] },
    Reflex: { lines: ['RIFLESSO'] },
  },
}

const LIBRARY_TYPE_ICONS: Record<string, string[]> = {
  Master: [],
  'Political Action': ['Action', 'Political Action'],
  Power: ['Action', 'Power'],
  Ally: ['Action', 'Ally'],
  Equipment: ['Action', 'Equipment'],
  Retainer: ['Action', 'Retainer'],
  'Action Modifier': ['Action Modifier'],
}

export function libraryTypeGroupsForCard(
  card: Pick<KrcgCard, 'kind' | 'types' | 'i18n'>,
  lang?: string | null,
): LibraryTypeGroup[] {
  if (card.kind !== 'Library') return []
  const effectiveLang = resolvedCardTextLang(card, lang)
  const baseLang = effectiveLang.split('-')[0] ?? effectiveLang
  const labels =
    LIBRARY_TYPE_LABELS[effectiveLang] ??
    LIBRARY_TYPE_LABELS[baseLang] ??
    LIBRARY_TYPE_LABELS['en']!
  const fallbackLabels = LIBRARY_TYPE_LABELS['en']!

  const groups: LibraryTypeGroup[] = []
  for (const t of card.types) {
    const icons = LIBRARY_TYPE_ICONS[t] ?? [t]
    const label = labels[t] ?? fallbackLabels[t]
    if (label) {
      groups.push(
        label.sub !== undefined
          ? { icons, lines: label.lines, sub: label.sub }
          : { icons, lines: label.lines },
      )
    } else {
      groups.push({ icons, lines: [t.toUpperCase()] })
    }
  }
  return groups
}

export type InlineToken =
  | { kind: 'text'; text: string }
  | { kind: 'bold'; text: string }
  | { kind: 'italic'; text: string }
  | { kind: 'directed' }
  | { kind: 'disc'; code: string; superior: boolean }
  | { kind: 'type'; code: string }
  | { kind: 'conviction'; count: number }
  | { kind: 'icon'; icon: 'flight' | 'merged' }

export type RulingToken =
  | { kind: 'text'; text: string }
  | { kind: 'card'; id: number; name: string }
  | { kind: 'ref'; label: string; url?: string }
  | { kind: 'directed' }
  | { kind: 'disc'; code: string; superior: boolean }
  | { kind: 'type'; code: string }
  | { kind: 'conviction'; count: number }
  | { kind: 'icon'; icon: 'flight' | 'merged' }

export interface CardTextParagraph {
  style: 'requirement' | 'inferior' | 'superior' | 'normal'
  tokens: InlineToken[]
  modeLine?: number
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
  POWER: 'Power',
  REACTION: 'Reaction',
  REFLEX: 'Reflex',
}

const REQUIREMENT_PREFIX =
  /^(Requires |Only usable |Master:|Unique[.,:]|Trifle|Out-of-turn|Do not replace|Play when |Play during |Usable |You may play |Not usable |Gehenna\.|Inquisition\.|Anarch\.|Black Hand\.|Sabbat\.|Camarilla\.|Laibon\.|Independent\.|Red List\.|\+\d+ stealth action\.)/

const CRYPT_LEAD_COLON =
  /^((?:Camarilla|Sabbat|Sabá|Anarch|Anarquista|Anarchico|Independent|Indépendant|Independiente|Independente|Indipendente|Indipendenti|Laibon)[^:]{0,65}:)(?=\s|$)/

const CRYPT_LEAD_PERIOD =
  /^((?:Camarilla|Sabbat|Sabá|Anarch|Anarquista|Anarchico|Independent|Indépendant|Independiente|Independente|Indipendente|Indipendenti|Laibon)[^.]{0,55}\.)(?=\s|$)/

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
  let nextModeLine = 0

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
    let modeLine: number | undefined

    if (leadingDisc) {
      const tags = leadingDisc[1]!.match(/\[([A-Za-z]{3})\]/g) ?? []
      const allSup =
        tags.length > 0 &&
        tags.every((t) => {
          const inner = t.slice(1, -1)
          return inner === inner.toUpperCase() && inner !== inner.toLowerCase()
        })
      style = allSup ? 'superior' : 'inferior'
      modeLine = nextModeLine++
    } else if (i === 0 && rawLines.length > 1 && !line.startsWith('[')) {
      style = 'requirement'
    } else if (i === 0 && REQUIREMENT_PREFIX.test(line)) {
      style = 'requirement'
    }

    paragraphs.push(
      modeLine !== undefined
        ? { style, tokens: tokenizeInline(line, false), modeLine }
        : { style, tokens: tokenizeInline(line, false) },
    )
  }

  return paragraphs
}

export function parseRulingText(ruling: KrcgRuling): RulingToken[] {
  const rawText = stripCardMarkup(ruling.text).trim()
  if (!rawText) return []

  const refByText = new Map<string, { label: string; url?: string }>()
  for (const ref of ruling.references ?? []) {
    if (ref.text) {
      refByText.set(ref.text, { label: ref.label, ...(ref.url ? { url: ref.url } : {}) })
    }
  }
  const matchedRefTexts = new Set<string>()

  const tokens: RulingToken[] = []
  const regex = /(\{(\d+)\|([^}]+)\}|\[[^\]]{2,32}\]|\(D\)|\u24b9)/g
  let last = 0
  let match: RegExpExecArray | null

  const pushText = (segment: string) => {
    if (!segment) return
    const prev = tokens[tokens.length - 1]
    if (prev?.kind === 'text') {
      prev.text += segment
    } else {
      tokens.push({ kind: 'text', text: segment })
    }
  }

  while ((match = regex.exec(rawText)) !== null) {
    if (match.index > last) {
      pushText(rawText.slice(last, match.index))
    }
    const raw = match[0]
    if (match[2] && match[3]) {
      tokens.push({ kind: 'card', id: Number(match[2]), name: match[3] })
    } else if (raw === '(D)' || raw === '\u24b9') {
      tokens.push({ kind: 'directed' })
    } else if (raw.startsWith('[') && raw.endsWith(']')) {
      const ref = refByText.get(raw)
      if (ref) {
        matchedRefTexts.add(raw)
        tokens.push({ kind: 'ref', label: ref.label, ...(ref.url ? { url: ref.url } : {}) })
      } else {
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
          pushText(raw)
        }
      }
    } else {
      pushText(raw)
    }
    last = match.index + raw.length
  }

  if (last < rawText.length) {
    pushText(rawText.slice(last))
  }

  for (const ref of ruling.references ?? []) {
    if (ref.text && !matchedRefTexts.has(ref.text)) {
      pushText(' ')
      tokens.push({ kind: 'ref', label: ref.label, ...(ref.url ? { url: ref.url } : {}) })
    }
  }

  return tokens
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
    if (score > 115) fontScale = 0.9
    if (score > 150) fontScale = 0.84
    if (score > 195) fontScale = 0.77
    if (score > 250) fontScale = 0.7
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
  if (score > 640) fontScale = 0.5

  const dense = fontScale < 0.8
  return {
    fontScale,
    padXPct: dense ? 2.2 : 4.8,
    padYPct: dense ? 1.0 : 4.2,
    dense,
  }
}

const PRINTED_SECT_RE =
  /^(?:Advanced,\s*)?(Camarilla|Anarch|Independent|Sabbat|Laibon)\b/i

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
