//! Combat context (`CombatCtx`, `Step`) and damage resolution math (engine.md
//! §6.7).

use super::side::{Bank, Damage, Held, Range, Side, StrikeHit, StrikeSnap, StrikeUndo};
use super::{cleaves, ranged_bonus, source_rider, strike_plus};
use crate::cards::{self, Effect, PlayCtx, StrikeKind, Window};
use crate::decision::WindowLabel;
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Source;
use crate::state::{CardId, GameState};
use crate::window::OrderedWindow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    BeforeRange,
    DetermineRange,
    BeforeStrikes,
    /// Side `i` chooses its strike.
    ChooseStrike(usize),
    /// The first strike chosen, before the second
    /// (`Window::CombatStrikeAnnounced`; rules-qa 44.8).
    BetweenStrikes,
    /// Both strikes chosen, before they resolve.
    BeforeResolution,
    /// Side `i` prevents the damage pending on it.
    Prevent(usize),
    /// A prevention of `n` covering part of mixed damage on `side`: `by`
    /// picks the aggravated points it covers (spec §4.5.2; owner
    /// 2026-09-04), then `back` to that side's prevention, None the others';
    /// `with` as for `AllocateSource`.
    Allocate {
        side: usize,
        n: u8,
        by: SeatId,
        back: Option<usize>,
        with: Option<&'static str>,
    },
    /// Points just prevented on `side`: `by` picks how many were strike
    /// damage, in `lo_a..=hi_a` / `lo_n..=hi_n` (Disarm reads it; rules-qa
    /// 29.3). Then `back`, as for `Allocate`.
    AllocateSource {
        side: usize,
        lo_a: u8,
        hi_a: u8,
        lo_n: u8,
        hi_n: u8,
        by: SeatId,
        back: Option<usize>,
        /// Poker's watched Discipline, when the prevention required it
        /// (`Side::preventing_with`, kept for the pick).
        with: Option<&'static str>,
    },
    /// Prevention by minions out of the combat, each Methuselah from the
    /// acting one (Martyr's Resilience; ANK 20181101).
    OthersPrevent,
    /// The damage about to land sends side `1 - i`'s vampire to torpor:
    /// side `i` may replace it (Decapitate [POT]).
    GoingToTorpor(usize),
    AdditionalStrikes,
    Press,
    EndOfRound,
    /// After the preventions, side `i`'s hand or melee weapon strike damage
    /// about to land: its striker's moment (Twisting the Knife).
    DamageLanding(usize),
}

/// What a strike's damage successfully inflicted on side `i` owes, settled
/// as the damage lands (`Engine::settle_hit_due`).
#[derive(Clone, Copy, Debug)]
pub(super) enum HitDue {
    /// An aim's clause (Target Hand, Head, Leg).
    Aim(cards::AimHit),
    /// The struck ally burns later (Cobra Fangs).
    BurnLater,
    /// The struck vampire's torpor at its unlock, the card's stand-in on
    /// it (Cobra Fangs [SER]).
    TorporAtUnlock(Held),
}

/// Each side's damage set aside (pending, strike damage, unpreventable
/// normal and aggravated), the retainers' (`CombatCtx::damage_shelf`).
pub type DamageShelf = ([(Damage, Damage, u8, u8); 2], Vec<(CardId, u8)>);

/// A strike effect landed (`CombatCtx::landed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed {
    /// Liquefy the Mortal Coil [vic]: that blood from that vampire.
    Liquefy(MinionId, u8),
    /// Elixir of Distillation: that vampire and blood, if it landed, that
    /// weapon.
    Distill(Option<(MinionId, u8)>, CardId),
    /// Father Anthony: that minion stunned.
    Stun(MinionId),
}

/// Summary of a closed combat (`Engine::combat_outcomes`), untracked by
/// `GameState` hashing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatOutcome {
    pub combatants: [MinionId; 2],
    pub blood_before: [u8; 2],
    pub blood_after: [u8; 2],
    pub down: [bool; 2],
}

