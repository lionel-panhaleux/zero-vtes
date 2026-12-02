import { ART_BASE_URL, FRAME_BASE_URL, ICON_BASE_URL, KRCG_STATIC_URL } from '../config'
import type { KrcgCard } from './catalog'

const CRYPT_FRAME_KEYS: Record<string, string> = {
  Abomination: 'crypt_abomination',
  Ahrimane: 'crypt_ahrimane',
  Akunanse: 'crypt_akunanse',
  Baali: 'crypt_baali',
  'Banu Haqim': 'crypt_banu_haqim',
  'Blood Brother': 'crypt_blood_brother',
  Brujah: 'crypt_brujah',
  'Brujah antitribu': 'crypt_brujah_antitribu',
  Caitiff: 'crypt_caitiff',
  'Daughter of Cacophony': 'crypt_daughter_of_cacophony',
  Gangrel: 'crypt_gangrel',
  'Gangrel antitribu': 'crypt_gangrel_antitribu',
  Gargoyle: 'crypt_gargoyle',
  Giovanni: 'crypt_giovanni',
  Guruhi: 'crypt_guruhi',
  'Harbinger of Skulls': 'crypt_harbinger_of_skulls',
  Hecata: 'crypt_hecata',
  Ishtarri: 'crypt_ishtarri',
  Kiasyd: 'crypt_kiasyd',
  Lasombra: 'crypt_lasombra',
  Malkavian: 'crypt_malkavian',
  'Malkavian antitribu': 'crypt_malkavian_antitribu',
  Ministry: 'crypt_ministry',
  Nagaraja: 'crypt_nagaraja',
  Nosferatu: 'crypt_nosferatu',
  'Nosferatu antitribu': 'crypt_nosferatu_antitribu',
  Osebo: 'crypt_osebo',
  Pander: 'crypt_pander',
  Ravnos: 'crypt_ravnos',
  Salubri: 'crypt_salubri',
  'Salubri antitribu': 'crypt_salubri_antitribu',
  Samedi: 'crypt_samedi',
  Toreador: 'crypt_toreador',
  'Toreador antitribu': 'crypt_toreador_antitribu',
  Tremere: 'crypt_tremere',
  'Tremere antitribu': 'crypt_tremere_antitribu',
  'True Brujah': 'crypt_true_brujah',
  Tzimisce: 'crypt_tzimisce',
  Ventrue: 'crypt_ventrue',
  'Ventrue antitribu': 'crypt_ventrue_antitribu',
}

const IMBUED_CREEDS = new Set([
  'Avenger',
  'Defender',
  'Innocent',
  'Judge',
  'Martyr',
  'Redeemer',
  'Visionary',
])

const IMBUED_VIRTUES = new Set([
  'def',
  'inn',
  'jud',
  'jus',
  'mar',
  'red',
  'ven',
  'vin',
  'viz',
])

const LIBRARY_FRAME_KEYS: Record<string, string> = {
  Action: 'lib_action',
  'Action+Ally': 'lib_action_ally',
  'Action+Combat': 'lib_action_combat',
  'Action+Reaction': 'lib_action_reaction',
  'Action+Retainer': 'lib_action_retainer',
  'Action Modifier': 'lib_action_modifier',
  'Action Modifier+Ally': 'lib_action_modifier_ally',
  'Action Modifier+Combat': 'lib_action_modifier_combat',
  'Action Modifier+Reaction': 'lib_action_modifier_reaction',
  Ally: 'lib_ally',
  Combat: 'lib_combat',
  'Combat+Equipment': 'lib_combat_equipment',
  'Combat+Reaction': 'lib_combat_reaction',
  'Combat+Retainer': 'lib_combat_retainer',
  Conviction: 'lib_conviction',
  Equipment: 'lib_equipment',
  Event: 'lib_event',
  Master: 'lib_master',
  'Political Action': 'lib_political_action',
  Power: 'lib_power',
  Reaction: 'lib_reaction',
  'Reaction+Retainer': 'lib_reaction_retainer',
  Retainer: 'lib_retainer',
}

const CLAN_SVG_OVERRIDES: Record<string, string> = {
  Abomination: 'abominations',
  Ahrimane: 'ahrimanes',
  'Daughter of Cacophony': 'daughtersofcacophony',
  Gargoyle: 'gargoyles',
  'Harbinger of Skulls': 'harbingersofskulls',
}

const DISC_SVG_OVERRIDES: Record<string, string> = {
  fli: 'flight',
  jud: 'jus',
  viz: 'vin',
}

const CARD_TYPE_SVG: Record<string, string> = {
  Action: 'action',
  'Action Modifier': 'modifier',
  Ally: 'ally',
  Combat: 'combat',
  Conviction: 'conviction',
  Equipment: 'equipment',
  Event: 'event',
  Master: 'master',
  'Political Action': 'political',
  Power: 'power',
  Reaction: 'reaction',
  Reflex: 'reflex',
  Retainer: 'retainer',
}

export function isImbuedCard(card: Pick<KrcgCard, 'kind' | 'clan' | 'types'>): boolean {
  if (card.types.includes('Imbued')) return true
  if (card.kind === 'Crypt' && card.clan && IMBUED_CREEDS.has(card.clan)) return true
  return false
}

