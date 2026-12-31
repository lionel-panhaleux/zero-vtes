import type {
  ActionKind,
  ActionOutcome,
  ActionStep,
  ActiveEffectKind,
  ActiveEffectScope,
  CauseRule,
  DueKind,
  EndReason,
  ExpectedWindow,
  MarkerKind,
  Phase,
  Range,
  ReferendumOutcome,
  ReferendumStep,
  Sect,
  StatSourceKind,
  StrikeKind,
  Title,
  Trait,
  UnplayableCondition,
  UnplayableReason,
  Window,
  Zone,
} from '@krcg/zvtes-client'
import { formatClanId } from '@krcg/vtes-card/core'
import { getLocale, t, type LocaleCode, type MessageKey } from './index'

export const PHASE_KEYS: Readonly<Record<Phase, MessageKey>> = {
  unlock: 'phase.unlock',
  master: 'phase.master',
  minion: 'phase.minion',
  influence: 'phase.influence',
  discard: 'phase.discard',
  over: 'phase.over',
  unknown: 'phase.unknown',
}

export const ACTION_KIND_KEYS: Readonly<Record<ActionKind, MessageKey>> = {
  bleed: 'actionKind.bleed',
  hunt: 'actionKind.hunt',
  leave_torpor: 'actionKind.leave_torpor',
  rescue: 'actionKind.rescue',
  diablerie: 'actionKind.diablerie',
  employ: 'actionKind.employ',
  recruit: 'actionKind.recruit',
  political: 'actionKind.political',
  burn_card: 'actionKind.burn_card',
  steal_card: 'actionKind.steal_card',
  equip: 'actionKind.equip',
  equip_from: 'actionKind.equip_from',
  equip_found: 'actionKind.equip_found',
  become_anarch: 'actionKind.become_anarch',
  card: 'actionKind.card',
  ability: 'actionKind.ability',
  red_list_hunt: 'actionKind.red_list_hunt',
  power: 'actionKind.power',
  burn_imbued: 'actionKind.burn_imbued',
  unknown: 'actionKind.unknown',
}

export const ACTION_STEP_KEYS: Readonly<Record<ActionStep, MessageKey>> = {
  announced: 'actionStep.announced',
  open: 'actionStep.open',
  attempt: 'actionStep.attempt',
  declined: 'actionStep.declined',
  would_succeed: 'actionStep.would_succeed',
  blocked: 'actionStep.blocked',
  after_combat: 'actionStep.after_combat',
  resolved: 'actionStep.resolved',
  diablerie: 'actionStep.diablerie',
  unknown: 'actionStep.unknown',
}

export const ACTION_STEP_TIP_KEYS: Readonly<Record<ActionStep, MessageKey>> = {
  announced: 'actionStep.tip.announced',
  open: 'actionStep.tip.open',
  attempt: 'actionStep.tip.attempt',
  declined: 'actionStep.tip.declined',
  would_succeed: 'actionStep.tip.would_succeed',
  blocked: 'actionStep.tip.blocked',
  after_combat: 'actionStep.tip.after_combat',
  resolved: 'actionStep.tip.resolved',
  diablerie: 'actionStep.tip.diablerie',
  unknown: 'actionStep.tip.unknown',
}

export const CAUSE_RULE_KEYS: Readonly<Record<CauseRule, MessageKey>> = {
  diablerie: 'causeRule.diablerie',
  strikes: 'causeRule.strikes',
  transfer: 'causeRule.transfer',
  oust: 'causeRule.oust',
  edge: 'causeRule.edge',
  contest: 'causeRule.contest',
  disease: 'causeRule.disease',
  capacity: 'causeRule.capacity',
  vote: 'causeRule.vote',
  withdrawal: 'causeRule.withdrawal',
  unknown: 'causeRule.unknown',
}

export const ACTION_OUTCOME_KEYS: Readonly<Record<ActionOutcome, MessageKey>> = {
  succeeds: 'actionOutcome.succeeds',
  blocked: 'actionOutcome.blocked',
  fails: 'actionOutcome.fails',
  fizzles: 'actionOutcome.fizzles',
  ousted: 'actionOutcome.ousted',
  ends: 'actionOutcome.ends',
  unknown: 'actionOutcome.unknown',
}

export const REFERENDUM_STEP_KEYS: Readonly<Record<ReferendumStep, MessageKey>> = {
  terms: 'referendumStep.terms',
  polling: 'referendumStep.polling',
  shortfall: 'referendumStep.shortfall',
  choose: 'referendumStep.choose',
  unknown: 'referendumStep.unknown',
}