#[derive(Clone, Debug, Default)]
pub struct CombatCtx {
    /// `sides[0]` is the acting minion's, `sides[1]` the opponent's.
    pub sides: [Side; 2],
    /// Starting blood of `sides[0]` and `sides[1]` at `begin_combat`.
    pub(crate) start_blood: [u8; 2],
    /// The Methuselahs in the game clockwise from the acting one, as the
    /// combat began (an ousted one dropped): every one is polled
    /// (`poll`), Martyr's Resilience's prevention in this order (rules-qa
    /// 29.1).
    pub ring: Vec<SeatId>,
    /// The combatants as the combat began, acting first, before Nar-Sheptha
    /// (`GameState::combat_order`; `Engine::reorder_combat`).
    pub natural: [MinionId; 2],
    /// Weapons whose strike resolution burned the opposing vampire (Sword
    /// of the Archangel).
    pub burned_by: Vec<CardId>,
    /// Duma Rafiki's choices this round: the weapon to burn, or its damage.
    pub retainer_picks: Vec<(CardId, Option<CardId>)>,
    /// Weapons whose bearer took their once-each-combat damage for
    /// striking with them (Zip Gun).
    pub bearer_damaged: Vec<CardId>,
    /// Damage each weapon inflicted on each opposing vampire this combat,
    /// not dodged, prevented or immune to it counting (Wooden Stake,
    /// `Effect::TorporAtWeaponDamage`).
    pub weapon_damage: Vec<(CardId, MinionId, u8)>,
    /// Minions burned in this combat: (the minion burning them, their
    /// controller) — Predator's Transformation [ABO].
    pub burned_minions: Vec<(MinionId, SeatId)>,
    /// The titles of the vampires burned in this combat, by the minion
    /// burning them, read as they burned (Monty Coven).
    pub burned_titles: Vec<(MinionId, crate::crypt::Title)>,
    /// The minions that burned a vampire with a contract on it in this
    /// combat, read as it burned (Husamettin).
    pub burned_contracted: Vec<MinionId>,
    /// Each combatant's blood as last seen (Anathema: "reduced to 0 in
    /// combat" — a loss, not entering at 0; `Engine::settle_anathema`).
    pub anathema_seen: [u8; 2],
    pub round: u8,
    /// Strike pair within the round; 0 is the normal pair.
    pub pair: u8,
    pub range: Range,
    /// The range was set by an effect: skip the determine range step.
    pub range_set: bool,
    /// FBI Special Affairs Division: damage due to the acting vampire as
    /// the combat ends (an ally burned in it).
    pub fbi_damage: u8,
    /// The card inflicting it.
    pub fbi_card: Option<CardId>,
    /// Every round's range, the step skipped (Storm Sewers, Gang Tactics).
    pub each_round_range: Option<Range>,
    /// The acting minion's range each round of its action's combats, after
    /// the block's riders and before any other setter (Neutral Guard [obe]);
    /// whether this round's range is still that default, a block rider
    /// setting it first (PIB 20120214).
    pub default_range: Option<Range>,
    pub range_by_default: bool,
    pub only_hand_strikes: bool,
    /// "Neither combatant can strike" this round (One With the Land
    /// [PRO]: the first round).
    pub no_strikes_round: Option<u8>,
    pub step: Step,
    pub window: OrderedWindow,
    pub last_maneuver: Option<usize>,
    pub last_press: Option<usize>,
    /// An uncanceled press to continue stands.
    pub press_continue: bool,
    /// Frenzy: this round has a press, only to continue, no minion's,
    /// before any other (LSJ 20040521, ANK 20200525-1).
    pub round_press: bool,
    /// The side that just pressed to continue, its opponent's printed toll
    /// to pay (Petra; `Engine::pay_press_toll`).
    pub press_toll: Option<usize>,
    /// The round ended early (a combat ends strike, a combatant no longer
    /// ready): straight to the end-of-round window.
    pub round_over: bool,
    /// Damage dealt in the end-of-round window awaits prevention (Pulled
    /// Fangs): the window resumes after it.
    pub end_of_round_damage: bool,
    /// Pre-range damage awaits prevention (Outside the Hourglass): the
    /// before-range step then closes.
    pub pre_range_damage: bool,
    /// A would-end replacement started a new round.
    pub continued: bool,
    /// Card names played per minion, for `Limit::PerRound` / `PerCombat`.
    pub played_round: Vec<(MinionId, &'static str)>,
    /// For `Limit::PerExchange`, cleared as each pair resolves (Twisting
    /// the Knife).
    pub played_exchange: Vec<(MinionId, &'static str)>,
    /// `played_round` of the previous round (`Limit::NotAfterLastRound`).
    pub played_last_round: Vec<(MinionId, &'static str)>,
    /// Cards a minion cannot play again this combat, outside an action
    /// (Shape Mastery; `ActionCtx::barred_for_minion` in one).
    pub barred_for_minion: Vec<(MinionId, u16)>,
    pub played_combat: Vec<(MinionId, &'static str)>,
    /// Card modes played per minion, for `Limit::PerCombatThisMode`.
    pub played_combat_modes: Vec<(MinionId, u16, u8)>,
    /// The cards each combatant played, canceled ones too, by copy (Marthe
    /// Dizier).
    pub played_cards: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// Weather Control this combat: the round it was played and whether
    /// its damage grows each subsequent round.
    pub weather: Vec<(u8, bool)>,
    /// The round Weather Control's damage was dealt or staged, and the
    /// amount staged with the pre-range damage (one window, rules-qa
    /// 78.32): applied after prevention, unpreventable.
    pub weather_round: u8,
    /// The previous round was at close range (Expiate).
    pub prev_close: bool,
    pub weather_staged: u8,
    /// "All damage inflicted on vampires during the resulting combat is
    /// aggravated" (Dawn Operation).
    pub all_aggravated: bool,
    /// Rötschreck played on this vampire: locked and sent to torpor as the
    /// combat ends, not if it continues.
    pub rotschreck: Option<MinionId>,
    /// A card was played this round, by anyone (Undead Persistence).
    pub card_played_round: bool,
    /// Rounds in a row with no card played since a combatant persists,
    /// and how many end the combat (Undead Persistence).
    pub quiet_rounds: u8,
    pub quiet_limit: Option<u8>,
    /// Hunting the Beast [AUS]: the acting vampire, and the uncontrolled
    /// clan vampire and blood its Methuselah adds at the end of the combat
    /// if it is ready and the opposing vampire is not.
    pub won_uncontrolled_blood: Option<(MinionId, &'static str, u8)>,
    /// Each use of a weapon by its combatant bearer this combat, a strike
    /// with it or an ability of it (Glaser Rounds; rules-qa 124.122).
    pub weapon_uses: Vec<CardId>,
    /// A diablerie of this combat under way (`combat_diablerie`).
    pub diablerizing: bool,
    /// Damage an effect of a burn in that diablerie deals once its blood
    /// hunt is over: (minion, n, aggravated, the burned vampire dealing
    /// it) (Nakova; LSJ 20020411).
    pub after_hunt_damage: Vec<(MinionId, u8, bool, MinionId)>,
    /// Games of Instinct: at the end, the only ready combatant gains blood
    /// equal to the opposing vampire's capacity.
    pub lone_ready_gains_capacity: Option<Source>,
    /// Damage aimed at retainers in this strike pair, waiting for
    /// prevention like the combatants' (Martyr's Resilience).
    pub retainer_pending: Vec<(CardId, u8)>,
    /// The others' prevention window of this pair has run.
    pub others_prevented: bool,
    /// The strikes just resolved: Blood of Acid's reflection is staged once
    /// their preventions are done.
    pub reflect_due: bool,
    /// Each side's strike choice this pair: a strike canceled and chosen
    /// anew reverts what it changed (Primal Instincts; `StrikeUndo`).
    pub strike_undo: [Option<Box<StrikeUndo>>; 2],
    /// Weapons whose strike landed this round, a counter on each as it
    /// ends (The Crimson Sentinel).
    pub round_end_counters: Vec<CardId>,
    /// A prevention of its own under way (Blood of Acid, Twisting the
    /// Knife): the damage pending set aside meanwhile (ANK 20200517-2, LSJ
    /// 20070930).
    pub damage_shelf: Option<DamageShelf>,
    /// Potio Martyrium's damage just dealt, awaiting its prevention before
    /// the combat goes on (LSJ 20100205).
    pub martyrdom: bool,
    /// Byzar's burn replaced in an Amaranth's diablerie: his torpor goes
    /// through the going-to-torpor step again (ANK 20210424).
    pub back_to_torpor: bool,
    /// The strike waiting on a first strike (a vampire striking "with first
    /// strike", Elimelech): its side as chosen, resolved once the first
    /// strike's damage is applied, if that minion is still ready.
    pub held_strike: Option<(usize, Side)>,
    /// A second choosing its strike: its side's own `Side` held aside
    /// while the second's stands in `sides`, and the range, read as close
    /// meanwhile (Winged Second: "as if at close range").
    pub second_swap: Option<(usize, Box<Side>, Range)>,
    /// The held strike is resolving: the pair's retainer and environmental
    /// damage are already in.
    pub held_pass: bool,
    /// In-play abilities used this combat, by copy ("each combat").
    pub abilities_used: Vec<(cards::AbilitySource, u8)>,
    /// Abilities used this round ("each round", Rowena).
    pub abilities_used_round: Vec<(cards::AbilitySource, u8)>,
    /// Abilities used this strike exchange, cleared as each pair resolves
    /// (Bundi, `Limit::PerExchange`).
    pub abilities_used_exchange: Vec<(cards::AbilitySource, u8)>,
    /// Weapons a retainer uses in a round's normal strike resolution: the
    /// retainer, the weapon, the round, its strength (Ghoul Retainer).
    pub retainer_uses: Vec<(CardId, CardId, u8, u8)>,
    /// Gun-strike prevention left this combat, by copy (Kevlar Vest).
    pub gun_prevention_left: Vec<(CardId, u8)>,
    /// The equipment on the blocker when it blocked (Sniper Rifle); empty
    /// unless this is the blocked minion's own combat (cleared after a new
    /// combat, Coordinate Attacks, a slave's swap).
    pub held_at_block: Vec<CardId>,
    /// The contracts on its minions as it began: (host, card, chosen).
    pub contracts: Vec<(MinionId, CardId, Vec<MinionId>)>,
    /// Begun by a successful action's resolution (entering combat as a Ⓓ
    /// action), not by a block: part of the action (spec §4.1.2), its
    /// after-combat window leading to after resolution (rules-qa 17.3).
    pub at_resolution: bool,
    /// Begun by an ability used after the action's resolution (The
    /// Guardian): over, it returns to the after-resolution window.
    pub after_resolution: bool,
    /// Cards to put on their minion after combat ends (Pass Through Shadow
    /// [OBL]), from the ash heap; not if the combat continues.
    pub after_combat: Vec<Held>,
    /// Damage inflicted after combat ends: `(target, n, from, preventable)`;
    /// preventable for Arianne, The Conqueror, unpreventable for Catatonic
    /// Fear [PRE], Riposte, Loving Agony, and Mariel; not if combat continues.
    pub after_combat_damage: Vec<(MinionId, u8, MinionId, bool)>,
    /// Damage after combat ends on each retainer a combatant then has, and
    /// its source (Mariel, Lady Thunder); not if the combat continues.
    pub after_combat_retainer_damage: Vec<(MinionId, u8, MinionId)>,
    /// Meat Hook: the copies whose press on a hit was had this combat.
    pub hit_presses_had: Vec<CardId>,
    /// The ammo used on each gun this combat (Caseless Rounds,
    /// Scattershot): one a gun, its effect for the rest of the combat.
    pub ammo: Vec<(CardId, cards::Ammo)>,
    /// Kiss of Cathari [OBF]/[PRE]: the minions stunned after combat ends.
    pub after_combat_stun: Vec<MinionId>,
    /// Serpent's Numbing Kiss [PRE][SER], Morphean Blow [val]: the cards put
    /// on these minions after combat ends, their strikers burning that
    /// blood, the minion locked if set.
    pub after_combat_put: Vec<(Held, MinionId, u8, bool, bool)>,
    /// Oubliette [OBT]: blood or life burned after combat ends, not damage
    /// (LSJ 20080226).
    pub after_combat_burn: Vec<(MinionId, u8, MinionId)>,
    /// Mercy for the Weak: blood gained after combat, lost if the combat
    /// continues or another begins (RTR 20020501).
    pub after_combat_blood: Vec<(MinionId, u8, Source)>,
    /// Mummify: its striker to torpor after combat, lost alike.
    pub torpor_after_combat: Vec<MinionId>,
    /// Blood or life gained after combat by a minion still ready: n, or
    /// what it lost to damage past the baseline n (Save Face; Imposing
    /// Phantasm: `Side::combat_lost`); kept through a continued round, lost
    /// to a new combat (rules-qa 65.1); its card the cause.
    pub after_combat_gain: Vec<(MinionId, u8, bool, Source)>,
    /// Horrid Reality's weapons, burned (or shuffled back) as this combat
    /// ends, a new one queued or not (LSJ 20020313).
    pub end_fate: Vec<(CardId, bool)>,
    /// Illusions of the Kindred: (its player, its side, full blood), the
    /// illusion's combat begun as this one ends.
    pub illusion: Option<(SeatId, usize, bool)>,
    /// Minions removed from the game as this combat ends (Illusions of the
    /// Kindred's vampire; PIB 20110810: burned, it stays burned).
    pub remove_at_end: Vec<MinionId>,
    /// (victim, striker): -1 capacity as this combat ends, once a combat
    /// (Violet Tremain; LSJ 20020915).
    pub shrink_at_end: Vec<(MinionId, MinionId)>,
    /// Burned as the combat ends, still in it, its strike resolved (Escaped
    /// Mental Patient; LSJ 20001127-2, LSJ 20100527).
    pub burn_self_at_end: Vec<MinionId>,
    /// A combat the action queued (Hedonism): the action's step resumes
    /// after it.
    pub queued: bool,
    /// Psyche! [CEL]: a combat with the same minions queued as this one
    /// ends.
    pub psyche: bool,
    /// Coordinate Attacks, Follow the Alpha: the minion who locks and
    /// enters combat with the opposing minion as this one ends, in place
    /// of side `.1`'s minion, with an optional maneuver the first round if
    /// `.2`, the opposing minion barred `.3` that round.
    pub coordinate: Option<(MinionId, usize, bool, crate::cards::FirstRoundBar)>,
    /// Legacy of Power: the combatants still ready and vampires go to
    /// torpor after this combat, unless it continues or another begins.
    pub torpor_after: bool,
    /// The vampire taking that place is Marie-Pierre's, no strike barred.
    pub joined: bool,
    /// Marie-Pierre's offer made: the combat's end resumes past it.
    pub join_asked: bool,
    /// Haven Hunting's offers made, by side.
    pub again_asked: [bool; 2],
    /// Stand-ins that last the combat (Liquefy [VIC]).
    pub stand_ins: Vec<CardId>,
    /// Strike effects landed, applied once the strikes have resolved.
    pub landed: Vec<Landed>,
    /// Liquefy [VIC]'s strike landed: its diablerie, made as the damage
    /// applies.
    pub diablerie: Option<(MinionId, MinionId)>,
    /// A diablerie made in the combat (Amaranth's, Liquefy [VIC]'s): its
    /// blood hunt next, the combat suspended (rules-qa 113.10).
    pub diablerized: Option<(MinionId, MinionId)>,
    /// Abuse of Power: at the end of the combat, if only one combatant is
    /// ready, the controller of the other burns n pool.
    pub one_ready_burn: Option<(u8, Source)>,
    /// Taunt the Caged Beast [ANI]: at the end of the combat, if only one
    /// combatant is ready, it gains n blood; its card the cause.
    pub one_ready_gains: Option<(u8, Source)>,
    /// Pillars Fall: the card put on the acting vampire at the end of the
    /// combat if the opposing vampire is not ready.
    pub put_if_opposing_down: Option<Held>,
    /// Yawp Court: the Sabbat vampire in combat with the acting vampire
    /// before the referendum, and the location.
    pub yawp: Option<(MinionId, CardId)>,
    /// Hunting the Quarry [cel]/[tha] played as the combat is about to
    /// end: no "would end" effect after it (ANK 20191219).
    pub end_fixed: bool,
    /// The minions sent to torpor during this combat.
    pub torpored: Vec<MinionId>,
    /// Morbidity: (the card in play holding the blood, the vampire it came
    /// from) — moved back as the combat ends and the card burns.
    pub morbidity: Vec<(CardId, MinionId)>,
    /// Trap and Conquer the Beast in play: the card, and for Conquer its
    /// vampire's side and whether its press is optional.
    pub traps: Vec<(CardId, Option<(usize, bool)>)>,
    /// Cards put on a combatant for this combat, burned as it ends (Inner
    /// Essence: "once this combat").
    pub burn_at_end: Vec<CardId>,
    /// Out of play until the combat ends, no action under way (Dagger).
    pub return_at_end: Vec<CardId>,
    /// Cards put in play this round ("not usable the round it is put in
    /// play", Molotov Cocktail).
    pub placed_this_round: Vec<CardId>,
    /// Equipment stolen this round: its new bearer may not use it until the
    /// next round (rulebook "Steal Equipment"; LSJ 19980206).
    pub stolen_this_round: Vec<CardId>,
    /// Blissful Agony [VAL]: the chosen minion the opposing vampire enters
    /// combat with as this one ends, and the striker's side; lost if the
    /// combat continues (RTR 20020501).
    pub redirect: Option<(MinionId, usize)>,
    /// Blissful Agony [VAL] by both: the side whose resolves first.
    pub redirect_first: Option<usize>,
    /// Darkness Within: (the card in play the blood moves to, its vampire),
    /// each round of this combat.
    pub drains: Vec<(CardId, MinionId)>,
    /// Darkness Within beside a steal strike: whether the drain goes first,
    /// as the acting Methuselah ordered it for this resolution.
    pub drain_first: Option<bool>,
    /// Weapons burned as this round ends, if still in play (Baal's Bloody
    /// Talons; LSJ 20100211-2).
    pub burn_at_round_end: Vec<CardId>,
    /// The next round's range, set by the first effect setting it (Target
    /// Head; PIB 20120214).
    pub next_round_range: Option<Range>,
    /// Allies whose burn waits for the combat's end, no action under way
    /// (Cobra Fangs).
    pub burn_allies_at_end: Vec<MinionId>,
    /// The blocker of the action, this combat begun by its block (not a
    /// queued or Psyche! one): Collapse the Arches (rules-qa 122.74).
    pub blocker: Option<MinionId>,
    /// Crawling Chamber [VIS]'s damage under prevention: the press step
    /// opens once it is applied.
    pub press_step_prevention: bool,
    /// Free Fight: (its player, the Blood Brothers it locked, the round its
    /// before-range swap was last asked).
    pub free_fight: Vec<(SeatId, Vec<MinionId>, u8)>,
    /// Free Fight's swap asked as a combatant left the ready region.
    pub free_fight_ending: bool,
    /// That swap asked mid-round, as the damage left it out of the ready
    /// region: the newcomer goes on from the press step (rules-qa 124.89).
    pub free_fight_mid: bool,
    /// Tracker's Mark's own window, its moment right after a damage
    /// resolution whose next window is no untimed one (the press step's
    /// damage): `window` polls for it first (owner, rules-qa 124.235).
    pub marking: bool,
    /// Free Fight [SAN]: each Brother's optional press, the round it was
    /// given, kept for the one swapped in (`Engine::become_combatant`).
    pub free_fight_presses: Vec<(MinionId, u8)>,
    /// The last maneuver's undo: (its side, `last_maneuver` before it, its
    /// side's banked presses before it); `maneuver_cancel_due`: the
    /// opposing side may cancel it (Rigor Mortis [THN]).
    pub maneuver_undo: Option<(usize, Option<usize>, u8)>,
    pub maneuver_cancel_due: bool,
    /// Each round of this combat defaults to long range (Fear of the Void
    /// Below [dai]).
    pub long_by_default: bool,
    /// The next round allows only hand strikes (Grasp of the Python
    /// [SER]).
    pub next_round_hand_only: bool,
    /// This pair, the opposing side chooses its strike first (Rapid
    /// Thought [CEL]).
    pub strike_order_swapped: bool,
    /// Random discards due from this resolution: (seat, n).
    pub discards_due: Vec<(SeatId, u8)>,
}

/// A combat window's order: the acting Methuselah, the defending one,
/// then the others clockwise (rulebook "Combat": the impulse goes on to
/// every Methuselah; rules-qa 87.28).
pub(super) fn poll(sides: &[Side; 2], ring: &[SeatId]) -> Vec<SeatId> {
    let mut order = vec![sides[0].seat];
    for &s in std::iter::once(&sides[1].seat).chain(ring) {
        if !order.contains(&s) {
            order.push(s);
        }
    }
    order
}

/// The tags of the card mode `play` played.
pub(crate) fn played_tags(play: &PlayCtx) -> &'static [&'static str] {
    match play.card {
        u16::MAX => &[],
        card => LIBRARY[card as usize]
            .modes
            .get(cards::library_mode(card, play.mode as usize))
            .map_or(&[], |m| m.tags),
    }
}

/// A card requiring `tags` requires one of `only` (Target Leg).
pub(crate) fn requires_any(tags: &[&str], only: &[&str]) -> bool {
    tags.iter()
        .any(|t| only.iter().any(|o| o.eq_ignore_ascii_case(t)))
}

impl CombatCtx {
    /// The damage pending set aside on `damage_shelf` (`DamageShelf`).
    pub(super) fn shelve_damage(&mut self) {
        let sides = self.sides.each_mut().map(|s| {
            (
                std::mem::take(&mut s.pending),
                std::mem::take(&mut s.strike_damage),
                std::mem::take(&mut s.unpreventable),
                std::mem::take(&mut s.unpreventable_aggravated),
            )
        });
        let retainers = std::mem::take(&mut self.retainer_pending);
        self.damage_shelf = Some((sides, retainers));
    }

    /// The combat continues or another follows it: what it would do after
    /// combat is lost (RTR 20020501; ANK 20250613), the gains kept through a
    /// continued round, lost to a `new_combat` (rules-qa 65.1).
    pub(super) fn lose_after_combat_effects(&mut self, new_combat: bool) {
        self.after_combat.clear();
        self.after_combat_damage.clear();
        self.after_combat_retainer_damage.clear();
        self.after_combat_stun.clear();
        self.after_combat_put.clear();
        self.after_combat_burn.clear();
        self.after_combat_blood.clear();
        self.torpor_after_combat.clear();
        self.torpor_after = false;
        if new_combat {
            self.after_combat_gain.clear();
        }
    }

    /// Side `i` hobbled to `only` (Target Leg): the bank its next maneuver
    /// (or press) comes from, one banked from a card requiring one of
    /// them, in the order they are spent (rules-qa 121.161).
    pub(super) fn spared_bank(
        &self,
        i: usize,
        maneuver: bool,
        only: &'static [&'static str],
    ) -> Option<Bank> {
        let banks: &[Bank] = match (maneuver, self.range, self.press_continue) {
            (true, Range::Long, _) => &[
                Bank::CloseManeuvers,
                Bank::Maneuvers,
                Bank::CombatManeuvers,
                Bank::ManeuverOrPress,
            ],
            (true, Range::Close, _) => &[
                Bank::LongManeuvers,
                Bank::Maneuvers,
                Bank::CombatManeuvers,
                Bank::ManeuverOrPress,
            ],
            (false, _, true) => &[
                Bank::EndPresses,
                Bank::Presses,
                Bank::CombatPresses,
                Bank::ManeuverOrPress,
            ],
            (false, _, false) => &[
                Bank::ContinuePresses,
                Bank::CombatContinuePresses,
                Bank::Presses,
                Bank::CombatPresses,
                Bank::ManeuverOrPress,
            ],
        };
        self.sides[i].spared(banks, only)
    }

    /// "The acting vampire" of this combat for the action `a`: the one
    /// considered acting (side 0: Deep Song's target, Nar-Sheptha's
    /// opponent) in a combat of its acting minion, else that minion
    /// (Coordinate Attacks' Blood Brother's combat; rules-qa 106.11).
    pub fn acting_in(&self, a: &crate::actions::ActionCtx) -> MinionId {
        if self.natural.contains(&a.acting) {
            self.sides[0].minion
        } else {
            a.acting
        }
    }

    /// Side `i` as it stands in the combat: while its Winged Second
    /// chooses its strike, the side held aside (`second_swap`).
    pub fn combatant_side(&self, i: usize) -> &Side {
        match &self.second_swap {
            Some((j, held, _)) if *j == i => held,
            _ => &self.sides[i],
        }
    }

    /// Side `i`'s Winged Second's side for this round's normal pair: the
    /// one choosing now, or the one chosen.
    pub fn second_side(&self, i: usize) -> Option<&Side> {
        match &self.second_swap {
            Some((j, ..)) if *j == i => Some(&self.sides[i]),
            _ => self.sides[i].second_strike.as_deref(),
        }
    }

    /// The side choosing its strike first this pair (Rapid Thought [CEL]
    /// swaps it).
    pub fn first_chooser(&self) -> usize {
        usize::from(self.strike_order_swapped)
    }

    /// Side `i` would choose its strike first, now, none chosen yet and
    /// the order not swapped (Rapid Thought [CEL]).
    pub fn chooses_first(&self, i: usize) -> bool {
        self.step == Step::ChooseStrike(i)
            && i == 0
            && !self.strike_order_swapped
            && !self.sides[i].chosen
            && self.second_swap.is_none()
    }

    /// The combat's range, not the close range a second chooses at.
    pub fn combat_range(&self) -> Range {
        self.second_swap.as_ref().map_or(self.range, |&(.., r)| r)
    }

    pub fn side_of(&self, seat: SeatId) -> Option<usize> {
        self.sides.iter().position(|s| s.seat == seat)
    }

    pub fn side_of_minion(&self, m: MinionId) -> Option<usize> {
        self.sides.iter().position(|s| s.minion == m)
    }

    /// Side `i`'s strikes successfully inflicted more damage than the
    /// opposing ones this round (`Side::inflicted_round`), retainers' and
    /// environmental damage not counted (Pulled Fangs: LSJ 20010812).
    pub fn inflicted_more(&self, i: usize) -> bool {
        self.sides[i].inflicted_round > self.sides[1 - i].inflicted_round
    }

    /// Darkness Within's drains this round: (its card still in play, the
    /// minion opposing its vampire).
    pub(super) fn live_drains(&self, st: &GameState) -> Vec<(CardId, MinionId)> {
        self.drains
            .iter()
            .filter(|&&(card, _)| st.cards[card.index()].present())
            .filter_map(|&(card, v)| {
                self.side_of_minion(v)
                    .map(|k| (card, self.sides[1 - k].minion))
            })
            .collect()
    }

    /// The minion in combat with `m`, if `m` is in this combat.
    pub fn opponent_of(&self, m: MinionId) -> Option<MinionId> {
        self.side_of_minion(m).map(|i| self.sides[1 - i].minion)
    }

    pub fn both_ready(&self, st: &GameState) -> bool {
        self.sides
            .iter()
            .all(|s| st.minions[s.minion.index()].ready())
    }

    /// Does side `1 - i`'s chosen strike attempt to inflict aggravated
    /// damage on side `i`'s minion at the current range (Rötschreck)? A
    /// strike aimed at a retainer or a Winged Second does not.
    pub fn aggravated_strike_on(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> bool {
        let s = &self.sides[1 - i];
        if s.aimed_aside() {
            return false;
        }
        let close = self.range == Range::Close;
        let in_range = match s.strike {
            Some(StrikeKind::Hand { .. } | StrikeKind::Melee { .. }) => close,
            Some(StrikeKind::Damage { ranged, .. }) => ranged || close,
            Some(StrikeKind::RangedStrength { .. }) => true,
            _ => false,
        };
        // Dragon's Breath Rounds loaded on the striking gun.
        let breath = s.strike_source.is_some_and(|w| {
            self.ammo
                .iter()
                .any(|&(g, a)| g == w && matches!(a, cards::Ammo::AggravatedDamage { .. }))
        });
        in_range
            && s.strike
                .and_then(|k| self.strike_told(st, action, 1 - i, k))
                .is_some_and(|h| h.aggravated || breath && h.n > 0)
    }

    /// Side `i`'s strength this round: printed strength (Massimiliano;
    /// Kevin Jackson's, on him and on a Brujah opposing him) added to the
    /// strength of 1 or to a set strength (spec §4.4.1).
    pub(crate) fn strength_now(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        let s = &self.sides[i];
        let ctx = crate::state::PrintedCtx {
            opponent: Some(self.sides[1 - i].minion),
            round: self.round,
            ..Default::default()
        };
        // The acting minion's strength this action (Invigorate).
        let action_bonus = match action {
            Some(a) if a.acting == s.minion => a.strength_bonus as i32,
            _ => 0,
        } + action.map_or(0, |a| a.all_strength as i32);
        // Strength from cards in play on the minion (Saulot's Avenging
        // Fist).
        let bearer = action.map_or(0, |a| {
            st.bearer_mod_in(s.minion, cards::Stat::Strength, a.kind, a.card_hunt)
        });
        // Ecstatic Agony: the damage it took last round.
        let agony = st
            .borne(s.minion)
            .filter(|l| l.modifier == cards::Modifier::HostStrengthPerLastRoundDamage)
            .count() as i32
            * s.damage_last_round as i32;
        (s.strength(st.base_strength(s.minion)) as i32 + action_bonus + s.strength_mods as i32
            - s.strength_minus as i32
            - s.strength_minus_round as i32
            + s.frenzy_strength as i32
            + bearer
            + agony
            + st.strength_against(s.minion, self.sides[1 - i].minion)
            + st.lasting(s.minion).1
            + st.printed_mod(s.minion, cards::Stat::Strength, ctx))
        .max(0) as u8
            + s.strength_round
    }

    /// Side `i`'s strength for the strike of this pair: `strength_now`,
    /// and the initial strike's own bonus (Swoop).
    pub(super) fn strike_strength(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        let initial = if self.pair == 0 {
            self.sides[i].initial_strength_round
        } else {
            0
        };
        self.strength_now(st, action, i) + initial + self.sides[i].pair_strength
    }

    /// What strike `k` by side `i` inflicts on the opposing minion if it
    /// lands, before prevention, as the strike resolution reads it (`None`:
    /// not a damage strike). `strength`: side `i`'s, from `strength_now`.
    pub(super) fn strike_hit(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
    ) -> Option<StrikeHit> {
        self.strike_hit_past(st, action, i, k, strength, false)
    }

    /// What side `i`'s strike `k` inflicts on an opposing minion immune to
    /// it (a weapon's on Mictlantecuhtli, an ally's on Carolina Vález): none
    /// lands, but it is inflicted (rules-qa 116.138), counted by an
    /// "inflicts" (Haymaker, Weighted Walking Stick, Improvised
    /// Flamethrower); 0 on no such immunity. Tye Cooper's is applied after
    /// the strikes, `struck_round` counting it already.
    pub(super) fn immune_hit(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
    ) -> u8 {
        let (s, opp) = (&self.sides[i], self.sides[1 - i].minion);
        let weapon = s
            .strike_source
            .map(|w| st.cards[w.index()].card)
            .filter(|&w| cards::is_weapon(w));
        if !(weapon.is_some() && st.weapon_damage_immune(opp, weapon)
            || st.damage_immune(opp, s.minion)
            || st.immune_to.0.contains(&(*s.strike_copy, opp)))
        {
            return 0;
        }
        self.strike_hit_past(st, action, i, k, strength, true)
            .map_or(0, |h| h.n)
    }

    /// `strike_hit`, `past_immunity`: as if the opposing minion were not
    /// immune to it (`immune_hit`).
    fn strike_hit_past(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
        past_immunity: bool,
    ) -> Option<StrikeHit> {
        let (s, opp) = (&self.sides[i], self.sides[1 - i].minion);
        // "Damage inflicted on a Kiasyd by this weapon is aggravated"
        // (Banshee Ironwail; Dagger's both strikes).
        let against_clan = || {
            let against = st.minions[opp.index()].clan();
            s.strike_source.is_some_and(|w| {
                cards::lookup(st.cards[w.index()].card).is_some_and(|d| {
                    d.abilities.iter().any(|m| {
                        m.effects.iter().any(|e| {
                            matches!(e, Effect::AggravatedAgainstClan(k) if against == Some(*k))
                        })
                    })
                })
            })
        };
        // "Each strike … made by the opposing minion against Nephandus …
        // inflicts 1 less damage": before prevention, unpreventable damage
        // included (LSJ 20100519); Mateusz's at long range, the strike's
        // amount (LSJ 20040518).
        let at_long = if self.range == Range::Long {
            st.printed_mod(
                s.minion,
                cards::Stat::StrikeDamageLessAtLong,
                Default::default(),
            )
            .max(0) as u8
        } else {
            0
        };
        let less = st.damage_reduced(opp, s.minion) + at_long;
        // Immune: none of it, every bonus included (Carolina Vález).
        let immune = !past_immunity
            && (st.damage_immune(opp, s.minion) || st.immune_to.0.contains(&(*s.strike_copy, opp)));
        // "Damage Petra inflicts on Baali is aggravated": her strikes'; True
        // Faith's bearer's on an infernal.
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opp),
            ..Default::default()
        };
        let printed = st.inflicts_aggravated_on(s.minion, opp, true);
        // Harry Reese: +n on every damage-dealing strike, read on the
        // opponent; Janni on a weapon's; none on a strike dealing none (RTR
        // 19960221).
        let plus = strike_plus(st, s, ctx);
        let with = |n: u8| if n > 0 { n + plus } else { n };
        // Bundi: a melee weapon's hand strike takes the melee weapon bonuses
        // too (LSJ 20071020, LSJ 20090114).
        let weapon_hand = s
            .strike_source
            .filter(|&w| st.melee_weapon(w))
            .map_or(0, |w| {
                (st.printed_mod(s.minion, cards::Stat::MeleeDamage, ctx)
                    + st.bearer_always(s.minion, cards::Stat::MeleeDamage))
                .max(0) as u8
                    + st.melee_damage_bonus(s.minion, Some(w))
            });
        // A melee weapon's damage past `base`: the printed and borne melee
        // damage and the cleave, then the layered bonuses and the Sword of
        // the Righteous' on a strike dealing some (Blessing of the Name,
        // Blood Tempering: RTR 19960221).
        let melee_weapon_damage = |base: u8| -> (u8, bool) {
            let pre = (st.printed_mod(s.minion, cards::Stat::MeleeDamage, ctx)
                + st.bearer_always(s.minion, cards::Stat::MeleeDamage))
            .max(0) as u8
                + cleaves(action, s.strike_source);
            let (sword, sword_aggravated) = s
                .weapon_bonus
                .iter()
                .filter(|&&(w, ..)| s.strike_source == Some(w))
                .fold((0, false), |(n, a), &(_, k, g)| (n + k, a || g));
            let layered = if base + pre > 0 {
                st.melee_damage_bonus(s.minion, s.strike_source) + sword
            } else {
                0
            };
            (pre + layered, sword_aggravated)
        };
        let mut hit = match k {
            StrikeKind::Hand { bonus } => StrikeHit {
                n: with(
                    strength
                        + bonus
                        + weapon_hand
                        + s.hand_damage_bonus
                        + s.hand_damage_round
                        + action
                            .filter(|a| a.acting == s.minion)
                            .map_or(0, |a| a.hand_damage),
                )
                .saturating_sub(less),
                aggravated: s.aggravated_hands
                    || s.aggravate_next_hm
                    || printed
                    || st.printed_mod(s.minion, cards::Stat::AggravatedHandStrikes, ctx) > 0
                    || s.aggravated_strike
                    || st.minions[s.minion.index()]
                        .timed
                        .iter()
                        .any(|&(l, ..)| l == cards::Lasting::AggravatedHands)
                    || action.is_some_and(|a| a.aggravated_hands && a.acting == s.minion)
                    || st.bears(s.minion, cards::Modifier::BearerAggravatedHands),
            },
            StrikeKind::Melee { bonus, aggravated } => {
                let clan = against_clan();
                // Living Wood Staff: +X for an imbued.
                let x = s.strike_source.map_or(0, |w| {
                    let c = &st.cards[w.index()];
                    let marked = cards::lookup(c.card).is_some_and(|d| {
                        d.abilities
                            .iter()
                            .any(|m| m.effects.contains(&Effect::ImbuedStrikesPlusX))
                    });
                    if marked && st.minions[s.minion.index()].is_imbued() {
                        c.fixed_x
                    } else {
                        0
                    }
                }) + s
                    .strike_source
                    .filter(|&w| source_rider(st, Some(w), Effect::StrikePlusSourceCounters))
                    .map_or(0, |w| st.cards[w.index()].counters);
                let (more, sword_aggravated) = melee_weapon_damage(strength + bonus + x);
                StrikeHit {
                    n: with(strength + bonus + x + more).saturating_sub(less),
                    aggravated: aggravated
                        || printed
                        || clan
                        || sword_aggravated
                        || s.aggravate_next_hm
                        || s.aggravated_melee_combat,
                }
            }
            StrikeKind::RangedStrength { bonus } => {
                let more = ranged_bonus(st, self, i, true, cards::Stat::RangedStrikeDamage);
                let n = ((strength + bonus) as i32 + more).max(0) as u8;
                // A melee weapon's ranged strike takes its melee bonuses
                // (Kerrie, Dagger; LSJ 20051220).
                let (melee, sword_aggravated) =
                    if s.strike_source.is_some_and(|w| st.melee_weapon(w)) {
                        melee_weapon_damage(n)
                    } else {
                        (0, false)
                    };
                StrikeHit {
                    n: with(n + melee).saturating_sub(less),
                    aggravated: (printed
                        || s.aggravated_strike
                        || against_clan()
                        || sword_aggravated)
                        && !s.never_aggravated,
                }
            }
            StrikeKind::Damage {
                n,
                ranged,
                aggravated,
            } => {
                // "+1 damage with ranged strikes (even at close range)"
                // (Noluthando): part of the strike's damage.
                let more = ranged_bonus(st, self, i, ranged, cards::Stat::RangedStrikeDamage);
                let n = (n as i32 + more).max(0) as u8;
                // A printed "melee weapon"'s fixed damage takes the melee
                // weapon bonuses (Gas-Powered Chainsaw).
                let melee_source = !ranged && s.strike_source.is_some_and(|w| st.melee_weapon(w));
                let (melee, sword_aggravated) = if melee_source {
                    melee_weapon_damage(n)
                } else {
                    (0, false)
                };
                // Blood Agony: a melee weapon strike's.
                let sword_aggravated = sword_aggravated
                    || melee_source && (s.aggravate_next_hm || s.aggravated_melee_combat);
                let n = with(n + melee);
                let gun = s
                    .strike_source
                    .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
                let by_range = s.strike_source.and_then(|w| {
                    self.ammo.iter().find_map(|&(g, a)| match a {
                        cards::Ammo::DamageByRange { close, long } if g == w => Some((close, long)),
                        _ => None,
                    })
                });
                let n = match (by_range, self.range) {
                    (Some((close, _)), Range::Close) => n.saturating_add_signed(close),
                    (Some((_, long)), _) => n.saturating_add_signed(long),
                    _ => n,
                };
                // Joaquin Murietta: his guns at long range.
                let n = if gun && self.range != Range::Close {
                    let more = st.printed_mod(
                        s.minion,
                        cards::Stat::GunDamageAtLong,
                        crate::state::PrintedCtx::default(),
                    );
                    (n as i32 + more).max(0) as u8
                } else {
                    n
                };
                // The reductions off the whole strike, its ammo and gun
                // bonuses in (LSJ 20100519, LSJ 20040518).
                StrikeHit {
                    n: n.saturating_sub(less),
                    aggravated: (aggravated || printed || sword_aggravated) && !s.never_aggravated,
                }
            }
            // Eye of Unforgiving Heaven: an opposing ally only if a demon.
            StrikeKind::Area { n, .. } => {
                if st.minions[opp.index()].is_ally()
                    && !st.ally_of(opp, &[crate::library::Label::Demon])
                {
                    return Some(StrikeHit {
                        n: 0,
                        aggravated: true,
                    });
                }
                let mut n = self.area_damage(st, i, n).saturating_sub(less);
                if let Some(cap) = st.damage_cap(opp) {
                    n = n.min(cap);
                }
                if immune {
                    n = 0;
                }
                return Some(StrikeHit {
                    n,
                    aggravated: !s.never_aggravated,
                });
            }
            // Fractured Armament [POT]: its damage a damaging strike's
            // (LSJ 19970225).
            StrikeKind::BurnEquipment { damage } if damage > 0 => {
                let damage = StrikeKind::Damage {
                    n: damage,
                    ranged: false,
                    aggravated: false,
                };
                return self.strike_hit_past(st, action, i, damage, strength, past_immunity);
            }
            // Scourge of Alecto: read as it resolves; the excess over the
            // cap ignored, Dam the Heart's River's +n on the recipient
            // counted in (rules-qa 113.135).
            StrikeKind::CapacityGap { minus, cap } => {
                let seat = st.minions[s.minion.index()].owner;
                let mine = st.capacity_by(s.minion, seat).unwrap_or(0);
                let theirs = st.capacity_or_cost_by(opp, seat).unwrap_or(0);
                let damage = StrikeKind::Damage {
                    n: mine.saturating_sub(theirs).saturating_sub(minus),
                    ranged: true,
                    aggravated: false,
                };
                let mut hit =
                    self.strike_hit_past(st, action, i, damage, strength, past_immunity)?;
                let taken = self.sides[1 - i].more_damage_taken;
                hit.n = hit.n.min(cap.saturating_sub(taken).max(1));
                return Some(hit);
            }
            // Machine Blitz, Up Yours!: the named weapon's definition, read
            // gone or not, never aggravated (LSJ 20010806-1).
            StrikeKind::ChosenWeaponDamage { .. } | StrikeKind::ChosenWeaponPoolCost => {
                let card = s.strike_weapon.map(|w| st.cards[w.index()].card);
                let n = match k {
                    StrikeKind::ChosenWeaponDamage { plus } => {
                        card.and_then(cards::regular_strike_damage)
                            .map_or(0, |(n, _)| n)
                            + plus
                    }
                    _ => card.map_or(0, |c| match crate::library::LIBRARY[c as usize].pool_cost {
                        crate::library::Cost::Fixed(n) => n,
                        _ => 0,
                    }),
                };
                let damage = StrikeKind::Damage {
                    n,
                    ranged: k.ranged(),
                    aggravated: false,
                };
                return self.strike_hit_past(st, action, i, damage, strength, past_immunity);
            }
            _ => return None,
        };
        // Coagulate Blood: an opposing ally as it resolves, on a strike
        // dealing some (TOM 19960225).
        if hit.n > 0 && st.minions[opp.index()].is_ally() {
            hit.n += s.plus_vs_ally;
        }
        // Increased Strength: its strikes requiring the Discipline.
        let tags = self.strike_tags(st, i);
        hit.n += s
            .discipline_strike_bonus
            .iter()
            .filter(|(d, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)))
            .map(|&(_, n)| n)
            .sum::<u8>();
        // Baal's Bloody Talons, Strike at the True Flesh: this weapon's
        // strikes this round, none added to a strike dealing none (RTR
        // 19960221).
        if let Some(w) = s.strike_source {
            for &(x, n, aggravated, _) in &s.weapon_round {
                if x == w {
                    if hit.n > 0 {
                        hit.n += n;
                    }
                    hit.aggravated |= aggravated;
                }
            }
        }
        // Remnant of the Endless Storm: the excess ignored.
        if let Some(cap) = st.damage_cap(self.sides[1 - i].minion) {
            hit.n = hit.n.min(cap);
        }
        // Quick Jab: "if more than 1 damage is inflicted with this strike,
        // ignore the excess" (LSJ 20071117).
        if let Some(cap) = s.strike_cap {
            hit.n = hit.n.min(cap);
        }
        // Autonomic Mastery [DOM]: reduced to zero, every bonus included.
        if s.strike_zero || immune {
            hit.n = 0;
        }
        Some(hit)
    }

    /// Side `i`'s area strike of `n` as its own bonuses raise it, the same
    /// on each of its recipients (Eye of Unforgiving Heaven, rules-qa
    /// 113.87); the opposing minion's own reductions are `strike_hit`'s.
    pub(super) fn area_damage(&self, st: &GameState, i: usize, n: u8) -> u8 {
        let s = &self.sides[i];
        let ctx = crate::state::PrintedCtx {
            opponent: Some(self.sides[1 - i].minion),
            ..Default::default()
        };
        // Harry Reese, Janni: none on a strike dealing none (RTR 19960221).
        let plus = strike_plus(st, s, ctx) as i32;
        let more = ranged_bonus(st, self, i, true, cards::Stat::RangedStrikeDamage);
        let tags = self.strike_tags(st, i);
        let disc: u8 = s
            .discipline_strike_bonus
            .iter()
            .filter(|(d, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)))
            .map(|&(_, n)| n)
            .sum();
        let n = (n as i32 + more).max(0);
        let n = if n > 0 { n + plus } else { 0 };
        (n as u8).saturating_add(disc)
    }