export function isImbuedVirtue(code: string): boolean {
  return IMBUED_VIRTUES.has(code.toLowerCase())
}

const V5_OVERLAY_CLANS = new Set([
  'Banu Haqim',
  'Brujah',
  'Gangrel',
  'Hecata',
  'Lasombra',
  'Malkavian',
  'Ministry',
  'Nosferatu',
  'Ravnos',
  'Salubri',
  'Toreador',
  'Tremere',
  'Tzimisce',
  'Ventrue',
])

export function frameHasBakedClanCrest(card: Pick<KrcgCard, 'kind' | 'clan' | 'types'>): boolean {
  if (card.kind !== 'Crypt') return false
  if (isImbuedCard(card)) return false
  if (card.clan && V5_OVERLAY_CLANS.has(card.clan)) return false
  return Boolean(card.clan && CRYPT_FRAME_KEYS[card.clan])
}

export function frameKeyForCard(card: Pick<KrcgCard, 'kind' | 'clan' | 'types'>): string {
  if (card.kind === 'Crypt') {
    if (isImbuedCard(card)) return 'crypt_imbued'
    if (card.clan && CRYPT_FRAME_KEYS[card.clan]) {
      return CRYPT_FRAME_KEYS[card.clan]!
    }
    return 'crypt_generic'
  }
  const sorted = [...card.types].sort((a, b) => a.localeCompare(b))
  const exact = LIBRARY_FRAME_KEYS[sorted.join('+')]
  if (exact) return exact
  const first = sorted[0]
  if (first && LIBRARY_FRAME_KEYS[first]) return LIBRARY_FRAME_KEYS[first]!
  return 'lib_master'
}

export function frameUrlForCard(card: Pick<KrcgCard, 'kind' | 'clan' | 'types'>): string {
  return `${FRAME_BASE_URL}/${frameKeyForCard(card)}.webp`
}

export function artUrlForCard(card: Pick<KrcgCard, 'id' | 'url'>): {
  url: string
  preCropped: boolean
} {
  if (ART_BASE_URL) {
    return { url: `${ART_BASE_URL}/${card.id}.webp`, preCropped: true }
  }
  return { url: card.url, preCropped: false }
}

export function cardBackUrl(crypt: boolean): string {
  return crypt ? '/cards/back_crypt.webp' : '/cards/back_library.webp'
}

export function disciplineSvgUrl(code: string, superior: boolean): string | null {
  const lower = code.toLowerCase()
  const slug = DISC_SVG_OVERRIDES[lower] ?? lower
  // Imbued virtues and Flight only have inferior icons on KRCG.
  const tier = superior && !IMBUED_VIRTUES.has(slug) && slug !== 'flight' ? 'sup' : 'inf'
  return `${KRCG_STATIC_URL}/svg/disc/${tier}/${slug}.svg`
}

export function clanSvgUrl(clan: string): string {
  const slug = CLAN_SVG_OVERRIDES[clan] ?? clan.toLowerCase().replace(/[^a-z0-9]/g, '')
  return `${KRCG_STATIC_URL}/svg/clan/${slug}.svg`
}

const PATH_SVG_SLUGS: Record<string, string> = {
  caine: 'caine',
  cathari: 'cathari',
  'death and the soul': 'death',
  'power and the inner voice': 'power',
}

export function pathSvgUrl(path: string): string | null {
  const slug = PATH_SVG_SLUGS[path.trim().toLowerCase()]
  if (!slug) return null
  return `${KRCG_STATIC_URL}/svg/path/${slug}.svg`
}

export function cardTypeSvgUrl(cardType: string): string | null {
  const slug = CARD_TYPE_SVG[cardType]
  if (!slug) return null
  return `${KRCG_STATIC_URL}/svg/icon/${slug}.svg`
}

export function iconSvgUrl(name: 'adv' | 'burn' | 'directed' | 'merged'): string {
  return `${KRCG_STATIC_URL}/svg/icon/${name}.svg`
}

export function costBadgeUrl(kind: 'Blood' | 'Pool'): string {
  return `${ICON_BASE_URL}/${kind === 'Blood' ? 'blood' : 'pool'}.webp`
}

export function specialTypeIconUrl(code: 'Event' | 'Conviction'): string {
  return `${ICON_BASE_URL}/${code.toLowerCase()}.webp`
}

export function formatClanId(clanId: string): string {
  const map: Record<string, string> = {
    banu_haqim: 'Banu Haqim',
    blood_brother: 'Blood Brother',
    brujah_antitribu: 'Brujah antitribu',
    daughter_of_cacophony: 'Daughter of Cacophony',
    gangrel_antitribu: 'Gangrel antitribu',
    harbinger_of_skulls: 'Harbinger of Skulls',
    malkavian_antitribu: 'Malkavian antitribu',
    nosferatu_antitribu: 'Nosferatu antitribu',
    salubri_antitribu: 'Salubri antitribu',
    toreador_antitribu: 'Toreador antitribu',
    tremere_antitribu: 'Tremere antitribu',
    true_brujah: 'True Brujah',
    ventrue_antitribu: 'Ventrue antitribu',
  }
  if (map[clanId]) return map[clanId]!
  return clanId
    .split('_')
    .map((w) => (w ? w[0]!.toUpperCase() + w.slice(1) : ''))
    .join(' ')
}
