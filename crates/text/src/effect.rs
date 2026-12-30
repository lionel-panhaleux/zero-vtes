//! Effects in English (docs/protocol.md §7): short parts joined ("1
//! transfer, burn it, gain 2 pool"), as option buttons read.

use zvtes_api::ids::{ActionKind, Range, Role, Zone};
use zvtes_api::option::{Effect, EffectKind as K, On, When};

use crate::event::{action_kind, strike};
use crate::Names;

fn plural(n: i32, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// What effects do, joined; empty when none says.
pub fn label(effects: &[Effect], n: &Names) -> String {
    parts(effects, n).join(", ")
}

/// Each effect told, the ones a successful bleed brings as one part.
pub fn parts(effects: &[Effect], n: &Names) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < effects.len() {
        if effects[i].when == Some(When::BleedSuccessful) {
            let j = (i..effects.len())
                .find(|&j| effects[j].when != Some(When::BleedSuccessful))
                .unwrap_or(effects.len());
            let then: Vec<String> = effects[i..j].iter().filter_map(|e| part(e, n)).collect();
            out.push(format!("if the bleed is successful, {}", then.join(", ")));
            i = j;
            continue;
        }
        out.extend(part(&effects[i], n));
        i += 1;
    }
    // The card targeted and the card itself (War Ghoul's location burn).
    if let Some(j) = out.iter().position(|p| p == "burn the card") {
        if let Some(k) = out.iter().position(|p| p == "burn it") {
            out[j] = "burn it and itself".into();
            out.remove(k);
        }
    }
    out
}