    /// The Disciplines side `i`'s strike required: its in-play source's, as
    /// that card was played (Heroic Might, LSJ 20081120-2), else the strike
    /// card's mode played (rules-qa 38.4).
    pub(crate) fn strike_tags(&self, st: &GameState, i: usize) -> &'static [&'static str] {
        let s = &self.sides[i];
        if let Some(w) = s.strike_source {
            let c = &st.cards[w.index()];
            return LIBRARY[c.card as usize]
                .modes
                .get(cards::library_mode(c.card, c.mode as usize))
                .map_or(&[], |m| m.tags);
        }
        match s.strike_play {
            Some((card, mode))
                if cards::lookup(card).is_some_and(|d| {
                    d.modes
                        .get(mode as usize)
                        .is_some_and(|m| m.effects.iter().any(|e| matches!(e, Effect::Strike(_))))
                }) =>
            {
                LIBRARY[card as usize]
                    .modes
                    .get(cards::library_mode(card, mode as usize))
                    .map_or(&[], |m| m.tags)
            }
            _ => &[],
        }
    }

    /// `strike_hit` as a player is told it: the side's strength now, a
    /// weapon strike made harmless (Blood Rage) or on a minion immune to
    /// weapons (Mictlantecuhtli) at no damage, and Dawn Operation's
    /// aggravated damage on vampires (`aggravate_vampires` applies it after
    /// the strikes; Psychic Assault's stays normal).
    pub fn strike_told(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
    ) -> Option<StrikeHit> {
        let strength = self.strike_strength(st, action, i);
        let mut h = self.strike_hit(st, action, i, k, strength)?;
        let s = &self.sides[i];
        if (s.weapons_harmless
            || s.strike_harmless
            || st.weapon_damage_immune(
                self.sides[1 - i].minion,
                s.strike_source.map(|w| st.cards[w.index()].card),
            )
            || self.sides[1 - i].weapon_proof)
            && s.strike_source
                .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card))
        {
            h.n = 0;
        }
        let damage_strike = matches!(k, StrikeKind::Damage { .. });
        if self.all_aggravated
            && st.minions[self.sides[1 - i].minion.index()].is_vampire()
            && !(damage_strike && self.sides[i].never_aggravated)
        {
            h.aggravated = true;
        }
        Some(h)
    }

    /// The end-of-round window, combat about to end (spec §4.9.1).
    pub fn would_end(&self) -> bool {
        self.step == Step::EndOfRound && !self.press_continue && !self.continued
    }

    pub(super) fn order(&self) -> Vec<SeatId> {
        poll(&self.sides, &self.ring)
    }

    pub(super) fn fresh_window(&mut self, step: Step) {
        let lost = self.sides.iter().any(|s| s.just_lost == 2);
        // Primal Instincts: a chosen side's strike as the other side's
        // choice or the resolution opens (`post`); each side's as its own
        // opens (`pre`), a maneuver's commitment kept (LSJ 20000914).
        for j in 0..2 {
            let after = step == Step::ChooseStrike(1 - j) || step == Step::BeforeResolution;
            if after
                && self.sides[j].chosen
                && self.strike_undo[j]
                    .as_ref()
                    .is_some_and(|u| u.post.is_none())
            {
                let snap = StrikeSnap::of(self, j);
                if let Some(u) = self.strike_undo[j].as_mut() {
                    u.post = Some(snap);
                }
            }
        }
        if let Step::ChooseStrike(i) = step {
            if !self.sides[i].chosen && self.second_swap.is_none() {
                self.strike_undo[i] = Some(Box::new(StrikeUndo {
                    pre: StrikeSnap::of(self, i),
                    post: None,
                }));
            }
        }
        self.step = step;
        self.window = OrderedWindow::new(self.order());
        for s in &mut self.sides {
            s.just_lost = s.just_lost.saturating_sub(1);
        }
        self.marking = lost && !self.windows().contains(&Window::CombatUntimed);
    }

    /// Play windows open at the current step: untimed cards before the
    /// resolution they affect (rules-qa 2.2); additional strikes after each
    /// pair, both combatants ready (rules-qa 47.2, 48.2).
    pub(crate) fn windows(&self) -> Vec<Window> {
        match self.step {
            Step::BeforeRange => vec![Window::CombatBeforeRange, Window::CombatUntimed],
            Step::DetermineRange => vec![Window::CombatDetermineRange, Window::CombatUntimed],
            Step::BeforeStrikes => vec![Window::CombatBeforeStrikes, Window::CombatUntimed],
            Step::ChooseStrike(_) => vec![Window::CombatStrikeDeclaration],
            Step::BetweenStrikes => vec![Window::CombatStrikeAnnounced],
            Step::BeforeResolution => vec![Window::CombatUntimed, Window::CombatBeforeResolution],
            Step::Prevent(_)
            | Step::Allocate { .. }
            | Step::AllocateSource { .. }
            | Step::OthersPrevent => {
                vec![Window::CombatDamagePrevention]
            }
            Step::GoingToTorpor(_) => vec![Window::CombatGoingToTorpor],
            Step::DamageLanding(_) => vec![Window::CombatDamageLanding],
            Step::AdditionalStrikes => vec![Window::CombatAdditionalStrike, Window::CombatUntimed],
            Step::Press => vec![Window::CombatPress],
            Step::EndOfRound => {
                let mut w = vec![Window::CombatEndOfRound];
                if self.would_end() {
                    w.push(Window::CombatWouldEnd);
                }
                w
            }
        }
    }

    pub(super) fn label(&self) -> WindowLabel {
        match self.step {
            Step::BeforeRange => WindowLabel::CombatBeforeRange,
            Step::DetermineRange => WindowLabel::CombatDetermineRange,
            Step::BeforeStrikes => WindowLabel::CombatBeforeStrikes,
            Step::ChooseStrike(_) => WindowLabel::CombatStrike,
            Step::BetweenStrikes | Step::BeforeResolution => WindowLabel::CombatBeforeResolution,
            Step::Prevent(_)
            | Step::OthersPrevent
            | Step::GoingToTorpor(_)
            | Step::DamageLanding(_) => WindowLabel::CombatPrevention,
            Step::Allocate { .. } | Step::AllocateSource { .. } => {
                WindowLabel::CombatPreventionAllocation
            }
            Step::AdditionalStrikes => WindowLabel::CombatAdditionalStrikes,
            Step::Press => WindowLabel::CombatPress,
            Step::EndOfRound => WindowLabel::CombatEndOfRound,
        }
    }

    /// Damage is pending on a retainer of side `i`'s minion.
    pub(crate) fn retainer_damage_on(&self, st: &GameState, i: usize) -> bool {
        self.retainer_pending
            .iter()
            .any(|&(r, n)| n > 0 && st.cards[r.index()].host == Some(self.sides[i].minion))
    }

    /// A maneuver now: none to close range under a frenzy (Terror Frenzy
    /// [ani]), Olid Loa, against Ysador the Foul or an imbued or True Faith
    /// bearer of The Crusader Sword, read live.
    pub(crate) fn may_maneuver(&self, st: &GameState, side: usize) -> bool {
        let s = &self.sides[side];
        let opponent = self.sides[1 - side].minion;
        let sworded = st.minions[s.minion.index()].is_vampire()
            && st.borne(opponent).any(|l| match l.modifier {
                cards::Modifier::OpposingVampiresNoCloseManeuver { or_holding } => {
                    st.minions[opponent.index()].is_imbued() || st.holds_a(opponent, or_holding)
                }
                _ => false,
            });
        // Sword of Troile's bearer, Pedro Cortez, read live: every
        // maneuver source, a card's too.
        let held_close = st.bears(s.minion, cards::Modifier::BearerNoManeuverToLong)
            || st.printed_mod(
                s.minion,
                cards::Stat::NoManeuverToLong,
                crate::state::PrintedCtx::default(),
            ) > 0;
        // Ysador the Foul: its requirements read on the maneuvering minion.
        let kept_long = st.printed_mod(
            opponent,
            cards::Stat::OpponentsNoManeuverToClose,
            crate::state::PrintedCtx {
                opponent: Some(s.minion),
                ..Default::default()
            },
        ) > 0;
        !((s.no_close_maneuver || s.restrained || sworded || kept_long)
            && self.range == Range::Long)
            && !((s.no_long_maneuver || held_close) && self.range == Range::Close)
            && !s.no_maneuver
            && !st.bears(s.minion, cards::Modifier::BearerNoManeuver)
            && s.imprisoned == 0
            && s.no_maneuver_round != Some(self.round)
            && !self.frozen(side)
    }

    /// Side `side` can use no maneuver nor strike this round (Ossian).
    pub(crate) fn frozen(&self, side: usize) -> bool {
        self.sides[side].frozen_round == Some(self.round)
    }

    /// Side `side` cannot strike this round: neither combatant (One With the
    /// Land [PRO]), this side (The Status Perfectus), or not against its
    /// opponent (True Faith).
    pub(crate) fn strikes_barred(&self, st: &GameState, side: usize) -> bool {
        self.no_strikes_round == Some(self.round)
            || self.sides[side].no_strike_round == Some(self.round)
            || (self.pair == 0 && self.sides[side].no_initial_strike_round == Some(self.round))
            || st.cannot_strike_against(self.sides[side].minion, self.sides[1 - side].minion)
    }

    /// The side's minion cannot press at all (Condemnation: Languid), or a
    /// press now would end the combat and it cannot press to end it (Don
    /// Michael Antonio Giovanni), or continue it and it cannot press to
    /// continue (Mukhtar Bey; others' presses for him still count, LSJ
    /// 20040521).
    pub(crate) fn end_press_barred(&self, st: &GameState, side: usize) -> bool {
        // Condemnation: Languid [DAI]: no press at all.
        if st.bears(self.sides[side].minion, cards::Modifier::HostCannotPress) {
            return true;
        }
        let stat = if self.press_continue {
            cards::Stat::NoPressToEnd
        } else {
            cards::Stat::NoPressToContinue
        };
        // Or its opponent's text bars it (Sayshila).
        st.printed_mod(
            self.sides[side].minion,
            stat,
            crate::state::PrintedCtx {
                opponent: Some(self.sides[1 - side].minion),
                ..Default::default()
            },
        ) > 0
    }

    /// Whether the next round's range is still to set: no earlier setter,
    /// and no range for every round (Storm Sewers, Neutral Guard [obe])
    /// overriding it at the new round (PIB 20120214).
    pub(crate) fn next_range_open(&self) -> bool {
        self.next_round_range.is_none()
            && self.each_round_range.is_none()
            && self.default_range.is_none()
    }

    /// The side's first-round mandatory presses left, none past round 1
    /// (Talbot's Chainsaw).
    pub(crate) fn first_round_press(&self, side: usize) -> u8 {
        if self.round == 1 {
            self.sides[side].first_round_press
        } else {
            0
        }
    }

    /// A press now: none to continue under a frenzy (Terror Frenzy [ani]),
    /// Blight [NEC] (no frenzy: Tranquility Shield leaves it) or Olid Loa.
    pub(crate) fn may_press(&self, side: usize) -> bool {
        !((self.sides[side].no_continue_press
            || self.sides[side].no_additional_strikes
            || self.sides[side].restrained
            || self.sides[side].imprisoned > 0)
            && !self.press_continue)
            && !((self.sides[side].no_end_press || self.sides[side].no_end_press_round)
                && self.press_continue)
            && !self.sides[side].no_press_round
    }

    /// Only hand strikes for side `i` now: a grapple's (Immortal Grapple)
    /// or this additional strike's (Fractura).
    pub(crate) fn hand_only(&self, i: usize) -> bool {
        self.only_hand_strikes || self.pair > 0 && self.sides[i].hand_only_pair
    }

    /// Cards named as `card` have no effect on side `i`'s minion now
    /// (Penitent Resilience: Flash Grenade).
    pub(crate) fn immune_to(&self, i: usize, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.sides[i]
            .immune_to
            .iter()
            .any(|&(n, r)| n == name && r.is_none_or(|r| r == self.round))
    }

    /// Can `mode` be played by `side` at this step (no two maneuvers or
    /// presses in a row, one limited additional strike, hand strikes under
    /// a grapple, one strike commitment a round: rulebook "Determine
    /// Range")?
    pub(crate) fn allows(&self, st: &GameState, mode: &cards::ModeDef, side: usize) -> bool {
        self.allows_from(st, mode, side, None)
    }

    /// `allows`, for an ability of card `from`: the strike already committed
    /// to that card commits again (Deer Rifle's second maneuver).
    pub(crate) fn allows_from(
        &self,
        st: &GameState,
        mode: &cards::ModeDef,
        side: usize,
        from: Option<CardId>,
    ) -> bool {
        // "Minions in combat with the employer cannot strike: combat ends"
        // (Dog Pack; Faruq Abd al-Qadir for minions with his Methuselah's
        // corruption counters).
        let no_ends = st.combat_ends_barred(self.sides[side].minion, self.sides[1 - side].minion)
            || self.sides[side].no_combat_ends_round == Some(self.round)
            || self.sides[side].no_combat_ends_combat;
        // Ghoul Retainer: a weapon its retainer uses this round, not its
        // bearer's (LSJ 20080210).
        if from.is_some_and(|w| {
            self.retainer_uses
                .iter()
                .any(|&(_, x, r, _)| x == w && r == self.round)
        }) && mode.effects.iter().any(|e| {
            matches!(
                e,
                Effect::Strike(_) | Effect::CommitStrike | Effect::CommitStrikeOf(_)
            )
        }) {
            return false;
        }
        let frozen = self.frozen(side);
        let only_evade =
            st.strikes_only_dodge_or_ends(self.sides[side].minion, self.sides[1 - side].minion);
        let no_ranged = || {
            st.hosts(
                self.sides[side].minion,
                cards::Modifier::HostNoRangedStrikes,
            )
        };
        mode.effects.iter().all(|e| match e {
            // Shadowed Eyes: no strike usable at long range, nor a gun's
            // maneuver committing to its strike (LSJ 20001126).
            Effect::Strike(k) | Effect::CommittedStrike(k) if k.ranged() && no_ranged() => false,
            Effect::CommitStrike | Effect::CommitStrikeOf(_)
                if no_ranged()
                    && from.is_some_and(|c| {
                        cards::lookup(st.cards[c.index()].card).is_some_and(|d| {
                            d.abilities
                                .iter()
                                .flat_map(|a| a.effects)
                                .any(|e| matches!(e, Effect::Strike(k) if k.ranged()))
                        })
                    }) =>
            {
                false
            }
            Effect::Strike(_)
            | Effect::Maneuver
            | Effect::CommitStrike
            | Effect::CommitStrikeOf(_)
            | Effect::CommittedStrike(_)
            | Effect::WeaponStrikePlus(_)
            | Effect::CommittedWeaponStrikePlus(_)
                if frozen =>
            {
                false
            }
            Effect::Strike(StrikeKind::CombatEnds { .. }) if no_ends => false,
            // Tanginé against a Salubri: a dodge or a combat ends only.
            Effect::Strike(k) | Effect::CommittedStrike(k)
                if only_evade
                    && !matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. }) =>
            {
                false
            }
            Effect::CommitStrike
            | Effect::CommitStrikeOf(_)
            | Effect::WeaponStrikePlus(_)
            | Effect::CommittedWeaponStrikePlus(_)
                if only_evade =>
            {
                false
            }
            Effect::Strike(StrikeKind::Dodge)
                if self.sides[side].no_dodge_round == Some(self.round) =>
            {
                false
            }
            // Gabi: no dodge against her the first round.
            Effect::Strike(StrikeKind::Dodge)
                if self.round == 1
                    && st.printed_mod(
                        self.sides[1 - side].minion,
                        cards::Stat::OpposingNoDodgeFirstRound,
                        crate::state::PrintedCtx::default(),
                    ) > 0 =>
            {
                false
            }
            // "Cannot maneuver to close range" (Terror Frenzy [ani]).
            Effect::Maneuver if self.step == Step::DetermineRange => {
                self.last_maneuver != Some(side) && self.may_maneuver(st, side)
            }
            // Nor the maneuver of a strike that cannot be used (LSJ
            // 20001126).
            Effect::CommitStrike | Effect::CommitStrikeOf(_) => {
                let committed = self.sides[side].committed;
                (committed.is_none() || committed == from && from.is_some())
                    && !self.strikes_barred(st, side)
            }
            Effect::SetRange(_) => !self.range_set,
            // A strike card played at the maneuver: a maneuver in turn, one
            // commitment a round, a strike that can be used (LSJ 20021028).
            Effect::CommittedStrike(k) if self.step == Step::DetermineRange => {
                self.last_maneuver != Some(side)
                    && self.may_maneuver(st, side)
                    && self.sides[side].committed.is_none()
                    && self.sides[side].committed_card.is_none()
                    && !self.strikes_barred(st, side)
                    && (!self.hand_only(side) || matches!(k, StrikeKind::Hand { .. }))
            }
            // The weapon's strike is not a hand strike (rules-qa 55.8).
            Effect::CommittedWeaponStrikePlus(_) if self.step == Step::DetermineRange => {
                self.last_maneuver != Some(side)
                    && self.may_maneuver(st, side)
                    && self.sides[side].committed.is_none()
                    && self.sides[side].committed_card.is_none()
                    && !self.strikes_barred(st, side)
                    && !self.hand_only(side)
            }
            // A weapon's own hand strike stays one (Bundi under Immortal
            // Grapple; LSJ 20090114): its target filter runs that strike's
            // gate.
            Effect::WeaponStrikePlus(_) if mode.target.is_some() => true,
            Effect::WeaponStrikePlus(_) | Effect::CommittedWeaponStrikePlus(_) => {
                !self.hand_only(side)
            }
            Effect::Press if self.step == Step::Press => {
                self.last_press != Some(side)
                    && self.may_press(side)
                    && !self.end_press_barred(st, side)
            }
            // One additional-strike card at a time: a combatant with an
            // additional strike still to make gains no other before that
            // pair resolves (rules-qa 48.2: Quickness after Pursuit's pair).
            Effect::AdditionalStrikes { limited: true, .. }
            | Effect::AdditionalStrikeWithStrength { limited: true, .. }
            | Effect::AdditionalStrikeWithUsedWeapon
            | Effect::AdditionalStrikesX { limited: true }
            | Effect::AdditionalStrikeOnly { limited: true, .. }
            | Effect::AdditionalHandStrikesEachRoundX => {
                !self.sides[side].limited_used
                    && self.sides[side].additional == 0
                    && !self.sides[side].no_additional(st)
            }
            Effect::AdditionalStrikes { .. }
            | Effect::AdditionalStrikesX { .. }
            | Effect::AdditionalStrikeOnly { .. } => {
                self.sides[side].additional == 0 && !self.sides[side].no_additional(st)
            }
            Effect::Strike(k) if self.hand_only(side) => matches!(k, StrikeKind::Hand { .. }),
            // Both a hand strike and a dodge: neither "only hand strikes"
            // nor a dodge barred (LSJ 20010919).
            Effect::StrikeAlsoDodges => {
                !self.hand_only(side)
                    && self.sides[side].no_dodge_round != Some(self.round)
                    && !(self.round == 1
                        && st.printed_mod(
                            self.sides[1 - side].minion,
                            cards::Stat::OpposingNoDodgeFirstRound,
                            crate::state::PrintedCtx::default(),
                        ) > 0)
            }
            // One strike commitment a round (rulebook "Determine Range").
            Effect::CommitInitialStrike(_) => {
                self.sides[side].committed.is_none() && self.sides[side].committed_card.is_none()
            }
            _ => true,
        })
    }
}

