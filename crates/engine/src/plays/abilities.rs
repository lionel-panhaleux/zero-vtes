//! In-play and vampire ability enumeration, legality gate, terms, and
//! resolution.

use super::*;

/// Structured rejection reason shared by `ability_gate_check` and
/// `explain::explain_in_play_*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AbilityReject {
    NotYourSeat,
    WrongWindow,
    AlreadyUsedPhase,
    AlreadyUsedLimit(Option<Limit>),
    InsufficientBlood,
    InsufficientPool,
    AllyCannotPayBlood,
    Barred,
    StolenThisRound,
    EquipmentUnusable,
    WeaponUnusable,
    AlreadyPoliticalThisTurn,
    AlreadyPlayedTurn,
    UniqueInPlay,
    Referendum(cards::ReferendumInfeasible),
    Terms(Terms),
    NoMatchingAshCard,
    Requirement(Requirement),
    ConditionNotMet,
}

impl Engine {
    pub(super) fn unlock_paid(&self, id: CardId) -> bool {
        let src = AbilitySource::Card(id);
        src.abilities(&self.state).iter().enumerate().any(|(k, a)| {
            a.effects
                .iter()
                .any(|e| matches!(e, Effect::UnlockHost | Effect::HostBurnBloodToUnlock))
                && self
                    .state
                    .phase_uses
                    .contains(&phase_key(src, k as u8, a.limit))
        })
    }

    /// Unlocks `h` when only paid hold copies remain (RTR 19951017).
    pub(crate) fn unlock_if_left_paid(&mut self, h: MinionId) {
        let st = &self.state;
        let copies: Vec<CardId> = st
            .in_play_layers()
            .filter(|l| {
                l.modifier == cards::Modifier::HostDoesNotUnlock
                    && st.cards[l.source.index()].bearer() == Some(h)
            })
            .map(|l| l.source)
            .collect();
        let paid = !copies.is_empty()
            && copies.iter().all(|&c| self.unlock_paid(c))
            && self.unlock_released(h, None);
        if paid && self.state.minions[h.index()].locked {
            self.effect_unlock(h);
        }
    }

    /// Whether all other unlock-blocking cards on `h` are paid; copies
    /// never merge (advanced rules §1.15; ANK 20170303).
    fn unlock_released(&self, h: MinionId, by: Option<AbilitySource>) -> bool {
        let st = &self.state;
        st.in_play_layers()
            .filter(|l| Some(AbilitySource::Card(l.source)) != by)
            .all(|l| {
                let src = AbilitySource::Card(l.source);
                match l.modifier {
                    cards::Modifier::HostDoesNotUnlock
                        if st.cards[l.source.index()].bearer() == Some(h) =>
                    {
                        src.abilities(st).iter().enumerate().any(|(k, a)| {
                            a.effects.iter().any(|e| {
                                matches!(e, Effect::UnlockHost | Effect::HostBurnBloodToUnlock)
                            }) && st.phase_uses.contains(&phase_key(src, k as u8, a.limit))
                        })
                    }
                    // Paying any copy releases the clan hold for 1 blood total
                    // (rules-qa 131.1).
                    cards::Modifier::ClanDoesNotUnlock(clan)
                        if st.minions[h.index()].is_vampire()
                            && st.minions[h.index()].clan() == Some(clan) =>
                    {
                        by.is_some_and(|b| {
                            matches!(
                                b,
                                AbilitySource::Card(c)
                                    if st.cards[c.index()].card == st.cards[l.source.index()].card
                            )
                        }) || st.in_play_layers().any(|o| {
                            o.modifier == cards::Modifier::ClanDoesNotUnlock(clan)
                                && st
                                    .phase_uses_on
                                    .0
                                    .contains(&(AbilitySource::Card(o.source), h))
                        })
                    }
                    _ => true,
                }
            })
    }

    /// Extra unlock/wake pool toll across unique minions `effects` reach.
    pub(crate) fn unlock_toll(
        &self,
        effects: &[Effect],
        actor: Option<MinionId>,
        target: Target,
        host: Option<MinionId>,
        picks: &[Option<MinionId>],
    ) -> i32 {
        self.unlock_toll_at(
            effects,
            actor,
            target,
            host,
            picks,
            self.action.as_ref().map(crate::actions::ActionView::live),
        )
    }

    fn unlock_toll_at(
        &self,
        effects: &[Effect],
        actor: Option<MinionId>,
        target: Target,
        host: Option<MinionId>,
        picks: &[Option<MinionId>],
        action: Option<crate::actions::ActionView<'_>>,
    ) -> i32 {
        use cards::families::Unlocks as U;
        let mut reached: Vec<MinionId> = Vec::new();
        for e in effects {
            let ms: Vec<MinionId> = match e.unlocks() {
                None => continue,
                Some(U::Actor) => actor.into_iter().collect(),
                Some(U::Target) => match target {
                    Target::Minion(m) => vec![m],
                    _ => Vec::new(),
                },
                Some(U::Host) => host.into_iter().collect(),
                Some(U::Acting) => action.map(|a| a.acting).into_iter().collect(),
                Some(U::Blocker) => action.and_then(|a| a.blocker()).into_iter().collect(),
                Some(U::Picks) => picks.iter().flatten().copied().collect(),
                Some(U::ActorAndPicks) => actor
                    .into_iter()
                    .chain(picks.iter().flatten().copied())
                    .collect(),
            };
            reached.extend(ms);
        }
        reached.sort_unstable_by_key(|m| m.0);
        reached.dedup();
        reached.iter().map(|&m| self.state.unlock_toll_on(m)).sum()
    }

    pub(crate) fn lock_held(
        &mut self,
        m: MinionId,
        h: cards::Holding,
        n: u8,
        first: Option<CardId>,
    ) {
        let mut held: Vec<CardId> = (0..self.state.cards.len() as u32)
            .map(CardId)
            .filter(|&c| {
                let x = &self.state.cards[c.index()];
                x.in_play
                    && x.host == Some(m)
                    && !x.locked
                    && crate::state::holding_matches(x.card, h)
            })
            .collect();
        held.sort_by_key(|&c| Some(c) != first);
        for c in held.into_iter().take(n as usize) {
            self.lock_card(c);
        }
    }

