//! Card plays from hand (offers enumerated from the definitions), the
//! master and discard phases, terms at announcement (rules-qa 3.5), the
//! as-played cancel stack (spec §1.8), resolution, replacement draws and
//! in-play abilities.

use crate::cards::families::Family;
use crate::cards::{
    self, AbilitySource, Actor, Effect, Hook, Layer, Limit, PlayCtx, Requirement, Rider, Scope,
    Target, TargetKind, TargetSpec, Terms, Until, Window,
};
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::draws::{DrawSource, ExtraDraws, Interrupt};
use crate::game::{Engine, Flow, Pending};
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, Label, LIBRARY};
use crate::notes::{Cause, Rule, Source};
use crate::state::{
    distinct, ActionId, CardId, CardInPlay, Expiry, GrantPayer, Held, OutOfTurn, Release, TimedStat,
};
use crate::window::OrderedWindow;

mod abilities;
mod announce;
mod effects;
mod options;
mod replace;
mod riders;

/// The once-per-phase key of an in-play ability: the copy, or the copy and
/// mode under `Limit::PerPhaseEach`.
fn phase_key(source: AbilitySource, ability: u8, limit: Option<Limit>) -> (AbilitySource, u8) {
    match limit {
        Some(Limit::PerPhaseEach) => (source, ability),
        _ => (source, 0),
    }
}

/// Who uses an in-play ability (`Engine::ability_user`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AbilityUser {
    /// The Methuselah using it: its terms are theirs to choose, its
    /// effects theirs.
    pub seat: SeatId,
    /// The minion its host predicates read and its host costs are paid
    /// by: the card's bearer, the vampire whose text it is, the vampire
    /// using a card it is not on.
    pub host: Option<MinionId>,
    /// The minion its play predicates read as the actor, and its combat
    /// effects apply to: the host, the minion declaring a granted action,
    /// or the user's minion in combat for an ability used from out of the
    /// combat (Opikun).
    pub actor: Option<MinionId>,
}

/// The ash heap a Spiritual Guidance or Reality Mirror played now would
/// open (`Engine::ash_play_offered`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AshProbe {
    /// The player's own (Spiritual Guidance).
    Own,
    /// The opposing minion's controller's (Reality Mirror).
    Mirror(SeatId),
}

/// A record of ability uses a per-copy limit counts in.
#[derive(Clone, Copy, Debug)]
enum Ledger {
    Combat,
    Round,
    Exchange,
    Action,
    Referendum,
    Turn,
    Game,
}

/// Where `limit` counts the uses of `ability` of `source`: the ledger, the
/// key, the uses allowed (`None`: unlimited, or once per phase through
/// `phase_uses`).
fn limit_slot(
    limit: Option<Limit>,
    source: AbilitySource,
    ability: u8,
) -> Option<(Ledger, (AbilitySource, u8), usize)> {
    let used = source.use_key(ability);
    Some(match limit? {
        Limit::PerCombat => (Ledger::Combat, used, 1),
        Limit::TwicePerCombat => (Ledger::Combat, used, 2),
        Limit::PerCombatCard => (Ledger::Combat, source.use_key(0), 1),
        Limit::PerRound => (Ledger::Round, used, 1),
        Limit::PerRoundCard => (Ledger::Round, source.use_key(0), 1),
        Limit::PerExchange => (Ledger::Exchange, used, 1),
        // Per copy per action (Haqim's Law: Retribution, ANK 20221102-2);
        // once each action or referendum for this ability, whoever uses it
        // ("after …", "during …": rules-qa 16.1, 58.7 — Forward Momentum,
        // Alamut).
        Limit::PerAction => (Ledger::Action, source.action_key(ability), 1),
        // One use each action for the card, whoever the actor (Camarilla
        // Conclave).
        Limit::PerActionCard => (Ledger::Action, source.action_key(0), 1),
        Limit::PerReferendum => (Ledger::Referendum, used, 1),
        Limit::PerReferendumCard => (Ledger::Referendum, source.action_key(0), 1),
        Limit::PerTurn => (Ledger::Turn, used, 1),
        Limit::PerTurnCard => (Ledger::Turn, source.use_key(0), 1),
        Limit::PerGame => (Ledger::Game, used, 1),
        Limit::PerPhaseEach
        | Limit::PerPhaseEachTarget
        | Limit::PerReferendumEachUser
        | Limit::PerReferendumEachSeat => {
            return None;
        }
        Limit::BetweenUnlockPhases
        | Limit::OnePerCombat
        | Limit::OnePerAction
        | Limit::OnePerActionThisMode
        | Limit::PerCombatThisMode
        | Limit::NotAfterLastRound => {
            unreachable!("a card-play limit on an ability")
        }
    })
}