/// Outcome of damage resolution on one minion (rulebook "Damage
/// Resolution").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub blood_burned: u8,
    pub wounded: bool,
    pub burned: bool,
}

/// Side `i`'s vampire, by the damage pending on it as it stands, would go
/// to torpor, not be burned (Decapitate [POT]: "going into torpor"); the
/// victim of Liquefy [VIC]'s landed diablerie is being diablerized, not
/// going to torpor (rules-qa 113.155).
pub(crate) fn going_to_torpor(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    let m = &st.minions[s.minion.index()];
    // Averted by the first card played (RTR 20010711).
    if m.is_ally()
        || m.in_torpor
        || s.persisting
        || s.burn_instead_of_torpor
        || s.diablerized_instead_of_torpor
        || s.taken_instead.is_some()
        || c.diablerie.is_some_and(|(_, v)| v == s.minion)
    {
        return false;
    }
    let mut d = s.pending;
    d.normal += s.unpreventable;
    d.aggravated += s.unpreventable_aggravated;
    let d = s.landing(st, d);
    let r = resolve_damage_healing(m.blood, d, false, st.heal_per_blood(s.minion));
    // Ashes to Ashes [for]: a burn becomes torpor.
    (r.wounded || s.sent_to_torpor || basilisk_sends(c, i))
        && (!r.burned || s.torpor_instead_of_burn)
}

