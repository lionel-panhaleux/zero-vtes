//! Action state (`ActionCtx`, `ActionState`) and live action queries
//! (engine.md §6.5).

use super::{
    action_requires_discipline, burned_card, equip_at_target, second_target_of, terms_of, Outcome,
};
use crate::cards::{self, Effect, PlayCtx, Stat, Target};
use crate::decision::ActionKind;
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::state::{CardId, TimedStat};
use crate::window::OrderedWindow;

/// Rulebook "Resolve Any Block Attempts": `Open` A (no attempt), `Attempt`
/// B, `Declined` C (declined by all); after the as-announced window (spec
/// §2.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionState {
    #[default]
    AsAnnounced,
    Open,
    Attempt(MinionId),
    Declined,
    /// A bleed of 1+ unblocked, before it resolves: "if a bleed would be
    /// successful" cards (Spying Mission [OBF]), last; only such cards
    /// follow one, canceled or not (LSJ 19980105, 20110502, 20050607);
    /// none once the action failed.
    WouldSucceed,
    /// Blocked, before block resolution: effects the acting Methuselah uses
    /// "if blocked" (Crypt's Sons continuing as if unblocked); then the
    /// combat (or, on a leave-torpor, the diablerie offer).
    Blocked(MinionId),
    /// After the block's combat(s) (rules-qa 2.1): unlocks, the acting
    /// minion's continuation, then blocked or back to the block loop.
    AfterCombat,
    /// After the action's resolution, whatever its outcome (a political
    /// action's after its referendum, spec §3.7.5.1): Freak Drive.
    AfterResolution,
    /// A diablerie made (by `.0` on `.1`), before its blood hunt: the cards
    /// played on its blood (Slake the Thirst [SAN], ANK 20201228).
    AfterDiablerie(MinionId, MinionId),
    /// Psyche!'s combat about to begin between the acting minion and its
    /// opponent (`ActionCtx::psyche_next`): Obedience, Promise of 1528 (LSJ
    /// 19991025).
    QueuedCombat,
}

/// A combat queued in the action: (its vampire, the attempting minion), and
/// whether it waits for the action's resolution, blocked too, rather than
/// block resolution (Siren's Lure, ANK 20250614).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueuedCombat {
    pub pair: (MinionId, MinionId),
    pub after_resolution: bool,
}

impl QueuedCombat {
    pub(crate) fn at_block(x: MinionId, y: MinionId) -> Self {
        QueuedCombat {
            pair: (x, y),
            after_resolution: false,
        }
    }
}

/// The combat Psyche! [CEL] queued: its minions and the ended combat's
/// routing flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsycheNext {
    pub pair: [MinionId; 2],
    pub at_resolution: bool,
    pub after_resolution: bool,
    pub queued: bool,
    pub yawp: Option<(MinionId, CardId)>,
}

impl ActionCtx {
    /// The combat just ended continues no action: it goes on, or another
    /// follows it (a queued one, Psyche!'s); only the final combat may
    /// (ANK 20250613; RTR 20020501).
    pub(crate) fn drop_continuations(&mut self) {
        self.continuation = None;
        self.continue_free = false;
        self.continued = false;
    }

    /// The pair fought a combat of this action (`combats`).
    pub(crate) fn fought(&mut self, pair: [MinionId; 2]) {
        if !self.combats.contains(&pair) {
            self.combats.push(pair);
        }
    }

    /// The minion `m` is about to enter combat with in the combat Psyche!
    /// queued (`ActionState::QueuedCombat`).
    pub fn queued_opponent(&self, m: MinionId) -> Option<MinionId> {
        let (n, _) = self
            .psyche_next
            .filter(|_| self.state == ActionState::QueuedCombat)?;
        match n.pair {
            [x, y] if x == m => Some(y),
            [x, y] if y == m => Some(x),
            _ => None,
        }
    }

    /// The minion the acting minion is about to fight: its blocker before
    /// block resolution, the combat target as blocks are declined, or
    /// Psyche!'s queued opponent.
    pub fn acting_foe(&self, st: &crate::state::GameState) -> Option<MinionId> {
        match self.state {
            ActionState::Blocked(b) => Some(b),
            ActionState::Declined if !self.failed => self.combat_target(st),
            _ => self.queued_opponent(self.acting),
        }
    }

    /// `m` is about to enter combat with the acting minion: the combat the
    /// resolution begins, blocks declined, or the one Psyche! queued.
    pub fn about_to_fight(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        match self.state {
            ActionState::Declined => !self.failed && self.combat_target(st) == Some(m),
            _ => self.queued_opponent(m) == Some(self.acting),
        }
    }
}

/// A bonus for the rest of the action whose condition is read live on a
/// minion (Protection Racket, ANK 20190416).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditional {
    /// Bleed (the action's) or Intercept (of `to`).
    pub stat: cards::Stat,
    /// The minion given the intercept.
    pub to: MinionId,
    /// The minion the condition is read on.
    pub on: MinionId,
    /// The seat that played the card (whose "you" the condition reads).
    pub seat: SeatId,
    pub requires: &'static [cards::Requirement],
    pub n: i8,
    /// A limited bleed increase: it counts against the limit only while its
    /// condition holds (Foreshadowing Destruction, RTR 20191031).
    pub limited: bool,
}

/// An action declared or ended, for a narrator (`Engine::notes`): its
/// context then.
#[derive(Clone, Debug)]
pub struct ActionNote {
    pub action: Box<ActionCtx>,
    /// Ended: resolved (its `outcome` set), or cut short by an oust or
    /// the turn's end (`None`).
    pub ended: bool,
    /// Its Methuselah was ousted (as it ended).
    pub ousted: bool,
}

/// A rider on a combatant of a coming combat, with the tags of the card
/// that gave it (Target Leg, `combat::Side::banked_from`).
pub type Rider = (MinionId, cards::BlockRider, &'static [&'static str]);