export const REFERENDUM_STEP_TIP_KEYS: Readonly<Record<ReferendumStep, MessageKey>> = {
  terms: 'referendumStep.tip.terms',
  polling: 'referendumStep.tip.polling',
  shortfall: 'referendumStep.tip.shortfall',
  choose: 'referendumStep.tip.choose',
  unknown: 'referendumStep.tip.unknown',
}

export const REFERENDUM_OUTCOME_KEYS: Readonly<Record<ReferendumOutcome, MessageKey>> = {
  passes: 'referendumOutcome.passes',
  fails: 'referendumOutcome.fails',
  canceled: 'referendumOutcome.canceled',
  unknown: 'referendumOutcome.unknown',
}

export const RANGE_KEYS: Readonly<Record<Range, MessageKey>> = {
  close: 'range.close',
  long: 'range.long',
  unknown: 'range.unknown',
}

export const STRIKE_KIND_KEYS: Readonly<Record<StrikeKind, MessageKey>> = {
  hand: 'strikeKind.hand',
  melee: 'strikeKind.melee',
  dodge: 'strikeKind.dodge',
  combat_ends: 'strikeKind.combat_ends',
  damage: 'strikeKind.damage',
  steal_blood: 'strikeKind.steal_blood',
  torpor_or_burn: 'strikeKind.torpor_or_burn',
  torpor: 'strikeKind.torpor',
  burn_weapon: 'strikeKind.burn_weapon',
  burn_equipment: 'strikeKind.burn_equipment',
  ranged_burn_equipment: 'strikeKind.ranged_burn_equipment',
  corrupt: 'strikeKind.corrupt',
  card_effect: 'strikeKind.card_effect',
  steal_weapon: 'strikeKind.steal_weapon',
  burn_life: 'strikeKind.burn_life',
  steal_equipment: 'strikeKind.steal_equipment',
  steal_minion: 'strikeKind.steal_minion',
  unknown: 'strikeKind.unknown',
}

export const DUE_KIND_KEYS: Readonly<Record<DueKind, MessageKey>> = {
  hunt: 'dueKind.hunt',
  action: 'dueKind.action',
  take_control: 'dueKind.take_control',
  bleed: 'dueKind.bleed',
  unknown: 'dueKind.unknown',
}

export const DUE_KIND_REQUIRED_KEYS: Readonly<Record<DueKind, MessageKey>> = {
  hunt: 'dueKind.required.hunt',
  action: 'dueKind.required.action',
  take_control: 'dueKind.required.take_control',
  bleed: 'dueKind.required.bleed',
  unknown: 'dueKind.required.unknown',
}

export const ZONE_KEYS: Readonly<Record<Zone, MessageKey>> = {
  crypt: 'zone.crypt',
  library: 'zone.library',
  hand: 'zone.hand',
  ash_heap: 'zone.ash_heap',
  removed: 'zone.removed',
  uncontrolled: 'zone.uncontrolled',
  ready: 'zone.ready',
  torpor: 'zone.torpor',
  in_play: 'zone.in_play',
  limbo: 'zone.limbo',
  stored: 'zone.stored',
  training: 'zone.training',
  incapacitated: 'zone.incapacitated',
  research: 'zone.research',
  unknown: 'zone.unknown',
}

export const SECT_KEYS: Readonly<Record<Sect, MessageKey>> = {
  camarilla: 'sect.camarilla',
  anarch: 'sect.anarch',
  independent: 'sect.independent',
  sabbat: 'sect.sabbat',
  laibon: 'sect.laibon',
  unknown: 'sect.unknown',
}

export const TRAIT_KEYS: Readonly<Record<Trait, MessageKey>> = {
  black_hand: 'trait.black_hand',
  infernal: 'trait.infernal',
  red_list: 'trait.red_list',
  blood_cursed: 'trait.blood_cursed',
  scarce: 'trait.scarce',
  sterile: 'trait.sterile',
  seraph: 'trait.seraph',
  path_of_caine: 'trait.path_of_caine',
  path_of_cathari: 'trait.path_of_cathari',
  path_of_death_and_the_soul: 'trait.path_of_death_and_the_soul',
  path_of_power_and_the_inner_voice: 'trait.path_of_power_and_the_inner_voice',
  unknown: 'trait.unknown',
}