/// Basilisk's Touch [myt]: the opposing hand strike's damage pending on side
/// `i` this round sends it down as it lands, so its going-to-torpor step
/// opens (owner, rules-qa 124.26).
fn basilisk_sends(c: &CombatCtx, i: usize) -> bool {
    let (s, o) = (&c.sides[i], &c.sides[1 - i]);
    o.hand_struck
        && o.hand_hit_down.is_some_and(|(r, _)| r == c.round)
        && s.strike_damage.total().min(s.pending.total())
            + s.unpreventable
            + s.unpreventable_aggravated
            > 0
}

/// Side `i`'s minion, by the damage pending on it, is being burned or going
/// to torpor (Decapitate [POT]: "not usable by a vampire being burned or
/// going into torpor"); the victim of Liquefy [VIC]'s landed diablerie is
/// being burned (rules-qa 113.155).
pub(crate) fn going_down(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    if c.diablerie.is_some_and(|(_, v)| v == s.minion) {
        return true;
    }
    let m = &st.minions[s.minion.index()];
    let mut d = s.pending;
    d.normal += s.unpreventable;
    d.aggravated += s.unpreventable_aggravated;
    let d = s.landing(st, d);
    let r = if m.is_ally() {
        resolve_life_damage(m.blood, d)
    } else {
        resolve_damage_healing(m.blood, d, m.in_torpor, st.heal_per_blood(s.minion))
    };
    r.wounded || r.burned || s.sent_to_torpor || s.burned_by_strike || basilisk_sends(c, i)
}

