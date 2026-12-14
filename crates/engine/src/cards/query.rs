//! Card, vampire, mode, cost, and trait queries
//! over static definitions and live state.

use super::{
    defs, holds_for_minion, vampires, CardDef, CardFilter, Effect, MetKey, ModeDef, Modifier,
    PlayCtx, PlaysAsTitle, Requirement, Stat, StatSet, StrikeKind, Target, TargetKind, Terms,
    TitleClass, VampireDef, XCount, SPECIFIC_TITLES,
};
use crate::actions::ActionCtx;
use crate::crypt::{Sect, Title};
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, Cost, LIBRARY};
use crate::referendum::ReferendumCtx;
use crate::state::GameState;

/// Mode requiring a title class other than `Any` or `Magaji`.
pub fn requires_non_laibon_title(mode: &ModeDef) -> bool {
    mode.requires.iter().any(|r| {
        matches!(r, Requirement::ActorTitleIn(cs)
            if cs.iter().any(|c| !matches!(c, TitleClass::Any | TitleClass::Magaji)))
    })
}

pub fn mortal_hire(card: u16) -> bool {
    let c = &crate::library::LIBRARY[card as usize];
    c.labels.contains(&crate::library::Label::Mortal)
        && (c.types.contains(&CardType::Ally) || c.types.contains(&CardType::Retainer))
}

pub fn hold_of(mode: &ModeDef) -> Option<CardType> {
    mode.effects.iter().find_map(|e| match e {
        Effect::GiveHold { of, .. } => Some(*of),
        _ => None,
    })
}

/// True if effects grant a maneuver now or later this combat (LSJ 20060725).
pub fn gives_maneuver(effects: &[Effect]) -> bool {
    effects.iter().any(|e| {
        matches!(
            e,
            Effect::Maneuver
                | Effect::OptionalManeuver
                | Effect::NextRoundManeuver
                | Effect::CombatManeuver
                | Effect::OptionalCloseManeuver
                | Effect::ManeuverForBlood(_)
                | Effect::CloseManeuverForBlood(_)
                | Effect::CommittedStrike(_)
        )
    })
}

pub fn gives_press(effects: &[Effect]) -> bool {
    effects.iter().any(|e| {
        matches!(
            e,
            Effect::Press
                | Effect::OptionalPress
                | Effect::PressThisRound
                | Effect::ContinuePressThisRound
                | Effect::EndPressThisRound
        )
    })
}

/// Equipment or conviction card (`u16::MAX` sentinel returns `false`).
pub fn equipment_or_conviction(card: u16) -> bool {
    LIBRARY.get(card as usize).is_some_and(|c| {
        c.types.contains(&CardType::Equipment) || c.types.contains(&CardType::Conviction)
    })
}

pub fn grants_intercept(effects: &[Effect]) -> bool {
    effects.iter().any(|e| match *e {
        Effect::AddIntercept(n) => n > 0,
        Effect::AttemptingIntercept(n) | Effect::AttemptingVampireIntercept(n) => n > 0,
        Effect::TargetInterceptThisAction(n) => n > 0,
        Effect::AddInterceptX
        | Effect::TargetAttemptsBlock(_)
        | Effect::CircleIntercept { .. }
        | Effect::BurnForInterceptThisAction => true,
        Effect::If { then, .. } => grants_intercept(std::slice::from_ref(then)),
        _ => false,
    })
}

/// Ally matching `of` (any ally if `of` is empty).
pub fn ash_ally(card: u16, of: &[CardFilter]) -> bool {
    LIBRARY[card as usize].types.contains(&CardType::Ally)
        && (of.is_empty() || of.iter().any(|f| f.matches(card)))
}

pub fn requires_imbued(card: u16) -> bool {
    let c = &LIBRARY[card as usize];
    let imbued = || crate::crypt::CRYPT.iter().filter(|v| v.imbued);
    c.types
        .iter()
        .any(|t| matches!(t, CardType::Power | CardType::Conviction))
        || c.clans.iter().any(|k| imbued().any(|v| v.clan == *k))
        || c.disciplines
            .iter()
            .any(|d| imbued().any(|v| v.disciplines.iter().any(|vd| vd.eq_ignore_ascii_case(d))))
        || lookup(card).is_some_and(|d| {
            d.modes.iter().any(|m| {
                m.requires.iter().any(|r| {
                    matches!(
                        r,
                        Requirement::ActorImbued
                            | Requirement::ControlsReadyImbued
                            | Requirement::ReadyImbuedInPlay
                    )
                })
            })
        })
}

/// Melee weapon's strength, hand, or close
/// fixed-damage strike (LSJ 20090114).
pub fn melee_strike(card: u16) -> Option<(usize, StrikeKind)> {
    if !is_melee_weapon(card) {
        return None;
    }
    weapon_damage_strike(card).filter(|(_, k)| {
        matches!(
            k,
            StrikeKind::Melee { .. }
                | StrikeKind::Hand { .. }
                | StrikeKind::Damage { ranged: false, .. }
        )
    })
}

/// Weapon carrying `Label::Melee` (rules-qa 127.236).
pub fn is_melee_weapon(card: u16) -> bool {
    is_weapon(card)
        && LIBRARY[card as usize]
            .labels
            .contains(&crate::library::Label::Melee)
}

/// Weapon's damaging strike (including a weapon's own hand strike):
/// `(ability_idx, kind)`.
pub fn weapon_damage_strike(card: u16) -> Option<(usize, StrikeKind)> {
    let def = lookup(card)?;
    let weapon = is_weapon(card);
    def.abilities.iter().enumerate().find_map(|(i, m)| {
        m.effects.iter().find_map(|e| match e {
            Effect::Strike(k @ (StrikeKind::Melee { .. } | StrikeKind::Damage { .. })) => {
                Some((i, *k))
            }
            Effect::Strike(k @ StrikeKind::Hand { .. }) if weapon => Some((i, *k)),
            _ => None,
        })
    })
}