    pub(crate) fn ability_options(&self, seat: SeatId, window: Window) -> Vec<Choice> {
        let st = &self.state;
        let mut out = Vec::new();
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            // Contested, `became`, and suppressed cards have no active text.
            if !c.present() || cards::became(c.card, c.mode) || st.text_suppressed(id) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            let source = AbilitySource::Card(id);
            for (ai, ability) in def.abilities.iter().enumerate() {
                if !ability.windows.contains(&window) {
                    continue;
                }
                let gate = |user| self.ability_gate(seat, window, source, ai as u8, user);
                match ability.actor {
                    Actor::Controller | Actor::ControllersPrey => {
                        if gate(None).is_none() {
                            continue;
                        }
                        let action_view =
                            self.action.as_ref().map(crate::actions::ActionView::live);
                        for target in self.ability_valid_targets(
                            seat,
                            source,
                            ability,
                            c.host,
                            None,
                            action_view,
                        ) {
                            out.push(use_card(id, ai, None, target));
                        }
                    }
                    Actor::ActingMinion => {
                        let Some(a) = self.action.as_ref() else {
                            continue;
                        };
                        let m = a.acting;
                        if !st.minions[m.index()].present() || gate(None).is_none() {
                            continue;
                        }
                        out.push(use_card(id, ai, Some(m), Target::None));
                    }
                    Actor::OpposingCombatant => {
                        let (Some(host), Some(cb)) = (c.bearer(), self.combat.as_ref()) else {
                            continue;
                        };
                        let Some(i) = cb.side_of_minion(host) else {
                            continue;
                        };
                        let opp = cb.sides[1 - i].minion;
                        if gate(Some(opp)).is_none() {
                            continue;
                        }
                        out.push(use_card(id, ai, Some(opp), Target::Card(id)));
                    }
                    Actor::Combatant => {
                        let Some(m) = self
                            .combat
                            .as_ref()
                            .and_then(|cb| cb.side_of(seat).map(|i| cb.sides[i].minion))
                            .filter(|m| st.minions[m.index()].present())
                        else {
                            continue;
                        };
                        if gate(Some(m)).is_some() {
                            out.push(use_card(id, ai, Some(m), Target::None));
                        }
                    }
                    Actor::AnyReadyVampire => {
                        let users: Vec<MinionId> = st
                            .minions_of(seat)
                            .filter(|&m| {
                                st.minions[m.index()].ready()
                                    && st.minions[m.index()].is_vampire()
                                    && gate(Some(m)).is_some()
                            })
                            .collect();
                        for m in users {
                            for target in self.ability_targets(seat, source, ability, None) {
                                out.push(use_card(id, ai, Some(m), target));
                            }
                        }
                    }
                    Actor::UnlockedOutOfCombat => {
                        let users: Vec<MinionId> = st
                            .minions_of(seat)
                            .filter(|&m| {
                                let v = &st.minions[m.index()];
                                v.is_vampire()
                                    && !v.locked
                                    && self
                                        .combat
                                        .as_ref()
                                        .is_none_or(|cb| cb.side_of_minion(m).is_none())
                                    && gate(Some(m)).is_some()
                            })
                            .collect();
                        for m in users {
                            out.push(use_card(id, ai, Some(m), Target::None));
                        }
                    }
                    // Chosen vampire in play (torpor too, not uncontrolled:
                    // PIB 20150522).
                    Actor::ChosenController => {
                        let Some(&m) = c.chosen.first() else {
                            continue;
                        };
                        if !st.minions[m.index()].present() || gate(None).is_none() {
                            continue;
                        }
                        out.push(use_card(id, ai, None, Target::None));
                    }
                    Actor::Methuselah => {
                        if gate(None).is_some() {
                            for target in self.ability_targets(seat, source, ability, None) {
                                out.push(use_card(id, ai, None, target));
                            }
                        }
                    }
                    // Host's controller uses it, even on a rival's vampire.
                    Actor::Host
                    | Actor::ForOwnCombatant
                    | Actor::HostOutOfCombat
                    | Actor::HostAnyCombat => {
                        let for_own = ability.actor == Actor::ForOwnCombatant;
                        let unhosted = self
                            .combat
                            .as_ref()
                            .filter(|_| {
                                for_own && c.bearer().is_none() && st.card_controller(id) == seat
                            })
                            .and_then(|cb| cb.side_of(seat).map(|i| cb.sides[i].minion));
                        let Some(host) = c
                            .bearer()
                            .filter(|h| st.minions[h.index()].owner == seat)
                            .or(unhosted)
                        else {
                            continue;
                        };
                        if !st.minions[host.index()].present() {
                            continue;
                        }
                        // In combat, host must be seat's combatant
                        // (rules-qa 6.6), or out of combat for HostOutOfCombat
                        // (spec §2.1.1).
                        let placed = match self.combat.as_ref() {
                            Some(cb) if for_own => cb.side_of(seat).is_some(),
                            Some(cb) if ability.actor == Actor::HostOutOfCombat => {
                                cb.side_of_minion(host).is_none()
                            }
                            Some(_) if ability.actor == Actor::HostAnyCombat => true,
                            Some(cb) => {
                                cb.side_of(seat).is_some()
                                    && cb.side_of(seat) == cb.side_of_minion(host)
                            }
                            None => !for_own,
                        };
                        if !placed || gate(None).is_none() {
                            continue;
                        }
                        let declares = declared_kind(ability);
                        let action_view =
                            self.action.as_ref().map(crate::actions::ActionView::live);
                        for target in self.ability_valid_targets(
                            seat,
                            source,
                            ability,
                            Some(host),
                            None,
                            action_view,
                        ) {
                            out.push(use_card(id, ai, declares.map(|_| host), target));
                        }
                    }
                    Actor::ActingCandidate => {
                        self.candidate_uses(seat, window, source, ai, c.host, &mut out)
                    }
                    // Referendum grants allow locked ready minions too.
                    Actor::AnyMethuselahsMinion if self.referendum.is_some() => {
                        let users: Vec<MinionId> = st
                            .minions_of(seat)
                            .filter(|&m| st.minions[m.index()].ready() && gate(Some(m)).is_some())
                            .collect();
                        for m in users {
                            for target in self.ability_targets(seat, source, ability, None) {
                                out.push(use_card(id, ai, Some(m), target));
                            }
                        }
                    }
                    Actor::AnyMethuselahsMinion => {
                        self.candidate_uses(seat, window, source, ai, c.host, &mut out)
                    }
                    other => unreachable!("not an ability actor: {other:?}"),
                }
            }
        }
        self.vampire_ability_options(seat, window, &mut out);
        out
    }

    pub(super) fn ability_gate(
        &self,
        seat: SeatId,
        window: Window,
        source: AbilitySource,
        ai: u8,
        user: Option<MinionId>,
    ) -> Option<AbilityUser> {
        self.ability_gate_at(
            seat,
            window,
            source,
            ai,
            user,
            self.action.as_ref().map(crate::actions::ActionView::live),
        )
    }

    pub(crate) fn ability_gate_at(
        &self,
        seat: SeatId,
        window: Window,
        source: AbilitySource,
        ai: u8,
        user: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> Option<AbilityUser> {
        let u = self.ability_gate_raw(seat, window, source, ai, user, action)?;
        let st = &self.state;
        let ability = self.ability_mode(source, ai);
        // Dedup identical PerPhaseEach modes by offering earliest unused legal.
        if ability.limit == Some(Limit::PerPhaseEach)
            && source.abilities(st)[..ai as usize]
                .iter()
                .enumerate()
                .any(|(bi, b)| {
                    b.limit == Some(Limit::PerPhaseEach)
                        && b.effects == ability.effects
                        && b.windows == ability.windows
                        && b.actor == ability.actor
                        && b.target == ability.target
                        && b.terms == ability.terms
                        && self
                            .ability_gate_raw(seat, window, source, bi as u8, user, action)
                            .is_some()
                })
        {
            return None;
        }
        Some(u)
    }

    fn ability_gate_raw(
        &self,
        seat: SeatId,
        window: Window,
        source: AbilitySource,
        ai: u8,
        user: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> Option<AbilityUser> {
        self.ability_gate_check(seat, window, source, ai, user, action)
            .ok()
    }

    pub(crate) fn ability_gate_check(
        &self,
        seat: SeatId,
        window: Window,
        source: AbilitySource,
        ai: u8,
        user: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> Result<AbilityUser, AbilityReject> {
        let st = &self.state;
        let ability = self.ability_mode(source, ai);
        let u = self.ability_user(source, ai, seat, user);
        let card = match source {
            AbilitySource::Card(id) => Some(id),
            AbilitySource::Vampire(_) => None,
        };
        if u.seat != seat {
            return Err(AbilityReject::NotYourSeat);
        }
        if u.host.is_some_and(|h| st.minions[h.index()].hostage > 0)
            && ability.effects.contains(&Effect::HostLeavesTorpor)
        {
            return Err(AbilityReject::Barred);
        }
        // "Steal this card": never from oneself (spec §6.3).
        if card.is_some_and(|c| st.card_controller(c) == seat)
            && ability
                .effects
                .contains(&Effect::DeclareAction(ActionKind::StealCard))
        {
            return Err(AbilityReject::NotYourSeat);
        }
        // Equipment stolen this round is unusable until the next
        // (rulebook "Steal Equipment"; LSJ 19980206).
        if card.is_some_and(|c| {
            self.combat
                .as_ref()
                .is_some_and(|cb| cb.stolen_this_round.contains(&c))
        }) {
            return Err(AbilityReject::StolenThisRound);
        }
        if ability.requires.contains(&Requirement::OthersMinionPhase)
            && !self.in_others_minion_phase(seat)
            || ability.requires.contains(&Requirement::OwnMinionPhase)
                && !self.in_own_minion_phase(seat)
            || ability.requires.contains(&Requirement::InMasterPhase)
                && self.phase() != crate::game::Phase::Master
        {
            return Err(AbilityReject::WrongWindow);
        }
        // Phase abilities are once per phase per copy (rules-qa 6.6),
        // except those spending master phase actions.
        let per_mpa = ability.effects.contains(&Effect::SpendMasterPhaseAction);
        let per_phase =
            ability.limit == Some(Limit::PerPhaseEach) || (window.is_phase() && !per_mpa);
        if per_phase
            && ability.limit != Some(Limit::PerPhaseEachTarget)
            && st
                .phase_uses
                .contains(&phase_key(source, ai, ability.limit))
        {
            return Err(AbilityReject::AlreadyUsedPhase);
        }
        // Per-copy limits count attempted uses (LSJ 20091224); gun
        // prevention allowance stays usable while points remain
        // (ANK 20200318).
        let allowance = ability.limit == Some(Limit::PerCombat)
            && ability
                .effects
                .iter()
                .any(|e| matches!(e, Effect::PreventGunStrikeAllowance(_)))
            && self.combat.as_ref().is_some_and(|cb| {
                cb.gun_prevention_left
                    .iter()
                    .any(|&(c, n)| Some(c) == card && n > 0)
            });
        if self.limit_spent(ability.limit, source, ai, u.actor, u.seat) && !allowance {
            return Err(AbilityReject::AlreadyUsedLimit(ability.limit));
        }
        if let Some(m) = u
            .actor
            .or(u.host)
            .filter(|_| cards::gives_press(ability.effects))
        {
            let tax = st.press_tax(m);
            if tax > 0 && st.minions[m.index()].blood < tax {
                return Err(AbilityReject::InsufficientBlood);
            }
        }
        // Fortitude prevention in play is barred under anti-Fortitude
        // strikes (LSJ 19990216).
        if let (AbilitySource::Card(id), Some(cb), Some(m)) =
            (source, self.combat.as_ref(), u.actor.or(u.host))
        {
            let c = &st.cards[id.index()];
            if ability.effects.iter().any(|e| e.prevents())
                && (c.card as usize) < LIBRARY.len()
                && played_disciplines(c.card, c.mode)
                    .iter()
                    .any(|d| d.eq_ignore_ascii_case("for"))
                && cb
                    .side_of_minion(m)
                    .is_some_and(|i| cb.sides[i].no_fortitude_prevention)
            {
                return Err(AbilityReject::Barred);
            }
        }
        if let (AbilitySource::Card(id), Some(cb), Some(m)) =
            (source, self.combat.as_ref(), u.actor.or(u.host))
        {
            let card = st.cards[id.index()].card;
            if ability.effects.iter().any(|e| e.prevents())
                && (card as usize) < LIBRARY.len()
                && (cards::is_equipment_in_play(card) || cards::becomes_weapon(card))
                && cb
                    .side_of_minion(m)
                    .is_some_and(|i| cb.sides[i].no_equipment_prevention)
            {
                return Err(AbilityReject::Barred);
            }
        }
        if let (Some(cb), Some(m)) = (self.combat.as_ref(), u.actor.or(u.host)) {
            let only = cb
                .side_of_minion(m)
                .and_then(|i| cb.sides[i].prevention_only_by);
            if let Some(only) = only.filter(|_| ability.effects.iter().any(|e| e.prevents())) {
                let tags: &[&str] = match source {
                    AbilitySource::Card(id)
                        if (st.cards[id.index()].card as usize) < LIBRARY.len() =>
                    {
                        played_disciplines(st.cards[id.index()].card, st.cards[id.index()].mode)
                    }
                    _ => &[],
                };
                if !crate::combat::requires_any(tags, only) {
                    return Err(AbilityReject::Barred);
                }
            }
        }
        if let (AbilitySource::Card(id), Some(m)) = (source, u.actor.or(u.host)) {
            let toll = self.intercept_toll(st.cards[id.index()].card, ai);
            if toll > 0 && st.minions[m.index()].blood < toll {
                return Err(AbilityReject::InsufficientBlood);
            }
        }
        // An ally never pays a blood cost (advanced rules 5.5.1).
        if u.host.is_some_and(|h| st.minions[h.index()].is_ally())
            && ability.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::PayBlood(_)
                        | Effect::PayBloodPerCounter
                        | Effect::HostBurnBlood(_)
                        | Effect::HostBurnBloodToUnlock
                        | Effect::HostBloodToPool(_)
                )
            })
        {
            return Err(AbilityReject::AllyCannotPayBlood);
        }
        if let Some(terms) = ability.terms {
            if !self.ability_terms_feasible(seat, card, u, terms) {
                return Err(AbilityReject::Terms(terms));
            }
        }
        if ability
            .effects
            .contains(&Effect::HeldVampireBecomesGargoyle)
            && !matches!(source, AbilitySource::Card(c) if st.cards[c.index()].held_vampire.is_some())
        {
            return Err(AbilityReject::ConditionNotMet);
        }
        if ability.effects.contains(&Effect::FledglingFromNamedMaster) {
            let z = &st.seats[seat.index()];
            if crate::state::master_disciplines(&z.hand).is_empty()
                && crate::state::master_disciplines(&z.ash).is_empty()
            {
                return Err(AbilityReject::ConditionNotMet);
            }
        }
        if ability.effects.contains(&Effect::EquipFromAnyAsh)
            && !u
                .actor
                .is_some_and(|m| !self.ash_equipment_for(m).is_empty())
        {
            return Err(AbilityReject::NoMatchingAshCard);
        }
        if let Some(of) = ability.effects.iter().find_map(|e| match e {
            Effect::EmployFromOwnAsh(of) => Some(*of),
            _ => None,
        }) {
            if !u.actor.is_some_and(|m| {
                !self
                    .ash_retainers(seat, m, of, action_blood(ability.effects))
                    .is_empty()
            }) {
                return Err(AbilityReject::NoMatchingAshCard);
            }
        }
        if ability
            .effects
            .iter()
            .any(|e| matches!(e, Effect::SearchRecruit | Effect::SearchEmploy { .. }))
            && u.actor
                .or(u.host)
                .is_some_and(|m| st.cannot_recruit_or_employ(m))
        {
            return Err(AbilityReject::Barred);
        }
        if let (true, Some(id)) = (
            ability.effects.contains(&Effect::PayPoolPerOtherEvent),
            card,
        ) {
            if st.seats[seat.index()].pool < st.other_events(id) as i32 {
                return Err(AbilityReject::InsufficientPool);
            }
        }
        if let (Some(id), Some(host)) = (card, u.host) {
            let c = &st.cards[id.index()];
            // Barred bearer cannot use equipment; other minions may still act
            // on it, except an opposing barred steal strike (LSJ 20090220).
            let bearer_use = c.bearer() == u.actor
                && !ability
                    .effects
                    .contains(&Effect::DeclareAction(ActionKind::BurnCard));
            let opposing_steal = ability.actor == Actor::OpposingCombatant
                && ability
                    .effects
                    .iter()
                    .any(|e| e.strike_kind() == Some(crate::cards::StrikeKind::StealEquipment));
            if (cards::is_equipment_in_play(c.card) || cards::becomes_weapon(c.card))
                && (bearer_use || opposing_steal)
                && st.equipment_unusable(host)
            {
                return Err(AbilityReject::EquipmentUnusable);
            }
            if self.combat.as_ref().is_some_and(|cb| cb.round == 1)
                && action.is_some_and(|a| a.idle_weapon == Some(id))
            {
                return Err(AbilityReject::WeaponUnusable);
            }
            if st.ranged_barred(host, c.card) {
                return Err(AbilityReject::Barred);
            }
            let weapon = cards::is_weapon(c.card)
                || LIBRARY[c.card as usize]
                    .labels
                    .contains(&crate::library::Label::Gun);
            if st.weapon_unusable(id) || weapon && action.is_some_and(|a| a.no_weapons) {
                return Err(AbilityReject::WeaponUnusable);
            }
        }
        if let Some((cb, i)) = self
            .combat
            .as_ref()
            .zip(u.actor)
            .and_then(|(cb, m)| cb.side_of_minion(m).map(|i| (cb, i)))
        {
            if !cb.allows_from(st, ability, i, card) {
                return Err(AbilityReject::ConditionNotMet);
            }
            let moves = ability.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::Maneuver
                        | Effect::Press
                        | Effect::CommitStrike
                        | Effect::CommitStrikeOf(_)
                )
            });
            if moves && st.hobbled(cb.sides[i].minion).is_some() {
                return Err(AbilityReject::Barred);
            }
        }
        // Granted actions follow standard turn/copy limits (spec §3.5.2).
        if let (Some(kind), Some(m)) = (declared_kind(ability), u.actor) {
            let action = source.action_id(st, ai);
            let out_of_turn = window == Window::OthersMinionPhaseEnd;
            if !self.may_take_granted(seat, m, kind, action, out_of_turn) {
                let v = &st.minions[m.index()];
                return Err(
                    if self.action.is_some()
                        || !(st.active == seat || out_of_turn || self.cog_minion(seat) == Some(m))
                    {
                        AbilityReject::WrongWindow
                    } else if !v.ready() {
                        AbilityReject::Requirement(Requirement::ActorReady)
                    } else if v.locked {
                        AbilityReject::Requirement(Requirement::ActorUnlocked)
                    } else if v.recruited {
                        AbilityReject::Requirement(Requirement::EnteredBeforeThisTurn)
                    } else if kind == ActionKind::Bleed && !st.may_bleed_now(m) {
                        AbilityReject::Barred
                    } else {
                        AbilityReject::AlreadyPlayedTurn
                    },
                );
            }
            // Applies bleed-barred check against prey (PIB 20130711).
            if kind == ActionKind::Bleed
                && ability.target.is_none_or(|t| t.kind != TargetKind::Seat)
                && st.bleed_barred(m, st.prey(seat))
            {
                return Err(AbilityReject::Barred);
            }
            // One political action per minion per turn (rulebook
            // "Political Action"); excludes canceled actions.
            if kind == ActionKind::Political {
                if st.minions[m.index()].political_this_turn {
                    return Err(AbilityReject::AlreadyPoliticalThisTurn);
                }
                if st.seats[seat.index()].forbidden_political.contains(&action) {
                    return Err(AbilityReject::Barred);
                }
            }
            // Gehenna-immune vampires cannot take Gehenna-card actions
            // (LSJ 20100121).
            if card.is_some_and(|id| {
                LIBRARY[st.cards[id.index()].card as usize]
                    .labels
                    .contains(&Label::Gehenna)
            }) && st.gehenna_immune(m)
            {
                return Err(AbilityReject::Barred);
            }
            if let Some(reason) = ability.effects.iter().find_map(|e| match e {
                Effect::CallReferendum(r) => r.infeasible_reason(st, seat, m, ability),
                _ => None,
            }) {
                return Err(AbilityReject::Referendum(reason));
            }
        }
        // Pool must cover unlock tolls before taking an unlock ability (D3).
        if self.unlock_toll_at(ability.effects, u.actor, Target::None, u.host, &[], action)
            > st.seats[seat.index()].pool
        {
            return Err(AbilityReject::InsufficientPool);
        }
        // Cannot voluntarily self-contest a unique card when taking it
        // (rulebook "Contested Cards"; ANK 20220116; spec §6.3).
        if let AbilitySource::Card(id) = source {
            let takes = ability.effects.iter().any(|e| match e {
                Effect::UserTakesThisCard => true,
                Effect::CallReferendum(r) => r.effect == cards::RefEffect::StealSource,
                _ => false,
            });
            if takes && st.controls_unique_copy(seat, st.cards[id.index()].card) {
                return Err(AbilityReject::UniqueInPlay);
            }
        }
        if let Some(&r) = ability
            .requires
            .iter()
            .find(|&&r| !self.ability_holds(r, seat, source, ability.actor, u, action))
        {
            return Err(AbilityReject::Requirement(r));
        }
        Ok(u)
    }

    pub(crate) fn ability_holds(
        &self,
        r: Requirement,
        seat: SeatId,
        source: AbilitySource,
        actor: Actor,
        u: AbilityUser,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> bool {
        use Requirement as R;
        let st = &self.state;
        let reader = if r.reads_capacity() {
            source.player(st)
        } else {
            seat
        };
        let engine = match (r, source) {
            (R::YouControlThisCard, AbilitySource::Card(id)) => st.card_controller(id) == seat,
            (R::OthersControlThisCard, AbilitySource::Card(id)) => st.card_controller(id) != seat,
            (R::UserIsAgainst, AbilitySource::Card(id)) => {
                st.cards[id.index()].against.contains(seat)
            }
            // Deduplicate identical stored cards across slots.
            (R::ActorMayEquipStored(i), AbilitySource::Card(id)) => {
                let stored = &st.cards[id.index()].stored;
                (0..i as usize).all(|k| stored.get(k) != stored.get(i as usize))
                    && u.actor
                        .is_some_and(|m| self.stored_equip(seat, m, id, i).is_some())
            }
            (R::CardMode(n), AbilitySource::Card(id)) => st.cards[id.index()].mode == n,
            (R::CardControllersTurn, AbilitySource::Card(id)) => {
                st.card_controller(id) == st.active
            }
            (R::ActorIsHost, AbilitySource::Card(id)) => {
                u.actor.is_some() && st.cards[id.index()].host == u.actor
            }
            (R::ActingIsHost, AbilitySource::Card(id)) => {
                let acting = action.map(|a| a.acting);
                acting.is_some() && st.cards[id.index()].host == acting
            }
            (R::NotHost, AbilitySource::Card(id)) => {
                u.actor.is_none() || st.cards[id.index()].host != u.actor
            }
            (R::NotHost, AbilitySource::Vampire(h)) => u.actor != Some(h),
            (R::HostNotInvolved, _) => u.host.is_some_and(|h| {
                action.is_none_or(|a| {
                    a.acting != h && a.state() != crate::actions::ActionState::Attempt(h)
                })
            }),
            (R::ActorOlderThanHost, AbilitySource::Card(id)) => {
                match (u.actor, st.cards[id.index()].host) {
                    (Some(a), Some(h)) => st.younger_by(h, a, st.cards[id.index()].owner),
                    _ => false,
                }
            }
            (R::HandHasStoredCopy, AbilitySource::Card(id)) => {
                let c = &st.cards[id.index()];
                c.stored
                    .to_cards()
                    .first()
                    .is_some_and(|k| st.seats[st.card_controller(id).index()].hand.contains(k))
            }
            (R::StrikingWithItsGun, AbilitySource::Card(id)) => {
                let gun = st.cards[id.index()].on_card;
                self.combat.as_ref().is_some_and(|c| {
                    u.actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                        gun.is_some()
                            && c.sides[i].strike_source == gun
                            && !c.ammo.iter().any(|&(g, _)| Some(g) == gun)
                    })
                })
            }
            // Current strike from this card, dodged or not (ANK 20210612).
            (R::StrikingWithSource, AbilitySource::Card(id)) => {
                self.combat.as_ref().is_some_and(|c| {
                    u.actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                        let s = &c.sides[i];
                        s.strike_source == Some(id) || s.resolved_with == Some(id)
                    })
                })
            }
            (R::ActorOlderThanChosen, AbilitySource::Card(id)) => {
                match (u.actor, st.cards[id.index()].chosen.first()) {
                    (Some(a), Some(&c)) => st.younger_by(c, a, st.cards[id.index()].owner),
                    _ => false,
                }
            }
            // Actor is a same-controller slave of bearer's clan
            // (ANK 20210124).
            (R::ActorSlaveOfHostClan, AbilitySource::Card(id)) => {
                match (u.actor, st.cards[id.index()].host) {
                    (Some(a), Some(h)) => {
                        a != h
                            && st.minions[a.index()].owner == st.minions[h.index()].owner
                            && st
                                .slave_clan(a)
                                .is_some_and(|c| st.minions[h.index()].clan() == Some(c))
                    }
                    _ => false,
                }
            }
            // Round's initial strike used this card or is still open to it
            // (LSJ 20001126).
            (R::InitialStrikeIsOrMayBeThis, AbilitySource::Card(id)) => {
                self.combat.as_ref().is_some_and(|c| {
                    u.host.and_then(|h| c.side_of_minion(h)).is_some_and(|i| {
                        let s = &c.sides[i];
                        s.initial_with == Some(id)
                            || c.pair == 0
                                && !s.chosen
                                && s.committed.is_none_or(|w| w == id)
                                && s.committed_card.is_none()
                                && s.committed_weapon.is_none()
                                && !c.strikes_barred(&self.state, i)
                                && !c.frozen(i)
                    })
                })
            }
            (R::NotPlacedThisRound, AbilitySource::Card(id)) => self
                .combat
                .as_ref()
                .is_none_or(|c| !c.placed_this_round.contains(&id)),
            (R::ActingIsHost, AbilitySource::Vampire(h)) => {
                action.is_some_and(|a| a.acting == h)
            }
            // Slave fighting in place of master's clan (advanced rules §5.7.2).
            (R::ActingOfHostsMasterClan, AbilitySource::Vampire(h)) => {
                let clan = st.slave_clan(h);
                clan.is_some()
                    && action.is_some_and(|a| st.minions[a.acting.index()].clan() == clan)
            }
            (R::HostMayWake, _) => u.host.is_some_and(|h| self.may_wake(h, u.seat)),
            (R::ActionTargetsHost, AbilitySource::Vampire(h)) => action.is_some_and(|a| {
                a.directed_seat(st).is_some() && a.target_minions().any(|t| t == h)
            }),
            // "You" is user; "younger" is read by source's controller.
            (R::OwnActingAllyOrYounger, AbilitySource::Vampire(h)) => action.is_some_and(|a| {
                a.seat == seat
                    && (st.minions[a.acting.index()].is_ally()
                        || st.younger_by(a.acting, h, source.player(st)))
            }),
            (R::ActorOlderThanHost, AbilitySource::Vampire(h)) => u
                .actor
                .is_some_and(|a| st.younger_by(h, a, source.player(st))),
            (R::ActorOlderThanHostControllersReadyClan(clan), AbilitySource::Vampire(h)) => {
                let by = source.player(st);
                u.actor.is_some_and(|a| {
                    st.minions_of(st.minions[h.index()].owner).all(|g| {
                        let v = &st.minions[g.index()];
                        !(v.ready() && v.is_vampire() && v.clan() == Some(clan))
                            || st.younger_by(g, a, by)
                    })
                })
            }
            (R::ActorIsChosen, AbilitySource::Card(id)) => {
                u.actor.is_some() && st.cards[id.index()].chosen.first() == u.actor.as_ref()
            }
            (R::ActorChosenForThisAction, AbilitySource::Card(id)) => {
                u.actor
                    .is_some_and(|m| action.is_some_and(|a| a.chosen_for.contains(&(id, m))))
            }
            (R::ActorAmongChosen, AbilitySource::Card(id)) => u
                .actor
                .is_some_and(|a| st.cards[id.index()].chosen.contains(&a)),
            (R::ActorOfByCircle, AbilitySource::Card(id)) => st.cards[id.index()]
                .by
                .is_some_and(|b| u.actor.is_some_and(|m| b == m || st.same_circle(b, m))),
            // Read live (rules-qa D13): no master if Gargoyle left play.
            (R::ActorIsBysMaster, AbilitySource::Card(id)) => st.cards[id.index()]
                .by
                .filter(|b| st.minions[b.index()].in_play)
                .and_then(|b| st.slave_clan(b))
                .is_some_and(|clan| {
                    u.actor
                        .is_some_and(|m| st.minions[m.index()].clan() == Some(clan))
                }),
            (R::HostActing, AbilitySource::Card(id)) => {
                action.is_some_and(|a| st.cards[id.index()].host == Some(a.acting))
            }
            (R::ActingIsChosen, AbilitySource::Card(id)) => {
                action.is_some_and(|a| st.cards[id.index()].chosen.first() == Some(&a.acting))
            }
            (R::ActingIsBy, AbilitySource::Card(id)) => {
                u.actor.is_some() && st.cards[id.index()].by == u.actor
            }
            (R::BleedAgainstHostController, AbilitySource::Card(id)) => action.is_some_and(|a| {
                a.bleed_target.is_some()
                    && st.cards[id.index()]
                        .host
                        .map(|h| st.minions[h.index()].owner)
                        == a.bleed_target
            }),
            (R::WeaponBurnedOpponent, AbilitySource::Card(id)) => self
                .combat
                .as_ref()
                .is_some_and(|cb| cb.burned_by.contains(&id)),
            (R::SourceHeldWhenBlocking, AbilitySource::Card(id)) => self
                .combat
                .as_ref()
                .is_some_and(|cb| cb.held_at_block.contains(&id)),
            (R::HostAttempting, _) => action.is_some_and(|a| {
                u.host
                    .is_some_and(|h| a.state() == crate::actions::ActionState::Attempt(h))
            }),
            (R::AttemptingNotHost, _) => action.is_some_and(
                |a| matches!(a.state(), crate::actions::ActionState::Attempt(m) if Some(m) != u.host),
            ),
            (R::HostNameUnusedThisAction, AbilitySource::Card(id)) => {
                let card = st.cards[id.index()].card;
                action.is_some_and(|a| u.host.is_some_and(|h| !a.named_uses.contains(&(h, card))))
            }
            // Reaction powers follow reaction-card timing unless barred
            // (advanced rules §1.5.1; LSJ 20070403).
            (R::HostMayReact, _) => action.is_some_and(|a| {
                u.host.is_some_and(|h| {
                    let v = &st.minions[h.index()];
                    a.seat != v.owner
                        && v.ready()
                        && !v.is_expelled()
                        && !a.no_reaction_powers.contains(&h)
                        && !st.blind_spots.contains(&(a.acting, h))
                        && (!v.locked || a.woken.contains(&h) || a.aus_unlocked.contains(&h))
                })
            }),
            (R::HostMayReactLocked, _) => action.is_some_and(|a| {
                u.host.is_some_and(|h| {
                    let v = &st.minions[h.index()];
                    a.seat != v.owner && v.ready() && v.locked && !v.is_expelled()
                })
            }),
            (R::HostInCombat, _) => self
                .combat
                .as_ref()
                .is_some_and(|cb| u.host.is_some_and(|h| cb.side_of_minion(h).is_some())),
            (R::HostOutOfCombat, _) => self
                .combat
                .as_ref()
                .is_none_or(|cb| u.host.is_none_or(|h| cb.side_of_minion(h).is_none())),
            // Vampire that could attempt to block, or currently attempting
            // (ANK 20181122-2).
            (R::CanAttemptBlock, _) => u.actor.is_some_and(|m| {
                action.is_some_and(|a| a.state() == crate::actions::ActionState::Attempt(m))
                    || self.can_attempt_block(seat, m)
            }),
            _ => true,
        };
        // ActingCandidate abilities only check lock/counter requirements
        // against the source card.
        let card = match source {
            AbilitySource::Card(_)
                if actor == Actor::ActingCandidate
                    && !matches!(
                        r,
                        R::CardUnlocked
                            | R::CardLocked
                            | R::CountersAtLeast(_)
                            | R::CountersAtMost(_)
                    ) =>
            {
                None
            }
            AbilitySource::Card(id) => Some(id),
            AbilitySource::Vampire(_) => None,
        };
        engine
            && card.is_none_or(|id| cards::holds_for_card_at(r, st, id, action))
            && u.host.is_none_or(|h| cards::holds_for_host(r, st, h))
            && self.holds_live_at(r, reader, u.actor, action)
    }

    /// Whether `ability` of `source` spent its per-copy `limit`
    /// (rules-qa 6.6, 3.2).
    fn limit_spent(
        &self,
        limit: Option<Limit>,
        source: AbilitySource,
        ability: u8,
        user: Option<MinionId>,
        seat: SeatId,
    ) -> bool {
        if limit == Some(Limit::PerReferendumEachUser) {
            return self.referendum.as_ref().is_some_and(|r| {
                user.is_some_and(|m| r.user_uses.contains(&(source, ability, m)))
            });
        }
        if limit == Some(Limit::PerReferendumEachSeat) {
            return self
                .referendum
                .as_ref()
                .is_some_and(|r| r.seat_uses.contains(&(source, seat)));
        }
        limit_slot(limit, source, ability).is_some_and(|(ledger, key, uses)| {
            self.ledger(ledger)
                .is_some_and(|used| used.iter().filter(|&&k| k == key).count() >= uses)
        })
    }

    fn mark_limit(
        &mut self,
        limit: Option<Limit>,
        source: AbilitySource,
        ability: u8,
        user: Option<MinionId>,
        seat: SeatId,
    ) {
        if limit == Some(Limit::PerReferendumEachUser) {
            if let (Some(r), Some(m)) = (self.referendum.as_mut(), user) {
                r.user_uses.push((source, ability, m));
            }
            return;
        }
        if limit == Some(Limit::PerReferendumEachSeat) {
            if let Some(r) = self.referendum.as_mut() {
                r.seat_uses.push((source, seat));
            }
            return;
        }
        if let Some((ledger, key, _)) = limit_slot(limit, source, ability) {
            if let Some(used) = self.ledger_mut(ledger) {
                used.push(key);
            }
        }
    }

    fn ledger(&self, ledger: Ledger) -> Option<&Vec<(AbilitySource, u8)>> {
        match ledger {
            Ledger::Combat => self.combat.as_ref().map(|c| &c.abilities_used),
            Ledger::Round => self.combat.as_ref().map(|c| &c.abilities_used_round),
            Ledger::Exchange => self.combat.as_ref().map(|c| &c.abilities_used_exchange),
            Ledger::Action => self.action.as_ref().map(|a| &a.abilities_used),
            Ledger::Referendum => self.referendum.as_ref().map(|r| &r.abilities_used),
            Ledger::Turn => Some(&self.state.turn_uses),
            Ledger::Game => Some(&self.state.game_uses),
        }
    }

    fn ledger_mut(&mut self, ledger: Ledger) -> Option<&mut Vec<(AbilitySource, u8)>> {
        match ledger {
            Ledger::Combat => self.combat.as_mut().map(|c| &mut c.abilities_used),
            Ledger::Round => self.combat.as_mut().map(|c| &mut c.abilities_used_round),
            Ledger::Exchange => self.combat.as_mut().map(|c| &mut c.abilities_used_exchange),
            Ledger::Action => self.action.as_mut().map(|a| &mut a.abilities_used),
            Ledger::Referendum => self.referendum.as_mut().map(|r| &mut r.abilities_used),
            Ledger::Turn => Some(&mut self.state.turn_uses),
            Ledger::Game => Some(&mut self.state.game_uses),
        }
    }

    fn holds_live_at(
        &self,
        r: Requirement,
        seat: SeatId,
        actor: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> bool {
        cards::holds_at(
            r,
            &self.state,
            seat,
            actor,
            self.as_played_top(),
            action,
            self.combat.as_ref(),
            self.referendum.as_ref(),
            false,
        )
    }

    fn ability_targets(
        &self,
        seat: SeatId,
        source: AbilitySource,
        ability: &cards::ModeDef,
        host: Option<MinionId>,
    ) -> Vec<Target> {
        self.ability_targets_by_at(
            seat,
            source,
            ability,
            host,
            None,
            self.action.as_ref().map(crate::actions::ActionView::live),
        )
    }

    pub(crate) fn ability_targets_at(
        &self,
        seat: SeatId,
        source: AbilitySource,
        ability: &cards::ModeDef,
        host: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> Vec<Target> {
        self.ability_targets_by_at(seat, source, ability, host, None, action)
    }

    fn ability_targets_by_at(
        &self,
        seat: SeatId,
        source: AbilitySource,
        ability: &cards::ModeDef,
        host: Option<MinionId>,
        actor: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> Vec<Target> {
        let st = &self.state;
        let takes = ability.effects.iter().any(|e| e.takes_control());
        if ability.effects.contains(&Effect::TakeControlOfHost)
            && host.is_some_and(|h| st.controls_vampire_copy(seat, h))
        {
            return Vec::new();
        }
        match ability.target {
            None => vec![Target::None],
            Some(
                spec @ TargetSpec {
                    kind: TargetKind::Uncontrolled,
                    ..
                },
                // "Younger" compares against acting minion, not card bearer.
            ) => (0..st.seats[seat.index()].uncontrolled.len())
                .filter(|&i| self.uncontrolled_target_qualifies(seat, spec, actor.or(host), i))
                .map(|i| Target::Uncontrolled(i as u8))
                .collect(),
            Some(
                spec @ TargetSpec {
                    kind: TargetKind::Card,
                    ..
                },
            ) => (0..st.cards.len())
                .map(|i| CardId(i as u32))
                .filter(|&id| {
                    self.card_target_qualifies(seat, spec, host, id)
                        && !(ability.effects.iter().any(|e| e.takes_card())
                            && st.contests_itself(id, seat))
                })
                .map(Target::Card)
                .collect(),
            Some(
                spec @ TargetSpec {
                    kind: TargetKind::Seat,
                    ..
                },
            ) => st
                .clockwise_from(seat)
                .into_iter()
                .filter(|&t| {
                    spec.filter
                        .iter()
                        .all(|&r| cards::holds_for_seat(r, st, seat, action.as_deref(), t))
                        && !st.seats[t.index()].ousted
                        && !(declared_kind(ability) == Some(ActionKind::Bleed)
                            && actor.or(host).is_some_and(|m| st.bleed_barred(m, t)))
                })
                .map(Target::Seat)
                .collect(),
            Some(spec) => (0..st.minions.len())
                .map(|i| MinionId(i as u32))
                .filter(|&id| {
                    let reader = source.player(st);
                    // Granted action requires card's clan (LSJ 20080604).
                    let shunned = match source {
                        AbilitySource::Card(c) => st.shuns_held(id, st.cards[c.index()].card),
                        AbilitySource::Vampire(_) => false,
                    };
                    self.minion_target_qualifies_at(seat, reader, spec, host, actor, id, action)
                        && !shunned
                        && !(ability.limit == Some(Limit::PerPhaseEachTarget)
                            && st.phase_uses_on.0.contains(&(source, id)))
                        && !(takes && st.controls_vampire_copy(seat, id))
                })
                .filter(|&id| {
                    let pending = || {
                        self.combat
                            .as_ref()
                            .and_then(|c| c.side_of_minion(id).map(|t| c.sides[t].pending))
                    };
                    (!spec.filter.contains(&Requirement::TargetInCombatWithDamage)
                        || pending().is_some_and(|d| d.total() > 0))
                        && (!spec
                            .filter
                            .contains(&Requirement::TargetInCombatWithNormalDamage)
                            || pending().is_some_and(|d| d.normal > 0))
                })
                .filter(|&id| {
                    spec.filter.iter().all(|r| match *r {
                        Requirement::TargetStrikeRequiresDiscipline(d) => {
                            self.combat.as_ref().is_some_and(|c| {
                                c.side_of_minion(id).is_some_and(|t| {
                                    c.sides[t].strike.is_some()
                                        && c.strike_tags(st, t)
                                            .iter()
                                            .any(|g| g.eq_ignore_ascii_case(d))
                                })
                            })
                        }
                        _ => true,
                    })
                })
                .map(Target::Minion)
                .collect(),
        }
    }

    fn candidate_uses(
        &self,
        seat: SeatId,
        window: Window,
        source: AbilitySource,
        ai: usize,
        host: Option<MinionId>,
        out: &mut Vec<Choice>,
    ) {
        let ability = source.mode(&self.state, ai as u8);
        for m in self.actor_candidates(seat, ability).into_iter().flatten() {
            if self
                .ability_gate(seat, window, source, ai as u8, Some(m))
                .is_none()
            {
                continue;
            }
            let action_view = self.action.as_ref().map(crate::actions::ActionView::live);
            for target in
                self.ability_valid_targets(seat, source, ability, host, Some(m), action_view)
            {
                out.push(Choice::UseAbility {
                    source,
                    ability: ai as u8,
                    actor: Some(m),
                    target,
                });
            }
        }
    }

    /// Enumerates usable printed vampire abilities, including torpor
    /// out-of-combat abilities for own combatants (LSJ 20011022).
    fn vampire_ability_options(&self, seat: SeatId, window: Window, out: &mut Vec<Choice>) {
        let st = &self.state;
        // Turn-long grants outlive the granting vampire (spec §2.5.3).
        let mut granters: Vec<MinionId> = st
            .chosen_this_turn
            .iter()
            .filter(|g| g.0 == seat)
            .map(|g| g.1)
            .collect();
        granters.sort_unstable_by_key(|m| m.0);
        granters.dedup();
        for m in granters {
            let Some(def) = cards::vampire_of(&st.minions[m.index()]) else {
                continue;
            };
            for (ai, ability) in def.abilities.iter().enumerate() {
                if ability.actor == Actor::ActingCandidate && ability.windows.contains(&window) {
                    self.candidate_uses(seat, window, AbilitySource::Vampire(m), ai, Some(m), out);
                }
            }
        }
        for m in (0..st.minions.len()).map(|i| MinionId(i as u32)) {
            let v = &st.minions[m.index()];
            if !v.present() {
                continue;
            }
            let Some(def) = cards::vampire_of(v) else {
                continue;
            };
            for (ai, ability) in def.abilities.iter().enumerate() {
                let reaches = match ability.actor {
                    Actor::OtherMethuselahsMinion | Actor::OtherMethuselahsVampire => {
                        v.owner != seat
                    }
                    Actor::AnyMethuselahsMinion | Actor::AnyMethuselahsVampire => true,
                    _ => false,
                };
                if reaches && ability.windows.contains(&window) {
                    self.candidate_uses(seat, window, AbilitySource::Vampire(m), ai, Some(m), out);
                }
                let source = AbilitySource::Vampire(m);
                if ability.actor == Actor::OtherMethuselahOfHost
                    && v.owner != seat
                    && ability.windows.contains(&window)
                    && self
                        .ability_gate(seat, window, source, ai as u8, None)
                        .is_some()
                {
                    out.push(Choice::UseAbility {
                        source,
                        ability: ai as u8,
                        actor: None,
                        target: Target::None,
                    });
                }
            }
        }
        let cb = self.combat.as_ref();
        let predator = st.predator(seat);
        let prey = st.prey(seat);
        let theirs = st
            .minions_of(predator)
            .filter(|_| predator != seat)
            .map(|m| (m, Some(Actor::HostControllersPrey)));
        let preys = st
            .minions_of(prey)
            .filter(|_| prey != seat)
            .map(|m| (m, Some(Actor::HostControllersPredator)));
        let bleeder = self
            .action
            .as_ref()
            .filter(|a| a.bleed_target == Some(seat) && a.seat != seat)
            .map(|a| (a.acting, Some(Actor::BledMethuselah)));
        for (m, of_other) in st
            .minions_of(seat)
            .map(|m| (m, None))
            .chain(theirs)
            .chain(preys)
            .chain(bleeder)
        {
            let Some(def) = cards::vampire_of(&st.minions[m.index()]) else {
                continue;
            };
            let source = AbilitySource::Vampire(m);
            for (ai, ability) in def.abilities.iter().enumerate() {
                let others = matches!(
                    ability.actor,
                    Actor::HostControllersPrey
                        | Actor::HostControllersPredator
                        | Actor::BledMethuselah
                );
                if !ability.windows.contains(&window)
                    || of_other.map_or(others, |a| a != ability.actor)
                {
                    continue;
                }
                // Grants handled via `chosen_this_turn` / table scan above.
                if matches!(
                    ability.actor,
                    Actor::ActingCandidate
                        | Actor::OtherMethuselahsMinion
                        | Actor::AnyMethuselahsMinion
                        | Actor::OtherMethuselahsVampire
                        | Actor::AnyMethuselahsVampire
                        | Actor::OtherMethuselahOfHost
                ) {
                    continue;
                }
                let placed = match (ability.actor, cb) {
                    (Actor::Host, Some(cb)) => cb.side_of_minion(m).is_some(),
                    (Actor::ForOwnCombatant, Some(cb)) => cb.side_of(seat).is_some(),
                    (Actor::HostOutOfCombat, Some(cb)) => cb.side_of_minion(m).is_none(),
                    (Actor::ForOwnCombatant | Actor::HostOutOfCombat, None) => false,
                    (Actor::HostAnyCombat, cb) => cb.is_some(),
                    (
                        Actor::Host
                        | Actor::HostControllersPrey
                        | Actor::HostControllersPredator
                        | Actor::BledMethuselah,
                        _,
                    ) => true,
                    (other, _) => unreachable!("not a vampire ability actor: {other:?}"),
                };
                if !placed
                    || self
                        .ability_gate(seat, window, source, ai as u8, None)
                        .is_none()
                {
                    continue;
                }
                if ability
                    .requires
                    .contains(&Requirement::HostCombatOpponentNotReady)
                    && !self
                        .action
                        .as_ref()
                        .and_then(|a| a.last_combat)
                        .is_some_and(|pair| {
                            pair.contains(&m)
                                && pair
                                    .iter()
                                    .any(|&o| o != m && !st.minions[o.index()].ready())
                        })
                {
                    continue;
                }
                if ability
                    .requires
                    .contains(&Requirement::HostCombatOpponentTakeable)
                    && self.combat_opponent_takeable(seat, m).is_none()
                {
                    continue;
                }
                let declares = declared_kind(ability);
                for target in self.ability_targets(seat, source, ability, Some(m)) {
                    if declares.is_some() && !self.may_direct_ability(seat, m, target, ability) {
                        continue;
                    }
                    if matches!(ability.terms, Some(Terms::VampireToHoldTarget { .. }))
                        && self
                            .vampires_to_hold(seat, ability.terms, target)
                            .is_empty()
                    {
                        continue;
                    }
                    out.push(Choice::UseAbility {
                        source,
                        ability: ai as u8,
                        actor: declares.map(|_| m),
                        target,
                    });
                }
            }
        }
    }

    /// Own minion phase, including during actions/combats (spec §2.1.1).
    pub(super) fn in_own_minion_phase(&self, seat: SeatId) -> bool {
        self.state.active == seat
            && (self.action.is_some()
                || matches!(self.flow, Flow::MinionPhase)
                || matches!(&self.flow, Flow::PhaseRotation { resume, .. }
                    if matches!(**resume, Flow::MinionPhase)))
    }

    /// Impulse in another Methuselah's minion phase (rules-qa 7.9).
    fn in_others_minion_phase(&self, seat: SeatId) -> bool {
        self.state.active != seat
            && (self.action.is_some()
                || matches!(&self.flow, Flow::PhaseRotation { resume, .. }
                    if matches!(**resume, Flow::MinionPhase)))
    }

    /// Acting minion for a Flow::CogAction bonus action.
    pub(crate) fn cog_minion(&self, seat: SeatId) -> Option<MinionId> {
        fn walk(flow: &Flow, seat: SeatId) -> Option<MinionId> {
            match flow {
                Flow::CogAction { seat: s, minion } if *s == seat => Some(*minion),
                Flow::PlayTerms { resume, .. }
                | Flow::CostTerms { resume, .. }
                | Flow::AsPlayed { resume, .. }
                | Flow::AbilityTerms { resume, .. } => walk(resume, seat),
                _ => None,
            }
        }
        walk(&self.flow, seat)
    }

    /// Shared post-gate target list for an ability (applying counter-cap
    /// filters, `OtherThanActor`, and `may_direct_ability`), used by
    /// `ability_options`, `candidate_uses`, and `explain`.
    pub(crate) fn ability_valid_targets(
        &self,
        seat: SeatId,
        source: AbilitySource,
        ability: &cards::ModeDef,
        host: Option<MinionId>,
        user: Option<MinionId>,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> Vec<Target> {
        let st = &self.state;
        let other = user.is_some()
            && ability
                .target
                .is_some_and(|sp| sp.filter.contains(&Requirement::OtherThanActor));
        let cap_below_counters = ability.target.is_some_and(|sp| {
            sp.filter
                .contains(&Requirement::TargetCapacityBelowCounters)
        });
        let blood_at_most_counters = ability
            .target
            .is_some_and(|sp| sp.filter.contains(&Requirement::TargetBloodAtMostCounters));
        let counters = match source {
            AbilitySource::Card(id) => Some(st.cards[id.index()].counters),
            AbilitySource::Vampire(_) => None,
        };
        let dir_actor = declared_kind(ability).and_then(|_| user.or(host));
        self.ability_targets_by_at(seat, source, ability, host, user, action)
            .into_iter()
            .filter(|&target| {
                if other && user.is_some_and(|m| target == Target::Minion(m)) {
                    return false;
                }
                if let (Some(cnt), Target::Minion(t)) = (counters, target) {
                    if cap_below_counters && st.capacity_by(t, seat).unwrap_or(u8::MAX) >= cnt {
                        return false;
                    }
                    if blood_at_most_counters && st.minions[t.index()].blood > cnt {
                        return false;
                    }
                }
                if let Some(m) = dir_actor {
                    if !self.may_direct_ability(seat, m, target, ability) {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Granted action legality (spec §3.8.1; spec §3.5.2; rules-qa 49.6);
    /// `out_of_turn` allows acting at end of another's minion phase.
    fn may_take_granted(
        &self,
        seat: SeatId,
        host: MinionId,
        kind: ActionKind,
        id: ActionId,
        out_of_turn: bool,
    ) -> bool {
        let st = &self.state;
        let v = &st.minions[host.index()];
        self.action.is_none()
            && (st.active == seat || out_of_turn || self.cog_minion(seat) == Some(host))
            && !v.locked
            && !v.recruited
            && v.ready()
            && !(kind == ActionKind::Bleed && !st.may_bleed_now(host))
            && !v.acted.iter().any(|a| a.same(id))
    }

    /// Uses an in-play ability; returns true if flow moved on (granted
    /// action or self-oust) so callers must not restore their flow.
    pub(crate) fn use_ability(
        &mut self,
        seat: SeatId,
        source: AbilitySource,
        ability: u8,
        actor: Option<MinionId>,
        target: Target,
        resume: Flow,
    ) -> bool {
        let mode = self.ability_mode(source, ability);
        if !mode
            .effects
            .iter()
            .any(|e| matches!(e, Effect::DeclareAction(_)))
        {
            let host = match source {
                AbilitySource::Card(id) => self.state.cards[id.index()].bearer(),
                AbilitySource::Vampire(v) => Some(v),
            };
            let toll = self.unlock_toll(mode.effects, actor.or(host), target, host, &[]);
            if toll > 0 {
                let moved = self.pay_pool_for_ability(seat, toll);
                if self.state.living() <= 1 {
                    self.flow = Flow::GameOver;
                    return true;
                }
                if self.state.seats[seat.index()].ousted {
                    return moved;
                }
            }
        }
        // Locks source and lets its vampire take any action (rules-qa 49.6).
        if mode.effects.contains(&Effect::TakeAnyAction) {
            let card = source.card();
            self.lock_card(card);
            let minion = self.state.cards[card.index()]
                .host
                .expect("the Cog's vampire");
            self.flow = Flow::CogAction {
                seat: self.state.minions[minion.index()].owner,
                minion,
            };
            return true;
        }
        if mode.effects.contains(&Effect::ActorTakesAnyAction) {
            let minion = actor.expect("the vampire acting");
            self.flow = Flow::CogAction {
                seat: self.state.minions[minion.index()].owner,
                minion,
            };
            return true;
        }
        if let Some(Effect::DeclareAction(kind)) = mode
            .effects
            .iter()
            .find(|e| matches!(e, Effect::DeclareAction(_)))
        {
            let m = actor.expect("acting minion");
            self.mark_limit(mode.limit, source, ability, actor, seat);
            // Burned on declaration, not as cost; host saved.
            let burned_host = if mode.effects.contains(&Effect::BurnSourceOnDeclare) {
                let card = source.card();
                let host = self.state.cards[card.index()].host;
                self.burn_card_in_play(card);
                host
            } else {
                None
            };
            // Locking is a cost, kept even if action fails (ANK 20221102).
            if mode.effects.contains(&Effect::LockSelf) {
                self.lock_card(source.card());
            }
            self.declare_action(m, *kind, None, None, Some(source));
            // Granted action uses its own printed stealth (spec §3.8.2).
            let stealth = crate::actions::printed_stealth(mode.effects);
            // X counters chosen on declaration (D1; spec §3.1.1).
            if mode.terms == Some(Terms::XCounters) {
                let max = self.state.cards[source.card().index()].counters;
                self.interrupts.push(crate::draws::Interrupt::ActionX {
                    seat: self.state.minions[m.index()].owner,
                    minion: m,
                    max,
                });
            }
            // Discipline named on declaration (D1).
            if mode.terms == Some(Terms::OtherOwnReadySuperiorDiscipline) {
                self.interrupts
                    .push(crate::draws::Interrupt::NameActionDiscipline {
                        seat: self.state.minions[m.index()].owner,
                        minion: m,
                    });
            }
            // "That costs 1 conviction": which, named now (RTR 20111202).
            if mode.effects.contains(&Effect::PayConviction) {
                self.interrupts
                    .push(crate::draws::Interrupt::NameConviction {
                        seat: self.state.minions[m.index()].owner,
                        minion: m,
                    });
            }
            let a = self.action.as_mut().expect("action");
            a.ability = Some(ability);
            a.target = target;
            if let (ActionKind::Bleed, Target::Seat(t)) = (a.kind, target) {
                a.bleed_target = Some(t);
            }
            a.burned_source_host = burned_host;
            // Counter destination chosen on declaration (D1).
            if let Some(filter) = mode.effects.iter().find_map(|e| match e {
                Effect::MoveTargetCounterToChosen(f) => Some(*f),
                _ => None,
            }) {
                let seat = self.action.as_ref().expect("action").seat;
                self.interrupts
                    .push(crate::draws::Interrupt::CounterDestination { seat, filter });
            }
            let a = self.action.as_mut().expect("action");
            // Receiving minion chosen on declaration (rules-digest D1).
            let holder = mode.effects.iter().find_map(|e| match e {
                Effect::TargetCardToChosen(h) => Some(*h),
                _ => None,
            });
            if let (Some(h), Target::Card(c)) = (holder, target) {
                let seat = a.seat;
                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                    seat,
                    of: seat,
                    purpose: crate::draws::MinionPurpose::HolderAtSuccess(c, h),
                });
            }
            let a = self.action.as_mut().expect("action");
            a.card_hunt = mode.effects.contains(&Effect::HuntAction);
            if a.card_hunt {
                self.state.minions[m.index()].hunted = true;
            }
            a.mandatory |= mode.effects.contains(&Effect::MandatoryAction);
            // Queued among acting Methuselah's "if blocked" effects
            // (ANK 20220116).
            if mode.effects.contains(&Effect::BurnSourceIfBlocked) {
                a.burn_if_blocked.push(source.card());
            }
            a.no_combat_if_blocked |= mode.effects.contains(&Effect::CancelCombatIfBlocked);
            if let (true, Target::Minion(t)) =
                (mode.effects.contains(&Effect::TargetCannotBlock), target)
            {
                a.barred_blockers.push(t);
            }
            // Directed target sets blocking seats and impulse order
            // (spec §3.1.5).
            if let Some(t) = a.directed_seat(&self.state) {
                let seat = a.seat;
                let order = self.action_order(seat, Some(t));
                let a = self.action.as_mut().expect("action");
                a.order = order.clone();
                a.window = crate::window::OrderedWindow::new(order);
            }
            let a = self.action.as_mut().expect("action");
            // Added to kind default (0 for granted actions: spec §3.8.2).
            a.base_stealth += stealth;
            // Exchanged cards are named before as-announced (LSJ 20000222).
            if mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::ExchangeHandForAsh(_)))
            {
                self.flow = Flow::Exchange { ash: None };
            }
            // Ash card named with the announcement (LSJ 20010627).
            let of = mode.effects.iter().find_map(|e| match e {
                Effect::AshCardToHandNamed => Some(crate::cards::CardFilter::Any),
                Effect::AshCardOfToHand(of) => Some(*of),
                // Retainer named with the announcement (D1).
                Effect::AshRetainerOntoTarget(_) => Some(crate::cards::CardFilter::Type(
                    crate::library::CardType::Retainer,
                )),
                _ => None,
            });
            if let Some(of) = of {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::NameOwnAshCard {
                    seat,
                    of,
                    upto: false,
                });
            }
            // Up to n ash cards named with the announcement (LSJ 20010627).
            if let Some(n) = mode.effects.iter().find_map(|e| match e {
                Effect::NamedAshCardsToLibraryShuffled(n) => Some(*n),
                _ => None,
            }) {
                let seat = self.state.minions[m.index()].owner;
                for _ in 0..n {
                    self.interrupts.push(Interrupt::NameOwnAshCard {
                        seat,
                        of: crate::cards::CardFilter::Any,
                        upto: true,
                    });
                }
            }
            // Clan named with the announcement (D1).
            if mode.effects.contains(&Effect::ActorBecomesNamedClan) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameClan { seat, minion: m });
            }
            if let (true, Target::Uncontrolled(t)) = (
                mode.effects
                    .iter()
                    .any(|e| matches!(e, Effect::RemoveUncontrolledForBlood(_))),
                target,
            ) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameUncontrolled { seat, target: t });
            }
            if let (true, Target::Seat(of)) =
                (mode.effects.contains(&Effect::PreySlotToOwnSlot), target)
            {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::NameSlotPair {
                    seat,
                    of,
                    from: None,
                });
            }
            // Slot and blood named with the announcement (D1).
            if let (Some((n, burn)), Target::Seat(of)) = (
                mode.effects.iter().find_map(|e| match e {
                    Effect::StealFromTargetSeatSlot(n) => Some((*n, false)),
                    Effect::BurnFromTargetSeatSlot(n) => Some((*n, true)),
                    Effect::BurnNamedSlotForItsBlood => Some((0, true)),
                    _ => None,
                }),
                target,
            ) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::StealFromSlot {
                    seat,
                    of,
                    to: m,
                    n,
                    slot: None,
                    burn,
                    affordable: mode.effects.contains(&Effect::BurnNamedSlotForItsBlood),
                });
            }
            // Target ash card named with the announcement (D1).
            if let (true, Target::Seat(of)) = (
                mode.effects
                    .contains(&Effect::ExchangeRandomHandForNamedAsh),
                target,
            ) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameTargetAshCard { seat, of });
            }
            if mode.terms == Some(Terms::PreyAshPair) {
                let seat = self.state.minions[m.index()].owner;
                let of = self.state.prey(seat);
                self.interrupts.push(Interrupt::NameAshPair { seat, of });
            }

            if mode.effects.contains(&Effect::FledglingFromNamedMaster) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameMasterDiscipline { seat });
            }
            if mode.effects.contains(&Effect::EquipFromAnyAsh) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::NameAshEquipment {
                    seat,
                    minion: m,
                    from: None,
                });
            }
            if mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::RaiseAshMinionRepresented(_)))
            {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameAnyAshMinion { seat, from: None });
            }
            // Ash vampire named with the announcement (D1).
            let burned = mode.requires.iter().find_map(|r| match r {
                cards::Requirement::OwnAshBurnedVampire {
                    yours_since_last_turn,
                    ..
                } => Some(*yours_since_last_turn),
                _ => None,
            });
            if mode.effects.contains(&Effect::AshVampireToUncontrolled)
                || (burned.is_some() && mode.effects.contains(&Effect::AshVampireToReady))
            {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameAshVampire { seat, burned });
            }
            // Ash retainer named with announcement (LSJ 20010627).
            if let Some(of) = mode.effects.iter().find_map(|e| match e {
                Effect::EmployFromOwnAsh(of) => Some(*of),
                _ => None,
            }) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::NameAshRetainer {
                    seat,
                    minion: m,
                    of,
                    extra: action_blood(mode.effects),
                });
            }
            // Ash ally named with announcement (spec §3.1.1).
            if let Some(of) = mode.effects.iter().find_map(|e| match e {
                Effect::AllyFromAshLocked(of) => Some(*of),
                _ => None,
            }) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::AllyFromAsh {
                    seat,
                    of,
                    named: true,
                });
            }
            return true;
        }
        // Peek at hand before choosing whether to trigger random discard.
        if let (AbilitySource::Vampire(m), Some(a)) = (source, self.action.as_ref()) {
            if mode
                .effects
                .contains(&Effect::ActingControllerDiscardsAtRandom)
            {
                let viewer = self.state.minions[m.index()].owner;
                self.peek(viewer, a.seat);
            }
        }
        if let Some(
            Terms::Discard { .. }
            | Terms::DiscardAny { .. }
            | Terms::RemoveFromAnyAsh { .. }
            | Terms::RemoveFromPreyAsh { .. }
            | Terms::DiscardSameName(_)
            | Terms::Count { .. }
            | Terms::XUnlockedHeld(_)
            | Terms::LifeFromTarget
            | Terms::AshCard
            | Terms::OwnAshVampire
            | Terms::CombatPlayedAshCard
            | Terms::ActionCombatPlayedAshCard
            | Terms::VampireToHoldTarget { .. }
            | Terms::XPool
            | Terms::XPoolUpTo(_)
            | Terms::XBlood
            | Terms::XBloodToOneAboveIntercept
            | Terms::XCounters
            | Terms::XCountersAboveTargetCapacity
            | Terms::DirectedHandCard
            | Terms::ActingHandCard(_)
            | Terms::InferiorDiscipline
            | Terms::AnyDiscipline
            | Terms::EmployFromHand(_)
            | Terms::EmployFromHandIgnoring(_)
            | Terms::EquipFromHand { .. },
        ) = mode.terms
        {
            let heap = matches!(mode.terms, Some(Terms::RemoveFromPreyAsh { .. })).then(|| {
                self.state
                    .prey(self.ability_user(source, ability, seat, actor).seat)
            });
            self.flow = Flow::AbilityTerms {
                source,
                ability,
                target,
                seat,
                user: actor,
                picked: Vec::new(),
                heap,
                resume: Box::new(resume),
            };
            return true;
        }
        self.resolve_ability(source, ability, target, 0, seat, actor)
    }

    /// Is stealth needed on the action `m` performs (rules-qa 3.2)?
    fn stealth_needed(&self, seat: SeatId, m: MinionId) -> bool {
        cards::holds(
            cards::Requirement::StealthNeeded,
            &self.state,
            seat,
            Some(m),
            None,
            self.action.as_ref(),
            None,
            None,
            false,
        )
    }

    /// Resolves who uses `source`'s ability identically across offer,
    /// terms, and resolution.
    pub(crate) fn ability_user(
        &self,
        source: AbilitySource,
        ability: u8,
        seat: SeatId,
        user: Option<MinionId>,
    ) -> AbilityUser {
        let st = &self.state;
        let mode = self.ability_mode(source, ability);
        let owner = |m: MinionId| st.minions[m.index()].owner;
        let (seat, host) = match source {
            AbilitySource::Vampire(m) if mode.actor == Actor::HostControllersPrey => {
                (st.prey(owner(m)), Some(m))
            }
            AbilitySource::Vampire(m) if mode.actor == Actor::HostControllersPredator => {
                (st.predator(owner(m)), Some(m))
            }
            AbilitySource::Vampire(m) if mode.actor == Actor::OtherMethuselahOfHost => {
                (seat, Some(m))
            }
            AbilitySource::Vampire(m) if mode.actor == Actor::BledMethuselah => (
                self.action
                    .as_ref()
                    .and_then(|a| a.bleed_target)
                    .unwrap_or(owner(m)),
                Some(m),
            ),
            AbilitySource::Vampire(m)
                if matches!(
                    mode.actor,
                    Actor::OtherMethuselahsMinion
                        | Actor::AnyMethuselahsMinion
                        | Actor::OtherMethuselahsVampire
                        | Actor::AnyMethuselahsVampire
                ) =>
            {
                (owner(user.expect("the actor")), Some(m))
            }
            AbilitySource::Vampire(m) => (owner(m), Some(m)),
            AbilitySource::Card(id) => {
                let c = &st.cards[id.index()];
                match mode.actor {
                    Actor::Controller => (st.card_controller(id), None),
                    Actor::ControllersPrey => (st.prey(st.card_controller(id)), None),
                    Actor::ChosenController => (owner(c.chosen[0]), None),
                    // Using vampire pays as host regardless of card owner.
                    Actor::AnyReadyVampire
                    | Actor::Combatant
                    | Actor::OpposingCombatant
                    | Actor::UnlockedOutOfCombat
                    | Actor::AnyMethuselahsMinion => {
                        let m = user.expect("the vampire using it");
                        (owner(m), Some(m))
                    }
                    Actor::ActingMinion => {
                        let acting = self.action.as_ref().expect("action").acting;
                        (owner(acting), Some(acting))
                    }
                    Actor::Methuselah => (seat, None),
                    Actor::ActingCandidate => (owner(user.expect("the actor")), c.bearer()),
                    Actor::ForOwnCombatant if c.bearer().is_none() => {
                        (st.card_controller(id), None)
                    }
                    _ => {
                        let host = c.bearer().expect("host");
                        (owner(host), Some(host))
                    }
                }
            }
        };
        // ForOwnCombatant applies combat effects to seat's combatant.
        let actor = match (mode.actor, self.combat.as_ref()) {
            (Actor::ForOwnCombatant, Some(cb)) => cb.side_of(seat).map(|i| cb.sides[i].minion),
            (
                Actor::ActingCandidate
                | Actor::OtherMethuselahsMinion
                | Actor::AnyMethuselahsMinion
                | Actor::OtherMethuselahsVampire
                | Actor::AnyMethuselahsVampire,
                _,
            ) => user,
            _ => host,
        };
        AbilityUser { seat, host, actor }
    }

    /// Seat and acting/paying minion for an `UseAbility` choice.
    pub fn ability_used_by(
        &self,
        seat: SeatId,
        choice: &Choice,
    ) -> Option<(SeatId, Option<MinionId>)> {
        let Choice::UseAbility {
            source,
            ability,
            actor,
            ..
        } = *choice
        else {
            return None;
        };
        let u = self.ability_user(source, ability, seat, actor);
        // Prefer explicit actor or host over ForOwnCombatant target.
        let minion = actor
            .or(u.host)
            .filter(|m| self.state.minions[m.index()].owner == u.seat);
        Some((u.seat, minion))
    }

    /// True if all effects scale to zero (0 counters or abstaining voter;
    /// rules-qa 17.4); still legally offered.
    pub fn gains_nothing(&self, seat: SeatId, choice: &Choice) -> bool {
        let Choice::UseAbility {
            source,
            ability,
            actor,
            target,
        } = *choice
        else {
            return false;
        };
        let st = &self.state;
        let mode = self.ability_mode(source, ability);
        let voter = |m: Option<MinionId>| {
            self.referendum
                .as_ref()
                .is_some_and(|r| m.is_some_and(|m| !r.may_vote(st, m)))
        };
        let user = || self.ability_user(source, ability, seat, actor).actor;
        let target_minion = match target {
            Target::Minion(m) => Some(m),
            _ => None,
        };
        let no_counters =
            matches!(source, AbilitySource::Card(id) if st.cards[id.index()].counters == 0);
        let mut nil = false;
        for e in mode.effects {
            match e {
                Effect::DeclareAction(_)
                | Effect::DirectedAtSourceController
                | Effect::LockSelf
                | Effect::SpendMasterPhaseAction
                | Effect::RemoveCounter(_)
                | Effect::RemoveCountersX
                | Effect::HostBurnBlood(_)
                | Effect::BurnEdge
                | Effect::AttemptBlock => {}
                // Unlock-and-attempt while unlocked is legal (LSJ 20030605);
                // side-cost unlocks while unlocked are no-ops (rules-qa 48.7).
                Effect::UnlockHost
                    if self
                        .ability_user(source, ability, seat, actor)
                        .host
                        .is_some_and(|m| !st.minions[m.index()].locked) =>
                {
                    nil = true
                }
                Effect::UnlockActor if user().is_some_and(|m| !st.minions[m.index()].locked) => {
                    nil = true
                }
                Effect::UnlockTarget
                    if target_minion.is_some_and(|m| !st.minions[m.index()].locked) =>
                {
                    nil = true
                }
                Effect::RemoveAllSourceCounters if no_counters => nil = true,
                Effect::AddCounterIfHeldVampire(_) if matches!(source, AbilitySource::Card(id) if st.cards[id.index()].held_vampire.is_none()) => {
                    nil = true
                }
                Effect::AddVotes(_) if voter(user()) => nil = true,
                Effect::AddVotesX if voter(target_minion.or_else(user)) => nil = true,
                Effect::TargetVotesPerCounter if no_counters || voter(target_minion) => nil = true,
                Effect::TargetVotes(_) if voter(target_minion) => nil = true,
                // Stealth only applies when needed (ANK 20231031).
                Effect::RevealTopCard { stealth, .. }
                    if *stealth > 0
                        && self
                            .ability_user(source, ability, seat, actor)
                            .host
                            .is_some_and(|m| !self.stealth_needed(seat, m)) =>
                {
                    nil = true
                }
                _ => return false,
            }
        }
        nil
    }

    pub(crate) fn ability_mode(
        &self,
        source: AbilitySource,
        ability: u8,
    ) -> &'static cards::ModeDef {
        source.mode(&self.state, ability)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_terms_request(
        &self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        picked: &[u8],
        heap: Option<SeatId>,
    ) -> DecisionRequest {
        let seat = self.ability_user(source, ability, seat, user).seat;
        let options = match self.ability_mode(source, ability).terms {
            Some(Terms::RemoveFromAnyAsh { of }) => match heap {
                None => (!picked.is_empty())
                    .then_some(Choice::Pass)
                    .into_iter()
                    .chain(self.ash_heaps_with(of).into_iter().map(Choice::ChooseSeat))
                    .collect(),
                Some(s) => distinct(&self.state.seats[s.index()].ash, |c| of.matches(c))
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            },
            Some(Terms::RemoveFromPreyAsh { of }) => match heap {
                None => vec![Choice::Pass],
                Some(s) => distinct(&self.state.seats[s.index()].ash, |c| of.matches(c))
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            },
            Some(Terms::Discard { of, .. } | Terms::DiscardAny { of }) => {
                let any = matches!(
                    self.ability_mode(source, ability).terms,
                    Some(Terms::DiscardAny { .. })
                );
                (any && !picked.is_empty())
                    .then_some(Choice::Pass)
                    .into_iter()
                    .chain(
                        self.state
                            .hand_picks(seat, of)
                            .into_iter()
                            .filter(|i| !picked.contains(i))
                            .filter(|&i| {
                                let hand = &self.state.seats[seat.index()].hand;
                                !(0..i).any(|j| {
                                    !picked.contains(&j) && hand[j as usize] == hand[i as usize]
                                })
                            })
                            .map(Choice::Discard),
                    )
                    .collect()
            }
            Some(Terms::DiscardSameName(n)) => {
                let hand = &self.state.seats[seat.index()].hand;
                let first = picked.first().map(|&i| hand[i as usize]);
                (0..hand.len() as u8)
                    .filter(|i| !picked.contains(i))
                    .filter(|&i| {
                        let c = hand[i as usize];
                        first.map_or_else(
                            || hand.iter().filter(|&&d| d == c).count() >= n as usize,
                            |f| f == c,
                        )
                    })
                    .filter(|&i| {
                        !(0..i)
                            .any(|j| !picked.contains(&j) && hand[j as usize] == hand[i as usize])
                    })
                    .map(Choice::Discard)
                    .collect()
            }
            Some(Terms::Count { min, max }) => (min..=max).map(Choice::SetX).collect(),
            Some(Terms::XUnlockedHeld(h)) => {
                let host = self.ability_user(source, ability, seat, user).host;
                let held = host.map_or(0, |m| self.state.holds_unlocked(m, h));
                (1..=held).map(Choice::SetX).collect()
            }
            Some(Terms::XPool) => {
                let pool = self.state.seats[seat.index()].pool.clamp(0, u8::MAX as i32) as u8;
                (1..=pool).map(Choice::SetX).collect()
            }
            Some(Terms::XPoolUpTo(n)) => {
                let pool = self.state.seats[seat.index()].pool.clamp(0, u8::MAX as i32) as u8;
                (0..=pool.min(n)).map(Choice::SetX).collect()
            }
            // X=0 is a legal no-op (LSJ 20030502); cap leaves extra payable.
            Some(Terms::XBlood) => {
                let host = self.ability_user(source, ability, seat, user).host;
                let blood = host.map_or(0, |m| self.state.minions[m.index()].blood);
                let plus = self
                    .ability_mode(source, ability)
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::ActorBurnsBloodXPlus(n) => *n,
                        _ => 0,
                    })
                    .sum::<u8>();
                (0..=blood.saturating_sub(plus)).map(Choice::SetX).collect()
            }
            Some(Terms::CombatPlayedAshCard) => {
                let host = self.ability_user(source, ability, seat, user).host;
                self.combat_played_in_ash(seat, host.expect("host"))
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect()
            }
            Some(Terms::ActionCombatPlayedAshCard) => {
                let host = self.ability_user(source, ability, seat, user).host;
                self.played_in_ash(seat, host.expect("host"), true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect()
            }
            Some(Terms::XCounters) => {
                let n = self.state.cards[source.card().index()].counters;
                (1..=n).map(Choice::SetX).collect()
            }
            Some(Terms::XCountersAboveTargetCapacity) => {
                let n = self.state.cards[source.card().index()].counters;
                let cap = self.state.capacity_by(target.minion(), seat).unwrap_or(0);
                (cap + 1..=n).map(Choice::SetX).collect()
            }
            Some(Terms::XBloodToOneAboveIntercept) => (1..=self.stealth_to_one_above())
                .map(Choice::SetX)
                .collect(),
            Some(Terms::LifeFromTarget) => {
                let st = &self.state;
                let host = match source {
                    AbilitySource::Card(c) => st.cards[c.index()].bearer(),
                    AbilitySource::Vampire(m) => Some(m),
                }
                .expect("host");
                let t = target.minion();
                let room = st
                    .ally_body(host)
                    .map_or(0, |b| b.life.saturating_sub(st.minions[host.index()].blood));
                let max = room.min(st.minions[t.index()].blood);
                (1..=max).map(Choice::SetX).collect()
            }
            Some(Terms::InferiorDiscipline) => {
                let host = self.state.cards[source.card().index()].host.expect("host");
                self.state
                    .inferior_disciplines(host)
                    .into_iter()
                    .map(Choice::ChooseDiscipline)
                    .collect()
            }
            Some(Terms::AnyDiscipline) => {
                let host = self.state.cards[source.card().index()].host.expect("host");
                crate::state::disciplines()
                    .into_iter()
                    .filter(|d| self.state.discipline_level(host, d) < 2)
                    .map(Choice::ChooseDiscipline)
                    .collect()
            }
            Some(Terms::OwnAshVampire) => {
                let seat = self.ability_user(source, ability, seat, user).seat;
                distinct(&self.state.seats[seat.index()].ash_crypt, |_| true)
                    .into_iter()
                    .map(Choice::AshVampire)
                    .collect()
            }
            Some(Terms::AshCard) => distinct(&self.state.seats[seat.index()].ash, |_| true)
                .into_iter()
                .map(Choice::FindCard)
                .collect(),
            Some(Terms::DirectedHandCard) => {
                let t = self
                    .action
                    .as_ref()
                    .and_then(|a| a.directed_seat(&self.state))
                    .expect("directed action");
                distinct(&self.state.seats[t.index()].hand, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect()
            }
            Some(Terms::ActingHandCard(f)) => {
                let t = self.action.as_ref().expect("an action").seat;
                distinct(&self.state.seats[t.index()].hand, |c| f.matches(c))
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect()
            }
            Some(t @ Terms::VampireToHoldTarget { .. }) => self
                .vampires_to_hold(seat, Some(t), target)
                .into_iter()
                .map(Choice::ChooseMinion)
                .collect(),
            Some(Terms::EmployFromHand(f) | Terms::EmployFromHandIgnoring(f)) => {
                let ignore = matches!(
                    self.ability_mode(source, ability).terms,
                    Some(Terms::EmployFromHandIgnoring(_))
                );
                let m = self
                    .ability_user(source, ability, seat, user)
                    .actor
                    .expect("actor");
                self.employable_from_hand(seat, m, Some(f), ignore)
                    .into_iter()
                    .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                    .collect()
            }
            Some(Terms::EquipFromHand {
                filter,
                blood_share: false,
            }) => {
                let m = self
                    .ability_user(source, ability, seat, user)
                    .actor
                    .expect("actor");
                self.equippable_from_hand(seat, m, filter, false)
                    .into_iter()
                    .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                    .collect()
            }
            _ => unreachable!("ability terms without a choice"),
        };
        DecisionRequest::new(seat, WindowLabel::PlayTerms, options)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_terms_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        mut picked: Vec<u8>,
        resume: Box<Flow>,
        pick: u8,
    ) {
        picked.push(pick);
        let n = match self.ability_mode(source, ability).terms {
            Some(Terms::Discard { n, .. } | Terms::DiscardSameName(n)) => n,
            Some(Terms::DiscardAny { .. }) => u8::MAX,
            _ => unreachable!("ability terms without discards"),
        };
        if picked.len() < n as usize {
            self.flow = Flow::AbilityTerms {
                source,
                ability,
                target,
                seat,
                user,
                picked,
                heap: None,
                resume,
            };
            return;
        }
        self.ability_discards_done(source, ability, target, seat, user, picked, resume);
    }

    /// Removes a picked ash card from game immediately as cost is chosen.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_ash_removal_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        mut picked: Vec<u8>,
        heap: SeatId,
        resume: Box<Flow>,
        card: u16,
    ) {
        let s = &mut self.state.seats[heap.index()];
        let i = s
            .ash
            .iter()
            .position(|&c| c == card)
            .expect("card in the ash heap");
        let (card, copy) = s.ash.take(i);
        s.removed.put(card, copy);
        picked.push(heap.0);
        self.flow = Flow::AbilityTerms {
            source,
            ability,
            target,
            seat,
            user,
            picked,
            heap: None,
            resume,
        };
    }

    /// Resolves ability after discard or ash-removal terms are paid.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_discards_done(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        mut picked: Vec<u8>,
        resume: Box<Flow>,
    ) {
        if let Some(Terms::RemoveFromAnyAsh { .. } | Terms::RemoveFromPreyAsh { .. }) =
            self.ability_mode(source, ability).terms
        {
            self.flow = *resume;
            let x = picked.len() as u8;
            self.resolve_ability(source, ability, target, x, seat, user);
            return;
        }
        let seat = self.ability_user(source, ability, seat, user).seat;
        picked.sort_unstable_by(|a, b| b.cmp(a));
        let discarded = picked.len();
        let hand = &self.state.seats[seat.index()].hand;
        let same = picked
            .windows(2)
            .all(|w| hand[w[0] as usize] == hand[w[1] as usize]);
        let effects = self.ability_mode(source, ability).effects;
        let store = effects.contains(&Effect::StorePickedFromHand);
        let on_host = effects.contains(&Effect::StorePickedOnHost);
        // Swaps stored card to controller's hand (PIB 20150224) unreplaced.
        if effects.contains(&Effect::SwapPickedWithStored) {
            let on = source.card();
            let i = picked[0] as usize;
            let (c, copy) = self.state.seats[seat.index()].hand.take(i);
            let put_by = self.state.cards[on.index()].stored_owner;
            for (k, kc) in self.state.cards[on.index()].stored.take_all() {
                if let Some(o) = put_by.filter(|&o| o != seat && kc != crate::copies::CopyId::NONE)
                {
                    self.state.foreign.push((crate::copies::Untracked(kc), o));
                }
                self.state.seats[seat.index()].hand.put(k, kc);
            }
            self.state.cards[on.index()].stored.put(c, copy);
            // Stolen container returns own card to new controller (LSJ
            // 20001031, PIB 20121220), or another's to owner (LSJ 20001031).
            let owner = self
                .state
                .foreign
                .iter()
                .find(|(f, _)| f.0 == copy && copy != crate::copies::CopyId::NONE)
                .map_or(seat, |&(_, o)| o);
            self.state.cards[on.index()].stored_owner = Some(owner);
            self.flow = *resume;
            self.resolve_ability(source, ability, target, 0, seat, user);
            return;
        }
        for i in picked {
            let s = &mut self.state.seats[seat.index()];
            let (c, copy) = s.hand.take(i as usize);
            if store {
                let owner = self
                    .state
                    .foreign
                    .iter()
                    .find(|(f, _)| f.0 == copy && copy != crate::copies::CopyId::NONE)
                    .map_or(seat, |&(_, o)| o);
                self.state.cards[source.card().index()].stored.put(c, copy);
                self.state.cards[source.card().index()].stored_owner = Some(owner);
            } else if let (true, AbilitySource::Vampire(m)) = (on_host, source) {
                self.state.minions[m.index()].stored.0.put(c, copy);
            } else {
                s.to_ash(c, copy);
                if let Some(d) = s.phase_discards.as_mut() {
                    d.push(c);
                }
            }
        }
        // Cards stored as cost are still replaced (spec §1.9.1).
        self.replace(seat, discarded, None);
        self.flow = *resume;
        let x = match self.ability_mode(source, ability).terms {
            Some(Terms::DiscardAny { .. }) => discarded as u8,
            _ => same as u8,
        };
        self.resolve_ability(source, ability, target, x, seat, user);
    }

    pub(crate) fn vampires_to_hold(
        &self,
        seat: SeatId,
        terms: Option<Terms>,
        target: Target,
    ) -> Vec<MinionId> {
        let Some(Terms::VampireToHoldTarget { anyone, ready }) = terms else {
            unreachable!("not a move's terms: {terms:?}")
        };
        let st = &self.state;
        let c = &st.cards[target.card().index()];
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.present()
                    && (anyone || v.owner == seat)
                    && (!ready || v.ready())
                    && v.is_vampire()
                    && c.host != Some(m)
                    && st.can_hold(m, c.card, &[])
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_minion_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        resume: Flow,
        m: MinionId,
    ) {
        self.state.set_host(target.card(), m);
        let mut resume = resume;
        // Unlock-phase moves onto active player's vampire fire unlock
        // riders (rules-digest D10).
        if let Flow::Abilities { pending, .. } = &mut resume {
            let id = target.card();
            let at = HookAt::of(self.state.active);
            let due = self
                .fired_riders(Hook::UnlockPhase, &at)
                .into_iter()
                .chain(self.fired_riders(Hook::UnlockPhaseEnd, &at))
                .any(|(c, _)| c == id);
            if due && !pending.contains(&Pending::Rider(id)) {
                pending.push(Pending::Rider(id));
            }
        }
        self.flow = resume;
        self.resolve_ability(source, ability, target, 0, seat, user);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_card_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        resume: Flow,
        card: u16,
    ) {
        match self.ability_mode(source, ability).terms {
            Some(Terms::AshCard) => {
                let seat = self.ability_user(source, ability, seat, user).seat;
                let s = &mut self.state.seats[seat.index()];
                let i = s
                    .ash
                    .iter()
                    .position(|&c| c == card)
                    .expect("card in the ash heap");
                let (card, copy) = s.ash.take(i);
                s.library.put_at(0, card, copy);
            }
            Some(Terms::CombatPlayedAshCard) => {
                let u = self.ability_user(source, ability, seat, user);
                let host = u.host.expect("host");
                let a = self.action.as_mut().expect("the action of the combat");
                let ash = &mut self.state.seats[u.seat.index()].ash;
                let i = ash
                    .pairs()
                    .position(|p| {
                        p.0 == card
                            && a.combat_played
                                .iter()
                                .any(|&(m, c, k)| (m, c, k) == (host, p.0, p.1))
                    })
                    .expect("a card played in the combat");
                let (card, copy) = ash.take(i);
                self.state.seats[u.seat.index()].hand.put(card, copy);
                a.combat_played.retain(|&(m, ..)| m != host);
            }
            Some(Terms::ActionCombatPlayedAshCard) => {
                let u = self.ability_user(source, ability, seat, user);
                let host = u.host.expect("host");
                let a = self.action.as_ref().expect("the action just resolved");
                let ash = &mut self.state.seats[u.seat.index()].ash;
                let i = ash
                    .pairs()
                    .position(|p| p.0 == card && a.action_combat_played.contains(&(host, p.0, p.1)))
                    .expect("a card played in the action");
                let (card, copy) = ash.take(i);
                self.state.seats[u.seat.index()].library.put(card, copy);
            }
            Some(Terms::DirectedHandCard) => {
                let t = self
                    .action
                    .as_ref()
                    .and_then(|a| a.directed_seat(&self.state))
                    .expect("directed action");
                let s = &mut self.state.seats[t.index()];
                let i = s
                    .hand
                    .iter()
                    .position(|&c| c == card)
                    .expect("card in hand");
                let (_, copy) = s.hand.take(i);
                s.to_ash(card, copy);
                self.replace(t, 1, None);
            }
            Some(Terms::ActingHandCard(_)) => {
                let t = self.action.as_ref().expect("an action").seat;
                let s = &mut self.state.seats[t.index()];
                let i = s
                    .hand
                    .iter()
                    .position(|&c| c == card)
                    .expect("card in hand");
                let (_, copy) = s.hand.take(i);
                s.to_ash(card, copy);
                self.replace(t, 1, None);
            }
            Some(Terms::OwnAshVampire) => {
                let seat = self.ability_user(source, ability, seat, user).seat;
                let s = &mut self.state.seats[seat.index()];
                let i = s
                    .ash_crypt
                    .iter()
                    .position(|&c| c == card)
                    .expect("a vampire in the ash heap");
                let (card, copy) = s.ash_crypt.take(i);
                s.unmark_burned(copy);
                s.crypt.put(card, copy);
            }
            other => unreachable!("no card terms: {other:?}"),
        }
        self.flow = resume;
        self.resolve_ability(source, ability, target, 0, seat, user);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_discipline_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        resume: Flow,
        discipline: &'static str,
    ) {
        self.state.cards[source.card().index()].discipline = Some(discipline);
        self.flow = resume;
        self.resolve_ability(source, ability, target, 0, seat, user);
    }

    /// Moves first named vampire to uncontrolled and shuffles crypt.
    pub(crate) fn crypt_named_to_uncontrolled(&mut self, s: SeatId, name: &str) {
        let seat = &mut self.state.seats[s.index()];
        if let Some(k) = seat
            .crypt
            .iter()
            .position(|&c| crate::crypt::CRYPT[c as usize].name == name)
        {
            let (card, copy) = seat.crypt.take(k);
            seat.uncontrolled.push(crate::state::UncontrolledSlot {
                card,
                copy: crate::copies::Untracked(copy),
                counters: 0,
                banished: None,
            });
            self.reveal(s, card, true);
        }
        self.shuffle_crypt(s);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_employ_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        resume: Flow,
        named: (u16, u8),
    ) {
        self.flow = resume;
        self.resolve_ability_with(source, ability, target, 0, Some(named), seat, user);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ability_count_apply(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        seat: SeatId,
        user: Option<MinionId>,
        resume: Flow,
        x: u8,
    ) {
        self.flow = resume;
        self.resolve_ability(source, ability, target, x, seat, user);
    }

    /// Resolves an in-play ability; returns true if flow moved on.
    pub(crate) fn resolve_ability(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        x: u8,
        seat: SeatId,
        user: Option<MinionId>,
    ) -> bool {
        self.resolve_ability_with(source, ability, target, x, None, seat, user)
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_ability_with(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        x: u8,
        named: Option<(u16, u8)>,
        seat: SeatId,
        user: Option<MinionId>,
    ) -> bool {
        // Hunting-ground canceler asked per use, not a blank
        // (LSJ 20030819).
        if let Some((klaus_seat, klaus)) = self.hunting_ground_canceler(source) {
            self.interrupts.push(Interrupt::MayCancelHuntingGround {
                seat: klaus_seat,
                minion: klaus,
                card: source.card(),
                ability,
                target,
                x,
                user_seat: seat,
                user,
            });
            return false;
        }
        self.caused(Cause::Effect(source.into()), |e| {
            e.resolve_ability_now(source, ability, target, x, named, seat, user)
        })
    }

    /// Applies weapon `w`'s printed strike at +`n` damage (RTR 19970630);
    /// clears `toll_due` when a strike card already paid it.
    pub(crate) fn weapon_strike_plus(&mut self, m: MinionId, w: CardId, n: u8, card: bool) {
        let (ai, _) = cards::weapon_damage_strike(self.state.cards[w.index()].card)
            .expect("a weapon's strike");
        let seat = self.state.minions[m.index()].owner;
        self.resolve_ability_now(
            AbilitySource::Card(w),
            ai as u8,
            Target::None,
            0,
            None,
            seat,
            Some(m),
        );
        let cb = self.combat.as_mut().expect("combat context");
        let i = cb.side_of_minion(m).expect("combatant");
        cb.sides[i].raise_strike(n);
        if card {
            cb.sides[i].toll_due = false;
        }
    }

    pub(crate) fn in_play_tags(&self, source: AbilitySource) -> &'static [&'static str] {
        match source {
            AbilitySource::Card(c) => {
                let card = &self.state.cards[c.index()];
                LIBRARY[card.card as usize]
                    .modes
                    .get(cards::library_mode(card.card, card.mode as usize))
                    .map_or(&[], |m| m.tags)
            }
            AbilitySource::Vampire(_) => &[],
        }
    }

    pub(crate) fn resolve_cleared_ability(
        &mut self,
        card: CardId,
        ability: u8,
        target: Target,
        x: u8,
        seat: SeatId,
        user: Option<MinionId>,
    ) {
        let source = AbilitySource::Card(card);
        self.caused(Cause::Effect(source.into()), |e| {
            e.resolve_ability_now(source, ability, target, x, None, seat, user)
        });
    }

    /// Marks a canceled hunting-ground use as spent.
    pub(crate) fn spend_canceled_ability(
        &mut self,
        card: CardId,
        ability: u8,
        seat: SeatId,
        user: Option<MinionId>,
    ) {
        let source = AbilitySource::Card(card);
        let actor = self.ability_user(source, ability, seat, user).actor;
        self.spend_use(source, ability, actor, seat);
    }

    fn spend_use(
        &mut self,
        source: AbilitySource,
        ability: u8,
        actor: Option<MinionId>,
        seat: SeatId,
    ) {
        let mode = self.ability_mode(source, ability);
        self.mark_limit(mode.limit, source, ability, actor, seat);
        let per_phase = mode.limit == Some(Limit::PerPhaseEach)
            || (mode.windows.iter().any(|w| w.is_phase())
                && !mode.effects.contains(&Effect::SpendMasterPhaseAction));
        if per_phase && mode.limit != Some(Limit::PerPhaseEachTarget) {
            self.state
                .phase_uses
                .push(phase_key(source, ability, mode.limit));
        }
    }

    fn hunting_ground_canceler(&self, source: AbilitySource) -> Option<(SeatId, MinionId)> {
        let AbilitySource::Card(c) = source else {
            return None;
        };
        let st = &self.state;
        if !LIBRARY[st.cards[c.index()].card as usize]
            .labels
            .contains(&crate::library::Label::HuntingGround)
            || !st.printed_in_play(cards::Stat::CancelsPreyHuntingGround)
        {
            return None;
        }
        let owner = st.card_controller(c);
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .find(|&k| {
                let o = st.minions[k.index()].owner;
                st.minions[k.index()].present()
                    && o != owner
                    && st.prey(o) == owner
                    && st.printed_mod(k, cards::Stat::CancelsPreyHuntingGround, Default::default())
                        > 0
            })
            .map(|k| (st.minions[k.index()].owner, k))
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_ability_now(
        &mut self,
        source: AbilitySource,
        ability: u8,
        target: Target,
        x: u8,
        named: Option<(u16, u8)>,
        seat: SeatId,
        user: Option<MinionId>,
    ) -> bool {
        let mode = self.ability_mode(source, ability);
        let AbilityUser { seat, host, actor } = self.ability_user(source, ability, seat, user);
        // Vampire abilities use u16::MAX sentinel for library card.
        let card = match source {
            AbilitySource::Vampire(_) => u16::MAX,
            AbilitySource::Card(id) => self.state.cards[id.index()].card,
        };
        let ctx = PlayCtx {
            named,
            ..PlayCtx::new(seat, card, ability, actor, target, x)
        };
        self.spend_use(source, ability, actor, seat);
        if let (Some(Limit::PerPhaseEachTarget), Target::Minion(t)) =
            (self.ability_mode(source, ability).limit, target)
        {
            self.state.phase_uses_on.0.push((source, t));
        }
        // Weapon ability marks weapon used this round (rules-qa 124.122).
        if let (AbilitySource::Card(id), Some(c)) = (source, self.combat.as_mut()) {
            let weapon = cards::is_weapon(card) || cards::becomes_weapon(card);
            let bearer = self.state.cards[id.index()].host;
            if let Some(i) = bearer.filter(|_| weapon).and_then(|h| c.side_of_minion(h)) {
                if !c.sides[i].used_weapons.contains(&id) {
                    c.sides[i].used_weapons.push(id);
                }
                c.weapon_uses.push(id);
            }
        }
        if let Some(m) = actor.or(host).filter(|_| cards::gives_press(mode.effects)) {
            let tax = self.state.press_tax(m);
            if tax > 0 && self.paying(|e| e.state.burn_blood_or_life(m, tax)) {
                self.lifeless(m);
            }
        }
        if let (AbilitySource::Card(_), Some(m)) = (source, actor.or(host)) {
            let toll = self.intercept_toll(card, ability);
            if toll > 0 && self.paying(|e| e.state.burn_blood_or_life(m, toll)) {
                self.lifeless(m);
            }
        }
        if mode
            .requires
            .contains(&Requirement::HostNameUnusedThisAction)
        {
            if let (Some(h), Some(a)) = (host, self.action.as_mut()) {
                a.named_uses.push((h, card));
            }
        }
        let mut moved = false;
        for e in mode.effects {
            if self.state.living() <= 1 {
                break;
            }
            // Skip effects a target was immune to when played (LSJ 20031223).
            if let AbilitySource::Card(c) = source {
                if self
                    .state
                    .spares(*self.state.cards[c.index()].copy, target, *e)
                {
                    continue;
                }
            }
            let e = &self.state.tempered_prevention(source, *e);
            match *e {
                Effect::SpendMasterPhaseAction => self.state.spend_mpa(ctx.seat),
                Effect::TakeControlOfSourceUnlessKept => {
                    let id = source.card();
                    self.interrupts.push(Interrupt::MayDiscardToKeep {
                        seat: self.state.card_controller(id),
                        card: id,
                        taker: ctx.seat,
                    });
                }
                Effect::HostBurnBloodPlayedCost => {}
                Effect::HostCounter(k) => {
                    self.state.add_minion_counter(host.expect("host"), k);
                }
                // Pre-action wake before action declares (rules-qa 96.4).
                Effect::Wake if self.action.is_none() => {
                    self.state
                        .pre_woken
                        .push(actor.or(host).expect("waking minion"));
                }
                Effect::BurnSelf => self.burn_card_in_play(source.card()),
                Effect::HostCannotBlockThisAction => {
                    let h = self.state.cards[source.card().index()].host;
                    if let (Some(h), Some(a)) = (h, self.action.as_mut()) {
                        a.barred_blockers.push(h);
                    }
                }
                Effect::BurnChosenCard => {
                    let chosen = self.state.cards[source.card().index()].chosen_card.0;
                    if let Some(e) = chosen.filter(|e| self.state.cards[e.index()].in_play) {
                        self.burn_card_in_play(e);
                    }
                }
                Effect::BurnChosenMinion => {
                    let chosen = self.state.cards[source.card().index()]
                        .chosen
                        .first()
                        .copied();
                    if let Some(m) = chosen.filter(|m| self.state.minions[m.index()].in_play) {
                        self.burn_minion(m);
                    }
                }
                Effect::LockSelf => self.lock_card(source.card()),
                // Put into play directly, not played (ANK 20200320; D2).
                Effect::SearchDisciplineMaster {
                    to_target,
                    library_only,
                } => {
                    let minion = if to_target {
                        match target {
                            Target::Minion(t) => Some(t),
                            _ => None,
                        }
                    } else {
                        Some(host.expect("host"))
                    };
                    if let Some(minion) = minion {
                        self.interrupts.push(Interrupt::DisciplineSearch {
                            seat: ctx.seat,
                            minion,
                            named: &[],
                            left: 1,
                            entering: false,
                            hand_or_burn: false,
                            no_hand: !library_only,
                            library_only,
                            by_card: true,
                        });
                    }
                }
                Effect::BurnSourceIfBlocked => {
                    if let Some(a) = self.action.as_mut() {
                        a.burn_if_blocked.push(source.card());
                    }
                }
                Effect::LeaveIncapacitated => self.recover(host.expect("an imbued host")),
                Effect::WeaponStrikePlus(n) => {
                    self.weapon_strike_plus(host.expect("a bearer"), target.card(), n, false);
                }
                Effect::FailsIntoCombatWithHost => self.fail_into_combat(host.expect("host")),
                Effect::MayCancelCombat => {
                    self.interrupts.push(Interrupt::MayCancelCombat {
                        seat,
                        minion: host.expect("host"),
                        blood: 0,
                        unlock: false,
                        burn: None,
                    });
                }
                Effect::DamageOpponentByStrength => {
                    let h = host.expect("host");
                    let hit = self.combat.as_ref().and_then(|c| {
                        let i = c.side_of_minion(h)?;
                        Some((
                            c.sides[1 - i].minion,
                            c.strength_now(&self.state, self.action.as_ref(), 1 - i),
                        ))
                    });
                    if let Some((o, n)) = hit {
                        self.damage_out_of_combat(o, n, false);
                    }
                }
                Effect::LookAtLibraryTop { of, n } => match of {
                    cards::LibraryOf::Own => self.look_library_top(seat, seat, n),
                    cards::LibraryOf::Prey => self.look_library_top(seat, self.state.prey(seat), n),
                    cards::LibraryOf::Active => self.look_library_top(seat, self.state.active, n),
                    cards::LibraryOf::Any => {
                        for s in self.state.clockwise_from(seat) {
                            self.look_library_top(seat, s, n);
                        }
                    }
                },
                Effect::LookAtTargetLibraryTop(n) => {
                    if let Target::Seat(t) = target {
                        self.look_library_top(seat, t, n);
                    }
                }
                Effect::ShuffleLibraryTop(n) => {
                    self.shuffle_library_top(seat, n as usize);
                }
                Effect::LookAtPreyUncontrolled => {
                    let of = self.state.prey(seat);
                    self.interrupts.push(Interrupt::LookPreySlot { seat, of });
                }
                Effect::LookAtTargetSeatUncontrolled => {
                    if let Target::Seat(of) = target {
                        self.interrupts.push(Interrupt::LookPreySlot { seat, of });
                    }
                }
                // Save former bearer in `by` so card tracks its controller.
                Effect::BecomeOnOpposing => {
                    let (w, h) = (source.card(), host.expect("host"));
                    let opp = self.combat.as_ref().and_then(|c| c.opponent_of(h));
                    if let Some(o) = opp {
                        let controller = self.state.card_controller(w);
                        if self.state.no_equipment(o) {
                            self.burn_card_in_play(w);
                        } else {
                            self.become_on(w, o);
                            let c = &mut self.state.cards[w.index()];
                            c.by = Some(h);
                            c.controller = controller;
                        }
                    }
                }
                Effect::MoveSelfToTarget => {
                    if self.state.minions[target.minion().index()].present() {
                        self.move_source_card(source.card(), target.minion());
                    }
                }
                Effect::MayBottomLookedForBlood(n) => {
                    let minion = host.expect("the looking vampire");
                    self.interrupts
                        .push(crate::draws::Interrupt::MayBottomLooked { seat, minion, n });
                }
                Effect::MayBurnLookedMaster(n) => {
                    let card = source.card();
                    self.interrupts
                        .push(crate::draws::Interrupt::MayBurnLookedMaster { seat, card, n });
                }
                Effect::MayLockToDiscardLooked => {
                    if let Some(of) = self.action.as_ref().and_then(|a| a.bleed_target) {
                        let card = source.card();
                        self.interrupts
                            .push(crate::draws::Interrupt::MayLockToDiscardLooked {
                                seat,
                                card,
                                of,
                            });
                    }
                }
                Effect::GainConviction { library } => {
                    let minion = host.expect("an imbued host");
                    self.interrupts
                        .push(crate::draws::Interrupt::GainConviction {
                            seat: self.state.minions[minion.index()].owner,
                            minion,
                            library,
                        });
                }
                Effect::BurnTargetConviction(n) => {
                    if let Target::Minion(minion) = target {
                        self.interrupts
                            .push(crate::draws::Interrupt::BurnConvictions {
                                seat: self.state.minions[minion.index()].owner,
                                minion,
                                n,
                            });
                    }
                }
                Effect::BurnConviction(n) => {
                    let minion = host.expect("an imbued host");
                    self.interrupts
                        .push(crate::draws::Interrupt::BurnConvictions {
                            seat: self.state.minions[minion.index()].owner,
                            minion,
                            n,
                        });
                }
                Effect::HuntStealthUntilUnlock(n) => {
                    self.state.seats[seat.index()].timed.add(
                        TimedStat::HuntStealth,
                        Expiry::UnlockPhase,
                        n as i8,
                    );
                }
                Effect::AddCounter(n) => self.state.cards[source.card().index()].counters += n,
                Effect::AddCounterIfHeldVampire(n) => {
                    let c = &mut self.state.cards[source.card().index()];
                    if c.held_vampire.is_some() {
                        c.counters += n;
                    }
                }
                Effect::BurnSelfAtCounters(n) => {
                    if self.state.cards[source.card().index()].counters >= n {
                        self.burn_card_in_play(source.card());
                    }
                }
                Effect::StandInIfBlocked => {
                    if let (Some(h), Some(a)) = (host, self.action.as_mut()) {
                        a.stand_in = Some(h);
                    }
                }
                Effect::SlaveTakesCombat => {
                    if let (AbilitySource::Vampire(m), Some(a)) = (source, self.action.as_mut()) {
                        a.slave = Some(m);
                    }
                }
                Effect::SearchMageAlly => {
                    if let AbilitySource::Vampire(m) = source {
                        self.interrupts.push(Interrupt::AllySearch {
                            seat: ctx.seat,
                            minion: m,
                            recruit: false,
                        });
                    }
                }
                Effect::CounterToTarget(clan) => {
                    if let Target::Minion(t) = target {
                        let c = &mut self.state.cards[source.card().index()];
                        if c.counters > 0 {
                            c.counters -= 1;
                            self.state.minions[t.index()].nightmare += 1;
                        }
                        if self.state.cards[source.card().index()].counters == 0 {
                            self.nightmares_end(source.card(), clan);
                        }
                    }
                }
                Effect::MarkTargetCardThisTurn => {
                    if let Target::Card(c) = target {
                        let turn = self.state.turn;
                        let marks = &mut self.state.marked_cards.0;
                        marks.retain(|&(_, _, t)| t == turn);
                        marks.push((source.card(), c, turn));
                    }
                }
                Effect::HealAggravatedForBlood(k) => {
                    let m = host.expect("a host vampire");
                    let blood = self.state.minions[m.index()].blood;
                    if let Some(s) = self
                        .combat
                        .as_mut()
                        .and_then(|c| c.side_of_minion(m).map(|i| &mut c.sides[i]))
                        .filter(|s| s.pending.aggravated > 0)
                    {
                        let costly = s.pending.aggravated <= s.costly_aggravated;
                        let cost = if costly { k * s.mend_cost.max(1) } else { k };
                        if blood >= cost {
                            s.pending.aggravated -= 1;
                            s.healed += 1;
                            if costly {
                                s.costly_aggravated -= 1;
                            }
                            self.state.burn_blood(m, cost);
                        }
                    }
                }
                // Prey resolved live so an oust shifts it (ANK 20230103).
                Effect::RemoveNamedFromPreyAsh { copies, pool } => {
                    let c = source.card();
                    let me = self.state.card_controller(c);
                    let prey = self.state.prey(me);
                    let mut removed = 0;
                    if let Some(named) = self.state.cards[c.index()].named.0 {
                        while removed < copies {
                            let ps = &mut self.state.seats[prey.index()];
                            let Some(i) = ps.ash.iter().position(|&x| x == named) else {
                                break;
                            };
                            let (card, copy) = ps.ash.take(i);
                            ps.removed.put(card, copy);
                            removed += 1;
                        }
                    } else if let Some(named_crypt) = self.state.cards[c.index()].chosen_crypt {
                        let name = crate::crypt::CRYPT[named_crypt as usize].name;
                        while removed < copies {
                            let ps = &mut self.state.seats[prey.index()];
                            let Some(i) = ps
                                .ash_crypt
                                .iter()
                                .position(|&x| crate::crypt::CRYPT[x as usize].name == name)
                            else {
                                break;
                            };
                            let (card, copy) = ps.ash_crypt.take(i);
                            ps.removed_crypt.put(card, copy);
                            removed += 1;
                        }
                    }
                    if removed == copies {
                        let mut loss = vec![0; self.state.seats.len()];
                        loss[prey.index()] = pool as i32;
                        self.burn_pool_batch(&loss);
                    }
                }
                Effect::BloodPerHostage => {
                    let n = self
                        .state
                        .minions
                        .iter()
                        .filter(|m| m.in_play && m.hostage > 0)
                        .count();
                    if let Target::Minion(t) = target {
                        if self.state.minions[t.index()].present() {
                            self.state.gain_blood(t, n.min(u8::MAX as usize) as u8);
                        }
                    }
                }
                Effect::BurnTargetHostages => {
                    if let Target::Minion(t) = target {
                        self.state.minions[t.index()].hostage = 0;
                    }
                }
                Effect::HostLeavesTorpor => {
                    if let Some(h) = host {
                        if self.state.minions[h.index()].present()
                            && self.state.minions[h.index()].in_torpor
                        {
                            self.leave_torpor(h);
                        }
                    }
                }
                Effect::ShuffleHostIntoLibrary => {
                    if let Some(h) = host {
                        self.shuffle_ally_into_library(h);
                    }
                }
                Effect::ShuffleSelfIntoLibrary => self.shuffle_into_library(source.card()),
                // Checks card's printed Disciplines (rules-digest D29).
                Effect::LookTopRevealIfNoDisciplineMayPeek => {
                    if let Target::Seat(of) = target {
                        self.look_library_top(ctx.seat, of, 1);
                        let top = self.state.seats[of.index()].library.last().copied();
                        if let Some(top) =
                            top.filter(|&c| LIBRARY[c as usize].disciplines.is_empty())
                        {
                            self.reveal(of, top, false);
                            if let Some(h) = host {
                                self.interrupts.push(Interrupt::MayBurnBloodToPeek {
                                    seat: ctx.seat,
                                    minion: h,
                                    of,
                                });
                            }
                        }
                    }
                }
                Effect::DamageActingNow(n) => {
                    if let Some(a) = self.action.as_ref().map(|a| a.acting) {
                        if self.state.minions[a.index()].present() {
                            self.damage_out_of_combat_preventable(a, n, false);
                        }
                    }
                }
                Effect::UnpreventableDamageActingNow(n) => {
                    if let Some(a) = self.action.as_ref().map(|a| a.acting) {
                        if self.state.minions[a.index()].present() {
                            self.damage_out_of_combat(a, n, false);
                        }
                    }
                }
                Effect::ActionEquipmentToTarget => {
                    let got = self
                        .action
                        .as_ref()
                        .map(|a| a.gotten_equipment(&self.state))
                        .unwrap_or_default();
                    for c in got {
                        self.move_card_onto(c, target.minion());
                    }
                }
                Effect::GivePoolToTargetController(n) => {
                    let to = self.state.minions[target.minion().index()].owner;
                    let moved = self.pay_pool_for_ability(ctx.seat, n as i32);
                    self.state.gain_pool(to, n as i32);
                    if self.state.seats[ctx.seat.index()].ousted {
                        return moved;
                    }
                }
                Effect::PayPoolToCardController(n) => {
                    let to = self.state.card_controller(source.card());
                    let moved = self.pay_pool_for_ability(ctx.seat, n as i32);
                    self.state.gain_pool(to, n as i32);
                    if self.state.seats[ctx.seat.index()].ousted {
                        return moved;
                    }
                }
                Effect::ReorderTopOfLibrary { n, may_bottom } => {
                    let total = (n as usize).min(self.state.seats[ctx.seat.index()].library.len());
                    if total > 1 {
                        self.interrupts.push(Interrupt::Reorder {
                            seat: ctx.seat,
                            total: total as u8,
                            placed: 0,
                        });
                    }
                    if may_bottom && total > 0 {
                        self.interrupts.push(Interrupt::MayBottomTop {
                            seat: ctx.seat,
                            card: source.card(),
                            n: total as u8,
                        });
                    }
                }
                Effect::OwnClanBurnsBlood(clan) => {
                    self.interrupts.push(Interrupt::MinionOf {
                        seat: ctx.seat,
                        of: ctx.seat,
                        purpose: crate::draws::MinionPurpose::BurnBloodOfClan(clan),
                    });
                }
                // Self-oust stops remaining effects, combat, or votes
                // (LSJ 20081105), and passes turn if active.
                Effect::PayPool(n) => {
                    let moved = self.pay_pool_for_ability(ctx.seat, n as i32);
                    if self.state.seats[ctx.seat.index()].ousted {
                        return moved;
                    }
                }
                Effect::ExchangeForAnarchCard => {
                    self.interrupts.push(Interrupt::ExchangeAnarch {
                        seat: ctx.seat,
                        ash: None,
                    });
                }
                Effect::UnlockActingIfSuccessful(clan) => {
                    if let Some(a) = self.action.as_mut() {
                        a.unlock_if_successful = Some(clan);
                    }
                }
                Effect::BloodToChosen(n) => {
                    if let Some(&m) = self.state.cards[source.card().index()].chosen.first() {
                        if self.state.minions[m.index()].present() {
                            self.state.gain_blood(m, n);
                        }
                    }
                }
                Effect::ChosenBurnsBlood(n) => {
                    if let Some(&m) = self.state.cards[source.card().index()].chosen.first() {
                        if self.state.minions[m.index()].present()
                            && self.state.burn_blood_or_life(m, n)
                        {
                            self.burn_minion(m);
                        }
                    }
                }
                Effect::GiveToPrey => {
                    let prey = self.state.prey(ctx.seat);
                    self.give_card_control(source.card(), prey);
                }
                Effect::UserTakesThisCard => self.give_location(source.card(), ctx.seat),
                // Host is out of play, bounded by capacity (RTR 20000501).
                Effect::OutOfPlayHostGainsBlood(n) => {
                    if let Some(h) = self.state.cards[source.card().index()].host {
                        let cap = self.state.capacity_of(h).unwrap_or(u8::MAX);
                        let v = &self.state.minions[h.index()];
                        let b = (v.blood + n).min(cap.max(v.blood));
                        self.state.set_blood(h, b);
                    }
                }
                Effect::ReturnHost { unlocked } => {
                    let id = source.card();
                    if let Some(h) = self.state.cards[id.index()].host {
                        self.ascend(h, id, unlocked);
                    }
                }
                Effect::LockPreyVampires(n) => {
                    let prey = self.state.prey(ctx.seat);
                    for _ in 0..n {
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: ctx.seat,
                            of: prey,
                            purpose: crate::draws::MinionPurpose::LockVampire,
                        });
                    }
                }
                Effect::BloodToCard(n) => {
                    let t = target.minion();
                    let moved = n.min(self.state.minions[t.index()].blood);
                    self.state.lose_blood(t, moved);
                    self.state.cards[source.card().index()].counters += moved;
                }
                Effect::RemoveUncontrolledTarget => {
                    if let Target::Uncontrolled(i) = target {
                        self.remove_uncontrolled(ctx.seat, i as usize);
                    }
                }
                Effect::CountersToUncontrolledTarget => {
                    let Target::Uncontrolled(i) = target else {
                        unreachable!("counters to the uncontrolled region without a slot");
                    };
                    let n = std::mem::take(&mut self.state.cards[source.card().index()].counters);
                    self.state.add_uncontrolled_blood(ctx.seat, i as usize, n);
                }
                Effect::CountersXToUncontrolledTarget => {
                    let Target::Uncontrolled(i) = target else {
                        unreachable!("counters to the uncontrolled region without a slot");
                    };
                    let c = &mut self.state.cards[source.card().index()];
                    let n = ctx.x.min(c.counters);
                    c.counters -= n;
                    self.state.add_uncontrolled_blood(ctx.seat, i as usize, n);
                }
                Effect::DrawCryptThenRemove => {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    if let Some((card, copy)) = seat.crypt.take_top() {
                        seat.uncontrolled.push(crate::state::UncontrolledSlot {
                            card,
                            copy: crate::copies::Untracked(copy),
                            counters: 0,
                            banished: None,
                        });
                    }
                    self.interrupts
                        .push(crate::draws::Interrupt::RemoveUncontrolled { seat: ctx.seat });
                }
                Effect::TakeControlOfHost => {
                    if let Some(h) = self.state.cards[source.card().index()].host {
                        if self.state.minions[h.index()].present() {
                            self.effect_unlock(h);
                            self.take_control(
                                h,
                                ctx.seat,
                                crate::control::ControlTerm::UntilEndOfTurn,
                            );
                        }
                    }
                }
                Effect::YawpCourtCombat => {
                    let m = actor.expect("the Sabbat vampire");
                    // Pay political action cost before locking (LSJ 20080201).
                    let paid = self.pay_political_cost_now();
                    self.lock_card(source.card());
                    self.state.minions[m.index()].locked = true;
                    if let Some(acting) = self.action.as_ref().map(|a| a.acting).filter(|_| paid) {
                        if self.state.minions[acting.index()].ready()
                            && self.state.minions[m.index()].ready()
                        {
                            self.start_combat(acting, m);
                            self.combat.as_mut().expect("combat").yawp = Some((m, source.card()));
                            return true;
                        }
                    }
                }
                Effect::TargetEntersCombatWithActing => {
                    let t = target.minion();
                    if let Some(acting) = self.action.as_ref().map(|a| a.acting) {
                        let ready = |m: MinionId| {
                            self.state.minions[m.index()].ready()
                                && !self.state.barred_from_new_combat(m)
                        };
                        if ready(acting) && ready(t) && !self.state.sworn_apart(acting, t) {
                            if let Some(a) = self.action.as_mut() {
                                a.drop_continuations();
                            }
                            self.start_combat_after_resolution(acting, t);
                            if let Some(c) = self.combat.as_mut() {
                                c.sides[0].no_strike_round = Some(1);
                            }
                            return true;
                        }
                    }
                }
                // Joins combat after resolution against clanmate's last foe
                // (ANK 20221202, ANK 20180928-2).
                Effect::MayJoinCombat(clan) => {
                    let h = host.expect("host");
                    if let Some(pair) = self.action.as_ref().and_then(|a| a.last_combat) {
                        if let Some(i) = (0..2).find(|&i| {
                            let m = pair[i];
                            m != h
                                && self.state.minions[m.index()].owner == ctx.seat
                                && self.state.minions[m.index()].clan() == Some(clan)
                        }) {
                            let opposing = pair[1 - i];
                            let ready = |m: MinionId| {
                                self.state.minions[m.index()].ready()
                                    && !self.state.barred_from_new_combat(m)
                            };
                            if ready(h) && ready(opposing) && !self.state.sworn_apart(h, opposing) {
                                if let Some(a) = self.action.as_mut() {
                                    a.drop_continuations();
                                }
                                let (x, y) = if i == 0 { (h, opposing) } else { (opposing, h) };
                                self.start_combat_after_resolution(x, y);
                                return true;
                            }
                        }
                    }
                }
                Effect::EnterCombatWithActing => {
                    let h = host.expect("host");
                    if let Some(acting) = self.action.as_ref().map(|a| a.acting) {
                        if self.state.minions[acting.index()].ready()
                            && self.state.minions[h.index()].ready()
                        {
                            self.start_combat_after_resolution(acting, h);
                            return true;
                        }
                    }
                }
                Effect::ChooseTargetThisTurn => {
                    let h = host.expect("host");
                    self.state
                        .chosen_this_turn
                        .push((ctx.seat, h, target.minion()));
                }
                Effect::HostBloodToUncontrolledTarget(n) => {
                    let h = host.expect("host");
                    if let Target::Uncontrolled(i) = target {
                        let give = n.min(self.state.minions[h.index()].blood);
                        self.state.lose_blood(h, give);
                        self.state
                            .add_uncontrolled_blood(ctx.seat, i as usize, give);
                    }
                }
                Effect::HostBloodToTarget(n) => {
                    let (h, t) = (host.expect("host"), target.minion());
                    let give = n.min(self.state.minions[h.index()].blood);
                    let was = self.state.minions[t.index()].blood;
                    // Ally life caps transfer; vampire excess drains.
                    let ally = self.state.minions[t.index()].is_ally();
                    let now = if ally {
                        self.state.cap_starting(t, was.saturating_add(give))
                    } else {
                        was.saturating_add(give)
                    };
                    self.state.set_blood(t, now);
                    let moved = if !ally || self.state.cannot_gain_blood(t) {
                        give
                    } else {
                        now - was
                    };
                    self.state.lose_blood(h, moved);
                }
                // Excess blood drains when state settles.
                Effect::TargetBloodToHost(n) => {
                    let (h, t) = (host.expect("host"), target.minion());
                    let give = n.min(self.state.minions[t.index()].blood);
                    let b = self.state.minions[h.index()].blood.saturating_add(give);
                    self.state.set_blood(h, b);
                    self.state.lose_blood(t, give);
                    let v = &self.state.minions[t.index()];
                    if v.is_ally() && v.blood == 0 {
                        self.lifeless(t);
                    }
                }
                Effect::HandSizeBonusUntilEndOfTurn(n) => {
                    self.state.seats[ctx.seat.index()].timed.add(
                        TimedStat::HandSize,
                        Expiry::EndOfTurn,
                        n as i8,
                    );
                    self.draw_up(ctx.seat);
                }
                Effect::HandSizePerActiveReadyMinions => {
                    let st = &self.state;
                    let x = st
                        .minions_of(st.active)
                        .filter(|&m| st.minions[m.index()].ready())
                        .count()
                        .min(i8::MAX as usize) as i8;
                    self.state.seats[ctx.seat.index()].timed.add(
                        TimedStat::HandSize,
                        Expiry::EndOfTurn,
                        x,
                    );
                    self.draw_up(ctx.seat);
                }
                Effect::DiscardHand => {
                    let c = self.state.minions[host.expect("host").index()].owner;
                    let k = self.state.seats[c.index()].hand.len();
                    self.discard_at_random(c, k);
                    self.draw_up(c);
                }
                Effect::DiscardUpToFromTargetHand(n, kind) => {
                    let Target::Seat(t) = target else {
                        unreachable!("a hand's discard without a seat target");
                    };
                    self.peek(seat, t);
                    self.interrupts.push(Interrupt::DiscardFromHandOf {
                        seat,
                        of: Some(t),
                        up_to: Some((n, 0, kind)),
                    });
                }
                Effect::HuntingGroundBlood(n) => {
                    let t = target.minion();
                    self.state.gain_blood(t, n);
                    self.state.minions[t.index()].hunting_ground_fed = true;
                }
                Effect::HuntingGroundTwoOldest => {
                    self.interrupts.push(Interrupt::MinionOf {
                        seat: ctx.seat,
                        of: ctx.seat,
                        purpose: crate::draws::MinionPurpose::OldestHuntingGround(None),
                    });
                }
                Effect::HuntingGroundLife(n) => {
                    let t = target.minion();
                    if let Some(body) = self.state.ally_body(t) {
                        let v = &self.state.minions[t.index()];
                        let b = (v.blood + n).min(body.life.max(v.blood));
                        self.state.set_blood(t, b);
                    }
                }
                Effect::HostBurnBloodToUnlock => {
                    let h = host.expect("host");
                    self.state.lose_blood(h, 1);
                    if self.unlock_released(h, Some(source)) {
                        self.effect_unlock(h);
                    }
                }
                Effect::TakeLastCombatOpponent { ally_life } => {
                    if let Some(opp) = host.and_then(|h| self.combat_opponent_takeable(seat, h)) {
                        self.take_last_combat_opponent(seat, opp, ally_life);
                    }
                }
                Effect::TargetBurnsBloodToUnlock => {
                    let t = target.minion();
                    if self.state.minions[t.index()].present() {
                        self.state.lose_blood(t, 1);
                        if self.unlock_released(t, Some(source)) {
                            self.effect_unlock(t);
                        }
                    }
                }
                Effect::ActorBloodToTarget(n) => {
                    let a = ctx.actor.expect("the actor");
                    let moved = n.min(self.state.minions[a.index()].blood);
                    self.state.lose_blood(a, moved);
                    self.state.gain_blood(target.minion(), moved);
                }
                Effect::HostBloodToPool(n) => {
                    let h = host.expect("host");
                    let moved = n.min(self.state.minions[h.index()].blood);
                    self.state.lose_blood(h, moved);
                    self.state.gain_pool(ctx.seat, moved as i32);
                }
                // Excess over capacity drains to bank (rules-qa 17.4).
                Effect::PoolToHostBlood(n) => {
                    let host = host.expect("host");
                    let moved = n.min(self.state.seats[ctx.seat.index()].pool.max(0) as u8);
                    self.state.gain_blood(host, moved);
                    self.state.seats[ctx.seat.index()].lose_pool(moved as i32);
                    if self.state.seats[ctx.seat.index()].pool == 0 {
                        self.oust_and_pass(ctx.seat);
                    }
                }
                Effect::HostBurnBlood(n) | Effect::HostBurnLife(n) => {
                    let host = host.expect("host");
                    if self.state.burn_blood_or_life(host, n) {
                        self.lifeless(host);
                    }
                }
                Effect::RemoveCryptTopAnarch(clan) => {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    if let Some((card, copy)) = seat.crypt.take_top() {
                        seat.removed_crypt.put(card, copy);
                        if crate::crypt::CRYPT[card as usize].clan == clan {
                            self.interrupts
                                .push(Interrupt::BecomesAnarch { seat: ctx.seat });
                        }
                    }
                }
                Effect::StealPoolFromControllerX => {
                    let from = self.state.card_controller(source.card());
                    let k = (x as i32).min(self.state.seats[from.index()].pool.max(0));
                    self.state.seats[from.index()].lose_pool(k);
                    self.state.gain_pool(ctx.seat, k);
                    if self.state.seats[from.index()].pool <= 0 {
                        self.oust(from);
                    }
                }
                Effect::GivePoolToAgainst(n) => {
                    let st = &self.state;
                    let to = (0..st.seats.len() as u8)
                        .map(SeatId)
                        .find(|&s| st.cards[source.card().index()].against.contains(s));
                    if let Some(to) = to.filter(|t| !st.seats[t.index()].ousted) {
                        self.state.seats[ctx.seat.index()].lose_pool(n as i32);
                        self.state.gain_pool(to, n as i32);
                        if self.state.seats[ctx.seat.index()].pool <= 0 {
                            self.oust_and_pass(ctx.seat);
                            moved |= self.state.seats[ctx.seat.index()].ousted;
                        }
                    }
                }
                Effect::StealPoolFromBoonTarget => {
                    let st = &self.state;
                    let from = st.active;
                    if st.cards[source.card().index()].against.contains(from) {
                        self.state.seats[from.index()].lose_pool(1);
                        self.state.gain_pool(ctx.seat, 1);
                        if self.state.seats[from.index()].pool <= 0 {
                            self.oust_and_pass(from);
                            moved |= self.state.seats[from.index()].ousted;
                        }
                    }
                }
                Effect::LockTargetCard => {
                    if let Target::Card(c) = target {
                        self.lock_card(c);
                    }
                }
                Effect::UnlockTargetCardBothSkipNext => {
                    if let (Target::Card(c), AbilitySource::Card(me)) = (target, source) {
                        if self.state.cards[c.index()].present()
                            && self.state.cards[c.index()].locked
                        {
                            self.unlock_card(c);
                            self.state.cards[c.index()].skip_unlock.0 = 1;
                            self.state.cards[me.index()].skip_unlock.0 = 1;
                        }
                    }
                }
                Effect::BloodToTargetX => {
                    if let Target::Minion(t) = target {
                        if self.state.minions[t.index()].present() {
                            self.state.gain_blood(t, x);
                        }
                    }
                }
                Effect::AddInterceptX => {
                    if let Some(a) = self.action.as_mut() {
                        a.intercept_given.push((actor.expect("actor"), x as i8));
                    }
                }
                Effect::LockHost => {
                    self.state.minions[host.expect("host").index()].locked = true;
                }
                Effect::SearchOntoHost(held) => {
                    self.interrupts.push(crate::draws::Interrupt::SearchOnto {
                        seat: ctx.seat,
                        minion: host.expect("host"),
                        held,
                        from_hand: false,
                        left: 1,
                        paired: false,
                        owed: None,
                    });
                }
                Effect::SearchOntoTarget(held) => {
                    if let Target::Minion(minion) = ctx.target {
                        if self.state.minions[minion.index()].ready() {
                            self.interrupts.push(crate::draws::Interrupt::SearchOnto {
                                seat: ctx.seat,
                                minion,
                                held,
                                from_hand: false,
                                left: 1,
                                paired: false,
                                owed: None,
                            });
                        }
                    }
                }
                Effect::LockHostHeldX(h) => {
                    self.lock_held(host.expect("host"), h, ctx.x, None);
                }
                Effect::LookAtRandomPredatorHandMayExchange => {
                    let pred = self.state.predator(ctx.seat);
                    let n = self.state.seats[pred.index()].hand.len();
                    if pred != ctx.seat && n > 0 {
                        let card = self.state.seats[pred.index()].hand[self.rng.effect().below(n)];
                        self.push_note(crate::notes::Note::Look(crate::game::Look {
                            viewer: ctx.seat,
                            seat: pred,
                            cards: vec![card],
                            zone: crate::game::LookedZone::Hand,
                        }));
                        self.interrupts.push(Interrupt::ExchangeLooked {
                            seat: ctx.seat,
                            of: pred,
                            card,
                            minion: host.expect("host"),
                        });
                    }
                }
                Effect::LockHostHeld(h, n) => {
                    self.lock_held(host.expect("host"), h, n, Some(source.card()));
                }
                Effect::UnlockHost => {
                    let h = host.expect("host");
                    if self.unlock_released(h, Some(source)) {
                        self.effect_unlock(h);
                    }
                }
                Effect::GainTitle(t) => {
                    let h = host.expect("host");
                    if self.state.minions[h.index()].present() {
                        self.gain_title(h, t, None);
                    }
                }
                Effect::StealHost => {
                    let h = host.expect("host");
                    if self.state.minions[h.index()].present() {
                        self.take_control(h, seat, crate::control::ControlTerm::ForGood);
                    }
                }
                Effect::StealHostToReady => {
                    let h = host.expect("host");
                    if self.state.minions[h.index()].present() {
                        let term = crate::control::ControlTerm::ForGoodToReady;
                        self.take_control(h, seat, term);
                    }
                }
                // Banished keeps blood as counters and cards
                // (advanced rules §6.4.1).
                Effect::HostToUncontrolled => {
                    let h = host.expect("host");
                    if self.state.minions[h.index()].present() {
                        self.banish_home(h);
                    }
                }
                Effect::HostChosenLevelUntilUnlock => {
                    let card = &self.state.cards[source.card().index()];
                    if let (Some(d), Some(h)) = (card.discipline, card.host) {
                        self.state.minions[h.index()].timed.push((
                            cards::Lasting::DisciplineLevel(d),
                            Expiry::UnlockPhase,
                            ctx.seat,
                        ));
                    }
                }
                Effect::HostSuperiorChosenUntilMaster => {
                    let card = &self.state.cards[source.card().index()];
                    if let (Some(d), Some(h)) = (card.discipline, card.host) {
                        self.state.minions[h.index()].timed.push((
                            cards::Lasting::Superior(d),
                            Expiry::MasterPhase,
                            ctx.seat,
                        ));
                    }
                }
                Effect::ActionCardToLibraryShuffled => {
                    if let Some(a) = self.action.as_mut() {
                        a.card_to_library = true;
                    }
                }
                Effect::ToggleLockTarget => {
                    if let Target::Minion(m) = ctx.target {
                        if self.state.minions[m.index()].locked {
                            self.effect_unlock(m);
                        } else {
                            self.state.minions[m.index()].locked = true;
                        }
                    }
                }
                Effect::RevealCryptTopForCopy { stealth, strength } => {
                    let h = host.expect("host");
                    self.reveal_top(ctx.seat, true);
                    let top = self.state.seats[ctx.seat.index()].crypt.last().copied();
                    self.shuffle_crypt(ctx.seat);
                    let name = self.state.minions[h.index()].name();
                    match top {
                        Some(c) if crate::crypt::CRYPT[c as usize].name == name => {
                            if self.stealth_needed(ctx.seat, h) {
                                self.apply_action_effect(Effect::AddStealth(stealth), &ctx);
                            }
                        }
                        Some(_) => {
                            self.apply_action_effect(Effect::StrengthThisAction(strength), &ctx)
                        }
                        None => {}
                    }
                }
                Effect::BurnTopCardByDiscipline {
                    disc,
                    stealth,
                    burn,
                } => {
                    let top = self.state.seats[ctx.seat.index()].library.last().copied();
                    self.burn_library_top(ctx.seat, 1);
                    let h = host.expect("host");
                    if top.is_some_and(|c| cards::CardFilter::Discipline(disc).matches(c)) {
                        self.apply_action_effect(Effect::AddStealth(stealth), &ctx);
                    } else if top.is_some() {
                        self.state.burn_blood(h, burn);
                    }
                }
                Effect::RevealTopCard { burn, stealth } => {
                    self.reveal_top(ctx.seat, false);
                    let top = self.state.seats[ctx.seat.index()].library.last().copied();
                    let master = top.is_some_and(|c| {
                        crate::library::LIBRARY[c as usize]
                            .types
                            .contains(&crate::library::CardType::Master)
                    });
                    let h = host.expect("host");
                    if master {
                        self.state.burn_blood(h, burn);
                    } else if top.is_some() && self.stealth_needed(ctx.seat, h) {
                        self.apply_action_effect(Effect::AddStealth(stealth), &ctx);
                    }
                }
                Effect::BurnOwnLife(n) => {
                    let id = source.card();
                    match self.state.cards[id.index()].body {
                        Some(m) => {
                            self.state.burn_blood(m, n);
                            if self.state.minions[m.index()].blood == 0 {
                                self.burn_minion(m);
                            }
                        }
                        None => {
                            let c = &mut self.state.cards[id.index()];
                            c.counters = c.counters.saturating_sub(n);
                            if c.counters == 0 {
                                self.burn_card_in_play(id);
                            }
                        }
                    }
                }
                Effect::StealBloodToHostX => {
                    if let (Target::Minion(t), Some(h)) = (target, host) {
                        let n = ctx.x.min(self.state.minions[t.index()].blood);
                        self.state.lose_blood(t, n);
                        self.state.gain_blood(h, n);
                    }
                }
                Effect::ReduceStealth(n) => {
                    self.action.as_mut().expect("action context").stealth_reduce += n;
                }
                Effect::UnlockSelf => self.unlock_card(source.card()),
                Effect::HostAsIfUnlockedForAuspex => {
                    if let (Some(h), Some(a)) = (host, self.action.as_mut()) {
                        a.aus_unlocked.push(h);
                    }
                }
                Effect::CountersToPool => {
                    let c = source.card();
                    let n = std::mem::take(&mut self.state.cards[c.index()].counters);
                    self.state.gain_pool(ctx.seat, n as i32);
                }
                // Plays first top aim if legal (LSJ 20100511); consumes aim
                // slot and shuffles either way.
                Effect::PlayFirstLibraryAim => {
                    let m = host.expect("the striking vampire");
                    let found = self.state.seats[seat.index()]
                        .library
                        .iter()
                        .rev()
                        .find(|&&c| LIBRARY[c as usize].labels.contains(&Label::Aim))
                        .copied();
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(m).expect("combatant");
                    cb.sides[i].library_aim = found;
                    if self.library_play_due().is_none() {
                        let cb = self.combat.as_mut().expect("combat context");
                        cb.sides[i].library_aim = None;
                        cb.sides[i].aim_played = true;
                        self.shuffle_library(seat);
                    }
                }
                Effect::RemoveHostFromGame => {
                    let h = match source {
                        AbilitySource::Vampire(m) => Some(m),
                        AbilitySource::Card(c) => self.state.cards[c.index()].bearer(),
                    };
                    if let Some(h) = h.filter(|h| self.state.minions[h.index()].in_play) {
                        self.remove_from_game(h);
                    }
                }
                Effect::CounterToPool => {
                    let c = &mut self.state.cards[source.card().index()];
                    if c.counters > 0 {
                        c.counters -= 1;
                        c.emptied_by.0 = None;
                        self.state.gain_pool(ctx.seat, 1);
                    }
                }
                Effect::MarkBleedToll => {
                    if let (Target::Minion(t), Some(h)) = (ctx.target, host) {
                        self.state
                            .unlock_marks
                            .push((crate::state::UnlockMark::BleedToll, t, h));
                    }
                }
                Effect::HostBleedThisTurn(n) => {
                    if let Some(h) = host {
                        let seat = self.state.active;
                        self.state.minions[h.index()].timed.push((
                            cards::Lasting::Bleed(n as i8),
                            Expiry::EndOfTurn,
                            seat,
                        ));
                    }
                }
                Effect::PeekCardControllersHand => {
                    if let AbilitySource::Card(c) = source {
                        let t = self.state.card_controller(c);
                        if t != ctx.seat {
                            self.peek(ctx.seat, t);
                        }
                    }
                }
                Effect::PeekHandsOfReadyClan(clan) => {
                    for i in 0..self.state.seats.len() {
                        let t = SeatId(i as u8);
                        let has = self.state.minions_of(t).any(|m| {
                            let v = &self.state.minions[m.index()];
                            v.ready() && v.clan() == Some(clan)
                        });
                        if t != ctx.seat && has && !self.state.seats[i].ousted {
                            self.peek(ctx.seat, t);
                        }
                    }
                }
                Effect::OthersHandSmallerIfSame(n) => {
                    if ctx.x == 1 {
                        for i in 0..self.state.seats.len() {
                            let seat = &mut self.state.seats[i];
                            if i != ctx.seat.index() && !seat.ousted {
                                seat.timed.add(
                                    TimedStat::HandSize,
                                    Expiry::UnlockPhase,
                                    -(n as i8),
                                );
                            }
                        }
                    }
                }
                Effect::RaiseNamedAllyFromAsh(name) => {
                    let card = self.state.seats[ctx.seat.index()]
                        .ash
                        .iter()
                        .copied()
                        .find(|&c| LIBRARY[c as usize].name == name);
                    if let Some(card) = card {
                        self.raise_ash_ally(ctx.seat, card, false);
                    }
                }
                // Draws are replacements, triggering replace riders
                // (ANK 20180925-1).
                Effect::ShuffleHandDrawUp => {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    let hand = std::mem::take(&mut seat.hand);
                    let n = hand.len();
                    seat.library.put_all(hand);
                    self.shuffle_library(ctx.seat);
                    self.replace(ctx.seat, n, None);
                }
                Effect::PreyUncontrolledBloodToPool(n) => {
                    let of = self.state.prey(ctx.seat);
                    let transfers = mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::SpendTransfers(_)));
                    for _ in 0..n {
                        self.interrupts.push(Interrupt::PreySlotToPool {
                            seat: ctx.seat,
                            of,
                            transfers,
                        });
                    }
                }
                Effect::TargetHostControllerTakesControl => {
                    if let Target::Card(t) = ctx.target {
                        if let Some(h) = self.state.cards[t.index()].host {
                            let to = self.state.minions[h.index()].owner;
                            self.give_card_control(source.card(), to);
                        }
                    }
                }
                Effect::ActingControllerDiscardsAtRandom => {
                    let s = self.action.as_ref().expect("action").seat;
                    let k = (ctx.x as usize).min(self.state.seats[s.index()].hand.len());
                    self.discard_at_random(s, k);
                    self.replace(s, k, None);
                }
                Effect::TargetSeatDiscardsAtRandom(n) => {
                    let Target::Seat(s) = target else {
                        unreachable!("a random discard without a Methuselah");
                    };
                    let k = (n as usize).min(self.state.seats[s.index()].hand.len());
                    self.discard_at_random(s, k);
                    self.replace(s, k, None);
                }
                Effect::SpendDiscardPhaseAction => {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    if seat.dpa == seat.granted_dpa {
                        seat.granted_dpa -= 1;
                    }
                    seat.dpa -= 1;
                    self.state.discard_actions_used.push(ctx.seat);
                }
                Effect::GrantDiscardAction { unlock_anarch } => {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    seat.dpa += 1;
                    if unlock_anarch {
                        seat.granted_dpa += 1;
                    }
                }
                Effect::AddHostBlood(n) => {
                    self.state.gain_blood(host.expect("host"), n);
                }
                // In-play strike tracks its source card (spec §4.10.4);
                // ineffective if source leaves play.
                Effect::Strike(k) => {
                    let tags = self.in_play_tags(source);
                    self.apply_combat_effect_from(Effect::Strike(k), &ctx, tags);
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(host.expect("host")).expect("combatant");
                    // Vampire strikes and OpposingCombatant abilities have no
                    // card source to lose.
                    cb.sides[i].strike_source = match source {
                        AbilitySource::Card(_) if mode.actor == Actor::OpposingCombatant => None,
                        // Burned as cost; strike stands without source.
                        AbilitySource::Card(_) if mode.effects.contains(&Effect::BurnSelf) => None,
                        AbilitySource::Card(id) => Some(id),
                        AbilitySource::Vampire(_) => None,
                    };
                    if cb.pair == 0 {
                        cb.sides[i].initial_with = cb.sides[i].strike_source;
                    }
                }
                Effect::ChosenUncontrolledToReady => {
                    let id = source.card();
                    let owner = self.state.card_controller(id);
                    let chosen = self.state.cards[id.index()].chosen_crypt;
                    let slot = chosen.and_then(|c| {
                        self.state.seats[owner.index()]
                            .uncontrolled
                            .iter()
                            .position(|u| u.card == c && u.banished.is_none())
                    });
                    let contests = chosen.is_some_and(|c| self.state.name_in_play(c));
                    if let (Some(i), false) = (slot, contests) {
                        let m = self.slot_to_ready(owner, i);
                        if self.entry_tolls(owner, m) {
                            if owner == self.state.active {
                                self.oust_and_pass(owner);
                            } else {
                                self.oust(owner);
                            }
                        }
                    }
                }
                Effect::DiscardStoredCopy => {
                    let id = source.card();
                    let k = self.state.cards[id.index()]
                        .stored
                        .to_cards()
                        .first()
                        .copied();
                    let hand = &mut self.state.seats[seat.index()].hand;
                    if let Some(i) = k.and_then(|k| hand.iter().position(|&c| c == k)) {
                        let (c, copy) = hand.take(i);
                        self.state.seats[seat.index()].to_ash(c, copy);
                        self.replace(seat, 1, None);
                    }
                }
                Effect::LoadGunFromStore => {
                    let mag = source.card();
                    let gun = self.state.cards[mag.index()].on_card;
                    let ammo = self.state.cards[mag.index()]
                        .stored
                        .to_cards()
                        .last()
                        .copied();
                    if let (Some(gun), Some(ammo)) = (gun, ammo) {
                        let load = cards::lookup(ammo).and_then(|d| {
                            d.modes
                                .iter()
                                .flat_map(|m| m.effects)
                                .find_map(|e| match e {
                                    Effect::LoadGun(a) => Some(*a),
                                    _ => None,
                                })
                        });
                        if let Some(a) = load {
                            if let crate::library::Cost::Fixed(n) = LIBRARY[ammo as usize].pool_cost
                            {
                                self.state.seats[seat.index()].lose_pool(n as i32);
                            }
                            if let Some(cb) = self.combat.as_mut() {
                                cb.ammo.push((gun, a));
                            }
                        }
                    }
                }
                Effect::CancelChosenVotes => {
                    let t = self.state.cards[source.card().index()]
                        .chosen
                        .first()
                        .copied();
                    if let (Some(t), Some(r)) = (t, self.referendum.as_mut()) {
                        for v in &mut r.records {
                            if v.source == crate::referendum::Source::Vampire(t) {
                                v.canceled = true;
                            }
                        }
                        r.abstaining.push(t);
                    }
                }
                Effect::CommitStrike | Effect::CommitStrikeOf(_) => {
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(host.expect("host")).expect("combatant");
                    cb.sides[i].committed = Some(source.card());
                    cb.sides[i].committed_ability = match *e {
                        Effect::CommitStrikeOf(a) => Some(a),
                        _ => None,
                    };
                    cb.sides[i].committed_range_set = mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::SetRange(_)));
                }
                // One point per use; opens combat allowance (ANK 20200318).
                Effect::RetainerUsesWeapon { strength } => {
                    if let (AbilitySource::Card(r), Target::Card(w)) = (source, target) {
                        let cb = self.combat.as_mut().expect("combat context");
                        let round = cb.round;
                        cb.retainer_uses.push((r, w, round, strength));
                    }
                }
                Effect::PreventMeleeWeaponStrike(n) => {
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(host.expect("host")).expect("combatant");
                    cb.sides[i].prevent_strike(n, true);
                }
                Effect::PreventGunStrikeAllowance(n) => {
                    let id = source.card();
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(host.expect("host")).expect("combatant");
                    let k = match cb.gun_prevention_left.iter().position(|&(c, _)| c == id) {
                        Some(k) => k,
                        None => {
                            cb.gun_prevention_left.push((id, n));
                            cb.gun_prevention_left.len() - 1
                        }
                    };
                    cb.gun_prevention_left[k].1 -= 1;
                    // A gun point is strike damage, an aggravated one first.
                    let aggravated = cb.sides[i].pending.gun_aggravated.min(1);
                    let gun = cb.sides[i].pending.gun.min(1 - aggravated);
                    cb.sides[i].pending.prevent_gun(1);
                    let sd = &mut cb.sides[i].pending.strike;
                    sd.aggravated -= aggravated.min(sd.aggravated);
                    sd.gun_aggravated -= aggravated.min(sd.gun_aggravated);
                    sd.normal -= gun.min(sd.normal);
                    sd.gun -= gun.min(sd.gun);
                }
                Effect::ContinuePressEachCombat => {
                    let id = source.use_key(ability);
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(host.expect("host")).expect("combatant");
                    if !cb.abilities_used.contains(&id) {
                        cb.abilities_used.push(id);
                        cb.sides[i].continue_presses += 1;
                    }
                }
                Effect::DiscardAtRandom(n) => {
                    let k = (n as usize).min(self.state.seats[ctx.seat.index()].hand.len());
                    self.discard_at_random(ctx.seat, k);
                    self.replace(ctx.seat, k, None);
                }
                // Picked after discard, excluding the card just discarded.
                Effect::DiscardRandomReplaceFromAsh => {
                    if let Some(&except) = self.discard_at_random(ctx.seat, 1).first() {
                        self.interrupts.push(Interrupt::ReplaceFromAsh {
                            seat: ctx.seat,
                            except,
                        });
                    }
                }
                Effect::PreyPoolToCounter(n) => {
                    let prey = self.state.prey(ctx.seat);
                    let moved = (self.state.seats[prey.index()].pool.max(0) as u8).min(n);
                    self.state.cards[source.card().index()].counters += moved;
                    let mut loss = vec![0i32; self.state.seats.len()];
                    loss[prey.index()] = moved as i32;
                    self.burn_pool_batch(&loss);
                }
                Effect::CardChoosesTarget => {
                    if let (AbilitySource::Card(c), Target::Minion(t)) = (source, target) {
                        self.state.cards[c.index()].chosen = vec![t];
                    }
                }
                Effect::ChooseTargetForAction => {
                    if let (AbilitySource::Card(c), Target::Minion(t), Some(a)) =
                        (source, target, self.action.as_mut())
                    {
                        a.chosen_for.push((c, t));
                    }
                }
                Effect::HandToBottomX => {
                    let hand = self.state.seats[ctx.seat.index()].hand.len();
                    let n = ctx.x.min(hand.min(u8::MAX as usize) as u8);
                    if n > 0 {
                        self.interrupts.push(Interrupt::Bottom {
                            seat: ctx.seat,
                            left: n,
                            top: false,
                        });
                    }
                }
                // Capped by library at resolution; returns same count after
                // draws with no discard-down.
                Effect::DrawThenBottom => {
                    let library = self.state.seats[ctx.seat.index()].library.len();
                    let n = ctx.x.min(library.min(u8::MAX as usize) as u8);
                    if n > 0 {
                        self.interrupts.push(Interrupt::Draws {
                            seat: ctx.seat,
                            left: n,
                            drawn: 0,
                        });
                    }
                }
                Effect::MethuselahVotes { n, favor } => {
                    if self.referendum.is_some() {
                        self.methuselah_votes(source.card(), ctx.seat, n, favor)
                    }
                }
                // Tracked live so a 0-vote cast can grow during polling.
                Effect::MethuselahVotesPerReadyClan { clan, favor } => {
                    if let Some(r) = self.referendum.as_mut() {
                        let count = crate::referendum::LiveCount::ReadyClan(ctx.seat, clan);
                        let n = r.live_count(&self.state, count) as u8;
                        let id = source.card();
                        r.track(&self.state, crate::referendum::Source::InPlay(id), count);
                        self.methuselah_votes(id, ctx.seat, n, favor)
                    }
                }
                Effect::MoveChosenBloodX => {
                    let chosen = self.state.cards[source.card().index()].chosen.clone();
                    if let [to, from] = chosen[..] {
                        let (a, b) = (
                            &self.state.minions[to.index()],
                            &self.state.minions[from.index()],
                        );
                        if a.present() && b.present() {
                            let n = ctx.x.min(b.blood);
                            self.state.burn_blood(from, n);
                            self.state.gain_blood(to, n);
                        }
                    }
                }
                Effect::BurnOwnLocationsForPool => {
                    self.interrupts.push(Interrupt::BurnLocationsForPool {
                        seat: ctx.seat,
                        burned: 0,
                    });
                }
                Effect::BurnOwnLibraryTopBurnSelfIf(t) => {
                    let top = self.state.seats[ctx.seat.index()].library.last().copied();
                    self.burn_library_top(ctx.seat, 1);
                    if top.is_some_and(|c| LIBRARY[c as usize].types.contains(&t)) {
                        self.burn_card_in_play(source.card());
                    }
                }
                Effect::TargetBloodToReadyOfClan { clan, n } => {
                    if let Target::Minion(from) = target {
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: ctx.seat,
                            of: ctx.seat,
                            purpose: crate::draws::MinionPurpose::BloodFromTo { from, n, clan },
                        });
                    }
                }
                Effect::CountersToTargetBloodFed { all } => {
                    if let Target::Minion(t) = target {
                        let c = &mut self.state.cards[source.card().index()];
                        let n = if all {
                            std::mem::take(&mut c.counters)
                        } else {
                            let k = c.counters.min(1);
                            c.counters -= k;
                            k
                        };
                        self.state.gain_blood(t, n);
                        self.state.minions[t.index()].hunting_ground_fed = true;
                    }
                }
                Effect::AddCounterBelow(n) => {
                    let c = &mut self.state.cards[source.card().index()];
                    if c.counters < n {
                        c.counters += 1;
                    }
                }
                Effect::TakeBleedGain => {
                    let id = source.card();
                    if let Some(a) = self.action.as_mut() {
                        if let Some(k) = a.momentum.iter().position(|&p| p == (id, true)) {
                            a.momentum.remove(k);
                            self.state.cards[id.index()].counters += 1;
                        }
                    }
                }
                Effect::RemoveCounter(n) => {
                    let c = &mut self.state.cards[source.card().index()];
                    c.counters -= n.min(c.counters);
                    c.emptied_by.0 = None;
                }
                Effect::RemoveAllSourceCounters => {
                    self.state.cards[source.card().index()].counters = 0;
                }
                // Controller picks copies to burn if excess exist
                // (LSJ 20090428).
                Effect::BurnCopiesToRepresentUncontrolled { copies, up_to, of } => {
                    let card = self.state.cards[source.card().index()].card;
                    let user = seat;
                    let burn = self.state.copies_in_play(card);
                    let burn_now = burn.len() <= copies as usize;
                    if !burn_now {
                        self.interrupts.push(Interrupt::BurnCopiesPick {
                            seat: user,
                            card,
                            left: copies,
                            up_to,
                            of,
                        });
                    } else {
                        for c in burn {
                            self.burn_card_in_play(c);
                        }
                    }
                    if burn_now && up_to > 0 && !self.represent_slots(user).is_empty() {
                        self.interrupts.push(Interrupt::RepresentPicks {
                            seat: user,
                            left: up_to,
                            of,
                        });
                    }
                }
                Effect::CountersToHostBlood(n) => {
                    let c = &mut self.state.cards[source.card().index()];
                    let k = n.min(c.counters);
                    c.counters -= k;
                    if let Some(h) = c.host {
                        self.state.gain_blood(h, k);
                    }
                }
                Effect::BleedToRemembered => {
                    let against = self.state.cards[source.card().index()].against;
                    let t = (0..self.state.seats.len())
                        .map(|i| SeatId(i as u8))
                        .find(|&t| against.contains(t) && !self.state.seats[t.index()].ousted);
                    if let (Some(a), Some(t)) = (self.action.as_mut(), t) {
                        a.bleed_payer = Some((t, None));
                    }
                }
                Effect::HostVotes(n) => {
                    if let Some(h) = host {
                        let play = PlayCtx {
                            actor: Some(h),
                            ..ctx
                        };
                        self.apply_vote_effect(Effect::AddVotes(n), &play);
                    }
                }
                Effect::TargetVotesPerCounter => {
                    if let Target::Minion(t) = target {
                        let n = self.state.cards[source.card().index()].counters;
                        if let Some(r) = self.referendum.as_mut() {
                            r.track(
                                &self.state,
                                crate::referendum::Source::Vampire(t),
                                crate::referendum::LiveCount::Counters(source.card()),
                            );
                        }
                        let play = PlayCtx {
                            actor: Some(t),
                            ..ctx
                        };
                        self.apply_vote_effect(Effect::AddVotes(n), &play);
                    }
                }
                Effect::TargetVotes(n) => {
                    if let Target::Minion(t) = target {
                        let play = PlayCtx {
                            actor: Some(t),
                            ..ctx
                        };
                        self.apply_vote_effect(Effect::AddVotes(n), &play);
                    }
                }
                Effect::RaiseAllyWhenEmpty(of) => {
                    let id = source.card();
                    if self.state.cards[id.index()].in_play
                        && self.state.cards[id.index()].counters == 0
                    {
                        self.burn_card_in_play(id);
                        self.interrupts.push(Interrupt::AllyFromAsh {
                            seat: ctx.seat,
                            of,
                            named: false,
                        });
                    }
                }
                Effect::PoolToCounter(n) => {
                    self.state.seats[ctx.seat.index()].lose_pool(n as i32);
                    self.state.cards[source.card().index()].counters += n;
                    if self.state.seats[ctx.seat.index()].pool <= 0 {
                        self.oust_and_pass(ctx.seat);
                    }
                }
                Effect::AtCountersBurnAndGain { at, pool } => {
                    let id = source.card();
                    if self.state.cards[id.index()].in_play
                        && self.state.cards[id.index()].counters >= at
                    {
                        let controller = self.state.card_controller(id);
                        self.burn_card_in_play(id);
                        self.state.gain_pool(controller, pool as i32);
                    }
                }
                Effect::GainMasterPhaseAction => self.state.seats[ctx.seat.index()].mpa += 1,
                Effect::WatchDamagesActing(n) => {
                    if let Some(a) = self.action.as_mut() {
                        a.watch_damaged = true;
                        let acting = a.acting;
                        let v = &self.state.minions[acting.index()];
                        if v.present() && v.is_vampire() {
                            self.damage_out_of_combat(acting, n, false);
                        }
                    }
                }
                // Per-minion turn limit uses dedicated sentinel key.
                Effect::UnlockActing
                    if self
                        .action
                        .as_ref()
                        .is_some_and(|a| a.is_equip_action(&self.state))
                        && mode
                            .requires
                            .contains(&Requirement::PlainEquipFromHandOncePerTurn) =>
                {
                    let m = self.action.as_ref().expect("action").acting;
                    self.state
                        .turn_uses
                        .push((AbilitySource::Vampire(m), u8::MAX - 1));
                    self.effect_unlock(m);
                }
                Effect::ReduceActionBlood(n) => {
                    let to_named = self.action.as_ref().is_some_and(|a| {
                        a.kind != ActionKind::Equip
                            && a.mode_effects(&self.state).contains(&Effect::EquipNamed)
                            && a.card.is_some_and(|p| {
                                cards::blood_cost(&self.state, p.card, p.x) <= a.blood_reduction
                            })
                    });
                    if let Some(a) = self.action.as_mut() {
                        if to_named {
                            a.named_equip_blood_reduction += n;
                        } else {
                            a.blood_reduction += n;
                        }
                    }
                }
                Effect::PayActionWithCountersX => {
                    let equip_source = matches!(
                        self.state.cost_source_of(source.card()),
                        Some(
                            cards::CostSource::Cache
                                | cards::CostSource::Hackerspace
                                | cards::CostSource::BearerEquip
                        )
                    );
                    if let Some(a) = self.action.as_mut() {
                        if equip_source && a.kind != ActionKind::Equip {
                            a.named_equip_counters.push((source.card(), ctx.x));
                        } else {
                            a.counter_payments.push((source.card(), ctx.x));
                        }
                    }
                }
                Effect::PoolToCounterPlusBank { pool, bank } => {
                    self.pay_pool_for_ability(ctx.seat, pool as i32);
                    if !self.state.seats[ctx.seat.index()].ousted {
                        self.state.cards[source.card().index()].counters += pool + bank;
                    }
                }
                Effect::StoreFromPreyAsh => self.interrupts.push(Interrupt::StorePreyAsh {
                    seat: ctx.seat,
                    card: source.card(),
                }),
                Effect::StoreFromOwnAsh => self.interrupts.push(Interrupt::StoreOwnAsh {
                    seat: ctx.seat,
                    card: source.card(),
                }),
                Effect::StoredToLibraryTop => self.interrupts.push(Interrupt::StoredToLibraryTop {
                    seat: ctx.seat,
                    card: source.card(),
                }),
                Effect::RemoveCountersX => {
                    let c = &mut self.state.cards[source.card().index()];
                    c.counters -= ctx.x.min(c.counters);
                }
                // Uses pre-burn cost reductions (LSJ 20091124), counting
                // blood cost as pool (LSJ 20061207).
                Effect::GainPoolTargetCardCost => {
                    if let Target::Card(c) = target {
                        // Reduction applies to blood costs too (LSJ 20080107).
                        let x = self.state.location_cost(c);
                        self.state.gain_pool(ctx.seat, x as i32);
                    }
                }
                Effect::AddCountersPerX(per) => {
                    self.state.cards[source.card().index()].counters += per * ctx.x;
                }
                Effect::AttemptingInterceptX => {
                    self.apply_action_effect(Effect::AttemptingIntercept(ctx.x as i8), &ctx)
                }
                // Includes torpor (D28); bypasses infernal unlock pool toll
                // (LSJ 20050228-2).
                Effect::UnlockControlledInfernal => {
                    let infernal: Vec<MinionId> = self
                        .state
                        .minions_of(ctx.seat)
                        .filter(|&m| {
                            self.state.minions[m.index()].locked && self.state.is_infernal(m)
                        })
                        .collect();
                    for m in infernal {
                        self.effect_unlock(m);
                    }
                }
                Effect::DamageActingNowPerCounter => {
                    let n = self.state.cards[source.card().index()].counters;
                    if let Some(a) = self.action.as_ref().map(|a| a.acting) {
                        if self.state.minions[a.index()].present() {
                            self.damage_out_of_combat(a, n, false);
                            if self.combat.is_some() && !self.state.minions[a.index()].ready() {
                                self.end_combat_now();
                            }
                        }
                    }
                }
                Effect::ReduceBleedX => self.apply_action_effect(Effect::ReduceBleed(ctx.x), &ctx),
                Effect::ActorBurnsBloodX => self.state.burn_blood(host.expect("host"), ctx.x),
                Effect::ActorBurnsBloodXPlus(n) => {
                    self.state.burn_blood(host.expect("host"), ctx.x + n)
                }
                Effect::HiresOnSuccessX => {
                    if let Some(a) = self.action.as_mut() {
                        a.extra_hires = ctx.x;
                    }
                }
                // Moves card out of play (no entry riders, layers drop).
                Effect::TargetRetainerRepresents {
                    of,
                    strength_at_life: (life, n),
                } => {
                    let Target::Card(c) = target else {
                        unreachable!("a retainer target");
                    };
                    let r = &self.state.cards[c.index()];
                    if r.present() && r.host.is_some() && r.host == host {
                        let (card, copy, owner, left) = (r.card, r.copy, r.owner, r.counters);
                        // Starting life uses printed value without card boosts
                        // (LSJ 20081213-3).
                        let start = cards::retainer_starting_life(card, r.mode);
                        self.state.cards[c.index()].in_play = false;
                        self.state
                            .layers
                            .retain(|l| l.scope == crate::cards::Scope::Action || l.source != c);
                        let m = self.raise_represented(ctx.seat, card, false, owner, copy, of);
                        // Life comes from counters, not loss (LSJ 20051116-1).
                        let v = &mut self.state.minions[m.index()];
                        if let crate::state::MinionKind::Represented { body, .. } = &mut v.kind {
                            body.life = start;
                        }
                        v.clear_blood();
                        v.raise_blood(left);
                        v.timed.push((
                            cards::Lasting::StrengthWhileLifeAtLeast { life, n },
                            Expiry::Never,
                            ctx.seat,
                        ));
                    }
                }
                Effect::HostGainsLevel(d) => {
                    self.state.minions[host.expect("host").index()]
                        .gained_levels
                        .push(d);
                }
                Effect::AddVotesX => {
                    let play = match target {
                        Target::Minion(t) => PlayCtx {
                            actor: Some(t),
                            ..ctx
                        },
                        _ => ctx,
                    };
                    self.apply_vote_effect(Effect::AddVotes(ctx.x), &play);
                }
                Effect::TargetBloodToPool(n) => {
                    if let Target::Minion(t) = target {
                        let moved = n.min(self.state.minions[t.index()].blood);
                        self.state.lose_blood(t, moved);
                        let owner = self.state.minions[t.index()].owner;
                        self.state.gain_pool(owner, moved as i32);
                    }
                }
                Effect::PoolToTargetBlood(n) => {
                    if let Target::Minion(t) = target {
                        self.pay_pool_for_ability(ctx.seat, n as i32);
                        if !self.state.seats[ctx.seat.index()].ousted {
                            self.state.gain_blood(t, n);
                        }
                    }
                }
                Effect::CounterToTargetBlood => {
                    if let Target::Minion(t) = target {
                        let c = &mut self.state.cards[source.card().index()];
                        if c.counters > 0 {
                            c.counters -= 1;
                            self.state.gain_blood(t, 1);
                        }
                    }
                }
                Effect::CryptNamedToUncontrolled(name) => {
                    self.crypt_named_to_uncontrolled(ctx.seat, name)
                }
                // Self-oust aborts remaining effects and votes (LSJ 20081105).
                Effect::PayPoolX => {
                    let moved = self.pay_pool_for_ability(ctx.seat, ctx.x as i32);
                    if self.state.seats[ctx.seat.index()].ousted {
                        return moved;
                    }
                }
                Effect::GhoulFromLibraryTop(body) => {
                    if let Some((card, copy)) =
                        self.state.seats[ctx.seat.index()].library.take_top()
                    {
                        self.state.minions.push(crate::state::Minion {
                            copy: crate::copies::Untracked(copy),
                            ..crate::state::Minion::new(
                                ctx.seat,
                                crate::state::MinionKind::Token {
                                    card,
                                    body,
                                    source: source.card(),
                                },
                                body.life,
                            )
                        });
                        let m = MinionId((self.state.minions.len() - 1) as u32);
                        self.entered_play_riders(m);
                    }
                }
                Effect::PeekHand => {
                    if let Target::Seat(t) = target {
                        self.peek(ctx.seat, t);
                    }
                }
                Effect::RevealOwnHandToAll => {
                    for i in 0..self.state.seats.len() {
                        let v = SeatId(i as u8);
                        if v != ctx.seat {
                            self.peek(v, ctx.seat);
                        }
                    }
                }
                Effect::PeekHostControllersHand => {
                    let h = host.or_else(|| match source {
                        AbilitySource::Card(c) => self.state.cards[c.index()].host,
                        AbilitySource::Vampire(_) => None,
                    });
                    let t = self.state.minions[h.expect("host").index()].owner;
                    self.peek(ctx.seat, t);
                }
                Effect::MoveBetweenVampires(how) => {
                    if let Target::Minion(from) = target {
                        self.move_between_moved.clear();
                        self.interrupts.push(Interrupt::MoveBetween {
                            seat: ctx.seat,
                            from,
                            to: None,
                            blood_done: false,
                            second: false,
                            other_blood: 0,
                            how,
                        });
                    }
                }
                e @ (Effect::GiveBloodToOthers | Effect::GiveBloodToOwnAnarch) => {
                    if let Target::Minion(t) = target {
                        self.interrupts.push(Interrupt::GiveBlood {
                            seat: ctx.seat,
                            from: t,
                            anarchs: e == Effect::GiveBloodToOwnAnarch,
                        });
                    }
                }
                Effect::BurnUnlessControllerPays(n) => {
                    if let Target::Card(c) = target {
                        let seat = self.state.card_controller(c);
                        // Source is the card controller, not ability user
                        // (LSJ 20001121).
                        let by = match source {
                            AbilitySource::Card(id) => self.state.card_controller(id),
                            AbilitySource::Vampire(_) => ctx.seat,
                        };
                        self.interrupts.push(Interrupt::PayOrBurn {
                            seat,
                            card: c,
                            pool: n,
                            by,
                        });
                    }
                }
                Effect::PayPoolPerOtherEvent => {
                    let n = self.state.other_events(source.card()) as i32;
                    self.pay_pool_for_ability(ctx.seat, n);
                }
                Effect::MethuselahVotesX { per, favor } => {
                    if self.referendum.is_some() {
                        self.methuselah_votes(source.card(), ctx.seat, per * ctx.x, favor)
                    }
                }
                Effect::ContinuePressForOwnCombatant => {
                    let cb = self.combat.as_mut().expect("combat context");
                    if let Some(i) = cb.side_of(ctx.seat) {
                        cb.sides[i].continue_presses += 1;
                    }
                }
                // Transfers immediately (ANK 20200508-1); discard-down follows.
                Effect::PredatorTakesControl => {
                    let c = source.card();
                    if self.state.cards[c.index()].present() {
                        self.predator_takes_control(c, ctx.seat);
                    }
                }
                // Non-action employ/equip picks run next (LSJ 20080815).
                Effect::EmployNamed | Effect::EquipNamed => {
                    self.apply_card_effect(*e, &ctx, &mut None);
                    // Check pool oust after paying equipment cost.
                    if !self.state.seats[ctx.seat.index()].ousted {
                        self.oust_if_out(ctx.seat);
                    }
                }
                Effect::ChangeChosenVotes(favor) | Effect::CastChosenVotes(favor) => {
                    let chosen = match source {
                        AbilitySource::Card(c) => {
                            self.state.cards[c.index()].chosen.first().copied()
                        }
                        _ => None,
                    };
                    if let Some(t) = chosen.filter(|t| self.state.minions[t.index()].present()) {
                        let as_target = PlayCtx {
                            target: Target::Minion(t),
                            ..ctx
                        };
                        let change = match e {
                            Effect::ChangeChosenVotes(_) => Effect::ChangeTargetVotes(favor),
                            _ => Effect::CastTargetVotes(favor),
                        };
                        self.apply_vote_effect(change, &as_target);
                    }
                }
                Effect::ChooseTargetByAbility => {
                    if let (AbilitySource::Card(c), Target::Minion(t)) = (source, ctx.target) {
                        self.state.cards[c.index()].chosen = vec![t];
                    }
                }
                e => match e.family() {
                    Family::Shared => self.apply_shared_effect(e, &ctx, By::Ability(source)),
                    // Action modifiers from abilities (rules-qa 6.6).
                    Family::Action => match self.action {
                        Some(_) => {
                            let had_combat = self.combat.is_some();
                            self.apply_action_effect(e, &ctx);
                            if !had_combat && self.combat.is_some() {
                                moved = true;
                            }
                        }
                        None => unreachable!("an action effect outside an action: {e:?}"),
                    },
                    Family::Combat => {
                        let tags = self.in_play_tags(source);
                        self.apply_combat_effect_from(e, &ctx, tags)
                    }
                    Family::Vote => self.apply_vote_effect(e, &ctx),
                    Family::Marker => {}
                    Family::Ability => unreachable!("an ability effect without its arm: {e:?}"),
                    f @ (Family::Play | Family::Success | Family::Entry | Family::Rider) => {
                        unreachable!("{f:?} effect in an ability: {e:?}")
                    }
                },
            }
        }
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            return true;
        }
        moved || self.state.seats[ctx.seat.index()].ousted
    }

    pub(crate) fn pay_pool_for_ability(&mut self, seat: SeatId, n: i32) -> bool {
        self.paying(|e| e.state.seats[seat.index()].lose_pool(n));
        if n > 0 {
            self.note_pool_burned(seat);
        }
        self.oust_if_out(seat)
    }

    pub(crate) fn oust_if_out(&mut self, seat: SeatId) -> bool {
        if self.state.seats[seat.index()].pool > 0 {
            return false;
        }
        if seat == self.state.active {
            return self.oust_and_pass(seat);
        }
        self.oust(seat);
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            return true;
        }
        // A combatant's: the combat ends at once (ANK 20220210).
        self.combat.is_some() && self.combat_ousts()
    }

    /// Exhaustive feasibility check for an in-play ability's `Terms` (no `_`
    /// arm: a new `Terms` variant does not compile until classified here).
    fn ability_terms_feasible(
        &self,
        seat: SeatId,
        card: Option<CardId>,
        u: AbilityUser,
        terms: Terms,
    ) -> bool {
        let st = &self.state;
        let card_host = card.and_then(|id| st.cards[id.index()].host);
        match terms {
            Terms::OtherOwnReadySuperiorDiscipline => u
                .actor
                .is_some_and(|m| !st.others_superior_disciplines(m).is_empty()),
            Terms::InferiorDiscipline => card_host
                .or(u.host)
                .is_some_and(|h| !st.inferior_disciplines(h).is_empty()),
            Terms::AnyDiscipline => card_host.or(u.host).is_some_and(|h| {
                crate::state::disciplines()
                    .into_iter()
                    .any(|d| st.discipline_level(h, d) < 2)
            }),
            Terms::EmployFromHand(f) => u.actor.is_some_and(|m| {
                !self
                    .employable_from_hand(seat, m, Some(f), false)
                    .is_empty()
            }),
            Terms::EmployFromHandIgnoring(f) => u
                .actor
                .is_some_and(|m| !self.employable_from_hand(seat, m, Some(f), true).is_empty()),
            Terms::EquipFromHand { filter, .. } => u
                .actor
                .is_some_and(|m| !self.equippable_from_hand(seat, m, filter, false).is_empty()),
            Terms::RemoveFromAnyAsh { of } => !self.ash_heaps_with(of).is_empty(),
            Terms::RemoveFromPreyAsh { of } => self.ash_heaps_with(of).contains(&st.prey(u.seat)),
            Terms::ActingHandCard(f) => self
                .action
                .as_ref()
                .is_some_and(|a| st.seats[a.seat.index()].hand.iter().any(|&c| f.matches(c))),
            Terms::DirectedHandCard => self
                .action
                .as_ref()
                .and_then(|a| a.directed_seat(st))
                .is_some_and(|t| !st.seats[t.index()].hand.is_empty()),
            Terms::CombatPlayedAshCard => u
                .host
                .is_some_and(|h| !self.played_in_ash(seat, h, false).is_empty()),
            Terms::ActionCombatPlayedAshCard => u
                .host
                .is_some_and(|h| !self.played_in_ash(seat, h, true).is_empty()),
            Terms::AshCard => !st.seats[u.seat.index()].ash.is_empty(),
            Terms::OwnAshVampire => !st.seats[u.seat.index()].ash_crypt.is_empty(),
            Terms::PreyAshPair => {
                let ash = &st.seats[st.prey(u.seat).index()].ash;
                ash.iter()
                    .any(|c| ash.iter().filter(|&x| x == c).count() >= 2)
            }
            Terms::Discard { .. } | Terms::DiscardAny { .. } | Terms::DiscardSameName(_) => {
                st.discard_terms_met(seat, Some(terms))
            }
            Terms::XBloodToOneAboveIntercept => self.stealth_to_one_above() > 0,
            Terms::XUnlockedHeld(h) => u.host.is_some_and(|m| st.holds_unlocked(m, h) > 0),
            Terms::XPool => st.seats[u.seat.index()].pool >= 1,
            Terms::XCounters => card.is_some_and(|id| st.cards[id.index()].counters >= 1),
            Terms::Count { min, max } => min <= max,
            // Always non-empty (0 allowed) or filtered per target in
            // `ability_options` / `ability_targets`.
            Terms::XPoolUpTo(_)
            | Terms::XBlood
            | Terms::XCountersAboveTargetCapacity
            | Terms::LifeFromTarget
            | Terms::VampireToHoldTarget { .. } => true,
            // Play-only terms (checked statically not to appear on abilities).
            Terms::BloodRange { .. }
            | Terms::UpToTargetBlood
            | Terms::XBloodIn { .. }
            | Terms::XConvictions
            | Terms::XHeldForTarget(_)
            | Terms::UpToMargin(_)
            | Terms::CopiesControlled
            | Terms::OwnReadyUnlockedOfClan(_)
            | Terms::BurnNamedInPlay(_)
            | Terms::PreyAshCard
            | Terms::AnyAshAlly
            | Terms::AnyAshBurnedAlly
            | Terms::RecruitOrEmployFromHand
            | Terms::TauntPair
            | Terms::OptionalSecondTarget { .. }
            | Terms::OwnOfClan { .. }
            | Terms::OwnAllyOfSubtype(_)
            | Terms::XAnimalsInHand
            | Terms::AnyBlackHandVampire
            | Terms::CirclePicks(_)
            | Terms::OwnOtherMinionsUpTo(_)
            | Terms::SuperiorDiscipline
            | Terms::ActorSuperiorDiscipline
            | Terms::ActorGain
            | Terms::HandCards(_)
            | Terms::BoonPool
            | Terms::TargetCapacity
            | Terms::OwnAshBurnedVampire { .. }
            | Terms::OwnUncontrolled(_)
            | Terms::AshCards(_)
            | Terms::CommandPicks
            | Terms::HoldCardOfTarget
            | Terms::NamePlayedThisCombat
            | Terms::NamedReferendum
            | Terms::AnyCardName
            | Terms::XMinionPicks { .. }
            | Terms::ChooseYoungerClan
            | Terms::OwnAshMinionCardBurnedSinceLastTurn
            | Terms::NameInPlayOrAsh
            | Terms::AnyAshUniqueVampireWithBlood
            | Terms::XPointsAmongMinions { .. }
            | Terms::Discipline
            | Terms::SecondTarget { .. }
            | Terms::AnyVampireOfClan(_)
            | Terms::AnyAshPick(_)
            | Terms::OwnContestedVampire
            | Terms::OwnContestedCard
            | Terms::CardDestination(_)
            | Terms::XHandCardsUpTo(_)
            | Terms::XOwnAshCards(_)
            | Terms::XHandCards(_)
            | Terms::Clan
            | Terms::MinionPicks { .. }
            | Terms::OthersAshReferendum
            | Terms::UncontrolledSourceAny
            | Terms::PreySlot
            | Terms::XBloodWithinHand
            | Terms::StrikeFromHand(_) => false,
        }
    }

    /// Last-combat opponent movable to `seat`'s ready region after combat ends
    /// (ANK 20220601; rules-qa 128.1; never after Amaranth, ANK 20210705).
    pub(crate) fn combat_opponent_takeable(&self, seat: SeatId, m: MinionId) -> Option<MinionId> {
        let st = &self.state;
        let pair = self.action.as_ref().and_then(|a| a.last_combat)?;
        if !pair.contains(&m) {
            return None;
        }
        let opp = if pair[0] == m { pair[1] } else { pair[0] };
        let v = &st.minions[opp.index()];
        if v.present() {
            return (!v.ready()).then_some(opp);
        }
        if !v.is_ally() || st.seats[v.owner_seat().index()].ousted {
            return None;
        }
        match v.kind {
            crate::state::MinionKind::Ally { card, id, .. } => {
                let c = &st.cards[id.index()];
                let in_ash = st.seats[c.owner.index()]
                    .ash
                    .pairs()
                    .any(|(k, copy)| k == card && copy == *c.copy);
                (in_ash && !st.controls_unique_copy(seat, card)).then_some(opp)
            }
            crate::state::MinionKind::CryptAlly(card) => {
                let in_ash = st.seats[v.owner_seat().index()]
                    .ash_crypt
                    .pairs()
                    .any(|(k, copy)| k == card && copy == *v.copy);
                (in_ash && !st.controls_copy(seat, card)).then_some(opp)
            }
            crate::state::MinionKind::Token { card, .. } => st.seats[v.owner_seat().index()]
                .removed
                .pairs()
                .any(|(k, copy)| k == card && copy == *v.copy)
                .then_some(opp),
            _ => None,
        }
    }

    fn take_last_combat_opponent(&mut self, seat: SeatId, opp: MinionId, ally_life: u8) {
        if self.state.minions[opp.index()].present() {
            let v = &mut self.state.minions[opp.index()];
            v.in_torpor = false;
            v.incapacitated = false;
            if v.is_ally() && v.blood == 0 {
                v.raise_blood(ally_life);
            }
            self.take_control(opp, seat, crate::control::ControlTerm::ForGood);
            return;
        }
        let kind = self.state.minions[opp.index()].kind;
        let owner_seat = self.state.minions[opp.index()].owner_seat();
        match kind {
            crate::state::MinionKind::Ally { card, id, .. } => {
                let (card_owner, copy) = {
                    let c = &self.state.cards[id.index()];
                    (c.owner, *c.copy)
                };
                let heap = &mut self.state.seats[card_owner.index()];
                let Some(pos) = heap.ash.pairs().position(|(k, cp)| k == card && cp == copy) else {
                    return;
                };
                heap.ash.take(pos);
                heap.unmark_burned(copy);
                heap.burned_allies.0.retain(|&cp| cp != copy);
                heap.burned_minion_cards.0.retain(|&(cp, _, _)| cp != copy);
                let c = &mut self.state.cards[id.index()];
                c.in_play = true;
                c.controller = seat;
                c.controller_override = crate::state::Sparse(0);
                c.locked = false;
                c.contested = false;
                c.out_of_play = false;
                self.push_mode_layers(id);
                let v = &mut self.state.minions[opp.index()];
                v.in_play = true;
                v.take_for_good(seat);
                v.in_torpor = false;
                v.incapacitated = false;
                v.locked = false;
                v.recruited = false;
                v.raise_blood(ally_life);
                self.enter_card_contest(opp);
            }
            crate::state::MinionKind::CryptAlly(card) => {
                let copy = *self.state.minions[opp.index()].copy;
                let heap = &mut self.state.seats[owner_seat.index()];
                let Some(pos) = heap
                    .ash_crypt
                    .pairs()
                    .position(|(k, cp)| k == card && cp == copy)
                else {
                    return;
                };
                heap.ash_crypt.take(pos);
                heap.unmark_burned(copy);
                heap.burned_allies.0.retain(|&cp| cp != copy);
                let v = &mut self.state.minions[opp.index()];
                v.in_play = true;
                v.take_for_good(seat);
                v.in_torpor = false;
                v.incapacitated = false;
                v.locked = false;
                v.recruited = false;
                v.raise_blood(ally_life);
                self.enter_card_contest(opp);
            }
            crate::state::MinionKind::Token { card, .. } => {
                let copy = *self.state.minions[opp.index()].copy;
                let rem = &mut self.state.seats[owner_seat.index()].removed;
                let Some(pos) = rem.pairs().position(|(k, cp)| k == card && cp == copy) else {
                    return;
                };
                rem.take(pos);
                let v = &mut self.state.minions[opp.index()];
                v.in_play = true;
                v.take_for_good(seat);
                v.in_torpor = false;
                v.incapacitated = false;
                v.locked = false;
                v.recruited = false;
                v.raise_blood(ally_life);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `Terms` appearing on an in-play or vampire ability is handled in
    /// `Engine::ability_terms_feasible` (never a play-only variant).
    #[test]
    fn every_ability_terms_is_covered_by_ability_gate() {
        let supported = |t: Terms| {
            matches!(
                t,
                Terms::OtherOwnReadySuperiorDiscipline
                    | Terms::InferiorDiscipline
                    | Terms::AnyDiscipline
                    | Terms::EmployFromHand(_)
                    | Terms::EmployFromHandIgnoring(_)
                    | Terms::EquipFromHand {
                        blood_share: false,
                        ..
                    }
                    | Terms::RemoveFromAnyAsh { .. }
                    | Terms::RemoveFromPreyAsh { .. }
                    | Terms::ActingHandCard(_)
                    | Terms::DirectedHandCard
                    | Terms::CombatPlayedAshCard
                    | Terms::ActionCombatPlayedAshCard
                    | Terms::AshCard
                    | Terms::OwnAshVampire
                    | Terms::PreyAshPair
                    | Terms::Discard { .. }
                    | Terms::DiscardAny { .. }
                    | Terms::DiscardSameName(_)
                    | Terms::XBloodToOneAboveIntercept
                    | Terms::XUnlockedHeld(_)
                    | Terms::XPool
                    | Terms::XCounters
                    | Terms::Count { .. }
                    | Terms::XPoolUpTo(_)
                    | Terms::XBlood
                    | Terms::XCountersAboveTargetCapacity
                    | Terms::LifeFromTarget
                    | Terms::VampireToHoldTarget { .. }
            )
        };
        let mut checked = 0;
        let mut unsupported = Vec::new();
        for d in cards::defs::DEFS.iter() {
            for a in d.abilities {
                if let Some(t) = a.terms {
                    checked += 1;
                    if !supported(t) {
                        unsupported.push(format!("{}: {t:?}", d.name));
                    }
                }
            }
        }
        for v in cards::vampires::VAMPIRES.iter() {
            for a in v.abilities {
                if let Some(t) = a.terms {
                    checked += 1;
                    if !supported(t) {
                        unsupported.push(format!("{}: {t:?}", v.name));
                    }
                }
            }
        }
        assert!(checked > 20, "expected abilities with terms, saw {checked}");
        assert!(
            unsupported.is_empty(),
            "abilities with ungated/play-only terms:\n{}",
            unsupported.join("\n")
        );
    }
}