export const MARKER_KIND_KEYS: Readonly<Record<MarkerKind, MessageKey>> = {
  hostage: 'marker.hostage',
  nightmare: 'marker.nightmare',
  torture: 'marker.torture',
  disease: 'marker.disease',
  title_contested: 'marker.title_contested',
  expelled: 'marker.expelled',
  corruption: 'marker.corruption',
  effect: 'marker.effect',
  red_list_mark: 'marker.red_list_mark',
  pact: 'marker.pact',
  taint: 'marker.taint',
  out_of_play: 'marker.out_of_play',
  contested: 'marker.contested',
  burn_counters: 'marker.burn_counters',
  founder_counters: 'marker.founder_counters',
  transfusion_counters: 'marker.transfusion_counters',
  research_counters: 'marker.research_counters',
  seduction_counters: 'marker.seduction_counters',
  status_counters: 'marker.status_counters',
  allegiance_counters: 'marker.allegiance_counters',
  derangement_counters: 'marker.derangement_counters',
  trap_counters: 'marker.trap_counters',
  pathos_counters: 'marker.pathos_counters',
  unknown: 'marker.unknown',
}

export const END_REASON_KEYS: Readonly<Record<EndReason['type'], MessageKey>> = {
  last_standing: 'endReason.last_standing',
  time_limit: 'endReason.time_limit',
  humans_ousted: 'endReason.humans_ousted',
  abandoned: 'endReason.abandoned',
  idle_timeout: 'endReason.idle_timeout',
  engine_error: 'endReason.engine_error',
  server_restart: 'endReason.server_restart',
  unknown: 'endReason.unknown',
}

export type CombatWindow = Extract<Window, `combat_${string}`>

export const COMBAT_WINDOW_KEYS: Readonly<Record<CombatWindow, MessageKey>> = {
  combat_before_range: 'combat.window.combat_before_range',
  combat_determine_range: 'combat.window.combat_determine_range',
  combat_before_strikes: 'combat.window.combat_before_strikes',
  combat_strike: 'combat.window.combat_strike',
  combat_before_resolution: 'combat.window.combat_before_resolution',
  combat_prevention: 'combat.window.combat_prevention',
  combat_prevention_allocation: 'combat.window.combat_prevention_allocation',
  combat_additional_strikes: 'combat.window.combat_additional_strikes',
  combat_press: 'combat.window.combat_press',
  combat_end_of_round: 'combat.window.combat_end_of_round',
}

export const COMBAT_WINDOW_TIP_KEYS: Readonly<Record<CombatWindow, MessageKey>> = {
  combat_before_range: 'combat.window.tip.combat_before_range',
  combat_determine_range: 'combat.window.tip.combat_determine_range',
  combat_before_strikes: 'combat.window.tip.combat_before_strikes',
  combat_strike: 'combat.window.tip.combat_strike',
  combat_before_resolution: 'combat.window.tip.combat_before_resolution',
  combat_prevention: 'combat.window.tip.combat_prevention',
  combat_prevention_allocation: 'combat.window.tip.combat_prevention_allocation',
  combat_additional_strikes: 'combat.window.tip.combat_additional_strikes',
  combat_press: 'combat.window.tip.combat_press',
  combat_end_of_round: 'combat.window.tip.combat_end_of_round',
}

export const MANDATORY_WINDOW_KEYS: Readonly<Record<Exclude<Window, 'unknown'>, MessageKey>> = {
  discard_down: 'window.mandatory.discard_down',
  discard_phase: 'window.mandatory.discard_phase',
  action_exchange: 'window.mandatory.action_exchange.ash',
  action_after_resolution: 'window.mandatory.action_after_resolution',
  unlock_abilities: 'window.mandatory.unlock_abilities',
  master_phase: 'window.mandatory.master_phase',
  minion_phase: 'window.mandatory.minion_phase',
  influence_transfers: 'window.mandatory.influence_transfers',
  phase_impulse: 'window.mandatory.phase_impulse',
  action_as_announced: 'window.mandatory.action_as_announced',
  action_block: 'window.mandatory.action_block',
  action_blocks_declined: 'window.mandatory.action_blocks_declined',
  action_would_be_successful: 'window.mandatory.action_would_be_successful',
  action_blocked: 'window.mandatory.action_blocked',
  action_after_combat: 'window.mandatory.action_after_combat',
  torpor_block: 'window.mandatory.torpor_block',
  rescue_cost: 'window.mandatory.rescue_cost',
  entry_effect: 'window.mandatory.entry_effect',
  block_toll: 'window.mandatory.block_toll',
  distribution: 'window.mandatory.distribution',
  blood_hunt_polling: 'window.mandatory.blood_hunt_polling',
  referendum_terms: 'window.mandatory.referendum_terms',
  referendum_polling: 'window.mandatory.referendum_polling',
  action_terms: 'window.mandatory.action_terms',
  library_search: 'window.mandatory.library_search',
  draw: 'window.mandatory.draw',
  bottom_cards: 'window.mandatory.bottom_cards',
  combat_before_range: 'window.mandatory.combat_before_range',
  combat_determine_range: 'window.mandatory.combat_determine_range',
  combat_before_strikes: 'window.mandatory.combat_before_strikes',
  combat_strike: 'window.mandatory.combat_strike',
  combat_before_resolution: 'window.mandatory.combat_before_resolution',
  combat_prevention: 'window.mandatory.combat_prevention',
  combat_prevention_allocation: 'window.mandatory.combat_prevention_allocation',
  combat_additional_strikes: 'window.mandatory.combat_additional_strikes',
  combat_press: 'window.mandatory.combat_press',
  combat_end_of_round: 'window.mandatory.combat_end_of_round',
  play_terms: 'window.mandatory.play_terms',
  rider_terms: 'window.mandatory.rider_terms',
  card_as_played: 'window.mandatory.card_as_played',
  resolution_choice: 'window.mandatory.resolution_choice',
}