/// A weapon's regular strike damage against a generic opponent, and whether any
/// is aggravated (RTR 19980623); None without a damaging strike.
pub fn regular_strike_damage(card: u16) -> Option<(u8, bool)> {
    let def = lookup(card)?;
    def.abilities
        .iter()
        .flat_map(|m| m.effects.iter())
        .filter_map(|e| match e {
            Effect::Strike(StrikeKind::Damage { n, aggravated, .. }) => Some((*n, *aggravated)),
            Effect::Strike(StrikeKind::Melee { bonus, aggravated }) => {
                Some((1 + bonus, *aggravated))
            }
            Effect::Strike(StrikeKind::Hand { bonus }) if is_weapon(card) => {
                Some((1 + bonus, false))
            }
            _ => None,
        })
        .reduce(|(a, x), (b, y)| (a.max(b), x || y))
}

pub fn burns_at_combat_end(card: u16, mode: u8) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes[mode as usize]
            .effects
            .contains(&Effect::BurnAtCombatEnd)
    })
}

pub fn burns_at_action_end(card: u16, mode: u8) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes[mode as usize]
            .effects
            .contains(&Effect::BurnAtActionEnd)
    })
}

pub fn becomes_weapon(card: u16) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes
            .iter()
            .any(|m| m.effects.contains(&Effect::BecomesWeapon))
    })
}

/// Weapon with a ranged strike (LSJ 20060825).
pub fn is_ranged_weapon(card: u16) -> bool {
    is_weapon(card)
        && lookup(card).is_some_and(|d| {
            d.abilities.iter().flat_map(|m| m.effects.iter()).any(|e| {
                matches!(
                    e,
                    Effect::Strike(
                        StrikeKind::Damage { ranged: true, .. }
                            | StrikeKind::StealBlood { ranged: true, .. }
                            | StrikeKind::RangedBurnEquipment
                            // Ranged strength-based strike (LSJ 20060825).
                            | StrikeKind::RangedStrength { .. }
                    )
                )
            })
        })
}

pub fn searches_store(card: u16) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes.iter().any(|m| {
            m.effects
                .iter()
                .any(|e| matches!(e, Effect::SearchStore { .. }))
        })
    })
}

/// Gun by printed label or `Effect::BecomesGun`.
pub fn is_gun(card: u16) -> bool {
    LIBRARY[card as usize]
        .labels
        .contains(&crate::library::Label::Gun)
        || lookup(card).is_some_and(|d| {
            d.modes
                .iter()
                .any(|m| m.effects.contains(&Effect::BecomesGun))
        })
}

pub fn is_weapon(card: u16) -> bool {
    LIBRARY[card as usize]
        .labels
        .contains(&crate::library::Label::Weapon)
        || becomes_weapon(card)
}

pub fn card_title(card: u16) -> Option<Title> {
    lookup(card)?.modes.iter().find_map(|m| {
        m.effects.iter().find_map(|e| match e {
            Effect::RepresentsTitle(t) => Some(*t),
            _ => None,
        })
    })
}

/// Disciplines required by an ability's declared action (matching its user's
/// requirement; LSJ 20080604; rules-qa 131.8).
pub fn ability_disciplines(mode: &ModeDef) -> impl Iterator<Item = &'static str> + '_ {
    mode.requires.iter().filter_map(|r| match r {
        Requirement::ActorHasDiscipline(d) => Some(*d),
        _ => None,
    })
}

pub fn discipline_key(tag: &str) -> &'static str {
    let lower = tag.to_ascii_lowercase();
    DISCIPLINE_KEYS
        .iter()
        .copied()
        .find(|k| *k == lower)
        .unwrap_or("?")
}

/// True for Discipline tags; `"mal"` and `"str"` are not Disciplines.
pub fn is_discipline(tag: &str) -> bool {
    !matches!(discipline_key(tag), "?" | "mal" | "str")
}

pub fn is_virtue(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "def" | "inn" | "jud" | "mar" | "red" | "ven" | "viz"
    )
}

/// All Discipline keys; index matches `discipline_key` level tables.
pub const DISCIPLINE_KEYS: [&str; 34] = [
    "abo", "ani", "aus", "cel", "chi", "dai", "dem", "dom", "fli", "for", "mel", "myt", "nec",
    "obe", "obf", "obl", "obt", "pot", "pre", "pro", "qui", "san", "ser", "spi", "str", "tem",
    "tha", "thn", "val", "vic", "vis", "mal", "flight", "vin",
];

/// Non-electronic, non-vehicle, non-weapon
/// equipment (including locations; ANK 20220824).
pub fn plain_equipment(card: u16) -> bool {
    use crate::library::Label;
    let c = &LIBRARY[card as usize];
    c.types.contains(&CardType::Equipment)
        && ![Label::Electronic, Label::Vehicle, Label::Weapon, Label::Gun]
            .iter()
            .any(|l| c.labels.contains(l))
}

/// The library mode (printed Discipline level, windows) of definition mode
/// `mi`: its `CardDef::lines` entry, else the same index.
pub fn library_mode(card: u16, mi: usize) -> usize {
    match lookup(card) {
        Some(d) if !d.lines.is_empty() => d.lines[mi] as usize,
        _ => mi,
    }
}

