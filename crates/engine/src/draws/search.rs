//! Library, crypt, ash heap, and uncontrolled-region search and placement
//! helpers.

use super::Interrupt;
use crate::cards::{self, CardFilter, Effect};
use crate::decision::{Choice, Zone};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::Label;
use crate::notes::{Cause, Source};
use crate::state::{distinct, CardId};

impl Engine {
    /// Alastor's half cost of `card`, rounded down: (pool, blood), X as 0;
    /// each half less its payer's reductions, the pool half the caller's,
    /// the blood half the chosen vampire's (owner, rules-qa 124.7; LSJ
    /// 20040518).
    pub(super) fn alastor_cost(
        &self,
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    ) -> (u8, u8) {
        let st = &self.state;
        let pool = crate::cards::pool_cost(st, seat, card, crate::cards::Target::Minion(minion))
            .max(0) as u8;
        let blood = crate::cards::blood_cost(st, card, 0);
        let pool = (pool / 2).saturating_sub(st.seat_equip_discount(seat, card));
        let off = st.printed_cost_off(minion, card, 0);
        let blood = (blood / 2).saturating_sub(off.blood + off.either) + off.blood_extra;
        (pool, blood)
    }

    /// The equipment cards in `seat`'s library Alastor can put on `minion`:
    /// by card (the order is hidden), its half cost payable — the pool
    /// `seat`'s, the blood the vampire's. Requirements are ignored, not
    /// "only one vehicle" and its kin (rules-digest §3.17: never a second).
    /// Bauble's (`linked`): of its filters, at no cost.
    pub(crate) fn alastor_equipment(
        &self,
        seat: SeatId,
        minion: crate::ids::MinionId,
        linked: Option<(CardId, &'static [crate::cards::CardFilter])>,
    ) -> Vec<u16> {
        let st = &self.state;
        crate::state::distinct(&st.seats[seat.index()].library, |c| {
            let (pool, blood) = match linked {
                Some(_) => (0, 0),
                None => self.alastor_cost(seat, minion, c),
            };
            if linked.is_some_and(|(_, f)| !f.iter().all(|f| f.matches(c))) {
                return false;
            }
            crate::library::LIBRARY[c as usize]
                .types
                .contains(&crate::library::CardType::Equipment)
                && crate::cards::lookup(c).is_some_and(|d| {
                    d.modes[0].requires.iter().all(|r| match *r {
                        crate::cards::Requirement::ActorWithout(h) => !st.holds_a(minion, h),
                        _ => true,
                    })
                })
                && st.seats[seat.index()].pool >= pool as i32
                && st.minions[minion.index()].blood >= blood
        })
    }

    /// Move `card`, an ally in `s`'s ash heap, to the ready region (locked
    /// with `locked`): put in play, not recruited — its inferior version,
    /// its starting life, able to act this turn (LSJ 20100204).
    pub(crate) fn raise_ash_ally(&mut self, s: SeatId, card: u16, locked: bool) {
        let ash = &mut self.state.seats[s.index()].ash;
        let k = ash.iter().rposition(|&c| c == card).expect("ash ally");
        let (_, copy) = ash.take(k);
        let m = self.put_ally_in_play(s, card, copy);
        self.state.minions[m.index()].locked |= locked;
    }

    /// An ally put in play, not recruited: inferior, its starting life,
    /// able to act this turn (LSJ 20100204).
    /// Imbued `card` of `from`'s ash heap into `s`'s ready region as an
    /// ally, its starting life, able to act (Pressing Flesh, LSJ
    /// 20100211); its ash heap stays `from`'s.
    pub(crate) fn raise_crypt_ally(
        &mut self,
        s: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        from: SeatId,
    ) -> MinionId {
        let life = crate::crypt::CRYPT[card as usize].capacity;
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion {
            copy: crate::copies::Untracked(copy),
            origin: (from != s).then_some(from),
            ..crate::state::Minion::new(s, crate::state::MinionKind::CryptAlly(card), life)
        });
        crate::cards::widen(&mut self.state.printable.0, card);
        self.enter_card_contest(m);
        self.entered_play_riders(m);
        m
    }

    pub(crate) fn put_ally_in_play(
        &mut self,
        s: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
    ) -> MinionId {
        let m = self.recruit_ally(s, card, copy, 0, 0);
        self.state.minions[m.index()].recruited = false;
        m
    }