export const TITLE_ID_KEYS: Readonly<Record<string, MessageKey>> = {
  primogen: 'title.primogen',
  prince: 'title.prince',
  baron: 'title.baron',
  justicar: 'title.justicar',
  inner_circle: 'title.inner_circle',
  archbishop: 'title.archbishop',
  bishop: 'title.bishop',
  cardinal: 'title.cardinal',
  priscus: 'title.priscus',
  regent: 'title.regent',
  magaji: 'title.magaji',
  independent: 'title.independent',
  laibon: 'title.laibon',
  camarilla: 'title.camarilla',
  votes: 'title.votes',
}

export const CARD_TYPE_KEYS: Readonly<Record<string, MessageKey>> = {
  master: 'cardType.master',
  conviction: 'cardType.conviction',
  action: 'cardType.action',
  political_action: 'cardType.political_action',
  ally: 'cardType.ally',
  equipment: 'cardType.equipment',
  retainer: 'cardType.retainer',
  power: 'cardType.power',
  action_modifier: 'cardType.action_modifier',
  reaction: 'cardType.reaction',
  combat: 'cardType.combat',
  event: 'cardType.event',
  reflex: 'cardType.reflex',
  vampire: 'cardType.vampire',
  imbued: 'cardType.imbued',
  other: 'cardType.other',
}

export const DISCIPLINE_KEYS: Readonly<Record<string, MessageKey>> = {
  abo: 'discipline.abo',
  ani: 'discipline.ani',
  aus: 'discipline.aus',
  cel: 'discipline.cel',
  chi: 'discipline.chi',
  dai: 'discipline.dai',
  dem: 'discipline.dem',
  dom: 'discipline.dom',
  fli: 'discipline.fli',
  flight: 'discipline.fli',
  for: 'discipline.for',
  mal: 'discipline.mal',
  mel: 'discipline.mel',
  myt: 'discipline.myt',
  nec: 'discipline.nec',
  obe: 'discipline.obe',
  obf: 'discipline.obf',
  obl: 'discipline.obl',
  obt: 'discipline.obt',
  pot: 'discipline.pot',
  pre: 'discipline.pre',
  pro: 'discipline.pro',
  qui: 'discipline.qui',
  san: 'discipline.san',
  ser: 'discipline.ser',
  spi: 'discipline.spi',
  str: 'discipline.str',
  tem: 'discipline.tem',
  tha: 'discipline.tha',
  thn: 'discipline.thn',
  val: 'discipline.val',
  vic: 'discipline.vic',
  vis: 'discipline.vis',
  def: 'discipline.def',
  inn: 'discipline.inn',
  jud: 'discipline.jud',
  jus: 'discipline.jud',
  mar: 'discipline.mar',
  red: 'discipline.red',
  ven: 'discipline.ven',
  vin: 'discipline.vin',
  viz: 'discipline.vin',
}

export const PATH_KEYS: Readonly<Record<string, MessageKey>> = {
  caine: 'path.caine',
  cathari: 'path.cathari',
  death_and_the_soul: 'path.death_and_the_soul',
  power_and_the_inner_voice: 'path.power_and_the_inner_voice',
}

export const UNPLAYABLE_REASON_KEYS: Readonly<Record<UnplayableReason, MessageKey>> = {
  wrong_window: 'unplayable.wrong_window',
  no_master_phase_action: 'unplayable.no_master_phase_action',
  mandatory_action_due: 'unplayable.mandatory_action_due',
  out_of_turn_limit: 'unplayable.out_of_turn_limit',
  hidden_by_smart_pass: 'unplayable.hidden_by_smart_pass',
  unique_in_play: 'unplayable.unique_in_play',
  already_played_game: 'unplayable.already_played_game',
  already_played_turn: 'unplayable.already_played_turn',
  limited_bleed_used: 'unplayable.limited_bleed_used',
  barred: 'unplayable.barred',
  no_actor: 'unplayable.no_actor',
  missing_discipline: 'unplayable.missing_discipline',
  missing_requirement: 'unplayable.missing_requirement',
  insufficient_pool: 'unplayable.insufficient_pool',
  insufficient_blood: 'unplayable.insufficient_blood',
  insufficient_convictions: 'unplayable.insufficient_convictions',
  wrong_combat_range: 'unplayable.wrong_combat_range',
  no_preventable_damage: 'unplayable.no_preventable_damage',
  not_needed: 'unplayable.not_needed',
  no_target: 'unplayable.no_target',
  condition_not_met: 'unplayable.condition_not_met',
  unknown: 'unplayable.unknown',
}