/// Card `card` played in mode `mode` requires
/// Discipline `d`, at either level (rules-digest D29).
pub fn played_tags_require(card: u16, mode: u8, d: &str) -> bool {
    LIBRARY[card as usize].modes[library_mode(card, mode as usize)]
        .tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case(d))
}

/// True if `p` targets `seat`'s minion or card with `label`, from hand or as if
/// (LSJ 20060106); named-only plays have no window (RTR 20001020).
pub fn played_action_card_at(
    st: &GameState,
    seat: SeatId,
    label: crate::library::Label,
    p: &PlayCtx,
) -> bool {
    // A political action card's terms choose, never target (spec §3.1.4).
    let action_card = lookup(p.card).is_some_and(|d| {
        d.modes[p.mode as usize].effects.iter().any(|e| {
            matches!(e, Effect::DeclareAction(k) if *k != crate::decision::ActionKind::Political)
        })
    });
    let labeled = |card: u16| LIBRARY[card as usize].labels.contains(&label);
    action_card
        && match p.target {
            Target::Minion(m) => {
                let v = &st.minions[m.index()];
                v.owner == seat
                    && matches!(v.kind, crate::state::MinionKind::Ally { card, .. }
                        if labeled(card))
            }
            Target::Card(c) => st.card_controller(c) == seat && labeled(st.cards[c.index()].card),
            _ => false,
        }
}

/// True if action card `p` targets `seat`, their minion/card, or bleeds them.
pub fn played_action_card_targets(st: &GameState, seat: SeatId, p: &PlayCtx) -> bool {
    let kind = lookup(p.card).and_then(|d| {
        d.modes[p.mode as usize]
            .effects
            .iter()
            .find_map(|e| match *e {
                Effect::DeclareAction(k) => Some(k),
                _ => None,
            })
    });
    match (kind, p.target) {
        (None | Some(crate::decision::ActionKind::Political), _) => false,
        (_, Target::Seat(s)) => s == seat,
        (_, Target::Minion(m)) => st.minions[m.index()].owner == seat,
        (_, Target::Card(c)) => st.card_controller(c) == seat,
        (Some(crate::decision::ActionKind::Bleed), _) => st.prey(p.seat) == seat,
        _ => false,
    }
}

/// Checks "plays as" sect/title grants and `recruits_as_if` on card plays and
/// resolution only, never abilities or in-play effects (LSJ 20101013;
/// ANK 20250410).
pub fn plays_as_sect_or_title(
    st: &GameState,
    m: MinionId,
    r: Requirement,
    card: Option<(u16, u8)>,
) -> bool {
    // Card played, for single-card-name grants.
    let ctx = crate::state::PrintedCtx {
        card,
        ..Default::default()
    };
    let has = |stat| st.printed_mod(m, stat, ctx) > 0;
    // Recruit-as-if grants satisfy sect and title requirements.
    if matches!(
        r,
        Requirement::ActorSectIn(_) | Requirement::ActorTitleIn(_)
    ) && card.is_some_and(|(c, _)| st.recruits_as_if(m, c))
    {
        return true;
    }
    match r {
        Requirement::ActorSectIn(sects) => {
            sects.contains(&Sect::Camarilla) && has(Stat::PlaysAsCamarilla)
                || has(Stat::PlaysAsAnySectAndClan)
        }
        Requirement::ActorTitleIn(classes) => {
            classes.contains(&TitleClass::Prince)
                && (has(Stat::PlaysAsPrince) || st.prince_by_burn(m).is_some())
                || classes.contains(&TitleClass::Justicar) && has(Stat::PlaysAsJusticar)
                || card
                    .and_then(|(c, _)| title_grant(st, m, c))
                    .is_some_and(|g| g.classes.iter().any(|k| classes.contains(k)))
        }
        _ => false,
    }
}

/// Card resolves into a unique vampire (`spec §1.13` bars duplicates).
pub fn makes_unique_vampire(card: u16) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes.iter().any(|m| {
            m.effects
                .iter()
                .any(|e| matches!(e, Effect::BecomesVampire { born, .. } if born.unique))
        })
    })
}

/// True if `m` plays `card` as Camarilla (a Camarilla title implies the sect;
/// advanced rules §5.8.3; LSJ 20050128, LSJ 20050128-2).
pub fn plays_as_camarilla(st: &GameState, m: MinionId, mode: &ModeDef, card: (u16, u8)) -> bool {
    mode.requires
        .iter()
        .any(|&r| plays_as_sect_or_title(st, m, r, Some(card)))
}

/// True if an off-sect title requirement is dormant while `m`
/// plays as Camarilla; `plays_as_sect_or_title`
/// checks prince grants first.
pub fn title_dormant_as_camarilla(
    st: &GameState,
    m: MinionId,
    mode: &ModeDef,
    r: Requirement,
) -> bool {
    matches!(r, Requirement::ActorTitleIn(_))
        && mode
            .requires
            .iter()
            .any(|q| matches!(q, Requirement::ActorSectIn(s) if s.contains(&Sect::Camarilla)))
        && st.sect_of(m) != Some(Sect::Camarilla)
        && st.printed_mod(
            m,
            Stat::PlaysAsCamarilla,
            crate::state::PrintedCtx::default(),
        ) > 0
}

/// True if `m` meets the mode's sect or title as if (ANK 20201028).
pub fn meets_as_if(st: &GameState, m: MinionId, mode: &ModeDef) -> bool {
    mode.requires.iter().any(|r| {
        matches!(
            r,
            Requirement::ActorSectIn(_) | Requirement::ActorTitleIn(_)
        )
    }) && st.meets_sect_and_title_requirements(m)
}

