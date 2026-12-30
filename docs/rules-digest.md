# Rules digest — settled readings by mechanism

Concise mechanism reference over [`docs/rules-qa.md`](rules-qa.md),
`data/rulings-v5.csv`, and `../vtes-advanced-rules`. States game rules (how
VTES works) rather than engine data structures (`docs/engine.md` covers those).

## 1. How to use

Before designing or reviewing a card, read §2 (default readings D1–D34), then
the §3 definitions and mechanism sections the card touches. Cite primary
sources first: Rules Director rulings (`LSJ`/`ANK`/`PIB`/`RTR`/`TOM`) and
`advanced rules §x` (`../vtes-advanced-rules/docs/advanced-rules.md`) outrank
owner `rules-qa` readings. A bare `N.M` cites `docs/rules-qa.md` item `N.M`
(indexed in §25).

## 2. Default readings — apply before asking

Recurring rules defaults (D1–D34). Card text overrides any default; only a
ruling or text change overrides them.

- **D1. Choices are made at declaration.** Targets, amounts, and named objects
  are chosen when played/announced and re-checked at resolution (illegal →
  fizzle, §10.2); choices inside an effect or conditioned on success are made
  at resolution (`PIB 20150418`, `ANK 20240706`, `advanced rules §1.1.1,
  §3.4.2`, 48.8, 68.10).
- **D2. A played card is played, however it came.** Cards played from search,
  ash heap, or put in play by another card count as played (not in the normal
  fashion): cost reductions and card limits apply, no as-played window opens,
  and the bringing card played it rather than the minion (`ANK 20201229`, `RTR
  20001020`, `advanced rules §1.6.3, §1.8.2`, 131.4).
- **D3. A cost may be paid even if paying burns or ousts the payer.** An ally
  may pay its last life (its own action still resolves before it burns, `LSJ
  20080512`, `ANK 20180928-1`); a Methuselah may pay their last pool (`ANK
  20220210`).
- **D4. Limits and caps read on the words they qualify**, no further.
- **D5. Properties are the card's, never assumed.** Created vampires are not
  unique; minion cards on a minion follow the minion's controller while master
  cards stay their player's unless stolen (`LSJ 19990709`, `PIB 20121028`,
  `advanced rules §1.12.2, §6.3.3, §6.6.3`).
- **D6. Choosing in a referendum's terms is never targeting.**
- **D7. "During X, … can …" is once per X** per copy (6.6, 79.1, 79.2;
  contrast `Maris Streck` without `"during"`, 79.3).
- **D8. "After X, … can …" is once after X** (`Limit::PerAction`, 16.1).
- **D9. "Use a master phase action to …" is not a "during" ability** and is
  usable as often as MPAs are spent.
- **D10. A mandatory phase effect applies in the phase its card enters play**
  (`advanced rules §1.1.2`).