/// Side `i`'s vampire has an aggravated point pending that would destroy
/// it: one on a vampire already wounded (in torpor, or normal damage its
/// blood cannot mend), else a second (rulebook "Aggravated damage";
/// Brother's Blood).
pub(crate) fn destruction_pending(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    let m = &st.minions[s.minion.index()];
    let mut d = s.pending;
    d.normal += s.unpreventable;
    d.aggravated += s.unpreventable_aggravated;
    let Damage {
        normal, aggravated, ..
    } = s.landing(st, d);
    let mended = u16::from(m.blood) * u16::from(st.heal_per_blood(s.minion));
    let wounded = m.in_torpor || u16::from(normal) > mended;
    aggravated >= if wounded { 1 } else { 2 }
}

/// `resolve_damage_healing` at 1 point a blood.
#[cfg(test)]
pub(crate) fn resolve_damage(blood: u8, d: Damage, in_torpor: bool) -> Resolved {
    resolve_damage_costly(blood, d, in_torpor, 0, 1, 1)
}

/// Normal damage first: 1 blood mends `heal` points (1 but for Regenerative
/// Blood), unmended points wound. Then aggravated: no mending, the first
/// point wounds; each further point on a wounded vampire burns 1 blood or
/// the vampire (rulebook examples Nassir, Tamoszius, Ryan). A vampire in
/// torpor is already wounded (rulebook "Wounded"): `in_torpor` makes every
/// aggravated point burn, and `Resolved::wounded` reports only a vampire
/// newly wounded.
pub(crate) fn resolve_damage_healing(blood: u8, d: Damage, in_torpor: bool, heal: u8) -> Resolved {
    resolve_damage_costly(blood, d, in_torpor, 0, 1, heal)
}

