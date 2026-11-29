//! Actions: announcement, the block loop (rulebook states A/B/C, rules-qa
//! 1.3), block resolution, the after-combat window and resolution. The
//! action context lives on the engine so card plays resolving can modify it.

use crate::cards::families::{Family, Granted};
use crate::cards::{self, Effect, Hook, Limit, PlayCtx, Requirement, Scope, Stat, Target, Window};
use crate::combat::Bank;
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Cause;
use crate::plays::{By, HookAt};
use crate::referendum::RefKind;
use crate::state::{ActionId, CardId, CardInPlay, Release, TimedStat};
use crate::window::OrderedWindow;

/// What a minion phase waits for before it may end (`Engine::dues`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// A vampire that must hunt first (rules-qa 17.2).
    Hunt(MinionId),
    /// A minion's mandatory action, printed (Elen Kamjian) or a card's on
    /// it (Lunatic Eruption).
    Action(MinionId),
    /// A card taking control of its host this phase (Puppet Master).
    TakeControl(CardId),
    /// A vampire that must bleed (Chain of Command).
    Bleed(MinionId),
}

/// Does the card's first mode carry requirement `r`?
fn lib_requires(card: u16, r: cards::Requirement) -> bool {
    cards::lookup(card).is_some_and(|d| d.modes.first().is_some_and(|m| m.requires.contains(&r)))
}

/// An equipment card the engine can put in play (it has a definition).
fn is_equipment(card: u16) -> bool {
    LIBRARY[card as usize]
        .types
        .contains(&crate::library::CardType::Equipment)
        && cards::lookup(card).is_some()
}

/// The play context of an equipment found in the library and equipped on
/// `acting` (its only mode).
pub(crate) fn found_play(
    seat: SeatId,
    acting: MinionId,
    card: u16,
    copy: crate::copies::CopyId,
) -> PlayCtx {
    PlayCtx {
        copy: crate::copies::Untracked(copy),
        ..PlayCtx::new(seat, card, 0, Some(acting), Target::Minion(acting), 0)
    }
}

/// What a cost reduction takes off (`Engine::discount_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Off {
    /// Blood or pool: the pool if the cost has any (`plays::reduce`).
    Either,
    Blood,
    /// Its counters, as the cost is paid (`Engine::reduced`).
    Counters,
}

/// What becomes of a reduction's card as the cost is paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    Lock,
    Burned,
    Kept,
    /// The ally that is the card locks (Eccentric Billionaire).
    LockBody,
}

/// How an action ended (owner, 2026-09-04): *fizzled* is successful but
/// without effect, its cost unpayable at resolution; failed: Archon
/// Investigation's "not successful".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Blocked,
    Failed,
    Successful,
    Fizzled,
}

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
    /// Dirty Little Secrets played: a library card burned per pool the
    /// bleed's target loses to it, for each.
    pub library_per_pool_lost: u8,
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
                    // The printed "+1 bleed" of the granted bleed (Elen Kamjian).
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
                cards::Modifier::HostInterceptDirectedAtYou(n)
                    if self.directed_seats(st).contains(owner) =>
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
    fn mode_effects(&self, st: &crate::state::GameState) -> &'static [Effect] {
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
    fn begins_attempt(&self, st: &crate::state::GameState, seat: SeatId, m: MinionId) -> bool {
        self.state == ActionState::Open || self.changes_blocker(st, seat, m)
    }

    /// `m` attempts to block. Another blocker instead (rules-qa 48.3): the
    /// attempt under way fails, as at its closure, not offered again alike
    /// (rules-qa 48.6).
    fn attempt(&mut self, st: &crate::state::GameState, m: MinionId) {
        if let ActionState::Attempt(x) = self.state {
            self.record_failed_with_joint(st, x, false);
        }
        self.joint = None;
        self.state = ActionState::Attempt(m);
    }

    /// `m`'s attempt failed (`record_failed`), a joint attempt's partner
    /// with it.
    fn record_failed_with_joint(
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
    fn record_failed(&mut self, st: &crate::state::GameState, m: MinionId, barred: bool) {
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
    fn attempt_failed(&mut self, st: &crate::state::GameState, barred: bool) {
        let ActionState::Attempt(m) = self.state else {
            return;
        };
        self.record_failed_with_joint(st, m, barred);
        self.state = ActionState::Open;
        self.fresh_window();
    }

    /// `m` may attempt to block the action though locked, not woken (No
    /// Secrets From the Magaji: against a vampire).
    fn blocks_locked(&self, st: &crate::state::GameState, m: MinionId) -> bool {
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

/// The stealth an action card, a granted action or an equipment prints ("+1
/// stealth action"); the rulebook's +1 applies to political action cards and
/// the undirected rulebook actions (rules-qa 6.2).
pub(crate) fn printed_stealth(effects: &[Effect]) -> u8 {
    effects
        .iter()
        .map(|e| match e {
            Effect::AddStealth(n) => *n,
            _ => 0,
        })
        .sum()
}

impl Engine {
    /// Announce an action (rulebook "Detailed action flow"): lock the acting
    /// minion, compute base stealth and the block-eligible seats, open the
    /// as-announced window. Card actions arrive with their play context.
    pub(crate) fn declare_action(
        &mut self,
        minion: MinionId,
        kind: ActionKind,
        torpor_target: Option<MinionId>,
        card: Option<PlayCtx>,
        source: Option<cards::AbilitySource>,
    ) {
        for v in &mut self.state.minions {
            v.blood_lost_action.0 = 0;
        }
        let owner = self.state.minions[minion.index()].owner;
        // A printed mandatory action (advanced rules §3.9, rules-qa 32.10):
        // Massassi's Honor's hand-off, Chain of Command's or Spirit
        // Marionette's bleed (an ability's own: `use_ability`).
        let st = &self.state;
        let forced = st
            .handed_off
            .0
            .iter()
            .any(|h| h.minion == minion && !h.begun && st.cards[h.card.index()].present())
            || kind == ActionKind::Bleed
                && (st
                    .forced_bleeds
                    .0
                    .iter()
                    .any(|&(m, by)| m == minion && by == owner)
                    || st
                        .commands
                        .iter()
                        .any(|c| c.seat == owner && !c.done && c.members.contains(&minion)));
        self.state.forced_bleeds.0.retain(|&(m, _)| m != minion);
        let cardless = self
            .state
            .cardless_bleeds
            .0
            .iter()
            .position(|e| e.0 == minion)
            .map(|i| self.state.cardless_bleeds.0.remove(i))
            .filter(|_| kind == ActionKind::Bleed && card.is_none() && source.is_none());
        self.profiles[owner.index()].add(crate::profile::Count::Actions, 1);
        // Massassi's Honor: the handed-off action declared.
        for h in &mut self.state.handed_off.0 {
            if h.minion == minion {
                h.begun = true;
            }
        }
        // Hay Ride's play from the ash heap: this action, taken or not.
        self.state.seats[owner.index()].next_from_ash = crate::state::SparseOption(None);
        // Marlena "does not lock when performing a recruit ally action".
        let unlocked_recruit = kind == ActionKind::Recruit
            && self.state.printed_mod(
                minion,
                Stat::RecruitsUnlockedOncePerTurn,
                crate::state::PrintedCtx::default(),
            ) > 0;
        if !unlocked_recruit {
            self.state.minions[minion.index()].locked = true;
        }
        if kind == ActionKind::Recruit {
            self.state.minions[minion.index()].recruited_ally_this_turn = true;
        }
        self.state.action_serial += 1;
        self.state.corruption_burned.clear();
        self.state.acting = Some(minion);
        if kind == ActionKind::Hunt {
            self.state.minions[minion.index()].hunted = true;
        }
        self.state.action_vps = self.state.seats.iter().map(|s| s.half_vps).collect();
        // "When the action is announced, … lock X Orun" (Brutal Influence).
        if let Some(p) = card {
            let def = cards::lookup(p.card).expect("definition");
            for &e in def.modes[p.mode as usize].effects {
                if let Effect::LockActorHeldX(h) = e {
                    self.lock_held(minion, h, p.x, None);
                }
            }
        }
        self.state.phase_actions = self.state.phase_actions.saturating_add(1);
        // Lock: an ally burning its last life is burned, its action
        // announced (as a block's attempt, rules-qa 41.4).
        if self.burn_to_attempt(minion) {
            let v = &self.state.minions[minion.index()];
            if v.is_ally() && v.blood == 0 {
                self.lifeless(minion);
            }
        }
        // The acting minion's controller: the active Methuselah, or another
        // one's vampire taking an action in their phase (Enkil Cog).
        let seat = self.state.minions[minion.index()].owner;
        self.state.seats[seat.index()].acted_this_turn = true;
        self.state.minions[minion.index()].attempted_this_turn = true;
        let own_target = torpor_target.map(|t| self.state.minions[t.index()].owner == seat);
        // Donatello Giovanni: the chosen vampire attempting to bleed moves
        // 1 blood to him, each attempt (rules-qa 67.3).
        if kind == ActionKind::Bleed {
            let marks: Vec<MinionId> = self
                .state
                .unlock_marks
                .iter()
                .filter(|&&(k, c, _)| (k, c) == (crate::state::UnlockMark::BleedToll, minion))
                .map(|&(_, _, d)| d)
                .collect();
            for d in marks {
                if self.state.minions[d.index()].present()
                    && self.state.minions[minion.index()].blood > 0
                {
                    let mark = Cause::Effect(crate::notes::Source::Minion(d));
                    self.caused(mark, |e| {
                        e.state.lose_blood(minion, 1);
                        e.state.gain_blood(d, 1);
                    });
                }
            }
        }
        let (base_stealth, bleed_target, directed_seat) = match kind {
            // "Bleed any Methuselah" (Kindred Spirits): the card's seat target.
            ActionKind::Bleed => {
                let t = match card.map(|p| p.target) {
                    Some(Target::Seat(t)) => t,
                    _ => self.state.prey(seat),
                };
                // A bleed card's "+1 stealth action" (Illegalism [chi], The
                // Platinum Protocol [obf], Night Moves).
                let printed = card.map_or(0, |p| {
                    let def = cards::lookup(p.card).expect("definition");
                    printed_stealth(def.modes[p.mode as usize].effects)
                });
                (printed, Some(t), Some(t))
            }
            // "+1 stealth Ⓓ action if the target minion is controlled by
            // another Methuselah" (Charnas the Imp): the employ stays an
            // employ (ANK 20230408).
            ActionKind::Employ => {
                let at = match card.map(|p| p.target) {
                    Some(Target::Minion(m)) => Some(self.state.minions[m.index()].owner),
                    _ => None,
                };
                (1, None, at.filter(|&c| c != seat))
            }
            ActionKind::Hunt
            | ActionKind::LeaveTorpor
            | ActionKind::Recruit
            | ActionKind::EquipFrom
            | ActionKind::BecomeAnarch
            | ActionKind::Power => (1, None, None),
            // Directed at the marked minion's controller (rulebook "Red
            // List").
            ActionKind::RedListHunt => {
                let t = torpor_target.map(|t| self.state.minions[t.index()].owner);
                (1, None, t)
            }
            // Granted by a card in play: its printed stealth only (rules-qa
            // 6.2), added by `use_ability`.
            ActionKind::EquipFound => (0, None, None),
            ActionKind::Equip => {
                // +1 stealth, and what the equipment prints for the action
                // to equip with it (Unlicensed Taxicab).
                let play = card.expect("equipment card");
                let def = cards::lookup(play.card).expect("definition");
                // Bloodstone: directed at another Methuselah's bearer, still
                // an equip (ANK 20230408); the Videotape at its chosen's.
                let at = match play.target {
                    Target::Minion(m) if equip_at_target(def.modes[play.mode as usize].effects) => {
                        Some(self.state.minions[m.index()].owner).filter(|&c| c != seat)
                    }
                    _ => None,
                };
                (
                    1 + printed_stealth(def.modes[play.mode as usize].effects),
                    None,
                    at,
                )
            }
            ActionKind::Political => match card {
                Some(_) => (1, None, None),
                None => (0, None, None),
            },
            ActionKind::Card => {
                // Directed at its target's controller, unless that is the
                // acting Methuselah (Ⓓ is a reminder; rules-qa 17.4).
                let play = card.expect("action card");
                let def = cards::lookup(play.card).expect("definition");
                let controller = match play.target {
                    Target::Minion(m) => Some(self.state.minions[m.index()].owner),
                    Target::Card(c) => Some(self.state.card_controller(c)),
                    Target::Seat(s) => Some(s),
                    _ => None,
                };
                (
                    printed_stealth(def.modes[play.mode as usize].effects),
                    None,
                    controller.filter(|&c| c != seat),
                )
            }
            ActionKind::BurnCard | ActionKind::StealCard => {
                // Directed at the card's controller; one's own card makes
                // it undirected. No default stealth for an action granted
                // by a card in play — only what its text prints (rules-qa
                // 6.2).
                let controller = self.state.card_controller(source.expect("source").card());
                (0, None, (controller != seat).then_some(controller))
            }
            // A granted action with its effects at resolution: its printed
            // stealth only, added by `use_ability`, which sets the target
            // (and so the directed seat) before the as-announced window.
            ActionKind::Ability => (0, None, None),
            ActionKind::Rescue | ActionKind::Diablerie | ActionKind::BurnImbued => {
                let t = torpor_target.expect("torpor target");
                // A diablerie card's stealth is its own (Stealing Years).
                let printed = card.map_or(0, |p| {
                    cards::lookup(p.card)
                        .map_or(0, |d| printed_stealth(d.modes[p.mode as usize].effects))
                });
                if own_target == Some(true) {
                    (1 + printed, None, None)
                } else {
                    (printed, None, Some(self.state.minions[t.index()].owner))
                }
            }
        };
        let mut order = self.action_order(seat, directed_seat);
        // A second target's Methuselah next (Taunt the Caged Beast [ANI]).
        if let Some(s) = second_target_of(card.as_ref())
            .map(|m| self.state.minions[m.index()].owner)
            .filter(|&s| s != seat)
        {
            order.retain(|&o| o != s);
            let at = order.len().min(2);
            order.insert(at, s);
        }
        // Woken as its card was played (rules-qa 96.4).
        let woken = std::mem::take(&mut self.state.pre_woken);
        let tolled: Vec<CardId> = self
            .state
            .borne(minion)
            .filter(|l| matches!(l.modifier, cards::Modifier::HostActionToll(_)))
            .map(|l| l.source)
            .collect();
        self.action = Some(ActionCtx {
            tolled,
            woken,
            cardless_bonus: cardless,
            seat,
            acting: minion,
            kind,
            card,
            source,
            // An action card's target (Entrancement's ally); a granted
            // action's is set by `use_ability`.
            target: match (kind, card) {
                (ActionKind::Card, Some(p)) => p.target,
                _ => Target::None,
            },
            torpor_target,
            bleed_target,
            base_stealth,
            state: ActionState::AsAnnounced,
            window: OrderedWindow::new(order.clone()),
            order,
            titled_cannot_block: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::TitledCannotBlock)
                })
            }),
            rescue_cost: 2,
            // An action card's own "allies cannot block this action"
            // (Slaughtering the Herd [dom]).
            allies_cannot_block: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::AlliesCannotBlock)
                })
            }),
            // "Gain 1 pool if the bleed is successful" (Kindred Spirits):
            // the action card's, paid after resolution.
            pool_if_successful: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .map(|e| match e {
                    Effect::PoolIfSuccessful(n) => *n,
                    _ => 0,
                })
                .sum(),
            from_torpor: card
                .and_then(|p| cards::lookup(p.card).map(|d| &d.modes[p.mode as usize]))
                .is_some_and(|m| m.requires.contains(&cards::Requirement::ActorInTorpor)),
            // The action card's own damage after resolution (Force of Will).
            damage_after: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .fold(crate::combat::Damage::default(), |mut d, e| {
                    if let Effect::DamageAfterResolution { n, aggravated } = *e {
                        if aggravated {
                            d.aggravated += n;
                        } else {
                            d.normal += n;
                        }
                    }
                    d
                }),
            // "If this action is blocked … cancel combat" (Sowing
            // Dissension).
            cancel_combat_if_blocked: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .find_map(|e| match *e {
                    Effect::MayCancelCombatIfBlocked {
                        blood,
                        unlock,
                        untitled_blocker,
                    } => Some((blood, unlock, untitled_blocker)),
                    _ => None,
                }),
            // "If this action is blocked" riders of the action card (Show
            // of Force), the acting minion's in the block's combat.
            block_riders: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .filter_map(|e| match e {
                    Effect::IfBlocks(r) => Some((
                        minion,
                        *r,
                        card.map_or(&[][..], |p| crate::combat::played_tags(&p)),
                    )),
                    _ => None,
                })
                .collect(),
            // The action card's own Disciplines, played by the acting
            // minion.
            disciplines_played: card
                .map(|p| {
                    crate::library::LIBRARY[p.card as usize].modes
                        [cards::library_mode(p.card, p.mode as usize)]
                    .tags
                    .iter()
                    .filter(|t| cards::is_discipline(t))
                    .map(|t| (minion, cards::discipline_key(t)))
                    .collect()
                })
                .unwrap_or_default(),
            // An action card's hunt (Psychophagia).
            card_hunt: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::HuntAction)
                })
            }),
            mandatory: forced
                || self.state.minions[minion.index()].must_hunt
                    && (kind == ActionKind::Hunt
                        || card.is_some_and(|p| {
                            cards::lookup(p.card).is_some_and(|d| {
                                d.modes[p.mode as usize]
                                    .effects
                                    .contains(&Effect::HuntAction)
                            })
                        })),
            // "This vampire cannot play other cards requiring 1 or more
            // Disciplines this action" (Cheat the Fates [tem]).
            no_discipline_cards: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::NoDisciplineCardsThisAction)
                })
            }),
            // "Anarchs get -1 intercept during this action" (Fiendish
            // Tongue).
            sect_intercept: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .filter_map(|e| match *e {
                    Effect::SectInterceptThisAction(sect, n) => Some((sect, n)),
                    _ => None,
                })
                .collect(),
            // The action card's own "that minion may not attempt to block
            // this action" (Red List).
            barred_blockers: match card {
                Some(p)
                    if cards::lookup(p.card).is_some_and(|d| {
                        d.modes[p.mode as usize]
                            .effects
                            .contains(&Effect::TargetCannotBlock)
                    }) =>
                {
                    match p.target {
                        Target::Minion(t) => vec![t],
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            },
            ..Default::default()
        });
        self.note_action(false);
        // The action card's own layers for the whole action (The Ailing
        // Spirit [obe], Cheat the Fates [tem]).
        if let Some(def) = card.and_then(|p| cards::lookup(p.card).map(|d| (d, p.mode))) {
            for e in def.0.modes[def.1 as usize].effects {
                if let Effect::DeclaredActionLayer(modifier) = *e {
                    self.state.layers.push(cards::Layer {
                        scope: Scope::Action,
                        modifier,
                        source: crate::state::CardId(u32::MAX),
                    });
                }
            }
        }
        // Hazimel's, Tainted Vitae's toll: burned as the action is
        // announced, its card no longer cancelable as played.
        let a = self.action.as_ref().expect("action");
        let toll = if a.directed_seat(&self.state).is_some() {
            let target = a.torpor_target.map_or(a.target, Target::Minion);
            let through = match a.source {
                Some(cards::AbilitySource::Card(c))
                    if matches!(a.kind, ActionKind::BurnCard | ActionKind::StealCard)
                        || self
                            .granted_effects(a)
                            .contains(&Effect::DirectedAtSourceController) =>
                {
                    Some(c)
                }
                _ => None,
            };
            let bleed_at = a.bleed_target.filter(|_| a.kind == ActionKind::Bleed);
            self.announce_toll(minion, target, through, bleed_at)
        } else {
            0
        };
        if toll > 0 {
            self.paying(|e| e.state.burn_blood(minion, toll));
        }
        // The reductions announced with the card: a lock is made now —
        // once the card is no longer cancelable as played (The Line: not
        // locked if the card is canceled, ANK 20230620).
        if let Some(play) = card {
            self.apply_announced_discounts(&play);
            // Gear Up [nec], Scarlet Lore [nec]: the card named with the
            // announcement (LSJ 20010627).
            let of = cards::lookup(play.card).and_then(|d| {
                d.modes[play.mode as usize]
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::AshCardOfToHand(of) | Effect::AshCardOfToLibraryTop(of) => {
                            Some(*of)
                        }
                        _ => None,
                    })
            });
            if let Some(of) = of {
                self.interrupts
                    .push(crate::draws::Interrupt::NameOwnAshCard {
                        seat,
                        of,
                        upto: false,
                    });
            }
        }
        // Veil the Legions [OBF]: one of the next X actions this turn gets
        // +1 stealth, counted as it is announced (a later cancel does not
        // give it back: LSJ 20070526).
        let seat_state = &mut self.state.seats[seat.index()];
        if seat_state.veil_left > 0 {
            seat_state.veil_left -= 1;
            self.action.as_mut().expect("action").stealth_mods += 1;
        }
        // Tangle Atropos' Hand [TEM]: its vampire's next action this turn.
        let next = std::mem::take(&mut self.state.minions[minion.index()].next_action_stealth);
        self.action.as_mut().expect("action").stealth_mods += next;
        self.flow = Flow::Action;
        // Clio's Kiss [tem]: both cards named with the announcement (LSJ
        // 20000222).
        if card.is_some_and(|p| {
            cards::lookup(p.card).is_some_and(|d| {
                d.modes[p.mode as usize]
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::ExchangeHandForAsh(_)))
            })
        }) {
            self.flow = Flow::Exchange { ash: None };
        }
        self.host_announces_riders(minion);
        self.non_anarch_acts_riders(minion);
        // Who pays the rescue's blood: chosen as it is announced, paid as
        // it resolves (rules-qa 48.8, 3.6).
        if kind == ActionKind::Rescue {
            self.flow = Flow::RescueCost;
        }
    }

    /// The acting Methuselah's pool paid for the action (`self.action`
    /// set), its last ousting them: the action ends with them, the turn
    /// passing on their turn, else (Enkil Cog's action) the active
    /// Methuselah's phase going on (rules-qa 49.6). Whether it ended (not
    /// for an oust a Life Boon defers).
    pub(crate) fn acting_pool_out(&mut self, seat: SeatId) -> bool {
        self.acting_pool_out_with(seat, &[])
    }

    /// `acting_pool_out`, `with` ousted in the same batch (the prey its
    /// bleed runs out: no 6 pool to the payer, `oust_now`).
    fn acting_pool_out_with(&mut self, seat: SeatId, with: &[SeatId]) -> bool {
        // An oust held earlier in the action (a toll's last pool) is this
        // one: the action may end in it (`drop_action`).
        if let Some(a) = self.action.as_mut().filter(|a| a.seat == seat) {
            a.oust_held = false;
        }
        let batch: Vec<SeatId> = std::iter::once(seat).chain(with.iter().copied()).collect();
        self.oust_batch(&batch);
        if !self.state.seats[seat.index()].ousted {
            return false;
        }
        if seat == self.state.active && self.state.living() > 1 {
            self.next_turn();
        }
        if self.action.is_some() {
            self.acting_seat_ousted();
        }
        true
    }

    /// The oust an action's last pool held for its effect (`oust_held`),
    /// now the effect is applied — before a combat or referendum it leads
    /// to (PIB 20130627, vekn-50461 #m23, #m24), a pool it gained counted
    /// (#m25): whether the action ended with it.
    pub(crate) fn release_held_oust(&mut self) -> bool {
        let Some(a) = self.action.as_mut().filter(|a| a.oust_held) else {
            return false;
        };
        a.oust_held = false;
        let seat = a.seat;
        let s = &self.state.seats[seat.index()];
        !s.ousted && s.pool <= 0 && self.acting_pool_out(seat)
    }

    /// An action whose Methuselah is out of the game is over (rules-qa
    /// 49.6, 51.5), however the last pool went (an interrupt's cost behind
    /// others, a Life Boon declined): read once the interrupts and any Boon
    /// are settled, a combat's own oust left to `combat_ousts`, and never
    /// past a game over (the time limit's half VPs are not paid twice).
    pub(crate) fn settle_acting_ousted(&mut self) {
        let out = self
            .action
            .as_ref()
            .is_some_and(|a| self.state.seats[a.seat.index()].ousted);
        let settled =
            self.interrupts.is_empty() && self.ousting.is_none() && !self.answer_pending();
        let suspended = self
            .action
            .as_ref()
            .is_some_and(|a| a.hunt_in_combat.is_some());
        let combat = self.combat.is_some() && !suspended;
        if out && settled && !combat && !matches!(self.flow, Flow::GameOver) {
            self.acting_seat_ousted();
        }
    }

    /// What lasts for the action goes with it, at its end, resolved or cut
    /// short: its layers, the cards held back until its end, its timed
    /// effects.
    pub(crate) fn release_action_scope(&mut self) {
        self.state.layers.retain(|l| l.scope != Scope::Action);
        self.release_action_holds();
        // High Orun's hand size.
        for seat in &mut self.state.seats {
            seat.timed.expire(crate::state::Expiry::Action);
        }
        for m in &mut self.state.minions {
            m.timed
                .retain(|&(_, until, _)| until != crate::state::Expiry::Action);
        }
    }

    /// The action under way ended for good (resolved, or cut short by an
    /// oust or the turn's end), noted for a narrator.
    pub(crate) fn drop_action(&mut self) -> Option<ActionCtx> {
        // No release here: `acting_seat_ousted` ends the action mid-oust.
        debug_assert!(
            !self.action.as_ref().is_some_and(|a| a.oust_held),
            "an action ended with its oust held (release_held_oust)"
        );
        // Massassi's Honor: burned at the end of the handed-off action.
        let acting = self.action.as_ref()?.acting;
        let done: Vec<CardId> = self
            .state
            .handed_off
            .0
            .iter()
            .filter(|h| h.begun && h.minion == acting)
            .map(|h| h.card)
            .collect();
        self.state.handed_off.0.retain(|h| !done.contains(&h.card));
        for c in done {
            if self.state.cards[c.index()].present() {
                self.burn_card_in_play(c);
            }
        }
        let a = self.action.as_ref()?;
        if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
            let m = a.acting;
            self.state.turn_successes.push(m);
        }
        self.note_action(true);
        self.state.gain_split = None;
        // Enrage [PRE]: burned after the vampire's action resolves.
        for id in self.action.as_ref()?.tolled.clone() {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        self.action.take()
    }

    /// The action under way, declared or ending, noted for a narrator.
    fn note_action(&mut self, ended: bool) {
        let ousted = self
            .action
            .as_ref()
            .is_some_and(|a| self.state.seats[a.seat.index()].ousted);
        if let (Some(_), Some(a)) = (self.notes.as_ref(), self.action.as_ref()) {
            let action = Box::new(a.clone());
            self.push_note(crate::notes::Note::Action(ActionNote {
                action,
                ended,
                ousted,
            }));
        }
    }

    /// "Each time the attached vampire announces an action, they move 1
    /// blood from themselves to this acting vampire" (Slaughtering the Herd
    /// [DOM]): riders of the cards on the acting minion.
    fn host_announces_riders(&mut self, acting: MinionId) {
        let on = |c: &CardInPlay| c.host == Some(acting);
        for (id, r) in self.fired_riders(Hook::HostAnnouncesAction, &HookAt::on(&on)) {
            let by = self.state.cards[id.index()].by;
            for e in r.effects {
                match *e {
                    Effect::HostBloodToBy(n) => {
                        let Some(to) = by.filter(|b| self.state.minions[b.index()].present())
                        else {
                            continue;
                        };
                        let moved = n.min(self.state.minions[acting.index()].blood);
                        self.caused(Cause::Effect(crate::notes::Source::Card(id)), |e| {
                            e.state.lose_blood(acting, moved);
                            e.state.gain_blood(to, moved);
                        });
                    }
                    // Putrefaction [THN]: unpreventable, as it takes an
                    // action.
                    Effect::DamageHost(n) => self.damage_out_of_combat(acting, n, false),
                    other => self.apply_rider_effect(id, other, Hook::HostAnnouncesAction),
                }
            }
        }
    }

    /// Waiting Game: a counter burned for a non-Anarch vampire's action;
    /// none left, the card burns.
    fn non_anarch_acts_riders(&mut self, acting: MinionId) {
        let v = &self.state.minions[acting.index()];
        if !v.is_vampire() || self.state.sect_of(acting) == Some(crate::crypt::Sect::Anarch) {
            return;
        }
        for (id, r) in self.fired_riders(Hook::NonAnarchVampireActs, &HookAt::ANY) {
            if !self.state.cards[id.index()].present() {
                continue;
            }
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::NonAnarchVampireActs);
            }
        }
    }

    /// Sequencing order during an action: the acting Methuselah, then the
    /// target of a directed action, or the prey then the predator of an
    /// undirected one, then the rest clockwise (rulebook "Sequencing").
    pub(crate) fn action_order(&self, seat: SeatId, directed: Option<SeatId>) -> Vec<SeatId> {
        let mut order = vec![seat];
        let next = match directed {
            Some(t) => vec![t],
            None => vec![self.state.prey(seat), self.state.predator(seat)],
        };
        for s in next.into_iter().chain(self.state.clockwise_from(seat)) {
            if !order.contains(&s) {
                order.push(s);
            }
        }
        order
    }

    /// Seats entitled to attempt a block: `normal_blockers`, and those of
    /// a vampire blocking anyone (Anneke), for her only.
    fn eligible_blockers(&self, a: &ActionCtx) -> Vec<SeatId> {
        let mut v = self.normal_blockers(a);
        // Madness Network: any unlocked Malkavian at its burn.
        if self.burn_blocking_clan(a).is_some() {
            for i in 0..self.state.seats.len() {
                let s = SeatId(i as u8);
                if s != a.seat && !v.contains(&s) {
                    v.push(s);
                }
            }
        }
        if self.state.minions[a.acting.index()].is_vampire() {
            for i in 0..self.state.seats.len() {
                let s = SeatId(i as u8);
                if s != a.seat
                    && !v.contains(&s)
                    && self.state.minions_of(s).any(|m| self.blocks_anyone(a, m))
                {
                    v.push(s);
                }
            }
        }
        // Lord of Serenity [for]: every other Methuselah's vampires.
        if self.vampires_block_anywhere() {
            for i in 0..self.state.seats.len() {
                let s = SeatId(i as u8);
                if s != a.seat
                    && !v.contains(&s)
                    && self
                        .state
                        .minions_of(s)
                        .any(|m| self.state.minions[m.index()].is_vampire())
                {
                    v.push(s);
                }
            }
        }
        v
    }

    /// Vampires may block this action ignoring the prey, predator and
    /// target restrictions (Lord of Serenity [for]).
    fn vampires_block_anywhere(&self) -> bool {
        self.state.layers.iter().any(|l| {
            l.scope == Scope::Action && l.modifier == cards::Modifier::VampiresBlockAnywhere
        })
    }

    /// The seats the rulebook lets block ("Who May Attempt to Block"): the
    /// target of a directed action; prey and predator of an undirected one.
    fn normal_blockers(&self, a: &ActionCtx) -> Vec<SeatId> {
        match self.directed_target(a) {
            // Every Methuselah it is directed at, clockwise from the acting
            // one (Vaticination: all of them, rules-qa 80.35).
            Some(t) => {
                let at = a.directed_seats(&self.state);
                let mut v: Vec<SeatId> = self
                    .state
                    .clockwise_from(a.seat)
                    .into_iter()
                    .filter(|&s| s != t && at.contains(s))
                    .collect();
                v.insert(0, t);
                v
            }
            None => {
                let mut v = vec![self.state.prey(a.seat), self.state.predator(a.seat)];
                v.dedup();
                v.retain(|s| *s != a.seat);
                v
            }
        }
    }

    /// Does `m` print "may attempt to block … ignoring the normal prey,
    /// predator or target restrictions" (Anneke)?
    fn blocks_anyone(&self, a: &ActionCtx, m: MinionId) -> bool {
        let ctx = a.printed_ctx(&self.state, Some(a.acting));
        self.state
            .printed_mod(m, cards::Stat::BlocksAnyVampire, ctx)
            > 0
    }

    /// The Methuselah a directed action is directed at, if any.
    fn directed_target(&self, a: &ActionCtx) -> Option<SeatId> {
        a.directed_seat(&self.state)
    }

    /// Minions of `seat` that may attempt to block: ready and unlocked, or
    /// woken for this action.
    fn block_candidates(&self, a: &ActionCtx, seat: SeatId) -> Vec<MinionId> {
        self.block_candidates_locked(a, seat, false)
            .into_iter()
            .filter(|&m| self.may_block_from(a, seat, m))
            .collect()
    }

    /// `m` of an eligible `seat` may block by the who-may-block rule, or
    /// blocks anyone (Anneke), her other restrictions standing (RTR
    /// 20020501).
    fn may_block_from(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> bool {
        self.normal_blockers(a).contains(&seat)
            || self.state.minions[a.acting.index()].is_vampire() && self.blocks_anyone(a, m)
            || self.vampires_block_anywhere() && self.state.minions[m.index()].is_vampire()
            || self
                .burn_blocking_clan(a)
                .is_some_and(|c| self.state.minions[m.index()].clan() == Some(c))
    }

    /// The clan any unlocked vampire of which may attempt to block `a`, the
    /// action burning the card naming it (Madness Network; LSJ 20041022-2:
    /// woken too).
    fn burn_blocking_clan(&self, a: &ActionCtx) -> Option<&'static str> {
        let s = a.source.filter(|_| a.kind == ActionKind::BurnCard)?;
        cards::lookup(self.state.cards[s.card().index()].card)?
            .modes
            .iter()
            .flat_map(|md| md.effects)
            .find_map(|e| match e {
                Effect::ClanBlocksItsBurn(c) => Some(*c),
                _ => None,
            })
    }

    /// Could a Methuselah other than the acting one strip the stealth to 0
    /// (Night Terrors), as `seat` sees it? Another's hand is hidden from
    /// `seat`: any card held counts (DESIGN §4.3).
    fn stealth_strippable(&self, a: &ActionCtx, seat: SeatId) -> bool {
        // Night Terrors' strip to 0, a reaction's -n during the action
        // (Scobax [str], Ignis Fatuus [chi]).
        let strips_stealth = |m: &cards::ModeDef| {
            m.effects.contains(&Effect::ReduceStealthToZero)
                || m.windows.contains(&Window::ReactionDuringAction)
                    && m.effects.iter().any(|e| {
                        matches!(
                            e,
                            Effect::ActionStealthMinus(_)
                                | Effect::ActingLasting(cards::Lasting::Stealth(..0), _)
                        )
                    })
        };
        static STRIPS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
        let strips = STRIPS.get_or_init(|| {
            (0..LIBRARY.len() as u16)
                .filter(|&c| cards::lookup(c).is_some_and(|d| d.modes.iter().any(strips_stealth)))
                .collect()
        });
        let st = &self.state;
        let playable = |s: SeatId, card: u16| {
            cards::lookup(card).is_some_and(|def| {
                def.modes.iter().enumerate().any(|(mi, mode)| {
                    strips_stealth(mode)
                        && st.minions_of(s).any(|r| {
                            let v = &st.minions[r.index()];
                            let clans = LIBRARY[card as usize].clans;
                            v.ready()
                                && (!v.locked || a.woken.contains(&r))
                                && (clans.is_empty()
                                    || v.clan().is_some_and(|c| clans.contains(&c)))
                                && cards::has_disciplines(st, r, card, mi)
                        })
                })
            })
        };
        // Draba: burned by its controller to strip the minion it is on.
        let in_play = st.cards.iter().enumerate().any(|(ci, c)| {
            c.present()
                && c.host == Some(a.acting)
                && st.card_controller(CardId(ci as u32)) != a.seat
                && !st.seats[st.card_controller(CardId(ci as u32)).index()].ousted
                && cards::lookup(c.card).is_some_and(|d| {
                    d.abilities
                        .iter()
                        .any(|m| m.effects.contains(&Effect::ReduceStealthToZero))
                })
        });
        in_play
            || (0..st.seats.len()).map(|i| SeatId(i as u8)).any(|s| {
                let hand = &st.seats[s.index()].hand;
                s != a.seat
                    && !st.seats[s.index()].ousted
                    && if s == seat {
                        hand.iter().any(|&card| playable(s, card))
                    } else {
                        !hand.is_empty() && strips.iter().any(|&card| playable(s, card))
                    }
            })
    }

    /// Can `m` of `seat` attempt to block, its lock aside ("unlocks and
    /// attempts to block")? The normal restrictions apply (ANK 20180623;
    /// LSJ 20010714-2), the toll too; one attempting may (ANK 20181122-2).
    pub(crate) fn can_attempt_block(&self, seat: SeatId, m: MinionId) -> bool {
        self.can_attempt_block_with(seat, m, false)
    }

    /// As `can_attempt_block`, `locked`: a locked minion attempting without
    /// an unlock (Open Dossier), The Sleeping Mind not barring it.
    pub(crate) fn can_attempt_block_with(&self, seat: SeatId, m: MinionId, locked: bool) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        let switching = a.changes_blocker(&self.state, seat, m);
        match a.state {
            ActionState::Attempt(x) if !switching => x == m,
            ActionState::Open | ActionState::Attempt(_) => {
                !a.failed
                    && !a.ended_early
                    && self.eligible_blockers(a).contains(&seat)
                    && !a.declined.contains(&seat)
                    // An unlock-and-block card needs the unlock (The
                    // Sleeping Mind [DOM] bars it).
                    && self.block_candidates_locked(a, seat, locked || !a.no_unlock).contains(&m)
                    && self.may_block_from(a, seat, m)
                    // The attempt's toll payable (Sergio Bueno, Mithras).
                    && self.block_toll(a, m).is_some()
            }
            _ => false,
        }
    }

    /// Could `m`, of `seat`, attempt to block now, whoever may normally
    /// block (Eagle's Sight [AUS])? Unlocked, not the acting Methuselah's,
    /// no decliner; one attempt only (LSJ 20030227).
    pub(crate) fn can_attempt_block_anyone(&self, seat: SeatId, m: MinionId) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        a.state == ActionState::Open
            && !a.failed
            && !a.ended_early
            && seat != a.seat
            && !a.declined.contains(&seat)
            && self.block_candidates_locked(a, seat, false).contains(&m)
            && self.block_toll(a, m).is_some()
    }

    /// `to` takes control of `m` (Puppet Master [DOM]), its cards with it:
    /// its block attempt fails, not barred (LSJ 20080326, PIB 20150501); a
    /// combat it is in ends, pending damage first (LSJ 20020618).
    pub(crate) fn take_control_now(&mut self, m: MinionId, to: SeatId) {
        let from = self.state.minions[m.index()].owner;
        if from == to {
            return;
        }
        if self
            .action
            .as_ref()
            .is_some_and(|a| a.state == ActionState::Attempt(m))
        {
            self.resign_attempt();
        }
        if self
            .combat
            .as_ref()
            .is_some_and(|c| c.side_of_minion(m).is_some())
        {
            let pending = self.combat.as_ref().is_some_and(|c| {
                c.sides
                    .iter()
                    .any(|s| s.pending.total() > 0 || s.unpreventable > 0)
            });
            // Damage still pending resolves first; the combat may end with
            // it (a combatant burned, a Methuselah ousted).
            if !(pending && self.apply_damage()) && self.combat.is_some() {
                self.end_combat_now();
            }
        }
        // A forced self-contest: the incoming copy burns (advanced rules
        // 1.13.1); but the other copy held temporarily from the same
        // Methuselah goes back, its hold broken by the contest, and that
        // Methuselah chooses which copy burns (LSJ 20030304, 20030305).
        if self.state.controls_vampire_copy(to, m) {
            let name = self.state.minions[m.index()].name();
            let held = self.state.minions_of(to).find(|&o| {
                let v = &self.state.minions[o.index()];
                o != m && v.name() == name && v.temp_from() == Some(from)
            });
            if let Some(o) = held.filter(|_| self.state.minions[m.index()].temp.is_none()) {
                self.return_temporary(o.index(), from);
                let card = self.state.minions[m.index()]
                    .crypt_card()
                    .expect("a vampire");
                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                    seat: from,
                    of: from,
                    purpose: crate::draws::MinionPurpose::BurnSelfContested(card),
                });
                return;
            }
            self.burn_minion(m);
            return;
        }
        let v = &mut self.state.minions[m.index()];
        v.owner = to;
        let back = v.temp_from().unwrap_or(from);
        v.temp = Some(crate::state::TempControl {
            from: back,
            until: crate::state::TempUntil::EndOfTurn(0),
        });
    }

    /// `to` takes `m` for good, its cards with it, a combat it is in ended
    /// first (Contagion [DAI]), damage still pending resolving before (as
    /// `take_control_now`); a title it carries may now be contested.
    pub(crate) fn take_for_good_now(&mut self, m: MinionId, to: SeatId) {
        if self
            .combat
            .as_ref()
            .is_some_and(|c| c.side_of_minion(m).is_some())
        {
            let pending = self.combat.as_ref().is_some_and(|c| {
                c.sides
                    .iter()
                    .any(|s| s.pending.total() > 0 || s.unpreventable > 0)
            });
            if !(pending && self.apply_damage()) && self.combat.is_some() {
                self.end_combat_now();
            }
            if !self.state.minions[m.index()].in_play {
                return;
            }
        }
        let v = &mut self.state.minions[m.index()];
        if v.owner != to {
            v.take_for_good(to);
            if v.is_ally() {
                self.enter_card_contest(m);
            } else {
                self.enter_title_contest(m);
            }
        }
    }

    /// A corruption counter of `seat`'s on `t`; enough of them, `seat` may
    /// burn them to steal it (Cave of Apples, Reformation [ser]).
    pub(crate) fn corrupt_may_steal(&mut self, seat: SeatId, t: MinionId) {
        self.state.minions[t.index()].add_corruption(seat, 1);
        if self.corruption_steal_reached(seat, t) {
            self.interrupts
                .push(crate::draws::Interrupt::StealForCorruption { seat, minion: t });
        }
    }

    /// `seat`'s corruption counters on `t` equal or exceed "their capacity
    /// or cost" (Cave of Apples, Contagion): a vampire's capacity, an
    /// ally's printed cost (rules-qa 35.2), a mummy's capacity (121.131);
    /// `t` is not `seat`'s (rules-qa 90.4) nor a copy of one of `seat`'s
    /// (58.19).
    pub(crate) fn corruption_steal_reached(&self, seat: SeatId, t: MinionId) -> bool {
        let v = &self.state.minions[t.index()];
        let need = self.state.capacity_or_cost_by(t, seat).unwrap_or(u8::MAX);
        v.owner != seat
            && v.corruption_of(seat) >= need
            && !self.state.controls_vampire_copy(seat, t)
    }

    /// What `m` pays to attempt to block, (blood, library cards), if it
    /// can: Where the Veil Thins (an ally cannot), Parijat's card (none
    /// from an empty library: ANK 20260317), Sergio Bueno's printed toll.
    pub(crate) fn block_toll(&self, a: &ActionCtx, m: MinionId) -> Option<(u8, u8)> {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let veil = a
            .veil_thins
            .iter()
            .filter(|&&d| !st.has_discipline(m, d))
            .count() as u8;
        // A printed toll on the acting vampire (Sergio Bueno), in torpor too
        // (LSJ 20011022): an ally pays it in life, its last one too — it
        // burns and the attempt fails (rules-qa 41.4).
        let printed = st
            .printed_mod(
                m,
                cards::Stat::BlockToll,
                crate::state::PrintedCtx {
                    opponent: Some(a.acting),
                    ..Default::default()
                },
            )
            .max(0) as u8;
        let vampire_toll = if v.is_ally() { 0 } else { a.vampire_block_toll };
        let small = st.small_vampire_block_toll(a.acting, m);
        // Giovanni Discrimination: the clan read live.
        let clan: u8 = st
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                cards::Modifier::ClanBlockToll { clan, n }
                    if v.is_vampire() && v.clan() == Some(clan) =>
                {
                    Some(n)
                }
                _ => None,
            })
            .sum();
        let blood =
            veil + printed + a.block_toll_extra + a.block_toll_blood + vampire_toll + small + clan;
        if (veil > 0 || a.block_toll_blood > 0) && v.is_ally() || v.blood < blood {
            return None;
        }
        let wraith_or_zombie = st.minions[a.acting.index()]
            .kind
            .ally_card()
            .is_some_and(|c| {
                let labels = LIBRARY[c as usize].labels;
                labels.contains(&crate::library::Label::Wraith)
                    || labels.contains(&crate::library::Label::Zombie)
            });
        let parijat = wraith_or_zombie
            && (0..st.minions.len()).map(|i| MinionId(i as u32)).any(|p| {
                st.minions[p.index()].ready()
                    && st.printed_mod(
                        p,
                        cards::Stat::WraithZombieBlockToll,
                        crate::state::PrintedCtx::default(),
                    ) > 0
            });
        let cards = u8::from(parijat);
        if st.seats[v.owner.index()].library.len() < cards as usize {
            return None;
        }
        // Archon: burned as far as it goes, the attempt allowed anyway.
        let archon = if v.is_vampire() {
            st.blockers_of_burn(a.acting)
        } else {
            0
        };
        // Transcendent Laibon: an ally or a younger vampire.
        let small = st.small_blockers_of_burn(a.acting, m);
        Some((blood + archon + small, cards))
    }

    /// Pay `m`'s block toll: the blood now, the library cards now or (a
    /// forced attempt) once its card is replaced; then its attempt's
    /// printed riders (`Hook::HostAttemptsBlock`: Arnulf Jormungandrsson).
    pub(crate) fn pay_block_toll(&mut self, m: MinionId, deferred: bool) {
        let a = self.action.as_ref().expect("action context");
        let (blood, cards) = self.block_toll(a, m).expect("an affordable toll");
        let owner = self.state.minions[m.index()].owner;
        self.state.burn_blood(m, blood);
        let locked = self.burn_to_attempt(m);
        let v = &mut self.state.minions[m.index()];
        // An ally paying its last life burns: its attempt fails (rules-qa
        // 41.4).
        if (blood > 0 || locked) && v.is_ally() && v.blood == 0 {
            self.lifeless(m);
            if self.action.as_ref().map(|a| a.state) == Some(ActionState::Attempt(m)) {
                self.resign_attempt();
            }
            return;
        }
        if deferred {
            if cards > 0 {
                self.action
                    .as_mut()
                    .expect("action")
                    .library_toll
                    .push((owner, cards));
            }
        } else {
            self.burn_library_top(owner, cards);
        }
        // Its attempt made: Arnulf Jormungandrsson's and Valerius Maior's
        // bars, outliving them.
        for r in self.printed_riders(m, Hook::HostAttemptsBlock, None) {
            for e in r.effects {
                match *e {
                    Effect::ActingNoModifiersRequiring(ds) => {
                        let a = self.action.as_mut().expect("action");
                        a.modifier_bars.extend_from_slice(ds);
                    }
                    Effect::ActingNoCombatCardsRequiring(ds) => {
                        let a = self.action.as_mut().expect("action");
                        a.combat_bars.extend_from_slice(ds);
                    }
                    other => unreachable!("not a block-attempt printed effect: {other:?}"),
                }
            }
        }
    }

    /// Lock: a monster burns its blood or life as it attempts an action or
    /// a block, what it has if short (Archon's, LSJ 19970707); Art's
    /// Traumatic Essence any minion. True if it burned any.
    pub(crate) fn burn_to_attempt(&mut self, m: MinionId) -> bool {
        let mut burned = false;
        for (n, by, monsters) in self.state.attempt_burn(m) {
            let n = n.min(self.state.minions[m.index()].blood);
            if n == 0 || monsters && !self.state.is_monster(m) {
                continue;
            }
            self.caused(Cause::Effect(crate::notes::Source::Card(by)), |e| {
                e.state.burn_blood(m, n)
            });
            burned = true;
        }
        burned
    }

    /// A card action's cost after its reductions (`reduced`), with what
    /// each counter source covers.
    pub(crate) fn reduced_cost_with(
        &self,
        a: &ActionCtx,
        pool: i32,
        blood: u8,
    ) -> (i32, u8, Vec<(CardId, u8)>) {
        self.reduced(
            pool,
            blood,
            (a.cost_reduction, a.blood_reduction, &a.counter_payments),
        )
    }

    /// An action card's cost as its action resolves: X read now (spec
    /// §1.7.1), the surcharge, the printed reductions, Nergal's if chosen
    /// (rules-qa 60.7) and the action's: X, the pool and blood due, Nergal's
    /// blood off, the counters taken.
    fn action_card_cost(
        &self,
        a: &ActionCtx,
        play: PlayCtx,
    ) -> (u8, i32, u8, u8, Vec<(CardId, u8)>) {
        let def = cards::lookup(play.card).expect("definition");
        let mode = &def.modes[play.mode as usize];
        let x = cards::terms_x(&self.state, a.seat, play.card, mode).unwrap_or(play.x);
        let mut pool = cards::pool_cost(&self.state, a.seat, play.card, play.target);
        let mut blood = cards::blood_cost(&self.state, play.card, x)
            + play.grant_surcharge
            + self.card_surcharge(a.acting, play.card, play.mode, x);
        self.state
            .printed_cost_off_x(a.acting, play.card, play.mode, x)
            .apply(&mut pool, &mut blood);
        // A card rescue takes both rescue discounts and rescue surcharges
        // (owner, rules-qa 124.204, 131.2).
        if let (true, Target::Minion(t)) =
            (mode.effects.contains(&Effect::RescueAction), play.target)
        {
            let own =
                self.state
                    .printed_mod(t, Stat::RescueCost, crate::state::PrintedCtx::default());
            let surcharge = self.state.torpid_surcharge(Some(a.acting), t) as i32;
            let discount = self.state.rescue_discount(a.acting, t).0 as i32;
            blood = (blood as i32 + own + surcharge - discount).max(0) as u8;
        }
        let once = self.once_off_amount(&play, blood);
        let (pool, cost, used) = self.reduced_cost_with(a, pool, blood - once);
        let cost = self.blood_if_any(a.acting, play.card, play.mode, cost);
        // Lord Aaron: the frenzy toll, blood or pool.
        let (toll_pool, toll_blood) = match self.frenzy_toll(&play) {
            0 => (0, 0),
            t if play.toll_in_pool || self.state.minions[a.acting.index()].blood < cost + t => {
                (i32::from(t), 0)
            }
            t => (0, t),
        };
        (x, pool + toll_pool, cost + toll_blood, once, used)
    }

    /// Whether the action's card `play` can be paid as it resolves: an
    /// action card's cost, a bleed card's blood, a political card's blood
    /// and pool; `None` for another action.
    fn action_card_payable(&self, a: &ActionCtx, play: PlayCtx) -> Option<bool> {
        let blood = self.state.minions[a.acting.index()].blood;
        match a.kind {
            ActionKind::Card => {
                let (_, pool, cost, ..) = self.action_card_cost(a, play);
                Some(cost <= blood && pool <= self.state.seats[a.seat.index()].pool)
            }
            ActionKind::Bleed => Some(self.card_blood_due(a, play).0 <= blood),
            ActionKind::Political => {
                let pool = cards::pool_cost(&self.state, a.seat, play.card, play.target);
                Some(
                    self.card_blood_due(a, play).0 <= blood
                        && pool <= self.state.seats[a.seat.index()].pool,
                )
            }
            _ => None,
        }
    }

    /// Nergal's reduction declined as the card was announced, the card now
    /// unpayable without it and payable with it: offered (LSJ 20091021-2:
    /// "if he lost a blood during the course of an action that he could
    /// have paid for when announced"; rules-qa 96.3) — once.
    /// Charming Lobby's card with an X cost: X chosen as the action
    /// succeeds (LSJ 20100819).
    fn offer_named_x(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let x = a.card.filter(names_referendum).and_then(|p| {
            let (card, mode) = p.named?;
            let def = cards::lookup(card)?;
            matches!(def.modes[mode as usize].terms, Some(cards::Terms::XBlood)).then_some(())
        });
        if x.is_none() || a.named_x.is_some() {
            return false;
        }
        let (seat, minion) = (a.seat, a.acting);
        self.interrupts
            .push(crate::draws::Interrupt::NamedX { seat, minion });
        self.flow = Flow::Action;
        true
    }

    fn offer_reduction_at_resolution(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let Some(play) = a.card.filter(|p| !p.once_off) else {
            return false;
        };
        let with = PlayCtx {
            once_off: true,
            ..play
        };
        if a.once_off_asked
            || a.cost_paid_early
            || !self.once_off_available(&play)
            || self.action_card_payable(a, play) != Some(false)
            || self.action_card_payable(a, with) != Some(true)
        {
            return false;
        }
        let (seat, minion) = (a.seat, a.acting);
        self.action.as_mut().expect("action context").once_off_asked = true;
        self.interrupts
            .push(crate::draws::Interrupt::ReductionAtResolution { seat, minion });
        self.flow = Flow::Action;
        true
    }

    /// The blood a bleed or political action card `play` costs as it is
    /// paid, Nergal's reduction (the second value, spent with
    /// `spend_once_cost_off` once paid: rules-qa 60.7, 93.9) and the
    /// action's off, with the counters it takes.
    pub(crate) fn card_blood_due(
        &self,
        a: &ActionCtx,
        play: PlayCtx,
    ) -> (u8, u8, Vec<(CardId, u8)>) {
        let blood = self.card_blood(a.acting, play, play.x);
        let once = self.once_off_amount(&play, blood);
        let (_, blood, used) = self.reduced_cost_with(a, 0, blood - once);
        let blood = self.blood_if_any(a.acting, play.card, play.mode, blood);
        (blood, once, used)
    }

    /// A vampire's blood paying 1 of a `(pool, blood)` cost (Regina Blake),
    /// if it still has one and something is left to pay: the cost less it,
    /// and the payer, whose blood the caller burns as the cost is paid.
    pub(crate) fn blood_payment(
        &self,
        payer: Option<MinionId>,
        pool: &mut i32,
        blood: &mut u8,
    ) -> Option<MinionId> {
        let r = payer.filter(|r| {
            let v = &self.state.minions[r.index()];
            v.present() && v.blood > 0
        })?;
        if *pool > 0 {
            *pool -= 1;
        } else if *blood > 0 {
            *blood -= 1;
        } else {
            return None;
        }
        Some(r)
    }

    /// A card in play whose text burns it without counters (Secret Horde,
    /// Swiss Cut), emptied by another card's effect: burned now, unless its
    /// burn waits for its unlock phase's end (Powerbase: Barranquilla, LSJ
    /// 20050105-1).
    pub(crate) fn burn_if_emptied(&mut self, c: CardId) {
        let card = &self.state.cards[c.index()];
        if card.present()
            && card.counters == 0
            && cards::burns_without_counters(card.card)
            && !cards::burns_empty_at_unlock_phase_end(card.card)
        {
            self.burn_without_counters(c);
        }
    }

    /// Spend the counters paying a cost (`reduced_cost_with`'s usage); a
    /// Ravnos Carnival with none left is burned, and a card burning without
    /// counters (`burn_if_emptied`).
    pub(crate) fn spend_counters(&mut self, used: &[(CardId, u8)]) {
        for &(c, n) in used {
            let card = &mut self.state.cards[c.index()];
            card.counters -= n.min(card.counters);
            card.emptied_by.0 = None;
            if card.counters == 0
                && matches!(
                    self.state.cost_source_of(c),
                    Some(cards::CostSource::Carnival(_))
                )
            {
                self.burn_card_in_play(c);
            }
            self.burn_if_emptied(c);
        }
    }

    /// The cost reductions announced with an action card, taken now
    /// (`take_discounts`), the counters spent as the cost is paid.
    pub(crate) fn apply_announced_discounts(&mut self, play: &PlayCtx) {
        let (either, blood, counters) = self.take_discounts(play);
        let a = self.action.as_mut().expect("action");
        a.cost_reduction += either;
        a.blood_reduction += blood;
        a.counter_payments.extend(counters);
        a.blood_payer = play.blood_payer;
    }

    /// What an announced reduction takes off, if it still can (The Line and
    /// Ravnos Cache unlocked, The Shard with the Edge): blood or pool, blood
    /// only, or counters spent as the cost is paid; and how its card is
    /// taken (locked, burned: Focus the Blood).
    pub(crate) fn discount_kind(&self, seat: SeatId, c: CardId) -> Option<(Off, Taken)> {
        use cards::CostSource as S;
        let card = &self.state.cards[c.index()];
        if !card.present() {
            return None;
        }
        let free = !card.locked;
        match self.state.cost_source_of(c)? {
            S::Line if free => Some((Off::Blood, Taken::Lock)),
            S::Shard if free && self.state.seats[seat.index()].has_edge => {
                Some((Off::Either, Taken::Lock))
            }
            S::Cache if free => Some((Off::Counters, Taken::Lock)),
            S::Investment => Some((Off::Counters, Taken::Kept)),
            S::SunsetStrip if free => Some((Off::Either, Taken::Lock)),
            S::LockPool(_) if free => Some((Off::Either, Taken::Lock)),
            S::Billionaire => Some((Off::Either, Taken::LockBody)),
            S::Carnival(_) | S::Hackerspace | S::BearerEquip | S::HostCounters { .. } => {
                Some((Off::Counters, Taken::Kept))
            }
            S::FocusBlood | S::HostBurnedForDiscipline(_) => Some((Off::Blood, Taken::Burned)),
            S::HireRequiringClan { .. } => Some((Off::Either, Taken::Burned)),
            _ => None,
        }
    }

    /// `discounts` by what they take off (`discount_kind`): ("blood or
    /// pool", blood only, counters).
    pub(crate) fn discount_offs(
        &self,
        seat: SeatId,
        discounts: impl IntoIterator<Item = (CardId, u8)>,
    ) -> (u8, u8, Vec<(CardId, u8)>) {
        let (mut either, mut blood, mut counters) = (0, 0, Vec::new());
        for (c, n) in discounts {
            match self.discount_kind(seat, c) {
                Some((Off::Either, _)) => either += n,
                Some((Off::Blood, _)) => blood += n,
                Some((Off::Counters, _)) => counters.push((c, n)),
                None => {}
            }
        }
        (either, blood, counters)
    }

    /// The reductions picked for `ctx`'s card, taken (The Line, The Shard
    /// with the Edge, Ravnos Cache locked; Focus the Blood burned):
    /// `discount_offs`, the counters spent as the cost is paid.
    pub(crate) fn take_discounts(&mut self, ctx: &PlayCtx) -> (u8, u8, Vec<(CardId, u8)>) {
        let discounts: Vec<(CardId, u8)> = ctx.discounts.into_iter().flatten().collect();
        let offs = self.discount_offs(ctx.seat, discounts.iter().copied());
        for (c, _) in discounts {
            match self.discount_kind(ctx.seat, c) {
                Some((_, Taken::Lock)) => self.state.cards[c.index()].locked = true,
                Some((_, Taken::LockBody)) => {
                    if let Some(b) = self.state.cards[c.index()].body {
                        self.state.minions[b.index()].locked = true;
                    }
                }
                Some((_, Taken::Burned)) => self.burn_card_in_play(c),
                _ => {}
            }
        }
        offs
    }

    /// `(pool, blood)` after its reductions, as paid (rules-qa 36.2): "blood or
    /// pool" first, then blood only, then each counter source for what it
    /// covers (Ravnos Cache, Hackerspace, Trophy: Wealth: pool first; Ravnos
    /// Carnival: blood only; Alan Sovereign's investments: pool only), with the
    /// counters each takes. The one reckoning of a cost: the payment, the cost
    /// terms' pass (`play_cost`) and the play's offer (`with_potential`).
    pub(crate) fn reduced(
        &self,
        pool: i32,
        blood: u8,
        (either, blood_only, counters): (u8, u8, &[(CardId, u8)]),
    ) -> (i32, u8, Vec<(CardId, u8)>) {
        let (mut pool, mut blood) = (pool, blood);
        crate::plays::reduce(&mut pool, &mut blood, either);
        blood = blood.saturating_sub(blood_only);
        let mut used = Vec::new();
        for &(c, x) in counters {
            let avail = x.min(self.state.cards[c.index()].counters);
            let source = self.state.cost_source_of(c);
            // Alan Sovereign's investments: the pool cost only.
            let pool_only = source == Some(cards::CostSource::Investment);
            let pool_first = matches!(
                source,
                Some(
                    cards::CostSource::Cache
                        | cards::CostSource::Hackerspace
                        | cards::CostSource::BearerEquip
                )
            ) && pool > 0;
            let n = if pool_first || pool_only {
                let n = avail.min(pool.max(0) as u8);
                pool -= n as i32;
                n
            } else {
                let n = avail.min(blood);
                blood -= n;
                n
            };
            used.push((c, n));
        }
        (pool, blood, used)
    }

    /// Note an attempt failed short of the stealth, `owner`'s decline, when
    /// `Engine::short_declines` keeps them: the seats from the acting
    /// Methuselah through `owner` with more than one option in the block
    /// window an engine before rules-qa 82.1 reopened.
    fn note_short_decline(&mut self, owner: SeatId) {
        if self.short_declines.is_none() {
            return;
        }
        let real = self.action.clone().expect("action context");
        let mut old = real.clone();
        old.state = ActionState::Open;
        old.declined.retain(|&s| s != owner);
        old.window = OrderedWindow::new(old.order.clone());
        let through = old
            .order
            .iter()
            .position(|&s| s == owner)
            .expect("the blocker's Methuselah in the order")
            + 1;
        self.action = Some(old);
        let mut asked = Vec::new();
        for _ in 0..through {
            if let Some(req) = self.action_request() {
                if req.options.len() > 1 {
                    asked.push(crate::game::Reasked {
                        seat: req.seat,
                        futile: self.futile_blocks(&req),
                    });
                }
            }
            self.action.as_mut().expect("action context").window.pass();
        }
        self.action = Some(real);
        if let Some(notes) = self.short_declines.as_mut() {
            notes.push(asked);
        }
    }

    /// The attempting minion resigns its attempt: back to A, where it may
    /// attempt again (LSJ 20031121-2).
    pub(crate) fn resign_attempt(&mut self) {
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::Open;
        a.joint = None;
        a.fresh_window();
    }

    /// Burn the top `n` cards of `s`'s library.
    pub(crate) fn burn_library_top(&mut self, s: SeatId, n: u8) {
        for _ in 0..n {
            if let Some((c, copy)) = self.state.seats[s.index()].library.take_top() {
                self.state.seats[s.index()].to_ash(c, copy);
            }
        }
    }

    /// The cards burning as their host's attempt to block a vampire failed
    /// (No Secrets From the Magaji), read at each settle and as the action
    /// ends.
    pub(crate) fn failed_block_burns(&self) -> Vec<CardId> {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return Vec::new();
        };
        if !st.minions[a.acting.index()].is_vampire() {
            return Vec::new();
        }
        st.in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::BurnsWhenHostFailsToBlockVampire)
            .map(|l| l.source)
            .filter(|&c| {
                st.cards[c.index()].present()
                    && st.cards[c.index()]
                        .host
                        .is_some_and(|h| a.failed_attempts.iter().any(|&(m, _)| m == h))
            })
            .collect()
    }

    /// As `block_candidates`, locked minions included if `ignore_lock`.
    fn block_candidates_locked(
        &self,
        a: &ActionCtx,
        seat: SeatId,
        ignore_lock: bool,
    ) -> Vec<MinionId> {
        let st = &self.state;
        st.minions_of(seat)
            .chain(self.fury_tokens(a, seat))
            .filter(|m| {
                let v = &st.minions[m.index()];
                !v.in_torpor
                    && !v.incapacitated
                    && !v.is_expelled()
                    && (ignore_lock
                        || !v.locked
                        || a.woken.contains(m)
                        || a.aus_unlocked.contains(m)
                        || a.blocks_locked(st, *m))
                    && !a.barred_blockers.contains(m)
                    && st.tether_holds(*m)
                    && self.block_toll(a, *m).is_some()
                    && !self.blocker_barred(a, *m)
            })
            .collect()
    }

    /// The action's and the cards' bars on `m` blocking it, read live: as
    /// attempts are offered, and against the attempt under way after each
    /// effect resolves in the action (`apply_action_effect`: Daring the Dawn
    /// played into a vampire's attempt fails it, owner, rules-qa 92.1).
    fn blocker_barred(&self, a: &ActionCtx, m: MinionId) -> bool {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let vampire_acting = !st.minions[a.acting.index()].is_ally();
        // Ravager: "non-changelings cannot block this Kiasyd's undirected
        // hunt actions".
        let only = st
            .only_subtype_blocks_undirected_hunts(a.acting)
            .filter(|_| a.is_hunt() && a.directed_seat(st).is_none());
        // Sonja Blue "may block as an ally": the bars reading the blocker's
        // status, barred only if barred as either (LSJ 20050224-1).
        let as_ally =
            st.printed_mod(m, Stat::BlocksAsAlly, crate::state::PrintedCtx::default()) > 0;
        a.barred_seats.contains(&v.owner)
            || (vampire_acting && st.cannot_block_vampires(m))
            || st.shuns(m, a.acting)
            || st.cannot_block(m, a.acting, a.directed_seat(st).is_some())
            || (st.printed_mod(
                m,
                cards::Stat::CannotBlockUnlessAimedAt,
                crate::state::PrintedCtx::default(),
            ) > 0
                && !a.aims_at(st, m))
            || st.unblockable(a.acting, a.kind)
            || only.is_some_and(|l| !st.has_subtype(m, l))
            || a.unblockable
            || (self.status_barred(a, m, v.is_ally(), v.is_vampire())
                && (!as_ally || self.status_barred(a, m, true, false)))
    }

    /// `blocker_barred`'s bars reading whether the blocker is an ally or a
    /// vampire, `m` read as `ally` / `vampire`.
    fn status_barred(&self, a: &ActionCtx, m: MinionId, ally: bool, vampire: bool) -> bool {
        let st = &self.state;
        // "Allies cannot block this action / this Anarch" (Visions of
        // Gehenna, Invigorate [dom], Libertas).
        let no_allies = a.allies_cannot_block || st.allies_cannot_block(a.acting);
        // "Vampires with capacity 3 or less cannot block Rexton".
        let small = st
            .printed_mod(
                a.acting,
                cards::Stat::SmallVampiresCannotBlock,
                crate::state::PrintedCtx::default(),
            )
            .max(0);
        // The action's own bars (Project, Notorious Brutality) read
        // capacities as the acting player does (Orun's; rules-qa 109.50);
        // the Signet by its card's player; Rexton's printed bar plainly.
        let acting_seat = st.minions[a.acting.index()].owner;
        let v = &st.minions[m.index()];
        (vampire && st.big_cannot_block(a.acting, m))
            // Polaris Coach: only in a directed action targeting it.
            || (vampire
                && st.bears(m, cards::Modifier::BearerBlocksAndReactsOnlyWhenTargeted)
                && !(a.directed_seat(st).is_some() && a.target_minions().any(|t| t == m)))
            || (no_allies && ally)
            || a.allies_block_only
                .is_some_and(|l| ally && !st.ally_of(m, &[l]))
            || (small > 0 && vampire && st.capacity_of(m).is_some_and(|c| (c as i32) <= small))
            || (a.vampires_cannot_block && !ally)
            || a.small_monsters_cannot_block.is_some_and(|(cap, pool)| {
                if vampire {
                    st.capacity_by(m, acting_seat).is_some_and(|c| c < cap)
                } else {
                    // A pool cost printed, read narrowly: an ally costing
                    // blood is not barred.
                    st.is_monster(m)
                        && v.kind.ally_card().is_some_and(|c| {
                            matches!(LIBRARY[c as usize].pool_cost,
                                crate::library::Cost::Fixed(n) if n < pool)
                        })
                }
            })
            || (vampire
                && !st.is_infernal(m)
                && st
                    .capacity_by(m, acting_seat)
                    .is_some_and(|c| c < a.small_non_infernal_cannot_block))
            || (a.titled_cannot_block && !ally && st.title_of(m) != crate::crypt::Title::None)
            || st.layers.iter().any(|l| {
                l.scope == Scope::Action
                    && (matches!(l.modifier, cards::Modifier::CannotBlockWithout(d)
                        if !st.has_discipline(m, d))
                        || (l.modifier == cards::Modifier::CannotBlockUntitled
                            && (ally || st.title_of(m) == crate::crypt::Title::None)))
            })
            || a.class_bars.iter().any(|&(allies, vampires)| {
                if ally {
                    match allies {
                        cards::AllyBar::None => false,
                        cards::AllyBar::All => true,
                        cards::AllyBar::NonMortal => !st.is_mortal(m),
                    }
                } else if vampire {
                    match vampires {
                        cards::VampireBar::None => false,
                        cards::VampireBar::YoungerThanActing => {
                            st.younger_by(m, a.acting, acting_seat)
                        }
                        cards::VampireBar::CapacityBelow(n) => {
                            st.capacity_by(m, acting_seat).is_some_and(|c| c < n)
                        }
                    }
                } else {
                    false
                }
            })
    }

    /// Unleash Hell's Fury of `seat`'s, in play, against an action directed
    /// at them: its token, out of play until it attempts (the same minion
    /// for every attempt, LSJ 20100210).
    fn fury_tokens(&self, a: &ActionCtx, seat: SeatId) -> Vec<MinionId> {
        let st = &self.state;
        if !a.directed_seats(st).contains(seat) {
            return Vec::new();
        }
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                matches!(v.kind, crate::state::MinionKind::Fury { id, .. }
                    if !v.in_play && st.cards[id.index()].present()
                        && st.card_controller(id) == seat)
            })
            .collect()
    }

    /// Could `m`'s block attempt, made by `seat`, still meet the action's
    /// stealth, as `seat` sees it (rules-qa 48.5, 66.2)? Every attempt is
    /// offered all the same (73.8): for an interface hiding futile ones and
    /// the scripted bots declining them.
    /// True with no action under way.
    pub fn block_can_reach(&self, seat: SeatId, m: MinionId) -> bool {
        self.action
            .as_ref()
            .is_none_or(|a| self.intercept_reachable(a, seat, m) >= a.stealth(&self.state))
    }

    /// Is `req` a block window offering, beside its pass, only attempts
    /// that cannot reach the stealth: the window elided before rules-qa
    /// 73.8?
    pub fn futile_blocks(&self, req: &DecisionRequest) -> bool {
        req.window == WindowLabel::ActionBlock
            && req.options.contains(&Choice::Pass)
            && req.options.iter().all(|o| match *o {
                Choice::Pass => true,
                Choice::DeclareBlock { minion } => !self.block_can_reach(req.seat, minion),
                _ => false,
            })
    }

    /// Would `seat`'s pass in the block window be its final decline to
    /// block: no attempt pending, `seat` entitled to one and not declined
    /// yet (rules-qa 1.3, rulebook A.3)?
    pub fn pass_declines_block(&self, seat: SeatId) -> bool {
        self.action.as_ref().is_some_and(|a| {
            a.state == ActionState::Open
                && !a.declined.contains(&seat)
                && self.eligible_blockers(a).contains(&seat)
        })
    }

    /// Is it `seat`'s moment to block the action under way: its own
    /// minion attempting, or it may attempt now and every would-be blocker
    /// before it in the order declined (the prey's before the predator's)?
    /// For an interface showing a wake only then (the owner, 2026-10-17).
    pub fn block_moment(&self, seat: SeatId) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        match a.state {
            ActionState::Attempt(x) if self.state.minions[x.index()].owner == seat => true,
            ActionState::Open | ActionState::Attempt(_) => {
                let eligible = self.eligible_blockers(a);
                eligible.contains(&seat)
                    && !a.declined.contains(&seat)
                    && a.order
                        .iter()
                        .take_while(|&&s| s != seat)
                        .all(|s| !eligible.contains(s) || a.declined.contains(s))
            }
            _ => false,
        }
    }

    /// An upper bound on the intercept `m`'s attempt could reach (rules-qa
    /// 48.5). `action_advance`'s closure comparison is the rule.
    fn intercept_reachable(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> i32 {
        let st = &self.state;
        // A Methuselah other than the acting one who could strip the
        // stealth (Night Terrors), the blocker's own or a third party
        // (rules-qa 1.2): any attempt may still succeed.
        if self.stealth_strippable(a, seat) {
            return i32::MAX;
        }
        // Intercept gained earlier counts (rules-qa 15.2); conditional
        // intercept too, its condition may hold by closure.
        let conditional: i32 = a
            .conditional
            .iter()
            .filter(|c| c.stat == cards::Stat::Intercept && c.to == m)
            .map(|c| c.n as i32)
            .sum();
        // What the attempt has already (may be negative: Form of the Bat
        // [pro]), then what it could still gain.
        let base = a.host_intercept(st, m) + a.given_intercept(m) + conditional;
        let mut total = self.printed_intercept_reach(seat, m);
        // Burns for intercept granted, once each (rules-qa 79.1), and one a
        // vampire ability could still grant (Marciana Giovanni).
        let blood = st.minions[m.index()].blood;
        let granted = a.burn_for_intercept.iter().filter(|&&x| x == m).count();
        let grantable = st.minions[m.index()].is_vampire()
            && st.minions.iter().enumerate().any(|(i, x)| {
                let v = MinionId(i as u32);
                x.present()
                    && !x.locked
                    && !st.seats[x.owner.index()].ousted
                    && cards::vampire_of(x).is_some_and(|d| {
                        d.abilities.iter().enumerate().any(|(ai, ab)| {
                            ab.effects.contains(&Effect::TargetBurnsBloodForIntercept)
                                && !a.abilities_used.contains(
                                    &cards::AbilitySource::Vampire(v).action_key(ai as u8),
                                )
                        })
                    })
            });
        total = total.saturating_add(
            (granted + usize::from(grantable) + usize::from(a.printed_burn_open(st, m)))
                .min(blood as usize)
                .min(u8::MAX as usize) as u8,
        );
        // Special Report's pool grant, while there is pool to burn.
        if a.pool_for_intercept.contains(&(m, seat)) && st.seats[seat.index()].pool > 0 {
            total = total.saturating_add(1);
        }
        for &card in &st.seats[seat.index()].hand {
            let Some(def) = cards::lookup(card) else {
                continue;
            };
            let mut per_card = 0u8;
            for (mi, mode) in def.modes.iter().enumerate() {
                if !cards::has_disciplines(st, m, card, mi) {
                    continue;
                }
                if mode.requires.contains(&cards::Requirement::DirectedAtYou)
                    && !a.directed_seats(st).contains(seat)
                {
                    continue;
                }
                // One play per card: the best mode of each card adds, its
                // conditional intercept counted (optimistic).
                let best = mode
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::AddIntercept(n)
                        | Effect::If {
                            then: Effect::AddIntercept(n),
                            ..
                        } => *n,
                        // Given to the attempting minion (Organized
                        // Resistance: a baron's +1 to an attempting Anarch,
                        // itself included).
                        Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                        // Coterie Tactics: the best partner's own
                        // intercept, its bars aside.
                        Effect::JointAttemptBlock => st
                            .minions_of(seat)
                            .filter(|&o| {
                                let v = &st.minions[o.index()];
                                o != m
                                    && v.is_vampire()
                                    && v.ready()
                                    && !v.locked
                                    && st.sect_of(o).is_some()
                                    && st.sect_of(o) == st.sect_of(m)
                            })
                            .map(|o| a.own_intercept(st, o).clamp(0, u8::MAX as i32) as u8)
                            .max()
                            .unwrap_or(0),
                        // Gestalt: at most its circle's Blood Brothers
                        // with blood, itself included.
                        Effect::CircleIntercept { .. } => {
                            st.minions_of(seat)
                                .filter(|&o| {
                                    let v = &st.minions[o.index()];
                                    v.ready()
                                        && v.blood > 0
                                        && (o == m || st.same_circle_for_play(m, o))
                                })
                                .count() as u8
                        }
                        _ => 0,
                    })
                    .sum();
                per_card = per_card.max(best);
            }
            total = total.saturating_add(per_card);
            // Each intercept card played is replaced from the library, and
            // the draw may be another (rules-qa 48.5): with one to play and
            // a library to draw from, any stealth may yet be met.
            if per_card > 0 && !st.seats[seat.index()].library.is_empty() {
                return i32::MAX;
            }
        }
        // Unused intercept abilities of the cards on `m` (Bowl of
        // Convergence [AUS]).
        for (ci, c) in st.cards.iter().enumerate() {
            if !c.present() || c.host != Some(m) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            for (ai, ab) in def
                .abilities
                .iter()
                .enumerate()
                .filter(|(_, ab)| ab.windows.contains(&Window::ActionStealthIntercept))
            {
                if ab.limit == Some(Limit::PerAction)
                    && a.abilities_used.contains(
                        &cards::AbilitySource::Card(CardId(ci as u32)).action_key(ai as u8),
                    )
                {
                    continue;
                }
                if !ab.requires.iter().all(|&r| cards::holds_for_host(r, st, m)) {
                    continue;
                }
                for e in ab.effects {
                    match *e {
                        Effect::AddIntercept(n) => total = total.saturating_add(n),
                        // Dogged Pursuit's burn for +1 intercept.
                        Effect::AttemptingIntercept(n) if n > 0 => {
                            total = total.saturating_add(n as u8)
                        }
                        _ => {}
                    }
                }
            }
        }
        // Intercept a card on another of `seat`'s minions gives the
        // attempting minion (Donate: an imbued's power for another mortal),
        // its host able to react; the rest optimistic.
        for (ci, c) in st.cards.iter().enumerate() {
            let Some(h) = c.host.filter(|&h| h != m) else {
                continue;
            };
            let v = &st.minions[h.index()];
            if !c.present() || v.owner != seat || !v.ready() || v.locked && !a.woken.contains(&h) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            for (ai, ab) in def.abilities.iter().enumerate() {
                let fits = ab.requires.iter().all(|r| match *r {
                    cards::Requirement::AttemptingAllyOf(labels) => st.ally_of(m, labels),
                    _ => true,
                });
                let used = ab.limit == Some(Limit::PerAction)
                    && a.abilities_used.contains(
                        &cards::AbilitySource::Card(CardId(ci as u32)).action_key(ai as u8),
                    );
                let others = ab
                    .requires
                    .contains(&cards::Requirement::YourAttemptNeedsIntercept);
                if !ab.windows.contains(&Window::ActionStealthIntercept) || !others || !fits || used
                {
                    continue;
                }
                for e in ab.effects {
                    if let Effect::AttemptingIntercept(n) = *e {
                        total = total.saturating_add(n.max(0) as u8);
                    }
                }
            }
        }
        total = total.saturating_add(self.location_intercept_reach(seat, m));
        total = total.saturating_add(self.stealth_reduction_reach(a));
        base + total as i32 + ActionCtx::intercept_mods(st, m, st.minions[a.acting.index()].owner)
    }

    /// The stealth any reacting Methuselah's abilities in play can still
    /// take off (Screamer, Aranthebes): as good as intercept (rules-qa 66.2).
    fn stealth_reduction_reach(&self, a: &ActionCtx) -> u8 {
        let st = &self.state;
        let mut used: Vec<(CardId, u8)> = Vec::new();
        let mut total = 0u8;
        for s in (0..st.seats.len()).map(|i| SeatId(i as u8)) {
            if s == a.seat || st.seats[s.index()].ousted {
                continue;
            }
            for c in self.ability_options(s, Window::ReactionDuringAction) {
                let Choice::UseAbility {
                    source: cards::AbilitySource::Card(id),
                    ability,
                    ..
                } = c
                else {
                    continue;
                };
                if used.contains(&(id, ability)) {
                    continue;
                }
                used.push((id, ability));
                let Some(def) = cards::lookup(st.cards[id.0 as usize].card) else {
                    continue;
                };
                for e in def.abilities[ability as usize].effects {
                    if let Effect::ReduceStealth(n) = *e {
                        total = total.saturating_add(n);
                    }
                }
            }
        }
        total
    }

    /// An upper bound on the intercept unlocked cards in play (not on `m`)
    /// can give `m`'s attempt, any Methuselah's (Market Square, KRCG News
    /// Radio; rules-qa 1.3).
    fn location_intercept_reach(&self, seat: SeatId, m: MinionId) -> u8 {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let mut total = 0u8;
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            // An ally's own card locks through its body (Political
            // Antagonist).
            let locked = match c.body {
                Some(b) => st.minions[b.index()].locked,
                None => c.locked,
            };
            if !c.present() || locked || c.host == Some(m) || c.body == Some(m) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            let controller = st.card_controller(id);
            if st.seats[controller.index()].ousted {
                continue;
            }
            let political = self
                .action
                .as_ref()
                .is_some_and(|a| a.kind == crate::decision::ActionKind::Political);
            let best = def
                .abilities
                .iter()
                .filter(|ab| {
                    (ab.actor == cards::Actor::Controller
                        || ab.actor == cards::Actor::Host && c.body.is_some())
                        && ab.windows.contains(&Window::ActionStealthIntercept)
                        && ab.requires.iter().all(|&r| match r {
                            cards::Requirement::YourAttemptNeedsIntercept => controller == seat,
                            // More than its pool cost: a last pool paid gives
                            // no intercept (rules-qa 101.3).
                            cards::Requirement::OthersAttemptNeedsIntercept => {
                                controller != seat
                                    && st.seats[controller.index()].pool
                                        > ab.effects
                                            .iter()
                                            .map(|e| match e {
                                                Effect::PayPool(n) => *n as i32,
                                                _ => 0,
                                            })
                                            .sum::<i32>()
                            }
                            cards::Requirement::AttemptingClan(k) => st.clan_or_creed(m) == Some(k),
                            cards::Requirement::AttemptingCapacityAtLeast(n) => {
                                st.capacity_of(m).is_some_and(|c| c >= n)
                            }
                            cards::Requirement::AttemptingSectIn(s) => {
                                st.sect_of(m).is_some_and(|x| s.contains(&x))
                            }
                            cards::Requirement::NotFirstActionOfPhase => st.phase_actions >= 2,
                            cards::Requirement::IsPolitical => political,
                            _ => true,
                        })
                })
                .map(|ab| {
                    ab.effects
                        .iter()
                        .map(|e| match e {
                            Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                            // Powerbase: Berlin's X, up to its blood.
                            Effect::AttemptingInterceptX => c.counters,
                            _ => 0,
                        })
                        .sum::<u8>()
                })
                // The Rumor Mill: any vampire with blood may be chosen to buy
                // 1 intercept, by a third party too (ANK 20200607).
                .chain(def.abilities.iter().filter_map(|ab| {
                    (ab.effects.contains(&Effect::TargetBurnsBloodForIntercept)
                        && v.blood > 0
                        && v.is_vampire())
                    .then_some(1)
                }))
                .max()
                .unwrap_or(0);
            total = total.saturating_add(best);
        }
        total
    }

    /// An upper bound on the intercept `m` can get from abilities printed on
    /// `seat`'s vampires, or any Methuselah's for "a blocking minion" (Maris
    /// Streck): a use per blood burned or card discarded (Maris Streck, rules-qa
    /// 79.3), once per action when so limited (rules-qa 15.2).
    fn printed_intercept_reach(&self, seat: SeatId, m: MinionId) -> u8 {
        let st = &self.state;
        let mut total = 0u8;
        let vampires = st
            .minions
            .iter()
            .enumerate()
            .filter(|(_, x)| x.present() && !st.seats[x.owner.index()].ousted)
            .map(|(i, x)| (MinionId(i as u32), x.owner));
        for (v, owner) in vampires {
            let Some(def) = cards::vampire_of(&st.minions[v.index()]) else {
                continue;
            };
            for (ai, ab) in def.abilities.iter().enumerate().filter(|(_, ab)| {
                ab.windows.contains(&Window::ActionStealthIntercept)
                    && (owner == seat
                        || ab
                            .requires
                            .contains(&cards::Requirement::AnyAttemptNeedsIntercept))
            }) {
                let per_use: u8 = ab
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                        Effect::AddIntercept(n) if v == m => *n,
                        Effect::AddInterceptX if v == m => 1,
                        _ => 0,
                    })
                    .sum();
                if per_use == 0 {
                    continue;
                }
                let uses = match ab.terms {
                    Some(cards::Terms::Discard { n, of }) => {
                        (st.hand_picks(owner, of).len() / n.max(1) as usize).min(u8::MAX as usize)
                            as u8
                    }
                    Some(cards::Terms::DiscardAny { of }) => {
                        st.hand_picks(owner, of).len().min(u8::MAX as usize) as u8
                    }
                    _ if ab
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::HostBurnBlood(_))) =>
                    {
                        st.minions[v.index()].blood
                    }
                    _ => 1,
                };
                let uses = match ab.limit {
                    Some(Limit::PerAction) => {
                        let used = self.action.as_ref().is_some_and(|a| {
                            a.abilities_used
                                .contains(&cards::AbilitySource::Vampire(v).action_key(ai as u8))
                        });
                        if used {
                            0
                        } else {
                            uses.min(1)
                        }
                    }
                    _ => uses,
                };
                total = total.saturating_add(per_use.saturating_mul(uses));
            }
        }
        total
    }

    /// Windows open for `seat` in the action's current state.
    fn action_windows(a: &ActionCtx, seat: SeatId) -> Vec<Window> {
        // Ended by Change of Target or Mirror Walk: nothing more is played
        // (LSJ 20010803-1, RTR 20180719), though its after-resolution
        // window still opens for the effects due there (Daring the Dawn).
        if a.ended_early || (a.end_on_block && a.outcome == Some(Outcome::Blocked)) {
            return Vec::new();
        }
        let acting = seat == a.seat;
        match a.state {
            ActionState::AsAnnounced => {
                if acting {
                    vec![Window::ActionAsAnnounced]
                } else {
                    vec![Window::ReactionAsAnnounced]
                }
            }
            ActionState::Open | ActionState::Attempt(_) => {
                let attempt = matches!(a.state, ActionState::Attempt(_));
                if acting && attempt {
                    vec![
                        Window::ActionDuring,
                        Window::ActionStealthIntercept,
                        Window::ActionBlockAttempt,
                    ]
                } else if acting {
                    vec![Window::ActionDuring, Window::ActionStealthIntercept]
                } else {
                    vec![
                        Window::ReactionDuringAction,
                        Window::ActionStealthIntercept,
                        Window::Wake,
                        Window::ReactionUnlock,
                        Window::ReactionUnlockAttempt,
                    ]
                }
            }
            // After a Major Boon, only what is played "when the action would
            // be successful" (LSJ 20090205).
            ActionState::Declined if a.bleed_payer.is_some() => vec![],
            ActionState::Declined => {
                if acting {
                    vec![Window::ActionDuring]
                } else {
                    vec![
                        Window::ReactionDuringAction,
                        Window::ActionBlocksDeclined,
                        Window::Wake,
                        Window::ReactionUnlock,
                    ]
                }
            }
            ActionState::WouldSucceed if !a.failed => vec![Window::ActionWouldBeSuccessful],
            ActionState::WouldSucceed => vec![],
            // Siren's Lure's combat still to come: "after block resolution"
            // waits for every chained combat (ANK 20250716).
            ActionState::AfterCombat if a.queued_combat.is_some_and(|q| q.after_resolution) => {
                vec![]
            }
            // A wake after combat or resolution, for the reactions played
            // there (LSJ 20091123: "Can be played or used after action
            // resolution").
            ActionState::AfterCombat if acting => vec![Window::ActionAfterCombat],
            ActionState::AfterCombat => vec![Window::ActionAfterCombat, Window::Wake],
            ActionState::AfterResolution if acting => vec![Window::ActionAfterResolution],
            ActionState::AfterResolution => vec![Window::ActionAfterResolution, Window::Wake],
            ActionState::AfterDiablerie(..) => vec![Window::ActionAfterDiablerie],
            ActionState::QueuedCombat => vec![Window::ActionQueuedCombat],
            // Continued as if unblocked (Crypt's Sons): no combat to react
            // to (ANK 20210131).
            ActionState::Blocked(_) if a.continued || a.combat_at_once => vec![],
            ActionState::Blocked(_) => vec![Window::ActionBlocked],
        }
    }

    pub(crate) fn action_request(&self) -> Option<DecisionRequest> {
        let a = self.action.as_ref().expect("action context");
        if self.acting_gone(a) || a.fail_combat.is_some() {
            return None;
        }
        let seat = a.window.current()?;
        let mut options = vec![Choice::Pass];
        // A failed action cannot be blocked any more (it ends as the
        // blocks close).
        if a.state == ActionState::Open
            && !a.failed
            && !a.ended_early
            && self.eligible_blockers(a).contains(&seat)
            && !a.declined.contains(&seat)
        {
            // Every legal attempt, a futile one included (rules-qa 73.8).
            for m in self.block_candidates(a, seat) {
                if !a.failed_alike(&self.state, m) {
                    options.push(Choice::DeclareBlock { minion: m });
                }
            }
        }
        // A change of blocker (rules-qa 48.3).
        if matches!(a.state, ActionState::Attempt(_))
            && !a.failed
            && !a.declined.contains(&seat)
            && self.eligible_blockers(a).contains(&seat)
        {
            for m in self.block_candidates(a, seat) {
                if a.changes_blocker(&self.state, seat, m) && !a.failed_alike(&self.state, m) {
                    options.push(Choice::DeclareBlock { minion: m });
                }
            }
        }
        // Only after a block's combat: an unblocked action has nothing to
        // continue (rules-qa 17.3).
        // Not while a combat is queued (ANK 20250613).
        if a.state == ActionState::AfterCombat
            && seat == a.seat
            && !a.resolved
            && a.queued_combat.is_none_or(|q| q.after_resolution)
        {
            if let Some((blood, _)) = a.continuation {
                let m = &self.state.minions[a.acting.index()];
                // A directed action whose target Methuselah left the game
                // mid-combat (DESIGN §10.8) has nothing to continue against.
                let target_gone = self
                    .directed_target(a)
                    .is_some_and(|t| self.state.seats[t.index()].ousted);
                if m.ready() && m.blood >= blood && !target_gone {
                    options.push(Choice::ContinueAction);
                }
            }
        }
        // Special Report: 1 pool for +1 intercept, likewise.
        if let ActionState::Attempt(m) = a.state {
            if a.pool_for_intercept.contains(&(m, seat))
                && self.state.seats[seat.index()].pool > 0
                && a.stealth(&self.state) > a.intercept_of(&self.state, m)
            {
                options.push(Choice::BurnPool);
            }
        }
        // Burn 1 blood for +1 intercept while the attempt needs intercept,
        // once each grant, or once the acting vampire's printed one.
        if let ActionState::Attempt(m) = a.state {
            let v = &self.state.minions[m.index()];
            if v.owner == seat
                && v.blood > 0
                && (a.burn_for_intercept.contains(&m) || a.printed_burn_open(&self.state, m))
                && a.stealth(&self.state) > a.intercept_of(&self.state, m)
            {
                options.push(Choice::BurnBloodForIntercept { minion: m });
            }
        }
        // Enchanting Gaze [PRE][PRO]: the acting Methuselah's counter on the
        // minion attempting to block.
        if let ActionState::Attempt(m) = a.state {
            if seat == a.seat
                && a.corruption_fails > 0
                && self.state.minions[m.index()].corruption_of(seat) > 0
            {
                options.push(Choice::BurnCorruptionToFail { minion: m });
            }
        }
        // Revelation of the Serpent [PRE][PRO]: none if the bled Methuselah
        // was ousted (ANK 20220210); an unlocked vampire may, to no effect
        // (rules-qa 25.5), as may one under "cannot unlock".
        if a.state == ActionState::AfterResolution
            && seat == a.seat
            && a.corruption_unlock > 0
            && a.bleed_successful
            && self.state.minions[a.acting.index()].present()
        {
            let prey = a.bleed_target.expect("bleed target");
            for m in self.state.minions_of(prey) {
                if self.state.minions[m.index()].corruption_of(seat) >= a.corruption_unlock {
                    options.push(Choice::BurnCorruptionToUnlock { minion: m });
                }
            }
        }
        // Shroudsight: once, after resolution, a blocked action's too
        // (rules-qa 55.5).
        if a.state == ActionState::AfterResolution && seat == a.seat {
            options.extend(
                self.ash_to_top_cards(a)
                    .into_iter()
                    .map(|card| Choice::TakeFrom {
                        zone: crate::decision::Zone::AshHeap,
                        card,
                    }),
            );
        }
        // Paths in Two Worlds [OBL]: after a successful action.
        if a.state == ActionState::AfterResolution
            && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
        {
            for &(m, n) in &a.after_resolution_unlocks {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() && v.blood >= n {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Shell Game: its locked Blood Brothers, up to its count.
        if a.state == ActionState::AfterResolution
            && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
            && a.pick_unlocks.1 > 0
        {
            for &m in &a.pick_unlocks.0 {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Gifts From Hereafter [DOM]/[OBL]: its vampire's blood for the
        // acting ally's unlock, a blocked bleed's too (rules-qa 55.5).
        if a.state == ActionState::AfterResolution {
            let acting = &self.state.minions[a.acting.index()];
            if acting.present() && acting.locked {
                for &(payer, n) in &a.unlock_paid_by {
                    let p = &self.state.minions[payer.index()];
                    if p.owner == seat && p.present() && p.blood >= n {
                        options.push(Choice::UnlockForBlood { minion: a.acting });
                        break;
                    }
                }
            }
        }
        // Enthrall [OBF]/[PRE]: "this vampire can burn 1 blood to draw 1
        // card from your crypt" — from an empty one too, drawing nothing
        // (LSJ 20060620).
        if a.state == ActionState::AfterResolution && a.bleed_successful && seat == a.seat {
            if let Some((m, n)) = a.crypt_for_blood {
                let v = &self.state.minions[m.index()];
                if v.present() && v.blood >= n {
                    options.push(Choice::DrawCrypt);
                }
            }
        }
        // Truth in Darkness [OBL]: the blocker's unlock for blood, after
        // block resolution.
        if a.state == ActionState::AfterCombat {
            for &(m, n) in &a.after_block_unlocks {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() && v.blood >= n {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Damage after resolution (Daring the Dawn): the acting Methuselah
        // orders it among the after-resolution effects, and resolves it
        // before passing (owner, 2026-09-26: rules-qa 23.3).
        let damage_pending = a.state == ActionState::AfterResolution
            && seat == a.seat
            && (a.damage_after.total() > 0 || a.zero_bleed_burn() > 0 || a.burn_after > 0)
            && a.outcome.is_some();
        if damage_pending {
            options.retain(|o| *o != Choice::Pass);
            options.push(Choice::TakeDamageAfterResolution);
        }
        // Day Operation's torpor: ordered alike (LSJ 20040120-2).
        if a.state == ActionState::AfterResolution
            && seat == a.seat
            && a.torpor_after
            && a.outcome.is_some()
        {
            options.retain(|o| *o != Choice::Pass);
            options.push(Choice::TorporAfterResolution);
        }
        let windows = Self::action_windows(a, seat);
        options.extend(self.impulse_options(seat, &windows));
        // A diablerie its combat made, the combat suspended: the combat
        // cards keyed to a diablerie (Slake the Thirst [san]; advanced rules
        // §3.7.8.1, ANK 20201228), no other (rules-qa 88.4).
        if matches!(a.state, ActionState::AfterDiablerie(..)) && a.hunt_in_combat.is_some() {
            let keyed = |o: &Choice| match *o {
                Choice::Play { card, .. } => cards::lookup(self.playable_card(seat, card))
                    .is_some_and(|d| {
                        d.modes
                            .iter()
                            .any(|m| m.windows.contains(&Window::ActionAfterDiablerie))
                    }),
                _ => false,
            };
            let combat = self.play_options(seat, &[Window::CombatUntimed], None);
            options.extend(combat.into_iter().filter(keyed));
        }
        let window = match a.state {
            ActionState::AsAnnounced => WindowLabel::ActionAsAnnounced,
            ActionState::Open | ActionState::Attempt(_) => WindowLabel::ActionBlock,
            ActionState::Declined => WindowLabel::ActionBlocksDeclined,
            ActionState::WouldSucceed => WindowLabel::ActionWouldBeSuccessful,
            ActionState::AfterCombat | ActionState::QueuedCombat => WindowLabel::ActionAfterCombat,
            ActionState::AfterResolution | ActionState::AfterDiablerie(..) => {
                WindowLabel::ActionAfterResolution
            }
            ActionState::Blocked(_) => WindowLabel::ActionBlocked,
        };
        Some(DecisionRequest::new(seat, window, options))
    }

    pub(crate) fn action_apply(&mut self, choice: &Choice) {
        let source = self.action.as_ref().expect("action context").cause_source();
        self.caused(Cause::Effect(source), |e| e.action_apply_now(choice))
    }

    fn action_apply_now(&mut self, choice: &Choice) {
        let seat = (self.action.as_ref().expect("action context").window)
            .current()
            .expect("impulse holder");
        let declines = self.pass_declines_block(seat);
        let a = self.action.as_mut().expect("action context");
        match choice {
            Choice::Pass => {
                if declines {
                    a.declined.push(seat);
                }
                a.window.pass();
                self.flow = Flow::Action;
            }
            Choice::DeclareBlock { minion } => {
                a.attempt(&self.state, *minion);
                a.window.play();
                self.flow = Flow::Action;
                // Unleash Hell's Fury: a vampire for its attempt.
                if matches!(
                    self.state.minions[minion.index()].kind,
                    crate::state::MinionKind::Fury { .. }
                ) {
                    self.state.minions[minion.index()].in_play = true;
                }
                self.pay_block_toll(*minion, false);
            }
            Choice::BurnPool => {
                let ActionState::Attempt(m) = a.state else {
                    unreachable!("pool for intercept outside an attempt")
                };
                let i = a.pool_for_intercept.iter().position(|&g| g == (m, seat));
                a.pool_for_intercept.remove(i.expect("granted"));
                a.window.play();
                a.intercept_given.push((m, 1));
                self.state.seats[seat.index()].lose_pool(1);
                self.flow = Flow::Action;
            }
            Choice::BurnBloodForIntercept { minion } => {
                match a.burn_for_intercept.iter().position(|m| m == minion) {
                    Some(i) => {
                        a.burn_for_intercept.remove(i);
                    }
                    None => a.printed_burned.push(*minion),
                }
                a.window.play();
                a.intercept_given.push((*minion, 1));
                self.state.lose_blood(*minion, 1);
                self.flow = Flow::Action;
            }
            Choice::TakeDamageAfterResolution => {
                a.window.play();
                self.after_resolution_harms();
                self.flow = Flow::Action;
            }
            Choice::TakeFrom { card, .. } => {
                a.ash_to_top = None;
                a.window.play();
                self.flow = Flow::Action;
                self.ash_card_to_library_top(*card);
            }
            Choice::TorporAfterResolution => {
                let m = a.acting;
                a.torpor_after = false;
                a.window.play();
                // An ally played the card as a vampire: it burns (rules-qa
                // 121.179; LSJ 20060409).
                if self.state.minions[m.index()].ready() {
                    self.minions_to_torpor(&[m]);
                }
                self.flow = Flow::Action;
            }
            Choice::DrawCrypt => {
                let (m, n) = a.crypt_for_blood.take().expect("a crypt draw for blood");
                a.window.play();
                self.state.burn_blood(m, n);
                let seat = &mut self.state.seats[seat.index()];
                if let Some((card, copy)) = seat.crypt.take_top() {
                    seat.uncontrolled.push(crate::state::UncontrolledSlot {
                        card,
                        copy: crate::copies::Untracked(copy),
                        counters: 0,
                        banished: None,
                    });
                }
                self.flow = Flow::Action;
            }
            Choice::UnlockForBlood { minion }
                if a.state == ActionState::AfterResolution
                    && a.pick_unlocks.1 > 0
                    && a.pick_unlocks.0.contains(minion) =>
            {
                a.pick_unlocks.0.retain(|m| m != minion);
                a.pick_unlocks.1 -= 1;
                a.window.play();
                self.unlock_minion(*minion);
                self.flow = Flow::Action;
            }
            Choice::UnlockForBlood { minion }
                if *minion == a.acting
                    && a.state == ActionState::AfterResolution
                    && !a.unlock_paid_by.is_empty()
                    && !a
                        .after_resolution_unlocks
                        .iter()
                        .any(|&(m, _)| m == *minion) =>
            {
                let (payer, n) = a.unlock_paid_by.remove(0);
                a.unlock_paid_by.clear();
                a.window.play();
                let barred = a.no_unlock;
                self.paying(|e| e.state.lose_blood(payer, n));
                if !barred {
                    self.unlock_minion(*minion);
                }
                self.flow = Flow::Action;
            }
            Choice::UnlockForBlood { minion } => {
                let list = if a.state == ActionState::AfterResolution {
                    &mut a.after_resolution_unlocks
                } else {
                    &mut a.after_block_unlocks
                };
                let i = list
                    .iter()
                    .position(|&(m, _)| m == *minion)
                    .expect("an unlock for blood");
                let (m, n) = list.remove(i);
                a.window.play();
                let barred = a.no_unlock;
                if a.lasting_unlock == Some(m) && a.state == ActionState::AfterResolution {
                    a.lasting_unlock = None;
                    let timed = &mut self.state.minions[m.index()].timed;
                    if let Some(j) = timed.iter().position(|&(l, ..)| {
                        matches!(l, cards::Lasting::MayUnlockForBloodAfterSuccess { .. })
                    }) {
                        timed.remove(j);
                    }
                }
                self.state.lose_blood(m, n);
                if !barred {
                    self.unlock_minion(m);
                }
                self.flow = Flow::Action;
            }
            Choice::BurnCorruptionToFail { minion } => {
                a.corruption_fails -= 1;
                self.state.burn_corruption(*minion, seat, 1, seat);
                a.attempt_failed(&self.state, true);
                self.flow = Flow::Action;
            }
            Choice::BurnCorruptionToUnlock { minion } => {
                let n = std::mem::take(&mut a.corruption_unlock);
                a.window.play();
                self.state.burn_corruption(*minion, seat, n, seat);
                let unlock = (!a.no_unlock).then_some(a.acting);
                self.flow = Flow::Action;
                if let Some(m) = unlock {
                    self.unlock_minion(m);
                }
            }
            Choice::ContinueAction => {
                // Form of Mist [PRO]: the blood is a burn, not a card cost.
                let (blood, stealth) = a.continuation.take().expect("continuation");
                a.stealth_mods += stealth;
                a.continued = true;
                a.window.play();
                let cost = Cause::Cost(a.cause_source());
                let acting = a.acting;
                self.caused(cost, |e| e.state.lose_blood(acting, blood));
                self.flow = Flow::Action;
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                a.window.play();
                self.flow = Flow::Action;
                self.announce_play(seat, *card, *mode, *actor, *target, Flow::Action);
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                // An untimed ability (The Barrens) is an effect: the impulse
                // returns to the acting Methuselah.
                a.window.play();
                self.flow = Flow::Action;
                self.use_ability(seat, *source, *ability, *actor, *target, Flow::Action);
            }
            other => unreachable!("illegal action choice {other:?}"),
        }
    }

    /// The acting minion left play before the action resolved (an ally
    /// paying its last life for a modifier, ANK 20180928-1).
    fn acting_gone(&self, a: &ActionCtx) -> bool {
        !self.state.minions[a.acting.index()].in_play
            && matches!(
                a.state,
                ActionState::AsAnnounced
                    | ActionState::Open
                    | ActionState::Attempt(_)
                    | ActionState::Declined
                    | ActionState::WouldSucceed
                    | ActionState::Blocked(_)
            )
    }

    /// The action window closed on consecutive passes: the state transition
    /// (rulebook A.4, B.4, C.3; spec §2.2).
    pub(crate) fn action_advance(&mut self) {
        // Its acting minion gone, the action fails.
        if self.acting_gone(self.action.as_ref().expect("action context")) {
            // Gone before block resolution: the blocker does not lock (RBK
            // resolve-the-action; Revelation of Despair [ser]).
            let a = self.action.as_ref().expect("action context");
            if let (ActionState::Blocked(b), true) = (a.state, a.blocker_was_unlocked) {
                self.state.minions[b.index()].locked = false;
            }
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Failed);
            self.end_action();
            return;
        }
        // Failed into combat (Champion, Ensconced): the combat at once, the
        // action going on until it ends (LSJ 20070217).
        if let Some(m) = self.action.as_mut().and_then(|a| a.fail_combat.take()) {
            let acting = self.action.as_ref().expect("action context").acting;
            if self.state.minions[acting.index()].ready() && self.state.minions[m.index()].ready() {
                self.start_combat(acting, m);
            } else {
                self.flow = Flow::Action;
            }
            return;
        }
        if self.action.as_ref().expect("action context").state == ActionState::AsAnnounced
            && self.announced_at_target_riders()
        {
            return;
        }
        // A combat queued from the after-combat window itself (Fast
        // Reaction, Pocket Out of Time) begins as it closes; Hedonism's
        // began in `after_combat` (rules-qa 53.3).
        let a = self.action.as_ref().expect("action context");
        if a.state == ActionState::AfterCombat
            && !a.queued_combat.is_some_and(|q| q.after_resolution)
            && self.begin_queued_combat().is_some()
        {
            return;
        }
        let a = self.action.as_mut().expect("action context");
        debug_assert!(a.window.is_closed());
        // A blocked action whose card is in play (Swarm on its actor at the
        // block) is not in the ash heap: it cannot continue as if unblocked
        // (LSJ 20070808-1).
        if a.card_entered_play && !a.resolved && !a.blocked_by.is_empty() {
            a.continued = false;
            a.continue_free = false;
        }
        match a.state {
            ActionState::AsAnnounced => {
                a.state = ActionState::Open;
                a.fresh_window();
                self.flow = Flow::Action;
            }
            ActionState::Open => {
                a.state = ActionState::Declined;
                a.fresh_window();
                self.flow = Flow::Action;
                self.failed_block_feeds();
            }
            ActionState::Attempt(blocker) => {
                // Locked during its attempt without waking (Visions of
                // Zapathasura; LSJ 20010702, RTR 19941006), or gone (47th
                // Street Royals), a minion fails it.
                // A joint attempt fails with either of its vampires (Coterie
                // Tactics).
                // Open Dossier's locked attempt: this one only (LSJ
                // 20030227).
                let waived = a.locked_attempt.take();
                let out = |m: MinionId| {
                    !self.state.minions[m.index()].present()
                        || self.state.minions[m.index()].locked
                            && !a.woken.contains(&m)
                            && waived != Some(m)
                            && !a.blocks_locked(&self.state, m)
                };
                let locked_out = out(blocker) || a.joint.is_some_and(out);
                if locked_out {
                    a.attempt_failed(&self.state, false);
                    self.flow = Flow::Action;
                } else if a.intercept_of(&self.state, blocker) >= a.stealth(&self.state) {
                    match a.joint {
                        // "Both lock and then you choose one to be the
                        // blocking vampire" (Coterie Tactics).
                        Some(j) => {
                            for m in [blocker, j] {
                                let v = &mut self.state.minions[m.index()];
                                if !v.locked {
                                    a.joint_unlocked.push(m);
                                }
                                v.locked = true;
                            }
                            let seat = self.state.minions[blocker.index()].owner;
                            self.interrupts.push(crate::draws::Interrupt::MinionOf {
                                seat,
                                of: seat,
                                purpose: crate::draws::MinionPurpose::JointBlocker(blocker, j),
                            });
                            self.flow = Flow::Action;
                        }
                        None => self.block_would_succeed(blocker),
                    }
                } else {
                    // Short of the stealth after the table's round: its
                    // Methuselah's pass in it, short, was the decline, and
                    // the impulse goes on from the next seat (rules-qa 82.1).
                    let owner = self.state.minions[blocker.index()].owner;
                    a.record_failed_with_joint(&self.state, blocker, false);
                    if !a.declined.contains(&owner) {
                        a.declined.push(owner);
                    }
                    self.note_short_decline(owner);
                    let a = self.action.as_mut().expect("action context");
                    a.state = ActionState::Open;
                    a.window = OrderedWindow::after(a.order.clone(), owner);
                    self.flow = Flow::Action;
                }
            }
            // Canceled before resolution (The Kiss of Ra): no outcome, no
            // NRA mark, no after-resolution window.
            ActionState::Declined if a.canceled => {
                self.end_action();
            }
            // Obedience against the resolution's combat: failed, no combat
            // (rules-qa 55.7, 56.2); NRA holds (LSJ 20070709).
            ActionState::Declined if a.ended_early => self.resolved_as(Outcome::Failed),
            ActionState::Declined | ActionState::WouldSucceed => {
                // A bleed for 1 or more, or a political action before its
                // referendum (Yawp Court: "if a political action is
                // successful, before the referendum").
                let would_succeed = a.state == ActionState::Declined
                    && !a.failed
                    && (a.kind == ActionKind::Bleed
                        && a.bleed_amount(&self.state) > 0
                        && a.bleed_target
                            .is_some_and(|t| !self.state.seats[t.index()].ousted)
                        || a.kind == ActionKind::Political);
                if would_succeed {
                    a.state = ActionState::WouldSucceed;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if a.failed {
                    // Failed at resolution (Archon Investigation, Spying
                    // Mission [OBF]): it reached resolution, so NRA holds
                    // (ANK 20211015, RTR 20180719).
                    self.resolved_as(Outcome::Failed);
                } else if !self.offer_reduction_at_resolution() && !self.offer_named_x() {
                    let source = self.action.as_ref().expect("action").cause_source();
                    self.caused(Cause::Effect(source), Self::succeed);
                }
            }
            ActionState::AfterCombat => {
                if a.resolved {
                    // A combat the resolution began: the action succeeded.
                    self.after_resolution();
                } else if a.continued || std::mem::take(&mut a.continue_free) {
                    // Continue as if unblocked (rules-qa 3.4): back to A,
                    // modifiers, reactions and declines standing.
                    a.continued = false;
                    a.state = ActionState::Open;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if a.failed && a.blocked_by.is_empty() {
                    // Champion's combat: the action failed, not blocked (LSJ
                    // 20070219); it reached resolution (NRA).
                    self.resolved_as(Outcome::Failed);
                } else {
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                }
            }
            // Go-getter [OBF]: a blocked action continued as if unblocked.
            ActionState::AfterResolution if a.continued => {
                a.continued = false;
                a.outcome = None;
                a.state = ActionState::Open;
                a.fresh_window();
                self.flow = Flow::Action;
            }
            ActionState::AfterResolution => self.end_action(),
            ActionState::AfterDiablerie(diablerist, victim) => {
                self.end_action_into_blood_hunt(diablerist, victim);
            }
            ActionState::QueuedCombat => {
                let (next, resume) = a.psyche_next.take().expect("Psyche!'s combat");
                a.state = resume;
                let lock = a.lock_at_combat.take();
                if !a.ended_early {
                    if let Some(m) = lock.filter(|m| self.state.minions[m.index()].ready()) {
                        self.state.minions[m.index()].locked = true;
                    }
                    self.begin_psyche_combat(next);
                } else if a.blocked_by.is_empty() {
                    // Obedience against a rush's: failed, NRA (LSJ 20070709).
                    self.resolved_as(Outcome::Failed);
                } else {
                    // Ended after a block (Promise of 1528): blocked.
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                }
            }
            // Change of Target: failed before block resolution, no combat
            // nor diablerie (LSJ 20050105-2), the blocker not locked (LSJ
            // 19980224, RTR 19991206).
            ActionState::Blocked(blocker) if a.ended_early => {
                if a.blocker_was_unlocked {
                    self.state.minions[blocker.index()].locked = false;
                }
                if let Some((other, true)) = a.joint_blocked {
                    self.state.minions[other.index()].locked = false;
                }
                a.outcome = Some(Outcome::Blocked);
                self.after_resolution();
            }
            ActionState::Blocked(blocker) => {
                // Unleash Hell's Fury, burned as it blocked: no combat.
                let fury = matches!(
                    self.state.minions[blocker.index()].kind,
                    crate::state::MinionKind::Fury { .. }
                );
                if a.continued {
                    // Continued as if unblocked before block resolution:
                    // back to A, declines standing (ANK 20190116).
                    a.continued = false;
                    a.state = ActionState::Open;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if fury {
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if a.entrant_to.is_some() && a.slave.is_none() {
                    // Set's Call: successful, its cost paid, no combat.
                    self.succeed();
                } else if (a.kind == ActionKind::LeaveTorpor || a.from_torpor)
                    // A statue's combat replaces the torpor block: no
                    // diablerie (RTR 20010711).
                    && !(a.statue.is_some() && a.framed == a.statue)
                {
                    self.flow = Flow::TorporBlock;
                } else if let Some(f) = a.framed {
                    // The Framing: no combat if that one cannot occur.
                    let statue = a.statue == Some(f);
                    let press = a.statue_press;
                    let v = &self.state.minions[f.index()];
                    if f != blocker
                        && v.ready()
                        && v.owner != self.state.minions[blocker.index()].owner
                    {
                        self.start_combat(f, blocker);
                        let c = self.combat.as_mut().expect("the framed combat");
                        c.held_at_block.clear();
                        if statue {
                            c.burn_allies_at_end.push(f);
                            if press {
                                self.combat_riders(&[(f, cards::BlockRider::Press, &[])]);
                            }
                        }
                    } else {
                        if statue && self.state.minions[f.index()].present() {
                            self.burn_minion(f);
                        }
                        let a = self.action.as_mut().expect("action context");
                        a.outcome = Some(Outcome::Blocked);
                        self.after_resolution();
                    }
                } else if a.block_combat_canceled
                    || !self.state.minions[a.acting.index()].ready()
                    || self.state.minions[a.acting.index()].owner
                        == self.state.minions[blocker.index()].owner
                {
                    if a.no_combat_if_blocked && a.blocker_was_unlocked {
                        self.state.minions[blocker.index()].locked = false;
                    }
                    // Gone to torpor before block resolution (Cry Wolf), or
                    // stolen by the blocker's Methuselah (Revelation of
                    // Despair [SER], rules-qa 121.129): no combat.
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if a.stand_in.is_none()
                    && a.slave.is_none()
                    && self.state.sworn_apart(a.acting, blocker)
                {
                    // The Oath: blocked, no combat (LSJ 20090210).
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if let Some(s) = a
                    .stand_in
                    .filter(|&s| self.state.minions[s.index()].ready())
                {
                    self.state.minions[blocker.index()].locked = true;
                    self.start_combat(s, blocker);
                    let c = self.combat.as_mut().expect("the stand-in's combat");
                    c.held_at_block.clear();
                } else if let Some(slave) = a.slave {
                    let acting = a.acting;
                    self.state.minions[acting.index()].locked = false;
                    self.start_combat(slave, blocker);
                    // Not the blocked minion's combat: "when blocking"
                    // equipment does not carry over (ANK 20200115).
                    let c = self.combat.as_mut().expect("the slave's combat");
                    c.held_at_block.clear();
                } else {
                    // Ohoyo Hopoksia: asked as the combat would begin.
                    if !a.stand_in_asked {
                        a.stand_in_asked = true;
                        let acting = a.acting;
                        if let Some(card) = self.combat_stand_in(blocker) {
                            let seat = self.state.minions[blocker.index()].owner;
                            self.interrupts
                                .push(crate::draws::Interrupt::CombatStandIn {
                                    seat,
                                    card,
                                    acting,
                                    replaced: blocker,
                                });
                            self.flow = Flow::Action;
                            return;
                        }
                    }
                    // Caiaphas Smith's blocker: burned as the action ends
                    // if no combat burned it first ("(if any)", a red
                    // reading, rules-qa Batch 125).
                    let by = self.action.as_ref().expect("action context").acting;
                    if self
                        .state
                        .bears(by, cards::Modifier::BlockingVampireBurnedAfterCombat)
                        && self.state.minions[blocker.index()].is_vampire()
                    {
                        let a = self.action.as_mut().expect("action context");
                        a.burn_minions_at_end.push(blocker);
                    }
                    let a = self.action.as_mut().expect("action context");
                    // The block stands, its blocker locked (ANK 20200714);
                    // Ohoyo's combat is not the block's resulting one: every
                    // effect bound to that combat lapses, either side's
                    // (owner, rules-qa 124.154).
                    let fighter = a.blocker_stand_in.unwrap_or(blocker);
                    let resulting = fighter == blocker;
                    let acting = a.acting;
                    let riders = if resulting {
                        a.block_riders.clone()
                    } else {
                        Vec::new()
                    };
                    let dawn = a.dawn_operation && resulting;
                    let may_cancel = a
                        .cancel_combat_if_blocked
                        .filter(|_| resulting)
                        .filter(|&(_, _, untitled)| {
                            !untitled
                                || (self.state.minions[blocker.index()].is_vampire()
                                    && self.state.title_of(blocker) == crate::crypt::Title::None)
                        })
                        .map(|(blood, unlock, _)| (a.seat, blood, unlock));
                    // Ensnare a Beast [ANI]/[CEL]: its vampire blocked.
                    let toll: u8 = a
                        .strike_toll_if_blocks
                        .iter()
                        .filter(|&&(m, _)| m == blocker && resulting)
                        .map(|&(_, n)| n)
                        .sum();
                    let burns = if resulting {
                        std::mem::take(
                            &mut self
                                .action
                                .as_mut()
                                .expect("action context")
                                .burn_life_if_block_combat,
                        )
                    } else {
                        Vec::new()
                    };
                    self.start_combat(acting, fighter);
                    if !resulting {
                        self.combat.as_mut().expect("combat").held_at_block.clear();
                    }
                    // Brigitte Gebauer: her last life a side effect, no
                    // minion's burn (LSJ 20090922, ANK 20181022).
                    for (m, n) in burns {
                        let own = Cause::Effect(crate::notes::Source::Minion(m));
                        if self.state.minions[m.index()].present()
                            && self.caused(own, |e| e.state.burn_blood_or_life(m, n))
                        {
                            self.burn_minion(m);
                        }
                    }
                    if let Some((seat, blood, unlock)) = may_cancel {
                        self.interrupts
                            .push(crate::draws::Interrupt::MayCancelCombat {
                                seat,
                                minion: acting,
                                blood,
                                unlock,
                                burn: None,
                            });
                    }
                    // Ghoul Escort: "burn this retainer and unlock instead
                    // of entering combat", one offer a copy.
                    let st = &self.state;
                    let escorts: Vec<CardId> = st
                        .borne(acting)
                        .filter(|l| {
                            resulting
                                && l.modifier == cards::Modifier::BearerMayCancelBlockCombat
                                && st.minions[acting.index()].is_vampire()
                        })
                        .map(|l| l.source)
                        .collect();
                    let seat = st.minions[acting.index()].owner;
                    for id in escorts {
                        self.interrupts
                            .push(crate::draws::Interrupt::MayCancelCombat {
                                seat,
                                minion: acting,
                                blood: 0,
                                unlock: true,
                                burn: Some(id),
                            });
                    }
                    // Divine Sign [NEC]: blocking its chosen minion.
                    let st = &self.state;
                    if resulting
                        && st.borne(blocker).any(|l| {
                            l.modifier == cards::Modifier::OpenHandOfChosenBlocked
                                && st.cards[l.source.index()].chosen.first() == Some(&acting)
                        })
                    {
                        let seat = st.minions[acting.index()].owner;
                        self.state.seats[seat.index()].combat_open_hand = true;
                    }
                    // Spiritual Protector: either side's, the block's own
                    // combat only (TOM 19951208-2).
                    let st = &self.state;
                    let bars = |m: MinionId| {
                        resulting && st.bears(m, cards::Modifier::BlockCombatOpponentNoEquipment)
                    };
                    let barred: Vec<usize> = [(acting, 1), (blocker, 0)]
                        .into_iter()
                        .filter(|&(m, _)| bars(m))
                        .map(|(_, i)| i)
                        .collect();
                    let c = self.combat.as_mut().expect("combat");
                    for i in barred {
                        c.sides[i].bar_equipment(&mut self.state, false);
                    }
                    c.all_aggravated = dawn;
                    c.sides[0].strike_card_toll += toll;
                    let unlocks = self.combat_riders(&riders);
                    let a = self.action.as_mut().expect("action context");
                    a.after_block_unlocks = unlocks;
                }
            }
        }
    }

    /// Riders on the combatants of the combat just begun (a block's, or one
    /// an action's resolution began); the unlocks for blood they grant
    /// after it.
    fn combat_riders(&mut self, riders: &[Rider]) -> Vec<(MinionId, u8)> {
        let action = self.action.as_ref().map(|a| a.cause_source());
        let c = self.combat.as_mut().expect("combat");
        let mut unlocks = Vec::new();
        let mut barred = Vec::new();
        for &(m, rider, tags) in riders {
            let Some(i) = c.side_of_minion(m) else {
                continue;
            };
            match rider {
                cards::BlockRider::Maneuver => c.sides[i].bank(Bank::CombatManeuvers, tags),
                cards::BlockRider::ManeuverToLong => c.sides[i].bank(Bank::LongManeuvers, tags),
                cards::BlockRider::ContinuePress => {
                    c.sides[i].bank(Bank::CombatContinuePresses, tags)
                }
                cards::BlockRider::ManeuverFirstRound => c.sides[i].bank(Bank::Maneuvers, tags),
                cards::BlockRider::OpponentPressFirstRound => c.sides[1 - i].presses += 1,
                cards::BlockRider::OpponentNoCombatEndsThisAction => {
                    c.sides[1 - i].no_combat_ends_combat = true;
                    barred.push(c.sides[1 - i].minion);
                }
                cards::BlockRider::Press => c.sides[i].bank(Bank::CombatPresses, tags),
                cards::BlockRider::NoStrikeFirstRound => c.sides[i].no_strike_round = Some(1),
                cards::BlockRider::StrikeOnceInCombat(k) => {
                    let side = &mut c.sides[i];
                    side.combat_strike_once = Some(k);
                    side.round_strike = Some(k);
                    side.round_strike_once = true;
                }
                cards::BlockRider::AggravatedHands => {
                    c.sides[i].aggravated_hands_combat = true;
                    c.sides[i].aggravated_hands = true;
                }
                cards::BlockRider::HandMeleeFirstStrikeFirstRound => {
                    c.sides[i].hand_melee_first_round = true
                }
                cards::BlockRider::OpponentNoDodgeFirstRound => {
                    c.sides[1 - i].no_dodge_round = Some(1)
                }
                // Applied before block resolution.
                cards::BlockRider::LockYoungerOfBlockersSeat
                | cards::BlockRider::BloodFromBlockersSeat(_)
                | cards::BlockRider::ActingToTorpor
                | cards::BlockRider::BlockerBurnsBloodOrLife(_) => {}
                cards::BlockRider::HandSize(n) => self.state.seats[c.sides[i].seat.index()]
                    .timed
                    .add(TimedStat::HandSize, crate::state::Expiry::Combat, n as i8),
                cards::BlockRider::ManeuverOrPress => c.sides[i].bank(Bank::ManeuverOrPress, tags),
                cards::BlockRider::OpponentNoManeuver => c.sides[1 - i].no_maneuver = true,
                cards::BlockRider::PreventFirstRound(n) => c.sides[i].round_prevents += n,
                cards::BlockRider::PreventInCombat(n) => c.sides[i].combat_prevents += n,
                cards::BlockRider::NoStrikesFirstRound => c.no_strikes_round = Some(1),
                cards::BlockRider::NoEquipment => c.sides[i].bar_equipment(&mut self.state, false),
                cards::BlockRider::EnvironmentalFirstRound(n) => {
                    crate::combat::add_this_round(&mut c.sides[i].environmental_round, n, 1)
                }
                cards::BlockRider::CombatEndsFirstRound => c.sides[i].combat_ends_round = Some(1),
                cards::BlockRider::CombatEndsStrike {
                    unlock_vs_ally_or_younger,
                } => c.sides[i].combat_ends_any = Some(unlock_vs_ally_or_younger),
                cards::BlockRider::Environmental { n, close: false } => {
                    c.sides[i].environmental += n
                }
                cards::BlockRider::Environmental { n, close: true } => {
                    c.sides[i].environmental_close += n
                }
                cards::BlockRider::OpponentNoCombatEndsFirstRound => {
                    c.sides[1 - i].no_combat_ends_round = Some(1)
                }
                cards::BlockRider::StrengthBeforeRange(n) => c.sides[i].strength_option += n,
                cards::BlockRider::UnlockAfterForBlood(n) => unlocks.push((m, n)),
                cards::BlockRider::Strength(n) => c.sides[i].strength_mods += n,
                cards::BlockRider::UncontrolledBloodIfWon { clan, n } => {
                    c.won_uncontrolled_blood = Some((m, clan, n))
                }
                cards::BlockRider::LoneReadyGainsCapacity => {
                    c.lone_ready_gains_capacity = Some(action.expect("its action"))
                }
                // In order, the first setter's (PIB 20120214); the Determine
                // Range step skipped (RTR 19970630).
                cards::BlockRider::RangeFirstRound(r) => {
                    if !c.range_set || c.range_by_default {
                        c.range = r;
                        c.range_set = true;
                        c.range_by_default = false;
                    }
                }
                cards::BlockRider::RangeEachRound(r) => {
                    if !c.range_set || c.range_by_default {
                        c.range = r;
                        c.range_set = true;
                        c.range_by_default = false;
                        c.each_round_range = Some(r);
                    }
                }
                cards::BlockRider::InitialHandStrikeFirstRound(n) => {
                    c.sides[i].committed_card = Some(cards::StrikeKind::Hand { bonus: n })
                }
                cards::BlockRider::OpponentBarredDisciplines(ds) => {
                    c.sides[1 - i].barred_disciplines.extend_from_slice(ds)
                }
                cards::BlockRider::SkipNextUnlock => {
                    self.state.minions[m.index()].skip_unlock = true
                }
            }
        }
        if let Some(a) = self.action.as_mut() {
            a.no_combat_ends.extend(barred);
        }
        unlocks
    }

    /// The acting vampire no longer of the sect or title its action card
    /// requires, read live (The Red Question making it Anarch: ANK
    /// 20210124, advanced rules §5.9.3): the action fizzles. One playing
    /// as such still is (`cards::plays_as_sect_or_title`, Vlad Tepes in
    /// `holds`), as is one that met it for this card (Will of the Council,
    /// a key spent: `cards::met_once_for_card`); an ally playing as a
    /// vampire is read by its card's play only.
    fn card_traits_lapsed(&self, a: &ActionCtx) -> bool {
        let st = &self.state;
        let m = a.acting;
        let Some(play) = a.card else {
            return false;
        };
        if st.minions[m.index()].is_ally() || play.as_prince {
            return false;
        }
        let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
        mode.requires.iter().any(|&r| {
            matches!(
                r,
                cards::Requirement::ActorSectIn(_) | cards::Requirement::ActorTitleIn(_)
            ) && !cards::plays_as_sect_or_title(st, m, r, Some((play.card, play.mode)))
                && !cards::met_once_for_card(st, m, play.card, r)
                && (cards::title_dormant_as_camarilla(st, m, mode, r)
                    || !cards::holds(
                        r,
                        st,
                        a.seat,
                        Some(m),
                        Some(&play),
                        Some(a),
                        None,
                        None,
                        false,
                    ))
        })
    }

    /// "Your prey" read as the action resolves (owner, rules-qa 121.120
    /// corrected, 124.42): a seat target chosen as the prey becomes the
    /// acting Methuselah's prey now, the first one ousted.
    fn reread_prey_target(&self, a: &mut ActionCtx) {
        if a.slot_steal.is_some() {
            return;
        }
        let prey = self.state.prey(a.seat);
        let is_prey = |spec: Option<cards::TargetSpec>| {
            spec.is_some_and(|s| s.filter.contains(&cards::Requirement::TargetPrey))
        };
        match (a.kind, a.card.as_mut(), a.source, a.ability) {
            (ActionKind::Card, Some(play), _, _) => {
                let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
                if matches!(play.target, Target::Seat(t) if t != prey)
                    && is_prey(mode.target)
                    && mode.terms != Some(cards::Terms::PreySlot)
                {
                    play.target = Target::Seat(prey);
                }
            }
            (ActionKind::Ability, _, Some(src), Some(ability))
                if matches!(a.target, Target::Seat(t) if t != prey)
                    && is_prey(src.mode(&self.state, ability).target)
                    && src.mode(&self.state, ability).terms != Some(cards::Terms::PreySlot) =>
            {
                a.target = Target::Seat(prey);
            }
            _ => {}
        }
    }

    /// The action's target lost (every target, where it has several) or
    /// its effect prevented by resolution: ANK 20210124's causes 1/ and
    /// 2/ of a fizzle, read before anything is paid.
    fn resolution_void(&self, a: &ActionCtx) -> bool {
        let st = &self.state;
        let acting = a.acting;
        let on_acting = |c: CardId| {
            let card = &st.cards[c.index()];
            card.present() && card.host == Some(acting)
        };
        let torpid = |t: Option<MinionId>| {
            let v = &st.minions[t.expect("target").index()];
            v.present() && v.in_torpor
        };
        match a.kind {
            // Its target ousted (the cost of a cancel, LSJ 20050607); the
            // card granting it gone from the acting minion (Codex of the
            // Edenic Groundskeepers; RTR 19960221).
            ActionKind::Bleed => {
                st.seats[a.bleed_target.expect("bleed target").index()].ousted
                    || matches!(a.source, Some(cards::AbilitySource::Card(c)) if !on_acting(c))
            }
            // A Red List minion no longer, its mark moot (rulebook "Red
            // List": "a marked Red List minion", read live).
            ActionKind::RedListHunt => a
                .torpor_target
                .is_some_and(|t| !st.minions[t.index()].ready() || !st.is_red_list(t)),
            ActionKind::BecomeAnarch => !st.may_become_anarch(acting),
            // Out of torpor already (Warsaw Station; ANK 20220218,
            // 20181107).
            ActionKind::LeaveTorpor => !st.minions[acting.index()].in_torpor,
            ActionKind::Rescue => !torpid(a.torpor_target),
            // A card's target filter too (Fire on the Mountain's locked
            // vampire; ANK 20210124).
            ActionKind::Diablerie => {
                !torpid(a.torpor_target) || a.card.is_some() && self.card_void(a)
            }
            ActionKind::BurnImbued => {
                let v = &st.minions[a.torpor_target.expect("imbued target").index()];
                !(v.present() && v.incapacitated)
            }
            // A retainer put on a target minion (Charnas the Imp).
            ActionKind::Employ | ActionKind::Recruit => {
                matches!(a.card.expect("action card").target, Target::Minion(t)
                    if t != acting && !st.minions[t.index()].present())
            }
            // No longer holdable (one vehicle); put on another minion
            // (Bloodstone), that minion gone (rules-digest D1).
            ActionKind::Equip => {
                let play = a.card.expect("equipment card");
                let onto = cards::lookup(play.card).is_some_and(|d| {
                    d.modes[play.mode as usize]
                        .effects
                        .contains(&Effect::EquipOntoTarget)
                });
                match play.target {
                    Target::Minion(t) if onto && t != acting => !st.minions[t.index()].present(),
                    _ => !st.can_hold(acting, play.card, &[]),
                }
            }
            // A second copy of the name (rulebook "Appendix: Imbued
            // Rules" 3).
            ActionKind::Power => {
                let name = LIBRARY[a.card.expect("power card").card as usize].name;
                st.holds_a(acting, cards::Holding::Named(name))
            }
            // Vast Wealth, once the card left; a card naming or storing
            // its equipment (Filchware's Pawn Shop, Delivery Truck) reads
            // it as it resolves.
            ActionKind::EquipFound => {
                let stored = self
                    .granted_effects(a)
                    .iter()
                    .any(|e| matches!(e, Effect::EquipStored(_)));
                let c = &st.cards[a.source.expect("source").card().index()];
                a.ash_pick.is_none() && !stored && !(c.present() && c.bearer() == Some(acting))
            }
            ActionKind::Card => self.card_void(a),
            // Shatter the Gate: the Edge it burns no longer held.
            ActionKind::BurnCard => {
                self.granted_effects(a).contains(&Effect::BurnEdge)
                    && !st.seats[a.seat.index()].has_edge
            }
            // An equipment the acting minion can no longer take (Shaal
            // Fragment; Saankaláxt's steal).
            ActionKind::StealCard => {
                let src = a.source.expect("source").card();
                let c = &st.cards[src.index()];
                !c.present()
                    || c.host.is_some() && !(st.can_hold(acting, c.card, &[]) && !st.pinned(src))
            }
            ActionKind::Ability => self.ability_void(a),
            _ => false,
        }
    }

    /// A political action's first term has no legal choice left (Parity
    /// Shift with nobody richer; rules-qa 43.1), read before its cost
    /// (owner, rules-qa 117.6).
    fn political_void(&self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let effects = match a.card {
            Some(play) => {
                cards::lookup(play.card).expect("definition").modes[play.mode as usize].effects
            }
            None => self.granted_effects(a),
        };
        effects.iter().any(|e| match e {
            Effect::CallReferendum(r) => self.terms_unchoosable(a.seat, r),
            _ => false,
        })
    }

    /// An action card's target no longer legal (burned, taken back, no
    /// longer the predator's; LSJ 20020725, PIB 20121031), what its
    /// effect needs gone, or its vampire out of the torpor it is played
    /// from.
    fn card_void(&self, a: &ActionCtx) -> bool {
        let seat = a.seat;
        let play = a.card.expect("action card");
        let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
        if a.from_torpor && !self.state.minions[a.acting.index()].in_torpor {
            return true;
        }
        // "Actions requiring Dominate or Presence have no effect on the
        // attached ally" (Lobotomy): aimed at it, the action fizzles.
        if let Target::Minion(t) = play.target {
            if self.state.borne(t).any(|l| {
                matches!(l.modifier, cards::Modifier::NoEffectFromActionsRequiring(ds)
                    if ds.iter().any(|d| a.requires_discipline(&self.state, d)))
            }) {
                return true;
            }
        }
        let qualifies = |spec: cards::TargetSpec, m: MinionId| {
            self.state.minions[m.index()].present()
                && spec.filter.iter().all(|&r| {
                    cards::holds_for_minion(r, &self.state, seat, None, Some(a.acting), m, None)
                })
        };
        // "Up to two": one target still legal is enough (Lord of
        // Serenity; ANK 20210124).
        let second = matches!(
            mode.terms,
            Some(cards::Terms::OptionalSecondTarget { .. } | cards::Terms::SecondTarget { .. })
        )
        .then_some(play.picks[0])
        .flatten();
        let target_ok = match (mode.target, play.target) {
            (Some(spec), Target::Minion(m)) => {
                qualifies(spec, m) || second.is_some_and(|p| qualifies(spec, p))
            }
            (Some(spec), t) => self.target_still_qualifies(seat, spec, a, t),
            (None, _) => true,
        }
            // The Edge it burns no longer its player's: nothing
            // happens (Inside Dirt; Patsy's rules-qa 58.11).
            && (!mode.effects.contains(&Effect::BurnEdge)
                || self.state.seats[seat.index()].has_edge)
            // The copy to discard, gone (Shattering Crescendo [mel];
            // rules-qa 59.1).
            && mode.effects.iter().all(|e| match e {
                Effect::DiscardNamedFromHand(name) => self.state.seats[seat.index()]
                    .hand
                    .iter()
                    .any(|&c| crate::library::LIBRARY[c as usize].name == *name),
                _ => true,
            })
            // Edged Illusion [CHI]: each ready minion a target (LSJ
            // 20071024), none it may target left (rules-qa 117.1 1/).
            && mode.effects.iter().all(|e| match (e, play.target) {
                (Effect::DamageEachReadyMinionOfTargetSeat(_), Target::Seat(t)) => self
                    .state
                    .minions_of(t)
                    .any(|m| self.state.minions[m.index()].ready() && self.state.may_direct_at(a.acting, m)),
                _ => true,
            })
            // The ash heap card named, gone (Emergency Rations, D1).
            && (!matches!(mode.terms, Some(cards::Terms::AnyAshPick(_)))
                || play.ash.is_some_and(|(s, c)| {
                    let heap = &self.state.seats[s.index()];
                    if play.ash_crypt {
                        heap.ash_crypt.contains(&c)
                    } else {
                        heap.ash.contains(&c)
                    }
                }))
            // The ash heap card named, gone (Cold Amber's Hold, D1).
            && (mode.terms != Some(cards::Terms::HoldCardOfTarget)
                || play
                    .ash
                    .is_some_and(|(s, c)| self.state.seats[s.index()].ash.contains(&c)))
            // Every pick gone or no longer qualifying (rules-qa 117.1,
            // 117.3); none picked, a legal no-op (D14).
            && match mode.terms {
                Some(cards::Terms::XMinionPicks {
                    filter, one_exempt, ..
                }) => {
                    let spec = cards::TargetSpec {
                        kind: cards::TargetKind::Minion,
                        filter,
                    };
                    let mut picks = play.picks.iter().flatten().peekable();
                    picks.peek().is_none()
                        || picks.any(|&p| {
                            qualifies(spec, p)
                                || one_exempt
                                    && self.state.minions[p.index()].present()
                                    && self.state.minions[p.index()].is_vampire()
                        })
                }
                Some(cards::Terms::MinionPicks { filter, .. }) => {
                    let spec = cards::TargetSpec {
                        kind: cards::TargetKind::Minion,
                        filter,
                    };
                    play.picks.iter().flatten().any(|&p| qualifies(spec, p))
                }
                Some(cards::Terms::ChooseYoungerClan) => play.clan.is_some_and(|k| {
                    !self.state.younger_of_clan(k, a.acting, seat).is_empty()
                }),
                _ => true,
            }
            // Compel the Spirit's card, gone from the ash heap (RTR
            // 19980928).
            && (mode.terms != Some(cards::Terms::OwnAshMinionCardBurnedSinceLastTurn)
                || play.ash.is_some_and(|(s, c)| {
                    self.state
                        .ash_minion_cards_burned_since_last_turn(s)
                        .contains(&c)
                }))
            // The Eternal Mask's vampire, gone (rules-qa 117.3).
            && (mode.terms != Some(cards::Terms::AnyAshUniqueVampireWithBlood)
                || play
                    .ash
                    .is_some_and(|(s, c)| self.state.seats[s.index()].ash_crypt.contains(&c)))
            // Possession's vampire, gone.
            && (mode.terms != Some(cards::Terms::OwnAshVampire)
                || play
                    .ash
                    .is_some_and(|(s, c)| self.state.seats[s.index()].ash_crypt.contains(&c)));
        !target_ok
    }

    /// A granted action's target no longer qualifies (spec §3.4.1), the
    /// equipment granting it left its bearer, or what it needs is gone: the
    /// prey's ash pair, the Edge, Khazar's Diary's minion card, the Diary or
    /// its counters.
    fn ability_void(&self, a: &ActionCtx) -> bool {
        let (seat, acting) = (a.seat, a.acting);
        let src = a.source.expect("source");
        let reader = src.player(&self.state);
        let spec = src.mode(&self.state, a.ability.expect("ability")).target;
        let qualifies = match (a.target, spec) {
            // "Enter combat with this vampire": the card still on it
            // (Haven Uncovered, Priority Contract); the vampire
            // whose text it is (Calebros).
            (Target::Minion(t), Some(spec))
                if spec.filter.contains(&cards::Requirement::TargetIsHost) =>
            {
                let host = match src {
                    cards::AbilitySource::Card(c) => self.state.cards[c.index()]
                        .present()
                        .then_some(self.state.cards[c.index()].host)
                        .flatten()
                        .or(a.burned_source_host),
                    cards::AbilitySource::Vampire(v) => Some(v),
                };
                // Read against the acting minion ("older", Calebros):
                // the action is out of `self` here.
                self.minion_target_qualifies_by(seat, reader, spec, host, Some(acting), t)
            }
            (Target::Minion(t), Some(spec)) => {
                self.minion_target_qualifies_by(seat, reader, spec, Some(acting), None, t)
            }
            (t, Some(spec)) => self.target_still_qualifies(seat, spec, a, t),
            (_, None) => true,
        };
        // An action an equipment grants its bearer fizzles once the
        // equipment left it (Talbot's Chainsaw; RTR 19960221).
        let bearers =
            src.mode(&self.state, a.ability.expect("ability")).actor == cards::Actor::Host;
        let detached = match src {
            cards::AbilitySource::Card(c) => {
                let card = &self.state.cards[c.index()];
                bearers && is_equipment(card.card) && !(card.present() && card.host == Some(acting))
            }
            cards::AbilitySource::Vampire(_) => false,
        };
        // The pair named in the prey's ash heap, gone.
        let unpaired = self.granted_effects(a).iter().any(|e| {
            matches!(e, Effect::PreyAshPairHunt(_))
                && !a.ash_named.is_some_and(|c| {
                    let ash = &self.state.seats[self.state.prey(seat).index()].ash;
                    ash.iter().filter(|&&x| x == c).count() >= 2
                })
        });
        // "If you control the Edge", read through resolution (Bulscu,
        // Hrothulf; rules-digest D13, advanced rules §1.6.1).
        let edge_lost = src
            .mode(&self.state, a.ability.expect("ability"))
            .requires
            .contains(&cards::Requirement::HasEdge)
            && !self.state.seats[seat.index()].has_edge;
        // Khazar's Diary: its minion card gone, or the Diary gone or under
        // its counters (rules-qa 117.3).
        let raised = self
            .granted_effects(a)
            .iter()
            .any(|e| matches!(e, Effect::RaiseAshMinionRepresented(_)));
        let unraised = raised
            && (!a.ash_minion_named.is_some_and(|(s, c, crypt)| {
                let heap = &self.state.seats[s.index()];
                if crypt {
                    heap.ash_crypt.contains(&c)
                } else {
                    heap.ash.contains(&c)
                }
            }) || match src {
                cards::AbilitySource::Card(c) => {
                    let mode = src.mode(&self.state, a.ability.expect("ability"));
                    !self.state.cards[c.index()].present()
                        || !mode
                            .requires
                            .iter()
                            .all(|&r| cards::holds_for_card(r, &self.state, c, None))
                }
                cards::AbilitySource::Vampire(_) => false,
            });
        !qualifies || detached || unpaired || edge_lost || unraised
    }

    /// The surcharges of an action, paid as it resolves ahead of its own
    /// cost (rules-qa 42.6), each as far as it goes: true once one was
    /// short, the action to fizzle after its own cost is paid likewise
    /// (rules-qa 117.2, 117.4); a last pool paid holds its oust for the
    /// effect (`ActionCtx::oust_held`).
    fn pay_surcharges(&mut self, mut a: ActionCtx) -> (ActionCtx, bool) {
        let seat = a.seat;
        let mut short = false;
        // Daria's, Marcellus's surcharge: paid first (rules-qa 42.1, 42.6).
        let toll = self.action_toll(a.acting, a.printed_ctx(&self.state, None));
        if toll > 0 {
            // An ally pays life, its last burning it (Greater Curse;
            // rules-qa 73.5).
            let acting = a.acting;
            if self.state.minions[acting.index()].blood < toll {
                self.pay_short(&mut a, toll);
                short = true;
            } else if self.state.minions[acting.index()].is_ally() {
                if self.paying(|e| e.state.burn_blood_or_life(acting, toll)) {
                    self.lifeless(acting);
                }
            } else {
                self.paying(|e| e.state.lose_blood(acting, toll));
                a.blood_cost += toll;
            }
        }
        // François "Warden" Loehr, Safe Passage [OBE]: the acting minion's
        // blood or life, paid with the cost; unpayable, it fizzles (rules-qa
        // 3.6).
        if let Some(t) = a
            .directed_minion()
            .filter(|&t| self.state.minions[t.index()].owner != seat)
        {
            let borne: i32 = self
                .state
                .borne(t)
                .map(|l| match l.modifier {
                    cards::Modifier::DirectedAtBearerCostsBloodOrLife(k) => i32::from(k),
                    _ => 0,
                })
                .sum();
            let n = self.state.printed_mod(
                t,
                cards::Stat::TargetedCostsBlood,
                crate::state::PrintedCtx::default(),
            ) + borne;
            if n > 0 {
                let acting = a.acting;
                if self.state.minions[acting.index()].blood < n as u8 {
                    self.pay_short(&mut a, n as u8);
                    short = true;
                } else if self.paying(|e| e.state.burn_blood_or_life(acting, n as u8)) {
                    self.lifeless(acting);
                }
            }
        }
        // Blood Cult Awareness Network: a blood or life, read as it
        // resolves; unpayable, it fizzles (rules-qa 3.6).
        if let Some(bcan) = self
            .state
            .vampire_making_taxed()
            .filter(|_| a.makes_vampires(&self.state))
        {
            let acting = a.acting;
            if self.state.minions[acting.index()].blood < 1 {
                short = true;
            } else if self.caused(Cause::Cost(crate::notes::Source::Card(bcan)), |e| {
                e.state.burn_blood_or_life(acting, 1)
            }) {
                self.lifeless(acting);
            }
        }
        // Lock: a monster's blood or life, any one target enough (LSJ
        // 20080809-2); paid with the cost, unpayable it fizzles (rules-qa
        // 3.6).
        if let Some((n, lock)) = a
            .target_minions()
            .find_map(|t| self.state.targeted_monster_surcharge(t, seat))
            .filter(|_| self.state.is_monster(a.acting))
        {
            let acting = a.acting;
            if self.state.minions[acting.index()].blood < n {
                self.caused(Cause::Cost(crate::notes::Source::Card(lock)), |e| {
                    e.pay_short(&mut a, n)
                });
                short = true;
            } else if self.caused(Cause::Cost(crate::notes::Source::Card(lock)), |e| {
                e.state.burn_blood_or_life(acting, n)
            }) {
                self.lifeless(acting);
            }
        }
        // Transcendent Laibon: an ally or a younger vampire burns blood or
        // life; unpayable, the action fizzles.
        let acting = a.acting;
        let small = |st: &crate::state::GameState, t: MinionId| {
            Some(st.small_targeters_cost(t, acting)).filter(|&n| n > 0)
        };
        if let Some(n) = a.target_minions().find_map(|t| small(&self.state, t)) {
            if self.state.minions[acting.index()].blood < n {
                self.pay_short(&mut a, n);
                short = true;
            } else if self.paying(|e| e.state.burn_blood_or_life(acting, n)) {
                self.lifeless(acting);
            }
        }
        // Chanjelin Ward: blood only, any one target enough (LSJ
        // 20080809-2); paid with the cost, unpayable it fizzles (rules-qa
        // 3.6).
        if let Some(n) = a
            .target_minions()
            .map(|t| self.state.targeted_surcharge(t, seat))
            .find(|&n| n > 0)
        {
            let acting = a.acting;
            if self.state.minions[acting.index()].is_ally() {
                short = true;
            } else if self.state.minions[acting.index()].blood < n {
                self.pay_short(&mut a, n);
                short = true;
            } else {
                self.paying(|e| e.state.lose_blood(acting, n));
                a.blood_cost += n;
            }
        }
        // Ambrosio Luis Monçada: paid with the cost; his own Methuselah's
        // action is not directed (LSJ 20030214-2).
        if a.directed_seat(&self.state).is_some() {
            if let Some(t) = a.directed_minion() {
                // Alia, God's Messenger: her card's; San Nicolás's, on a
                // Lasombra (rules-qa 9.1).
                let on_card: i32 = self
                    .state
                    .borne(t)
                    .map(|l| match l.modifier {
                        cards::Modifier::DirectedAtBearerCostsPool { n, who }
                            if who.is(&self.state, t) =>
                        {
                            i32::from(n)
                        }
                        _ => 0,
                    })
                    .sum();
                let n = self.state.printed_mod(
                    t,
                    cards::Stat::DirectedAtCostsPool,
                    crate::state::PrintedCtx::default(),
                ) + on_card;
                if n > 0 {
                    let pool = self.state.seats[seat.index()].pool;
                    short |= pool < n;
                    self.paying(|e| e.state.seats[seat.index()].lose_pool(n.min(pool)));
                    self.note_pool_burned(seat);
                    a.oust_held |= self.state.seats[seat.index()].pool <= 0;
                }
            }
        }
        // Lorrie Dunsirn: her Methuselah's pool, paid with the surcharges
        // (rules-qa 117.4), the last ousting them with the effect (45.1).
        let n = self.state.printed_mod(
            a.acting,
            cards::Stat::ActionPoolCost,
            a.printed_ctx(&self.state, None),
        );
        if n > 0 {
            let pool = self.state.seats[seat.index()].pool;
            self.paying(|e| e.state.seats[seat.index()].lose_pool(n.min(pool)));
            self.note_pool_burned(seat);
            a.oust_held |= self.state.seats[seat.index()].pool <= 0;
        }
        (a, short)
    }

    /// The acting minion pays `blood` of its action's cost as far as its
    /// blood goes (an ally its life, the last burning it).
    fn pay_short(&mut self, a: &mut ActionCtx, blood: u8) {
        let acting = a.acting;
        let due = blood.min(self.state.minions[acting.index()].blood);
        if self.state.minions[acting.index()].is_ally() {
            if self.paying(|e| e.state.burn_blood_or_life(acting, due)) {
                self.lifeless(acting);
            }
        } else {
            self.paying(|e| e.state.lose_blood(acting, due));
            a.blood_cost += due;
        }
    }

    /// The action fizzles on a cost that can no longer be paid, each part
    /// paid as far as it goes (ANK 20210124): the acting minion's blood,
    /// its Methuselah's pool, the last ousting them (owner, rules-qa
    /// 117.1, 117.2).
    fn fizzle_short(&mut self, mut a: ActionCtx, blood: u8, pool: i32) {
        self.pay_short(&mut a, blood);
        let seat = a.seat;
        self.mark_resolved(a.acting, a.kind);
        let pool = pool.min(self.state.seats[seat.index()].pool);
        if pool > 0 {
            self.paying(|e| e.state.seats[seat.index()].lose_pool(pool));
            if self.state.seats[seat.index()].pool == 0 {
                a.outcome = Some(Outcome::Fizzled);
                self.action = Some(a);
                if self.acting_pool_out(seat) {
                    return;
                }
                a = self.action.take().expect("action");
            }
        }
        self.fizzle(a)
    }

    /// The action fizzles at resolution: on to after resolution.
    fn fizzle(&mut self, mut a: ActionCtx) {
        a.outcome = Some(Outcome::Fizzled);
        self.action = Some(a);
        self.after_resolution();
    }

    /// The action reached resolution, whatever its outcome: open the
    /// after-resolution window (ANK 20220331); an ended action takes no
    /// more cards there (RTR 20180719), a failed one does (ANK 20221205).
    pub(crate) fn after_resolution(&mut self) {
        if self.release_held_oust() {
            return;
        }
        // A queued combat (Hedonism) begins after a successful action's
        // effects (rules-qa 53.3), fizzled included (56.1); lost otherwise
        // (LSJ 20090826).
        let successful = self
            .action
            .as_ref()
            .is_some_and(|a| matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)));
        if successful {
            let a = self.action.as_ref().expect("action context");
            let (m, hire) = (
                a.acting,
                matches!(a.kind, ActionKind::Recruit | ActionKind::Employ),
            );
            self.state.minions[m.index()].succeeded_this_turn = true;
            if hire {
                self.state.minions[m.index()].hired_this_turn = crate::state::Unhashed(true);
            }
            // Yusuf: the equipment the equip action equipped (from hand, from
            // another minion, found: Vast Wealth, TOM 19960130).
            let st = &self.state;
            let mut equipped = Vec::new();
            let equip_action = a.is_equip_action(st);
            if equip_action {
                match (a.card, a.target) {
                    (Some(p), _)
                        if LIBRARY[p.card as usize]
                            .types
                            .contains(&crate::library::CardType::Equipment) =>
                    {
                        equipped.push(p.card)
                    }
                    (_, Target::Card(c)) if a.kind == ActionKind::EquipFrom => {
                        equipped.push(st.cards[c.index()].card)
                    }
                    _ => {}
                }
                for c in a.gotten_equipment(st) {
                    let card = st.cards[c.index()].card;
                    if !equipped.contains(&card) {
                        equipped.push(card);
                    }
                }
            }
            self.state.minions[m.index()]
                .equipped_this_turn
                .0
                .extend(equipped);
            if equip_action {
                self.state.minions[m.index()].equip_action_this_turn = crate::state::Unhashed(true);
            }
        }
        // Siren's Lure's, a blocked action's too (ANK 20250614), not one
        // ended early (LSJ 20090826: Change of Target).
        let blocked_lure = self.action.as_ref().is_some_and(|a| {
            a.queued_combat.is_some_and(|q| q.after_resolution)
                && a.outcome == Some(Outcome::Blocked)
                && !a.ended_early
        });
        if successful || blocked_lure {
            if let Some(q) = self.begin_queued_combat() {
                self.action
                    .as_mut()
                    .expect("action context")
                    .queued_at_resolution = Some(q);
                return;
            }
        }
        // Familial Bond: the action successful, its Laibon may lock to fight.
        if let Some(a) = self
            .action
            .as_ref()
            .filter(|a| a.outcome == Some(Outcome::Successful))
        {
            if let Some(l) = a.bond.filter(|&l| {
                let v = &self.state.minions[l.index()];
                v.ready() && !v.locked && self.state.minions[a.acting.index()].ready()
            }) {
                let (seat, acting) = (self.state.minions[l.index()].owner, a.acting);
                self.action.as_mut().expect("action context").bond = None;
                self.interrupts
                    .push(crate::draws::Interrupt::MayLockToFight {
                        seat,
                        minion: l,
                        acting,
                    });
            }
        }
        // Zhenga: the action successful, up to X more allies and retainers
        // from hand, one at a time (LSJ 20070707).
        if let Some(a) = self
            .action
            .as_mut()
            .filter(|a| a.outcome == Some(Outcome::Successful) && a.extra_hires > 0)
        {
            let left = std::mem::take(&mut a.extra_hires);
            let (seat, minion) = (a.seat, a.acting);
            self.interrupts.push(crate::draws::Interrupt::ExtraHires {
                seat,
                minion,
                left,
                hired: 0,
            });
        }
        if let Some(a) = self.action.as_mut() {
            a.queued_combat = None;
            // Weigh the Heart [AUS][SER]: a minion of any Methuselah it is
            // directed at, chosen now (ANK 20180515).
            let corrupt = std::mem::take(&mut a.corrupt_if_successful);
            if successful && corrupt > 0 {
                let (seat, at) = (a.seat, a.directed_seats(&self.state));
                for _ in 0..corrupt {
                    self.interrupts.push(crate::draws::Interrupt::MinionOf {
                        seat,
                        of: seat,
                        purpose: crate::draws::MinionPurpose::CorruptAmong(at),
                    });
                }
            }
            // I am Legion: after resolution, the action successful; its own
            // cause, this reached after a combat under none.
            let n = std::mem::take(&mut a.pool_if_successful);
            let (seat, source) = (a.seat, a.cause_source());
            let draws = std::mem::take(&mut a.draws_if_passed);
            let passed = a.referendum_passed;
            if successful && n > 0 && !self.state.seats[seat.index()].ousted {
                let gain = Cause::Effect(source);
                self.caused(gain, |e| e.state.gain_pool(seat, n as i32));
            }
            for s in draws.into_iter().filter(|_| passed) {
                if !self.state.seats[s.index()].ousted {
                    self.draw_top(s);
                }
            }
        }
        self.bleed_ends_riders();
        // WMRH Talk Radio: the minion given intercept did not block since.
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.pool_if_no_block);
            let losses: Vec<(SeatId, crate::notes::Source)> = due
                .iter()
                .filter(|&&(m, since, ..)| {
                    !a.blocked_by[since.min(a.blocked_by.len())..].contains(&m)
                })
                .map(|&(_, _, s, card)| (s, card))
                .collect();
            let mut sources: Vec<crate::notes::Source> = Vec::new();
            for &(_, card) in &losses {
                if !sources.contains(&card) {
                    sources.push(card);
                }
            }
            for card in sources {
                let mut loss = vec![0; self.state.seats.len()];
                for &(s, _) in losses.iter().filter(|&&(_, c)| c == card) {
                    loss[s.index()] += 1;
                }
                self.caused(Cause::Effect(card), |e| e.burn_pool_batch(&loss));
            }
        }
        // Warsaw Station, Hag's Wrinkles: a successful action (a fizzled one
        // is successful, with no effect).
        if let Some(a) = self.action.as_ref() {
            let m = a.acting;
            let v = &self.state.minions[m.index()];
            if (a.unlock_on_success || a.unlock_if_successful.is_some_and(|c| v.clan() == Some(c)))
                && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
                && v.present()
                && !a.no_unlock
            {
                self.unlock_minion(m);
            }
        }
        // Phantom Speaker [MEL]: the failed blocker, after resolution.
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.lock_if_successful);
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                for m in due {
                    if self.state.minions[m.index()].ready() {
                        self.state.minions[m.index()].locked = true;
                    }
                }
            }
        }
        // The Art of Memory: after resolution and every combat (LSJ
        // 20031112).
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.memory);
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                for (seat, minion) in due {
                    self.interrupts
                        .push(crate::draws::Interrupt::PlayedCardToHand { seat, minion });
                }
            }
        }
        // High Aye: after resolution and every combat (LSJ 20060426).
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.discard_if_successful);
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                for (seat, n) in due {
                    if !self.state.seats[seat.index()].ousted {
                        self.interrupts
                            .push(crate::draws::Interrupt::DiscardChosen {
                                seat,
                                left: n,
                                done: 0,
                                of: None,
                                optional: true,
                                hold: false,
                            });
                    }
                }
            }
        }
        // Gwyedd: the younger vampires failing to block his undirected
        // action lock, successful or not.
        if let Some(a) = self.action.as_ref() {
            let st = &self.state;
            let ctx = a.printed_ctx(st, None);
            if st.printed_mod(
                a.acting,
                cards::Stat::LockFailedYoungerBlockersAfterResolution,
                ctx,
            ) > 0
            {
                let lock: Vec<MinionId> = a
                    .failed_attempts
                    .iter()
                    .map(|&(m, _)| m)
                    .filter(|&m| st.minions[m.index()].present() && st.younger_than(m, a.acting))
                    .collect();
                for m in lock {
                    self.state.minions[m.index()].locked = true;
                }
            }
        }
        // Shemti: ready and unlocked as the window opens, the damage then
        // ordered among the after-resolution effects (RTR 19970630, ANK
        // 20180206).
        let st = &self.state;
        if st.printed_in_play(cards::Stat::DamagesSuccessfulDirectedActors) {
            let a = self.action.as_ref().expect("action context");
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                let seats = a.directed_seats(st);
                let n: i32 = (0..st.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        st.minions[m.index()].present()
                            && seats.contains(st.minions[m.index()].owner)
                    })
                    .map(|m| {
                        st.printed_mod(
                            m,
                            cards::Stat::DamagesSuccessfulDirectedActors,
                            crate::state::PrintedCtx::default(),
                        )
                    })
                    .sum();
                let a = self.action.as_mut().expect("action context");
                a.damage_after.normal += n.max(0) as u8;
            }
        }
        // Travelers Obey the Tenets: a fizzle is a success (rules-digest
        // §3.2).
        let st = &self.state;
        let a = self.action.as_ref().expect("action context");
        if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
            && st.minions[a.acting.index()].is_vampire()
        {
            let seats = a.directed_seats(st);
            let n: u8 = st
                .in_play_layers()
                .filter_map(|l| match l.modifier {
                    cards::Modifier::DamagesSuccessfulDirectedVampires(n)
                        if seats.contains(st.card_controller(l.source)) =>
                    {
                        Some(n)
                    }
                    _ => None,
                })
                .sum();
            let a = self.action.as_mut().expect("action context");
            a.damage_after.normal += n;
        }
        // The Damned: a bleeding action successfully performed, a bleed of
        // 0 included (the action succeeded, rules-qa 24.4). Danse Macabre:
        // its unlock offered unless another grant offers the same one.
        let st = &self.state;
        let a = self.action.as_ref().expect("action context");
        if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
            && st.minions[a.acting.index()].present()
        {
            let m = a.acting;
            let burn: u8 = if a.kind == ActionKind::Bleed {
                st.borne(m)
                    .map(|l| match l.modifier {
                        cards::Modifier::HostBurnsBloodAfterSuccessfulBleed(n) => n,
                        _ => 0,
                    })
                    .sum()
            } else {
                0
            };
            let lasting = st.minions[m.index()]
                .timed
                .iter()
                .find_map(|&(l, ..)| match l {
                    cards::Lasting::MayUnlockForBloodAfterSuccess { blood, sect }
                        if st.sect_of(m) == Some(sect) =>
                    {
                        Some(blood)
                    }
                    _ => None,
                });
            let a = self.action.as_mut().expect("action context");
            a.burn_after += burn;
            if let Some(n) = lasting {
                if !a.after_resolution_unlocks.iter().any(|&(u, _)| u == m) {
                    a.after_resolution_unlocks.push((m, n));
                    a.lasting_unlock = Some(m);
                }
            }
        }
        let st = &self.state;
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::AfterResolution;
        // The resolution may have ousted seats of the order.
        a.order.retain(|s| !st.seats[s.index()].ousted);
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// A combat begun in the after-resolution window is over: the window
    /// opens again, every Methuselah may play anew.
    pub(crate) fn back_to_after_resolution(&mut self) {
        let st = &self.state;
        let a = self.action.as_mut().expect("action context");
        a.order.retain(|s| !st.seats[s.index()].ousted);
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// The action fails and its acting minion enters combat with `m` once
    /// the play or use resolving now is over (`action_advance`): failed,
    /// not blocked (LSJ 20070219).
    pub(crate) fn fail_into_combat(&mut self, m: MinionId) {
        if let Some(a) = self.action.as_mut() {
            a.failed = true;
            a.fail_combat = Some(m);
        }
    }

    /// The combat queued in the action (Hedonism) would begin after block
    /// resolution: both its minions still ready and not barred.
    pub(crate) fn queued_combat_follows(&self) -> bool {
        let ready = |m: MinionId| {
            self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
        };
        self.action.as_ref().is_some_and(|a| {
            !a.failed
                && a.queued_combat
                    .is_some_and(|q| !q.after_resolution && ready(q.pair.0) && ready(q.pair.1))
        })
    }

    /// The combat queued in the action (Hedonism) begins if both its
    /// minions are still ready (advanced rules 4.9.3) and neither is barred
    /// from a new combat: the combat begun, if it did.
    pub(crate) fn begin_queued_combat(&mut self) -> Option<QueuedCombat> {
        let q = self.action.as_mut().and_then(|a| a.queued_combat.take())?;
        let (x, y) = q.pair;
        let ready = |m: MinionId| {
            self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
        };
        if !ready(x) || !ready(y) {
            return None;
        }
        self.action
            .as_mut()
            .expect("action context")
            .drop_continuations();
        self.start_combat(x, y);
        self.state.block_combatant.0 = None;
        if let Some(c) = self.combat.as_mut() {
            c.blocker = None;
        }
        self.combat.as_mut().expect("combat").queued = true;
        let riders = std::mem::take(&mut self.action.as_mut().expect("action").queued_riders);
        self.combat_riders(&riders);
        Some(q)
    }

    /// A bleed is over, before its after-resolution window: Forward
    /// Momentum's counter, a blocked bleed included (rules-qa 53.6).
    fn bleed_ends_riders(&mut self) {
        let Some(a) = self.action.as_ref() else {
            return;
        };
        if a.kind != ActionKind::Bleed || a.state == ActionState::AfterResolution {
            return;
        }
        let (seat, acting, successful) = (a.seat, a.acting, a.bleed_successful);
        let at = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::of(seat)
        };
        for (id, r) in self.fired_riders(Hook::OwnBleedEnds, &at) {
            for e in r.effects {
                match *e {
                    Effect::BleedOutcomeCounters => {
                        let a = self.action.as_mut().expect("action context");
                        a.momentum.push((id, successful));
                    }
                    other => unreachable!("not a bleed-ends rider effect: {other:?}"),
                }
            }
        }
    }

    /// A political action card's cost paid now, before its resolution
    /// (Yawp Court, LSJ 20080201): false if unpayable — left to fizzle at
    /// resolution.
    pub(crate) fn pay_political_cost_now(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        if a.cost_paid_early {
            return true;
        }
        let Some(play) = a.card else {
            return true;
        };
        let (cost, once, used) = self.card_blood_due(a, play);
        let acting = a.acting;
        let paid = Cause::Cost(a.cause_source());
        if self.state.minions[acting.index()].blood < cost {
            return false;
        }
        self.caused(paid, |e| e.state.lose_blood(acting, cost));
        if let Some(i) = self
            .state
            .keep_spent_blood(acting, play.card, play.mode, cost)
        {
            self.interrupts.push(i);
        }
        self.spend_once_cost_off(&play, once);
        self.spend_counters(&used);
        let a = self.action.as_mut().expect("action context");
        a.cost_paid_early = true;
        a.blood_cost += cost;
        true
    }

    /// Yawp Court's combat over: the acting vampire ready at its end (LSJ
    /// 20090325-1), the Sabbat vampire takes 2 environmental damage (RTR
    /// 19970630); not ready now (LSJ 20080821), no referendum (LSJ
    /// 20060902), else on to it (rules-qa 54.1).
    pub(crate) fn after_yawp_combat(
        &mut self,
        sabbat: MinionId,
        court: CardId,
        ready_at_end: bool,
    ) {
        let acting = self.action.as_ref().expect("action context").acting;
        if ready_at_end && self.state.minions[sabbat.index()].present() {
            self.caused(Cause::Effect(crate::notes::Source::Card(court)), |e| {
                e.damage_out_of_combat(sabbat, 2, false)
            });
        }
        let Some(a) = self.action.as_mut() else {
            return;
        };
        // The action ends (LSJ 20060902) having reached resolution, its
        // cost paid (LSJ 20080201): successful with no effect, NRA, nothing
        // more played (RTR 20180719), a queued combat lost (LSJ 20090826),
        // Daring the Dawn's damage still taken (rules-qa 88.1).
        if !ready_at_end || !self.state.minions[acting.index()].ready() {
            a.ended_early = true;
            a.queued_combat = None;
            self.resolved_as(Outcome::Fizzled);
            return;
        }
        self.resume_after_queued_combat();
    }

    /// A queued combat over: the action's step goes on where it was, or
    /// its resolution, the combat begun after its effects.
    pub(crate) fn resume_after_queued_combat(&mut self) {
        let a = self.action.as_mut().expect("action context");
        if let Some(q) = a.queued_at_resolution.take() {
            // Siren's Lure's after a block: the after-combat window it held
            // back opens now, the action resolved (ANK 20250716).
            if q.after_resolution && !a.blocked_by.is_empty() {
                a.state = ActionState::AfterCombat;
                a.resolved = true;
                a.fresh_window();
                self.flow = Flow::Action;
                return;
            }
            self.after_resolution();
            return;
        }
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// The combat ended: open the after-combat window (rules-qa 2.1: once,
    /// after all combats of the block). A combat queued meanwhile (Hedonism)
    /// comes right after the block's, the window once both are over (ANK
    /// 20250613, 20250710).
    pub(crate) fn after_combat(&mut self) {
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::AfterCombat;
        // A failed action loses it (Champion's combat; rules-qa 56.1).
        if a.failed {
            a.queued_combat = None;
        }
        if !a.queued_combat.is_some_and(|q| q.after_resolution)
            && self.begin_queued_combat().is_some()
        {
            return;
        }
        self.action.as_mut().expect("action context").fresh_window();
        self.flow = Flow::Action;
    }

    /// A blocked leave-torpor (rulebook "Leave Torpor"): no combat; the
    /// blocking vampire may diablerise the acting vampire, else — or if the
    /// blocker is an ally — the action simply fails (no cost paid).
    pub(crate) fn torpor_block_request(&self) -> DecisionRequest {
        let a = self.action.as_ref().expect("action context");
        let blocker = a.blocker.expect("blocker");
        let mut options = vec![Choice::Pass];
        if !self.state.cannot_diablerize(blocker) {
            options.push(Choice::Diablerise);
        }
        DecisionRequest::new(
            self.state.minions[blocker.index()].owner,
            WindowLabel::TorporBlock,
            options,
        )
    }

    pub(crate) fn torpor_block_apply(&mut self, choice: &Choice) {
        let a = self.action.as_mut().expect("action context");
        a.outcome = Some(Outcome::Blocked);
        let (blocker, acting) = (a.blocker.expect("blocker"), a.acting);
        match choice {
            Choice::Pass => self.after_resolution(),
            Choice::Diablerise => {
                let then = crate::control::BurnThen::TorporBlock { blocker };
                if self.ask_burn(acting, then) {
                    // Resumed by the wait's end (`settle_answers`).
                    self.flow = Flow::Action;
                } else {
                    self.torpor_block_diablerie(blocker, acting);
                }
            }
            other => unreachable!("illegal torpor-block choice {other:?}"),
        }
    }

    /// A blocked leave-torpor's diablerie, its victim's controller asked.
    pub(crate) fn torpor_block_diablerie(&mut self, blocker: MinionId, acting: MinionId) {
        let rule = Cause::Effect(crate::notes::Source::Rule(crate::notes::Rule::Diablerie));
        if self.caused(rule, |e| e.diablerise_to(blocker, acting, true)) {
            self.after_diablerie(blocker, acting);
        } else {
            self.after_resolution();
        }
    }

    /// The diablerie action's resolution, its victim's controller asked.
    pub(crate) fn diablerie_action(&mut self, diablerist: MinionId, victim: MinionId) {
        // A diablerie card's own text, once it is done.
        let play = self.action.as_ref().and_then(|a| a.card);
        if !self.diablerise_to(diablerist, victim, true) {
            return self.after_resolution();
        }
        if let Some(p) = play.filter(|_| self.state.minions[diablerist.index()].present()) {
            self.diablerie_card_text(diablerist, victim, p);
        }
        self.after_diablerie(diablerist, victim);
    }

    /// Rulebook "Diablerie": the steps resolve as one, nothing played
    /// between them. Step 2 (the victim's equipment taken) is a choice:
    /// with equipment the diablerist could hold, an interrupt asks it, and
    /// steps 1 and 3 (`diablerie_burns`) follow as it ends.
    /// Whether it succeeded: the victim's burn replaced (Byzar's own,
    /// Charigger's) makes it unsuccessful, the diablerist getting nothing,
    /// no blood hunt (LSJ 20100228; advanced rules §3.7.8.3; owner, rules-qa
    /// 121.20); Byzar's torpor left to the caller unless `to_torpor`
    /// (`Engine::replace_burn`).
    pub(crate) fn diablerise_to(
        &mut self,
        diablerist: MinionId,
        victim: MinionId,
        to_torpor: bool,
    ) -> bool {
        if self.burn_replaced(victim, to_torpor) {
            return false;
        }
        // Crimson Fury [ANI]: the diablerist burned first, the victim burned
        // once, nothing gained; still successful (LSJ 20011008).
        if !self.state.minions[diablerist.index()].present() {
            self.burn_minion_now(victim);
            return true;
        }
        let barred = self.state.printed_mod(
            victim,
            cards::Stat::NoBloodHuntIfDiablerized,
            crate::state::PrintedCtx::default(),
        ) > 0;
        if let (true, Some(a)) = (barred, self.action.as_mut()) {
            a.no_blood_hunt = true;
        }
        // Path of the Void: burned as its vampire diablerizes.
        let burn: Vec<CardId> = self
            .state
            .borne(diablerist)
            .filter(|l| l.modifier == cards::Modifier::BurnsAsBearerDiablerizes)
            .map(|l| l.source)
            .collect();
        for c in burn {
            self.burn_card_in_play(c);
        }
        // Read for Blade Clot as the diablerist's player (Orun's).
        let by = self.state.minions[diablerist.index()].owner;
        self.state.victim_capacity = self.state.capacity_by(victim, by).unwrap_or(0);
        self.state.diablerist_capacity =
            crate::state::Unhashed(self.state.capacity_by(diablerist, by).unwrap_or(0));
        self.burned_by(diablerist, victim);
        // Regent: to a Sabbat diablerist, before the victim burns (and the
        // blood hunt is called).
        if self.state.sect_of(diablerist) == Some(crate::crypt::Sect::Sabbat) {
            for ci in 0..self.state.cards.len() {
                let c = &self.state.cards[ci];
                let moves = c.in_play
                    && c.host == Some(victim)
                    && cards::lookup(c.card).is_some_and(|d| {
                        d.modes[c.mode as usize]
                            .effects
                            .contains(&Effect::MovesToSabbatDiablerist)
                    });
                // Persona Non Grata's bearer cannot gain it: the card stays.
                let moves = moves
                    && c.represented_title()
                        .is_none_or(|t| self.state.may_gain_title(diablerist, t));
                if moves {
                    let id = CardId(ci as u32);
                    self.state.set_host(CardId(ci as u32), diablerist);
                    if let Some(t) = self.state.cards[ci].represented_title() {
                        self.gain_title(diablerist, t, Some(id));
                    }
                }
            }
        }
        if self.diablerie_equipment(diablerist, victim).is_empty() {
            self.diablerie_burns(diablerist, victim);
            return true;
        }
        let seat = self.state.minions[diablerist.index()].owner;
        self.interrupts
            .push(crate::draws::Interrupt::DiablerieEquipment {
                seat,
                diablerist,
                victim,
                diablerie: true,
            });
        true
    }

    /// The victim's equipment taken: a diablerie's step 3, or Sacrificial
    /// Lamb's burn, blood equal to its capacity read before (ignore excess
    /// blood), if it burned.
    pub(crate) fn taken_from_burns(&mut self, taker: MinionId, victim: MinionId, diablerie: bool) {
        if diablerie {
            self.diablerie_burns(taker, victim);
            return;
        }
        let taker_seat = self.state.minions[taker.index()].owner;
        let capacity = self.state.capacity_by(victim, taker_seat).unwrap_or(0);
        self.burn_minion_now(victim);
        if !self.state.minions[victim.index()].in_play && self.state.minions[taker.index()].in_play
        {
            self.state.gain_blood(taker, capacity);
        }
    }

    /// Rulebook "Diablerie" steps 1 and 3: blood to the diablerist, victim
    /// burned.
    pub(crate) fn diablerie_burns(&mut self, diablerist: MinionId, victim: MinionId) {
        let taken = self.state.minions[victim.index()].blood;
        // Marta: an older victim, read before it burns.
        let older = self.state.younger_than(diablerist, victim);
        // Codex of the Damned: read on the diablerist as it commits the
        // diablerie, its equipment usable (rules-qa 76.16); the younger
        // vampires against the victim's capacity before it burns.
        let borne = |e: &Self, stat| {
            if e.state.equipment_unusable(diablerist) {
                0
            } else {
                e.state.bearer_always(diablerist, stat)
            }
        };
        let seat = self.state.minions[diablerist.index()].owner;
        let taught: Vec<MinionId> =
            if borne(self, cards::Stat::OwnYoungerVampiresMasterOnDiablerie) > 0 {
                self.state
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        m != diablerist
                            && v.ready()
                            && v.is_vampire()
                            && self.state.younger_than(m, victim)
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let victim_seat = self.state.minions[victim.index()].owner;
        let (turn, clan) = (self.state.turn, self.state.minions[victim.index()].clan());
        self.state.minions[diablerist.index()]
            .diableries
            .0
            .push((turn, clan));
        // Its blood taken, a loss (rules-qa 95.2); burned from torpor: the
        // cards on it go, no "ready minion" rider.
        self.state.victim_blood.0 = taken;
        self.state.lose_blood(victim, taken);
        self.burn_minion_now(victim);
        if let Some(c) = self.combat.as_mut() {
            if let Some(i) = c.side_of_minion(victim) {
                c.sides[i].burned_blood = Some(taken);
            }
        }
        self.state.gain_blood(diablerist, taken);
        if older {
            self.state.minions[diablerist.index()].diablerized_older = true;
            let n = self.state.printed_mod(
                diablerist,
                cards::Stat::BloodAfterOlderDiablerie,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                self.state.gain_blood(diablerist, n as u8);
            }
            // Sandra White: the victim's controller burns pool.
            let n = self.state.printed_mod(
                diablerist,
                cards::Stat::PoolBurnAfterOlderDiablerie,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                let mut loss = vec![0; self.state.seats.len()];
                loss[victim_seat.index()] = n;
                self.burn_pool_batch(&loss);
            }
        }
        // Tyler: unlocked, n blood from the bank, any diablerie.
        let n = self.state.printed_mod(
            diablerist,
            cards::Stat::UnlockAndBloodOnDiablerie,
            crate::state::PrintedCtx::default(),
        );
        if n > 0 {
            self.effect_unlock(diablerist);
            self.state.gain_blood(diablerist, n as u8);
        }
        // Mictlantecuhtli, Codex of the Damned: each other ready vampire of
        // the diablerist's controller, before the blood hunt.
        let n = self.state.printed_mod(
            diablerist,
            cards::Stat::OwnReadyVampiresGainOnDiablerie,
            crate::state::PrintedCtx::default(),
        ) + borne(self, cards::Stat::OwnReadyVampiresGainOnDiablerie);
        if n > 0 {
            let fed: Vec<MinionId> = self
                .state
                .minions_of(seat)
                .filter(|&m| {
                    let v = &self.state.minions[m.index()];
                    m != diablerist && v.ready() && v.is_vampire()
                })
                .collect();
            for m in fed {
                self.state.gain_blood(m, n as u8);
            }
        }
        // Blood Weakens, The Slow Withering: ignored until a Gehenna event
        // is played; their replacement is drawn.
        self.state.minions[diablerist.index()].diablerie_shield = true;
        self.release_held(Release::Diablerie);
        // Advanced rules 4: an older victim gives a Discipline, its blood
        // already drained (a capacity the card adds brings none); asked
        // before the cards played on the diablerie (rules-qa 81.1).
        if older {
            self.interrupts
                .push(crate::draws::Interrupt::DisciplineSearch {
                    seat,
                    minion: diablerist,
                    named: &[],
                    left: 1,
                    entering: false,
                    hand_or_burn: false,
                    no_hand: false,
                    library_only: false,
                    by_card: false,
                });
        }
        for minion in taught {
            if self.state.minions[minion.index()].present() {
                self.interrupts
                    .push(crate::draws::Interrupt::DisciplineSearch {
                        seat,
                        minion,
                        named: &[],
                        left: 1,
                        entering: false,
                        hand_or_burn: false,
                        no_hand: false,
                        library_only: false,
                        by_card: true,
                    });
            }
        }
    }

    /// Cloak of Blood's Discipline, Stealing Years on the diablerist.
    fn diablerie_card_text(&mut self, diablerist: MinionId, victim: MinionId, p: PlayCtx) {
        let effects = cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects);
        for e in effects {
            match e {
                Effect::GainVictimDiscipline => {
                    let seat = self.state.minions[diablerist.index()].owner;
                    self.interrupts
                        .push(crate::draws::Interrupt::GainVictimDiscipline {
                            seat,
                            minion: diablerist,
                            victim,
                        });
                }
                Effect::PutOnActor => {
                    let entering =
                        CardInPlay::entering(p.card, *p.copy, p.seat, Some(diablerist), p.mode);
                    self.place_now(entering, crate::plays::ModeLayers::Push, false);
                    self.action.as_mut().expect("action").card_entered_play = true;
                }
                _ => {}
            }
        }
    }

    /// `by` is burning `victim`: a non-Red List vampire is recorded on `by`
    /// (Rubicon); for a Red List one, `by`'s controller may award a trophy
    /// (rulebook "Red List"), before any blood hunt.
    pub(crate) fn burned_by(&mut self, by: MinionId, victim: MinionId) {
        let red_list = self.state.is_red_list(victim);
        if !red_list && self.state.minions[victim.index()].is_vampire() {
            let entry = (self.state.turn, self.state.minions[victim.index()].owner);
            self.state.minions[by.index()].burned_vampires.0.push(entry);
        }
        if red_list && self.state.minions[by.index()].is_vampire() {
            let seat = self.state.minions[by.index()].owner;
            self.interrupts.push(crate::draws::Interrupt::AwardTrophy {
                seat,
                minion: by,
                searched: false,
            });
        }
    }

    /// A diablerie card's votes in its blood hunt (Cloak of Blood, Stealing
    /// Years), kept with the referendum's bonuses.
    fn diablerie_card_votes(&mut self, diablerist: MinionId, card: Option<PlayCtx>) {
        let Some(p) = card else { return };
        let effects = cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects);
        let anarchs: Vec<MinionId> = (0..self.state.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                self.state.minions[m.index()].ready()
                    && self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch)
            })
            .collect();
        let Some(r) = self.referendum.as_mut() else {
            return;
        };
        for e in effects {
            match *e {
                Effect::BloodHuntVotesForDiablerist(n) => r.bonus.push((diablerist, n)),
                Effect::BloodHuntVotesForAnarchs(n) => {
                    r.bonus.extend(anarchs.iter().map(|&m| (m, n)))
                }
                Effect::BloodHuntFavorOnlyClans(clans) => r.favor_only_clans = clans,
                _ => {}
            }
        }
    }

    /// The diablerie made: a window for the cards played on its blood
    /// (Slake the Thirst), the blood hunt as it closes.
    pub(crate) fn after_diablerie(&mut self, diablerist: MinionId, victim: MinionId) {
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::AfterDiablerie(diablerist, victim);
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// The blood hunt referendum, from the diablerist's controller clockwise
    /// (DESIGN §4.2).
    fn end_action_into_blood_hunt(&mut self, diablerist: MinionId, victim: MinionId) {
        // The blood hunt is part of the action (spec §3.7.8.1): the action
        // ends after it, through its after-resolution window (rules-qa 5.8).
        self.action.as_mut().expect("action context").diablerist = Some(diablerist);
        // "Blood hunts cannot be called on the attached vampire" (Archon).
        // Fueled by Heart's Blood: not on a vampire with capacity above its
        // counters who diablerized a younger one.
        let fueled = self
            .state
            .global(cards::Modifier::NoBloodHuntAboveCounters)
            .is_some_and(|c| {
                let by = self.state.cards[c.index()].owner;
                self.state.capacity_by(diablerist, by).unwrap_or(0)
                    > self.state.cards[c.index()].counters
                    && self.state.younger_by(victim, diablerist, by)
                    // Not Karen (LSJ 20100121).
                    && !self.state.gehenna_immune(diablerist)
            });
        // Harlan's bar is his diablerie's: a second one in the action has
        // its own hunt.
        let victims = std::mem::take(&mut self.action.as_mut().expect("action").no_blood_hunt);
        // A diablerist burned by its victim's Crimson Fury: no blood hunt.
        let gone = !self.state.minions[diablerist.index()].present();
        if self.state.blood_hunt_barred(diablerist) || fueled || victims || gone {
            if !self.resume_hunted_combat() {
                self.after_resolution();
            }
            return;
        }
        if self.release_held_oust() {
            return;
        }
        let seat = self.state.minions[diablerist.index()].owner;
        let card = self.action.as_ref().and_then(|a| a.card);
        self.start_referendum(RefKind::BloodHunt { diablerist }, seat, None);
        self.diablerie_card_votes(diablerist, card);
    }

    /// `seat`'s card canceled, failed or bounced the action of `acting`:
    /// a hindrance (`profile::Count::Hindrances`), unless the actor's own
    /// (Spying Mission, Tangle Atropos' Hand). A blocked action ended is
    /// the block's, counted as one.
    pub(crate) fn hinder(&mut self, seat: SeatId, acting: SeatId) {
        if seat != acting {
            self.profiles[seat.index()].add(crate::profile::Count::Hindrances, 1);
        }
    }

    /// Effects of a modifier / reaction / master resolved during the action.
    pub(crate) fn apply_action_effect(&mut self, effect: Effect, play: &PlayCtx) {
        let mut a = self.action.take().expect("action context");
        let mut burned = None;
        let mut damaged = None;
        let mut burn_held: Option<(MinionId, cards::Holding)> = None;
        let mut both = None;
        let mut with_retainers = None;
        let mut stolen = None;
        match effect {
            Effect::AnimalBoostIfSuccessful { n, life } => a.animal_boost = Some((n, life)),
            Effect::PutOnRecruitedIfSuccessful { life, lock } => {
                a.put_on_recruited.push((
                    crate::combat::Held::from_play(play, play.actor.expect("the recruiter"), 0),
                    life,
                    lock,
                ));
            }
            Effect::TakeOverAction => {
                let new = play.actor.expect("the masking vampire");
                self.unlock_minion(a.acting);
                self.state.minions[new.index()].locked = true;
                a.acting = new;
                let (seat, minion) = (a.seat, new);
                self.push_note(crate::notes::Note::Acting { seat, minion });
            }
            Effect::AddStealth(n) => a.stealth_mods += n,
            // "The chosen vampire burns 1 blood, or this card has no effect"
            // (Stealth Ritus): all or nothing, as Gestalt.
            Effect::StealthIfTargetBurnsBlood { blood, stealth } => {
                if let Target::Minion(t) = play.target {
                    let v = &self.state.minions[t.index()];
                    if v.ready() && v.blood >= blood {
                        self.state.burn_blood(t, blood);
                        a.stealth_mods += stealth;
                    }
                }
            }
            // Its capacity, or an ally's printed cost, pool or blood (a
            // token's 0).
            Effect::PactCountersOnActing(n) => {
                let m = a.acting;
                let cost = match self.state.minions[m.index()].kind.ally_card() {
                    Some(_) => self.state.ally_cost(m),
                    None => 0,
                };
                let at = self.state.capacity_by(m, play.seat).unwrap_or(cost);
                let v = &mut self.state.minions[m.index()];
                v.pact = v.pact.saturating_add(n);
                if v.pact >= at {
                    v.pact = 0;
                    v.made_infernal = true;
                }
            }
            Effect::NoLockForBlock => {
                a.no_lock_blockers
                    .push(play.actor.expect("the blocking minion"));
            }
            // For the rest of the action (rules-qa 15.2).
            Effect::AddIntercept(n) => {
                // The minion given the intercept: the card's actor, else the
                // minion attempting to block.
                let m = play
                    .actor
                    .or(match a.state {
                        ActionState::Attempt(m) => Some(m),
                        _ => None,
                    })
                    .expect("intercepting minion");
                if !(a.no_gear_intercept && cards::equipment_or_conviction(play.card)) {
                    a.intercept_given.push((m, n as i8));
                }
            }
            Effect::BleedMod { n, limited } => {
                a.bleed_mods += n;
                if limited {
                    a.limited_bleed_used = true;
                }
            }
            Effect::BleedModX { limited } => {
                a.bleed_mods += play.x;
                if limited {
                    a.limited_bleed_used = true;
                }
            }
            Effect::LockActorHeldX(h) => self.lock_held(a.acting, h, play.x, None),
            Effect::CoinFlipBleed(n) => {
                if self.rng.below(2) == 0 {
                    a.bleed_mods += n;
                }
            }
            // Heads 0, as Esau's.
            Effect::CoinFlipUnblockableOrDamage(n) => {
                if self.rng.below(2) == 0 {
                    a.unblockable = true;
                } else {
                    damaged = Some((a.acting, n));
                }
            }
            Effect::BlockerControllerOpenHand => {
                let blocker = a.blocker.or(match a.state {
                    ActionState::Attempt(m) => Some(m),
                    _ => None,
                });
                if let Some(b) = blocker {
                    let s = self.state.minions[b.index()].owner;
                    self.state.seats[s.index()].combat_open_hand = true;
                }
            }
            Effect::NamedPaysForStealth(name) => {
                let payer = self.state.minions_of(play.seat).find(|&m| {
                    let v = &self.state.minions[m.index()];
                    v.ready() && v.name() == name && v.blood > 0
                });
                if let Some(m) = payer {
                    self.state.burn_blood(m, 1);
                    a.stealth_mods += 1;
                }
            }
            Effect::FailOrFightBond => a.bond = play.actor,
            Effect::ReduceBleed(n) => a.bleed_reduce += n,
            Effect::AlliesCannotBlock => a.allies_cannot_block = true,
            Effect::AlliesCannotBlockUnless(l) => a.allies_block_only = Some(l),
            Effect::VampiresCannotBlock => a.vampires_cannot_block = true,
            Effect::SmallMonstersCannotBlock {
                capacity_below,
                ally_pool_below,
            } => a.small_monsters_cannot_block = Some((capacity_below, ally_pool_below)),
            Effect::SmallNonInfernalCannotBlock(n) => a.small_non_infernal_cannot_block = n,
            Effect::VampireBlockToll(n) => a.vampire_block_toll += n,
            Effect::Unblockable => a.unblockable = true,
            Effect::NoMoreModifiers => a.no_more_modifiers = true,
            Effect::ContinueUnblocked => a.continued = true,
            Effect::UnlockBlocker => {
                if let Some(&b) = a.blocked_by.last() {
                    self.unlock_minion(b);
                }
            }
            // Power of One [obt]: what it has, before block resolution; an
            // ally's last life burns it.
            Effect::BlockerBurnsBloodOrLife(n) => {
                if let Some(&b) = a.blocked_by.last() {
                    self.state.burn_blood(b, n);
                    let v = &mut self.state.minions[b.index()];
                    if v.is_ally() && v.blood == 0 {
                        self.action = Some(a);
                        self.lifeless(b);
                        a = self.action.take().expect("action");
                    }
                }
            }
            Effect::DamageAfterResolution { n, aggravated } => {
                if aggravated {
                    a.damage_after.aggravated += n;
                } else {
                    a.damage_after.normal += n;
                }
            }
            Effect::BurnActingAfterZeroBleed(n) => a.burn_after_zero_bleed += n,
            Effect::PoolIfSuccessful(n) => a.pool_if_successful += n,
            Effect::DrawIfReferendumPasses => a.draws_if_passed.push(play.seat),
            Effect::QueueCombatWithLast => {
                if let Some([x, y]) = a.last_combat {
                    a.queued_combat = Some(QueuedCombat::at_block(x, y));
                }
            }
            Effect::UnlockActorIfSuccessful => a.unlock_on_success = true,
            Effect::DiscardUpToIfSuccessful(n) => a.discard_if_successful.push((play.seat, n)),
            Effect::PlayedCardToHandIfSuccessful => a
                .memory
                .push((play.seat, play.actor.expect("acting minion"))),
            Effect::ActsAsMortalAlly => {
                if let Some(m) = play.actor {
                    let owner = self.state.minions[m.index()].owner;
                    self.state.minions[m.index()].timed.push((
                        cards::Lasting::AsMortalAlly,
                        crate::state::Expiry::Action,
                        owner,
                    ));
                }
            }
            // The card the referendum was called with, still bound for the
            // ash heap as this resolves (LSJ 20050804); none with Charming
            // Lobby's.
            Effect::StoreActionCardOnActor => {
                if self.political_card_to_ash(&a) {
                    a.store_card_on = play.actor;
                }
            }
            Effect::EquipActionWeaponNow => {
                if let Some((pool, blood)) = self.action_weapon_cost(&a) {
                    let play = a.card.expect("the weapon");
                    let (seat, acting) = (a.seat, a.acting);
                    self.paying(|e| {
                        e.state.seats[seat.index()].lose_pool(pool);
                        e.state.lose_blood(acting, blood);
                    });
                    a.card_entered_play = true;
                    a.idle_weapon = self.equip_from_hand(seat, acting, play);
                }
            }
            // The pool an effect, not a cost: X chosen as played, up to the
            // whole pool (`Terms::XPool`).
            Effect::ReduceBleedForPoolX { mul, plus } => {
                self.state.seats[play.seat.index()].lose_pool(play.x as i32);
                if play.x > 0 && self.state.prey(a.seat) == play.seat && a.seat != play.seat {
                    a.prey_burned = true;
                }
                a.bleed_reduce += mul * play.x + plus;
            }
            Effect::ReduceBleedPerActingHandCard(t) => {
                let n = self.state.seats[a.seat.index()]
                    .hand
                    .iter()
                    .filter(|&&c| LIBRARY[c as usize].types.contains(&t))
                    .count();
                a.bleed_reduce += n as u8;
            }
            Effect::TargetCannotBlock => {
                if let cards::Target::Minion(t) = play.target {
                    a.barred_blockers.push(t);
                }
            }
            Effect::NoUnlockThisAction => a.no_unlock = true,
            Effect::TargetNoReactions => {
                if let cards::Target::Minion(t) = play.target {
                    a.no_reactions.push(t);
                }
            }
            Effect::TargetNoReactionsOrPowers => {
                if let cards::Target::Minion(t) = play.target {
                    a.no_reactions.push(t);
                    a.no_reaction_powers.push(t);
                }
            }
            Effect::UnlockAtEndIfBlocks => {
                a.unlock_at_end_if_blocked
                    .push(play.actor.expect("a reacting minion"));
            }
            Effect::BleedBurnsNoPool => a.bleed_no_pool = true,
            Effect::FightActingAtResolution => {
                a.resolution_combat = play.actor;
            }
            Effect::NextReactionCosts(n) => a.reaction_surcharge += n,
            // The bleed amount as it resolves; later increases still count.
            Effect::ReduceBleedToZero => {
                self.hinder(play.seat, a.seat);
                self.action = Some(a);
                let n = self
                    .action
                    .as_ref()
                    .expect("action")
                    .bleed_amount(&self.state);
                a = self.action.take().expect("action");
                a.bleed_reduce += n;
            }
            Effect::EndBlockedAction => {
                if a.blocker.is_none() {
                    self.hinder(play.seat, a.seat);
                }
                a.ended_early = true;
                if !a.no_unlock {
                    self.unlock_minion(a.acting);
                }
            }
            Effect::EndBlockedActionLocked => {
                if a.blocker.is_none() {
                    self.hinder(play.seat, a.seat);
                }
                a.ended_early = true;
            }
            Effect::StealthForNextActions => {
                let m = play.actor.expect("actor");
                let x = play.x.min(self.state.minions[m.index()].blood);
                self.state.lose_blood(m, x);
                self.state.seats[play.seat.index()].veil_left += x;
                self.state.veil_superior = true;
            }
            Effect::StrengthThisAction(n) => a.strength_bonus += n,
            Effect::AggravatedHandsThisAction => a.aggravated_hands = true,
            Effect::HandStrikeDamageThisAction(n) => a.hand_damage += n,
            Effect::BlockToll(n) => a.block_toll_extra += n,
            Effect::BlockTollBlood(n) => a.block_toll_blood += n,
            Effect::UnlockActingForActorBlood(n) => {
                a.unlock_paid_by.push((play.actor.expect("actor"), n));
            }
            Effect::StrikeTollIfBlocks(n) => {
                a.strike_toll_if_blocks
                    .push((play.actor.expect("actor"), n));
            }
            // Hedonism: the attempting minion locked, a combat queued with
            // it — before its attempt fails.
            Effect::LockAttempting => {
                if let ActionState::Attempt(m) = a.state {
                    self.state.minions[m.index()].locked = true;
                }
            }
            Effect::AttemptingBurnsBlood(n) => {
                if let ActionState::Attempt(m) = a.state {
                    self.state.burn_blood(m, n);
                }
            }
            Effect::AttemptingToTorpor => {
                if let ActionState::Attempt(m) = a.state {
                    if self.state.minions[m.index()].ready() {
                        self.minions_to_torpor(&[m]);
                    }
                }
            }
            Effect::CancelAction => {
                self.hinder(play.seat, a.seat);
                a.attempt_failed(&self.state, true);
                a.ended_early = true;
                a.canceled = true;
            }
            Effect::ActionCardToHand => a.card_to_hand = a.card.is_some(),
            Effect::BarSectVotesInReferendum(sect) => a.barred_vote_sect = Some(sect),
            Effect::StealthOnNextAction(n) => {
                let m = play.actor.expect("the acting vampire");
                self.state.minions[m.index()].next_action_stealth += n;
            }
            // Fast Reaction: the acting minion in combat with this vampire
            // once the after-combat window closes, unable to strike in its
            // first round; [AUS] a press for this vampire.
            Effect::QueueCombatAfterBlock {
                with_blocker,
                press,
            } => {
                let m = play.actor.expect("actor");
                let opponent = if with_blocker {
                    a.blocker.expect("blocker")
                } else {
                    a.acting
                };
                a.queued_combat = Some(QueuedCombat::at_block(opponent, m));
                let tags = crate::combat::played_tags(play);
                a.queued_riders = vec![(opponent, cards::BlockRider::NoStrikeFirstRound, tags)];
                if press {
                    a.queued_riders.push((m, cards::BlockRider::Press, tags));
                }
            }
            Effect::QueueCombatWithAttempting { after_resolution } => {
                if let ActionState::Attempt(m) = a.state {
                    a.queued_combat = Some(QueuedCombat {
                        pair: (play.actor.expect("actor"), m),
                        after_resolution,
                    });
                }
            }
            Effect::PutOnActorIfBleedSuccessful => {
                let h = crate::combat::Held::from_play(play, play.actor.expect("actor"), 0);
                a.put_if_bleed_successful.push(h);
            }
            // Hospital Food: "the anarch gains an additional blood" — a
            // hunt bonus of this action (rules-qa 63.12).
            Effect::HuntBonusThisAction(n) => {
                self.state.layers.push(cards::Layer {
                    scope: Scope::Action,
                    modifier: cards::Modifier::ActionHunt(n),
                    source: crate::state::CardId(u32::MAX),
                });
            }
            Effect::YoungerIntercept(n) => {
                let than = play.actor.expect("actor");
                self.state.layers.push(cards::Layer {
                    scope: Scope::Action,
                    modifier: cards::Modifier::InterceptModYoungerThan { than, n },
                    source: crate::state::CardId(u32::MAX),
                });
            }
            Effect::DistributeMargin {
                clan,
                pool,
                titled_pool,
            } => {
                let titled = self.state.title_of(a.acting) != crate::crypt::Title::None;
                if a.margin > 0 {
                    self.interrupts.push(crate::draws::Interrupt::MarginPool {
                        seat: play.seat,
                        left: a.margin.min(u8::MAX as u32) as u8,
                        cap: if titled { titled_pool } else { pool },
                        clan,
                    });
                }
            }
            Effect::GainBloodPerMargin => {
                // Voter Captivation: 1 blood per vote of the margin; X of
                // them to the pool instead (a passed referendum with no
                // polling step passes by 0: PIB 20150105).
                let m = play.actor.expect("actor");
                let to_pool = play.x.min(a.margin as u8);
                self.state.gain_blood(m, a.margin as u8 - to_pool);
                self.state.gain_pool(play.seat, to_pool as i32);
            }
            Effect::Wake => a.woken.push(play.actor.expect("waking minion")),
            Effect::WakeTarget => {
                let t = play.target.minion();
                a.woken.push(t);
            }
            Effect::IfBlocks(rider) => a.block_riders.push((
                play.actor.expect("actor"),
                rider,
                crate::combat::played_tags(play),
            )),
            Effect::BlockRiderBoth(rider) => {
                if let Some(b) = a.blocker {
                    let tags = crate::combat::played_tags(play);
                    a.block_riders.push((a.acting, rider, tags));
                    a.block_riders.push((b, rider, tags));
                }
            }
            Effect::IfAttemptingBlocks(rider) => {
                if let ActionState::Attempt(m) = a.state {
                    a.block_riders
                        .push((m, rider, crate::combat::played_tags(play)));
                }
            }
            // The minion attempting to block (Form of the Bat [pro]: "the
            // blocking minion gets -1 intercept"), for the rest of the
            // action.
            Effect::AttemptingIntercept(n) => {
                if let ActionState::Attempt(m) = a.state {
                    if !(n > 0 && a.no_gear_intercept && cards::equipment_or_conviction(play.card))
                    {
                        a.intercept_given.push((m, n));
                    }
                }
            }
            Effect::AttemptFails => a.attempt_failed(&self.state, true),
            Effect::AttemptFailsIf(requires) => {
                if let ActionState::Attempt(_) = a.state {
                    if requires.iter().all(|&r| {
                        cards::holds(
                            r,
                            &self.state,
                            play.seat,
                            play.actor,
                            Some(play),
                            Some(&a),
                            None,
                            None,
                            false,
                        )
                    }) {
                        a.attempt_failed(&self.state, true);
                    }
                }
            }
            Effect::PreventEachCombatThisAction(n) => {
                a.combat_prevents.push((play.actor.expect("actor"), n));
            }
            Effect::ActingCannotActThisTurn => {
                self.state.minions[a.acting.index()].recruited = true;
            }
            Effect::PutOnEquippedIfSuccessful => {
                a.put_on_equipped = Some(crate::combat::Held::from_play(
                    play,
                    play.actor.expect("the equipping minion"),
                    0,
                ));
            }
            Effect::AshToLibraryTopAfterResolution { any_played } => {
                a.ash_to_top = Some(any_played);
            }
            Effect::PointsInterceptThisAction(n) => {
                for (m, k) in play.picks.iter().zip(play.points) {
                    if let Some(m) = *m {
                        a.intercept_given.push((m, n.saturating_mul(k as i8)));
                    }
                }
            }
            Effect::PicksCannotBlockOrReact => {
                for &m in play.picks.iter().flatten() {
                    a.barred_blockers.push(m);
                    a.no_reactions.push(m);
                }
            }
            Effect::AttemptFailsBarSeat => {
                if let ActionState::Attempt(m) = a.state {
                    a.barred_seats.push(self.state.minions[m.index()].owner);
                }
                a.attempt_failed(&self.state, true);
            }
            Effect::FailBlockForCorruption => a.corruption_fails += 1,
            Effect::UnlockForCorruption(n) => a.corruption_unlock = n,
            Effect::VeilThins(d) => {
                // Each copy its toll (owner, rules-qa 69.12).
                a.veil_thins.push(d);
                // The minion attempting now pays this card's blood (none
                // with the Discipline), or resigns its attempt.
                if let ActionState::Attempt(m) = a.state {
                    if !self.state.has_discipline(m, d) {
                        let seat = self.state.minions[m.index()].owner;
                        self.interrupts.push(crate::draws::Interrupt::BlockToll {
                            seat,
                            minion: m,
                            n: 1,
                        });
                    }
                }
            }
            Effect::LockFailedBlockers => a.lock_failed = true,
            // Negative stealth is left unchanged (LSJ 20021211).
            Effect::ReduceStealthToZero => {
                let s = a.stealth(&self.state).max(0) as u8;
                a.stealth_reduce = a.stealth_reduce.saturating_add(s);
            }
            Effect::TargetAttemptsBlock(n) => {
                let t = play.target.minion();
                self.unlock_minion(t);
                a.intercept_given.push((t, n as i8));
                // Its toll unpayable by now (the card's own blood paid
                // first): no attempt (rules-qa 42.8).
                if a.begins_attempt(&self.state, play.seat, t) && self.block_toll(&a, t).is_some() {
                    a.attempt(&self.state, t);
                    self.action = Some(a);
                    self.pay_block_toll(t, true);
                    return;
                }
            }
            Effect::BurnForInterceptThisAction => {
                a.burn_for_intercept.push(play.actor.expect("actor"))
            }
            Effect::PoolForInterceptThisAction => {
                if let Target::Minion(t) = play.target {
                    a.pool_for_intercept.push((t, play.seat));
                }
            }
            Effect::CloseEachRoundIfBlocked => a.block_riders.push((
                a.acting,
                cards::BlockRider::RangeEachRound(crate::combat::Range::Close),
                crate::combat::played_tags(play),
            )),
            Effect::TargetBurnsBloodForIntercept => {
                if let Target::Minion(t) = play.target {
                    a.burn_for_intercept.push(t);
                }
            }
            Effect::PoolIfAttemptingDoesNotBlock => {
                if let ActionState::Attempt(m) = a.state {
                    let card = crate::notes::Source::Played {
                        card: play.card,
                        copy: *play.copy,
                    };
                    a.pool_if_no_block
                        .push((m, a.blocked_by.len(), play.seat, card));
                }
            }
            Effect::LockIfNoBlock => a.lock_if_no_block.push(play.actor.expect("actor")),
            // Burning Touch [val]: any minion, an ally too (121.66).
            Effect::AttemptingMayCancel => {
                if let ActionState::Attempt(m) = a.state {
                    let seat = self.state.minions[m.index()].owner;
                    self.interrupts
                        .push(crate::draws::Interrupt::CancelAttempt { seat, minion: m });
                }
            }
            Effect::DawnOperation { cancel } => {
                a.dawn_operation = true;
                // "If a vampire is currently attempting to block, they can
                // cancel their block attempt."
                if let (true, ActionState::Attempt(m)) = (cancel, a.state) {
                    if self.state.minions[m.index()].is_vampire() {
                        let seat = self.state.minions[m.index()].owner;
                        self.interrupts
                            .push(crate::draws::Interrupt::CancelAttempt { seat, minion: m });
                    }
                }
            }
            Effect::PutOnActorIfNoBlock | Effect::PutOnActingIfBlocks => {
                let h = crate::combat::Held::from_play(play, play.actor.expect("actor"), 0);
                if effect == Effect::PutOnActorIfNoBlock {
                    a.put_if_no_block.push(h);
                } else {
                    a.put_on_acting_if_blocks.push(h);
                }
            }
            Effect::BurnIfNoBlock(n) => {
                let since = a.blocked_by.len();
                let card = crate::notes::Source::Played {
                    card: play.card,
                    copy: *play.copy,
                };
                a.burn_if_no_block
                    .push((play.actor.expect("actor"), since, n, card));
            }
            // The block undone at once: no after-resolution card of it
            // follows (LSJ 19981028).
            Effect::ContinueAfterResolution => {
                a.continued = true;
                if a.state == ActionState::AfterResolution {
                    a.outcome = None;
                }
            }
            Effect::UnlockForBloodIfSuccessful(n) => {
                a.after_resolution_unlocks
                    .push((play.actor.expect("actor"), n));
            }
            // "Lock that ally": the foe, a blocker kept locked as the action
            // ends; the acting ally, by its foe (Gift of Sleep).
            Effect::LockFoe => {
                let foe = if play.actor == Some(a.acting) {
                    a.acting_foe(&self.state)
                } else {
                    Some(a.acting)
                };
                if let Some(f) = foe {
                    self.state.minions[f.index()].locked = true;
                    if a.state == ActionState::Blocked(f) {
                        a.blocker_was_unlocked = false;
                    }
                }
            }
            Effect::NoGearIntercept => a.no_gear_intercept = true,
            Effect::InterceptReactionToll(n) => a.intercept_reaction_toll += n,
            // Locked by the card: the early end leaves it locked.
            Effect::LockBlocker => match a.joint_blocked {
                // The joint blocker not picked locks itself (LSJ 20090309).
                Some((j, _)) if play.actor == Some(j) => {
                    self.state.minions[j.index()].locked = true;
                    a.joint_blocked = Some((j, false));
                }
                _ => {
                    if let Some(&b) = a.blocked_by.last() {
                        self.state.minions[b.index()].locked = true;
                        a.blocker_was_unlocked = false;
                    }
                }
            },
            // Not an unlock (The Sleeping Mind): the lock for the block
            // undone, a vampire locked before it left so.
            Effect::BlockerNotLockedForBlock => match a.joint_blocked {
                Some((j, was_unlocked)) if play.actor == Some(j) => {
                    if was_unlocked {
                        self.state.minions[j.index()].locked = false;
                    }
                }
                _ => {
                    if let (Some(&b), true) = (a.blocked_by.last(), a.blocker_was_unlocked) {
                        self.state.minions[b.index()].locked = false;
                    }
                }
            },
            // X fixed as the card resolves (as Night Terrors, RTR
            // 20030519); none for stealth below 1.
            Effect::ReduceBleedByActingStealth => {
                let x = a.stealth(&self.state).clamp(0, u8::MAX as i32) as u8;
                a.bleed_reduce = a.bleed_reduce.saturating_add(x);
            }
            Effect::TorporAfterResolution => a.torpor_after = true,
            Effect::NoDisciplineCardsThisAction => a.no_discipline_cards = true,
            Effect::NoEdgeThisAction => a.no_edge = true,
            Effect::PerfectClarity { superior } => {
                a.clarity = Some((play.actor.expect("the acting vampire"), superior));
            }
            Effect::LockPicks => {
                for m in play.picks.iter().flatten() {
                    self.state.minions[m.index()].locked = true;
                }
            }
            Effect::StealthPerPick => {
                a.stealth_mods += play.picks.iter().flatten().count() as u8;
            }
            Effect::UnlockPicksIfSuccessful(n) => {
                a.pick_unlocks = (play.picks.iter().flatten().copied().collect(), n);
            }
            // Gestalt: all or nothing.
            Effect::CircleIntercept { borrow } => {
                let picks: Vec<MinionId> = play.picks.iter().flatten().copied().collect();
                let m = play.actor.expect("reacting vampire");
                if picks.iter().all(|p| {
                    let v = &self.state.minions[p.index()];
                    v.ready() && v.blood > 0
                }) {
                    for p in &picks {
                        self.state.burn_blood(*p, 1);
                    }
                    a.intercept_given.push((m, picks.len() as i8));
                    if borrow {
                        for p in picks.iter().filter(|&&p| p != m) {
                            self.state.lent_disciplines.push((m, *p));
                        }
                    }
                }
            }
            Effect::PicksBurnBlood => {
                for m in play.picks.iter().flatten() {
                    self.state.burn_blood(*m, 1);
                }
            }
            // Read live: a redirect changes the ash heap (`bleed_amount`).
            Effect::BleedPerTargetAshTens => {
                a.ash_tens_bleed += 1;
                a.limited_bleed_used = true;
            }
            Effect::BleedPerEnslavingReady => {
                a.enslaving_bleed.extend(play.actor);
                a.limited_bleed_used = true;
            }
            Effect::BleedPerPick => {
                a.bleed_mods += play.picks.iter().flatten().count() as u8;
                a.limited_bleed_used = true;
            }
            // Slake the Thirst, in combat too (its combat is an action's).
            Effect::TargetGainsActorGain => {
                if let cards::Target::Minion(t) = play.target {
                    self.state.gain_blood(t, play.x);
                }
            }
            // Already attempting, either joins (ANK 20181122-2); else the two
            // begin one attempt, a change of blocker for another of theirs
            // (rules-qa 48.3); each able to attempt now (LSJ 20010714-2, ANK
            // 20180623), its toll paid (rules-qa 42.8).
            Effect::JointAttemptBlock => {
                let m = play.actor.expect("the reacting vampire");
                let Target::Minion(t) = play.target else {
                    unreachable!("a joint attempt without its second vampire")
                };
                let joined = match a.state {
                    ActionState::Attempt(x) if x == m || x == t => Some(if x == m { t } else { m }),
                    _ => None,
                };
                self.action = Some(a);
                let seat = play.seat;
                match joined {
                    Some(other) => {
                        if self.can_attempt_block(seat, other) {
                            self.action.as_mut().expect("action").joint = Some(other);
                            self.pay_block_toll(other, true);
                        }
                    }
                    None => {
                        if self.can_attempt_block(seat, m) && self.can_attempt_block(seat, t) {
                            let a = self.action.as_mut().expect("action");
                            a.attempt(&self.state, m);
                            a.joint = Some(t);
                            self.pay_block_toll(m, true);
                            if self.action.as_ref().is_some_and(|a| a.joint == Some(t)) {
                                self.pay_block_toll(t, true);
                            }
                        }
                    }
                }
                return;
            }
            Effect::AttemptBlockLocked => {
                let m = play.actor.expect("attempting minion");
                if self.state.minions[m.index()].locked && !a.woken.contains(&m) {
                    a.locked_attempt = Some(m);
                }
                if a.begins_attempt(&self.state, play.seat, m) && self.block_toll(&a, m).is_some() {
                    a.attempt(&self.state, m);
                    self.action = Some(a);
                    self.pay_block_toll(m, true);
                    return;
                }
            }
            Effect::CancelBlockCombat => a.block_combat_canceled = true,
            Effect::UserBurnsLifeIfBlockCombat(n) => {
                a.burn_life_if_block_combat
                    .push((play.actor.expect("the user"), n));
            }
            Effect::ActingBurnsXForStealthThisTurn => {
                let m = a.acting;
                if self.state.minions[m.index()].present() {
                    let x = play.x.min(self.state.minions[m.index()].blood);
                    self.state.lose_blood(m, x);
                    self.state.minions[m.index()].timed.push((
                        cards::Lasting::Stealth(x as i8),
                        crate::state::Expiry::EndOfTurn,
                        play.seat,
                    ));
                }
            }
            Effect::ActingLasting(l, until) => {
                let m = a.acting;
                if self.state.minions[m.index()].present() {
                    self.state.minions[m.index()]
                        .timed
                        .push((l, until, play.seat));
                }
            }
            Effect::CorruptActingMayStealAtCapacity => {
                let m = a.acting;
                self.action = Some(a);
                if self.state.minions[m.index()].present() {
                    self.corrupt_may_steal(play.seat, m);
                }
                return;
            }
            Effect::AttemptBlock => {
                let m = play.actor.expect("attempting minion");
                if a.begins_attempt(&self.state, play.seat, m) && self.block_toll(&a, m).is_some() {
                    a.attempt(&self.state, m);
                    self.action = Some(a);
                    self.pay_block_toll(m, true);
                    return;
                }
            }
            Effect::RedirectBleed | Effect::RedirectBleedToActingPrey => {
                self.hinder(play.seat, a.seat);
                let t = match (effect, play.target) {
                    (Effect::RedirectBleed, cards::Target::Seat(t)) => t,
                    (Effect::RedirectBleed, _) => unreachable!("redirect without a seat target"),
                    // "That minion is now bleeding his or her prey" (Two
                    // Wrongs): shielded from the next change of target.
                    _ => {
                        a.redirect_shield = true;
                        self.state.prey(a.seat)
                    }
                };
                // A change of target reopens block attempts for the new
                // target (rulebook A.3 / C.2; rules-qa 1.3): back to A with
                // passes voided.
                a.bleed_target = Some(t);
                a.declined.clear();
                a.state = ActionState::Open;
                a.order = self.action_order(a.seat, Some(t));
                a.fresh_window();
            }
            Effect::BurnActingMinion => burned = Some(a.acting),
            Effect::DamageActing(n) => damaged = Some((a.acting, n)),
            Effect::BurnActingHeld(h) => burn_held = Some((a.acting, h)),
            Effect::ActionStealthMinus(n) => a.stealth_reduce += n,
            Effect::TargetInterceptThisAction(n) => {
                if let Target::Minion(m) = play.target {
                    a.intercept_given.push((m, n));
                }
            }
            Effect::DamageActingAndBlocker(n) => {
                let blocker = a.blocker.or(match a.state {
                    ActionState::Attempt(m) => Some(m),
                    _ => None,
                });
                both = Some((a.acting, blocker, n));
            }
            Effect::DamageActingAndRetainers(n) => with_retainers = Some((a.acting, n)),
            Effect::BurnBledLibraryPerPoolLost => a.library_per_pool_lost += 1,
            Effect::DamageBlocker(n) => {
                if let Some(&b) = a.blocked_by.last() {
                    damaged = Some((b, n));
                }
            }
            Effect::NoBloodHuntThisAction => a.no_blood_hunt = true,
            Effect::ResolvedModifierToHand(d) => {
                let m = play.actor.expect("the acting vampire");
                if let Some((card, copy)) = a.resolved_modifier(m, d) {
                    let s = &mut self.state.seats[play.seat.index()];
                    let at = s.ash.pairs().position(|p| p == (card, copy));
                    if let Some(i) = at {
                        let (card, copy) = s.ash.take(i);
                        s.hand.put(card, copy);
                    }
                }
            }
            Effect::CorruptMinionOfTargetIfSuccessful => a.corrupt_if_successful += 1,
            Effect::ActionFails => {
                self.hinder(play.seat, a.seat);
                a.failed = true;
            }
            // Its user's out-of-turn master card (rules-qa 3.3).
            Effect::SpendOutOfTurnMaster => {
                self.state.seats[play.seat.index()].out_of_turn =
                    Some(crate::state::OutOfTurn { trifle: false });
            }
            // Not a block: what depends on one does not apply (LSJ 20070219).
            Effect::ActingBurnsOrFails { n, or_life } => {
                let v = &self.state.minions[a.acting.index()];
                if v.is_ally() && !or_life || v.blood < n {
                    self.hinder(play.seat, a.seat);
                    a.failed = true;
                } else {
                    self.interrupts.push(crate::draws::Interrupt::BurnOrFail {
                        seat: a.seat,
                        minion: a.acting,
                        n,
                        card: None,
                        by: play.seat,
                        to_card: false,
                    });
                }
            }
            Effect::SplitBloodGain => {
                self.state.gain_split = play.actor.map(|r| (a.acting, r));
            }
            Effect::ActingSkipsNextUnlock => {
                self.state.minions[a.acting.index()].skip_unlock = true
            }
            Effect::ActionLayer(modifier) => {
                self.state.layers.push(cards::Layer {
                    scope: Scope::Action,
                    modifier,
                    source: crate::state::CardId(u32::MAX),
                });
            }
            Effect::DeferReactionReplacement => a.defer_reaction_replacement = true,
            Effect::EndActionIfBlocked => a.end_on_block = true,
            Effect::MayCancelCombatIfBlocked {
                blood,
                unlock,
                untitled_blocker,
            } => a.cancel_combat_if_blocked = Some((blood, unlock, untitled_blocker)),
            Effect::CannotBlockThisAction { allies, vampires } => {
                a.class_bars.push((allies, vampires))
            }
            Effect::ActingRangeEachRound(r) => a.acting_range = Some(r),
            Effect::BlockFails => self.fail_block(&mut a),
            // Clan Loyalty: the blocker's clan as played (before
            // `fail_block` clears it).
            Effect::BarBlockersClanThisTurn => {
                if let Some(c) = a.blocker.and_then(|b| self.state.minions[b.index()].clan()) {
                    self.state.clan_block_bans.0.push((a.acting, c));
                }
            }
            Effect::BarSameActionForOwnVampires => a.nra_seatwide = true,
            Effect::ActorTakesBlockedCombat => {
                a.slave = play.actor;
                a.combat_at_once = true;
            }
            // Shilmulo Deception: the original stays locked (LSJ 20071210),
            // the new blocker locks (LSJ 20050304).
            Effect::ActorBecomesBlocker => {
                if let (ActionState::Blocked(b), Some(m)) = (a.state, play.actor) {
                    a.blocker_was_unlocked = !self.state.minions[m.index()].locked;
                    self.state.minions[m.index()].locked = true;
                    a.state = ActionState::Blocked(m);
                    a.blocker = Some(m);
                    if let Some(last) = a.blocked_by.iter_mut().rev().find(|x| **x == b) {
                        *last = m;
                    }
                }
            }
            Effect::CorruptBlockerMayStealAtCapacity => {
                let b = a.blocker;
                self.action = Some(a);
                if let Some(b) = b.filter(|b| self.state.minions[b.index()].present()) {
                    self.corrupt_may_steal(play.seat, b);
                }
                return;
            }
            Effect::BlockedActionSucceedsForBlocker => a.entrant_to = play.actor,
            Effect::LockFailedBlockerIfSuccessful => {
                if let ActionState::Blocked(b) = a.state {
                    a.lock_if_successful.push(b);
                }
            }
            Effect::AllMinionsThisAction {
                bleed,
                strength,
                no_weapons,
            } => {
                a.all_bleed += bleed;
                a.all_strength += strength;
                a.no_weapons |= no_weapons;
            }
            Effect::ActingVotesThisAction(n) => a.acting_votes += n,
            Effect::YoungerBlockerTollOrFails(n) => a.younger_blocker_toll += n,
            // Each Methuselah's own counters; at `steal_at` of the player's,
            // burned and the minion taken for good, requirements ignored
            // (TOM 19960226-1).
            Effect::SeatCounterOnLastOpponent { steal_at } => {
                let opposing = a.last_combat.and_then(|pair| {
                    let me = play.actor?;
                    pair.contains(&me)
                        .then(|| if pair[0] == me { pair[1] } else { pair[0] })
                });
                if let Some(o) = opposing.filter(|&o| self.state.minions[o.index()].present()) {
                    let counters = &mut self.state.minions[o.index()].transfusion.0;
                    let n = match counters.iter_mut().find(|(s, _)| *s == play.seat) {
                        Some((_, n)) => {
                            *n += 1;
                            *n
                        }
                        None => {
                            counters.push((play.seat, 1));
                            1
                        }
                    };
                    if n >= steal_at {
                        counters.retain(|&(s, _)| s != play.seat);
                        stolen = Some((o, play.seat));
                    }
                }
            }
            other => unreachable!("not an action effect: {other:?}"),
        }
        // A minion made unable to block fails its attempt (Psalm of the
        // Damned [MAL]; LSJ 20090810).
        if let ActionState::Attempt(m) = a.state {
            let barred = |x: MinionId| self.blocker_barred(&a, x) || a.barred_blockers.contains(&x);
            if barred(m) || a.joint.is_some_and(barred) {
                a.attempt_failed(&self.state, true);
            }
        }
        self.action = Some(a);
        if let Some((m, to)) = stolen {
            self.take_control(m, to, crate::control::ControlTerm::ForGood);
        }
        if let Some(m) = burned {
            // Its riders (Tension in the Ranks) may oust the acting
            // Methuselah: the play's resolution passes the turn.
            self.burn_minion(m);
        }
        // Car Bomb: the vehicle burned before the damage.
        if let Some((m, h)) = burn_held {
            let held: Vec<_> = (0..self.state.cards.len())
                .map(|i| crate::state::CardId(i as u32))
                .filter(|&c| {
                    let x = &self.state.cards[c.index()];
                    x.in_play && x.host == Some(m) && crate::state::holding_matches(x.card, h)
                })
                .collect();
            for c in held {
                self.burn_card_in_play(c);
            }
        }
        if let Some((m, n)) = damaged.filter(|&(m, _)| self.state.minions[m.index()].present()) {
            self.damage_out_of_combat(m, n, false);
        }
        // Make an Example: both at once, the action's end following.
        if let Some((acting, blocker, n)) = both {
            for m in std::iter::once(acting).chain(blocker) {
                if self.state.minions[m.index()].present() {
                    self.damage_out_of_combat(m, n, false);
                }
            }
        }
        if let Some((m, n)) =
            with_retainers.filter(|&(m, _)| self.state.minions[m.index()].present())
        {
            self.damage_with_retainers(m, n);
        }
    }

    /// Riders printed on the vampire an action targets, and those of the
    /// cards on the acting minion, fired as the as-announced window closes
    /// (Evan Klein's coin flip, Alternate Personality's). Returns true when
    /// the action ended.
    fn announced_at_target_riders(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let acting = a.acting;
        let on_acting: Vec<Effect> = self
            .fired_riders(
                Hook::HostActionAnnounced,
                &crate::plays::HookAt::on(&|c| c.bearer() == Some(acting)),
            )
            .into_iter()
            .flat_map(|(_, r)| r.effects.iter().copied())
            .collect();
        let target = a
            .directed_minion()
            .filter(|t| self.state.minions[t.index()].present());
        let mut effects = Vec::new();
        if let Some(target) = target {
            // Highway Haven: RV on an anarch: a vampire attempting an action
            // at it does not unlock as normal next, successful or not.
            if self.state.sect_of(target) == Some(crate::crypt::Sect::Anarch)
                && self.state.minions[acting.index()].is_vampire()
                && self
                    .state
                    .bears(target, cards::Modifier::ActingAtAnarchBearerSkipsUnlock)
            {
                self.state.minions[acting.index()].skip_unlock = true;
            }
            effects.extend(
                self.printed_riders(target, Hook::ActionAnnouncedAtTarget, None)
                    .into_iter()
                    .flat_map(|r| r.effects.iter().copied()),
            );
        }
        effects.extend(on_acting);
        for e in effects {
            match e {
                // Tails: the action fails at once — no block, no cost — the
                // acting minion locked and the action counted for NRA
                // (rules-qa 16.6); Alternate Personality's toll to its
                // controller, an oust possible.
                Effect::CoinFlipActionFails { toll_pool } if self.rng.below(2) == 0 => {
                    if toll_pool > 0 {
                        let s = self.state.minions[acting.index()].owner;
                        self.state.seats[s.index()].lose_pool(toll_pool as i32);
                    }
                    if self.state.minions[acting.index()].present() {
                        self.state.minions[acting.index()].locked = true;
                    }
                    self.resolved_as(Outcome::Failed);
                    return true;
                }
                Effect::CoinFlipActionFails { .. } => {}
                other => unreachable!("not an announce rider effect: {other:?}"),
            }
        }
        false
    }

    /// The action ended having reached resolution (failed, or Yawp Court's
    /// fizzle): its outcome, its NRA mark, its after-resolution window.
    fn resolved_as(&mut self, outcome: Outcome) {
        let a = self.action.as_mut().expect("action context");
        a.outcome = Some(outcome);
        let (acting, kind) = (a.acting, a.kind);
        self.mark_resolved(acting, kind);
        self.after_resolution();
    }

    /// The action reached resolution: the rulebook's once-a-turn bleed and
    /// political action (NRA, rules-qa 1.4).
    fn mark_resolved(&mut self, acting: MinionId, kind: ActionKind) {
        let m = &mut self.state.minions[acting.index()];
        match kind {
            ActionKind::Bleed => m.mark_bled(),
            ActionKind::Political => m.political_this_turn = true,
            _ => {}
        }
    }

    /// Forced Awakening: those that did not block since it was played burn
    /// their blood as the action resolves, another's block included (LSJ
    /// 19990421; rules-qa 30.2; ANK 20230319).
    fn awakening_burns(&mut self, blocker: Option<MinionId>) {
        let a = self.action.as_mut().expect("action context");
        let entries = std::mem::take(&mut a.burn_if_no_block);
        let burns: Vec<_> = entries
            .iter()
            .filter(|&&(m, since, ..)| !a.blocked_by[since..].contains(&m) && blocker != Some(m))
            .map(|&(m, _, n, card)| (m, n, card))
            .collect();
        for (m, n, card) in burns {
            if self.state.minions[m.index()].present() {
                self.caused(Cause::Effect(card), |e| e.state.burn_blood(m, n));
            }
        }
    }

    /// Block resolution: the blocker locks; combat, except a blocked
    /// leave-torpor (no combat; the blocker may diablerise).
    /// A joint block succeeded (Coterie Tactics): `other` locks as it
    /// blocked, and `chosen` is the blocking vampire. Each keeps its own
    /// no-lock effects (Guardian Vigil [for], Read the Winds).
    pub(crate) fn joint_blocked(&mut self, chosen: MinionId, other: MinionId) {
        let a = self.action.as_mut().expect("action context");
        a.joint = None;
        let unlocked = std::mem::take(&mut a.joint_unlocked);
        let was_unlocked = unlocked.contains(&other);
        a.joint_blocked = Some((other, was_unlocked));
        if was_unlocked && a.no_lock_blockers.contains(&other) {
            self.state.minions[other.index()].locked = false;
        }
        // The blocker's lock as any block's (`blocked`), from where it was.
        if unlocked.contains(&chosen) {
            self.state.minions[chosen.index()].locked = false;
        }
        self.blocked(chosen);
    }

    pub(crate) fn blocked(&mut self, blocker: MinionId) {
        // Dream World [PRE]: "until a bleed action is blocked".
        if self
            .action
            .as_ref()
            .is_some_and(|a| a.kind == ActionKind::Bleed)
        {
            self.state.seat_bleed_this_turn.0.clear();
        }
        let owner = self.state.minions[blocker.index()].owner;
        self.profiles[owner.index()].add(crate::profile::Count::BlocksLanded, 1);
        // Unleash Hell's Fury: its damage and burn before any other effect,
        // even if the action is ended (ANK 20210627, LSJ 20100301); then
        // before block resolution, modifiers may still be played (Change of
        // Target; ANK 20220116; rules-qa 60.21 superseded), no combat.
        if let crate::state::MinionKind::Fury { id, .. } = self.state.minions[blocker.index()].kind
        {
            let (acting, kind) = {
                let a = self.action.as_mut().expect("action context");
                a.blocker = Some(blocker);
                (a.acting, a.kind)
            };
            self.mark_resolved(acting, kind);
            self.state.minions[blocker.index()].in_play = false;
            self.burn_card_in_play(id);
            self.damage_out_of_combat(acting, 1, true);
            if let Some(a) = self.action.as_mut() {
                a.state = ActionState::Blocked(blocker);
                a.fresh_window();
                self.flow = Flow::Action;
            }
            return;
        }
        if self.younger_blocker_toll_fails(blocker) {
            return;
        }
        self.awakening_burns(Some(blocker));
        let was_unlocked = !self.state.minions[blocker.index()].locked;
        let (acting, kind, no_lock) = {
            let a = self.action.as_mut().expect("action context");
            a.blocker = Some(blocker);
            a.blocker_was_unlocked = was_unlocked;
            (a.acting, a.kind, a.no_lock_blockers.contains(&blocker))
        };
        // Reverend Adams: "older vampires do not lock for successfully
        // blocking" him, read as the block succeeds.
        let no_lock = no_lock
            || self.state.printed_mod(
                acting,
                Stat::BlockerDoesNotLock,
                crate::state::PrintedCtx {
                    opponent: Some(blocker),
                    ..crate::state::PrintedCtx::default()
                },
            ) > 0
            // Durga Syn: the acting minion's kind and capacity, read now.
            || self.state.printed_mod(
                blocker,
                Stat::NoLockForBlocking,
                crate::state::PrintedCtx {
                    opponent: Some(acting),
                    ..crate::state::PrintedCtx::default()
                },
            ) > 0
            // Atonement: a vampire not older, read now (rules-digest D30).
            || self.state.bears(blocker, cards::Modifier::HostNoLockBlockingNotOlder)
                && self.state.minions[acting.index()].is_vampire()
                && !self.state.younger_than(blocker, acting);
        // "This vampire does not lock for the block" (Read the Winds).
        // Lucas Halton, once each turn, may burn a blood instead, chosen
        // before anything else of the block resolves.
        if !no_lock {
            let st = &self.state;
            let n = st.printed_mod(
                blocker,
                Stat::MayBurnInsteadOfBlockLock,
                crate::state::PrintedCtx::default(),
            );
            let lucas = was_unlocked
                && n > 0
                && i32::from(st.minions[blocker.index()].blood) >= n
                && !st
                    .turn_uses
                    .contains(&crate::state::once_block_burn_key(blocker));
            // Lucubratio: its printed filter met by a card in hand.
            let lucubratio = was_unlocked
                && st.printed_mod(
                    blocker,
                    Stat::MayDiscardInsteadOfBlockLock,
                    crate::state::PrintedCtx::default(),
                ) > 0
                && !st
                    .turn_uses
                    .contains(&crate::state::once_block_discard_key(blocker));
            if lucas {
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayBurnForBlock {
                        seat: st.minions[blocker.index()].owner,
                        minion: blocker,
                        n: n as u8,
                    },
                );
            } else if lucubratio {
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayDiscardForBlock {
                        seat: st.minions[blocker.index()].owner,
                        minion: blocker,
                    },
                );
            } else if let Some(card) = self.lock_instead_card(acting, blocker) {
                // Elysium: Sforzesco Castle: the card may lock instead.
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayLockCardForBlock {
                        seat: self.state.minions[blocker.index()].owner,
                        card,
                        minion: blocker,
                    },
                );
            } else {
                self.state.minions[blocker.index()].locked = true;
            }
        }
        // NRA triggers on resolution, blocked included (rules-qa 1.4).
        self.mark_resolved(acting, kind);
        // Powerbase: Zürich's Edge, then the "if blocked" riders of the
        // acting minion's cards (Unlicensed Taxicab), before any other card
        // or effect (ANK 20220116).
        let a = self.action.as_ref().expect("action context");
        if self.granted_effects(a).contains(&Effect::BurnEdgeIfBlocked) {
            let seat = self.state.minions[acting.index()].owner;
            self.lose_edge(seat);
        }
        self.host_blocked_riders(acting, blocker);
        // Truth of Blood: the action card's own, before any other effect.
        let held = self.action.as_ref().map_or(0, |a| {
            a.card_effects()
                .iter()
                .map(|e| match *e {
                    Effect::BlockerControllerDiscardsAtRandomHeld(n) => n,
                    _ => 0,
                })
                .sum::<u8>()
        });
        if held > 0 {
            let theirs = self.state.minions[blocker.index()].owner;
            let k = (held as usize).min(self.state.seats[theirs.index()].hand.len());
            self.discard_at_random(theirs, k);
            self.state.seats[theirs.index()].held[crate::state::Release::EndOfAction] += k as u8;
        }
        // Loose Cannon: before block resolution, at the blocker's
        // controller.
        let (seat, theirs) = (
            self.state.minions[acting.index()].owner,
            self.state.minions[blocker.index()].owner,
        );
        let pre: Vec<cards::BlockRider> = self
            .action
            .as_ref()
            .map(|a| {
                a.block_riders
                    .iter()
                    .filter(|&&(m, ..)| m == acting)
                    .map(|&(_, r, _)| r)
                    .collect()
            })
            .unwrap_or_default();
        for r in pre {
            let purpose = match r {
                cards::BlockRider::LockYoungerOfBlockersSeat => {
                    crate::draws::MinionPurpose::LockYoungerThan(acting)
                }
                cards::BlockRider::BloodFromBlockersSeat(n) => {
                    crate::draws::MinionPurpose::BloodTo {
                        to: acting,
                        n,
                        not: blocker,
                    }
                }
                cards::BlockRider::ActingToTorpor => {
                    if self.state.minions[acting.index()].ready() {
                        self.minions_to_torpor(&[acting]);
                    }
                    continue;
                }
                // Burning Touch [val]: what it has; an ally's last life
                // burns it, blocked with no combat (rules-qa 53.1).
                cards::BlockRider::BlockerBurnsBloodOrLife(n) => {
                    if self.state.minions[blocker.index()].present() {
                        // Its card: the modifier carrying the rider.
                        let a = self.action.as_ref().expect("its action");
                        let rides = |&&(_, card, _, mode): &&(MinionId, u16, _, u8)| {
                            cards::lookup(card).is_some_and(|d| {
                                d.modes[mode as usize]
                                    .effects
                                    .contains(&Effect::IfBlocks(r))
                            })
                        };
                        let &(_, card, copy, _) = a
                            .resolved_modifiers
                            .iter()
                            .find(rides)
                            .expect("its modifier");
                        let by = crate::notes::Source::Played { card, copy };
                        self.caused(Cause::Effect(by), |e| e.state.burn_blood(blocker, n));
                        let v = &self.state.minions[blocker.index()];
                        if v.is_ally() && v.blood == 0 {
                            self.lifeless(blocker);
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            self.interrupts.push(crate::draws::Interrupt::MinionOf {
                seat,
                of: theirs,
                purpose,
            });
        }
        // Its controller ousted by such a rider (Terrifying Visage): the
        // blocker left play, the action is blocked with no combat (rules-qa
        // 53.1).
        if self.action.is_none() {
            return;
        }
        if !self.state.minions[blocker.index()].present() {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        self.failed_block_feeds();
        self.host_blocks_riders(acting, blocker);
        // The blocker burned by its own rider (Member of the Entourage):
        // blocked with no combat (rules-qa 53.1).
        if self.action.is_some() && !self.state.minions[blocker.index()].present() {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        // Mirror Walk [THA]: the action ends before block resolution — no
        // combat, no diablerie opportunity on a blocked leave-torpor (PIB
        // 20121216), nothing more played on it (RTR 20180719).
        if self.action.as_ref().is_some_and(|a| a.end_on_block) {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        // Before block resolution: the acting Methuselah's "if blocked"
        // effects (elided when there are none).
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::Blocked(blocker);
        a.blocked_by.push(blocker);
        // A new block's combat, a canceled one's continued past (Crypt's Sons).
        a.block_combat_canceled = a.no_combat_if_blocked;
        a.fresh_window();
        self.flow = Flow::Action;
        // "If this vampire blocks, put this card on the acting minion; you
        // still control this card" (Melange [AUS]).
        let a = self.action.as_mut().expect("action context");
        let placed: Vec<crate::combat::Held> = a
            .put_on_acting_if_blocks
            .iter()
            .copied()
            .filter(|h| h.minion == blocker)
            .collect();
        a.put_on_acting_if_blocks.retain(|h| h.minion != blocker);
        // Gone from the ash heap by the block, no effect (ANK 20220805).
        for h in placed {
            if self.state.seats[h.seat.index()].ash.contains(&h.card) {
                self.place_held(h, acting);
            }
        }
        // Swarm: on the acting minion at once, before combat, no cost paid
        // (LSJ 20090601); one there already, a legal no-op.
        let a = self.action.as_ref().expect("action context");
        if let Some(play) = a.card.filter(|p| {
            cards::lookup(p.card).is_some_and(|d| {
                d.modes[p.mode as usize]
                    .effects
                    .contains(&Effect::OnActingIfBlocked)
            })
        }) {
            let name = LIBRARY[play.card as usize].name;
            if !a.card_entered_play
                && self.state.minions[acting.index()].present()
                && !self.state.holds_a(acting, cards::Holding::Named(name))
            {
                let seat = a.seat;
                self.put_retainer(seat, acting, play, true);
                self.action.as_mut().expect("action").card_entered_play = true;
            }
        }
    }

    /// The successful block fails (Phantom Speaker [mel]): not a successful
    /// block, the blocker back to its lock state before it and barred from
    /// attempting again; the action continues, declines standing (rules-qa
    /// 121.85, advanced rules §3.3; ANK 20190116).
    fn fail_block(&mut self, a: &mut ActionCtx) {
        let ActionState::Blocked(b) = a.state else {
            return;
        };
        if a.blocker_was_unlocked {
            self.state.minions[b.index()].locked = false;
        }
        if a.blocked_by.last() == Some(&b) {
            a.blocked_by.pop();
        }
        a.blocker = None;
        a.record_failed(&self.state, b, true);
        a.continued = true;
    }

    /// Those Who Endure Judge: a younger vampire whose block would succeed
    /// burns its toll before anything of the block, or its attempt fails,
    /// the action going on as unblocked (declines standing). Whether it did.
    fn younger_blocker_toll_fails(&mut self, blocker: MinionId) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        let n = a.younger_blocker_toll;
        let acting_seat = self.state.minions[a.acting.index()].owner;
        let st = &self.state;
        if n == 0
            || !st.minions[blocker.index()].is_vampire()
            || !st.younger_by(blocker, a.acting, acting_seat)
        {
            return false;
        }
        if st.minions[blocker.index()].blood >= n {
            self.state.burn_blood(blocker, n);
            return false;
        }
        let a = self.action.as_mut().expect("action context");
        a.attempt_failed(&self.state, false);
        self.flow = Flow::Action;
        true
    }

    /// The ally of `replaced`'s controller that may lock to take its combat
    /// with the acting minion (Ohoyo Hopoksia): its own card.
    pub(crate) fn combat_stand_in(&self, replaced: MinionId) -> Option<crate::state::CardId> {
        let st = &self.state;
        let seat = st.minions[replaced.index()].owner;
        st.in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::TakesCombatOfOwnMinion)
            .map(|l| l.source)
            .find(|&c| {
                st.cards[c.index()].body.is_some_and(|o| {
                    let v = &st.minions[o.index()];
                    o != replaced && v.owner == seat && v.ready() && !v.locked
                })
            })
    }

    /// An unlocked card of the blocker's controller that may lock instead
    /// of it, blocking a Camarilla vampire (Elysium: Sforzesco Castle).
    fn lock_instead_card(
        &self,
        acting: MinionId,
        blocker: MinionId,
    ) -> Option<crate::state::CardId> {
        let st = &self.state;
        if !st.minions[acting.index()].is_vampire()
            || st.sect_of(acting) != Some(crate::crypt::Sect::Camarilla)
            || !st.minions[blocker.index()].is_vampire()
        {
            return None;
        }
        let owner = st.minions[blocker.index()].owner;
        st.controlled_layers(owner)
            .find(|l| {
                l.modifier == cards::Modifier::LocksInsteadOfBlockerOfCamarilla
                    && !st.cards[l.source.index()].locked
            })
            .map(|l| l.source)
    }

    /// Riders fired as the acting minion's action is blocked (the cards on
    /// it, and those watching for a block: Curmudgeon, Millicent Smith, Dr.
    /// Marisa Fletcher), their conditions read on the blocker.
    fn host_blocked_riders(&mut self, acting: MinionId, blocker: MinionId) {
        let seat = self.state.minions[acting.index()].owner;
        let mut burns = Vec::new();
        let mut bleeds: Vec<(u8, CardId)> = Vec::new();
        // "The blocking minion's controller burns n pool" (Terrifying
        // Visage, Aelswith).
        let mut toll = 0;
        let mut toll_by = crate::notes::Source::Minion(acting);
        // Its version read on the card (Phantasmagoria [PRE]).
        let on = |c: &CardInPlay| c.host == Some(acting);
        let at = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::on(&on)
        };
        for (id, r) in self.fired_riders(Hook::HostBlocked, &at) {
            for e in r.effects {
                match *e {
                    Effect::BurnSelf => burns.push(id),
                    Effect::FramesBlocker => {
                        let framed = self.state.cards[id.index()].chosen.first().copied();
                        if let Some(a) = self.action.as_mut() {
                            a.framed = framed;
                        }
                        burns.push(id);
                    }
                    // "They burn 1 blood or life before block
                    // resolution" (Phantasmagoria [PRE]).
                    Effect::HostBurnBlood(n) => bleeds.push((n, id)),
                    // Paragon (a younger vampire), Hierophant: blocking its
                    // host, before combat.
                    Effect::BlockerBurnsBlood { n, younger_only } => {
                        let v = &self.state.minions[blocker.index()];
                        if v.is_vampire()
                            && (!younger_only || self.state.younger_than(blocker, acting))
                        {
                            let card = Cause::Effect(crate::notes::Source::Card(id));
                            self.caused(card, |e| e.state.burn_blood(blocker, n));
                        }
                    }
                    Effect::BurnSelfIfControllerBlocks => {
                        if self.state.minions[blocker.index()].owner
                            == self.state.card_controller(id)
                        {
                            burns.push(id);
                        }
                    }
                    Effect::BlockerControllerBurnsPool(n) => {
                        toll += n;
                        toll_by = crate::notes::Source::Card(id);
                        if let Some(a) = self.action.as_mut() {
                            a.host_card_applied = true;
                        }
                    }
                    // Condemnation: Doomed [DAI]: before block resolution.
                    Effect::HostControllerBurnsPool(n) => {
                        let mut loss = vec![0i32; self.state.seats.len()];
                        loss[seat.index()] = n as i32;
                        self.burn_pool_batch(&loss);
                    }
                    other => unreachable!("not a host-blocked rider effect: {other:?}"),
                }
            }
        }
        // Curmudgeon: the minion its player chose this turn blocked.
        for (id, _) in self.fired_riders(Hook::ChosenMinionBlocked, &HookAt::ANY) {
            let c = &self.state.cards[id.index()];
            let seat = self.state.card_controller(id);
            if !c.locked && c.chosen.first() == Some(&acting) {
                self.interrupts
                    .push(crate::draws::Interrupt::MayLockForBlood { seat, card: id });
            }
        }
        // Millicent Smith: a vampire of her controller's blocked — she and
        // it burn, without combat.
        let mut burn_acting = false;
        if self.state.minions[acting.index()].is_vampire() {
            for (id, r) in self.fired_riders(Hook::OwnVampireBlocked, &HookAt::of(seat)) {
                for e in r.effects {
                    match *e {
                        Effect::BurnSelf => burns.push(id),
                        Effect::BurnActingMinion => burn_acting = true,
                        other => unreachable!("not an own-blocked rider effect: {other:?}"),
                    }
                }
            }
        }
        // Dr. Marisa Fletcher, CDC: any Methuselah's small vampire blocked
        // hunting, its counters burned with it.
        let any = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::ANY
        };
        for (id, r) in self.fired_riders(Hook::VampireBlocked, &any) {
            for e in r.effects {
                match *e {
                    Effect::ClearCounters => self.state.cards[id.index()].counters = 0,
                    Effect::BurnActingMinion => burn_acting = true,
                    other => unreachable!("not a vampire-blocked rider effect: {other:?}"),
                }
            }
        }
        if let Some(a) = self.action.as_mut() {
            let st = &self.state;
            burns.extend(
                std::mem::take(&mut a.burn_if_blocked)
                    .into_iter()
                    .filter(|c| st.cards[c.index()].present()),
            );
        }
        for id in burns {
            self.burn_card_in_play(id);
        }
        if burn_acting && self.state.minions[acting.index()].in_play {
            self.burn_minion(acting);
        }
        for (n, id) in bleeds {
            let card = Cause::Effect(crate::notes::Source::Card(id));
            if self.caused(card, |e| e.state.burn_blood_or_life(acting, n)) {
                self.lifeless(acting);
            }
        }
        // Printed on the acting vampire (Marialena).
        for r in self.printed_riders(acting, Hook::HostBlocked, None) {
            // Spleen: capacity, an ally never older.
            if r.requires.contains(&Requirement::BlockedByOlder)
                && !self.state.younger_than(acting, blocker)
            {
                continue;
            }
            // Gengis: the blocker's title as it blocks.
            let untitled = r.requires.iter().any(|q| match *q {
                Requirement::BlockerTitleIn(classes) => {
                    let t = self.state.title_of(blocker);
                    !classes.iter().any(|c| c.matches(t))
                }
                _ => false,
            });
            if untitled {
                continue;
            }
            // Portia: her hunt; Tears: his bleed, his political action.
            if r.requires.contains(&Requirement::IsHunt)
                && !self.action.as_ref().is_some_and(|a| a.is_hunt())
            {
                continue;
            }
            if r.requires.contains(&Requirement::IsBleed)
                && !self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.kind == ActionKind::Bleed)
            {
                continue;
            }
            if r.requires.contains(&Requirement::IsPolitical)
                && !self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.kind == ActionKind::Political)
            {
                continue;
            }
            for e in r.effects {
                match *e {
                    Effect::SkipNextUnlock => self.state.minions[acting.index()].skip_unlock = true,
                    // Dónal O'Connor (G2): a vampire blocking him (TOM
                    // 19951215-1, RTR 19960530).
                    Effect::BlockerBurnsBlood { n, .. } => {
                        if self.state.minions[blocker.index()].is_vampire() {
                            let own = Cause::Effect(crate::notes::Source::Minion(acting));
                            self.caused(own, |e| e.state.burn_blood(blocker, n));
                        }
                    }
                    Effect::EnvironmentalDamageBeforeRange(n) => {
                        if let Some(a) = self.action.as_mut() {
                            a.blocked_env_before_range += n;
                        }
                    }
                    Effect::HostBurnBlood(n) => {
                        let own = Cause::Effect(crate::notes::Source::Minion(acting));
                        if self.caused(own, |e| e.state.burn_blood_or_life(acting, n)) {
                            self.lifeless(acting);
                        }
                    }
                    Effect::BlockerControllerBurnsPool(n) => {
                        toll += n;
                        toll_by = crate::notes::Source::Minion(acting);
                    }
                    // Schuyler: his controller's prey, whoever blocks.
                    Effect::PreyAshToLibraryTop => {
                        let prey = self.state.prey(self.state.minions[acting.index()].owner);
                        self.interrupts
                            .push(crate::draws::Interrupt::AshToLibraryTop {
                                seat: prey,
                                left: 1,
                                filter: cards::CardFilter::Any,
                                bottom: false,
                                up_to: true,
                                discarded: false,
                            });
                    }
                    other => unreachable!("not a host-blocked rider effect: {other:?}"),
                }
            }
        }
        self.caused(Cause::Effect(toll_by), |e| {
            e.blocker_controller_burns(blocker, toll)
        });
    }

    /// The pool burned by the blocker's controller as the action is blocked
    /// (`host_blocked_riders`), the last ousting them: their minion leaves
    /// play with them and no combat follows (rules-qa 53.1).
    fn blocker_controller_burns(&mut self, blocker: MinionId, n: u8) {
        if n == 0 {
            return;
        }
        let mut loss = vec![0; self.state.seats.len()];
        loss[self.state.minions[blocker.index()].owner.index()] = n as i32;
        self.burn_pool_batch(&loss);
    }

    /// A bleed action card's "if the bleed is successful" effects (Break
    /// the Bonds, The Platinum Protocol), in printed order.
    fn bleed_successful_effects(&mut self, play: &PlayCtx, prey: SeatId, amount: u8) {
        let Some(def) = cards::lookup(play.card) else {
            return;
        };
        for e in def.modes[play.mode as usize].effects {
            let Effect::IfBleedSuccessful(then) = e else {
                continue;
            };
            for &e in *then {
                // Resilient Mind: none on its vampire (Feast of the Soul's
                // Secrets [DOM]).
                if self.state.spares(*play.copy, play.target, e) {
                    continue;
                }
                // "Your prey", even if the bleed was redirected.
                if e == Effect::BurnPreyAllyUpToBleed {
                    self.interrupts.push(crate::draws::Interrupt::MinionOf {
                        seat: play.seat,
                        of: self.state.prey(play.seat),
                        purpose: crate::draws::MinionPurpose::BurnAllyUpTo(amount),
                    });
                    continue;
                }
                let purpose = match e {
                    Effect::LockMinionOfTarget => crate::draws::MinionPurpose::Lock,
                    Effect::CorruptMinionOfTarget => crate::draws::MinionPurpose::Corrupt,
                    // The vampire named at declaration, if still a younger
                    // one of the player's (Feast of the Soul's Secrets
                    // [DOM]; ANK 20240628-2).
                    Effect::BloodToTarget(_)
                        if !matches!(play.target, Target::Minion(t)
                            if self.state.minions[t.index()].present()
                                && self.state.minions[t.index()].owner == play.seat) =>
                    {
                        continue;
                    }
                    // The vampire named at declaration, if still there.
                    Effect::BloodToUncontrolledTarget(_)
                        if !self.uncontrolled_target_left(play) =>
                    {
                        continue;
                    }
                    e if e.family() == Family::Shared => {
                        self.apply_shared_effect(e, play, By::Play(None));
                        continue;
                    }
                    Effect::TargetMethuselahDiscards(n) => {
                        self.interrupts
                            .push(crate::draws::Interrupt::DiscardChosen {
                                seat: prey,
                                left: n,
                                done: 0,
                                of: None,
                                optional: false,
                                hold: false,
                            });
                        continue;
                    }
                    other => unreachable!("not a successful-bleed effect: {other:?}"),
                };
                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                    seat: play.seat,
                    of: prey,
                    purpose,
                });
            }
        }
    }

    /// Whether the uncontrolled vampire `ctx` targets is still in its slot
    /// (none named: not).
    fn uncontrolled_target_left(&self, ctx: &PlayCtx) -> bool {
        matches!(ctx.target, Target::Uncontrolled(i)
            if (i as usize) < self.state.seats[ctx.seat.index()].uncontrolled.len())
    }

    /// Riders of the cards on the acting minion remembering the prey it is
    /// about to bleed (Spying Mission [OBF]), all at once, last (ANK
    /// 20200609, LSJ 19980105): the bleed they add.
    fn about_to_bleed_riders(&mut self, acting: MinionId, prey: SeatId) -> u8 {
        let mut burns = Vec::new();
        let mut bleed = 0;
        let on = |c: &CardInPlay| {
            c.host == Some(acting) && c.against == crate::ids::SeatSet::single(prey)
        };
        for (id, r) in self.fired_riders(Hook::HostAboutToBleedRemembered, &HookAt::on(&on)) {
            for e in r.effects {
                match *e {
                    Effect::BurnSelf => burns.push(id),
                    Effect::BleedMod { n, .. } => bleed += n,
                    other => unreachable!("not an about-to-bleed rider effect: {other:?}"),
                }
            }
        }
        for id in burns {
            self.burn_card_in_play(id);
        }
        bleed
    }

    /// `seat` gains the Edge, from whoever has it ("If your prey gets the
    /// Edge anew": Form of Corruption, Curse of Nitocris; LSJ 19971006).
    pub(crate) fn gain_edge(&mut self, seat: SeatId) {
        let anew = !self.state.seats[seat.index()].has_edge;
        if anew {
            self.lose_edge_all();
        }
        self.state.seats[seat.index()].has_edge = true;
        if !anew {
            return;
        }
        for (id, r) in self.fired_riders(Hook::GainsEdgeAnew, &HookAt::of(seat)) {
            for e in r.effects {
                match *e {
                    Effect::MayAddCounter => {
                        let controller = self.state.card_controller(id);
                        self.interrupts
                            .push(crate::draws::Interrupt::MayAddCounter {
                                seat: controller,
                                card: id,
                            });
                    }
                    Effect::ControllerGivesCard => {
                        let controller = self.state.card_controller(id);
                        self.interrupts.push(crate::draws::Interrupt::GiveCardTo {
                            seat: controller,
                            card: id,
                        });
                    }
                    other => unreachable!("not an Edge rider effect: {other:?}"),
                }
            }
        }
    }

    /// `seat` loses the Edge, if it has it. Every loss goes through here:
    /// taken, burned, ousted (Sennadurek's `Hook::MethuselahLosesEdge`, read
    /// on every vampire in play against the active Methuselah).
    pub(crate) fn lose_edge(&mut self, seat: SeatId) {
        if !std::mem::replace(&mut self.state.seats[seat.index()].has_edge, false) {
            return;
        }
        let active = self.state.active;
        for i in 0..self.state.minions.len() {
            let m = MinionId(i as u32);
            if !self.state.minions[i].present() {
                continue;
            }
            let viewer = self.state.minions[i].owner;
            for r in self.printed_riders(m, Hook::MethuselahLosesEdge, Some(active)) {
                for e in r.effects {
                    match *e {
                        Effect::UnlockHost => self.effect_unlock(m),
                        Effect::PeekEdgeLoserHand if viewer != seat => self.peek(viewer, seat),
                        Effect::PeekEdgeLoserHand => {}
                        other => unreachable!("not an Edge loss rider effect: {other:?}"),
                    }
                }
            }
        }
    }

    /// Whoever has the Edge loses it (`lose_edge`).
    pub(crate) fn lose_edge_all(&mut self) {
        for s in 0..self.state.seats.len() {
            self.lose_edge(SeatId(s as u8));
        }
    }

    /// Riders of the cards on the blocker fired as it blocks, before block
    /// resolution, their conditions read on the acting minion (Rebel).
    fn host_blocks_riders(&mut self, acting: MinionId, blocker: MinionId) {
        let seat = self.state.minions[blocker.index()].owner;
        let mut gains = Vec::new();
        // An ally's own card too (Member of the Entourage).
        let on = |c: &CardInPlay| c.bearer() == Some(blocker);
        let at = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::on(&on)
        };
        for (id, r) in self.fired_riders(Hook::HostBlocks, &at) {
            // Rider uses share the turn's ability records, past the card's
            // abilities.
            let def = cards::lookup(self.state.cards[id.index()].card).expect("definition");
            let ri = def.riders.iter().position(|o| std::ptr::eq(o, r));
            let key = cards::AbilitySource::Card(id).use_key(128 + ri.expect("its rider") as u8);
            if r.requires.contains(&cards::Requirement::OncePerTurn)
                && self.state.turn_uses.contains(&key)
            {
                continue;
            }
            gains.push((key, id, r.effects));
        }
        // The blocker's own printed text (Assad Salhoum): gains before
        // combat, as the cards'.
        for r in self.printed_riders(blocker, Hook::HostBlocks, None) {
            for e in r.effects {
                match *e {
                    Effect::AddHostBlood(n) => {
                        let by = Cause::Effect(crate::notes::Source::Minion(blocker));
                        self.caused(by, |e| e.state.gain_blood(blocker, n));
                    }
                    other => unreachable!("not a host-blocks printed effect: {other:?}"),
                }
            }
        }
        for (key, id, effects) in gains {
            self.state.turn_uses.push(key);
            let by = Cause::Effect(crate::notes::Source::Card(id));
            for e in effects {
                match *e {
                    Effect::AddHostBlood(n) => {
                        self.caused(by, |e| e.state.gain_blood(blocker, n));
                    }
                    // Member of the Entourage: the blocking ally burns.
                    Effect::BurnSelf => {
                        if self.state.minions[blocker.index()].present() {
                            self.caused(by, |e| e.burn_minion(blocker));
                        }
                    }
                    // Banshee Ironwail: the acting minion burns blood, an
                    // ally life (burned at none).
                    Effect::ActingBurnsBloodOrLife(n) => {
                        self.caused(by, |e| e.state.burn_blood(acting, n));
                        let v = &mut self.state.minions[acting.index()];
                        if v.is_ally() && v.blood == 0 {
                            self.lifeless(acting);
                        }
                    }
                    // Asanbonsam Ghoul: after the as-announced setters
                    // (PIB 20120214).
                    Effect::BlockedCombatRider(r) => {
                        if let Some(a) = self.action.as_mut() {
                            a.block_riders.push((blocker, r, &[]));
                        }
                    }
                    other => unreachable!("not a host-blocks rider effect: {other:?}"),
                }
            }
        }
        // The acting minion gone before block resolution: the action ends
        // and the blocker does not lock (RBK resolve-the-action).
        if !self.state.minions[acting.index()].in_play {
            let was_unlocked = self.action.as_ref().is_some_and(|a| a.blocker_was_unlocked);
            if was_unlocked && self.state.minions[blocker.index()].present() {
                self.state.minions[blocker.index()].locked = false;
            }
        }
    }

    /// The effects of the ability granting the current action, if any.
    fn granted_effects(&self, a: &ActionCtx) -> &'static [Effect] {
        match (a.source, a.ability) {
            (Some(src), Some(ab)) => src.mode(&self.state, ab).effects,
            _ => &[],
        }
    }

    /// Blood `m`'s printed text adds to its directed actions (Daria), the
    /// action read by `ctx`.
    pub(crate) fn action_toll(&self, m: MinionId, ctx: crate::state::PrintedCtx) -> u8 {
        let free = ctx.kind == Some(ActionKind::Hunt) || ctx.card_hunt || ctx.enters_combat;
        let card = if free {
            0
        } else {
            self.state.card_action_toll(
                m,
                ctx.directed == Some(true),
                ctx.kind == Some(ActionKind::Bleed),
            )
        };
        // Bureaucratic Overload: every political action.
        let kind: u8 = self
            .state
            .in_play_layers()
            .map(|l| match l.modifier {
                cards::Modifier::ActionKindToll { kind, n } if ctx.kind == Some(kind) => n,
                _ => 0,
            })
            .sum();
        self.state
            .printed_mod(m, cards::Stat::ActionCost, ctx)
            .max(0) as u8
            + card
            + kind
    }

    /// Blood vampire `m` burns to announce a directed action at `target`,
    /// or at `through` (a card it burns or steals, or is directed through):
    /// Hazimel's, at him or a card on him; Tainted Vitae's on its host, a
    /// bleed at its controller (`bleed_at`).
    pub(crate) fn announce_toll(
        &self,
        m: MinionId,
        target: Target,
        through: Option<CardId>,
        bleed_at: Option<SeatId>,
    ) -> u8 {
        let st = &self.state;
        // Tainted Vitae: a bleed at the card's controller.
        let vitae: u8 = st
            .borne(m)
            .map(|l| match l.modifier {
                cards::Modifier::HostBleedAnnounceTollVsController(n)
                    if bleed_at == Some(st.card_controller(l.source)) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        let host = |c: CardId| st.cards[c.index()].host;
        let at = match target {
            Target::Minion(t) => Some(t),
            Target::Card(c) => host(c),
            _ => None,
        };
        let ctx = crate::state::PrintedCtx {
            opponent: Some(m),
            ..Default::default()
        };
        at.into_iter()
            .chain(through.and_then(host))
            .map(|t| st.printed_mod(t, Stat::DirectedAtAnnounceBlood, ctx).max(0) as u8)
            .max()
            .unwrap_or(0)
            + vitae
    }

    /// The target of action `o` and the card in play it acts through (a
    /// card it burns or steals, or is directed at the controller of), for
    /// `announce_toll`.
    fn option_toll_target(&self, o: &Choice) -> (Target, Option<CardId>) {
        match *o {
            Choice::TakeAction {
                target: Some(t), ..
            } => (Target::Minion(t), None),
            Choice::Play { target, .. } => (target, None),
            Choice::UseAbility {
                source,
                ability,
                target,
                ..
            } => {
                let effects = source.mode(&self.state, ability).effects;
                let through = matches!(
                    effects.iter().find_map(|e| match e {
                        Effect::DeclareAction(k) => Some(*k),
                        _ => None,
                    }),
                    Some(ActionKind::BurnCard | ActionKind::StealCard)
                ) || effects.contains(&Effect::DirectedAtSourceController);
                let card = match source {
                    cards::AbilitySource::Card(c) if through => Some(c),
                    _ => None,
                };
                (target, card)
            }
            _ => (Target::None, None),
        }
    }

    /// The blood `o`, an action `m` announces, costs it before any toll:
    /// an action card's (surcharges and printed reductions in, less the
    /// reductions it could announce), a granted action's printed blood;
    /// none for a rulebook action (a rescue's may be the rescued one's).
    fn announced_blood(&self, seat: SeatId, m: MinionId, o: &Choice) -> u8 {
        match *o {
            Choice::Play {
                card, mode, target, ..
            } => {
                let Some(&(lib, _)) = self.virtual_hand(seat).get(card as usize) else {
                    return 0;
                };
                let Some(def) = cards::lookup(lib) else {
                    return 0;
                };
                let x = self
                    .terms_x(seat, lib, &def.modes[mode as usize])
                    .unwrap_or(0);
                let ctx = PlayCtx::new(seat, lib, mode, Some(m), target, x);
                // The printed reductions off both, as the payment reads them.
                let mut pool = cards::pool_cost(&self.state, seat, lib, target);
                let mut blood =
                    cards::blood_cost(&self.state, lib, x) + self.card_surcharge(m, lib, mode, x);
                self.state
                    .printed_cost_off_x(m, lib, mode, x)
                    .apply(&mut pool, &mut blood);
                self.with_potential(&ctx, pool, blood, 0).1
            }
            Choice::UseAbility {
                source, ability, ..
            } => source
                .mode(&self.state, ability)
                .effects
                .iter()
                .map(|e| match e {
                    Effect::PayBlood(n) => *n,
                    Effect::PayBloodPerCounter => match source {
                        cards::AbilitySource::Card(c) => self.state.cards[c.index()].counters,
                        _ => 0,
                    },
                    _ => 0,
                })
                .sum(),
            _ => 0,
        }
    }

    /// A granted action's printed pool and blood costs.
    fn granted_cost(&self, a: &ActionCtx) -> (u8, u8) {
        let counters = match a.source {
            Some(cards::AbilitySource::Card(c)) => self.state.cards[c.index()].counters,
            _ => 0,
        };
        self.granted_effects(a)
            .iter()
            .fold((0, 0), |(pool, blood), e| match e {
                Effect::PayPool(n) => (pool + n, blood),
                Effect::PayBlood(n) => (pool, blood + n),
                Effect::PayBloodPerCounter => (pool, blood + counters),
                _ => (pool, blood),
            })
    }

    /// Rigby: her attempt to block a Sabbat vampire failed once blocks end
    /// without her block, declined or another's block succeeding, before
    /// resolution, once an action (LSJ 20001219); the acting vampire's sect
    /// read now; her controller picks the bishop, none: nothing.
    fn failed_block_feeds(&mut self) {
        let st = &self.state;
        if !st.printed_in_play(cards::Stat::FailedBlockBloodToPredatorsBishop) {
            return;
        }
        let a = self.action.as_ref().expect("action context");
        let acting = &st.minions[a.acting.index()];
        if !acting.is_vampire() || st.sect_of(a.acting) != Some(crate::crypt::Sect::Sabbat) {
            return;
        }
        let mut fed: Vec<(MinionId, u8)> = Vec::new();
        for &(m, _) in &a.failed_attempts {
            if a.blocked_by.contains(&m)
                || a.failed_block_fed.contains(&m)
                || fed.iter().any(|&(f, _)| f == m)
                || !st.minions[m.index()].present()
            {
                continue;
            }
            let n = st.printed_mod(
                m,
                cards::Stat::FailedBlockBloodToPredatorsBishop,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                fed.push((m, n as u8));
            }
        }
        for (m, n) in fed {
            self.action
                .as_mut()
                .expect("action context")
                .failed_block_fed
                .push(m);
            let seat = self.state.minions[m.index()].owner;
            let of = self.state.predator(seat);
            let purpose = crate::draws::MinionPurpose::BloodToBishopNotFull { from: m, n };
            if self.state.minions[m.index()].blood > 0
                && !self.minion_of_options(seat, of, purpose).is_empty()
            {
                self.interrupts
                    .push(crate::draws::Interrupt::MinionOf { seat, of, purpose });
            }
        }
    }

    /// Ogwon: each failed attempt to block burns its minion's blood or life
    /// before resolution, a minion failing twice burning twice (rules-qa
    /// 121.108).
    fn failed_blockers_burn(&mut self) {
        let st = &self.state;
        if !st.printed_in_play(cards::Stat::FailedBlockerBurns) {
            return;
        }
        let a = self.action.as_ref().expect("action context");
        let mut burns: Vec<(MinionId, u8)> = Vec::new();
        for &(m, _) in &a.failed_attempts {
            if !st.minions[m.index()].present() {
                continue;
            }
            let ctx = crate::state::PrintedCtx {
                opponent: Some(m),
                ..a.printed_ctx(st, None)
            };
            let n = st.printed_mod(a.acting, cards::Stat::FailedBlockerBurns, ctx);
            if n > 0 {
                burns.push((m, n as u8));
            }
        }
        let by = Cause::Effect(crate::notes::Source::Minion(a.acting));
        for (m, n) in burns {
            if !self.state.minions[m.index()].present() {
                continue;
            }
            if self.caused(by, |e| e.state.burn_blood_or_life(m, n)) {
                self.lifeless(m);
            }
        }
    }

    /// `m` employs `card` of `seat`'s ash heap matching `of`, if still
    /// there and employable at the version named with it: its cost paid,
    /// then on `m` (Patrizia Giovanni).
    fn employ_from_ash(&mut self, seat: SeatId, m: MinionId, card: u16, of: cards::CardFilter) {
        let mode = self
            .action
            .as_ref()
            .and_then(|a| a.ash_named_mode)
            .expect("the version named with the card (found_version)");
        if !self
            .ash_retainers(seat, m, of, 0)
            .iter()
            .any(|&(c, v)| c == card && v & 1 << mode != 0)
        {
            return;
        }
        let ash = &mut self.state.seats[seat.index()].ash;
        let i = ash
            .iter()
            .position(|&c| c == card)
            .expect("in the ash heap");
        let (_, copy) = ash.take(i);
        let ctx = cards::PlayCtx {
            copy: crate::copies::Untracked(copy),
            ..cards::PlayCtx::new(seat, card, mode, Some(m), Target::None, 0)
        };
        self.retainer_found(ctx, 0, 0, false);
    }

    /// A copy of the card named with the announcement, if still in `seat`'s
    /// ash heap, to their hand (Drozodny, Gear Up [nec]).
    pub(crate) fn ash_named_to_hand(&mut self, seat: SeatId, named: Option<u16>) {
        let s = &mut self.state.seats[seat.index()];
        if let Some(i) = named.and_then(|n| s.ash.iter().position(|&x| x == n)) {
            let (card, copy) = s.ash.take(i);
            s.hand.put(card, copy);
        }
    }

    fn succeed(&mut self) {
        // Faceless Night [OBF]: the failed blockers lock before resolution.
        let failed = self
            .action
            .as_ref()
            .expect("action context")
            .failed_blockers
            .clone();
        for m in failed {
            if self.state.minions[m.index()].present() {
                self.state.minions[m.index()].locked = true;
            }
        }
        self.failed_blockers_burn();
        self.awakening_burns(None);
        let mut a = self.action.take().expect("action context");
        let seat = a.seat;
        a.outcome = Some(Outcome::Successful);
        self.reread_prey_target(&mut a);
        // Cock Robin: once each turn, an action requiring Animalism; Eze:
        // any non-hunt action, the once spent even when the action already
        // unlocks him (LSJ 20051211).
        let once = |stat| {
            self.state
                .printed_mod(a.acting, stat, crate::state::PrintedCtx::default())
                > 0
        };
        let unlocks = (a.requires_discipline(&self.state, "ani")
            && once(cards::Stat::UnlockAfterAniAction))
            || (!a.is_hunt() && once(cards::Stat::UnlockAfterNonHuntSuccess));
        let key = crate::state::once_unlock_key(a.acting);
        if unlocks && !self.state.turn_uses.contains(&key) {
            self.state.turn_uses.push(key);
            a.unlock_at_end = true;
        }
        // Charming Lobby: the referendum it named takes the action card's
        // place, its card still in hand (else the action fizzles, the card
        // kept: ANK 20220704) and played only once paid below.
        if let Some(lobby) = a.card.filter(names_referendum) {
            a.lobby = Some(lobby);
            let gone = match (lobby.named, lobby.named_ability) {
                (Some((card, mode)), _) => {
                    let x = a.named_x.unwrap_or(0);
                    a.card = Some(PlayCtx::new(
                        seat,
                        card,
                        mode,
                        Some(a.acting),
                        Target::None,
                        x,
                    ));
                    !self.state.seats[seat.index()].hand.contains(&card)
                }
                (None, Some((src, ability))) => {
                    (a.card, a.source, a.ability) = (None, Some(src), Some(ability));
                    !match src {
                        cards::AbilitySource::Card(c) => self.state.cards[c.index()].present(),
                        cards::AbilitySource::Vampire(m) => self.state.minions[m.index()].present(),
                    }
                }
                (None, None) => unreachable!("a referendum named with the card"),
            };
            if gone {
                self.mark_resolved(a.acting, a.kind);
                return self.fizzle(a);
            }
        }
        // A directed action's bar met by resolution (Aabbt Kindred's
        // Nefertiti gone): it fizzles (LSJ 20081120, LSJ 20090518; D13).
        if self.card_traits_lapsed(&a)
            || (a.directed_seat(&self.state).is_some() && self.state.no_directed_actions(a.acting))
        {
            self.mark_resolved(a.acting, a.kind);
            return self.fizzle(a);
        }

        // Triole's Revenge: at full capacity as its unblocked hunt resolves,
        // a card's too (TOM 19951212-3; advanced rules §3.7.2).
        let m = a.acting;
        if a.is_hunt()
            && self.state.minions[m.index()].present()
            && self
                .state
                .hosts(m, cards::Modifier::HostBurnedIfHuntsAtCapacity)
            && self
                .state
                .capacity_of(m)
                .is_some_and(|c| self.state.minions[m.index()].blood >= c)
        {
            self.mark_resolved(m, a.kind);
            self.action = Some(a);
            self.burn_minion(m);
            self.after_resolution();
            return;
        }
        // Its target lost or its effect prevented, the action is not paid
        // (ANK 20210124; rules-qa 117.3); these two go on to what their
        // cards still do.
        let void = match a.kind {
            // Its terms are read with the action in place.
            ActionKind::Political => {
                self.action = Some(a);
                let void = self.political_void();
                a = self.action.take().expect("action context");
                void
            }
            _ => self.resolution_void(&a),
        };
        let mut short = false;
        if void {
            if !matches!(a.kind, ActionKind::Card | ActionKind::Ability) {
                self.mark_resolved(a.acting, a.kind);
                return self.fizzle(a);
            }
        } else {
            (a, short) = self.pay_surcharges(a);
        }
        // A surcharge was short: an action with no cost of its own
        // fizzles here (a found equipment's is not known yet); the others
        // read `short` as they pay theirs.
        if short
            && match a.kind {
                ActionKind::Bleed => a.source.is_none() && a.card.is_none(),
                ActionKind::Hunt
                | ActionKind::BurnImbued
                | ActionKind::Diablerie
                | ActionKind::Power
                | ActionKind::EquipFound
                | ActionKind::EquipFrom
                | ActionKind::StealCard => true,
                ActionKind::RedListHunt
                | ActionKind::BecomeAnarch
                | ActionKind::LeaveTorpor
                | ActionKind::Rescue
                | ActionKind::Employ
                | ActionKind::Recruit
                | ActionKind::Equip
                | ActionKind::Card
                | ActionKind::BurnCard
                | ActionKind::Ability
                | ActionKind::Political => false,
            }
        {
            return self.fizzle_short(a, 0, 0);
        }
        match a.kind {
            ActionKind::Bleed => {
                let prey = a.bleed_target.expect("bleed target");
                // A granted bleed's cost (Codex of the Edenic
                // Groundskeepers).
                if let Some(src) = a.source {
                    let (_, cost) = self.granted_cost(&a);
                    if short || self.state.minions[a.acting.index()].blood < cost {
                        return self.fizzle_short(a, cost, 0);
                    }
                    self.paying(|e| e.state.lose_blood(a.acting, cost));
                    a.blood_cost += cost;
                    // Strike with Conviction: its card burns as the bleed
                    // resolves.
                    if self
                        .granted_effects(&a)
                        .contains(&Effect::BurnSourceOnResolution)
                    {
                        self.burn_card_in_play(src.card());
                    }
                }
                // A bleed action card's cost (Slaughtering the Herd [dom]):
                // paid now, unpayable by then the action fizzles (spec
                // §1.7.1, rules-qa 3.6).
                if let Some(play) = a.card {
                    let (blood, once, used) = self.card_blood_due(&a, play);
                    if short || self.state.minions[a.acting.index()].blood < blood {
                        return self.fizzle_short(a, blood, 0);
                    }
                    self.spend_once_cost_off(&play, once);
                    self.spend_counters(&used);
                    self.paying(|e| e.state.lose_blood(a.acting, blood));
                    if let Some(i) = self
                        .state
                        .keep_spent_blood(a.acting, play.card, play.mode, blood)
                    {
                        self.interrupts.push(i);
                    }
                    a.blood_cost += blood;
                }
                self.state.minions[a.acting.index()].mark_bled();
                // About to bleed for 1 pool or more: the cards remembering
                // this prey burn for their bonus (Spying Mission [OBF]).
                if a.bleed_amount(&self.state) > 0 {
                    a.bleed_mods += self.about_to_bleed_riders(a.acting, prey);
                }
                let amount = a.bleed_amount(&self.state);
                a.bled = amount;
                a.bleed_resolved = true;
                // Major Boon: another Methuselah burns the pool (the bleed
                // still successful), or its card burns if they burn none.
                let payer = a.bleed_payer.map_or(prey, |(p, _)| p);
                if let Some((_, Some(boon))) = a.bleed_payer {
                    if amount == 0 && self.state.cards[boon.index()].present() {
                        self.burn_card_in_play(boon);
                    }
                }
                // Protected Resources: the pool burned capped, the bleed
                // amount untouched (LSJ 20030211).
                let card_cap = a.card_effects().iter().find_map(|e| match e {
                    Effect::BleedPoolCap(n) => Some(*n),
                    _ => None,
                });
                let burned = self
                    .state
                    .bleed_burn_cap(payer)
                    .into_iter()
                    .chain(card_cap)
                    .chain(a.bleed_no_pool.then_some(0))
                    .fold(amount, u8::min);
                let lost = burned.min(self.state.seats[payer.index()].pool.max(0) as u8);
                // Dirty Little Secrets: the pool the target itself loses
                // (LSJ 19970224).
                if payer == prey && lost > 0 && a.library_per_pool_lost > 0 {
                    self.burn_library_top(prey, lost.saturating_mul(a.library_per_pool_lost));
                }
                self.state.seats[payer.index()].lose_pool(burned as i32);
                // "Bleed and gain 1 pool" (Greater Curse [dai]): the
                // action's, whatever the bleed, before its Edge (LSJ
                // 20100206-2).
                let gain: u8 = a
                    .card_effects()
                    .iter()
                    .map(|e| match e {
                        Effect::GainPool(n) => *n,
                        _ => 0,
                    })
                    .sum();
                if gain > 0 {
                    let cause = Cause::Effect(a.cause_source());
                    self.caused(cause, |e| e.state.gain_pool(seat, gain as i32));
                }
                // Keystone Kine [cel]: the action's, whatever the bleed.
                if let Some(p) = a.card {
                    let gain: u8 = cards::lookup(p.card).map_or(0, |d| {
                        d.modes[p.mode as usize]
                            .effects
                            .iter()
                            .map(|e| match e {
                                Effect::ActorGainsBlood(n) => *n,
                                _ => 0,
                            })
                            .sum()
                    });
                    if gain > 0 {
                        let acting = a.acting;
                        let kine = Cause::Effect(crate::notes::Source::Minion(acting));
                        self.caused(kine, |e| e.state.gain_blood(acting, gain));
                    }
                }
                // Spirit Marionette [obe]: the player's prey's minion, the
                // bleed redirected or not, a bleed of 0 too.
                if a.card_effects().contains(&Effect::LockMinionOfPrey) {
                    let of = self.state.prey(seat);
                    if of != seat {
                        self.interrupts.push(crate::draws::Interrupt::MinionOf {
                            seat,
                            of,
                            purpose: crate::draws::MinionPurpose::LockReady,
                        });
                    }
                }
                // The context is out of `self.action` here: Věnceslava's
                // memory is set on it directly — the bleed's target the
                // acting Methuselah's prey, not a deflected one.
                if amount > 0 && prey == self.state.prey(seat) && prey != seat {
                    a.prey_burned = true;
                }
                // Chain of Command: "when one of them bleeds successfully".
                for c in &mut self.state.commands {
                    if c.members.contains(&a.acting) {
                        c.done = true;
                    }
                }
                // Successful by the bleed's amount, not the pool lost
                // (rules-qa 24.4): a capped bleed still fires them.
                if amount > 0 {
                    self.own_bleed_riders(seat, a.acting, prey, lost);
                }
                // A successful bleed, for 1 pool or more: take the Edge
                // (rulebook "Bleed").
                if amount > 0 {
                    a.bleed_successful = true;
                    // Luke Fellows: "he unlocks at the end of the action".
                    if self.state.printed_mod(
                        a.acting,
                        Stat::UnlockAfterSuccessfulBleed,
                        crate::state::PrintedCtx::default(),
                    ) > 0
                    {
                        a.unlock_at_end = true;
                    }
                    self.profiles[seat.index()].add(crate::profile::Count::PoolBled, amount as u16);
                    let turn = self.state.turn;
                    self.state.minions[a.acting.index()]
                        .bleeds
                        .push((turn, prey, amount));
                    // The bleed action's own pool comes before its Edge
                    // (The Rising; LSJ 20100206-2).
                    let n = std::mem::take(&mut a.pool_if_successful);
                    if n > 0 {
                        let gain = Cause::Effect(a.cause_source());
                        self.caused(gain, |e| e.state.gain_pool(seat, n as i32));
                    }
                    // Leverage: the Edge it would get burned instead. Edge
                    // Vitiation [SER]: its controller's predator's, theirs.
                    // Both: the acting Methuselah orders, Leverage first
                    // (advanced rules §2.4).
                    let vitiated = self.state.in_play_layers().any(|l| {
                        l.modifier == cards::Modifier::TakesPredatorBleedEdge
                            && self.state.card_controller(l.source) == prey
                            && self.state.predator(prey) == seat
                    });
                    if a.no_edge {
                        self.lose_edge_all();
                    } else if vitiated {
                        self.gain_edge(prey);
                    } else {
                        self.gain_edge(seat);
                    }
                    // Keller Thiel: the bled Methuselah's, still in the game.
                    if self.state.seats[prey.index()].pool > 0 {
                        self.bled_riders(prey, a.acting);
                    }
                    // "After a minion you control successfully bleeds, burn
                    // this card" (Protected Resources); not for a bleed of
                    // 0 (LSJ 20030701-1).
                    let spent: Vec<crate::state::CardId> = self
                        .state
                        .controlled_layers(seat)
                        .filter(|l| matches!(l.modifier, cards::Modifier::BleedBurnCap(_)))
                        .map(|l| l.source)
                        .collect();
                    for c in spent {
                        if self.state.cards[c.index()].present() {
                            self.burn_card_in_play(c);
                        }
                    }
                    // The action card's "if the bleed is successful" effects,
                    // their minions chosen now — none left of an ousted prey.
                    if let Some(play) = a.card {
                        let amount = a.bleed_amount(&self.state);
                        self.bleed_successful_effects(&play, prey, amount);
                        // Enthrall [OBF]/[PRE]: its crypt draw for blood,
                        // offered after resolution.
                        let draw = cards::lookup(play.card).and_then(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .iter()
                                .find_map(|e| match e {
                                    Effect::CryptForBloodIfBleedSuccessful(n) => Some(*n),
                                    _ => None,
                                })
                        });
                        if let Some(n) = draw {
                            a.crypt_for_blood = Some((a.acting, n));
                        }
                        // Fiendish Tongue: a Tzimisce's unlock in the
                        // coming discard phase.
                        let unlock = cards::lookup(play.card).and_then(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .iter()
                                .find_map(|e| match *e {
                                    Effect::DiscardUnlockIfBleedSuccessful { clan, blood } => {
                                        Some((clan, blood))
                                    }
                                    _ => None,
                                })
                        });
                        let m = &mut self.state.minions[a.acting.index()];
                        if let Some((clan, blood)) =
                            unlock.filter(|&(clan, _)| m.clan() == Some(clan))
                        {
                            m.discard_unlock = Some((
                                clan,
                                blood,
                                crate::copies::Untracked(Some((play.card, *play.copy))),
                            ));
                        }
                    }
                }
                // Below 0 kept until the oust: a Life Boon must make it good
                // (RTR 19970630).
                let held = a.oust_held && self.state.seats[seat.index()].pool <= 0;
                if held && payer != seat && self.state.seats[payer.index()].pool <= 0 {
                    // Its last pool paid, its prey bled out: both ousted at
                    // once, no 6 pool (PIB 20130626, vekn-50461 #m12).
                    a.oust_held = false;
                    self.action = Some(a);
                    if self.acting_pool_out_with(seat, &[payer]) {
                        return;
                    }
                    a = self.action.take().expect("action");
                } else if self.state.seats[payer.index()].pool <= 0 && payer == self.state.active {
                    // The active Methuselah bled out by another's minion
                    // (Enkil Cog's action in their phase): ousted, the turn
                    // passes with the action.
                    self.action = Some(a);
                    if self.oust_and_pass(payer) {
                        return;
                    }
                    a = self.action.take().expect("action");
                } else if self.state.seats[payer.index()].pool <= 0 {
                    self.oust(payer);
                } else if a.card.is_some_and(|p| {
                    cards::lookup(p.card).is_some_and(|d| {
                        d.modes[p.mode as usize]
                            .effects
                            .contains(&Effect::TargetLocksReadyUnlocked)
                    })
                }) {
                    // Propaganda [PRE]: the minion named as the card was
                    // played, whatever the amount (rules-qa 31.2).
                    if let Some(Target::Minion(t)) = a.card.map(|p| p.target) {
                        let v = &mut self.state.minions[t.index()];
                        if v.present() {
                            v.locked = true;
                        }
                    }
                }
                // "And unlock this vampire" (Cheat the Fates [TEM]): the
                // action's, whatever the bleed.
                if a.card_effects().contains(&Effect::UnlockActor)
                    && !a.no_unlock
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // Strix [STR]: the bleed resolved, its combat now, the
                // after-resolution effects after it (ANK 20200221).
                let acting = a.acting;
                if let Some(r) = a.resolution_combat.filter(|&r| {
                    self.state.minions[r.index()].ready()
                        && self.state.minions[acting.index()].ready()
                }) {
                    self.action = Some(a);
                    self.start_combat_at_resolution(acting, r);
                    return;
                }
            }
            ActionKind::Hunt => {
                self.state.minions[a.acting.index()].must_hunt = false;
                let hunt = self.state.hunt_amount(a.acting, 1);
                (a.hunt_successful, a.hunt_blood) = self.hunt_gain_blood(a.acting, hunt);
                if a.hunt_successful {
                    self.successful_hunt_riders(a.acting);
                }
            }
            // Rulebook "Red List": 1 blood at resolution (unpayable, it
            // fizzles), then combat with the marked minion if both are
            // still ready.
            ActionKind::RedListHunt => {
                let acting = a.acting;
                if short || self.state.minions[acting.index()].blood < 1 {
                    return self.fizzle_short(a, 1, 0);
                }
                self.paying(|e| e.state.lose_blood(acting, 1));
                a.blood_cost += 1;
                if let Some(t) = a.torpor_target {
                    if self.state.minions[acting.index()].ready()
                        && !self.state.sworn_apart(acting, t)
                    {
                        self.action = Some(a);
                        self.start_combat_at_resolution(acting, t);
                        return;
                    }
                }
            }
            ActionKind::BecomeAnarch => {
                let acting = a.acting;
                let cost = self.state.become_anarch_cost(acting);
                if short || self.state.minions[acting.index()].blood < cost {
                    return self.fizzle_short(a, cost, 0);
                }
                self.paying(|e| e.state.lose_blood(acting, cost));
                a.blood_cost += cost;
                self.make_anarch(acting);
            }
            ActionKind::LeaveTorpor => {
                let acting = a.acting;
                let cost = self.state.leave_torpor_cost(acting);
                if short || self.state.minions[acting.index()].blood < cost {
                    return self.fizzle_short(a, cost, 0);
                }
                self.paying(|e| e.state.lose_blood(acting, cost));
                a.blood_cost += cost;
                self.leave_torpor(acting);
            }
            ActionKind::Rescue => {
                let acting = self.state.minions[a.acting.index()].blood;
                let target = a.torpor_target.expect("target");
                let t = self.state.minions[target.index()].blood;
                // Blade Clot: an older rescuer burns them all (PIB 20150122),
                // as the clots' player reads capacities.
                self.rescue_clots(a.acting, target);
                a.rescue_cost = self.rescue_cost_now(a.acting, target);
                a.rescue_gain = self.state.rescue_discount(a.acting, target).1;
                // The split chosen as it was announced stands: a share its
                // payer can no longer meet fizzles it, each paying its own
                // as far as it goes (owner, rules-qa 48.8, 117.5).
                let declared = a.rescue_split.unwrap_or(a.rescue_cost);
                let from_acting = declared.min(a.rescue_cost);
                let from_target = a.rescue_cost - from_acting;
                if short || acting < from_acting || t < from_target {
                    self.paying(|e| e.state.lose_blood(target, from_target.min(t)));
                    return self.fizzle_short(a, from_acting, 0);
                }
                self.action = Some(a);
                self.rescue_apply(from_acting);
                return;
            }
            // Its equipment taken, the imbued burned; then each ready imbued
            // may burn a conviction for 1 unpreventable damage to the actor
            // (rulebook "Appendix: Imbued Rules" 5).
            ActionKind::BurnImbued => {
                let victim = a.torpor_target.expect("imbued target");
                let acting = a.acting;
                self.interrupts
                    .push(crate::draws::Interrupt::DiablerieEquipment {
                        seat,
                        diablerist: acting,
                        victim,
                        diablerie: false,
                    });
                for i in 0..self.state.minions.len() {
                    let m = MinionId(i as u32);
                    let v = &self.state.minions[i];
                    if m != victim && v.is_imbued() && v.ready() {
                        self.interrupts.push(crate::draws::Interrupt::AvengeImbued {
                            seat: v.owner,
                            imbued: m,
                            acting,
                        });
                    }
                }
            }
            ActionKind::Diablerie => {
                let victim = a.torpor_target.expect("diablerie target");
                let diablerist = a.acting;
                self.action = Some(a);
                let then = crate::control::BurnThen::DiablerieAction { diablerist };
                if self.ask_burn(victim, then) {
                    // Resumed by the wait's end (`settle_answers`).
                    self.flow = Flow::Action;
                } else {
                    self.diablerie_action(diablerist, victim);
                }
                return;
            }
            ActionKind::Employ | ActionKind::Recruit => {
                // Paid at resolution (spec §1.7.1); unpayable, it fizzles
                // (rules-qa 3.6).
                let play = a.card.expect("action card");
                let acting = a.acting;
                let mut pool =
                    cards::pool_cost(&self.state, seat, play.card, Target::Minion(acting));
                // The mode's own reduction (Redcap Wilder [MYT]).
                let mut blood = (cards::blood_cost(&self.state, play.card, play.x)
                    + self.card_surcharge(acting, play.card, play.mode, play.x))
                .saturating_sub(crate::plays::mode_blood_off(&play));
                // The recruiting minion's printed reductions (Kuyén, Máddji).
                self.state
                    .printed_cost_off(acting, play.card, play.mode)
                    .apply(&mut pool, &mut blood);
                let once = self.once_off_amount(&play, blood);
                blood -= once;
                // "Recruit ally actions cost this vampire -1 blood or pool"
                // (Charisma): the action's only, not a recruit outside an
                // action (LSJ 20090115-1).
                if a.kind == ActionKind::Recruit {
                    let d = self.state.recruit_discount(acting, play.card, play.mode);
                    crate::plays::reduce(&mut pool, &mut blood, d);
                }
                let (pool, blood, used) = self.reduced_cost_with(&a, pool, blood);
                let blood = self.blood_if_any(acting, play.card, play.mode, blood);
                if short
                    || self.state.seats[seat.index()].pool < pool
                    || self.state.minions[acting.index()].blood < blood
                {
                    return self.fizzle_short(a, blood, pool);
                }
                // Paid: Nergal's reduction spent (unpayable, it is not, LSJ
                // 20091021-2).
                self.spend_once_cost_off(&play, once);
                self.spend_counters(&used);
                self.paying(|e| {
                    e.state.seats[seat.index()].lose_pool(pool);
                    e.state.lose_blood(acting, blood);
                });
                if let Some(i) = self
                    .state
                    .keep_spent_blood(acting, play.card, play.mode, blood)
                {
                    self.interrupts.push(i);
                }
                a.blood_cost += blood;
                match a.kind {
                    ActionKind::Recruit => {
                        let ally =
                            self.recruit_ally(seat, play.card, *play.copy, play.mode, play.x);
                        // Set's Call [SER]: the blocker's, its entry the
                        // recruiter's (LSJ 20030701-2).
                        if let Some(b) = a.entrant_to {
                            let to = self.state.minions[b.index()].owner;
                            self.state.minions[ally.index()].owner = to;
                        }
                        // Ghouled, Lobotomy: on the ally, from the ash heap
                        // only; Lobotomy [vic] locks it after resolution.
                        for &(h, life, lock) in &a.put_on_recruited {
                            let ash = &self.state.seats[h.seat.index()].ash;
                            if ash.contains(&h.card) {
                                self.place_held(h, ally);
                                self.state.minions[ally.index()].blood += life;
                                if lock {
                                    self.state.minions[ally.index()].locked = true;
                                }
                            }
                        }
                        // Tainted Spring: +1 strength, [ANI] +1 starting life.
                        if let Some((n, life)) = a.animal_boost {
                            let v = &mut self.state.minions[ally.index()];
                            if let crate::state::MinionKind::Ally { body, .. } = &mut v.kind {
                                body.strength += n;
                                body.life += life;
                                v.blood += life;
                            }
                        }
                        // "Unlock this vampire if this is their first
                        // successful recruit ally action this turn"
                        // (Spectral Servitor).
                        let first = self.state.minions[acting.index()].recruits_this_turn == 0;
                        let unlocks = cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::UnlockRecruiterOnFirst)
                        });
                        if first && unlocks && !a.no_unlock {
                            self.unlock_minion(acting);
                        }
                        self.state.minions[acting.index()].recruits_this_turn += 1;
                        // Hexaped: "the Tremere antitribu who recruited it".
                        if cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::RemembersRecruiter)
                        }) {
                            if let crate::state::MinionKind::Ally { id, .. } =
                                self.state.minions[ally.index()].kind
                            {
                                self.state.cards[id.index()].by = Some(acting);
                            }
                        }
                        // Repo Man: its recruiter unlocks at the end of the
                        // turn.
                        if cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::RecruiterUnlocksAtEndOfTurn)
                        }) {
                            self.state.unlock_at_end_of_turn(acting);
                        }
                        if cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::MayRepeatThisTurn)
                        }) {
                            self.state.minions[acting.index()].repeats.push(play.card);
                        }
                    }
                    _ => {
                        // Set's Call: on the blocker, its requirements aside
                        // (TOM 19960226-1).
                        let host = a.entrant_to.unwrap_or(acting);
                        let id = self.put_retainer(seat, host, play, false);
                        // Tainted Spring: +1 damage to a damage-dealing
                        // retainer, [ANI] +1 starting life.
                        if let Some((n, life)) = a.animal_boost {
                            self.boost_retainer(id, n, life);
                        }
                    }
                }
                // An ally paying its last life "as a vampire": the action
                // resolved fully, then it burns (LSJ 20080512).
                if blood > 0
                    && self.state.minions[acting.index()].is_ally()
                    && self.state.minions[acting.index()].blood == 0
                {
                    self.lifeless(acting);
                }
                a.card_entered_play = true;
                self.recruits_or_employs_riders(acting);
                if pool > 0 && self.state.seats[seat.index()].pool == 0 {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
            }
            ActionKind::Equip => {
                // Paid now (spec §1.7.1); unpayable, it fizzles (rules-qa
                // 3.6).
                let play = a.card.expect("equipment card");
                let acting = a.acting;
                let mut pool =
                    cards::pool_cost(&self.state, seat, play.card, Target::Minion(acting));
                let mut blood = cards::blood_cost(&self.state, play.card, play.x)
                    + self.card_surcharge(acting, play.card, play.mode, play.x);
                // "-1 blood or pool" (British Museum): off whichever the
                // card costs; then the reductions announced for the action.
                let discount = self.state.equip_discount(acting, play.card);
                crate::plays::reduce(&mut pool, &mut blood, discount);
                // The equipping minion's printed ones (Anne-Marie Bourgeois).
                self.state
                    .printed_cost_off(acting, play.card, play.mode)
                    .apply(&mut pool, &mut blood);
                let once = self.once_off_amount(&play, blood);
                blood -= once;
                // Baldesar: 1 off, announced with the card.
                let reduced = self.reducer_off(&play, &mut pool, &mut blood);
                let (mut pool, mut blood, used) = self.reduced_cost_with(&a, pool, blood);
                // Jenna Cross's surcharge before Regina Blake's payment.
                blood = self.blood_if_any(acting, play.card, play.mode, blood);
                let paid_by = self.blood_payment(a.blood_payer, &mut pool, &mut blood);
                // "[X CONVICTION]": X as announced, burned now (Living Wood
                // Staff; rules-qa 102.1).
                let convictions = cards::conviction_cost(play.card, play.mode, play.x);
                let held = self
                    .state
                    .convictions(acting)
                    .len()
                    .min(convictions as usize);
                if short
                    || self.state.seats[seat.index()].pool < pool
                    || self.state.minions[acting.index()].blood < blood
                    || held < convictions as usize
                {
                    if held > 0 {
                        self.interrupts
                            .push(crate::draws::Interrupt::BurnConvictions {
                                seat,
                                minion: acting,
                                n: held as u8,
                            });
                    }
                    return self.fizzle_short(a, blood, pool);
                }
                self.spend_once_cost_off(&play, once);
                if reduced {
                    self.spend_reducer(&play);
                }
                self.spend_counters(&used);
                self.paying(|e| {
                    if let Some(r) = paid_by {
                        e.state.lose_blood(r, 1);
                    }
                    e.state.seats[seat.index()].lose_pool(pool);
                    e.state.lose_blood(acting, blood);
                });
                a.blood_cost += blood;
                if convictions > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::BurnConvictions {
                            seat,
                            minion: acting,
                            n: convictions,
                        });
                }
                if play.from.is_none() {
                    let weapon = self.equip_from_hand(seat, acting, play);
                    // Forger's Hammer: on the weapon, from the ash heap only
                    // (Ghouled's, rules-qa 111.16).
                    if let (Some(w), Some(h)) = (weapon, a.put_on_equipped) {
                        if self.state.seats[h.seat.index()].ash.contains(&h.card) {
                            self.place_held_at(h, acting, Some(w));
                        }
                    }
                } else {
                    self.put_equipment(seat, acting, play);
                }
                a.card_entered_play = true;
                if pool > 0 && self.state.seats[seat.index()].pool == 0 {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
            }
            // The power on the imbued, who unlocks; a second copy of the
            // name fizzles (rulebook "Appendix: Imbued Rules" 3).
            ActionKind::Power => {
                let play = a.card.expect("power card");
                let acting = a.acting;
                self.put_equipment(seat, acting, play);
                a.card_entered_play = true;
                self.effect_unlock(acting);
            }
            // Filchware's Pawn Shop: the equipment named, still in that ash
            // heap and equippable, else no effect.
            ActionKind::EquipFound if a.ash_pick.is_some() => {
                let (from, card) = a.ash_pick.expect("named");
                let acting = a.acting;
                let ash = &self.state.seats[from.index()].ash;
                let at = ash.iter().position(|&c| c == card);
                if let Some(k) = at.filter(|_| self.equip_requirements_met(acting, card)) {
                    let (card, copy) = self.state.seats[from.index()].ash.take(k);
                    a.ash_cost_adjust = if from == seat { 1 } else { -1 };
                    let ctx = found_play(seat, acting, card, copy);
                    self.action = Some(a);
                    self.equip_found_with_terms(ctx);
                    return;
                }
            }
            ActionKind::EquipFound
                if a.source.zip(a.ability).is_some_and(|(s, ab)| {
                    s.mode(&self.state, ab)
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::EquipStored(_)))
                }) =>
            {
                let src = a.source.expect("source").card();
                let (s, ab) = a.source.zip(a.ability).expect("the granted equip");
                let i = s
                    .mode(&self.state, ab)
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::EquipStored(i) => Some(*i),
                        _ => None,
                    })
                    .expect("its stored slot");
                if let Some(ctx) = self.stored_equip(seat, a.acting, src, i) {
                    self.state.cards[src.index()].stored.take(i as usize);
                    a.equipped_stored = Some(ctx.card);
                    self.action = Some(a);
                    self.equip_found_with_terms(ctx);
                    return;
                }
            }
            ActionKind::EquipFound => {
                // Vast Wealth: the first equipment from the top is equipped,
                // else burned (TOM 19950407, rules-qa 9.3), its pool paid
                // even if that ousts (RTR 19941109).
                let acting = a.acting;
                let (label, on_any_own) = a
                    .source
                    .zip(a.ability)
                    .and_then(|(s, ab)| {
                        s.mode(&self.state, ab)
                            .effects
                            .iter()
                            .find_map(|e| match *e {
                                Effect::EquipFirstFound { label, on_any_own } => {
                                    Some((label, on_any_own))
                                }
                                _ => None,
                            })
                    })
                    .unwrap_or((None, false));
                // Payable counting the reductions it may take, offered
                // once found (rules-qa 38.5).
                let library = &self.state.seats[seat.index()].library;
                let found = library.iter().rposition(|&c| {
                    is_equipment(c)
                        && label
                            .is_none_or(|l| crate::library::LIBRARY[c as usize].labels.contains(&l))
                });
                let found = found.map(|k| self.state.seats[seat.index()].library.take(k));
                self.state.seats[seat.index()]
                    .library
                    .shuffle(&mut self.rng);
                // Repo Man: on any ready minion of its controller's that
                // meets it, chosen once found.
                if let (Some((card, copy)), true) = (found, on_any_own) {
                    let candidates = self.equip_found_candidates(seat, card, copy);
                    if !candidates.is_empty() {
                        self.action = Some(a);
                        self.flow = Flow::Action;
                        self.interrupts.push(crate::draws::Interrupt::MinionOf {
                            seat,
                            of: seat,
                            purpose: crate::draws::MinionPurpose::EquipFoundOn { card, copy },
                        });
                        return;
                    }
                    self.state.seats[seat.index()].to_ash(card, copy);
                } else if let Some((card, copy)) = found {
                    let ctx = found_play(seat, acting, card, copy);
                    if self.equip_requirements_met(acting, card)
                        && self.payable_with_potential(&ctx, true)
                    {
                        self.action = Some(a);
                        self.equip_found_with_terms(ctx);
                        return;
                    }
                    self.state.seats[seat.index()].to_ash(card, copy);
                }
            }
            ActionKind::EquipFrom => {
                // The equipment still on the minion it was announced from
                // moves to the acting minion; one it could no longer hold
                // stays where it is.
                let acting = a.acting;
                for &id in &a.taken {
                    let c = &self.state.cards[id.index()];
                    if c.present()
                        && c.host == a.giver
                        && self.state.can_hold(acting, c.card, &[])
                        && !self.state.pinned(id)
                    {
                        let (card, mode) = (c.card, c.mode);
                        self.state.set_host(id, acting);
                        self.state.cards[id.index()].entered_action = self.state.action_serial;
                        // Equipped, it comes locked (Helicopter; LSJ
                        // 20100119).
                        if cards::lookup(card).is_some_and(|d| {
                            d.modes[mode as usize]
                                .effects
                                .contains(&Effect::EntersLocked)
                        }) {
                            self.state.cards[id.index()].locked = true;
                        }
                    }
                }
            }
            ActionKind::Card => {
                // Its cost, X read now (spec §1.7.1); unpayable, it fizzles
                // (rules-qa 3.6).
                let play = a.card.expect("action card");
                let def = cards::lookup(play.card).expect("definition");
                let mode = &def.modes[play.mode as usize];
                let target_ok = !void;
                let (x, pool, cost, once, used) = self.action_card_cost(&a, play);
                // Its conviction, named as announced: still on the acting
                // imbued (rules-qa 102.1, 48.8's declared payment).
                let conviction =
                    (cards::conviction_cost(play.card, play.mode, x) > 0).then_some(a.conviction);
                let unpaid = conviction.is_some_and(|c| {
                    !c.is_some_and(|c| {
                        let c = &self.state.cards[c.index()];
                        c.present() && c.host == Some(a.acting)
                    })
                });
                if target_ok
                    && (short
                        || self.state.minions[a.acting.index()].blood < cost
                        || self.state.seats[seat.index()].pool < pool
                        || unpaid)
                {
                    if let (Some(Some(c)), false) = (conviction, unpaid) {
                        self.burn_card_in_play(c);
                    }
                    return self.fizzle_short(a, cost, pool);
                }
                if target_ok {
                    if let Some(Some(c)) = conviction {
                        self.burn_card_in_play(c);
                    }
                    self.spend_once_cost_off(&play, once);
                    self.spend_counters(&used);
                    // Its pool cost too (Biothaumaturgic Experiment).
                    let acting = a.acting;
                    self.paying(|e| {
                        e.state.lose_blood(acting, cost);
                        a.blood_cost += cost;
                        e.state.seats[seat.index()].lose_pool(pool);
                    });
                    if let Some(i) = self
                        .state
                        .keep_spent_blood(acting, play.card, play.mode, cost)
                    {
                        self.interrupts.push(i);
                    }
                    // The last pool ousts with the card's effect (45.1).
                    a.oust_held |= pool > 0 && self.state.seats[seat.index()].pool == 0;
                }
                if let Some(&Effect::SearchEquip(equip)) = mode
                    .effects
                    .iter()
                    .find(|e| matches!(e, Effect::SearchEquip(_)))
                {
                    // Magic of the Smith: the equipment is chosen now that
                    // the action succeeded (spec §1.14.1, §3.4).
                    let acting = a.acting;
                    self.action = Some(a);
                    self.flow = Flow::LibrarySearch {
                        minion: acting,
                        equip,
                        to_hand: None,
                        free: false,
                        archetype: false,
                        hand: false,
                        in_play: &[],
                    };
                    return;
                }
                let ctx = PlayCtx { x, ..play };
                let mut in_play = None;
                if !target_ok {
                    a.outcome = Some(Outcome::Fizzled);
                }
                // Declaration-time effects (the kind, the printed stealth)
                // were read at announcement; the layers of a card put on its
                // vampire after the combat wait for it (Pillars Fall).
                let later = mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::PutOnActorIfOpposingNotReadyAfterCombat
                            | Effect::OpposingMayEndBeforeRangeTakingCard
                            | Effect::PutOnActorIfHuntSuccessful
                    )
                });
                self.card_burns = Some(Vec::new());
                for e in mode.effects.iter().filter(|_| target_ok).filter(|e| {
                    !(later && matches!(e, Effect::Layer(_)))
                        && !matches!(
                            e,
                            Effect::DeclareAction(_)
                                | Effect::AddStealth(_)
                                | Effect::StealthForClan { .. }
                                | Effect::StealthForSect { .. }
                                | Effect::StealthIfOwnTarget(_)
                                | Effect::StealthForTitled(_)
                                | Effect::IfBlocks(_)
                                | Effect::MayCancelCombatIfBlocked { .. }
                                | Effect::PoolIfSuccessful(_)
                                | Effect::EnterCombatWithTarget
                                | Effect::EnterCombatWithRandomPreyMonster
                                | Effect::InResultingCombat(_)
                                | Effect::TargetActsInCombat
                                | Effect::Frenzy
                                | Effect::StillYours
                                | Effect::TitledCannotBlock
                                | Effect::TargetCannotBlock
                                | Effect::UnlockActor
                                | Effect::HuntAction
                                | Effect::HuntAt(_)
                                | Effect::BloodHuntIfHuntSuccessful
                                | Effect::CoagulateFromPicks { .. }
                                | Effect::UnlockAtEndIfReady
                                | Effect::BleedPoolCap(_)
                                | Effect::BurnPoolAtEndIfNotReady(_)
                                | Effect::TauntCombat(_)
                                | Effect::AshCardOfToHand(_)
                                | Effect::AshCardOfToLibraryTop(_)
                                | Effect::CorruptTargetMayStealAtCapacity
                                | Effect::PutOnActorIfHuntSuccessful
                                | Effect::UnlockActorIfHuntSuccessful
                                | Effect::ExchangeHandForAsh(_)
                                | Effect::UnlockForBloodIfSuccessful(_)
                                | Effect::SearchToHand { .. }
                                | Effect::AshEquipmentToActor
                        )
                }) {
                    self.apply_card_effect(*e, &ctx, &mut in_play);
                }
                if target_ok
                    && mode
                        .effects
                        .contains(&Effect::CorruptTargetMayStealAtCapacity)
                {
                    self.corrupt_may_steal(seat, ctx.target.minion());
                }
                // An equipment named by the card paid down to 0 pool (Anonymous
                // Freight): no play resolves to oust its Methuselah.
                let seat_now = &self.state.seats[seat.index()];
                if seat_now.pool <= 0 && !seat_now.ousted {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
                let burns = self.card_burns.take().unwrap_or_default();
                if a.directed_seat(&self.state).is_some() {
                    a.burned_owners.extend(burns);
                }
                if target_ok
                    && mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::AshCardOfToHand(_)))
                {
                    self.ash_named_to_hand(a.seat, a.ash_named);
                }
                if let (true, Some(named)) = (target_ok, a.exchange) {
                    self.exchange_named(a.seat, named);
                }
                // "This Ahrimane may burn 1 blood to unlock at the end of
                // the action" (Ahrimane Protectorate): offered after
                // resolution.
                if let (true, Some(n)) = (
                    target_ok,
                    mode.effects.iter().find_map(|e| match e {
                        Effect::UnlockForBloodIfSuccessful(n) => Some(*n),
                        _ => None,
                    }),
                ) {
                    a.after_resolution_unlocks.push((a.acting, n));
                }
                if target_ok
                    && mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::AshCardOfToLibraryTop(_)))
                {
                    let s = &mut self.state.seats[a.seat.index()];
                    if let Some(i) = a.ash_named.and_then(|n| s.ash.iter().position(|&x| x == n)) {
                        let (card, copy) = s.ash.take(i);
                        s.library.put(card, copy);
                    }
                }
                // In play now, before any combat the action begins
                // (Clandestine Contract).
                a.card_entered_play = in_play.is_some();
                if let Some(id) = in_play {
                    self.enter_library_contest(id);
                }
                if target_ok && mode.effects.contains(&Effect::UnlockAtEndIfReady) {
                    a.unlock_at_end = true;
                }
                // Coagulated Entity: the chosen move 1 blood each before the
                // combat, or the action is canceled (rules-qa 68.6).
                let mut coagulated = None;
                if let Some(prevent) = mode.effects.iter().find_map(|e| match e {
                    Effect::CoagulateFromPicks { prevent } => Some(*prevent),
                    _ => None,
                }) {
                    let picks: Vec<MinionId> = ctx.picks.iter().flatten().copied().collect();
                    let x = picks.len() as u8;
                    if target_ok
                        && picks.iter().all(|m| {
                            let v = &self.state.minions[m.index()];
                            v.ready() && v.blood > 0
                        })
                    {
                        for m in &picks {
                            self.state.burn_blood(*m, 1);
                        }
                        self.state.action_capacity = Some((a.acting, x));
                        let b = self.state.minions[a.acting.index()].blood + x;
                        self.state.set_blood(a.acting, b);
                        a.strength_bonus += x;
                        coagulated = Some(if prevent { x } else { 0 });
                    } else {
                        a.canceled = true;
                    }
                }
                let target_ok = target_ok && !a.canceled;
                // "Hunt at +n hunt" (Abactor): 1 + n blood, hunt bonuses
                // included (rules-qa 59.1); none once its target is lost
                // (Soul Feasting's wraith; rules-qa 117.3).
                if let (true, Some(n)) = (
                    target_ok,
                    mode.effects.iter().find_map(|e| match e {
                        Effect::HuntAt(n) => Some(*n),
                        _ => None,
                    }),
                ) {
                    let acting = a.acting;
                    let n = self.state.hunt_amount(acting, 1 + n);
                    (a.hunt_successful, a.hunt_blood) = self.hunt_gain_blood(acting, n);
                    if a.hunt_successful {
                        self.action = Some(a);
                        self.successful_hunt_riders(acting);
                        a = self.action.take().expect("action context");
                    }
                }
                // Earth-Feeder: on the hunter once its hunt succeeded, the
                // mode's layers with it; a second not put on (rules-qa 99.2).
                if a.hunt_successful
                    && mode.effects.contains(&Effect::PutOnActorIfHuntSuccessful)
                    && self.state.minions[a.acting.index()].present()
                {
                    let placed = self.place_now(
                        CardInPlay {
                            by: Some(a.acting),
                            ..CardInPlay::entering(
                                ctx.card,
                                *ctx.copy,
                                seat,
                                Some(a.acting),
                                ctx.mode,
                            )
                        },
                        crate::plays::ModeLayers::Push,
                        true,
                    );
                    a.card_entered_play |= placed.is_some();
                }
                if a.hunt_successful
                    && mode.effects.contains(&Effect::UnlockActorIfHuntSuccessful)
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // The effects ousted the acting Methuselah (Rewilding on
                // their own location): the action ends with them.
                if self.state.seats[seat.index()].ousted {
                    self.action = Some(a);
                    self.acting_seat_ousted();
                    return;
                }
                // Taunt the Caged Beast [ANI]: the chosen vampires, both
                // still ready, the prey's first (LSJ 20070319).
                if let Some(n) = mode.effects.iter().find_map(|e| match e {
                    Effect::TauntCombat(n) => Some(*n),
                    _ => None,
                }) {
                    if let (true, Target::Minion(p), Some(q)) =
                        (target_ok, ctx.target, ctx.picks[0])
                    {
                        let ready = |m: MinionId| self.state.minions[m.index()].ready();
                        if ready(p) && ready(q) && self.state.may_rush(p, q) {
                            self.action = Some(a);
                            if self.start_combat_at_resolution(p, q) {
                                self.combat.as_mut().expect("combat").one_ready_gains =
                                    Some((n, ctx.source()));
                            }
                            return;
                        }
                    }
                }
                // "Enter combat with a minion": the combat is the
                // resolution, the action successful after it (rules-qa 17.3).
                if target_ok && mode.effects.contains(&Effect::EnterCombatWithTarget) {
                    let t = ctx.target.minion();
                    if self.state.minions[a.acting.index()].ready()
                        && !self.state.sworn_apart(a.acting, t)
                        && !self.state.barred_from_new_combat(t)
                    {
                        let acting = a.acting;
                        let tags = crate::combat::played_tags(&ctx);
                        let riders: Vec<Rider> = mode
                            .effects
                            .iter()
                            .filter_map(|e| match e {
                                Effect::InResultingCombat(r) => Some((acting, *r, tags)),
                                _ => None,
                            })
                            .collect();
                        self.action = Some(a);
                        if self.release_held_oust() {
                            return;
                        }
                        if mode.effects.contains(&Effect::TargetActsInCombat) {
                            // Deep Song [ANI]: locked as the combat begins
                            // (ANK 20200702), and "considered the acting
                            // minion during that combat".
                            self.state.minions[t.index()].locked = true;
                            self.start_combat_at_resolution(t, acting);
                        } else {
                            self.start_combat_at_resolution(acting, t);
                        }
                        // Coagulated Entity [SAN]: up to X damage it may
                        // prevent in that combat.
                        if let (Some(x), Some(c)) =
                            (coagulated.filter(|&x| x > 0), self.combat.as_mut())
                        {
                            if let Some(i) = c.side_of_minion(acting) {
                                c.sides[i].combat_prevents += x;
                            }
                        }
                        // At the end of that combat: Abuse of Power's pool
                        // burn, Pillars Fall put on the acting vampire.
                        let c = self.combat.as_mut().expect("combat");
                        for e in mode.effects {
                            match *e {
                                Effect::OpposingBurnsPoolIfOneReadyAfterCombat(n) => {
                                    let card = crate::notes::Source::Played {
                                        card: ctx.card,
                                        copy: *ctx.copy,
                                    };
                                    c.one_ready_burn = Some((n, card));
                                }
                                Effect::PutOnActorIfOpposingNotReadyAfterCombat => {
                                    c.put_if_opposing_down =
                                        Some(crate::combat::Held::from_play(&ctx, acting, 0));
                                }
                                Effect::OpposingMayEndBeforeRangeTakingCard => {
                                    if let Some(i) = c.side_of_minion(t) {
                                        c.sides[i].end_option =
                                            Some(crate::combat::Held::from_play(&ctx, t, 0));
                                    }
                                }
                                _ => {}
                            }
                        }
                        self.combat_riders(&riders);
                        return;
                    }
                }
                // "Choose a monster controlled by your prey at random. This
                // imbued enters combat with the chosen monster" (Muse of
                // Flame): chosen as the action succeeds, the imbued still
                // ready.
                if target_ok
                    && mode
                        .effects
                        .contains(&Effect::EnterCombatWithRandomPreyMonster)
                {
                    let Target::Seat(prey) = ctx.target else {
                        unreachable!("a random prey monster without its seat");
                    };
                    let monsters: Vec<MinionId> = self
                        .state
                        .minions_of(prey)
                        // Torpid ones too (D28).
                        .filter(|&m| {
                            self.state.minions[m.index()].present() && self.state.is_monster(m)
                        })
                        .collect();
                    if !monsters.is_empty() && self.state.minions[a.acting.index()].ready() {
                        let t = monsters[self.rng.below(monsters.len())];
                        let acting = a.acting;
                        self.action = Some(a);
                        self.start_combat_at_resolution(acting, t);
                        return;
                    }
                }
                // Kiss of Lachesis [TEM]: from its player's own ash heap, half
                // the cost, its reductions offered on it (rules-qa 36.5,
                // 41.13).
                if target_ok && mode.effects.contains(&Effect::AshEquipmentToActor) {
                    if let Some(found) = self.ash_equipment_to_actor(&ctx) {
                        self.action = Some(a);
                        self.equip_found_with_terms(found);
                        return;
                    }
                }
                // An action card's search to hand: the search as the action
                // succeeds, as a granted action's.
                if let (true, Some((filter, shown))) = (
                    target_ok,
                    mode.effects.iter().find_map(|e| match *e {
                        Effect::SearchToHand { filter, shown } => Some((filter, shown)),
                        _ => None,
                    }),
                ) {
                    let acting = a.acting;
                    self.action = Some(a);
                    self.flow = Flow::LibrarySearch {
                        minion: acting,
                        equip: &[],
                        to_hand: Some((filter, shown)),
                        free: false,
                        archetype: false,
                        hand: false,
                        in_play: &[],
                    };
                    return;
                }
                // A hunt action card is the hunt a vampire must take.
                if a.card_hunt {
                    self.state.minions[a.acting.index()].must_hunt = false;
                }
                // "Unlock them" (Khabar: Glory): after the card's effects.
                if target_ok
                    && mode.effects.contains(&Effect::UnlockActor)
                    && !a.no_unlock
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // Abactor's blood hunt: after a successful hunt, at capacity
                // too (LSJ 20090411; rules-qa 63.2 superseded), inside the
                // resolution (LSJ 20100112), no diablerie (LSJ 20090724).
                if mode.effects.contains(&Effect::BloodHuntIfHuntSuccessful)
                    && a.hunt_successful
                    && self.state.minions[a.acting.index()].present()
                    && !self.state.blood_hunt_barred(a.acting)
                {
                    let acting = a.acting;
                    self.action = Some(a);
                    if self.release_held_oust() {
                        return;
                    }
                    self.start_referendum(RefKind::BloodHunt { diablerist: acting }, seat, None);
                    return;
                }
            }
            ActionKind::BurnCard => {
                // The granted action's printed cost (Powerbase: Munich's
                // blood), paid now; unpayable, it fizzles (rules-qa 3.6).
                let (cost, blood) = self.granted_cost(&a);
                let src = a.source.expect("source").card();
                // Shatter the Gate: the Edge burned as it resolves.
                let edge = self.granted_effects(&a).contains(&Effect::BurnEdge);
                if short
                    || self.state.seats[seat.index()].pool < cost as i32
                    || self.state.minions[a.acting.index()].blood < blood
                {
                    return self.fizzle_short(a, blood, cost as i32);
                }
                let acting = a.acting;
                self.paying(|e| {
                    e.state.lose_blood(acting, blood);
                    e.state.seats[seat.index()].lose_pool(cost as i32);
                });
                if edge {
                    self.lose_edge(seat);
                }
                a.blood_cost += blood;
                // An ally pays life, its last burning it (Shadowed Eyes
                // [AUS]; rules-qa 73.5).
                if blood > 0
                    && self.state.minions[acting.index()].is_ally()
                    && self.state.minions[acting.index()].blood == 0
                {
                    self.lifeless(acting);
                }
                let host = self.state.cards[src.index()].host;
                let effects = self.granted_effects(&a);
                // Blood Clots [QUI]: its host's, read before it burns.
                let host_loss: u8 = effects
                    .iter()
                    .map(|e| match e {
                        Effect::BurnedCardHostLosesBloodOrLife(n) => *n,
                        _ => 0,
                    })
                    .sum();
                if let Some(h) =
                    host.filter(|h| host_loss > 0 && self.state.minions[h.index()].present())
                {
                    if self.state.burn_blood_or_life(h, host_loss) {
                        self.lifeless(h);
                    }
                }
                // Pulled Fangs: burned by the second such action,
                // whoever takes them (ANK 20170202-2).
                let at = effects.iter().find_map(|e| match e {
                    Effect::BurnSelfAtCounters(n) => Some(*n),
                    _ => None,
                });
                if effects.contains(&Effect::ShuffleSourceIntoLibrary) {
                    self.shuffle_into_library(src);
                } else if let Some(n) = at {
                    let add: u8 = effects
                        .iter()
                        .map(|e| match e {
                            Effect::AddCounter(k) => *k,
                            _ => 0,
                        })
                        .sum();
                    let c = &mut self.state.cards[src.index()];
                    c.counters += add;
                    if c.counters >= n {
                        self.burn_card_in_play(src);
                    }
                } else {
                    // Another Methuselah's vampire burning a location by its
                    // text: Guardian Ghoul's (rules-qa 128.43).
                    self.burn_location_by(src, a.seat);
                }
                // Burden the Mind: "burn this card and unlock".
                if effects.contains(&Effect::UnlockActor)
                    && !a.no_unlock
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // The Path of Bone: its burner, a vampire, damaged.
                // Lunatic Eruption [DEM]: its burner, ally or vampire.
                // Masai Blood Milk: its lasting strength, the card gone (D33).
                for e in effects {
                    match *e {
                        Effect::ActorLasting(l, until)
                            if self.state.minions[a.acting.index()].present() =>
                        {
                            self.state.minions[a.acting.index()]
                                .timed
                                .push((l, until, seat))
                        }
                        Effect::ActingVampireTakesDamage(n)
                            if self.state.minions[a.acting.index()].is_vampire() =>
                        {
                            self.damage_out_of_combat(a.acting, n, false)
                        }
                        Effect::ActingMinionTakesDamage(n)
                            if self.state.minions[a.acting.index()].present() =>
                        {
                            self.damage_out_of_combat(a.acting, n, false)
                        }
                        _ => {}
                    }
                }
                for e in effects {
                    if let (Effect::LockHostSkipNextUnlock(who), Some(h)) = (e, host) {
                        // Stolen Police Cruiser: "this Anarch is locked
                        // and does not unlock as normal during their
                        // next unlock phase".
                        if self.state.minions[h.index()].present() && who.is(&self.state, h) {
                            let v = &mut self.state.minions[h.index()];
                            v.locked = true;
                            v.skip_unlock = true;
                        }
                    }
                }
                if self.state.seats[seat.index()].pool == 0 {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
            }
            // Still in play, the card is the acting Methuselah's.
            ActionKind::StealCard => {
                let src = a.source.expect("source").card();
                // An equipment moves to the acting minion (Shaal
                // Fragment; Saankaláxt's steal).
                if self.state.cards[src.index()].host.is_some() {
                    self.state.set_host(src, a.acting);
                } else {
                    self.give_card_control(src, seat);
                }
            }
            ActionKind::Ability => {
                let effects = self.granted_effects(&a);
                if void {
                    // Tye Cooper: a fizzle is a success, its ash card still
                    // fetched (owner, 2026-10-17; rules-qa 78.38).
                    for e in effects {
                        if let Effect::AshCardToHandOnSuccess(of) = *e {
                            a.ash_to_hand_on_name = true;
                            self.interrupts
                                .push(crate::draws::Interrupt::NameOwnAshCard {
                                    seat,
                                    of,
                                    upto: false,
                                });
                        }
                        // Respire's "if this action is successful" gain
                        // likewise (rules-qa 56.1, 78.38).
                        if *e == Effect::ActingGainsConviction {
                            self.interrupts
                                .push(crate::draws::Interrupt::GainConviction {
                                    seat,
                                    minion: a.acting,
                                    library: false,
                                });
                        }
                    }
                    return self.fizzle(a);
                }
                let counters = match a.source {
                    Some(cards::AbilitySource::Card(c)) => self.state.cards[c.index()].counters,
                    _ => 0,
                };
                let (blood, pool) = effects.iter().fold((0u8, 0u8), |(b, p), e| match e {
                    // An ally's action "that costs 1 life" (Rotting
                    // Behemoth): its life is its blood.
                    Effect::PayBlood(n) | Effect::PayLife(n) => (b + n, p),
                    Effect::PayBloodPerCounter => (b + counters, p),
                    Effect::PayPool(n) => (b, p + n),
                    _ => (b, p),
                });
                let acting = a.acting;
                // The conviction named: still on the acting imbued, or the
                // action fizzles (rules-qa 48.8's declared payment).
                let conviction = effects
                    .contains(&Effect::PayConviction)
                    .then_some(a.conviction);
                let unpaid = conviction.is_some_and(|c| {
                    !c.is_some_and(|c| {
                        let c = &self.state.cards[c.index()];
                        c.present() && c.host == Some(acting)
                    })
                });
                // "Discard a master card to have Talbot …": the action's
                // cost, discarded as it resolves (rules-digest D20; rules-qa
                // 59.1), as many as there are when short (117.2).
                let terms = match (a.source, a.ability) {
                    (Some(src), Some(ab)) => src.mode(&self.state, ab).terms,
                    _ => None,
                };
                let discard = match terms {
                    Some(cards::Terms::Discard { n, of }) => {
                        Some((n, of, self.state.hand_picks(seat, of).len()))
                    }
                    _ => None,
                };
                let discard_now = |e: &mut Self| {
                    if let Some((n, of, have)) = discard {
                        let left = n.min(have.min(u8::MAX as usize) as u8);
                        if left > 0 {
                            e.interrupts.push(crate::draws::Interrupt::DiscardChosen {
                                seat,
                                left,
                                done: 0,
                                of: Some(of),
                                optional: false,
                                hold: false,
                            });
                        }
                    }
                };
                if short
                    || self.state.minions[acting.index()].blood < blood
                    || self.state.seats[seat.index()].pool < pool as i32
                    || unpaid
                    || discard.is_some_and(|(n, _, have)| have < n as usize)
                {
                    if let (Some(Some(c)), false) = (conviction, unpaid) {
                        self.burn_card_in_play(c);
                    }
                    discard_now(self);
                    return self.fizzle_short(a, blood, i32::from(pool));
                }
                discard_now(self);
                if let Some(Some(c)) = conviction {
                    self.burn_card_in_play(c);
                }
                self.paying(|e| e.state.lose_blood(acting, blood));
                a.blood_cost += blood;
                // An ally paying its last life burns: the action still
                // resolves, a combat it would enter ends at once (LSJ
                // 20080512).
                if blood > 0
                    && self.state.minions[acting.index()].is_ally()
                    && self.state.minions[acting.index()].blood == 0
                {
                    self.lifeless(acting);
                }
                self.paying(|e| e.state.seats[seat.index()].lose_pool(pool as i32));
                // The last pool ousts with the ability's effect (45.1).
                a.oust_held |= pool > 0 && self.state.seats[seat.index()].pool == 0;
                let src = a.source.expect("source");
                let (target, exchange) = (a.target, a.exchange);
                let card = match src {
                    cards::AbilitySource::Card(c) => self.state.cards[c.index()].card,
                    cards::AbilitySource::Vampire(_) => u16::MAX,
                };
                let ability = a.ability.expect("ability");
                let mut ctx = PlayCtx::new(seat, card, ability, Some(acting), target, 0);
                // Augustus Giovanni: the vampire named as announced.
                ctx.ash = a.ash_vampire_named.map(|c| (seat, c));
                let named_discipline = a.named_discipline;
                self.action = Some(a);
                for e in effects {
                    let how = e.granted();
                    match how
                        .unwrap_or_else(|| unreachable!("not a granted action's effect: {e:?}"))
                    {
                        Granted::Passed => {}
                        // Mary Anne Blaire: the vampire named, if still
                        // there.
                        Granted::Shared
                            if matches!(
                                e,
                                Effect::BloodToUncontrolledTarget(_)
                                    | Effect::LockHeldForUncontrolledBloodX(_)
                            ) && !self.uncontrolled_target_left(&ctx) => {}
                        // The target re-checked above, as a card's (Mylan
                        // Horseed, Victoria Ash: a locked target's lock a
                        // no-op, rules-qa 57.10; Le Dinh Tho, PIB 20121031).
                        Granted::Shared => self.apply_shared_effect(*e, &ctx, By::Ability(src)),
                        Granted::Play => self.apply_card_effect(*e, &ctx, &mut None),
                        Granted::Own => match *e {
                            // "Add 1 counter to this card" (The Gate of
                            // Acheron): the card granting the action, still in
                            // play.
                            Effect::AddCounter(n) => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    self.state.cards[c.index()].counters += n;
                                }
                            }
                            Effect::GreatBeastAtEleven => {
                                let c = src.card();
                                self.great_beast_at_eleven(c);
                            }
                            Effect::RemoveAllSourceCounters => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    self.state.cards[c.index()].counters = 0;
                                }
                            }
                            // Powerbase: Chicago: to the acting minion's
                            // controller.
                            Effect::CountersToPool => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    let n =
                                        std::mem::take(&mut self.state.cards[c.index()].counters);
                                    self.state.gain_pool(seat, n as i32);
                                    // Powerbase: New York: "when the last
                                    // blood counter on it is removed".
                                    if n > 0 {
                                        self.note_emptied(c, seat);
                                        self.burn_if_emptied(c);
                                    }
                                }
                            }
                            Effect::SearchToHand { filter, shown } => {
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip: &[],
                                    to_hand: Some((filter, shown)),
                                    free: false,
                                    archetype: false,
                                    hand: false,
                                    in_play: &[],
                                };
                                return;
                            }
                            // The named cards, if both are still where they
                            // were.
                            Effect::ExchangeHandForAsh(_) => {
                                self.exchange_named(seat, exchange.expect("named cards"))
                            }
                            // The ally named as the action was declared, if
                            // still there; gone: no effect (as Psychophagia's,
                            // rules-qa 32.12).
                            Effect::AllyFromAshLocked(_) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                if let Some(card) =
                                    named.filter(|c| self.state.seats[seat.index()].ash.contains(c))
                                {
                                    self.raise_ash_ally(seat, card, true);
                                }
                            }
                            // Patrizia Giovanni: the retainer named, still
                            // in the ash heap and employable, paid and
                            // employed; gone, no effect (LSJ 20010627).
                            Effect::EmployFromOwnAsh(of) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                let acting = self.action.as_ref().map(|a| a.acting);
                                if let (Some(card), Some(m)) = (named, acting) {
                                    self.employ_from_ash(seat, m, card, of);
                                }
                            }
                            // Gone by now, nothing (the action fizzled).
                            Effect::RaiseAshMinionRepresented(of) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_minion_named);
                                if let Some((from, card, crypt)) = named {
                                    let heap = &mut self.state.seats[from.index()];
                                    let pile = if crypt {
                                        &mut heap.ash_crypt
                                    } else {
                                        &mut heap.ash
                                    };
                                    if let Some(i) = pile.iter().position(|&c| c == card) {
                                        let (card, copy) = pile.take(i);
                                        heap.unmark_burned(copy);
                                        heap.burned_allies.0.retain(|&c| c != copy);
                                        self.raise_represented(
                                            seat,
                                            card,
                                            crypt,
                                            from,
                                            crate::copies::Untracked(copy),
                                            of,
                                        );
                                    }
                                }
                            }
                            Effect::AshVampireToUncontrolled => {
                                let named = self.action.as_ref().and_then(|a| a.ash_vampire_named);
                                let s = &mut self.state.seats[seat.index()];
                                if let Some(i) = named
                                    .and_then(|card| s.ash_crypt.iter().position(|&c| c == card))
                                {
                                    let (card, copy) = s.ash_crypt.take(i);
                                    s.uncontrolled.push(crate::state::UncontrolledSlot {
                                        card,
                                        copy: crate::copies::Untracked(copy),
                                        counters: 0,
                                        banished: None,
                                    });
                                }
                            }
                            // Both still ready (the target was re-checked
                            // above).
                            Effect::EnterCombatWithTarget => {
                                let t = target.minion();
                                if self.state.minions[acting.index()].ready() {
                                    // "If that action is successful, she gets
                                    // an optional maneuver in the first round
                                    // of the resulting combat" (Massassi).
                                    let tags = self.in_play_tags(src);
                                    let riders: Vec<Rider> = effects
                                        .iter()
                                        .filter_map(|e| match e {
                                            Effect::InResultingCombat(r) => {
                                                Some((acting, *r, tags))
                                            }
                                            _ => None,
                                        })
                                        .collect();
                                    if self.start_combat_at_resolution(acting, t) {
                                        self.combat_riders(&riders);
                                    }
                                    return;
                                }
                            }
                            // Remover: an ally's own card is the ally, its
                            // lock its body's.
                            Effect::LockTargetCard => {
                                let c = target.card();
                                if self.state.cards[c.index()].present() {
                                    self.lock_card(c);
                                }
                            }
                            // Still one it could hold (re-checked above).
                            Effect::StealTargetCard => {
                                let c = target.card();
                                if !self.state.contests_itself(c, seat) {
                                    self.state.take_card(c, acting);
                                }
                            }
                            // The equipment still on a torpid vampire, the
                            // holder chosen as the action was announced still
                            // a ready minion of the player able to hold it
                            // (Arcane Appraiser; rules-digest D1).
                            Effect::TargetCardToChosen(kind) => {
                                let c = target.card();
                                let holder = self.action.as_ref().and_then(|a| a.holder);
                                let st = &self.state;
                                if let Some(h) = holder.filter(|&h| {
                                    let v = &st.minions[h.index()];
                                    kind.admits(v)
                                        && v.owner == seat
                                        && st.can_hold(h, st.cards[c.index()].card, &[])
                                }) {
                                    self.move_card_onto(c, h);
                                }
                            }
                            // Goth Band: the counter still there, the
                            // destination still the player's with room (D1).
                            Effect::MoveTargetCounterToChosen(filter) => {
                                let c = target.card();
                                let to = self.action.as_ref().and_then(|a| a.counter_to);
                                if let Some(to) = to.filter(|&to| {
                                    self.counter_destinations(seat, filter).contains(&to)
                                }) {
                                    if self.state.cards[c.index()].counters > 0 {
                                        self.state.cards[c.index()].counters -= 1;
                                        self.state.cards[to.index()].counters += 1;
                                        self.note_emptied(c, seat);
                                        self.burn_if_emptied(c);
                                    }
                                }
                            }
                            // Still contested (re-checked above).
                            Effect::TargetYieldsTitle => {
                                let t = target.minion();
                                self.yield_title(t);
                            }
                            // The card still in play, the target still a
                            // vampire in play (re-checked above).
                            Effect::MoveSourceToTarget => {
                                self.move_source_card(src.card(), target.minion())
                            }
                            // The card and its actor still in play.
                            Effect::MoveSourceToActor => {
                                if self.state.minions[acting.index()].present() {
                                    self.move_source_card(src.card(), acting)
                                }
                            }
                            // Rise of the Nephtali: no contest with a younger
                            // vampire — the younger one yields at once.
                            Effect::GainLiaison => {
                                let t = crate::crypt::Title::Independent {
                                    name: "Liaison",
                                    votes: 4,
                                };
                                let holder = (0..self.state.minions.len())
                                    .map(|i| MinionId(i as u32))
                                    .find(|&h| {
                                        h != acting
                                            && self.state.minions[h.index()].in_play
                                            && self.state.claimed_title(h) == t
                                    });
                                let gains = match holder {
                                    Some(h)
                                        if self.state.younger_by(
                                            h,
                                            acting,
                                            self.state.minions[acting.index()].owner,
                                        ) =>
                                    {
                                        self.state.minions[h.index()].granted_title = None;
                                        true
                                    }
                                    Some(_) => false,
                                    None => true,
                                };
                                if gains && self.state.minions[acting.index()].in_play {
                                    self.gain_title(acting, t, None);
                                    self.release_held(Release::Liaison);
                                }
                            }
                            // Nephandus: "to gain 1 life", over his starting
                            // life too (ANK 20171109).
                            Effect::AddHostBlood(n) => {
                                let b = self.state.minions[acting.index()].blood + n;
                                self.state.set_blood(acting, b);
                            }
                            // The Sargon Fragment: any copy of the named card
                            // (LSJ 20050228), the Fragment still on the acting
                            // vampire — else no effect (RTR 19960221).
                            Effect::AshCardToHandNamed => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                let c = src.card();
                                let on = self.state.cards[c.index()].present()
                                    && self.state.cards[c.index()].host == Some(acting);
                                let s = &mut self.state.seats[seat.index()];
                                if let (true, Some(i)) =
                                    (on, named.and_then(|n| s.ash.iter().position(|&x| x == n)))
                                {
                                    let (card, copy) = s.ash.take(i);
                                    s.hand.put(card, copy);
                                }
                            }
                            // Drozodny: a copy of the named card still in the
                            // ash heap (discard down afterward: the hand
                            // settles once the action is over).
                            Effect::AshCardOfToHand(_) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                self.ash_named_to_hand(seat, named);
                            }
                            Effect::AshCardToHandOnSuccess(of) => {
                                if let Some(a) = self.action.as_mut() {
                                    a.ash_to_hand_on_name = true;
                                }
                                self.interrupts
                                    .push(crate::draws::Interrupt::NameOwnAshCard {
                                        seat,
                                        of,
                                        upto: false,
                                    });
                            }
                            // Malgorzata: both vampires still where they were
                            // named.
                            Effect::RemoveUncontrolledForBlood(n) => {
                                let named = self.action.as_ref().and_then(|a| a.uncontrolled_named);
                                let slots = &self.state.seats[seat.index()].uncontrolled;
                                if let (Some((i, card)), Target::Uncontrolled(t)) = (named, target)
                                {
                                    let (i, t) = (i as usize, t as usize);
                                    if i < slots.len() && t < slots.len() && slots[i].card == card {
                                        let gone = self.burn_slot(seat, i);
                                        let s = &mut self.state.seats[seat.index()];
                                        s.removed_crypt.put(gone.card, *gone.copy);
                                        let t = if t > i { t - 1 } else { t };
                                        self.state.add_uncontrolled_blood(seat, t, n);
                                    }
                                }
                            }
                            // Kaymakli Fragment: drawn now, the hand discarded
                            // down as it settles.
                            Effect::DrawThenDiscardDown(n) => {
                                for _ in 0..n {
                                    let s = &mut self.state.seats[seat.index()];
                                    if let Some((c, copy)) = s.library.take_top() {
                                        s.hand.put(c, copy);
                                        self.offer_redraw(seat, c);
                                    }
                                }
                            }
                            Effect::DrawUpToThenDiscardDown(max) => {
                                self.interrupts
                                    .push(crate::draws::Interrupt::DrawUpTo { seat, max });
                            }
                            Effect::PreyAshPairHunt(bonus) => {
                                let prey = self.state.prey(seat);
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                let ps = &mut self.state.seats[prey.index()];
                                let pair = named
                                    .filter(|&c| ps.ash.iter().filter(|&&x| x == c).count() >= 2);
                                let card = pair.expect("the pair read before the cost");
                                for _ in 0..2 {
                                    let i = ps.ash.iter().position(|&x| x == card).expect("copy");
                                    let (_, copy) = ps.ash.take(i);
                                    ps.removed.put(card, copy);
                                }
                                let n = self.state.hunt_amount(acting, 1 + bonus);
                                let successful = self.hunt_gain(acting, n);
                                if let Some(a) = self.action.as_mut() {
                                    a.hunt_successful = successful;
                                }
                                if successful {
                                    self.successful_hunt_riders(acting);
                                }
                            }
                            // Heartrender: the target burned, the ally out of
                            // the game (rules-qa 55.4).
                            // Hexaped: a counter naming its recruiter, the
                            // ally then out of the game.
                            Effect::LinkCounterToTargetSeat => {
                                let by = self.state.cards[src.card().index()].by;
                                if let (Some(by), Target::Seat(t)) = (by, target) {
                                    self.state.seats[t.index()].links.0.push(by);
                                }
                            }
                            Effect::RemoveHostFromGame => {
                                let h = self.state.cards[src.card().index()].bearer();
                                if let Some(h) = h.filter(|h| self.state.minions[h.index()].in_play)
                                {
                                    self.remove_from_game(h);
                                }
                            }
                            Effect::RemoveActorToBurnTarget => {
                                match target {
                                    Target::Minion(t) => self.burn_minion(t),
                                    Target::Card(c) => self.burn_card_in_play(c),
                                    _ => {}
                                }
                                if self.state.minions[acting.index()].in_play {
                                    self.remove_from_game(acting);
                                }
                            }
                            Effect::PaidConvictionToTarget => {
                                let paid = self.action.as_ref().and_then(|a| a.conviction);
                                if let (Some(c), Target::Minion(t)) = (paid, target) {
                                    let card = self.state.cards[c.index()].card;
                                    let ash = &self.state.seats[seat.index()].ash;
                                    let k = ash.iter().rposition(|&x| x == card);
                                    let v = &self.state.minions[t.index()];
                                    if let Some(k) = k.filter(|_| v.present() && v.is_imbued()) {
                                        let (_, copy) = self.state.seats[seat.index()].ash.take(k);
                                        self.gain_conviction(t, card, copy, seat);
                                    }
                                }
                            }
                            Effect::ActingGainsConviction => {
                                self.interrupts
                                    .push(crate::draws::Interrupt::GainConviction {
                                        seat,
                                        minion: acting,
                                        library: false,
                                    });
                            }
                            Effect::ReorderTop { n, unlock } => {
                                if unlock {
                                    self.effect_unlock(acting);
                                }
                                let total =
                                    (n as usize).min(self.state.seats[seat.index()].library.len());
                                if total > 1 {
                                    self.interrupts.push(crate::draws::Interrupt::Reorder {
                                        seat,
                                        total: total as u8,
                                        placed: 0,
                                    });
                                }
                            }
                            // Michael Harris: the equipment is chosen now that
                            // the action succeeded (as Magic of the Smith). Raw
                            // Recruit: the card a Gargoyle, its vampire gone.
                            Effect::HeldVampireBecomesGargoyle => {
                                self.recruit_gargoyle(src.card(), acting);
                            }
                            // Legion: the fledgling, the hand discarded after.
                            Effect::FledglingFromNamedMaster => {
                                let named = self.action.as_ref().and_then(|a| a.named_master);
                                self.fledgling_from_named_master(seat, acting, named);
                            }
                            Effect::SearchDisciplineMasterOntoActor(named) => {
                                self.interrupts
                                    .push(crate::draws::Interrupt::DisciplineSearch {
                                        seat,
                                        minion: acting,
                                        named,
                                        left: 1,
                                        entering: false,
                                        hand_or_burn: false,
                                        no_hand: false,
                                        library_only: false,
                                        by_card: true,
                                    });
                            }
                            Effect::SearchPutInPlayPaid(filters) => {
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip: &[],
                                    to_hand: None,
                                    free: false,
                                    archetype: false,
                                    hand: false,
                                    in_play: filters,
                                };
                                return;
                            }
                            Effect::SearchArchetypeOntoActor => {
                                self.state.gain_blood(acting, 1);
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip: &[],
                                    to_hand: None,
                                    free: false,
                                    archetype: true,
                                    hand: false,
                                    in_play: &[],
                                };
                                return;
                            }
                            Effect::SearchEquipForTarget => {
                                self.flow = Flow::LibrarySearch {
                                    minion: target.minion(),
                                    equip: &[],
                                    to_hand: None,
                                    free: false,
                                    archetype: false,
                                    hand: true,
                                    in_play: &[],
                                };
                                return;
                            }
                            Effect::SearchEquip(equip) | Effect::SearchEquipFree(equip) => {
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip,
                                    to_hand: None,
                                    free: matches!(e, Effect::SearchEquipFree(_)),
                                    archetype: false,
                                    hand: false,
                                    in_play: &[],
                                };
                                return;
                            }
                            // Whose counter, if several Methuselahs' are on it:
                            // the acting Methuselah's choice.
                            Effect::BurnCorruptionFromTarget => {
                                let t = target.minion();
                                let v = &self.state.minions[t.index()];
                                if let [(owner, _)] = v.corruption[..] {
                                    self.state.burn_corruption(t, owner, 1, seat);
                                } else {
                                    self.interrupts.push(
                                        crate::draws::Interrupt::CorruptionOwner {
                                            seat,
                                            minion: t,
                                        },
                                    );
                                }
                            }
                            // Imogen: the named card still in the heap and a
                            // card in the hand, else nothing.
                            Effect::ExchangeRandomHandForNamedAsh => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                if let (Target::Seat(of), Some(card)) = (target, named) {
                                    let s = &mut self.state.seats[of.index()];
                                    let at = s.ash.iter().rposition(|&c| c == card);
                                    if let (Some(at), false) = (at, s.hand.is_empty()) {
                                        let i = self.rng.below(s.hand.len());
                                        let (h, hc) = s.hand.take(i);
                                        let (a, ac) = s.ash.take(at);
                                        s.to_ash(h, hc);
                                        s.hand.put(a, ac);
                                    }
                                }
                            }
                            Effect::StealTargetRetainerLife => {
                                if let Target::Card(c) = target {
                                    let n = self.state.cards[c.index()].counters;
                                    if self.state.cards[c.index()].present() && n > 0 {
                                        // Ilomba's replacement burns his
                                        // blood before the life becomes it
                                        // (rules-qa 126.197).
                                        self.retainer_loses_life(c, n);
                                        self.state.gain_blood(acting, n);
                                    }
                                }
                            }
                            Effect::ActorCounter(k) => self.state.add_minion_counter(acting, k),
                            // Pochtli: each named card still there, then
                            // the library shuffled, whatever moved.
                            Effect::NamedAshCardsToLibraryShuffled(_) => {
                                let names = self
                                    .action
                                    .as_ref()
                                    .map(|a| a.ash_names.clone())
                                    .unwrap_or_default();
                                let s = &mut self.state.seats[seat.index()];
                                for n in names {
                                    if let Some(i) = s.ash.iter().position(|&x| x == n) {
                                        let (card, copy) = s.ash.take(i);
                                        s.library.put(card, copy);
                                    }
                                }
                                self.state.seats[seat.index()]
                                    .library
                                    .shuffle(&mut self.rng);
                            }
                            Effect::ActorBecomesNamedClan => {
                                if let Some(clan) = self.action.as_ref().and_then(|a| a.clan_named)
                                {
                                    self.state.minions[acting.index()].clan_change = Some(clan);
                                }
                            }
                            Effect::TargetCounter(k) => {
                                self.state.add_minion_counter(target.minion(), k)
                            }
                            Effect::BurnActorSeduction => {
                                self.state.minions[acting.index()]
                                    .sub_counter(cards::MinionCounter::Seduction, 1);
                            }
                            Effect::GraftOnTarget => {
                                let v = &mut self.state.minions[target.minion().index()];
                                v.grafts = v.grafts.saturating_add(1);
                            }
                            // Still a prince (re-checked above).
                            Effect::StealTargetTitle => {
                                let t = target.minion();
                                self.steal_title(acting, t);
                            }
                            Effect::StealBloodFromTarget(n) => {
                                let t = target.minion();
                                // A hunt bonus is more blood from the target
                                // (The Hungry Coyote; RTR 20030519).
                                let hunt = self.action.as_ref().is_some_and(|a| a.card_hunt);
                                let n = if hunt {
                                    self.state.hunt_amount(acting, n)
                                } else {
                                    n
                                };
                                let taken = n.min(self.state.minions[t.index()].blood);
                                self.state.lose_blood(t, taken);
                                // Blood the hunter cannot gain (a disease
                                // counter, at capacity) goes to the bank
                                // (LSJ 20010809-1; rules-qa 59.4 superseded).
                                let gains = !hunt || self.state.hunt_gains(acting);
                                if gains {
                                    self.state.gain_blood(acting, taken);
                                    self.state.note_taken(acting, t, taken);
                                }
                                self.stealer_damaged(Some(acting), t, taken);
                                // A hunt stealing no blood is not successful
                                // (LSJ 20050720-2).
                                if hunt && gains && taken > 0 {
                                    self.action.as_mut().expect("action").hunt_successful = true;
                                    self.state.spend_once_hunt(acting);
                                    self.successful_hunt_riders(acting);
                                }
                                // An ally's life taken as blood (Gabrielle di
                                // Righetti): none left, it burns.
                                let v = &self.state.minions[t.index()];
                                if v.present() && v.is_ally() && v.blood == 0 {
                                    self.lifeless(t);
                                }
                            }
                            // François Villon (G2): how much, chosen now.
                            Effect::StealBloodUpTo(n) => {
                                let t = target.minion();
                                let max = n.min(self.state.minions[t.index()].blood);
                                if max <= 1 {
                                    self.state.lose_blood(t, max);
                                    self.state.gain_blood(acting, max);
                                    self.state.note_taken(acting, t, max);
                                } else {
                                    self.interrupts.push(crate::draws::Interrupt::StealUpTo {
                                        seat,
                                        from: t,
                                        to: acting,
                                        max,
                                    });
                                }
                            }
                            Effect::TargetBurnsBloodUpTo(n) => {
                                let t = target.minion();
                                let max = n.min(self.state.minions[t.index()].blood);
                                if max <= 1 {
                                    self.state.lose_blood(t, max);
                                } else {
                                    self.interrupts
                                        .push(crate::draws::Interrupt::BurnBloodUpTo {
                                            seat,
                                            from: t,
                                            max,
                                        });
                                }
                            }
                            Effect::CorruptTargetMayStealAtCapacity => {
                                self.corrupt_may_steal(seat, target.minion())
                            }
                            // Ayelea: back at the end of her controller's next
                            // turn.
                            Effect::TakeControlOfTargetUntilNextTurn => {
                                let t = target.minion();
                                if self.state.minions[t.index()].present() {
                                    self.take_control(
                                        t,
                                        seat,
                                        crate::control::ControlTerm::UntilNextTurn,
                                    );
                                }
                            }
                            // Lázár Dobrescu: the pair named as it was
                            // announced, both still there and the prey's with
                            // blood — or nothing.
                            Effect::PreySlotToOwnSlot => {
                                let pair = self.action.as_ref().and_then(|a| a.slot_pair);
                                if let (Some(((f, fc), (t, tc))), Target::Seat(of)) = (pair, target)
                                {
                                    let st = &self.state;
                                    let from = st.seats[of.index()].uncontrolled.get(f as usize);
                                    let to = st.seats[seat.index()].uncontrolled.get(t as usize);
                                    if from.is_some_and(|u| u.card == fc && u.counters > 0)
                                        && to.is_some_and(|u| u.card == tc)
                                    {
                                        self.state.seats[of.index()].uncontrolled[f as usize]
                                            .counters -= 1;
                                        self.state.add_uncontrolled_blood(seat, t as usize, 1);
                                    }
                                }
                            }
                            // Jar of Skin Eaters: as much as the actor has.
                            Effect::ActorBloodToSourceCard(n) => {
                                let from = ctx.actor.expect("the acting minion");
                                let k = n
                                    .min(self.state.minions[from.index()].blood)
                                    .min(self.state.counter_room(src.card()));
                                if self.state.cards[src.card().index()].present() {
                                    self.state.lose_blood(from, k);
                                    self.state.cards[src.card().index()].counters += k;
                                }
                            }
                            // Cold Amber's Hold.
                            Effect::ActorBloodToSourceCardUpTo {
                                least,
                                max,
                                burn_at,
                            } => {
                                let from = ctx.actor.expect("the acting vampire");
                                self.interrupts
                                    .push(crate::draws::Interrupt::BloodToCardUpTo {
                                        seat,
                                        from,
                                        card: src.card(),
                                        least,
                                        max,
                                        burn_at,
                                    });
                            }
                            // Gisela Harden: X read as it resolves
                            // (rules-digest D20); grown past her blood, she
                            // pays what she can and the action fizzles
                            // (rules-qa 3.6, 117.1, 122.177).
                            Effect::BurnNamedSlotForItsBlood => {
                                let named = self.action.as_ref().and_then(|a| a.slot_steal);
                                if let (Some((i, card, _)), Target::Seat(of), Some(by)) =
                                    (named, ctx.target, ctx.actor)
                                {
                                    let x = self.state.seats[of.index()]
                                        .uncontrolled
                                        .get(i as usize)
                                        .filter(|u| u.card == card)
                                        .map(|u| u.counters);
                                    let blood = self.state.minions[by.index()].blood;
                                    match x {
                                        Some(x) if blood >= x => {
                                            self.paying(|e| e.state.burn_blood(by, x));
                                            self.state.seats[of.index()].uncontrolled[i as usize]
                                                .counters = 0;
                                            self.state.gain_pool(of, x as i32);
                                            self.burn_uncontrolled(of, i as usize);
                                        }
                                        Some(_) => {
                                            self.paying(|e| e.state.burn_blood(by, blood));
                                            if let Some(a) = self.action.as_mut() {
                                                a.outcome = Some(Outcome::Fizzled);
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                            // San Lorenzo de El Escorial: the minion named,
                            // still there, gives what it has of the amount
                            // named; Cairo Int'l Airport's to the bank.
                            Effect::StealFromTargetSeatSlot(_)
                            | Effect::BurnFromTargetSeatSlot(_) => {
                                let named = self.action.as_ref().and_then(|a| a.slot_steal);
                                if let (Some((i, card, x)), Target::Seat(of)) = (named, ctx.target)
                                {
                                    let to = ctx.actor.expect("the acting vampire");
                                    let region = &mut self.state.seats[of.index()].uncontrolled;
                                    if let Some(u) =
                                        region.get_mut(i as usize).filter(|u| u.card == card)
                                    {
                                        let k = x.min(u.counters);
                                        u.counters -= k;
                                        if matches!(e, Effect::StealFromTargetSeatSlot(_)) {
                                            self.state.gain_blood(to, k);
                                        }
                                    }
                                }
                            }
                            // Tapestry of Blood.
                            Effect::LookAtTargetLibraryTopBurnOne(n) => {
                                if let Target::Seat(of) = ctx.target {
                                    self.look_library_top(seat, of, n);
                                    self.interrupts.push(
                                        crate::draws::Interrupt::BurnFromLibraryTop {
                                            seat,
                                            of,
                                            n,
                                            filter: cards::CardFilter::Any,
                                            optional: true,
                                        },
                                    );
                                }
                            }
                            Effect::CryptNamedToUncontrolled(name) => {
                                self.crypt_named_to_uncontrolled(seat, name)
                            }
                            Effect::TargetSeatTakesSourceAlly => {
                                if let (Target::Seat(to), cards::AbilitySource::Card(c)) =
                                    (target, src)
                                {
                                    if self.state.cards[c.index()].present() {
                                        self.give_card_control(c, to);
                                    }
                                }
                            }
                            Effect::UnlockAndControlTargetUntilEndOfTurn => {
                                let t = target.minion();
                                if self.state.minions[t.index()].present() {
                                    self.effect_unlock(t);
                                    self.take_control(
                                        t,
                                        seat,
                                        crate::control::ControlTerm::UntilEndOfTurn,
                                    );
                                }
                            }
                            // Jaroslav Pascek: each of them, at once.
                            Effect::DamageSeatSectVampires { sect, n } => {
                                if let Target::Seat(t) = target {
                                    let hit: Vec<MinionId> = self
                                        .state
                                        .minions_of(t)
                                        .filter(|&m| {
                                            let v = &self.state.minions[m.index()];
                                            v.present()
                                                && v.is_vampire()
                                                && self.state.sect_of(m) == Some(sect)
                                        })
                                        .collect();
                                    for m in hit {
                                        self.damage_out_of_combat(m, n, false);
                                    }
                                }
                            }
                            // Tobias Smith: the target still his controller's,
                            // untitled and Sabbat (its filter read again).
                            Effect::TargetGetsTitle(title) => {
                                let t = target.minion();
                                if self.state.may_gain_title(t, title) {
                                    self.state.minions[t.index()].granted_title = Some(title);
                                }
                            }
                            // From whoever holds it (Tereza Rostas), its
                            // GainsEdgeAnew riders fired.
                            Effect::GainEdge => self.gain_edge(seat),
                            Effect::ActorFreedFromSlavery => {
                                let v = &mut self.state.minions[acting.index()];
                                v.freed_slave = true;
                                v.slave_of = None;
                                v.sect_override = Some(crate::crypt::Sect::Independent);
                            }
                            // Casino Reeds, Zayyat: up to n of his own blood.
                            Effect::HostBloodToUncontrolledTarget(n) => {
                                if let Target::Uncontrolled(i) = target {
                                    let give = n.min(self.state.minions[acting.index()].blood);
                                    self.state.lose_blood(acting, give);
                                    self.state.add_uncontrolled_blood(seat, i as usize, give);
                                }
                            }
                            // Nickolai: still superior on another ready
                            // vampire of his controller's, or nothing (D1).
                            Effect::GainNamedDiscipline => {
                                if let Some(d) = named_discipline.filter(|d| {
                                    self.state.others_superior_disciplines(acting).contains(d)
                                }) {
                                    self.state.minions[acting.index()].gained_levels.push(d);
                                }
                            }
                            // Edward Neally: the prey's hand (re-checked
                            // above).
                            Effect::PeekHand => {
                                if let Target::Seat(t) = target {
                                    self.peek(seat, t);
                                }
                            }
                            Effect::CountersXToActorBlood => {
                                let x = self.action.as_ref().and_then(|a| a.action_x).unwrap_or(0);
                                let to = ctx.actor.expect("the acting vampire");
                                let c = &mut self.state.cards[src.card().index()];
                                if c.present() {
                                    let k = x.min(c.counters);
                                    c.counters -= k;
                                    self.state.gain_blood(to, k);
                                }
                            }
                            // Ambrosius: the retainer named, still in the ash
                            // heap, onto the target still ready; put in play,
                            // inferior, at no cost (LSJ 20080116).
                            Effect::AshRetainerOntoTarget(n) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                if let (Some(card), Target::Minion(t)) = (named, target) {
                                    let ready = self.state.minions[t.index()].ready();
                                    let ash = &mut self.state.seats[seat.index()].ash;
                                    if let (true, Some(i)) =
                                        (ready, ash.iter().position(|&c| c == card))
                                    {
                                        let (_, copy) = ash.take(i);
                                        let play = PlayCtx {
                                            copy: crate::copies::Untracked(copy),
                                            ..PlayCtx::new(seat, card, 0, Some(t), Target::None, 0)
                                        };
                                        let id = self.put_retainer(seat, t, play, true);
                                        self.state.cards[id.index()].pathos =
                                            crate::state::Sparse(n);
                                    }
                                }
                            }
                            // Highway Haven: RV: burned as the action succeeds,
                            // the combat with its former bearer after.
                            // Not while a Guardian Ghoul's offer for it is
                            // pending (Powerbase: Mexico City, emptied by
                            // this action).
                            Effect::BurnSource => {
                                let c = src.card();
                                if self.state.cards[c.index()].present()
                                    && !self.interrupts.iter().any(|i| {
                                        matches!(i, crate::draws::Interrupt::MayBurnAllyForLocation { location, .. } if *location == c)
                                    })
                                {
                                    self.burn_card_in_play(c);
                                }
                            }
                            other => {
                                unreachable!("a granted action's effect without its arm: {other:?}")
                            }
                        },
                    }
                }
                self.after_resolution();
                return;
            }
            ActionKind::Political => {
                // Bujo: the card it named still in that heap (D1; its
                // requirements read as it was named), else it fizzles; its
                // referendum the one called, the card removed.
                let named_ash = match a.card.filter(names_ash_referendum) {
                    Some(play) => {
                        let (heap, card) = play.ash.expect("the ash heap card named");
                        let mode = cards::lookup(card)
                            .filter(|_| self.state.seats[heap.index()].ash.contains(&card))
                            .and_then(|d| {
                                d.modes.iter().position(|m| {
                                    m.effects
                                        .iter()
                                        .any(|e| matches!(e, Effect::CallReferendum(_)))
                                })
                            })
                            .map(|mi| mi as u8);
                        let Some(mi) = mode else {
                            self.mark_resolved(a.acting, a.kind);
                            return self.fizzle(a);
                        };
                        Some((heap, card, mi))
                    }
                    None => None,
                };
                // Rulebook "The Referendum": the cost paid, the referendum
                // called if the acting minion is still ready (spec
                // §3.7.5.1); NRA on resolution (rules-qa 1.4). A granted
                // one has no card-play cost (spec §1.5), its own printed
                // pool paid now (War of Ages, rules-qa 52.10; unpayable, it
                // fizzles, 3.6).
                let (mode, (cost, once, used)) = match (a.card, a.source) {
                    // Charming Lobby's card: its own cost, never the
                    // action's (LSJ 20091021).
                    (Some(play), _) if a.lobby.is_some() => {
                        let def = cards::lookup(play.card).expect("definition");
                        (
                            &def.modes[play.mode as usize],
                            (self.card_blood(a.acting, play, play.x), 0, Vec::new()),
                        )
                    }
                    (Some(play), _) => {
                        let def = cards::lookup(play.card).expect("definition");
                        (
                            &def.modes[play.mode as usize],
                            self.card_blood_due(&a, play),
                        )
                    }
                    (None, Some(src)) => {
                        let ability = a.ability.expect("granted action's ability");
                        let (_, cost, used) = self.reduced_cost_with(&a, 0, 0);
                        (src.mode(&self.state, ability), (cost, 0, used))
                    }
                    (None, None) => unreachable!("political action without a source"),
                };
                let acting = a.acting;
                self.state.minions[acting.index()].political_this_turn = true;
                // A card's printed pool too (Veles' Hunt, Brinksmanship).
                let printed = match a.card {
                    None => self.granted_cost(&a).0,
                    Some(play) => {
                        cards::pool_cost(&self.state, seat, play.card, play.target).max(0) as u8
                    }
                };
                let due = if a.cost_paid_early { 0 } else { cost };
                // Unpayable by resolution: fizzles (rules-qa 3.6), no
                // referendum.
                if short
                    || self.state.seats[seat.index()].pool < printed as i32
                    || self.state.minions[acting.index()].blood < due
                {
                    return self.fizzle_short(a, due, printed as i32);
                }
                // Charming Lobby's card leaves the hand as played, replaced,
                // not cancelable (LSJ 20090113-3).
                if a.lobby.is_some() {
                    if let Some(play) = a.card.as_mut() {
                        let hand = &mut self.state.seats[seat.index()].hand;
                        let i = hand.iter().position(|&c| c == play.card).expect("in hand");
                        play.copy = crate::copies::Untracked(hand.take(i).1);
                        a.named_played = true;
                        let play = *play;
                        self.note_play_limits(seat, play.card, play.mode);
                        self.replace(seat, 1, None);
                    }
                }
                if !a.cost_paid_early {
                    self.paying(|e| e.state.lose_blood(acting, cost));
                    a.blood_cost += cost;
                    if let Some(play) = a.card {
                        self.spend_once_cost_off(&play, once);
                    }
                    self.spend_counters(&used);
                }
                if printed > 0 {
                    self.paying(|e| e.state.seats[seat.index()].lose_pool(printed as i32));
                    if self.state.seats[seat.index()].pool == 0 {
                        self.action = Some(a);
                        if self.acting_pool_out(seat) {
                            return;
                        }
                        a = self.action.take().expect("action");
                    }
                }
                let mode = match named_ash {
                    Some((heap, card, mi)) => {
                        let s = &mut self.state.seats[heap.index()];
                        if let Some((c, copy)) = s.ash.take_card(card) {
                            s.removed.put(c, copy);
                        }
                        &cards::lookup(card).expect("definition").modes[mi as usize]
                    }
                    None => mode,
                };
                let referendum = mode
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::CallReferendum(r) => Some(*r),
                        _ => None,
                    })
                    .expect("political action card calls a referendum");
                let ready = self.state.minions[a.acting.index()].ready();
                // The card's own rules for its referendum (Investiture,
                // Blood Siege): read here, its other effects never run.
                let mut grant = false;
                for e in mode.effects {
                    match *e {
                        Effect::BarSectVotesInReferendum(s) => a.barred_vote_sect = Some(s),
                        Effect::NoActionModifiersRestOfAction => a.no_modifiers = true,
                        Effect::GrantForReferendum => grant = true,
                        _ => {}
                    }
                }
                let play = a.card;
                self.action = Some(a);
                if self.release_held_oust() {
                    return;
                }
                if ready {
                    if let Some(play) = play.filter(|_| grant) {
                        self.grant_for_referendum(&play);
                    }
                    self.start_referendum(RefKind::Political, seat, Some(referendum));
                } else {
                    self.after_resolution();
                }
                return;
            }
        }
        self.action = Some(a);
        self.after_resolution();
    }

    /// `m` successfully recruited an ally or employed a retainer: its
    /// printed riders (Baba Yaga's unlock, once each turn).
    pub(crate) fn recruits_or_employs_riders(&mut self, m: MinionId) {
        let seat = self.state.minions[m.index()].owner;
        for r in self.printed_riders(m, Hook::HostRecruitsOrEmploys, None) {
            for &e in r.effects {
                match e {
                    Effect::MayUnlock { once_each_turn } => {
                        if !(once_each_turn
                            && self
                                .state
                                .turn_uses
                                .contains(&crate::state::once_unlock_key(m)))
                        {
                            self.interrupts.push(crate::draws::Interrupt::MayUnlock {
                                seat,
                                minion: m,
                                once_each_turn,
                                blood: 0,
                            });
                        }
                    }
                    other => unreachable!("not a recruit rider effect: {other:?}"),
                }
            }
        }
    }

    /// A hunt's n blood to `m` (`GameState::hunt_blood`): whether it is
    /// successful. "Can move 1 of the blood he would gain
    /// from a hunt to another vampire you control instead" (Azrael): that
    /// part is held back for its controller's pick
    /// (`MinionPurpose::HuntBloodTo`), still gained at capacity (89.26),
    /// none to move for a diseased hunter (59.4).
    pub(crate) fn hunt_gain(&mut self, m: MinionId, n: u8) -> bool {
        let (successful, gained) = self.hunt_gain_blood(m, n);
        if let Some(a) = self.action.as_mut() {
            a.hunt_blood = gained;
        }
        successful
    }

    /// `hunt_gain`, with the blood the hunt left on `m` (capped; none of
    /// what Azrael or Rabbat move elsewhere): `ActionCtx::hunt_blood`.
    pub(crate) fn hunt_gain_blood(&mut self, m: MinionId, n: u8) -> (bool, u8) {
        // A hunt gaining no blood is not successful (Foul Blood: LSJ
        // 20050720-2).
        if n == 0 {
            return (false, 0);
        }
        let st = &self.state;
        let owner = st.minions[m.index()].owner;
        let held = if !st.hunt_gains(m) {
            0
        } else {
            (st.printed_mod(m, Stat::HuntBloodElsewhere, Default::default())
                .max(0) as u8)
                .min(n)
        };
        let held = if held > 0
            && st
                .minions_of(owner)
                .any(|o| o != m && st.minions[o.index()].is_vampire())
        {
            held
        } else {
            0
        };
        // Rabbat: hers or her controller's pool, chosen as it is gained.
        let to_pool = if self.state.hunt_gains(m) {
            (self
                .state
                .printed_mod(m, Stat::HuntBloodToPool, Default::default())
                .max(0) as u8)
                .min(n - held)
        } else {
            0
        };
        let before = self.state.minions[m.index()].blood;
        let successful = self.state.hunt_blood(m, n - held - to_pool);
        let gained = self.state.minions[m.index()].blood.saturating_sub(before);
        for _ in 0..to_pool {
            self.interrupts
                .push(crate::draws::Interrupt::MayHuntBloodToPool {
                    seat: owner,
                    minion: m,
                });
        }
        if held > 0 {
            self.interrupts.push(crate::draws::Interrupt::MinionOf {
                seat: owner,
                of: owner,
                purpose: crate::draws::MinionPurpose::HuntBloodTo { hunter: m, n: held },
            });
        }
        (successful, gained)
    }

    /// Riders of a successful hunt: the hunter's (Adisa), the cards that
    /// became another on it (Enhanced Coagulant, not as equipment), any card
    /// watching vampires hunt (Hunger Moon); the turn noted (Songs of the
    /// Distant Vitae's "successfully hunted").
    pub(crate) fn successful_hunt_riders(&mut self, m: MinionId) {
        self.state.minions[m.index()].hunted_turn = Some(self.state.turn);
        self.state.minions[m.index()].hunted_action =
            crate::state::Unhashed(self.state.action_serial);
        // Festivo dello Estinto: up to its capacity, from the bank.
        let fill = self.state.in_play_layers().any(|l| {
            matches!(l.modifier, cards::Modifier::SectHuntToCapacity(s)
                if self.state.sect_of(m) == Some(s))
        });
        if fill {
            let cap = self.state.capacity_of(m).unwrap_or(0);
            let v = &self.state.minions[m.index()];
            if v.blood < cap {
                self.state.gain_blood(m, cap - v.blood);
            }
        }
        // "Do not replace until a vampire successfully hunts" (Restricted
        // Vitae).
        self.release_held(Release::SuccessfulHunt);
        let on = |c: &CardInPlay| c.host == Some(m) && cards::became(c.card, c.mode);
        let mut burns = Vec::new();
        for (id, r) in self.fired_riders(Hook::SuccessfulHunt, &HookAt::on(&on)) {
            for e in r.effects {
                match *e {
                    Effect::BurnSelf => burns.push(id),
                    other => unreachable!("not a hunt rider effect: {other:?}"),
                }
            }
        }
        for id in burns {
            self.burn_card_in_play(id);
        }
        for r in self.printed_riders(m, Hook::SuccessfulHunt, None) {
            for e in r.effects {
                match *e {
                    Effect::SkipNextUnlock => self.state.minions[m.index()].skip_unlock = true,
                    other => unreachable!("not a hunt rider effect: {other:?}"),
                }
            }
        }
        // Hunger Moon: any vampire's hunt.
        if !self.state.minions[m.index()].is_vampire() {
            return;
        }
        // The Ankou: the hunter marked, its ready and unlocked state read
        // now.
        let turn = self.state.turn;
        for w in (0..self.state.minions.len()).map(|i| MinionId(i as u32)) {
            if !self.state.minions[w.index()].present() {
                continue;
            }
            for r in self.printed_riders(w, Hook::VampireHuntsSuccessfully, None) {
                for e in r.effects {
                    match *e {
                        Effect::MarkHunterForHost => {
                            let marks = &mut self.state.hunt_marks.0;
                            marks.retain(|&(_, _, t)| t == turn);
                            marks.push((w, m, turn));
                        }
                        other => unreachable!("not a hunt rider effect: {other:?}"),
                    }
                }
            }
        }
        let mut moved = Vec::new();
        for (id, r) in self.fired_riders(Hook::VampireHuntsSuccessfully, &HookAt::ANY) {
            for e in r.effects {
                match *e {
                    Effect::HunterBloodToCounters { n, burn_at } => moved.push((id, n, burn_at)),
                    other => unreachable!("not a hunt rider effect: {other:?}"),
                }
            }
        }
        for (id, n, burn_at) in moved {
            if !self.state.cards[id.index()].present() {
                continue;
            }
            let k = n.min(self.state.minions[m.index()].blood);
            self.state.lose_blood(m, k);
            let c = &mut self.state.cards[id.index()];
            c.counters += k;
            if c.counters >= burn_at {
                self.burn_card_in_play(id);
            }
        }
    }

    /// The acting minion's cards that burn one at a time for a successful
    /// bleed for more than 2 or a directed action at a non-mortal minion:
    /// the newest burns, once the action and its combat are over (Orun; LSJ
    /// 20090603, ANK 20240809).
    fn burn_one_on_success(&mut self) {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return;
        };
        if a.outcome != Some(Outcome::Successful) {
            return;
        }
        let at_minion =
            a.directed_seat(st).is_some() && a.directed_minion().is_some_and(|t| !st.is_mortal(t));
        if a.bled <= 2 && !at_minion {
            return;
        }
        let m = a.acting;
        self.burn_newest_on(m, |x| match x {
            cards::Modifier::BurnOneOnSuccess(s) => Some(s),
            _ => None,
        });
    }

    /// A vampire took `n` life from `t` (Tunnel Runner): 1 damage per point,
    /// out of combat.
    pub(crate) fn stealer_damaged(&mut self, by: Option<MinionId>, t: MinionId, n: u8) {
        let Some(m) = by.filter(|&m| {
            n > 0
                && self.state.minions[m.index()].is_vampire()
                && self.state.minions[t.index()].is_ally()
                && self.state.bears(t, cards::Modifier::StealersTakeDamage)
        }) else {
            return;
        };
        if self.state.minions[m.index()].present() {
            self.damage_out_of_combat(m, n, false);
        }
    }

    /// The acting minion burned a minion by its action out of combat, or an
    /// equipment or location by a burn-card action: one Aye burns (Aye; in
    /// combat, the striker's: damage resolution's `aye`, the equipment
    /// strikes' `equipment_burners` and first-strike branch).
    fn burn_one_on_burning(&mut self) {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return;
        };
        let card_burned = a.kind == ActionKind::BurnCard
            && a.outcome == Some(Outcome::Successful)
            && a.source.is_some_and(|s| {
                let c = st.cards[s.card().index()].card;
                cards::is_equipment_in_play(c)
                    || LIBRARY[c as usize]
                        .labels
                        .contains(&crate::library::Label::Location)
            });
        if a.burned_owners.is_empty() && !card_burned {
            return;
        }
        let m = a.acting;
        self.burn_one_burning(m);
    }

    /// `m` burned a minion, an equipment or a location: its newest
    /// `BurnOneOnBurning` card burns (Aye).
    pub(crate) fn burn_one_burning(&mut self, m: MinionId) {
        self.burn_newest_on(m, |x| match x {
            cards::Modifier::BurnOneOnBurning(s) => Some(s),
            _ => None,
        });
    }

    /// The newest card on `m` whose layer `pick` names a sect `m` is of
    /// burns.
    fn burn_newest_on(
        &mut self,
        m: MinionId,
        pick: impl Fn(cards::Modifier) -> Option<crate::crypt::Sect>,
    ) {
        let st = &self.state;
        let due = st.layers.iter().rev().find_map(|l| {
            let sect = pick(l.modifier)?;
            (st.layer_active(l)
                && st.cards[l.source.index()].in_play
                && st.cards[l.source.index()].host == Some(m)
                && st.sect_of(m) == Some(sect))
            .then_some(l.source)
        });
        if let Some(id) = due {
            self.burn_card_in_play(id);
        }
    }

    /// Bookkeeping at the end of an action, successful or not: action-scoped
    /// layers pop, deferred replacements are drawn, the action card is
    /// discarded if it did not enter play, NRA identity is recorded.
    fn finish_action(&mut self) {
        self.state.acting = None;
        // Rise of the Fallen: the prey of a Methuselah whose corruption
        // counters burned during the action burns 1 pool after it.
        let burned = std::mem::take(&mut self.state.corruption_burned);
        if !burned.is_empty() {
            let on = |c: &CardInPlay| c.present();
            let mut loss = vec![0i32; self.state.seats.len()];
            for (id, r) in self.fired_riders(Hook::CorruptionBurnedInAction, &HookAt::on(&on)) {
                let controller = self.state.card_controller(id);
                if !burned.contains(&controller) {
                    continue;
                }
                for e in r.effects {
                    match *e {
                        Effect::PreyBurnsPool(n) => {
                            loss[self.state.prey(controller).index()] += n as i32
                        }
                        other => unreachable!("not an action-end rider effect: {other:?}"),
                    }
                }
            }
            if loss.iter().any(|&n| n > 0) {
                self.burn_pool_batch(&loss);
            }
        }
        // Coagulated Entity's capacity ends with the action; the excess
        // drains (`drain_all_excess`).
        self.state.action_capacity = None;
        self.state.lent_disciplines.clear();
        // NRA PAC: a successful equip action, the event in play.
        let a = self.action.as_ref().expect("action context");
        let equipped = match self.state.equipped_named.take() {
            Some(named) => Some(named),
            None if a.kind == ActionKind::Equip => a.card.map(|p| (p.card, p.mode)),
            None => None,
        };
        let own_terms = |marker: Effect| {
            equipped.is_some_and(|(card, mode)| {
                cards::lookup(card)
                    .is_some_and(|d| d.modes[mode as usize].effects.contains(&marker))
            })
        };
        // Powder of Rigidity: "unlock the acting minion during the next
        // discard phase".
        if a.is_equip_action(&self.state)
            && a.outcome == Some(Outcome::Successful)
            && own_terms(Effect::EquipActionUnlocksAtDiscard)
        {
            self.state.minions[a.acting.index()].pending_discard_unlock =
                Some(crate::state::PendingDiscardUnlock::Always);
        }
        let a = self.action.as_ref().expect("action context");
        let own_terms = own_terms(Effect::EquipActionUnlocksEndOfTurn);
        if a.is_equip_action(&self.state)
            && a.outcome == Some(Outcome::Successful)
            && (own_terms
                || self
                    .state
                    .global(cards::Modifier::EquipUnlocksEndOfTurn)
                    .is_some())
        {
            let m = a.acting;
            self.state.unlock_at_end_of_turn(m);
        }
        // The hands looked at during the action (SchreckNET).
        self.state.peeks.clear();
        // Into Thin Air: in play for the action only.
        let ends = std::mem::take(&mut self.action.as_mut().expect("action context").burn_at_end);
        for &id in &ends {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        let doomed = std::mem::take(
            &mut self
                .action
                .as_mut()
                .expect("action context")
                .burn_minions_at_end,
        );
        for m in doomed {
            if self.state.minions[m.index()].present() {
                self.burn_minion(m);
            }
        }
        // Dagger: back as the action ends; one Cleave would burn too, the
        // active Methuselah orders the two (LSJ 20100211-2).
        let back = std::mem::take(&mut self.action.as_mut().expect("action context").return_at_end);
        for id in back {
            if ends.contains(&id) && self.state.cards[id.index()].in_play {
                self.interrupts
                    .push(crate::draws::Interrupt::ReturnBeforeBurn {
                        seat: self.state.active,
                        card: id,
                    });
            } else {
                self.return_out_of_play(id);
            }
        }
        // Forward Momentum's pending counters.
        let momentum = std::mem::take(&mut self.action.as_mut().expect("action context").momentum);
        for (id, gain) in momentum {
            let c = &mut self.state.cards[id.index()];
            if gain {
                c.counters += 1;
            } else {
                c.counters = c.counters.saturating_sub(1);
            }
        }
        // Eyes of the Wild: locked after the action unless it blocked it.
        let a = self.action.as_ref().expect("action context");
        let lock: Vec<MinionId> = a
            .lock_if_no_block
            .iter()
            .copied()
            .filter(|m| !a.blocked_by.contains(m))
            .collect();
        for m in lock {
            if self.state.minions[m.index()].present() {
                self.state.minions[m.index()].locked = true;
            }
        }
        // Dogged Pursuit [ANI]: put on them after resolution if they did not
        // block ("a vampire can have only one").
        let a = self.action.as_ref().expect("action context");
        let put: Vec<crate::combat::Held> = a
            .put_if_no_block
            .iter()
            .copied()
            .filter(|h| !a.blocked_by.contains(&h.minion))
            .collect();
        for h in put {
            let name = LIBRARY[h.card as usize].name;
            if self.state.minions[h.minion.index()].present()
                && !self.state.holds_a(h.minion, cards::Holding::Named(name))
            {
                self.place_held(h, h.minion);
            }
        }
        // Fever Pitch [FOR]/[PRE]: "you can put this card on this vampire"
        // after a successful bleed, one per vampire — its player's choice
        // (owner, 2026-10-08: rules-qa 53.5).
        let a = self.action.as_ref().expect("action context");
        let put: Vec<crate::combat::Held> = if a.bleed_successful {
            a.put_if_bleed_successful.clone()
        } else {
            Vec::new()
        };
        for h in put {
            if self.may_put_held(h) {
                self.interrupts.push(crate::draws::Interrupt::MayPutOn {
                    seat: h.seat,
                    held: h,
                });
            }
        }
        // Lord Ephraim Wainwright: a copy milled, any copy of its card in the
        // ash heap, the played card not there yet (rules-qa 113.25; a fizzle
        // succeeds, 56.1).
        let back = self.action.as_ref().and_then(|a| {
            let successful = matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled));
            a.copy_back.filter(|_| successful).map(|c| (a.seat, c))
        });
        if let Some((seat, card)) = back {
            let s = &mut self.state.seats[seat.index()];
            if let Some(i) = s.ash.iter().rposition(|&c| c == card) {
                let (_, copy) = s.ash.take(i);
                s.hand.put(card, copy);
            }
        }
        self.place_action_card();
        let a = self.action.as_ref().expect("action context");
        let acting = a.acting;
        let before = self.state.minions[acting.index()].acted.len();
        if let Some(play) = a.card {
            // Canceled before resolution, the same action may be taken
            // again — not one blocked and continued before (ANK 20211015).
            if !a.canceled || !a.blocked_by.is_empty() {
                self.state.minions[acting.index()]
                    .acted
                    .push(ActionId::Card(play.card));
            }
        }
        if let (Some(src), Some(ab)) = (a.source, a.ability) {
            if !a.canceled || !a.blocked_by.is_empty() {
                let id = src.action_id(&self.state, ab);
                self.state.minions[acting.index()].acted.push(id);
            }
        }
        if !a.mandatory {
            self.state.optional_action = true;
        }
        let seatwide = a.nra_seatwide;
        // "This minion cannot perform the same action again this turn"
        // (Change of Target): a rulebook action, by kind and target.
        if a.ended_early && !a.canceled && a.card.is_none() && a.source.is_none() {
            let id = ActionId::Rulebook(a.kind, a.torpor_target.or(a.giver));
            self.state.minions[acting.index()].acted.push(id);
        }
        // Red Herring: every vampire of the acting Methuselah, in torpor
        // too (rules-digest D28).
        if seatwide {
            let ids = self.state.minions[acting.index()].acted[before..].to_vec();
            let seat = self.state.minions[acting.index()].owner;
            let own: Vec<MinionId> = self
                .state
                .minions_of(seat)
                .filter(|&m| m != acting && self.state.minions[m.index()].is_vampire())
                .collect();
            for m in own {
                for &id in &ids {
                    if !self.state.minions[m.index()].acted.contains(&id) {
                        self.state.minions[m.index()].acted.push(id);
                    }
                }
            }
        }
        // Daring the Dawn's damage not taken in the after-resolution window
        // (an action ending past it still reached resolution, ANK 20220331).
        if a.outcome.is_some() {
            self.after_resolution_harms();
        }
        // "After a Toreador performs a successful action" (Loup): burned.
        let a = self.action.as_ref().expect("action context");
        let successful = matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled));
        let directed = a.directed_seat(&self.state).is_some();
        if let Some(clan) = self.state.minions[acting.index()]
            .clan()
            .filter(|_| successful)
        {
            let hook = Hook::ClanActionSuccessful(clan);
            for (id, r) in self.fired_riders(hook, &HookAt::ANY) {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, hook);
                }
            }
        }
        // "After this Salubri performs a successful action" (Journal of
        // Hrorsh): the bearer's.
        if successful {
            let on = |c: &CardInPlay| c.bearer() == Some(acting);
            let hooks: &[Hook] = if directed {
                &[
                    Hook::HostActionSuccessful,
                    Hook::HostDirectedActionSuccessful,
                ]
            } else {
                &[Hook::HostActionSuccessful]
            };
            for &hook in hooks {
                for (id, r) in self.fired_riders(hook, &HookAt::on(&on)) {
                    for &e in r.effects {
                        self.apply_rider_effect(id, e, hook);
                    }
                }
            }
        }
        self.release_action_scope();
    }

    /// A card out of play for a while comes back on its bearer; its bearer
    /// gone, it burns (Dagger).
    pub(crate) fn return_out_of_play(&mut self, id: CardId) {
        let c = &self.state.cards[id.index()];
        if !c.in_play || !c.out_of_play {
            return;
        }
        let back = c
            .host
            .is_some_and(|h| self.state.minions[h.index()].present());
        self.state.cards[id.index()].out_of_play = false;
        if !back {
            self.burn_card_in_play(id);
        }
    }

    /// The acting minion's after-resolution harms, each once: the damage
    /// (Daring the Dawn, Foul Blood), the zero-bleed burn (Ecstasy [SER]),
    /// the blood burn (The Damned).
    fn after_resolution_harms(&mut self) {
        let a = self.action.as_mut().expect("action context");
        let (m, damage) = (a.acting, std::mem::take(&mut a.damage_after));
        let burn = a.zero_bleed_burn();
        a.burn_after_zero_bleed = 0;
        let damned = std::mem::take(&mut a.burn_after);
        for (n, aggravated) in [(damage.normal, false), (damage.aggravated, true)] {
            if n > 0 && self.state.minions[m.index()].present() {
                self.damage_out_of_combat(m, n, aggravated);
            }
        }
        if burn > 0
            && self.state.minions[m.index()].present()
            && self.state.burn_blood_or_life(m, burn)
        {
            self.lifeless(m);
        }
        if damned > 0 && self.state.minions[m.index()].present() {
            self.state.burn_blood(m, damned);
        }
    }

    /// Unpreventable damage outside combat (Daring the Dawn): blood burned,
    /// torpor, or burned outright (rulebook "Damage Resolution"). Konrad
    /// Fleischer or Jalan-Aajav, out of his combat, is asked first whether
    /// he treats aggravated damage as normal, once per damaging effect
    /// (`Interrupt::MayTakeAggravatedAsNormal`; owner, rules-qa 122.96).
    pub(crate) fn damage_out_of_combat(&mut self, m: MinionId, n: u8, aggravated: bool) {
        if aggravated && n > 0 && self.aggravated_as_normal_out_of_combat(m).is_some() {
            self.interrupts
                .push(crate::draws::Interrupt::MayTakeAggravatedAsNormal {
                    seat: self.state.minions[m.index()].owner,
                    minion: m,
                    n,
                    cause: self.cause,
                });
            return;
        }
        self.damage_out_of_combat_at_once(&[m], n, aggravated);
    }

    /// `n` unpreventable damage out of combat on `m` and each retainer on it
    /// at once: with an Ilomba on a vampire whose fate the order decides,
    /// its controller orders the two (LSJ 20090617-2).
    pub(crate) fn damage_with_retainers(&mut self, m: MinionId, n: u8) {
        let v = &self.state.minions[m.index()];
        let decides = v.is_vampire() && v.blood >= n && v.blood < 2 * n;
        let ilomba = (0..self.state.cards.len())
            .map(|i| crate::state::CardId(i as u32))
            .find(|&r| self.life_from_host(r) == Some(m));
        if let Some(retainer) = ilomba.filter(|_| decides) {
            let seat = v.owner;
            self.interrupts
                .push(crate::draws::Interrupt::RetainerDamageOrder {
                    seat,
                    minion: m,
                    retainer,
                    n,
                });
            return;
        }
        self.damage_out_of_combat(m, n, false);
        self.damage_retainers_on(&[m], n);
    }

    /// `n` non-aggravated damage on each retainer on `minions`, a Shell
    /// Break's immune; each point Ilomba's host pays (ANK 20180525).
    pub(crate) fn damage_retainers_on(&mut self, minions: &[MinionId], n: u8) {
        let st = &self.state;
        let hit: Vec<crate::state::CardId> = (0..st.cards.len())
            .map(|i| crate::state::CardId(i as u32))
            .filter(|&id| {
                let c = &st.cards[id.index()];
                c.present()
                    && c.host.is_some_and(|h| minions.contains(&h))
                    && st.is_retainer(id)
                    && !st.retainer_immune_non_aggravated(id)
            })
            .collect();
        for r in hit {
            if self.state.cards[r.index()].present() {
                self.retainer_loses_life(r, n);
            }
        }
    }

    /// How much aggravated damage vampire `m` may treat as normal by its
    /// printed ability outside its combat, and the blood it burns for it:
    /// Konrad Fleischer's 1 (`Effect::AggravatedToNormal`), Jalan-Aajav's
    /// all for 1 blood (`Effect::AggravatedAsNormal`, a blood he has; owner,
    /// rules-qa 122.96). In its combat, its own window uses it.
    pub(crate) fn aggravated_as_normal_out_of_combat(&self, m: MinionId) -> Option<(u8, u8)> {
        let v = &self.state.minions[m.index()];
        if !v.present()
            || self
                .combat
                .as_ref()
                .is_some_and(|c| c.side_of_minion(m).is_some())
        {
            return None;
        }
        // "Once each combat" frames Merrill Molitor's to combat (LSJ
        // 19981105).
        cards::vampire_of(v)?
            .abilities
            .iter()
            .filter(|a| a.limit != Some(cards::Limit::PerCombat))
            .find_map(|a| {
                let blood = a
                    .effects
                    .iter()
                    .map(|e| match *e {
                        Effect::HostBurnBlood(b) => b,
                        _ => 0,
                    })
                    .sum::<u8>();
                a.effects.iter().find_map(|e| match *e {
                    Effect::AggravatedToNormal(k) => Some((k, blood)),
                    Effect::AggravatedAsNormal {
                        lock: None,
                        outside_combat: true,
                    } => Some((u8::MAX, blood)),
                    _ => None,
                })
            })
            .filter(|&(k, blood)| k > 0 && v.blood >= blood)
    }

    /// `n` aggravated damage on `m` out of combat, `normal` of it treated
    /// as normal.
    pub(crate) fn damage_out_of_combat_split(&mut self, m: MinionId, n: u8, normal: u8) {
        self.damage_minions_out_of_combat(&[m], n, true, normal);
    }

    /// `damage_out_of_combat` on several minions at once: those wounded go
    /// to torpor together (Edged Illusion [CHI]; LSJ 20050805).
    pub(crate) fn damage_out_of_combat_at_once(
        &mut self,
        ms: &[MinionId],
        n: u8,
        aggravated: bool,
    ) {
        self.damage_minions_out_of_combat(ms, n, aggravated, 0);
    }

    fn damage_minions_out_of_combat(
        &mut self,
        ms: &[MinionId],
        n: u8,
        aggravated: bool,
        as_normal: u8,
    ) {
        let mut wounded = Vec::new();
        for &m in ms {
            if !aggravated && self.state.immune_non_aggravated(m) {
                continue;
            }
            // Dealt to a combatant during its combat (Botched Move): Dam the
            // Heart's River raises it too (ANK 20181128).
            let more = self
                .combat
                .as_ref()
                .and_then(|c| c.sides.iter().find(|s| s.minion == m))
                .map_or(0, |s| s.more_damage_taken);
            let n = if n > 0 { n + more } else { 0 };
            // Walks-With-Might: each damaging effect 1 less.
            let n = n.saturating_sub(self.state.damage_less_each(m));
            let n = self.state.damage_cap(m).map_or(n, |cap| n.min(cap));
            self.state.damage_counters(m, n);
            let mut d = crate::combat::Damage::default();
            // Armor of Terra: out of combat too (no "in combat" printed).
            let as_normal = if self.state.bearer_always(m, Stat::AggravatedAsNormal) > 0 {
                n
            } else {
                as_normal
            };
            if aggravated {
                d.normal = as_normal.min(n);
                d.aggravated = n - d.normal;
            } else {
                d.normal = n;
            }
            let v = &self.state.minions[m.index()];
            let r = if v.is_ally() {
                crate::combat::resolve_life_damage(v.blood, d)
            } else {
                let heal = self.state.heal_per_blood(m);
                crate::combat::resolve_damage_healing(v.blood, d, v.in_torpor, heal)
            };
            self.state.lose_blood(m, r.blood_burned);
            if r.burned {
                self.lifeless(m);
            } else if r.wounded {
                wounded.push(m);
            }
        }
        if !wounded.is_empty() {
            self.minions_to_torpor(&wounded);
        }
    }

    /// The action's card, out of play since it was played, to where it
    /// goes as the action ends: its ash heap, unless it entered play,
    /// returned, or its card says otherwise. As the action ends, or with
    /// the game (an oust that leaves one Methuselah).
    pub(crate) fn place_action_card(&mut self) {
        let Some(a) = self.action.as_ref() else {
            return;
        };
        let seat = a.seat;
        if let Some(lobby) = a.lobby {
            // Charming Lobby goes where an action card does; the card it
            // named, once played, where a political action card does.
            let named = a.card.filter(|_| a.named_played);
            if let Some(play) = named {
                if !a.card_entered_play && !a.card_returned {
                    let s = &mut self.state.seats[seat.index()];
                    if cards::removed_once_played(play.card, play.mode) {
                        s.removed.put(play.card, *play.copy);
                    } else {
                        s.ash.put(play.card, *play.copy);
                    }
                }
            }
            let s = &mut self.state.seats[seat.index()];
            if a.card_to_hand {
                s.hand.put(lobby.card, *lobby.copy);
            } else if a.card_to_library_top {
                s.library.put(lobby.card, *lobby.copy);
            } else if a.card_to_library {
                s.library.put(lobby.card, *lobby.copy);
                s.library.shuffle(&mut self.rng);
            } else {
                s.ash.put(lobby.card, *lobby.copy);
            }
            return;
        }
        if let Some(play) = a.card {
            // Entered play as it resolved: its own flag, never a same-named
            // card already on the minion (a second Raven Spy employed).
            if !a.card_entered_play
                && !a.card_returned
                && self.played_from_removing_store(play.from)
            {
                let owner = self.played_card_owner(seat, play.from);
                self.state.seats[owner.index()]
                    .removed
                    .put(play.card, *play.copy);
            } else if cards::removed_once_played(play.card, play.mode)
                || a.outcome == Some(Outcome::Successful)
                    && cards::lookup(play.card).is_some_and(|d| {
                        d.modes[play.mode as usize]
                            .effects
                            .contains(&Effect::RemoveThisCardOnResolution)
                    })
            {
                self.state.seats[seat.index()]
                    .removed
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned && a.card_to_hand {
                // Tangle Atropos' Hand: back in hand, discarded down after.
                self.state.seats[seat.index()]
                    .hand
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned && a.card_to_library_top {
                // Shroudsight: on the library's top, not shuffled.
                self.state.seats[seat.index()]
                    .library
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned && a.card_to_library {
                // Epikasta Rigatos: to the library instead, shuffled.
                let lib = &mut self.state.seats[seat.index()].library;
                lib.put(play.card, *play.copy);
                lib.shuffle(&mut self.rng);
            } else if !a.card_entered_play
                && !a.card_returned
                && a.store_card_in
                    .is_some_and(|c| self.state.cards[c.index()].present())
            {
                let c = a.store_card_in.expect("a card in play");
                self.state.cards[c.index()]
                    .stored
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned {
                match a
                    .store_card_on
                    .filter(|&m| self.state.minions[m.index()].present())
                {
                    Some(m) => self.state.minions[m.index()]
                        .stored
                        .0
                        .put(play.card, *play.copy),
                    // Another Methuselah's inscribed card: its owner's.
                    None => {
                        let owner = match play.from {
                            Some(f) if !crate::state::virtual_source(f) => {
                                self.played_card_owner(seat, play.from)
                            }
                            _ => seat,
                        };
                        self.state.seats[owner.index()]
                            .ash
                            .put(play.card, *play.copy)
                    }
                }
            }
        }
    }

    /// The political action card the action's referendum was called with,
    /// still bound for the ash heap; never Charming Lobby's named card
    /// (Echo of Harmonies [MEL]).
    pub(crate) fn political_card_to_ash(&self, a: &ActionCtx) -> bool {
        a.lobby.is_none()
            && self.card_bound_for_ash(a).is_some_and(|c| {
                LIBRARY[c as usize]
                    .types
                    .contains(&crate::library::CardType::PoliticalAction)
            })
    }

    /// Gift of Bellona [VAL]: the pool and blood the blocked action's weapon
    /// from hand costs equipped now, outside the action — the equipping
    /// minion's printed reductions only (ANK 20230824) — if its
    /// requirements are met and it is payable.
    pub(crate) fn action_weapon_cost(&self, a: &ActionCtx) -> Option<(i32, u8)> {
        let play = a.card?;
        let st = &self.state;
        let acting = a.acting;
        if !a.printed_ctx(st, None).equip_weapon
            || a.card_entered_play
            || self.card_bound_for_ash(a) != Some(play.card)
            || !self.equip_requirements_met(acting, play.card)
        {
            return None;
        }
        let mut pool = cards::pool_cost(st, a.seat, play.card, Target::Minion(acting));
        let mut blood = cards::blood_cost(st, play.card, play.x);
        st.printed_cost_off(acting, play.card, play.mode)
            .apply(&mut pool, &mut blood);
        (st.seats[a.seat.index()].pool >= pool && st.minions[acting.index()].blood >= blood)
            .then_some((pool, blood))
    }

    /// The action was taken with an action card that `place_action_card`
    /// puts in its player's ash heap (Hay Ride).
    pub(crate) fn action_card_to_ash(&self, a: &ActionCtx) -> bool {
        self.card_bound_for_ash(a).is_some_and(|c| {
            a.lobby.is_some()
                || LIBRARY[c as usize]
                    .types
                    .contains(&crate::library::CardType::Action)
        })
    }

    /// The card the action was taken with, if `place_action_card` puts it
    /// in its player's ash heap: Charming Lobby, else the action's card.
    pub(crate) fn card_bound_for_ash(&self, a: &ActionCtx) -> Option<u16> {
        let elsewhere = a.card_to_hand || a.card_to_library || a.card_to_library_top;
        if let Some(lobby) = a.lobby {
            return (!elsewhere).then_some(lobby.card);
        }
        a.card
            .filter(|play| {
                !a.card_entered_play
                    && !a.card_returned
                    && !elsewhere
                    && !self.played_from_removing_store(play.from)
                    && !cards::removed_once_played(play.card, play.mode)
            })
            .map(|play| play.card)
    }

    /// The cards Shroudsight may move to the library's top now: the action
    /// card bound for the ash heap; [NEC], each card played this action by
    /// its player now in their ash heap. One option per card.
    fn ash_to_top_cards(&self, a: &ActionCtx) -> Vec<u16> {
        let Some(any_played) = a.ash_to_top else {
            return Vec::new();
        };
        let mut out: Vec<u16> = self.card_bound_for_ash(a).into_iter().collect();
        if any_played {
            let ash = &self.state.seats[a.seat.index()].ash;
            out.extend(
                a.played_copies
                    .iter()
                    .filter(|&&(s, card, copy)| {
                        s == a.seat
                            && ash.pairs().any(|(c, k)| {
                                c == card && (copy == crate::copies::CopyId::NONE || k == copy)
                            })
                    })
                    .map(|&(_, card, _)| card),
            );
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Shroudsight's move: the action card, from its way to the ash heap;
    /// else a card played this action, by its copy where it has one.
    fn ash_card_to_library_top(&mut self, card: u16) {
        let a = self.action.as_ref().expect("action context");
        let seat = a.seat;
        if self.card_bound_for_ash(a) == Some(card) {
            self.action.as_mut().expect("action").card_to_library_top = true;
            return;
        }
        let copies: Vec<crate::copies::CopyId> = a
            .played_copies
            .iter()
            .filter(|&&(s, c, _)| s == seat && c == card)
            .map(|&(.., k)| k)
            .collect();
        let s = &mut self.state.seats[seat.index()];
        let k = (0..s.ash.len())
            .rev()
            .find(|&k| {
                s.ash.copy(k) != crate::copies::CopyId::NONE && copies.contains(&s.ash.copy(k))
            })
            .or_else(|| s.ash.iter().rposition(|&c| c == card));
        if let Some(k) = k {
            let (c, copy) = s.ash.take(k);
            s.library.put(c, copy);
        }
    }

    /// "Until the end of the next action" (Spirit Marionette [OBE]): an
    /// action over, the minions taken before it go back; one taken during
    /// it waits for the next (owner, rules-qa 124.218).
    pub(crate) fn next_action_ended(&mut self) {
        for i in 0..self.state.minions.len() {
            let v = &mut self.state.minions[i];
            if !v.in_play {
                continue;
            }
            if let Some(t) = v.temp.as_mut() {
                match t.until {
                    crate::state::TempUntil::ActionEnd(1) => {
                        let back = t.from;
                        self.return_temporary(i, back);
                    }
                    crate::state::TempUntil::ActionEnd(2) => {
                        t.until = crate::state::TempUntil::ActionEnd(1);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Vicissitude Poisoning: a bearer whose live capacity is below its
    /// card's counters burned as the action or combat ends (LSJ 19970228;
    /// burned again after a replaced burn, LSJ 20001122).
    pub(crate) fn burn_poisoned(&mut self) {
        let st = &self.state;
        let burn: Vec<(CardId, MinionId)> = st
            .in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::HostBurnedAtCountersOverCapacity)
            .filter_map(|l| {
                let c = &st.cards[l.source.index()];
                let m = c.bearer()?;
                let over = st.minions[m.index()].present()
                    && st.capacity_of(m).is_some_and(|k| c.counters > k);
                over.then_some((l.source, m))
            })
            .collect();
        for (c, m) in burn {
            if self.state.minions[m.index()].present() {
                let cause = Cause::Effect(crate::notes::Source::Card(c));
                self.caused(cause, |e| e.burn_minion(m));
            }
        }
    }

    pub(crate) fn end_action(&mut self) {
        self.burn_poisoned();
        for c in self.failed_block_burns() {
            self.burn_card_in_play(c);
        }
        let gone = self
            .action
            .as_mut()
            .map_or(Vec::new(), |a| std::mem::take(&mut a.remove_at_end));
        for m in gone {
            if self.state.minions[m.index()].in_play {
                self.remove_from_game(m);
            }
        }
        // Donatien: a bleed action blocked or failed, its Methuselah's
        // (LSJ 19990427).
        if let Some(a) = self.action.as_ref() {
            if a.kind == ActionKind::Bleed
                && matches!(a.outcome, Some(Outcome::Blocked | Outcome::Failed))
            {
                self.state.seats[a.seat.index()].failed_bleed_turn =
                    crate::state::SparseOption(Some(self.state.turn));
            }
        }
        // Trophy: Diablerie, every copy on the diablerist (LSJ 20050222).
        if let Some(d) = self.action.as_ref().and_then(|a| a.diablerist) {
            let burn: Vec<CardId> = self
                .state
                .in_play_layers()
                .filter(|l| l.modifier == cards::Modifier::BurnsAfterBearerDiablerizes)
                .map(|l| l.source)
                .filter(|&c| {
                    self.state.cards[c.index()].present()
                        && self.state.cards[c.index()].host == Some(d)
                })
                .collect();
            for c in burn {
                self.burn_card_in_play(c);
            }
        }
        // Spirit Marionette [OBE]: the next action, any minion's (owner,
        // rules-qa 124.218), its after-resolution effects done (LSJ
        // 20030219), back as it is (LSJ 20010119).
        self.next_action_ended();
        // Under the Skin [AUS][PRE]: the referendum passed, still ready.
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.lock_if_passed);
            if a.referendum_passed {
                for m in due {
                    if self.state.minions[m.index()].ready() {
                        self.state.minions[m.index()].locked = true;
                    }
                }
            }
        }
        // Gracis Nostinus: the younger vampires failing to block him lock.
        if let Some(a) = self.action.as_ref() {
            let st = &self.state;
            let gracis = st.printed_mod(
                a.acting,
                cards::Stat::LockFailedYoungerBlockers,
                crate::state::PrintedCtx::default(),
            ) > 0;
            let lock: Vec<MinionId> = if gracis {
                a.failed_attempts
                    .iter()
                    .map(|&(m, _)| m)
                    .filter(|&m| st.minions[m.index()].present() && st.younger_than(m, a.acting))
                    .collect()
            } else {
                Vec::new()
            };
            // Spider: blocked, the blocker still ready at the action's end.
            let spider = st.printed_mod(
                a.acting,
                cards::Stat::BurnsIfBlockerReady,
                crate::state::PrintedCtx::default(),
            );
            let burn = (spider > 0
                && a.blocker.is_some_and(|b| st.minions[b.index()].ready())
                && st.minions[a.acting.index()].present())
            .then_some((a.acting, spider as u8));
            for m in lock {
                self.state.minions[m.index()].locked = true;
            }
            if let Some((m, n)) = burn {
                let by = Cause::Effect(crate::notes::Source::Minion(m));
                self.caused(by, |e| e.state.burn_blood(m, n));
            }
        }
        self.unsuccessful_attempt_burns();
        self.ally_blocker_burns();
        self.finish_action();
        self.burn_one_on_success();
        self.burn_one_on_burning();
        // "Burn all surge counters … at the end of the action" (Surge).
        for (id, r) in self.fired_riders(cards::Hook::ActionEnds, &crate::plays::HookAt::ANY) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, cards::Hook::ActionEnds);
            }
        }
        // Big Game: after all its combats, if still ready.
        if let Some(a) = self.action.as_ref().filter(|a| a.unlock_at_end) {
            let m = a.acting;
            if self.state.minions[m.index()].ready() {
                self.unlock_minion(m);
            }
        }
        // Blanche Hill: after her successful hunt, once each turn.
        if let Some(a) = self
            .action
            .as_ref()
            .filter(|a| a.is_hunt() && matches!(a.outcome, Some(Outcome::Successful)))
        {
            let m = a.acting;
            let v = &self.state.minions[m.index()];
            let may = v.ready()
                && v.locked
                && v.hunted_turn == Some(self.state.turn)
                && v.hunted_action.0 == self.state.action_serial
                && !self
                    .state
                    .turn_uses
                    .contains(&crate::state::once_unlock_key(m))
                && self.state.printed_mod(
                    m,
                    Stat::MayUnlockAfterSuccessfulHunt,
                    crate::state::PrintedCtx::default(),
                ) > 0;
            if may {
                self.interrupts.push(crate::draws::Interrupt::MayUnlock {
                    seat: v.owner,
                    minion: m,
                    once_each_turn: true,
                    blood: 0,
                });
            }
        }
        // Strix [str]: its blocker, after all the combats, if still ready.
        let blockers: Vec<MinionId> = self.action.as_ref().map_or(Vec::new(), |a| {
            a.unlock_at_end_if_blocked
                .iter()
                .copied()
                .filter(|m| a.blocked_by.contains(m))
                .collect()
        });
        for m in blockers {
            if self.state.minions[m.index()].ready() {
                self.unlock_minion(m);
            }
        }
        // Rumble: blocked or not, the acting vampire not ready at the end.
        if let Some(a) = self.action.as_ref() {
            let n = a.card_effects().iter().find_map(|e| match e {
                Effect::BurnPoolAtEndIfNotReady(n) => Some(*n),
                _ => None,
            });
            if let Some(n) = n.filter(|_| !self.state.minions[a.acting.index()].ready()) {
                let mut loss = vec![0; self.state.seats.len()];
                loss[a.seat.index()] = n as i32;
                let by = Cause::Effect(a.cause_source());
                self.caused(by, |e| e.burn_pool_batch(&loss));
            }
        }
        // Infernal Servitor: "after it performs a successful action" (a
        // fizzled action is successful, rules-qa 56.1).
        if let Some(a) = self.action.as_ref() {
            let m = a.acting;
            let successful = matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled));
            if successful && self.state.minions[m.index()].present() && self.servitor(m) {
                self.remove_from_game(m);
            }
        }
        self.last_outcome = self.action.as_ref().and_then(|a| a.outcome);
        self.drop_action();
        // Back to the acting seat's minion phase, unless the action ended the
        // game (an oust that left one Methuselah).
        if self.state.living() > 1 {
            self.flow = Flow::MinionPhase;
        } else {
            self.flow = Flow::GameOver;
        }
    }

    /// Maskini: as the action ends, n blood, once, if its action was
    /// blocked or failed (a fizzle succeeds, rules-qa 56.1) or its
    /// attempts to block failed.
    fn unsuccessful_attempt_burns(&mut self) {
        let st = &self.state;
        if !st.printed_in_play(Stat::BurnsAfterUnsuccessfulAttempt) {
            return;
        }
        let a = self.action.as_ref().expect("action context");
        let failed_action = matches!(a.outcome, Some(Outcome::Blocked | Outcome::Failed));
        let mut who: Vec<MinionId> = a
            .failed_attempts
            .iter()
            .map(|&(m, _)| m)
            // A later attempt of its blocked: it blocked.
            .filter(|m| !a.blocked_by.contains(m))
            .chain(failed_action.then_some(a.acting))
            .collect();
        who.sort_unstable_by_key(|m| m.0);
        who.dedup();
        let burns: Vec<(MinionId, u8)> = who
            .into_iter()
            .filter(|&m| st.minions[m.index()].present())
            .filter_map(|m| {
                let n = st.printed_mod(
                    m,
                    Stat::BurnsAfterUnsuccessfulAttempt,
                    crate::state::PrintedCtx::default(),
                );
                (n > 0).then_some((m, n as u8))
            })
            .collect();
        for (m, n) in burns {
            let by = Cause::Effect(crate::notes::Source::Minion(m));
            self.caused(by, |e| e.state.burn_blood(m, n));
        }
    }

    /// Kamiri wa Itherero: an ally whose block of his action led to
    /// combat burns as the action ends; the rule's burn, not his (ANK
    /// 20181022: no "acting minion burned" reader sees it).
    fn ally_blocker_burns(&mut self) {
        let a = self.action.as_ref().expect("action context");
        if a.doomed_blockers.is_empty() {
            return;
        }
        let doomed = a.doomed_blockers.clone();
        let burned = a.burned_owners.len();
        for b in doomed {
            if self.state.minions[b.index()].present() {
                self.burn_minion(b);
            }
        }
        if let Some(a) = self.action.as_mut() {
            a.burned_owners.truncate(burned);
        }
    }

    /// `m` is an ally whose card is removed after its successful action or
    /// without an infernal vampire of its controller's (Infernal Servitor).
    pub(crate) fn servitor(&self, m: MinionId) -> bool {
        let st = &self.state;
        st.minions[m.index()].kind.ally_card().is_some_and(|card| {
            cards::lookup(card).is_some_and(|d| {
                d.modes.iter().any(|md| {
                    md.effects
                        .contains(&Effect::RemovedAfterSuccessOrWithoutInfernal)
                })
            })
        })
    }

    /// Infernal Servitor: removed from the game once its controller
    /// controls no infernal vampire.
    pub(crate) fn settle_servitors(&mut self) {
        let st = &self.state;
        let gone: Vec<MinionId> = (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.present()
                    && v.is_ally()
                    && self.servitor(m)
                    && !st
                        .minions_of(v.owner)
                        .any(|o| st.minions[o.index()].is_vampire() && st.is_infernal(o))
            })
            .collect();
        for m in gone {
            self.remove_from_game(m);
        }
    }

    /// The rescue's blood cost as things stand: 2, the torpid surcharge,
    /// the rescued vampire's own change, less discounts, never below 0.
    fn rescue_cost_now(&self, acting: MinionId, target: MinionId) -> u8 {
        let (discount, _) = self.state.rescue_discount(acting, target);
        let own = self.state.printed_mod(
            target,
            Stat::RescueCost,
            crate::state::PrintedCtx::default(),
        );
        let surcharge = self.state.torpid_surcharge(Some(acting), target) as i32;
        (2 + own + surcharge - discount as i32).max(0) as u8
    }

    /// As the rescue is announced: the part of its cost the acting vampire
    /// pays (rules-qa 48.8), the splits the blood allows now, else all.
    pub(crate) fn rescue_request(&self) -> DecisionRequest {
        let a = self.action.as_ref().expect("action context");
        let st = &self.state;
        let target = a.torpor_target.expect("target");
        let acting = st.minions[a.acting.index()].blood;
        let t = st.minions[target.index()].blood;
        let cost = self.rescue_cost_now(a.acting, target);
        let mut splits: Vec<u8> = (0..=cost)
            .filter(|&k| acting >= k && t >= cost - k)
            .collect();
        if splits.is_empty() {
            splits = (0..=cost).collect();
        }
        let options = splits
            .into_iter()
            .map(|k| Choice::PayRescue { from_acting: k })
            .collect();
        DecisionRequest::new(self.acting_seat(), WindowLabel::RescueCost, options)
    }

    /// The split chosen as the rescue is announced: the action goes on.
    pub(crate) fn rescue_declare(&mut self, from_acting: u8) {
        self.action.as_mut().expect("action context").rescue_split = Some(from_acting);
        self.flow = Flow::Action;
    }

    /// The card granting the action, still in play, moves to `to`;
    /// Derange's clan and sect move with it (LSJ 20070707).
    pub(crate) fn move_source_card(&mut self, c: CardId, to: MinionId) {
        if !self.state.cards[c.index()].present() {
            return;
        }
        if let Some(from) = self.state.cards[c.index()].host {
            let d = self.state.minions[from.index()].deranged;
            if let Some((clan, sect, id)) = d.filter(|&(.., id)| id == c) {
                self.state.minions[from.index()].deranged = self.state.override_without(from, c);
                self.state.minions[from.index()]
                    .clan_overrides
                    .0
                    .retain(|&(_, k)| k != id);
                self.state.minions[to.index()].deranged = d;
                self.consider(to, sect, id);
                self.clan_override(to, clan, id, false);
            }
        }
        self.state.set_host(c, to);
    }

    pub(crate) fn rescue_apply(&mut self, from_acting: u8) {
        let a = self.action.as_ref().expect("action context");
        let (acting, target) = (a.acting, a.torpor_target.expect("target"));
        let (cost, gain) = (a.rescue_cost, a.rescue_gain);
        let paid = Cause::Cost(a.cause_source());
        self.caused(paid, |e| {
            e.state.lose_blood(acting, from_acting);
            e.state.lose_blood(target, cost - from_acting);
        });
        self.action.as_mut().expect("action context").blood_cost += cost;
        self.rescued(acting, target, gain);
        self.after_resolution();
    }

    /// Blade Clot: an older rescuer burns them all (PIB 20150122), as the
    /// clots' player reads capacities.
    pub(crate) fn rescue_clots(&mut self, acting: MinionId, target: MinionId) {
        let by = self.state.minions[target.index()]
            .clots_by
            .unwrap_or(self.state.minions[acting.index()].owner);
        if self.state.younger_by(target, acting, by) {
            self.state.minions[target.index()].clots = 0;
        }
    }

    /// Rescued by `acting`: to the ready region, lock state untouched,
    /// `gain` blood, the rescuer's "rescues a vampire you control" riders
    /// (Minor Boon).
    pub(crate) fn rescued(&mut self, acting: MinionId, target: MinionId, gain: u8) {
        self.leave_torpor(target);
        self.state.gain_blood(target, gain);
        let yours = self.state.minions[target.index()].owner;
        let on = |c: &CardInPlay| c.bearer() == Some(acting);
        for (id, r) in self.fired_riders(Hook::HostRescuesYours, &HookAt::on(&on)) {
            if self.state.card_controller(id) == yours {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, Hook::HostRescuesYours);
                }
            }
        }
    }

    /// An ally enters play in `seat`'s ready region, unlocked, with its printed
    /// life and any entrant bonus (`GameState::entrant_life_bonus`; rulebook
    /// "Ally cards"): a minion and its card in play, linked; it cannot act this
    /// turn (rulebook "Recruit Ally").
    pub(crate) fn recruit_ally(
        &mut self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        mode: u8,
        x: u8,
    ) -> MinionId {
        // The version's type line: printed, or its superior mode's ("[ANI]
        // As above, but this ally has 2 life and 1 strength").
        let body = cards::lookup(card)
            .and_then(|d| {
                d.modes[mode as usize].effects.iter().find_map(|e| match e {
                    Effect::Version(b) => Some(*b),
                    _ => None,
                })
            })
            .or(LIBRARY[card as usize].body)
            .expect("an ally's type line");
        // "Zombies you recruit get +1 starting life" (Ashur-uballit).
        let mut body = body;
        if LIBRARY[card as usize]
            .labels
            .contains(&crate::library::Label::Zombie)
        {
            body.life += self.state.zombie_life_bonus(seat);
        }
        body.life += self.state.entrant_life_bonus(LIBRARY[card as usize].labels);
        let life = body.life;
        let m = MinionId(self.state.minions.len() as u32);
        // An X-cost ally's X, set as it is recruited (Khobar Towers; ANK
        // 20170716).
        let id = self.enter_play(CardInPlay {
            body: Some(m),
            fixed_x: x,
            ..CardInPlay::entering(card, copy, seat, None, mode)
        });
        self.state.minions.push(crate::state::Minion {
            recruited: true,
            ..crate::state::Minion::new(
                seat,
                crate::state::MinionKind::Ally { card, id, body },
                life,
            )
        });
        // Its text in play: layers on the ally itself (`CardInPlay::bearer`).
        let ctx = PlayCtx::new(seat, card, mode, Some(m), Target::Minion(m), x);
        self.apply_entry_effects(&ctx, id, false);
        // Gone at once (Reanimated Corpse with no counter).
        if !self.state.minions[m.index()].in_play {
            return m;
        }
        self.enter_card_contest(m);
        self.entered_play_riders(m);
        m
    }

    /// Minion `m` just put in play: a Gran Madre di Dio of its controller's
    /// predator or prey locks it, out of the unlock phase, and a vampire
    /// younger than its bearer burns 1 blood (each such card).
    pub(crate) fn entered_play_riders(&mut self, m: MinionId) {
        if self.phase() == crate::game::Phase::Unlock {
            return;
        }
        let st = &self.state;
        let owner = st.minions[m.index()].owner;
        let bearers: Vec<(Option<MinionId>, SeatId)> = st
            .in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::LocksEnteringFromNeighbours)
            .filter(|l| {
                let c = st.card_controller(l.source);
                c != owner && (st.prey(c) == owner || st.predator(c) == owner)
            })
            .map(|l| {
                let c = &st.cards[l.source.index()];
                (c.bearer(), c.owner)
            })
            .collect();
        if bearers.is_empty() {
            return;
        }
        self.state.minions[m.index()].locked = true;
        for (b, by) in bearers {
            let younger = self.state.minions[m.index()].is_vampire()
                && b.is_some_and(|b| self.state.younger_by(m, b, by));
            if younger {
                self.state.burn_blood(m, 1);
            }
        }
    }

    /// Put the master card `card` on `m`, not played in the normal fashion
    /// (no cost, no requirement, nothing to cancel; rules-qa 119.1), its
    /// first mode's effects applying as it enters play (Childe of the
    /// Revolution's Discipline card).
    pub(crate) fn put_on_minion(
        &mut self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        m: MinionId,
    ) {
        let def = cards::lookup(card).expect("a defined card");
        let ctx = PlayCtx {
            copy: crate::copies::Untracked(copy),
            ..PlayCtx::new(seat, card, 0, None, Target::Minion(m), 0)
        };
        let mut in_play = None;
        for &e in def.modes[0].effects {
            self.apply_card_effect(e, &ctx, &mut in_play);
        }
        // Its Discipline chosen now, as when played (LSJ 20071001-1).
        if let Some(card) =
            in_play.filter(|_| def.modes[0].terms == Some(cards::Terms::AnyDiscipline))
        {
            self.interrupts.insert(
                0,
                crate::draws::Interrupt::PlacedDiscipline {
                    seat,
                    card,
                    among: &[],
                },
            );
        }
    }

    /// A retainer enters play on the acting minion with its version's life
    /// (rulebook "Employ Retainer"). `outside_action`: employed by an effect
    /// (Pack Alpha), no employ action's riders (Feral Hound).
    pub(crate) fn put_retainer(
        &mut self,
        seat: SeatId,
        acting: MinionId,
        play: PlayCtx,
        outside_action: bool,
    ) -> crate::state::CardId {
        let def = cards::lookup(play.card).expect("definition");
        // Enkidu, The Noah: his successful employ action unlocks him at the
        // end of the turn.
        if !outside_action
            && self.state.printed_mod(
                acting,
                cards::Stat::UnlockAfterEmploy,
                crate::state::PrintedCtx::default(),
            ) > 0
        {
            self.state.unlock_at_end_of_turn(acting);
        }
        let life = def.modes[play.mode as usize]
            .effects
            .iter()
            .find_map(|e| match e {
                Effect::EmployRetainer { life } => Some(*life),
                _ => None,
            })
            .expect("a retainer's life");
        // "Zombies … you employ get +1 starting life" (Ashur-uballit),
        // "Wraiths come into play with 1 additional life" (Carmine
        // Giovanni): its starting life, fixed as it enters (rules-qa
        // 124.147; advanced rules §5.5.2).
        let bonus = if LIBRARY[play.card as usize]
            .labels
            .contains(&crate::library::Label::Zombie)
        {
            self.state.zombie_life_bonus(seat)
        } else {
            0
        } + self
            .state
            .entrant_life_bonus(LIBRARY[play.card as usize].labels);
        // "Put Charnas on a minion": the employ action's target; put in
        // play otherwise, on the playing minion (LSJ 20090824).
        let host = match (def.modes[play.mode as usize].target, play.target) {
            (Some(_), Target::Minion(t)) if !outside_action => t,
            _ => acting,
        };
        let id = self.enter_play(CardInPlay {
            counters: life + bonus,
            extra_life: crate::state::Sparse(bonus),
            ..CardInPlay::entering(play.card, *play.copy, seat, Some(host), play.mode)
        });
        let ctx = PlayCtx {
            target: Target::Minion(host),
            ..play
        };
        self.apply_entry_effects(&ctx, id, outside_action);
        self.enter_library_contest(id);
        id
    }

    /// Tainted Spring on retainer `id`: +n to the damage it inflicts, of
    /// its kind, and +life life.
    fn boost_retainer(&mut self, id: crate::state::CardId, n: u8, life: u8) {
        let extra = self.state.layers.iter().find_map(|l| match l.modifier {
            cards::Modifier::RetainerDamage(_) if l.source == id => {
                Some(cards::Modifier::RetainerDamage(n))
            }
            cards::Modifier::RetainerDamageClose { when, .. } if l.source == id => {
                Some(cards::Modifier::RetainerDamageClose { n, when })
            }
            _ => None,
        });
        if let Some(modifier) = extra {
            self.state.layers.push(cards::Layer {
                scope: Scope::InPlay,
                modifier,
                source: id,
            });
        }
        self.state.cards[id.index()].counters += life;
        self.state.cards[id.index()].extra_life.0 += life;
    }

    /// The effects of a minion card entering play from its mode (layers),
    /// the action's own announcement effects aside.
    fn apply_entry_effects(&mut self, ctx: &PlayCtx, id: CardId, outside_action: bool) {
        let Some(def) = cards::lookup(ctx.card) else {
            return;
        };
        let mut in_play = Some(id);
        for e in def.modes[ctx.mode as usize].effects {
            match *e {
                // Read as the action began (Cry Wolf's "if blocked").
                Effect::DeclareAction(_)
                | Effect::AddStealth(_)
                | Effect::EmployRetainer { .. }
                | Effect::IfBlocks(_)
                | Effect::Version(_) => {}
                // No employ action to have succeeded.
                Effect::UnlockActor | Effect::UnlockActorAtDiscard if outside_action => {}
                // The acting minion, at the action's resolution (Feral
                // Hound).
                Effect::UnlockActor => {
                    self.unlock_minion(ctx.actor.expect("actor"));
                }
                Effect::ActsWhenRecruited => {
                    self.state.minions[ctx.actor.expect("the entering ally").index()].recruited =
                        false;
                }
                Effect::UnlockRecruiterOnFirst
                | Effect::RemembersRecruiter
                | Effect::RecruiterUnlocksAtEndOfTurn
                | Effect::MayRepeatThisTurn => {}
                Effect::CannotGainLife => {
                    self.state.minions[ctx.actor.expect("the entering ally").index()]
                        .no_life_gain = true;
                }
                Effect::EntryDisciplineMasterFromHandOrBurn => {
                    self.interrupts
                        .push(crate::draws::Interrupt::DisciplineSearch {
                            seat: ctx.seat,
                            minion: ctx.actor.expect("the entering ally"),
                            named: &[],
                            left: 1,
                            entering: false,
                            hand_or_burn: true,
                            no_hand: false,
                            library_only: false,
                            by_card: true,
                        });
                }
                Effect::EntryRemoveFromAshOrBurn => {
                    self.interrupts
                        .push(crate::draws::Interrupt::EntryRemoveOrBurn {
                            seat: ctx.seat,
                            ally: ctx.actor.expect("the entering ally"),
                            left: 1,
                            taken: 0,
                            any: false,
                        });
                }
                // Not replaced: not played (advanced rules §1.9.8).
                Effect::EntryStoreFromHand(of) => {
                    let ally = ctx.actor.expect("the entering ally");
                    let card = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .find(|c| self.state.cards[c.index()].body == Some(ally));
                    if let Some(card) = card {
                        self.interrupts.push(crate::draws::Interrupt::StoreOwnHand {
                            seat: ctx.seat,
                            card,
                            left: 1,
                            of,
                            replace: false,
                            earmarked: false,
                            optional: true,
                            payer: None,
                        });
                    }
                }
                Effect::UsesStoredCard => {}
                Effect::EntryRemoveForLife => {
                    self.interrupts
                        .push(crate::draws::Interrupt::EntryRemoveForLife {
                            seat: ctx.seat,
                            ally: ctx.actor.expect("the entering ally"),
                        });
                }
                Effect::EntryStoreEquipmentUpTo(n) => {
                    let ally = ctx.actor.expect("the entering ally");
                    let card = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .find(|c| self.state.cards[c.index()].body == Some(ally));
                    if let Some(card) = card {
                        self.interrupts.push(crate::draws::Interrupt::StoreUpTo {
                            seat: ctx.seat,
                            card,
                            left: n,
                            from_ash: false,
                        });
                    }
                }
                Effect::EntryRemoveAshCardsOrBurn(n) => {
                    self.interrupts
                        .push(crate::draws::Interrupt::EntryRemoveOrBurn {
                            seat: ctx.seat,
                            ally: ctx.actor.expect("the entering ally"),
                            left: n,
                            taken: 0,
                            any: true,
                        });
                }
                // Reanimated Corpse: none, out of the game at once (LSJ
                // 20071015).
                Effect::EntryCountersXPlus(n) => {
                    let k = ctx.x + n;
                    self.state.cards[id.index()].counters = k;
                    if k == 0 {
                        let ally = ctx.actor.expect("the entering ally");
                        self.remove_from_game(ally);
                    }
                }
                Effect::EntryBurnAllyOrRetainer => {
                    self.interrupts.push(crate::draws::Interrupt::EntryBurn {
                        seat: ctx.seat,
                        ally: ctx.actor.expect("the entering ally"),
                    });
                }
                e => self.apply_card_effect(e, ctx, &mut in_play),
            }
        }
    }

    /// "Only one … can be played or equipped in a game" (Flaming Candle): a
    /// card another card equips or puts in play is played too (rules-qa
    /// 38.7, 119.2).
    pub(crate) fn note_once_played(&mut self, card: u16) {
        if lib_requires(card, cards::Requirement::NotPlayedThisGame)
            && !self.state.once_played.contains(&card)
        {
            self.state.once_played.push(card);
        }
    }

    /// Whether `card` is one "only one … can be played or equipped in a
    /// game" already played.
    pub(crate) fn once_played_out(&self, card: u16) -> bool {
        lib_requires(card, cards::Requirement::NotPlayedThisGame)
            && self.state.once_played.contains(&card)
    }

    /// Put an equipment card from outside play on `acting` (or on its play's
    /// target: Bloodstone's `EquipOntoTarget`), its cost paid: its mode's own
    /// effects apply, and a unique enters contest.
    pub(crate) fn put_equipment(
        &mut self,
        seat: SeatId,
        acting: MinionId,
        play: PlayCtx,
    ) -> Option<CardId> {
        let def = cards::lookup(play.card).expect("definition");
        self.note_once_played(play.card);
        // "Put this equipment on any minion" (Bloodstone): the play's
        // target, a search's being the acting minion (LSJ 20090824).
        let onto = def.modes[play.mode as usize]
            .effects
            .contains(&Effect::EquipOntoTarget);
        let host = match play.target {
            Target::Minion(t) if onto => t,
            _ => acting,
        };
        let ctx = PlayCtx {
            target: Target::Minion(host),
            ..play
        };
        // Filchware's Pawn Shop: another Methuselah's card stays theirs,
        // controlled with its bearer; so does one used from another's
        // Inscription.
        let owner = match self.action.as_ref().and_then(|a| a.ash_pick) {
            Some((from, _)) => from,
            None => self.played_card_owner(seat, play.from),
        };
        let id = self.enter_play(CardInPlay::entering(
            play.card,
            *play.copy,
            owner,
            Some(host),
            play.mode,
        ));
        self.state.cards[id.index()].fixed_x = play.x;
        if onto {
            self.state.cards[id.index()].by = Some(acting);
        }
        let mut in_play = Some(id);
        for e in def.modes[play.mode as usize]
            .effects
            .iter()
            .filter(|e| !matches!(e, Effect::DeclareAction(_) | Effect::AddStealth(_)))
        {
            // Incriminating Videotape: the minion its play chose; equipped
            // by another card, one chosen now (LSJ 20090506).
            if *e == Effect::ChooseTarget && !onto {
                match play.target {
                    Target::Minion(t) if t != acting => {
                        self.state.cards[id.index()].chosen = vec![t]
                    }
                    _ => self
                        .interrupts
                        .push(crate::draws::Interrupt::ChooseForCard {
                            seat,
                            card: id,
                            clan: None,
                            second: false,
                            of: Some(self.state.prey(seat)),
                        }),
                }
                continue;
            }
            self.apply_card_effect(*e, &ctx, &mut in_play);
        }
        // Mokolé Blood: its search, before the contest (ANK 20221028),
        // `finish_store_search` contesting it.
        let search = def.modes[play.mode as usize]
            .effects
            .iter()
            .find_map(|e| match *e {
                Effect::SearchStore { n, filter, from } => Some((n, filter, from)),
                _ => None,
            });
        match (in_play, search) {
            (Some(card), Some((left, filter, from))) => {
                self.interrupts.push(crate::draws::Interrupt::StoreSearch {
                    seat,
                    card,
                    left,
                    filter,
                    from,
                })
            }
            (Some(id), None) => self.enter_library_contest(id),
            (None, _) => {}
        }
        in_play
    }

    /// `play`'s equipment on `minion`, from `seat`'s hand: Topaz first looks
    /// at the prey's hand, however it was played (PIB 20150105-2), the card
    /// entering only if none is taken: "instead" (owner, 2026-11-02: rules-qa
    /// 107.6). None if that waits.
    pub(crate) fn equip_from_hand(
        &mut self,
        seat: SeatId,
        minion: MinionId,
        play: PlayCtx,
    ) -> Option<CardId> {
        let swaps = self.state.printed_mod(
            minion,
            cards::Stat::SwapsEquipmentFromPrey,
            crate::state::PrintedCtx::default(),
        ) > 0;
        if swaps {
            self.peek(seat, self.state.prey(seat));
            if !self.prey_equipment(seat, minion).is_empty() {
                self.interrupts
                    .push(crate::draws::Interrupt::SwapEquipFromPrey { seat, minion, play });
                return None;
            }
        }
        let id = self.put_equipment(seat, minion, play);
        // "After they equip this Dagger from your hand", however (LSJ
        // 20100421).
        if cards::lookup(play.card).is_some_and(|d| {
            d.modes[play.mode as usize]
                .effects
                .contains(&Effect::MaySecondCopyFromHandOrAsh)
        }) {
            self.interrupts
                .push(crate::draws::Interrupt::SecondCopyOnto {
                    seat,
                    minion,
                    card: play.card,
                });
        }
        id
    }

    /// The equipment names in `seat`'s prey's hand.
    pub(crate) fn prey_equipment(&self, seat: SeatId, on: MinionId) -> Vec<u16> {
        let prey = self.state.prey(seat);
        let st = &self.state;
        use crate::library::Label;
        // A second vehicle, its limit no requirement.
        let vehicle = st.cards.iter().any(|c| {
            c.present()
                && c.host == Some(on)
                && LIBRARY[c.card as usize].labels.contains(&Label::Vehicle)
        });
        let mut names: Vec<u16> = self.state.seats[prey.index()]
            .hand
            .iter()
            .copied()
            .filter(|&c| {
                let lib = &LIBRARY[c as usize];
                lib.types.contains(&crate::library::CardType::Equipment)
                    && !(vehicle && lib.labels.contains(&Label::Vehicle))
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// An "[X CONVICTION]" equipment found or named rather than played
    /// (Moise Kasavubu, Angel of Berlin): its X paid now, a conviction at a
    /// time (`Interrupt::XConvictions`; rules-qa 102.1).
    pub(crate) fn ask_x_convictions(&mut self, seat: SeatId, minion: MinionId, id: Option<CardId>) {
        let Some(id) = id else { return };
        let (card, mode) = (
            self.state.cards[id.index()].card,
            self.state.cards[id.index()].mode,
        );
        let x = cards::lookup(card).is_some_and(|d| {
            matches!(
                d.modes[mode as usize].terms,
                Some(cards::Terms::XConvictions)
            )
        });
        if x {
            self.interrupts.push(crate::draws::Interrupt::XConvictions {
                seat,
                minion,
                card: id,
            });
        }
    }

    /// The card at index `i` on `src` as `acting` would equip it, if it
    /// meets its requirements and can pay (Delivery Truck, Aaron Fletcher).
    /// Payable at its highest version, the version chosen after: no pool
    /// equipment's versions differ in cost (Tinglestripe's both require
    /// [myt]); one that does needs payability asked per version.
    pub(crate) fn stored_equip(
        &self,
        seat: SeatId,
        acting: MinionId,
        src: CardId,
        i: u8,
    ) -> Option<PlayCtx> {
        let c = &self.state.cards[src.index()];
        let card = c
            .stored
            .to_cards()
            .get(i as usize)
            .copied()
            .filter(|_| c.present())?;
        let ctx = PlayCtx {
            mode: self.equip_version(acting, card),
            ..found_play(seat, acting, card, c.stored.copy(i as usize))
        };
        (self.equip_requirements_met(acting, card) && self.payable_with_potential(&ctx, true))
            .then_some(ctx)
    }

    /// Could minion `m` equip with library card `card` as a card play would
    /// (requirements, "only one", no unique copy already its controller's:
    /// rules-qa 7.1)? Not without a definition.
    pub(crate) fn equip_requirements_met(&self, m: MinionId, card: u16) -> bool {
        self.equip_requirements_met_by(m, card, false)
    }

    /// `equip_requirements_met`, a unique copy held beside it if
    /// `uncontested` (Horrid Reality's weapon contests nothing).
    pub(crate) fn equip_requirements_met_by(
        &self,
        m: MinionId,
        card: u16,
        uncontested: bool,
    ) -> bool {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        is_equipment(card)
            && (uncontested || !st.controls_unique_copy(st.minions[m.index()].owner, card))
            && (lib.clans.is_empty()
                || st.clan_or_creed(m).is_some_and(|c| lib.clans.contains(&c)))
            && lib.path.is_none_or(|p| st.follows(m, p))
            && !lib.modes.is_empty()
            && cards::has_disciplines(st, m, card, 0)
            // "Requires an Anarch" (Elixir of Distillation): found or
            // stored, as from hand (ANK 20180817).
            && cards::lookup(card).is_none_or(|d| {
                let owner = st.minions[m.index()].owner;
                d.modes[0].requires.iter().all(|&r| {
                    !matches!(
                        r,
                        cards::Requirement::ActorTitleIn(_)
                            | cards::Requirement::ActorSectIn(_)
                            | cards::Requirement::ActorVampire
                    ) || cards::holds(r, st, owner, Some(m), None, None, None, None, false)
                })
            })
            && st.can_hold(m, card, &[])
            && !self.once_played_out(card)
    }

    /// The search of a successful Magic of the Smith: every equipment the
    /// vampire can equip and pay for (rules-qa 9.3), by card, or none; a
    /// search to hand, every card of its kind.
    pub(crate) fn search_request(
        &self,
        minion: MinionId,
        equip: &[cards::CardFilter],
        to_hand: Option<cards::CardFilter>,
        free: bool,
        hand: bool,
    ) -> DecisionRequest {
        let st = &self.state;
        let seat = self.acting_seat();
        // By card, not by position: the order of the library is hidden.
        let found = crate::state::distinct(&st.seats[seat.index()].library, |c| {
            if let Some(filter) = to_hand {
                return filter.matches(c);
            }
            // Payable with the reductions it could take once chosen
            // (rules-qa 38.5).
            equip.iter().all(|f| f.matches(c))
                && self.equip_requirements_met(minion, c)
                && (free
                    || self.payable_with_potential(
                        &found_play(seat, minion, c, crate::copies::CopyId::NONE),
                        false,
                    ))
        });
        let mut options = vec![Choice::Pass];
        options.extend(found.into_iter().map(Choice::FindCard));
        if hand {
            let held = crate::state::distinct(&st.seats[seat.index()].hand, |c| {
                self.equip_requirements_met(minion, c)
                    && self.payable_with_potential(
                        &found_play(seat, minion, c, crate::copies::CopyId::NONE),
                        false,
                    )
            });
            options.extend(
                held.into_iter()
                    .map(|card| Choice::EmployFromHand { card, mode: 0 }),
            );
        }
        DecisionRequest::new(seat, WindowLabel::LibrarySearch, options)
    }

    pub(crate) fn search_apply(
        &mut self,
        minion: MinionId,
        to_hand: Option<(cards::CardFilter, bool)>,
        free: bool,
        hand: bool,
        choice: &Choice,
    ) {
        let seat = self.acting_seat();
        match *choice {
            // From the hand: the library not searched, not shuffled.
            Choice::EmployFromHand { card, .. } if hand => {
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .hand
                    .iter()
                    .position(|&c| c == card)
                    .expect("found card in the hand");
                let (_, copy) = s.hand.take(k);
                self.equip_found_with_terms(found_play(seat, minion, card, copy));
                return;
            }
            Choice::FindCard(card) if to_hand.is_some() => {
                if to_hand.is_some_and(|(_, shown)| shown) {
                    self.reveal(seat, card, false);
                }
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = s.library.take(k);
                s.hand.put(card, copy);
            }
            // Out of the library (shuffled afterward), then its cost: the
            // reductions announced for it first, if any apply (rules-qa
            // 38.5).
            Choice::FindCard(card) => {
                let library = &mut self.state.seats[seat.index()].library;
                let k = library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = library.take(k);
                self.state.seats[seat.index()]
                    .library
                    .shuffle(&mut self.rng);
                let ctx = found_play(seat, minion, card, copy);
                if free {
                    let versions = self.equip_versions(minion, card);
                    let then = crate::plays::CostThen::EquipFree;
                    self.found_version(ctx, versions, then, Some(Flow::Action));
                } else {
                    self.equip_found_with_terms(ctx);
                }
                return;
            }
            Choice::Pass => {}
            other => unreachable!("illegal search choice {other:?}"),
        }
        self.state.seats[seat.index()]
            .library
            .shuffle(&mut self.rng);
        self.after_resolution();
    }

    /// Raw Recruit `id`: its held vampire removed from the game, the card a
    /// Gargoyle of that capacity enslaved to `master`'s clan, of its
    /// player's sect.
    fn recruit_gargoyle(&mut self, id: crate::state::CardId, master: MinionId) {
        let seat = self.state.card_controller(id);
        let c = &mut self.state.cards[id.index()];
        if !c.in_play {
            return;
        }
        let Some((v, vcopy, vowner)) = c.held_vampire.take() else {
            return;
        };
        let (card, by) = (c.card, c.by);
        self.state.seats[vowner.index()]
            .removed_crypt
            .put(v, vcopy.0);
        let cap = crate::crypt::CRYPT[v as usize].capacity.clamp(1, 11);
        let born = &crate::state::RECRUITED_GARGOYLES[cap as usize - 1];
        let sect = by
            .and_then(|b| self.state.sect_of(b))
            .or_else(|| self.state.sect_of(master))
            .unwrap_or(crate::crypt::Sect::Independent);
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion {
            slave_of: self.state.minions[master.index()].clan(),
            ..crate::state::Minion::new(
                seat,
                crate::state::MinionKind::Created {
                    card,
                    id,
                    clan: Some("Gargoyle"),
                    sect,
                    born,
                },
                0,
            )
        });
        self.state.cards[id.index()].body = Some(m);
        self.entered_play_riders(m);
    }

    /// Legion: master Discipline `card`, from hand else ash heap, enters play
    /// as a fledgling of `sire`'s clan and sect (1 capacity, 1 level of its
    /// Discipline, not unique: LSJ 20100221's Raw Recruit), tethered to
    /// `sire`; the rest of the hand discarded, then replaced.
    fn fledgling_from_named_master(&mut self, seat: SeatId, sire: MinionId, card: Option<u16>) {
        let Some(card) = card else {
            return;
        };
        let z = &mut self.state.seats[seat.index()];
        let taken = if let Some(i) = z.hand.iter().position(|&c| c == card) {
            Some(z.hand.take(i))
        } else {
            z.ash.iter().position(|&c| c == card).map(|i| z.ash.take(i))
        };
        let Some((card, copy)) = taken else {
            return;
        };
        let clan = self.state.minions[sire.index()].clan();
        let sect = self
            .state
            .sect_of(sire)
            .unwrap_or(crate::crypt::Sect::Independent);
        let (m, _) = self.created_vampire_from_card(seat, card, copy, clan, sect);
        self.state.minions[m.index()].tethered_to = Some(sire);
        self.entered_play_riders(m);
        let z = &mut self.state.seats[seat.index()];
        let n = z.hand.len();
        while let Some((c, copy)) = z.hand.take_top() {
            z.to_ash(c, copy);
        }
        self.replace(seat, n, None);
    }

    /// A master Discipline card entering play as a 1-capacity vampire of
    /// `clan` and `sect` with 1 level of the card's Discipline (none for
    /// Agent of Power: LSJ 20100422), no blood (Legion, Shock Troops).
    pub(crate) fn created_vampire_from_card(
        &mut self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        clan: Option<&'static str>,
        sect: crate::crypt::Sect,
    ) -> (MinionId, CardId) {
        let tag = cards::lookup(card)
            .and_then(|d| {
                d.modes[0].effects.iter().find_map(|e| match e {
                    Effect::Layer(cards::Modifier::DisciplineLevel(t)) => Some(*t),
                    _ => None,
                })
            })
            .unwrap_or("");
        let born = crate::state::fledgling(tag);
        let id = self.enter_play(crate::state::CardInPlay::entering(
            card, copy, seat, None, 0,
        ));
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion::new(
            seat,
            crate::state::MinionKind::Created {
                card,
                id,
                clan,
                sect,
                born,
            },
            0,
        ));
        self.state.cards[id.index()].body = Some(m);
        (m, id)
    }

    /// Guide and Mentor: the X pool its archetype `card` costs beyond its own,
    /// a copy each on its controller's minions.
    fn archetype_copies(&self, seat: SeatId, card: u16) -> i32 {
        let st = &self.state;
        st.cards
            .iter()
            .filter(|c| {
                c.present()
                    && LIBRARY[c.card as usize].name == LIBRARY[card as usize].name
                    && c.host.is_some_and(|h| st.minions[h.index()].owner == seat)
            })
            .count() as i32
    }

    /// Guide and Mentor's search: each master archetype `minion` may take
    /// and its Methuselah pay for, by card, or none.
    pub(crate) fn archetype_search_request(&self, minion: MinionId) -> DecisionRequest {
        let st = &self.state;
        let seat = self.acting_seat();
        let found = crate::state::distinct(&st.seats[seat.index()].library, |c| {
            let lib = &LIBRARY[c as usize];
            lib.types.contains(&crate::library::CardType::Master)
                && lib.labels.contains(&crate::library::Label::Archetype)
                && cards::lookup(c).is_some_and(|d| {
                    d.modes[0]
                        .target
                        .is_none_or(|spec| self.minion_target_qualifies(seat, spec, None, minion))
                })
                && st.seats[seat.index()].pool
                    >= cards::pool_cost(st, seat, c, Target::Minion(minion))
                        + self.archetype_copies(seat, c)
        });
        let mut options = vec![Choice::Pass];
        options.extend(found.into_iter().map(Choice::FindCard));
        DecisionRequest::new(seat, WindowLabel::LibrarySearch, options)
    }

    /// The archetype found put on `minion`, paid (its last pool ousting), the
    /// library shuffled.
    pub(crate) fn archetype_search_apply(&mut self, minion: MinionId, choice: &Choice) {
        let seat = self.acting_seat();
        if let Choice::FindCard(card) = *choice {
            let library = &mut self.state.seats[seat.index()].library;
            let k = library
                .iter()
                .rposition(|&c| c == card)
                .expect("found card in the library");
            let (card, copy) = library.take(k);
            let pool = cards::pool_cost(&self.state, seat, card, Target::Minion(minion))
                + self.archetype_copies(seat, card);
            let found = Cause::Cost(crate::notes::Source::Played { card, copy });
            self.caused(found, |e| e.state.seats[seat.index()].lose_pool(pool));
            let c = crate::state::CardInPlay::entering(card, copy, seat, Some(minion), 0);
            self.place_now(c, crate::plays::ModeLayers::Push, false);
            self.others_master_draws_for(seat, card);
            self.state.seats[seat.index()]
                .library
                .shuffle(&mut self.rng);
            if pool > 0 && self.state.seats[seat.index()].pool <= 0 && self.acting_pool_out(seat) {
                return;
            }
        } else {
            self.state.seats[seat.index()]
                .library
                .shuffle(&mut self.rng);
        }
        self.after_resolution();
    }

    /// Bindusara's search: a card of `filters` its player can pay for, its
    /// requirements ignored (ANK 20200810), not a unique its player already
    /// has in play (rules-qa 7.1), or none.
    pub(crate) fn in_play_search_request(
        &self,
        filters: &'static [cards::CardFilter],
    ) -> DecisionRequest {
        let st = &self.state;
        let seat = self.acting_seat();
        let found = crate::state::distinct(&st.seats[seat.index()].library, |c| {
            filters.iter().any(|f| f.matches(c))
                && st.seats[seat.index()].pool >= cards::pool_cost(st, seat, c, Target::None)
                && !(LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Unique)
                    && st
                        .copies_in_play(c)
                        .iter()
                        .any(|&id| st.card_controller(id) == seat))
        });
        let mut options = vec![Choice::Pass];
        options.extend(found.into_iter().map(Choice::FindCard));
        DecisionRequest::new(seat, WindowLabel::LibrarySearch, options)
    }

    /// The card found put in play, paid (its last pool ousting), entering
    /// its contest; the library shuffled.
    pub(crate) fn in_play_search_apply(&mut self, choice: &Choice) {
        let seat = self.acting_seat();
        if let Choice::FindCard(card) = *choice {
            let library = &mut self.state.seats[seat.index()].library;
            let k = library
                .iter()
                .rposition(|&c| c == card)
                .expect("found card in the library");
            let (card, copy) = library.take(k);
            let pool = cards::pool_cost(&self.state, seat, card, Target::None);
            let found = Cause::Cost(crate::notes::Source::Played { card, copy });
            self.caused(found, |e| e.state.seats[seat.index()].lose_pool(pool));
            let c = crate::state::CardInPlay::entering(card, copy, seat, None, 0);
            if let Some(id) = self.place_now(c, crate::plays::ModeLayers::Push, false) {
                self.enter_library_contest(id);
            }
            self.others_master_draws_for(seat, card);
            self.state.seats[seat.index()]
                .library
                .shuffle(&mut self.rng);
            if pool > 0 && self.state.seats[seat.index()].pool <= 0 && self.acting_pool_out(seat) {
                return;
            }
        } else {
            self.state.seats[seat.index()]
                .library
                .shuffle(&mut self.rng);
        }
        self.after_resolution();
    }

    /// The ready minions of `seat`'s a found equipment may go on (Repo
    /// Man): its requirements met, its cost payable.
    pub(crate) fn equip_found_candidates(
        &self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
    ) -> Vec<MinionId> {
        self.state
            .minions_of(seat)
            .filter(|&m| {
                self.state.minions[m.index()].ready()
                    && self.equip_requirements_met(m, card)
                    && self.payable_with_potential(&found_play(seat, m, card, copy), true)
            })
            .collect()
    }

    /// The equip versions of `card` `m`'s Disciplines meet, a bit a mode
    /// (Tinglestripe found by Magic of the Smith; LSJ 20080803); none met:
    /// the basic one.
    pub(crate) fn equip_versions(&self, m: MinionId, card: u16) -> u16 {
        let met = cards::lookup(card).map_or(0, |def| {
            (0..def.modes.len())
                .filter(|&mi| {
                    (mi == 0 || cards::library_mode(card, mi) != cards::library_mode(card, mi - 1))
                        && def.modes[mi]
                            .effects
                            .contains(&Effect::DeclareAction(ActionKind::Equip))
                        && cards::has_disciplines(&self.state, m, card, mi)
                })
                .fold(0u16, |bits, mi| bits | 1 << mi)
        });
        met.max(1)
    }

    /// The highest of `equip_versions`.
    fn equip_version(&self, m: MinionId, card: u16) -> u8 {
        (15 - self.equip_versions(m, card).leading_zeros()) as u8
    }

    /// A found equipment paid for (rules-qa 38.5): its version chosen
    /// (`found_version`), its cost reductions chosen first when it has
    /// any, then equipped.
    pub(crate) fn equip_found_with_terms(&mut self, ctx: PlayCtx) {
        let versions = self.equip_versions(ctx.actor.expect("equipping minion"), ctx.card);
        // Its flow taken out by the choice being applied: never resumed
        // (`EquipFound`), but `phase()` reads it, the phase under way.
        let resume = Some(Flow::Action);
        self.found_version(ctx, versions, crate::plays::CostThen::EquipFound, resume);
    }

    /// A searched or found equipment (Magic of the Smith, Michael Harris,
    /// Vast Wealth) paid, British Museum's reduction first, and equipped.
    pub(crate) fn equip_found(&mut self, ctx: PlayCtx) {
        let found = crate::notes::Source::Played {
            card: ctx.card,
            copy: *ctx.copy,
        };
        self.caused(Cause::Cost(found), |e| e.equip_found_now(ctx))
    }

    fn equip_found_now(&mut self, ctx: PlayCtx) {
        let (seat, card) = (ctx.seat, ctx.card);
        let minion = ctx.actor.expect("equipping minion");
        let mut pool = cards::pool_cost(&self.state, seat, card, Target::Minion(minion));
        let mut blood = cards::blood_cost(&self.state, card, 0);
        if ctx.half_cost {
            (pool, blood) = (pool / 2, blood / 2);
        }
        let discount = self.state.equip_discount(minion, card);
        crate::plays::reduce(&mut pool, &mut blood, discount);
        // Filchware's Pawn Shop: +1 pool from its controller's ash heap, 1
        // less pool or blood from another's (never below 0).
        match self.action.as_ref().map_or(0, |a| a.ash_cost_adjust) {
            k if k > 0 => pool += k as i32,
            k if k < 0 => crate::plays::reduce(&mut pool, &mut blood, k.unsigned_abs()),
            _ => {}
        }
        // Baldesar: 1 off, announced with the card (rules-qa 41.13).
        let reduced = self.reducer_off(&ctx, &mut pool, &mut blood);
        let (pool, blood) = self.pay_named_discounts(&ctx, pool, blood);
        // Filchware's Pawn Shop: a cost no longer payable leaves the card
        // in its ash heap, paid as far as it goes (rules-qa 117.1). Vast
        // Wealth's pool is paid even if that ousts (RTR 19941109).
        if let Some((from, _)) = self.action.as_ref().and_then(|a| a.ash_pick) {
            if self.state.seats[seat.index()].pool < pool
                || self.state.minions[minion.index()].blood < blood
            {
                self.state.seats[from.index()].to_ash(card, *ctx.copy);
                let a = self.action.take().expect("action");
                return self.fizzle_short(a, blood, pool);
            }
        }
        if reduced {
            self.spend_reducer(&ctx);
        }
        let s = &mut self.state.seats[seat.index()];
        s.set_pool((s.pool - pool).max(0));
        self.state.burn_blood(minion, blood);
        let id = self.put_equipment(seat, minion, ctx);
        self.ask_x_convictions(seat, minion, id);
        if !(pool > 0 && self.state.seats[seat.index()].pool == 0 && self.acting_pool_out(seat)) {
            self.after_resolution();
        }
    }

    /// The cards Lenelle's exchange names: a library card in the ash heap,
    /// by card, then a card from hand, by card (copies are alike).
    pub(crate) fn exchange_request(&self, ash: Option<u16>) -> DecisionRequest {
        let seat = self.acting_seat();
        let s = &self.state.seats[seat.index()];
        let a = self.action.as_ref().expect("action");
        let filter = a
            .card
            .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
            .unwrap_or_else(|| self.granted_effects(a))
            .iter()
            .find_map(|e| match *e {
                Effect::ExchangeHandForAsh(f) => Some(f),
                _ => None,
            })
            .unwrap_or(cards::CardFilter::Any);
        let options = match ash {
            None => crate::state::distinct(&s.ash, |c| filter.matches(c))
                .into_iter()
                .map(Choice::FindCard)
                .collect(),
            Some(_) => self.discard_choices(seat),
        };
        DecisionRequest::new(seat, WindowLabel::ActionExchange, options)
    }

    /// The exchange's named cards, if both are still where they were.
    fn exchange_named(&mut self, seat: SeatId, (ash, held): (u16, u16)) {
        let s = &mut self.state.seats[seat.index()];
        let from_ash = s.ash.iter().position(|&c| c == ash);
        let from_hand = s.hand.iter().position(|&c| c == held);
        if let (Some(i), Some(j)) = (from_ash, from_hand) {
            let (_, ash_copy) = s.ash.take(i);
            let (_, copy) = s.hand.take(j);
            s.to_ash(held, copy);
            s.hand.put(ash, ash_copy);
        }
    }

    pub(crate) fn exchange_apply(&mut self, ash: Option<u16>, choice: &Choice) {
        let seat = self.acting_seat();
        match (ash, *choice) {
            (None, Choice::FindCard(card)) => self.flow = Flow::Exchange { ash: Some(card) },
            (Some(card), Choice::Discard(i)) => {
                let held = self.state.seats[seat.index()].hand[i as usize];
                self.action.as_mut().expect("action").exchange = Some((card, held));
                self.flow = Flow::Action;
            }
            (_, other) => unreachable!("illegal exchange choice {other:?}"),
        }
    }

    /// The equipment an equip action takes from `giver`, announced one at
    /// a time with the action (rulebook "Equip": several at once); `Pass`
    /// once at least one is taken.
    pub(crate) fn action_terms_request(
        &self,
        minion: MinionId,
        giver: MinionId,
        picked: &[CardId],
    ) -> DecisionRequest {
        let st = &self.state;
        let with: Vec<u16> = picked.iter().map(|p| st.cards[p.index()].card).collect();
        let mut options = Vec::new();
        if !picked.is_empty() {
            options.push(Choice::Pass);
        }
        for id in st.equipment_on(giver) {
            if !picked.contains(&id) && st.can_hold(minion, st.cards[id.index()].card, &with) {
                options.push(Choice::TakeEquipment { card: id.0 });
            }
        }
        DecisionRequest::new(
            st.minions[minion.index()].owner,
            WindowLabel::ActionTerms,
            options,
        )
    }

    pub(crate) fn action_terms_apply(
        &mut self,
        minion: MinionId,
        giver: MinionId,
        mut picked: Vec<CardId>,
        choice: &Choice,
    ) {
        match choice {
            Choice::TakeEquipment { card } => {
                picked.push(CardId(*card));
                self.flow = Flow::ActionTerms {
                    minion,
                    giver,
                    picked,
                };
            }
            Choice::Pass => {
                self.declare_action(minion, ActionKind::EquipFrom, None, None, None);
                // Each equipment's own bonus for the action to equip with it
                // applies (Unlicensed Taxicab, LSJ 20060222).
                let stealth: u8 = picked
                    .iter()
                    .filter_map(|p| cards::lookup(self.state.cards[p.index()].card))
                    .flat_map(|def| def.modes.iter().take(1))
                    .map(|mode| printed_stealth(mode.effects))
                    .sum();
                let a = self.action.as_mut().expect("action");
                a.base_stealth += stealth;
                a.giver = Some(giver);
                a.taken = picked;
            }
            other => unreachable!("illegal action terms choice {other:?}"),
        }
    }

    /// `seat` burned pool: during an action, the acting Methuselah's prey
    /// burning some is remembered (Věnceslava).
    pub(crate) fn note_pool_burned(&mut self, seat: SeatId) {
        let prey = self.action.as_ref().map(|a| self.state.prey(a.seat));
        if let (Some(a), Some(p)) = (self.action.as_mut(), prey) {
            if p == seat && a.seat != seat {
                a.prey_burned = true;
            }
        }
    }

    /// The Methuselah of the action under way, else the active one (an
    /// action is the acting minion's controller's: Enkil Cog's in another
    /// Methuselah's phase).
    pub(crate) fn acting_seat(&self) -> SeatId {
        self.action.as_ref().map_or(self.state.active, |a| a.seat)
    }

    /// Rulebook "Minion Phase": the active Methuselah's actions. A vampire
    /// with no blood must hunt, the phase not ending before; an ally takes
    /// no hunt, rescue or diablerie, nor any action the turn it is
    /// recruited (rulebook "Recruit Ally").
    pub(crate) fn minion_phase_options(&self) -> Vec<Choice> {
        self.action_options(self.state.active, None)
    }

    /// The actions `s` may take now: in their minion phase, with any ready
    /// unlocked minion; with `only`, that one alone — Enkil Cog's action in
    /// another Methuselah's phase, which may also be let go (Pass).
    pub(crate) fn action_options(&self, s: SeatId, only: Option<MinionId>) -> Vec<Choice> {
        let options = self.seat_action_options(s, only);
        let Some(m) = only else {
            return options;
        };
        std::iter::once(Choice::Pass)
            .chain(options.into_iter().filter(|o| {
                matches!(*o, Choice::TakeAction { minion, .. } if minion == m)
                    || matches!(*o, Choice::Play { actor: Some(a), .. }
                        | Choice::UseAbility { actor: Some(a), .. } if a == m)
            }))
            .collect()
    }

    /// The ready unlocked vampires of `s` that must hunt before any other
    /// action (rulebook "Minion Phase": no blood; a card's `must_hunt`), an
    /// ally never; with `only`, that one alone.
    fn starving(&self, s: SeatId, only: Option<MinionId>) -> Vec<MinionId> {
        let st = &self.state;
        st.ready_unlocked(s)
            .into_iter()
            .filter(|&m| only.is_none_or(|o| o == m))
            .filter(|m| {
                // Not one that cannot act this turn (Bamba, Third
                // Tradition: Progeny).
                st.must_hunt(*m) && !st.minions[m.index()].recruited
            })
            .collect()
    }

    /// What a minion phase decision withholding its end (`req` offering
    /// no Pass) waits for: the hunts due (rules-qa 17.2), the mandatory
    /// actions (Elen Kamjian's printed one, Lunatic Eruption's on its
    /// bearer), a card taking control of its host (Puppet Master); for
    /// interfaces telling what the phase must do before it ends.
    pub fn dues(&self, req: &DecisionRequest) -> Vec<Due> {
        if req.window != WindowLabel::MinionPhase || req.options.contains(&Choice::Pass) {
            return Vec::new();
        }
        let hunts = |o: &Choice, m: MinionId| {
            self.option_action(req.seat, o)
                .is_some_and(|(a, k, card_hunt)| a == m && (k == ActionKind::Hunt || card_hunt))
        };
        let mut out: Vec<Due> = self
            .starving(req.seat, None)
            .into_iter()
            .chain(self.hunts_first(req.seat))
            .filter(|&m| req.options.iter().any(|o| hunts(o, m)))
            .map(Due::Hunt)
            .collect();
        out.extend(
            self.bleeds_due(req.seat, &req.options)
                .into_iter()
                .map(Due::Bleed),
        );
        for o in self.mandatory_split(req.seat, &req.options).0 {
            let v = match o {
                Choice::UseAbility {
                    source: cards::AbilitySource::Vampire(v),
                    ..
                } => Some(v),
                // A card on the minion (Lunatic Eruption).
                Choice::UseAbility {
                    source: cards::AbilitySource::Card(c),
                    ..
                } => self.state.cards[c.index()].bearer(),
                // An action of a type (Phillipe Rigaud's diablerie).
                Choice::TakeAction { minion, .. } => Some(minion),
                Choice::Play { actor, .. } => actor,
                _ => None,
            };
            if let Some(v) = v.filter(|v| !out.contains(&Due::Action(*v))) {
                out.push(Due::Action(v));
            }
        }
        // Massassi's Honor: the handed-off action.
        if let Some(h) = self.handoff_due(req.seat).filter(|h| {
            req.options
                .iter()
                .any(|o| self.is_handed_off(req.seat, h, o))
        }) {
            if !out.contains(&Due::Action(h.minion)) {
                out.push(Due::Action(h.minion));
            }
        }
        for c in req.options.iter().filter_map(|o| self.takes_control(o)) {
            if !out.contains(&Due::TakeControl(c)) {
                out.push(Due::TakeControl(c));
            }
        }
        out
    }

    /// The card `o` uses to take control of its host, if it must (Puppet
    /// Master): due this minion phase.
    fn takes_control(&self, o: &Choice) -> Option<CardId> {
        match *o {
            Choice::UseAbility {
                source: cards::AbilitySource::Card(c),
                ability,
                ..
            } => cards::AbilitySource::Card(c)
                .mode(&self.state, ability)
                .effects
                .contains(&Effect::DueThisMinionPhase)
                .then_some(c),
            _ => None,
        }
    }

    /// `s`'s actions, a handed-off action due the only ones (Massassi's
    /// Honor): its minion's, matching it.
    fn seat_action_options(&self, s: SeatId, only: Option<MinionId>) -> Vec<Choice> {
        let options = self.hunt_first(s, self.free_action_options(s, only));
        let Some(h) = self.handoff_due(s) else {
            return options;
        };
        let forced: Vec<Choice> = options
            .iter()
            .copied()
            .filter(|o| self.is_handed_off(s, &h, o))
            .collect();
        if forced.is_empty() {
            options
        } else {
            forced
        }
    }

    /// `s`'s minions that must hunt as their first action this minion
    /// phase (Triole's Revenge), not yet hunted.
    fn hunts_first(&self, s: SeatId) -> Vec<MinionId> {
        let st = &self.state;
        st.minions_of(s)
            .filter(|&m| {
                !st.minions[m.index()].hunted && st.hosts(m, cards::Modifier::HostHuntsFirst)
            })
            .collect()
    }

    /// Triole's Revenge: its vampire's other actions masked before its hunt,
    /// none at all with no hunt to take; with one, the phase not ending
    /// (TOM 19951214: other minions act freely).
    fn hunt_first(&self, s: SeatId, mut options: Vec<Choice>) -> Vec<Choice> {
        for m in self.hunts_first(s) {
            let hunts = |o: &Choice| {
                self.option_action(s, o)
                    .is_some_and(|(a, k, card_hunt)| a == m && is_hunt(k, card_hunt))
            };
            let by_m = |o: &Choice| {
                matches!(*o, Choice::TakeAction { minion, .. } if minion == m)
                    || matches!(*o, Choice::Play { actor: Some(a), .. }
                        | Choice::UseAbility { actor: Some(a), .. } if a == m)
            };
            let hunt_offered = options.iter().any(hunts);
            options.retain(|o| !by_m(o) || hunts(o));
            if hunt_offered {
                options.retain(|o| *o != Choice::Pass);
            }
        }
        options
    }

    /// The handed-off action `s` owes, not yet declared, its card in play.
    pub(crate) fn handoff_due(&self, s: SeatId) -> Option<crate::state::HandOff> {
        let st = &self.state;
        st.handed_off.0.iter().copied().find(|h| {
            !h.begun
                && st.minions[h.minion.index()].owner == s
                && st.cards[h.card.index()].present()
        })
    }

    /// Does `o` declare the handed-off action `h`: its minion, kind and
    /// target, the stored copy of its action card or its granting ability?
    pub(crate) fn is_handed_off(&self, s: SeatId, h: &crate::state::HandOff, o: &Choice) -> bool {
        match *o {
            Choice::TakeAction {
                minion,
                action,
                target,
            } => {
                minion == h.minion
                    && h.action_card.is_none()
                    && h.ability.is_none()
                    && action == h.kind
                    && target == h.torpor_target
            }
            Choice::Play {
                card,
                actor: Some(m),
                target,
                ..
            } => {
                m == h.minion
                    && target == h.target
                    && h.action_card.is_some_and(|ac| {
                        self.virtual_hand(s)
                            .get(card as usize)
                            .is_some_and(|&(c, loc)| c == ac && loc == Some(h.card))
                    })
            }
            Choice::UseAbility {
                source,
                ability,
                actor: Some(m),
                target,
            } => m == h.minion && h.ability == Some((source, ability)) && target == h.target,
            _ => false,
        }
    }

    /// Massassi's Honor: a hand-off whose card left play is gone; one its
    /// minion cannot take as its controller's minion phase asks burns.
    pub(crate) fn settle_handed_off(&mut self) {
        if self.state.handed_off.0.is_empty() {
            return;
        }
        let st = &self.state;
        let live: Vec<crate::state::HandOff> = st
            .handed_off
            .0
            .iter()
            .copied()
            .filter(|h| st.cards[h.card.index()].present())
            .collect();
        self.state.handed_off.0 = live;
        if !matches!(self.flow, Flow::MinionPhase)
            || self.action.is_some()
            || !self.interrupts.is_empty()
        {
            return;
        }
        let s = self.state.active;
        let Some(h) = self.handoff_due(s) else {
            return;
        };
        let v = &self.state.minions[h.minion.index()];
        let possible = v.ready()
            && !v.locked
            && self
                .free_action_options(s, None)
                .iter()
                .any(|o| self.is_handed_off(s, &h, o));
        if !possible {
            self.state.handed_off.0.retain(|x| x.card != h.card);
            self.burn_card_in_play(h.card);
        }
    }

    /// The vampires in torpor `m`, bearing Undying Thirst, could diablerize
    /// now (as `free_action_options` offers them); none for one barred from
    /// diablerie (LSJ 20050324-2).
    fn thirst_victims(&self, s: SeatId, m: MinionId) -> Vec<MinionId> {
        let st = &self.state;
        if !st.bears(m, cards::Modifier::OnlyDiablerieWhileAble)
            || !st.minions[m.index()].is_vampire()
            || st.cannot_diablerize(m)
        {
            return Vec::new();
        }
        st.in_torpor()
            .into_iter()
            .filter(|&t| {
                t != m
                    && st.minions[t.index()].hostage == 0
                    && self.may_direct(s, m, Target::Minion(t))
            })
            .collect()
    }

    // A path here withholding Pass says why in `dues`.
    fn free_action_options(&self, s: SeatId, only: Option<MinionId>) -> Vec<Choice> {
        let st = &self.state;
        let starving = self.starving(s, only);
        // A vampire that does not hunt as normal must take the hunt it can
        // (Week of Nightmares), else takes no action (rules-qa 28.8); so
        // does one a card forbade the hunt (Change of Target, LSJ 19980112).
        let (unusual, starving): (Vec<MinionId>, Vec<MinionId>) =
            starving.into_iter().partition(|&m| {
                st.cannot_hunt(m)
                    || st.minions[m.index()]
                        .acted
                        .contains(&ActionId::Rulebook(ActionKind::Hunt, None))
            });
        let special: Vec<Choice> = self
            .ability_options(s, Window::ActionDeclare)
            .into_iter()
            .filter(|o| match *o {
                Choice::UseAbility {
                    source,
                    ability,
                    actor: Some(m),
                    ..
                } => {
                    // Or any vampire that must hunt (Restricted Vitae's
                    // special hunt).
                    (unusual.contains(&m) || starving.contains(&m))
                        && source
                            .mode(st, ability)
                            .effects
                            .contains(&Effect::HuntAction)
                }
                _ => false,
            })
            .collect();
        // A hunt action card is a hunt too, for any vampire that must hunt
        // (Psychophagia; owner, 2026-09-26: rules-qa 32.13).
        let hunt_cards: Vec<Choice> = self
            .play_options(s, &[Window::ActionDeclare], None)
            .into_iter()
            .filter(|o| match *o {
                Choice::Play {
                    card,
                    mode,
                    actor: Some(m),
                    ..
                } => {
                    (unusual.contains(&m) || starving.contains(&m))
                        && cards::lookup(self.virtual_hand(s)[card as usize].0).is_some_and(|d| {
                            d.modes[mode as usize].effects.contains(&Effect::HuntAction)
                        })
                }
                _ => false,
            })
            .collect();
        let special: Vec<Choice> = special.into_iter().chain(hunt_cards).collect();
        let frozen: Vec<MinionId> = unusual
            .iter()
            .copied()
            .filter(|&m| {
                !special.iter().any(|o| {
                    matches!(*o, Choice::UseAbility { actor: Some(a), .. }
                        | Choice::Play { actor: Some(a), .. } if a == m)
                })
            })
            .collect();
        if !starving.is_empty() || !special.is_empty() {
            // The forced hunt, after any untimed ability first (The Coven's
            // blood spares it; owner, 2026-09-06), beside any other
            // mandatory action in the player's order (rules-qa 17.2); under
            // Undying Thirst, a diablerie instead (LSJ 20081213-2).
            let thirst: Vec<Choice> = starving
                .iter()
                .flat_map(|&minion| {
                    self.thirst_victims(s, minion)
                        .into_iter()
                        .map(move |t| Choice::TakeAction {
                            minion,
                            action: ActionKind::Diablerie,
                            target: Some(t),
                        })
                })
                .collect();
            let mut options: Vec<Choice> = starving
                .into_iter()
                .map(|minion| Choice::TakeAction {
                    minion,
                    action: ActionKind::Hunt,
                    target: None,
                })
                .collect();
            options.extend(thirst);
            options.extend(special);
            let (forced, _) =
                self.mandatory_split(s, &self.ability_options(s, Window::ActionDeclare));
            options.extend(forced);
            // Phillipe Rigaud's diablerie: an action of a type, not an
            // ability.
            if only.is_none() && st.printed_in_play(cards::Stat::MustDiablerizeOlder) {
                for m in st.ready_unlocked(s).into_iter().filter(|&m| {
                    st.printed_mod(m, cards::Stat::MustDiablerizeOlder, Default::default()) > 0
                }) {
                    let own = self.free_action_options(s, Some(m));
                    options.extend(self.diableries_due(s, m, &own));
                }
            }
            // Spirit Marionette [OBE]'s bleed, mandatory too: in the
            // player's order (owner, rules-qa 124.218).
            for m in st
                .forced_bleeds
                .0
                .iter()
                .filter(|&&(_, by)| by == s)
                .map(|&(m, _)| m)
            {
                if only.is_some() || unusual.contains(&m) || st.must_hunt(m) {
                    continue;
                }
                options.extend(
                    self.free_action_options(s, Some(m))
                        .into_iter()
                        .filter(|o| self.forced_bleed_option(s, o)),
                );
            }
            options.extend(self.any_impulse_options(s));
            return options;
        }
        let mut options = vec![Choice::Pass];
        let torpid = st.in_torpor();
        // A rulebook action a card forbade repeating this turn (Change of
        // Target).
        let forbidden = |minion: MinionId, kind: ActionKind, target: Option<MinionId>| {
            st.minions[minion.index()]
                .acted
                .contains(&ActionId::Rulebook(kind, target))
        };
        for id in st.minions_of(s) {
            let m = &st.minions[id.index()];
            if m.locked
                || m.recruited
                || m.incapacitated
                || !st.tether_holds(id)
                || only.is_some_and(|o| o != id)
            {
                continue;
            }
            if m.in_torpor {
                // Leave torpor: its blood cost must be payable; a hostage
                // cannot be moved to the ready region (Carver's Meat
                // Packing and Storage).
                if m.blood >= st.leave_torpor_cost(id)
                    && m.hostage == 0
                    && !st.hosts(id, cards::Modifier::HostNoLeaveTorporAction)
                {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::LeaveTorpor,
                        target: None,
                    });
                }
                continue;
            }
            if st.may_bleed_now(id) && !st.bleed_barred(id, st.prey(s)) {
                options.push(Choice::TakeAction {
                    minion: id,
                    action: ActionKind::Bleed,
                    target: None,
                });
            }
            let vampire = !m.is_ally();
            // Become Anarch: its cost payable as it is announced.
            if vampire
                && st.may_become_anarch(id)
                && m.blood >= st.become_anarch_cost(id)
                && !forbidden(id, ActionKind::BecomeAnarch, None)
            {
                options.push(Choice::TakeAction {
                    minion: id,
                    action: ActionKind::BecomeAnarch,
                    target: None,
                });
            }
            // Rulebook "Red List": once each turn, at a minion its
            // Methuselah marked, 1 blood payable.
            if vampire
                && m.blood >= 1
                && !m
                    .acted
                    .iter()
                    .any(|a| matches!(a, ActionId::Rulebook(ActionKind::RedListHunt, _)))
            {
                for &(_, t) in st.red_list_marks.iter().filter(|(by, _)| *by == s) {
                    if st.minions[t.index()].ready()
                        && st.is_red_list(t)
                        && st.minions[t.index()].owner != s
                        && st.may_rush(id, t)
                    {
                        options.push(Choice::TakeAction {
                            minion: id,
                            action: ActionKind::RedListHunt,
                            target: Some(t),
                        });
                    }
                }
            }
            // "Ravnos … do not hunt as normal" (Week of Nightmares).
            if vampire && !st.cannot_hunt(id) {
                options.push(Choice::TakeAction {
                    minion: id,
                    action: ActionKind::Hunt,
                    target: None,
                });
            }
            // Equip from another minion the Methuselah controls, ready or
            // in torpor (rules-qa 9.2), with something this one could hold.
            for g in st.minions_of(s).filter(|&g| g != id) {
                if st
                    .equipment_on(g)
                    .iter()
                    .any(|&e| st.can_hold(id, st.cards[e.index()].card, &[]) && !st.pinned(e))
                {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::EquipFrom,
                        target: Some(g),
                    });
                }
            }
            // An incapacitated imbued, any Methuselah's, burned (rulebook
            // "Appendix: Imbued Rules" 5).
            for t in (0..st.minions.len()).map(|i| MinionId(i as u32)) {
                let v = &st.minions[t.index()];
                if v.present() && v.incapacitated && self.may_direct(s, id, Target::Minion(t)) {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::BurnImbued,
                        target: Some(t),
                    });
                }
            }
            // Hostages can be neither rescued nor diablerized.
            for &t in torpid
                .iter()
                .filter(|&&t| vampire && st.minions[t.index()].hostage == 0)
            {
                // Rescue: its cost as announced (rules-qa 48.8), payable by
                // acting, rescued, or split.
                let cost = self.rescue_cost_now(id, t);
                if m.blood + st.minions[t.index()].blood >= cost
                    && self.may_direct(s, id, Target::Minion(t))
                {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::Rescue,
                        target: Some(t),
                    });
                }
                if self.may_direct(s, id, Target::Minion(t)) && !st.cannot_diablerize(id) {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::Diablerie,
                        target: Some(t),
                    });
                }
            }
        }
        // Card actions from hand (employ …), declared by a ready unlocked
        // minion; NRA by card name per minion per turn (rules-qa 1.4).
        let mut declared = self.play_options(
            s,
            &[
                Window::ActionDeclare,
                Window::ActionDeclarePolitical,
                Window::ActionDeclareEquip,
                Window::ActionDeclarePower,
                Window::ActionDeclareRecruit,
                Window::ActionDeclareEmploy,
            ],
            None,
        );
        // Actions granted by cards in play (Anarch Revolt's referendum, "burn
        // this card as a Ⓓ action").
        declared.extend(self.ability_options(s, Window::ActionDeclare));
        declared.extend(self.ability_options(s, Window::ActionDeclarePolitical));
        declared.retain(|o| {
            let actor = match *o {
                Choice::UseAbility { actor, .. } | Choice::Play { actor, .. } => actor,
                _ => None,
            };
            !actor.is_some_and(|a| st.minions[a.index()].recruited || !st.tether_holds(a))
        });
        options.retain(|o| match *o {
            Choice::TakeAction {
                minion,
                action,
                target,
            } => !forbidden(minion, action, target),
            _ => true,
        });
        options.extend(declared);
        options.extend(self.any_impulse_options(s));
        // "During your next minion phase, burn this card to … take control"
        // (Puppet Master [DOM]): at any point of it (LSJ 20001201), but the
        // phase cannot end before.
        let due = options.iter().any(|o| self.takes_control(o).is_some());
        if due {
            options.retain(|o| *o != Choice::Pass);
        }
        options.retain(|o| {
            let actor = match *o {
                Choice::TakeAction { minion, .. } => Some(minion),
                Choice::UseAbility { actor, .. } | Choice::Play { actor, .. } => actor,
                _ => None,
            };
            !actor.is_some_and(|a| frozen.contains(&a))
        });
        // "Cannot perform directed actions" (The Guardian, Shadowed Eyes).
        let barred: Vec<MinionId> = st
            .minions_of(s)
            .filter(|&m| {
                st.no_directed_actions(m)
                    // A slave with no ready vampire of its master clan
                    // (rulebook "Slave"), a crypt card or a created one.
                    || st.slave_clan(m).is_some_and(|clan| {
                        !st.minions_of(s).any(|o| {
                            let w = &st.minions[o.index()];
                            w.is_vampire() && w.ready() && w.clan() == Some(clan)
                        })
                    })
            })
            .collect();
        if !barred.is_empty() {
            options.retain(|o| {
                !self
                    .directed_actor(s, o)
                    .is_some_and(|m| barred.contains(&m))
            });
        }
        // "Cannot take undirected actions other than hunting" (Pariah): a
        // card's hunt is a hunt (ANK 20180202).
        options.retain(|o| {
            !self
                .option_action(s, o)
                .is_some_and(|(m, kind, card_hunt)| {
                    kind != ActionKind::Hunt
                        && !card_hunt
                        && st.printed_mod(
                            m,
                            cards::Stat::NoUndirectedButHunt,
                            crate::state::PrintedCtx::default(),
                        ) > 0
                        && self.directed_actor(s, o).is_none()
                })
        });
        // Reality [chi]: only an action burning that card, each copy's.
        options.retain(|o| {
            let Some((m, _, _)) = self.option_action(s, o) else {
                return true;
            };
            st.borne(m)
                .filter(|l| l.modifier == cards::Modifier::OnlyActionsBurningThis)
                .all(|l| {
                    matches!(*o, Choice::UseAbility { source: cards::AbilitySource::Card(c), .. } if c == l.source)
                })
        });
        // "Cannot act" (Ponticulus), "cannot perform non-hunt actions"
        // (Nosferatu Bestial).
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, kind, _)| {
                st.only_actions(m).is_some_and(|only| !only.contains(&kind))
                    || kind != ActionKind::Diablerie && !self.thirst_victims(s, m).is_empty()
            })
        });
        // "Cannot perform an action if any minion has already performed an
        // action (successful or not) this turn" (Gharston Roland).
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, _, _)| {
                st.printed_mod(
                    m,
                    cards::Stat::NoActionAfterAnother,
                    crate::state::PrintedCtx::default(),
                ) > 0
                    && st.minions.iter().any(|v| v.attempted_this_turn)
            })
        });
        // "Cannot rescue other vampires from torpor" (Boss Callihan), by a
        // card too (owner, rules-qa 124.204).
        let card_rescue = |o: &Choice| match *o {
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                target: Target::Minion(t),
            } if t != m => self
                .virtual_hand(s)
                .get(card as usize)
                .and_then(|&(lib, _)| cards::lookup(lib))
                .is_some_and(|d| {
                    d.modes[mode as usize]
                        .effects
                        .contains(&Effect::RescueAction)
                }),
            _ => false,
        };
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, kind, _)| {
                (kind == ActionKind::Rescue || card_rescue(o))
                    && st.printed_mod(
                        m,
                        cards::Stat::CannotRescue,
                        crate::state::PrintedCtx::default(),
                    ) > 0
            })
        });
        // "Cannot perform political actions" (Bela).
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, kind, _)| {
                kind == ActionKind::Political && st.cannot_act_politically(m)
            })
        });
        // "Directed actions cost her +1 blood" (Daria; Marcellus's
        // political surcharge): payable with the action's own blood as it
        // is announced (rules-qa 42.1).
        options.retain(|o| {
            let Some((m, kind, card_hunt)) = self.option_action(s, o) else {
                return true;
            };
            let ctx = crate::state::PrintedCtx {
                kind: Some(kind),
                card_hunt,
                directed: Some(self.directed_actor(s, o).is_some()),
                enters_combat: self.option_enters_combat(s, o),
                own_printed: matches!(*o, Choice::UseAbility {
                    source: cards::AbilitySource::Vampire(v), ..
                } if v == m),
                burned_card: self.option_burned_card(s, o),
                ..Default::default()
            };
            // Hazimel's: burned as it is announced.
            let announce = match ctx.directed {
                Some(true) => {
                    let (target, through) = self.option_toll_target(o);
                    let bleed_at = (kind == ActionKind::Bleed).then(|| match target {
                        Target::Seat(t) => t,
                        _ => st.prey(s),
                    });
                    self.announce_toll(m, target, through, bleed_at)
                }
                _ => 0,
            };
            let toll = self.action_toll(m, ctx) + announce;
            // A granted action's printed blood too, with no toll (Jayakumar).
            let granted = matches!(o, Choice::UseAbility { .. });
            // Condemnation: Betrayed: an ally cannot pay blood.
            let blood_only = kind == ActionKind::Bleed
                && st.minions[m.index()].is_ally()
                && st
                    .borne(m)
                    .any(|l| matches!(l.modifier, cards::Modifier::HostBleedTollBloodOnly(_)));
            !blood_only
                && (toll == 0 && !granted
                    || st.minions[m.index()].blood >= toll + self.announced_blood(s, m, o))
        });
        self.mandatory_actions(s, options)
    }

    /// The card in play action `o` burns (`burned_card`).
    fn option_burned_card(&self, seat: SeatId, o: &Choice) -> Option<CardId> {
        match *o {
            Choice::Play {
                card, mode, target, ..
            } => {
                let lib = self.virtual_hand(seat).get(card as usize)?.0;
                burned_card(
                    cards::lookup(lib)?.modes[mode as usize].effects,
                    target,
                    None,
                )
            }
            Choice::UseAbility {
                source,
                ability,
                target,
                ..
            } => burned_card(
                source.mode(&self.state, ability).effects,
                target,
                Some(source),
            ),
            _ => None,
        }
    }

    /// Does action `o` enter combat, free of a card's toll (Enrage [PRE])?
    fn option_enters_combat(&self, seat: SeatId, o: &Choice) -> bool {
        let effects = match *o {
            Choice::Play { card, mode, .. } => self
                .virtual_hand(seat)
                .get(card as usize)
                .and_then(|c| cards::lookup(c.0))
                .map_or(&[][..], |d| d.modes[mode as usize].effects),
            Choice::UseAbility {
                source, ability, ..
            } => source.mode(&self.state, ability).effects,
            Choice::TakeAction {
                action: ActionKind::RedListHunt,
                ..
            } => return true,
            _ => &[],
        };
        effects.contains(&Effect::EnterCombatWithTarget)
    }

    /// The minion `o` has perform an action, the action's kind and whether
    /// a card makes it a hunt, if it is one: a rulebook action, an action
    /// card, a granted action.
    fn option_action(&self, seat: SeatId, o: &Choice) -> Option<(MinionId, ActionKind, bool)> {
        let declared = |effects: &[Effect]| {
            let kind = effects.iter().find_map(|e| match e {
                Effect::DeclareAction(k) => Some(*k),
                _ => None,
            })?;
            Some((kind, effects.contains(&Effect::HuntAction)))
        };
        match *o {
            Choice::TakeAction { minion, action, .. } => Some((minion, action, false)),
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                ..
            } => {
                let lib = self.virtual_hand(seat).get(card as usize)?.0;
                let (kind, hunt) = declared(cards::lookup(lib)?.modes[mode as usize].effects)?;
                Some((m, kind, hunt))
            }
            Choice::UseAbility {
                source,
                ability,
                actor: Some(m),
                ..
            } => {
                let (kind, hunt) = declared(source.mode(&self.state, ability).effects)?;
                Some((m, kind, hunt))
            }
            _ => None,
        }
    }

    /// The minion `o` has perform a directed action, if it does: a bleed, or
    /// an action at another Methuselah or what they control (rules-qa 17.2,
    /// 17.4); a political action is undirected.
    fn directed_actor(&self, seat: SeatId, o: &Choice) -> Option<MinionId> {
        let st = &self.state;
        let at_other = |t: Target| match t {
            Target::Minion(m) => st.minions[m.index()].owner != seat,
            Target::Card(c) => st.card_controller(c) != seat,
            Target::Seat(s) => s != seat,
            Target::None | Target::Uncontrolled(_) => false,
        };
        let declared = |effects: &[Effect]| {
            effects.iter().find_map(|e| match e {
                Effect::DeclareAction(k) => Some(*k),
                _ => None,
            })
        };
        match *o {
            Choice::TakeAction {
                minion,
                action: ActionKind::Bleed,
                ..
            } => Some(minion),
            Choice::TakeAction {
                minion,
                action:
                    ActionKind::Rescue
                    | ActionKind::Diablerie
                    | ActionKind::RedListHunt
                    | ActionKind::BurnImbued,
                target: Some(t),
            } => (st.minions[t.index()].owner != seat).then_some(minion),
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                target,
            } => {
                let lib = self.virtual_hand(seat).get(card as usize)?.0;
                let kind = declared(cards::lookup(lib)?.modes[mode as usize].effects)?;
                (kind == ActionKind::Bleed || kind != ActionKind::Political && at_other(target))
                    .then_some(m)
            }
            Choice::UseAbility {
                source,
                ability,
                actor: Some(m),
                target,
            } => {
                let kind = declared(source.mode(st, ability).effects)?;
                let directed = match (kind, source) {
                    (ActionKind::Bleed, _) => true,
                    (ActionKind::Political, _) => false,
                    (
                        ActionKind::BurnCard | ActionKind::StealCard,
                        cards::AbilitySource::Card(c),
                    ) => st.card_controller(c) != seat,
                    _ => at_other(target),
                };
                directed.then_some(m)
            }
            _ => None,
        }
    }

    /// Mandatory printed actions (spec §3.9, Elen Kamjian): while one is
    /// due, the only action on offer, the phase not ending; a vampire that
    /// cannot take it is stuck.
    fn mandatory_actions(&self, s: SeatId, mut options: Vec<Choice>) -> Vec<Choice> {
        let (mut forced, stuck) = self.mandatory_split(s, &options);
        if !forced.is_empty() {
            forced.extend(self.any_impulse_options(s));
            return forced;
        }
        // Spirit Marionette [OBE]: its bleed of the prey before any other
        // action (LSJ 20011216-2), a bleed card too (LSJ 20021121-2).
        let marionette: Vec<Choice> = options
            .iter()
            .copied()
            .filter(|o| self.forced_bleed_option(s, o))
            .collect();
        if !marionette.is_empty() {
            let mut forced = marionette;
            forced.extend(self.any_impulse_options(s));
            return forced;
        }
        // Chain of Command's vampires must bleed: the phase waits on them.
        if !self.bleeds_due(s, &options).is_empty() {
            options.retain(|o| *o != Choice::Pass);
        }
        options.retain(|o| {
            let actor = match *o {
                Choice::TakeAction { minion, .. } => Some(minion),
                Choice::UseAbility { actor, .. } | Choice::Play { actor, .. } => actor,
                _ => None,
            };
            !actor.is_some_and(|a| stuck.contains(&a))
        });
        options
    }

    /// Is `o` a bleed of `s`'s prey by a minion that must bleed it (Spirit
    /// Marionette [OBE]), not one that must hunt?
    fn forced_bleed_option(&self, s: SeatId, o: &Choice) -> bool {
        let st = &self.state;
        let Some((m, kind, _)) = self.option_action(s, o) else {
            return false;
        };
        let prey = st.prey(s);
        // The Portrait's: its cardless bleed only (LSJ 20020221).
        let cardless = st.cardless_bleeds.0.iter().any(|e| e.0 == m);
        kind == ActionKind::Bleed
            && (!cardless
                || matches!(
                    *o,
                    Choice::TakeAction {
                        action: ActionKind::Bleed,
                        target: None,
                        ..
                    }
                ))
            && st.forced_bleeds.0.contains(&(m, s))
            && st.minions[m.index()].owner == s
            && !st.must_hunt(m)
            && !matches!(
                *o,
                Choice::TakeAction {
                    target: Some(_),
                    ..
                }
            )
            && !matches!(*o, Choice::Play { target: Target::Seat(t), .. }
                | Choice::UseAbility { target: Target::Seat(t), .. } if t != prey)
    }

    /// Chain of Command's vampires of `s` that must still bleed, a bleed
    /// among `options`.
    fn bleeds_due(&self, s: SeatId, options: &[Choice]) -> Vec<MinionId> {
        let forced = self
            .state
            .forced_bleeds
            .0
            .iter()
            .filter(|&&(_, by)| by == s)
            .map(|&(m, _)| m);
        self.state
            .commands
            .iter()
            .filter(|c| c.seat == s && !c.done)
            .flat_map(|c| c.members.iter().copied())
            .chain(forced)
            .filter(|&m| {
                options.iter().any(|o| {
                    matches!(*o, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if minion == m)
                })
            })
            .collect()
    }

    /// `s`'s uncontrolled vampires Chain of Command may put in play for
    /// `than`: younger, no unique one already in play.
    pub(crate) fn commandable(&self, s: SeatId, than: MinionId) -> Vec<u8> {
        let st = &self.state;
        let Some(cap) = st.capacity_of(than) else {
            return Vec::new();
        };
        let in_play = |name: &str| st.minions.iter().any(|v| v.in_play && v.name() == name);
        st.seats[s.index()]
            .uncontrolled
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                let c = &crate::crypt::CRYPT[u.card as usize];
                c.capacity < cap && !(c.unique && in_play(c.name))
            })
            .map(|(i, _)| i as u8)
            .collect()
    }

    /// Before any decision, between actions: a command whose vampire bled
    /// successfully, or none of whose can bleed any more, ends — its
    /// vampires in play to the bottom of their crypt (LSJ 20040518-2).
    pub(crate) fn settle_commands(&mut self) {
        if self.action.is_some() || !self.interrupts.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.state.commands.len() {
            let st = &self.state;
            let c = &st.commands[i];
            let present: Vec<MinionId> = c
                .members
                .iter()
                .copied()
                .filter(|m| st.minions[m.index()].in_play)
                .collect();
            let can = st.active == c.seat
                && present.iter().any(|&m| {
                    let v = &st.minions[m.index()];
                    v.ready() && !v.locked && st.may_bleed_now(m) && !st.no_directed_actions(m)
                });
            if c.done || !can {
                self.state.commands.remove(i);
                for m in present {
                    self.minion_to_crypt_bottom(m);
                }
            } else {
                i += 1;
            }
        }
    }

    /// The mandatory actions among `options`, printed on a minion or on a
    /// card on it, and the minions stuck under one they cannot take (two
    /// copies of one card forcing theirs included). A vampire with no
    /// blood must hunt instead ("unless she must hunt", Elen Kamjian).
    fn mandatory_split(&self, s: SeatId, options: &[Choice]) -> (Vec<Choice>, Vec<MinionId>) {
        let st = &self.state;
        let mut forced = Vec::new();
        let mut stuck = Vec::new();
        for m in st.ready_unlocked(s) {
            let v = &st.minions[m.index()];
            if v.is_vampire() && v.blood == 0 {
                continue;
            }
            // A vampire's printed text, or an ally's card (Cry Wolf); the
            // cards on it (Lunatic Eruption).
            let own = match cards::vampire_of(v) {
                Some(_) => Some(cards::AbilitySource::Vampire(m)),
                None => st
                    .cards
                    .iter()
                    .position(|c| c.in_play && c.body == Some(m))
                    .map(|k| cards::AbilitySource::Card(CardId(k as u32))),
            };
            let on = (0..st.cards.len()).filter_map(|k| {
                let c = &st.cards[k];
                (c.present() && !c.effect_only && c.host == Some(m))
                    .then_some(cards::AbilitySource::Card(CardId(k as u32)))
            });
            let mut due: Vec<(cards::AbilitySource, u8)> = Vec::new();
            for source in own.into_iter().chain(on) {
                for (ai, ability) in source.abilities(st).iter().enumerate() {
                    let ai = ai as u8;
                    if ability.effects.contains(&Effect::MandatoryAction)
                        && !v.acted.iter().any(|a| a.same(source.action_id(st, ai)))
                        && ability.requires.iter().all(|&r| {
                            cards::holds(r, st, s, Some(m), None, None, None, None, false)
                        })
                    {
                        due.push((source, ai));
                    }
                }
            }
            // Two copies of one card forcing it: stuck (LSJ 20041103;
            // advanced rules §3.9.3).
            let name = |src: cards::AbilitySource| match src {
                cards::AbilitySource::Card(id) => Some(st.cards[id.index()].card),
                cards::AbilitySource::Vampire(_) => None,
            };
            let twice = due.iter().enumerate().any(|(i, &(a, _))| {
                name(a).is_some()
                    && due[i + 1..]
                        .iter()
                        .any(|&(b, _)| b != a && name(b) == name(a))
            });
            if twice {
                stuck.push(m);
                continue;
            }
            for (source, ai) in due {
                let offered: Vec<Choice> = options
                    .iter()
                    .copied()
                    .filter(|o| {
                        matches!(o, Choice::UseAbility {
                            source: src,
                            ability,
                            ..
                        } if *src == source && *ability == ai)
                    })
                    .collect();
                if offered.is_empty() {
                    stuck.push(m);
                }
                forced.extend(offered);
            }
            forced.extend(self.diableries_due(s, m, options));
        }
        (forced, stuck)
    }

    /// Phillipe Rigaud's diablerie actions among `options`, any of them
    /// (a type required: advanced rules §3.9.1), while one at an older
    /// torpid vampire is offered; none, he is free (LSJ 20050514).
    fn diableries_due(&self, s: SeatId, m: MinionId, options: &[Choice]) -> Vec<Choice> {
        let st = &self.state;
        if st.printed_mod(m, cards::Stat::MustDiablerizeOlder, Default::default()) <= 0
            || st.must_hunt(m)
        {
            return Vec::new();
        }
        let diableries: Vec<Choice> = options
            .iter()
            .copied()
            .filter(|o| {
                matches!(self.option_action(s, o), Some((a, ActionKind::Diablerie, _)) if a == m)
            })
            .collect();
        let at_older = diableries.iter().any(|o| match *o {
            Choice::TakeAction {
                target: Some(t), ..
            }
            | Choice::Play {
                target: Target::Minion(t),
                ..
            }
            | Choice::UseAbility {
                target: Target::Minion(t),
                ..
            } => st.younger_by(m, t, s),
            _ => false,
        });
        if at_older {
            diableries
        } else {
            Vec::new()
        }
    }
}

/// Does an action require Discipline `d`, at any level: its card's mode
/// played, or the ability declaring it (`cards::ability_disciplines`)?
pub(crate) fn action_requires_discipline(
    st: &crate::state::GameState,
    card: Option<(u16, u8)>,
    ability: Option<(cards::AbilitySource, u8)>,
    d: &str,
) -> bool {
    card.is_some_and(|(c, mode)| {
        LIBRARY[c as usize].modes[cards::library_mode(c, mode as usize)]
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case(d))
    }) || ability.is_some_and(|(src, ab)| {
        cards::ability_disciplines(src.mode(st, ab)).any(|t| t.eq_ignore_ascii_case(d))
    })
}

/// Taunt the Caged Beast [ANI]'s second target: the predator's vampire its
/// terms picked (`Terms::TauntPair`).
/// The card in play an action burns, read off its card's or granted
/// ability's effects: its target card (Arson, Themistocles), or the card
/// granting a burn-this-card action (Maabara).
fn burned_card(
    effects: &[Effect],
    target: Target,
    source: Option<cards::AbilitySource>,
) -> Option<CardId> {
    if effects.contains(&Effect::BurnTargetCard) {
        match target {
            Target::Card(c) => Some(c),
            _ => None,
        }
    } else if effects.contains(&Effect::DeclareAction(ActionKind::BurnCard)) {
        match source {
            Some(cards::AbilitySource::Card(c)) => Some(c),
            _ => None,
        }
    } else {
        None
    }
}

fn second_target_of(card: Option<&PlayCtx>) -> Option<MinionId> {
    let p = card?;
    let terms = cards::lookup(p.card)?.modes.get(p.mode as usize)?.terms;
    matches!(
        terms,
        Some(
            cards::Terms::TauntPair
                | cards::Terms::OptionalSecondTarget { .. }
                | cards::Terms::SecondTarget { .. }
        )
    )
    .then_some(p.picks[0])
    .flatten()
}

fn terms_of(p: &PlayCtx) -> Option<cards::Terms> {
    cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms)
}

/// Bujo's play: a referendum named in another's ash heap
/// (`Terms::OthersAshReferendum`).
pub(crate) fn names_ash_referendum(p: &PlayCtx) -> bool {
    terms_of(p) == Some(cards::Terms::OthersAshReferendum)
}

/// Charming Lobby's play: a referendum named with it
/// (`Terms::NamedReferendum`).
fn names_referendum(p: &PlayCtx) -> bool {
    terms_of(p) == Some(cards::Terms::NamedReferendum)
}

/// An equip directed at its target minion's controller: one putting the
/// card on it (Bloodstone) or choosing it (Incriminating Videotape: "the
/// target", owner 2026-11-19; rules-digest §3.4).
fn equip_at_target(effects: &[Effect]) -> bool {
    effects.contains(&Effect::EquipOntoTarget) || effects.contains(&Effect::ChooseTarget)
}