export const UNPLAYABLE_CONDITION_KEYS: Readonly<Record<UnplayableCondition, MessageKey>> = {
  not_enough_other_methuselahs: 'unplayable.cond.not_enough_other_methuselahs',
  not_enough_methuselahs: 'unplayable.cond.not_enough_methuselahs',
  no_methuselah_more_pool: 'unplayable.cond.no_methuselah_more_pool',
  no_methuselah_with_edge: 'unplayable.cond.no_methuselah_with_edge',
  no_methuselah_without_high_cap: 'unplayable.cond.no_methuselah_without_high_cap',
  no_methuselah_with_recent_vp: 'unplayable.cond.no_methuselah_with_recent_vp',
  no_unchosen_methuselah: 'unplayable.cond.no_unchosen_methuselah',
  not_enough_eligible_minions: 'unplayable.cond.not_enough_eligible_minions',
  not_enough_ash_cards: 'unplayable.cond.not_enough_ash_cards',
  no_eligible_card_in_play: 'unplayable.cond.no_eligible_card_in_play',
  no_contested_card: 'unplayable.cond.no_contested_card',
  cannot_gain_title: 'unplayable.cond.cannot_gain_title',
  no_equippable_in_hand: 'unplayable.cond.no_equippable_in_hand',
  no_employable_in_hand: 'unplayable.cond.no_employable_in_hand',
  need_two_targets: 'unplayable.cond.need_two_targets',
  need_paired_clan_targets: 'unplayable.cond.need_paired_clan_targets',
  no_eligible_uncontrolled: 'unplayable.cond.no_eligible_uncontrolled',
  need_two_uncontrolled: 'unplayable.cond.need_two_uncontrolled',
  no_eligible_ash_referendum: 'unplayable.cond.no_eligible_ash_referendum',
  no_younger_clan_vampire: 'unplayable.cond.no_younger_clan_vampire',
  no_valid_destination: 'unplayable.cond.no_valid_destination',
  no_eligible_vampire_of_clan: 'unplayable.cond.no_eligible_vampire_of_clan',
  not_enough_discard_cards: 'unplayable.cond.not_enough_discard_cards',
  no_matching_ash_card: 'unplayable.cond.no_matching_ash_card',
  no_discipline_to_gain: 'unplayable.cond.no_discipline_to_gain',
  no_unlocked_holding: 'unplayable.cond.no_unlocked_holding',
  requires_sect: 'unplayable.cond.requires_sect',
  requires_title: 'unplayable.cond.requires_title',
  requires_clan: 'unplayable.cond.requires_clan',
  requires_not_clan: 'unplayable.cond.requires_not_clan',
  requires_path: 'unplayable.cond.requires_path',
  requires_vampire: 'unplayable.cond.requires_vampire',
  requires_imbued: 'unplayable.cond.requires_imbued',
  requires_ally: 'unplayable.cond.requires_ally',
  requires_black_hand: 'unplayable.cond.requires_black_hand',
  requires_infernal: 'unplayable.cond.requires_infernal',
  requires_red_list: 'unplayable.cond.requires_red_list',
  requires_capacity_at_least: 'unplayable.cond.requires_capacity_at_least',
  requires_capacity_at_most: 'unplayable.cond.requires_capacity_at_most',
  requires_unlocked: 'unplayable.cond.requires_unlocked',
  requires_locked: 'unplayable.cond.requires_locked',
  requires_ready: 'unplayable.cond.requires_ready',
  requires_in_torpor: 'unplayable.cond.requires_in_torpor',
  requires_edge: 'unplayable.cond.requires_edge',
  requires_no_edge: 'unplayable.cond.requires_no_edge',
  requires_not_own_turn: 'unplayable.cond.requires_not_own_turn',
  requires_own_turn: 'unplayable.cond.requires_own_turn',
  requires_control_sect: 'unplayable.cond.requires_control_sect',
  requires_control_title: 'unplayable.cond.requires_control_title',
  requires_control_clan: 'unplayable.cond.requires_control_clan',
  already_has_copy: 'unplayable.cond.already_has_copy',
  requires_counters: 'unplayable.cond.requires_counters',
  requires_no_counters: 'unplayable.cond.requires_no_counters',
  requires_library_cards: 'unplayable.cond.requires_library_cards',
  requires_crypt_cards: 'unplayable.cond.requires_crypt_cards',
  requires_gehenna_in_play: 'unplayable.cond.requires_gehenna_in_play',
  requires_no_gehenna_in_play: 'unplayable.cond.requires_no_gehenna_in_play',
  requires_hand_cards: 'unplayable.cond.requires_hand_cards',
  requires_bleed_action: 'unplayable.cond.requires_bleed_action',
  requires_not_bleed_action: 'unplayable.cond.requires_not_bleed_action',
  requires_political_action: 'unplayable.cond.requires_political_action',
  requires_hunt_action: 'unplayable.cond.requires_hunt_action',
  requires_directed_action: 'unplayable.cond.requires_directed_action',
  requires_directed_at_you: 'unplayable.cond.requires_directed_at_you',
  requires_undirected_action: 'unplayable.cond.requires_undirected_action',
  requires_action_by_vampire: 'unplayable.cond.requires_action_by_vampire',
  requires_action_by_younger: 'unplayable.cond.requires_action_by_younger',
  requires_no_block_attempt: 'unplayable.cond.requires_no_block_attempt',
  requires_blocks_declined: 'unplayable.cond.requires_blocks_declined',
  requires_no_votes_cast: 'unplayable.cond.requires_no_votes_cast',
  requires_first_round: 'unplayable.cond.requires_first_round',
  requires_not_first_round: 'unplayable.cond.requires_not_first_round',
  requires_opponent_vampire: 'unplayable.cond.requires_opponent_vampire',
  requires_opponent_ally: 'unplayable.cond.requires_opponent_ally',
  requires_opponent_younger: 'unplayable.cond.requires_opponent_younger',
  requires_damage_pending: 'unplayable.cond.requires_damage_pending',
  requires_no_aim_yet: 'unplayable.cond.requires_no_aim_yet',
  requires_can_attempt_block: 'unplayable.cond.requires_can_attempt_block',
  requires_no_optional_action_yet: 'unplayable.cond.requires_no_optional_action_yet',
  requires_played_card_match: 'unplayable.cond.requires_played_card_match',
  already_political_this_turn: 'unplayable.cond.already_political_this_turn',
  already_used_action: 'unplayable.cond.already_used_action',
  already_used_combat: 'unplayable.cond.already_used_combat',
  already_used_phase: 'unplayable.cond.already_used_phase',
  card_locked: 'unplayable.cond.card_locked',
  card_contested: 'unplayable.cond.card_contested',
  host_locked: 'unplayable.cond.host_locked',
  host_not_ready: 'unplayable.cond.host_not_ready',
  host_below_cap: 'unplayable.cond.host_below_cap',
  ally_cannot_pay_blood: 'unplayable.cond.ally_cannot_pay_blood',
  entered_this_turn: 'unplayable.cond.entered_this_turn',
  stolen_this_round: 'unplayable.cond.stolen_this_round',
  weapon_unusable: 'unplayable.cond.weapon_unusable',
  equipment_unusable: 'unplayable.cond.equipment_unusable',
  no_target_methuselah: 'unplayable.cond.no_target_methuselah',
  no_target_vampire: 'unplayable.cond.no_target_vampire',
  no_target_ally: 'unplayable.cond.no_target_ally',
  no_target_minion: 'unplayable.cond.no_target_minion',
  no_target_in_torpor: 'unplayable.cond.no_target_in_torpor',
  no_target_younger: 'unplayable.cond.no_target_younger',
  no_target_own_minion: 'unplayable.cond.no_target_own_minion',
  no_target_opposing_minion: 'unplayable.cond.no_target_opposing_minion',
  no_target_card_in_play: 'unplayable.cond.no_target_card_in_play',
  no_target_uncontrolled: 'unplayable.cond.no_target_uncontrolled',
  no_target_unlocked: 'unplayable.cond.no_target_unlocked',
  no_target_locked: 'unplayable.cond.no_target_locked',
  unknown: 'unplayable.condition_not_met',
}