/// One effect told; `None` for one an option does not tell.
pub fn part(e: &Effect, names: &Names) -> Option<String> {
    let n = e.n.unwrap_or(0);
    let a = n.abs();
    let d = e.detail.as_deref();
    let on = e.on;
    Some(match e.kind {
        K::Action => match d {
            Some("discard_phase") if n < 0 => "discard phase action".into(),
            Some("discard_phase") => "+1 discard phase action".into(),
            Some("master_phase") if n > 0 => "+1 master phase action".into(),
            Some("master_phase") => "master phase action".into(),
            Some("out_of_turn_master") => "out-of-turn master action".into(),
            Some("continue_after_resolution") => "continue the action".into(),
            Some("any_action") => "take an action".into(),
            Some("play_library_aim") => "play aim from library".into(),
            _ => match e.action {
                None | Some(ActionKind::Card | ActionKind::Ability | ActionKind::Unknown) => {
                    "action".into()
                }
                Some(k) => match action_kind(k) {
                    t if t.ends_with("action") => t.into(),
                    t => format!("{t} action"),
                },
            },
        },
        K::Transfers if n < 0 => plural(a, "transfer", "transfers"),
        K::Transfers => format!("+{}", plural(n, "transfer", "transfers")),
        K::Pool => match d {
            Some("from_counter") => "1 blood to pool".into(),
            Some("all_counters") => "all its blood to pool".into(),
            _ if e.cost && e.x => "pay X pool".into(),
            _ if e.cost => format!("pay {a} pool"),
            _ if e.when == Some(When::Successful) => format!("gain {n} pool if successful"),
            _ if on == Some(On::Prey) && n < 0 => format!("prey burns {a} pool"),
            _ if n < 0 => format!("burn {a} pool"),
            _ => format!("gain {n} pool"),
        },
        K::Blood => match d {
            Some("to_pool") => format!("{a} blood to pool"),
            Some("from_pool") => format!("{n} pool to blood"),
            Some("from_host") => format!("give {n} blood"),
            Some("from_target") if e.x => "take X blood".into(),
            Some("from_target") => format!("take {n} blood"),
            Some("to_start") => "+blood".into(),
            Some("per_hostage") => "+1 blood per hostage".into(),
            Some("two_oldest") => "+1 blood to the two oldest".into(),
            Some("from_counter") => "1 blood to the vampire".into(),
            Some("all_counters") => "move all counters as blood".into(),
            Some("ash_ally") => format!("gain {n} blood"),
            Some("ash_ally_unlock") => format!("gain {n} blood and unlock"),
            Some("target_host") => format!("its vampire burns {a} blood"),
            Some("each_ready_vampire") => format!("each ready vampire burns {a} blood"),
            Some("own_clan") => "burn 1 blood from clan".into(),
            Some("own_anarch") => "1 blood to own Anarch".into(),
            Some("others") => "give blood to others".into(),
            Some("circle_move") => "move blood in circle".into(),
            Some("to_clan") => format!("move {a} blood to clan"),
            Some("uncontrolled_to_pool") => format!("{a} uncontrolled blood to pool"),
            Some("hunt_bonus") => format!("+{n} hunt blood"),
            Some("host_burns") => format!("host burns {a} blood"),
            Some("host") if on == Some(On::Target) && n < 0 => format!("host burns {a} blood"),
            Some("host") if on == Some(On::Target) => format!("{n} blood to host"),
            _ if e.cost && e.x => "burn X blood".into(),
            _ if e.cost => format!("pay {a} blood"),
            _ => match on {
                Some(On::Host) if n < 0 => format!("burn {a} blood"),
                Some(On::Host) => format!("add {n} blood"),
                Some(On::Target) if n < 0 => format!("the target burns {a} blood"),
                Some(On::Target) => format!("{n} blood to the target"),
                Some(On::Uncontrolled) => format!("{n} blood to uncontrolled"),
                Some(On::Card) => format!("{n} blood to the card"),
                _ => format!("+{n} blood"),
            },
        },
        K::Life => match (d, on) {
            (Some("ash_ally"), _) => format!("{n} life to the target"),
            (_, Some(On::Host)) if n < 0 => format!("burn {a} life"),
            (_, Some(On::Target)) if n < 0 => format!("target burns {a}"),
            _ => format!("+{n} life"),
        },
        K::Steal => match d {
            Some("pool") if n > 0 => format!("take {n} pool"),
            Some("pool") => "take pool".into(),
            Some("ally") => "steal the ally".into(),
            Some("card") => "steal the card".into(),
            Some("location") => "steal the location".into(),
            Some("control") => "take control".into(),
            Some("take_control") => "take control of it".into(),
            Some("vampire") => "steal the vampire".into(),
            _ => format!("steal {n} blood"),
        },
        K::Burn => match (on, d) {
            (_, Some("conviction")) => format!("burn {n} conviction"),
            (_, Some("edge")) => "burn the Edge".into(),
            (_, Some("library_top")) => format!("burn {n} from library"),
            (_, Some("own_locations_for_pool")) => "burn locations for pool".into(),
            (_, Some("copies")) => "burn copies".into(),
            (_, Some("unless_pool")) => format!("burn unless {n} pool"),
            (_, Some("ally")) => "burn the ally".into(),
            (_, Some("retainer")) => "burn the retainer".into(),
            (Some(On::Card), _) => "burn it".into(),
            (_, Some("card")) => "burn the card".into(),
            (_, Some("all_boons")) => "burn every boon in play".into(),
            _ => "burn the target".into(),
        },
        K::Stealth => match d {
            Some("on_hunts") => format!("+{n} stealth on hunts"),
            Some("next_action") => format!("+{n} stealth on its next action"),
            Some("burn_blood") => "burn X blood for stealth".into(),
            Some("named_pays") => "pay for stealth".into(),
            _ if n < 0 => format!("-{a} stealth"),
            _ => format!("+{n} stealth"),
        },
        K::Intercept => match d {
            Some("burn_blood") => "burn blood for intercept".into(),
            _ if e.x => "+X intercept".into(),
            _ => format!("+{n} intercept"),
        },
        K::Strike => match d {
            Some("commit") => "commit its strike".into(),
            Some("additional") => format!("+{n} additional strike"),
            Some("aggravated_hands") => "aggravated hand strikes".into(),
            Some("retainer_weapon") => "retainer uses weapon".into(),
            _ => format!("strike: {}", strike(e.strike.as_ref())),
        },
        K::Damage => match d {
            Some("weapon_strike") => format!("a weapon's strike at +{n} damage"),
            Some("opponent_strength") => "damage as the opponent's strength".into(),
            Some("environmental") => format!("{n} environmental damage"),
            Some("after_prevention") => format!("{n} more damage"),
            Some("per_counter") => "1 damage per counter".into(),
            _ => format!("{n} damage"),
        },
        K::Strength => match d {
            Some("this_round") => format!("+{n} strength this round"),
            Some("by_votes") => "strength by votes".into(),
            _ => format!("+{n} strength"),
        },
        K::Prevent => {
            let what = match d {
                Some("guns") => format!("prevent {n} (guns)"),
                Some("not_guns") => format!("prevent {n} (not guns)"),
                Some("non_aggravated") => format!("prevent {n} non-agg."),
                Some("aggravated_to_normal") => format!("treat {n} agg. as normal"),
                Some("heal_aggravated") => format!("heal agg. ({n} blood)"),
                Some("mend_aggravated") => "mend aggravated damage".into(),
                Some("mend_damage") => "mend damage".into(),
                Some("strike") => format!("prevent {n} (strike)"),
                Some("strike_all") => "prevent all (strike)".into(),
                Some("strike_non_aggravated") => format!("prevent {n} non-agg. (strike)"),
                Some("x_plus") => format!("prevent X+{n}"),
                Some("this_round") => format!("prevent {n} this round"),
                Some("each_round") => format!("prevent {n} each round"),
                Some("beyond_first") => "prevent all but the first each round".into(),
                Some("beyond_first_non_aggravated") => {
                    "prevent all but the first non-agg. each round".into()
                }
                _ if e.x => "prevent X damage".into(),
                _ => format!("prevent {n} damage"),
            };
            match on {
                Some(On::Target) => format!("{what} to the target"),
                _ => what,
            }
        }
        K::Immune if d == Some("strike") => "immune: strike".into(),
        K::Immune => "immune: effects".into(),
        K::Press => match d {
            Some("continue") => "press to continue".into(),
            Some("end") => "press to end".into(),
            _ => "a press".into(),
        },
        K::Maneuver if d == Some("optional") => "an optional maneuver".into(),
        K::Maneuver => match e.range {
            Some(Range::Long) => "a maneuver to long range".into(),
            Some(Range::Close) => "a maneuver to close range".into(),
            _ => "a maneuver".into(),
        },
        K::Range => match e.range {
            Some(Range::Long) => "long range".into(),
            _ => "close range".into(),
        },
        K::EndCombat => "end combat".into(),
        K::EnterCombat => "enter combat".into(),
        K::Unlock => match (d, on) {
            (Some("burn_blood"), _) => "burn 1 blood: unlock".into(),
            (Some("wake"), _) => "wake".into(),
            (_, Some(On::Target)) => "unlock the target".into(),
            (_, Some(On::Acting)) if e.when == Some(When::Successful) => {
                "unlock if successful".into()
            }
            (_, Some(On::Acting)) => "unlock the actor".into(),
            _ => "unlock".into(),
        },
        K::Lock => match (d, on) {
            (Some("held"), _) if e.x => "lock X held".into(),
            (Some("held"), _) => format!("lock {n} held"),
            (Some("toggle"), _) => "lock or unlock the target".into(),
            (_, Some(On::Card)) => "lock it".into(),
            (_, Some(On::Actor)) => "lock the minion".into(),
            (_, Some(On::Prey)) => format!("lock {n} prey vampires"),
            (_, Some(On::Host)) => "lock the vampire".into(),
            _ => match e.clan.as_deref() {
                Some(c) => format!("lock a {}", names.value(c)),
                None => "lock the target".into(),
            },
        },
        K::Fails => match d {
            Some("referendum") => "referendum fails".into(),
            Some("end_blocked_action") => "end blocked action".into(),
            _ => "the action fails".into(),
        },
        K::Cancel if d == Some("votes") => "cancel votes".into(),
        K::Cancel => "cancel the card".into(),
        K::Move => match d {
            Some("leaves_torpor") => "the target leaves torpor".into(),
            Some("leaves_incapacitated") => "the target leaves the incapacitated region".into(),
            Some("give") => "give to prey".into(),
            Some("from_ash_heap") => "from ash heap".into(),
            Some("political_from_ash_heap") => "a political action card to hand".into(),
            Some("action_card") => "the action card to hand".into(),
            Some("hand_to_bottom") => "cards from hand to the library's bottom".into(),
            Some("crypt_top") => "remove the crypt's top card".into(),
            Some("equip_from_hand") => "equip from hand".into(),
            Some("employ_from_hand") => "employ from hand".into(),
            Some("equip_stored") => format!("equip stored #{}", n + 1),
            Some("reorder_library_top") => format!("reorder top {n}"),
            Some("store_from_hand") => "store from hand".into(),
            Some("store_top") => format!("store top {n}"),
            Some("swap_stored") => "swap with stored".into(),
            Some("between_vampires") => "move between vampires".into(),
            Some("return_unlocked") => "return unlocked".into(),
            Some("return_to_play") => "return to play".into(),
            Some("remove_for_pool") => "remove for pool".into(),
            Some("ash_to_bottom") => "ash card to library bottom".into(),
            Some("ash_to_top") => format!("{n} from ash to library top"),
            Some("load_gun") => "load gun".into(),
            Some("uncontrolled_to_ready") => "move uncontrolled to ready".into(),
            Some("ally_from_ash") => "raise ally from ash".into(),
            Some("ghoul_from_library") => "ghoul from library".into(),
            Some("represent_uncontrolled") => "put uncontrolled in play".into(),
            Some("card_to_vampire") => "move card to vampire".into(),
            Some("equipment") => "move equipment".into(),
            Some("hire") => "hire X minions".into(),
            _ if e.to == Some(Zone::Library) && on == Some(On::Host) => {
                "shuffle host into library".into()
            }
            _ if e.to == Some(Zone::InPlay) && e.on == Some(On::Target) => {
                "put on the target".into()
            }
            _ => format!("fetch {}", names.card_id(e.card)),
        },
        K::Votes => match d {
            Some("cast") => {
                let side = if e.favor == Some(true) {
                    "for"
                } else {
                    "against"
                };
                format!("cast chosen votes {side}")
            }
            Some("change") => {
                let side = if e.favor == Some(true) {
                    "for"
                } else {
                    "against"
                };
                format!("change chosen votes {side}")
            }
            Some("non_camarilla") => format!("non-Camarilla -{a} vote"),
            Some("per_counter") => "+1 vote per counter".into(),
            Some("abstain") => "abstain".into(),
            Some("grant") => "grant votes".into(),
            Some("per_ready_clan") => {
                let side = if e.favor == Some(true) {
                    "for"
                } else {
                    "against"
                };
                format!("votes per ready clan {side}")
            }
            _ => {
                let side = |f: bool| if f { "for" } else { "against" };
                match (e.x, e.favor) {
                    (true, Some(f)) => format!("+{n}X votes {}", side(f)),
                    (true, None) => "+X votes".into(),
                    (_, Some(f)) => format!("+{} {}", plural(n, "vote", "votes"), side(f)),
                    _ => format!("+{}", plural(n, "vote", "votes")),
                }
            }
        },
        K::Referendum => "call a referendum".into(),
        K::Hunt => "hunt".into(),
        K::HandSize if d == Some("others_smaller") => format!("others -{a} hand size"),
        K::HandSize => format!("+{n} hand size this turn"),
        K::Search => match d {
            Some("library_top") => format!("look at top {n}"),
            Some("library_top_per_gehenna") => "look at library top (per Gehenna)".into(),
            Some("peek_hand") => "look at hand".into(),
            Some("peek_uncontrolled") => "look at uncontrolled".into(),
            Some("library") => "search library".into(),
            Some("discipline_master") => "search for Discipline master".into(),
            Some("employ") => "search to employ".into(),
            Some("reveal_top") => "reveal top card".into(),
            _ => "search for equipment".into(),
        },
        K::Discard => match d {
            Some("at_random") => "discard at random".into(),
            Some("replace_from_ash") => "discard and replace from ash".into(),
            _ if e.x => "discard X cards".into(),
            _ => format!("discard {}", plural(a.max(1), "card", "cards")),
        },
        K::Draw => match d {
            Some("then_bottom") => "draw, then bottom a card".into(),
            Some("then_away") => "draw, then put a card away".into(),
            Some("crypt_then_remove") => "crypt draw, then remove one".into(),
            Some("crypt_black_hand") => format!("crypt draw, +{n} blood if Black Hand"),
            _ => format!("draw {n}, discard down"),
        },
        K::Bleed => match d {
            Some("redirect") => "redirect bleed".into(),
            Some("toll") => "mark bleed toll".into(),
            _ if e.x && n < 0 => "-X bleed".into(),
            _ if e.x => "+X bleed".into(),
            _ if n < 0 => format!("-{a} bleed"),
            _ => format!("+{n} bleed"),
        },
        K::Counters => match (d, on) {
            (Some("bank"), _) => format!("bank {n} pool"),
            (Some("from_pool"), Some(On::Uncontrolled)) => format!("{n} pool to uncontrolled"),
            (Some("from_pool"), _) => format!("{n} pool to the card"),
            (Some("from_prey_pool"), _) => format!("{n} of prey's pool to the card"),
            (Some("remove_all"), _) => "remove all counters".into(),
            (Some("conviction"), _) => "+1 conviction".into(),
            (Some("taint"), _) => "taint the target".into(),
            (Some("seduction"), _) if n < 0 => "burn seduction counter".into(),
            (Some("counter"), Some(On::Target)) => "put counter on target".into(),
            _ if e.cost && e.x => "pay with X counters".into(),
            _ if e.x => "burn X counters".into(),
            (_, Some(On::Target)) => "counter on target".into(),
            (_, Some(On::Uncontrolled)) => "counters to uncontrolled".into(),
            _ if n < 0 => format!("burn {}", plural(a, "counter", "counters")),
            _ => format!("add {}", plural(n, "counter", "counters")),
        },
        K::Corruption => format!("+{n} corruption"),
        K::Role => match (e.role, d) {
            (Some(Role::DoesNotUnlock), _) => "does not unlock".into(),
            (Some(Role::UnblockableNonBleed), _) => "unblockable on non-bleed".into(),
            (_, Some("title")) => "gain a title".into(),
            (_, Some(t)) if t.starts_with("title_") => {
                format!("gain {}", t.trim_start_matches("title_").replace('_', " "))
            }
            (_, Some("clan")) => match e.clan.as_deref() {
                Some(c) => format!("become {}", names.value(c)),
                None => "change clan".into(),
            },
            (_, Some("sect")) => "change sect".into(),
            (_, Some("gain_edge")) => "gain the Edge".into(),
            (_, Some("marked")) => "mark target".into(),
            (_, Some("chosen_for_card")) => "choose target".into(),
            (_, Some("action_target")) => "choose action target".into(),
            (_, Some("superior_discipline")) => "gain superior Discipline".into(),
            (_, Some("represents")) => "retainer represents".into(),
            _ => return None,
        },
        K::Block if d == Some("rider") => "block rider".into(),
        K::Cost if a == 0 && d == Some("blood") => "reduce blood cost".into(),
        K::Cost if a == 0 => "reduce cost".into(),
        K::Cost if d == Some("blood") => format!("-{a} blood cost"),
        K::Cost => format!("-{a} cost"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cards;
    use zvtes_api::ids::KrcgId;

    struct NoCards;

    impl Cards for NoCards {
        fn name(&self, _: KrcgId) -> Option<&str> {
            None
        }
    }

    fn told(n: Option<i32>, detail: Option<&str>, on: Option<On>) -> String {
        let e = Effect {
            n,
            detail: detail.map(Into::into),
            on,
            x: n.is_none() && detail.is_none(),
            ..Effect::new(K::Prevent)
        };
        part(&e, &Names::new(&NoCards)).unwrap()
    }

    // The preventions the host tells (protocol.md, `detail`).
    #[test]
    fn preventions_are_told() {
        assert_eq!(told(Some(1), Some("x_plus"), None), "prevent X+1");
        assert_eq!(
            told(Some(1), Some("each_round"), None),
            "prevent 1 each round"
        );
        assert_eq!(
            told(Some(1), Some("non_aggravated"), Some(On::Target)),
            "prevent 1 non-agg. to the target"
        );
        assert_eq!(told(Some(2), Some("strike"), None), "prevent 2 (strike)");
        assert_eq!(
            told(Some(1), Some("this_round"), None),
            "prevent 1 this round"
        );
        assert_eq!(
            told(None, Some("beyond_first"), None),
            "prevent all but the first each round"
        );
        assert_eq!(told(None, None, None), "prevent X damage");
    }

    // A card put on its target (Priority Contract), not fetched.
    #[test]
    fn a_card_put_on_its_target_is_told() {
        let e = Effect {
            on: Some(On::Target),
            to: Some(Zone::InPlay),
            card: Some(100001),
            copy: Some(7),
            ..Effect::new(K::Move)
        };
        assert_eq!(
            part(&e, &Names::new(&NoCards)).as_deref(),
            Some("put on the target")
        );
    }

    #[test]
    fn cost_reduction_never_renders_minus_zero() {
        let names = Names::new(&NoCards);
        let bare = Effect::new(K::Cost);
        assert_eq!(part(&bare, &names).as_deref(), Some("reduce cost"));
        let bare_blood = Effect {
            detail: Some("blood".into()),
            ..Effect::new(K::Cost)
        };
        assert_eq!(
            part(&bare_blood, &names).as_deref(),
            Some("reduce blood cost")
        );
        let one_blood = Effect {
            n: Some(-1),
            detail: Some("blood".into()),
            ..Effect::new(K::Cost)
        };
        assert_eq!(part(&one_blood, &names).as_deref(), Some("-1 blood cost"));
        let two_any = Effect {
            n: Some(-2),
            ..Effect::new(K::Cost)
        };
        assert_eq!(part(&two_any, &names).as_deref(), Some("-2 cost"));
    }
}
