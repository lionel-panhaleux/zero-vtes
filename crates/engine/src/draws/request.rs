//! Decision request construction for pending interrupts
//! (`Engine::interrupt_request`).

use super::apply::moving_title;
use super::{Interrupt, MinionPurpose, MoveAmong};
use crate::cards::CardFilter;
use crate::decision::{Choice, DecisionRequest, WindowLabel, Zone};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::Label;
use crate::state::{distinct, CardId};

impl Engine {
    /// The Disciplines `victim` had that `m` could still gain a level in.
    pub(super) fn victim_disciplines(
        &self,
        m: crate::ids::MinionId,
        victim: crate::ids::MinionId,
    ) -> Vec<&'static str> {
        crate::cards::DISCIPLINE_KEYS
            .iter()
            .copied()
            .filter(|d| {
                self.state.printed_discipline_level(victim, d) > 0
                    && self.state.discipline_level(m, d) < 2
            })
            .collect()
    }

    /// The locations `seat` controls in play, on a minion or not (Insurance
    /// Scam).
    pub(crate) fn own_locations(&self, seat: SeatId) -> Vec<CardId> {
        let st = &self.state;
        (0..st.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                let k = &st.cards[c.index()];
                k.present()
                    && !k.effect_only
                    && st.card_controller(c) == seat
                    && crate::library::LIBRARY[k.card as usize]
                        .labels
                        .contains(&crate::library::Label::Location)
            })
            .collect()
    }

    /// What `seat` may award `minion`: trophies in its hand, library or
    /// ash heap unless `searched`, and those it has in play, not awarded
    /// yet; none `minion` holds its printed most of (Trophy: Revered).
    pub(super) fn trophy_options(
        &self,
        seat: SeatId,
        minion: crate::ids::MinionId,
        searched: bool,
    ) -> Vec<Choice> {
        use crate::decision::Zone;
        let st = &self.state;
        let s = &st.seats[seat.index()];
        let room = |card: u16| {
            crate::cards::trophy_cap(card).is_none_or(|n| {
                st.holds_count(
                    minion,
                    crate::cards::Holding::Named(crate::library::LIBRARY[card as usize].name),
                ) < n
            })
        };
        // By zone: the player picks where it comes from (rulebook "Red List").
        [
            (Zone::Hand, &s.hand),
            (Zone::Library, &s.library),
            (Zone::AshHeap, &s.ash),
        ]
        .into_iter()
        .filter(|_| !searched)
        .flat_map(|(zone, pile)| {
            distinct(pile, |c| crate::cards::is_trophy(c) && room(c))
                .into_iter()
                .map(move |card| Choice::TakeFrom { zone, card })
        })
        .chain(
            st.cards
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    c.present()
                        && c.host.is_none()
                        && crate::cards::is_trophy(c.card)
                        && room(c.card)
                        && st.card_controller(CardId(*i as u32)) == seat
                })
                .map(|(i, _)| Choice::ResolveRider { card: i as u32 }),
        )
        .collect()
    }

    /// The decision of the front interrupt, once settled.
    pub(crate) fn interrupt_request(&self) -> Option<DecisionRequest> {
        let &front = self.interrupts.first()?;
        let s = front.seat();
        let st = &self.state;
        let (window, options) = match front {
            Interrupt::Replacement { except, .. } => {
                let id = self
                    .replacement_rider(s, except)
                    .expect("settled replacement");
                let mut options = vec![Choice::ResolveRider { card: id.0 }];
                options.extend(self.draw_alternatives(s));
                (WindowLabel::Draw, options)
            }
            Interrupt::DrawUp { .. } | Interrupt::DrawRise { .. } | Interrupt::Draws { .. } => {
                let mut options = vec![Choice::DrawLibrary];
                options.extend(self.draw_alternatives(s));
                (WindowLabel::Draw, options)
            }
            Interrupt::Bottom { .. } => (
                WindowLabel::BottomCards,
                (0..st.seats[s.index()].hand.len())
                    .filter(|&i| crate::state::first_copy(&st.seats[s.index()].hand, i))
                    .map(|i| Choice::Bottom(i as u8))
                    .collect(),
            ),
            Interrupt::StoreSearch { filter, from, .. } => {
                use crate::cards::StoreFrom;
                // By card: out of play, it needs no definition to be drawn
                // later.
                let found = distinct(&st.seats[s.index()].library, |c| filter.matches(c));
                let mut options = vec![Choice::Pass];
                options.extend(found.into_iter().map(Choice::FindCard));
                if from == StoreFrom::HandAshOrLibrary {
                    options.extend(
                        distinct(&st.seats[s.index()].hand, |c| filter.matches(c))
                            .into_iter()
                            .map(|card| Choice::TakeFrom {
                                zone: crate::decision::Zone::Hand,
                                card,
                            }),
                    );
                }
                if from != StoreFrom::Library {
                    options.extend(
                        distinct(&st.seats[s.index()].ash, |c| filter.matches(c))
                            .into_iter()
                            .map(|card| Choice::TakeFrom {
                                zone: crate::decision::Zone::AshHeap,
                                card,
                            }),
                    );
                }
                // "Put three cards": no stopping while one is there.
                if from == StoreFrom::HandAshOrLibrary && options.len() > 1 {
                    options.remove(0);
                }
                (WindowLabel::LibrarySearch, options)
            }
            Interrupt::EntryBurn { ally, .. } => {
                (WindowLabel::EntryEffect, self.entry_burn_options(s, ally))
            }
            Interrupt::BurnOverCapacity { host, .. } => (
                WindowLabel::ResolutionChoice,
                self.over_capacity_burns(host)
                    .into_iter()
                    .map(|c| Choice::BurnInPlay { card: c.0 })
                    .collect(),
            ),
            Interrupt::GiveBlood {
                seat,
                from,
                anarchs,
            } => (
                WindowLabel::ResolutionChoice,
                self.blood_recipients(seat, from, anarchs)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            Interrupt::DiablerieEquipment {
                diablerist, victim, ..
            } => (WindowLabel::ResolutionChoice, {
                let mut options = vec![Choice::Pass];
                options.extend(
                    self.diablerie_equipment(diablerist, victim)
                        .into_iter()
                        .map(|c| Choice::ChooseCard(c.0)),
                );
                options
            }),
            Interrupt::MoveBetween {
                seat,
                from,
                to,
                blood_done,
                how,
            } => (
                WindowLabel::ResolutionChoice,
                match to {
                    None => self
                        .move_recipients(seat, from, how)
                        .into_iter()
                        .map(Choice::ChooseMinion)
                        .collect(),
                    Some(_) if !blood_done => (0..=st.minions[from.index()].blood)
                        .map(Choice::SetX)
                        .collect(),
                    Some(to) => {
                        let mut options = vec![Choice::Pass];
                        options.extend(
                            self.movable_cards(from, to, how)
                                .into_iter()
                                .map(|c| Choice::ChooseCard(c.0)),
                        );
                        options
                    }
                },
            ),
            // Paying is offered if the pool covers it (down to 0 at most).
            Interrupt::PayOrBurn { pool, .. } => (
                WindowLabel::ResolutionChoice,
                if st.seats[s.index()].pool >= pool as i32 {
                    vec![Choice::Pass, Choice::PayToCancel]
                } else {
                    vec![Choice::Pass]
                },
            ),
            Interrupt::BloodOrNoStrike { .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::BurnBloodToAvoid],
            ),
            Interrupt::NameActionDiscipline { minion, .. } => (
                WindowLabel::ActionTerms,
                st.others_superior_disciplines(minion)
                    .into_iter()
                    .map(Choice::ChooseDiscipline)
                    .collect(),
            ),
            Interrupt::NamedOntoOrDamage { seat, card, .. } => {
                let s = &st.seats[seat.index()];
                let mut options = vec![Choice::Pass];
                for (zone, pile) in [(Zone::Hand, &s.hand), (Zone::AshHeap, &s.ash)] {
                    if pile.contains(&card) {
                        options.push(Choice::TakeFrom { zone, card });
                    }
                }
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::DamageVoterForBlood { .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(self.against_voters().into_iter().map(Choice::ChooseMinion))
                    .collect(),
            ),
            Interrupt::BloodOrCamarilla { minion, .. } => (
                WindowLabel::ResolutionChoice,
                if st.minions[minion.index()].blood >= 1 {
                    vec![Choice::Pass, Choice::BurnBloodToAvoid]
                } else {
                    vec![Choice::Pass]
                },
            ),
            // Burned, or the blood burned while it has enough.
            Interrupt::BloodOrBurned { minion, n, .. } => (
                WindowLabel::ResolutionChoice,
                if st.minions[minion.index()].blood >= n {
                    vec![Choice::Pass, Choice::BurnBloodToAvoid]
                } else {
                    vec![Choice::Pass]
                },
            ),
            // Lock it, or discard a card (one choice per card name).
            Interrupt::LockOrDiscard { of, .. } => {
                let hand = &st.seats[s.index()].hand;
                let mut options = vec![Choice::Pass];
                options.extend(self.discard_choices(s).into_iter().filter(|c| {
                    matches!((c, of), (Choice::Discard(i), Some(f)) if f.matches(hand[*i as usize]))
                        || of.is_none()
                }));
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::FoundVersion { ctx, versions, .. } => (
                WindowLabel::ResolutionChoice,
                crate::plays::version_modes(ctx.card, versions)
                    .into_iter()
                    .map(|mode| Choice::Version {
                        card: ctx.card,
                        mode,
                    })
                    .collect(),
            ),
            Interrupt::NameAshRetainer {
                seat,
                minion,
                of,
                extra,
            } => (
                WindowLabel::ResolutionChoice,
                self.ash_retainers(seat, minion, of, extra)
                    .into_iter()
                    .map(|(card, _)| Choice::FindCard(card))
                    .collect(),
            ),
            // The look made: the cards of the filter, one choice per name.
            Interrupt::DiscardFromHandOf {
                of: Some(of),
                up_to: Some((_, _, kind)),
                ..
            } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        distinct(&st.seats[of.index()].hand, |c| kind.matches(c))
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            // The look: every card, one choice per card name.
            Interrupt::DiscardFromHandOf { of: Some(of), .. } => (
                WindowLabel::ResolutionChoice,
                distinct(&st.seats[of.index()].hand, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            // Vaticination: whose hand, each looked at (`peeks`).
            Interrupt::DiscardFromHandOf { of: None, .. } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats.len())
                    .map(|i| SeatId(i as u8))
                    .filter(|s| !st.seats[s.index()].ousted && !st.seats[s.index()].hand.is_empty())
                    .map(Choice::ChooseSeat)
                    .collect(),
            ),
            Interrupt::BurnOrFail { minion, n, .. } if st.minions[minion.index()].blood < n => {
                (WindowLabel::ResolutionChoice, vec![Choice::Pass])
            }
            Interrupt::BurnOrFail { .. } | Interrupt::AvoidDamage { .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::BurnBloodToAvoid],
            ),
            Interrupt::Reorder { total, placed, .. } => {
                let lib = &st.seats[s.index()].library;
                let n = lib.len();
                (
                    WindowLabel::ResolutionChoice,
                    distinct(&lib[n - total as usize..n - placed as usize], |_| true)
                        .into_iter()
                        .map(Choice::FindCard)
                        .collect(),
                )
            }
            Interrupt::DiscardChosen { of, optional, .. } => (
                WindowLabel::ResolutionChoice,
                optional
                    .then_some(Choice::Pass)
                    .into_iter()
                    .chain(
                        (0..st.seats[s.index()].hand.len())
                            .filter(|&i| crate::state::first_copy(&st.seats[s.index()].hand, i))
                            .filter(|&i| of.is_none_or(|f| f.matches(st.seats[s.index()].hand[i])))
                            .map(|i| Choice::Discard(i as u8)),
                    )
                    .collect(),
            ),
            Interrupt::RemoveFromAsh { of, .. } => (
                WindowLabel::ResolutionChoice,
                distinct(&st.seats[of.index()].ash, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .chain(
                        distinct(&st.seats[of.index()].ash_crypt, |_| true)
                            .into_iter()
                            .map(Choice::AshVampire),
                    )
                    .collect(),
            ),
            Interrupt::MoveCardToTitled { card, .. } => (
                WindowLabel::ResolutionChoice,
                self.titled_hosts(card)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            // A library search: the card stays hidden from the others.
            Interrupt::SearchEquipFor {
                seat,
                minion,
                linked,
            } => (
                WindowLabel::LibrarySearch,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.alastor_equipment(seat, minion, linked)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::SecretNumber { max, .. } | Interrupt::GuessNumber { max, .. } => (
                WindowLabel::ResolutionChoice,
                (1..=max).map(Choice::SetX).collect(),
            ),
            // "Can": declining burns it.
            Interrupt::MoveOffBurnedBearer { from, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(self.other_hosts(from).into_iter().map(Choice::ChooseMinion))
                    .collect(),
            ),
            Interrupt::StealForCorruption { minion, .. }
            | Interrupt::BurnBloodToAnarch { minion, .. }
            | Interrupt::MayJoinSect { minion, .. }
            | Interrupt::MayJoinCombat { minion, .. }
            | Interrupt::MoveForBlood { minion, .. }
            | Interrupt::CancelAttempt { minion, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ChooseMinion(minion)],
            ),
            Interrupt::GainVictimDiscipline { minion, victim, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.victim_disciplines(minion, victim)
                            .into_iter()
                            .map(Choice::ChooseDiscipline),
                    )
                    .collect(),
            ),
            Interrupt::SwapEquipFromPrey { seat, minion, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.prey_equipment(seat, minion)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::MakeAnarch { card, .. }
            | Interrupt::MayNewCombat { card, .. }
            | Interrupt::LockForPool { card, .. }
            | Interrupt::PoolForCard { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::ExchangeAnarch { ash: None, .. } => (
                WindowLabel::ResolutionChoice,
                distinct(&st.seats[s.index()].ash, |c| {
                    CardFilter::HasLabel(Label::RequiresAnarch).matches(c)
                })
                .into_iter()
                .map(Choice::FindCard)
                .collect(),
            ),
            Interrupt::ExchangeAnarch { ash: Some(_), .. } => {
                (WindowLabel::ResolutionChoice, self.discard_choices(s))
            }
            Interrupt::MayPutDiscardedOnActor { .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.discarded_for_actor(front)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::MayReadyChosen { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::ChooseUncontrolledForCard { seat, .. } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats[seat.index()].uncontrolled.len())
                    .map(|i| Choice::Slot(i as u8))
                    .collect(),
            ),
            Interrupt::ChooseForCard { .. } => (
                WindowLabel::ResolutionChoice,
                self.choosable(front)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            Interrupt::RemoveUncontrolled { .. } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats[s.index()].uncontrolled.len())
                    .map(|i| Choice::Slot(i as u8))
                    .collect(),
            ),
            Interrupt::ExchangeLooked { of, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        distinct(&st.seats[of.index()].ash, |_| true)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::LookPreySlot { of, .. } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats[of.index()].uncontrolled.len() as u8)
                    .map(Choice::Slot)
                    .collect(),
            ),
            Interrupt::HideOneCard { seat, .. } => {
                let hand = &st.seats[seat.index()].hand;
                (
                    WindowLabel::ResolutionChoice,
                    (0..hand.len())
                        .filter(|&i| crate::state::first_copy(hand, i))
                        .map(|i| Choice::Discard(i as u8))
                        .collect(),
                )
            }
            Interrupt::HandCardAway { seat } => {
                let hand = &st.seats[seat.index()].hand;
                let firsts = (0..hand.len()).filter(|&i| crate::state::first_copy(hand, i));
                let options = firsts
                    .clone()
                    .map(|i| Choice::Discard(i as u8))
                    .chain(firsts.map(|i| Choice::TakeFrom {
                        zone: crate::decision::Zone::Hand,
                        card: hand[i],
                    }))
                    .collect();
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::DrawUpTo { seat, max } => (
                WindowLabel::ResolutionChoice,
                (0..=max.min(st.seats[seat.index()].library.len().min(255) as u8))
                    .map(Choice::SetX)
                    .collect(),
            ),
            Interrupt::BindLocation { minion, .. } => (
                WindowLabel::ResolutionChoice,
                st.bindable_locations(minion)
                    .into_iter()
                    .map(|c| Choice::ChooseCard(c.0))
                    .collect(),
            ),
            Interrupt::SecondCopyOnto { seat, card, .. } => {
                use crate::decision::Zone;
                let s = &st.seats[seat.index()];
                let mut options = vec![Choice::Pass];
                for (zone, pile) in [(Zone::Hand, &s.hand), (Zone::AshHeap, &s.ash)] {
                    if pile.contains(&card) {
                        options.push(Choice::TakeFrom { zone, card });
                    }
                }
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::ReturnBeforeBurn { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::RedirectFirst { strikers, .. } => (
                WindowLabel::ResolutionChoice,
                strikers.map(Choice::ChooseMinion).to_vec(),
            ),
            Interrupt::DrainBeforeSteals { card, .. } | Interrupt::CombatStandIn { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::RetainerBurnsWeaponOrDamage { minion, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.weapons_on(minion)
                            .into_iter()
                            .map(|w| Choice::BurnInPlay { card: w.0 }),
                    )
                    .collect(),
            ),
            Interrupt::SearchOnto {
                seat,
                held,
                from_hand,
                paired,
                owed,
                ..
            } => {
                use crate::decision::Zone;
                use crate::state::holding_matches;
                let s = &st.seats[seat.index()];
                let piles = if from_hand {
                    [(Zone::Hand, &s.hand), (Zone::Library, &s.library)]
                } else {
                    [(Zone::Library, &s.library), (Zone::AshHeap, &s.ash)]
                };
                let findable = |h| {
                    piles
                        .iter()
                        .any(|(_, p)| p.iter().any(|&c| holding_matches(c, h)))
                };
                // A pair's first card only with its mate findable.
                let wanted = |c: u16| match owed {
                    Some(h) => holding_matches(c, h),
                    None => held.iter().any(|&h| {
                        holding_matches(c, h)
                            && (!paired || held.iter().any(|&o| o != h && findable(o)))
                    }),
                };
                let mut options = Vec::new();
                for (zone, pile) in piles {
                    options.extend(
                        distinct(pile, wanted)
                            .into_iter()
                            .map(|card| Choice::TakeFrom { zone, card }),
                    );
                }
                if owed.is_none() || options.is_empty() {
                    options.insert(0, Choice::Pass);
                }
                (WindowLabel::LibrarySearch, options)
            }
            Interrupt::DisciplineSearch {
                minion,
                named,
                hand_or_burn,
                no_hand,
                library_only,
                ..
            } => {
                let mut options = vec![Choice::Pass];
                options.extend(self.discipline_masters(
                    s,
                    minion,
                    named,
                    hand_or_burn,
                    no_hand,
                    library_only,
                ));
                (WindowLabel::LibrarySearch, options)
            }
            Interrupt::ExtraHires { seat, minion, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.employable_from_hand(seat, minion, None, false)
                            .into_iter()
                            .map(|(card, mode)| Choice::EmployFromHand { card, mode }),
                    )
                    .collect(),
            ),
            Interrupt::MayDrawExtra { .. } => {
                (WindowLabel::Draw, vec![Choice::Pass, Choice::DrawLibrary])
            }
            Interrupt::RetakeFromAsh {
                seat, card, copy, ..
            } => {
                let mut options = vec![Choice::DrawLibrary];
                if self.state.ash_index(seat, card, copy).is_some() {
                    options.push(Choice::FindCard(card));
                }
                (WindowLabel::Draw, options)
            }
            // Beside Visit from the Capuchin, replaced as the rules do
            // (`DrawLibrary`: its counter), its player's choice (rules-qa
            // 8.3; ANK 20200905).
            Interrupt::ReplaceFromAsh { seat, except } => (
                WindowLabel::Draw,
                self.replacement_rider(seat, None)
                    .map(|_| Choice::DrawLibrary)
                    .into_iter()
                    .chain(
                        self.ash_replacements(seat, except)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::ReplaceFromResearch { seat, .. } => {
                let mut options = vec![Choice::DrawLibrary];
                options.extend(
                    distinct(&st.seats[seat.index()].research, |_| true)
                        .into_iter()
                        .map(Choice::FindCard),
                );
                (WindowLabel::Draw, options)
            }
            Interrupt::BurnLocationsForPool { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.own_locations(seat)
                            .into_iter()
                            .map(|c| Choice::ChooseCard(c.0)),
                    )
                    .collect(),
            ),
            Interrupt::PlacedClan { .. } => (
                WindowLabel::ResolutionChoice,
                crate::referendum::clans()
                    .into_iter()
                    .map(Choice::ChooseClan)
                    .collect(),
            ),
            Interrupt::PlacedDiscipline { card, among, .. } => (
                WindowLabel::ResolutionChoice,
                self.placed_disciplines(card, among)
                    .into_iter()
                    .map(Choice::ChooseDiscipline)
                    .collect(),
            ),
            Interrupt::PursuitDraw { .. } => unreachable!("settled without a decision"),
            Interrupt::PursuitDiscard { .. } => (WindowLabel::DiscardDown, self.discard_choices(s)),
            Interrupt::PurgePick { of, host, .. } => (
                WindowLabel::ResolutionChoice,
                self.purge_candidates(of, host)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            Interrupt::MoveBloodUpTo { from, max, .. } => (
                WindowLabel::ResolutionChoice,
                (0..=max.min(st.minions[from.index()].blood))
                    .map(Choice::SetX)
                    .collect(),
            ),
            Interrupt::MayLockCardForBlock { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::BloodToCardUpTo {
                from, least, max, ..
            } => (
                WindowLabel::ResolutionChoice,
                (least..=max.min(st.minions[from.index()].blood).max(least))
                    .map(Choice::SetX)
                    .collect(),
            ),
            Interrupt::StealUpTo { from, max, .. } | Interrupt::BurnBloodUpTo { from, max, .. } => {
                (
                    WindowLabel::ResolutionChoice,
                    (1..=max.min(st.minions[from.index()].blood).max(1))
                        .map(Choice::SetX)
                        .collect(),
                )
            }
            Interrupt::AllySearch {
                minion, recruit, ..
            } => {
                let mut options = vec![Choice::Pass];
                options.extend(self.searched_allies(s, minion, recruit));
                (WindowLabel::LibrarySearch, options)
            }
            Interrupt::RetainerSearch {
                minion,
                filter,
                off,
                hand,
                ..
            } => {
                let mut options = vec![Choice::Pass];
                options.extend(
                    self.searched_retainers(s, minion, filter, off, hand)
                        .into_iter()
                        .map(|(zone, card, _)| Choice::TakeFrom { zone, card }),
                );
                (WindowLabel::LibrarySearch, options)
            }
            Interrupt::CryptToReady { seat, below, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        distinct(&st.seats[seat.index()].crypt, |c| {
                            let v = &crate::crypt::CRYPT[c as usize];
                            !v.imbued && v.capacity < below
                        })
                        .into_iter()
                        .map(Choice::AshVampire),
                    )
                    .collect(),
            ),
            Interrupt::MayTakeTitle { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::MastersFromHand { seat, .. } => {
                let mut options = vec![Choice::Pass];
                options.extend(
                    crate::state::master_disciplines(&st.seats[seat.index()].hand)
                        .into_iter()
                        .map(|card| Choice::TakeFrom {
                            zone: Zone::Hand,
                            card,
                        }),
                );
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::LookedToHand { seat, n, .. } => {
                let lib = st.seats[seat.index()].library.to_cards();
                let mut top: Vec<u16> = lib.iter().rev().take(n as usize).copied().collect();
                top.sort_unstable();
                top.dedup();
                let mut options = vec![Choice::Pass];
                options.extend(top.into_iter().map(Choice::FindCard));
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::BurnFromLibraryTop {
                of,
                n,
                filter,
                optional,
                ..
            } => {
                let lib = st.seats[of.index()].library.to_cards();
                let mut top: Vec<u16> = lib
                    .iter()
                    .rev()
                    .take(n as usize)
                    .copied()
                    .filter(|&c| filter.matches(c))
                    .collect();
                top.sort_unstable();
                top.dedup();
                let mut options = if optional {
                    vec![Choice::Pass]
                } else {
                    Vec::new()
                };
                options.extend(top.into_iter().map(Choice::FindCard));
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::MayCancelCombat { .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::CancelCombat],
            ),
            Interrupt::RetainerDamageOrder {
                minion, retainer, ..
            } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::ChooseMinion(minion), Choice::ChooseCard(retainer.0)],
            ),
            Interrupt::PowerSearch { minion, virtue, .. } => (
                WindowLabel::LibrarySearch,
                self.power_sources(s, minion, virtue),
            ),
            Interrupt::NameConviction { minion, .. } => {
                let options = self.conviction_choices(minion);
                (WindowLabel::ActionTerms, options)
            }
            Interrupt::AvengeImbued { imbued, .. } => {
                let mut options = vec![Choice::Pass];
                options.extend(self.conviction_choices(imbued));
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::BurnConvictions { minion, .. } => {
                let options = self.conviction_choices(minion);
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::XConvictions { minion, .. } => {
                let mut options = vec![Choice::Pass];
                options.extend(self.conviction_choices(minion));
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::GainConviction { library, .. } => (
                if library {
                    WindowLabel::LibrarySearch
                } else {
                    WindowLabel::ResolutionChoice
                },
                self.conviction_sources(s, library),
            ),
            Interrupt::ShortfallPicks { to, .. } => {
                let mut picks: Vec<MinionId> = Vec::new();
                for &t in to.iter().flatten() {
                    if !picks.contains(&t) {
                        picks.push(t);
                    }
                }
                (
                    WindowLabel::ResolutionChoice,
                    picks.into_iter().map(Choice::ChooseMinion).collect(),
                )
            }
            Interrupt::MoveCardToOldest { card, .. } => (
                WindowLabel::ResolutionChoice,
                self.oldest_for(card)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            Interrupt::PutInPlaySearch {
                minion, x, vampire, ..
            } => {
                let mut options = vec![Choice::Pass];
                options.extend(self.put_in_play_finds(s, minion, x, vampire));
                (WindowLabel::LibrarySearch, options)
            }
            Interrupt::CorruptionOwner { minion, .. } => (
                WindowLabel::ResolutionChoice,
                st.minions[minion.index()]
                    .corruption
                    .iter()
                    .map(|&(s, _)| Choice::ChooseSeat(s))
                    .collect(),
            ),
            Interrupt::AshurPicks { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        distinct(&st.seats[seat.index()].ash, |_| true)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::BecomesAnarch { seat } => (
                WindowLabel::ResolutionChoice,
                self.untitled_vampires(seat)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            Interrupt::AnarchConvert {
                seat,
                convert,
                forced,
                chosen: None,
            } => (
                WindowLabel::EntryEffect,
                (!forced)
                    .then_some(Choice::Pass)
                    .into_iter()
                    .chain(
                        self.converts(seat, convert)
                            .into_iter()
                            .map(Choice::ChooseMinion),
                    )
                    .collect(),
            ),
            // Pass: gain 1 pool.
            Interrupt::AnarchConvert { .. } => (
                WindowLabel::EntryEffect,
                vec![Choice::Pass, Choice::DrawCrypt],
            ),
            Interrupt::PoolOrVampire {
                seat, cap, card, ..
            } => (
                WindowLabel::RiderTerms,
                std::iter::once(Choice::BurnPool)
                    .chain(
                        st.minions_of(seat)
                            .filter(|&m| {
                                let by = st.cards[card.index()].owner;
                                st.minions[m.index()].is_vampire()
                                    && st.capacity_by(m, by).is_some_and(|c| c >= cap)
                            })
                            .map(Choice::ChooseMinion),
                    )
                    .collect(),
            ),
            Interrupt::ContestPayment { minion, .. } => (
                WindowLabel::RiderTerms,
                std::iter::once(Choice::BurnPool)
                    .chain(
                        self.contest_blood_sources(minion)
                            .into_iter()
                            .map(|m| Choice::BurnBloodFrom { minion: m }),
                    )
                    .collect(),
            ),
            Interrupt::BloodOrPool { seat, except, .. } => (
                WindowLabel::RiderTerms,
                std::iter::once(Choice::BurnPool)
                    .chain(
                        st.minions_of(seat)
                            .filter(|&m| {
                                let v = &st.minions[m.index()];
                                m != except && v.is_vampire() && v.ready() && v.blood > 0
                            })
                            .map(Choice::ChooseMinion),
                    )
                    .collect(),
            ),
            Interrupt::PoolOrNoTransfers { .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::BurnPool, Choice::Pass],
            ),
            Interrupt::PoolOrMinionBurned { seat, pool, .. } => (
                WindowLabel::ResolutionChoice,
                if st.seats[seat.index()].pool >= pool as i32 {
                    vec![Choice::BurnPool, Choice::Pass]
                } else {
                    vec![Choice::Pass]
                },
            ),
            Interrupt::LockOrPay { card, .. } => (
                WindowLabel::RiderTerms,
                if st.cards[card.index()].locked {
                    vec![Choice::BurnPool]
                } else {
                    vec![Choice::ResolveRider { card: card.0 }, Choice::BurnPool]
                },
            ),
            // By card, not by position: the order of the library is hidden.
            Interrupt::PutFoundOn { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::FindCard(card)],
            ),
            Interrupt::LibraryToHand {
                may: Some(minion), ..
            } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolvePrinted { minion }],
            ),
            Interrupt::LibraryToHand { seat, filter, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        crate::state::distinct(&st.seats[seat.index()].library, |c| {
                            filter.matches(c)
                        })
                        .into_iter()
                        .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::ResearchSearch { seat, .. } => (
                WindowLabel::LibrarySearch,
                std::iter::once(Choice::Pass)
                    .chain(
                        crate::state::distinct(&st.seats[seat.index()].library, |_| true)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::CryptTopPick { seat, n } => {
                let crypt = &st.seats[seat.index()].crypt;
                let k = crypt.len().saturating_sub(n as usize);
                (
                    WindowLabel::ResolutionChoice,
                    distinct(&crypt[k..], |_| true)
                        .into_iter()
                        .map(Choice::AshVampire)
                        .collect(),
                )
            }
            Interrupt::CryptSearch { .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.crypt_of_clan(front)
                            .into_iter()
                            .map(Choice::AshVampire),
                    )
                    .collect(),
            ),
            Interrupt::StoreFromAshOf { from, of, .. } => (
                WindowLabel::ResolutionChoice,
                crate::state::distinct(&st.seats[from.index()].ash, |c| {
                    crate::library::LIBRARY[c as usize].types.contains(&of)
                })
                .into_iter()
                .map(Choice::FindCard)
                .collect(),
            ),
            Interrupt::FavorAuction { offer, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::SetX(offer)],
            ),
            Interrupt::BloodForVotes { seat, min, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        st.minions_of(seat)
                            .filter(|&m| {
                                let v = &st.minions[m.index()];
                                v.ready()
                                    && v.is_vampire()
                                    && v.blood > 0
                                    && st.capacity_of(m).is_some_and(|c| c > min)
                            })
                            .map(Choice::ChooseMinion),
                    )
                    .collect(),
            ),
            // An empty one too, a legal no-op (D14).
            Interrupt::StealFromSlot {
                of,
                to,
                n,
                slot,
                affordable,
                ..
            } => (
                WindowLabel::ResolutionChoice,
                match slot {
                    None => (0..st.seats[of.index()].uncontrolled.len() as u8)
                        .filter(|&i| {
                            !affordable
                                || st.seats[of.index()].uncontrolled[i as usize].counters
                                    <= st.minions[to.index()].blood
                        })
                        .map(Choice::Slot)
                        .collect(),
                    Some(_) => (0..=n).map(Choice::SetX).collect(),
                },
            ),
            Interrupt::PreySlotToPool { of, transfers, .. } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats[of.index()].uncontrolled.len())
                    .filter(|&i| st.slot_gives_blood(of, i, transfers))
                    .map(|i| Choice::Slot(i as u8))
                    .collect(),
            ),
            Interrupt::CircleBlood {
                seat,
                among,
                from,
                to,
                equipment,
                moving,
                paired,
            } => {
                let (sources, members) = self.move_among(seat, among);
                let used = |f: MinionId, t: MinionId| paired.contains(&Some((f, t)));
                let mut options = vec![Choice::Pass];
                if let (Some(f), Some(_)) = (from, to) {
                    let n = st.minions[f.index()].blood;
                    return Some(DecisionRequest::new(
                        seat,
                        WindowLabel::ResolutionChoice,
                        (1..=n).map(Choice::SetX).collect(),
                    ));
                }
                // Equipment only to a minion able to hold it.
                let holds = |c: CardId, t: MinionId| {
                    st.cards[c.index()].host != Some(t)
                        && st.can_hold(t, st.cards[c.index()].card, &[])
                };
                match (from, moving) {
                    (None, None) => {
                        options.extend(
                            sources
                                .iter()
                                .filter(|&&m| {
                                    self.state.minions[m.index()].blood > 0
                                        && members.iter().any(|&t| t != m && !used(m, t))
                                })
                                .map(|&m| Choice::ChooseMinion(m)),
                        );
                        if equipment {
                            for &m in &sources {
                                options.extend(
                                    self.state
                                        .equipment_on(m)
                                        .into_iter()
                                        .filter(|&c| {
                                            !self.state.pinned(c)
                                                && members.iter().any(|&t| holds(c, t))
                                        })
                                        .map(|c| Choice::ChooseCard(c.0)),
                                );
                            }
                        }
                    }
                    (Some(f), _) => options.extend(
                        members
                            .iter()
                            .filter(|&&m| m != f && !used(f, m))
                            .map(|&m| Choice::ChooseMinion(m)),
                    ),
                    (None, Some(c)) => {
                        options.extend(
                            members
                                .iter()
                                .filter(|&&m| holds(c, m))
                                .map(|&m| Choice::ChooseMinion(m)),
                        );
                    }
                }
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::BaseSearch {
                seat,
                minion,
                crypt_only,
            } => {
                let name = st.minions[minion.index()].name();
                let base = |c: &u16| {
                    *c != crate::state::CREATED
                        && crate::crypt::CRYPT[*c as usize].name == name
                        && !crate::crypt::CRYPT[*c as usize].adv
                };
                let sv = &st.seats[seat.index()];
                let ash: &[u16] = if crypt_only { &[] } else { &sv.ash_crypt };
                let mut found: Vec<u16> =
                    sv.crypt.iter().chain(ash).copied().filter(base).collect();
                found.sort_unstable();
                found.dedup();
                let mut options = vec![Choice::Pass];
                options.extend(found.into_iter().map(Choice::AshVampire));
                options.extend(
                    (0..sv.uncontrolled.len())
                        .filter(|&i| {
                            !crypt_only
                                && sv.uncontrolled[i].banished.is_none()
                                && base(&sv.uncontrolled[i].card)
                        })
                        .map(|i| Choice::Slot(i as u8)),
                );
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::PoolToVampires { seat, to } => {
                let pool = st.seats[seat.index()].pool.max(0) as u8;
                let room = |m: crate::ids::MinionId| {
                    st.capacity_of(m)
                        .unwrap_or(0)
                        .saturating_sub(st.minions[m.index()].blood)
                };
                if let Some(t) = to {
                    return Some(DecisionRequest::new(
                        seat,
                        WindowLabel::ResolutionChoice,
                        (1..=pool.min(room(t))).map(Choice::SetX).collect(),
                    ));
                }
                let mut options = vec![Choice::Pass];
                if pool > 0 {
                    options.extend(
                        st.minions_of(seat)
                            .filter(|&m| st.minions[m.index()].is_vampire() && room(m) > 0)
                            .map(Choice::ChooseMinion),
                    );
                }
                (WindowLabel::ResolutionChoice, options)
            }
            // Pass: his own circle of one (owner, rules-qa 68.1).
            Interrupt::AwardTrophy {
                seat,
                minion,
                searched,
            } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(self.trophy_options(seat, minion, searched))
                    .collect(),
            ),
            Interrupt::TakeChosen { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::MoveClot { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::ClotFate { minion, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ChooseMinion(minion)],
            ),
            Interrupt::ChooseCardCircle { .. } => (
                WindowLabel::ResolutionChoice,
                crate::state::circles()
                    .into_iter()
                    .map(Choice::ChooseCircle)
                    .collect(),
            ),
            Interrupt::ChooseCircle { .. } => (
                WindowLabel::EntryEffect,
                std::iter::once(Choice::Pass)
                    .chain(
                        crate::state::circles()
                            .into_iter()
                            .map(Choice::ChooseCircle),
                    )
                    .collect(),
            ),
            Interrupt::ReadyTitledLeft { seat, of } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(self.titled_left_plays(seat, of))
                    .collect(),
            ),
            Interrupt::NameMasterDiscipline { seat } => {
                let z = &st.seats[seat.index()];
                let mut cards: Vec<u16> = crate::state::master_disciplines(&z.hand);
                cards.extend(crate::state::master_disciplines(&z.ash));
                cards.sort_unstable();
                cards.dedup();
                (
                    WindowLabel::ResolutionChoice,
                    cards.into_iter().map(Choice::FindCard).collect(),
                )
            }
            Interrupt::NameAnyAshMinion { from, .. } => (
                WindowLabel::ResolutionChoice,
                match from {
                    None => (0..st.seats.len())
                        .map(|i| SeatId(i as u8))
                        .filter(|t| {
                            let heap = &st.seats[t.index()];
                            !heap.ousted && !crate::state::ash_minions(heap).is_empty()
                        })
                        .map(Choice::ChooseSeat)
                        .collect(),
                    Some(t) => crate::state::ash_minions(&st.seats[t.index()])
                        .into_iter()
                        .map(|(c, crypt)| {
                            if crypt {
                                Choice::AshVampire(c)
                            } else {
                                Choice::FindCard(c)
                            }
                        })
                        .collect(),
                },
            ),
            Interrupt::BurnReplacement { minion, .. } => (
                WindowLabel::ResolutionChoice,
                self.burn_replacements(minion)
                    .into_iter()
                    .map(|r| r.choice(minion))
                    .collect(),
            ),
            Interrupt::KeepSpentBlood {
                minion, card, mode, ..
            } => (
                WindowLabel::ResolutionChoice,
                st.spent_blood_keepers(minion, card, mode)
                    .into_iter()
                    .map(|c| Choice::ChooseCard(c.0))
                    .collect(),
            ),
            Interrupt::BurnCopiesPick { card, .. } => (
                WindowLabel::ResolutionChoice,
                st.copies_in_play(card)
                    .into_iter()
                    .map(|c| Choice::ChooseCard(c.0))
                    .collect(),
            ),
            Interrupt::RepresentPicks { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.represent_slots(seat)
                            .into_iter()
                            .map(|i| Choice::Slot(i as u8)),
                    )
                    .collect(),
            ),
            Interrupt::NameAshEquipment { minion, from, .. } => {
                let found = self.ash_equipment_for(minion);
                (
                    WindowLabel::ResolutionChoice,
                    match from {
                        None => {
                            let mut seats: Vec<SeatId> = found.iter().map(|&(s, _)| s).collect();
                            seats.dedup();
                            seats.into_iter().map(Choice::ChooseSeat).collect()
                        }
                        Some(s) => found
                            .into_iter()
                            .filter(|&(f, _)| f == s)
                            .map(|(_, c)| Choice::FindCard(c))
                            .collect(),
                    },
                )
            }
            Interrupt::EquipFromHandOnEntry {
                seat,
                minion,
                filter,
            } => {
                let mut options = vec![Choice::Pass];
                options.extend(
                    self.equippable_from_hand(seat, minion, filter, false)
                        .into_iter()
                        .map(|(card, mode)| Choice::EmployFromHand { card, mode }),
                );
                (WindowLabel::EntryEffect, options)
            }
            // Each price, payable down to 0 pool (a cost, Default readings).
            Interrupt::BuyTitle { offers, .. } => (
                WindowLabel::EntryEffect,
                std::iter::once(Choice::Pass)
                    .chain(offers.iter().map(|&(n, _)| Choice::SetX(n)))
                    .collect(),
            ),
            Interrupt::DistributeFrom { seat, clan, .. } => (
                WindowLabel::EntryEffect,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.uncontrolled_of_clan(seat, clan)
                            .into_iter()
                            .map(|i| Choice::Slot(i as u8)),
                    )
                    .collect(),
            ),
            Interrupt::UncontrolledBlood {
                seat,
                clan,
                may,
                older_than,
                ..
            } => (
                WindowLabel::ResolutionChoice,
                may.then_some(Choice::Pass)
                    .into_iter()
                    .chain(
                        self.uncontrolled_older(seat, clan, older_than)
                            .into_iter()
                            .map(|i| Choice::Slot(i as u8)),
                    )
                    .collect(),
            ),
            Interrupt::MayPutOn { held, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ChooseMinion(held.minion)],
            ),
            Interrupt::CoercedSide { minion, .. } => (
                WindowLabel::ResolutionChoice,
                vec![
                    Choice::Pass,
                    Choice::CastVotes {
                        minion,
                        favor: true,
                    },
                    Choice::CastVotes {
                        minion,
                        favor: false,
                    },
                ],
            ),
            Interrupt::PlayedCardToHand { seat, minion } => (
                WindowLabel::ResolutionChoice,
                self.memory_cards(seat, minion)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            Interrupt::MayLockForDisciplineSearch { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.ready_vampires_of(seat)
                            .into_iter()
                            .map(Choice::ChooseMinion),
                    )
                    .collect(),
            ),
            Interrupt::MayAddCounter { card, .. }
            | Interrupt::MayGainPoolForCard { card, .. }
            | Interrupt::MayTorture { card, .. }
            | Interrupt::MayLockForBlood { card, .. }
            | Interrupt::MayBurnLookedMaster { card, .. }
            | Interrupt::MayLockToDiscardLooked { card, .. }
            | Interrupt::MayStoreAim { store: card, .. }
            | Interrupt::MayBottomTop { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::RemoveClanVampireOrBurn {
                seat, clan, pool, ..
            } => {
                let z = &self.state.seats[seat.index()];
                let mut options = vec![Choice::Pass];
                options.extend(
                    distinct(&z.ash_crypt, |c| {
                        crate::crypt::CRYPT[c as usize].clan == clan
                    })
                    .into_iter()
                    .map(Choice::AshVampire),
                );
                if z.pool >= pool as i32 {
                    options.extend(
                        (0..z.uncontrolled.len())
                            .filter(|&i| self.state.slot_vampire(seat, i).1 == clan)
                            .map(|i| Choice::Slot(i as u8)),
                    );
                }
                (WindowLabel::EntryEffect, options)
            }
            Interrupt::TimeAuction { seat, high, .. } => {
                let most = self.state.seats[seat.index()].pool.max(0);
                let low = high.map_or(1, |(_, b)| b as i32 + 1);
                (
                    WindowLabel::ResolutionChoice,
                    std::iter::once(Choice::Pass)
                        .chain((low..=most.min(u8::MAX as i32)).map(|b| Choice::SetX(b as u8)))
                        .collect(),
                )
            }
            Interrupt::Bid {
                seat, target, high, ..
            } => {
                let controller = self.state.minions[target.index()].owner;
                let pool = self.state.seats[seat.index()].pool.max(0);
                let most = if seat == controller { 2 * pool } else { pool };
                let low = high.map_or(1, |(_, b)| b as i32 + 1);
                (
                    WindowLabel::ResolutionChoice,
                    std::iter::once(Choice::Pass)
                        .chain((low..=most.min(u8::MAX as i32)).map(|b| Choice::SetX(b as u8)))
                        .collect(),
                )
            }
            Interrupt::TakeCountersUpTo { card, max, .. } => {
                let max = max.min(self.state.cards[card.index()].counters);
                (
                    WindowLabel::ResolutionChoice,
                    (0..=max).map(Choice::SetX).collect(),
                )
            }
            Interrupt::TorporMassacre { seat, card } => {
                let st = &self.state;
                let torpid = (0..st.minions.len())
                    .map(|i| crate::ids::MinionId(i as u32))
                    .filter(|&m| {
                        let v = &st.minions[m.index()];
                        v.present() && v.in_torpor && v.is_vampire()
                    });
                let wolves = st.minions_of(seat).filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.ready() && !v.locked && st.ally_of(m, &[crate::library::Label::Werewolf])
                });
                let hand = &st.seats[seat.index()].hand;
                let copy = hand
                    .iter()
                    .position(|&c| c == card)
                    .map(|i| Choice::Discard(i as u8));
                (
                    WindowLabel::ResolutionChoice,
                    std::iter::once(Choice::Pass)
                        .chain(torpid.chain(wolves).map(Choice::ChooseMinion))
                        .chain(copy)
                        .collect(),
                )
            }
            Interrupt::MayTakeEdge { seat } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ChooseSeat(seat)],
            ),
            Interrupt::MaySkipTurn { .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::SkipTurn],
            ),
            Interrupt::MayGainPool { minion, .. }
            | Interrupt::MayBurnEdgeForPool { minion, .. }
            | Interrupt::MayBurnBloodToBurnPool { minion, .. }
            | Interrupt::MayGainHandSize { minion, .. }
            | Interrupt::MayGainBlood { minion, .. }
            | Interrupt::MayMoveEdgePool { minion, .. }
            | Interrupt::MayHuntBloodToPool { minion, .. }
            | Interrupt::MayPreventForBlood { minion, .. }
            | Interrupt::MayBurnBloodToPeek { minion, .. }
            | Interrupt::MayUnlock { minion, .. }
            | Interrupt::MayMoveBlood { from: minion, .. }
            | Interrupt::MayFailAction { minion, .. }
            | Interrupt::MayLockToFight { minion, .. }
            | Interrupt::MayBurnForBlock { minion, .. }
            | Interrupt::MayReturnDiscards { minion, .. }
            | Interrupt::MayBottomLooked { minion, .. }
            | Interrupt::MayTakeAggravatedAsNormal { minion, .. }
            | Interrupt::ReductionAtResolution { minion, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolvePrinted { minion }],
            ),
            Interrupt::MayPreventOutOfCombat { card, n, .. } => {
                let max = n.min(self.state.cards[card.index()].counters);
                (
                    WindowLabel::ResolutionChoice,
                    (0..=max).map(Choice::SetX).collect(),
                )
            }
            Interrupt::BoonAuction {
                seat, target, high, ..
            } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.boon_bids(seat, target, high)
                            .into_iter()
                            .map(Choice::SetX),
                    )
                    .collect(),
            ),
            Interrupt::MayDiscardToKeep { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.state
                            .hand_picks(seat, CardFilter::Type(crate::library::CardType::Master))
                            .into_iter()
                            .map(Choice::Discard),
                    )
                    .collect(),
            ),
            Interrupt::MayDiscardForBlock { seat, minion } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        block_discard_filter(&self.state, minion)
                            .map_or(Vec::new(), |f| self.state.hand_picks(seat, f))
                            .into_iter()
                            .map(Choice::Discard),
                    )
                    .collect(),
            ),
            Interrupt::ActionX { max, .. } => (
                WindowLabel::ResolutionChoice,
                (1..=max.max(1)).map(Choice::SetX).collect(),
            ),
            Interrupt::NamedX { minion, .. } => (
                WindowLabel::ResolutionChoice,
                (0..=st.minions[minion.index()].blood)
                    .map(Choice::SetX)
                    .collect(),
            ),
            Interrupt::MayBurnInsteadOfUnlock { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::BurnInPlay { card: card.0 }],
            ),
            Interrupt::MayBurnAllyForLocation { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.location_guards(seat)
                            .into_iter()
                            .map(|c| Choice::BurnInPlay { card: c.0 }),
                    )
                    .collect(),
            ),
            Interrupt::CounterDestination { seat, filter } => (
                WindowLabel::ResolutionChoice,
                self.counter_destinations(seat, filter)
                    .into_iter()
                    .map(|c| Choice::ChooseCard(c.0))
                    .collect(),
            ),
            Interrupt::BlockWouldSucceed { seat, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(self.block_moment_plays(seat))
                    .collect(),
            ),
            Interrupt::MayBurnWeapon { minion, .. } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain(
                        self.weapons_on(minion)
                            .into_iter()
                            .map(|w| Choice::BurnInPlay { card: w.0 }),
                    )
                    .collect(),
            ),
            Interrupt::MaySetNextRange { may, .. } => (
                WindowLabel::ResolutionChoice,
                may.then_some(Choice::Pass)
                    .into_iter()
                    .chain([Choice::SetX(0), Choice::SetX(1)])
                    .collect(),
            ),
            Interrupt::AshToLibraryTop {
                seat,
                filter,
                up_to,
                discarded,
                ..
            } => {
                let heap = &st.seats[seat.index()];
                let mut found: Vec<u16> = heap
                    .ash
                    .pairs()
                    .filter(|&(c, copy)| {
                        filter.matches(c) && (!discarded || heap.top_discards.0.contains(&copy))
                    })
                    .map(|(c, _)| c)
                    .collect();
                found.sort_unstable();
                found.dedup();
                (
                    WindowLabel::ResolutionChoice,
                    up_to
                        .then_some(Choice::Pass)
                        .into_iter()
                        .chain(found.into_iter().map(Choice::FindCard))
                        .collect(),
                )
            }
            Interrupt::CutLibrary { seat } => (
                WindowLabel::ResolutionChoice,
                std::iter::once(Choice::Pass)
                    .chain((1..st.seats[seat.index()].library.len()).map(|n| Choice::SetX(n as u8)))
                    .collect(),
            ),
            Interrupt::DualFormKept { root, .. } => (
                WindowLabel::ResolutionChoice,
                st.dual_set(root)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect(),
            ),
            Interrupt::Redraw { .. } => {
                (WindowLabel::Draw, vec![Choice::Pass, Choice::DrawLibrary])
            }
            Interrupt::PreyReplacement { seat, .. } => (
                WindowLabel::Draw,
                vec![Choice::DrawLibrary, Choice::ChooseSeat(st.prey(seat))],
            ),
            Interrupt::NameAshVampire { seat, burned } => (
                WindowLabel::ResolutionChoice,
                self.ash_vampire_names(seat, burned)
                    .into_iter()
                    .map(Choice::AshVampire)
                    .collect(),
            ),
            Interrupt::AllyFromAsh { seat, of, .. } => (
                WindowLabel::ResolutionChoice,
                self.ash_allies(seat, of)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            Interrupt::MayRecycleCanceled { minion, .. }
            | Interrupt::MayMillCopy { minion, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolvePrinted { minion }],
            ),
            Interrupt::BurnOrder { .. } => (
                WindowLabel::ResolutionChoice,
                self.burn_order_left()
                    .into_iter()
                    .map(Choice::ChooseSeat)
                    .collect(),
            ),
            Interrupt::GiveCardTo { .. } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats.len())
                    .map(|i| SeatId(i as u8))
                    .filter(|s| !st.seats[s.index()].ousted)
                    .map(Choice::ChooseSeat)
                    .collect(),
            ),
            Interrupt::BeastDisciplines { minion, .. } => {
                let chosen = st.minions[minion.index()].beast_disciplines;
                (
                    WindowLabel::ResolutionChoice,
                    (0..crate::cards::GREAT_BEAST_DISCIPLINES.len())
                        .filter(|&i| {
                            !chosen.contains(&Some(crate::cards::GREAT_BEAST_DISCIPLINES[i]))
                        })
                        .map(|i| Choice::Slot(i as u8))
                        .collect(),
                )
            }
            Interrupt::StoreOwnAsh { seat, .. } => (
                WindowLabel::ResolutionChoice,
                crate::state::distinct(&st.seats[seat.index()].ash, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            Interrupt::StoreOwnHand {
                seat,
                of,
                earmarked,
                optional,
                payer,
                ..
            } => (
                WindowLabel::ResolutionChoice,
                optional
                    .then_some(Choice::Pass)
                    .into_iter()
                    .chain(
                        self.paid_store_candidates(seat, of, earmarked, payer)
                            .into_iter()
                            .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::StoreUpTo { seat, from_ash, .. } => {
                let s = &st.seats[seat.index()];
                let pile = if from_ash { &s.ash } else { &s.hand };
                (
                    WindowLabel::ResolutionChoice,
                    std::iter::once(Choice::Pass)
                        .chain(
                            crate::state::distinct(pile, |c| {
                                crate::cards::CardFilter::EquipmentWithout(&[]).matches(c)
                            })
                            .into_iter()
                            .map(Choice::FindCard),
                        )
                        .collect(),
                )
            }
            Interrupt::StoredToLibraryTop { card, .. } => (
                WindowLabel::ResolutionChoice,
                crate::state::distinct(&st.cards[card.index()].stored, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            Interrupt::StorePreyAsh { seat, .. } => (
                WindowLabel::ResolutionChoice,
                crate::state::distinct(&st.seats[st.prey(seat).index()].ash, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            Interrupt::NameClan { minion, .. } => {
                let own = st.minions[minion.index()].clan();
                (
                    WindowLabel::ResolutionChoice,
                    crate::referendum::clans()
                        .into_iter()
                        .filter(|&c| Some(c) != own)
                        .map(Choice::ChooseClan)
                        .collect(),
                )
            }
            Interrupt::NameOwnAshCard { seat, of, upto } => (
                WindowLabel::ResolutionChoice,
                // "You can" (Tye Cooper), "up to" (Pochtli): none too; a
                // name again only for another copy.
                self.action
                    .as_ref()
                    .is_some_and(|a| a.ash_to_hand_on_name || upto)
                    .then_some(Choice::Pass)
                    .into_iter()
                    .chain(
                        crate::state::distinct(&st.seats[seat.index()].ash, |c| {
                            of.matches(c)
                                && (!upto
                                    || self.action.as_ref().is_some_and(|a| {
                                        let named = a.ash_names.iter().filter(|&&n| n == c).count();
                                        let have = st.seats[seat.index()]
                                            .ash
                                            .iter()
                                            .filter(|&&x| x == c)
                                            .count();
                                        named < have
                                    }))
                        })
                        .into_iter()
                        .map(Choice::FindCard),
                    )
                    .collect(),
            ),
            Interrupt::NameSlotPair { seat, of, from } => (
                WindowLabel::ResolutionChoice,
                match from {
                    None => (0..st.seats[of.index()].uncontrolled.len() as u8)
                        .filter(|&i| st.seats[of.index()].uncontrolled[i as usize].counters > 0)
                        .map(Choice::Slot)
                        .collect(),
                    // "To a vampire in your uncontrolled region": no imbued
                    // (rulebook "Appendix: Imbued Rules", Lázár Dobrescu).
                    Some(_) => (0..st.seats[seat.index()].uncontrolled.len() as u8)
                        .filter(|&i| {
                            let c = st.seats[seat.index()].uncontrolled[i as usize].card;
                            c == crate::state::CREATED || !crate::crypt::CRYPT[c as usize].imbued
                        })
                        .map(Choice::Slot)
                        .collect(),
                },
            ),
            Interrupt::NameUncontrolled { seat, target } => (
                WindowLabel::ResolutionChoice,
                (0..st.seats[seat.index()].uncontrolled.len() as u8)
                    .filter(|&i| i != target)
                    .map(Choice::Slot)
                    .collect(),
            ),
            Interrupt::NameTargetAshCard { of, .. } => (
                WindowLabel::ResolutionChoice,
                crate::state::distinct(&st.seats[of.index()].ash, |_| true)
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            ),
            Interrupt::MayCancelHuntingGround { card, .. } => (
                WindowLabel::ResolutionChoice,
                vec![Choice::Pass, Choice::ResolveRider { card: card.0 }],
            ),
            Interrupt::NameAshPair { of, .. } => {
                let ash = &st.seats[of.index()].ash;
                (
                    WindowLabel::ResolutionChoice,
                    crate::state::distinct(ash, |c| ash.iter().filter(|&&x| x == c).count() >= 2)
                        .into_iter()
                        .map(Choice::FindCard)
                        .collect(),
                )
            }
            Interrupt::MinionOf { seat, of, purpose } => {
                let mut options: Vec<Choice> = self
                    .minion_of_options(seat, of, purpose)
                    .into_iter()
                    .map(Choice::ChooseMinion)
                    .collect();
                if !matches!(
                    purpose,
                    MinionPurpose::StealFromTorpid { more: false, .. }
                        | MinionPurpose::BloodTo { .. }
                        | MinionPurpose::EquipFoundOn { .. }
                        | MinionPurpose::Corrupt
                        | MinionPurpose::CorruptAmong(_)
                        | MinionPurpose::BurnBloodOfClan(_)
                        | MinionPurpose::HostCard(_)
                        | MinionPurpose::LockOldest(..)
                        | MinionPurpose::OldestHuntingGround(_)
                        | MinionPurpose::BurnOfCrowdedClan(_)
                        | MinionPurpose::BurnSelfContested(_)
                        | MinionPurpose::BlindSpot(_)
                        | MinionPurpose::MoveOntoAny(..)
                        | MinionPurpose::MoveToYoungerLocked(_)
                        | MinionPurpose::Rearrange(_)
                        | MinionPurpose::LockOtherAnarch(_)
                        | MinionPurpose::LockYoungerThan(_)
                        | MinionPurpose::Damage(_)
                        | MinionPurpose::DamageVampire(_)
                        | MinionPurpose::DamageImbued { .. }
                        | MinionPurpose::DamageOtherVampire { .. }
                        | MinionPurpose::DamageOtherMinion { .. }
                        | MinionPurpose::BlockMark(_)
                        | MinionPurpose::JointBlocker(..)
                        | MinionPurpose::DamageVampireBy { .. }
                        | MinionPurpose::HolderAtSuccess(..)
                        | MinionPurpose::HostCardOn(..)
                        | MinionPurpose::WeaponDamage(_)
                        | MinionPurpose::GainBlood { .. }
                        | MinionPurpose::LockReady
                        | MinionPurpose::BloodFromTo { .. }
                        | MinionPurpose::BloodToBishopNotFull { .. }
                ) {
                    options.insert(0, Choice::Pass);
                }
                (WindowLabel::ResolutionChoice, options)
            }
            Interrupt::BlockToll { .. } => (
                WindowLabel::BlockToll,
                vec![Choice::PayBlockToll, Choice::Pass],
            ),
            Interrupt::MarginPool { .. } => (
                WindowLabel::Distribution,
                self.margin_pool_range(front)
                    .into_iter()
                    .map(|n| Choice::AllocateTo { seat: s, n })
                    .collect(),
            ),
            Interrupt::MarginBlood { .. } => {
                let first = self.margin_recipients(front)[0];
                (
                    WindowLabel::Distribution,
                    vec![Choice::ChooseMinion(first), Choice::Pass],
                )
            }
            Interrupt::EntryRemoveForLife { .. } => {
                let mut options = vec![Choice::Pass];
                options.extend(self.removable_for_life(s));
                (WindowLabel::EntryEffect, options)
            }
            Interrupt::EntryRemoveOrBurn {
                left, taken, any, ..
            } => {
                // One choice per card: copies are alike; burned only before
                // the first removal, and without enough cards.
                let seat = &st.seats[s.index()];
                let enough = seat.ash.len() + seat.ash_crypt.len() >= left as usize;
                let mut options = Vec::new();
                if taken == 0 {
                    options.push(Choice::Pass);
                }
                if any && enough {
                    options.extend(
                        distinct(&seat.ash, |_| true)
                            .into_iter()
                            .map(Choice::FindCard),
                    );
                    options.extend(
                        distinct(&seat.ash_crypt, |_| true)
                            .into_iter()
                            .map(Choice::AshVampire),
                    );
                    return Some(DecisionRequest::new(s, WindowLabel::EntryEffect, options));
                }
                if any {
                    return Some(DecisionRequest::new(s, WindowLabel::EntryEffect, options));
                }
                options.extend(self.ash_allies(s, &[]).into_iter().map(Choice::FindCard));
                options.extend(
                    distinct(&st.seats[s.index()].ash_crypt, crate::state::vampire_card)
                        .into_iter()
                        .map(Choice::AshVampire),
                );
                (WindowLabel::EntryEffect, options)
            }
        };
        Some(DecisionRequest::new(s, window, options))
    }

    /// The minions a card leaving `from` may go on
    /// (`Interrupt::MoveOffBurnedBearer`): every other one in play, arena
    /// order.
    pub(crate) fn other_hosts(&self, from: crate::ids::MinionId) -> Vec<crate::ids::MinionId> {
        let st = &self.state;
        (0..st.minions.len())
            .map(|i| crate::ids::MinionId(i as u32))
            .filter(|&m| m != from && st.minions[m.index()].present())
            .collect()
    }

    /// The vampires `card` may move to (`Interrupt::MoveCardToTitled`):
    /// every other justicar or Inner Circle member in play, arena order.
    pub(crate) fn titled_hosts(&self, card: CardId) -> Vec<crate::ids::MinionId> {
        use crate::cards::TitleClass;
        let st = &self.state;
        let host = st.cards[card.index()].host;
        (0..st.minions.len())
            .map(|i| crate::ids::MinionId(i as u32))
            .filter(|&m| {
                Some(m) != host
                    && st.minions[m.index()].present()
                    && st.minions[m.index()].is_vampire()
                    && [TitleClass::Justicar, TitleClass::InnerCircle]
                        .iter()
                        .any(|c| c.matches(st.title_of(m)))
            })
            .collect()
    }

    /// Nod: could `m` take `card` once the rearranging ends? Its "only
    /// one" limits read against the cards already placed, the ones still
    /// to place left out: all chosen, then moved (ANK 20190617-1).
    fn rearrange_fits(&self, m: crate::ids::MinionId, card: CardId) -> bool {
        let st = &self.state;
        let undecided: Vec<CardId> = self
            .interrupts
            .iter()
            .filter_map(|i| match *i {
                Interrupt::MinionOf {
                    purpose: MinionPurpose::Rearrange(c),
                    ..
                } => Some(c),
                _ => None,
            })
            .collect();
        let k = st.cards[card.index()].card;
        let Some(def) = crate::cards::lookup(k) else {
            return true;
        };
        !st.no_equipment(m)
            && !st.ranged_barred(m, k)
            && def
                .modes
                .iter()
                .flat_map(|md| md.requires.iter())
                .all(|r| match *r {
                    crate::cards::Requirement::ActorWithout(h) => {
                        !st.cards.iter().enumerate().any(|(i, c)| {
                            let id = CardId(i as u32);
                            c.present()
                                && c.host == Some(m)
                                && id != card
                                && !undecided.contains(&id)
                                && crate::state::holding_matches(c.card, h)
                        })
                    }
                    _ => true,
                })
    }

    /// The minions of `of` an `Interrupt::MinionOf` may choose.
    /// `by`: the chooser, whose card reads capacities (Blind Spot).
    pub(crate) fn minion_of_options(
        &self,
        by: SeatId,
        of: SeatId,
        purpose: MinionPurpose,
    ) -> Vec<crate::ids::MinionId> {
        let st = &self.state;
        let among: Vec<crate::ids::MinionId> = if matches!(
            purpose,
            MinionPurpose::MoveOntoAny(..)
                | MinionPurpose::MoveToYoungerLocked(_)
                | MinionPurpose::StealFromTorpid { .. }
                | MinionPurpose::BlockMark(_)
                | MinionPurpose::BloodFromTo { .. }
                | MinionPurpose::CorruptAmong(_)
                | MinionPurpose::SecessionCity(_)
                | MinionPurpose::UnlockAnarch
        ) {
            (0..st.minions.len())
                .map(|i| crate::ids::MinionId(i as u32))
                .filter(|m| st.minions[m.index()].present())
                .collect()
        } else {
            st.minions_of(of).collect()
        };
        among
            .into_iter()
            .filter(|m| {
                let v = &st.minions[m.index()];
                match purpose {
                    MinionPurpose::LockVampire => v.is_vampire(),
                    MinionPurpose::BlindSpot(first) => v.is_ally() || st.younger_by(*m, first, by),
                    MinionPurpose::BurnAllyUpTo(n) => v.is_ally() && st.ally_cost(*m) <= n,
                    MinionPurpose::MoveOntoAny(_, not) => *m != not,
                    MinionPurpose::MoveToYoungerLocked(c) => st.cards[c.index()]
                        .host
                        .is_some_and(|h| v.is_vampire() && v.locked && st.younger_by(*m, h, by)),
                    // One option a city: its first holder in play.
                    MinionPurpose::SecessionCity(c) => {
                        let city = |x: crate::ids::MinionId| match crate::state::title_key(
                            st.claimed_title(x),
                        ) {
                            Some(crate::state::TitleKey::City(k)) => Some(k),
                            _ => None,
                        };
                        st.cards[c.index()].host != Some(*m)
                            && city(*m).is_some_and(|k| {
                                !(0..m.index()).any(|i| {
                                    let o = crate::ids::MinionId(i as u32);
                                    st.minions[i].present()
                                        && st.cards[c.index()].host != Some(o)
                                        && city(o) == Some(k)
                                })
                            })
                    }
                    MinionPurpose::Rearrange(c) => v.ready() && self.rearrange_fits(*m, c),
                    MinionPurpose::HealHost(h) => {
                        st.minions[h.index()].blood == 1
                            && v.ready()
                            && v.blood > 0
                            && st.sect_of(*m) == Some(crate::crypt::Sect::Anarch)
                    }
                    MinionPurpose::LockYoungerThan(than) => {
                        v.ready() && !v.locked && v.is_vampire() && st.younger_by(*m, than, by)
                    }
                    MinionPurpose::LockOtherAnarch(first) => {
                        *m != first
                            && v.ready()
                            && !v.locked
                            && st.sect_of(*m) == Some(crate::crypt::Sect::Anarch)
                    }
                    MinionPurpose::UnlockAnarch => {
                        v.ready() && st.sect_of(*m) == Some(crate::crypt::Sect::Anarch)
                    }
                    MinionPurpose::BurnBloodOfClan(c) => {
                        v.ready() && v.clan() == Some(c) && v.blood > 0
                    }
                    // Any minion, a torpid one too (RTR 19960112, rules-qa
                    // 88.9).
                    MinionPurpose::HostCard(c) => st.can_hold(*m, st.cards[c.index()].card, &[]),
                    MinionPurpose::HolderAtSuccess(c, h) | MinionPurpose::HostCardOn(c, h) => {
                        h.admits(v)
                            && st.cards[c.index()].host != Some(*m)
                            && st.can_hold(*m, st.cards[c.index()].card, &[])
                    }
                    MinionPurpose::Damage(_)
                    | MinionPurpose::WeaponDamage(_)
                    | MinionPurpose::BlockMark(_) => v.ready(),
                    MinionPurpose::DamageVampire(_) | MinionPurpose::DamageVampireBy { .. } => {
                        v.ready() && v.is_vampire()
                    }
                    MinionPurpose::GainBlood { below_capacity, .. } => {
                        v.ready()
                            && v.is_vampire()
                            && (!below_capacity || st.capacity_of(*m).is_some_and(|c| v.blood < c))
                    }
                    MinionPurpose::EquipFoundOn { card, copy } => {
                        self.equip_found_candidates(of, card, copy).contains(m)
                    }
                    MinionPurpose::BloodTo { not, .. } => {
                        *m != not && v.is_vampire() && v.blood > 0
                    }
                    MinionPurpose::StealFromTorpid { actor, younger, .. } => {
                        v.in_torpor
                            && v.is_vampire()
                            && !self.action.as_ref().is_some_and(|a| a.siphoned.contains(m))
                            && (!younger
                                || st.gehenna_in_play() > 0
                                || st.younger_by(*m, actor, by))
                    }
                    MinionPurpose::DamageImbued { except, .. } => {
                        v.ready() && v.is_imbued() && *m != except
                    }
                    MinionPurpose::DamageOtherVampire { except, .. } => {
                        v.ready() && v.is_vampire() && *m != except
                    }
                    MinionPurpose::DamageOtherMinion { except, .. } => v.ready() && *m != except,
                    MinionPurpose::BloodFromTo { from, clan, .. } => {
                        *m != from && v.ready() && v.is_vampire() && v.clan() == Some(clan)
                    }
                    MinionPurpose::BloodToBishopNotFull { from, .. } => {
                        *m != from
                            && v.is_vampire()
                            && crate::cards::TitleClass::Bishop.matches(st.title_of(*m))
                            && st.capacity_of(*m).is_some_and(|c| v.blood < c)
                    }
                    MinionPurpose::GuessChosen { .. } => v.is_vampire(),
                    MinionPurpose::BecomeCombatant { .. } => {
                        v.ready() && self.free_fighters(by).contains(m)
                    }
                    MinionPurpose::CancelManeuver(o) => {
                        *m == o
                            && self
                                .combat
                                .as_ref()
                                .is_some_and(|c| c.maneuver_undo.is_some())
                    }
                    MinionPurpose::BurnSelfContested(card) => v.crypt_card().is_some_and(|c| {
                        crate::crypt::CRYPT[c as usize].name
                            == crate::crypt::CRYPT[card as usize].name
                    }),
                    MinionPurpose::BurnOfCrowdedClan(_) => {
                        v.is_vampire()
                            && v.clan().is_some_and(|c| {
                                st.minions_of(of)
                                    .filter(|&o| {
                                        let w = &st.minions[o.index()];
                                        w.is_vampire() && w.clan() == Some(c)
                                    })
                                    .count()
                                    >= 3
                            })
                    }
                    // The oldest ready vampires left, the one picked
                    // excluded.
                    MinionPurpose::OldestHuntingGround(first) => {
                        let left = |o: &crate::ids::MinionId| {
                            Some(*o) != first
                                && st.minions[o.index()].ready()
                                && st.minions[o.index()].is_vampire()
                        };
                        left(m)
                            && st.capacity_of(*m)
                                == st
                                    .minions_of(of)
                                    .filter(left)
                                    .filter_map(|o| st.capacity_of(o))
                                    .max()
                    }
                    MinionPurpose::LockOldest(c, by) => {
                        v.clan() == Some(c)
                            && st.capacity_by(*m, by)
                                == st
                                    .minions_of(of)
                                    .filter(|&o| st.minions[o.index()].clan() == Some(c))
                                    .filter_map(|o| st.capacity_by(o, by))
                                    .max()
                    }
                    MinionPurpose::HuntBloodTo { hunter, .. } => *m != hunter && v.is_vampire(),
                    MinionPurpose::JointBlocker(x, y) => (*m == x || *m == y) && v.ready(),
                    MinionPurpose::Lock | MinionPurpose::Corrupt => true,
                    MinionPurpose::CorruptAmong(at) => at.contains(v.owner),
                    MinionPurpose::LockReady => v.ready(),
                }
            })
            .collect()
    }

    /// The allies in `seat`'s ash heap matching one of `of` (any, if
    /// empty), one entry per card.
    /// Corrupt Construction's removals: ally and retainer cards of the ash
    /// heap and hand, vampires of the ash heap (crypt cards are never in
    /// hand), one choice per card.
    pub(crate) fn removable_for_life(&self, seat: SeatId) -> Vec<Choice> {
        use crate::decision::Zone;
        let s = &self.state.seats[seat.index()];
        let minion = |c| crate::cards::CardFilter::AllyOrRetainer.matches(c);
        let mut options: Vec<Choice> = distinct(&s.ash, minion)
            .into_iter()
            .map(|card| Choice::TakeFrom {
                zone: Zone::AshHeap,
                card,
            })
            .collect();
        options.extend(
            distinct(&s.ash_crypt, crate::state::vampire_card)
                .into_iter()
                .map(Choice::AshVampire),
        );
        options.extend(
            distinct(&s.hand, minion)
                .into_iter()
                .map(|card| Choice::TakeFrom {
                    zone: Zone::Hand,
                    card,
                }),
        );
        options
    }

    /// The vampires Anarch Convert can make Anarch: non-titled ones of
    /// `seat`'s, already Anarch included (PIB 20121031), not himself.
    pub(super) fn converts(
        &self,
        seat: SeatId,
        convert: crate::ids::MinionId,
    ) -> Vec<crate::ids::MinionId> {
        self.untitled_vampires(seat)
            .into_iter()
            .filter(|&m| m != convert)
            .collect()
    }

    /// The non-titled vampires `seat` controls, in torpor too (Gilbert
    /// Duane: an Anarch one a legal no-op pick).
    pub(super) fn untitled_vampires(&self, seat: SeatId) -> Vec<crate::ids::MinionId> {
        let st = &self.state;
        st.minions_of(seat)
            .filter(|&m| {
                st.minions[m.index()].is_vampire() && st.title_of(m) == crate::crypt::Title::None
            })
            .collect()
    }

    /// The ready vampires a `ChooseForCard` may pick: its seat's, of its
    /// clan, other than the first chosen for a second choice; with `of`, any
    /// minion of that seat.
    pub(super) fn choosable(&self, front: Interrupt) -> Vec<crate::ids::MinionId> {
        let Interrupt::ChooseForCard {
            seat,
            card,
            clan,
            second,
            of,
        } = front
        else {
            unreachable!("not a choice for a card");
        };
        let st = &self.state;
        if let Some(of) = of {
            return st.minions_of(of).collect();
        }
        let first = st.cards[card.index()].chosen.first().copied();
        st.minions_of(seat)
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.ready()
                    && v.is_vampire()
                    && clan.is_none_or(|c| v.clan() == Some(c))
                    && !(second && Some(m) == first)
            })
            .collect()
    }

    /// The cards a `MayPutDiscardedOnActor` may put: among the last ones of
    /// its heap, those of its filter, a location never.
    pub(super) fn discarded_for_actor(&self, front: Interrupt) -> Vec<u16> {
        let Interrupt::MayPutDiscardedOnActor { from, last, of, .. } = front else {
            unreachable!("not a discard put");
        };
        let ash = &self.state.seats[from.index()].ash;
        let start = ash.len().saturating_sub(last as usize);
        let mut out: Vec<u16> = (start..ash.len())
            .map(|i| ash[i])
            .filter(|&c| of.matches(c))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Does `seat` hold a card with a mode for `window` (cheap, before the
    /// options are built)?
    pub(crate) fn holds_card_for(&self, seat: SeatId, window: crate::cards::Window) -> bool {
        self.state.seats[seat.index()].hand.iter().any(|&c| {
            crate::cards::lookup(c)
                .is_some_and(|d| d.modes.iter().any(|m| m.windows.contains(&window)))
        })
    }

    /// The plays `seat` may make for `of`'s vampire just gone (Leadership
    /// Vacuum): at `of` only.
    pub(crate) fn titled_left_plays(&self, seat: SeatId, of: SeatId) -> Vec<Choice> {
        self.play_options(seat, &[crate::cards::Window::ReadyTitledLeft], None)
            .into_iter()
            .filter(|o| matches!(o, Choice::Play { target: crate::cards::Target::Seat(t), .. } if *t == of))
            .collect()
    }

    /// Vampires of other Methuselahs a vampire of `seat`'s may give blood
    /// to (Blood Trade).
    pub(super) fn blood_recipients(
        &self,
        seat: SeatId,
        from: MinionId,
        anarchs: bool,
    ) -> Vec<MinionId> {
        (0..self.state.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &self.state.minions[m.index()];
                if anarchs {
                    m != from
                        && v.owner == seat
                        && v.ready()
                        && self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch)
                } else {
                    v.present() && v.is_vampire() && v.owner != seat
                }
            })
            .collect()
    }

    /// The other ready vampires of `seat`'s Heidelberg Castle moves to
    /// from `from`.
    pub(super) fn move_recipients(
        &self,
        seat: SeatId,
        from: MinionId,
        how: crate::cards::Moves,
    ) -> Vec<MinionId> {
        self.state
            .minions_of(seat)
            .filter(|&m| {
                let v = &self.state.minions[m.index()];
                m != from
                    && v.ready()
                    && v.is_vampire()
                    && how.sect.is_none_or(|s| self.state.sect_of(m) == Some(s))
            })
            .collect()
    }

    /// The equipment on `from` that `to` could hold (LSJ 19980831: not on
    /// a vampire barred from it), not pinned to it (Eye of Hazimel).
    pub(super) fn holdable_equipment(&self, from: MinionId, to: MinionId) -> Vec<CardId> {
        self.state
            .equipment_on(from)
            .into_iter()
            .filter(|&c| {
                !self.state.pinned(c)
                    && self
                        .state
                        .can_hold(to, self.state.cards[c.index()].card, &[])
            })
            .collect()
    }

    /// The equipment and retainers on `from` that `to` could have.
    pub(super) fn movable_cards(
        &self,
        from: MinionId,
        to: MinionId,
        how: crate::cards::Moves,
    ) -> Vec<CardId> {
        if self.state.no_equipment_or_retainers(to) {
            return Vec::new();
        }
        let mut out = self.holdable_equipment(from, to);
        if !how.retainers || self.state.no_retainers(to) {
            return out;
        }
        out.extend(
            self.state
                .cards
                .iter()
                .enumerate()
                .filter(|(i, c)| {
                    c.present() && c.host == Some(from) && self.state.is_retainer(CardId(*i as u32))
                })
                .map(|(i, _)| CardId(i as u32)),
        );
        out
    }

    /// `of`'s ready vampires not older than `host`.
    pub(super) fn purge_candidates(&self, of: SeatId, host: MinionId) -> Vec<MinionId> {
        let st = &self.state;
        // Read by the Purge's player, its host's controller (Orun's).
        let by = st.minions[host.index()].owner;
        let cap = st.capacity_by(host, by).unwrap_or(0);
        st.minions_of(of)
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.ready() && v.is_vampire() && st.capacity_by(m, by).is_some_and(|c| c <= cap)
            })
            .collect()
    }

    /// The last copy of `card` taken out of `s`'s `zone`, for a search or a
    /// take from hand or ash heap.
    /// The ready vampires that cast votes against the referendum under way,
    /// not canceled, arena order (Terrifisto).
    pub(crate) fn against_voters(&self) -> Vec<MinionId> {
        let Some(r) = self.referendum.as_ref() else {
            return Vec::new();
        };
        let mut out: Vec<MinionId> = r
            .records
            .iter()
            .filter(|v| !v.canceled && !v.favor)
            .filter_map(|v| match v.source {
                crate::referendum::Source::Vampire(m) => Some(m),
                _ => None,
            })
            .filter(|&m| self.state.minions[m.index()].ready())
            .collect();
        out.sort_by_key(|m| m.0);
        out.dedup();
        out
    }

    /// The oldest ready untitled vampires a moving title card may go to.
    pub(super) fn oldest_for(&self, card: CardId) -> Vec<MinionId> {
        let st = &self.state;
        let Some((clan, sect)) = moving_title(st.cards[card.index()].card) else {
            return Vec::new();
        };
        // Persona Non Grata's bearer cannot gain it.
        let title = st.cards[card.index()].represented_title();
        let all: Vec<MinionId> = st
            .ready_untitled(clan, sect)
            .filter(|&m| title.is_none_or(|t| st.may_gain_title(m, t)))
            .collect();
        let by = st.cards[card.index()].owner;
        let top = all.iter().filter_map(|&m| st.capacity_by(m, by)).max();
        all.into_iter()
            .filter(|&m| st.capacity_by(m, by) == top)
            .collect()
    }

    /// The minions a `CircleBlood` move takes from and the ones it moves
    /// to: a circle's Blood Brothers both, or one minion and the seat's
    /// other ready vampires (Rave).
    fn move_among(&self, seat: SeatId, among: MoveAmong) -> (Vec<MinionId>, Vec<MinionId>) {
        match among {
            MoveAmong::Circle(c) => {
                let members = self.circle_members(seat, c);
                (members.clone(), members)
            }
            MoveAmong::From(f) => {
                let to = self
                    .state
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        m != f && v.ready() && v.is_vampire()
                    })
                    .collect();
                let from = if self.state.minions[f.index()].present() {
                    vec![f]
                } else {
                    vec![]
                };
                (from, to)
            }
        }
    }

    /// `seat`'s Blood Brothers of `circle` in play (in torpor too).
    pub(crate) fn circle_members(&self, seat: SeatId, circle: &'static str) -> Vec<MinionId> {
        self.state
            .minions_of(seat)
            .filter(|&m| {
                let v = &self.state.minions[m.index()];
                v.clan() == Some("Blood Brother") && v.circle() == Some(circle)
            })
            .collect()
    }

    /// The ready `clan` vampires below capacity the Methuselah controls,
    /// from minion `next` on (Amici Noctis).
    pub(super) fn margin_recipients(&self, front: Interrupt) -> Vec<crate::ids::MinionId> {
        let (s, from, clan) = match front {
            Interrupt::MarginPool { seat, clan, .. } => (seat, 0, clan),
            Interrupt::MarginBlood {
                seat, next, clan, ..
            } => (seat, next, clan),
            _ => unreachable!("not a distribution"),
        };
        let st = &self.state;
        st.minions_of(s)
            .filter(|m| {
                let v = &st.minions[m.index()];
                m.0 >= from
                    && v.ready()
                    && v.clan() == Some(clan)
                    && st.capacity_of(*m).is_some_and(|c| v.blood < c)
            })
            .collect()
    }

    /// The pool amounts Amici Noctis may give: at most its cap, at least
    /// what the vampires cannot take.
    pub(super) fn margin_pool_range(&self, front: Interrupt) -> Vec<u8> {
        let Interrupt::MarginPool { left, cap, .. } = front else {
            unreachable!("not the pool step");
        };
        let room = self.margin_recipients(front).len().min(u8::MAX as usize) as u8;
        let hi = left.min(cap);
        let lo = left.saturating_sub(room).min(hi);
        (lo..=hi).collect()
    }

    /// The allies (by card) and retainers `s` controls, other than the
    /// entering `ally`: what War Ghoul's entry may burn.
    pub(super) fn entry_burn_options(&self, s: SeatId, ally: crate::ids::MinionId) -> Vec<Choice> {
        let st = &self.state;
        st.cards
            .iter()
            .enumerate()
            .filter(|&(i, c)| {
                c.present()
                    && c.body != Some(ally)
                    && st.card_controller(CardId(i as u32)) == s
                    && c.bearer().is_some_and(|m| st.minions[m.index()].present())
                    && st.card_in_play_matches(
                        CardId(i as u32),
                        crate::cards::CardFilter::AllyOrRetainer,
                    )
            })
            .map(|(i, _)| Choice::BurnInPlay { card: i as u32 })
            .collect()
    }
}

/// The hand cards Lucubratio's text discards instead of locking for a block:
/// its printed requirement's filter (`Stat::MayDiscardInsteadOfBlockLock`).
fn block_discard_filter(
    st: &crate::state::GameState,
    m: crate::ids::MinionId,
) -> Option<crate::cards::CardFilter> {
    let stat = crate::cards::Stat::MayDiscardInsteadOfBlockLock;
    crate::cards::printing(&st.minions[m.index()], stat)?
        .printed
        .iter()
        .filter(|p| p.stat == stat)
        .flat_map(|p| p.requires)
        .find_map(|r| match r {
            crate::cards::Requirement::HandHas(f, _) => Some(*f),
            _ => None,
        })
}
