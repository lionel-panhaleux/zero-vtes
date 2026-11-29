//! Card definitions: `conviction` shard.

use super::*;

/// A conviction's play: on an imbued of its player's in their unlock phase,
/// one each imbued, from hand or ash heap (rulebook "Appendix: Imbued
/// Rules" 2).
const CONVICTION: ModeDef = ModeDef {
    target: target(
        TargetKind::Minion,
        &[
            Requirement::Controlled,
            Requirement::TargetImbued,
            Requirement::TargetConvictionUnplayed,
        ],
    ),
    ..mode_of(
        &[Window::UnlockConviction],
        Actor::Methuselah,
        &[],
        &[Effect::ConvictionOnTarget],
    )
};

/// The Disciplines React with Conviction answers.
const REACT_DISCIPLINES: Requirement = Requirement::AnyOf(&[
    &[Requirement::PlayedRequiresDiscipline("chi")],
    &[Requirement::PlayedRequiresDiscipline("dem")],
    &[Requirement::PlayedRequiresDiscipline("dom")],
    &[Requirement::PlayedRequiresDiscipline("pre")],
    &[Requirement::PlayedRequiresDiscipline("ser")],
]);

/// "When an effect that would change control of this imbued is played or
/// announced, you may burn this card to cancel that effect. Burn this card
/// to cancel either an action directed at this imbued that requires
/// Chimerstry [chi], Dementation [dem], Dominate [dom], Presence [pre], or
/// Serpentis [ser] or a strike card that requires any of those Disciplines
/// played by a minion opposing this imbued as it is announced. No cost is
/// paid." The canceled action's minion stays unlocked (LSJ 20060425); its
/// "do not replace" canceled too (LSJ 20011023).
pub static REACT_WITH_CONVICTION: CardDef = CardDef {
    name: "React with Conviction",
    modes: &[CONVICTION],
    abilities: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[Requirement::PlayedTakesControlOfActor],
            &[Effect::BurnSelf, Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                Requirement::PlayedCardType(CardType::Action),
                Requirement::PlayedTargetsActor,
                REACT_DISCIPLINES,
            ],
            &[Effect::BurnSelf, Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                Requirement::PlayedCardType(CardType::Combat),
                Requirement::PlayedStrikeByOpponent,
                REACT_DISCIPLINES,
            ],
            &[Effect::BurnSelf, Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

/// "An imbued may burn only one Second Sight for the following effects each
/// action. Burn when a monster is acting to give this imbued +1 intercept
/// for that action. Burn when this imbued declares an action to give
/// monsters -1 intercept for this action."
pub static SECOND_SIGHT: CardDef = CardDef {
    name: "Second Sight",
    modes: &[CONVICTION],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::ActingMonster,
                Requirement::InterceptNeeded,
                Requirement::HostNameUnusedThisAction,
            ],
            &[Effect::BurnSelf, Effect::AddIntercept(1)],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::HostNameUnusedThisAction,
            ],
            &[
                Effect::BurnSelf,
                Effect::ActionLayer(Modifier::MonsterInterceptMod(-1)),
            ],
        ),
    ],
    ..CARD
};

/// "Burn to make a hand or weapon strike against a monster at +1 damage.
/// Burn to bleed at +1 bleed as a Ⓓ action." The bleed's card burned only
/// as it resolves (LSJ 20060421, RTR 20111202). The weapon strike is the
/// weapon's own, any weapon's (guns too), its requirements, limit and
/// riders standing, its damage's properties the added one's (RTR
/// 19970630).
pub static STRIKE_WITH_CONVICTION: CardDef = CardDef {
    name: "Strike with Conviction",
    modes: &[CONVICTION],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[Requirement::OpponentMonster],
            &[
                Effect::BurnSelf,
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetOnActor,
                    Requirement::TargetCard(CardFilter::HasLabel(Label::Weapon)),
                    Requirement::TargetWeaponStrikeUsable,
                ],
            ),
            ..mode_of(
                &[Window::CombatStrikeDeclaration],
                Actor::Host,
                &[
                    Requirement::OpponentMonster,
                    Requirement::ActorMayUseEquipment,
                ],
                &[Effect::BurnSelf, Effect::WeaponStrikePlus(1)],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(1, false),
                Effect::BurnSourceOnResolution,
            ],
        ),
    ],
    ..CARD
};