export const UNPLAYABLE_SUBTYPE_KEYS: Readonly<Record<string, MessageKey>> = {
  location: 'unplayable.subtype.location',
  weapon: 'unplayable.subtype.weapon',
  title: 'unplayable.subtype.title',
  gehenna: 'unplayable.subtype.gehenna',
}

export const EXPECTED_WINDOW_KEYS: Readonly<Record<ExpectedWindow, MessageKey>> = {
  master_phase: 'expectedWindow.master_phase',
  minion_phase: 'expectedWindow.minion_phase',
  action_announced: 'expectedWindow.action_announced',
  block_window: 'expectedWindow.block_window',
  blocks_declined: 'expectedWindow.blocks_declined',
  after_resolution: 'expectedWindow.after_resolution',
  combat: 'expectedWindow.combat',
  referendum: 'expectedWindow.referendum',
  unlock_phase: 'expectedWindow.unlock_phase',
  discard_phase: 'expectedWindow.discard_phase',
  as_played: 'expectedWindow.as_played',
  reaction: 'expectedWindow.reaction',
  unknown: 'expectedWindow.unknown',
}

export const STAT_SOURCE_KIND_KEYS: Readonly<Record<StatSourceKind, MessageKey>> = {
  base: 'statSource.base',
  card: 'statSource.card',
  modifier: 'statSource.modifier',
  reduction: 'statSource.reduction',
  cap: 'statSource.cap',
  unknown: 'statSource.unknown',
}