/// As `resolve_damage_healing`, `costly` of the normal points mended for `cost`
/// blood each (Sword of Nuln): short, the blood left is paid, the point
/// unmended (LSJ 20090901); the others `heal` points a blood.
pub(crate) fn resolve_damage_costly(
    blood: u8,
    d: Damage,
    in_torpor: bool,
    costly: u8,
    cost: u8,
    heal: u8,
) -> Resolved {
    let mut blood = blood;
    let mut burned_blood = 0;
    let costly = costly.min(d.normal);
    let plain = d.normal - costly;
    let heal = heal.max(1);
    let mend = blood.min(plain.div_ceil(heal));
    blood -= mend;
    burned_blood += mend;
    let mut short = (mend as u16 * heal as u16) < plain as u16;
    for _ in 0..costly {
        let paid = blood.min(cost);
        blood -= paid;
        burned_blood += paid;
        short |= paid < cost;
    }
    let mut wounded = in_torpor || short;
    let mut burned = false;
    for _ in 0..d.aggravated {
        if !wounded {
            wounded = true;
        } else if blood > 0 {
            blood -= 1;
            burned_blood += 1;
        } else {
            burned = true;
            break;
        }
    }
    Resolved {
        blood_burned: burned_blood,
        wounded: wounded && !in_torpor,
        burned,
    }
}

