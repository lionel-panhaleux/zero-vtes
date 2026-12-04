//! Action-scoped card effects (`Engine::apply_action_effect`), bleeds, and
//! Edge.

use super::{ActionState, Outcome, QueuedCombat};
use crate::cards::families::Family;
use crate::cards::{self, Effect, Hook, PlayCtx, Scope, Target};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Cause;
use crate::plays::{By, HookAt};
use crate::state::CardInPlay;

impl Engine {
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
        type CombatRider = (MinionId, cards::BlockRider, &'static [&'static str]);
        let mut start_after: Option<(MinionId, MinionId, Vec<CombatRider>)> = None;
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
            Effect::ActionBurnPlus(n) => a.action_burn_plus = a.action_burn_plus.saturating_add(n),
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
                if self.rng.effect().below(2) == 0 {
                    a.bleed_mods += n;
                }
            }
            // Heads 0, as Esau's.
            Effect::CoinFlipUnblockableOrDamage(n) => {
                if self.rng.effect().below(2) == 0 {
                    a.unblockable = true;
                } else {
                    damaged = Some((a.acting, n, false));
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
                    a.drop_continuations();
                    start_after = Some((x, y, Vec::new()));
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
            // Fast Reaction, Hidden Lurker: enter combat at once in the
            // after-resolution window (ANK 20221202, LSJ 20040220), dropping
            // unused continuations (LSJ 19980109).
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
                a.drop_continuations();
                let tags = crate::combat::played_tags(play);
                let mut riders = vec![(opponent, cards::BlockRider::NoStrikeFirstRound, tags)];
                if press {
                    riders.push((m, cards::BlockRider::Press, tags));
                }
                start_after = Some((opponent, m, riders));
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
            Effect::AttemptingIntercept(n) | Effect::AttemptingVampireIntercept(n) => {
                let vampire_only = matches!(effect, Effect::AttemptingVampireIntercept(_));
                if let ActionState::Attempt(m) = a.state {
                    if (!vampire_only || self.state.minions[m.index()].is_vampire())
                        && !(n > 0
                            && a.no_gear_intercept
                            && cards::equipment_or_conviction(play.card))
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
                    a.momentum.clear();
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
            Effect::DamageActing(n) => damaged = Some((a.acting, n, true)),
            Effect::UnpreventableDamageActing(n) => damaged = Some((a.acting, n, false)),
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
            Effect::BurnBledLibraryPerPoolLost => {
                if let (Some(prey), n) = (a.bleed_target, a.bleed_target_pool_lost) {
                    if n > 0 {
                        self.burn_library_top(prey, n);
                    }
                }
            }
            Effect::DamageBlocker(n) => {
                if let Some(&b) = a.blocked_by.last() {
                    damaged = Some((b, n, false));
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
        if let Some((x, y, riders)) = start_after {
            let ready = |m: MinionId| {
                self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
            };
            if ready(x) && ready(y) && !self.state.sworn_apart(x, y) {
                self.start_combat_after_resolution(x, y);
                if self.combat.is_some() {
                    self.combat_riders(&riders);
                }
            }
        }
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
        if let Some((m, n, preventable)) =
            damaged.filter(|&(m, _, _)| self.state.minions[m.index()].present())
        {
            if preventable {
                self.damage_out_of_combat_preventable(m, n, false);
            } else {
                self.damage_out_of_combat(m, n, false);
            }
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
    pub(super) fn announced_at_target_riders(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let acting = a.acting;
        let on_acting: Vec<(crate::notes::Source, Effect)> = self
            .fired_riders(
                Hook::HostActionAnnounced,
                &crate::plays::HookAt::on(&|c| c.bearer() == Some(acting)),
            )
            .into_iter()
            .flat_map(|(card, r)| {
                r.effects
                    .iter()
                    .copied()
                    .map(move |e| (crate::notes::Source::Card(card), e))
            })
            .collect();
        let target = a
            .directed_minion()
            .filter(|t| self.state.minions[t.index()].present());
        let mut effects: Vec<(crate::notes::Source, Effect)> = Vec::new();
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
                    .flat_map(|r| {
                        r.effects
                            .iter()
                            .copied()
                            .map(move |e| (crate::notes::Source::Minion(target), e))
                    }),
            );
        }
        effects.extend(on_acting);
        for (src, e) in effects {
            match e {
                // Tails: the action fails at once — no block, no cost — the
                // acting minion locked and the action counted for NRA
                // (rules-qa 16.6); Alternate Personality's toll to its
                // controller, an oust possible.
                Effect::CoinFlipActionFails { toll_pool } if self.rng.effect().below(2) == 0 => {
                    if self.state.minions[acting.index()].present() {
                        self.state.minions[acting.index()].locked = true;
                    }
                    if toll_pool > 0 {
                        let s = self.state.minions[acting.index()].owner;
                        self.caused(Cause::Effect(src), |e| {
                            e.state.seats[s.index()].lose_pool(toll_pool as i32);
                        });
                        if self.state.seats[s.index()].pool <= 0 && self.acting_pool_out(s) {
                            return true;
                        }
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

    /// Forced Awakening: those that did not block since it was played burn
    /// their blood as the action resolves, another's block included (LSJ
    /// 19990421; rules-qa 30.2; ANK 20230319).
    pub(super) fn awakening_burns(&mut self, blocker: Option<MinionId>) {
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

    /// A bleed action card's "if the bleed is successful" effects (Break
    /// the Bonds, The Platinum Protocol), in printed order.
    pub(super) fn bleed_successful_effects(&mut self, play: &PlayCtx, prey: SeatId, amount: u8) {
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
    pub(super) fn uncontrolled_target_left(&self, ctx: &PlayCtx) -> bool {
        matches!(ctx.target, Target::Uncontrolled(i)
            if (i as usize) < self.state.seats[ctx.seat.index()].uncontrolled.len())
    }

    /// Riders of the cards on the acting minion remembering the prey it is
    /// about to bleed (Spying Mission [OBF]), all at once, last (ANK
    /// 20200609, LSJ 19980105): the bleed they add.
    pub(super) fn about_to_bleed_riders(&mut self, acting: MinionId, prey: SeatId) -> u8 {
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

    /// `m` employs `card` of `seat`'s ash heap matching `of`, if still
    /// there and employable at the version named with it: its cost paid,
    /// then on `m` (Patrizia Giovanni).
    pub(super) fn employ_from_ash(
        &mut self,
        seat: SeatId,
        m: MinionId,
        card: u16,
        of: cards::CardFilter,
    ) {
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
}