export const ACTIVE_EFFECT_SCOPE_KEYS: Readonly<Record<ActiveEffectScope, MessageKey>> = {
  table: 'activeEffectScope.table',
  seat: 'activeEffectScope.seat',
  minion: 'activeEffectScope.minion',
  action: 'activeEffectScope.action',
  combat: 'activeEffectScope.combat',
  unknown: 'activeEffectScope.unknown',
}

export const ACTIVE_EFFECT_KIND_KEYS: Readonly<Record<ActiveEffectKind, MessageKey>> = {
  turns_reversed: 'activeEffect.turns_reversed',
  card_barred: 'activeEffect.card_barred',
  clan_block_ban: 'activeEffect.clan_block_ban',
  blocker_clan_ban: 'activeEffect.blocker_clan_ban',
  blind_spot: 'activeEffect.blind_spot',
  no_modifiers: 'activeEffect.no_modifiers',
  no_more_modifiers: 'activeEffect.no_more_modifiers',
  no_discipline_cards: 'activeEffect.no_discipline_cards',
  modifier_bar: 'activeEffect.modifier_bar',
  unblockable: 'activeEffect.unblockable',
  block_restriction: 'activeEffect.block_restriction',
  equipment_barred: 'activeEffect.equipment_barred',
  retainers_silenced: 'activeEffect.retainers_silenced',
  no_strike_cards: 'activeEffect.no_strike_cards',
  no_fortitude_prevention: 'activeEffect.no_fortitude_prevention',
  forced_bleed: 'activeEffect.forced_bleed',
  lasting_effect: 'activeEffect.lasting_effect',
  timed_modifier: 'activeEffect.timed_modifier',
  unknown: 'activeEffect.unknown',
}

export function formatPhase(phase: string, locale: LocaleCode = getLocale()): string {
  const key = PHASE_KEYS[phase as Phase]
  return key ? t(key, undefined, locale) : phase.replace(/_/g, ' ')
}

export function formatActionOutcome(
  outcome: string,
  locale: LocaleCode = getLocale(),
): string {
  const key = ACTION_OUTCOME_KEYS[outcome as ActionOutcome]
  return key ? t(key, undefined, locale) : outcome.replace(/_/g, ' ')
}

export function formatReferendumStep(
  step: string,
  locale: LocaleCode = getLocale(),
): string {
  const key = REFERENDUM_STEP_KEYS[step as ReferendumStep]
  return key ? t(key, undefined, locale) : step.replace(/_/g, ' ')
}

export function formatActionStepTip(
  step: string,
  continueOpen = false,
  locale: LocaleCode = getLocale(),
): string {
  if (continueOpen) {
    return t('actionStep.tip.continueAvailable', undefined, locale)
  }
  const key = ACTION_STEP_TIP_KEYS[step as ActionStep]
  return key ? t(key, undefined, locale) : t('actionStep.tip.unknown', undefined, locale)
}

export function formatCombatWindowTip(
  window: string | null | undefined,
  locale: LocaleCode = getLocale(),
): string | null {
  if (!window) return null
  const key = COMBAT_WINDOW_TIP_KEYS[window as CombatWindow]
  return key ? t(key, undefined, locale) : null
}

export function formatReferendumStepTip(
  step: string,
  locale: LocaleCode = getLocale(),
): string {
  const key = REFERENDUM_STEP_TIP_KEYS[step as ReferendumStep]
  return key ? t(key, undefined, locale) : t('referendumStep.tip.unknown', undefined, locale)
}

export function formatCauseRule(
  rule: string | null | undefined,
  locale: LocaleCode = getLocale(),
): string | null {
  if (!rule || rule === 'unknown') return null
  const key = CAUSE_RULE_KEYS[rule as CauseRule]
  return key ? t(key, undefined, locale) : null
}