/// The minion playing `ctx`, a political action card (Johannes Castelein).
fn political_caller(ctx: &PlayCtx) -> Option<MinionId> {
    LIBRARY
        .get(ctx.card as usize)
        .filter(|c| c.types.contains(&CardType::PoliticalAction))
        .and(ctx.actor)
}

/// The blood the played mode itself takes off its card's cost (Hay Ride
/// [SAN]: "this card costs 1 fewer blood").
pub(crate) fn mode_blood_off(ctx: &PlayCtx) -> u8 {
    cards::lookup(ctx.card)
        .and_then(|d| d.modes.get(ctx.mode as usize))
        .map_or(0, |m| {
            m.effects
                .iter()
                .map(|e| match e {
                    Effect::CostsLessBlood(n) => *n,
                    _ => 0,
                })
                .sum()
        })
}

/// The minion an equipment from hand goes to: the card's actor, or the
/// minion a master targets (Angel of Berlin).
fn equip_bearer(ctx: &PlayCtx) -> MinionId {
    ctx.actor.unwrap_or_else(|| ctx.target.minion())
}

/// The action an ability grants, if it does (`Effect::DeclareAction`).
fn declared_kind(ability: &cards::ModeDef) -> Option<ActionKind> {
    ability.effects.iter().find_map(|e| match e {
        Effect::DeclareAction(k) => Some(*k),
        _ => None,
    })
}

/// How a card put in play as it resolves (`Engine::place_now`) gets its
/// mode's layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeLayers {
    /// From the mode's own `Effect::Layer`s, which follow the placement in
    /// the effects the play resolves (every definition: none comes first).
    FromEffects,
    /// All at once with the placement: no effect loop runs the mode's
    /// layers (a referendum's card, Pillars Fall after combat).
    Push,
}

/// Who resolves a shared effect (`Engine::apply_shared_effect`): a card
/// played, with the card it put in play if any, or an in-play ability.
#[derive(Clone, Copy, Debug)]
pub(crate) enum By {
    Play(Option<CardId>),
    Ability(AbilitySource),
}

/// Where a hook fires (`Engine::fired_riders`).
pub(crate) struct HookAt<'a> {
    /// The seat a rider's scope is read against: the active Methuselah at a
    /// phase hook, the event's seat at an "own" one; `None` where the scope
    /// does not restrict.
    pub seat: Option<SeatId>,
    /// At a `Hook::reads_action` hook, the seat and minion its riders'
    /// requirements are read for.
    pub acting: Option<(SeatId, MinionId)>,
    /// The cards the hook fires on (the host's, the cards a minion played
    /// …).
    pub on: &'a dyn Fn(&CardInPlay) -> bool,
}

impl HookAt<'static> {
    /// Every card in play's riders, unscoped.
    pub(crate) const ANY: HookAt<'static> = HookAt {
        seat: None,
        acting: None,
        on: &|_| true,
    };

    /// The riders of `seat`'s cards in play (scoped to that seat).
    pub(crate) fn of(seat: SeatId) -> HookAt<'static> {
        HookAt {
            seat: Some(seat),
            ..HookAt::ANY
        }
    }
}