    /// The vampires of `seat`'s ash heap a `NameAshVampire` may name, by
    /// crypt card.
    pub(super) fn ash_vampire_names(&self, seat: SeatId, burned: Option<bool>) -> Vec<u16> {
        match burned {
            None => crate::state::distinct(
                &self.state.seats[seat.index()].ash_crypt,
                crate::state::vampire_card,
            ),
            Some(since) => self.state.ash_burned_vampires(seat, &[], since),
        }
    }

    pub(crate) fn ash_allies(&self, seat: SeatId, of: &[crate::cards::CardFilter]) -> Vec<u16> {
        distinct(&self.state.seats[seat.index()].ash, |c| {
            crate::cards::ash_ally(c, of)
        })
    }

    /// The Methuselahs still in the game with a card `of` matches in their
    /// ash heap.
    pub(crate) fn ash_heaps_with(&self, of: crate::cards::CardFilter) -> Vec<SeatId> {
        (0..self.state.seats.len() as u8)
            .map(SeatId)
            .filter(|&s| {
                let seat = &self.state.seats[s.index()];
                !seat.ousted && seat.ash.iter().any(|&c| of.matches(c))
            })
            .collect()
    }

    pub(crate) fn ash_ally_heaps(&self) -> Vec<SeatId> {
        (0..self.state.seats.len() as u8)
            .map(SeatId)
            .filter(|&s| !self.state.seats[s.index()].ousted && !self.ash_allies(s, &[]).is_empty())
            .collect()
    }

    /// The distinct crypt cards of `clan` in `seat`'s crypt (Disciple of
    /// Lazarus's search; `None`: any vampire, no imbued, Evil Jensen), with
    /// `CryptSearch`'s `below`, `max_level` (Soul Scan), `name` (Gramle:
    /// that name's cards only, an imbued too), `scarce` and `with`.
    pub(super) fn crypt_of_clan(&self, search: Interrupt) -> Vec<u16> {
        let Interrupt::CryptSearch {
            seat,
            clan,
            below,
            max_level,
            name,
            scarce,
            with,
            ..
        } = search
        else {
            unreachable!("not a crypt search");
        };
        distinct(&self.state.seats[seat.index()].crypt, |c| {
            let c = &crate::crypt::CRYPT[c as usize];
            name.is_none_or(|n| c.name == n)
                && (!scarce || c.scarce)
                && with.is_none_or(|d| c.disciplines.iter().any(|x| x.eq_ignore_ascii_case(d)))
                && clan.map_or(!c.imbued || name.is_some(), |clan| c.clan == clan)
                && below.is_none_or(|b| !c.imbued && c.capacity < b)
                && max_level.is_none_or(|(d, n)| {
                    let level = c
                        .disciplines
                        .iter()
                        .find(|x| x.eq_ignore_ascii_case(d))
                        .map_or(0, |x| {
                            if x.chars().all(|ch| ch.is_ascii_lowercase()) {
                                1
                            } else {
                                2
                            }
                        });
                    level <= n
                })
        })
    }

    /// `seat`'s uncontrolled vampires of `clan`, or all of them.
    /// As `uncontrolled_of`, of printed capacity above `older_than` if set.
    pub(super) fn uncontrolled_older(
        &self,
        seat: SeatId,
        clan: Option<&'static str>,
        older_than: Option<u8>,
    ) -> Vec<usize> {
        self.uncontrolled_of(seat, clan)
            .into_iter()
            .filter(|&i| older_than.is_none_or(|c| self.state.slot_vampire(seat, i).0 > c))
            .collect()
    }

    fn uncontrolled_of(&self, seat: SeatId, clan: Option<&'static str>) -> Vec<usize> {
        match clan {
            Some(c) => self.uncontrolled_of_clan(seat, c),
            None => (0..self.state.seats[seat.index()].uncontrolled.len()).collect(),
        }
    }

    /// The slots of `seat`'s uncontrolled region holding a `clan` vampire.
    pub(super) fn uncontrolled_of_clan(&self, seat: SeatId, clan: &'static str) -> Vec<usize> {
        (0..self.state.seats[seat.index()].uncontrolled.len())
            .filter(|&i| self.state.slot_vampire(seat, i).1 == clan)
            .collect()
    }

