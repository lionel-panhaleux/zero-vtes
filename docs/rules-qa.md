# Rules Q&A — unsettled rulings and engine modeling calls

Owner rulings (VEKN judge) on genuinely ambiguous VTES points not settled by
card text, the rulebook, KRCG rulings (`data/rulings-v5.csv`), or
`../vtes-advanced-rules`, plus deliberate engine modeling/UX decisions that
speed up engine comprehension. Settled readings organized by mechanism (and the
default readings D1–D34) live in [`docs/rules-digest.md`](rules-digest.md).

Conventions:
- **N.M** numbers are stable and cited in code as `rules-qa N.M` — never
  renumber evicted or kept items; add new batches at the end.
- Official Rules Director rulings (`LSJ`/`ANK`/`PIB`/`RTR`/`TOM`) and
  `../vtes-advanced-rules` (`spec §x`) outrank `rules-qa` — cite them first
  whenever one governs.
- _open_ marks a reading awaiting Rules Director confirmation (`WATCH.md`).

## Batch 2 — Window-matrix arbitration

**2.2** Combat cards with no printed step (`Claws of the Dead [pro]`, `Wolf Claws [pro]`, `Pack Alpha [ANI]`): one untimed combat window (`COMBAT_UNTIMED`) with an effect-derived deadline — the play must precede the step it modifies (`spec §2.1.4`).

**2.3** Engine window vocabulary: block-attempt-pending vs. blocked-before-resolution split; `CARD_AS_PLAYED` (as-played cancel/wake sub-window); out-of-turn is a card flag (`Archon Investigation`, `Sudden Reversal`), not a window.

**2.4** True wakes (`Wake with Evening's Freshness`, `On the Qui Vive`, `Forced Awakening`, `Eyes of Argus [AUS]`, `Shadow Sentinel`) are playable in `CARD_AS_PLAYED` during an action; unlock-and-attempt reactions (`Second Tradition: Domain`, `Organized Resistance`, `Eyes of the Wild`) and plain unlock reactions (`Guard Dogs`, `Rat's Warning`) are not. `CARD_AS_PLAYED` admits only wakes and cancellations (outside an action, cancels only).

**2.5** Strike-card riders (owner, 2026-08-04): a strike with an optional maneuver rider (`Aid from Bats`, `Slam`, `Diversion`) is playable at determine range, committing the strike early (`DESIGN §4.4`); one with a press or additional-strike rider (`Hidden Strength`) is played at strike declaration. Later-firing riders add no play window.

## Batch 3 — Titles, stealth/intercept threshold, unlock impulse

**3.1** Two vampires controlled by the same Methuselah contest a unique title (the same-controller exemption covers cards only): chosen or forced, by title card, stolen/gained title, stolen vampire, or influence (owner, 2026-11-11).

**3.2** "Only when needed" is a legality threshold (not a cap; `spec §3.2.1`): stealth only while a block attempt is pending with intercept ≥ stealth; intercept only while stealth exceeds intercept; once needed, a play may give more than needed. Exceptions: card text `"even if … not yet needed"` and permanent bonuses (`Loup`).

**3.7** Unlock-phase impulse: the active Methuselah resolves their unlock-phase effects, then passes the impulse so other seats' unlock-phase abilities (`Homunculus`) may run; a use returns the impulse to the active player.

## Batch 6–7 — Periodicity and phase-end rotation

**6.6** `"During X, do Y"` in card text means once per X per copy (`Blood Doll` once per master phase, `Vessel` once per unlock phase; swept in `79.1`, contrasted with `79.3` `Maris Streck`).

**7.9** Every phase of the active Methuselah's turn ends on an impulse rotation over the other seats: their mandatory phase-end effects first (`The Coven`, `LSJ 20100723`), then untimed abilities; a use returns the impulse to the active Methuselah. Between minion-phase actions, a separate impulse rotation runs clockwise from the active Methuselah before the next action (`ANK 20210608`, `spec §2.1.3`; `Enkil Cog` stays phase-end only, `49.6`).