impl<'a> HookAt<'a> {
    /// The riders of the cards `on` names, unscoped.
    pub(crate) fn on(on: &'a dyn Fn(&CardInPlay) -> bool) -> HookAt<'a> {
        HookAt {
            seat: None,
            acting: None,
            on,
        }
    }
}

/// A card play between announcement and resolution: its as-played window is
/// open (other Methuselahs may cancel it), possibly beneath a nested cancel.
#[derive(Clone, Debug)]
pub(crate) struct PendingPlay {
    pub ctx: PlayCtx,
    pub window: OrderedWindow,
    pub canceled: bool,
    /// Canceled "(cost is still paid)" (Meditative Grove): its cost is
    /// paid as it is settled.
    pub cost_paid: bool,
}

/// A frenzy card choosing minions (Bloodlust): played on its picks, not
/// its actor (rules-qa 28.11).
fn frenzy_on_picks(card: u16, mode: u8) -> bool {
    LIBRARY[card as usize].labels.contains(&Label::Frenzy)
        && cards::lookup(card).is_some_and(|d| {
            matches!(
                d.modes[mode as usize].terms,
                Some(Terms::XMinionPicks { .. })
            )
        })
}

/// An action modifier or a reaction: a minion plays the same one once in
/// an action (rulebook "Action Modifier", "Reaction").
fn once_per_action(card: u16) -> bool {
    LIBRARY[card as usize]
        .types
        .iter()
        .any(|t| matches!(t, CardType::ActionModifier | CardType::Reaction))
}

/// Use ability `ai` of card `id` in play.
fn use_card(id: CardId, ai: usize, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(id),
        ability: ai as u8,
        actor,
        target,
    }
}

/// A card playing another from hand (Piper, Contraband, Blood of the Cobra
/// [QUI]): the reductions and payers are the named card's.
fn names_another(mode: &cards::ModeDef) -> bool {
    mode.effects.iter().any(|e| {
        matches!(
            e,
            Effect::EmployNamed | Effect::EquipNamed | Effect::PlayStrikeFromHandAsRanged(..)
        )
    })
}

/// Charisma's discount for `m` playing `mode`: a mode declaring a recruit
/// ally action only, not a recruit outside an action (LSJ 20090115-1). The
/// mode of the card played, never of a card it names (Piper's ally).
fn recruit_off(
    st: &crate::state::GameState,
    (card, mi): (u16, u8),
    mode: &cards::ModeDef,
    m: MinionId,
) -> u8 {
    if mode
        .effects
        .contains(&Effect::DeclareAction(ActionKind::Recruit))
    {
        st.recruit_discount(m, card, mi)
    } else {
        0
    }
}

/// The play's reduction of the card it names (`Effect::NamedCardOff`).
fn named_card_off(ctx: &PlayCtx, pool: &mut i32, blood: &mut u8) {
    let off = cards::lookup(ctx.card)
        .into_iter()
        .flat_map(|d| d.modes[ctx.mode as usize].effects)
        .find_map(|e| match *e {
            Effect::NamedCardOff { pool, blood } => Some((pool, blood)),
            _ => None,
        });
    if let Some((p, b)) = off {
        if *pool > 0 {
            *pool = (*pool - p as i32).max(0);
        } else {
            *blood = blood.saturating_sub(b);
        }
    }
}

/// A reduction "by n blood or pool": off the cost's pool if it has any,
/// else off its blood.
pub(crate) fn reduce(pool: &mut i32, blood: &mut u8, n: u8) {
    if *pool > 0 {
        *pool = (*pool - n as i32).max(0);
    } else {
        *blood = blood.saturating_sub(n);
    }
}

/// Is a cost of `(pool, blood)`, reduced (`Engine::reduced`), payable out
/// of `have`? A pool cost paid down to 0 counts; with `pool_may_oust`, any
/// pool cost does.
fn payable(cost: (i32, u8), have: (i32, u8), pool_may_oust: bool) -> bool {
    let (pool, blood) = cost;
    if pool > 0 {
        (pool_may_oust || pool <= have.0) && blood <= have.1
    } else {
        blood <= have.1
    }
}

