//! Card plays from hand (offers enumerated from the definitions), the
//! master and discard phases, terms at announcement (spec §3.1.1), the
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

fn phase_key(source: AbilitySource, ability: u8, limit: Option<Limit>) -> (AbilitySource, u8) {
    match limit {
        Some(Limit::PerPhaseEach) => (source, ability),
        _ => (source, 0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AbilityUser {
    pub seat: SeatId,
    /// Minion read by host predicates and paying host costs (bearer or user).
    pub host: Option<MinionId>,
    /// Minion read as actor (host, granted-action actor, or combat minion).
    pub actor: Option<MinionId>,
}

/// Whose ash heap an ash-play card played now opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AshProbe {
    Own,
    Mirror(SeatId),
}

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

/// Ledger, key, and uses (`None`: unlimited or per-phase in `phase_uses`).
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
        // Per copy per action (ANK 20221102-2); once each action or referendum
        // for this ability, whoever uses it (rules-qa 16.1, 6.6).
        Limit::PerAction => (Ledger::Action, source.action_key(ability), 1),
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

fn political_caller(ctx: &PlayCtx) -> Option<MinionId> {
    LIBRARY
        .get(ctx.card as usize)
        .filter(|c| c.types.contains(&CardType::PoliticalAction))
        .and(ctx.actor)
}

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

fn equip_bearer(ctx: &PlayCtx) -> MinionId {
    ctx.actor.unwrap_or_else(|| ctx.target.minion())
}

fn declared_kind(ability: &cards::ModeDef) -> Option<ActionKind> {
    ability.effects.iter().find_map(|e| match e {
        Effect::DeclareAction(k) => Some(*k),
        _ => None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModeLayers {
    /// Mode `Effect::Layer`s follow placement in the play's effect loop.
    FromEffects,
    /// Pushed with placement when no effect loop runs them.
    Push,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum By {
    Play(Option<CardId>),
    Ability(AbilitySource),
}

pub(crate) struct HookAt<'a> {
    /// Seat checked against rider scope (`None` = unscoped).
    pub seat: Option<SeatId>,
    /// Acting seat and minion at a `Hook::reads_action` hook.
    pub acting: Option<(SeatId, MinionId)>,
    pub on: &'a dyn Fn(&CardInPlay) -> bool,
}

impl HookAt<'static> {
    pub(crate) const ANY: HookAt<'static> = HookAt {
        seat: None,
        acting: None,
        on: &|_| true,
    };

    pub(crate) fn of(seat: SeatId) -> HookAt<'static> {
        HookAt {
            seat: Some(seat),
            ..HookAt::ANY
        }
    }
}

impl<'a> HookAt<'a> {
    pub(crate) fn on(on: &'a dyn Fn(&CardInPlay) -> bool) -> HookAt<'a> {
        HookAt {
            seat: None,
            acting: None,
            on,
        }
    }
}

/// Card play in its as-played window, possibly under a nested cancel.
#[derive(Clone, Debug)]
pub(crate) struct PendingPlay {
    pub ctx: PlayCtx,
    pub window: OrderedWindow,
    pub canceled: bool,
    /// Canceled "(cost is still paid)"; cost is paid when settled.
    pub cost_paid: bool,
}

/// Frenzy card choosing minions: played on picks, not actor (LSJ 20051113).
fn frenzy_on_picks(card: u16, mode: u8) -> bool {
    LIBRARY[card as usize].labels.contains(&Label::Frenzy)
        && cards::lookup(card).is_some_and(|d| {
            matches!(
                d.modes[mode as usize].terms,
                Some(Terms::XMinionPicks { .. })
            )
        })
}

/// Action modifier or reaction: usable once per action by a minion
/// (rulebook "Action Modifier", "Reaction").
fn once_per_action(card: u16) -> bool {
    LIBRARY[card as usize]
        .types
        .iter()
        .any(|t| matches!(t, CardType::ActionModifier | CardType::Reaction))
}

fn use_card(id: CardId, ai: usize, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(id),
        ability: ai as u8,
        actor,
        target,
    }
}

/// Card playing another from hand: reductions and payers are the named card's.
fn names_another(mode: &cards::ModeDef) -> bool {
    mode.effects.iter().any(|e| {
        matches!(
            e,
            Effect::EmployNamed | Effect::EquipNamed | Effect::PlayStrikeFromHandAsRanged(..)
        )
    })
}

/// Recruit discount for `m` on a declared recruit action only
/// (LSJ 20090115-1), on the played mode, never a named card.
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

pub(crate) fn reduce(pool: &mut i32, blood: &mut u8, n: u8) {
    if *pool > 0 {
        *pool = (*pool - n as i32).max(0);
    } else {
        *blood = blood.saturating_sub(n);
    }
}

/// Whether `(pool, blood)` is payable; `pool_may_oust` allows ousting.
fn payable(cost: (i32, u8), have: (i32, u8), pool_may_oust: bool) -> bool {
    let (pool, blood) = cost;
    if pool > 0 {
        (pool_may_oust || pool <= have.0) && blood <= have.1
    } else {
        blood <= have.1
    }
}

pub(crate) fn played_disciplines(card: u16, mode: u8) -> &'static [&'static str] {
    LIBRARY[card as usize]
        .modes
        .get(cards::library_mode(card, mode as usize))
        .map_or(&[], |m| m.tags)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostThen {
    Terms,
    /// Reductions ran after terms named the card they apply to.
    AsPlayed,
    /// Found equipment is paid and equipped once chosen (TOM 19960130).
    EquipFound,
    /// Found ally paid/placed/recruited; reductions apply (LSJ 20090920-2).
    AllyFound {
        recruit: bool,
        from_hand: bool,
    },
    RetainerFound {
        extra_life: u8,
        off: u8,
    },
    ExtraHire {
        left: u8,
        hired: u8,
    },
    /// Reached through its version only.
    EquipFree,
    /// Keeps its version for action resolution; reached via version only.
    AshNamed,
    /// Ash-heap retainer employed at action resolution after optional cost
    /// reductions (spec §1.7.3).
    AshRetainerFound,
}

/// First definition mode per printed mode in `versions`.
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

fn mode_strike(card: u16, mode: u8) -> Option<cards::StrikeKind> {
    cards::lookup(card).and_then(|d| {
        d.modes[mode as usize].effects.iter().find_map(|e| match e {
            Effect::Strike(k) => Some(*k),
            _ => None,
        })
    })
}

/// Hand strike mode by `actor` with all non-ranged strikes using `d`
/// (rules-digest D29).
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

/// Mode effects of card `id` in play (mode-less placements read mode 0).
fn store_markers(st: &crate::state::GameState, id: CardId) -> &'static [Effect] {
    let c = &st.cards[id.index()];
    cards::lookup(c.card).map_or(&[][..], |d| {
        d.modes.get(c.mode as usize).unwrap_or(&d.modes[0]).effects
    })
}

pub(crate) fn store_lend(st: &crate::state::GameState, id: CardId) -> Option<(&'static str, bool)> {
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

/// True if `from` lends a Discipline meeting mode `mi` of `card` for `m`.
pub(crate) fn lent_by_source(
    st: &crate::state::GameState,
    from: Option<CardId>,
    m: MinionId,
    card: u16,
    mi: usize,
) -> bool {
    let mirrored = from.is_some_and(|f| crate::state::mirrored_ash(f).is_some())
        && cards::met_lending_one_basic(st, m, card, mi);
    let echoed = from
        .filter(|&f| !crate::state::virtual_source(f))
        .and_then(|f| store_lend(st, f))
        .is_some_and(|(d, superior)| cards::met_lending(st, m, card, mi, d, superior));
    mirrored || echoed
}

/// Cards stored here are used free without counting as a play.
pub(crate) fn store_used_free(st: &crate::state::GameState, id: CardId) -> bool {
    !crate::state::virtual_source(id)
        && store_markers(st, id)
            .iter()
            .any(|e| matches!(e, Effect::BearerUsesStoredAsIf { .. }))
}

/// Whether `m` meets mode `mi` of `card` when played from `from`.
pub(crate) fn meets_disciplines_from(
    st: &crate::state::GameState,
    from: Option<CardId>,
    m: MinionId,
    card: u16,
    mi: usize,
) -> bool {
    let lent = lent_by_source(st, from, m, card, mi);
    if from.is_some_and(|f| store_used_free(st, f)) {
        lent
    } else {
        cards::has_disciplines(st, m, card, mi) || lent
    }
}

/// Whether `actor` (of `seat`) may play `card` (`mode`) from non-hand `from`.
pub(crate) fn store_allows_actor(
    st: &crate::state::GameState,
    seat: SeatId,
    from: CardId,
    card: u16,
    mode: u8,
    actor: Option<MinionId>,
) -> bool {
    if from == crate::state::ASH_NEXT_ACTION {
        return actor.is_some()
            && actor == st.seats[seat.index()].next_from_ash.0.map(|(m, _)| m)
            && cards::lookup(card).is_some_and(|d| {
                d.modes[mode as usize]
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::DeclareAction(_)))
            });
    }
    if from == crate::state::ASH_GRANTED {
        return actor.is_some_and(|m| st.plays_from_own_ash(m, card));
    }
    if let Some(host) = crate::state::minion_store_of(from) {
        return actor == Some(host);
    }
    if crate::state::others_ash(from).is_some() {
        return actor.is_some_and(|m| {
            st.printed_mod(
                m,
                cards::Stat::PlaysPoliticalFromOthersAsh,
                Default::default(),
            ) > 0
        });
    }
    if crate::state::virtual_source(from) {
        return actor.is_none_or(|m| st.minions[m.index()].owner == seat);
    }
    let c = &st.cards[from.index()];
    if let Some(body) = c.body {
        if cards::stored_use_source(st, body) == Some(from) {
            return actor == Some(body);
        }
    }
    // Bearer-restricted stores precede `store_lend`: both match free-use
    // Discipline-lending equipment (ANK 20180719-3).
    if let Some(who) = store_markers(st, from).iter().find_map(|e| match *e {
        Effect::BearerAimStore => Some(cards::Bearer::Any),
        Effect::BearerStore(who) => Some(who),
        Effect::BearerUsesStoredAsIf { .. } => Some(cards::Bearer::Vampire),
        _ => None,
    }) {
        return actor.is_some()
            && actor
                == c.bearer().filter(|&b| {
                    who.is(st, b)
                        && !(cards::is_equipment_in_play(c.card) && st.equipment_unusable(b))
                });
    }
    if store_lend(st, from).is_some() {
        return actor.is_some_and(|m| {
            st.minions[m.index()].is_vampire() && st.minions[m.index()].owner == seat
        });
    }
    let clan = store_markers(st, from).iter().find_map(|e| match *e {
        Effect::PlayableFromStore(k) => Some(k),
        _ => None,
    });
    match actor {
        None => clan == Some(""),
        Some(m) => {
            let v = &st.minions[m.index()];
            v.owner == seat && (clan == Some("") || clan.is_some() && v.clan() == clan)
        }
    }
}

/// Whether `m` (owned by `seat`) may play a reaction `card` from `from`.
pub(crate) fn store_allows_minion(
    st: &crate::state::GameState,
    seat: SeatId,
    from: Option<CardId>,
    card: u16,
    m: MinionId,
) -> bool {
    let Some(loc) = from else {
        return true;
    };
    if crate::state::virtual_source(loc)
        && loc != crate::state::ASH_GRANTED
        && crate::state::minion_store_of(loc).is_none()
    {
        return false;
    }
    store_allows_actor(st, seat, loc, card, 0, Some(m))
}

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
