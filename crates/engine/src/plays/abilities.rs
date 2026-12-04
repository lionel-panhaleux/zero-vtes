//! In-play and vampire ability enumeration, legality gate, terms, and
//! resolution.

use super::*;

impl Engine {
    /// Card `id`'s unlock ability was used this phase (Kindred Society
    /// Games).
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

    /// A copy left `h` unpaid: the copies still on it all paid, it unlocks
    /// (rules-qa 126.105: RTR 19951017's "burn 1 blood to prevent one of
    /// the Games from moving on").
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

    /// Has every other card that keeps `h` from unlocking as normal (on it,
    /// or a clan's: Children of Osiris) had its own unlock paid this phase?
    /// Copies are never merged (advanced rules §1.15): two Nightmare Curses
    /// cost 2 pool, and one without the option ([AUS][CHI]) holds the
    /// minion; rules-qa 121.105.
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
                    // Two copies of Children of Osiris cost 1 blood total
                    // (owner, rules-qa 131.1): paying any copy releases the
                    // clan hold.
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

    /// What unlocking or waking minions, or letting them block as if
    /// unlocked, costs the user of `effects` more out of their turn (Burden
    /// the Mind): each minion `Effect::unlocks` reaches, once.
    pub(crate) fn unlock_toll(
        &self,
        effects: &[Effect],
        actor: Option<MinionId>,
        target: Target,
        host: Option<MinionId>,
        picks: &[Option<MinionId>],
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
                Some(U::Acting) => self.action.as_ref().map(|a| a.acting).into_iter().collect(),
                Some(U::Blocker) => self
                    .action
                    .as_ref()
                    .and_then(|a| a.blocker)
                    .into_iter()
                    .collect(),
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

    /// Lock `n` unlocked cards of kind `h` on minion `m`, `first` first
    /// (Aye: "lock three of his Aye"; Brutal Influence's Orun).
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

    /// In-play abilities `seat` may use in `window`: host abilities of its
    /// cards and granted actions of any card in play ("Vampires can call a
    /// referendum …"); each actor branch finds the candidate users,
    /// `ability_gate` checks them.
    pub(crate) fn ability_options(&self, seat: SeatId, window: Window) -> Vec<Choice> {
        let st = &self.state;
        let mut out = Vec::new();
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            // A contested card is out of play: nothing printed on it
            // applies; nor on a card that became another (Enhanced
            // Coagulant).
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
                    // The controller picks the ability's target (a hunting
                    // ground: "a ready vampire you control can gain 1 blood").
                    Actor::Controller | Actor::ControllersPrey => {
                        if gate(None).is_none() {
                            continue;
                        }
                        for target in self.ability_targets(seat, source, ability, c.host) {
                            // A vampire younger than this card's counters
                            // (Pit of Contemplation).
                            if let (true, Target::Minion(t)) = (
                                ability.target.is_some_and(|sp| {
                                    sp.filter
                                        .contains(&Requirement::TargetCapacityBelowCounters)
                                }),
                                target,
                            ) {
                                let cap = st.capacity_by(t, seat).unwrap_or(u8::MAX);
                                if cap >= c.counters {
                                    continue;
                                }
                            }
                            // "Counters … equals or exceeds the amount of
                            // blood on a vampire" (Form of Corruption).
                            if let (true, Target::Minion(t)) = (
                                ability.target.is_some_and(|sp| {
                                    sp.filter.contains(&Requirement::TargetBloodAtMostCounters)
                                }),
                                target,
                            ) {
                                if st.minions[t.index()].blood > c.counters {
                                    continue;
                                }
                            }
                            out.push(use_card(id, ai, None, target));
                        }
                    }
                    // The acting minion, whoever controls the card ("an
                    // Anarch can burn 1 blood … as they announce a bleed
                    // action", Club Illusion).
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
                    // Kaymakli Fragment: the bearer's opponent in combat.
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
                    // The user's combatant, whoever controls the card
                    // (Watchtower: The Wolves Feed's strike).
                    Actor::Combatant => {
                        let Some(m) = self
                            .combat
                            .as_ref()
                            .and_then(|cb| cb.side_of(seat).map(|i| cb.sides[i].minion))
                        else {
                            continue;
                        };
                        if gate(Some(m)).is_some() {
                            out.push(use_card(id, ai, Some(m), Target::None));
                        }
                    }
                    // Any ready vampire of the user's, whoever controls the
                    // card (Carver's Meat Packing and Storage).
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
                    // Any unlocked vampire of the user's, in torpor too,
                    // out of any combat (Madness Network's Malkavians).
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
                    // The chosen vampire's controller, the vampire in
                    // play (in torpor too; not uncontrolled: PIB 20150522).
                    Actor::ChosenController => {
                        let Some(&m) = c.chosen.first() else {
                            continue;
                        };
                        if !st.minions[m.index()].present() || gate(None).is_none() {
                            continue;
                        }
                        out.push(use_card(id, ai, None, Target::None));
                    }
                    // "Methuselahs can …": any Methuselah, in their own
                    // window, whoever controls the card.
                    Actor::Methuselah => {
                        if gate(None).is_some() {
                            for target in self.ability_targets(seat, source, ability, None) {
                                out.push(use_card(id, ai, None, target));
                            }
                        }
                    }
                    // The host's controller uses it (a card put on another
                    // Methuselah's vampire is theirs to use) — for the host,
                    // or, from out of the combat, for its controller's
                    // combatant (Underbridge Stray's press).
                    Actor::Host
                    | Actor::ForOwnCombatant
                    | Actor::HostOutOfCombat
                    | Actor::HostAnyCombat => {
                        let for_own = ability.actor == Actor::ForOwnCombatant;
                        // An unhosted card works for its controller's
                        // combatant (Dance of the Dead).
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
                        // In combat, the host must be the seat's combatant
                        // (rules-qa 15.2), or the seat have one, for its own
                        // combatant; a host out of any Methuselah's combat
                        // for `HostOutOfCombat` (Abjure, 98.2).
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
                        // A target of its own (War Ghoul's rush).
                        for target in self.ability_targets(seat, source, ability, Some(host)) {
                            if declares.is_some()
                                && !self.may_direct_ability(seat, host, target, ability)
                            {
                                continue;
                            }
                            out.push(use_card(id, ai, declares.map(|_| host), target));
                        }
                    }
                    Actor::ActingCandidate => {
                        self.candidate_uses(seat, window, source, ai, c.host, &mut out)
                    }
                    // A referendum's grant (Rant!, Emissary): any
                    // Methuselah's ready minions, locked too.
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
                    // Any vampire's action granted by the card (Cold
                    // Amber's Hold), whoever controls it.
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

    /// The checks every in-play ability passes, a card's or a vampire's,
    /// for the candidate `user`: its phase, its limits, a payable cost, a
    /// granted action its actor may take, every requirement
    /// (`cards::slots`). Returns the ability's user.
    pub(super) fn ability_gate(
        &self,
        seat: SeatId,
        window: Window,
        source: AbilitySource,
        ai: u8,
        user: Option<MinionId>,
    ) -> Option<AbilityUser> {
        let st = &self.state;
        let ability = self.ability_mode(source, ai);
        let u = self.ability_user(source, ai, seat, user);
        let card = match source {
            AbilitySource::Card(id) => Some(id),
            AbilitySource::Vampire(_) => None,
        };
        if u.seat != seat {
            return None;
        }
        // Carver's hostage counters: cannot be moved to the ready region.
        if u.host.is_some_and(|h| st.minions[h.index()].hostage > 0)
            && ability.effects.contains(&Effect::HostLeavesTorpor)
        {
            return None;
        }
        // "Steal this card": never from oneself (rules-qa 90.4).
        if card.is_some_and(|c| st.card_controller(c) == seat)
            && ability
                .effects
                .contains(&Effect::DeclareAction(ActionKind::StealCard))
        {
            return None;
        }
        // Equipment stolen this round: unusable until the next (rulebook
        // "Steal Equipment"; LSJ 19980206).
        if card.is_some_and(|c| {
            self.combat
                .as_ref()
                .is_some_and(|cb| cb.stolen_this_round.contains(&c))
        }) {
            return None;
        }
        // Its phase ("during your minion phase", Lord Tremere).
        if ability.requires.contains(&Requirement::OthersMinionPhase)
            && !self.in_others_minion_phase(seat)
            || ability.requires.contains(&Requirement::OwnMinionPhase)
                && !self.in_own_minion_phase(seat)
            || ability.requires.contains(&Requirement::InMasterPhase)
                && self.phase() != crate::game::Phase::Master
        {
            return None;
        }
        // "During X" abilities: once per phase per copy (rules-qa 6.6) —
        // per mode with `Limit::PerPhaseEach`. Not an ability paid with a
        // master phase action (Open War, Twilight Camp): as often as they
        // are spent.
        let per_mpa = ability.effects.contains(&Effect::SpendMasterPhaseAction);
        if window.is_phase()
            && !per_mpa
            && ability.limit != Some(Limit::PerPhaseEachTarget)
            && st
                .phase_uses
                .contains(&phase_key(source, ai, ability.limit))
        {
            return None;
        }
        // The same effect twice a phase (Carfax Abbey's second pick, with a
        // baron): the later waits for the earlier, the options being the
        // same.
        if ability.limit == Some(Limit::PerPhaseEach)
            && source.abilities(st)[..ai as usize]
                .iter()
                .enumerate()
                .any(|(bi, b)| {
                    b.limit == Some(Limit::PerPhaseEach)
                        && b.effects == ability.effects
                        && b.windows == ability.windows
                        && !st
                            .phase_uses
                            .contains(&phase_key(source, bi as u8, b.limit))
                })
        {
            return None;
        }
        // Per-copy limits ("each combat", "once each turn": by any
        // vampire, attempted — Black Forest Base, LSJ 20091224). Kevlar
        // Vest's gun branch stays usable while points are left (rules-qa
        // 10.3).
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
            return None;
        }
        // Decompose [THN]: a press its user cannot pay for is not offered.
        if let Some(m) = u
            .actor
            .or(u.host)
            .filter(|_| cards::gives_press(ability.effects))
        {
            let tax = st.press_tax(m);
            if tax > 0 && st.minions[m.index()].blood < tax {
                return None;
            }
        }
        // A card in play played with Fortitude: its prevention not under a
        // Fortitude-proof strike (Ablative Skin; LSJ 19990216).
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
                return None;
            }
        }
        // Personal Scourge: no equipment's prevention this round.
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
                return None;
            }
        }
        // Death of the Drum: a prevention ability of a card not played with
        // one of its Disciplines, or of no card, barred this round.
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
                    return None;
                }
            }
        }
        // Din of the Damned: a power's reaction granting intercept its user
        // cannot pay for.
        if let (AbilitySource::Card(id), Some(m)) = (source, u.actor.or(u.host)) {
            let toll = self.intercept_toll(st.cards[id.index()].card, ai);
            if toll > 0 && st.minions[m.index()].blood < toll {
                return None;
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
            return None;
        }
        if let Some(terms) = ability.terms {
            if !self.ability_terms_feasible(seat, card, u, terms) {
                return None;
            }
        }
        // Raw Recruit: no vampire held on it (made a Gargoyle already).
        if ability
            .effects
            .contains(&Effect::HeldVampireBecomesGargoyle)
            && !matches!(source, AbilitySource::Card(c) if st.cards[c.index()].held_vampire.is_some())
        {
            return None;
        }
        // Legion: no master Discipline card in hand or ash heap.
        if ability.effects.contains(&Effect::FledglingFromNamedMaster) {
            let z = &st.seats[seat.index()];
            if crate::state::master_disciplines(&z.hand).is_empty()
                && crate::state::master_disciplines(&z.ash).is_empty()
            {
                return None;
            }
        }
        // Filchware's Pawn Shop: no equipment in any ash heap, nothing to
        // name.
        if ability.effects.contains(&Effect::EquipFromAnyAsh)
            && !u
                .actor
                .is_some_and(|m| !self.ash_equipment_for(m).is_empty())
        {
            return None;
        }
        // Patrizia Giovanni: no retainer of the ash heap she may employ,
        // nothing to name.
        if let Some(of) = ability.effects.iter().find_map(|e| match e {
            Effect::EmployFromOwnAsh(of) => Some(*of),
            _ => None,
        }) {
            if !u.actor.is_some_and(|m| {
                !self
                    .ash_retainers(seat, m, of, action_blood(ability.effects))
                    .is_empty()
            }) {
                return None;
            }
        }
        // "Burn X pool": payable, down to 0 at most (The Uncoiling).
        if let (true, Some(id)) = (
            ability.effects.contains(&Effect::PayPoolPerOtherEvent),
            card,
        ) {
            if st.seats[seat.index()].pool < st.other_events(id) as i32 {
                return None;
            }
        }
        if let (Some(id), Some(host)) = (card, u.host) {
            let c = &st.cards[id.index()];
            // "Cannot use equipment during the resulting combat" (Form of
            // the Bat).
            if (cards::is_equipment_in_play(c.card) || cards::becomes_weapon(c.card))
                && (self.combat.as_ref().is_some_and(|cb| {
                    cb.side_of_minion(host)
                        .is_some_and(|i| cb.sides[i].equipment_barred())
                }) || st.bears(host, cards::Modifier::BearerCannotUseEquipment))
            {
                return None;
            }
            // Gift of Bellona [VAL]: not in the combat's first round.
            if self.combat.as_ref().is_some_and(|cb| cb.round == 1)
                && self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.idle_weapon == Some(id))
            {
                return None;
            }
            // Anachronism: no ranged weapon used.
            if st.ranged_barred(host, c.card) {
                return None;
            }
            let weapon = cards::is_weapon(c.card)
                || LIBRARY[c.card as usize]
                    .labels
                    .contains(&crate::library::Label::Gun);
            if st.weapon_unusable(id)
                || weapon && self.action.as_ref().is_some_and(|a| a.no_weapons)
            {
                return None;
            }
        }
        // Effect-derived combat legality (a dodge under a grapple).
        if let Some((cb, i)) = self
            .combat
            .as_ref()
            .zip(u.actor)
            .and_then(|(cb, m)| cb.side_of_minion(m).map(|i| (cb, i)))
        {
            if !cb.allows_from(st, ability, i, card) {
                return None;
            }
            // Target Leg: no card's ability requires them.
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
                return None;
            }
        }
        // A granted action ("this vampire can bleed as a Ⓓ action", Codex
        // of the Edenic Groundskeepers): declared in the minion phase by
        // its actor, ready and unlocked; one bleed a turn, the same copy
        // once a turn (rules-qa 1.4).
        if let (Some(kind), Some(m)) = (declared_kind(ability), u.actor) {
            let action = source.action_id(st, ai);
            let out_of_turn = window == Window::OthersMinionPhaseEnd;
            if !self.may_take_granted(seat, m, kind, action, out_of_turn) {
                return None;
            }
            // Minor Boon's player, bled at as the prey (PIB 20130711).
            if kind == ActionKind::Bleed
                && ability.target.is_none_or(|t| t.kind != TargetKind::Seat)
                && st.bleed_barred(m, st.prey(seat))
            {
                return None;
            }
            // One political action per minion per turn (rulebook
            // "Political Action"); not one Delaying Tactics canceled.
            if kind == ActionKind::Political
                && (st.minions[m.index()].political_this_turn
                    || st.seats[seat.index()].forbidden_political.contains(&action))
            {
                return None;
            }
            // No action a Gehenna event provides for Karen (LSJ 20100121).
            if card.is_some_and(|id| {
                LIBRARY[st.cards[id.index()].card as usize]
                    .labels
                    .contains(&Label::Gehenna)
            }) && st.gehenna_immune(m)
            {
                return None;
            }
            if ability.effects.iter().any(|e| match e {
                Effect::CallReferendum(r) => !r.feasible(st, seat, m, ability),
                _ => false,
            }) {
                return None;
            }
        }
        // Burden the Mind's toll on an unlock, payable (D3).
        if self.unlock_toll(ability.effects, u.actor, Target::None, u.host, &[])
            > st.seats[seat.index()].pool
        {
            return None;
        }
        // Taking a unique card whose copy the user controls: no voluntary
        // self-contest (rulebook "Contested Cards"; Powerbase: Zürich, and
        // Berlin's steal referendum: rules-qa 121.119, 90.4).
        if let AbilitySource::Card(id) = source {
            let takes = ability.effects.iter().any(|e| match e {
                Effect::UserTakesThisCard => true,
                Effect::CallReferendum(r) => r.effect == cards::RefEffect::StealSource,
                _ => false,
            });
            if takes && st.controls_unique_copy(seat, st.cards[id.index()].card) {
                return None;
            }
        }
        ability
            .requires
            .iter()
            .all(|&r| self.ability_holds(r, seat, source, ability.actor, u))
            .then_some(u)
    }

    /// Does requirement `r` of an in-play ability hold for its user `u`:
    /// read by name where only the engine knows it, then by the card's,
    /// the host's and the play's evaluators?
    fn ability_holds(
        &self,
        r: Requirement,
        seat: SeatId,
        source: AbilitySource,
        actor: Actor,
        u: AbilityUser,
    ) -> bool {
        use Requirement as R;
        let st = &self.state;
        let reader = if r.reads_capacity() {
            source.player(st)
        } else {
            seat
        };
        let engine = match (r, source) {
            // "… you control can …" (Alamut, Dead Pool, The Gate of
            // Acheron): the card's controller's only.
            (R::YouControlThisCard, AbilitySource::Card(id)) => st.card_controller(id) == seat,
            // "… controlled by another Methuselah can …" (The Rack, The
            // Uncoiling).
            (R::OthersControlThisCard, AbilitySource::Card(id)) => st.card_controller(id) != seat,
            // "That Methuselah may …" (Hand Intervention): the chosen one.
            (R::UserIsAgainst, AbilitySource::Card(id)) => {
                st.cards[id.index()].against.contains(seat)
            }
            // A copy of an earlier stored card is the same choice: offered
            // once (Aaron Fletcher's three).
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
            // "This vampire can …" (Haven Uncovered); Melange's "this
            // reacting vampire".
            (R::ActorIsHost, AbilitySource::Card(id)) => {
                u.actor.is_some() && st.cards[id.index()].host == u.actor
            }
            // The acting minion, whoever uses it (Draba's controller).
            (R::ActingIsHost, AbilitySource::Card(id)) => {
                let acting = self.action.as_ref().map(|a| a.acting);
                acting.is_some() && st.cards[id.index()].host == acting
            }
            (R::NotHost, AbilitySource::Card(id)) => {
                u.actor.is_none() || st.cards[id.index()].host != u.actor
            }
            // "Any other Gangrel" (Lord Ashton).
            (R::NotHost, AbilitySource::Vampire(h)) => u.actor != Some(h),
            (R::HostNotInvolved, _) => u.host.is_some_and(|h| {
                self.action.as_ref().is_none_or(|a| {
                    a.acting != h && a.state != crate::actions::ActionState::Attempt(h)
                })
            }),
            // "Older vampires can burn this card" (Dive into Madness).
            (R::ActorOlderThanHost, AbilitySource::Card(id)) => {
                match (u.actor, st.cards[id.index()].host) {
                    (Some(a), Some(h)) => st.younger_by(h, a, st.cards[id.index()].owner),
                    _ => false,
                }
            }
            // The Holds: a copy of the card on it in its controller's hand.
            (R::HandHasStoredCopy, AbilitySource::Card(id)) => {
                let c = &st.cards[id.index()];
                c.stored
                    .to_cards()
                    .first()
                    .is_some_and(|k| st.seats[st.card_controller(id).index()].hand.contains(k))
            }
            // Magazine: its gun striking, unloaded.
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
            // Garrote: "this strike", dodged or not (ANK 20210612).
            (R::StrikingWithSource, AbilitySource::Card(id)) => {
                self.combat.as_ref().is_some_and(|c| {
                    u.actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                        let s = &c.sides[i];
                        s.strike_source == Some(id) || s.resolved_with == Some(id)
                    })
                })
            }
            // "Any Camarilla vampire older than that anarch" (Emissary).
            (R::ActorOlderThanChosen, AbilitySource::Card(id)) => {
                match (u.actor, st.cards[id.index()].chosen.first()) {
                    (Some(a), Some(&c)) => st.younger_by(c, a, st.cards[id.index()].owner),
                    _ => false,
                }
            }
            // "Any Gargoyle enslaved to this vampire" (Jar of Skin Eaters):
            // its controller's slave of the bearer's clan (rules-qa 84.9).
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
            // Joumlon's Axe: the round's initial strike made with it, or
            // still free to be (LSJ 20001126).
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
            // "Not usable the round it is put in play" (Molotov Cocktail).
            (R::NotPlacedThisRound, AbilitySource::Card(id)) => self
                .combat
                .as_ref()
                .is_none_or(|c| !c.placed_this_round.contains(&id)),
            // "If an older vampire blocks Iris" (Iris Bennett).
            (R::ActingIsHost, AbilitySource::Vampire(h)) => {
                self.action.as_ref().is_some_and(|a| a.acting == h)
            }
            // A slave fighting in place of its master's clan (advanced
            // rules §5.7.2).
            (R::ActingOfHostsMasterClan, AbilitySource::Vampire(h)) => {
                let clan = st.slave_clan(h);
                clan.is_some()
                    && self
                        .action
                        .as_ref()
                        .is_some_and(|a| st.minions[a.acting.index()].clan() == clan)
            }
            (R::HostMayWake, _) => u.host.is_some_and(|h| self.may_wake(h, u.seat)),
            // "An action directed at Edward" (Edward Vignes).
            (R::ActionTargetsHost, AbilitySource::Vampire(h)) => {
                self.action.as_ref().is_some_and(|a| {
                    a.directed_seat(st).is_some() && a.target_minions().any(|t| t == h)
                })
            }
            // "An action by an ally or a younger vampire you control"
            // (Abderrahim): "you" its user, "younger" as its player reads it.
            (R::OwnActingAllyOrYounger, AbilitySource::Vampire(h)) => {
                self.action.as_ref().is_some_and(|a| {
                    a.seat == seat
                        && (st.minions[a.acting.index()].is_ally()
                            || st.younger_by(a.acting, h, source.player(st)))
                })
            }
            // "Each older Toreador" (Mustafa).
            (R::ActorOlderThanHost, AbilitySource::Vampire(h)) => u
                .actor
                .is_some_and(|a| st.younger_by(h, a, source.player(st))),
            // "Any Giovanni older than the oldest ready Giovanni you
            // control" (Benedict Giovanni, Agent).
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
            // "The chosen Assamite can …" (Priority Contract).
            (R::ActorIsChosen, AbilitySource::Card(id)) => {
                u.actor.is_some() && st.cards[id.index()].chosen.first() == u.actor.as_ref()
            }
            (R::ActorChosenForThisAction, AbilitySource::Card(id)) => u.actor.is_some_and(|m| {
                self.action
                    .as_ref()
                    .is_some_and(|a| a.chosen_for.contains(&(id, m)))
            }),
            (R::ActorAmongChosen, AbilitySource::Card(id)) => u
                .actor
                .is_some_and(|a| st.cards[id.index()].chosen.contains(&a)),
            // Oppugnant Night: the Blood Brothers of its player's circle.
            (R::ActorOfByCircle, AbilitySource::Card(id)) => st.cards[id.index()]
                .by
                .is_some_and(|b| u.actor.is_some_and(|m| b == m || st.same_circle(b, m))),
            // Read live (rules-qa D13): "this Gargoyle" gone, no master.
            (R::ActorIsBysMaster, AbilitySource::Card(id)) => st.cards[id.index()]
                .by
                .filter(|b| st.minions[b.index()].in_play)
                .and_then(|b| st.slave_clan(b))
                .is_some_and(|clan| {
                    u.actor
                        .is_some_and(|m| st.minions[m.index()].clan() == Some(clan))
                }),
            (R::HostActing, AbilitySource::Card(id)) => self
                .action
                .as_ref()
                .is_some_and(|a| st.cards[id.index()].host == Some(a.acting)),
            (R::ActingIsChosen, AbilitySource::Card(id)) => self
                .action
                .as_ref()
                .is_some_and(|a| st.cards[id.index()].chosen.first() == Some(&a.acting)),
            (R::ActingIsBy, AbilitySource::Card(id)) => {
                u.actor.is_some() && st.cards[id.index()].by == u.actor
            }
            // Melange: bleeding the controller of the minion the card is on.
            (R::BleedAgainstHostController, AbilitySource::Card(id)) => {
                self.action.as_ref().is_some_and(|a| {
                    a.bleed_target.is_some()
                        && st.cards[id.index()]
                            .host
                            .map(|h| st.minions[h.index()].owner)
                            == a.bleed_target
                })
            }
            // "If the opposing vampire is burned during this weapon's
            // strike resolution" (Sword of the Archangel).
            (R::WeaponBurnedOpponent, AbilitySource::Card(id)) => self
                .combat
                .as_ref()
                .is_some_and(|cb| cb.burned_by.contains(&id)),
            (R::SourceHeldWhenBlocking, AbilitySource::Card(id)) => self
                .combat
                .as_ref()
                .is_some_and(|cb| cb.held_at_block.contains(&id)),
            // The host's own block attempt (Larry, Angelica); a combat it
            // is not in (Huldu, Saulot's Guiding Wisdom: "another minion").
            (R::HostAttempting, _) => self.action.as_ref().is_some_and(|a| {
                u.host
                    .is_some_and(|h| a.state == crate::actions::ActionState::Attempt(h))
            }),
            (R::AttemptingNotHost, _) => self.action.as_ref().is_some_and(
                |a| matches!(a.state, crate::actions::ActionState::Attempt(m) if Some(m) != u.host),
            ),
            (R::HostNameUnusedThisAction, AbilitySource::Card(id)) => {
                let card = st.cards[id.index()].card;
                self.action
                    .as_ref()
                    .is_some_and(|a| u.host.is_some_and(|h| !a.named_uses.contains(&(h, card))))
            }
            // A [REACTION] power: as a reaction card's player (advanced
            // rules §1.5.1; LSJ 20070403), not barred with reaction cards
            // (Unleashing the Bestial Soul) unless powers are named (Psalm of
            // the Damned).
            (R::HostMayReact, _) => self.action.as_ref().is_some_and(|a| {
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
            // "Only usable by a locked imbued" (Vigilance): no wake needed.
            (R::HostMayReactLocked, _) => self.action.as_ref().is_some_and(|a| {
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
            // "Unlock and attempt to block" (Under Siege): a vampire that
            // could — or the one attempting (ANK 20181122-2).
            (R::CanAttemptBlock, _) => u.actor.is_some_and(|m| {
                self.action
                    .as_ref()
                    .is_some_and(|a| a.state == crate::actions::ActionState::Attempt(m))
                    || self.can_attempt_block(seat, m)
            }),
            _ => true,
        };
        // An `ActingCandidate` ability reads its card for `CardUnlocked`,
        // `CardLocked` and `CountersAtLeast` (Khazar's Diary), `CountersAtMost`
        // (Call the Great Beast) only.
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
            && card.is_none_or(|id| cards::holds_for_card(r, st, id, self.action.as_ref()))
            && u.host.is_none_or(|h| cards::holds_for_host(r, st, h))
            && self.holds_live(r, reader, u.actor)
    }

    /// Has `ability` of `source` spent its per-copy `limit` ("each
    /// combat", "during an action": once per action per copy and ability,
    /// rules-qa 6.6, 9.6, 42.9)?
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

    /// Count a use of `ability` of `source` against its per-copy `limit`.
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

    /// The uses recorded in `ledger`, if it is open (a combat, an action,
    /// a referendum underway; the turn's always).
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

    /// `cards::holds` for `seat` and `actor` in the live action, combat and
    /// referendum, the card in its as-played window if any.
    fn holds_live(&self, r: Requirement, seat: SeatId, actor: Option<MinionId>) -> bool {
        cards::holds(
            r,
            &self.state,
            seat,
            actor,
            self.as_played_top(),
            self.action.as_ref(),
            self.combat.as_ref(),
            self.referendum.as_ref(),
            false,
        )
    }

    /// The targets an ability picks from (no target spec: one untargeted
    /// use).
    fn ability_targets(
        &self,
        seat: SeatId,
        source: AbilitySource,
        ability: &cards::ModeDef,
        host: Option<MinionId>,
    ) -> Vec<Target> {
        self.ability_targets_by(seat, source, ability, host, None)
    }

    fn ability_targets_by(
        &self,
        seat: SeatId,
        source: AbilitySource,
        ability: &cards::ModeDef,
        host: Option<MinionId>,
        actor: Option<MinionId>,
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
                // "Younger" than the minion declaring a granted action, not the
                // card's bearer (Powerbase: Zürich, on none).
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
            // A Methuselah ("look at any Methuselah's hand", SchreckNET).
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
                        .all(|&r| cards::holds_for_seat(r, st, seat, self.action.as_ref(), t))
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
                    // An action a card in play grants requires that card's
                    // clan (LSJ 20080604): Martinelli's Ring's shun.
                    let shunned = match source {
                        AbilitySource::Card(c) => st.shuns_held(id, st.cards[c.index()].card),
                        AbilitySource::Vampire(_) => false,
                    };
                    self.minion_target_qualifies_by(seat, reader, spec, host, actor, id)
                        && !shunned
                        && !(ability.limit == Some(Limit::PerPhaseEachTarget)
                            && st.phase_uses_on.0.contains(&(source, id)))
                        && !(takes && st.controls_vampire_copy(seat, id))
                })
                // In combat with damage pending (engine-checked).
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
                // Gualtiero Ghiberti: its chosen strike's Disciplines.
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

    /// The uses of an action an ability grants its user's minions
    /// (`Actor::ActingCandidate`), per candidate and target.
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
            // "Another Ravnos" (Week of Nightmares): never the actor itself —
            // no action sure to fizzle (rules-qa 17.4).
            let other = ability
                .target
                .is_some_and(|sp| sp.filter.contains(&Requirement::OtherThanActor));
            for target in self.ability_targets_by(seat, source, ability, host, Some(m)) {
                if other && target == Target::Minion(m) {
                    continue;
                }
                // An action at a minion it may not direct actions at (Secure
                // Haven, Shadow Cloak, Blessing of Chaos [DEM]).
                if declared_kind(ability).is_some()
                    && !self.may_direct_ability(seat, m, target, ability)
                {
                    continue;
                }
                out.push(Choice::UseAbility {
                    source,
                    ability: ai as u8,
                    actor: Some(m),
                    target,
                });
            }
        }
    }

    /// Abilities printed on the seat's vampires (`cards::vampires`) usable in
    /// `window`: a vampire's own in its combat (`Actor::Host`), or, in the
    /// combat or out of it, in torpor included (LSJ 20011022), for its
    /// Methuselah's minion in combat (`Actor::ForOwnCombatant`, Opikun); the
    /// acting vampire's, when it bleeds the seat (`Actor::BledMethuselah`, Alex
    /// Wilkins); and another Methuselah's vampire's, used with no minion
    /// (`Actor::OtherMethuselahOfHost`, Chas Giovanni Tello).
    fn vampire_ability_options(&self, seat: SeatId, window: Window, out: &mut Vec<Choice>) {
        let st = &self.state;
        // "This turn, Camarilla vampires you control can …" (Lucinde,
        // Alastor G7): the grant outlives its vampire (rules-qa 74.2).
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
        // Another Methuselah's minions using a vampire's text (Calebros's
        // action, Mustafa's votes): every other seat's vampires.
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
                // "Any other Methuselah can" (Chas Giovanni Tello): no minion.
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
        // Its controller's prey's abilities on a vampire (Keith Moody): the
        // vampires of the user's predator; its controller's predator's
        // (Jacob, The Glitch): the vampires of the user's prey.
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
        // The Methuselah a vampire bleeds (Alex Wilkins): the acting one.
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
                // Granted to its controller's minions: from the grants above
                // (`chosen_this_turn`); an ungated one would never be offered.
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
                // Where the vampire is: in its combat, or out of one
                // (Randall), for a combatant of its Methuselah's.
                let placed = match (ability.actor, cb) {
                    (Actor::Host, Some(cb)) => cb.side_of_minion(m).is_some(),
                    (Actor::ForOwnCombatant, Some(cb)) => cb.side_of(seat).is_some(),
                    (Actor::HostOutOfCombat, Some(cb)) => cb.side_of_minion(m).is_none(),
                    (Actor::ForOwnCombatant | Actor::HostOutOfCombat, None) => false,
                    // Soldat: in the combat or out of it.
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
                // "After a combat involving <him> ends … if the opposing
                // minion is not ready" (Ian Carfax): the combat just over.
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
                // The vampire's printed action ("Sakhar can search your
                // library … as a +1 stealth action"), taken by the vampire
                // itself.
                let declares = declared_kind(ability);
                for target in self.ability_targets(seat, source, ability, Some(m)) {
                    if declares.is_some() && !self.may_direct_ability(seat, m, target, ability) {
                        continue;
                    }
                    // A card with nowhere to go (Luciano Carvalho).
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

    /// `seat`'s own minion phase, at any time of it: between actions or
    /// during one, its combats included (owner, 2026-09-26: rules-qa 26.5 —
    /// Rutor's Hand unlocking a vampire during another's action).
    pub(super) fn in_own_minion_phase(&self, seat: SeatId) -> bool {
        self.state.active == seat
            && (self.action.is_some()
                || matches!(self.flow, Flow::MinionPhase)
                || matches!(&self.flow, Flow::PhaseRotation { resume, .. }
                    if matches!(**resume, Flow::MinionPhase)))
    }

    /// Another Methuselah's minion phase, `seat` holding an impulse in it:
    /// during an action (only minion phase actions exist) or the phase's
    /// rotation (rules-qa 7.9).
    fn in_others_minion_phase(&self, seat: SeatId) -> bool {
        self.state.active != seat
            && (self.action.is_some()
                || matches!(&self.flow, Flow::PhaseRotation { resume, .. }
                    if matches!(**resume, Flow::MinionPhase)))
    }

    /// The vampire of `seat`'s taking Enkil Cog's action, its choice of
    /// action under way (`Flow::CogAction`, under any play or terms).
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

    /// May `host` take the action an ability grants it: in its
    /// Methuselah's minion phase, no action under way, ready and unlocked;
    /// one bleed a turn, and the same granted action once a turn (rules-qa
    /// 1.4, spec §3.8.1). `out_of_turn`: offered as another Methuselah
    /// ends their minion phase (The Ankou, as Enkil Cog: rules-qa 49.6).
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

    /// Use an in-play ability, `seat` the one that chose to. Returns true
    /// when the flow moved on: a granted action was declared, or the user
    /// paid themselves out (`PoolToHostBlood` at 1 pool: ousted, the turn
    /// passed, or a combat of theirs ended) — callers must not restore
    /// their flow then.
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
        // Burden the Mind: its toll paid as the unlock is used.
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
                if self.state.seats[seat.index()].ousted {
                    return moved;
                }
            }
        }
        // Enkil Cog: locked, its vampire takes an action of its
        // Methuselah's choice (rules-qa 49.6).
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
        // Madness Network: the Malkavian using it acts, the card unlocked.
        if mode.effects.contains(&Effect::ActorTakesAnyAction) {
            let minion = actor.expect("the vampire acting");
            self.flow = Flow::CogAction {
                seat: self.state.minions[minion.index()].owner,
                minion,
            };
            return true;
        }
        // A granted action: declared like a card action, the card in play
        // as its source (its referendum and cost are read at resolution).
        if let Some(Effect::DeclareAction(kind)) = mode
            .effects
            .iter()
            .find(|e| matches!(e, Effect::DeclareAction(_)))
        {
            let m = actor.expect("acting minion");
            self.mark_limit(mode.limit, source, ability, actor, seat);
            // "Burn this card to attempt to …" (Hunting the Quarry): burned
            // as the action is declared, not a cost (rules-qa 54.4); its
            // host remembered.
            let burned_host = if mode.effects.contains(&Effect::BurnSourceOnDeclare) {
                let card = source.card();
                let host = self.state.cards[card.index()].host;
                self.burn_card_in_play(card);
                host
            } else {
                None
            };
            // "Can lock this location to … as a … action" (Mobile HQ): a
            // cost, locked even if the action fails (ANK 20221102).
            if mode.effects.contains(&Effect::LockSelf) {
                self.lock_card(source.card());
            }
            self.declare_action(m, *kind, None, None, Some(source));
            // The stealth of a granted action is the card's own ("as a +1
            // stealth political action"), not the rulebook's for political
            // action cards (rules-qa 6.2).
            let stealth = crate::actions::printed_stealth(mode.effects);
            // The Ghouls of Plaza Morería: X counters named now (D1,
            // rules-qa 3.5).
            if mode.terms == Some(Terms::XCounters) {
                let max = self.state.cards[source.card().index()].counters;
                self.interrupts.push(crate::draws::Interrupt::ActionX {
                    seat: self.state.minions[m.index()].owner,
                    minion: m,
                    max,
                });
            }
            // Nickolai: the Discipline named now (D1).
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
            // "Can bleed any Methuselah" (Julia Prima): the Methuselah chosen.
            if let (ActionKind::Bleed, Target::Seat(t)) = (a.kind, target) {
                a.bleed_target = Some(t);
            }
            a.burned_source_host = burned_host;
            // Goth Band: the destination named now (D1).
            if let Some(filter) = mode.effects.iter().find_map(|e| match e {
                Effect::MoveTargetCounterToChosen(f) => Some(*f),
                _ => None,
            }) {
                let seat = self.action.as_ref().expect("action").seat;
                self.interrupts
                    .push(crate::draws::Interrupt::CounterDestination { seat, filter });
            }
            let a = self.action.as_mut().expect("action");
            // Arcane Appraiser: the receiving minion chosen now (rules-digest
            // D1).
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
            // Ghoul Messenger: "if the action is blocked, cancel combat, burn
            // the Messenger, and do not lock the blocking minion", among the
            // acting Methuselah's "if blocked" effects (ANK 20220116).
            if mode.effects.contains(&Effect::BurnSourceIfBlocked) {
                a.burn_if_blocked.push(source.card());
            }
            a.no_combat_if_blocked |= mode.effects.contains(&Effect::CancelCombatIfBlocked);
            // "A … action that <the target> cannot block" (Calebros).
            if let (true, Target::Minion(t)) =
                (mode.effects.contains(&Effect::TargetCannotBlock), target)
            {
                a.barred_blockers.push(t);
            }
            // The target decides whom the action is directed at: the
            // blocking seats and the sequencing order follow (spec §3.1.5).
            if let Some(t) = a.directed_seat(&self.state) {
                let seat = a.seat;
                let order = self.action_order(seat, Some(t));
                let a = self.action.as_mut().expect("action");
                a.order = order.clone();
                a.window = crate::window::OrderedWindow::new(order);
            }
            let a = self.action.as_mut().expect("action");
            // Added to the rulebook's default for the kind (none for a
            // granted action, rules-qa 6.2: the printed stealth only).
            a.base_stealth += stealth;
            // The cards exchanged are named with the announcement, before
            // the as-announced window (LSJ 20000222).
            if mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::ExchangeHandForAsh(_)))
            {
                self.flow = Flow::Exchange { ash: None };
            }
            // The Sargon Fragment, Drozodny: the card named with the
            // announcement (LSJ 20010627).
            let of = mode.effects.iter().find_map(|e| match e {
                Effect::AshCardToHandNamed => Some(crate::cards::CardFilter::Any),
                Effect::AshCardOfToHand(of) => Some(*of),
                // Ambrosius: the retainer named with the announcement (D1).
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
            // Pochtli: up to n named with the announcement (LSJ 20010627).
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
            // Qadir ul-Ghani: the clan named with the announcement (D1).
            if mode.effects.contains(&Effect::ActorBecomesNamedClan) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameClan { seat, minion: m });
            }
            // Malgorzata: the vampire to remove named with the announcement.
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
            // Lázár Dobrescu: the two uncontrolled vampires named with the
            // announcement.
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
            // San Lorenzo de El Escorial: the minion and the blood named
            // with the announcement (D1).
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
            // Imogen: the ash card named with the announcement (D1).
            if let (true, Target::Seat(of)) = (
                mode.effects
                    .contains(&Effect::ExchangeRandomHandForNamedAsh),
                target,
            ) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameTargetAshCard { seat, of });
            }
            // Giovanni del Georgio: the pair named with the announcement
            // (removed at resolution, the action's cost).
            if mode.terms == Some(Terms::PreyAshPair) {
                let seat = self.state.minions[m.index()].owner;
                let of = self.state.prey(seat);
                self.interrupts.push(Interrupt::NameAshPair { seat, of });
            }

            // Legion: the master Discipline card named with the
            // announcement.
            if mode.effects.contains(&Effect::FledglingFromNamedMaster) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameMasterDiscipline { seat });
            }
            // Filchware's Pawn Shop: the equipment named with the
            // announcement, its ash heap first.
            if mode.effects.contains(&Effect::EquipFromAnyAsh) {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts.push(Interrupt::NameAshEquipment {
                    seat,
                    minion: m,
                    from: None,
                });
            }
            // Khazar's Diary: any heap's minion card.
            if mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::RaiseAshMinionRepresented(_)))
            {
                let seat = self.state.minions[m.index()].owner;
                self.interrupts
                    .push(Interrupt::NameAnyAshMinion { seat, from: None });
            }
            // The ash heap's vampire (Hand of Conrad), burned from play
            // (Augustus Giovanni; D1).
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
            // Patrizia Giovanni: the retainer named with the announcement
            // (LSJ 20010627), one she may employ, the action's blood
            // included.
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
            // The ash heap's ally too (Hel-Blá, rules-qa 41.6).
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
        // Ilonka looks at the acting minion's controller's hand, then
        // chooses whether to discard at random: the look comes before
        // the count.
        if let (AbilitySource::Vampire(m), Some(a)) = (source, self.action.as_ref()) {
            if mode
                .effects
                .contains(&Effect::ActingControllerDiscardsAtRandom)
            {
                let viewer = self.state.minions[m.index()].owner;
                self.peek(viewer, a.seat);
            }
        }
        // Terms announced with the use (the master cards to discard, a
        // number of cards): the ability resolves once they are chosen.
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
            // Prejudice's heap is his controller's prey's, read as used.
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

    /// Who uses an ability of `source`: `seat` the Methuselah asked, `user`
    /// the minion using it where the ability does not say (any ready
    /// vampire, the bearer's opponent, a granted action's candidate); read
    /// alike when offered, at terms and at resolution.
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
            // A vampire's own text: the vampire is its host.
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
                    // The vampire using it pays, as its host would; the
                    // controller of the vampire using it is the user, whoever
                    // controls the card (Carver's Meat Packing and Storage).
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
                    // "Methuselahs can …": the one asked, its requirements
                    // read for them (Ventrue Headquarters: "you control").
                    Actor::Methuselah => (seat, None),
                    // The minion declaring the action it grants.
                    Actor::ActingCandidate => (owner(user.expect("the actor")), c.bearer()),
                    // Unhosted (Dance of the Dead): its controller's.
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
        // Combat effects apply to the host, or to the user's minion in combat
        // for an ability used from out of the combat (Opikun).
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

    /// Who uses `choice`, an ability offered to `seat`: the Methuselah, and
    /// the minion using it when one does — the choice's `actor` when it
    /// names one, else its host while the user's own (not a vampire whose
    /// text its controller's prey uses).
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
        // The host, not `u.actor`: from out of the combat, Underbridge
        // Stray's bearer presses for its controller's combatant.
        let minion = actor
            .or(u.host)
            .filter(|m| self.state.minions[m.index()].owner == u.seat);
        Some((u.seat, minion))
    }

    /// Would `seat` using `choice` gain nothing, every effect (costs aside)
    /// scaling with something zero now (Powerbase: Madrid's counters,
    /// rules-qa 73.3; an abstaining vampire's votes, 73.4)? Still offered
    /// (rules-qa 17.4): for an interface hiding such options.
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
        // Read only for a vote: who uses it then.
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
                | Effect::AttemptBlock => {}
                // An unlock-and-attempt by an unlocked minion: legal, "rather
                // useless" (owner, 2026-10-18: General Perfidio Díos, rules-qa
                // 80.4), shown only with opportunities on.
                Effect::UnlockHost
                    if self
                        .ability_user(source, ability, seat, actor)
                        .host
                        .is_some_and(|m| !st.minions[m.index()].locked) =>
                {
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
                // Its stealth applied only if needed (ANK 20231031): early,
                // the reveal gains nothing (Gathii).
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

    /// The definition of an ability, wherever it is printed.
    pub(crate) fn ability_mode(
        &self,
        source: AbilitySource,
        ability: u8,
    ) -> &'static cards::ModeDef {
        source.mode(&self.state, ability)
    }

    /// Terms of an ability: the next card to discard (among those not
    /// picked yet), an X, a Discipline, a card named, a vampire or a card
    /// to employ or equip, an ash heap then a card in it to remove (Luna
    /// Giovanni).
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
            // The heap, then the card in it; a pass once one is removed.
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
            // One card, then the use resolves (the lone Pass elided).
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
                            // One per card: the first copy not picked yet.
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
            // The first pick names the card: one of n copies or more, then
            // further copies of it.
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
                    // One per card: the first copy not picked yet.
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
            // "Up to n": 0 too, a legal no-op.
            Some(Terms::XPoolUpTo(n)) => {
                let pool = self.state.seats[seat.index()].pool.clamp(0, u8::MAX as i32) as u8;
                (0..=pool.min(n)).map(Choice::SetX).collect()
            }
            // X may be 0 (Awe, LSJ 20030502): a legal no-op.
            // Spiridonas: X up to what leaves his "+2" payable.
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
            // An ability's: its host's, not one it has at superior (Vial of
            // Elder Vitae).
            Some(Terms::AnyDiscipline) => {
                let host = self.state.cards[source.card().index()].host.expect("host");
                crate::state::disciplines()
                    .into_iter()
                    .filter(|d| self.state.discipline_level(host, d) < 2)
                    .map(Choice::ChooseDiscipline)
                    .collect()
            }
            // Gaspare Giovanni: a vampire of the user's ash heap.
            Some(Terms::OwnAshVampire) => {
                let seat = self.ability_user(source, ability, seat, user).seat;
                distinct(&self.state.seats[seat.index()].ash_crypt, |_| true)
                    .into_iter()
                    .map(Choice::AshVampire)
                    .collect()
            }
            // One choice per card name: copies are alike.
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
            // A weapon from hand (Fatima al-Faqadi): no blood share.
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

    /// A card of `heap` removed from the game as an ability's terms are
    /// chosen (Luna Giovanni): the cost, paid as picked.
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

    /// The discards picked for an ability's terms paid; then it resolves —
    /// X the number discarded for "discard X" (Angelica), or removed from
    /// ash heaps (Luna Giovanni).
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
        // The cards removed as picked: X their number.
        if let Some(Terms::RemoveFromAnyAsh { .. } | Terms::RemoveFromPreyAsh { .. }) =
            self.ability_mode(source, ability).terms
        {
            self.flow = *resume;
            let x = picked.len() as u8;
            self.resolve_ability(source, ability, target, x, seat, user);
            return;
        }
        // The cost: discards to the ash heap, replaced as any card leaving
        // the hand — or the cards put on the card (Fleshforge Chamber).
        let seat = self.ability_user(source, ability, seat, user).seat;
        picked.sort_unstable_by(|a, b| b.cmp(a));
        let discarded = picked.len();
        // The cards' sameness, read by the effect (Babalawo Alafin).
        let hand = &self.state.seats[seat.index()].hand;
        let same = picked
            .windows(2)
            .all(|w| hand[w[0] as usize] == hand[w[1] as usize]);
        let effects = self.ability_mode(source, ability).effects;
        let store = effects.contains(&Effect::StorePickedFromHand);
        let on_host = effects.contains(&Effect::StorePickedOnHost);
        // Storage Annex: the card on it to the hand first, the picked one
        // on it, neither replaced (PIB 20150224: to the controller's hand).
        if effects.contains(&Effect::SwapPickedWithStored) {
            let on = source.card();
            let i = picked[0] as usize;
            let (c, copy) = self.state.seats[seat.index()].hand.take(i);
            // A card another Methuselah put there: theirs in this hand.
            let put_by = self.state.cards[on.index()].stored_owner;
            for (k, kc) in self.state.cards[on.index()].stored.take_all() {
                if let Some(o) = put_by.filter(|&o| o != seat && kc != crate::copies::CopyId::NONE)
                {
                    self.state.foreign.push((crate::copies::Untracked(kc), o));
                }
                self.state.seats[seat.index()].hand.put(k, kc);
            }
            self.state.cards[on.index()].stored.put(c, copy);
            // Stolen, its new controller's card returns to them (LSJ
            // 20001031, PIB 20121220) — a card of another's put back, to
            // its owner (rules-qa 96.2).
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
                self.state.cards[source.card().index()].stored.put(c, copy);
            } else if let (true, AbilitySource::Vampire(m)) = (on_host, source) {
                self.state.minions[m.index()].stored.0.put(c, copy);
            } else {
                s.to_ash(c, copy);
                if let Some(d) = s.phase_discards.as_mut() {
                    d.push(c);
                }
            }
        }
        // Put on the Chamber (or on Hukros), the card is replaced (owner,
        // 2026-09-26: rules-qa 37.1) — as a discard is.
        self.replace(seat, discarded, None);
        self.flow = *resume;
        let x = match self.ability_mode(source, ability).terms {
            Some(Terms::DiscardAny { .. }) => discarded as u8,
            _ => same as u8,
        };
        self.resolve_ability(source, ability, target, x, seat, user);
    }

    /// The vampires the target card could move onto by `terms`
    /// (`Terms::VampireToHoldTarget`): another than the one it is on, able
    /// to hold it; `seat`'s, in torpor or not (Luciano Carvalho), or any
    /// Methuselah's ready one (Jayne Jonestown).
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

    /// The vampire chosen by an ability's terms (`VampireToHoldTarget`):
    /// the target card moves onto it; then the ability resolves.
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
        // Moved in the unlock phase onto a vampire whose Methuselah's phase
        // it is, its unlock rider is due that phase (rules-digest D10).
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

    /// The card chosen by name for an ability's terms: from the ash heap to the
    /// bottom of the library (Mora, the Death Seer), back to the hand from the
    /// combat's plays, or discarded from the hand of the Methuselah the action
    /// is directed at (Richard de Worde) or of the acting one (Sergei Voshkov)
    /// and replaced; a vampire from the ash heap to the crypt's top (Gaspare
    /// Giovanni); then the ability resolves.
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
            // Henry Taylor: to the top (`Pile::put`).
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
            // Gaspare Giovanni: to the crypt's top (`Pile::put`).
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

    /// The Discipline chosen for an ability's card (Camarilla Vitae Slave),
    /// then the ability resolved.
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

    /// "Search your crypt for a card named …, reveal it and move it to
    /// your uncontrolled region (shuffle afterward)": the first copy, if
    /// any; the crypt shuffled either way (The Mithraeum, Nefertiti).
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

    /// The hand card chosen for an ability's employ terms (Nosferatu
    /// Bestial): the ability resolves employing it.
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

    /// The number chosen for an ability's count terms (Heart of
    /// Nizchetus): the ability resolves with it.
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

    /// Resolve an in-play ability's effects (its terms, if any, chosen:
    /// `x` for a count). Returns true when the flow moved on: the turn
    /// passed or the combat ended.
    fn resolve_ability(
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

    /// As `resolve_ability`, with the hand card its employ terms named.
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
        // Klaus van der Veken: asked first (rules-qa 126.108: each use
        // canceled, no lasting blank).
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

    /// Weapon `w`'s own strike for its bearer `m` — its limit, riders and
    /// source — at +n damage of its kind (RTR 19970630): Lucky Blow, Lam
    /// Into, Anticipation, Decapitate, Strike with Conviction. A strike
    /// card's toll is paid in its cost (`card`), an ability's as the pair
    /// is chosen.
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

    /// The Disciplines an ability's card in play was played with, none for
    /// a vampire's text.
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

    /// A hunting ground's use Klaus van der Veken let resolve.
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

    /// A hunting ground's use Klaus van der Veken canceled: spent, nothing
    /// resolving.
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

    /// Ability `ability` of `source` used: its limit and its phase use.
    fn spend_use(
        &mut self,
        source: AbilitySource,
        ability: u8,
        actor: Option<MinionId>,
        seat: SeatId,
    ) {
        let mode = self.ability_mode(source, ability);
        self.mark_limit(mode.limit, source, ability, actor, seat);
        if mode.windows.iter().any(|w| w.is_phase())
            && !mode.effects.contains(&Effect::SpendMasterPhaseAction)
            && mode.limit != Some(Limit::PerPhaseEachTarget)
        {
            self.state
                .phase_uses
                .push(phase_key(source, ability, mode.limit));
        }
    }

    /// Klaus van der Veken: the Methuselah who may cancel this use of a
    /// hunting ground's ability, its controller's predator holding him.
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
        // A vampire's own text has no library card (`u16::MAX`: no effect
        // of a vampire reads it).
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
        // A weapon's ability used by its combatant bearer: the weapon used
        // this round (Jack Dawson; owner, rules-qa 124.122).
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
        // Decompose [THN]: the press's blood or life, with its use.
        if let Some(m) = actor.or(host).filter(|_| cards::gives_press(mode.effects)) {
            let tax = self.state.press_tax(m);
            if tax > 0 && self.paying(|e| e.state.burn_blood_or_life(m, tax)) {
                self.lifeless(m);
            }
        }
        // Din of the Damned: a power's reaction granting intercept.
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
        // The flow moved on for a Methuselah other than the user (an
        // oust on their turn).
        let mut moved = false;
        for e in mode.effects {
            // Resilient Mind: a card in play it was immune to as played
            // (Form of Corruption, LSJ 20031223).
            if let AbilitySource::Card(c) = source {
                if self
                    .state
                    .spares(*self.state.cards[c.index()].copy, target, *e)
                {
                    continue;
                }
            }
            // Blood Tempering: one more point prevented by its equipment.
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
                // Burned as the as-played window took the use.
                Effect::HostBurnBloodPlayedCost => {}
                Effect::HostCounter(k) => {
                    self.state.add_minion_counter(host.expect("host"), k);
                }
                // As an action card is played, its action not declared yet
                // (rules-qa 96.4): Gracetius.
                Effect::Wake if self.action.is_none() => {
                    self.state
                        .pre_woken
                        .push(actor.or(host).expect("waking minion"));
                }
                Effect::BurnSelf => self.burn_card_in_play(source.card()),
                // Creeping Infection: read before the card burns.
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
                // Husamettin (host, library only) / Deviki Prasanta (target,
                // library or ash, put not played: D2, ANK 20200320).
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
                // Strike with Conviction: the weapon's own strike, its
                // riders and limit, at +n damage.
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
                // Shackles of Enkidu: the user its new controller's anchor.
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
                // Asked only on a master its vampire can pay for (the
                // interrupt's own check).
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
                // The cheaper points first, the weapon's at its rate.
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
                // The prey read now: a new one after an oust (ANK
                // 20230103).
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
                // Reliquary: Biague: "require a Discipline" read on the card
                // (rules-digest D29).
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
                // An ability's pool cost ("lock this location and burn 1
                // pool"), paid down to 0: its user is ousted, nothing more
                // resolves (Michael Harris's range, its combat gone; no
                // votes, Ferraille, LSJ 20081105); the active Methuselah's
                // oust passed the turn.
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
                // Descent into Darkness: the host out of play, to its
                // capacity (it remembers it; RTR 20000501).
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
                // Puppet Master [DOM]: unlock the attached vampire, then
                // take control of it.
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
                // To its owner's uncontrolled region: the Methuselah it
                // returns to, if held temporarily.
                // Yawp Court: the chosen Sabbat vampire into combat with
                // the acting vampire, which acts first, before the
                // referendum.
                Effect::YawpCourtCombat => {
                    let m = actor.expect("the Sabbat vampire");
                    // The action's cost first (LSJ 20080201), then the
                    // location and the vampire lock.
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
                // The Status Perfectus: the acting minion first, barred
                // from striking the first round.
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
                // Marie-Pierre: enter combat with the opposing minion of her
                // clanmate's last combat in the after-resolution window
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
                // "Lock after resolution of a successful bleed against you
                // to enter combat with the acting minion" (The Guardian):
                // both still ready, the acting minion acting first.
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
                    // An ally's starting life caps the move; a vampire's
                    // excess drains off as the engine settles (rules-qa
                    // 41.8).
                    let ally = self.state.minions[t.index()].is_ally();
                    let now = if ally {
                        self.state.cap_starting(t, was.saturating_add(give))
                    } else {
                        was.saturating_add(give)
                    };
                    self.state.set_blood(t, now);
                    // Moved to a vampire that cannot gain it: to the bank.
                    let moved = if !ally || self.state.cannot_gain_blood(t) {
                        give
                    } else {
                        now - was
                    };
                    self.state.lose_blood(h, moved);
                }
                // Blood above the host's capacity drains off as the engine
                // settles (rules-qa 41.8).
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
                // Shahid: X read as the ability resolves.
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
                // Jacob, The Glitch: his controller's hand, drawn back up.
                Effect::DiscardHand => {
                    let c = self.state.minions[host.expect("host").index()].owner;
                    let k = self.state.seats[c.index()].hand.len();
                    self.discard_at_random(c, k);
                    self.draw_up(c);
                }
                // Alicia Barrows: the whole hand looked at.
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
                // Burial Site Hunting Ground: life to a wraith or zombie
                // ally, "not to exceed its starting life".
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
                // Moving pool onto a full vampire is legal, excess draining to
                // the bank (rules-qa 130.3).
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
                // Removed from the game, revealed (public); the Anarch picked
                // next, before any other decision.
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
                // Their last pool ousts them, on their own turn: the turn
                // passes (once the oust applies, with a Boon in some hand).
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
                // Umdava: on the Laibon named, still ready.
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
                // For good, the Diamond Thunderbolt window applying (Alex
                // Wilkins).
                // Persona Non Grata: a legal no-op (`gain_title`).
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
                // Banished: its blood as counters, its cards kept (Count
                // Zaroff; advanced rules §6.4.1).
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
                // The revealed card stays on top (Gathii).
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
                // Mikael Birkholm: the first aim from the top (LSJ 20100511),
                // due as his next play if he meets its requirements; the
                // strike's aim spent either way, the library shuffled.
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
                // Journal of Hrorsh: its Salubri, the cost; Philippe de
                // Marseilles: himself.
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
                // Donatello Giovanni: the chosen vampire, until his
                // controller's next unlock phase.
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
                // The Baron: the hands of those with a ready Giovanni.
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
                // Babalawo Alafin: the two discarded cards were the same.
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
                // Emerald Legionnaire: a copy from the ash heap, if one is
                // still there.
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
                // Nicomedes: the draws are replacements (Infernal Pursuit's
                // extra cards with each; ANK 20180925-1).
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
                // Smear Campaign: to the controller of the card's host,
                // read before the card burns.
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
                    self.state.seats[ctx.seat.index()].dpa -= 1;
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
                // A strike from a card in play (a weapon, Treasured
                // Samadji's dodge) remembers its card: unavailable when the
                // strike resolves, it has no effect (spec §4.10.4).
                Effect::Strike(k) => {
                    let tags = self.in_play_tags(source);
                    self.apply_combat_effect_from(Effect::Strike(k), &ctx, tags);
                    let cb = self.combat.as_mut().expect("combat context");
                    let i = cb.side_of_minion(host.expect("host")).expect("combatant");
                    // A vampire's own strike (Flávio Gonçalves' dodge) has
                    // no card to lose; nor the opposing minion's on the
                    // bearer's card (Kaymakli Fragment: the steal checks it).
                    cb.sides[i].strike_source = match source {
                        AbilitySource::Card(_) if mode.actor == Actor::OpposingCombatant => None,
                        // Burned as its cost (Strike with Conviction): the
                        // strike made, nothing left to lose.
                        AbilitySource::Card(_) if mode.effects.contains(&Effect::BurnSelf) => None,
                        AbilitySource::Card(id) => Some(id),
                        AbilitySource::Vampire(_) => None,
                    };
                    if cb.pair == 0 {
                        cb.sides[i].initial_with = cb.sides[i].strike_source;
                    }
                }
                // Gather: its Gangrel out, unless it would contest one in play.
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
                // The Holds: a copy of the card on it, discarded and replaced.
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
                // Magazine: the ammo's effect on its gun, the ammo's pool
                // cost paid as if played from hand.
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
                // Emissary: its chosen anarch's votes and ballots canceled.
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
                // One point a use; the first use opens the combat's
                // allowance (rules-qa 10.3).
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
                    let sd = &mut cb.sides[i].strike_damage;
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
                // A cost: cards discarded at random from the user's hand,
                // then replaced (Phaibun).
                Effect::DiscardAtRandom(n) => {
                    let k = (n as usize).min(self.state.seats[ctx.seat.index()].hand.len());
                    self.discard_at_random(ctx.seat, k);
                    self.replace(ctx.seat, k, None);
                }
                // Lady Constancia: picked after the discard, never the card
                // discarded ("the other library cards").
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
                // The number picked, capped by the library as the ability
                // resolves; drawn with no discard-down before the same
                // number goes back to the bottom (rules-qa 9.5, 11.1).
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
                // Counted through the polling, none a cast of 0 that may
                // grow.
                Effect::MethuselahVotesPerReadyClan { clan, favor } => {
                    if let Some(r) = self.referendum.as_mut() {
                        let count = crate::referendum::LiveCount::ReadyClan(ctx.seat, clan);
                        let n = r.live_count(&self.state, count) as u8;
                        let id = source.card();
                        r.track(&self.state, crate::referendum::Source::InPlay(id), count);
                        self.methuselah_votes(id, ctx.seat, n, favor)
                    }
                }
                // King's Favor: what that vampire has, up to X.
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
                // Excess over capacity drains (`HuntingGroundBlood`'s).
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
                // The five chosen when more are in play, anyone's (LSJ
                // 20090428).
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
                // Major Boon burned: the Methuselah it remembers pays.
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
                // "+1 vote for each counter on this card" (Powerbase:
                // Madrid), to its target.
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
                // "Move 1 counter from their pool to this card" (Open War):
                // paid down to 0, its user is ousted.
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
                // British Museum: once each turn per minion (its mark only,
                // not another source's unlock).
                Effect::UnlockActing
                    if self
                        .action
                        .as_ref()
                        .is_some_and(|a| a.kind == ActionKind::Equip)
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
                    if let Some(a) = self.action.as_mut() {
                        a.blood_reduction += n;
                    }
                }
                Effect::PayActionWithCountersX => {
                    if let Some(a) = self.action.as_mut() {
                        a.counter_payments.push((source.card(), ctx.x));
                    }
                }
                Effect::PoolToCounterPlusBank { pool, bank } => {
                    self.pay_pool_for_ability(ctx.seat, pool as i32);
                    if !self.state.seats[ctx.seat.index()].ousted {
                        self.state.cards[source.card().index()].counters += pool + bank;
                    }
                }
                Effect::BurnSelfWithoutCounters => {
                    if self.state.cards[source.card().index()].counters == 0 {
                        self.burn_without_counters(source.card());
                    }
                }
                // The Erciyes Fragments: the card named next.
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
                // Its cost before the burn: Therbold Realty's reduction still
                // standing (LSJ 20091124), a blood cost as pool (LSJ
                // 20061207).
                Effect::GainPoolTargetCardCost => {
                    if let Target::Card(c) = target {
                        // Therbold Realty's "1 less blood or pool", a
                        // blood-cost location too (LSJ 20080107).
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
                // Torpid ones too ("you control", D28); not the infernal
                // unlock: no pool for Ruins of Charizel (LSJ 20050228-2).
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
                // Illusory Resources: "reduce a bleed against you by X".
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
                // A move, not an entry: no entry riders; the card's layers
                // (Tainted Spring's boost) end with it out of play.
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
                        // Printed: an additional life (Tainted Spring) lost
                        // with its continuous effects (LSJ 20081213-3).
                        let start = cards::retainer_starting_life(card, r.mode);
                        self.state.cards[c.index()].in_play = false;
                        let m = self.raise_represented(ctx.seat, card, false, owner, copy, of);
                        // Its version's starting life; its life its counters,
                        // not a loss (LSJ 20051116-1).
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
                // Nothing more once the cost ousted the user: no votes
                // (Oxford University, LSJ 20081105).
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
                // Deep Cover Agent: its controller's look, at the card's host.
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
                        self.interrupts.push(Interrupt::MoveBetween {
                            seat: ctx.seat,
                            from,
                            to: None,
                            blood_done: false,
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
                        // The burning card is the event, controlled by its
                        // player, not the Methuselah using it (owner,
                        // 2026-11-28: rules-qa 128.43).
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
                // Discarded down afterward by the engine's discard-down.
                // Scourge of the Enochians: to the predator at once (ANK
                // 20200508-1).
                Effect::PredatorTakesControl => {
                    let c = source.card();
                    if self.state.cards[c.index()].present() {
                        self.predator_takes_control(c, ctx.seat);
                    }
                }
                // Its picks come next, before any other decision.
                // Nosferatu Bestial: the named retainer employed, not an
                // action (LSJ 20080815).
                Effect::EmployNamed | Effect::EquipNamed => {
                    self.apply_card_effect(*e, &ctx, &mut None);
                    // No play resolves to oust a user it paid down to 0
                    // (`resolve_play`): White Lily's weapon.
                    if !self.state.seats[ctx.seat.index()].ousted {
                        self.oust_if_out(ctx.seat);
                    }
                }
                // Distant Friend: its chosen vampire, still in play, as the
                // target of the change.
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
                // Joseph Pander's master phase choice, this card's till the
                // turn ends.
                Effect::ChooseTargetByAbility => {
                    if let (AbilitySource::Card(c), Target::Minion(t)) = (source, ctx.target) {
                        self.state.cards[c.index()].chosen = vec![t];
                    }
                }
                e => match e.family() {
                    Family::Shared => self.apply_shared_effect(e, &ctx, By::Ability(source)),
                    // An action modifier printed on a vampire (Larissa
                    // Moreira, Daria, Aksinya Daclau) or a card in play's
                    // effect on the action (47th Street Royals, Szlachta
                    // Bodyguard, Under Siege, Fever Pitch), +n intercept
                    // for the rest of the action (rules-qa 15.2); offered
                    // in an action's windows only (`cards::families`'
                    // test).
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
                    // A referendum ability's votes and abstentions (Alexa
                    // Draper, Queen Anne, Yoruba Shrine's failure).
                    Family::Vote => self.apply_vote_effect(e, &ctx),
                    Family::Marker => {}
                    Family::Ability => unreachable!("an ability effect without its arm: {e:?}"),
                    f @ (Family::Play | Family::Success | Family::Entry | Family::Rider) => {
                        unreachable!("{f:?} effect in an ability: {e:?}")
                    }
                },
            }
        }
        moved || self.state.seats[ctx.seat.index()].ousted
    }

    /// An ability's pool cost, paid down to 0: its user is ousted — on
    /// their turn the turn passes, else it goes on without them. Whether
    /// the flow moved on (`oust_if_out`).
    pub(crate) fn pay_pool_for_ability(&mut self, seat: SeatId, n: i32) -> bool {
        self.paying(|e| e.state.seats[seat.index()].lose_pool(n));
        if n > 0 {
            self.note_pool_burned(seat);
        }
        self.oust_if_out(seat)
    }

    /// Out of pool by an ability or an effect of its own: ousted at once,
    /// the turn passing if it was the active Methuselah's, a combat of its
    /// minion ending (`combat_ousts`). Whether the flow moved on: the turn
    /// passed or the combat ended.
    pub(crate) fn oust_if_out(&mut self, seat: SeatId) -> bool {
        if self.state.seats[seat.index()].pool > 0 {
            return false;
        }
        if seat == self.state.active {
            return self.oust_and_pass(seat);
        }
        self.oust(seat);
        // A combatant's: the combat ends at once (rules-qa 45.4).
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