/// Referendum term filter on `m`; when `as_if`, the acting vampire counts as
/// the card's required sect and title (ANK 20201028).
#[allow(clippy::too_many_arguments)]
pub fn term_filter_holds(
    r: Requirement,
    st: &GameState,
    seat: SeatId,
    referendum: Option<&ReferendumCtx>,
    acting: Option<MinionId>,
    m: MinionId,
    action: Option<&ActionCtx>,
    as_if: bool,
) -> bool {
    as_if
        && acting == Some(m)
        && matches!(
            r,
            Requirement::ActorSectIn(_) | Requirement::ActorTitleIn(_)
        )
        || holds_for_minion(r, st, seat, referendum, acting, m, action)
}

/// A trophy (rulebook "Trophy"), any mode.
pub fn is_trophy(card: u16) -> bool {
    lookup(card).is_some_and(|d| d.modes.iter().any(|m| m.effects.contains(&Effect::Trophy)))
}

pub fn trophy_blood(card: u16) -> Option<u8> {
    lookup(card)?
        .modes
        .iter()
        .flat_map(|m| m.effects)
        .find_map(|e| match e {
            Effect::TrophyBlood(n) => Some(*n),
            _ => None,
        })
}

pub fn trophy_cap(card: u16) -> Option<u8> {
    lookup(card)?
        .modes
        .iter()
        .flat_map(|m| m.effects)
        .find_map(|e| match e {
            Effect::TrophyCap(n) => Some(*n),
            _ => None,
        })
}

/// Burns when empty; checked when another effect removes its last counter.
pub fn burns_without_counters(card: u16) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes
            .iter()
            .chain(d.abilities)
            .any(|m| m.effects.contains(&Effect::BurnSelfWithoutCounters))
            || d.riders
                .iter()
                .any(|r| r.effects.contains(&Effect::BurnSelfWithoutCounters))
    })
}

pub fn is_investment(card: u16) -> bool {
    LIBRARY[card as usize]
        .labels
        .contains(&crate::library::Label::Investment)
}

/// Windowless, typeless transformed mode: only its layers and riders apply.
pub fn became(card: u16, mode: u8) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes
            .get(mode as usize)
            .is_some_and(|m| m.windows.is_empty() && !m.effects.contains(&Effect::KeepsCardType))
    })
}

/// Equipment in play (excludes locations).
pub fn is_equipment_in_play(card: u16) -> bool {
    let c = &LIBRARY[card as usize];
    c.types.contains(&CardType::Equipment) && !c.labels.contains(&crate::library::Label::Location)
}

pub fn puts_vampire_in_play(effects: &[Effect]) -> bool {
    effects.iter().any(|e| {
        matches!(
            e,
            Effect::BecomesVampire { .. }
                | Effect::FledglingFromNamedMaster
                | Effect::HeldVampireBecomesGargoyle
        )
    })
}

/// A library card's definition, if implemented (without one, it is unplayable
/// but can be discarded). `None` for `u16::MAX`, the card a vampire's own
/// ability or strike plays as.
pub fn lookup(card: u16) -> Option<&'static CardDef> {
    // Indexed once: this is the engine's hottest path.
    static INDEX: std::sync::OnceLock<Vec<Option<&'static CardDef>>> = std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            LIBRARY
                .iter()
                .map(|c| defs::DEFS.iter().find(|d| d.name == c.name).copied())
                .collect()
        })
        .get(card as usize)
        .copied()
        .flatten()
}

/// The vampire `m`'s title grant for `card`, an action card (spec §1.4:
/// action, political action, ally, equipment, retainer, power).
pub fn title_grant(st: &GameState, m: MinionId, card: u16) -> Option<PlaysAsTitle> {
    vampire_of(&st.minions[m.index()])
        .and_then(|d| d.plays_as_title)
        .filter(|_| super::CardFilter::ActionCard.matches(card))
}

/// Printed non-clan, non-Discipline minion traits from mode 0 (also used for a
/// master's burn option; ANK 20240610; LSJ 20091204).
pub fn trait_requirements(card: u16) -> impl Iterator<Item = Requirement> {
    lookup(card)
        .and_then(|d| d.modes.first())
        .map_or(&[][..], |m| m.requires)
        .iter()
        .copied()
        .filter(|r| {
            matches!(
                r,
                Requirement::ActorSeraph
                    | Requirement::ActorInfernal
                    | Requirement::ActorUnmergedAdvanced
                    | Requirement::ControlsReadySeraph
                    | Requirement::ActorUntitled
                    | Requirement::ActorSectIn(_)
                    | Requirement::ActorHoldsAtLeast(..)
            )
        })
}

/// Target minion traits on mode 0 for burn-option matching (LSJ 20110611-2),
/// never uniqueness (LSJ 20100203-2).
pub fn trait_target_requirements(card: u16) -> impl Iterator<Item = Requirement> {
    lookup(card)
        .and_then(|d| d.modes.first())
        .and_then(|m| m.target)
        .filter(|t| t.kind == TargetKind::Minion)
        .map_or(&[][..], |t| t.filter)
        .iter()
        .copied()
        .filter(|r| {
            matches!(
                r,
                Requirement::TargetSect(_)
                    | Requirement::TargetClan(_)
                    | Requirement::TargetHoldsAtLeast(..)
            )
        })
}

pub fn removed_once_played(card: u16, mode: u8) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes
            .get(mode as usize)
            .is_some_and(|m| m.effects.contains(&Effect::RemovedOncePlayed))
    })
}