/// The tags a card is played with in definition mode `mode` (its library
/// mode's: the Disciplines used, card-type markers of a combo card).
pub(crate) fn played_disciplines(card: u16, mode: u8) -> &'static [&'static str] {
    LIBRARY[card as usize]
        .modes
        .get(cards::library_mode(card, mode as usize))
        .map_or(&[], |m| m.tags)
}

/// What follows the cost reductions announced for a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostThen {
    /// The card's terms, then its as-played window.
    Terms,
    /// Its as-played window: the reductions were asked after the card's
    /// terms named the card they are for (Piper's ally, Contraband's
    /// equipment).
    AsPlayed,
    /// The equipment a library search found is paid and equipped (Magic of
    /// the Smith, Michael Harris: offered once it is chosen, rules-qa 38.5).
    EquipFound,
    /// The ally a search found is paid and put in play, or recruited
    /// (Antonio d'Erlette: reductions apply, LSJ 20090920-2).
    AllyFound { recruit: bool, from_hand: bool },
    /// The retainer a search found is paid and employed, `off` less, with
    /// `extra_life` (Muricia's Call, Children of Stone).
    RetainerFound { extra_life: u8, off: u8 },
    /// One of Zhenga's additional hires is paid and hired, the hires asked
    /// on (`left`, `hired` so far).
    ExtraHire { left: u8, hired: u8 },
    /// The equipment a free search found is equipped, no cost (Lambach's
    /// Eye of Hazimel): reached through its version only.
    EquipFree,
    /// The retainer Patrizia Giovanni names keeps its version for her
    /// action's resolution: reached through its version only.
    AshNamed,
}

/// The modes of `versions` (a bit a mode) a version choice offers: the
/// first definition mode of each printed one (`CardDef::lines`).
pub(crate) fn version_modes(card: u16, versions: u16) -> Vec<u8> {
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for mi in (0..16).filter(|&mi| versions & 1 << mi != 0) {
        let printed = cards::library_mode(card, mi);
        if !seen.contains(&printed) {
            seen.push(printed);
            out.push(mi as u8);
        }
    }
    out
}

/// The strike a card's `mode` makes, if any (Imprison's toll reads it).
fn mode_strike(card: u16, mode: u8) -> Option<cards::StrikeKind> {
    cards::lookup(card).and_then(|d| {
        d.modes[mode as usize].effects.iter().find_map(|e| match e {
            Effect::Strike(k) => Some(*k),
            _ => None,
        })
    })
}

/// `o` plays from the hand, by `actor`, a strike card mode whose strikes
/// are all non-ranged and that requires `d` (Blood of the Cobra [QUI];
/// rules-digest D29).
pub(crate) fn strike_as_ranged(
    hand: &[(u16, Option<CardId>)],
    o: &Choice,
    actor: MinionId,
    d: &str,
) -> bool {
    let Choice::Play {
        card,
        mode,
        actor: a,
        ..
    } = *o
    else {
        return false;
    };
    let (lib, from) = hand[card as usize];
    if from.is_some() || a != Some(actor) {
        return false;
    }
    let Some(def) = cards::lookup(lib) else {
        return false;
    };
    let mut strikes = def.modes[mode as usize]
        .effects
        .iter()
        .filter_map(|e| match e {
            Effect::Strike(k) | Effect::CommittedStrike(k) => Some(k.ranged()),
            Effect::WeaponStrikePlus(_) => Some(false),
            _ => None,
        });
    let any = strikes.clone().next().is_some();
    any && strikes.all(|ranged| !ranged)
        && LIBRARY[lib as usize].modes[cards::library_mode(lib, mode as usize)]
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case(d))
}

/// A strike card, as played in `mode`: a strike — a dodge included — played
/// at strike declaration or at the maneuver (Slam), or a card using a melee
/// weapon's strike (Anticipation [aus]).
pub(crate) fn is_strike_mode(card: u16, mode: u8) -> bool {
    cards::lookup(card).is_some_and(|d| {
        d.modes[mode as usize].effects.iter().any(|e| {
            matches!(
                e,
                Effect::Strike(_) | Effect::CommittedStrike(_) | Effect::WeaponStrikePlus(_)
            )
        })
    })
}