- **D11. Card text addresses its controller** (`"you"` = controller;
  unaddressed `"a minion"` = any Methuselah's, 32.7, 49.5).
- **D12. Ⓓ is only a reminder.** Targeting own minion/card is undirected
  (20.1, `advanced rules §3.1.5`).
- **D13. Conditions are read live, never snapshotted** (`advanced rules
  §1.1.4`).
- **D14. Legal no-op plays stay offered** (17.4; engine exceptions 48.7,
  122.215; empty-zone searches barred by `advanced rules §1.6.5`, 122.213).
- **D15. Stealth and intercept only when needed** — a legality threshold, not a
  cap (`advanced rules §3.2.1`, 3.2; permanent bonuses and `"even if not yet
  needed"` excepted).
- **D16. An ally playing cards "as a vampire" is one only for that card**
  (`advanced rules §5.5.4`).
- **D17. A card hunt is a hunt** for all hunt readers (`LSJ 20050720-2`; `Zöe`
  removes only the rulebook hunt's +1 stealth, `PIB 20150820-2`).
- **D18. A card's type follows how it is played** (`PIB 20150924-2`, 70.17).
- **D19. "Targets both" directs the action at both** (`advanced rules §3.1.4`).
- **D20. A cost is not an effect** (and vice versa: `"burn 1 blood"` in text is
  an effect, not reduced by cost reductions, `ANK 20210226`).
- **D21. "Put this card on …" puts the card itself in play**, never an
  effect-only stand-in (47.1).
- **D22. Additional strikes come only after the first strike exchange**
  (`advanced rules §4.3.5`).
- **D23. A strike is at close range unless printed otherwise** (21.1).
- **D24. Stealth and intercept have no floor** (`advanced rules §3.2`).
- **D25. A printed ability with no "if ready" works in torpor** (`LSJ 20011022`,
  `advanced rules §1.5.2`).
- **D26. The same action modifier or reaction is played once per action** per
  minion by card name, canceled plays counted (`ANK 20190104`, `advanced rules
  §1.8.3`).
- **D27. "Only one … each turn / in a game" counts every Methuselah's play**,
  canceled plays included (`ANK 20190104`).
- **D28. "A minion you control" includes torpid minions and the actor** unless
  `"ready"` or `"another"` is printed (`advanced rules §5.3.2`).
- **D29. "Cards requiring a Discipline" are cards played using it** (`PIB
  20150924-2`, 121.161).
- **D30. Younger and older are by capacity** (live capacity, strictly less or
  greater).
- **D31. Text naming the bearer's or player's trait reads the current holder**
  (`ANK 20180719-3`).
- **D32. "Once each turn" on an in-play ability is once across the turn** for
  the card across all its modes (`advanced rules §1.2.1`).
- **D33. An effect outlives its source** (`advanced rules §2.5.3`, 21.1).
- **D34. Current card text governs over older rulings** reverted by a text
  change (127.9).

## 3. What counts as X

### 3.1 A hunt

Any rulebook hunt or card-created hunt (`LSJ 20050720-2`). A hunt at full
capacity still succeeds (blood gained drains off; 89.1).

### 3.2 Success, failure, fizzle, cancel (of an action)

Unblocked actions resolve; if a target/effect fails or cost cannot be met, the
action fizzles (successful with no effect; `ANK 20210124`, `advanced rules
§3.4.1`, 117.3). Failed actions reached resolution (`ANK 20211015`, `LSJ
20070219`); canceled actions did not (`ANK 20220411`).

### 3.4 A directed action, and at whom

Directed at the controller of any targeted minion, card in play, hand, library,
crypt, or uncontrolled region; targeting own objects or an ash heap is
undirected (20.1, `advanced rules §3.1.4, §3.1.5`). Non-bleed `"your prey"`
actions (`Choir [MEL]`, `Harmony`, `Precision`) re-read `"your prey"` at
resolution (124.42).

### 3.6 A vampire; unique; a minion

Vampires and allies (including imbued, mortal allies) are minions. Created
vampires are non-unique and burn if sent to a crypt (`LSJ 20041201-2`). Only
cards printing `"Path."` (`Path of Tears`, `Path of the Scorched Heart`, `Path
of the Void`) plus V5 Sabbat paths count as paths (129.1).

### 3.7 Played, put in play, moved, equipped

See D2 (`advanced rules §1.6.3, §1.8.2`). Equipping from another minion is an
equip action (`LSJ 20060222`, `ANK 20170326`); moving an already-in-play card
is not bringing it into play (125.50).

### 3.12 Cards and actions "requiring X"

Follows the mode played (D29). Direct from-hand recruit/employ/equip of a card
requiring an Anarch/clan/Discipline counts as an action requiring it
(`CrimethInc.`, 62.21, `advanced rules §3.7.4.1`); a card fetched by another
card does not (`LSJ 20100725`). Granted actions gated on a Discipline count as
requiring that Discipline (131.8).

### 3.14 A cost, an effect, a toll

Costs are paid at play (or resolution for actions) and take cost reductions;
effects (`"burn 1 blood"`) do not (`ANK 20210226`). Canceled plays pay no cost
unless the canceling card says so; canceled forced attempts pay no toll (`ANK
20260317`).

### 3.15 A title; titled

Effective title governs: contested, yielded, or off-sect titles do not count
(`advanced rules §5.8.1`). City titles are prince, baron, and archbishop — not
primogen or bishop (112.21).

### 3.17 Equipment, weapon, gun, vehicle, haven

A melee weapon is only a weapon that explicitly says `"Melee weapon"` on its
type line or text (`Weighted Walking Stick`, `Cleave`; never `Talbot's
Chainsaw`, 127.236). A `"weapon used"` includes strikes (even dodged),
maneuvers, and weapon abilities (`Bundi` prevention, 124.122). `"Cannot use
weapons"` bars weapon layers too (`LSJ 20040608`, `PIB 20110928`).

### 3.18 Ash heap cards, card kinds

`"Minion card"` is any library card other than master or event; `"action
cards"` covers action, political action, ally, equipment, and retainer cards
(`advanced rules §1.4`). `"Boon"` is `Label::Boon` (`Blood Trade`, 115.7).

### 3.19 A frenzy card "played on"

A frenzy card is played on the minion it targets/selects/affects (`LSJ
20051113`); a combat frenzy card played on one's own side affects the opposing
minion (`ANK 20220409`).

### 3.20 Damage "successfully inflicted"; strike damage; environmental

`"Successfully inflicted"` excludes dodged, prevented, and immune damage; plain
`"inflicts"` counts prevented and immune damage (not reductions) except older
cards with an explicit LSJ ruling (`Blade Clot` `LSJ 20080820`, `advanced rules
§4.5.5`, 116.138; `Haymaker` open for RD, 116.44). Environmental and retainer
damage bypass dodge (`RTR 19941109`, `ANK 20180612`).

### 3.22 A replacement

Every card leaving hand under normal replacement rules (`advanced rules
§6.8.3`). Draw alternatives compete per card (`ANK 20200905`). Cards played
inside `CARD_AS_PLAYED` are not replaced until the outermost as-played window
closes (110.1).

## 4. Card text and how it reads

### 4.4 Requirements

- Addressing: `"you"` = controller (32.7); unaddressed nouns = any Methuselah's
  (49.5); `"during X"` = once per X (6.6, 79.1–79.3); `"after X"` = once per
  action (16.1); `"cannot"` naming cards bars play, naming outcomes leaves play
  legal (`advanced rules §1.1.3`).

### 4.5 Discipline layouts and modes

`[dom][pre]` on one line is a combo (both required); separate lines or `[pot]
or [pre]` are choice-of-one; `"more than one Discipline can be used"` allows
any non-empty subset (`LSJ 20011204-3`, 25.2). `Flight` is a trait, not a
Discipline.

## 5. Timing: impulse, windows, ordering, duration

- Active/acting Methuselah holds impulse first; any play resets impulse to
  them; consecutive passes by all seats close the window (`advanced rules
  §2.1.1`). Every turn phase ends on an impulse rotation over other seats (3.7,
  7.9), and a between-actions impulse rotation opens after each minion-phase
  action before the next action (`ANK 20210608`, `advanced rules §2.1.3`).
- Engine window vocabulary (2.3): `CARD_AS_PLAYED` admits only true wakes (in
  an action) and cancellations, with no draws (2.4, 96.4, 110.1); untimed
  combat cards use `COMBAT_UNTIMED` with effect-derived deadlines (2.2);
  strike-card maneuver riders commit at determine range while press/add-strike
  riders play at strike declaration (2.5).
- Multiple simultaneous triggers/replacements are ordered by the acting/active
  Methuselah (`advanced rules §2.4.1, §2.4.2`).

## 6. Turn and phases

- Unlock phase: cards unlock at start; active Methuselah freely orders contest
  upkeep, mandatory riders, Edge pool, and abilities before passing (3.7,
  `advanced rules §5.2.1`), with `Anarch Revolt` checked at phase end (`LSJ
  20080106`). `Obsession` on an already-unlocked bearer still requires 1 blood
  or burns (131.6, open for RD).
- Master phase: out-of-turn masters consume the next MPA (`advanced rules
  §6.7.1`).
- Minion phase: `Enkil Cog` opens when the active Methuselah ends their minion
  phase (49.6).
- Influence phase: Sabbat vampires following no path may burn 1 blood to follow
  a Sabbat path (49.7, Black Chantry 2025-06-12).
- Discard phase: one event per discard phase, once per game table-wide
  (`advanced rules §6.8`).

## 7. Playing cards, cancellations, costs

- `Spiritual Guidance` and `Reality Mirror` are timed by the combat card they
  play from the ash heap, play it immediately with no impulse between (67.4),
  and are offered only when an ash-heap card is playable there (122.215).
- `Blood of the Cobra [QUI]` follows the `Concealed Weapon` pattern (131.5).
- `The Ankara Citadel, Turkey` halves non-action-modifier plays by mode played
  and halves X costs rounded down (70.17); `Inner Essence` lingers as a combat
  discount after reaching the ash heap (68.12); multiple paid Discipline grants
  (`Infernal Familiar`, `Amulet`) let the player choose the payer (122.85).
- `Blood Trade` burns all `Label::Boon` cards in play and prevents playing any
  boon that enters play (`Life Boon`, `Major Boon`, 115.7).

## 8. Actions

- Directedness follows targets, not `Ⓓ` (20.1); `Johann Matheson`'s ban
  reaches untargeted `Ecstasy`/`The Jones` aimed at him (121.75).
- A minion with two different mandatory actions is stuck (`advanced rules
  §3.9`; `Elen Kamjian` excepted by `"unless she must hunt"`). `Spirit
  Marionette [OBE]` ends after the next action by any minion (124.218).
- `Ambulance`'s burn-incapacitated-imbued is its own action (121.3).

## 9. Stealth, intercept, blocks

- Engine offers all legal block attempts, including futile ones (73.8), and
  `prompt_mode: "smart"` always prompts explicit block declines; bots mask
  unreachable attempts via `Engine::block_can_reach_known`
  (`zvtes_policy::reachable_blocks`).
- Change of blocker (48.3, 82.1): while an ongoing attempt is not succeeding
  (short of stealth, barred, or facing a resignable toll), the defender may
  switch to another minion or decline all further blocks in one move (passing
  declines once the rest of the table passes); while succeeding, no switch is
  allowed (`Rulebook B.3`, `LSJ 20081202`). No identical failed retry while
  state is unchanged (48.6). `Gaël Pilet` sums intercept before capping
  (127.97).

### 9.2 Only when needed

- `"Only when needed"` is a legality threshold (3.2).

## 10. Action outcomes

### 10.2 Resolution and fizzle

On a fizzle (`ANK 20210124`, `advanced rules §3.4.1`), target-illegal (1/) and
effect-prevented (2/) are checked before cost payment (3/) and pay nothing
(117.3); an unpayable cost pays as much as possible (except `Kiss of Lachesis
[TEM]` half-cost, which pays nothing, 131.10). Rescue cost splits are announced
at declaration and each payer pays its share as far as it goes (48.8).

### 10.4 After resolution

- `"After combat"` and `"after block resolution"` share
  `ActionState::AfterResolution`, opening once after all queued combats finish;
  non-combat combat-starters (`Hidden Lurker`, `Fast Reaction`, etc.) share it
  under normal sequencing and reopen it afterward (132.1, 132.2).
- `Champion` / `Ensconced` fail the action into combat without blocking it;
  under updated text, blocked-only continuations (`Form of Mist [PRO]`,
  `Torrent [CEL]`, `Shadow Body [OBT]`) do not offer after that fight (132.3).

## 11. The kinds of action

- Rescue: card rescue surcharges apply symmetrically with rescue discounts
  (131.2); cost split announced at declaration (48.8).
- Diablerie: engine asks older-vampire master Discipline search first (81.1);
  between diablerie and blood hunt only diablerie-keyed cards apply, while
  `Freak Drive` waits for after-resolution (88.4); two `Ritual of the Bitter
  Rose` both pay (126.164).

### 11.1 Bleed

`Hexaped` counters stack per copy (122.78).

### 11.2 Hunt

See §3.1 (`LSJ 20050720-2`, 89.1).

### 11.3 Equip

Equipping from another minion is an equip action (`LSJ 20060222`).

## 12. Combat

- Range defaults to close (21.1); strike-card maneuver riders commit early
  (2.5), `Slam [POT]` maneuver-only (48.4); aims (`Target Vitals`) offered
  right after strike choice (62.1).
- `Lightning Reflexes [CEL]` at X = 0 consumes no limited slot (29.8); `Target
  Leg` spares banked maneuvers/presses from Obfuscate/Blood Sorcery/Flight
  cards (121.161); `The Khabar: Honor` contract must stay on opposing minion at
  strike resolution (131.7).
- Mid-round and end-of-combat: `Free Fight` swap resumes at the press step
  (124.89); `Tracker's Mark` opens a dedicated post-damage window (124.235);
  `"at the end of combat"` keeps printed timing before queued `Psyche!` except
  `Lorenzo Detuono` (`ANK 20220601`, 128.1); `Retain the Quick Blood`
  auto-stores with 1 copy and asks with 2+ (121.127).

### 12.7 Damage

- `116.138` (`"successfully inflicted"` vs `"inflicts"`, `Haymaker` 116.44);
  `Lodin` prevents aggravated first (59.10); `Blood Tempering` raises `Kevlar
  Vest` allowances to 3/2 (113.60); `Konrad Fleischer` converts 1 aggravated
  outside combat too (122.96); `Amaranth`/`Decapitate` beside `Liquefy [VIC]`
  (113.155).

### 12.10 Dodge

- A dodged strike resolves without damage (`advanced rules §4.6.2`); `Grasp of
  the Python [SER]` dodged still binds round 2 (125.91, open for RD).

## 13. Referendums and votes

- Pre-vote plays (`Confusion of the Eye [OBF]`, `Fakir al Sidi`, `Closed
  Session`) follow normal acting-Methuselah-first sequencing (`Rulebook
  "Sequencing"`).
- Per-count vote sources recount live until tally (125.1). Vampire `-X votes`
  nets below 0 (`ANK 20251125`), while title-worth reductions stop at 0
  (`advanced rules §3.7.6.2`); prisci block's 3 votes are unaffected (`ANK
  20180307-1`).
- `Elder Kindred Network` burns 1 on a forced-fail referendum with more votes
  for (116.34); `Gangrel Conspiracy` / `Dogs of War` canceling a passed `Veles'
  Hunt` bars further `Veles' Hunt` (122.69).

## 14. Minions and their states

- Unlocking: zero-consequence self-unlocks (`Rutor's Hand`, `Valerie Diaz`,
  `Sword of the Archangel`) are not offered while unlocked (48.7); `Children of
  Osiris` stacks redundantly like Infernal (131.1).
- Sect overrides: `Field Training` and `The Red Question` (`"is considered
  Anarch"`) are temporary overrides (104.3, `advanced rules §5.9.1`).
- Blood Brothers: `New Blood`/`Angelo` circle-of-one simplification (68.1);
  `Jerry`/`Redistribution` move one pair at a time (68.10).
- Laibon: `Orun`/`Aye` over capacity let controller pick which burns first
  (109.2); `Aye` counts strike and directed/burn-card action burns (109.6).

### 14.5 Allies

Allies have life, not blood; `"burn n blood"` on a card's host burns life on an
ally, but blood costs on abilities stay unpayable by allies (73.5, `advanced
rules §5.5.1`). `Cursed Abattoir` counts burned zombie allies and retainers
(55.6).

### 14.12 The Imbued

Mortal allies (`MinionKind::Imbued`, no vampire traits); `Ambulance`'s burn is
its own action (121.3).

## 15. Vampires' printed text

Every vampire definition in `cards/vampires/` carries all printed text (13.1).
Printed abilities without `"if ready"` work in torpor (`LSJ 20011022`).

## 16. Cards in play

- `"Put this card on …"` moves the card itself into play (47.1); optional
  self-beneficial placements (`Fever Pitch`, `Pillars Fall`, `Cursed Abattoir`)
  stay legal choices that scripted bots may take unasked (53.5, 55.6).
- `Monocle of Clarity`'s question is unmodeled (68.11); hidden choices on cards
  in play (`Betrayer`) use `Modifier::ChosenHidden` (125.4).
- `Camarilla Vitae Slave` lasts until next master phase as printed (76.24);
  `Houngan` moved to another's Samedi stays its player's (113.99, open); `Shell
  Break` becoming a wraith retainer is moved, not brought into play (125.50,
  open).

## 17. Control and ownership

- Minion cards on a minion follow the minion's controller; master cards stay
  their player's unless stolen (`LSJ 19990709`, `PIB 20121028`, `advanced rules
  §1.12.2, §6.6.3`). `Shepherd's Innocence [ANI]` keeps stolen hosted
  non-equip/non-retainer cards attached with `controller_override` (131.3).
- `Sound of a Breaking Oath [AUS][DOM]` is playable by the stolen minion before
  control changes, and its replacement burn is not caused by the acting minion
  (129.16).

## 18. Contests, uniqueness, titles

### 18.4 Titles

- Two vampires controlled by the same Methuselah contest a unique title (3.1;
  same-controller bar covers cards only). `Saulot's Guiding Wisdom` contests as
  a title paid in blood (19.1, open for RD).
- `Praxis Solomon` ignores a contested card whose rivals all left play (128.99,
  open for RD).

### 18.5 The two-player variant

Two-seat games (`Format::TwoPlayer`) use the VEKN 2-player variant: crypt cards
contest in play (1 pool), same-vampire titles uncontested, 3 then 4 transfers,
40–60 allowed library (91.1).

## 19. Replacement, hand, draws, searches, stored cards

### 19.4 Searches and stored cards

Library and crypt searches are not offered when the zone is empty (122.213,
`advanced rules §1.6.5`; crypt-top draws like `Clotho's Gift` stay offered per
`LSJ 20060620`).

## 20. Events and Gehenna

One event per discard phase, once per game table-wide (`advanced rules §6.8`);
mandatory phase effects apply in the phase played (D10).

## 21. Pool, ousting, victory points

- Ousting happens as part of the effect reducing pool to 0 (`ANK 20220210`),
  with `Life Boon`/`Extremis Boon` asked right before (engine limit: atomic
  multi-step effects finish before a held Boon is asked, 118.4).
- Game end and withdrawal follow VEKN Tournament Rules: win requires ≥ 2 VP and
  strict majority; withdrawal scores 0.5 VP (90.9).

## 22. Engine modeling (see docs/engine.md)

Intentional engine UX/modeling boundaries (not VTES rules changes): `17.4`
(legal no-ops offered), `48.4` (`Slam [POT]` maneuver-only), `48.6` (no
unchanged failed block retry), `48.7` (zero-effect self-unlock pruning), `49.6`
(`Enkil Cog` non-own-turn/legal-action pruning), `53.5`/`55.6` (bot auto-take
options), `59.10` (`Lodin` aggravated-first), `68.1` (`New Blood` circle-of-one
scope), `68.11` (`Monocle of Clarity`), `73.8` (engine offers futile blocks,
bots mask), `81.1` (diablerie Discipline search first), `118.4` (`Life Boon`
mid-effect limit), `122.215` (`Spiritual Guidance`/`Reality Mirror` ash-heap
playability gate).

## 23. Active overrides and open Rules Director questions

- **Owner overrides aligned with current card text / `advanced-rules`:**
  `62.21` (`CrimethInc.` direct hand plays), `76.24` (`Camarilla Vitae Slave`
  master-phase duration over `LSJ 19970224`), `104.3` (`Field Training`/`The
  Red Question` temporary override over KRCG `LSJ 20100811`), `132.3`
  (`Champion`/`Ensconced` + blocked-only continuations over `LSJ 20070214-2`).
- **Open for the Rules Director (`WATCH.md` / `../vtes-advanced-rules`):**
  `19.1` (`Saulot's Guiding Wisdom` pool vs. blood contest), `113.99`
  (`Houngan` controller after move), `116.44` (`Haymaker` plain `"inflicts"`),
  `125.50` (`Carmine Giovanni` + `Shell Break`), `125.91` (`Grasp of the Python
  [SER]` dodged), `128.1` (non-`Lorenzo` cards on `ANK 20220529`), `128.99`
  (`Praxis Solomon` with rivals gone), `131.6` (`Obsession` on already-unlocked
  bearer).

## 25. Index of rules-qa items

Every kept `docs/rules-qa.md` item, by batch, with the digest sections citing
it (104 items, Batches 2–132). Derived by `python3 scripts/digest_index.py`;
`--check` fails on a stale index, an uncited item, or any dangling `rules-qa`
citation in the repository.

- **2** — 2.2 §5; 2.3 §5; 2.4 §5; 2.5 §5,§12
- **3** — 3.1 §18.4; 3.2 §2,§9.2; 3.7 §5,§6
- **6** — 6.6 §2,§4.4
- **7** — 7.9 §5
- **13** — 13.1 §15
- **16** — 16.1 §2,§4.4
- **17** — 17.4 §2,§22
- **19** — 19.1 §18.4,§23
- **20** — 20.1 §2,§3.4,§8
- **21** — 21.1 §2,§12
- **25** — 25.2 §4.5
- **29** — 29.8 §12
- **32** — 32.7 §2,§4.4
- **47** — 47.1 §2,§16
- **48** — 48.3 §9; 48.4 §12,§22; 48.6 §9,§22; 48.7 §2,§14,§22; 48.8
  §2,§10.2,§11
- **49** — 49.5 §2,§4.4; 49.6 §6,§22; 49.7 §6
- **53** — 53.5 §16,§22
- **55** — 55.6 §14.5,§16,§22
- **59** — 59.10 §12.7,§22
- **62** — 62.1 §12; 62.21 §3.12,§23
- **67** — 67.4 §7
- **68** — 68.1 §14,§22; 68.10 §2,§14; 68.11 §16,§22; 68.12 §7
- **70** — 70.17 §2,§7
- **73** — 73.5 §14.5; 73.8 §9,§22
- **76** — 76.24 §16,§23
- **79** — 79.1 §2,§4.4; 79.2 §2; 79.3 §2,§4.4
- **81** — 81.1 §11,§22
- **82** — 82.1 §9
- **88** — 88.4 §11
- **89** — 89.1 §3.1,§11.2
- **90** — 90.9 §21
- **91** — 91.1 §18.5
- **96** — 96.4 §5
- **104** — 104.3 §14,§23
- **109** — 109.2 §14; 109.6 §14
- **110** — 110.1 §3.22,§5
- **112** — 112.21 §3.15
- **113** — 113.60 §12.7; 113.99 §16,§23; 113.155 §12.7
- **115** — 115.7 §3.18,§7
- **116** — 116.34 §13; 116.44 §3.20,§12.7,§23; 116.138 §3.20,§12.7
- **117** — 117.3 §3.2,§10.2
- **118** — 118.4 §21,§22
- **121** — 121.3 §8,§14.12; 121.75 §8; 121.127 §12; 121.161 §2,§12
- **122** — 122.69 §13; 122.78 §11.1; 122.85 §7; 122.96 §12.7; 122.213
  §2,§19.4; 122.215 §2,§7,§22
- **124** — 124.42 §3.4; 124.89 §12; 124.122 §3.17; 124.218 §8; 124.235 §12
- **125** — 125.1 §13; 125.4 §16; 125.50 §3.7,§16,§23; 125.91 §12.10,§23
- **126** — 126.164 §11
- **127** — 127.9 §2; 127.97 §9; 127.236 §3.17
- **128** — 128.1 §12,§23; 128.99 §18.4,§23
- **129** — 129.1 §3.6; 129.16 §17
- **131** — 131.1 §14; 131.2 §11; 131.3 §17; 131.4 §2; 131.5 §7; 131.6
  §6,§23; 131.7 §12; 131.8 §3.12; 131.10 §10.2
- **132** — 132.1 §10.4; 132.2 §10.4; 132.3 §10.4,§23