/// Where a minion's text comes from: `vampire_of` and `printing` both read it.
enum TextOf {
    GreatBeast,
    /// Created slave's ability.
    Slave,
    /// Represented minion that can enter combat.
    Rush,
    /// A crypt card's; merged, the definition of both cards' text
    /// (`vampires::MERGED`) found by the base card, else the card's own.
    Crypt {
        card: u16,
        merged: Option<u16>,
    },
}

fn text_of(m: &crate::state::Minion) -> Option<TextOf> {
    if let crate::state::MinionKind::GreatBeast { .. } = m.kind {
        return Some(TextOf::GreatBeast);
    }
    // A represented minion: only what its card says it can do.
    if let crate::state::MinionKind::Represented { of, .. } = m.kind {
        return of.rush.then_some(TextOf::Rush);
    }
    if m.slave_of.is_some() {
        return Some(TextOf::Slave);
    }
    Some(TextOf::Crypt {
        card: m.crypt_card()?,
        merged: m.merged,
    })
}

/// The merged definition of base card `base`, by its group: the advanced card
/// merges with any group's base (ANK 20220805-2).
pub(crate) fn merged_def(base: u16) -> Option<&'static VampireDef> {
    let b = &crate::crypt::CRYPT[base as usize];
    vampires::MERGED
        .iter()
        .find(|d| d.name == b.name && d.group.is_none_or(|g| g == b.group))
        .copied()
}

/// A retainer card's printed starting life in the version `mode` it was
/// employed in (`Effect::EmployRetainer`), 0 for none.
pub fn retainer_starting_life(card: u16, mode: u8) -> u8 {
    lookup(card)
        .and_then(|d| d.modes.get(mode as usize))
        .and_then(|m| {
            m.effects.iter().find_map(|e| match e {
                Effect::EmployRetainer { life } => Some(*life),
                _ => None,
            })
        })
        .unwrap_or(0)
}

/// A vampire's `VampireDef` (an ally's text is its `CardDef`).
pub fn vampire_of(m: &crate::state::Minion) -> Option<&'static VampireDef> {
    match text_of(m)? {
        TextOf::GreatBeast => Some(&vampires::GREAT_BEAST),
        TextOf::Rush => Some(&vampires::REPRESENTED_RUSH),
        TextOf::Slave => Some(&vampires::RECRUITED_SLAVE),
        TextOf::Crypt { card, merged } => merged.and_then(merged_def).or_else(|| vampire(card)),
    }
}

pub fn holds_stat(set: &StatSet, stat: Stat) -> bool {
    set[stat as usize / 64] >> (stat as usize % 64) & 1 == 1
}

fn union(a: &mut StatSet, b: &StatSet) {
    for (x, y) in a.iter_mut().zip(b) {
        *x |= y;
    }
}

/// What any text of crypt card `card`'s name prints: its own, the other cards
/// of the name (an advanced one), their merged definition.
pub fn name_stats(card: u16) -> StatSet {
    static TABLE: std::sync::OnceLock<Vec<StatSet>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let crypt = &crate::crypt::CRYPT;
        (0..crypt.len())
            .map(|c| {
                let name = crypt[c].name;
                let mut set = [0; 4];
                for (k, other) in crypt.iter().enumerate() {
                    if other.name == name {
                        union(&mut set, &stat_set(vampire(k as u16)));
                    }
                }
                for d in vampires::MERGED.iter().filter(|d| d.name == name) {
                    union(&mut set, &stat_set(Some(d)));
                }
                set
            })
            .collect()
    })[card as usize]
}

/// A stat some card's borne text prints (`Modifier::BearerPrints`),
/// found from the definitions once: `GameState::printed_mod` skips the
/// layers for every other stat.
pub fn borne_printable(stat: Stat) -> bool {
    static SET: std::sync::OnceLock<StatSet> = std::sync::OnceLock::new();
    let set = SET.get_or_init(|| {
        let mut set = [0; 4];
        for d in defs::DEFS.iter() {
            for e in d.modes.iter().flat_map(|m| m.effects) {
                if let Effect::Layer(Modifier::BearerPrints(text)) = e {
                    for p in *text {
                        set[p.stat as usize / 64] |= 1 << (p.stat as usize % 64);
                    }
                }
            }
        }
        set
    });
    holds_stat(set, stat)
}

/// `gate` (`GameState::printable`), if any, widened to what crypt card `card`'s
/// name prints: a minion of that card entering play.
pub fn widen(gate: &mut Option<StatSet>, card: u16) {
    if let Some(set) = gate.as_mut() {
        union(set, &name_stats(card));
    }
}

fn stat_set(d: Option<&VampireDef>) -> StatSet {
    let mut set = [0; 4];
    for p in d.map_or(&[][..], |d| d.printed) {
        set[p.stat as usize / 64] |= 1 << (p.stat as usize % 64);
    }
    set
}

/// `vampire_of(m)` if it prints a modifier to `stat`, found by a static index:
/// `GameState::printed_mod` asks it of every minion on every stat read, and
/// most stats are printed by one to three vampires.
pub fn printing(m: &crate::state::Minion, stat: Stat) -> Option<&'static VampireDef> {
    minion_stats(m)
        .is_some_and(|set| holds_stat(set, stat))
        .then(|| vampire_of(m))
        .flatten()
}