/// An ally (or retainer) treats aggravated damage as normal: 1 life burned
/// per point, burned with its last life (rulebook "Damage Resolution",
/// advanced rules box) — never wounded, allies have no torpor (advanced
/// rules 5.3.3). Life stolen to 0 burns it too.
pub(crate) fn resolve_life_damage(life: u8, d: Damage) -> Resolved {
    let lost = life.min(d.total());
    Resolved {
        blood_burned: lost,
        wounded: false,
        burned: life == lost,
    }
}

/// A combatant's side as it enters combat: what it brings in (the printed
/// and borne bonuses for each combat, its action's; the first round's only
/// when `first_round`).
pub(super) fn init_side(
    st: &crate::state::GameState,
    action: Option<&crate::actions::ActionCtx>,
    s: &mut Side,
    opponent: MinionId,
    first_round: bool,
) {
    // Persisting through the combat just ended: its torpor due now,
    // the protection gone (LSJ 20030214).
    s.sent_to_torpor = st.minions[s.minion.index()].torpor_after_combat;
    s.mandatory_press = st
        .printed_mod(
            s.minion,
            crate::cards::Stat::MandatoryContinuePress,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    // "Brujah get 1 optional maneuver each combat" (Brujah Debate).
    s.combat_maneuvers += st.clan_combat_maneuvers(s.minion);
    // "1 optional press each combat" (Serhat Gunde; Dread Mastiff
    // [ANI] on its employer).
    s.combat_presses += st.combat_presses_of(s.minion, opponent);
    s.combat_continue_presses += st.continue_presses_vs(opponent);
    s.environmental_close += st
        .printed_mod(
            s.minion,
            crate::cards::Stat::EnvironmentalClose,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    // Divine Image: each combat of its action.
    s.combat_prevents += action.map_or(0, |a| {
        a.combat_prevents
            .iter()
            .filter(|&&(m, _)| m == s.minion)
            .map(|&(_, n)| n)
            .sum()
    });
    // Barred from combat ends for the action (Mind of the Wilds).
    s.no_combat_ends_combat = action.is_some_and(|a| a.no_combat_ends.contains(&s.minion));
    if !first_round {
        return;
    }
    s.first_round_press = st.first_round_presses_of(s.minion);
    // Highway Haven: RV: 1 optional press to end combat, the first
    // round.
    s.end_presses += st
        .borne(s.minion)
        .filter(|l| l.modifier == crate::cards::Modifier::BearerFirstRoundEndPress)
        .count() as u8;
    s.presses += st
        .printed_mod(
            s.minion,
            crate::cards::Stat::FirstRoundPress,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    (s.round_maneuver, s.round_maneuver_or_press) = first_round_vs(st, s.minion, opponent);
}

/// Leo Washington's and Hanna Redmonds' older opponent: `m`'s first-round
/// maneuver and maneuver-or-press against `opponent`, banked for the first
/// round.
pub(super) fn first_round_vs(
    st: &crate::state::GameState,
    m: MinionId,
    opponent: MinionId,
) -> (u8, u8) {
    let vs = |stat| {
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opponent),
            ..Default::default()
        };
        st.printed_mod(m, stat, ctx).max(0) as u8
    };
    (
        vs(crate::cards::Stat::FirstRoundManeuver),
        vs(crate::cards::Stat::FirstRoundManeuverOrPress),
    )
}

impl CombatCtx {
    /// Start a strike pair: the normal pair (both choose) or an additional
    /// one (only minions with additional strikes choose; the range is the
    /// round's).
    pub(super) fn begin_pair(&mut self, st: &GameState) {
        if self.step != Step::BeforeStrikes {
            self.pair += 1;
        }
        // A side with no strike this pair has none to cancel.
        self.strike_undo = [None, None];
        self.others_prevented = false;
        self.strike_order_swapped = false;
        // "Cannot strike" this round: no strike is chosen, in any pair
        // (additional strikes are still gained, uselessly: LSJ 19970814-2).
        let barred = self.no_strikes_round == Some(self.round);
        let round = self.round;
        let normal = self.pair == 0;
        // True Faith: an infernal minion cannot strike against its bearer.
        let faith = [0, 1]
            .map(|i| st.cannot_strike_against(self.sides[i].minion, self.sides[1 - i].minion));
        for (s, faith) in self.sides.iter_mut().zip(faith) {
            if normal {
                s.second_strike = None;
            }
            s.set_strike(None);
            s.hand_only_pair = false;
            s.strike_aggravated_as_normal = false;
            s.pair_strength = 0;
            let initial = self.pair == 0 && s.no_initial_strike_round == Some(round);
            if barred
                || faith
                || initial
                || s.frozen_round == Some(round)
                || s.no_strike_round == Some(round)
            {
                // The pair's additional strike is spent, unused.
                if self.pair > 0 {
                    s.additional = s.additional.saturating_sub(1);
                    s.hand_only_strikes = s.hand_only_strikes.saturating_sub(1);
                    s.additional_strength = 0;
                }
                s.chosen = true;
            } else if self.pair == 0 {
                s.chosen = false;
            } else if s.additional > 0 && !s.no_additional(st) {
                s.additional -= 1;
                s.pair_strength = std::mem::take(&mut s.additional_strength);
                s.chosen = false;
                s.hand_only_pair = s.hand_only_strikes > 0;
                s.hand_only_strikes = s.hand_only_strikes.saturating_sub(1);
            } else {
                s.chosen = true;
            }
        }
        self.fresh_window(Step::ChooseStrike(0));
    }

    /// Strike at the True Flesh: each side's hardened normal damage set
    /// aside from a prevention that cannot take it (`unshelve_hardened`
    /// puts it back); what is left of it, a gun's points kept apart.
    pub(crate) fn shelve_hardened(&mut self) -> [u8; 2] {
        let mut out = [0; 2];
        for (s, o) in self.sides.iter_mut().zip(&mut out) {
            let free = s.pending.normal.saturating_sub(s.pending.gun);
            s.hardened = s.hardened.min(free);
            *o = s.hardened;
            s.pending.normal -= *o;
        }
        out
    }

    pub(crate) fn unshelve_hardened(&mut self, shelved: [u8; 2]) {
        for (s, n) in self.sides.iter_mut().zip(shelved) {
            s.pending.normal += n;
        }
    }

    /// Side `i`'s pending damage any prevention may take (Strike at the
    /// True Flesh: not its hardened part).
    pub(crate) fn preventable(&self, i: usize) -> u8 {
        let s = &self.sides[i];
        s.pending.total() - s.hardened.min(s.pending.normal)
    }

    /// A prevention of `n` (aggravated allowed) on side `i`: a partial
    /// cover of mixed damage is the preventer's allocation (rules-qa 4.2).
    pub(super) fn prevent(&mut self, i: usize, n: u8) {
        let (by, back) = (self.sides[i].seat, Some(i));
        self.prevent_by(i, n, by, back);
    }

    /// As `prevent`, by `by`'s card, the step going `back` afterward.
    pub(super) fn prevent_by(&mut self, i: usize, n: u8, by: SeatId, back: Option<usize>) {
        let d = self.sides[i].pending;
        if d.normal > 0 && d.aggravated > 0 && n < d.total() {
            self.step = Step::Allocate {
                side: i,
                n,
                by,
                back,
                with: self.sides[i].preventing_with,
            };
        } else {
            let before = self.sides[i].pending;
            self.sides[i].pending.prevent(n, true);
            self.settle_source(i, before, false, by, back);
        }
    }

    /// After a prevention on side `i` (from `before`): which points were
    /// strike damage — settled at once when only one split fits, else the
    /// preventer's pick (`Step::AllocateSource`; rules-qa 29.3). With
    /// `non_gun`, no gun point was prevented. True when the pick is asked.
    pub(super) fn settle_source(
        &mut self,
        i: usize,
        before: Damage,
        non_gun: bool,
        by: SeatId,
        back: Option<usize>,
    ) -> bool {
        let now = self.sides[i].pending;
        let sd = self.sides[i].strike_damage;
        let (pa, pn) = (
            before.aggravated - now.aggravated,
            before.normal - now.normal,
        );
        let sa = sd.aggravated.min(before.aggravated);
        let sn = sd.normal.min(before.normal);
        let (oa, on) = (before.aggravated - sa, before.normal - sn);
        // Strike points that may have been covered: no gun point for a
        // prevention of other than gun damage.
        let sn_open = if non_gun { sn - sd.gun.min(sn) } else { sn };
        let sa_open = if non_gun {
            sa - sd.gun_aggravated.min(sa)
        } else {
            sa
        };
        let (lo_a, hi_a) = (pa.saturating_sub(oa), pa.min(sa_open));
        let (lo_n, hi_n) = (pn.saturating_sub(on), pn.min(sn_open));
        if lo_a == hi_a && lo_n == hi_n {
            self.sides[i].strike_prevented(lo_a, lo_n);
            return false;
        }
        self.step = Step::AllocateSource {
            side: i,
            lo_a,
            hi_a,
            lo_n,
            hi_n,
            by,
            back,
            with: self.sides[i].preventing_with,
        };
        true
    }

    pub(super) fn maneuver(&mut self, i: usize) {
        self.maneuver_undo = Some((i, self.last_maneuver, self.sides[i].presses));
        let o = &self.sides[1 - i];
        let used = if o.maneuver_cancel_round == Some(self.round) {
            o.maneuver_cancels_used
        } else {
            0
        };
        self.maneuver_cancel_due = o.cancels_maneuvers > used;
        self.range = match self.range {
            Range::Close => Range::Long,
            Range::Long => Range::Close,
        };
        self.last_maneuver = Some(i);
    }

    /// The last maneuver canceled: the range and the maneuvering turn as
    /// before it, a press its play banked gone (ANK 20230114); a strike it
    /// committed stays (LSJ 20050228-3, ANK 20230111).
    pub(crate) fn cancel_maneuver(&mut self) {
        let Some((i, last, presses)) = self.maneuver_undo.take() else {
            return;
        };
        self.range = match self.range {
            Range::Close => Range::Long,
            Range::Long => Range::Close,
        };
        self.last_maneuver = last;
        while self.sides[i].presses > presses {
            self.sides[i].spend(Bank::Presses, None);
        }
        let o = &mut self.sides[1 - i];
        if o.maneuver_cancel_round != Some(self.round) {
            o.maneuver_cancel_round = Some(self.round);
            o.maneuver_cancels_used = 0;
        }
        o.maneuver_cancels_used += 1;
    }

    /// A press: to continue if none stands, else to end the opponent's.
    pub(super) fn press(&mut self, i: usize) {
        self.press_continue = !self.press_continue;
        self.last_press = Some(i);
        // A press to continue: Petra's toll, paid as the engine settles it.
        if self.press_continue {
            self.press_toll = Some(i);
        }
    }
}