/// Chain of Command's vampires beyond X ([DOM]'s X+1).
fn command_more(ctx: &PlayCtx) -> u8 {
    cards::lookup(ctx.card).expect("definition").modes[ctx.mode as usize]
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::CommandUncontrolled { more, .. } => Some(*more),
            _ => None,
        })
        .expect("a command mode")
}

/// The marker effects of the card in play `id`, in the mode it was played
/// in (Persistent Echo's [mel]); a mode-less placement reads its first.
fn store_markers(st: &crate::state::GameState, id: CardId) -> &'static [Effect] {
    let c = &st.cards[id.index()];
    cards::lookup(c.card).map_or(&[][..], |d| {
        d.modes.get(c.mode as usize).unwrap_or(&d.modes[0]).effects
    })
}

/// The Discipline the card in play `id` lends to the vampires playing its
/// stored card, and whether at superior (Persistent Echo).
fn store_lend(st: &crate::state::GameState, id: CardId) -> Option<(&'static str, bool)> {
    store_markers(st, id).iter().find_map(|e| match *e {
        Effect::VampiresPlayStoredAsIf {
            discipline,
            superior,
        }
        | Effect::BearerUsesStoredAsIf {
            discipline,
            superior,
        } => Some((discipline, superior)),
        _ => None,
    })
}

/// The store `id`'s cards are used free, no play counted (Inscription).
fn store_used_free(st: &crate::state::GameState, id: CardId) -> bool {
    !crate::state::virtual_source(id)
        && store_markers(st, id)
            .iter()
            .any(|e| matches!(e, Effect::BearerUsesStoredAsIf { .. }))
}

/// The blood an action's printed cost takes (`Effect::PayBlood`).
fn action_blood(effects: &[Effect]) -> u8 {
    effects
        .iter()
        .map(|e| match e {
            Effect::PayBlood(n) => *n,
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{find_card, find_library};

    // The offer, the terms and the resolution read one user. Carver's
    // Meat Packing and Storage: "any Methuselah's vampire", no "you
    // control": the user is the controller of the vampire using it, not
    // the card's.
    #[test]
    fn any_ready_vampire_ability_is_used_by_the_vampires_controller() {
        let mut e = Engine::bare(3);
        let m = e.add_minion(SeatId(1), find_card("Abraham DuSable"), 5, false);
        let card = find_library("Carver's Meat Packing and Storage");
        e.state
            .cards
            .push(CardInPlay::new(card, SeatId(0), None, 0));
        let id = CardId(e.state.cards.len() as u32 - 1);
        let source = AbilitySource::Card(id);
        let ai = source
            .abilities(&e.state)
            .iter()
            .position(|a| a.actor == Actor::AnyReadyVampire)
            .expect("its vampire ability") as u8;
        let u = e.ability_user(source, ai, SeatId(1), Some(m));
        assert_eq!(u.seat, SeatId(1));
        assert_eq!((u.host, u.actor), (Some(m), Some(m)));
    }

    // A "Methuselahs can …" ability is the asked seat's, its
    // requirements read for them — not the active Methuselah's. Judgment:
    // Camarilla Segregation prints none: asked of a seat out of its turn,
    // the gate lets it through for that seat.
    #[test]
    fn methuselah_ability_is_used_by_the_seat_asked() {
        let mut e = Engine::bare(3);
        let card = find_library("Judgment: Camarilla Segregation");
        e.state
            .cards
            .push(CardInPlay::new(card, SeatId(0), None, 0));
        let source = AbilitySource::Card(CardId(e.state.cards.len() as u32 - 1));
        assert_eq!(e.state.active, SeatId(0));
        for seat in [SeatId(1), SeatId(2)] {
            let u = e
                .ability_gate(seat, Window::MasterPhase, source, 0, None)
                .expect("usable by the seat asked");
            assert_eq!((u.seat, u.host, u.actor), (seat, None, None));
        }
    }
}