/// The stats `m`'s text prints modifiers to (`printing`'s index).
pub fn minion_stats(m: &crate::state::Minion) -> Option<&'static StatSet> {
    struct Index {
        beast: StatSet,
        slave: StatSet,
        card: Vec<StatSet>,
        merged: Vec<Option<StatSet>>,
    }
    static INDEX: std::sync::OnceLock<Index> = std::sync::OnceLock::new();
    let i = INDEX.get_or_init(|| {
        let crypt = 0..crate::crypt::CRYPT.len() as u16;
        Index {
            beast: stat_set(Some(&vampires::GREAT_BEAST)),
            slave: stat_set(Some(&vampires::RECRUITED_SLAVE)),
            card: crypt.clone().map(|c| stat_set(vampire(c))).collect(),
            merged: crypt
                .map(|b| merged_def(b).map(|d| stat_set(Some(d))))
                .collect(),
        }
    });
    Some(match text_of(m)? {
        TextOf::GreatBeast => &i.beast,
        TextOf::Slave => &i.slave,
        TextOf::Rush => return None,
        TextOf::Crypt { card, merged } => merged
            .and_then(|b| i.merged[b as usize].as_ref())
            .unwrap_or(&i.card[card as usize]),
    })
}

/// True if crypt card prints `stat` unconditionally (read out of play).
pub fn prints(card: u16, stat: Stat) -> bool {
    vampire(card).is_some_and(|d| d.printed.iter().any(|p| p.stat == stat && p.n > 0))
}

/// A crypt card's `VampireDef`, if its text is
/// implemented (without one, it plays with no text).
pub fn vampire(card: u16) -> Option<&'static VampireDef> {
    // Read on every stat computation: indexed once by crypt card.
    static TABLE: std::sync::OnceLock<Vec<Option<&'static VampireDef>>> =
        std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        crate::crypt::CRYPT
            .iter()
            .map(|c| {
                vampires::VAMPIRES
                    .iter()
                    .find(|d| {
                        d.name == c.name && d.adv == c.adv && d.group.is_none_or(|g| g == c.group)
                    })
                    .copied()
            })
            .collect()
    })[card as usize]
}

/// X for terms the game state determines, no decision (`CopiesControlled`: the
/// seat's copies in play; `XCount::CopiesInOwnAsh`: in its ash heap).
pub fn terms_x(st: &GameState, seat: SeatId, card: u16, mode: &ModeDef) -> Option<u8> {
    if let Some(XCount::CopiesInOwnAsh) = lookup(card).and_then(|d| d.x_counts) {
        let name = LIBRARY[card as usize].name;
        let ash = &st.seats[seat.index()].ash;
        return Some(
            ash.iter()
                .filter(|&&c| LIBRARY[c as usize].name == name)
                .count()
                .min(255) as u8,
        );
    }
    match mode.terms {
        Some(Terms::CopiesControlled) => Some(
            st.cards
                .iter()
                .filter(|c| {
                    c.present()
                        && c.owner == seat
                        && LIBRARY[c.card as usize].name == LIBRARY[card as usize].name
                })
                .count() as u8,
        ),
        Some(Terms::OwnReadyUnlockedOfClan(clan)) => Some(
            st.minions_of(seat)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.is_vampire() && v.ready() && !v.locked && v.clan() == Some(clan)
                })
                .count() as u8,
        ),
        _ => None,
    }
}

/// `payer`'s pool cost of `card` on `target`, through the cost layers
/// (spec §1.7.2; §1.15: copies add).
pub fn pool_cost(st: &GameState, payer: SeatId, card: u16, target: Target) -> i32 {
    let def = &LIBRARY[card as usize];
    let mut cost = match def.pool_cost {
        Cost::None => 0,
        Cost::Fixed(n) => n as i32,
        Cost::X => 0,
    };
    for l in st.layers.iter().filter(|l| st.layer_active(l)) {
        let Modifier::CostMod {
            name,
            on_host_only,
            owner_only,
            pool,
        } = l.modifier
        else {
            continue;
        };
        if name != def.name {
            continue;
        }
        let source = &st.cards[l.source.index()];
        if on_host_only && Target::from(source.host) != target {
            continue;
        }
        if owner_only && source.owner != payer {
            continue;
        }
        cost += pool as i32;
    }
    cost += st
        .minions
        .iter()
        .filter(|v| {
            v.ready() && vampire_of(v).is_some_and(|d| d.pool_surcharge.contains(&def.name))
        })
        .count() as i32;
    // Label-scoped pool surcharges (any Methuselah's).
    for l in st.in_play_layers() {
        if let Modifier::LabelPoolSurcharge {
            label,
            pool,
            while_host_ready,
        } = l.modifier
        {
            let ready = || {
                st.cards[l.source.index()]
                    .bearer()
                    .is_some_and(|h| st.minions[h.index()].ready())
            };
            if def.labels.contains(&label) && (!while_host_ready || ready()) {
                cost += pool as i32;
            }
        }
    }
    // Controller's master card surcharges (LSJ 20081124-1).
    if def.types.contains(&CardType::Master) {
        for l in st.in_play_layers() {
            if let Modifier::ControllerMasterSurcharge(n) = l.modifier {
                if st.card_controller(l.source) == payer {
                    cost += n as i32;
                }
            }
        }
    }
    // Master location discount (`equip_discount` handles locquipment).
    if def.types.contains(&CardType::Master)
        && def.labels.contains(&crate::library::Label::Location)
    {
        cost -= st.location_discount(payer) as i32;
    }
    if let Target::Minion(m) = target {
        if def.types.contains(&CardType::Master) {
            cost += st.master_surcharge_on(m, payer);
        }
    }
    // Master card cost reduction from controller's vampires.
    if def.types.contains(&CardType::Master) {
        let ctx = crate::state::PrintedCtx {
            card: Some((card, 0)),
            ..Default::default()
        };
        cost -= st
            .minions_of(payer)
            .map(|m| st.printed_mod(m, Stat::SeatCostOff, ctx).max(0))
            .sum::<i32>();
    }
    cost.max(0)
}