#[derive(Clone, Debug, Default)]
pub struct ActionCtx {
    /// Imbued and card names used under `HostNameUnusedThisAction`.
    pub named_uses: Vec<(MinionId, u16)>,
    /// The conviction an action "that costs 1 conviction" pays with,
    /// named as it is announced, burned at resolution (RTR 20111202).
    pub conviction: Option<CardId>,
    /// The Discipline named as the action was announced (Nickolai; D1).
    pub named_discipline: Option<&'static str>,
    pub seat: SeatId,
    pub acting: MinionId,
    pub kind: ActionKind,
    /// The action card, for card actions (employ …).
    pub card: Option<PlayCtx>,
    /// Charming Lobby, once the referendum it named took `card`'s (or
    /// `source`'s) place as it succeeded: placed as the action ends.
    pub lobby: Option<PlayCtx>,
    /// The X of the card Charming Lobby named, chosen as it succeeds.
    pub named_x: Option<u8>,
    /// Charming Lobby's card left the hand, played.
    pub named_played: bool,
    /// The card in play or vampire granting the action, for granted
    /// actions (Anarch Revolt's referendum, a vampire's printed action).
    pub source: Option<cards::AbilitySource>,
    /// Ability index on `source`.
    pub ability: Option<u8>,
    /// The action's announced target, for a granted action that names one
    /// (a minion to enter combat with): directed at its controller unless
    /// that is the acting Methuselah (spec §3.1.5).
    pub target: Target,
    pub torpor_target: Option<MinionId>,
    /// Locked minions able to block and to play Auspex reactions as if
    /// unlocked this action (Helena).
    pub aus_unlocked: Vec<MinionId>,
    /// The vampire that diablerised in this action: the acting minion, or
    /// the blocker of a leave-torpor action (rules-qa 16.2).
    pub diablerist: Option<MinionId>,
    /// The combat suspended for its diablerie's steps and blood hunt
    /// (Amaranth, Liquefy [VIC]; owner, 2026-11-11: rules-qa 113.10): the
    /// action's state to resume it with, and whether it was ending.
    pub hunt_in_combat: Option<(ActionState, bool)>,
    /// Environmental damage the acting minion takes before range in the
    /// first round of its block's combat (Portia).
    pub blocked_env_before_range: u8,
    /// The Methuselah being bled (changes on a redirect).
    pub bleed_target: Option<SeatId>,
    /// The next card that would change the bleed's target is canceled as
    /// it is played, its cost paid (Two Wrongs).
    pub redirect_shield: bool,
    /// Vampires of this sect cast no votes or ballots in the action's
    /// referendum (Bruce de Guy).
    pub barred_vote_sect: Option<crate::crypt::Sect>,
    /// A card on the acting minion applied its effect to this action
    /// (Aching Beauty's burn): no other vampire may mask it (RTR 19980623).
    pub host_card_applied: bool,
    pub base_stealth: u8,
    pub stealth_mods: u8,
    /// Extra damage inflicted or blood burned by the action (Gualtiero
    /// Ghiberti).
    pub action_burn_plus: u8,
    /// Stealth taken off the acting minion (Screamer).
    pub stealth_reduce: u8,
    /// "Allies cannot block this action" (Visions of Gehenna).
    pub allies_cannot_block: bool,
    /// Only allies of this subtype can block this action (Force of
    /// Personality [PRE]: "non-zombie allies cannot block").
    pub allies_block_only: Option<crate::library::Label>,
    /// Cards a minion cannot play again this action (Shape Mastery).
    pub barred_for_minion: Vec<(MinionId, u16)>,
    /// The second vampire of the attempt under way, its intercept summed
    /// with the attempting one's (Coterie Tactics).
    pub joint: Option<MinionId>,
    /// The vampire of a joint block not picked as the blocker, and whether
    /// it was unlocked before the block: it has blocked (LSJ 20090309).
    pub joint_blocked: Option<(MinionId, bool)>,
    /// The vampires of a successful joint block that were unlocked before
    /// it locked them, until the blocker is picked.
    pub joint_unlocked: Vec<MinionId>,
    /// The acting vampire goes to torpor after resolution (Day Operation).
    pub torpor_after: bool,
    /// The cards whose `Modifier::BearerInterceptOnModifier` gave their
    /// intercept this action (Phased Motion Detector).
    pub modifier_intercepts: Vec<CardId>,
    /// The minion chosen as the action was announced to receive its target
    /// card (Arcane Appraiser, `Effect::TargetCardToChosen`).
    pub holder: Option<MinionId>,
    /// The card named as the action was announced to receive a counter
    /// (Goth Band, `Effect::MoveTargetCounterToChosen`).
    pub counter_to: Option<CardId>,
    /// The acting minion's strength this action (Invigorate [ani]).
    pub strength_bonus: u8,
    /// The acting minion's hand strikes are aggravated this action
    /// (Invigorate [pro]).
    pub aggravated_hands: bool,
    /// The acting minion's hand strikes inflict +n damage this action
    /// (Uncontrollable Rage).
    pub hand_damage: u8,
    pub bleed_mods: u8,
    /// The Portrait's bonus (minion, bleed, stealth), while that minion acts:
    /// not a masking vampire's (LSJ 20030922).
    pub cardless_bonus: Option<(MinionId, i8, u8)>,
    /// The rulebook's one "(limited)" bleed increase per action, used by an
    /// unconditional increase (conditional ones: `limited_used`).
    pub limited_bleed_used: bool,
    /// The bleed's amount as it resolved (Orun: "bleeds for more than 2").
    pub bled: u8,
    /// Familial Bond's Laibon; its block attempt failed; the acting
    /// Methuselah asked whether the action fails.
    pub bond: Option<MinionId>,
    pub bond_failed: bool,
    pub bond_asked: bool,
    /// The allies and retainers its acting vampire may bring from hand once
    /// it succeeds (Zhenga's X: `Interrupt::ExtraHires`).
    pub extra_hires: u8,
    /// Minions treating aggravated damage as normal for the rest of the
    /// action (Jua Vema [FOR]).
    pub aggravated_as_normal: Vec<MinionId>,
    pub state: ActionState,
    pub window: OrderedWindow,
    pub order: Vec<SeatId>,
    /// Methuselahs who passed with no attempt pending: final (rules-qa 1.3).
    pub declined: Vec<SeatId>,
    /// Minions woken for this action.
    pub woken: Vec<MinionId>,
    /// Consign to Oblivion [OBL]: reactions replaced at the end of the action.
    pub defer_reaction_replacement: bool,
    /// Mirror Walk [THA]: if blocked, the blocker locks and the action
    /// ends before block resolution.
    pub end_on_block: bool,
    /// Stone Travel [MYT], Sowing Dissension: if blocked, the acting
    /// vampire may cancel the combat (blood paid, unlock, untitled blocker).
    pub cancel_combat_if_blocked: Option<(u8, bool, bool)>,
    /// Archon Investigation: the action is not successful.
    pub failed: bool,
    /// Set when the action ends.
    pub outcome: Option<Outcome>,
    /// The minion whose block resolved (for "who has blocked").
    pub blocker: Option<MinionId>,
    /// Form of Mist [PRO]: after combat, burn `blood` to continue with
    /// +`stealth` as if unblocked. Lost if the combat continues or another
    /// follows it (`drop_continuations`).
    pub continuation: Option<(u8, u8)>,
    /// Torrent [CEL]: the action continues as if unblocked as the
    /// after-combat window closes, mandatory and free (rules-qa 63.6).
    pub continue_free: bool,
    /// The continuation was taken in the after-combat window.
    pub continued: bool,
    /// Card names played per minion this action (`Limit::PerAction`).
    pub played: Vec<(MinionId, &'static str)>,
    /// The reaction cards each minion played this action, card and mode
    /// (Shilmulo Deception).
    pub reactions_by: Vec<(MinionId, u16, u8)>,
    /// The blocked employ or recruit succeeding, its entrant this
    /// blocker's (Set's Call).
    pub entrant_to: Option<MinionId>,
    /// The acting Methuselah's vampires cannot perform this action again
    /// this turn (Red Herring).
    pub nra_seatwide: bool,
    /// Cards and modes played this action (`Limit::OnePerActionThisMode`).
    pub played_modes: Vec<(u16, u8)>,
    /// The action modifiers resolved this action, not canceled: by whom,
    /// the card, its copy and mode (Permanency [chi]).
    pub resolved_modifiers: Vec<(MinionId, u16, crate::copies::CopyId, u8)>,
    /// Pool the bleed's target itself actually lost when the bleed resolved
    /// (Dirty Little Secrets; LSJ 19970224).
    pub bleed_target_pool_lost: u8,
    /// Weigh the Heart [AUS][SER]: corruption counters put after
    /// resolution if successful.
    pub corrupt_if_successful: u8,
    /// Equipment and conviction cards grant no intercept (Din of the
    /// Damned).
    pub no_gear_intercept: bool,
    /// The extra blood or life a reaction granting intercept costs (Din of
    /// the Damned).
    pub intercept_reaction_toll: u8,
    /// The minion the action fails into combat with, as the impulse window
    /// closes (`Effect::FailsIntoCombatWithActor`, Champion).
    pub fail_combat: Option<MinionId>,
    /// Minions that cannot use [REACTION] powers this action (Psalm of the
    /// Damned [mal]).
    pub no_reaction_powers: Vec<MinionId>,
    /// Minions unlocking at the end of the action if they blocked it (Strix
    /// [str]).
    pub unlock_at_end_if_blocked: Vec<MinionId>,
    /// The bleed burns no pool, still successful (Strix [STR]).
    pub bleed_no_pool: bool,
    /// The victim of the action's diablerie bars its blood hunt (Harlan
    /// Graves, `Stat::NoBloodHuntIfDiablerized`).
    pub no_blood_hunt: bool,
    /// The minion entering combat with the acting one as the action
    /// resolves (Strix [STR]).
    pub resolution_combat: Option<MinionId>,
    /// The rounds of combat this action had, every combat's (Momentary
    /// Delay).
    pub combat_rounds: u8,
    /// Minions that ended a combat of this action before its press step
    /// (Momentary Delay).
    pub ended_combat_early: Vec<MinionId>,
    /// A reaction card was played during this action (canceled or not).
    pub reaction_played: bool,
    /// "Vampires cannot block this action" (Daring the Dawn).
    pub vampires_cannot_block: bool,
    /// Project's bar: vampires below this capacity, monster allies below
    /// this pool cost.
    pub small_monsters_cannot_block: Option<(u8, u8)>,
    /// Notorious Brutality's bar: non-infernal vampires below this
    /// capacity.
    pub small_non_infernal_cannot_block: u8,
    /// "Vampires must burn n blood to attempt to block this action" (Ni Dieu
    /// ni Maître [for]): allies attempt for free.
    pub vampire_block_toll: u8,
    /// "It is now unblockable" (Horrific Countenance).
    pub unblockable: bool,
    /// "No more action modifiers can be played on this action"
    /// (Approximation of Loyalty [PRE]).
    pub no_more_modifiers: bool,
    /// "Titled vampires cannot block this action" (Propaganda).
    pub titled_cannot_block: bool,
    /// Damage the acting vampire takes after resolution, if the action
    /// reaches it (Daring the Dawn, Foul Blood).
    pub damage_after: crate::combat::Damage,
    /// Blood or life the acting minion burns after resolution if the bleed
    /// resolved for 0 (Ecstasy [SER]).
    pub burn_after_zero_bleed: u8,
    /// Blood the acting vampire burns after resolution (The Damned).
    pub burn_after: u8,
    /// The acting minion's after-resolution unlock is a lasting grant's,
    /// spent on use (Danse Macabre).
    pub lasting_unlock: Option<MinionId>,
    /// The bleed reached its resolution, for `bled` (Ecstasy [SER]: "if the
    /// bleed resolved for 0").
    pub bleed_resolved: bool,
    /// The minion attempting to block while locked, not woken, for this
    /// attempt only (Open Dossier; LSJ 20080605, LSJ 20030227).
    pub locked_attempt: Option<MinionId>,
    /// A card's torpor action (Rapid Healing): blocked, the torpor block;
    /// out of torpor by resolution, it fizzles (ANK 20220218).
    pub from_torpor: bool,
    /// Pool its Methuselah gains after resolution if it is successful (I
    /// am Legion).
    pub pool_if_successful: u8,
    /// Pool its Methuselah gains when a bleed succeeds for 1 or more (Kindred
    /// Spirits; LSJ 20100206-2).
    pub bleed_pool_if_successful: u8,
    /// Methuselahs drawing 1 card after resolution if the referendum
    /// passed (Deadly Secrets).
    pub draws_if_passed: Vec<SeatId>,
    /// The acting minion unlocks after resolution if it is successful
    /// (Hag's Wrinkles).
    pub unlock_on_success: bool,
    /// Seats that may discard up to n cards after a successful action's
    /// resolution and combats (High Aye).
    pub discard_if_successful: Vec<(SeatId, u8)>,
    /// "During this action, minions cannot unlock" (The Sleeping Mind
    /// [DOM]).
    pub no_unlock: bool,
    /// Minions that cannot play reaction cards this action (Unleashing the
    /// Bestial Soul).
    pub no_reactions: Vec<MinionId>,
    /// The minion the blocker fights instead of the acting one (The
    /// Framing).
    pub framed: Option<MinionId>,
    /// The ally Conscripted Statue [VIS] put in play to fight the blocker
    /// (`framed` too): burned after that combat or if it cannot occur;
    /// `statue_press`: with its optional press ([VIS]; not Blood Brother
    /// Ambush).
    pub statue: Option<MinionId>,
    pub statue_press: bool,
    /// A card put another minion in the block's combat: it resolves with
    /// nothing more played (LSJ 20010806-2, RTR 20040501; not the slave
    /// rule, ANK 20171212).
    pub combat_at_once: bool,
    /// The vampire the political action card goes on instead of the ash
    /// heap (Echo of Harmonies [MEL]).
    pub store_card_on: Option<MinionId>,
    /// The weapon equipped as the action was blocked, unusable in that
    /// combat's first round (Gift of Bellona [VAL]).
    pub idle_weapon: Option<CardId>,
    /// Bear-Baiting: the block's combat canceled before it begins, the
    /// action still blocked, no Mask to continue it (LSJ 20090322).
    pub block_combat_canceled: bool,
    /// Minions burning n life as the block's combat begins (Brigitte
    /// Gebauer; LSJ 20010716).
    pub burn_life_if_block_combat: Vec<(MinionId, u8)>,
    /// The X a granted action named as it was announced
    /// (`Interrupt::ActionX`: The Ghouls of Plaza Morería).
    pub action_x: Option<u8>,
    /// Ghouled, Lobotomy: the cards for the ally the recruit puts in play,
    /// the life each adds, and whether it locks the ally.
    pub put_on_recruited: Vec<(crate::combat::Held, u8, bool)>,
    /// Siphon: the vampires chosen so far.
    pub siphoned: Vec<MinionId>,
    /// Cards whose effect lasts its referendum (Rant!, Emissary), burned
    /// as it ends.
    pub referendum_grants: Vec<crate::state::CardId>,
    /// Inevitability of the Void [AUS][NEC]s on this bleed.
    pub ash_tens_bleed: u8,
    /// Unleash the Hounds [VIS]'s slaves on this bleed.
    pub enslaving_bleed: Vec<MinionId>,
    /// The toll cards on the acting vampire as it announced (Enrage [PRE]).
    pub tolled: Vec<CardId>,
    /// The next reaction card played this action costs this much more
    /// blood or life (Unleashing the Bestial Soul [DOM]).
    pub reaction_surcharge: u8,
    /// The blocked action ends before block resolution (Change of Target):
    /// no other card is played, no combat.
    pub ended_early: bool,
    /// Ended without resolution (The Kiss of Ra): `Effect::CancelAction`.
    pub canceled: bool,
    /// Controllers of the minions this directed action burned, outside
    /// combat (Predator's Transformation [ABO]), with a vampire's title and
    /// capacity as it burned (Monty Coven, Soul Stealing).
    pub burned_owners: Vec<(SeatId, crate::crypt::Title, Option<u8>)>,
    /// Illusions of the Kindred's vampire that entered no combat: removed
    /// from the game as the action ends (LSJ 19991110).
    pub remove_at_end: Vec<MinionId>,
    /// A vampire this directed action burned outside combat had a contract
    /// on it (Husamettin).
    pub burned_contracted: bool,
    /// A Neighborhood Watch Commander locked to damage the acting vampire.
    pub watch_damaged: bool,
    /// The blocker was unlocked when it blocked (Change of Target leaves it
    /// so: played before the blocker is locked, LSJ 19980224).
    pub blocker_was_unlocked: bool,
    /// The rescue's blood cost, set as it resolves (2, less discounts).
    pub rescue_cost: u8,
    /// Nergal's reduction, declined as its card was announced, offered as
    /// the card is left unpayable without it (LSJ 20091021-2, rules-qa
    /// 96.3): asked once.
    pub once_off_asked: bool,
    /// The part of the rescue's cost the acting vampire pays, chosen as the
    /// action is announced (rules-qa 48.8); the rescued vampire the rest.
    pub rescue_split: Option<u8>,
    /// Blood the rescued vampire gains if this rescue succeeds (Saulot's
    /// Healing Touch).
    pub rescue_gain: u8,
    /// The political action's referendum passed, by this margin.
    pub referendum_passed: bool,
    /// It was held and failed: not canceled.
    pub referendum_failed: bool,
    pub margin: u32,
    /// Bleed reductions (Party Out Of Bounds [obf], Protected District).
    pub bleed_reduce: u8,
    /// The action card was returned to hand (Delaying Tactics): not
    /// discarded at the end of the action.
    pub card_returned: bool,
    /// The action card entered play at resolution (not discarded after).
    pub card_entered_play: bool,
    /// Taken off the action card's cost at resolution (Szlachta
    /// Assistant: "by 2 blood or pool").
    pub cost_reduction: u8,
    /// Blood-only reductions of the action card's cost (The Line).
    pub blood_reduction: u8,
    /// Counters of cards in play paying the action card's cost, spent as it
    /// is paid (Ravnos Carnival, Ravnos Cache).
    pub counter_payments: Vec<(CardId, u8)>,
    /// The vampire whose blood pays 1 of the action card's cost as it is
    /// paid (Regina Blake).
    pub blood_payer: Option<MinionId>,
    /// An equip action from another minion: that minion, and the equipment
    /// announced (rulebook "Equip").
    pub giver: Option<MinionId>,
    pub taken: Vec<CardId>,
    /// In-play abilities used this action, by copy ("during an action":
    /// once per action, rules-qa 9.6).
    pub abilities_used: Vec<(cards::AbilitySource, u8)>,
    /// Intercept gained by a minion, from any source, for the rest of the
    /// action: a failed attempt keeps it for a new one (rules-qa 15.2).
    pub intercept_given: Vec<(MinionId, i8)>,
    /// Minions that do not lock for their block (Read the Winds [ani]).
    pub no_lock_blockers: Vec<MinionId>,
    /// Minions barred from "strike: combat ends" for the rest of the
    /// action (Mind of the Wilds' blocker).
    pub no_combat_ends: Vec<MinionId>,
    /// "If this vampire blocks" riders of reactions played this action,
    /// given again to each block (LSJ 20010814-2).
    pub block_riders: Vec<Rider>,
    /// Minions that cannot attempt to block this action again (an attempt
    /// made to fail: Forced Confessional [DOM]).
    pub barred_blockers: Vec<MinionId>,
    /// Methuselahs none of whose minions may attempt to block the action
    /// again (Crocodile's Tongue).
    pub barred_seats: Vec<SeatId>,
    /// Where the Veil Thins [OBL], Tenebrous Form [OBT]: an attempt costs
    /// 1 blood for each of these cards whose Discipline the minion lacks.
    pub veil_thins: Vec<&'static str>,
    /// Blood (or an ally's life) every minion burns to attempt to block
    /// this action (Unthinkable Humiliation).
    pub block_toll_extra: u8,
    /// The acting Methuselah's prey burned pool during this action
    /// (Věnceslava): any pool they lost, costs paid included (rules-qa 52.4).
    pub prey_burned: bool,
    /// Blood only every minion burns to attempt to block this action
    /// (Seeds of Terror): an ally cannot pay it.
    pub block_toll_blood: u8,
    /// A combat queued by a play (Hedonism), begun after block resolution
    /// or the action's effects, lost if the action ends first or fails
    /// (advanced rules 4.9.3; rules-qa 53.3, 56.1).
    pub queued_combat: Option<QueuedCombat>,
    /// Psyche!'s combat waiting on Obedience's window (`QueuedCombat`),
    /// with the action's step to restore before it begins.
    pub psyche_next: Option<(PsycheNext, ActionState)>,
    /// The minion the queued combat locks as it begins (Brujah Frenzy's
    /// chosen; not locked if Obedience ends the action first, LSJ
    /// 20090531).
    pub lock_at_combat: Option<MinionId>,
    /// Riders on the queued combat's combatants (Fast Reaction).
    pub queued_riders: Vec<Rider>,
    /// Forward Momentum's counter after the bleed (+1 successful, -1 not),
    /// pending in the after-resolution window beside its unlock, in the
    /// controller's order (rules-qa 53.6); applied as the action ends.
    pub momentum: Vec<(CardId, bool)>,
    /// The queued combat begun after the action's effects: its end goes on
    /// to the after-resolution window (rules-qa 53.3).
    pub queued_at_resolution: Option<QueuedCombat>,
    /// Cards put on their vampire after resolution if the bleed was
    /// successful (Fever Pitch [FOR]/[PRE]).
    pub put_if_bleed_successful: Vec<crate::combat::Held>,
    /// Enthrall [OBF]/[PRE]: after a successful bleed, its vampire may burn
    /// this blood to draw a crypt card (`Choice::DrawCrypt`).
    pub crypt_for_blood: Option<(MinionId, u8)>,
    /// Intercept given minions of a sect for this action ("Anarchs get -1
    /// intercept during this action", Fiendish Tongue).
    pub sect_intercept: Vec<(crate::crypt::Sect, i8)>,
    /// Ensnare a Beast [ANI]/[CEL]: (its vampire, n) — if it blocks, the
    /// acting minion's strike cards cost +n in the resulting combat.
    pub strike_toll_if_blocks: Vec<(MinionId, u8)>,
    /// The minion the granting card was on as it was burned to declare
    /// the action (Hunting the Quarry: "burn this card to attempt to enter
    /// combat with the attached minion").
    pub burned_source_host: Option<MinionId>,
    /// The political action's cost paid before its resolution (Yawp Court:
    /// "the action cost, if any, is paid before Yawp Court gets locked",
    /// LSJ 20080201).
    pub cost_paid_early: bool,
    /// The blood its costs took as paid, modified, whoever paid (Cavalier:
    /// PIB 20150725, LSJ 20100315); a continuation's burn is no cost.
    pub blood_cost: u8,
    /// Gifts From Hereafter [DOM]/[OBL]: (its vampire, n) — after
    /// resolution, that vampire may burn n blood to unlock the acting ally.
    pub unlock_paid_by: Vec<(MinionId, u8)>,
    /// Faceless Night [OBF]: failed attempts from now on lock their minion
    /// before resolution.
    pub lock_failed: bool,
    pub failed_blockers: Vec<MinionId>,
    /// Each failed attempt's situation (`attempt_print`): the same minion
    /// attempts again only once it changed (rules-qa 48.6).
    pub failed_attempts: Vec<(MinionId, u64)>,
    /// The failed blockers whose failure moved blood this action, once each
    /// (Rigby; `Engine::failed_block_feeds`).
    pub failed_block_fed: Vec<MinionId>,
    /// Library cards a forced attempt costs, paid once the card forcing it
    /// is replaced (Parijat, ANK 20260317).
    pub library_toll: Vec<(SeatId, u8)>,
    /// Every minion whose block of this action succeeded ("if they did not
    /// block this action").
    pub blocked_by: Vec<MinionId>,
    /// Minions that can burn 1 blood for +1 intercept this action, once
    /// each grant ("during" is once, rules-qa 6.6, 79.1): Eyes of the Wild,
    /// The Rumor Mill, Tabloid Newspaper, Marciana Giovanni's target.
    pub burn_for_intercept: Vec<MinionId>,
    /// Minions whose Methuselah may burn 1 pool once for +1 intercept on
    /// them this action (Special Report).
    pub pool_for_intercept: Vec<(MinionId, SeatId)>,
    /// Minions burned as the action ends, if still in play (Cobra Fangs'
    /// ally: "after action resolution").
    pub burn_minions_at_end: Vec<MinionId>,
    /// Cards in play for this action only, burned as it ends (Into Thin
    /// Air).
    pub burn_at_end: Vec<CardId>,
    /// Out of play until the action ends (Dagger's ranged strike).
    pub return_at_end: Vec<CardId>,
    /// The melee weapons cleaved this action, once a copy: +1 damage each,
    /// past an immunity to normal damage (Cleave).
    pub cleaved: Vec<CardId>,
    /// The ash heap card named now moves to hand at once, or none (Tye
    /// Cooper's "you can").
    pub ash_to_hand_on_name: bool,
    /// WMRH Talk Radio's intercept: the minion given it, the blocks before
    /// (not counted, ANK 20230319), and the Methuselah burning 1 pool after
    /// resolution if it did not block, by the card's effect.
    pub pool_if_no_block: Vec<(MinionId, usize, SeatId, crate::notes::Source)>,
    /// The combatants of the last combat of the action (Monster).
    pub last_combat: Option<[MinionId; 2]>,
    /// The combatants of every combat of the action, "after a combat
    /// involving this vampire" (Cardinal Sin: Insubordination; owner,
    /// rules-qa 122.28).
    pub combats: Vec<[MinionId; 2]>,
    /// The allies whose block of a Kamiri led to combat: burned as the
    /// action ends, Kamiri gone or not (D33, rules-qa 74.2).
    pub doomed_blockers: Vec<MinionId>,
    /// The cards played in the combat just ended, by whom; one taken back
    /// takes its player's out (Marthe Dizier, once each combat: LSJ
    /// 20040617).
    pub combat_played: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// Every combat card played in the action's combats so far (Henry
    /// Taylor).
    pub action_combat_played: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// The contracts on that combat's minions as it began: (host, card, its
    /// chosen), remembered though burned since (Provision of the Silsila;
    /// PIB 20150512).
    pub last_contracts: Vec<(MinionId, crate::state::CardId, Vec<MinionId>)>,
    /// The equipment named in an ash heap and its cost change (Filchware's
    /// Pawn Shop: +1 pool from the controller's own, -1 otherwise).
    pub ash_pick: Option<(SeatId, u16)>,
    pub ash_cost_adjust: i8,
    /// The master Discipline card named with the announcement, from hand or
    /// ash heap (Legion).
    pub named_master: Option<u16>,
    /// The Disciplines each minion used to play cards during the action,
    /// canceled cards included (Dabbler; ANK 20220411).
    pub disciplines_played: Vec<(MinionId, &'static str)>,
    /// Minions locked after the action unless they blocked it (Eyes of the
    /// Wild).
    pub lock_if_no_block: Vec<MinionId>,
    /// A successful hunt (`GameState::hunt_gains`): "successfully hunts"
    /// (The Anarch Free Press), Abactor's "successful resolution".
    pub hunt_successful: bool,
    /// Treachery: pool its calling vampire's controller burns if the
    /// referendum passes, after its effects.
    pub caller_pool_if_passed: u8,
    /// Under the Skin [AUS][PRE]: minions locked at the action's end if the
    /// referendum passed.
    pub lock_if_passed: Vec<MinionId>,
    /// The Art of Memory: (its player, its vampire) — a card that vampire
    /// played during the action back to hand if successful.
    pub memory: Vec<(SeatId, MinionId)>,
    /// The cards each minion played during the action, canceled ones too:
    /// minion, card, copy (The Art of Memory).
    pub played_by: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// The blood the hunt left on the hunter (`Engine::hunt_gain_blood`),
    /// taken back by Masquerade Endangered.
    pub hunt_blood: u8,
    /// An action a card makes a hunt (Week of Nightmares, Loki's Gift):
    /// `is_hunt` reads it with the rulebook hunt.
    pub card_hunt: bool,
    /// The card Delivery Truck's equip took from it: what the action
    /// equips, read once the store is empty (rules-qa 62.21).
    pub equipped_stored: Option<u16>,
    /// A mandatory action (a must-hunt vampire's hunt, a printed mandatory
    /// action): not one Khabar: Glory counts.
    pub mandatory: bool,
    /// "After action resolution, if that action was successful, unlock the
    /// acting Nosferatu" (Warsaw Station): applied after the resolution and
    /// any referendum, the clan read then (LSJ 20090216), with or without
    /// the card in play (ANK 20250120).
    pub unlock_if_successful: Option<&'static str>,
    /// "Unlocks at the end of the action if he or she is still ready" (Big
    /// Game, against a Red List minion).
    pub unlock_at_end: bool,
    /// Tainted Spring: (strength or damage, starting life) for the animal
    /// brought in.
    pub animal_boost: Option<(u8, u8)>,
    /// Perfect Clarity on this vampire (with [THA]): reaction cards
    /// requiring Dominate or Presence do not affect it this action; with
    /// [THA], minions opposing it in combat cannot play cards requiring
    /// them.
    pub clarity: Option<(MinionId, bool)>,
    /// Minions whose block may still unlock them for blood after its
    /// combat (Truth in Darkness [OBL]), with the blood.
    pub after_block_unlocks: Vec<(MinionId, u8)>,
    /// The acting minion's unlock for blood after a successful action
    /// (Paths in Two Worlds [OBL]).
    pub after_resolution_unlocks: Vec<(MinionId, u8)>,
    /// Major Boon: the Methuselah burning pool for this bleed instead of
    /// its target, and the Major Boon burned if they burn none (when it
    /// was played; not when burned to hand it back).
    pub bleed_payer: Option<(SeatId, Option<CardId>)>,
    /// Concoction of Vitality: the acting vampire plays no card requiring a
    /// Discipline until the action is complete.
    pub no_discipline_cards: bool,
    /// The Disciplines whose action modifier cards the acting minion cannot
    /// play until the action ends (Arnulf Jormungandrsson's attempt).
    pub modifier_bars: Vec<&'static str>,
    /// No action modifier may be played for the rest of the action (Blood
    /// Siege).
    pub no_modifiers: bool,
    /// The Disciplines whose combat cards the acting minion cannot play
    /// until the action ends (Valerius Maior's attempt).
    pub combat_bars: Vec<&'static str>,
    /// Leverage: its player gains no Edge this action, burned instead.
    pub no_edge: bool,
    /// Shell Game: the Blood Brothers it locked, and how many of them its
    /// player may still unlock after a successful action.
    pub pick_unlocks: (Vec<MinionId>, u8),
    /// "If this action is blocked, all damage inflicted on vampires during
    /// the resulting combat is aggravated" (Dawn Operation).
    pub dawn_operation: bool,
    /// The slave that took the blocked action's combat instead (rulebook
    /// "Slave"): it fights the blocker, the acting vampire unlocked; the
    /// canceled combat's riders are dead (advanced rules §5.7.2).
    pub slave: Option<MinionId>,
    /// The minion fighting the acting one instead of the blocker, the block
    /// standing (Ohoyo Hopoksia), and whether it was asked.
    pub blocker_stand_in: Option<MinionId>,
    pub stand_in_asked: bool,
    /// The minion fighting the blocker instead, the acting one staying
    /// locked (Iara).
    pub stand_in: Option<MinionId>,
    /// Cards put on their minion after resolution if it did not block
    /// (Dogged Pursuit [ANI]).
    pub put_if_no_block: Vec<crate::combat::Held>,
    /// Cards put on the acting minion if their minion blocks (Melange
    /// [AUS]).
    pub put_on_acting_if_blocks: Vec<crate::combat::Held>,
    /// Blood burned before resolution by minions that did not block after
    /// the card (Forced Awakening): the minion, the blocks already made,
    /// the blood.
    pub burn_if_no_block: Vec<(MinionId, usize, u8, crate::notes::Source)>,
    /// Bonuses whose condition is read live (`Effect::If`).
    pub conditional: Vec<Conditional>,
    /// The ash card and the hand card an exchange action named (Lenelle).
    pub exchange: Option<(u16, u16)>,
    /// The ally in the ash heap named as the action was declared (Hel-Blá).
    pub ash_named: Option<u16>,
    /// The ash cards named "up to" n as the action was declared (Pochtli).
    pub ash_names: Vec<u16>,
    /// The clan named as the action was declared (Qadir ul-Ghani).
    pub clan_named: Option<&'static str>,
    /// The version of the retainer Patrizia Giovanni named, chosen with it
    /// (`CostThen::AshNamed`).
    pub ash_named_mode: Option<u8>,
    /// The vampire (a CRYPT index) of the ash heap named as the action was
    /// declared (Hand of Conrad).
    pub ash_vampire_named: Option<u16>,
    /// The minion card named as the action was declared: its heap, the
    /// card, a crypt card (Khazar's Diary).
    pub ash_minion_named: Option<(SeatId, u16, bool)>,
    /// The action's card goes to the library, shuffled, as it would go to
    /// the ash heap (Epikasta Rigatos).
    pub card_to_library: bool,
    /// The action's card goes back to its player's hand as the action ends
    /// (Tangle Atropos' Hand [tem]).
    pub card_to_hand: bool,
    /// The action's card goes to its library's top, as it would go to the
    /// ash heap (Shroudsight).
    pub card_to_library_top: bool,
    /// Shroudsight's move after resolution, unused yet: any card played
    /// this action (true) or the action card only.
    pub ash_to_top: Option<bool>,
    /// The cards played this action, canceled ones too (ANK 20190104): by
    /// seat, card and copy (Shroudsight [NEC]).
    pub played_copies: Vec<(SeatId, u16, crate::copies::CopyId)>,
    /// Damage each minion can prevent in each combat of this action
    /// (Divine Image).
    pub combat_prevents: Vec<(MinionId, u8)>,
    /// The cards in play burned if this action is blocked, before anything
    /// else (Malajit Chandramouli, Ambulance).
    pub burn_if_blocked: Vec<CardId>,
    /// A block has no combat and its blocker is not locked (Ghoul
    /// Messenger).
    pub no_combat_if_blocked: bool,
    /// The acting minion went to torpor during this action (Warsaw
    /// Station's return: the action ended, ANK 20220218).
    pub actor_torpored: bool,
    /// The card going on the weapon this action equips from hand, from the
    /// ash heap (Forger's Hammer).
    pub put_on_equipped: Option<crate::combat::Held>,
    /// The vampire of the uncontrolled region named as the action was
    /// declared, by slot and card (Malgorzata's removal).
    pub uncontrolled_named: Option<(u8, u16)>,
    /// Lázár Dobrescu: the prey's uncontrolled vampire and the player's,
    /// named as the action is announced (slot and card, each re-checked at
    /// resolution).
    pub slot_pair: Option<((u8, u16), (u8, u16))>,
    /// San Lorenzo de El Escorial: the target's uncontrolled minion (slot
    /// and card) and the blood to steal, named as the action is announced.
    pub slot_steal: Option<(u8, u16, u8)>,
    /// The action resolved into a combat (entering combat as a Ⓓ action):
    /// its after-combat window leads to after resolution (rules-qa 17.3).
    pub resolved: bool,
    /// The bleed was successful: it resolved for 1 pool or more (rulebook
    /// "Bleed"; a bleed reduced to 0 is not, advanced rules §3.7.1.2).
    pub bleed_successful: bool,
    /// Enchanting Gaze [PRE][PRO] uses left: the acting Methuselah can burn
    /// 1 of their corruption counters from the minion attempting to block
    /// to fail its attempt for good.
    pub corruption_fails: u8,
    /// Revelation of the Serpent [PRE][PRO]: after a successful bleed, the
    /// acting vampire can unlock by burning this many of its Methuselah's
    /// corruption counters from a minion of the bled Methuselah (0: none).
    pub corruption_unlock: u8,
    /// The action's card, a library copy of it milled after it was played:
    /// a copy back from the ash heap if the action succeeds (Lord Ephraim
    /// Wainwright).
    pub copy_back: Option<u16>,
    /// Minions attempting to block that used the acting vampire's printed
    /// burn for intercept, once each action (DeSalle).
    pub printed_burned: Vec<MinionId>,
    /// The minions cards in play chose for this action (Pentex™ Loves
    /// You!: `Effect::ChooseTargetForAction`).
    pub chosen_for: Vec<(CardId, MinionId)>,
    /// Classes of minions that cannot block this action (Neutral Guard
    /// [OBE], Predator's Mastery [ABO]).
    pub class_bars: Vec<(cards::AllyBar, cards::VampireBar)>,
    /// The range of every round of the acting minion's combats this action
    /// (Neutral Guard [obe]; `CombatCtx::default_range`).
    pub acting_range: Option<crate::combat::Range>,
    /// Minions locked after a successful action's resolution (Phantom
    /// Speaker [MEL]).
    pub lock_if_successful: Vec<MinionId>,
    /// Every minion's bleed and strength this action, and no weapon used
    /// (Peacemaker).
    pub all_bleed: i8,
    pub all_strength: i8,
    pub no_weapons: bool,
    /// The acting vampire's votes in any referendum this action (Those Who
    /// Endure Judge).
    pub acting_votes: u8,
    /// The blood a younger vampire blocking successfully burns, or its block
    /// fails (Those Who Endure Judge).
    pub younger_blocker_toll: u8,
    /// The minions of the last combat whose strikes successfully inflicted
    /// damage on the opposing one in it (Transfusion [THN]).
    pub last_combat_inflicted: Vec<MinionId>,
    /// The card in play the action card goes onto as the action ends, not
    /// the ash heap (Massassi's Honor).
    pub store_card_in: Option<CardId>,
    /// Its Methuselah's last pool paid for it as it resolves: the cost and
    /// the effect are simultaneous, the oust waiting for the effect
    /// (`Engine::release_held_oust`; rules-qa 45.1, PIB 20130627).
    pub oust_held: bool,
}

/// Is an action of `kind` a hunt: the rulebook's, or one a card makes a
/// hunt, "hunting" for everything reading one (LSJ 20050720-2; rules-qa
/// 72.1).
pub fn is_hunt(kind: ActionKind, card_hunt: bool) -> bool {
    kind == ActionKind::Hunt || card_hunt
}

impl ActionCtx {
    /// `is_hunt` of this action.
    pub fn is_hunt(&self) -> bool {
        is_hunt(self.kind, self.card_hunt)
    }

    /// The rulebook rescue or a card action rescuing a vampire, a rescue
    /// for every reader (owner, rules-qa 124.204).
    pub fn is_rescue(&self) -> bool {
        self.kind == ActionKind::Rescue || self.card_effects().contains(&Effect::RescueAction)
    }

    /// The kind bearer modifiers read: a card rescue reads as a rescue.
    fn bearer_kind(&self) -> ActionKind {
        if self.is_rescue() {
            ActionKind::Rescue
        } else {
            self.kind
        }
    }

    /// The zero-bleed burn now due: the bleed resolved for 0 (Ecstasy
    /// [SER]; a blocked or fizzled bleed resolved for nothing).
    pub fn zero_bleed_burn(&self) -> u8 {
        if self.bleed_resolved && self.bled == 0 {
            self.burn_after_zero_bleed
        } else {
            0
        }
    }

    /// Blood the hunt gets before hunt bonuses: the rulebook's 1, a card
    /// hunt's own (Abactor's "+n hunt", a steal's n).
    pub fn hunt_base(&self) -> u8 {
        self.card_effects()
            .iter()
            .find_map(|e| match *e {
                Effect::HuntAt(n) => Some(1 + n),
                Effect::StealBloodFromTarget(n) if self.card_hunt => Some(n),
                Effect::EatAshAlly { blood, .. } => Some(blood),
                _ => None,
            })
            .unwrap_or(1)
    }

    /// A hash of what an attempt by `m` would face, in public terms only
    /// (hands hidden: `tests/elision.rs`); unchanged after a failed attempt,
    /// a new one would fail alike (rules-qa 48.6).
    pub fn attempt_print(&self, st: &crate::state::GameState, m: MinionId) -> u64 {
        use std::hash::{Hash, Hasher};
        let seat = &st.seats[st.minions[m.index()].owner.index()];
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            self.stealth(st),
            self.intercept_of(st, m),
            st.minions[m.index()].blood,
            st.minions[m.index()].locked,
            st.cards.iter().filter(|c| c.present()).count(),
            st.seats.iter().map(|s| s.hand.len()).collect::<Vec<_>>(),
            seat.library.len(),
            seat.ash.len(),
        )
            .hash(&mut h);
        h.finish()
    }

    /// Did `m` already fail an attempt in this very situation?
    pub fn failed_alike(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        let print = self.attempt_print(st, m);
        self.failed_attempts.contains(&(m, print))
    }

    /// The action's stealth, the acting minion's cards in play included
    /// (Unlicensed Taxicab). Not floored: it may be negative (LSJ 20021211;
    /// rules-qa 48.1).
    pub fn stealth(&self, st: &crate::state::GameState) -> i32 {
        // Stealth for a clan or a title, read live on the acting minion
        // (Wasserschloss Anif, Baltimore Purge, Powerbase: Barranquilla).
        let mode = match (self.card, self.source, self.ability) {
            (Some(p), _, _) => cards::lookup(p.card).and_then(|d| d.modes.get(p.mode as usize)),
            (None, Some(src), Some(ab)) => Some(src.mode(st, ab)),
            _ => None,
        };
        let for_clan: i32 = mode.map_or(0, |m| {
            m.effects
                .iter()
                .map(|e| match *e {
                    // Its own condition, read live (Bloodwork, Nosferatu
                    // Performance Art).
                    Effect::If {
                        requires,
                        then: Effect::AddStealth(n),
                        ..
                    } if self.condition_holds(st, self.seat, self.acting, requires) => *n as i32,
                    Effect::StealthForClan { clan, n }
                        if st.minions[self.acting.index()].clan() == Some(clan) =>
                    {
                        n as i32
                    }
                    Effect::StealthForSect { sect, n, except }
                        if (st.sect_of(self.acting) == Some(sect)) != except =>
                    {
                        n as i32
                    }
                    Effect::StealthForTitled(n)
                        if st.title_of(self.acting) != crate::crypt::Title::None =>
                    {
                        n as i32
                    }
                    // Rampage: the location its own Methuselah's; Eurayle
                    // Gelasia Mylonas: the minion.
                    Effect::StealthIfOwnTarget(n)
                        if match self.target {
                            Target::Card(c) => st.card_controller(c) == self.seat,
                            Target::Minion(m) => st.minions[m.index()].owner == self.seat,
                            _ => false,
                        } =>
                    {
                        n as i32
                    }
                    _ => 0,
                })
                .sum()
        });
        // Sunset Strip, Hollywood: every Methuselah's locks, any hunter, a
        // card's hunt too (rules-qa 72.3).
        let hunts: i32 = if self.is_hunt() {
            st.seats
                .iter()
                .map(|s| s.timed.total(TimedStat::HuntStealth))
                .sum()
        } else {
            0
        };
        // Psychic Veil: the acting Methuselah's, read on the minion's kind.
        let veil = {
            let t = &st.seats[self.seat.index()].timed;
            t.total(TimedStat::MinionActionStealth)
                + if st.minions[self.acting.index()].is_vampire() {
                    t.total(TimedStat::VampireActionStealth)
                } else {
                    0
                }
        };
        self.base_stealth as i32
            + for_clan
            + hunts
            + veil
            + self.stealth_mods as i32
            + self
                .cardless_bonus
                .filter(|b| b.0 == self.acting)
                .map_or(0, |b| b.2 as i32)
            + st.bearer_mod_in(self.acting, Stat::Stealth, self.bearer_kind(), self.card_hunt)
            + if self.requires_anarch(st) {
                st.anarch_action_stealth(self.acting)
            } else {
                0
            }
            + st.black_hand_stealth(self.acting)
            + st.discipline_action_stealth(self.acting, |d| self.requires_discipline(st, d))
            + st.printed_mod(self.acting, Stat::Stealth, self.printed_ctx(st, None))
            + st.lasting(self.acting).0
            + self
                .bleed_target
                .filter(|_| self.kind == ActionKind::Bleed)
                .map_or(0, |t| {
                    st.link_bonus(self.acting, t) + st.bleed_stealth_against(self.acting, t)
                })
            + if self.directed_seat(st).is_some() {
                st.directed_action_stealth(self.acting)
                    + st.prey_directed_stealth(
                        self.seat,
                        self.directed_seats(st),
                        self.kind == ActionKind::Bleed,
                    )
            } else {
                0
            }
            - self.stealth_reduce as i32
            - i32::from(st.vampire_making_taxed().is_some() && self.makes_vampires(st))
            // The rulebook hunt's +1 (`Requirement::RulebookHunt`).
            - i32::from(
                self.kind == ActionKind::Hunt
                    && st.global(cards::Modifier::NoUsualHuntStealth).is_some(),
            )
    }

    /// The bleed amount, the acting minion's cards in play included
    /// (Treasured Samadji), after reductions.
    pub fn bleed_amount(&self, st: &crate::state::GameState) -> u8 {
        // The granting card's own bleed condition, live (Codex of the Edenic
        // Groundskeepers: "+3 bleed if the target Methuselah controls no
        // ready unlocked minions").
        let granted: i32 = match (self.source, self.ability, self.bleed_target) {
            (Some(src), Some(ab), Some(t)) => src
                .mode(st, ab)
                .effects
                .iter()
                .map(|e| match e {
                    Effect::BleedIfTargetHasNoReadyUnlocked(n)
                        if st.ready_unlocked(t).is_empty() =>
                    {
                        *n as i32
                    }
                    // The printed "+1 bleed" of the granted bleed
                    // (Elen Kamjian).
                    Effect::BleedMod { n, .. } => *n as i32,
                    _ => 0,
                })
                .sum(),
            _ => 0,
        };
        // A bleed action card's own "+1 bleed" (Entrancement [pre]).
        let card_bleed: i32 = match (self.kind, self.card) {
            (ActionKind::Bleed, Some(p)) => cards::lookup(p.card).map_or(0, |d| {
                d.modes[p.mode as usize]
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::BleedMod { n, .. } => *n as i32,
                        // Brutal Influence's +X: the Orun locked.
                        Effect::BleedModX { .. } => p.x as i32,
                        // Its own condition, read live (Songs of the
                        // Distant Vitae [QUI]).
                        Effect::If {
                            requires,
                            then: Effect::BleedMod { n, .. },
                            ..
                        } if self.condition_holds(st, self.seat, self.acting, requires) => {
                            *n as i32
                        }
                        _ => 0,
                    })
                    .sum()
            }),
            _ => 0,
        };
        let granted = granted + card_bleed;
        // "No other equipment can increase the bleed amount of this
        // action" (Camera Phone).
        let alone = match (self.source, self.ability) {
            (Some(src), Some(ab)) => src
                .mode(st, ab)
                .effects
                .contains(&Effect::NoOtherEquipmentBleed),
            _ => false,
        };
        let bearer = if alone {
            st.bearer_mod_without_equipment_increase(self.acting, Stat::Bleed, self.kind)
        } else {
            st.bearer_mod(self.acting, Stat::Bleed, self.kind)
        };
        let against = self
            .bleed_target
            .map_or(0, |t| st.bleed_against_mod(self.acting, t));
        let ash = self
            .bleed_target
            .map_or(0, |t| st.seats[t.index()].ash.len() / 10) as i32;
        let enslaving: i32 = self
            .enslaving_bleed
            .iter()
            .map(|&m| st.ready_of_clan(self.seat, st.slave_clan(m)).count() as i32)
            .sum();
        let n = (st.base_bleed(self.acting) as i32
            + st.lasting_bleed(self.acting)
            + against
            + self.ash_tens_bleed as i32 * ash
            + enslaving
            + self.bleed_mods as i32
            + self
                .cardless_bonus
                .filter(|b| b.0 == self.acting)
                .map_or(0, |b| b.1 as i32)
            + self.all_bleed as i32
            + self.conditional_bonus(st, cards::Stat::Bleed, None)
            + bearer
            + st.printed_mod(self.acting, Stat::Bleed, self.printed_ctx(st, None))
            + granted)
            .max(0) as u8;
        n.saturating_sub(self.bleed_reduce)
    }

    /// Effective intercept of minion `m`'s attempt, a joint attempt's
    /// partner's added (Coterie Tactics; Perfect Paragon [PRE] among the
    /// layers). Not floored: at -1 it cannot block a 0-stealth action (Form
    /// of the Bat [pro], rules-qa 48.1).
    pub fn intercept_of(&self, st: &crate::state::GameState, m: MinionId) -> i32 {
        let joint = match (self.state, self.joint) {
            (ActionState::Attempt(x), Some(j)) if x == m => self.own_intercept(st, j),
            _ => 0,
        };
        self.own_intercept(st, m) + joint
    }

    /// Is `m` attempting to block, alone or as a joint attempt's second
    /// vampire?
    pub fn attempting(&self, m: MinionId) -> bool {
        match self.state {
            ActionState::Attempt(x) => x == m || self.joint == Some(m),
            _ => false,
        }
    }

    /// `m`'s own intercept, a joint attempt's partner aside.
    pub(crate) fn own_intercept(&self, st: &crate::state::GameState, m: MinionId) -> i32 {
        // Unleash Hell's Fury: "+2 intercept during that attempt".
        let fury = if matches!(
            st.minions[m.index()].kind,
            crate::state::MinionKind::Fury { .. }
        ) {
            2
        } else {
            0
        };
        let total = fury
            + Self::intercept_mods(st, m, st.minions[self.acting.index()].owner)
            + self.host_intercept(st, m)
            + self.given_intercept(m)
            + self
                .sect_intercept
                .iter()
                .filter(|&&(sect, _)| st.sect_of(m) == Some(sect))
                .map(|&(_, n)| n as i32)
                .sum::<i32>()
            + self.conditional_bonus(st, cards::Stat::Intercept, Some(m));
        // Gaël Pilet: never more than her cap.
        let cap = st.printed_mod(
            m,
            cards::Stat::InterceptCap,
            self.printed_ctx(st, Some(self.acting)),
        );
        if cap > 0 {
            total.min(cap)
        } else {
            total
        }
    }

    /// Is the one limited bleed increase used: by an unconditional one, or
    /// a conditional one whose condition holds now (a bonus lost to a
    /// change of target no longer counts, ANK 20211019-2)?
    pub fn limited_used(&self, st: &crate::state::GameState) -> bool {
        self.limited_bleed_used
            || self
                .conditional
                .iter()
                .any(|c| c.limited && self.condition_holds(st, c.seat, c.on, c.requires))
    }

    /// Do `requires` hold of minion `on` now, for `seat`'s card?
    pub fn condition_holds(
        &self,
        st: &crate::state::GameState,
        seat: SeatId,
        on: MinionId,
        requires: &[cards::Requirement],
    ) -> bool {
        requires
            .iter()
            .all(|&r| cards::holds_for_minion(r, st, seat, None, Some(self.acting), on, Some(self)))
    }

    /// The conditional bonuses to `stat` (of minion `to`, if given) whose
    /// condition holds now.
    pub fn conditional_bonus(
        &self,
        st: &crate::state::GameState,
        stat: cards::Stat,
        to: Option<MinionId>,
    ) -> i32 {
        self.conditional
            .iter()
            .filter(|c| c.stat == stat && to.is_none_or(|t| c.to == t))
            .filter(|c| self.condition_holds(st, c.seat, c.on, c.requires))
            .map(|c| c.n as i32)
            .sum()
    }

    /// Intercept given to `m` for the rest of the action.
    pub fn given_intercept(&self, m: MinionId) -> i32 {
        self.intercept_given
            .iter()
            .filter(|(g, _)| *g == m)
            .map(|(_, n)| *n as i32)
            .sum()
    }

    /// Intercept from cards in play keyed to the action: on `m` (Guardian
    /// Angel, Sport Bike), and on the acting minion against `m` (Stolen
    /// Police Cruiser).
    pub fn host_intercept(&self, st: &crate::state::GameState, m: MinionId) -> i32 {
        let owner = st.minions[m.index()].owner;
        let bleed_at_owner = self.kind == ActionKind::Bleed && self.bleed_target == Some(owner);
        // Directed at /Mithras/ or a Mithraic Mysteries card or member
        // (Mithraic Cultist).
        let at_mithraic = match self.target {
            Target::Minion(t) => st.is_mithraic(t),
            Target::Card(c) => {
                let name = crate::library::LIBRARY[st.cards[c.index()].card as usize].name;
                name == "Mithraeum, London, The" || name == "Mithraic Cultist"
            }
            _ => false,
        } && self.directed_seat(st).is_some();
        // Din of the Damned: an equipment's or conviction's intercept lost.
        let lost = |card: u16| self.no_gear_intercept && cards::equipment_or_conviction(card);
        let own: i32 = st
            .borne(m)
            .filter(|l| !lost(st.cards[l.source.index()].card))
            .filter_map(|l| match l.modifier {
                cards::Modifier::HostInterceptOnBleedAtYou(n) if bleed_at_owner => Some(n as i32),
                cards::Modifier::HostInterceptDirectedAtYou { n, who }
                    if self.directed_seats(st).contains(owner) && who.is(st, m) =>
                {
                    Some(n as i32)
                }
                cards::Modifier::HostInterceptVsMithraic(n) if at_mithraic => Some(n as i32),
                // Walks-With-Might: the acting vampire's clan read live.
                cards::Modifier::HostInterceptVsActingClan { n, clan }
                    if st.minions[self.acting.index()].is_vampire()
                        && st.minions[self.acting.index()].clan() == Some(clan) =>
                {
                    Some(n as i32)
                }
                // Any directed action, at anyone (Defender of the Haven).
                cards::Modifier::HostInterceptVsDirected(n) if self.directed_seat(st).is_some() => {
                    Some(n as i32)
                }
                cards::Modifier::HostInterceptVsVampires { n, who }
                    if st.minions[self.acting.index()].is_vampire() && who.is(st, m) =>
                {
                    Some(n as i32)
                }
                cards::Modifier::HostInterceptVsChosen(n)
                    if st.cards[l.source.index()].chosen.first() == Some(&self.acting) =>
                {
                    Some(n as i32)
                }
                // The played mode's Disciplines (rules-digest D29).
                cards::Modifier::HostInterceptOnActionsRequiring { disciplines, n }
                    if disciplines.iter().any(|d| self.requires_discipline(st, d)) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum();
        let against: i32 = st
            .borne(self.acting)
            .filter_map(|l| match l.modifier {
                // Read by the card's player (Orun's; rules-qa 109.50).
                cards::Modifier::YoungerInterceptAgainstBearer { n, who }
                    if (st.minions[m.index()].is_ally()
                        || st.younger_by(m, self.acting, st.cards[l.source.index()].owner))
                        && who.is(st, self.acting) =>
                {
                    Some(n as i32)
                }
                // "This acting vampire": an ally equipper gets nothing
                // (Bloodstone; rules-digest D16).
                cards::Modifier::ByInterceptVsBearer(n)
                    if st.cards[l.source.index()].by == Some(m)
                        && st.minions[m.index()].is_vampire() =>
                {
                    Some(n as i32)
                }
                // "Vampires with Auspex" (Soul Painting): any Methuselah's;
                // an ally none (rules-digest D16).
                cards::Modifier::VampiresInterceptVsBearer { n, who }
                    if st.minions[m.index()].is_vampire() && who.is(st, m) =>
                {
                    Some(n as i32)
                }
                cards::Modifier::SectInterceptWhileHostBleeds { sect, n }
                    if self.kind == ActionKind::Bleed
                        && st.minions[m.index()].is_vampire()
                        && st.sect_of(m) == Some(sect) =>
                {
                    Some(n as i32)
                }
                // Its bleed at the card's controller, read live (Sins of the
                // Cauchemar).
                cards::Modifier::ByInterceptVsBearerBleedingYou(n)
                    if st.cards[l.source.index()].by == Some(m)
                        && st.minions[m.index()].is_vampire()
                        && self.kind == ActionKind::Bleed
                        && self.bleed_target == Some(st.card_controller(l.source)) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum();
        let printed = st.printed_mod(m, Stat::Intercept, self.printed_ctx(st, Some(self.acting)));
        // Rutor, Gavrylo: the blocker the opponent read.
        let against = against
            + st.printed_mod(
                self.acting,
                Stat::InterceptAgainst,
                crate::state::PrintedCtx {
                    opponent: Some(m),
                    ..self.printed_ctx(st, Some(m))
                },
            );
        // The Unmasking: allies against a vampire, a Gehenna-immune one
        // included (LSJ 20081120-2).
        let unmasking: i32 =
            if st.minions[m.index()].is_ally() && st.minions[self.acting.index()].is_vampire() {
                st.in_play_layers()
                    .filter_map(|l| match l.modifier {
                        cards::Modifier::AlliesInterceptVsVampires(n) => Some(n as i32),
                        _ => None,
                    })
                    .sum()
            } else {
                0
            };
        // Illuminate: an imbued blocking a monster, +1 once, not with The
        // Unmasking's.
        let illuminate = i32::from(
            unmasking == 0
                && st.minions[m.index()].is_imbued()
                && st.is_monster(self.acting)
                && st
                    .in_play_layers()
                    .any(|l| l.modifier == cards::Modifier::ImbuedInterceptVsMonsters),
        );
        // Break the Code: imbued attempting to block monsters, -1.
        let break_the_code: i32 = if st.minions[m.index()].is_imbued() && st.is_monster(self.acting)
        {
            st.in_play_layers()
                .filter_map(|l| match l.modifier {
                    cards::Modifier::ImbuedInterceptVsMonstersMod(n) => Some(n as i32),
                    _ => None,
                })
                .sum()
        } else {
            0
        };
        let borne: i32 = st
            .bearer_mods(m, Stat::Intercept, self.bearer_kind(), self.card_hunt)
            .filter(|&(card, n)| n < 0 || !lost(card))
            .map(|(_, n)| n)
            .sum();
        // Communal Haven: Temple: an action targeting one of the
        // controller's vampires of the sect.
        let haven: i32 = if st.minions[m.index()].is_vampire() {
            st.in_play_layers()
                .filter_map(|l| match l.modifier {
                    cards::Modifier::OwnSectInterceptVsTargetingOwnSect { sect, n }
                        if owner == st.card_controller(l.source)
                            && st.sect_of(m) == Some(sect)
                            && self.target_minions().any(|t| {
                                st.minions[t.index()].is_vampire()
                                    && st.minions[t.index()].owner == owner
                                    && st.sect_of(t) == Some(sect)
                            }) =>
                    {
                        Some(n as i32)
                    }
                    _ => None,
                })
                .sum()
        } else {
            0
        };
        own + borne + against + printed + unmasking + illuminate + break_the_code + haven
    }

    /// "An action requiring an Anarch or making this vampire Anarch"
    /// (CrimethInc.): becoming Anarch (rules-qa 58.1); an action card
    /// requiring an Anarch or baron or making one (LSJ 20080603), recruit,
    /// employ and equip included (rules-qa 62.21), not a card fetched by it
    /// (LSJ 20100725, ANK 20180817); a granted action whose sect
    /// requirement names Anarch (Haqim's Law: Judgment; ANK 20250320).
    pub fn requires_anarch(&self, st: &crate::state::GameState) -> bool {
        use crate::library::Label;
        if self.kind == ActionKind::BecomeAnarch {
            return true;
        }
        // Charming Lobby's, not what it called (LSJ 20100725).
        if let Some(p) = self.lobby.or(self.card) {
            let labels = LIBRARY[p.card as usize].labels;
            return labels.contains(&Label::RequiresAnarch) || labels.contains(&Label::MakesAnarch);
        }
        if let (Some(src), Some(ab)) = (self.source, self.ability) {
            let mode = src.mode(st, ab);
            // The equip of a card requiring an Anarch (Delivery Truck;
            // rules-qa 62.21).
            let stored = self.equipped_stored.or_else(|| {
                mode.effects.iter().find_map(|e| match e {
                    Effect::EquipStored(i) => st.cards[src.card().index()]
                        .stored
                        .to_cards()
                        .get(*i as usize)
                        .copied(),
                    _ => None,
                })
            });
            return stored.is_some_and(|k| LIBRARY[k as usize].labels.contains(&Label::RequiresAnarch))
                || mode.requires.iter().any(|r| {
                    matches!(r, cards::Requirement::ActorSectIn(s) if s.contains(&crate::crypt::Sect::Anarch))
                });
        }
        false
    }

    /// The minion the action targets, if any (a torpid vampire rescued or
    /// diablerised, a granted action's minion target).
    pub fn target_minion(&self) -> Option<MinionId> {
        match (self.kind, self.target) {
            (ActionKind::Rescue | ActionKind::Diablerie | ActionKind::RedListHunt, _) => {
                self.torpor_target
            }
            (_, Target::Minion(m)) => Some(m),
            _ => None,
        }
    }

    /// The card in play the action targets: its card target, or the card a
    /// granted burn or steal of it is of ("Vampires can steal this
    /// location": Detect Authority, Salt of Thoth read it).
    pub fn target_card(&self) -> Option<CardId> {
        match (self.kind, self.target, self.source) {
            (_, Target::Card(c), _) => Some(c),
            (ActionKind::BurnCard | ActionKind::StealCard, _, Some(s)) => Some(s.card()),
            _ => None,
        }
    }

    /// Is the action aimed at `m` or at a card on it: a minion it targets,
    /// a card on `m` it targets, burns or steals (Rabbat).
    pub fn aims_at(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        let on = |c: CardId| st.cards[c.index()].host == Some(m);
        let at = |t: Target| match t {
            Target::Minion(t) => t == m,
            Target::Card(c) => on(c),
            _ => false,
        };
        self.target_minions().any(|t| t == m)
            || at(self.target)
            || self.card.is_some_and(|p| at(p.target))
            || matches!(self.kind, ActionKind::BurnCard | ActionKind::StealCard)
                && self.source.is_some_and(|s| on(s.card()))
    }

    /// Every minion the action targets, a second target too (Taunt the
    /// Caged Beast).
    pub fn target_minions(&self) -> impl Iterator<Item = MinionId> {
        self.target_minion().into_iter().chain(self.second_target())
    }

    /// An action directed at every other Methuselah: their hands
    /// (Vaticination), their vampires (Sowing Dissension), their crypts
    /// (Petra Resonance; PIB 20150821).
    fn at_every_methuselah(&self) -> bool {
        self.card_effects().iter().any(|e| {
            matches!(
                e,
                Effect::DiscardFromAllHands
                    | Effect::ShowHandButOne { every: true }
                    | Effect::EachOtherDiscardsAtRandom(_)
                    | Effect::EachOtherLocksYoungerVampire
                    | Effect::PetraResonance
            )
        })
    }

    /// Augur: looking at the predator's and the prey's hands targets them
    /// (owner, rules-qa 102.11).
    fn at_neighbor_hands(&self) -> bool {
        self.card_effects().contains(&Effect::PeekNeighborHands)
    }

    /// `m`'s latest action modifier resolved this action played requiring
    /// Discipline `d`: its card and copy.
    pub fn resolved_modifier(&self, m: MinionId, d: &str) -> Option<(u16, crate::copies::CopyId)> {
        self.resolved_modifiers
            .iter()
            .rev()
            .find(|&&(by, card, _, mode)| by == m && cards::played_tags_require(card, mode, d))
            .map(|&(_, card, copy, _)| (card, copy))
    }

    /// The action's card, entered play as it resolved and still there.
    pub fn card_in_play(&self, st: &crate::state::GameState) -> Option<crate::state::CardId> {
        let p = self.card.filter(|_| self.card_entered_play)?;
        st.cards
            .iter()
            .position(|c| c.card == p.card && *c.copy == *p.copy && c.present() && !c.effect_only)
            .map(|i| crate::state::CardId(i as u32))
    }

    /// Does the action require Discipline `d` (`action_requires_discipline`)?
    pub fn requires_discipline(&self, st: &crate::state::GameState, d: &str) -> bool {
        action_requires_discipline(
            st,
            self.card.map(|p| (p.card, p.mode)),
            self.source.zip(self.ability),
            d,
        )
    }

    /// An action to put a vampire or a ghoul in play, or to add counters
    /// to an uncontrolled vampire, conditionally too (Blood Cult Awareness
    /// Network; LSJ 20060414: Feast of the Soul's Secrets).
    pub fn makes_vampires(&self, st: &crate::state::GameState) -> bool {
        fn adds(e: &Effect) -> bool {
            match e {
                Effect::IfBleedSuccessful(es) => es.iter().any(adds),
                Effect::CountersToUncontrolledTarget
                | Effect::CountersXToUncontrolledTarget
                | Effect::BloodToUncontrolledTarget(_)
                | Effect::UncontrolledSourceBloodToTarget(_)
                | Effect::LockHeldForUncontrolledBloodX(_)
                | Effect::PoolToUncontrolledTarget(_)
                | Effect::HostBloodToUncontrolledTarget(_)
                | Effect::MoveBloodXToUncontrolledTarget
                | Effect::BankBloodAmongUncontrolled { .. }
                | Effect::DistributeToUncontrolled { .. }
                | Effect::BloodToUncontrolledCircle
                | Effect::BloodToEachUncontrolledOfSect(..)
                | Effect::AnarchControllerMayBloodToUncontrolled(_)
                | Effect::GhoulFromLibraryTop(_)
                | Effect::SearchPutInPlayUpToX { vampire: true }
                | Effect::BecomesVampire { .. }
                | Effect::FledglingFromNamedMaster
                | Effect::HeldVampireBecomesGargoyle => true,
                _ => false,
            }
        }
        let effects = self.mode_effects(st);
        // Call the Great Beast: the action putting its 11th counter (LSJ
        // 20060815), the card's own from an 11-capacity Baali.
        let beast = effects.contains(&Effect::GreatBeastAtEleven)
            && match self.source {
                Some(cards::AbilitySource::Card(c)) => st.cards[c.index()].counters + 1 >= 11,
                _ => st.capacity_of(self.acting).unwrap_or(0) >= 11,
            };
        let ghoul = matches!(self.kind, ActionKind::Employ | ActionKind::Recruit)
            && self.card.is_some_and(|p| {
                LIBRARY[p.card as usize]
                    .labels
                    .contains(&crate::library::Label::Ghoul)
            });
        beast || ghoul || effects.iter().any(adds)
    }

    /// The effects of the action's card mode or granting ability.
    pub(crate) fn mode_effects(&self, st: &crate::state::GameState) -> &'static [Effect] {
        match (&self.card, self.source, self.ability) {
            (Some(p), _, _) => {
                cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects)
            }
            (None, Some(src), Some(ab)) => src.mode(st, ab).effects,
            _ => &[][..],
        }
    }

    /// An employ action: a retainer's own, or an action card's employ
    /// (Jack of Both Sides: TOM 19960130), not one ignoring requirements
    /// (Biothaumaturgic Experiment: ANK 20180817).
    pub fn is_employ_action(&self, st: &crate::state::GameState) -> bool {
        let ignoring = self.card.is_some_and(|p| {
            cards::lookup(p.card).is_some_and(|d| {
                matches!(
                    d.modes[p.mode as usize].terms,
                    Some(cards::Terms::EmployFromHandIgnoring(_))
                )
            })
        });
        self.kind == ActionKind::Employ
            || (!ignoring && self.mode_effects(st).contains(&Effect::EmployNamed))
            || self
                .mode_effects(st)
                .iter()
                .any(|e| matches!(e, Effect::SearchEmploy { .. } | Effect::EmployFromOwnAsh(_)))
    }

    /// An action card recruiting the ally it finds (The Summoning [PRE];
    /// TOM 19960130).
    pub fn is_search_recruit(&self, st: &crate::state::GameState) -> bool {
        self.mode_effects(st).contains(&Effect::SearchRecruit)
    }

    /// An equip action (rules-digest §3.7, rules-qa 78.28): an equip from
    /// hand or of an equipment found (Vast Wealth), a take from another
    /// minion (LSJ 20060222, ANK 20170326), or an action whose card or
    /// granted ability searches the library and equips (Magic of the Smith;
    /// Michael Harris, Dark Web Procurer: TOM 19960130).
    pub fn is_equip_action(&self, st: &crate::state::GameState) -> bool {
        let effects = self.mode_effects(st);
        matches!(
            self.kind,
            ActionKind::Equip | ActionKind::EquipFound | ActionKind::EquipFrom
        ) || effects.iter().any(|e| {
            matches!(
                e,
                Effect::SearchEquip(_) | Effect::SearchEquipFree(_) | Effect::EquipNamed
            )
        })
    }

    /// The equipment the acting minion got by this action, still on it:
    /// equipped in it (from hand, a store) or taken from another minion,
    /// not pinned (Eye of Hazimel) nor a location (LSJ 20020211).
    pub fn gotten_equipment(&self, st: &crate::state::GameState) -> Vec<CardId> {
        st.equipment_on(self.acting)
            .into_iter()
            .filter(|&c| {
                !st.pinned(c)
                    && (st.cards[c.index()].entered_action == st.action_serial
                        || self.taken.contains(&c))
            })
            .collect()
    }

    /// The action card's mode effects, for those read where they bite
    /// (Night Moves' pool cap, Rumble's end).
    pub fn card_effects(&self) -> &'static [Effect] {
        self.card.as_ref().map_or(&[][..], |p| {
            cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects)
        })
    }

    /// The minion the action's resolution begins a combat with ("enter
    /// combat with a minion", a card's or a granted action's), if any.
    pub fn combat_target(&self, st: &crate::state::GameState) -> Option<MinionId> {
        if self.kind == ActionKind::RedListHunt {
            return self.torpor_target;
        }
        let (effects, target) = match (&self.card, self.source, self.ability) {
            (Some(p), _, _) => (
                cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects),
                p.target,
            ),
            (None, Some(src), Some(ab)) => (src.mode(st, ab).effects, self.target),
            _ => return None,
        };
        match target {
            Target::Minion(m) if effects.contains(&Effect::EnterCombatWithTarget) => Some(m),
            _ => None,
        }
    }

    /// The Methuselah a directed action is directed at, if any.
    pub fn directed_seat(&self, st: &crate::state::GameState) -> Option<SeatId> {
        // Vaticination: directed; the prey stands for the Methuselahs it is
        // at (`directed_seats`).
        if self.at_every_methuselah() || self.at_neighbor_hands() {
            let prey = st.prey(self.seat);
            return (prey != self.seat).then_some(prey);
        }
        if self.card_effects().contains(&Effect::UndirectedAction) {
            return None;
        }
        match self.kind {
            ActionKind::Bleed => self.bleed_target,
            ActionKind::Rescue | ActionKind::Diablerie | ActionKind::RedListHunt => {
                let t = self.torpor_target.expect("torpor target");
                let owner = st.minions[t.index()].owner;
                (owner != self.seat).then_some(owner)
            }
            ActionKind::BurnCard | ActionKind::StealCard => {
                let controller = st.card_controller(self.source.expect("source").card());
                (controller != self.seat).then_some(controller)
            }
            // Charnas the Imp, Bloodstone, put on another Methuselah's
            // minion; Incriminating Videotape, choosing one.
            ActionKind::Employ | ActionKind::Equip
                if self.kind == ActionKind::Employ || equip_at_target(self.card_effects()) =>
            {
                match self.card.map(|p| p.target) {
                    Some(Target::Minion(m)) => {
                        let controller = st.minions[m.index()].owner;
                        (controller != self.seat).then_some(controller)
                    }
                    _ => None,
                }
            }
            ActionKind::Ability
                if self.source.zip(self.ability).is_some_and(|(s, ab)| {
                    s.mode(st, ab)
                        .effects
                        .contains(&Effect::DirectedAtSourceController)
                }) =>
            {
                let controller = st.card_controller(self.source.expect("source").card());
                (controller != self.seat).then_some(controller)
            }
            // Bloodlust, Command the Legion, Condemn the Sins of the Father,
            // Poison the Well of Life [QUI]: the first other Methuselah
            // reached, clockwise.
            ActionKind::Card if !self.picked_seats(st).is_empty() => {
                self.picked_seats(st).first().copied()
            }
            ActionKind::Ability | ActionKind::Card => match self.target {
                Target::Minion(m) => {
                    let controller = st.minions[m.index()].owner;
                    (controller != self.seat).then_some(controller)
                }
                Target::Seat(s) => (s != self.seat).then_some(s),
                Target::Card(c) => {
                    let controller = st.card_controller(c);
                    (controller != self.seat).then_some(controller)
                }
                Target::None | Target::Uncontrolled(_) => None,
            },
            _ => None,
        }
    }

    /// The Methuselahs the action is directed at: one, or two for an
    /// action with a second target (Taunt the Caged Beast [ANI]); every
    /// other (Vaticination), the predator beside (Augur), or each one an
    /// action card's picks reach (`picked_seats`: Bloodlust).
    pub fn directed_seats(&self, st: &crate::state::GameState) -> crate::ids::SeatSet {
        // Vaticination: at every other Methuselah, each hand its target
        // (rules-qa 17.2, 80.35).
        if self.at_every_methuselah() {
            return (0..st.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| s != self.seat && !st.seats[s.index()].ousted)
                .fold(crate::ids::SeatSet::EMPTY, crate::ids::SeatSet::with);
        }
        let set = self
            .directed_seat(st)
            .map_or(crate::ids::SeatSet::EMPTY, crate::ids::SeatSet::single);
        if self.at_neighbor_hands() {
            let predator = st.predator(self.seat);
            return if predator == self.seat {
                set
            } else {
                set.with(predator)
            };
        }
        let set = self
            .picked_seats(st)
            .into_iter()
            .fold(set, crate::ids::SeatSet::with);
        // Mehemet: at the vampire's controller too (PIB 20110929).
        let set = match (self.source, self.ability, self.target) {
            (Some(src), Some(ab), Target::Card(c))
                if self.card.is_none()
                    && src
                        .mode(st, ab)
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::TargetCardHostBurnsBlood(_))) =>
            {
                match st.cards[c.index()]
                    .host
                    .map(|h| st.minions[h.index()].owner)
                {
                    Some(o) if o != self.seat => set.with(o),
                    _ => set,
                }
            }
            _ => set,
        };
        match self.second_directed_seat(st) {
            Some(s) => set.with(s),
            None => set,
        }
    }

    /// The other Methuselahs controlling an action card's picks (Bloodlust,
    /// Command the Legion; rules-digest D12, D19), a younger vampire of its
    /// chosen clan (Condemn the Sins of the Father: RTR 20081119, ANK
    /// 20180917), a card it burns (Poison the Well of Life [QUI], as Wave of
    /// Insanity's LSJ 20080809-1), the cards it takes (Shepherd's Innocence) or
    /// the uncontrolled region its blood comes from (Undue Influence), read
    /// live, clockwise from the acting one.
    fn picked_seats(&self, st: &crate::state::GameState) -> Vec<SeatId> {
        let Some(play) = self.card.as_ref() else {
            return Vec::new();
        };
        // Wave of Insanity [DEM]: every other controller of an ally.
        if self.card_effects().contains(&Effect::LockAllAllies) {
            return st
                .clockwise_from(self.seat)
                .into_iter()
                .filter(|&s| {
                    s != self.seat && st.minions_of(s).any(|m| st.minions[m.index()].is_ally())
                })
                .collect();
        }
        if let Some(label) = self.card_effects().iter().find_map(|e| match *e {
            Effect::BurnOthersInPlayLabeled(label) => Some(label),
            _ => None,
        }) {
            return st
                .clockwise_from(self.seat)
                .into_iter()
                .filter(|&s| {
                    s != self.seat
                        && st.cards.iter().enumerate().any(|(i, c)| {
                            c.present()
                                && !c.effect_only
                                && LIBRARY[c.card as usize].labels.contains(&label)
                                && st.card_controller(CardId(i as u32)) == s
                        })
                })
                .collect();
        }
        // Undue Influence [chi]: the region its blood comes from; Memory's
        // Fading Glimpse: the prey's slot named.
        if matches!(
            terms_of(play),
            Some(cards::Terms::UncontrolledSourceAny | cards::Terms::PreySlot)
        ) {
            return play
                .ash
                .map(|(s, _)| s)
                .filter(|&s| s != self.seat)
                .into_iter()
                .collect();
        }
        // Shepherd's Innocence [ANI]: every other controller of a card
        // requiring the Discipline (RBK who-may-attempt-to-block).
        if let Some(d) = self.card_effects().iter().find_map(|e| match *e {
            Effect::TakeControlOfAllRequiring(d) => Some(d),
            _ => None,
        }) {
            let filter = cards::CardFilter::Discipline(d);
            return st
                .clockwise_from(self.seat)
                .into_iter()
                .filter(|&s| {
                    s != self.seat
                        && st.cards.iter().enumerate().any(|(i, c)| {
                            c.present()
                                && !c.effect_only
                                && filter.matches(c.card)
                                && st.card_controller(CardId(i as u32)) == s
                        })
                })
                .collect();
        }
        let terms = cards::lookup(play.card).and_then(|d| d.modes[play.mode as usize].terms);
        let minions: Vec<MinionId> = match terms {
            Some(cards::Terms::XMinionPicks { .. } | cards::Terms::MinionPicks { .. }) => play
                .picks
                .iter()
                .flatten()
                .copied()
                .filter(|m| st.minions[m.index()].present())
                .collect(),
            Some(cards::Terms::ChooseYoungerClan) => play
                .clan
                .map(|k| st.younger_of_clan(k, self.acting, self.seat))
                .unwrap_or_default(),
            // Shadow of Taint: the card's destination (rules-digest D12).
            Some(cards::Terms::CardDestination(_)) => play
                .chosen
                .into_iter()
                .filter(|m| st.minions[m.index()].present())
                .collect(),
            _ => return Vec::new(),
        };
        st.clockwise_from(self.seat)
            .into_iter()
            .filter(|&s| s != self.seat && minions.iter().any(|m| st.minions[m.index()].owner == s))
            .collect()
    }

    /// The action's second target, if any: Taunt the Caged Beast [ANI]'s
    /// predator's vampire, the action directed at both (rules-qa 71.21).
    pub fn second_target(&self) -> Option<MinionId> {
        second_target_of(self.card.as_ref())
    }

    /// The Methuselah the second target makes the action directed at too.
    pub fn second_directed_seat(&self, st: &crate::state::GameState) -> Option<SeatId> {
        self.second_target()
            .map(|m| st.minions[m.index()].owner)
            .filter(|&s| s != self.seat)
    }

    /// The acting vampire's printed burn for intercept open to `m`
    /// attempting to block (DeSalle), not used yet this action.
    pub fn printed_burn_open(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        !self.printed_burned.contains(&m)
            && st.printed_in_play(cards::Stat::AttemptingBurnsForIntercept)
            && st.printed_mod(
                self.acting,
                cards::Stat::AttemptingBurnsForIntercept,
                self.printed_ctx(st, Some(m)),
            ) > 0
    }

    /// What a printed modifier reads of this action (`GameState::printed_mod`).
    pub fn printed_ctx(
        &self,
        st: &crate::state::GameState,
        opponent: Option<MinionId>,
    ) -> crate::state::PrintedCtx {
        crate::state::PrintedCtx {
            kind: Some(self.kind),
            card_hunt: self.card_hunt,
            directed: Some(self.directed_seat(st).is_some()),
            opponent,
            card: None,
            target: self.directed_seat(st),
            targets: self.directed_seats(st),
            reacting: false,
            round: 0,
            own_printed: self.source == Some(cards::AbilitySource::Vampire(self.acting)),
            equip_weapon: self.kind == ActionKind::Equip
                && self.card.is_some_and(|p| {
                    crate::library::LIBRARY[p.card as usize]
                        .labels
                        .contains(&crate::library::Label::Weapon)
                }),
            equip_action: self.is_equip_action(st),
            employ_action: self.is_employ_action(st),
            recruit_action: self.is_search_recruit(st),
            enters_combat: self.combat_target(st).is_some(),
            puts_vampire_in_play: cards::puts_vampire_in_play(self.mode_effects(st)),
            target_card: match self.target {
                Target::Card(c) => Some(st.cards[c.index()].card),
                _ => None,
            },
            burned_card: burned_card(self.mode_effects(st), self.target, self.source),
            calling: None,
            referendum_title: None,
            target_minions: [self.target_minion(), self.second_target()],
            master_phase_of: None,
            action_card: self.card.map(|p| (p.card, p.mode)),
            action_ability: self.source.zip(self.ability),
            entrant: &[],
        }
    }

    /// Sum of the action's intercept layers applying to `m`: the acting
    /// side's own cards, their "younger" read by its player `by` (Orun's).
    pub fn intercept_mods(st: &crate::state::GameState, m: MinionId, by: SeatId) -> i32 {
        st.layers
            .iter()
            .filter(|l| st.layer_active(l))
            .filter_map(|l| match l.modifier {
                cards::Modifier::InterceptMod { younger_than, n }
                    if st.ally_or_younger(m, younger_than, by) =>
                {
                    Some(n as i32)
                }
                // An ally actor has no capacity: allies only.
                cards::Modifier::InterceptModYoungerThan { than, n }
                    if st.ally_or_younger(m, st.capacity_by(than, by).unwrap_or(0), by) =>
                {
                    Some(n as i32)
                }
                cards::Modifier::InterceptModWithout { without, n }
                    if !without.iter().any(|d| st.has_discipline(m, d)) =>
                {
                    Some(n as i32)
                }
                cards::Modifier::InterceptModFor {
                    disciplines,
                    subtypes,
                    n,
                } if (st.minions[m.index()].is_vampire()
                    && disciplines.iter().any(|d| st.has_discipline(m, d)))
                    || st.ally_of(m, subtypes) =>
                {
                    Some(n as i32)
                }
                cards::Modifier::CorruptedInterceptMod(n)
                    if !st.minions[m.index()].corruption.is_empty() =>
                {
                    Some(n as i32)
                }
                cards::Modifier::MonsterInterceptMod(n) if st.is_monster(m) => Some(n as i32),
                cards::Modifier::InterceptModVampiresBelow { capacity, n }
                    if st.minions[m.index()].is_vampire()
                        && st.capacity_by(m, by).is_some_and(|c| c < capacity) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum()
    }

    /// The effective intercept of the current attempt, if any.
    pub fn attempt_intercept(&self, st: &crate::state::GameState) -> i32 {
        match self.state {
            ActionState::Attempt(m) => self.intercept_of(st, m),
            _ => 0,
        }
    }

    /// The minion the action is directed at, if any: the vampire in
    /// torpor rescued or diablerised, or a granted action's minion target.
    /// A card on a minion targets that card only, not its host (rulebook
    /// "Target").
    pub fn directed_minion(&self) -> Option<MinionId> {
        match (self.torpor_target, self.target) {
            (Some(t), _) | (None, Target::Minion(t)) => Some(t),
            _ => None,
        }
    }

    /// Would `m`'s attempt, `seat`'s, be a change of blocker: another of
    /// its minions attempting now, whose attempt fails then (rules-qa
    /// 48.3, 114.1)? Only while that attempt is short of the stealth: an
    /// offer pruning (114.2).
    pub(crate) fn changes_blocker(
        &self,
        st: &crate::state::GameState,
        seat: SeatId,
        m: MinionId,
    ) -> bool {
        matches!(self.state, ActionState::Attempt(x)
            if x != m
                && st.minions[x.index()].owner == seat
                && self.stealth(st) > self.intercept_of(st, x))
    }

    /// Does a card's forced attempt by `m`, `seat`'s, begin now: no attempt
    /// under way, or a change of blocker?
    pub(super) fn begins_attempt(
        &self,
        st: &crate::state::GameState,
        seat: SeatId,
        m: MinionId,
    ) -> bool {
        self.state == ActionState::Open || self.changes_blocker(st, seat, m)
    }

    /// `m` attempts to block. Another blocker instead (rules-qa 48.3): the
    /// attempt under way fails, as at its closure, not offered again alike
    /// (rules-qa 48.6).
    pub(super) fn attempt(&mut self, st: &crate::state::GameState, m: MinionId) {
        if let ActionState::Attempt(x) = self.state {
            self.record_failed_with_joint(st, x, false);
        }
        self.joint = None;
        self.state = ActionState::Attempt(m);
    }

    /// `m`'s attempt failed (`record_failed`), a joint attempt's partner
    /// with it.
    pub(super) fn record_failed_with_joint(
        &mut self,
        st: &crate::state::GameState,
        m: MinionId,
        barred: bool,
    ) {
        self.record_failed(st, m, barred);
        if let Some(j) = self.joint.take() {
            self.record_failed(st, j, barred);
        }
    }

    /// `m`'s block attempt failed, not offered again alike (rules-qa 48.6);
    /// `barred`, it cannot attempt to block this action again at all (Forced
    /// Confessional, Enchanting Gaze).
    pub(super) fn record_failed(
        &mut self,
        st: &crate::state::GameState,
        m: MinionId,
        barred: bool,
    ) {
        if self.bond == Some(m) {
            self.bond_failed = true;
        }
        // A barred attempt failed too (Gracis Nostinus, Gwyedd).
        if barred {
            self.barred_blockers.push(m);
        }
        let print = self.attempt_print(st, m);
        self.failed_attempts.push((m, print));
        if self.lock_failed {
            self.failed_blockers.push(m);
        }
    }

    /// The pending block attempt fails (`record_failed`) by an effect or a
    /// lock, not short of the stealth: the impulse back to the acting
    /// Methuselah, as after a play (rules-qa 1.2).
    pub(super) fn attempt_failed(&mut self, st: &crate::state::GameState, barred: bool) {
        let ActionState::Attempt(m) = self.state else {
            return;
        };
        self.record_failed_with_joint(st, m, barred);
        self.state = ActionState::Open;
        self.fresh_window();
    }

    /// `m` may attempt to block the action though locked, not woken (No
    /// Secrets From the Magaji: against a vampire).
    pub(super) fn blocks_locked(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        st.minions[self.acting.index()].is_vampire()
            && st.borne(m).any(|l| {
                matches!(l.modifier, cards::Modifier::HostBlocksVampiresLocked(who) if who.is(st, m))
            })
    }

    /// `attempt_failed`, not barred, from outside the action's flow.
    pub(crate) fn fail_attempt(&mut self, st: &crate::state::GameState) {
        self.attempt_failed(st, false);
    }

    pub(crate) fn fresh_window(&mut self) {
        self.window = OrderedWindow::new(self.order.clone());
    }

    /// The attempt under way is short of the stealth and its Methuselah
    /// passed since the last play: it declines unless the table helps it
    /// before the round ends (rules-qa 82.1).
    pub fn declining(&self, st: &crate::state::GameState) -> bool {
        let ActionState::Attempt(m) = self.state else {
            return false;
        };
        self.intercept_of(st, m) < self.stealth(st)
            && self.window.passed(st.minions[m.index()].owner)
    }
}