## Batch 13–21 — Engine invariants, legal no-ops, card placement

**13.1** Every vampire definition in `cards/vampires/` carries all its printed text (enforced by `tests/vampires.rs`).

**16.1** `"After X, … can …"` abilities with no printed periodicity (`Richard de Worde`, `Alicia Cortez`) are once per action (`Limit::PerAction`), unless a cost or lock already limits them.

**17.4** Legal no-ops stay offered; only illegal targets are masked (cycling a card is legal play; see `48.7` and `122.215` for the two explicit engine exceptions).

**19.1** `Saulot's Guiding Wisdom` (`"Unique archetype. Title."`): contests as a unique title paid in blood (Rulebook Glossary `"Title"`, `spec §5.8.1`; owner, 2026-12-05). _open_ for the Rules Director (`WATCH.md`).

**20.1** The `Ⓓ` icon is only indicative (`spec §3.1.5`): an action targeting one's own minion or card is undirected; one targeting another Methuselah's minion or card is directed at them.

**21.1** Strikes default to close range unless printed otherwise. Only action cards wait in limbo; other cards go to the ash heap as they resolve unless put in play (`47.1`), with lingering effects tracked independently (`effect_only`).

## Batch 25–32 — Multi-Discipline layout, limited X=0, addressing

**25.2** Discipline layout: `[dom][pre]` on one line is a combo (both required); `[pot] or [pre]` or separate lines are choice-of-one; `"more than one Discipline can be used"` allows any non-empty subset (`LSJ 20011204-3`).

**29.8** `Lightning Reflexes [CEL]` at `X = 0` is playable and consumes no limited additional-strike slot (`spec §1.2.1` reading).