/// The convictions "[n CONVICTION]" printed as the card's cost: burned from the
/// imbued playing it (RTR 20111202); X as chosen.
pub fn conviction_cost(card: u16, mode: u8, x: u8) -> u8 {
    match LIBRARY[card as usize].conviction_cost {
        // Mode-specific conviction cost.
        Cost::None => lookup(card)
            .and_then(|d| d.modes.get(mode as usize))
            .and_then(|m| {
                m.effects.iter().find_map(|e| match e {
                    Effect::ConvictionCost(n) => Some(*n),
                    _ => None,
                })
            })
            .unwrap_or(0),
        Cost::Fixed(n) => n,
        Cost::X => x,
    }
}

/// Blood cost of `card`, paid at resolution through action-scoped layers.
pub fn blood_cost(st: &GameState, card: u16, x: u8) -> u8 {
    let def = &LIBRARY[card as usize];
    let mut cost = match def.blood_cost {
        Cost::None => 0,
        Cost::Fixed(n) => n as i32,
        Cost::X => x as i32,
    };
    if def.types.contains(&CardType::Reaction) {
        for l in &st.layers {
            if let Modifier::ReactionBloodCost(n) = l.modifier {
                cost += n as i32;
            }
        }
    }
    cost.max(0) as u8
}

/// True if `m` could have performed action `a` with its played cards.
pub fn mask_capable(st: &GameState, a: &ActionCtx, m: MinionId) -> bool {
    use crate::decision::ActionKind as K;
    let v = &st.minions[m.index()];
    // Rejects acting minion, canceled combat, host/card effects, or inherent
    // stealth (RTR 19980623; RTR 20041202; LSJ 20090322; spec §3.5.2).
    if m == a.acting
        || a.block_combat_canceled
        || !v.is_vampire()
        || !v.ready()
        || v.locked
        || a.source.is_some()
        || a.host_card_applied
        || st.printed_mod(a.acting, Stat::Stealth, a.printed_ctx(st, None)) > 0
    {
        return false;
    }
    // Out of turn, only a vampire that may act
    // out of turn takes over (LSJ 19981007).
    if a.seat != st.active && !st.acts_out_of_turn(m) {
        return false;
    }
    // A library card's clan and one of its Disciplines (the level played
    // unknown for a modifier: any).
    let may_play = |card: u16, tags: &[&str]| {
        let c = &LIBRARY[card as usize];
        (c.clans.is_empty() || st.meets_clan(m, c.clans, true))
            && (tags.is_empty() || tags.iter().any(|t| st.has_discipline(m, t)))
    };
    let kind_ok = match a.kind {
        K::Bleed => {
            v.may_bleed()
                && !st.no_directed_actions(m)
                && !a.bleed_target.is_some_and(|t| st.bleed_barred(m, t))
        }
        K::Hunt => !st.cannot_hunt(m),
        K::Diablerie => !st.cannot_diablerize(m),
        K::Rescue | K::EquipFrom => true,
        K::BecomeAnarch => st.may_become_anarch(m),
        K::Political => !v.political_this_turn && !st.cannot_act_politically(m),
        K::Card | K::Equip | K::Employ | K::Recruit => true,
        K::Power => v.is_imbued(),
        K::BurnImbued => true,
        K::LeaveTorpor
        | K::BurnCard
        | K::StealCard
        | K::EquipFound
        | K::Ability
        | K::RedListHunt => false,
    };
    let card_ok = a.card.is_none_or(|p| {
        let tags = LIBRARY[p.card as usize].modes[library_mode(p.card, p.mode as usize)].tags;
        let reqs_ok = lookup(p.card).is_some_and(|d| {
            d.modes[p.mode as usize].requires.iter().all(|&r| match r {
                Requirement::ActorTitleIn(cs) => cs.iter().any(|c| c.matches(st.title_of(m))),
                Requirement::ActorSectIn(ss) => st.sect_of(m).is_some_and(|s| ss.contains(&s)),
                Requirement::ActorVampire | Requirement::ActorImbued => true,
                _ => true,
            })
        });
        may_play(p.card, tags) && reqs_ok
    });
    let played_ok = a
        .played
        .iter()
        .filter(|(p, _)| *p == a.acting)
        .all(|&(_, name)| {
            let card = crate::state::find_library(name);
            may_play(card, LIBRARY[card as usize].disciplines)
        });
    kind_ok && card_ok && played_ok
}

pub fn mode_redirects_bleed(card: u16, mode: u8) -> bool {
    lookup(card).is_some_and(|d| {
        d.modes.get(mode as usize).is_some_and(|m| {
            m.effects
                .iter()
                .any(|e| matches!(e, Effect::RedirectBleed | Effect::RedirectBleedToActingPrey))
        })
    })
}