    /// The equipment on a diablerie's victim its diablerist could take:
    /// one it could hold, not one barred from it (Soul Gem of Etrius).
    pub(crate) fn diablerie_equipment(
        &self,
        diablerist: MinionId,
        victim: MinionId,
    ) -> Vec<CardId> {
        self.holdable_equipment(victim, diablerist)
            .into_iter()
            .filter(|c| {
                let c = &self.state.cards[c.index()];
                !cards::lookup(c.card).is_some_and(|d| {
                    d.modes[c.mode as usize]
                        .effects
                        .contains(&Effect::NotTakenByDiablerie)
                })
            })
            .collect()
    }

    /// The cards The Art of Memory may move for `minion`: those it played
    /// this action still in `seat`'s ash heap, and the action card bound
    /// for it (LSJ 20041115).
    pub(crate) fn memory_cards(&self, seat: SeatId, minion: crate::ids::MinionId) -> Vec<u16> {
        let Some(a) = self.action.as_ref() else {
            return Vec::new();
        };
        let ash = &self.state.seats[seat.index()].ash;
        let mut out: Vec<u16> = a
            .played_by
            .iter()
            .filter(|&&(m, c, k)| {
                m == minion && (0..ash.len()).any(|i| ash.to_cards()[i] == c && ash.copy(i) == k)
            })
            .map(|&(_, c, _)| c)
            .collect();
        if a.acting == minion && a.seat == seat {
            out.extend(self.card_bound_for_ash(a));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The Discipline master cards `s` could take for `minion`, by zone and
    /// card: the library's by card (its order hidden), the hand's and ash
    /// heap's (`hand_only`: the hand's; `no_hand`: not the hand's;
    /// `library_only`: the library's); not one of a Discipline `minion` has at
    /// superior.
    pub(super) fn discipline_masters(
        &self,
        s: SeatId,
        minion: crate::ids::MinionId,
        named: &'static [&'static str],
        hand_only: bool,
        no_hand: bool,
        library_only: bool,
    ) -> Vec<Choice> {
        let st = &self.state;
        let seat = &st.seats[s.index()];
        // Put on: the card's requirements ignored (LSJ 20051116-2: "eg.
        // diablerie"), the level it adds still capped.
        let fits = |c: u16| {
            cards::lookup(c).is_some_and(|d| {
                d.modes[0].target.is_none_or(|t| {
                    t.filter
                        .iter()
                        .filter(|r| matches!(r, cards::Requirement::TargetNotSuperior(_)))
                        .all(|&r| cards::holds_for_minion(r, st, s, None, None, minion, None))
                })
            })
        };
        let mut out = Vec::new();
        let zones = [
            (Zone::Library, &seat.library),
            (Zone::Hand, &seat.hand),
            (Zone::AshHeap, &seat.ash),
        ];
        let zones = if hand_only {
            &zones[1..2]
        } else if named.is_empty() && !library_only {
            &zones[..]
        } else {
            &zones[..1]
        };
        for &(zone, cards) in zones
            .iter()
            .filter(|&&(z, _)| !(no_hand && z == Zone::Hand))
        {
            out.extend(
                distinct(cards, |c| {
                    CardFilter::HasLabel(Label::Discipline).matches(c)
                        && (named.is_empty() || CardFilter::NamedAny(named).matches(c))
                        && fits(c)
                })
                .into_iter()
                .map(|card| Choice::TakeFrom { zone, card }),
            );
        }
        out
    }

    /// The Disciplines card `id`, in play on a vampire, may give it: those
    /// it lacks at superior, or the card's own list (`among`).
    pub(super) fn placed_disciplines(
        &self,
        id: crate::state::CardId,
        among: &'static [&'static str],
    ) -> Vec<&'static str> {
        let st = &self.state;
        let c = &st.cards[id.index()];
        match c.host.filter(|_| c.present()) {
            Some(_) if !among.is_empty() => among.to_vec(),
            Some(m) => crate::state::disciplines()
                .into_iter()
                .filter(|d| st.discipline_level(m, d) < 2)
                .collect(),
            None => Vec::new(),
        }
    }

    /// The powers requiring `virtue` imbued `m` could have, from `s`'s
    /// library and hand, by zone and card, and `Pass` (no second copy).
    pub(super) fn power_sources(&self, s: SeatId, m: MinionId, virtue: &str) -> Vec<Choice> {
        let st = &self.state;
        let seat = &st.seats[s.index()];
        let lib = &crate::library::LIBRARY;
        let fits = |c: u16| {
            let l = &lib[c as usize];
            l.types.contains(&crate::library::CardType::Power)
                && l.disciplines.contains(&virtue)
                && !st.holds_a(m, crate::cards::Holding::Named(l.name))
        };
        let mut out = vec![Choice::Pass];
        for (zone, cards) in [(Zone::Library, &seat.library), (Zone::Hand, &seat.hand)] {
            out.extend(
                distinct(cards, fits)
                    .into_iter()
                    .map(|card| Choice::TakeFrom { zone, card }),
            );
        }
        out
    }

    /// The conviction cards `s` could give an imbued, by zone and card, and
    /// `Pass` (hand and ash heap; the library too with `library`).
    pub(super) fn conviction_sources(&self, s: SeatId, library: bool) -> Vec<Choice> {
        let seat = &self.state.seats[s.index()];
        let mut out = vec![Choice::Pass];
        let zones = [
            (Zone::Library, &seat.library),
            (Zone::Hand, &seat.hand),
            (Zone::AshHeap, &seat.ash),
        ];
        for (zone, cards) in zones.into_iter().skip(usize::from(!library)) {
            out.extend(
                distinct(cards, |c| {
                    crate::library::LIBRARY[c as usize]
                        .types
                        .contains(&crate::library::CardType::Conviction)
                })
                .into_iter()
                .map(|card| Choice::TakeFrom { zone, card }),
            );
        }
        out
    }

    /// One `BurnInPlay` per distinct conviction on imbued `m`: copies of
    /// one card are the same choice.
    pub(super) fn conviction_choices(&self, m: MinionId) -> Vec<Choice> {
        let st = &self.state;
        let mut seen: Vec<u16> = Vec::new();
        let mut options = Vec::new();
        for c in st.convictions(m) {
            let card = st.cards[c.index()].card;
            if !seen.contains(&card) {
                seen.push(card);
                options.push(Choice::BurnInPlay { card: c.0 });
            }
        }
        options
    }

    pub(super) fn take_from_zone(
        &mut self,
        s: SeatId,
        zone: Zone,
        card: u16,
    ) -> crate::copies::CopyId {
        let seat = &mut self.state.seats[s.index()];
        let from = match zone {
            Zone::Library => &mut seat.library,
            Zone::Hand => &mut seat.hand,
            Zone::AshHeap => &mut seat.ash,
        };
        let k = from.iter().rposition(|&x| x == card).expect("found card");
        from.take(k).1
    }

    /// The mage allies Antonio d'Erlette (`m`) could play, by zone and card:
    /// payable after reductions (LSJ 20090920-2), no unique already in play;
    /// `recruit`: the library's allies `m` could recruit (The Summoning).
    pub(super) fn searched_allies(&self, s: SeatId, m: MinionId, recruit: bool) -> Vec<Choice> {
        let st = &self.state;
        let seat = &st.seats[s.index()];
        let clan = st.minions[m.index()].clan();
        let ok = |c: u16| {
            let lib = &crate::library::LIBRARY[c as usize];
            let versions = self.recruit_versions(s, m, c).filter(|_| recruit);
            let version = versions.map(|v| v.trailing_zeros() as u8);
            let (pool, blood) = self.searched_ally_cost(s, m, c, version);
            (if recruit {
                lib.types.contains(&crate::library::CardType::Ally) && version.is_some()
            } else {
                CardFilter::HasLabel(Label::Mage).matches(c)
            }) && (lib.clans.is_empty()
                || clan.is_some_and(|k| lib.clans.contains(&k))
                || recruit && st.recruits_as_if(m, c))
                && pool <= seat.pool
                && blood <= st.minions[m.index()].blood
                && !(lib.labels.contains(&Label::Unique)
                    && st.cards.iter().enumerate().any(|(i, x)| {
                        x.present() && x.card == c && st.card_controller(CardId(i as u32)) == s
                    }))
        };
        let zones = [(Zone::Library, &seat.library), (Zone::Hand, &seat.hand)];
        let zones = if recruit { &zones[..1] } else { &zones[..] };
        let mut out = Vec::new();
        for &(zone, cards) in zones {
            out.extend(
                distinct(cards, ok)
                    .into_iter()
                    .map(|card| Choice::TakeFrom { zone, card }),
            );
        }
        out
    }

    /// The retainers of `s`'s library (and hand with `hand`) matching
    /// `filter` that `m` could employ now, `off` less, by zone, with the
    /// versions it may (a bit a mode; Muricia's Call, Children of Stone;
    /// LSJ 20080803).
    pub(super) fn searched_retainers(
        &self,
        s: SeatId,
        m: MinionId,
        filter: CardFilter,
        off: u8,
        hand: bool,
    ) -> Vec<(Zone, u16, u16)> {
        let zones = [Zone::Library, Zone::Hand];
        let mut out: Vec<(Zone, u16, u16)> = Vec::new();
        for &zone in &zones[..if hand { 2 } else { 1 }] {
            for (card, mode) in self.employable_from(s, m, Some(filter), false, zone, off, None) {
                match out.iter_mut().find(|(z, c, _)| *z == zone && *c == card) {
                    Some(found) => found.2 |= 1 << mode,
                    None => out.push((zone, card, 1 << mode)),
                }
            }
        }
        out
    }

    /// The versions of ally `card` vampire `m` may recruit, a bit a mode,
    /// its requirements met as normal, never by playing as (LSJ 20050119:
    /// Vlad Tepes's sect and title), but as if met by a recruiter's text
    /// (LSJ 20100413: Petaniqua), by its Disciplines (LSJ 20080803),
    /// payable (`searched_ally_cost`); none: `None`.
    pub(super) fn recruit_versions(&self, s: SeatId, m: MinionId, card: u16) -> Option<u16> {
        let st = &self.state;
        let def = cards::lookup(card)?;
        let payable = |mi: usize| {
            let (pool, blood) = self.searched_ally_cost(s, m, card, Some(mi as u8));
            pool <= st.seats[s.index()].pool && blood <= st.minions[m.index()].blood
        };
        let bits = (0..def.modes.len())
            .filter(|&mi| {
                payable(mi)
                    && cards::has_disciplines(st, m, card, mi)
                    && def.modes[mi].requires.iter().all(|&r| match r {
                        cards::Requirement::ActorSectIn(sects) => {
                            st.sect_of(m).is_some_and(|x| sects.contains(&x))
                                || st.recruits_as_if(m, card)
                        }
                        cards::Requirement::ActorTitleIn(classes) => {
                            classes.iter().any(|c| c.matches(st.title_of(m)))
                                || st.recruits_as_if(m, card)
                        }
                        _ => cards::holds(r, st, s, Some(m), None, None, None, None, false),
                    })
            })
            .fold(0u16, |bits, mi| bits | 1 << mi);
        (bits != 0).then_some(bits)
    }

    /// What Summon History may put in play for `m`: the library and ash
    /// heap allies, retainers and equipment costing `x` or less (a cost X
    /// as 0, PIB 20111101) `m` may hold, or (`vampire`) the crypt and ash
    /// heap's non-scarce vampires of capacity `x` or less.
    pub(super) fn put_in_play_finds(
        &self,
        s: SeatId,
        m: MinionId,
        x: u8,
        vampire: bool,
    ) -> Vec<Choice> {
        use crate::library::{CardType, Cost};
        let seat = &self.state.seats[s.index()];
        if vampire {
            let ok = |c: u16| {
                let v = &crate::crypt::CRYPT[c as usize];
                !v.imbued && !v.scarce && v.capacity <= x
            };
            let mut cards = distinct(&seat.crypt, ok);
            cards.extend(distinct(&seat.ash_crypt, ok));
            cards.sort_unstable();
            cards.dedup();
            return cards.into_iter().map(Choice::AshVampire).collect();
        }
        let ok = |c: u16| {
            let lib = &crate::library::LIBRARY[c as usize];
            let cost = |k: Cost| match k {
                Cost::Fixed(n) => n,
                Cost::None | Cost::X => 0,
            };
            let kind = [CardType::Ally, CardType::Retainer, CardType::Equipment]
                .iter()
                .any(|t| lib.types.contains(t));
            kind && cost(lib.pool_cost).max(cost(lib.blood_cost)) <= x
                && (lib.types.contains(&CardType::Ally) || self.state.can_hold(m, c, &[]))
        };
        let mut out = Vec::new();
        for (zone, cards) in [(Zone::Library, &seat.library), (Zone::AshHeap, &seat.ash)] {
            out.extend(
                distinct(cards, ok)
                    .into_iter()
                    .map(|card| Choice::TakeFrom { zone, card }),
            );
        }
        out
    }

    /// The pile Summon History searched, shuffled afterward.
    pub(super) fn shuffle_searched(&mut self, s: SeatId, vampire: bool) {
        let seat = &mut self.state.seats[s.index()];
        if vampire {
            seat.crypt.shuffle(&mut self.rng);
        } else {
            seat.library.shuffle(&mut self.rng);
        }
    }

    /// A searched ally (`Interrupt::AllySearch`), its reductions picked
    /// (`ctx.discounts`): paid, then recruited or put in play.
    pub(crate) fn ally_found(
        &mut self,
        ctx: crate::cards::PlayCtx,
        recruit: bool,
        from_hand: bool,
    ) {
        let (s, card) = (ctx.seat, ctx.card);
        let minion = ctx.actor.expect("searching vampire");
        let mode = recruit.then_some(ctx.mode);
        let (pool, blood) = self.searched_ally_cost(s, minion, card, mode);
        let offs = self.take_discounts(&ctx);
        let (pool, blood, used) = self.reduced(pool, blood, (offs.0, offs.1, &offs.2));
        self.spend_counters(&used);
        let paid = Cause::Cost(Source::Played {
            card,
            copy: *ctx.copy,
        });
        self.caused(paid, |e| e.state.lose_blood(minion, blood));
        match mode {
            // Recruited: it cannot act this turn (RBK recruit-ally); the
            // vampire's recruit riders.
            Some(mode) => {
                self.recruit_ally(s, card, *ctx.copy, mode, 0);
                self.recruits_or_employs_riders(minion);
            }
            None => {
                self.put_ally_in_play(s, card, *ctx.copy);
            }
        }
        if from_hand {
            self.replace(s, 1, None);
        }
        self.state.seats[s.index()].library.shuffle(&mut self.rng);
        // Its pool paid last: an oust ends the search.
        if pool > 0 {
            let mut loss = vec![0i32; self.state.seats.len()];
            loss[s.index()] = pool;
            self.caused(paid, |e| e.burn_pool_batch(&loss));
        }
    }

    /// A searched retainer (`Interrupt::RetainerSearch`), its reductions
    /// picked (`ctx.discounts`) and `off` taken: paid, then employed with
    /// `extra_life`; the library shuffled if it was searched.
    pub(crate) fn retainer_found(
        &mut self,
        ctx: crate::cards::PlayCtx,
        extra_life: u8,
        off: u8,
        searched: bool,
    ) {
        let (s, card, mode) = (ctx.seat, ctx.card, ctx.mode);
        let minion = ctx.actor.expect("searching vampire");
        let (mut pool, mut blood) = self.employ_cost(s, minion, card, mode);
        crate::plays::reduce(&mut pool, &mut blood, off);
        let offs = self.take_discounts(&ctx);
        let (pool, blood, used) = self.reduced(pool, blood, (offs.0, offs.1, &offs.2));
        self.spend_counters(&used);
        let blood = self.blood_if_any(minion, card, mode, blood);
        let paid = Cause::Cost(Source::Played {
            card,
            copy: *ctx.copy,
        });
        self.caused(paid, |e| e.state.burn_blood(minion, blood));
        let id = self.put_retainer(s, minion, ctx, false);
        self.state.cards[id.index()].counters += extra_life;
        self.state.cards[id.index()].extra_life.0 += extra_life;
        self.recruits_or_employs_riders(minion);
        if searched {
            self.state.seats[s.index()].library.shuffle(&mut self.rng);
        }
        // Its pool paid last: an oust ends the search.
        if pool > 0 {
            let mut loss = vec![0i32; self.state.seats.len()];
            loss[s.index()] = pool;
            self.caused(paid, |e| e.burn_pool_batch(&loss));
        }
    }

    /// One of Zhenga's hires (`Interrupt::ExtraHires`), its reductions
    /// picked: hired, its entry effects before the next pick (War Ghoul
    /// burning the first; LSJ 20070707), the hires asked on.
    pub(crate) fn extra_hire(&mut self, ctx: crate::cards::PlayCtx, left: u8, hired: u8) {
        let (seat, minion) = (ctx.seat, ctx.actor.expect("the hiring vampire"));
        let before = self.interrupts.len();
        self.hire_from_hand(ctx);
        let entered = self.interrupts.split_off(before);
        self.interrupts.insert(
            0,
            Interrupt::ExtraHires {
                seat,
                minion,
                left: left - 1,
                hired: hired + 1,
            },
        );
        for (i, x) in entered.into_iter().enumerate() {
            self.interrupts.insert(i, x);
        }
    }

    /// The (pool, blood) a searched ally costs, `m`'s printed reductions
    /// and the cost modifiers in play applied; `recruit`, the version
    /// recruited, its surcharges on `m` too, as a normal recruit pays them
    /// (Darlene Killian, Jenna Cross; rules-qa 119.2).
    fn searched_ally_cost(
        &self,
        s: SeatId,
        m: MinionId,
        card: u16,
        recruit: Option<u8>,
    ) -> (i32, u8) {
        use crate::library::Cost;
        let lib = &crate::library::LIBRARY[card as usize];
        let mode = recruit.unwrap_or(0);
        let off = self.state.printed_cost_off(m, card, mode);
        let mut pool = cards::pool_cost(&self.state, s, card, crate::cards::Target::None);
        let mut blood = match lib.blood_cost {
            Cost::Fixed(n) => n,
            Cost::None | Cost::X => 0,
        };
        if recruit.is_some() {
            blood += self.card_surcharge(m, card, mode, 0);
        }
        off.apply(&mut pool, &mut blood);
        if recruit.is_some() {
            blood = self.blood_if_any(m, card, mode, blood);
        }
        (pool, blood)
    }

    /// Goblinism [MYT]: the haven still in `seat`'s hand, `minion` with no
    /// haven yet ("a minion can have only one haven"), its cost payable.
    pub(super) fn may_put_found_on(
        &self,
        seat: SeatId,
        minion: crate::ids::MinionId,
        card: u16,
    ) -> bool {
        let st = &self.state;
        let (pool, blood) = self.found_on_cost(seat, minion, card);
        st.minions[minion.index()].present()
            && st.seats[seat.index()].hand.contains(&card)
            && !st.holds_a(minion, crate::cards::defs::ONE_HAVEN)
            && st.seats[seat.index()].pool >= pool
            && st.minions[minion.index()].blood >= blood
    }

    /// The pool and blood the haven costs "as normal" (Therbold Realty's
    /// discount included).
    fn found_on_cost(&self, seat: SeatId, minion: crate::ids::MinionId, card: u16) -> (i32, u8) {
        let st = &self.state;
        let pool = crate::cards::pool_cost(st, seat, card, crate::cards::Target::Minion(minion));
        let blood =
            crate::cards::blood_cost(st, card, 0).saturating_sub(st.equip_discount(minion, card));
        (pool.max(0), blood)
    }

    /// Put the haven from `seat`'s hand on `minion`, its cost paid: in play
    /// with its own layers, with no as-played window.
    pub(super) fn put_found_on(&mut self, seat: SeatId, minion: crate::ids::MinionId, card: u16) {
        let (pool, blood) = self.found_on_cost(seat, minion, card);
        let s = &mut self.state.seats[seat.index()];
        let i = s
            .hand
            .iter()
            .rposition(|&c| c == card)
            .expect("the haven in hand");
        let (_, copy) = s.hand.take(i);
        self.paying(|e| {
            e.state.seats[seat.index()].lose_pool(pool);
            e.state.lose_blood(minion, blood);
        });
        self.note_pool_burned(seat);
        let placed = crate::state::CardInPlay::entering(card, copy, seat, Some(minion), 0);
        self.place_now(placed, crate::plays::ModeLayers::Push, false);
        self.others_master_draws_for(seat, card);
        if pool > 0 && self.state.seats[seat.index()].pool <= 0 {
            self.acting_pool_out(seat);
        }
    }
}
