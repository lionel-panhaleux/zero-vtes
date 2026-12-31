//! A decision's prompt in English (docs/protocol.md §5): what is chosen,
//! when its window and options alone do not say — the terms of a play,
//! an ability or a referendum, the choice an effect asks, or the in-flight
//! play of a `card_as_played` window. Told from the decision's `purpose`,
//! `source`, `about`, and `play`; `None` where none of them says more than
//! the options.

use zvtes_api::ids::{DueKind, Purpose, Window};
use zvtes_api::message::{About, Decision, PlayView};
use zvtes_api::option::{CardRef, SlotRef};
use zvtes_api::view::Target;

use crate::Names;

/// The prompt of a decision.
pub fn prompt(d: &Decision, n: &Names) -> Option<String> {
    let none = About::default();
    let a = d.about.as_ref().unwrap_or(&none);
    let p = Prompt { d, a, n };
    match d.purpose {
        Some(purpose) => p.asked(purpose),
        None if !d.due.is_empty() => Some(p.dues()),
        None if d.window == Window::CardAsPlayed => p.as_played(),
        None => p.terms(),
    }
}

struct Prompt<'a> {
    d: &'a Decision,
    a: &'a About,
    n: &'a Names<'a>,
}

impl Prompt<'_> {
    fn minion(&self) -> Option<String> {
        self.a.minion.map(|c| self.n.minion_bare(c))
    }

    fn to(&self) -> Option<String> {
        self.a.to.map(|c| self.n.minion_bare(c))
    }

    fn card(&self) -> Option<String> {
        self.a.card.as_ref().map(|c| card(c, self.n))
    }

    fn clan(&self) -> Option<String> {
        self.a.clan.as_deref().map(|c| self.n.value(c))
    }

    fn seat(&self) -> Option<String> {
        self.a.seat.map(|s| self.n.seat(s))
    }

    /// "your" or "Seat's".
    fn whose(&self) -> Option<String> {
        let s = self.a.seat?;
        Some(match s == self.d.seat {
            true => "your".into(),
            false => format!("{}'s", self.n.seat(s)),
        })
    }

    /// "of yours" or "of Seat".
    fn of(&self) -> Option<String> {
        let s = self.a.seat?;
        Some(match s == self.d.seat {
            true => "of yours".into(),
            false => format!("of {}", self.n.seat(s)),
        })
    }

    fn detail(&self) -> Option<&str> {
        self.a.detail.as_deref()
    }

    /// The prompt of a choice an effect asks.
    fn asked(&self, p: Purpose) -> Option<String> {
        use Purpose as P;
        let a = self.a;
        Some(match p {
            P::GiveBlood => format!(
                "Choose the vampire who receives 1 blood from {}",
                self.minion()?
            ),
            P::AnarchConvert => match self.detail() {
                Some("chosen") => "Gain 1 pool or draw 1 card from your crypt".into(),
                _ => format!(
                    "{} enters play: you can remove him from the game to make a non-titled \
                     vampire you control Anarch",
                    self.minion()?
                ),
            },
            P::DiablerieEquipment => format!(
                "Choose the equipment {} takes from {}",
                self.to()?,
                self.minion()?
            ),
            P::MoveBetween => match self.detail() {
                None => format!(
                    "Choose the vampire to move blood, equipment and retainers with {}",
                    self.minion()?
                ),
                Some("blood") => format!(
                    "How much blood moves from {} to {}?",
                    self.minion()?,
                    self.to()?
                ),
                _ => format!(
                    "Move equipment or retainers from {} to {}",
                    self.minion()?,
                    self.to()?
                ),
            },
            P::PayOrBurn => format!("{} burns unless you burn {} pool", self.card()?, a.n?),
            P::PoolOrMinionBurned => {
                format!("{} burns unless you burn {} pool", self.minion()?, a.n?)
            }
            P::LockOrDiscard => format!("{} is locked unless you discard a card", self.minion()?),
            P::MayDiscardForBlock => format!(
                "{} can discard a card instead of locking for the block",
                self.minion()?
            ),
            P::BloodOrBurned => match self.card() {
                Some(c) => format!("{} burns {} blood or {c} is burned", self.minion()?, a.n?),
                None => format!("{} burns {} blood or is burned", self.minion()?, a.n?),
            },
            P::StoreSearch => format!(
                "Search your library for non-unique equipment to put on {} ({} more at most)",
                self.card()?,
                a.n?
            ),
            P::EntryBurn => format!(
                "{} entered play: burn an ally or retainer you control",
                self.minion()?
            ),
            P::MayPutOn => format!("You can put {} on {}", self.card()?, self.minion()?),
            P::PutFoundOn => format!(
                "You can put {} on {} instead, paying its cost",
                self.card()?,
                self.minion()?
            ),
            P::MayAddCounter => format!("You can add 1 counter to {}", self.card()?),
            P::MayBottomTop => "You can move the cards you reordered to the bottom of your library, \
                 in the same order"
                .into(),
            P::MayStoreAim => format!(
                "You can move {} onto Light Intensifying Goggles",
                self.card()?
            ),
            P::MayGainPool => format!("{}: you can gain {} pool", self.minion()?, a.n?),
            P::MayBurnEdgeForPool => format!("You can burn the Edge to gain {} pool", a.n?),
            P::BuyTitle => format!("{}: you may pay pool for a title", self.minion()?),
            P::NameClan => format!("{}: name the clan he changes to", self.minion()?),
            P::RemoveClanVampireOrBurn => format!(
                "{}: remove a vampire of your ash heap, or of your uncontrolled region for {} pool, from the game, or burn it",
                self.card()?,
                a.n?
            ),
            P::TimeAuction => {
                let lot = self.minion().or_else(|| self.card())?;
                match (a.seat, a.n) {
                    (Some(_), Some(n)) => format!(
                        "Malkavian Time Auction: bid more than {}'s {} pool for {}",
                        self.seat()?,
                        n,
                        lot
                    ),
                    _ => format!("Malkavian Time Auction: bid pool for {lot}"),
                }
            }
            P::EquipFromHandOnEntry => format!(
                "{}: you may equip a weapon from your hand, its cost paid",
                self.minion()?
            ),
            P::ReadyTitledLeft => format!(
                "A titled vampire of {} left the ready region: you may play a card",
                self.seat()?
            ),
            P::NameMasterDiscipline => {
                "Choose the master Discipline card to become the fledgling".into()
            }
            P::NameAnyAshMinion => match a.seat {
                Some(_) => format!("Choose the minion card in {}'s ash heap", self.seat()?),
                None => "Choose the ash heap of the minion to put in play".into(),
            },
            P::RepresentPicks => format!(
                "Put a vampire of your uncontrolled region in play as a mummy ({} more at most)",
                a.n?
            ),
            P::BurnCopiesPick => format!(
                "Choose a copy of {} in play to burn ({} more)",
                self.card()?,
                a.n?
            ),
            P::KeepSpentBlood => format!(
                "Choose the card on {} keeping the {} blood spent on {}",
                self.minion()?,
                a.n?,
                self.card()?
            ),
            P::BurnReplacement => format!(
                "{} would burn: choose the replacement applying",
                self.minion()?
            ),
            P::BloodOrNoStrike => format!(
                "{} cannot strike this round unless it burns {} blood now",
                self.minion()?,
                a.n?
            ),
            P::NameActionDiscipline => {
                format!("{}: which Discipline does the action gain?", self.minion()?)
            }
            P::NamedOntoOrDamage => format!(
                "Move a {} from your hand or ash heap onto {}, or it takes {} damage",
                self.card()?,
                self.minion()?,
                a.n?
            ),
            P::DamageVoterForBlood => format!(
                "{} can burn 1 blood to inflict {} damage on a ready vampire that voted against",
                self.minion()?,
                a.n?
            ),
            P::NameAshEquipment => match self.detail() {
                Some(_) => format!("Choose the equipment in {}'s ash heap", self.seat()?),
                None => format!("{}: choose the ash heap to equip from", self.minion()?),
            },
            P::MayBurnBloodToBurnPool => format!(
                "{}: you can burn {} blood to burn {} of {}'s pool",
                self.minion()?,
                a.m?,
                a.n?,
                self.seat()?
            ),
            P::MayMoveEdgePool => format!(
                "{}: you gain pool from the Edge, you can move it to her",
                self.minion()?
            ),
            P::NameAshRetainer => format!(
                "{}: name the retainer in your ash heap to employ",
                self.minion()?
            ),
            P::LookPreySlot => format!(
                "Choose a card of {}'s uncontrolled region to look at",
                self.seat()?
            ),
            P::HideOneCard => format!(
                "Celestial Harmony: choose the hand card you keep hidden from {}",
                self.seat()?
            ),
            P::MayDiscardToKeep => format!(
                "{} takes {}: you can discard a master card to keep it",
                self.seat()?,
                self.card()?
            ),
            P::BoonAuction => match a.n {
                Some(n) => format!(
                    "Extremis Boon: bid more than {n} pool to keep {} in the game",
                    self.seat()?
                ),
                None => format!("Extremis Boon: bid pool to keep {} in the game", self.seat()?),
            },
            P::FoundVersion => format!(
                "{}: choose the version {} enters play at",
                self.minion()?,
                self.card()?
            ),
            P::MayHuntBloodToPool => format!(
                "{} hunts: you can move 1 of the blood to your pool",
                self.minion()?
            ),
            P::MayGainBlood => format!(
                "{}: a wraith enters play, you can gain {} blood",
                self.minion()?,
                a.n?
            ),
            P::MayGainHandSize => format!(
                "{}: you can get +{} hand size until the end of the turn",
                self.minion()?,
                a.n?
            ),
            P::EntryRemoveForLife => format!(
                "{}: remove ally, retainer or vampire cards of your ash heap or hand, 1 life each",
                self.minion()?
            ),
            P::EntryRemoveOrBurn => format!(
                "{} burns unless you remove an ally or vampire in your ash heap from the game",
                self.minion()?
            ),
            P::BlockToll => format!(
                "{}'s block attempt has a toll: pay it or resign the attempt",
                self.minion()?
            ),
            P::CancelAttempt => format!("{} can cancel its block attempt", self.minion()?),
            P::Reorder => format!(
                "Reorder the top {} cards of your library: choose card {} from the top",
                a.n?,
                a.m? + 1
            ),
            P::MinionOf => {
                let of = self.of()?;
                match self.detail()? {
                    "lock" => format!("You can lock a minion {of}"),
                    "move_onto_any" => format!("Choose any minion to get {}", self.card()?),
                    "move_to_younger_locked" => {
                        format!("Choose a younger locked vampire to get {}", self.card()?)
                    }
                    "heal_host" => "You can have a ready Anarch burn 1 blood to add 1 life".into(),
                    "burn_ally_up_to" => format!("You can burn an ally {of}"),
                    "lock_other_anarch" => "Choose another ready Anarch of yours to lock".into(),
                    "blind_spot" => {
                        format!("Choose a minion {of} that cannot block or react to that vampire")
                    }
                    "corrupt" => format!("Choose a minion {of} to get a corruption counter"),
                    "lock_vampires" => format!("Lock up to two vampires {of}"),
                    "lock_younger" => {
                        format!("Lock an unlocked ready vampire {of} younger than the acting one")
                    }
                    "siphon" => format!("Choose a vampire in torpor to steal {} blood from", a.n?),
                    "equip_found_on" => format!("Choose a ready minion {of} to equip the card found"),
                    "rearrange" => format!("Choose a ready minion {of} to take {}", self.card()?),
                    "blood_to_acting" => {
                        format!(
                            "Choose a non-blocking vampire {of} to move blood to the acting one"
                        )
                    }
                    "unlock_anarch" => "You can unlock a ready Anarch".into(),
                    "burn_blood" => {
                        format!("Choose a ready {} of yours to burn 1 blood", self.clan()?)
                    }
                    "host_card" => format!("Choose the minion {of} who gets {}", self.card()?),
                    "lock_oldest" => {
                        format!("Choose one of the oldest {} {of} to lock", self.clan()?)
                    }
                    "hunt_blood_to" => format!(
                        "You can move {} blood of the hunt to another vampire of yours",
                        a.n?
                    ),
                    "oldest_gain_blood" => {
                        "Choose one of your two oldest ready vampires to gain 1 blood".into()
                    }
                    "gain_blood" => {
                        format!("Choose a ready vampire of yours to gain {} blood", a.n?)
                    }
                    "burn_crowded_clan" => {
                        "Choose a vampire to burn, of a clan you control 3 or more of".into()
                    }
                    "burn_self_contested" => {
                        "Choose which of your two copies of this vampire to burn".into()
                    }
                    "damage" => format!(
                        "Choose a ready minion of yours to take {} unpreventable damage",
                        a.n?
                    ),
                    "damage_imbued" => format!(
                        "Choose another ready imbued of yours to take {} unpreventable damage",
                        a.n?
                    ),
                    "block_mark" => {
                        "Choose a ready minion your vampire gets intercept against until your next unlock".into()
                    }
                    "baron_city" => format!(
                        "You can choose a vampire whose city {} makes yours baron of",
                        self.card()?
                    ),
                    "joint_blocker" => {
                        "Choose which of your two vampires is the blocking one".into()
                    }
                    "become_combatant" => {
                        "Choose a Blood Brother to become your combatant".into()
                    }
                    "guess_chosen" => format!(
                        "You can burn {} pool to guess {}'s vampire",
                        a.n?,
                        self.card()?
                    ),
                    "blood_from_to" => format!(
                        "Choose a ready {} to receive {} blood",
                        self.clan()?,
                        a.n?
                    ),
                    "blood_to_bishop" => format!(
                        "Choose a bishop of your predator's not at full capacity to receive {} blood",
                        a.n?
                    ),
                    "cancel_maneuver" => "Cancel the opposing minion's maneuver?".into(),
                    _ => return None,
                }
            }
            P::CorruptionOwner => format!(
                "Choose whose corruption counter on {} burns",
                self.minion()?
            ),
            P::AvoidDamage => format!(
                "{} takes {} unpreventable aggravated damage unless it burns {} blood",
                self.minion()?,
                a.m?,
                a.n?
            ),
            P::DiscardFromHandOf => match self.seat() {
                Some(s) => format!("Discard a card from {s}'s hand (they replace it)"),
                None => "Choose the hand to discard a card from (they replace it)".to_string(),
            },
            P::DiscardChosen => match self.detail() {
                Some("combat") => format!("Discard {} combat card(s) of your choice", a.n?),
                _ => format!("Discard {} card(s) of your choice", a.n?),
            },
            P::RemoveFromAsh => format!(
                "Remove {} card(s) in {} ash heap from the game",
                a.n?,
                self.whose()?
            ),
            P::DisciplineSearch => format!(
                "You can search for a Discipline master card to put on {}",
                self.minion()?
            ),
            P::MasterFromHandOrBurn => format!(
                "Put a Discipline master card from your hand on {}, or burn it",
                self.minion()?
            ),
            P::ExtraHires => format!(
                "{} can recruit or employ up to {} more allies and retainers from your hand",
                self.minion()?,
                a.n?
            ),
            P::MayDrawExtra => match a.n {
                Some(n) if n > 1 => format!(
                    "{}: you can draw {n} cards (discard afterward)",
                    self.card().or_else(|| self.minion())?
                ),
                _ => format!(
                    "{}: you can draw an additional card (discard afterward)",
                    self.card().or_else(|| self.minion())?
                ),
            },
            P::MayLockToDiscardLooked => format!(
                "{}: you can lock it to discard the top card of {}'s library",
                self.card()?,
                self.seat()?
            ),
            P::MayBurnLookedMaster => format!(
                "{}: the top card is a master; you can burn {} blood to burn it",
                self.card()?,
                a.n?
            ),
            P::CoercedSide => format!(
                "Kindred Coercion: {} abstains, or its votes go to the side you choose",
                self.minion()?
            ),
            P::PlayedCardToHand => format!(
                "The Art of Memory: move a card {} played this action to your hand",
                self.minion()?
            ),
            P::MayLockForDisciplineSearch => format!(
                "{}: you can lock it for a ready vampire of yours to get 1 blood and a Master: Discipline card",
                self.card()?
            ),
            P::MayLockForBlood => format!(
                "{}: you can lock it to move 1 blood from the blood bank to its vampire",
                self.card()?
            ),
            P::MayLockCardForBlock => format!(
                "{}: you can lock it instead of {} for the block",
                self.card()?,
                self.minion()?
            ),
            P::BloodToCardUpTo => format!(
                "How much blood (up to {}) {} moves onto {}",
                a.n?,
                self.minion()?,
                self.card()?
            ),
            P::StoreFromAshOf => format!(
                "Choose the card of {}'s ash heap to move onto {}",
                self.seat()?,
                self.card()?
            ),
            P::FavorAuction => format!(
                "Igoli's Loyalty: cast all your vampires' votes and ballots in favor \
                 for {} pool, or decline",
                a.n?
            ),
            P::BloodForVotes => format!(
                "Mob Rule: burn 1 blood of a vampire of capacity above {} for votes \
                 (more above {}), or pass",
                a.n?, a.m?
            ),
            P::StealFromSlot => match self.detail() {
                Some("burn") => format!(
                    "Choose an uncontrolled minion of {} to burn {} blood from",
                    self.seat()?,
                    a.n?
                ),
                Some(_) => format!("How much blood {} steals (up to {})", self.minion()?, a.n?),
                None => format!(
                    "Choose an uncontrolled minion of {} to steal up to {} blood from",
                    self.seat()?,
                    a.n?
                ),
            },
            P::CryptToReady => format!(
                "Choose a vampire of capacity below {} in your crypt to put in play with {} blood",
                a.n?, a.m?
            ),
            P::BurnFromLibraryTop => format!(
                "You can burn one of the top {} cards of {}'s library",
                a.n?,
                self.seat()?
            ),
            P::MayTorture => format!(
                "The Path of Lilith: you can lock it to put a torture counter on {}",
                self.minion()?
            ),
            P::PursuitDraw => format!("{}: replace a card and draw more", self.card()?),
            P::PursuitDiscard => format!("{}: discard {} card(s)", self.card()?, a.n?),
            P::PurgePick => format!(
                "Choose a ready vampire of {} not older than {} to go to torpor",
                self.seat()?,
                self.minion()?
            ),
            P::MoveBloodUpTo => format!(
                "How much blood does {} move to {}?",
                self.minion()?,
                self.to()?
            ),
            P::StealUpTo => format!(
                "How much blood does {} steal from {}?",
                self.to()?,
                self.minion()?
            ),
            P::BurnBloodUpTo => format!("How much blood does {} burn?", self.minion()?),
            P::AllySearch => format!(
                "{}: you can search for an ally to put in play",
                self.minion()?
            ),
            P::RetainerSearch => format!(
                "{}: you can search for a retainer to employ",
                self.minion()?
            ),
            P::GainConviction => format!("{}: you can give them a conviction", self.minion()?),
            P::BurnConvictions => format!("{}: which conviction does it burn?", self.minion()?),
            P::NameConviction => {
                format!("{}: which conviction pays for the action?", self.minion()?)
            }
            P::MayCancelCombat => format!("{}: you can cancel the combat", self.minion()?),
            P::PowerSearch => format!(
                "{}: you can search for a power to put on them",
                self.minion()?
            ),
            P::AvengeImbued => format!(
                "{}: you can burn a conviction to inflict 1 damage on {}",
                self.minion()?,
                self.to()?
            ),
            P::Redraw => format!(
                "{}: you can put {} on the bottom of your library and draw a new card",
                self.minion()?,
                self.card()?
            ),
            P::RemoveUncontrolled => {
                "Remove a crypt card in your uncontrolled region from the game".into()
            }
            P::ChooseForCard => {
                let clan = self.clan().unwrap_or_else(|| "vampire".into());
                let who = match self.detail()? {
                    "unblockable_non_bleed" => {
                        format!("the {clan} whose non-bleed actions cannot be blocked")
                    }
                    "does_not_unlock" => format!("the {clan} who does not unlock as normal"),
                    _ => format!("the card's chosen {clan}"),
                };
                format!("{}: choose {who}", self.card()?)
            }
            P::ExchangeAnarch => match self.card() {
                Some(c) => format!("Choose the card in your hand to exchange for {c}"),
                None => "Choose a card requiring an Anarch in your ash heap, to exchange with \
                         a card in your hand"
                    .into(),
            },
            P::PoolForCard => format!("You can burn {} to gain {} pool", self.card()?, a.n?),
            P::LockForPool => format!("You can lock {} to gain {} pool", self.card()?, a.n?),
            P::StealForCorruption => format!(
                "You can burn the corruption counters on {} to steal it",
                self.minion()?
            ),
            P::SwapEquipFromPrey => format!(
                "{} can take an equipment from your prey's hand instead",
                self.minion()?
            ),
            P::MayNewCombat => format!(
                "You can burn {} to have the combatants begin another combat",
                self.card()?
            ),
            P::AwardTrophy => format!("You can award a trophy to {}", self.minion()?),
            P::TakeChosen => format!("{} can take {} or burn it", self.minion()?, self.card()?),
            P::MoveClot => format!("You can move a clot counter to {}", self.minion()?),
            P::ClotFate => format!("{} burns or goes to torpor", self.minion()?),
            P::ChooseCardCircle => format!("Choose a circle for {}", self.card()?),
            P::BurnOrFail => match self.card() {
                Some(c) => format!("{} can burn blood or {c} burns", self.minion()?),
                None => format!("{} can burn blood or the action fails", self.minion()?),
            },
            P::PreySlotHalf => "Choose a crypt card of your prey's to burn half its blood".into(),
            P::MayJoinCombat => format!(
                "{} can lock to enter combat with the opposing minion",
                self.minion()?
            ),
            P::GainVictimDiscipline => format!(
                "{} can gain a level of a Discipline the victim had",
                self.minion()?
            ),
            P::BurnBloodToAnarch => {
                format!("{} can burn 1 blood to become Anarch", self.minion()?)
            }
            P::MayJoinSect => format!(
                "{} can choose to become {}",
                self.minion()?,
                capitalize(self.detail()?)
            ),
            P::MakeAnarch => format!(
                "You can burn 1 blood from {} to make {} Anarch",
                self.card()?,
                self.minion()?
            ),
            P::AshurPicks => match self.detail() {
                Some("to_library") => format!(
                    "Choose up to {} more ash heap cards to shuffle into your library",
                    a.n?
                ),
                _ => "Choose the card in your ash heap to put in your hand".into(),
            },
            P::AshToLibraryTop => format!(
                "Choose {} more ash heap cards requiring an imbued to put on top of your library",
                a.n?
            ),
            P::AshToLibraryBottom => format!(
                "You can put up to {} more ash heap cards on the bottom of your library",
                a.n?
            ),
            P::CutLibrary => "You can cut your library once".into(),
            P::RedirectFirst => {
                "Both strikes send the opposing vampire to a new combat: choose which resolves first"
                    .into()
            }
            P::DrainBeforeSteals => format!(
                "{} drains the opposing minion as blood is stolen: choose which comes first",
                self.card()?
            ),
            P::RetakeFromAsh => format!(
                "{}: replace it by taking it back from your ash heap, or draw",
                self.card()?
            ),
            P::ReplaceFromResearch => {
                "Replace it with a card of your research area, or draw".into()
            }
            P::ReplaceFromAsh => {
                "Replace the card discarded with another library card of your ash heap".into()
            }
            P::PlacedDiscipline => format!("{}: choose its Discipline", self.card()?),
            P::PlacedClan => format!("{}: choose its clan", self.card()?),
            P::RetainerDamageOrder => format!(
                "{} and {} take damage at once: choose which takes it first",
                self.minion()?,
                self.card()?
            ),
            P::BurnLocationsForPool => format!(
                "You can burn a location you control for 1 pool ({} burned so far)",
                a.n?
            ),
            P::ResearchSearch => format!(
                "Search your library for a card to put in your research area ({} more at most)",
                a.n?
            ),
            P::XConvictions => format!(
                "{}: burn a conviction to add 1 to {}'s X?",
                self.minion()?,
                self.card()?
            ),
            P::BecomesAnarch => "Choose a non-titled vampire of yours to become Anarch".into(),
            P::LockOrPay => format!("Lock {} or burn {} pool", self.card()?, a.n?),
            P::LibraryToHand => match self.detail() {
                Some(_) => format!("{}: search your library?", self.minion()?),
                None => "Choose a card in your library to put in your hand".into(),
            },
            P::LibraryToTop => "Choose a card in your library to put on top of it".into(),
            P::BloodOrCamarilla => format!("{} burns 1 blood or becomes Camarilla", self.minion()?),
            P::BloodOrPool => format!(
                "A ready vampire of yours other than {} burns {} blood, or burn {} pool",
                self.minion()?,
                a.n?,
                a.m?
            ),
            P::ContestPayment => format!(
                "Pay the contest of {}: 1 pool, or 1 blood from it or from Olugbenga",
                self.minion()?
            ),
            P::PoolOrNoTransfers => format!(
                "Burn {} pool, or lose all transfers in your next influence phase",
                a.n?
            ),
            P::PoolOrVampire => format!(
                "Burn {} pool, or burn a vampire of yours with capacity {} or more to burn {}",
                a.n?,
                a.cap?,
                self.card()?
            ),
            P::CryptTopPick => format!(
                "Choose one of the top {} cards of your crypt to move to your uncontrolled region",
                a.n?
            ),
            P::CryptSearch => format!(
                "Choose a {} in your crypt to move to your uncontrolled region",
                self.clan().unwrap_or_else(|| "vampire".into())
            ),
            P::PreySlotToPool => format!(
                "Choose the uncontrolled vampire of {} whose blood goes to their pool",
                self.seat()?
            ),
            P::NameSlotPair => match self.detail() {
                Some(_) => "Choose the vampire in your uncontrolled region to get it".into(),
                None => format!(
                    "Choose the uncontrolled vampire of {} to move 1 blood from",
                    self.seat()?
                ),
            },
            P::CircleBlood => match (self.minion(), self.to(), self.card(), self.clan()) {
                (Some(f), Some(_), ..) => format!("How much blood {f} moves"),
                (Some(f), None, _, Some(_)) => {
                    format!("Choose the Blood Brother {f} moves blood to")
                }
                (Some(f), None, _, None) => format!("Choose the vampire {f} moves blood to"),
                (None, _, Some(c), Some(_)) => format!("Choose the Blood Brother {c} moves to"),
                (None, _, Some(c), None) => format!("Choose the vampire {c} moves to"),
                (None, _, None, Some(k)) => format!(
                    "Choose a Blood Brother of the {k} Circle to move blood or equipment from \
                     (or stop)"
                ),
                (None, _, None, None) => {
                    "Choose blood or equipment to move to your other ready vampires (or stop)"
                        .into()
                }
            },
            P::ChooseCircle => format!("Choose the circle {} belongs to", self.minion()?),
            P::BaseSearch => format!(
                "Choose the base version of {} to merge with (crypt, uncontrolled region or \
                 ash heap)",
                self.minion()?
            ),
            P::PoolToVampires => match self.to() {
                Some(t) => format!("How much blood moves from your pool to {t}"),
                None => {
                    "Choose a vampire of yours to move blood to from your pool (or stop)".into()
                }
            },
            P::DistributeFrom => format!(
                "You can move 1 blood from {} to a {} in your uncontrolled region ({} more at \
                 most)",
                self.minion()?,
                self.clan()?,
                a.n?
            ),
            P::UncontrolledBlood => match self.clan() {
                Some(c) => format!(
                    "Add {} blood to a {c} vampire in your uncontrolled region",
                    a.n?
                ),
                None => format!(
                    "You can add {} blood to a vampire in your uncontrolled region",
                    a.n?
                ),
            },
            P::AllyFromAsh => {
                "Choose the ally to move from your ash heap to your ready region".into()
            }
            P::MaySkipTurn => "You can skip your entire turn (First Tradition)".into(),
            P::LookedToHand => format!(
                "Scrounging: you can move {} more of the cards looked at to your hand",
                a.m?
            ),
            P::MastersFromHand => format!(
                "You can put {} more master Discipline cards from your hand on {}",
                a.n?,
                self.minion()?
            ),
            P::MayTakeTitle => "Will of the Council: you can burn it to take the torpid prince's title".into(),
            P::MayTakeEdge => "Instability: you can take the Edge".into(),
            P::Bid => match (a.seat, a.n) {
                (Some(_), Some(n)) => format!(
                    "Hostile Takeover: bid more than {}'s {} pool for {}",
                    self.seat()?,
                    n,
                    self.minion()?
                ),
                _ => format!("Hostile Takeover: bid pool for {}", self.minion()?),
            },
            P::GuessNumber => format!(
                "Malkavian Prank: guess the number from 1 to {} {} holds",
                a.n?,
                self.seat()?
            ),
            P::TakeCountersUpTo => format!(
                "Take up to {} counters from {} to your pool",
                a.n?,
                self.card()?
            ),
            P::MayBurnInsteadOfUnlock => format!(
                "{} can burn {} instead of unlocking as normal",
                self.minion()?,
                self.card()?
            ),
            P::MayBurnWeapon => format!("You can burn a weapon {} has", self.minion()?),
            P::MayBurnAllyForLocation => format!(
                "You can burn an ally instead of {}",
                self.card()?
            ),
            P::MaySaveEmptyLocation => format!(
                "You can add a counter to {} before it burns",
                self.card()?
            ),
            P::CounterDestination => "Choose the card the counter goes to".into(),
            P::MaySetNextRange => "You can set the range for the next round".into(),
            P::BlockWouldSucceed => format!("{}'s block is about to succeed", self.minion()?),
            P::NamedX => format!(
                "Charming Lobby: choose X for the political action card {} called",
                self.minion()?
            ),
            P::TorporMassacre => "White Nights Massacre: burn a vampire in torpor, or all of them by locking a werewolf ally or discarding a White Nights Massacre".into(),
            P::MayMillCopy => format!(
                "You can search your library for another {} and move it to your ash heap",
                self.card()?
            ),
            P::MayRecycleCanceled => format!(
                "You can move the canceled {} from your ash heap to your library",
                self.card()?
            ),
            P::BeastDisciplines => "Choose a Discipline for the Great Beast, at superior".into(),
            P::StorePreyAsh => {
                "Choose the library card of your prey's ash heap to move onto the Fragments".into()
            }
            P::NameOwnAshCard => "Name the library card in your ash heap to take back".into(),
            P::NameAshVampire => {
                "Name the vampire in your ash heap to move to your uncontrolled region".into()
            }
            P::StoreOwnAsh => format!(
                "Choose the library card of your ash heap to move onto {}",
                self.card()?
            ),
            P::StoreUpTo => format!(
                "You can put up to {} more equipment cards of your hand, then of your ash heap, face down on {}",
                a.n?,
                self.card()?
            ),
            P::StoreOwnHand => format!(
                "Choose the card of your hand to put face down on {}",
                self.card()?
            ),
            P::StoredToLibraryTop => format!(
                "Choose the card on {} to put on top of your library",
                self.card()?
            ),
            P::NameUncontrolled => {
                "Choose the vampire in your uncontrolled region to remove from the game".into()
            }
            P::NameAshPair => {
                "Name the card two copies of which in your prey's ash heap to remove".into()
            }
            P::NameTargetAshCard => "Name the library card of their ash heap to exchange".into(),
            P::PreyReplacement => {
                "Draw the replacement from your library or, face up, from your prey's".into()
            }
            P::MayCancelHuntingGround => format!(
                "{}: you can cancel this use of your prey's hunting ground",
                self.minion()?
            ),
            P::ActionX => format!("Choose X for {}'s action", self.minion()?),
            P::MayPutDiscardedOnActor => format!(
                "You can put one of the equipment cards discarded on {}",
                self.minion()?
            ),
            P::MayReadyChosen => format!(
                "{}: its counters and its vampire's reach that vampire's capacity; you can move it to your ready region",
                self.card()?
            ),
            P::ChooseUncontrolledForCard => format!(
                "{}: choose a vampire in your uncontrolled region",
                self.card()?
            ),
            P::MayGainPoolForCard => format!(
                "{}: your prey gained pool in their master phase; you can gain {} pool",
                self.card()?,
                a.n?
            ),
            P::MoveForBlood => format!(
                "{} can burn {} blood to move {} to your ready region",
                self.minion()?,
                a.n?,
                self.to()?
            ),
            P::MoveCardToTitled => format!(
                "Move {} to another justicar or Inner Circle member",
                self.card()?
            ),
            P::SecretNumber => "Secretly choose a number".into(),
            P::RockPaperScissors => "Secretly choose rock, paper or scissors".into(),
            P::SearchEquipFor => format!(
                "Search your library for an equipment card to put on {}",
                self.minion()?
            ),
            P::PutInPlaySearch => format!(
                "Search for a card of cost or capacity {} or less to put in play for {}",
                a.n?,
                self.minion()?
            ),
            P::MoveCardToOldest => format!(
                "Move {} to one of the oldest ready untitled vampires of its clan and sect",
                self.card()?
            ),
            P::MayTakeAggravatedAsNormal => format!(
                "{} takes {} aggravated damage: treat 1 as normal?",
                self.minion()?,
                a.n?
            ),
            P::MayPreventOutOfCombat => format!(
                "{} takes {} damage: burn counters on {} to prevent?",
                self.minion()?,
                a.n?,
                self.card()?
            ),
            P::CombatStandIn => format!(
                "You can lock {} to fight in {}'s place",
                self.card()?,
                self.minion()?
            ),
            P::MayBurnBloodToPeek => format!(
                "{} can burn 1 blood for you to look at {}'s hand",
                self.minion()?,
                self.seat()?
            ),
            P::RetainerBurnsWeaponOrDamage => format!(
                "{} burns a weapon {} has, or damages it",
                self.card()?,
                self.minion()?
            ),
            P::MayPreventForBlood => format!(
                "{} can burn {} blood to prevent the opposing strike's damage",
                self.minion()?,
                a.n?
            ),
            P::ShortfallPicks => format!(
                "{} is short of blood: choose who receives the next one",
                self.minion()?
            ),
            P::MayUnlock => format!("{} can unlock", self.minion()?),
            P::SearchOnto => format!("Search a card to put on {}", self.minion()?),
            P::SecondCopyOnto => format!(
                "You can put another {} on {} from your hand or ash heap",
                self.card()?,
                self.minion()?
            ),
            P::ReturnBeforeBurn => format!(
                "{} returns and burns as the action ends: choose which comes first",
                self.card()?
            ),
            P::DrawUpTo => format!("How many cards do you draw (up to {})?", a.n?),
            P::BindLocation => format!(
                "Choose a location you control for {}: it leaves the game without it",
                self.minion()?
            ),
            P::HandCardAway => "Move a card from your hand to your ash heap or library".into(),
            P::ExchangeLooked => format!("{} can exchange the card looked at", self.minion()?),
            P::BurnOverCapacity => format!(
                "{} holds more Orun and Aye than its capacity: choose which burns",
                self.minion()?
            ),
            P::MayReturnDiscards => {
                "You can shuffle the cards discarded this discard phase into your library".into()
            }
            P::MayBurnForBlock => format!(
                "{} can burn 1 blood instead of locking for the block",
                self.minion()?
            ),
            P::MayBottomLooked => format!(
                "{} can burn {} blood to move the card looked at to the bottom of your library",
                self.minion()?,
                a.n?
            ),
            P::MayFailAction => {
                format!(
                    "The block failed: you can make {}'s action fail",
                    self.minion()?
                )
            }
            P::MayLockToFight => format!(
                "{} can lock to enter combat with {}",
                self.minion()?,
                self.to()?
            ),
            P::MayMoveBlood => format!(
                "You can move {} blood from {} to {}",
                a.n?,
                self.minion()?,
                self.to()?
            ),
            P::DualFormKept => format!(
                "{}'s Dual Form set left the ready region: choose the one kept",
                self.minion()?
            ),
            P::ReductionAtResolution => format!(
                "{} can take 1 blood off the card's cost to pay it",
                self.minion()?
            ),
            P::GiveCardTo => format!("Choose who takes control of {}", self.card()?),
            P::BurnOrder => "Choose who burns their pool next".into(),
            P::MoveOffBurnedBearer => format!(
                "{} is about to be burned: put {} on another minion?",
                self.minion()?,
                self.card()?
            ),
            // A rider replacing (Visit from the Capuchin), beside a draw
            // alternative.
            P::Replacement => {
                "Replace a card: burn a counter from a card instead, or draw from a card's store"
                    .into()
            }
            P::DrawUp => "Draw up to your hand size: choose where each card comes from".into(),
            P::Draws => format!(
                "Draw {} more card(s); then as many as you drew go to the bottom of your library",
                a.n?
            ),
            P::Bottom if self.detail() == Some("top") => format!(
                "Put {} more card(s) from your hand on top of your library, the last one on top",
                a.n?
            ),
            P::Bottom => format!(
                "Put {} more card(s) from your hand on the bottom of your library",
                a.n?
            ),
            P::MarginPool => format!(
                "Of {} blood, choose how much goes to your pool (at most {}); the rest to your \
                 ready {}",
                a.n?,
                a.cap?,
                self.clan()?
            ),
            P::MarginBlood => format!(
                "{} blood to your ready {} below capacity: choose who gets the next",
                a.n?,
                self.clan()?
            ),
            _ => return None,
        })
    }

    /// What a minion phase owes before it ends (`Decision::due`).
    fn dues(&self) -> String {
        let owed: Vec<String> = self
            .d
            .due
            .iter()
            .map(|d| {
                let m = || self.n.minion_bare(d.copy);
                match d.kind {
                    DueKind::Hunt => format!("{} must hunt first", m()),
                    DueKind::Action => format!("{} must take its action first", m()),
                    DueKind::Bleed => format!("{} must bleed first", m()),
                    // The card in play taking control of its host.
                    DueKind::TakeControl => {
                        format!("{} must take control of its host first", self.n.own(d.copy))
                    }
                    DueKind::Unknown => format!("{} must act first", m()),
                }
            })
            .collect();
        format!("Before this phase ends: {}", owed.join("; "))
    }

    /// The prompt of a `card_as_played` window: who played which card, its
    /// mode, acting minion, target, and announced play terms.
    fn as_played(&self) -> Option<String> {
        let src = self.d.source.as_ref()?;
        let name = card(src, self.n);
        let Some(play) = self.d.play.as_deref() else {
            return Some(format!("As played: {name}"));
        };
        let mut out = format!("{} plays {name}", self.n.seat(play.seat));
        if let Some(m) = play.mode.as_ref() {
            out += &crate::option::mode(m);
        }
        if let Some(actor) = play.actor {
            out += &format!(" with {}", self.n.minion_bare(actor));
        }
        if let Some(target) = self.play_target(play) {
            out += &format!(" on {target}");
        }
        let terms = self.play_terms(play);
        if !terms.is_empty() {
            out += &format!(" ({})", terms.join("; "));
        }
        Some(out)
    }

    fn slot_label(&self, r: SlotRef) -> String {
        if let Some(copy) = self
            .d
            .view
            .seats
            .get(r.seat as usize)
            .and_then(|s| s.uncontrolled.get(r.slot as usize))
            .and_then(|u| u.card.copy)
            .filter(|&c| self.n.knows(c))
        {
            return self.n.copy_bare(copy);
        }
        match r.seat == self.d.seat {
            true => format!("your uncontrolled vampire #{}", r.slot + 1),
            false => format!(
                "{}'s uncontrolled vampire #{}",
                self.n.seat(r.seat),
                r.slot + 1
            ),
        }
    }

    fn play_target(&self, play: &PlayView) -> Option<String> {
        match play.target {
            Some(Target::Seat { seat }) => Some(self.n.seat(seat)),
            Some(Target::Card { copy }) if self.n.knows(copy) => Some(self.n.copy_bare(copy)),
            Some(Target::Card { .. }) => play
                .slot
                .map(|r| self.slot_label(r))
                .or_else(|| Some("an uncontrolled vampire".into())),
            None => play.slot.map(|r| self.slot_label(r)),
        }
    }

    fn play_terms(&self, play: &PlayView) -> Vec<String> {
        let mut parts = Vec::new();
        let detail = play.detail.as_deref();
        if let Some(x) = play.x {
            let plural = |unit: &str| {
                if x == 1 {
                    format!("1 {unit}")
                } else {
                    format!("{x} {unit}s")
                }
            };
            parts.push(match detail {
                Some(
                    "blood_range" | "up_to_target_blood" | "x_blood" | "blood_on_target"
                    | "chosen_blood" | "life_from_target" | "actor_gain" | "command_picks"
                    | "ash_heap_vampire" | "name_played_combat",
                ) => format!("{x} blood"),
                Some("equipment") => format!("{x} blood paid"),
                Some("x_pool" | "boon_pool" | "steal_pool") => format!("{x} pool"),
                Some("x_counters") => plural("counter"),
                Some("x_convictions") => plural("conviction"),
                Some("x_held") => format!("{x} locked"),
                Some(
                    "x_hand_cards" | "hand_cards" | "x_animals_in_hand" | "hand_to_bottom"
                    | "discard_at_random",
                ) => plural("card"),
                Some("x_own_ash_cards") => format!("{} from ash heap", plural("card")),
                Some("up_to_margin") => format!("{x} blood to pool"),
                Some("target_capacity") => format!("capacity {x}"),
                Some("copies_controlled") => {
                    if x == 1 {
                        "1 copy".into()
                    } else {
                        format!("{x} copies")
                    }
                }
                _ => format!("X = {x}"),
            });
        }
        if !play.minions.is_empty() {
            let list: Vec<String> = if play.points.len() == play.minions.len() {
                play.minions
                    .iter()
                    .zip(&play.points)
                    .map(|(&m, &pts)| format!("{} ({pts})", self.n.minion_bare(m)))
                    .collect()
            } else {
                play.minions
                    .iter()
                    .map(|&m| self.n.minion_bare(m))
                    .collect()
            };
            let joined = list.join(", ");
            parts.push(match detail {
                Some("black_hand_vampire") => format!("Black Hand vampire: {joined}"),
                Some("second_unblockable_non_bleed") => format!("unblockable: {joined}"),
                Some("second_chosen" | "second_target" | "optional_second_target") => {
                    format!("second target: {joined}")
                }
                Some("hold_target" | "card_destination") => format!("recipient: {joined}"),
                Some("contested_vampire") => format!("contested: {joined}"),
                _ => format!("chosen: {joined}"),
            });
        }
        if !play.slots.is_empty() {
            let joined = play
                .slots
                .iter()
                .map(|&r| self.slot_label(r))
                .collect::<Vec<_>>()
                .join(", ");
            parts.push(format!("chosen: {joined}"));
        }
        if !play.cards.is_empty() {
            let joined = play
                .cards
                .iter()
                .map(|c| card(c, self.n))
                .collect::<Vec<_>>()
                .join(", ");
            let with_seat = match play.term_seat {
                Some(s) => format!("{joined} ({}'s ash heap)", self.n.seat(s)),
                None => joined,
            };
            parts.push(match detail {
                Some("burn_named") => format!("burn: {with_seat}"),
                Some("name_card" | "named_referendum") => {
                    format!("named: {with_seat}")
                }
                Some("equipment" | "put_in_play") => format!("from hand: {with_seat}"),
                Some("contested_card") => format!("contested: {with_seat}"),
                _ => with_seat,
            });
        }
        if let Some(d) = play.discipline.as_deref() {
            parts.push(self.n.value(d));
        }
        if let Some(c) = play.clan.as_deref() {
            parts.push(self.n.value(c));
        }
        parts
    }

    /// The prompt of a play's, a cost's, an ability's, a rider's or a
    /// referendum's terms: the card, then what is chosen.
    fn terms(&self) -> Option<String> {
        let a = self.a;
        let source = self.d.source.as_ref().map(|c| card(c, self.n));
        let what = match self.d.window {
            Window::PlayTerms => match self.detail()? {
                "second_unblockable_non_bleed" => format!(
                    "choose the {} whose non-bleed actions cannot be blocked",
                    self.clan()?
                ),
                "second_chosen" => format!("choose the card's chosen {}", self.clan()?),
                "meet_as" => format!("choose the requirement {} meets", self.minion()?),
                "grant_payer" => format!(
                    "choose the card or vampire paying the Discipline {} lacks",
                    self.minion()?
                ),
                "title_grant" => format!(
                    "choose whether {} burns the additional blood its title grant costs",
                    self.minion()?
                ),
                // `to` may be an uncontrolled vampire (Grooming the Protégé).
                "blood_range" => match (self.minion(), self.a.to.map(|c| self.n.copy_bare(c))) {
                    (Some(m), Some(t)) => format!("how much blood to move from {m} to {t}"),
                    (Some(m), None) => format!("how much blood to move from {m} to your pool"),
                    _ => "how much blood".into(),
                },
                "up_to_target_blood" => format!("how much blood to take from {}", self.minion()?),
                "x_blood" => "X, paid in blood".into(),
                "x_convictions" => "X, paid in convictions".into(),
                "up_to_margin" => "how much blood moves to your pool".into(),
                "boon_pool" => "how much pool to give".into(),
                "burn_named" => format!("which {} to burn", self.card()?),
                "ash_heap_ally" => "the ash heap to take an ally from".into(),
                "ally" => "the ally".into(),
                "ash_heap_pick" => "the ash heap to take a card from".into(),
                "ash_pick" => "the card".into(),
                "contested_vampire" => "your contested vampire".into(),
                "contested_card" => "your contested card".into(),
                "equipment" => "the equipment".into(),
                "equipment_cost" => format!(
                    "how much of the cost {} pays in blood",
                    self.minion().unwrap_or_else(|| "the vampire".into())
                ),
                "put_in_play" => "the card to put in play".into(),
                "command_picks" => {
                    "the next younger vampire of your uncontrolled region (X blood each)".into()
                }
                "hold_card" => "the card of their ash heap to move onto the Hold".into(),
                "cost_reductions" => "the cost reductions to use".into(),
                "cost_counters" => format!("how many counters from {} to use", self.card()?),
                "discard" => format!("discard {} card(s) to use it", a.n?),
                "discard_any" => "the cards to discard, one at a time".into(),
                "put_on_source" => "the card from your hand to put on it".into(),
                "swap_with_stored" => "the card from your hand to swap with stored".into(),
                "count" => "how many cards to draw, then as many from your hand to the bottom \
                            of your library"
                    .into(),
                "blood_on_target" => format!("how much blood to put on {}", self.minion()?),
                "chosen_blood" => {
                    "how much blood to move from the vampire the card chose to the other".into()
                }
                "hand_to_bottom" => {
                    "how many cards to move from your hand to the bottom of your library".into()
                }
                "discard_at_random" => format!(
                    "how many cards to discard at random from {} hand",
                    self.whose()?
                ),
                "x_pool" => "how much pool to pay".into(),
                "steal_pool" => "how much pool to steal".into(),
                "x_counters" => "how many counters to use".into(),
                "life_from_target" => format!("how much blood to move from {}", self.minion()?),
                "ash_card" => "the card in your ash heap".into(),
                "hand_card" => "the card from the hand".into(),
                "hold_target" => match self.card() {
                    Some(c) => format!("the vampire who gets {c}"),
                    None => "the vampire who gets the card".into(),
                },
                "second_target" => "choose the second target".into(),
                "optional_second_target" => "choose an optional second target".into(),
                "own_ready_clan" => format!(
                    "choose a ready unlocked {} you control",
                    self.clan().unwrap_or_else(|| "vampire".into())
                ),
                "vampire_of_clan" => format!(
                    "choose a {}",
                    self.clan().unwrap_or_else(|| "vampire".into())
                ),
                "own_ally" => "choose an ally you control".into(),
                "black_hand_vampire" => "choose a Black Hand vampire".into(),
                "circle_picks" => "choose the Circle vampires".into(),
                "own_other_minions" => "choose your other minions".into(),
                "own_uncontrolled" => "choose one of your uncontrolled vampires".into(),
                "uncontrolled_seat" => "choose the uncontrolled region's Methuselah".into(),
                "uncontrolled_slot" | "uncontrolled_source" => {
                    "choose the uncontrolled vampire".into()
                }
                "prey_slot" => "choose an uncontrolled vampire of your prey".into(),
                "ash_heap_vampire" => "choose the ash heap to take a vampire from".into(),
                "ash_vampire" | "own_ash_vampire" => "choose the vampire in the ash heap".into(),
                "own_ash_minion" => "choose the minion card in your ash heap".into(),
                "ash_cards" | "x_own_ash_cards" => "choose cards in your ash heap".into(),
                "prey_ash_card" | "prey_ash_pair" => {
                    "choose card(s) in your prey's ash heap".into()
                }
                "remove_ash_heap" => "choose the ash heap to remove from".into(),
                "remove_from_ash" | "remove_from_prey_ash" => {
                    "choose the card to remove from the ash heap".into()
                }
                "discipline" => "choose a Discipline".into(),
                "choose_clan" => "choose a clan".into(),
                "choose_minions" => "choose the minions".into(),
                "card_destination" => "choose the minion receiving the card".into(),
                "discard_same_name" => "choose cards of the same name to discard".into(),
                "hand_cards" | "x_hand_cards" | "x_animals_in_hand" => {
                    "choose cards from your hand".into()
                }
                "name_card" => "name a card".into(),
                "name_played_combat" => "name a card played this combat".into(),
                "named_referendum" => "name a referendum".into(),
                "x_held" => "choose how many held cards to lock".into(),
                "x_points_minions" => "choose X points to allocate among minions".into(),
                "copies_controlled" => "choose the copies you control".into(),
                "actor_gain" => "choose the blood gain".into(),
                "target_capacity" => "choose the capacity".into(),
                _ => return None,
            },
            Window::ActionTerms => "choose the equipment to move".into(),
            Window::RiderTerms => match self.detail() {
                Some("pool_or_blood") => format!(
                    "{} still to pay, each 1 pool or 1 blood from a vampire you control",
                    a.n?
                ),
                Some("pool_or_hand_cards") => format!(
                    "{} to pay: how many cards to burn at random from your hand, the rest in pool",
                    a.n?
                ),
                Some("pool_or_ash_cards") => format!(
                    "{} to pay: how many cards at random from your ash heap to remove from the \
                     game, the rest in pool",
                    a.n?
                ),
                Some("pool_or_burn") => format!("burn {} pool, or burn it", a.n?),
                _ => format!("{} still to pay", a.n?),
            },
            Window::ReferendumTerms => {
                let chosen = self
                    .seat()
                    .unwrap_or_else(|| "the chosen Methuselah".into());
                match self.detail()? {
                    "gains_pool" => format!("choose the Methuselah who gains {} pool", a.n?),
                    "discards_up_to" => {
                        format!("choose the Methuselah who discards up to {} card(s)", a.n?)
                    }
                    "gives_pool" => "choose the Methuselah whose pool is given away".into(),
                    "takes_card" => "choose who takes control of the card".into(),
                    "card_changes_control" => "choose the card that changes control".into(),
                    "burn_card" => "choose the card to burn".into(),
                    "burn_cards_burn_pool" => format!(
                        "choose cards to burn (their controllers burn {} pool)",
                        a.n?
                    ),
                    "burn_chosen" => format!(
                        "choose the Methuselahs who burn {} pool ({} if they control a ready \
                         vampire of capacity {} or less)",
                        a.n?, a.m?, a.cap?
                    ),
                    "burn_chosen_big" => format!(
                        "choose the Methuselahs who burn {} pool ({} if they control a ready \
                         vampire of capacity {} or more)",
                        a.n?, a.m?, a.cap?
                    ),
                    "burn_chosen_titled" => format!(
                        "choose the Methuselahs who burn {} pool ({} if they control a ready \
                         titled vampire)",
                        a.n?, a.m?
                    ),
                    "burn_others_gain" => format!(
                        "choose half or more Methuselahs who burn {} pool (others gain)",
                        a.n?
                    ),
                    "burns_pool" => format!("choose the Methuselah who burns {} pool", a.n?),
                    "burn_extra_pool" => format!(
                        "choose the Methuselah who burns {} pool (others burn {})",
                        a.m?, a.n?
                    ),
                    "burn_pool_or_card" => format!(
                        "choose a Methuselah to burn {} pool or a card to burn",
                        a.n?
                    ),
                    "gains_edge" => "choose the Methuselah who gains the Edge".into(),
                    "lock_all_skip_unlock" => {
                        "choose the Methuselah whose minions lock and skip unlock".into()
                    }
                    "shuffle_from_ash" => format!(
                        "choose the Methuselahs who shuffle {} card(s) from their ash heap",
                        a.n?
                    ),
                    "counter_against_seat" => "choose the Methuselahs to put a counter on".into(),
                    "lasting_against_seat" => "choose the Methuselahs affected".into(),
                    "chosen_for_card" => "choose the Methuselah(s) for the card".into(),
                    "burn_allocated" => {
                        "allocate the points: each Methuselah burns 1 pool per point".into()
                    }
                    "move_allocated" => format!(
                        "allocate {chosen}'s pool: each Methuselah gains 1 pool per point, from \
                         {chosen}"
                    ),
                    "lock_burn_allocated" => "allocate the points: each Methuselah burns 1 pool \
                                              per point, each card given a point is burned"
                        .into(),
                    "banish" => "choose the vampire to banish".into(),
                    "remove_chosen" => "choose the vampire to remove from the game".into(),
                    "blood_hunt" => "choose the vampire for a blood hunt".into(),
                    "burn_minion" => "choose the minion to burn".into(),
                    "burn_edge_untitle" => format!(
                        "choose the titled vampire to untitle (or burn {} pool)",
                        a.n?
                    ),
                    "contest_title" => "choose the prince whose title you contest".into(),
                    "damage_by_votes" => {
                        "choose the vampire to take damage equal to its votes".into()
                    }
                    "gain_blood" => format!("choose the vampire(s) to gain {} blood", a.n?),
                    "burn_blood" => format!("choose the vampire(s) to burn {} blood", a.n?),
                    "lose_title" => "choose the vampire who loses its title".into(),
                    "lasting_on_chosen" => "choose the vampire affected".into(),
                    "pool_or_burn_chosen" => {
                        "choose the vampire whose controller pays pool or burns it".into()
                    }
                    "new_archbishop" => "choose the vampire to become Archbishop".into(),
                    "prince_loses_title" => "choose the prince who loses the city".into(),
                    "blood_source" => "choose the vampire whose blood is redistributed".into(),
                    "move_blood_from_first" => match self.minion() {
                        Some(m) => format!("choose the vampire receiving blood from {m}"),
                        None => "choose the vampire receiving blood".into(),
                    },
                    "unlock_chosen" => "choose the minions to unlock".into(),
                    "ash_to_hand" => format!(
                        "name {} minion cards of your ash heap to move to your hand",
                        a.n?
                    ),
                    "damage_chosen" => {
                        format!(
                            "choose the ready minion to take {} unpreventable damage",
                            a.n?
                        )
                    }
                    "expel" => format!(
                        "choose up to {} minions that cannot play reaction cards, block or cast \
                         votes this turn",
                        a.n?
                    ),
                    "put_on_chosen" => "choose the vampire who gets the card".into(),
                    "lock_chosen" => "choose the minions to lock".into(),
                    "gain_per_clan" => "choose a clan: each Methuselah gains 1 pool per vampire \
                                        of that clan they control"
                        .into(),
                    "lock_clan" => "choose a clan: all vampires of that clan lock".into(),
                    "next_oust_pool" => "choose the pool gained on the next oust".into(),
                    "yields_contest" => {
                        format!("choose the Methuselah who yields {}", self.card()?)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(match source {
            Some(s) => format!("{s}: {what}"),
            None => capitalize(&what),
        })
    }
}

/// A card a prompt names: by its id, else as the table names its copy.
fn card(c: &CardRef, n: &Names) -> String {
    match (c.id, c.copy) {
        (Some(id), _) => n.card_id(Some(id)),
        (None, Some(copy)) => n.own(copy),
        (None, None) => "a card".into(),
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use zvtes_api::ids::{DueKind, KrcgId, Phase, Purpose, Window};
    use zvtes_api::message::{About, Decision, Due};
    use zvtes_api::option::CardRef;
    use zvtes_api::view::TableView;

    use crate::{Cards, Names};

    struct Named;

    impl Cards for Named {
        fn name(&self, _: KrcgId) -> Option<&str> {
            Some("Card")
        }
    }

    /// The details a purpose's prompt reads (`About::detail`), each told.
    fn details(p: Purpose) -> &'static [Option<&'static str>] {
        match p {
            Purpose::MinionOf => &[
                Some("lock"),
                Some("blind_spot"),
                Some("lock_other_anarch"),
                Some("burn_ally_up_to"),
                Some("heal_host"),
                Some("move_onto_any"),
                Some("move_to_younger_locked"),
                Some("corrupt"),
                Some("lock_vampires"),
                Some("lock_younger"),
                Some("siphon"),
                Some("equip_found_on"),
                Some("rearrange"),
                Some("blood_to_acting"),
                Some("unlock_anarch"),
                Some("burn_blood"),
                Some("host_card"),
                Some("lock_oldest"),
                Some("oldest_gain_blood"),
                Some("gain_blood"),
                Some("hunt_blood_to"),
                Some("burn_crowded_clan"),
                Some("burn_self_contested"),
                Some("damage"),
                Some("damage_imbued"),
                Some("block_mark"),
                Some("joint_blocker"),
                Some("baron_city"),
                Some("become_combatant"),
                Some("cancel_maneuver"),
                Some("blood_from_to"),
                Some("blood_to_bishop"),
                Some("guess_chosen"),
            ],
            Purpose::ChooseForCard => &[
                Some("unblockable_non_bleed"),
                Some("does_not_unlock"),
                Some("chosen"),
            ],
            Purpose::Bottom => &[None, Some("top")],
            Purpose::StealFromSlot => &[None, Some("named"), Some("burn")],
            Purpose::MayJoinSect => &[Some("camarilla")],
            _ => &[None],
        }
    }

    fn decision(window: Window, purpose: Option<Purpose>, due: Vec<Due>) -> Decision {
        Decision {
            decision: 1,
            seat: 0,
            window,
            source: None,
            purpose,
            about: Some(About {
                n: Some(2),
                m: Some(1),
                cap: Some(3),
                seat: Some(1),
                minion: Some(7),
                to: Some(8),
                card: Some(CardRef {
                    id: Some(100001),
                    copy: Some(9),
                    from: None,
                }),
                clan: Some("brujah".into()),
                detail: None,
            }),
            play: None,
            due,
            options: Vec::new(),
            undo: false,
            allocation: None,
            votes: None,
            prompt: None,
            unplayable: Vec::new(),
            unplayable_by_actor: Vec::new(),
            unplayable_in_play: Vec::new(),
            view: TableView {
                viewer: Some(0),
                decision: 1,
                turn: 1,
                active: 0,
                phase: Phase::Minion,
                seats: Vec::new(),
                action: None,
                combat: None,
                referendum: None,
                transfers: None,
                turns_reversed: false,
                active_effects: Vec::new(),
            },
        }
    }

    /// Every purpose, listed once: a new one fails to compile here until
    /// it is (`listed`'s match).
    macro_rules! purposes {
        ($($p:ident),* $(,)?) => {
            const ALL: &[Purpose] = &[$(Purpose::$p),*];
            fn listed(p: Purpose) -> bool {
                match p {
                    $(Purpose::$p)|* => true,
                    Purpose::Unknown => false,
                }
            }
        };
    }

    purposes!(
        MoveCardToTitled,
        MoveOffBurnedBearer,
        SecretNumber,
        SearchEquipFor,
        PutInPlaySearch,
        MoveCardToOldest,
        MayPreventForBlood,
        MayTakeAggravatedAsNormal,
        MayPreventOutOfCombat,
        RetainerBurnsWeaponOrDamage,
        MasterFromHandOrBurn,
        MayBurnBloodToPeek,
        CombatStandIn,
        RetainerSearch,
        BurnBloodUpTo,
        ExtraHires,
        ShortfallPicks,
        MayUnlock,
        GiveCardTo,
        BurnOrder,
        GiveBlood,
        MoveBetween,
        DiablerieEquipment,
        PayOrBurn,
        LockOrDiscard,
        MayDiscardForBlock,
        BloodOrBurned,
        Replacement,
        DrawUp,
        Draws,
        Bottom,
        StoreSearch,
        EntryBurn,
        EntryRemoveOrBurn,
        BlockToll,
        CancelAttempt,
        MarginPool,
        MarginBlood,
        MinionOf,
        CorruptionOwner,
        AvoidDamage,
        DiscardFromHandOf,
        Reorder,
        DiscardChosen,
        RemoveFromAsh,
        DisciplineSearch,
        MayDrawExtra,
        PursuitDraw,
        PursuitDiscard,
        PurgePick,
        StealUpTo,
        MoveBloodUpTo,
        AllySearch,
        GainConviction,
        BurnConvictions,
        AvengeImbued,
        NameConviction,
        PowerSearch,
        MayCancelCombat,
        PutFoundOn,
        RemoveUncontrolled,
        ChooseForCard,
        ExchangeAnarch,
        PoolForCard,
        LockForPool,
        StealForCorruption,
        MakeAnarch,
        BurnBloodToAnarch,
        MayJoinSect,
        BurnLocationsForPool,
        PlacedClan,
        RetainerDamageOrder,
        SwapEquipFromPrey,
        GainVictimDiscipline,
        MayJoinCombat,
        ChooseCardCircle,
        MoveClot,
        ClotFate,
        AwardTrophy,
        TakeChosen,
        BurnOrFail,
        PreySlotHalf,
        MayNewCombat,
        AshurPicks,
        BecomesAnarch,
        AnarchConvert,
        UncontrolledBlood,
        LockOrPay,
        PoolOrVampire,
        PoolOrNoTransfers,
        BloodOrCamarilla,
        StoreOwnAsh,
        StoredToLibraryTop,
        LibraryToHand,
        LibraryToTop,
        CryptSearch,
        CryptTopPick,
        PreySlotToPool,
        DistributeFrom,
        CircleBlood,
        PoolToVampires,
        BaseSearch,
        ChooseCircle,
        AllyFromAsh,
        MayRecycleCanceled,
        MayMillCopy,
        MaySkipTurn,
        LookedToHand,
        MastersFromHand,
        MayTakeTitle,
        MayTakeEdge,
        TorporMassacre,
        TakeCountersUpTo,
        GuessNumber,
        Bid,
        NamedX,
        MayBurnInsteadOfUnlock,
        MayBurnAllyForLocation,
        MaySaveEmptyLocation,
        CounterDestination,
        MayBurnWeapon,
        MaySetNextRange,
        BlockWouldSucceed,
        MayGainBlood,
        MayMoveEdgePool,
        NameAshRetainer,
        FoundVersion,
        MayHuntBloodToPool,
        MayDiscardToKeep,
        BoonAuction,
        HideOneCard,
        LookPreySlot,
        MayLockForDisciplineSearch,
        CoercedSide,
        PlayedCardToHand,
        NameTargetAshCard,
        MayCancelHuntingGround,
        MayGainPoolForCard,
        MayReadyChosen,
        ChooseUncontrolledForCard,
        ActionX,
        MayPutDiscardedOnActor,
        PreyReplacement,
        EquipFromHandOnEntry,
        NameClan,
        TimeAuction,
        RemoveClanVampireOrBurn,
        KeepSpentBlood,
        BurnReplacement,
        PoolOrMinionBurned,
        BloodOrNoStrike,
        NameActionDiscipline,
        NamedOntoOrDamage,
        DamageVoterForBlood,
        NameUncontrolled,
        NameSlotPair,
        BeastDisciplines,
        StorePreyAsh,
        NameOwnAshCard,
        NameAshVampire,
        NameAshPair,
        MayPutOn,
        MayAddCounter,
        MayStoreAim,
        MayBottomTop,
        MayTorture,
        MayGainPool,
        MayBurnEdgeForPool,
        MayBurnBloodToBurnPool,
        NameAnyAshMinion,
        RepresentPicks,
        BurnCopiesPick,
        ReplaceFromAsh,
        MayGainHandSize,
        ReadyTitledLeft,
        NameMasterDiscipline,
        NameAshEquipment,
        StoreOwnHand,
        StoreUpTo,
        BuyTitle,
        MoveForBlood,
        Redraw,
        ReductionAtResolution,
        DualFormKept,
        AshToLibraryTop,
        AshToLibraryBottom,
        CutLibrary,
        RetakeFromAsh,
        ReplaceFromResearch,
        PlacedDiscipline,
        ResearchSearch,
        MayLockForBlood,
        MayBurnLookedMaster,
        BurnFromLibraryTop,
        CryptToReady,
        StealFromSlot,
        BloodForVotes,
        FavorAuction,
        StoreFromAshOf,
        BloodToCardUpTo,
        MayLockCardForBlock,
        BloodOrPool,
        ContestPayment,
        MayMoveBlood,
        MayFailAction,
        MayLockToFight,
        SearchOnto,
        SecondCopyOnto,
        ReturnBeforeBurn,
        RedirectFirst,
        DrainBeforeSteals,
        DrawUpTo,
        BindLocation,
        HandCardAway,
        ExchangeLooked,
        XConvictions,
        MayBurnForBlock,
        MayBottomLooked,
        MayReturnDiscards,
        BurnOverCapacity,
        RockPaperScissors,
        MayLockToDiscardLooked,
        EntryRemoveForLife,
    );

    /// Every purpose prompted, the sweeps' games reaching it or not.
    #[test]
    fn every_purpose_is_prompted() {
        let cards = Named;
        let n = Names::new(&cards);
        let mut untold = Vec::new();
        for &p in ALL {
            assert!(listed(p));
            for &detail in details(p) {
                let mut d = decision(Window::ResolutionChoice, Some(p), Vec::new());
                if let Some(a) = d.about.as_mut() {
                    a.detail = detail.map(str::to_string);
                }
                if !super::prompt(&d, &n).is_some_and(|t| !t.is_empty()) {
                    untold.push((p, detail));
                }
            }
        }
        assert!(untold.is_empty(), "untold: {untold:?}");
    }

    /// A minion phase with a minion owing its action first tells it, for
    /// every kind of due.
    #[test]
    fn every_due_is_told_in_the_minion_phase_prompt() {
        let cards = Named;
        let mut n = Names::new(&cards);
        n.minions.insert(7, "Lucian".into());
        n.own.insert(9, "Puppet Master".into());
        for (kind, copy, want) in [
            (DueKind::Hunt, 7, "Lucian must hunt first"),
            (DueKind::Action, 7, "Lucian must take its action first"),
            // The card in play taking control of its host.
            (
                DueKind::TakeControl,
                9,
                "Puppet Master must take control of its host first",
            ),
        ] {
            let d = decision(Window::MinionPhase, None, vec![Due { kind, copy }]);
            let t = super::prompt(&d, &n).unwrap_or_default();
            assert_eq!(t, format!("Before this phase ends: {want}"), "{kind:?}");
        }
    }

    #[test]
    fn unlock_anarch_prompt_is_table_wide() {
        let cards = Named;
        let n = Names::new(&cards);
        let mut d = decision(
            Window::ResolutionChoice,
            Some(Purpose::MinionOf),
            Vec::new(),
        );
        d.about.as_mut().unwrap().detail = Some("unlock_anarch".into());
        assert_eq!(
            super::prompt(&d, &n).as_deref(),
            Some("You can unlock a ready Anarch")
        );
    }

    #[test]
    fn card_as_played_prompts_cover_targets_modes_and_terms() {
        use zvtes_api::message::PlayView;
        use zvtes_api::option::{DisciplineLevel, Mode, SlotRef};
        use zvtes_api::view::Target;

        struct Pool;
        impl Cards for Pool {
            fn name(&self, id: u32) -> Option<&str> {
                match id {
                    100880 => Some("Hand Contract"),
                    102121 => Some("Villein"),
                    100845 => Some("Govern the Unaligned"),
                    101103 => Some("Life Boon"),
                    102151 => Some("Wash"),
                    _ => None,
                }
            }
        }

        let cards = Pool;
        let mut n = Names::new(&cards);
        n.seats = vec!["Ann".into(), "Bob".into(), "Cid".into()];
        n.minions.insert(5, "Arika".into());
        n.minions.insert(12, "Theo Bell".into());
        n.minions.insert(34, "Tariq, The Silent".into());
        n.table.insert(40, "Elysium: The Arboretum".into());

        // Hand Contract: target minion + chosen Black Hand vampire.
        let mut d = decision(Window::CardAsPlayed, None, Vec::new());
        d.seat = 1;
        d.about = None;
        d.source = Some(CardRef {
            id: Some(100880),
            copy: Some(90),
            from: None,
        });
        d.play = Some(Box::new(PlayView {
            seat: 0,
            target: Some(Target::Card { copy: 12 }),
            detail: Some("black_hand_vampire".into()),
            minions: vec![34],
            ..Default::default()
        }));
        assert_eq!(
            super::prompt(&d, &n).as_deref(),
            Some("Ann plays Hand Contract on Theo Bell (Black Hand vampire: Tariq, The Silent)")
        );

        // Villein: target minion + announced X blood.
        d.source = Some(CardRef {
            id: Some(102121),
            copy: Some(91),
            from: None,
        });
        d.play = Some(Box::new(PlayView {
            seat: 0,
            target: Some(Target::Card { copy: 5 }),
            x: Some(5),
            detail: Some("blood_range".into()),
            ..Default::default()
        }));
        assert_eq!(
            super::prompt(&d, &n).as_deref(),
            Some("Ann plays Villein on Arika (5 blood)")
        );

        // Govern [DOM] with actor targeting face-down uncontrolled slot.
        d.source = Some(CardRef {
            id: Some(100845),
            copy: Some(92),
            from: None,
        });
        d.play = Some(Box::new(PlayView {
            seat: 0,
            actor: Some(5),
            mode: Some(Mode {
                index: 1,
                line: 1,
                disciplines: vec![DisciplineLevel {
                    discipline: "dom".into(),
                    superior: true,
                }],
                card_type: None,
                apart: vec![],
            }),
            slot: Some(SlotRef { seat: 0, slot: 0 }),
            ..Default::default()
        }));
        assert_eq!(
            super::prompt(&d, &n).as_deref(),
            Some(
                "Ann plays Govern the Unaligned at superior [DOM] with Arika on Ann's \
                 uncontrolled vampire #1"
            )
        );

        // Seat target + pool term.
        d.source = Some(CardRef {
            id: Some(101103),
            copy: Some(93),
            from: None,
        });
        d.play = Some(Box::new(PlayView {
            seat: 0,
            target: Some(Target::Seat { seat: 2 }),
            x: Some(3),
            detail: Some("boon_pool".into()),
            ..Default::default()
        }));
        assert_eq!(
            super::prompt(&d, &n).as_deref(),
            Some("Ann plays Life Boon on Cid (3 pool)")
        );

        // Card-in-play target and untargeted play.
        d.source = Some(CardRef {
            id: Some(102151),
            copy: Some(94),
            from: None,
        });
        d.play = Some(Box::new(PlayView {
            seat: 1,
            target: Some(Target::Card { copy: 40 }),
            ..Default::default()
        }));
        assert_eq!(
            super::prompt(&d, &n).as_deref(),
            Some("Bob plays Wash on Elysium: The Arboretum")
        );

        d.play = Some(Box::new(PlayView {
            seat: 1,
            ..Default::default()
        }));
        assert_eq!(super::prompt(&d, &n).as_deref(), Some("Bob plays Wash"));
    }
}