/// True if `card`'s definition puts, moves, or reads counters on it.
pub fn uses_counters(card: u16) -> bool {
    let counting = |e: &Effect| {
        matches!(
            e,
            Effect::EnterWithCounters(_)
                | Effect::EnterWithCountersPerX { .. }
                | Effect::EnterWithCountersPerMethuselah
                | Effect::EnterWithCountersPerOwn { .. }
                | Effect::EnterWithCountersPerOwnAnarch
                | Effect::CountersFromTargetCapacity
                | Effect::CountersFromActorCapacity { .. }
                | Effect::CountersWhenAwarded(_)
                | Effect::EntryCountersXPlus(_)
                | Effect::AddCounter(_)
                | Effect::AddCounterBelow(_)
                | Effect::AddCounterIfHeldVampire(_)
                | Effect::AddCounterForEnteringClan(_)
                | Effect::AddCountersPerX(_)
                | Effect::MayAddCounter
                | Effect::PoolToCounter(_)
                | Effect::PreyPoolToCounter(_)
                | Effect::PoolToCounterPlusBank { .. }
                | Effect::RemoveCounter(_)
                | Effect::RemoveCountersX
                | Effect::RemoveAllSourceCounters
                | Effect::CounterToPool
                | Effect::CountersToPool
                | Effect::CounterToTarget(_)
                | Effect::CounterToTargetBlood
                | Effect::CountersToTargetBloodFed { .. }
                | Effect::CountersFromOwnBleed(_)
                | Effect::CountersPerDamage
                | Effect::CountersToHostBlood(_)
                | Effect::CountersToChosenAsBlood
                | Effect::CountersToVanquisher { .. }
                | Effect::CountersToUncontrolledTarget
                | Effect::CountersXToUncontrolledTarget
                | Effect::CountersXToActorBlood
                | Effect::HunterBloodToCounters { .. }
                | Effect::PayActionWithCountersX
                | Effect::BloodToCard(_)
                | Effect::Layer(Modifier::CounterPerOwnTransfer)
                | Effect::BurnSelfWithoutCounters
                | Effect::RemoveSelfWithoutCounters
                | Effect::ActorBloodToSourceCard(_)
                | Effect::ActorBloodToSourceCardUpTo { .. }
                | Effect::RememberTargetSeatsVotes
                | Effect::MayMakeAnarchForCounter
                | Effect::CounterAtRoundEndIfHit
                | Effect::BleedOutcomeCounters
        )
    };
    lookup(card).is_some_and(|d| {
        d.modes
            .iter()
            .chain(d.abilities)
            .any(|m| m.effects.iter().any(counting))
            || d.riders.iter().any(|r| r.effects.iter().any(counting))
    })
}

/// Keys meeting `r` in printed order; empty for non-key traits (mortal, ready,
/// capacity, infernal: LSJ 20081120-1; advanced: owner, 2026-11-12).
pub fn once_keys(r: Requirement) -> Vec<MetKey> {
    match r {
        Requirement::ActorSectIn(ss) => ss.iter().map(|&s| MetKey::Sect(s)).collect(),
        Requirement::ActorTitleIn(cs) => cs
            .iter()
            .flat_map(|&c| match c {
                TitleClass::Any => SPECIFIC_TITLES
                    .iter()
                    .map(|&t| MetKey::Title(t))
                    .chain([MetKey::Votes])
                    .collect(),
                c => vec![MetKey::Title(c)],
            })
            .collect(),
        Requirement::ActorBlackHand | Requirement::ControlsReadyBlackHand => {
            vec![MetKey::BlackHand]
        }
        Requirement::ActorSeraph | Requirement::ControlsReadySeraph => vec![MetKey::Seraph],
        Requirement::ControlsReadyClan(c, 1) => vec![MetKey::Clan(c)],
        Requirement::ActorSlave => vec![MetKey::Slave],
        Requirement::ActorUntitled => vec![MetKey::Untitled],
        Requirement::ActorNotRedList => vec![MetKey::NotRedList],
        Requirement::ActorNotSterile => vec![MetKey::NotSterile],
        Requirement::SameCircleAsActing
        | Requirement::SameCircleAsOwnCombatant { .. }
        | Requirement::ControlsOtherReadyUnlockedSameCircle => vec![MetKey::Circle],
        _ => Vec::new(),
    }
}

/// Keys for an `AnyOf` requirement none of whose alternatives `natural` meets,
/// in printed order, for alternatives one requirement short.
pub fn any_of_once_keys(r: Requirement, natural: impl Fn(Requirement) -> bool) -> Vec<MetKey> {
    let Requirement::AnyOf(alternatives) = r else {
        return Vec::new();
    };
    if alternatives
        .iter()
        .any(|reqs| reqs.iter().all(|&q| natural(q)))
    {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for reqs in alternatives {
        let mut short = reqs.iter().filter(|&&q| !natural(q));
        if let (Some(&q), None) = (short.next(), short.next()) {
            for k in once_keys(q) {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
    }
    keys
}

/// `m` could meet `r` of the card played in `mode` once, an alternative
/// unspent; a sect requirement met by a title the same card's title requirement
/// spends (LSJ 20050128).
pub fn meets_once(st: &GameState, m: MinionId, mode: &ModeDef, r: Requirement) -> bool {
    if !st.meets_once_at_all(m) {
        return false;
    }
    if st.once_key(m, &once_keys(r)).is_some() {
        return true;
    }
    match r {
        Requirement::ActorSectIn(ss) => mode.requires.iter().any(|q| match *q {
            Requirement::ActorTitleIn(_) => {
                let keys: Vec<MetKey> = once_keys(*q)
                    .into_iter()
                    .filter(|k| matches!(k, MetKey::Title(c) if c.sect().is_some_and(|s| ss.contains(&s))))
                    .collect();
                st.once_key(m, &keys).is_some()
            }
            _ => false,
        }),
        _ => false,
    }
}

/// `m` spent a key on `card` meeting `r`, its title's sect included: it is so
/// for that card's effects (RTR 20070707, LSJ 20101013).
pub fn met_once_for_card(st: &GameState, m: MinionId, card: u16, r: Requirement) -> bool {
    let spent = |k: MetKey| st.minions[m.index()].met_once.0.contains(&(k, card));
    once_keys(r).into_iter().any(spent)
        || matches!(r, Requirement::ActorSectIn(ss)
        if SPECIFIC_TITLES.iter().any(|&c| {
            spent(MetKey::Title(c)) && c.sect().is_some_and(|s| ss.contains(&s))
        }))
}