export function formatExpectedWindow(
  window: string | null | undefined,
  locale: LocaleCode = getLocale(),
): string | null {
  if (!window || window === 'unknown') return null
  const key = EXPECTED_WINDOW_KEYS[window as ExpectedWindow]
  return key ? t(key, undefined, locale) : null
}

export function formatStatSourceKind(
  kind: string,
  locale: LocaleCode = getLocale(),
): string {
  const key = STAT_SOURCE_KIND_KEYS[kind as StatSourceKind]
  return key ? t(key, undefined, locale) : t('statSource.unknown', undefined, locale)
}

export function formatActiveEffectScope(
  scope: string,
  locale: LocaleCode = getLocale(),
): string {
  const key = ACTIVE_EFFECT_SCOPE_KEYS[scope as ActiveEffectScope]
  return key ? t(key, undefined, locale) : t('activeEffectScope.unknown', undefined, locale)
}

export function formatReferendumOutcome(
  outcome: string,
  locale: LocaleCode = getLocale(),
): string {
  const key = REFERENDUM_OUTCOME_KEYS[outcome as ReferendumOutcome]
  return key ? t(key, undefined, locale) : outcome.replace(/_/g, ' ')
}

export function formatRange(range: string, locale: LocaleCode = getLocale()): string {
  const key = RANGE_KEYS[range as Range]
  return key ? t(key, undefined, locale) : range.replace(/_/g, ' ')
}

export function formatStrikeKind(kind: string, locale: LocaleCode = getLocale()): string {
  const key = STRIKE_KIND_KEYS[kind as StrikeKind]
  return key ? t(key, undefined, locale) : kind.replace(/_/g, ' ')
}

export function formatZone(zone: string, locale: LocaleCode = getLocale()): string {
  const key = ZONE_KEYS[zone as Zone]
  return key ? t(key, undefined, locale) : zone.replace(/_/g, ' ')
}

export function formatZoneLower(zone: string, locale: LocaleCode = getLocale()): string {
  return formatZone(zone, locale).toLowerCase()
}

export function formatSect(
  sect: string | null | undefined,
  locale: LocaleCode = getLocale(),
): string | null {
  if (!sect || sect === 'unknown') return null
  const key = SECT_KEYS[sect as Sect]
  return key ? t(key, undefined, locale) : sect
}

export function formatTitle(title: Title, locale: LocaleCode = getLocale()): string {
  const key = TITLE_ID_KEYS[title.id.toLowerCase()]
  const base = key ? t(key, undefined, locale) : title.id.replace(/_/g, ' ')
  if (title.of) {
    return t('title.withOf', { title: base, of: title.of }, locale)
  }
  return base
}

export function formatTrait(trait: string, locale: LocaleCode = getLocale()): string {
  const key = TRAIT_KEYS[trait as Trait]
  return key ? t(key, undefined, locale) : trait.replace(/_/g, ' ')
}

export function formatMarkerKind(kind: string, locale: LocaleCode = getLocale()): string {
  const key = MARKER_KIND_KEYS[kind as MarkerKind]
  return key ? t(key, undefined, locale) : kind.replace(/_/g, ' ')
}

export function formatCardType(rawType: string, locale: LocaleCode = getLocale()): string {
  const norm = rawType.trim().toLowerCase().replace(/\s+/g, '_')
  const key = CARD_TYPE_KEYS[norm]
  return key ? t(key, undefined, locale) : rawType.replace(/_/g, ' ')
}

export function formatCardTypeGroup(groupType: string, locale: LocaleCode = getLocale()): string {
  return groupType
    .split(' / ')
    .map((part) => formatCardType(part, locale))
    .join(' / ')
}

export function formatDiscipline(
  code: string | null | undefined,
  locale: LocaleCode = getLocale(),
): string {
  if (!code) return ''
  const key = DISCIPLINE_KEYS[code.toLowerCase()]
  if (key) return t(key, undefined, locale)
  return formatValue(code, locale)
}

export function formatValue(
  value: string | null | undefined,
  locale: LocaleCode = getLocale(),
): string {
  if (!value) return ''
  const lower = value.toLowerCase()
  const pathKey = PATH_KEYS[lower]
  if (pathKey) return t(pathKey, undefined, locale)
  const titleKey = TITLE_ID_KEYS[lower]
  if (titleKey) return t(titleKey, undefined, locale)
  const sectKey = SECT_KEYS[lower as Sect]
  if (sectKey && lower !== 'unknown') return t(sectKey, undefined, locale)
  return formatClanId(value)
}