**32.7** Card text addresses its controller by default (`"you"` = card controller; unaddressed `"a vampire"` = any Methuselah's, `49.5`).

## Batch 47–59 — Placement, playtest UX prunings, Sabbat paths

**47.1** `"Put this card on …"` moves the card itself into play (`place_now`, or `place_held` only when deferred after the card reached the ash heap), never an effect-only stand-in (owner, 2026-10-01).

**48.3** Change of blocker (owner, 2026-12-05): while a Methuselah's ongoing block attempt is not succeeding (stealth too high, barred by an effect, or facing a resignable toll), forgoing it to start another minion's attempt (or declining all further blocks, `82.1`) is allowed in one move; while the attempt is succeeding, the blocker cannot switch (Rulebook B.3, `LSJ 20081202`).

**48.4** `Slam [POT]` (`"as above, with 1 optional maneuver"`) is offered only at determine range, never at strike declaration (engine UX pruning; owner, 2026-10-04).

**48.6** A minion whose block attempt failed is not re-offered the same attempt while nothing relevant changed (engine loop pruning, not a rule; owner, 2026-10-04).

**48.7** An ability whose only effect is to unlock its own minion (`Rutor's Hand`, `Valerie Diaz`, `Sword of the Archangel`) is not offered while that minion is already unlocked (engine UX exception to `17.4`; owner, 2026-10-04). Abilities with side costs/effects (`Emily Carson`, `Qawiyya el-Ghaduba`, `Watchtower: Four Ride Forth`) stay legal in the engine and are classified as `NoiseReason::NoOp` (`Engine::gains_nothing`, `Engine::classify_option`) under `prompt_mode: "smart"` (owner, 2026-12-05).

**48.8** Rescue cost split (acting vampire, rescued vampire, or split) is chosen at announcement and paid at resolution; each payer pays its share as far as it goes on a cost fizzle (owner, 2026-10-04, 2026-10-20; `ANK 20210124`).

**49.5** Unaddressed `"a vampire"` / `"a minion"` in card text means any Methuselah's; restricting to the controller requires `"you control"` (clarifies `32.7`; owner, 2026-10-06).

**49.6** `Enkil Cog` is offered only in another Methuselah's minion phase when the active Methuselah passes to end the phase (clockwise from the active seat; returning the impulse to them afterward), and only while its bearer has a legal action (engine UX pruning; owner, 2026-10-06, 2026-10-08).

**49.7** A Sabbat path icon requires a vampire following that path (minion card: actor; master card: ready vampire you control), read live (owner, 2026-10-05; Black Chantry 2025-06-12: one path at a time, benefits while Sabbat, influence-phase 1 blood to follow a path, ready or in torpor).

**53.5** Optional self-beneficial placements (`Fever Pitch [FOR]/[PRE]`, `Cursed Abattoir` `55.6`) remain legal choices in the engine; scripted bots may take them automatically (owner, 2026-10-08).

**55.6** `Cursed Abattoir`: optional counter whenever a zombie ally or zombie retainer you control burns; bots may take it automatically (owner, 2026-10-08).

**59.10** `Lodin (Olaf Holte)`: prevents opposing strike damage aggravated-first without asking allocation (engine UX simplification; owner, 2026-10-09).

## Batch 62–79 — Aims, CrimethInc., Blood Brothers, `"During"` sweep

**62.1** Aims (`Target Vitals`) are offered as one decision right after the minion's strike choice, before strikes resolve (committed strikes included; owner, 2026-10-11).

**62.21** `CrimethInc.` (and `Keegan`, `"Mother" Anja Giovanni`): direct from-hand recruit/employ/equip of a card requiring an Anarch/clan/Discipline counts as an action requiring it (owner, 2026-10-11, confirmed 2026-11-11; `spec §3.7.4.1`); a card fetched/played by another card (`Magic of the Smith`, `Charming Lobby`) does not (`LSJ 20100725`).

**67.4** `Spiritual Guidance` plays the chosen combat card immediately as its resolution with no impulse in between (owner, 2026-10-12; timing and offer pruning in `122.215`).

**68.1** `New Blood` / `Angelo`: chooses a printed crypt circle or own circle of one on entry; another circle-less vampire's `"unique circle of one"` (`ANK 20211113`) is modeled only where read (`Unwholesome Bond [SAN]`) (engine simplification; owner, 2026-10-12).

**68.10** `Jerry` / `Redistribution`: controller's Blood Brothers only; blood moves one (source, destination, amount) pair at a time, once per pair, and equipment one at a time — each move a distinct gain (`Slake the Thirst`) (owner, 2026-10-12).

**68.11** `Monocle of Clarity`: yes/no question changes no game state and is unmodeled (equip action only; KRCG rulings `n/a`).

**68.12** `Inner Essence`: goes to the ash heap as played; its once-this-combat discount lingers on the vampire as an effect (owner, 2026-10-20).

**70.17** `The Ankara Citadel, Turkey`: halves non-action-modifier plays by mode played (dual Action Modifier/Reaction played as reaction is halved); X costs halved rounded down after X is chosen (owner, 2026-10-14).

**73.5** `"Burn n blood"` on a card's host burns blood on a vampire and life on an ally (last life burns the ally; `Effect::HostBurnBlood`); as an ability cost, blood costs stay unpayable by allies (`spec §5.5.1`; owner, 2026-10-14).

**73.8** Every legal block attempt is offered by the engine, including attempts that cannot reach stealth (`17.4`), and stays `Relevant` in `prompt_mode: "smart"` so players explicitly decline to block on directed actions and undirected prey/predator actions; `Engine::block_can_reach_known` masks unreachable `DeclareBlock` attempts for bots (`zvtes_policy::reachable_blocks`) while `Engine::block_can_reach` stays compatible with pre-`73.8` replay (owner, 2026-10-14; smart-pass updated 2026-12-07).

**76.24** `Camarilla Vitae Slave`: chosen Discipline stays superior until controller's next master phase, as printed (`spec §2.5.3`), overriding `LSJ 19970224`'s `"unlock phase"` slip (owner, 2026-10-16).

**79.1** `"During X"` in card text always means once per X (`6.6`, enforced across definitions by `during_abilities_are_once` in `tests/lint.rs`; owner, 2026-10-17).

**79.2** `Marciana Giovanni`: locks once to grant the burn, and the chosen vampire burns 1 blood for +1 intercept once (`"for the duration of the action"` is when, not how often; owner, 2026-10-17).

**79.3** `Maris Streck` has no `"during"` and may burn 1 blood for +1 intercept as often as she pays each action, while locked (`LSJ 20020814`, `ANK 20180307-2`, `ANK 20220705`; contrast `79.1`).

## Batch 81–96 — Diablerie, block decline, hunts, tournament & 2p rules

**81.1** Diablerie of an older vampire: the engine asks the master Discipline search (`LSJ 20051116-2`) before diablerie-keyed cards (`Slake the Thirst`, `Draught of the Soul`) rather than offering both orders (`spec §2.1.4`; engine UX simplification accepted by owner, 2026-10-18).

**82.1** Passing on a short block attempt declines further blocks for that seat once the rest of the table passes on the attempt (if another seat helps it reach stealth, impulse resets and the decline voids); everyone passing fails the attempt and advances to the next eligible blocker without returning impulse to the acting seat (owner, 2026-10-18, refined with `48.3`).

**88.4** Between a diablerie and its blood hunt only diablerie-keyed cards (`Slake the Thirst`, `Taking the Skin: Minion`, `RTR 19991206`) are played; general after-resolution cards (`Freak Drive`) wait until after the blood hunt (`spec §3.7.8.1`; owner, 2026-10-22).

**89.1** A hunt at full capacity is still a successful hunt (blood gained drains off; `Harvest Rites`, `Abactor`, `Restricted Vitae`, `Adisa`; owner, 2026-10-23).

**90.9** Game end and withdrawal follow VEKN Tournament Rules: win requires ≥ 2 VP and strict majority; voluntary/forced withdrawal awards 0.5 VP (rather than the base rulebook's 1 VP; owner, 2026-10-24).

**91.1** Two-seat games (`Format::TwoPlayer`) use the VEKN 2-player variant (in-play crypt contests at 1 pool, same-vampire titles uncontested, 3 then 4 transfers, 40–60 allowed library); larger tables reduced to 2 by ousts keep standard rules (owner, 2026-10-23).

**96.4** A wake carrying no action-dependent effect (`On the Qui Vive`, `Eyes of Argus [AUS]`, `Wake with Evening's Freshness`) is offered in an action card's as-played window (so the woken minion can cancel it) and classified as `NoiseReason::OutOfMomentWake` by `Engine::classify_option` under `prompt_mode: "smart"` unless actionable; a woken minion satisfies `"usable by an unlocked vampire"` for reaction cards only.

## Batch 104–118 — Sect overrides, Laibon, as-played draws, fizzles, ousts

**104.3** `Field Training` and `The Red Question` (`"is considered Anarch"`) are temporary overrides (`spec §5.9.1`, overriding KRCG `LSJ 20100811`): when burned by another sect override (`Derange`), removing that override restores the vampire's prior sect (owner, 2026-10-28, confirmed 2026-11-11).

**109.2** `Orun` and `Aye` exceeding capacity: all copies trigger; the Laibon's controller chooses which burns first, and remaining copies stay once back within capacity (owner, 2026-11-06).

**109.6** `Aye`'s `"burns a minion, equipment or location"` counts burns caused by the Laibon's combat strikes (minion once, not its hosted equipment) or directed/burn-card actions (including diablerie), not self-burns or cost burns (owner, 2026-11-06).

**110.1** `CARD_AS_PLAYED` draws nothing: wakes and cancels played inside an as-played window are replaced only when the outermost as-played window closes, before the bottom card resolves (owner, 2026-11-06).

**112.21** City titles (`Mel, a Guerreira Vibrante`) are prince, baron, and archbishop (effective title), not primogen or bishop (owner, 2026-11-09).

**113.60** `Blood Tempering` on `Kevlar Vest` raises the Vest's gun allowance to 3 and non-gun allowance to 2 (owner, 2026-11-11).

**113.99** `Houngan` moved to another Methuselah's Samedi stays controlled by its original player (blood on original player's unlock, bearer's controller chooses lock). _open_ (owner leaned yes, 2026-11-10).

**113.155** `Amaranth` / `Decapitate [POT]` beside `Liquefy the Mortal Coil [VIC]`: the opposing victim diablerized by `Liquefy` is `"being burned"` (cannot play `Amaranth`/`Decapitate`), and is being diablerized rather than going to torpor (the `Liquefy` user cannot play `Amaranth`/`Decapitate` on it either) (owner, 2026-11-11).

**115.7** `Blood Trade`: burns every `Label::Boon` card in play on entry; while in play, boons that enter play (`Life Boon`, `Major Boon`) cannot be played at all (`Consanguineous Boon` stays playable, `LSJ 20040531-2`; owner, 2026-11-11).

**116.34** `Elder Kindred Network` on a referendum forced to fail with more votes for than against (`Confusion of the Eye [OBF]`): burns 1 (owner, 2026-11-12).

**116.44** `Haymaker`'s plain `"inflicts"` counts prevented and immune strike damage (`116.138`, `spec §4.5.5` reading). _open_ for the Rules Director (owner, 2026-11-12).

**116.138** `"Successfully inflicted"` excludes dodged, prevented, and immune damage; plain `"inflicts"` counts prevented and immune damage (not reductions) except older cards with an explicit LSJ ruling (`Blade Clot` `LSJ 20080820`, `spec §4.5.5`; owner, 2026-11-12).

**117.3** On a fizzle (`ANK 20210124`), target-illegal (cause 1/) and effect-prevented (cause 2/) are checked before cost payment (cause 3/), so an action whose target/grant/object is gone AND whose cost is short pays nothing (owner, 2026-11-12).

**118.4** Engine modeling limit: an atomic multi-step effect runs to completion before a held `Life Boon` is asked (no mid-effect snapshot/suspend); exact interruption is not built.

## Batch 121–129 — Rounds 30–37 owner adjudications

**121.3** `Ambulance`'s burn-incapacitated-imbued action is its own action (not the rulebook burn-imbued action), so rulebook burn-imbued equipment/conviction riders do not fire (owner, 2026-11-14).

**121.75** `Johann Matheson` (`"Ecstasy, The Jones and XTC-Laced Blood cannot target Johann"`): blocks untargeted `Ecstasy` on his bleed and `The Jones` in combat with him (owner, 2026-11-14).

**121.127** `Retain the Quick Blood`: single copy auto-stores spent blood; two or more copies ask which copy stores each payment (owner, 2026-11-14).

**121.161** `Target Leg` spares banked maneuvers/presses granted by cards requiring Obfuscate, Blood Sorcery, or Flight (`combat::Side::banked_from`; owner, 2026-11-14).

**122.69** `Gangrel Conspiracy` or `Dogs of War` canceling a passed `Veles' Hunt` counts as canceling the referendum, barring all further `Veles' Hunt` plays this game (owner, 2026-11-16).

**122.78** Two `Hexaped` link counters on the same Methuselah stack (+2 stealth, +2 bleed for that Tremere antitribu; owner, 2026-11-16).

**122.85** With multiple paid Discipline grants (`Infernal Familiar`, `Amulet of Temporal Perception`), the player chooses which pays in play terms (`RTR 20020501`; owner, 2026-11-16).

**122.96** `Konrad Fleischer` treats 1 aggravated damage as normal outside combat too (once per damaging effect, e.g. `Sunrise Service`; owner, 2026-11-16).

**122.213** Searches of an empty library or crypt are not offered (`spec §1.6.5`; `every_search_needs_its_zone_not_empty` lint; crypt-top draws like `Clotho's Gift` stay offered per `LSJ 20060620`).

**122.215** `Spiritual Guidance` and `Reality Mirror` are timed by the ash-heap card they play (any combat step, never `CARD_AS_PLAYED`) and offered only when an ash-heap card is playable there — explicit exception to `17.4` (owner, 2026-11-16, 2026-11-17).

**124.42** Non-bleed actions directed at `"your prey"` (`Choir [MEL]`, `Harmony`, `Precision`) re-read `"your prey"` at resolution if the original prey was ousted (`Engine::reread_prey_target`; owner, 2026-11-19).

**124.89** `Free Fight`: a mid-round combatant swap enters where the outgoing combatant left (after strike resolution, entering the press step — no automatic new round; owner, 2026-11-19).

**124.122** `"A weapon used"` (`Jack Dawson`, `Glaser Rounds`) includes any use of the weapon (strike even if dodged, maneuver, or weapon ability like `Bundi`'s prevention; owner, 2026-11-19).

**124.218** `Spirit Marionette [OBE]` `"until the end of the next action"` ends after the next action by any minion (including another vampire's hunt, which orders freely against the Marionette's mandatory bleed; `LSJ 20030219`, `LSJ 20011216-2`; owner, 2026-11-19).

**124.235** `Tracker's Mark` is offered only in the window immediately following damage resolution (opening `CombatCtx::marking` after press-step/end-of-round damage too), never in later windows (owner, 2026-11-19).

**125.1** Per-count vote sources (`Aisha az-Zahra`, `Powerbase: Madrid`, `Bastille Opera House`, `Trumped-Up Charges`, etc.) are recounted live until tally, floored at 0 (owner, 2026-11-19).

**125.4** Choices kept hidden from other seats (`Betrayer`'s chosen vampire) use `Modifier::ChosenHidden` (cleared in other seats' legal views and host narration; owner, 2026-11-19).

**125.50** `Carmine Giovanni` + `Shell Break`: `Shell Break` becoming a wraith retainer is moved (already in play), not brought into play, so Carmine adds no +1 life. _open_ for the Rules Director (owner, 2026-11-19).

**125.91** `Grasp of the Python [SER]` dodged still binds round 2 to close range and hand strikes only for both combatants. _open_ for the Rules Director (owner, 2026-11-19).

**126.164** Two copies of `Ritual of the Bitter Rose` on one diablerie both pay (owner, 2026-11-20).

**127.9** Current card text governs over older rulings dated before the card's latest text change (`Sleight of Hand`, `Tomb of Rameses III`, `Sargon`, `Wave of Lethargy`; owner, 2026-11-20).

**127.97** `Gaël Pilet`'s intercept cap applies after summing all intercept modifiers (owner, 2026-11-20).

**127.236** A melee weapon is only a weapon that explicitly says `"Melee weapon"` on its type line or text (`Weighted Walking Stick`, `Cleave`; never `Talbot's Chainsaw`; WotC `19940912`; owner, 2026-11-21).

**128.1** `"At the end of combat"` keeps its printed timing (before a combat `Psyche!` queues, `LSJ 20020915`) except `Lorenzo Detuono` (moved to `"after combat ends"` per `ANK 20220601`; owner, 2026-12-05). Rest of `ANK 20220529` _open_ for the Rules Director (`WATCH.md`).

**128.99** `Praxis Solomon` ignores a contested card whose rivals have all left play (`contested_groups` needs a live rival). _open_ for the Rules Director (`WATCH.md`; owner, 2026-11-28).

**129.1** Legacy `"Path."` cards (`The Path of Tears`, `The Path of the Scorched Heart`, `Path of the Void`) count toward the one-path-per-vampire limit alongside V5 Sabbat paths (not Sabbat-only; other `"Path"` cards excluded; `RTR 20250612`; owner, 2026-11-28).

**129.16** `Sound of a Breaking Oath [AUS][DOM]`: playable by the minion being stolen before control changes (`LSJ 20101026`; confirmed `2026-11-29`), and the replacement burn is not caused by the acting minion (`spec §5.4.1`; owner, 2026-11-28).

## Batch 131–132 — Amber triage and after-resolution collapse

**131.1** `Children of Osiris`: multiple copies prevent normal unlock redundantly like Infernal; paying one copy's 1-blood unlock unlocks unless a distinct non-normal hold (`Derange`) remains (owner, 2026-11-29).

**131.2** Card rescue surcharges (`Torpid Blood`, `Mitchell`, `The Headhunter`, `Isanwayen`) apply symmetrically to card rescues (`Sense Vitality`, `Healing Touch [OBE]`, `Lord of Serenity`, etc.) like rescue discounts (owner, 2026-11-29).

**131.3** `Shepherd's Innocence [ANI]`: stealing a hosted non-equipment, non-retainer card (`Tier of Souls [ANI]`) keeps it attached to its host with `CardInPlay::controller_override` (owner, 2026-11-29).

**131.4** Master cards put in play by another card (`Childe of the Revolution`, `Lord Ashton`, `Summon History`, etc.) fire Methuselah-keyed master-play triggers (`Sascha Vykos (ADV)`, `Troglodytia`); rulebook diablerie's Discipline search does not (owner, 2026-11-29).

**131.5** `Blood of the Cobra [QUI]`: follows `Concealed Weapon` pattern — strike card in hand announced as `Terms::StrikeFromHand`, Cobra opens `CARD_AS_PLAYED`, and the named strike resolves with no as-played window (owner, 2026-11-29).

**131.6** `Obsession`: an already-unlocked bearer during its controller's unlock phase still burns 1 blood or is burned. _open_ for the Rules Director (`WATCH.md`; owner, 2026-11-29).

**131.7** `The Khabar: Honor`: the contract choosing the acting vampire must remain in play on the opposing minion when the strike resolves (owner, 2026-11-29).

**131.8** An ability action gated on a Discipline (e.g. `Mary Johnson`) counts as an action requiring that Discipline for every reader (owner, 2026-11-29).

**131.10** `Kiss of Lachesis [TEM]`: an unpayable half-cost from its player's own ash heap fizzles paying nothing, leaving the equipment in the ash heap (owner, 2026-11-29).

**132.1** `"After combat"` and `"after block resolution"` share `ActionState::AfterResolution` (`Window::ActionAfterResolution`), opening once after all queued combats finish; post-combat plays, continuations, and after-resolution plays order freely under normal sequencing (`ANK 20250613`–`20250716`, `ANK 20251201`; `ActionState::QueuedCombat` stays between chained combats, `ANK 20250710`).

**132.2** Non-combat combat-starters (`Hidden Lurker`, `Fast Reaction`, `The Status Perfectus`, `Pocket Out of Time [TEM]`, `Marie-Pierre`) share `ActionAfterResolution` under normal sequencing and enter combat immediately on play, dropping unused continuations (`LSJ 19980109`) and reopening `ActionAfterResolution` afterward (`LSJ 20040220`, `ANK 20221202`).

**132.3** `Champion` and `Ensconced` fail the action into combat without blocking it (`LSJ 20070219`); under updated card text (`"if this vampire is acting and was blocked"`), blocked-only combat continuations (`Form of Mist [PRO]`, `Torrent [CEL]`, `Shadow Body [OBT]`) are not offered after a failed-into-combat fight (revising `LSJ 20070214-2`; owner, 2026-12-04).
