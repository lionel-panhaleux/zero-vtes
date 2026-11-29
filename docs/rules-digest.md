# Rules digest — the settled readings by mechanism

The owner's settled readings of the VTES rules (the owner is a VEKN judge),
organized by mechanism, over `docs/rules-qa.md`. rules-qa is the append-only
log of the rulings, in the order the questions were asked, cited by code as
`rules-qa N.M`; this digest states each settled reading once, where an
implementer looks it up, and cites its sources. It states rules — how the
game works — not how the engine models them (`docs/engine.md` has that).

It is what an implementer reads before designing a card, what a second
reader uses to read a card independently of the code, and the seed of an
"advanced rules for AI" document and of a judge bot.

## 1. How to use

Before designing a card, read §2 (the default readings), then the §3 entries
and the mechanism sections the card touches (a bleed modifier: §8, §9, §10,
§11.1; a combat card: §12; a location with a lock: §5, §16). Each reading
cites its sources; for more, look next at the rules-qa item (its full
wording, the card examples), the card's KRCG rulings (`data/rulings-v5.csv`,
one row per ruling, with its test), and the advanced rules section (the
judge-level synthesis of the ~2,600 KRCG rulings, the source for effect
semantics; this digest points to it rather than restating it). A reading no
source here settles is implemented and recorded as a question in a new
rules-qa batch; once the owner answers, its line lands here too.
Readings implemented but not yet confirmed by the owner are listed in §24.1;
the disagreements found between sources, in §23.

Citation conventions:

- `31.2` (bare, in parentheses or prose): rules-qa item 31.2. Every rules-qa
  item is reachable from the index (§25).
- `§8.3`: a section of this digest.
- `advanced rules §3.2.1`: `../vtes-advanced-rules/docs/advanced-rules.md`;
  its owner adjudications (`.claude/references/owner-rulings.md` there) are
  cited by their advanced rules § (§1.6, §1.8.2, §3.2, §4.5).
- `[LSJ 19980302]`, `ANK 20200905`, `RTR …`, `PIB …`, `TOM …`: KRCG ruling
  references, as in KRCG and the ledger.
- `rulebook "X"`: the 2024 rulebook's section X (the `vtes` skill's
  `references/rules/rulebook.md`).
- "owner (date)": an owner correction or answer, as recorded in rules-qa.

Precedence: a Rules Director ruling over the owner's reading (owner, 2026-11-11:
"Ankha's ruling is right and is a Rules Director ruling, it supersedes my
rules-qa"; §23.7); otherwise the owner's latest word (rules-qa, newest item
first) settles a reading, over a KRCG paraphrase when they differ (each case
listed in §23); an item revised later is indexed to the section stating the
current reading. A card's own text overrides every default here ("even if … not
yet needed", "cannot be canceled", "requirements and cost apply as normal").

Card names are as printed; Disciplines in brackets (`[pot]` inferior,
`[POT]` superior); clan names in their V5 forms (Banu Haqim for Assamite,
Ministry for Follower of Set: 70.2, 69.14, 71.11).

## 2. Default readings — apply before asking

The patterns first readings got wrong repeatedly, each corrected by the
owner (rules-qa "Default readings", extended by the later batches). Apply
them to every new card; only a ruling or the card's own text overrides them.
Cited as D1–D34.

**D1. Choices are made at declaration.** Whatever a card or ability names or
chooses — a target, an ally to fetch, a retainer and where it goes, an
amount, who pays — is chosen as it is played, used, or as the action is
announced; never at resolution (31.2, 32.12, 38.1, 41.6, 41.7, 48.8). A
master card's choices are its terms, made as it is played (The Rack's
vampire, Toreador Grand Ball's two Toreadors, Priority Contract's
Assamite); a card in play chooses as its effect is used (Chantry's blood
payer, Anarch Troublemaker's two vampires — a locked one allowed —,
Garibaldi-Meucci Museum's two cards) (28.5). Only a
random or searched result, and what the card says is chosen later ("chosen
at resolution": François Villon's 1 or 2, 62.4; Sakhar's and Dominica's
search, 17.1; Split the Veil's ally as the last counter burns, 32.11), is
known at resolution — and the choices inside the effect, or worded on its
success: Break the Bonds' lock and The Platinum Protocol's counter "if the
bleed is successful" (25.6), Redistribution's and Gird Minions' moves (68.10,
69.4), Third Tradition: Progeny's blood (70.18) (advanced rules §1.1.1,
§3.4.2). Numeric terms are announced with the card (3.5); a referendum's
terms after the action succeeds (3.5, §13.1). At resolution the choices are
re-checked: gone or illegal → the action is successful with no effect (a
fizzle, §10.2).

**D2. A played card is played, however it came.** A card played from a
search, from the ash heap, by Contraband, Piper, Vast Wealth, Spiritual
Guidance, The Erciyes Fragments…, or put in play by another card, is played
— not "the normal way", but played: cost reductions apply, limits on the
card and "cannot play" bans apply, it counts for "only one … each turn / per
game" (36.5, 38.5, 40.10, 41.13, 38.7, 119.2). A card another card brings in
opens no as-played window, and that card played it, not a minion: an effect
keyed to a minion playing a card does not see it (119.1; ANK 20201229). An
effect that says *put in play* only bypasses requirements and cost; "equip",
"recruit", "employ" keep them (advanced rules §1.6.3, §1.8.2). Exceptions
are the reductions whose own text needs the card played normally through an
action (Charisma's "recruit ally actions", 36.5, 62.13, 63.9).

**D3. A cost may be paid even if paying burns or ousts the payer**, as long as
the payer has it: an ally pays its last life and burns, its attempt or effect
then failing — a block attempt so paid fails, a combat it is in ends (41.4,
42.2, 60.13, ANK 20180928-1) — and a Methuselah pays their last pool and is
ousted (38.5, 33.2, 36.3, 58.4, 71.2; an action's cost at resolution: with its
effect, 45.1, 125.12). An ally's last life paid as its own action's cost
leaves the action resolving in full, then it burns (LSJ 20080512, advanced
rules §5.5.3; 88.3). A payment the payer does not have is not offered. Burning
one's last pool to cancel True Love's Face is offered too (101.3, revising
18.2).

**D4. Limits and caps read on the words they qualify**, no further: "not to
exceed their starting life" caps allies only; "once each round" is one use
for one strike or damaging effect; "only one Hive Mind at [san] each turn"
counts [san] plays only; copies of Protected Resources do not lower its cap
(38.8, 41.8, 68.14, 70.8).

**D5. Properties are the card's, never assumed.** Not every vampire is unique:
created vampires (Embrace, Childe of the Revolution, Waters of Duat) and cards
printed "Non-unique." (Valkyrie) are not (41.5, 58.5). A minion card on a
minion is controlled by the minion's controller; a master card on a minion
stays its player's unless stolen (7.5, 38.4; a stolen master Discipline card
its taker's Methuselah's, corrected 2026-11-19, Batch 125: 125.18). Anathema,
a political action, is a minion card: it stays on its vampire when its player
is ousted (PIB 20121028), no exception (90.10). A card that is not unique
never contests (44.10).

**D6. Choosing in a referendum's terms is never targeting** (38.6, 35.1).
Choosing a vampire as a master card is played *is* targeting (35.1, §3.5).

**D7. "During X, … can …" is once per X** (per copy, per vampire): "during
your turn" once a turn, "during your minion phase" once in it, "during an
action / a bleed / a referendum" once in it — never repeatable while payable
(6.6, 15.1, 15.2, 42.3, 42.9, 58.7, 60.6, 51.2). "During" always means once
(79.1: Eyes of the Wild, Nergal ADV corrected; Marciana's grant, 79.2); the
word decides: an ability without it is as often as paid (Maris Streck,
79.3). Two "during" clauses of one card are each once in the same span
(Descent into Darkness's blood and return, 79.4). Read "during" in every
ability's wording before choosing its limit; `tests/lint.rs`
(`during_abilities_are_once`) checks the definitions. A "during" phase
window is any time in that phase, inside actions and combats too (26.5). The
advanced rules read no limit into "during" (advanced rules §1.2.1, §1.5.4);
the owner's reading governs (§23).

**D8. "After X, … can …" is once after X** (per copy, per vampire): "after a
successful bleed / an action / a referendum passes" once after it, unless a
cost or condition already limits it (lock this card, must be locked)
(16.1; Gostoso, Forward Momentum, owner 2026-10-09).

**D9. "Use a master phase action to …" is not a "during your master phase"
ability**: usable as often as master phase actions are spent (36.4).

**D10. A mandatory phase effect applies in the phase its card is played
in.** "During your / each Methuselah's X phase, …" on a card entering play
during an X phase is due in that very phase, ordered among the phase's other
mandatory effects by the player — not first in the next X phase. Phase dues
are read live, never snapshotted as the phase begins (33.1, 60.22, 40.5,
57.5, 57.6).

**D11. Card text addresses its controller.** "You", "your" are the card's
controller (32.7, 49.5, 73.7): Open War's pool goes to its controller;
Zizi's "your ready region" is her controller's. Designating another player
needs that addressing; an unaddressed "a vampire", "each Ravnos", "Toreador
get …", "any other controlled Sabbat vampire" is any Methuselah's (49.5,
28.2, 33.3, 53.7, 69.2, 70.2, 77.6). A name with
no region ("while /Ludmijla Rakoczy/ is ready", "unless Brunhilde is ready")
is any Methuselah's copy (73.7, 58.5). In an action card, "you" is the
acting Methuselah (25.5).

**D12. Ⓓ is only a reminder.** Printed or not, an action aimed at another
Methuselah or what they control is directed at them; one aimed at one's own
minion or card is undirected (20.1, 17.4, 17.2; §3.4); never a steal of a
card in play: one cannot steal one from oneself (90.4; Chameleon excepted,
blood steals untouched, 71.13).

**D13. Conditions are read live, never snapshotted**, even when no pool card
could change them yet (18.4, 13.2, 19.3, 39.5, 32.4): as the effect applies,
each time it applies. During an action, the action's own requirements are
checked continuously: a requirement lapsing mid-action fizzles it; a card
already in play stays when its requirement lapses (advanced rules §1.6.1).
The few fixed amounts are the card's words (Night Terrors' fixed -X, RTR
20030519; Visions of Zapathasura's reduction, 23.5).

**D14. Legal no-op plays stay offered.** A play that does nothing is legal
and offered (cycling a card is a real purpose): a hand strike at long range,
a dodge with no strike to dodge, an unlock of an unlocked vampire, a steal
from an empty vampire, X = 0, a counter burn for votes one cannot cast, a
block attempt that cannot reach the stealth (4.3, 17.4, 25.5, 57.10, 63.15,
68.5, 73.3, 73.4, 73.8). Only what a rule or the card
forbids is barred: prevention with no damage to prevent, stealth or
intercept not needed (3.2, advanced rules §1.6.5, §3.2.1, §4.5.1), a card
naming an object there is none of (advanced rules §1.6.5: Lenelle with an
empty ash heap, 17.1; The Sargon Fragment, 60.17; Bolesław Gutowski with an
empty crypt, 78.20; every library or crypt search with that zone empty,
122.213), card limits — and an action sure to aim at an illegal target (17.4).
An ability or granted action with nothing to act on is still a legal no-op
(73.3, 73.4). An engine exception, not a rule: an ability whose only effect
unlocks its own unlocked minion is not offered (48.7, §22).

**D15. Stealth and intercept only when needed.** Gaining stealth is legal
only while a block attempt is pending with intercept ≥ stealth; intercept
only while stealth exceeds it; a play once it is no longer needed is
illegal (3.2). Need is a threshold, not a cap: once needed, a play may give
more than needed (advanced rules §3.2.1, Angelica, LSJ 20010111; 88.7).
Exceptions are the card's words ("even if …
not yet needed") and standing bonuses of cards in play (Loup, a Repulsion
on the vampire) (3.2, 51.7). Reducing the opposing value is legal even to
no effect (on zero or negative stealth, LSJ 20021211, 48.1), and needs no
block attempt nor any need: any time during the action before resolution
(LSJ 20020612; 1.3, 15.2, 66.1 as corrected: owner, 2026-11-11). A
gift of intercept "to a minion" (London Evening Star, Masika) goes to a
minion attempting to block that needs it (77.20). §9.2.

**D16. An ally playing cards "as a vampire" is one only for the card it so
plays** (73.6): Spectral Servitor, Herald of Topheth, Infernal Servitor are
Independent vampires of their granted capacity for the cards they play; no
other card or rule sees them as vampires (Powerbase: Munich's "Independent
vampires can burn this location" is never theirs). A card saying "this
vampire" gives an ally nothing (60.17, 63.5, 71.14) but one playing that
card as a vampire (121.179); a card it so plays that sends it to torpor
burns it (Day Operation by Bima, LSJ 20060409's reversal, 116.31 corrected,
124.31).

**D17. A card hunt is a hunt.** An action a card makes a hunt (Loki's Gift,
Psychophagia, Abactor, Week of Nightmares' Ravnos hunt) is a hunt for every
effect reading one; but "the usual +1 stealth" is the rulebook hunt's own:
a card hunt has the card's stealth (72.1–72.5, 32.13). §3.1.

**D18. A card's type follows how it is played.** A dual Action Modifier /
Reaction card is a modifier when the acting minion plays it, a reaction when
another plays it (52.2, 70.17, 71.24); a card of several types counts as the
type it is played as (62.2: Rapid Change's [PRO] strike is a combat card,
its [pro] stealth is not). §3.8.

**D19. "Targets both" directs the action at both.** An action aimed at two
minions of two Methuselahs is directed at both, and both may block (71.21;
Shadow Cast's set of Methuselahs, 24.5).

**D20. A cost is not an effect.** A card's "burn n blood" effect is not its
cost: cost reductions do not touch it (62.2, 63.5; Graverobbing, Second
Tradition: Domain, Deep Ecology, Stygian Shroud, ANK 20210226), and the card
is not played without that blood beyond its cost as paid, surcharges
included (77.8). A gift is
not a cost (45.3). An action's costs are paid as it resolves, never at
announcement (3.6, 42.1, 54.4, 55.3, 52.10); burning the card that grants an
action as the action is declared is not a cost (54.4). §7.3.

**D21. "Put this card on …" puts the card itself in play**, out of the ash
heap it reached as it resolved — never an effect-only stand-in (47.1, 46.4,
revising 21.1). §16.5.

**D22. Additional strikes come only after the first strike exchange**, both
combatants still ready, one card at a time (47.2, 48.2, overriding 4.4).
§12.9.

**D23. A strike is at close range unless it says otherwise** (21.1, 26.6,
38.4, 62.19, 71.23); its "put this card on the opposing minion" happens only
if it lands (21.1).

**D24. Stealth and intercept have no floor**: they go negative (48.1).

**D25. A printed ability with no "if ready" works in torpor**; one printed
"while ready" does not (13.2, 15.2, 16.4, 58.8, 71.8, 62.3). A torpid
vampire still casts no votes (15.2, 58.8).

**D26. The same action modifier or reaction is played once per action** by a
minion, by name, whatever the level, a canceled play counted, the
referendum included (46.1).

**D27. "Only one … each turn / in a game" counts every Methuselah's play,
a canceled one included** (28.8, 44.10, 52.3, 60.16, 70.10, 71.16; Ashur
Tablets). Each event is once a game across the table (40.1).

**D28. "A minion you control" includes torpid minions and the actor
itself** unless the card says ready (17.1, 57.2, 28.6, 58.12, 50.5). Ready
is not unlocked (50.5): "a ready vampire" may be locked.

**D29. "Cards requiring a Discipline" are cards played using it** (the
played mode), not cards that merely print it (38.4, 42.5, 41.9, 62.2); but
"a card requiring Dominate" for a referendum ability counts any library card
whose disciplines include it (15.2), and "a card requiring a Discipline" for
a steal/burn counts any card printing a requirement (17.4). Read which:
played (a cost, a toll) or printed (a target). §3.12.

**D30. Younger and older are by capacity** (rulebook; 40.11, 41.14, 42.4,
63.4): equal is neither; the capacity in play, Discipline cards included,
unless the card compares a printed one (60.18).

**D31. Text naming the bearer's or player's trait reads the current
holder** (9.1, 12.5, 70.20): a non-Ravnos bearer of Treasured Samadji gets
neither bonus.

**D32. A card text "once each turn" on an in-play ability is once across the
turn, any of the turn's referendums or actions, one use for the card
whichever its mode** (62.32: Ferraille's votes for or against); "once each
combat" over every round of it (14.2); "once each round" once a round
(38.8).

**D33. An effect outlives its source.** What a card or ability started
(a grant "this turn", a lasting bonus) stays when the source leaves play:
"triggered effects do not disappear with their source" (owner, 74.2:
Lucinde, Alastor G7's grant).

**D34. A ruling older than the card's current text is read against it.** A
ruling dated before the card's latest text change (the KRCG or Primogen
"Changes" history) is checked against the current text; one the change
reverts is ignored (owner, 2026-11-20: "ruling has been reverted, ignore
it"; 127.9): Sleight of Hand no equip action (TOM 19960130 before the 2021
change; 127.195); Tomb of Rameses III's count (TOM 19960618, LSJ 19970814
before RTR 19990105's text; 127.215); Sargon's optional Edge (the 2023-03-06
change over KRCG's stale text; 127.183); Wave of Lethargy (ANK 20200408-1:
"Card text was changed in 2007, previous rulings do not apply"; 127.231).

## 3. What counts as X

Classification questions, where the owner's corrections cluster. Each entry:
the reading, its sources, the known edge cases. The mechanism sections
below rely on these and do not repeat them.

### 3.1 A hunt

- The rulebook hunt (+1 stealth, undirected, gains blood) and every action a
  card makes a hunt (Loki's Gift, Psychophagia, Abactor, Week of Nightmares'
  Ravnos hunt, Giovanni del Georgio's) are hunts for
  everything reading "hunt", "when hunting", "hunt actions" (72.1, LSJ
  20050720-2): Volo's and Kalyani's "-1 stealth when hunting", Abiku's +1,
  Sunset Strip, Unlicensed Taxicab, Hospital Food, Aaron's Feeding Razor,
  Ariadne's "+1 hunt" (72.1, 72.3, 72.4, 63.12, 63.16, 64.1, RTR 20030519).
- "Does not get the usual +1 stealth when hunting" (Zöe) removes the
  rulebook hunt's own +1; a card hunt has its card's stealth (72.2).
- "Other non-hunt actions cost an additional blood" (Black Annis) spares a
  card hunt (72.5).
- A vampire that must hunt may discharge it with a card hunt (Psychophagia,
  Abactor; 32.13, 63.2); under Week of Nightmares a Ravnos that must hunt
  must take the special hunt (28.8).
- "Did not hunt" (Thirst): a vampire that took a hunt action this turn
  hunted, blocked or not (40.2, LSJ 20050727).
- A hunt's action is successful unblocked, at capacity or diseased too (63.12,
  59.4). "Successfully hunts" (Adisa, Eddie Gaines, Restricted Vitae, Harvest
  Rites spent, Songs of the Distant Vitae, The Anarch Free Press) is a hunt
  getting its blood: at capacity, its blood drained off, yes; a diseased
  vampire's, which gets none, no (owner, 89.1, 89.26; 59.4); an action that is
  not a hunt, never. Abactor's "successful resolution" is that successful hunt,
  unblocked (63.2, LSJ 20090411, advanced rules §3.7.2; 17.3): at capacity its
  blood hunt is called, diseased not.
- "+n hunt" adds to every hunt of the vampire, non-standard ones too (64.1,
  RTR 20030519); a hunt taking blood from a target takes the bonus from it
  (53.8, RTR 20030519); "cannot gain blood by hunting" covers every hunt
  (59.4): a hunt stealing blood still takes it, to the blood bank (LSJ
  20010809-1).
- Hunting grounds are not hunts (§16.2).
- Round 34's cards: Amadeo +1 blood on every hunt of his, a card's hunt too,
  from its target (126.22).
- Round 35's cards: Blanche Hill unlocks after a successful hunt of hers as
  the action ends, this action's hunt only (127.49); Inbase Discotek,
  Frankfurt after any vampire's successful hunt, a card's too, a diseased hunt
  not successful (127.118).

### 3.2 Success, failure, fizzle, cancel (of an action)

- **Blocked**: a block succeeded; the action is not successful (53.6: a
  blocked bleed is "unsuccessful").
- **Successful**: unblocked and resolved, whatever its effect did; a
  **fizzle** is a successful action with no effect — its target gone, a cost
  unpayable at resolution, a requirement lapsed (3.6, 17.3, 17.4, 28.7, 42.6,
  43.1, advanced rules §3.4.1); what it pays: §10.2. After-resolution
  cards keyed to success apply (Freak Drive, 3.6; Aline Gädeke, 16.4;
  Hedonism's queued combat, 56.1; Infernal Servitor, 70.19; I am Legion's
  pool, 60.15), and so does the action's own "if successful" clause beside
  the lost effect (Tye Cooper's ash card, 78.38).
- **Failed**: ended unsuccessfully by an effect at or before resolution
  (Archon Investigation, Spying Mission [OBF], Obedience; 56.1, 56.2,
  88.10). Ended by Yawp Court's combat: successful with no effect, as a
  fizzle, nothing more played (88.1). A political action whose referendum fails is
  successful (§13): the failure is the referendum's.
- **Canceled**: an action card canceled as it is played is no action (no
  Waiting Game counter, 71.10, ANK 20210124); an action canceled as
  announced (Direct Intervention) did not resolve and may be retried (1.4);
  an action "canceled before resolution" (The Kiss of Ra) was taken (the
  optional action, Veil the Legions' count, ANK 20210124) but has no
  outcome, no after-resolution window and no NRA mark (64.4).
- **Ended as blocked**: Change of Target, Mirror Walk's [THA], a Fury's
  block — counted as blocked, no combat (23.1, 8.4, 60.21).
- A bleed is successful only for ≥ 1 pool (24.4); a bleed of 0 succeeded as
  an action (Freak Drive playable) but triggers nothing keyed to a
  successful bleed. A referendum "succeeds" when it passes (58.14).
- Every action has an after-resolution window, blocked or failed included,
  except one canceled before resolution (23.3, 5.8, 64.4); one ended
  (Change of Target, Yawp Court's combat) plays nothing there, its
  Daring the Dawn damage still taken (23.3, 88.1). §10.
- A fizzle counts as a successful action for Journal of Hrorsh's counter and
  Cheat the Fates [TEM]'s unlock (113.103, 113.66).
- Soul Feasting and Loki's Gift with their chosen wraith or vampire gone,
  Possession, Whispers from the Dead and Khazar's Diary with the named card
  gone, Resume the Coil with its vampire out of torpor: fizzles (121.147,
  121.118, 121.173, 121.80, 121.125).
- "Your prey" read as the action resolves (owner, 2026-11-19): a seat target
  chosen as the prey becomes the new prey after an oust: Precision's discard,
  Choir [MEL]'s and Harmony's burn, Malabranca's steal (121.120 corrected,
  124.42).
- "Unsuccessful" action: blocked or failed, ended as blocked included; a fizzle
  and a bleed of 0 are successful; a canceled action is neither (124.140, 53.6,
  24.4; LSJ 20010406, LSJ 20110419: "the canceled attempt is neither successful
  nor failed"): Donatien's "unsuccessful bleeding action" marked on the acting
  seat (126.11, 126.69).

### 3.3 A bleed; "a bleed against your prey"

- A bleed action is the rulebook bleed or an action card / granted action
  that is a bleed; "+1 stealth when bleeding" applies only during bleed
  actions (33.9).
- "Against your prey": the bleed's target as it resolves, after redirects —
  a bleed deflected to another Methuselah is not against your prey (50.3,
  52.4, 24.3); a bleed that ousted the prey still was against them (61.2).
- "The rulebook's limited bleed bonus" is the "(limited)" one; other "+1
  bleed" add on top (42.7, 30.5, 44.3).
- "The current bleed" is the base bleed with printed text, cards borne and
  layers, no action modifier (59.9).
- Round 32's cards: Frozen Object: [TEM] after a successful bleed of at least
  1 (124.91).
- Round 35's cards: Jorge De La Muerte's +1 bleed read against the target
  after redirects (127.127); Ublo-Satha's +1 bleed for a Brujah bleeding his
  controller, the target read as the bleed resolves (127.222).

### 3.4 A directed action, and at whom

- An action is directed at the Methuselah whose hand, library, crypt,
  uncontrolled region or controlled card (any card: stealing The Rack) it
  targets (17.2); at the controller of a minion it targets (20.1). An
  action directed at a card of a Methuselah's is directed at them (60.21).
- Aimed at one's own minion or card: undirected, whatever the icon (17.4,
  20.1, 32.5, 38.2, 59.3, 71.13). Actions targeting an ash heap are
  undirected (17.2). Exception: rushes need another Methuselah's minion
  (17.3, 27.2, 52.6).
- "Minions can … as a Ⓓ action" on a card in play (Creeping Sabotage):
  the controller's own minion takes it undirected, another's directed at
  the controller (6.8).
- Rescue and diablerie of another Methuselah's vampire are directed (16.4,
  41.5); a burn action on their card is directed (16.4).
- An action may be directed at several Methuselahs (24.5, 71.21: a second
  target makes both directed); Loki's Gift's bite is directed at the bitten
  vampire's Methuselah (68.17).
- "During directed / undirected actions" reads the action performed,
  whoever performs it (13.2). "Directed actions" for The Guardian's bar: every
  declaration aimed at another Methuselah, their minion or card (41.5).
- Petra Resonance is directed at every other Methuselah, any of whom may block
  it (116.134). A burn referendum on a card (Elysium: The Arboretum, Zoning
  Board, Tabriz Assembly) is undirected even by another's vampire: political
  actions always are (116.35, 116.93, 113.70). Kalila's stealth on an action at
  another's location, a locquipment too; none at her own (116.113).
- Picks of another Methuselah's minions direct the action at each of them:
  Bloodlust, Command the Legion, Condemn the Sins of the Father (every
  controller of a younger vampire of the clan), Chair of Hades, Chill of
  Oblivion, Edged Illusion, Fantasy World; Edged Illusion [CHI] at oneself
  undirected (121.14, 121.25, 121.28, 121.17, 121.22, 121.35, 121.44). Gramle
  naming a card another Methuselah controls in play stays undirected (owner)
  (121.59); Compel the Spirit undirected, its player's own ash heap (121.27).
- A "burn all X controlled by other Methuselahs" action is directed only at
  those controlling an X, read live; with none, undirected: Poison the Well of
  Life [QUI], as Wave of Insanity (LSJ 20080809-1) (121.116). Khazar's Diary's
  raise undirected whatever the ash heap, its counter on another's Diary
  directed (121.80); Nightmare Curse, Set's Curse, Shell Break and Temptation on
  one's own minion undirected (121.105, 121.138, 121.143, 121.162); Haqim's Law:
  Leadership undirected (121.64).
- Round 31's cards: Nostoket wounds a ready minion of his predator or prey
  (122.134).
- Round 33's cards: Incriminating Videotape's equip choosing a prey's minion
  is directed at the prey, 121.59's naming aside (125.107); Lifeless Tongues
  undirected, an ash heap pick (17.2) (125.124).
- The rulebook Red List hunt and an imbued's burn at another Methuselah's
  minion are directed actions, for every reader of the directed-action bars
  (The Guardian, Rabbat, slaves, Shadowed Eyes) and Daria's surcharge
  (125.15).
- Round 37: an action directed at a card is also a granted burn or steal of it
  ("Vampires can steal this location"), its target the card (PIB 20130107):
  Detect Authority, Ensconced, Consecration Rites, Salt of Thoth read it
  (129.3).

### 3.5 A target, a choice

- A target is what an action or card is aimed at as announced or played
  (D1). "Choosing is targeting" (LSJ 20031010): a master card's vampire chosen
  at play (Toreador Grand Ball, Priority Contract), the vampire a master
  card is played for (Piper), Archon Investigation's bleeding vampire
  (35.1).
- Choosing in a referendum's terms is never targeting (38.6, 35.1:
  Banishment can choose a Secure Haven vampire).
- Employ, recruit and equip cards target nothing (38.6).
- Targeting a card on a minion does not target the minion (17.4: Evan Klein
  does not flip).
- A choice made as an effect resolves is not a target of the action
  (Gilbert Duane's vampire, 44.5; Propaganda's minion is named at play,
  31.2).
- Esprit de Corps: "would target you (or a card you control)" — an action
  card picking your seat, minion or card, or a bleed against you; not a
  political action (terms are no target, D6), an employ or a recruit (no
  target); the played mode's Discipline (advanced rules §1.8.1); not a card
  played otherwise than from hand (RTR 20001020) (77.12).
- A seat target never names an ousted Methuselah (Curse of Nitocris's
  choice) (78.52).
- La Viuda Blanca's "draw up to 2": picked as the action resolves (0 to 2,
  D14), before the draw, as Dual Form's granted amount (113.23, 130.2).
- The World's a Canvas [dom]: the prey's uncontrolled slot is chosen at
  declaration (`Terms::PreySlot`, D1, LSJ 20040728), not offered when the prey
  has no uncontrolled cards (130.1, revising 107.22).
- Will-o'-the-Wisp's points and picks are chosen, so targets: a minion other
  Methuselahs' actions cannot target (Secure Haven) gets neither (121.174).
- Johann Matheson: XTC-Laced Blood choosing him targets him (121.74); Ecstasy
  and The Jones, naming no target, read as aimed at him and not offered against
  him (owner) (121.75).

### 3.6 A vampire; unique; a minion

- A vampire is a crypt card in play, or a created one (Childe of the
  Revolution, Embrace, Waters of Duat, Web of Knives Recruit, the Great
  Beast); created vampires are not unique (41.5, 28.1, 32.6, 69.6, 60.20).
- An ally playing "as a vampire" is a vampire only for the card it plays
  (D16, 73.6, 62.33).
- Unleash Hell's Fury is a minion only for its block attempt (a 9-capacity
  infernal vampire, 60.21).
- A vampire in an uncontrolled region is out of play and no minion (69.6,
  28.3, §14.6); so is one Descent into Darkness puts out of play, with its
  cards (78.46). Dual Form's card is a created non-unique vampire, its
  Disciplines fixed as it resolves, no title or trait copied (78.47);
  several of its set leaving the ready region at once, their controller
  keeps one, the others burned (96.1).
- "Werewolves you control" are allies of the Werewolf subtype (64.1);
  "animals (allies and retainers)" are those whose type line makes them
  animals (41.13); a "mage" or "demon" ally by its type line (41.8, 62.30,
  62.31).
- A minion card is any library card but a master or an event (60.3).
- Mortals by type line: an imbued is a mortal ally, a Ghouled ally is not (the
  subtype Ghouled replaces); The Ailing Spirit's mortals and mages likewise
  (113.129, 113.45).
- Abomination is a unique created vampire: a Methuselah's second not offered,
  two Methuselahs' contesting (owner) (116.2); a created vampire is a library
  card in the ash heap, a vampire when banished, burned when sent to the crypt
  (116.1, 116.12).
- A card raised to represent an ally (Khazar's Diary's wraith) is nameless,
  contesting nothing (owner) (121.81); Spell of Life's mummies unique by name, a
  vampire in the ash heap once burned (121.148, 121.118).
- Round 32's cards: Emergency Rations' mortal: an ally or retainer labeled
  mortal, or an imbued; a ghoul no (87.8) (124.75); Aiyana, The Wolfcatcher:
  any Methuselah's (Aiyana) (124.4).

### 3.7 Played, put in play, moved, equipped

- Played: D2. Put in play: played, not in the normal fashion, with no
  requirement and no cost (D2, 119.1); Absimiliard's Army's ghoul is a
  nameless stand-in, no card played (40.10, 119.4).
- Recruited / employed: the normal action, requirements and cost; an ally
  a master card becomes, or a card another card puts in play, is not
  "recruited" (40.10, 44.4) — it may act the turn it enters (§14.7); Pack
  Alpha's retainer is paid and put in play, not employed (22.2).
- Moving equipment (a steal, the equip-from-another-minion action, a
  locquipment move) is not equipping: no requirement checked, nothing stored
  (17.4, 12.2, 38.7, 70.11); yet the take from another minion is "an equip
  action" (LSJ 20060222, ANK 20170326), as an equip from hand, Vast
  Wealth's or an action card equipping from the library (Magic of the
  Smith) are (78.28); Journal of Hrorsh gets no counter for it (113.103).
- "Comes into play under your control" from the uncontrolled region =
  influenced out (58.12, 34.7, 57.9).
- "Entered play since …", "entered your ready region during …": a move out
  of the uncontrolled region or a put in play then; a merge keeps the entry
  (70.3, 71.3).
- Summon History: X chosen as it is played, 0 or more (LSJ 20100314); the
  search at resolution, library and/or ash heap ([TEM]: crypt and/or ash
  heap), against the printed cost or capacity; the card is put in play,
  played though not in the normal fashion — no requirement, its own X cost
  0 (PIB 20111101); a vampire comes with no blood and may act this turn
  (LSJ 20100204) (77.3); a Flaming Candle is found whatever was played
  (LSJ 20060209), and so put in play is the game's one (119.2).
- NRA PAC's "an equip action" is Hag's Wrinkles' (78.28), one reading for
  both, Roderick Phillips March's and Carmen's too: an equip from hand,
  Vast Wealth's, the take from another minion, an action card or granted
  action equipping from the library (Magic of the Smith, Michael Harris,
  Dark Web Procurer) (80.44).
- A chosen steal or move never takes a unique card whose copy its player
  controls (not offered; a copy arriving mid-action: nothing taken); only a
  forced move (a weapon's transfer, Arcane Appraiser's own clause) burns the
  incoming copy (116.6, 116.74). The Becoming's Discipline cards are put, not
  played (116.12).
- Round 31's cards: Toy Chest Test burns a young Sabbat vampire put in play
  since last turn (122.197).
- Round 32's cards: New in Town: entered your ready region during (124.150);
  Static Virtue moves Aye and Orun in pairs, not played: no cost, requirements
  unread, a hand card replaced (124.220).
- Round 35's cards: Grasp the Ghostly a move, not an equip: no cost, the
  inferior version, its owner kept (127.104).

### 3.8 Action modifier, reaction, combat card

- An action modifier is played by the acting minion (some cards let other
  minions of the acting Methuselah: Cloak the Gathering); a reaction by
  another Methuselah's ready minion, unlocked or woken (1.3; rulebook
  "Reaction": 1.3's "anyone" is any other Methuselah). By its text, the
  acting Methuselah's other vampire may play Touch of Clarity (71.26, LSJ
  20090425).
- A dual card's type follows its player (D18): played by the acting
  minion, a modifier — outside combat, by the acting bearer (70.17); by
  another, a reaction (52.2, 71.24, PIB 20150924-2; 71.25: the vampire's
  own dual card is a modifier).
- "Non-action modifier cards" are every card not played as an action
  modifier (70.17). "A non-combat card" is a card that is not a combat card
  (71.26).
- A "strike card" is a card played in a strike mode, a dodge included
  (42.2); a "card played as a combat card" counts the type it is played as
  (62.2).
- A reflex is played by the vampire the frenzy card is played on, locked or
  not (64.8).
- "Action cards" are all the action card types: action, political action,
  ally, equipment, retainer (60.4).
- Army of Apparitions [chi], a reaction, another Methuselah's ready vampire,
  locked too, never torpid (121.6).
- Round 32's cards: Ancestor's Insight a reaction reducing a bleed or an
  action modifier adding one, by mode (124.10).
- Round 34's cards: Random Patterns' levels each their own card type, its -1
  intercept needing no need (126.154).
- A requirement on the card type reads the type the card was played as (D18,
  `played_as`): Iron Heart cancels only a card played as an action modifier, a
  dual card played as a reaction or in combat not; Shape Mastery [PRO],
  Ophidian Gaze and Touch of Clarity's "non-combat card" read it too (127.12,
  127.120).

### 3.9 Controller, owner

- The owner is the player whose deck the card came from; the controller
  plays and chooses for it (advanced rules §6.1).
- A minion card on a minion follows the minion's controller; a master card on
  a minion stays its player's unless stolen (7.5, 38.4, 31.5; a stolen master
  Discipline card its taker's Methuselah's, corrected 2026-11-19, Batch 125:
  125.18, 125.77).
- A burned card goes to its owner's ash heap, a vampire burned under
  another's control included (7.5, 31.6, 31.5).
- Corruption counters belong to the Methuselah who put them (25.1). A card
  stored on another's card stays its owner's (60.19, 67.1).
- "Owner's uncontrolled region" for a temporarily controlled vampire: the
  region of the Methuselah it would return to (27.7).
- Round 33's cards: a stolen master Discipline card is controlled by the
  taker's Methuselah (Absorb the Mind [MYT], Ethan Locke; 7.5 corrected)
  (125.18).
- Round 35's cards: Daemonic Possession reads the controller at the burn,
  whatever ash heap the minion lies in (127.68).

### 3.10 Ready, ready region, unlocked, torpor

- Ready = in the ready region (not torpor, not uncontrolled, not burned);
  ready is not unlocked (50.5): a ready vampire may be locked.
- "Not ready" = in torpor or burned (31.3); leaving the ready region by any
  route (torpor, burned, controller ousted) triggers "leaves the ready
  region" effects (59.6, 16.5, 33.7).
- "Your ready region" is the controller's (73.7).
- A combatant no longer ready (burned, going to torpor) plays end-of-round
  combat cards only, unless the card excludes it (Taste of Vitae, Disarm)
  (4.5); an acting minion burned (a blood hunt's diablerist) plays nothing
  more (78.50).

### 3.11 "You", "your", unaddressed text

D11; the per-card readings: 32.7, 49.5, 69.2, 71.7, 68.10, 70.2, 73.7.

### 3.12 Cards and actions "requiring X"

- "Cards requiring a Discipline" for a cost or toll: cards played using it
  (D29; 38.4 Enhanced Coagulant, Libertas; 42.5 Ragnar; 41.9 Roger's
  reduction; 60.5 Lord Tremere).
- "A card requiring Dominate" (referendum abilities): any library card
  whose disciplines include it, either-or and combos too (15.2).
- Card targets: "a card requiring a Discipline" = any library card printing
  a Discipline requirement (17.4 Aniel).
- "An action requiring a Gangrel / Hecata or Oblivion" (Keegan, Anja): an
  action card, a retainer or ally card, or a card in play's granted action
  requiring it — never a rulebook action (41.12).
- "An action requiring a Discipline" (Maxwell, Blessing of Chaos [DEM],
  Aggressive Corpse): an action card's mode requiring it, or an ability's
  action its user must have it for (Mary Johnson's steal requires Presence:
  123.1).
- "Actions requiring an Anarch" (CrimethInc., An Anarch Manifesto): the
  rulebook action to become Anarch; an action card requiring an Anarch or a
  baron or making a vampire Anarch, in any wording (Anarch Secession, Go
  Anarch: 125.9); a recruit, employ or equip of a card requiring an Anarch; an
  action a card in play grants Anarchs only — not a card another card fetches
  in the action (62.21, 71.14).
- "An ally requiring a Gangrel": printed with the Gangrel clan requirement
  (59.5). Cappadocian Crypt: an action whose card requires Hecata or
  Oblivion at the level played, or granted by a card requiring a Hecata
  (34.6).
- A Sabbat path icon is a requirement, as a clan icon (49.7).
- Paths followed: in its influence phase a Methuselah's Sabbat vampire
  following no path, ready or in torpor, burns 1 blood to follow one of the
  four (97.1), each once, no transfer spent (97.2); a created vampire too
  (97.4); the path told as a trait, its benefits a Sabbat vampire's (97.3).
- "If the referendum requires a titled vampire" reads any title requirement
  on the calling card or granted action (63.3).
- Tremere Convocation: every Methuselah's Tremere, +1 stealth on actions
  requiring Blood Sorcery; basic Blood Sorcery plays its combat cards at
  superior; its Ⓓ burn action at -1 stealth for a Malkavian (that clan)
  (80.33).
- [mal] and [str] are not Disciplines: nothing counting, listing, requiring or
  taxing Disciplines sees them; their cards are played through Maleficia's and
  Striga's level (owner, 113.1). Blood Tempering's and Shadowed Eyes'
  two-Discipline layouts are combos, both required (113.59, 113.138).
- Martinelli's Ring: "cards requiring" Dementation or Serpentis by printed
  requirement, any mode; "on themselves" bars only such a card targeting him or
  put on him (owner) (116.56, 116.57). A card Charming Lobby names keeps its
  requirements apart from the action's (116.24, 116.25).
- Round 31's cards: Infernal Familiar: a counter to play a missing Discipline at
  basic (122.84); with two grants able to pay (two Familiars, a Familiar and an
  Amulet of Temporal Perception), the player chooses which pays, copies alike
  asking nothing (owner) (122.85).
- Round 32's cards: Kduva's Mask taxes the reactions played using [aus], a
  dual card only as a reaction (124.127); Pool claim (re-checked each round):
  no action requiring Necromancy in the pool inflicts damage or burns blood
  (Chill of Oblivion, Compel the Spirit, Divine Sign, Ex Nihilo, Keystone
  Kine, Khazar's Diary, Soul Feasting, Whispers from the Dead, Shambling
  Hordes, Chair of Hades, Death Pact, Release of the Shackled Soul checked;
  round 36: Release burns an ally or retainer, no damage, no blood, 128.113);
  Gualtiero's action branch unbuilt until one does (124.102).
- Round 33's cards: Allonzo Montoya's +1 stealth on actions requiring [ser],
  123.1's notion (125.22); Anarch Secession and Go Anarch make a vampire
  Anarch for CrimethInc. (125.25); Mata Hari meets every clan and sect
  requirement of the card she plays (125.134); Maureen's pool after an action
  requiring Baali or [dai] (125.135).
- Round 35's cards: a location requiring a clan is one printing a clan
  requirement (Al-Ashrad, amber) (127.31); Andrea Giovanni's stealth on an
  action whose mode or grant requires [nec] (127.37).
- Round 36's cards: Dartmoor, England's stealth on an action whose played mode
  requires [ani] or [pro] (D29) (128.37); Meshenka's discount on cards played
  using [vic] (128.142).

### 3.13 Younger, older

By capacity (D30; rulebook): 40.11, 41.14, 42.4 (never an ally, never
Mithras himself), 63.4 (equal is not older; against an ally, neither),
60.18 (the burned vampire's capacity in game vs the drawn card's printed
one), 26.8 (younger than the acting vampire), 60.11, 60.13, 71.1.
- "Younger" than the reacting vampire, an acting ally always: Army of
  Apparitions [CHI], Lost in Translation; Fillip's than the vampire playing it;
  Hard Case's than the blocker (121.6, 121.89, 121.48, 121.65).
- Round 32's cards: Basilisk's Touch: younger than its player's vampire,
  checked at play (124.25).
- Round 34's cards: Terrell Harding steals from any younger vampire, torpid or
  empty too (126.184).
- Round 35's cards: Danny Larkshill's strength against a younger vampire,
  Delilah Monroe's intercept against an older one, read live (127.70); Amisa
  locks a vampire of capacity 8 or more, read live, torpid too (127.35);
  Khabar: Loyalty feeds an uncontrolled vampire younger than the actor, by its
  printed capacity, over capacity allowed (127.133).

### 3.14 A cost, an effect, a toll

- A card's cost is its printed blood or pool cost, modified (D20). A "burn
  n blood" in its effect is not (62.2, 63.5).
- An action's cost (rescue's 2 blood, become Anarch's, Daria's and
  Marcellus's +1, Ambrosio's +1 pool, The Red List's 1 blood, Eulogio's 1
  blood) is paid at resolution, offered only if payable as announced (3.6,
  42.1, 62.7, 69.8, 67.5, 55.3, 58.1).
- A block toll (Sergio Bueno, Mithras, Seeds of Terror, Tenebrous Form) is
  paid to attempt; an ally pays in life where the card allows (41.4, 53.2,
  69.12, 42.8).
- Cost alternatives and reductions: §7.3. A gift is not a cost (45.3).
- A burn of the host's "blood or life" is one effect: blood for a vampire,
  life for an ally; as an in-play ability's cost, "burn 1 blood" is a blood
  cost an ally never pays (73.5, advanced rules §5.5.1).
- A payment named as the card is played (the removal of two copies,
  Trochomancy's ash heap) is the play's price: not playable without it
  (59.1, 67.7).
- Round 32's cards: Art's Traumatic Essence [MEL] burns at each announcement
  and block attempt as an effect, not a toll: an empty vampire still acts
  (124.17).
- Round 35's cards: a burn that is a card's cost stays usable once the vampire
  its effect reaches is gone, for no effect: Baleful Doll, Distant Friend (LSJ
  20011105) (127.8).

### 3.15 A title; titled

- Titles: printed, granted by a title card, or "n votes (titled)" (a title
  of its own, not unique, never contested, removable: 58.3). Primogen is a
  title (13.2). The +1 vote of Ephor is no title (59.13).
- "Titled" reads the effective title: a contested or yielded title, or an
  off-sect one, does not count (13.2, 59.7, 59.11, 59.19).
- "Non-Anarch titles" (Fee Stake) are every title but baron (32.9).
- Black Hand is a trait, not a title nor a sect: printed, or gained in play
  (Mateusz Kazimirski), kept through a sect change (LSJ 20070322, ANK
  20180807). Seraph is one too, not a title (78.1).
- A contract is any card whose type line says so (Priority Contract,
  Clandestine Contract): The Black Throne pays for each (74.12).
- A justicar requirement met by Karl Schrekt makes him Camarilla for that
  card (Closed Session: he votes), never "a titled Camarilla vampire", nor
  an ability's justicar (Theo Bell) (59.14).
- A title card replaces a printed title for good (19.2).
- Two vampires of one Methuselah claiming the same unique title contest it,
  chosen or forced: a title card on one's own vampire or passed by another
  Methuselah, a prince chosen (Zane), a title stolen (Valerius), a titled
  vampire taken or influenced out (3.1; owner, 2026-11-11: the self-contest
  bar is for cards only, superseding 76.2, 76.3, 100.1, 100.2, 100.4).
- Shakar: the Hunt: the contract's combat against another Methuselah's
  minion only (17.3); "every Black Hand vampire is considered chosen" read
  live by every contract reader, The Khabar: Honor and Provision of the
  Silsila (121.79; corrected round 30, no longer inert); Gerald FitzGerald's
  Black Hand kept through a sect change (LSJ 20070322), his Seraph read by
  Tattoo Signal (78.30) (77.31).
- A title gained without a card by a vampire who cannot gain it (Persona Non
  Grata) is offered and a legal no-op: Horatio Ballard's referendum, Valerius's
  steal leaving the prince titled (116.67). Will of the Council's abilities need
  its bearer still a primogen (116.92).
- Haqim's Law: Judgment's "considered chosen" Banu Haqim are seen by every
  contract reader (121.63).
- Round 32's cards: Belonging Grants Protection: 'requires a ready magaji':
  the actor's effective title (124.30).
- Round 33's cards: Anarch Secession turns a city title into Baron of that
  city, Vlad Tepes's city made up or held in play (PIB 20150306), another
  title dormant (125.25); Count Germaine reads an effective title (125.56);
  Mata Hari titled in the sect she plays as (125.134).
- A vampire "becomes" a title holder when the title becomes effective for him:
  an uncontested gain, a title contest released to him, or every rival leaving
  the contest; a title taken contested fires nothing (owner, 2026-11-20; 76.3):
  Damaskenos; a released contested title card gives its title again (126.8,
  126.60, 126.61).
- Round 35's cards: Gustav Mallenhous reads the effective bishop or archbishop
  title, live (125.108) (127.106); Thrones Crumble the effective title, live
  (127.214); a contract is any card whose type line says so: Violation of
  Trust (113.149) (127.230).
- Round 36's cards: a merge is one of the ways a title becomes effective,
  entering the title's contest when another vampire claims it (128.2); Sela (G2)
  fires as her archbishop title becomes effective, never on one she held (LSJ
  20031117) (128.147); Vasantasena's untitled table and Sarah Brando's and
  Rigby's bishops read the effective title, live (128.150, 128.146, 128.143).

### 3.16 "The same action"

The NRA identity (1.4): card from hand = the card's name, per minion; card
in play = the copy; each action a card in play grants is its own (32.1);
rulebook actions by kind and target for card texts (23.2). §8.5.

### 3.17 Equipment, weapon, gun, vehicle, haven

- Weighted Walking Stick and Zip Gun in play are weapon equipment (22.4,
  64.10); a location is not equipment (17.4: a locquipment is a location).
- "Ranged weapons" are weapons with a ranged strike (64.2); a gun by its
  type line (Zip Gun: Kevlar Vest, 64.10); "non-weapon" excludes melee
  weapons (17.4).
- "Only one vehicle" / "only one haven": never a second, by any route
  (9.2, 17.4, 63.10, 70.20, 51.3).
- "A vampire can have only one X": a card put on it as played is not played by
  one that has one (Wall of Filth, 99.1); one put on after the play is played,
  a second not put on (Pillars Fall, Ritual Challenge, 99.2, 125.181; the
  sweep, 99.3).
- Put on (Alastor), not equipped: its layers, inferior, requirements
  ignored; nothing it does "as equipped", no lock (76.15).
- A minion barred from using equipment loses the Disciplines its equipment
  gives meanwhile (76.16); an action an equipment grants its bearer fizzles
  once the equipment left the actor (76.9).
- "Weapon, gun." on the type line is a gun (116.10, 116.11). "A haven" is a card
  labelled Haven (Brick Laying, Lynn Thompson) (116.18, 116.116).
- Round 32's cards: Kerrie: 'Ranged weapons' are weapons with a ranged strike
  (64.2) (124.128).
- Round 33's cards: Polaris Coach a haven and a vehicle, one haven a vampire
  (89.10) (125.165).
- A card saying it is a melee weapon, on its type line or in its text (Weighted
  Walking Stick, Cleave), is one for every reader, and no other is: Talbot's
  Chainsaw, a fixed-damage strike printing no "melee", is none, usable under
  Erosion (127.236): a strength, hand or close fixed-damage strike from one
  is a melee weapon strike (Bundi's prevention, Armor of Vitality, Silence of
  Death) and takes the melee weapon damage bonuses: Gas-Powered Chainsaw; Rowan
  Ring's torpor strike takes Baal's Bloody Talons and Strike at the True Flesh
  (126.6, 126.79, 126.167).
- Round 34's cards: Hawg a press each combat, the bearer read live, never a
  second vehicle (126.88).

### 3.18 Ash heap cards, card kinds

- "Cards in your ash heap" are all its cards, burned vampires included
  (42.7, 67.7).
- Library card kinds: 60.3 (minion card), 60.4 (action cards), 70.17, 71.26.
- An ally with no card (a token) costs 0 (71.2).
- Scarlet Lore's "minion card": any library card but a master or an event; Lord
  Ephraim's "action card": every action card type (113.132, 113.24).
- Round 32's cards: Emergency Rations: any ash heap, undirected (124.75);
  Resurrection takes a card burned from play since its player's last turn,
  named as played; put in play basic, unlocked; Charnas the Imp declined off
  its employer counts as burned from play (124.191).

### 3.19 A frenzy card "played on"

On the minion it targets, selects, chooses or affects; a card played on
one's own side of a combat has the opponent as the frenzied one (28.11,
LSJ 20051113, ANK 20220409): Terror Frenzy is played on the opposing
minion. Its strength bonus is a frenzy effect like the rest (70.16).
- Bloodlust's Frenzy is played on each chosen minion, not its actor: a
  frenzy-immune pick not offered, a frenzy-immune actor may still play it, the
  cancels "played on this vampire" read the picks (121.14).
- Round 32's cards: Devil-Channel: Back and Hands played on their own vampire
  (question 12; Feet, 109.11) (124.63).

### 3.20 Damage "successfully inflicted"; strike damage; environmental

- Successfully inflicted = landing after prevention (29.3); Weather
  Control's before-range damage is successfully inflicted and so the round's
  first (29.4).
- Damage from a gun strike is "damage from gun strikes"; gun damage not
  from its strike is not (10.3).
- Environmental and retainer damage is not the opposing minion's strike
  damage (21.3, 62.24, 59.10).
- "Damage X inflict(s)" is X's own damage, a strike or not (Pulled Fangs'
  1 damage), never environmental or a retainer's (74.6, Saulot). Pulled
  Fangs' damage is preventable, not strike damage (74.1).
- Prevention "from the opposing minion's strike" (Rego Motum, Opikun,
  Lodin) covers that strike's damage only, never environmental or effect
  damage beside it (Carrion Crows, Pulled Fangs: 74.1), and is not offered
  without strike damage pending (LSJ 20001114).
- "Inflicts (more) damage" counts the damage not dodged, prevented or
  not, immune to or not; a card's "(even if prevented)" is reminder text
  (Improvised Flamethrower, Weighted Walking Stick); so the Wooden Stake's
  tally (116.74); "successfully inflicted" (Pulled Fangs, Disarm, Target
  Vitals, Backstep, Street Cred, Chave de Braço) is the damage neither
  dodged, prevented nor ignored through an immunity, as an older card's
  "inflicts" an LSJ ruling reads so (Blade Clot, LSJ 20080820); Haymaker's
  plain "inflicts" is a reading open with the Rules Director (owner,
  2026-11-12) (116.44, 116.138, 116.9, 29.3). A Ghoul Retainer's weapon
  use is its environmental damage, through a dodge (owner) (116.41); a
  weapon's own damage on its bearer, Burst of Sunlight's on its striker,
  environmental (116.117, 116.22).
- Round 30: Cobra Fangs, Sympathetic Agony and the Target aims' clauses on
  damage successfully inflicted (121.24, 121.155, 121.158); Mayaparisatya's
  opposing weapons "inflict no damage": not inflicted, not an immunity, so
  Revelation of Wrath and Haymaker count none (121.95); Revelation of Wrath
  counts only the opposing minion's strikes on this vampire, prevented or immune
  counting, never its retainers' or environmental damage (owner) (121.133).
- Round 31's cards: Kraken's Kiss counts damage landed after prevention, from
  its play (122.97); Sunrise Service's aggravated damage sends a ready vampire
  to torpor (122.187).
- Round 32's cards: Legend of the Leopard's 1 damage out of combat,
  environmental, no prevention step (65.2) (124.134); Basilisk's Touch counts
  hand-strike damage neither dodged, prevented nor ignored by immunity
  (116.138), every hand strike of the round (124.25); Crawling Chamber [VIS]:
  environmental 1R in each press step, preventable, none once the combat ended
  (124.54); Spike-Thrower's hit on a vampire, successfully inflicted, skips
  its next unlock (124.215); Conscripted Statue: [vis]'s close-range damage
  environmental (124.52); Transfusion [THN] counts strike damage successfully
  inflicted over a combat (124.236).
- Round 34's cards: Lessons in the Steel after damage successfully inflicted on
  its vampire this round, any source, untimed after the round's damage; its
  press this round (126.112).
- Round 36's cards: Blood of Acid's damage environmental, equal to what the
  opposing strikes successfully inflict, after their preventions, preventable
  itself, landing at once (128.6); Twisting the Knife's point the minion's own,
  neither environmental nor the strike's, preventable alone, not aggravated with
  it (LSJ 20030104) (128.23); Body of Sun's damage on its striker environmental,
  through a dodge, the printed amount (128.8); Shade's damage the retainer's,
  through a dodge (128.81).

### 3.21 The acting minion, the opposing minion

The acting minion is the minion performing the action (a blocked action or
an unblocked rush); the other is the opposing minion, a "blocker" only if it
blocked (1.2). "Considered the acting minion" (Deep Song) moves the acting
side, not "this acting vampire" effects (27.5). A combat with no acting
minion: 1.2. §12.1.

### 3.22 A replacement

Every card the rules replace counts, whatever took it out of hand (played,
canceled, discarded, burned for a ballot, a delayed replacement coming due),
The Barrens' draw-up and Constant Revolution's refill included; a draw-up
after a hand size increase is not (8.3). §19.1.
- Charigger, The Axe beside another standing burn replacement (Byzar's own,
  Book of Going Forth by Night's): the acting Methuselah, or the one whose turn
  it is outside an action, chooses which applies (owner) (121.19).
- Lorenzo Detuono's replacement at Amaranth's moment, the first replacement
  averting the others; it takes an ally about to burn, and a vampire about to be
  burned (owner) (121.87, 121.88).
- Round 31's cards: Abandoning the Flesh removes a burning vampire; a diablerie
  unsuccessful (122.1); not offered while a standing replacement applies
  (Charigger's, Byzar's own, the Book's), which applies instead (owner) (122.2).
- Round 32's cards: Consume the Dead removes a burning minion or retainer
  during another Methuselah's action, never at a diablerie's or a blood hunt's
  burn, nor beside a standing replacement (124.53).
- Round 36's cards: Reform Body replaces a burn as a combat card or a reaction
  only, never outside an action or combat (LSJ 20041022), never a contest's burn
  (128.21); Guardian Ghoul replaces any burn of its controller's location by
  another Methuselah's card, an unpaid Conquest of Humanity (the event's
  player's card, not the chooser's: owner, 2026-11-28) and a location emptied
  of its last counter included (LSJ 20001121) (128.43).

## 4. Card text and how it reads

Judge-level reading of card text: advanced rules §1.1 (mandatory and
optional effects, "cannot"), §1.2 (wording templates), Appendix A (glossary
of wordings).

### 4.1 Addressing and scope

- "You" / "your" = the card's controller (D11; 32.7, 73.7). Open War's 4
  pool to its controller, not the Methuselah moving the fourth counter
  (32.7). Jerry's and Redistribution's "the Blood Brothers in this circle":
  its controller's (68.10). The Status Perfectus's "a blocking anarch",
  "another ready anarch": the player's (71.7). Maila's "a minion you
  control": any minion acting for her Methuselah, herself included (57.2).
- In an action's modifier or reaction text, "you" is its player; for
  Enchanting Gaze the acting Methuselah (25.5).
- Unaddressed text reaches every Methuselah's cards: Monastery of Shadows'
  +1 stealth to any vampire of capacity ≥ 8 (49.5); Club Illusion's
  Anarch, any Methuselah's, burns its own blood; Anarch Railroad, Fortune
  Teller Shop, Warsaw Station are locked by their controller for another
  Methuselah's acting minion (28.2); The Eldest Are Kholo's votes, Palla
  Grande's bleed (69.2); Victoria Ash's acting Banu Haqim (70.2);
  Terrifying Visage's "a ready vampire" (53.7); Charisma's ready vampire
  (33.3).
- A card does what it says: Vessel's "burn a card named Blood Doll (if
  any)" is any Blood Doll in play (6.7).

### 4.2 Periodicity: during, after, each, use an MPA

The principles are D7 (during), D8 (after), D9 (use an MPA), D32 (once each
turn / combat / round); advanced rules §1.2.1. The limit is per copy, per
vampire. The per-card readings sit with their mechanism; these state only a
limit:

- Once per action: Bowl of Convergence (9.6), Gathii (15.1), Abraham DuSable,
  Oskar Anasov, Gwenllian Arwyn, Larissa Moreira (15.2), Richard de Worde
  and Alicia Cortez "after" (16.1), Marchesa Liliana (42.3), Bone Shambler's
  two abilities (42.9), Camarilla Conclave (51.2), Under Siege (52.8),
  Victoria Ash G7 (70.2).
- Once per referendum: Aisha az-Zahra, Alexa Draper, Yewon Ong, Queen Anne
  (15.2), Fakir al Sidi (59.18).
- Once per phase: Blood Doll (master), Vessel (unlock) (6.6); Shilmulo
  Tarot's move (11.2); Fleshforge Chamber (37.1); Ravnos Cache (36.3); Nonu
  Dis (15.2, ANK 20220617); Mora (15.2); Luciano Carvalho (41.7); Gilbert
  Duane (44.5); Sri Sansa (41.8); Scout Youngwood (58.9); Illusory Resources
  (63.14); Powerbase: Barranquilla's unlock move (62.25); Jerry (68.10);
  The Status Perfectus's move (71.7); Venere Carboni (71.27); Owain Evans
  (62.11); Keith Moody (62.10); Giotto Verducci (71.18).
- Once per turn: Kalinda (15.2); The Medic (58.7); Lord Tremere (60.6,
  once in his minion phase); Alexandra (62.3); Ilonka (16.3); Aline Gädeke,
  whoever's turn (16.4); Alabástrom (16.6); British Museum per minion
  (35.3); Roger de Camden, Tommaso Sforza (41.9, 41.10); Maila (57.2);
  Giovanni del Georgio (59.1); Randall (59.8); Aksinya Daclau, once in each
  Methuselah's turn (59.16); Blackhorse Tanner (62.12); Nergal (60.7);
  Street Cred per vampire (60.11).
- Once per combat: Abaddon's, Saku Pihlajamäki's maneuver or press;
  Flávio Gonçalves', Phaibun's dodge (14.2); Righteous Blade's press per
  Blade (10.4); Gabriel Tremblay (57.3); Lodin (59.10); Hell-for-Leather
  per Anarch (44.1); Omaya (62.17); Nephandus's press (62.24); Ruins of
  Ceoris (62.27); Contagion's [DAI] strike (62.19); Jacob Fermor's press
  (64.1); Renegade Garou's maneuver (63.8); the Great Beast's prevention
  (60.20); Focus the Blood, one play per vampire (63.7).
- Once per round: Rowena (14.2); Valerie Diaz (38.8); Quick Meld's maneuver
  (59.2).
- Independent uses: Carfax Abbey's two picks are two once-per-phase uses,
  the second takeable without the first (7.4); Gregory Winter's two actions
  do not restrict each other (63.16, LSJ 20100909).
- "Use a master phase action to …": as often as MPAs are spent — Open War,
  Twilight Camp (36.4).
- Phase dues: D10.
- Asguresh: once each combat (D7), against a card played as a combat card
  (D18) by the minion opposing him; Thucimia: once each bleed action of hers
  (D7) (74.10).
- Once a span: Bruxa Branca once each turn, Eduardo once each
  referendum, Hope one use a bleed either way, Palavra Sagrada once each action
  (112.5, 112.11, 112.15, 112.52); Qadir al-Asmai once each game per Qadir
  (112.24).
- Once a span (Heirs to the Blood): Lydia, Veejay Vinod, Virginie, Sylvie
  Helgon, Hillanvale once each action; Serenna once in each Methuselah's turn;
  Matthew one master card a master phase; Silas once each discard phase; Myrna
  Goldman and Nahum Enosh once each unlock phase; Federico di Padua once each
  combat (113.26, 113.41, 113.36, 113.20, 113.33, 113.27, 113.34, 113.30,
  113.15).
- Round 32's cards: Recurring Contemplation once a turn across the table, a
  canceled play counted (124.185); Speak with Spirits [SPI] burns 1 blood once
  this action for +1 intercept, as Eyes of the Wild (79.1) (124.214).

### 4.3 Live reading and fixed amounts

- D13. Plain printed bonuses are read live while the vampire is in play,
  in torpor too (LSJ 20011022), not while contested (13.2). Vote grants
  from cards in play are read live: a vampire that already cast adds the
  vote to its cast (19.3). Raising the Portcullis is read live as the
  prey's vampires enter or leave torpor (39.5); Tier of Souls' "your prey"
  after an oust (32.4); Aire of Elation, Protection Racket, The Warrens
  (18.4).
- A limited bleed counts toward the limit only while its condition holds
  (Foreshadowing Destruction, 18.4).
- Fixed by the card's words: Night Terrors' -X (RTR 20030519, 18.4);
  Visions of Zapathasura's "reduce … to 0" is a reduction equal to the bleed
  as it resolves, later increases still counting (23.5).
- Fixed when the card says when: Cold War's title "as the terms are set"
  (52.5); Gerald Windham's titles "when votes are counted" (59.19); Justicar
  Retribution's bleed "as the referendum passes" (59.9).
- Read twice where the card is read twice: Malabranca's "if your prey has
  more pool" as announced and as resolved (70.21); Fiendish Tongue's clan as
  the bleed succeeds and again in the discard phase (54.5).
- Round 31's cards: Slave Auction holds a blood per Methuselah, fixed as played
  (122.180).
- Round 33's cards: per-count votes counted again to the tally, plain and
  title votes fixed at the cast (125.1, 125.224).
- Round 35's cards: copies of a card with no printed limit each apply their
  effect: two King of the Mountain [FOR] reflect a hand strike twice (126.41,
  LSJ 19970707) (127.18).

### 4.4 Requirements

- A requirement is checked as the card is played and, for an action,
  continuously until it resolves: lapsing mid-action, it fizzles (advanced
  rules §1.6.1, owner adjudication). A card already in play stays when its
  requirement lapses; a trait gained later reaches only what checks it
  continuously.
- "Only usable by / when …" restricts the play of a played card (actions,
  modifiers, reactions, combat cards) and the conferred ability of a
  permanent, which can still be put in play (advanced rules §1.6, owner
  adjudication; Seal of Veddartha, Agate Talisman LSJ 20030607).
- Text naming the bearer's clan or sect reads the current bearer (D31; 9.1:
  Treasured Samadji, Stolen Police Cruiser's "this Anarch", Shilmulo
  Tarot's "while this Ravnos is ready", 12.5; Zaire River Ferry's "this
  Lasombra", 70.20).
- A Sabbat path icon requires a vampire following that path: for a minion
  card, the one playing it; for a master card, a ready one its Methuselah
  controls — as a clan icon does. Path is read live (Black Chantry
  2025-06-12: one path at a time, benefits only while Sabbat; an
  influence-phase "burn 1 blood to follow a path" for a Sabbat vampire
  following none) (49.7).
- Meeting a requirement one lacks (advanced rules §1.6.4):
  - Abraham Mellon plays cards requiring a Tremere as one, only for the
    cards he plays, played normally (LSJ 20050119); not his Methuselah's
    master cards requiring a ready Tremere (41.1); his own minion cards
    requiring a Tremere since round 36: Outcast Mage (128.81).
  - Lady Scarlett Churchill: her Methuselah's cards requiring a Toreador
    count her as one to be played (Art Museum, Society Hunting Ground,
    Toreador Grand Ball's locked and second Toreador); the card's effects in
    play never do (41.2, ANK 20220816-2).
  - Karl Schrekt meets a justicar requirement on the cards he plays, never a
    master card's (Camarilla Conclave) nor an ability's (Theo Bell),
    whatever his sect, and is Camarilla for that card (his Closed Session
    leaves him a vote); only a list naming a justicar, so no longer
    Camarilla he cannot call Camarilla's Iron Fist (ANK 20250410) (59.14).
  - An ally playing as a vampire: D16.
- Mozambique Allure's "Requires a Laibon or non-titled vampire": a Laibon
  (titled or not) with a crypt card (LSJ 20070411-2), or a non-titled
  non-Laibon; becoming Laibon replaces the sect (69.14).
- A Seal or requirement on a moved card is not rechecked (17.4, 31.4).
- Vlad Tepes meets every sect and title requirement of the cards he plays or
  uses (ANK 20201028), the in-play effect of such a card too (PIB 20150306),
  never a Black Hand requirement (a trait, §3.15); each card reads the sect
  or title it lets him pass as, its referendum terms included (77.2).
- Philip van Vermeer IV plays as a Ventrue (Lady Scarlett's shape), never
  through Piper (104.16). Victor Gerard meets a Camarilla requirement, and
  a prince's while a baron, on the play and as its action resolves, never
  for the card's effects in play; no prince's votes (104.17); as Camarilla
  his baron's title is dormant: he is no "titled Camarilla vampire" (104.18).
- My Kin Against the World: a Laibon acting vampire may choose younger
  Laibon of any clan; Abombwe goes on a Laibon or a vampire with Protean —
  their Laibon clauses are live, Laibon being in the pool (77.34,
  corrected, amending 63.16).
- Printed Discipline requirements for a discard or a move: Aisling Sturbridge
  (G6), Kaiser, Academia de Campeões (112.3, 112.17, 112.33).
- Draeven Softfoot: no card printing a Chimerstry requirement targets him,
  whatever mode is played; his play bar reads the mode played (D29; 113.82).
  "Requires flight" is checked, an ally's printed flight meeting it (113.119).
- Condemn the Sins of the Father offers only clans with a younger vampire in
  play (advanced rules §1.6.5); Enticement not offered without the Edge (owner);
  Community Justice's Independent or Anarch re-checked as it resolves (121.28,
  121.37, 121.26).
- Round 32's cards: Hanging Fermata: 'during your last turn' its player's
  previous turn, a canceled play counted (D27) (124.105); A vampire bearing a
  Path card (The Path of Tears, The Path of the Scorched Heart, Path of the
  Void: RTR 20250612, owner, 129.1) follows a path: no Sabbat path offered,
  no other Path card (124.166); the other "Path" cards make no vampire
  follow one (129.1); Phagian lends basic Necromancy to his controller's
  vampires for one more blood, a cost; with another grant the player picks
  (124.169).
- Round 33's cards: Shared Strength lends Fortitude 'as if': its plays only,
  one missing requirement of a combo (125.191); Tatiana Stepanova plays Brujah
  and Gangrel cards normally only (106.20) (125.205); Mata Hari plays as any
  sect and clan for the card she plays, her Methuselah's master cards too; an
  in-play chooser never takes her for playing as the clan (125.134).
- Round 34's cards: Matteus, Flesh Sculptor meets an archbishop-or-cardinal
  requirement, an either/or included, for that card only, the blood burned as
  he plays it, kept if blocked or canceled, offered when already titled (LSJ
  20090722, LSJ 20020223) (126.126).

### 4.5 Discipline layouts and modes

- "[dom][pre] X" side by side is a combo: both needed (Iron Glare, Absolute
  Tyranny); separate lines are a choice of one Discipline at one level (Line
  Brawl); "more than one Discipline can be used" allows any non-empty
  subset, each effect applying (Break the Bonds, The Platinum Protocol, LSJ
  20011204-3); Outside the Hourglass: a choice with an "outferior" option
  (25.2).
- Illegalism: any non-empty set of [cel], [chi], [pre]; [cel]'s unlock on a
  bleed for 1 or more (104.4).
- "[pot] or [pre]" on one line (Sabbat V5) is either Discipline at that
  level, one mode (52.1): Dominant Personality, Magnetic Authority,
  Relentlessness, Unthinkable Humiliation.
- One mode per set of Disciplines used (Memory Rift, 62.23). With [obf] and
  [pre] together, effects apply in printed order (25.6).
- "Or" in a card's effect is a real choice, each option on its own
  legality (Revelation of the Serpent: the bleed option always, the stealth
  option only when needed, 25.3).
- Several plays of one card: I am Legion's three plays (60.15),
  Groundfighting's maneuver, press and cancel (71.6), Predator's
  Transformation's reflex (64.8). "As above, with …" inherits the mode's
  timing, except that "as above, with +1 stealth" over a mode with no
  printed timing keeps the stealth window alone (Mind of the Wilds
  [ANI][AUS], 64.11); a mode printing no "as above" does not inherit (64.9: Read the
  Winds [ANI][AUS] locks as usual).
- Dabbler counts the distinct Disciplines of every card the vampire played
  during the action (action card, reactions, the action's combat cards),
  each Discipline once whatever its level (34.3).
- Will-o'-the-Wisp [CHI] gives no points (no "As above"); Shroudsight [NEC]
  keeps [nec]'s single move; Divine Image both levels as announced (121.174,
  121.145, 121.30). Blood Awakening a reaction or a modifier by who plays it
  (121.12).
- Round 31's cards: Haven Affinity: a blocking Tzimisce plays its combat cards
  at superior (122.74); Infernal Pact plays a chosen Discipline at superior
  (122.86).
- Round 32's cards: Glare of Lies a combo, both Disciplines (124.97).
- Round 34's cards: Ian Forestal's printed grant meets one requirement of a
  combo card at most, no Infernal Familiar counter beside it (122.84, 122.85),
  and only Master: Discipline cards raise him to superior (126.91).
- Round 35's cards: Madman's Quill and Soul Painting combination cards
  (127.142, 127.197).

### 4.6 Bars, immunities, "cannot"

- "Cannot use equipment during the resulting combat" bars all equipment use
  (Form of the Bat: no passive combat bonus without a strike, 18.3);
  Conquer the Beast's vampire for the whole combat (59.17).
- "Cannot maneuver": no maneuver at all, granted ones included, for that
  combat (70.12).
- "It is now unblockable": no minion may attempt to block it for the rest of
  the action (70.13).
- "Do not affect this vampire" (Perfect Clarity): no reaction requiring
  Dominate or Presence may be played during the action (each would affect
  it, LSJ 20010621), except in a referendum's polling step, where such a
  reaction played by another vampire does not affect it (Scalpel Tongue may
  not choose it; Absolute Tyranny's -1 vote skips it); [THA] reaches the
  minion opposing it in any combat of the action; the vampire's own dual
  card is a modifier, not shielded (71.25).
- "Take actions to enter combat with them" bars the vampire's action cards
  entering combat with such a target, read live; combats it does not choose
  are not barred (Reginald Moore, 58.6).
- Depravity bars recruit and employ action cards played by its vampire,
  nothing else (54.8). Approximation of Loyalty [PRE]: no card played as an
  action modifier by the acting Methuselah's minions for the rest of the
  action (70.14).
- Karen Suadela's Gehenna immunity reaches every Gehenna surcharge or bar:
  Torpid Blood, The Slow Withering, Blood Weakens, Wormwood, Thirst,
  Restricted Vitae; read live on her claimed prince title (58.10).
- Stanislava: retainers employed by a minion opposing her in combat lose
  their card text for that combat; still retainers whose life takes damage
  (49.3).
- Immunity is not prevention (38.3, §12.8).
- The Oath's "cannot block or enter combat with" bars every combat between the
  two: the sworn vampire never blocks the giver, the giver's block of it ends
  the action with no combat, neither rushes the other, no third party pits them
  (owner, 2026-11-12; LSJ 20090210: "Combat takes two") (116.66). Frenzy cards
  "cannot be played on" Aleister Crowley and Gotsdam, by any Methuselah
  (116.95); allies cannot block Lord Fianna (116.115).
- Eyes of Blades [AUS][CEL]'s "cannot strike" bars strikes and strikes'
  maneuvers, its additional strikes gained uselessly; its "strikes and damage
  from retainers have no effect" voids every opposing strike, a combat ends or
  undodgeable one too (owner) (121.41, 121.42). Gemini's Mirror's tails voids a
  combat ends strike, the combat going on, as 113.120 (121.56).
- Arnulf Jormungandrsson's bar: from any attempt, a forced one too, to the
  action's end, the acting minion only, outliving him; "requiring X" by the mode
  played, a combo barred on any barred tag (121.7).
- Round 31's cards: Blessing of Chaos bars opposing vampires' and the blocked
  actor's Disciplines (122.18); Skin Trap [VIC]: a blood or no strike this round
  (122.179); Total Insanity's superior bars all five action card types
  (122.196); Vial of Garou Blood bars its bearer's other equipment, Disciplines
  included (122.205).
- Round 32's cards: The Wildebeest's 'cannot use equipment' bars every
  equipment effect, in or out of combat, equipping allowed (red, 124.251);
  Aimee Laroux's 'cannot play reaction cards' bars a dual modifier/reaction
  card only played as a reaction (D18) (124.3).
- Round 33's cards: Orb of Ulain: directed actions requiring its five
  Disciplines cannot target its ally (125.151).
- Round 34's cards: Mind of a Child bars cards played using a Discipline (D29),
  its [DEM] -1 capacity floored at 1 (126.132); Resilient Mind's immunity to
  the one card played, offered on every play of any action card type (60.4), a
  card meant to go on it falling off (LSJ 20040729, PIB 20120519) (126.157).
- Round 35's cards: Reality: no directed action at its vampire, undirected
  ones reaching it (ANK 20200619); two copies leave it no action (advanced
  rules §1.15) (127.175); Erosion's "cannot use melee weapons" bars a melee
  weapon's strikes and passive effects (124.252) (127.83); Howler holds and
  equips weapons, uses none (127.113); Aabbt Kindred's bar on directed actions
  read continuously, a ready mummy named Nefertiti counting (127.26).

## 5. Timing: impulse, windows, ordering, duration

Advanced rules §2 is the normative source (§2.1 impulse and step windows,
§2.2 as announced, §2.3 after resolution and after combat, §2.4
simultaneous effects, §2.5 duration). The engine's window primitives are in
`docs/engine.md`.

### 5.1 Impulse

- Impulse-reset: any play returns the opportunity to the side or
  Methuselah with priority at the same step; a later play voids prior
  passes; the step closes when all decline in succession (1.2).
- Every phase of the active Methuselah's turn ends on an impulse rotation
  over the other seats: their mandatory effects first (The Coven's
  transfer, LSJ 20100723), then untimed abilities; an effect returns the
  impulse to the active Methuselah; the phase ends once all pass (7.9). The
  unlock phase: 3.7. The minion phase: between two actions the active
  Methuselah holds the impulse first; passing it declares the end of their
  minion phase, then the others may use effects (The Louvre, ANK 20210608)
  but not start an action, except Enkil Cog's; an effect used returns the
  impulse to the active Methuselah, whose phase goes on (51.4, 49.6).
- Untimed abilities ("lock this card" with no printed timing: The Barrens,
  Dreams of the Sphinx, Ennoia's Theater, Maabara, The Erciyes Fragments,
  Zizi; Disarm's "burn 3 blood to burn this card") are usable whenever their
  controller holds the impulse — all own phases, every seat's phase
  rotation, every action and combat window, polling (as a commitment), on
  any Methuselah's turn, in torpor for a printed one — never in an
  as-played window (LSJ 20061207) nor inside a choice that is part of a
  resolution (terms, rider payments, the diablerie choice, the rescue cost
  split, a discard-down) (7.7, 29.10, 44.2, 60.19, 68.16, 71.12). One may
  be used before a forced hunt (The Coven sparing it, 7.7).
- Combat cards with no printed step have one untimed combat window, with a
  deadline derived from their effect: before the step they modify (2.2,
  advanced rules §2.1.4): Claws of the Dead, Wolf Claws, Pack Alpha, Monstrous
  Form's strength (26.7), Bone Spur (64.3, RTR 19960112).
- In combat with no acting minion (Taunt the Caged Beast, Illusions of the
  Kindred, Siren's Lure, the Slave rule), the first opportunity goes to the
  acting Methuselah's minion, else clockwise from the acting Methuselah (1.2).
- A minion outside a combat is not offered its abilities there unless they
  say so (15.2: Kalinda; 59.8: Randall's step for minions out of the
  combat; 41.10: Tommaso Sforza).
- The turn order: the next turn goes to the active Methuselah's prey, or to its
  predator while Reversal of Fortunes has passed an odd number of times (LSJ
  20001012), prey and predator unchanged; only turns reverse, the impulse,
  every polling and the oust's holders staying clockwise (owner, 2026-11-20);
  Last Stand cuts the turn after the action, the next turn the predator of the
  first Methuselah ousted clockwise from the active one's left (LSJ 20090731,
  LSJ 20050808) (126.2, 126.110, 126.161, 126.162).
- Round 34's cards: Reversal of Fortunes reverses the turns only, prey and
  predator unchanged, the impulse and polling still clockwise, a second copy
  restoring the order, the view told by a `turn_order` event (owner, question
  2; LSJ 20001012, PIB 20121217, PIB 20121029) (126.161, 126.162).

### 5.2 Windows

- **As played**: opens after every card play, in an action or not; admits
  only wakes and cancellations — not card abilities (2.4). Wakes need an
  action: an action card just played has opened it, and a wake there
  resolves before the played card's effect; outside an action, cancels only
  (2.4, Rewind Time usable outside actions). An action card's window, its
  action not declared yet, admits a locked minion's wake (one with no effect
  on the action to come), held until the action is declared, and the woken
  minion's cancel; a woken minion meets "usable by an unlocked vampire"
  (96.4). True wakes (Wake with Evening's Freshness, On the Qui Vive, Forced
  Awakening, Eyes of Argus [AUS], Shadow Sentinel) are; unlock-and-attempt
  reactions (Dogged Pursuit, Eyes of the Wild, Second Tradition's 2nd mode,
  Sense the Savage Way [ANI], One With the Land [PRO], Organized Resistance)
  and plain unlock reactions (Guard Dogs, Rat's Warning, Forced Vigilance
  [FOR]) are not (2.4). Nothing is drawn there: a wake or cancel resolved in
  it is replaced as the stack's last as-played window closes, before its
  bottom card resolves (110.1). A card played not in the normal fashion
  opens no as-played window and cannot be canceled as played (advanced rules
  §1.8.2).
- **As announced**: holds only effects whose text says so ("only usable as
  the action is announced", "as … announces": Seduction, Warsaw Station,
  Yoruba Shrine, Screamer's fail); an effect usable "during the action"
  (Screamer's and Aranthebes's -1 stealth, Haqim's Law: Retribution's +1
  bleed) comes from the block window on, a reduction with no attempt made
  (66.1, LSJ 20020612; advanced rules §2.2). Action cost reductions may
  be announced there (36.1).
- **Blocks declined → would be successful**: once blocks are declined, a
  bleed of ≥ 1 opens a "would be successful" window over the action's order
  (acting Methuselah first) for cards timed "if a bleed would be
  successful" (Spying Mission), none once the action has failed; after a
  canceled Spying Mission only such cards follow, never a reaction (24.2,
  LSJ 20050607). Every political action has one too (Yawp Court, The Line,
  Ravnos Cache; 54.1). Major Boon played or burned closes the
  blocks-declined window: only "would be successful" plays follow (68.13,
  LSJ 20090205). §10.1.
- **After resolution**: every action has one, blocked, failed or ended
  included (23.3, 5.8; exceptions §3.2); for a political action after the
  referendum; after a diablerie, after the blood hunt (5.8), the cards keyed
  to the diablerie before it (Slake the Thirst, Taking the Skin: Minion;
  68.2, 88.4). §10.4.
- **After combat**: opens once, after the last combat arising from the
  block — "after block resolution" plays (Cats' Guidance [ani], Forced
  Vigilance [for]) are after-combat plays, after all combats of the action
  (2.1). §12.12.
- **After a diablerie, before its blood hunt**: Slake the Thirst is offered
  there (68.2, ANK 20201228); an older victim's master Discipline is
  asked before that window (81.1), the library shuffled even when it
  takes nothing or is declined (86.1).
- A card played during polling is a commitment of the rotation: it reopens
  a response opportunity for every other Methuselah before the tally
  (5.3). §13.3.
- Out-of-turn is a card property (Archon Investigation, Sudden Reversal),
  not a window (2.3).
- Strike-card riders: the rider's timing relative to the strike step
  decides the play window — a strike with an optional maneuver rider (Aid
  from Bats, Diversion) is playable at determine range, committing the
  strike early; one with a press or additional strike rider is played at
  strike declaration (Hidden Strength's press is a rider; Flash,
  Indomitability, Resist Earth's Grasp have real "or press" modes); riders
  firing after the card's own play step add no window (2.5). Slam [POT]:
  48.4.
- Round 32's cards: Tracker's Mark: its 'Play when … burns blood or life due to
  damage' offered in the window right after that damage resolution only, a
  window of its own (owner): the next untimed window when it opens right
  there, else one opened for it (the press step's damage) (124.235); The
  Grandest Trick in the as-announced window, before other modifiers
  (124.100).
- Going to torpor is a combat window: Amaranth and Decapitate [POT] played as
  the opponent goes to torpor are combat cards to every reader of a combat card
  played (Asguresh's and Watenda's cancels, Focus the Blood, Eye of Hazimel,
  the Ankara Citadel) (126.13, 126.202).

### 5.3 Mandatory effects and their order

- A mandatory effect resolves before its controller passes the impulse;
  its controller orders it among their other effects of the step (6.1,
  advanced rules §1.1.2, §2.4). Unlock-phase dues (contest upkeep, Gnaeus Aemilius Augustinus, Contagion's pool, Web of
  Knives Recruit's counter) are ordered freely by the active Methuselah with their other unlock
  effects (6.1, 7.8, 41.11, 62.19, 69.6), the condition read as the effect
  resolves (6.1). Anarch Revolt's burn is not among them: its ready Anarch
  is read as the phase ends, the burn resolving as the active Methuselah
  passes (LSJ 20080106; 88.5).
- Other phases likewise: Frontal Assault's influence-phase burn (28.9), The
  Uncoiling's (40.5), Dragonbound's (57.5) discard-phase burns, Brujah
  Debate's master-phase lock (33.1, 60.22), Puppet Master's "during your
  next minion phase, burn this card to …" — any point of that phase, which
  cannot end before it (27.1, LSJ 20001201).
- Between two mandatory actions (Elen Kamjian's bleed, a mandatory hunt)
  the acting Methuselah chooses the order (17.2).
- "Instant" riders resolve inside what triggered them: Fame's 3 pool
  inside whatever sent the vampire to torpor, mid-combat, before the
  after-combat window, ordered with Tension in the Ranks by the controller
  (6.4).
- The pool burns of minions lost together (Tension in the Ranks) are
  separate triggers: the acting Methuselah sets their order, the active
  one outside an action, whole before any pool is burned; asked only when
  two Methuselahs or more would burn their last pool (118.2, LSJ
  20090208-2).
- After-resolution effects are ordered by their player among their
  after-resolution effects before passing: Daring the Dawn's damage (23.3,
  LSJ 20010715); Forward Momentum's counters with its unlock — after "you
  perform an action" and "after the bleed is unsuccessful" are one window,
  the controller choosing the order (53.6).
- Order is a real choice (advanced rules §2.4.2); effects not ordered:
  advanced rules §2.4.5 (unlocking at the start of the unlock phase, 7.8).
- Darkness Within's drain against the strikes' blood steals: ordered by the
  acting minion's controller (LSJ 20020301; 113.76); Blissful Agony [VAL] by
  both combatants: the acting Methuselah picks which resolves first (113.58).

### 5.4 All at once

- What a card does at once is not sequenced: Baltimore Purge's torpor
  (63.13, LSJ 20050111); Constant Revolution's random discards (7.10, LSJ
  20090618); Marcos Belegrad's burns at the tally (51.1); Golconda's
  removal, the cards on it burned (33.5); Heart of Nizchetus's draws
  (11.1).
- Pool losses in one batch oust together (45.1, 69.10, 118.3, §21.1);
  those of separate triggers do not (118.2).
- A cost paid with several counters is burned all at once (Cave of Apples,
  35.2).
- Round 31's cards: Transfer of Power compares every pool once, then steals at
  once (122.199).

### 5.5 Duration

- Bonus stealth and intercept last the whole action and end with it, a
  reaction card's included (Eyes of Argus): kept across a failed attempt
  into a new one (15.2, advanced rules §3.2.3).
- "Until your next discard phase" ends as that discard phase begins
  (53.4); "until the end of turn" bonuses end then, not in the discard
  phase (8.2, LSJ 20100812); Juliet Parr's until her controller's next unlock
  phase begins (60.2); "until their next master phase" as that master
  phase begins, through the unlock phase before it (Camarilla Vitae Slave,
  76.24); Rage of Apedemak's for the combat (54.8); Make the
  Misere's [pot] for the whole combat (31.7); Coagulated Entity's capacity
  until the action ends (68.6).
- "Once this combat" with no "put this card on": the card goes to the ash
  heap, its effect on the vampire for the combat, gone as it ends if unused
  (Inner Essence, 68.12); Focus the Blood's copies, put on the vampire, stay
  for later combats (63.7).
- Effects outliving their source: a lasting effect applies though its card
  went to the ash heap (21.1); advanced rules §2.5.3. A permanent hand size
  gain stays after its source leaves (Benjamin Rose, 58.15).
- A hand size ending or dropping discards down at once (8.2, 53.4, 54.8,
  13.2). §19.3.
- Round 32's cards: The Eldest Command Undeath: 'cannot gain blood this
  action' holds from the announcement, a blocked action's combat too (124.73);
  High Orun: a player's 'for this action' effects end with the action
  (124.109).
- Round 34's cards: Vial of Elder Vitae's superior level until its controller's
  next unlock phase, outliving the card (ANK 20200616) (126.194).

### Open or contested

- None: 54.1 vs 23.3 settled by 88.1 (§23, K5).

## 6. Turn and phases

### 6.1 Unlock phase

- Unlocking the active Methuselah's cards happens at the start of the
  phase, not ordered; then the active Methuselah does all the unlock-phase
  effects they want, in the order they want — contest upkeep (pay or yield,
  mandatory), mandatory riders, the Edge's pool (optional; passed and not
  taken, lost), abilities — then passes the impulse so others'
  unlock-phase abilities can be used ("during any Methuselah's unlock
  phase": Homunculus); a use returns the impulse to them (3.7, 7.8, 6.1).
- Other Methuselahs' abilities "during each of their unlock phases" or in
  any unlock phase: Life Boon's steal, once per unlock phase of theirs, any
  time among their effects (45.6); Owain Evans, in every unlock phase (his
  controller's too), any vampire of the active Methuselah, offered once the
  active Methuselah's mandatory effects are resolved (62.11); Keith Moody,
  offered to his controller's prey, holding the Edge, as the impulse reaches
  them in his controller's unlock phase; once that phase; not with Keith at
  0 blood; Keith in torpor included (62.10); the burn option, usable in any
  Methuselah's unlock phase (33.8, §16.8).
- "Instead of unlocking as normal" is a substitution (advanced rules
  §5.2.2): Touch of Oblivion's minion burns a counter even if already
  unlocked; one kept from unlocking by another effect (Stolen Police
  Cruiser) burns none that phase; at 0 counters the card burns and the
  minion unlocks normally from the next phase (21.2). Stun, infernal: §14.1.
- "If your prey controls no vampires in torpor … burn this card" (Augury of
  Doom) is read in its controller's prey's unlock phase, instead of the
  burn; played while the prey has none, it waits for that phase (54.2).
- Readiness for an unlock-phase effect is read as it resolves (Gnaeus
  Aemilius Augustinus; the prey chooses as it resolves among their ready
  minions, an ally taking the damage in life; none: nothing) (41.11).
- Unlock-phase moves "once each unlock phase": §4.2. Tabitha Fisk, as Silvian
  Popescu: her controller's unlock phase, once, from an archbishop of
  theirs with blood, she in torpor too (65.3).
- 419 Operation: one of its two unlock-phase moves each phase (6.6); the
  prey's Edge burn is the prey's at any impulse, with no counter on it too
  (ANK 20221011-3); the counters go to whoever is the controller's prey then
  (77.17).
- Feo Ramos: in his controller's unlock phase, each older Sabbat vampire of
  another Methuselah may burn 1 blood to lock him, once each (6.6), he
  locked or in torpor too (D25), Mustafa's shape (78.8).
- Unlock-phase dues and abilities: Code of Samiel's blood, Houngan's lock and
  blood (in the card's player's unlock phase, open with the owner's lean),
  Blessing of the Name's burn and lock, Brother in Arms' excess check per copy,
  Fustuk's unlock from torpor, Myrna Goldman's look and Nahum Enosh's blood
  (113.69, 113.99, 113.54, 113.62, 113.16, 113.30).
- First Tradition's skipped turn: none of it happens (no unlock, no dues, no
  Edge pool, no phase), "until your next unlock phase" effects wait, the prey's
  turn starts (owner) (116.38); its 2 pool a due its payer orders, the skip
  asked before the unlock (116.37). Anima Gathering's stay-locked choice
  (116.5); Nocturn Theater, Powerbase: Chicago (116.64); Wendell's and Shiloh
  Marie's damage, Philippe de Marseilles's exit (116.61, 116.125, 116.120).
- Gwen Brand's founder counter: a mandatory rider of her controller's unlock
  phase, one a phase, read as it resolves, kept through torpor (121.60).
- Round 31's cards: Club Zombie feeds a vampire only if unlocked as the turn
  began (122.31); Deploy the Hand's counter damages a ready minion each unlock
  phase (122.49); Radu Bistri gains a blood each unlock phase with Purchase Pact
  (122.149); Raphael Catarari unlocks as normal only with even blood (122.152).
- Round 32's cards: Concert Tour's burn in the next unlock phase, built
  mandatory (27.1), open (red) (124.49); Reliquary: Akunanse Remains'
  Discipline chosen each of its controller's unlock phases, for an Akunanse
  bearer only (124.189); Reliquary: Biague shows a library's top card, an
  empty library a legal no-op (124.190); Al-Muntaquim burns a Caitiff he
  controls, torpid too, once each unlock phase, for +1 bleed for good (124.6).
- Round 33's cards: Caiaphas Smith's turn-start unlock read on his body,
  before anything unlocks (125.45); Glass Walker Pact's top card the cost, a
  master burning it as well (125.88); Sabbat Threat's counters a Methuselah's,
  Deploy the Hand's stand-in, a pool each unlock phase, cleared by the Edge's
  burn (125.184); Dr. Jest's 'unlocked at the start of your turn' read before
  the unlock, as Bartholomew's (102.4) (125.70); Jayne Jonestown moves a
  Society of Leopold in the unlock phase, never to its bearer, its rider due
  that phase (D10) (125.112); Tiberius's look not offered with the prey's
  library empty (125.209); Uriah Winter defects for good at the start of the
  unlock phase, before ordered effects, unlocked, a torpid one staying torpid
  (125.231).
- Round 34's cards: Rötschreck's burn rider on another Methuselah's vampire
  fires in that vampire's controller's unlock phase, as Left for Dead's (LSJ
  20080821) (126.166); Rosa Martínez's blood once each unlock phase while
  another ready vampire of hers is regent, from torpor too (126.165).
- Round 35's cards: Egothha's unlock rider mandatory, ready read as it
  resolves (127.79); Ezmerelda removes herself for a fixed 11 pool, ready
  (116.120's shape) (127.86); Fida'i unlocked by a ready Banu Haqim of
  capacity 7 or more paying 1 blood, once each unlock phase per copy (127.91);
  Sensory Deprivation bars the normal unlock only: wakes, Freak Drive and an
  infernal's paid unlock stay, no Fata Amria burn (127.187); Extortion's toll
  mandatory, an empty vampire or an ally staying locked, one Edge burning them
  all (127.85); Marianna's 1 pool in each other Methuselah's unlock phase,
  read live (127.144); Putrefaction burned instead of unlocking even when held
  (RTR 20070707), Fata Amria not (121.45) (127.170); Intisar pays a pool to
  lock a rival's minion, once each unlock phase (127.119); Sutekh's blood move
  with another Ministry vampire, either way (127.204); Miriam Benyona's blood
  to a ready vampire, from torpor too (127.153); Ur-Shulgi's search once,
  ready, his library not empty (127.224).
- Round 36's cards: a clan-wide "X do not unlock as normal" (Children of Osiris)
  holds each vampire of the clan, any Methuselah's, read live; its paid unlock
  once per vampire per copy in its controller's unlock phase, two copies two
  holds (RTR 19951017, 121.105) (128.50); Detection's the same on one Lasombra
  (128.53); "burns 1 blood to unlock or is burned" is Kindred Society Games'
  shape: payable while unlocked too, unpaid the vampire burns at the phase's end
  (128.65, 126.106); Cultivated Blood Shortage burns or locks each Ventrue in
  its own controller's unlock phase, copies each their own (128.52); Whispers of
  the Nictuku's toll on a Nosferatu's normal unlock (128.77); Shackles of
  Enkidu's 2 blood in its controller's unlock phase (128.84).

### 6.2 Master phase

- The master phase is its Methuselah's offer window, punctuated by cancel
  windows and closed by an impulse rotation over the other seats (their
  untimed and mandatory effects, 7.9). Other Methuselahs may only cancel in
  the as-played window and play out-of-turn masters; no wakes without an
  action (1.5).
- Out-of-turn masters (Archon Investigation, Sudden Reversal, Life Boon)
  count toward the player's next master phase; an out-of-turn trifle also
  consumes that next master phase action and gives the extra one only when
  the player reaches their master phase. A player never plays two
  out-of-turn cards between their turns (3.3, 45.3), a second master phase
  action or not (62.5).
- Extra master phase actions: Anson gives a second while he is ready, read
  live — the ordinary action spent first, the second lost if he leaves the
  ready region before it is used; a trifle or another extra adds to them
  (62.5). Rumors of Gehenna's "two master phase actions (instead of one)" is
  the same second action as Anson's: neither another copy nor Anson adds a
  third; the Methuselahs it chooses in its terms (the caller may choose
  themselves) are remembered by the card (70.1).
- "During each Methuselah's master phase" mandatory effects: D10 (Brujah
  Debate, 33.1, 60.22: one lock per copy, ordered among that phase's
  mandatory effects; "the oldest Brujah they control" counts torpid ones).
- Judgment: Camarilla Segregation's burn: any Methuselah, in their own
  master phase, no master phase action spent; a vampire in torpor
  qualifies (32.3).
- Nonu Dis: once per master phase, any time in it once a master card was
  played (as announced, canceled or not); any ready Ministry vampire of his
  controller's, himself included (15.2, ANK 20220617).
- Master cards on minions: §16.6; master card "burn option": §16.8.
- Cybele: +1 master phase action if unlocked as her controller's master
  phase begins, read then, in torpor too (D25); her +2 bleed action costs 1
  blood at resolution and is her one bleed of the turn, the rulebook's
  included (1.4) (78.10).
- Matthew's reduction in his controller's own master phase; Troglodytia's look
  after each master card another Methuselah plays, a canceled one too (113.27,
  113.40).
- Contingency Planning, Special Report, XTC-Laced Blood, Minor Boon: out-of-turn
  masters, never on their player's own turn unless printed (Contingency
  Planning, spending the next master phase action) (116.27, 116.80, 116.58).
  Winchester Mansion's burn after a master phase with no master played (116.89);
  Reiner Stoschka's master Discipline trifles (116.122); Zoning Board's choice
  (116.93).
- Round 31's cards: Rico Loco moves a Bomb onto himself or takes a wound
  (122.162).
- Round 32's cards: Art's Traumatic Essence: its removal in the master phase
  by the minion's controller, lock and 1 pool, no MPA (D9) (124.17); Hanging
  Fermata: an out-of-turn master in its own turn counts against the next
  master phase (advanced rules §6.6.2) (124.105); Frenzy: Contingency
  Planning, Special Report, XTC-Laced Blood, Minor Boon, Frenzy: out-of-turn
  masters, never on their player's own turn unless printed … (124.90); Uchenna
  burns a blood and a hand card once in the master phase, in torpor too, the
  card replaced as a discard (124.238).
- Round 33's cards: Deviki Prasanta: a master-phase ability, her lock the
  cost, no master phase action spent (125.63); The Textbook Damnation burns as
  a master-phase due while its vampire is locked, read live, ordered among the
  phase's effects (125.207); Basir's +1 blood after a master Discipline card
  played on him in his controller's master phase (125.32); Pariah's
  master-phase discard or lock (125.153).
- Round 34's cards: Ascendance gains its player 1 pool (126.28); Anatole
  shuffles the top five only, the rest in place, not with an empty library
  (126.24); Path of Evil Revelations unlocks infernals, not the infernal unlock
  (Ruins of Charizel collects none), and saves The Textbook Damnation (125.207)
  (126.142); Steam Tunnels not with the prey's library empty (126.180);
  Watchtower: Chosen are Called draws what a short library holds (126.200);
  Kendrick discards and replaces a political action card he sees (126.102);
  Nahir's research counters once per master phase action, +1 hand size each,
  not while contested (126.136).
- "Any other Methuselah can" on a vampire: a Methuselah other than its
  controller uses the ability, no minion acting; a discard "as an out-of-turn
  master" is no play (no Sudden Reversal, no Synesios, LSJ 20020419) and
  spends that Methuselah's next master phase action, barring another
  out-of-turn card until then (LSJ 20010523, 3.3): Chas Giovanni Tello (127.5,
  127.60).
- Round 35's cards: Gaspare Giovanni's return once a master phase, no action,
  no master phase action, from torpor too (127.98); Phobia's counter once in
  its controller's own master phase (127.163); The Realm of the Black Sun once
  per prey's master phase, any pool gain, optional (127.176);
  Huitzilopochtli's +1 master phase action once a phase, the last pool payable
  (127.114); Sarrasine burns the Edge for a master phase action, once each
  master phase (127.184); Synesios buys a master phase action with an
  out-of-turn master, net 0, never a second out-of-turn master before that
  phase, a discarded master buying nothing (127.205).

### 6.3 Minion phase

- The impulse between actions: 51.4 (§5.1). The minion phase ends when its
  Methuselah passes and every other passes; Enkil Cog's action ("during any
  Methuselah's minion phase") is offered when the active Methuselah declares
  the end of their minion phase; if one locks the Cog, that vampire takes
  its action, then the impulse goes back to the active Methuselah, whose
  minion phase continues (49.6). Not offered in its own Methuselah's minion
  phase (50.1); only while its vampire has an action to take: ready,
  unlocked, some action legal (50.2); its "successful bleed against your
  prey" reads the target after resolution (50.3, 61.2).
- "During your minion phase" means any time in it, during another action
  too, its combats included (26.5: Rutor's Hand unlocking one to play Veil
  the Legions; Slaughtering the Herd's burn).
- Mandatory actions are ordered by the acting Methuselah (17.2); a
  mandatory bleed (Elen Kamjian) holds the phase until taken (17.1); §8.7.
- "Not usable if any non-mandatory actions have been performed this turn"
  (Khabar: Glory): any action of the player's minions already announced
  this turn (blocked or fizzled too), except a must-hunt hunt or a
  mandatory action, printed or imposed by a card (Massassi's Honor's
  hand-off, the bleeds Chain of Command and Spirit Marionette owe) (32.10).
- After the normal end of his controller's minion phase, every Tupdog of
  theirs burns, in torpor too, each moving one crypt card to the
  uncontrolled region (an empty crypt: none) (62.14).
- A bleed ousting the active Methuselah (another's minion in their minion
  phase, Enkil Cog): the turn passes with the action (58.20).
- César Holfield: at the end of his controller's minion phase, read then — a
  Gehenna event in play (any Methuselah's) and no hunt by him this turn (a
  card hunt or a blocked one counts, 72.1, 40.2): 1 blood, none at 0; in
  torpor too (D25) (78.11).
- Madness Network: any Methuselah's unlocked Malkavians (the clan only) take
  actions in another's minion phase, as that Methuselah ends it (Enkil Cog's
  moment, 49.6), in torpor too to leave it (RTR 19950509), a hunt with no
  blood (LSJ 20060508); no Mask of a Thousand Faces over such an action (LSJ
  19981007); any unlocked Malkavian, a woken one too, may block its burn
  besides the eligible blockers (LSJ 20041022-2) (78.48).
- Qawiyya el-Ghaduba: 2 blood to unlock once in her controller's minion
  phase (ANK 20190207), any time in it, in torpor too (D25), offered only
  while she is locked (48.7) (80.8).
- The Ankou's out-of-turn burn offered as that Methuselah ends their minion
  phase (49.6's moment; owner) (116.97, 116.98); Miguel Cordovera borrowed by
  the predator any time in their minion phase, from torpor too (116.118); Al's
  Army Apparatus inside actions too (116.4).
- Round 32's cards: Uncontrolled Impulse reads the same words, the action
  under way not performed yet (red, question 26); every mandatory action
  excepted, printed or card-imposed (124.241).

### 6.4 Influence phase

- Transfers: 4 a turn (fewer on the first turns, rulebook); merging costs 4
  transfers and 1 pool (69.5, §14.9). "Lose all transfers" (Leandro): none in
  the next influence phase, bonus transfers included; the choice is the
  unlocking Methuselah's, both offered (a pool burn may oust) (71.19). The
  Capuchin's +3 transfers are his controller's at the burn, at the start of
  their next influence phase (60.8).
- Influence-phase abilities: Gilbert Duane's (44.5); Antonio d'Erlette's
  search for a mage ally: 4 of the phase's transfers, Antonio ready, his
  library and hand searched at once for a mage ally whose clan requirement
  he meets and whose cost is payable — reduced as LSJ 20090920-2 rules,
  except by a reduction keyed to an action (Charisma, 36.5); library
  shuffled either way; a pick from hand replaced; Veneficti (Baali) is
  never his (62.13). Whether that ally counts as recruited is moot: it
  cannot act that turn anyway (62.13).
- Frontal Assault's influence-phase burn: mandatory, resolved before
  passing the impulse but freely ordered; the prey's ready minions counted
  as it resolves (28.9).
- Twilight Camp: its blood as counters; "after you put a … vampire in play
  from your uncontrolled region" = when influenced out; the new sect lasts;
  "an Anarch" for its master phase action: any Methuselah's (34.7).
- The uncontrolled region: §14.6.
- Len Konopka's +1 transfer read as the influence phase begins, none from
  torpor (80.12). Nosferatu Kingdom: the influence-location family, a
  Nosferatu antitribu only (80.19).
- Julia Sowinski's +1 transfer this turn: that turn's influence phase, after the
  minion phase; Double Spiral Corporation's transfer lock (112.16, 112.43).
- Pier 13's equip in the influence phase, a torpid host too (116.69); Social
  Ladder's removal due before passing, a torpid host too (116.79).
- Proxy Kissed any time in its player's influence phase after the move, on a
  Giovanni entered that phase, spending the next master phase action (121.122).
- Round 32's cards: Choir burns as a due of this turn's influence phase,
  ordered by its controller (28.9); Hanging Fermata spares it (124.41,
  124.105); Hanging Fermata, a master played in its player's own influence
  phase, spares Choir's due (124.105); Aimee Laroux buys a Melpominee level
  for 1 pool and 4 transfers, as often as paid, from torpor, a no-op at
  superior still offered (124.3).
- Round 35's cards: Tomb of Rameses III counts only transfers to its chosen
  vampire (the text since RTR 19990105; LSJ 20030312), brings it out in the
  influence phase's end part, re-chooses on a change of control (127.215);
  Heartblood of the Clan's X to an uncontrolled vampire once each influence
  phase (127.110); Grand Temple of Set's steal once per influence phase
  (127.103); Angela Preston once each influence phase, from torpor, the phase
  she is influenced out too (127.38); Qufur am-Heru back from the ash heap in
  his owner's next influence phase, the same turn's when burned before it
  (127.173).

### 6.5 Discard phase

- One discard phase action by default; events take any discard phase
  action, ordinary or not; one event per discard phase (40.1, §20).
- Extra discard phase actions: Sreelekha's if ready as the discard phase
  begins; Ayse Dhanial's uses each spend a discard phase action (twice with
  Sreelekha's), not offered at capacity (15.2); Unmada's, if she is ready as
  the phase begins, hand size read live (62.15). Powerbase: Los Angeles's:
  the player spends whichever action serves best (28.12). Silas buys one
  with none left (113.34).
- Mora, the Death Seer: once per discard phase; any library card in the ash
  heap, chosen by name (15.2).
- Roy ("if unlocked during your discard phase, lock him"): applies as the
  discard phase ends, in torpor too (16.5).
- "During another Methuselah's discard phase" (Giotto Verducci): in that
  phase's rotation, after its Methuselah passes; once in each such phase;
  the card replaced at once (71.18). Josef von Bauren: in torpor too; the
  Methuselah discarding draws back up (71.8).
- "During your next discard phase": this turn's when the card is played in
  one's own turn (Fiendish Tongue, 54.5; Mirror Walk's replacement, 8.4;
  Antonio Delgado's unlock, that turn's discard phase after his referendum
  passed, 69.9).
- Mandatory discard-phase effects: The Uncoiling (40.5), Dragonbound
  (57.5), Scourge of the Enochians — played in its controller's discard
  phase, usable then, and if not, the predator takes it as that phase ends,
  as The Coven (57.6).
- Emily Carson: offered only while she is locked (Kalinda's precedent,
  48.7); once each discard phase (76.21).
- Saul Meira: once each discard phase (6.6), 1 blood to unlock another ready
  Black Hand vampire of any Methuselah (D11), Tattoo Signal's reach too
  (78.30) (78.6).
- Engling Fury: 2 blood; [spi] the unlock in this turn's discard phase
  (Feral Hound's); [SPI] the unlock at once (78.25).
- A Hold's "burn this card by discarding a copy during your discard phase"
  is a free discard the card grants, beside the phase's discard action (as
  6.6's phase abilities; 111.13).
- William Thorbecke unlocks a locked minion only (116.131); Ruxandra discards
  any number, none too (116.122); Eyes of the Beast stays until its controller's
  discard phase (116.36); White Nights Massacre at the next discard phase
  (116.91).
- Round 31's cards: Crusade: Rome lets its Brujah antitribu unlock in the
  discard phase (122.42); Eric Kressida burns the Edge to leave torpor in
  another's discard phase (122.59); Waste Management Operation recycles an ash
  heap card in the discard phase (122.208).
- Round 32's cards: Cleansing Ritual [OBE] unlocks the minion in this turn's
  discard phase, not after a fizzle (121.22) (124.44); Ibn Khaldun unlocks
  once in his controller's discard phase for a blood, from torpor, only while
  locked (124.112).
- Round 33's cards: Cagliostro +1 discard phase action if ready as the phase
  begins (62.15) (125.44); Doyle Fincher's discard-phase rider, in torpor too
  (125.69); Gunther unlocks once in the discard phase for a blood, from torpor
  (125.93); Masika unlocks once in each Methuselah's discard phase (125.133);
  Ulugh Beg's extra discard phase action read as the phase begins
  (Sreelekha's, 62.15) (125.228).
- Round 35's cards: Sensory Overload: a discard-phase rider keyed to the
  host's controller is that Methuselah's due (127.188); Yusuf unlocks in the
  discard phase after any equip action of an equipment requiring Banu Haqim,
  one finding its equipment too (Vast Wealth, Filchware's) (127.233).
- Round 36's cards: Idalia unlocks in that turn's discard phase after any
  successful equip action of hers, a fizzle counting, once, while locked
  (127.233's shape) (128.136); Cicatriz is Ulugh Beg's (125.228) (128.129).

### 6.6 End of turn

- "Until the end of turn" effects end at the end of the turn, not during
  the discard phase (8.2, LSJ 20100812); Loup burns at the end of the turn
  unless a Toreador's action succeeded first (51.7).
- "Your next turn" is the one after the turn the effect resolves in
  (Ayelea's control until the end of your next turn, 69.3).
- Round 34's cards: Last Stand ends the turn after the action, the minion
  phase's end effects run, no influence or discard phase (LSJ 20090731)
  (126.110).
- Round 36's cards: Carrion Coffin's optional unlock for a blood at every turn's
  end (128.105).

## 7. Playing cards, cancellations, costs

Advanced rules §1.7 (costs and payment), §1.8 (playing and canceling).

### 7.1 Playing a card

- A card another card plays or puts in play is played by that card, not
  in the normal fashion: no as-played window, and nothing keyed to who
  plays a card sees it — a minion (Veil of Darkness, Andrew Stuart, Ira
  Rivers, Marthe Dizier; 119.1) or a Methuselah (Troglodytia's look,
  Sascha Vykos's draw; 119.3); a limit on the card itself counts it
  (Flaming Candle's one a game), and what it costs the minion paying it
  follows it (the reductions, Darlene Killian's surcharge; 119.2). The
  diablerie's Discipline card and Absimiliard's Army's ghoul are played by
  no card (119.4).
- A played card is played however it came (D2, 41.13); a card played from
  another zone "as if from your hand" is played immediately as the
  resolution of the card that plays it, the impulse not going around; its
  requirements and cost as normal; it cannot be forgone: its player's next
  decision is among those cards (Spiritual Guidance, 67.4). Spiritual
  Guidance and Reality Mirror are timed by the card they play: offered in
  every combat step a combat card is played in (a strike card as the
  strike, a prevention card in the prevention step, an aim on the chosen
  strike), never in another card's as-played window, and only where an ash
  heap card is playable in that step, no legal no-op (an exception to
  17.4); its strike card canceled as played, the minion still chooses its
  strike (122.155, 122.215).
- A card held by another card until it resolves stays in hand until then:
  Concealed Weapon's weapon is named as the card is played, still in hand
  until it resolves, then paid and shown (63.9, LSJ 20100130); Pack Alpha's
  retainer, named among those the vampire could employ now, is paid and put
  in play if still in hand, replaced as if played from hand (22.2).
- Piper's locked Anarch is the card's actor: it meets the ally's or
  retainer's requirements, pays the blood cost, its Disciplines pick the
  version; Piper stays a master card (Sudden Reversal can cancel it); not
  an action (28.10).
- The Erciyes Fragments: the card on it stays its owner's (the prey's):
  played from it, it is removed to its owner's removed cards; a political
  card Delaying Tactics returns goes to its owner's hand (LSJ 20050322); a
  card entering play from it is its owner's; a master is played with a
  master phase action; the card on the Fragments as they leave play burns
  to its owner's ash heap — its controller ousted, another Methuselah's card
  on it goes to its owner's ash heap (60.19, 67.1). The card on it is no
  card in hand (no vote, no discard); a card it took leaves Sudario
  Refraction resolving for the others (93.10).
- "Only one … each turn / per game": D27; "only one Flaming Candle can be
  played or equipped in a game" counts an equip via Contraband, a search or
  Vast Wealth, not a move from another minion (38.7, ANK 20221103).
- The same modifier or reaction once per action: D26 (46.1).
- The Eternals of Sirius' first branch is a legal no-op without a ready
  Ministry, the gain read as it resolves (121.39).
- Round 31's cards: Reality Mirror plays an opposing ash heap combat card,
  lending one Discipline (122.154), Burning Wrath as its strike with basic
  Potence (122.155).
- Round 34's cards: The Art of Memory's removal: a card removed from the game
  once played leaves the game as it resolves, whatever its type (126.27).
- Round 35's cards: Blood of the Cobra's inner card played from the hand opens
  its as-played window (119.1, LSJ 20060106) (127.53); Summon Soul [NEC]
  removed from the game as it resolves, beyond Shroudsight (ANK 20170331)
  (127.202).

### 7.2 Cancellation

- A canceled card was played: its cost is paid (unless the canceling card
  says otherwise), its limits counted (46.1, 51.8, 71.6, advanced rules
  §1.8.3); a canceled card pays no toll paid as the forcing card resolves
  (Parijat's, 18.1, ANK 20260317, superseding ANK 20260216's Eagle's Sight
  example).
- Canceled, its cost still paid: the reductions announced with it are taken
  as that cost is paid (Focus the Blood burned, Regina Blake's blood,
  Baldesar's, Jack's lock), not the lock-type locations (101.1, 36.1).
- In the as-played window nothing but the cancel (or a wake) is used, the
  canceled card replaced after; its "do not replace until" clause canceled
  with it; a card played as if from hand can be canceled (I am Legion,
  93.8).
- Diana Iadanza cancels any reaction card as it is played during the
  referendum of a political action she performs; its cost is paid (51.8).
- Delaying Tactics cancels a granted referendum (nothing to return to hand,
  6.2); Reinforcements canceled by it is removed from the game, as its text
  says (51.6).
- Victor Donaldson: any cancellation of a Golconda: Inner Peace his
  controller played (its own 2-pool cancel included), Victor in play (in
  torpor too); offered once the canceled card is replaced, so the
  replacement cannot draw it; the library shuffled (59.12).
- Dark Influences: as Direct Intervention, played on another Methuselah's
  turn; its shield is any Dark Influences in play, whoever controls it,
  against a cancel of a minion card of another Methuselah than the
  canceling one (68.9).
- Touch of Clarity's "a non-combat card": a reacting vampire may cancel an
  action card as it is played, before its action is declared (71.26).
- Groundfighting cancels "a combat card … that would restrict this
  anarch's choice of strikes this round" — in the pool, a grapple leaving
  only hand strikes (Immortal Grapple), Drawing Out the Beast against an
  armed anarch (LSJ 20050221) and Sanguine Entrapment's barred dodge or
  combat ends (77.9); the canceled card's cost is paid (71.6).
- Hide the Mind [obf] "a combat card requiring Auspex": any, the player's
  own included (29.11).
- What a cancellation reaches: advanced rules §1.8.4.
- Andrew Stuart: as he plays a card at its [tha] mode, the top card is
  revealed first, before any other cancel (LSJ 20100728); one requiring
  [tha] at any mode (LSJ 20011204-3) cancels the card played — still played,
  its cost paid unless an action card (paid at resolution), replaced
  normally — and Andrew burns 1 blood; a play canceled as it opens is
  settled at once, with no window (Two Wrongs likewise) (77.4).
- Mithras (G3): +2 votes, no title (§3.15); once each action he performs, he
  cancels a reaction card played by a younger vampire — not an ally's, even
  played as a vampire — its cost not paid, a wake included (77.7).
- Rewind Time: [pre] a bleed against you, read live (after a redirect, not
  yours); [tem] any action card as played (ANK 20200813-2), not one played
  otherwise than from hand (RTR 20001020); [TEM] outside an action, never in
  combat (LSJ 20080618), another Methuselah's non-out-of-turn master card,
  its cost not paid, its player +1 master phase action (77.11).
- Death Seeker: cancels a combat card the opposing minion plays, as played,
  its cost unpaid; a canceled strike chosen again (LSJ 20100206); one per
  vampire each round; an end-of-round card counted in that round (ANK
  20180910-2, untested) (80.14).
- A Gehenna card canceled as it is played is still played (ANK 20190104)
  and fires the "if you play a Gehenna card" triggers (Jesse Menks, Marcel
  de Breau, Cyscek, Antara), though not put in play (owner, 2026-11-08,
  corrected; 111.2). Emergency Preparations' and Jan Pieterzoon's cancel ends
  the card's "do not replace" (111.4); Nedal's canceled combat card is
  replaced at once (LSJ 20080630; 111.50).
- Evil Eye [mal] cancels a strike card unpaid, the minion getting no strike in
  that exchange; [MAL] any action card, the actor locked; Treat the Sick Mind
  [OBE] cancels a card's own placement on a Dementation vampire, never a later
  one (owner) (113.85, 113.151).
- A card canceled as played is not offered for canceling again (116.123);
  Santaleous cancels master cards as often as he pays, its cost still paid
  (116.123); Shape Mastery cancels and bars a card by name (116.77).
- The Jones [SER] cancels a strike card as played, a card played at the maneuver
  step too, its "do not replace until" canceled with it, one superior a round, a
  canceled one counted (121.76).
- False Resonance: the canceled reaction unpaid, still played; [CHI]'s blood an
  effect, once this action, never at a card already resolved (121.43).
- A master card canceled as played by Sudden Reversal pays nothing, by the
  canceling card's text: The Eternals of Sirius at 4 pool does not oust
  (121.39). Swiss Cut grows with a canceled investment too (121.153).
- Pseudo-Blindness cancels the blocking vampire's target card in the mode
  played, its cost paid, an "as if from hand" play too; its [CHI] bars
  [chi]/[obf] modes in the block's combat (121.123).
- Meditative Grove canceling an action card (Bloodlust's frenzy on a Salubri
  pick): the action card's cost unpaid, though Grove prints "(cost is still
  paid)", its ruling naming non-action cards only (ANK 20260216) (owner)
  (121.180).
- Round 31's cards: Disengage cancels an opposing grapple card as played
  (122.51).
- Round 32's cards: The Erciyes Fragments: a card of any kind played from The
  Erciyes Fragments is cancelable as played, as Fleshforge Chamber's (LSJ
  20060106) (124.77); Hall of Hades' Court: [tem] cancels a younger
  non-Temporis vampire's reaction (124.104); Terra Incognita cancels a
  non-Laibon's redirect of a bleed to you for a blood, the canceled cost
  unpaid (124.230).
- Round 33's cards: Not to Be cancels an event out of turn, its master phase
  action on its player's same next master phase (125.150); Soul Decoration
  [OBF][VIC] cancels an Auspex card once each action, unpaid (125.199); Louhi
  cancels her predator's vampire's action card, unpaid, once each turn, never
  a card another card plays nor an ally's (125.126).
- Round 34's cards: Watenda cancels a combat card for its cost as the opposing
  minion pays it, every modification in, a pool cost in blood, the card's own
  cost still paid, once each combat in his own combat, going to torpor too (LSJ
  20091124, LSJ 20071015-2, ANK 20221021) (126.202).
- Round 35's cards: Denial of Aphrodite's Favor's canceled action card barred
  for its vampire this turn, the card over "free to attempt the same action
  again" (127.72); an out-of-turn master canceled as played pays Synesios
  nothing (owner) (127.206).

### 7.3 Costs and reductions

- When paid: a card's cost as it is played (a card) or as the action
  resolves (an action card, an action's own cost: D20, 3.6); a cost paid at
  resolution that became unpayable fizzles the action, paid as far as it
  goes (3.6; §10.2). A strike's blood as it is chosen, not refunded if
  dodged (62.16); Preternatural Evasion's burn as the strike is chosen,
  not offered with no blood (63.5, ANK 20200703-2).
- What may be paid: D3. A strike card its player cannot pay for is not
  offered (42.2, 58.17).
- Reductions (The Line, The Shard, Ravnos Carnival's and Ravnos Cache's
  counters, Regina Blake, Nergal, Focus the Blood, Inner Essence) are
  announced before the card's terms; a card unaffordable without them is
  offered only with them (36.1, 41.13, 60.7, 63.7). The Line and The Shard
  may be locked as the action is declared or on resolution (just before the
  cost is paid); never by a card canceled as played (ANK 20230620); a
  non-action card's Shard as it resolves. Counters are spent as the cost is
  paid — none by a blocked or fizzled action (36.1).
- The player orders reductions as they wish; payment from an alternate
  source (Carnival's blood counters; Cache's pool counters if the equipment
  costs pool, else blood) comes after (36.2).
- Reductions reach a card put in play or played by another effect (Piper,
  Contraband, a search) unless the reduction's text requires the card to be
  played normally through an action: The Line, The Shard, Ravnos Carnival,
  Ravnos Cache apply; Charisma's "recruit ally actions" does not (36.5,
  41.13). Searched equipment: offered or equipped if payable with the
  reductions it could take; once found, the reductions are offered, then it
  is paid (a pool cost may still oust) and equipped (38.5).
- A reduction "-1 pool" takes nothing off a blood cost (Anne-Marie
  Bourgeois, 41.13); Roger de Camden's is blood only (41.9); Regina Blake's
  blood is announced with the card like a reduction and burned as the cost
  is paid, only if something is left to pay (41.13).
- Nergal's reduction is his choice, of the card he uses it on — announced with
  that card, once each Methuselah's turn, spent only when that cost is paid
  (60.7) — off a bleed or political action card's cost at the action's
  resolution too, a redirected bleed included; left unpayable or canceled
  unpaid, unspent (93.9); declined as announced and the card unpayable without
  it as it resolves, offered there, once (96.3). Lord Tremere's Blood Sorcery
  reduction: any card requiring [tha] he plays (60.5). Ragnar Nordstrom's:
  wherever he pays the card's blood, combat cards included (42.5). Adana de
  Sforza's: 1 blood off a card played as a combat card, never off a "burn
  blood" effect (62.2). Inyanga's for recruiting an ally requiring a Gangrel
  (59.5).
- Surcharges: Unleashing the Bestial Soul [DOM]'s applies to the first
  reaction card paid for after it (23.4); Daria's and Marcellus's +1 are
  costs of the action (42.1, 42.6, 62.7, §8.3); Nergal (advanced)'s
  "reaction cards cost +1 blood": any played by another minion while he
  acts, a dual card only as a reaction (71.24, PIB 20150924-2); Scout
  Youngwood's +1 blood on reaction cards, paid with the card's cost (58.9);
  Djeneba's toll on strike cards (42.2); Libertas' surcharge on cards
  played using a Discipline (38.4).
- An X cost: X chosen as the card is played, halved (The Ankara Citadel)
  once chosen (70.17); Veil the Legions' X from 0 to the vampire's blood,
  burned at resolution (23.6). A "burn X blood" beside a fixed cost: X up
  to the blood left after that cost as paid, surcharges in (Terror Frenzy),
  announced reductions out (100.3).
- Split payments: Contraband's blood part chosen as the card is played
  (with the equipment's name), at most half the cost, pool the rest (29.6);
  The Gate of Acheron's payment one count of random ash heap cards, the
  rest pool (27.6); Cave of Apples' counters (35.2).
- Halving (The Ankara Citadel, Turkey): every card not played as an action
  modifier is halved, a dual card played as a reaction included; a dual
  card the acting bearer plays outside combat is a modifier, not halved
  (70.17).
- Cost alternatives "in pool or blood", the Edge, a Methuselah's ballots:
  §13.
- Whose cost, paid in what: advanced rules §1.7.6; paying what you can:
  §1.7.5.
- Strohmann, Badr: Nergal's shape (38.4) — the mode played; Strohmann's
  surcharge on [aus] reactions while he acts, his combat and referendum
  included (77.24).
- Ghede: his enter-combat action directed at the chosen minion's controller
  (D12); combat cards played using Serpentis (the mode played, 38.4) cost
  him 1 fewer blood, Eye of Hazimel's 1 more included (78.3).
- Walker Grimes: +1 pool on each master card his own controller plays
  targeting him (LSJ 20081124-1), folded with the haven surcharge (78.17).
- Helena (ADV): no blood cost for reaction cards played using Auspex or
  Dominate, any X (LSJ 20051117), a "burn n blood" effect still paid (D20);
  merged: Independent, an anarch token burned (ANK 20180524), immune to
  demons' damage — inflicted, never successfully: none lands (LSJ
  20010627; 116.138) — and +1 level of Daimoinon and Obtenebration (78.21).
- Marie Faucigny: non-weapon equipment 1 blood or pool less to equip, a
  locquipment's too (LSJ 20080109) (80.6). Menele (ADV): 1 fewer blood on
  minion cards (60.3) while any Methuselah's Helena is ready, read as paid
  (80.7).
- Jenna Cross: +1 blood once every reduction is off and blood is left
  (ANK 20200709) (104.14), before Regina Blake's payment; outside an action
  no pool card reaches the two (105.6). Salvador Garcia: cards requiring an
  Anarch or a baron, 1 off an Anarch's blood or pool (the pool first), a
  master card's or a non-Anarch's pool; never in torpor (104.15, 105.3).
- Dorinha's +1 blood on action cards, on top of a pool cost; Kali's pool-only
  reduction for a random discard, one reducer a play; Convento da Penha's 1 pool
  from other Methuselahs, a cost; Father Anthony's +1 blood on the Discipline
  cards of a vampire in combat with him (112.9, 112.18, 112.40, 112.45).
- Surcharges and reductions: Darlene Killian's +1 blood on her allies and
  retainers; Matthew's 1 pool off a master, spent as it is paid; Greater Curse's
  +1 on bleeds (at resolution) and combat cards (as played); Decompose [THN]'s
  presses; Cavalier reads the cost as paid, whoever paid it, a cost the Ravnos
  Carnival's counters pay wholly being no blood cost (owner) (113.13, 113.27,
  113.92, 113.78, 113.64).
- Soul of the Earth: any hire by its controller of an ally or retainer requiring
  a Gargoyle (owner); two copies for one hire asked (113.141, 113.142). Burned
  blood is an effect, never reduced: Ears of the Hare, Folderol, Voices of the
  Castle, Flames of the Netherworld, Lead Fist, Mole's Tunneling [SPI] (113.83);
  Amulet of Temporal Perception's blood spent as the card is announced, not
  refunded on a cancel (owner, 113.47).
- Zelios pays a location's pool cost with his blood, announced with the card
  (116.132); Jann Berger's reduction against a strike toll only as the strike
  is chosen (116.109); New Management's printed cost (116.63); an equipment's
  cost read with its bearer's reductions (Bulscu, Ivan Krenyenko) (116.102); a
  location's, blood or pool, a locquipment too, less its controller's standing
  location reduction in effect now, a reduction paid at the play not counted
  (Therbold Realty: Bulscu, Dominique; LSJ 20091124, LSJ 20080107) (corrected
  2026-11-20, Batch 126: 126.7, 126.37, 126.67).
- Retain the Quick Blood stores a Celerity or Quietus card's paid cost,
  surcharges included, never a burn effect (121.126); always, nothing asked,
  with two or more copies its controller picking the one taking each payment
  (121.127).
- Will-o'-the-Wisp [CHI] with no pick costs 1 (X-1 >= 0), as Command the Legion
  (owner) (121.175).
- The Path of Blood and The Path of Paradox as The Path of Bone (121.113). Alan
  Sovereign (ADV) pays an equip's pool from investment counters, a source
  Concealed Weapon does not see as a reduction (LSJ 20080125) (121.1).
- Izhim abd Azrael: [qui] cards by the mode played, weapons 1 off whichever they
  cost (121.70).
- Margaret Milliner's [for] surcharge and Sajid al Misbah's [qui] reduction on
  cards played using the Discipline (121.94, 121.135).
- Round 31's cards: Concealed Weapon reads Jennifer Vidisania's weapon reduction
  before its cost check (122.33); Conrad Adoula taxes younger vampires'
  reactions a blood (122.35); Jane Sims pays +1 blood for a card not played as
  combat (122.91); The Path of Metamorphosis discounts Vicissitude by one blood
  (122.135); The Path of Night and the Feral Heart discount their clan's cards
  (122.136); Uta Kovacs pays one less blood for cards played using [tha]
  (122.202).
- Round 32's cards: Alastor's half cost: each half its payer's reductions, the
  pool half the caller's, the blood half the chosen vampire's (owner) (124.7);
  Kiss of Lachesis [TEM]'s half cost takes the reductions, halved before the
  discounts (36.5) (124.131); A searched ally (Antonio d'Erlette) takes the cost
  reductions before its cost is paid: The Shard, Tshwane, Sunset Strip (LSJ
  20090920-2) (124.13); Powerbase: Tshwane takes 1 pool off any card its
  controller plays, a minion card, Piper's and a searched ally too, locked from
  announcement to payment, unlocked if canceled (124.175); Redcap Wilder: an
  employ action card's own mode reduction applies to the action's cost
  (124.186); Aversion [val]'s pool an effect, not a cost (124.21); High Orun
  lowers Discipline cards' blood costs for the action, never an effect's blood
  (124.109); Rosemarie pays one more blood for combat cards played without
  Fortitude, a 0-cost one too (124.197); an ability whose discard terms the hand
  cannot pay is not offered (D3; Velya's press, 13526ce) (124.262).
- Round 33's cards: Azaneal: 1 off an action card putting a vampire in play
  (76.18) (125.30); Black Cat's pool off equipment, pool only (125.38);
  Magdelena Schaefer's +1 blood on a card played in a [tha] mode (42.2)
  (125.129); Mitru the Hunter: 1 blood less on a [cel] mode (125.143); Rex
  pays +1 blood for combat cards by the type played as (125.179).
- Round 34's cards: Thin-Blooded Seer doubles blood costs before reductions
  (PIB 20150917), an X cost once chosen (70.17) (126.186); Miller Delmardigan's
  [cel] cards 1 blood less, the mode played (126.131).
- Round 35's cards: The Path of Typhon discounts Serpentis modes' blood costs
  for any Methuselah's Ministry (127.161); Gabrin's [chi] cards 1 blood less
  (127.95); Regina Giovanni's -1 on allies and retainers however played
  (127.179); Wave of Lethargy taxes cards giving a maneuver or press, +1 once,
  abilities untaxed (the 2007 text, ANK 20200408-1, D34) (127.231); Eruption
  of Vitae's X capped by the hand and the blood after its cost (127.84);
  Succulent Vitae burned as the reduced [qui] cost is paid (127.201).
- Round 36's cards: Masochism's counters pay any played card's blood cost
  (`CostSource::HostCounters`) (128.110); Dragos waives the whole blood cost of
  a card played as a combat card, surcharges included (Terror Frenzy, LSJ
  20090107), never a "burn blood" effect (128.131); Little Tailor of Prague's -1
  on what he recruits or employs himself (128.139); Walks-With-Might's +1 on his
  controller's master cards (128.86).

## 8. Actions

Advanced rules §3.1 (announcement and targets), §3.5 (NRA), §3.8 (provided
actions), §3.9 (mandatory actions), §3.10 (changing the acting minion).

### 8.1 Announcement: targets and terms

- Everything the action names is chosen as it is announced (D1); the
  targets are re-checked at resolution: gone, moved, no longer ready or
  younger → successful, no effect, not paid (17.4, 26.1, 60.10; §10.2).
- Legality at announcement: an action sure to aim at an illegal target is
  not offered; one whose object comes from a choice or randomness at
  resolution (Vast Wealth's search) may be taken even if it will fail
  (17.4). A play is masked when its terms cannot be met (43.1, LSJ
  20100129).
- Per-card announcement readings:
  - Lenelle: both cards named at announcement (LSJ 20000222); not offered
    with an empty hand or ash heap; a named card gone by resolution:
    successful, blood paid, no exchange (17.1).
  - Feast of the Soul's Secrets [DOM]: the younger target (one's own may be
    in torpor) chosen as the card is played; younger than the acting
    vampire (26.8).
  - Grooming the Protégé: the giving vampire (not locked) and X (1–3, never
    above its blood, Batch 124) named at play; it gives what it still has at
    resolution (33.4).
  - Minion Tap: the amount announced at play, 0 up to the vampire's blood
    then (an empty vampire a legal target); what is left is taken at
    resolution (38.1, LSJ 20100216).
  - Psychophagia's ally (whose ash heap, then which ally; an ousted
    Methuselah's does not count), Hel-Blá's ally (offered only while her
    Methuselah's ash heap holds an ally requiring Hecata or printing
    Oblivion): named as declared, gone by resolution: no effect (32.12,
    41.6).
  - Giovanni del Georgio: the card named as announced (two copies in his
    prey's ash heap; not offered without such a pair); both removed at
    resolution as its cost — fewer left, it fizzles, nothing removed
    (59.1, 117.3).
  - The Sargon Fragment: the card named in the bearer's controller's ash
    heap as the action is announced; not offered with an empty ash heap; an
    ally bearer gets nothing ("this vampire") (60.17).
  - Malgorzata: the vampire receiving the blood is the action's target, the
    one removed named as it is announced; either gone, nothing (60.10).
  - Loki's Gift [PRO]: the vampire chosen as the card is played (68.17).
  - Shroud of Decay [OBL]: playable only with ≥ 7 cards in the prey's ash
    heap, re-checked at resolution (fewer: fizzles) (26.4); burned vampires
    count (42.7).
  - Trochomancy: the removal is the price — not playable unless the target
    Methuselah's ash heap holds the cards (67.7).
  - Line Brawl [cel]'s "another Methuselah" is any other seat; Rewilding may
    target one's own location (undirected), burning one's own 2 pool; Touch
    of Valeren [ACTION]'s "a minion" is any minion, directed when another's
    (26.3).
  - Puppet Master's "a younger vampire" may be one's own (undirected,
    no-op); Deep Song [ANI]'s "a vampire" is another Methuselah's ready
    vampire (27.2).
  - ECTU Operative's "burn a vampire in torpor as a Ⓓ action": any torpid
    vampire, another's (directed) or one's own (undirected); out of torpor
    by resolution: fizzles (38.2).
  - Phantasmagoria's "put this card on a minion": any minion, one's own
    included (undirected) (32.5).
  - Baltimore Purge's Ravnos +1 stealth is read as the action is announced
    (63.13); an action card's conditional stealth is read then and skipped
    at resolution (63.17).
- Katherine Wiese's younger vampire targeted as she announces (owner); Aaron
  Fletcher's stored card named as the equip is declared (112.19, 112.32).
- Precision's name chosen as declared among every library name (owner) (121.120,
  121.121); Possession's, Whispers from the Dead's and Khazar's Diary's card
  named as declared (121.118, 121.173, 121.80).
- Round 31's cards: Esbat: two blood to one vampire or one to each of two
  (122.60).
- Round 32's cards: Blessed Audience [MEL]'s capacity points computed from the
  picks, announced with them, re-read at resolution (124.33); Clio's Kiss:
  [tem] names both cards as announced (LSJ 20011023) (124.45); Sires Command's
  pair of Laibon of one clan and controller, each re-checked at resolution
  (124.210); Unburdening the Bestial Soul: an announced blood amount is capped
  by the giver's blood at play: Unburdening the Bestial Soul, Grooming the
  Protégé (124.240).
- Round 33's cards: Inquisition picks bishops of any Methuselah as played,
  directed at each pick's controller (125.108); Shared Nightmare [CHI] picks
  exactly three, not offered with fewer (owner) (125.190).
- Round 34's cards: Imogen names the Methuselah and a library card of the ash
  heap at announcement, the hand card random at resolution; an exchange, not a
  discard (LSJ 19971027) (126.94).
- Round 35's cards: Carlotta names both cards as she announces (LSJ 20000222)
  (127.58); Pochtli's ash heap cards named at declaration, 0 to 2 (127.164).

### 8.2 Directed actions

- What is directed: §3.4. Who may block a directed action: its target
  Methuselah; an undirected one: the acting Methuselah's prey and predator
  (6.8, rulebook "Blocking").
- Bars on being targeted: Secure Haven's minion — other Methuselahs'
  actions (card actions, granted ones, rescue, diablerie) cannot target it,
  a referendum's terms can; choosing it at play costs 1 pool more (35.1,
  ANK 20221019-3). Veneficti: not the target of a directed action of an
  ally or of a vampire of capacity 6 or less, read as it is offered (62.30).
  The Guardian's directed actions are barred wherever an action is
  declared: bleeds, rescue or diablerie of another Methuselah's vampire,
  action cards and granted actions aimed at another Methuselah, their
  minion or card (41.5).
- Intercept "against actions directed at Mithras or a Mithraic Mysteries
  card or member" (Mithraic Cultist): a directed action whose target is
  Mithras, a member, The Mithraeum or a Mithraic Cultist (34.8).
- Unleash Hell's Fury is offered against an action directed at its
  controller, an action at a card of theirs included (60.21).
- Vaticination: directed at every other Methuselah, each hand a target, any
  of them may block; the hand chosen, then the card, replaced unseen (PIB
  20121031) (owner) (80.35). Smash and Grab [ani]: at an ally or a retainer,
  directed at its controller (LSJ 20090324); an ally burned so is burned by
  a Ⓓ action (ANK 20220507) (80.29).
- Burning another Methuselah's card is directed at them, one's own
  undirected (Black Hand Ritual, LSJ 20090324; 111.28); a card's modes aimed
  at one's own minion or card undirected, never at the actor itself:
  Principia Discordia, Reformation [ser] (no steal), Sleep of Reason, Songs
  of the Distant Vitae [qui] (111.39).
- Durok: a minion or card of his controller's targeted, never a bleed of the
  Methuselah; O Grande Arquiteto's corruption on a minion of the target
  Methuselah (112.10, 112.23).
- Directed at a card's controller: Blood Tempering on another's equipment,
  Barrenness and Minor Curse on another's minion, Annazir at the card's
  controller not its bearer; Defender of the Haven's +2 against any directed
  action (113.6, 113.49, 113.79, 113.111).
- Round 32's cards: Cleansing Ritual: [obe]'s card target's controller the
  directed one (D5) (124.44).
- Round 33's cards: Bloodstone on another Methuselah's minion is a directed
  equip, still an equip (D12) (125.41); Fire Dance directed by its target's
  controller (RTR 19980707) (125.80); Pariah: leave torpor an undirected
  action (LSJ 20050508) (125.153); Rabbat blocks only actions aimed at her or
  a card on her (125.171).
- A directed action includes the rulebook Red List hunt and an imbued's burn
  at another's minion (125.15).
- Round 34's cards: Celestial Harmony [AUS] directed at every other Methuselah
  (80.35), its target hiding one card as it resolves, a look noted (126.45);
  Watch Commander needs a directed action, read live (126.199).
- Choosing another Methuselah's card in play directs the action at them, the
  card its target (35.1, LSJ 20031010, D12): Guard Duty choosing another's
  location is directed, legal, and does nothing (127.14, 127.105).
- Round 35's cards: Powerbase: Madrid's counter burn directed at its
  controller (6.8) (127.165); Anisa's predator or prey re-read at resolution,
  a fizzle (127.39); Haunt [NEC] directed at the location's controller
  (127.109); Felix "Fix" Hessian burns a location, directed at its controller,
  his own undirected (LSJ 20090324) (127.89).

### 8.3 An action's costs

- An action's cost — the action card's cost, the rulebook action's
  (rescue, leave torpor, become Anarch), a granted action's printed cost,
  a surcharge on the action — is offered only if payable as announced and
  paid as it resolves; a blocked action pays nothing; unpayable at
  resolution, the action fizzles (3.6, 42.1, 42.6, 55.3, 58.1, 62.7, 67.5,
  69.8, 52.10).
- Daria's "directed actions cost her +1 blood" is a cost of the action
  itself, not of a card: a plain directed bleed costs her 1 blood, a
  directed action card its cost plus 1; payable with the action's own blood
  cost as announced, paid as it resolves; her undirected actions are
  unaffected (42.1). At resolution the +1 is paid first: unpayable by then,
  the action fizzles; paid, then the card's own cost unpayable, it fizzles
  with the +1 paid and the card's cost as far as her blood goes; the
  target gone, neither is paid (42.6, 17.4).
- Marcellus: an action cost as Daria's, on every Nosferatu's political
  action, card or granted, any Methuselah's; his readiness read at both
  points (62.7).
- Hiram "Hide" DeVries: an action cost as Daria's, on any minion's action
  burning a location his controller controls (a card's target, a granted
  burn, a location's own burn action), his own included; locked, he still
  taxes, in torpor not (116.137).
- Ambrosio Luis Monçada's "actions directed at him cost 1 additional pool":
  the acting Methuselah's pool, paid with the action's cost as it resolves
  (not if blocked); paid down to 0, they are ousted as the action's effect
  resolves, before a combat or referendum it leads to (69.8, corrected
  2026-11-19, Batch 125: 125.12).
- War of Ages' "as a +1 stealth political action that costs 1 pool": paid
  as the action resolves (52.10). Eulogio Sánchez de los Reyes's 1 blood:
  the action's cost, at resolution, not if blocked (55.3).
- Not costs: Hunting the Quarry's card burned as the granted action is
  declared (its target the minion it was on; gone, the action fizzles,
  54.4); Heartrender's "remove itself from the game", paid as the action
  succeeds (blocked, it stays in play, 55.4).
- Forced Awakening's blood is burned as the action begins to resolve —
  successful, fizzled or failed; a block and its combat are the action's
  resolution, so the blood burns then too, once (30.2, LSJ 19990421).
- Rescue: 48.8 (§11.6).
- Paid as the action resolves, unpayable a fizzle: Evil Jensen's 2 pool,
  Josette's 2 blood, Shatter the Gate's Edge, Safe Passage [OBE]'s toll (113.14,
  113.22, 113.139, 113.131).
- Talbot's master card and a political action card's printed pool are costs paid
  as the action resolves (D20) (116.126, 116.136); Tryphosa's surcharge on
  Malkavian bleeds (116.127); Themistocles's blood (116.119).
- A granted action's printed blood (Bakr, Jayakumar, Saankaláxt, Hel-Blá)
  payable as the action is announced, toll or not, else not offered (121.9,
  121.72).
- Round 31's cards: San Nicolás taxes actions directed at its Lasombra; burned,
  damages him (122.166).
- Round 33's cards: Lorrie Dunsirn's surcharge, a last pool paid with the
  effect (125.125, 125.12).
- Round 34's cards: Bureaucratic Overload's +1 blood on every political action,
  granted referendums included, a surcharge at resolution (42.6, 117.2), none
  on a blood hunt (126.38).
- Round 35's cards: Gisela Harden's grown X paid as far as it goes, a fizzle
  (3.6, 117.1) (127.101); Powerbase: Rome's move of up to 2 blood chosen as
  the action resolves (111.13) (127.166); Kalinda (G2)'s bleed action paid at
  resolution, a blocked one unpaid (127.128).

### 8.4 An action's stealth

- The rulebook actions carry their printed stealth (hunt +1, become
  Anarch +1: 58.1); political action cards +1 by default; an action granted
  by a card in play has only the stealth its text prints, directed or not
  (6.2, 6.8, 40.11: Rise of the Nephtali's Liaison action has none).
- Veil the Legions [OBF]: X chosen at play (0 to the vampire's blood),
  burned at resolution; the next X actions of the Methuselah's minions this
  turn get +1 stealth, counted as announced (an action canceled before
  resolution still counts, 64.4); "only one at superior each turn" is one in
  all, game-wide, a turn being one player's turn (23.6).
- The Khabar: Community's "+1 stealth when bleeding": during bleed actions
  only (33.9).
- A bleed action card's "+1 stealth action" is the action's stealth from
  its announcement (Illegalism [chi], The Platinum Protocol [obf], Night
  Moves) (104.5).
- Psychic Veil's standing stealth for the turn (116.71); Keep it Simple's X the
  stealth as it resolves (116.52).
- Divine Image's -1 stealth with no need; Fata Morgana's stealth option only
  when needed (121.30, 121.46); Mantle of the Moon makes any action unblockable
  (121.92).
- Chavi Oraczko's and Dmitri Borodin's stealth once an action, when needed
  (121.21, 121.31); Halim Bey's standing stealth for his mummies (121.62).
- Phaedyme's standing stealth bleeding a Methuselah with a ready Camarilla
  vampire, live (121.115).
- Round 31's cards: Hidden Pathways: +1 stealth on non-bleed actions directed at
  the prey (122.79); Humo gives Greensleeves +1 stealth once each action
  (122.81); Joseph Cambridge: +1 stealth on political actions (122.92); Marijava
  Ghoul: +1 stealth on actions played with a Presence mode (122.119); Rain
  sneaks on Methuselahs controlling no ready titled vampire (122.151); Stealth
  Ritus burns another Sabbat vampire's blood for stealth (122.184).
- Round 32's cards: Swiftness of the Stag [SPI] an action modifier only,
  stealth when needed (124.228); High Aye's stealth only when needed, +2
  undirected, read as played (124.108); Soar's stealth on an undirected action
  only (124.213); Gualtiero gives another Giovanni's Necromancy action +1
  stealth as it is announced, even if not needed, once each turn either branch
  (124.102); Iniko's +1 stealth stands on every action of his (124.117).
- Round 33's cards: Dylan's +1 stealth on bleeds only (125.72); Natasha
  Volfchek's +1 stealth on any political action, a card's too (125.146).
- Round 34's cards: Carthage Remembered's +1 stealth for Brujah (not antitribu)
  effective princes and justicars on bleeds only, read live (126.42); Forest of
  Shadows' X capped one above the attempting minion's intercept, checked at
  use, again once unlocked (TOM 19960109) (126.78); Nosferatu Performance Art's
  +1 stealth read live on the actor's capacity, an action card's conditional
  stealth read in the action's stealth (126.138); Sela's +1 stealth against a
  Methuselah with a ready bishop, the bishop title only, any directed target
  (126.170).
- Round 35's cards: Fidus +1 stealth on undirected actions (127.92); Giuseppe
  +1 stealth on his employer's [nec]-mode actions, an ally employer none
  (127.102); Raful al-Zarqa's stealth once each action, when needed (127.174);
  Draba burned by its controller during the attached minion's action, a fixed
  reduction of the stealth then (127.76); Lithrac +1 stealth on any action to
  enter combat (127.139); Shroud Mastery [nec] stealth only when needed, [NEC]
  as the action is announced (127.192); Spider-Killer's +1 stealth a standing
  bonus (127.193).

### 8.5 No repeat action (NRA)

- A minion cannot perform the same action twice per turn, successful or
  not; the trigger is resolution — a blocked action or a failed
  referendum's action resolved; an action canceled as announced (Direct
  Intervention) did not and may be retried (1.4). An action canceled before
  resolution (The Kiss of Ra) leaves no mark, unless it was blocked then
  continued before (64.4, ANK 20211015).
- Identity: a card from hand = the card's name, per minion; a card in play
  = the copy (two Anarch Revolts = two actions); each action a card in play
  grants is its own (Open War, Haven Uncovered's two; 1.4, 32.1, LSJ
  20100909); a granted referendum's "same political action" ban uses the
  same identity — another copy's referendum stays open (6.2, LSJ 20020201).
- Type cap: one bleed and one political action per minion per turn,
  whatever provides it; other rulebook actions are exempt (a minion may
  hunt twice) (1.4).
- Card text "cannot perform the same action again this turn": for a card
  action, the ordinary identity; for a rulebook action, the same kind at
  the same target (rescuing a different vampire stays open, RTR 19950509)
  (23.2); Change of Target's also covers the rulebook actions NRA exempts
  (1.4).
- The equip-from-own-minion action is NRA-exempt and repeatable, but
  fetching the same equipment again is "the same action" for such texts
  (1.4).
- Evan Klein's tails: the acting minion still locks, the action counts for
  NRA and the bleed and political caps; cost and blocks are skipped;
  as-announced plays remain possible before the flip (16.6).
- Mask of a Thousand Faces: the masker takes the action's NRA marks
  (58.13).
- One action of two kinds, once whichever kind: Annazir, Tanginé (113.6,
  113.37).
- Round 35's cards: Amam's and Powerbase: Rome's two actions not
  cross-restrictive (LSJ 20100909) (127.32); Red Herring's NRA over all its
  player's vampires (127.177).

### 8.6 Actions provided by cards in play

- A referendum or action granted by a card in play is that kind of action
  in every respect: it locks, is blockable, counts toward the caps; NRA by
  copy; only its printed stealth; no calling card, so no card vote (6.2,
  46.2); Delaying Tactics cancels it (6.2).
- "Minions can burn this card as a Ⓓ action": 6.8. Powerbase: Madrid's
  burn of all its counters as a Ⓓ action is offered with no counter, a
  legal no-op (73.3).
- Mobile HQ's granted action enters combat with a ready vampire of another
  Methuselah (38.6); a regent's "Sabbat vampires can enter combat with this
  vampire as a Ⓓ action": another Methuselah's Sabbat vampire (52.6).
- The Red List: the master phase action marks another Methuselah's Red List
  minion (one's own is not offered); the action to enter combat with it is a
  +1 stealth Ⓓ rulebook action, once per vampire per turn, its 1 blood paid at
  resolution (67.5). Big Game reads Red List live, printed, made or a card's
  (71.22, corrected 2026-11-19, Batch 125: 125.2).
- Society of Leopold's move action targets any other vampire, any
  Methuselah's (directed when another's), the card moving on success
  (59.3). Ephor's action targets any vampire whose title is contested,
  which loses it; its rivals' claims return free in their unlock phase
  (59.13). Maabara's burn is an action directed at its controller (71.12).
- "Use a master phase action to …": D9.
- The Oath's action needs a counter from its giver already (116.65); Scourge's
  rush (116.75).
- Round 31's cards: Sabbat Inquisitor burns a Blood Sorcerer off a crypt's top
  (122.164).
- Round 32's cards: Masai Blood Milk's 'burn this card' action burns it as it
  resolves, kept if blocked (87.39), its strength outliving it (D33)
  (124.139); Ghoul Messenger's move, +1 stealth, directed when another's;
  blocked, it burns among the 'if blocked' effects, no combat (124.95); Falhu
  Shibaba's lock-and-skip action, taken by any Methuselah's Laibon, Falhu
  included, directed when another's, its 1 blood paid at resolution (124.81).
- Round 33's cards: Keystone Kine's ally burn awards a Red List trophy
  (125.117); Priority Shift lifts every Red List source, burning the cards
  that make it so (125.168); Trumped-Up Charges makes its minion Red List only
  while on it (125.223).
- The Red List: a minion is Red List when made so (Public Enemy, Samuel
  Haight's referendum), while a card on it makes it so (Trumped-Up Charges),
  or by its printed trait (a crypt card's, an ally's: Ossian), unless lifted;
  every reader reads that; Priority Shift lifts every source, burning the
  cards that make it so; a later Public Enemy or Trumped-Up Charges makes it
  Red List again (125.2; corrects 64.6, 71.22).
- Round 34's cards: Chalice of Kinship's action needs the title live, fizzles
  without the Chalice (RTR 19960221), feeds each other ready Sabbat vampire
  (126.46).
- Round 35's cards: The Ghouls of Plaza Morería's granted action names its X
  as announced, taking what is left at resolution (127.99).

### 8.7 Mandatory actions

- Ordering: 17.2. A mandatory action holds the minion phase until taken;
  other actions wait (Elen Kamjian's bleed while she controls a locked
  minion — any minion, torpor included — and has not bled this turn; with
  0 blood the rulebook hunt takes over, her bleed owed still if she
  unlocks after it with blood (88.6); once she bled she declares no
  action but may block and react) (17.1).
- Must hunt: a new vampire of Childe of the Revolution must hunt, even with
  blood, at once when that is its only option (28.1); a card hunt
  discharges it (32.13, 63.2); Week of Nightmares' Ravnos must take the
  special hunt, and with no target takes no action (other minions act)
  (28.8). Advanced rules §3.9 (stuck, recurrence).
- Chain of Command's vampires must bleed, the minion phase withheld while
  one can (111.10); Cry Wolf must enter combat (17.2's shape; 111.22).
- Round 31's cards: Lunatic Eruption forces a rush on the prey before other
  actions (122.114).
- Round 32's cards: Massassi's Honor hands a blocked action to another Osebo
  who could take it (the action card's Disciplines and clan, checked as
  chosen), his next action, mandatory, before any other (124.142);
  Uncontrolled Impulse: card-imposed mandatory actions count mandatory for
  those readers (124.142).
- Round 33's cards: Undying Thirst leaves only diableries while a victim lies
  in torpor, read live (125.230); Phillipe Rigaud must take a diablerie action
  while one at an older torpid vampire is offered; any diablerie discharges
  it, at his own Methuselah's vampire too (owner) (125.162, 125.163, 125.164).
- Round 34's cards: The Portrait's forced bleed is cardless, its +1 bleed and
  +1 stealth on that bleed and its taker only (LSJ 20020221, LSJ 20030922)
  (126.146).
- Round 36's cards: Triole's Revenge forces a hunt as its Ventrue's first action
  each of its controller's minion phases, other minions acting first (128.117);
  Shock Troops' vampires must hunt the turn they are created (128.71).

### 8.8 Changing the acting minion

- Mask of a Thousand Faces: the masker must be capable of the action's kind (not
  a granted action, a torpor action or one needing a locked minion), of its
  action card (clan, Disciplines, title and sect requirements) and of each card
  the acting minion played on it (clan, one of its Disciplines); the masked
  minion's inherent stealth on the action bars it, "not even a minion that has a
  similar stealth bonus" may mask (RTR 20041202); [OBF] only when stealth is
  needed (owner 2026-10-09) (58.13). No Mask take-over of a blood-cursed
  vampire's diablerie (63.1), nor once a card on the acting minion applied its
  effect to the action (Aching Beauty's burn, 76.17).
- Deep Song [ANI]'s "considered the acting minion": the target takes the
  acting side in that combat (its Methuselah acts first each step); effects
  on "this acting vampire" (Invigorate [pro], Form of Mist's continuation)
  stay with the vampire that took the action (27.5).
- A crypt slave (Tupdog, Chalcedony, Sheela Na Gig, …): as a vampire of its
  master clan controlled by its Methuselah is blocked, it may lock to fight
  the blocker instead — the acting vampire unlocked, the canceled combat's
  riders gone (62.14, advanced rules §5.7.2, 113.2).
- Advanced rules §3.10.

## 9. Stealth, intercept, blocks

Advanced rules §3.2 (stealth and intercept), §3.3 (blocking).

### 9.1 Who may block

- Directed: the target Methuselah's ready minions; undirected: the prey's
  and predator's (6.8, §8.2). A rush's target's controller alone (17.3).
- Unlocked or woken (2.4, §14.1); locked minions attempt only with a card
  saying so (forced attempts, 42.8).
- Netwar: [aus] after the target's block decision, [chi] another minion that
  can block this action unlocked and attempting (an attempting one too;
  Ambush's target unlocked still blocks), [dem] to the player's attempting
  minion when needed (104.6), on an undirected action too (105.4). Boss
  Callihan's -1 intercept against an acting Sabbat vampire, read live
  (104.10).
- Card readings: Anneke's Methuselah is an eligible blocker against any
  action by a vampire of another Methuselah, for her alone; her other
  restrictions stand — Seduction, her Methuselah's decline, allies acting
  (62.9). Mylan Horseed's "cannot block vampires" leaves his blocks of
  allies (57.10). Allies may block with The Signet of King Saul, its
  capacity read live at the attempt, Discipline masters counting; any
  action of the bearer (59.15). Under Seeds of Terror an ally cannot
  attempt ("burn 1 blood", blood only; Unthinkable Humiliation prints
  "blood or life") (53.2); under Ni Dieu ni Maître [for] an ally attempts
  free (70.12).
- A minion stolen mid-attempt: the attempt fails without barring it; its
  new controller may attempt with it if eligible (27.3).
- A blocker locked during its own attempt fails it (Alexandra, 62.3;
  Marciana, 69.7).
- An attempt under way fails when the action becomes one its minion cannot
  block: the bars on blockers are read live against it as each effect
  resolves in the action (owner, 92.1): Daring the Dawn [FOR] played into
  a vampire's attempt fails it, an ally's stands; failed so, the minion is
  locked under Faceless Night [OBF] (92.2), and The Kiss of Ra never follows
  Daring the Dawn (92.3).
- Aisling Sturbridge: a younger Tremere of any Methuselah is no block
  candidate, read live (80.1). Karsh (ADV) cannot block an infernal vampire,
  read at the attempt (80.5). General Perfidio Díos: 1 blood to unlock and
  attempt to block an action directed at his controller's location, several
  times an action (LSJ 20030605), not bound by "only when needed"; unlocked,
  a legal no-op shown with opportunities on only (owner) (80.4).
- Bars and openings: Cheat the Fates bars minions without Temporis; Lord of
  Serenity [for] opens the block to every other Methuselah's vampires; Morphean
  Blow's minion neither acts nor blocks; Toy neither, yet fights as a slave;
  Member of the Entourage acts not (113.66, 113.106, 113.113, 113.39, 113.110).
- Day Operation: vampires cannot block, an attempt under way fails at [FOR]
  (116.31); Special Report's forced block (116.80); Force of Personality taxes
  vampires, bars non-zombie allies (116.39).
- Open Dossier: a locked contract holder attempts once without waking, +2
  intercept even if not needed, the prey/predator/target rule kept (121.110);
  Fillip's "as though unlocked" a wake, offered in an action card's as-played
  window (121.48).
- Nakhthorheb's corrupted cannot block him, his controller's counters read at
  each attempt (121.102); Sajid al Misbah cannot block older vampires, by
  capacity, live (121.135).
- Round 31's cards: Caroline Bishops cannot block non-Camarilla vampires, sect
  read live (122.29); Ryszard cannot block titled vampires (122.163); Sha-Ennu
  unblockable by vampires of capacity 3 or less (122.172).
- Round 32's cards: No Secrets From the Magaji's locked attempt against
  vampires while its host holds a magaji title, read live, burned on a failed
  attempt (124.152); Infection [THN]'s victim, struck successfully, cannot
  block its player (124.115); Falcon's Eye [SPI] blocks as Eagle's Sight
  (124.80); King's Favor: its acting vampire may not block that Guruhi
  (124.130); Neutral Guard [OBE] bars allies and younger vampires (124.149);
  Predator's Mastery [ABO] bars non-mortal allies and vampires of capacity
  below 5, live (124.178); Strange Day bars vampires, not allies, once a game
  across the table (124.224); Antoinette Dubois cannot be blocked by a
  Toreador or Toreador antitribu, any Methuselah's, read live (124.12); Yseult
  cannot block vampires of capacity 5 or more (124.257).
- Round 33's cards: Incriminating Videotape's chosen minion cannot block its
  bearer; only the prey's minions may block its equip (125.106); Polaris
  Coach's 'actions … not directed at this vampire' bars blocks and reactions
  off his own target (125.165); Veiled Sight [chi] the stealth to 0, [CHI] in
  the block's combat, by a vampire attempting to block, as Pseudo-Blindness
  (121.123) (125.237, 125.238); Blood Bond bars only the vampire that played
  it from blocking its bearer (125.40); Red List's target cannot block from
  the declaration (125.177); Shared Nightmare's picks cannot block (125.189);
  Sonja Blue blocks as an ally (125.196); Rabbat a block only at an action at
  her or a card on her (125.171); Valerius Maior (ADV) bars [chi]/[obf]
  modifiers and combat cards from his block attempt to the action's end (LSJ
  20050607-1) (125.233).
- 'Cannot block undirected actions' (Allonzo Montoya, Benedict Giovanni,
  Phillipe Rigaud) reads the action's own directedness, the same for every
  Methuselah (LSJ 20080809) (125.6).
- Round 34's cards: Communal Haven: Temple's +1 intercept only for its
  controller's Sabbat blockers against an action targeting a Sabbat vampire
  they control, a bleed of them not one (126.53); Kaymakli Barrier's vampire
  blocks no undirected action, directed actions at it +1 blood (Kuta's toll)
  (126.100); Speed of Thought bars blockers without Celerity, allies too
  (113.66's shape) (126.178); Volker cannot block a primogen, the effective
  title (126.198).
- Round 35's cards: Enzo Giovanni lifts only who may block another
  Methuselah's political action (127.81); Blackmail bars its vampire from
  blocking the card's player (127.48); Clan Loyalty cancels a same-clan block
  and bars the clan's blocks for the turn, the clan fixed as played (127.61).
- Round 36's cards: a clan barred from blocking one vampire (Artistically
  Inept's Toreador, exact clan, every Methuselah's, live) (128.47); Sacré-Cœur's
  "allies cannot block" only on a vampire bearer (128.83); Eyes of the Serpent
  [ser]'s ally bar (128.11); Destructive Secrets bars a minion from blocking a
  clan until the turn ends (`blocker_clan_bans`) (128.107); Immaculate Vitae's
  hunter cannot block its reactor (128.30); Vaulderie fails a Sabbat vampire's
  attempt (128.118).
- Round 37's cards: Cloak of the Abalone bars every Methuselah's Toreador and
  Toreador antitribu from blocking its bearer, the clan read live (129.5).

### 9.2 Only when needed

- Gaining stealth is legal only while a block attempt is pending with intercept
  ≥ stealth; intercept only while stealth exceeds it; a play once it is no
  longer needed is illegal, but once needed a play may give more (a threshold,
  not a cap: 88.7); no pre-emptive stealth without an attempt (3.2, 1.6,
  advanced rules §3.2.1). It applies to cards, printed abilities and in-play
  abilities alike: Abraham DuSable, Daria (lock while the acting Nosferatu —
  anyone's — needs stealth), Oskar Anasov (15.2); Saatet-ta (44.3); Maila, once
  each of her Methuselah's turns (57.2, ANK 20230122); WMRH Talk Radio, the
  minion attempting to block, whoever controls it (34.1); The Rumor Mill, any
  ready vampire, once (34.2); Monastery of Shadows' lock, by any Methuselah
  controlling it (50.4); Under My Skin's burn, in any later action (60.12); Bowl
  of Convergence (9.6); Shadow Cast's burn (24.5); Nergal (advanced)'s stealth
  burn, once each action (79.1); Mask of a Thousand Faces [OBF] (58.13); Mind of
  the Wilds [ANI][AUS] (64.5).
- Exceptions by text: "even if … not yet needed" (Form of the Cobra
  [PRO], Paths in Two Worlds, Form of Mist's continuation, Creepshow
  Casino; Organized Resistance, Second Tradition) (3.2, 2.4); Predator's
  Transformation [abo]'s +1 stealth as the action is announced, even if not
  needed (64.8); standing bonuses of cards in play (Loup, playable with no
  attempt, LSJ 20011214-2: 3.2, 51.7).
- Bonding [DOM]'s superior mode (+1 stealth and +1 bleed) only when
  stealth is needed; its [dom] bleed bonus alone before any attempt (8.1,
  TOM 19951109). Revelation of the Serpent: 25.3.
- Gathii's reveal is usable before stealth is needed; the +1 stealth then
  not gained (15.1, ANK 20231031). Enchanting Gaze: while a minion with ≥ 1
  of their counters attempts to block, stealth needed or not (25.5).
- Shadow Cast [OBL]'s burn is a stealth effect by its vampire during its
  own action; the burn is allowed when the recorded set of Methuselahs (its
  vampire's controller not counted, LSJ 20100527) is fully included in the
  set the current action is directed at (24.5).
- Reducing the opposing value is legal even to no effect (zero or negative
  stealth: Draba, Night Terrors, LSJ 20021211; advanced rules §3.2.2),
  any time during the action before resolution, no block attempt nor need
  required (LSJ 20020612; 1.3, 15.2, 66.1): a third party's strip, an
  in-play ability's, Smoke and Mirrors [obt] played before any attempt;
  Gwenllian Arwyn's and Mélusine d'Anjou's against any attempt.
- Changeling Skin Mask, Marked Territory: the intercept burn only once the
  bearer's block attempt needs it (D15); Marked Territory's during an action
  directed at its controller (77.18); Changeling Skin Mask's "the vampire
  with this equipment may burn it": an ally bearing it cannot (77.19,
  corrected).
- Corpse Minion: as often as paid (TOM 19960109), X burned 1 at a time while
  the intercept is needed (80.13): need a threshold, not a cap (88.7).
- Tusk (advanced)'s +1 stealth from his burned card applies even when not
  needed (the printed timing over 3.2): confirmed by the owner (111.52).
- Intercept given while needed: Gianni D'Angelo's to another Camarilla vampire,
  Destilaria's to a Nosferatu; Lambreta's -1 as the attempt is made; Emboldened
  Councilor's attempt under the usual rules (112.13, 112.42, 112.49, 112.44).
- While needed: Strix [str] even if not needed (its text); Scry the Hearthstone,
  Steadfastness, New Moon Sigil [SPI], Masca [STR], Virtuosa [mel]'s stealth
  only while needed (113.145, 113.136, 113.144, 113.114, 113.109, 113.152).
- Round 31's cards: DeSalle lets each Sabbat blocker burn blood for intercept
  (122.50); Father Juan Carlos trades a bleed for stealth only when needed
  (122.65); Information Network gives a blocking Nosferatu antitribu intercept
  (122.87); Morrow the Sage buys stealth once an action, only when needed
  (122.128).
- Round 32's cards: Ahrimane Protectorate: its +1 intercept to an attempting
  Ahrimane that needs it (77.20) (124.2); Paris Opera House: stealth to its
  acting Daughter, or to any acting minion by locking a Daughter, only when
  needed (124.165); Shaman shuffles into its owner's library for stealth only
  when needed (124.207); Predator's Communion [abo] +1 intercept only against
  an acting vampire; [ABO] an unlock reaction (124.177); Tourette's Voice
  gives an attempting minion needing it +1 intercept, as Masika (77.20)
  (124.233).
- Round 33's cards: Harzomatuili's intercept only when needed, his life the
  cost (125.94).
- Round 35's cards: Venetian Conference's +2 intercept only when needed,
  against a Camarilla actor, read as played (127.229).

### 9.3 Values

- Not floored at 0: a -1 leaves a 0-intercept blocker at -1, below a
  0-stealth action: the attempt fails unless intercept is gained back (now
  needed); stealth may be negative; "reduce stealth to 0" leaves a negative
  stealth unchanged (48.1, LSJ 20021211).
- Bonuses last the action (15.2, §5.5).
- "Intercept against X" reads the acting minion (13.2: Azucena, Bret
  Stryker; 44.6: Carlton Van Wyk "against vampires"); Lisette Vizquel's +1
  intercept as she attempts to block a diablerie action (63.16); Neighbor
  John's is a plain +1 (62.17).
- Sense the Sin: [aus] against a younger acting vampire; [dai]'s extra +1 if
  the acting minion has anyone's corruption counter; [DAI]'s -1 intercept
  to every minion with any corruption counter, any Methuselah's, read live during the
  action (62.28). The Unmasking: every Methuselah's allies, +1 intercept
  while the acting minion is a vampire (62.29).
- Branimira reads pool when intercept is compared (13.2).
- Into Thin Air: replaced as its controller's unlock phase begins (ANK
  20200129); once this action, 1 blood for -1 intercept on a minion
  attempting to block, an ally or younger than the actor, for the rest of
  the action (78.37); it and Lost in Crowds exclude each other on one action
  both ways, any minion's play (78.37, 78.53).
- Standing values: Harlan Graves' -1 off bleeds, Hillanvale's -1 against
  Camarilla, Sabbat or Laibon, Rocia's +1 against Tremere, Defender of the
  Haven's +2, Safe Passage's -1 to allies, Din of the Damned's equipment
  intercept lost (positive only) (113.18, 113.20, 113.32, 113.79, 113.131,
  113.81).
- Sonar and Suppressing Fire (116.82); Phased Motion Detector's intercept for
  the action (116.68); MacAlister Marshall's for other Tremere (116.113); Johan
  Wrede's reduction as often as paid (116.110).
- Zapaderin's "younger than this Ravnos" read live (121.176); Inspire
  Greatness's younger is the player's, checked as played (121.69).
- Ignis Fatuus [chi]'s -1 stealth to the end of the turn, a third party's strip
  counted; Rooftop Shadow's intercept against a minion short of its Celerity,
  read as played (121.68, 121.134).
- Kabede Maru's +1 intercept during any political action (121.77).
- Round 31's cards: Legwork gives intercept only to a vampire at 0 intercept
  (122.104); Political Antagonist locks for +1 intercept to a blocking Ventrue
  antitribu (122.142).
- Round 32's cards: Psychic Projection's intercept standing until its
  controller's next unlock phase (124.181); The Missing Voice lowers small
  vampires' intercept by capacity as the acting player reads it, or allies'
  and younger vampires' (124.144); Squirrel Balance [spi] lowers minions
  without flight or Spiritus, as Acheron Vortex (124.219); Jubal's +1
  intercept against an acting Ministry vampire, clan read live (124.124);
  Olugbenga: +1 intercept during any bleed, Kabede's shape (124.155).
- Round 33's cards: Nightshades -1 intercept on a chosen younger minion, [OBT]
  at the attempt too (125.148); Sins of the Cauchemar's intercept against its
  bearer's bleeds of you, a redirect counting (125.194); Warning Sirens'
  intercept to the targeted minion attempting to block (125.239); Andreas
  burns for intercept once in each Methuselah's turn (125.26); Leon's and
  Miranda Sanova's -1 intercept to their clan's blockers, from torpor too
  (125.123); Nik's intercept to clan Brujah blockers, from torpor (125.149);
  Tura Vaughn's intercept against clan Brujah only (80.2) (125.226).
- Round 34's cards: Babble's intercept to another Methuselah's blocker, its
  unlock any other ready minion (126.29); Ministry's extra intercept against a
  Sabbat actor read live, locked as the action ends unless it blocked (ANK
  20190416) (126.133); Teresita, The Godmother's intercept against a Camarilla
  actor read live (ANK 20190416) (126.183).
- Round 35's cards: The Ancestor's Talisman +1 intercept, not +2, against an
  action whose played mode requires [dom] or [pre] (127.36); Gaël Pilet's
  intercept summed, then capped at 1 (owner) (127.96, 127.97); Masquer burned
  for +1 intercept to any blocker (127.147); Soul Painting: Auspex vampires +1
  intercept against its bearer (127.197); Céleste -1 intercept blocking any
  bleed (127.59); Aisha, Andreas's intercept once in each Methuselah's turn
  (127.29); Vaclav Petalengro +1 intercept against a Gangrel's action
  (127.225).
- Round 36's cards: Anton's and Talley's standing intercept, Hugo's penalty,
  Samantha's and Walks-With-Might's against a clan, only when needed (128.124,
  128.149, 128.135, 128.145, 128.86).

### 9.4 The block loop

- A block attempt does not fail at a stealth ≥ intercept checkpoint; it
  fails only when all Methuselahs pass in succession. While it lasts the
  defender may stack intercept or pass; the impulse moves on to others who
  may help (KRCG News Radio's intercept; Draba's, Night Terrors' stealth
  removal), then the defender may continue (1.3).
- Failing to block = passing. Declining (passing with no attempt pending)
  is final: later stealth removal by a third party does not let them block
  (1.3). Declines are per Methuselah, not per minion; after a Form of Mist
  continuation earlier declines stand (3.4).
- A blocker short of the stealth attempts with another minion or passes:
  that pass is its decline (114.1) once the table passed on the attempt
  still under way (KRCG, Night Terrors may still help it; a play voids the
  decline, 1.2); then the impulse goes on from the next Methuselah after
  it, the acting one's coming once blocks are declined, and the acting
  Methuselah's impulse in the open window is only its first and the one
  after a play (82.1). Only that failure: one by an effect (Enchanting
  Gaze, a cancel) returns the impulse to the acting Methuselah, and an
  ended action (The Kiss of Ra) takes no further attempt (82.1); one with
  no play (a lock at the closure, a toll unpaid) reads as an effect's,
  not a decline (82.2).
- Only a change of the action's target (Deflection, Telepathic
  Misdirection) reopens block opportunities; Change of Target does not
  change the target, it ends the action (1.3).
- Third parties act when their cards allow and the impulse reaches them,
  normally after the acting and target Methuselahs both passed; "+X
  intercept" applies to the minion playing the card; granting intercept to
  another's minion (KRCG News Radio) is the exception (1.3).
- No bait or retraction: sequencing orders effects; a third party's strip needs
  no attempt (LSJ 20020612); once attempting, the defender needs no matching
  intercept to keep the attempt alive (1.3).
- Changing blocker: while its minion's attempt is short of the stealth, a
  Methuselah may attempt with another minion instead — by declaring that
  one's attempt, or with a card whose unlocked minion attempts to block
  (Organized Resistance's second mode; Second Tradition: Domain and its
  kind, 114.2); the attempt under way fails then, never two at a time
  (48.3; owner, 2026-11-11, 114.1). A forced attempt on the minion
  already attempting keeps it (48.3, 52.8, ANK 20181122-2).
- Dawn Operation [for]: the attempting vampire's controller is asked once,
  as the card resolves, whether to cancel the attempt; a canceled attempt
  is withdrawn, not failed — the vampire may attempt again (30.1).
- Forced attempts ("… attempts to block": Eagle's Sight, Second Tradition,
  Organized Resistance, Eyes of the Wild, Dogged Pursuit, Sense the Savage
  Way, One With the Land) by a minion owing a block toll: offered only
  while the toll is payable; if the card's own blood, paid first, leaves it
  unpayable, no attempt is made (the card's other effects stand) (42.8). A
  canceled forced attempt pays no toll (18.1, ANK 20260317).
- Under Siege: offered to each ready Sabbat vampire of its controller that
  could attempt to block, locked or not, the one already attempting
  included; once each action; +1 intercept for the action (52.8).
- Every legal attempt is offered, one that cannot reach the stealth
  included (73.8). Whether it may yet reach it — intercept cards in hand or
  drawable, stealth an ability in play can still take off (Screamer,
  Aranthebes) — is the host's reading, hiding the others with the
  opportunities off (48.5, 66.2, §22).
- Coterie Tactics is one joint attempt of two vampires, intercept summed; a
  partner dropping out fails it whole (owner) (116.28, 116.29).
- Heart's Desire fails only an attempt pending as it resolves, an ally's or a
  younger vampire's (121.66); Blood Awakening [QUI] a younger vampire's only
  (121.12).
- Round 31's cards: Command fails an ally's block attempt and locks it (122.34);
  Starshell Grenade Launcher locks a minion before resolution, no strike
  committed (122.183).
- Round 32's cards: Devil-Channel: Throat fails a younger blocker's attempt,
  no new attempt from it (124.64).
- Round 34's cards: Circumspect Revelation and Council of Seraphim fail a
  Sabbat vampire's block attempt, no second attempt (126.50, 126.56).
- Round 36's cards: a minion "fails" to block when its controller's block
  attempts end without its block, declined or another minion's block after its
  attempt; the effect comes before resolution (Rigby, LSJ 20001219) (128.143).

### 9.5 Block tolls

- A toll is paid to attempt (Sergio Bueno, Mithras, Tenebrous Form, Where
  the Veil Thins, Seeds of Terror, Ni Dieu ni Maître [for], Giotto
  Verducci's, Crocodile's Tongue's cancel). An ally pays in life where the
  toll allows, its last one included — it burns and its attempt fails
  (41.4, owner correction). Mithras's toll applies from torpor too (his
  leave-torpor action) (42.4).
- Tenebrous Form [OBT] and Where the Veil Thins [OBL] in one action: each
  its toll — a minion with neither Discipline burns 2 to attempt; one
  already attempting pays the new card's 1 as it is played, or resigns; a
  second copy of the same card adds its own 1 too (69.12).
- Crocodile's Tongue: "younger" than the acting vampire; the blocking
  minion's cancel is offered while it has the blood or life (an ally paying
  its last life burns); the bar covers every minion of the blocker's
  Methuselah for that action (60.13). Giotto Verducci tolls vampire blockers
  only (71.18).
- Aelswith and Terrifying Visage: the pool the blocker's controller burns
  as the block is declared may oust them; their minion leaves play with
  them, and the action is blocked with no combat (53.1).
- Block tolls: Evil Jensen against an older vampire, Janet Langer, Stiff
  Contempt (vampires only), Din of the Damned on intercept reactions and powers,
  an ally paying life (owner) (113.14, 113.144, 113.81).
- Hafsa, The Watcher's toll on Camarilla blockers, any Methuselah's, paid as the
  attempt is declared, never refunded (121.61).
- Round 31's cards: Sabbat Priest tolls its vampire's blockers for the game
  (122.165).
- Round 32's cards: Redcap Wilder tolls each block attempt of a vampire below
  capacity 7, read by its player; two copies, two tolls (124.186); Neutral
  Guard [for] tolls vampire blockers only (124.149); Those Who Endure Judge
  tolls a younger blocker 1 blood as its block would succeed; unable, the
  block fails, unbarred (121.85, 48.6) (124.231); Kamiri tolls younger vampire
  blockers 1 blood, Mithras's toll (124.126).
- Round 34's cards: Camarilla Exemplary, Sabbat Priest's stand-in toll at the
  attempt, copies adding, a 0-blood blocker still blocking; Unleash Hell's Fury
  may block it (ANK 20230226) (126.41); Dominion's toll a cost (advanced rules
  §3.3.3: a blood-less vampire offered no attempt), "this Black Hand vampire"
  read live (D31) (126.66); Dónal O'Connor (G2)'s blocker burns 1 on the block,
  combat or not, an empty one still blocking (RTR 19960530, TOM 19951215-1)
  (126.68).
- Round 35's cards: Brigitte Gebauer's life paid as the block's combat begins,
  none if it is canceled before (LSJ 20010716) (127.56); Angela Preston's toll
  against an older vampire, never an ally (127.38); Ferox's toll on younger
  blockers (127.90).
- Round 36's cards: Giovanni Discrimination: a clan toll of 1 blood, a cost of
  the attempt, Giovanni only, not Hecata (128.54).

### 9.6 When a block succeeds

- "If blocked" riders resolve as the block resolves, before combat or the
  blocker's diablerie choice: Marialena's blood (16.5); Melange [AUS] goes
  on the acting minion as the block succeeds, even if the action then
  continues as if unblocked, its +1 bleed not limited (30.5).
- Change of Target is played before the blocker is locked (LSJ 19980224,
  RTR 19991206): a blocker unlocked when it blocked stays unlocked; the
  action ends as blocked, no combat, no diablerie (23.1). Mirror Walk [THA]
  "end the action before block resolution": counted as blocked (NRA
  identity kept, blocker locked), no combat, nothing more played on it
  (8.4).
- Read the Winds [ani][aus] keeps its vampire unlocked after a successful
  block; [ANI][AUS] prints no "as above": it locks as usual; the usual
  blocking restrictions apply (64.9, ANK 20180623, LSJ 20010714-2).
- Obedience: "about to enter combat with an acting younger vampire" is the
  block — played as the block succeeds, before combat — and also a combat
  the action itself starts (a rush, Deep Song, ANK 20200702), played there
  by a vampire unlocked or woken; the action ends unsuccessfully, no combat
  (55.7). Against an action-begun combat: in the reaction window once
  blocks are declined, by the vampire the action is to enter combat with;
  the action ends failed at resolution (NRA holds, LSJ 20070709); not
  against a combat Hedonism queues, a reacting minion's (The Guardian) or
  the after-resolution window's (56.2). Before the combat Psyche! queues
  with an unlocked older vampire, between the combats (LSJ 19991025; 88.10);
  Promise of 1528 likewise (88.11).
- Mental Maze: "Followers of Set" is the Ministry, the reacting vampire's
  clan; the acting minion stays locked (no unlock printed, unlike
  Obedience); [OBF]'s blocker is as it was before the block (71.11).
- The Kiss of Ra: against a block attempt by a vampire without Fortitude
  (the Fury included, LSJ 20100210); the blocker burns 2 blood (as much as
  it has), [FOR] then goes to torpor; the action is canceled before
  resolution — nothing more played in it (RTR 20180719), no outcome, no
  after-resolution window, no torpor-block diablerie (LSJ 19970325), no NRA
  mark (unless blocked then continued before, ANK 20211015), still taken;
  the acting minion stays locked (64.4).
- Unleash Hell's Fury: the card itself is a minion for the duration of its
  block attempt (a 9-capacity infernal vampire, +2 intercept, 0 blood); its
  successful block: damage and burn first, then cards before block
  resolution may still be played (Change of Target, ANK 20220116), no
  combat; never locked (60.21).
- The Fury against later plays: the same minion for every attempt (Elder
  Impersonation fails it for good, 93.1); never locked, a locked Fury still
  attempts (Faceless Night, 93.2); its intercept takes others' cards (KRCG
  News Radio), it pays no blood cost, burned it is no minion (93.3);
  Mirror Walk's end of the action and its damage at the same moment, both
  apply (93.4); nothing before its damage and burn, and an Anarch it sent
  to torpor cannot continue the action (Crypt's Sons, Horrific
  Countenance; ANK 20211207; 93.5); its burn option reads ready infernal
  vampires (93.6).
- Dogged Pursuit [ANI]: the card goes on the vampire after resolution when
  it did not block, unless it already has one; its +1 intercept serves any
  later attempt of that vampire, burned then (30.4).
- Blocks and torpor actions: a blocked leave-torpor action lets the blocker
  diablerize (rulebook; 16.2 Queen Anne; 63.1).
- Iris Bennett: an older vampire's (capacity, D30) successful block lets its
  controller look at her controller's hand before block resolution, once
  that block (78.14).
- 48.3: the switch of blocker takes effect at once, with no impulse left to
  others for the abandoned attempt.
- Bar Último Trago locked as its controller's minion's block is made; Iara's
  combat for any block of the action (owner); Padraic Conroy's block of an older
  vampire (112.36, 112.47, 112.7).
- Crypt slaves (rulebook "Slave"; Tupdog, "Tremere antitribu slave"): no
  directed action without a ready vampire of the master clan, read as it is
  offered (62.14, advanced rules §5.7.2); the slave's lock-and-fight in a
  blocked master's place, Chalcedony and Sheela Na Gig too (113.2).
- Member of the Entourage blocking a vampire burns before block resolution
  (113.110).
- After a block succeeds, before block resolution: Shattered Mirror and Voice of
  Madness end the action, Minor Irritation undoes the block's lock, Sergei
  Voshkov looks and discards (116.78, 116.59, 116.124); Storm Sewers closes the
  block's combat only (116.81).
- Mirror's Visage ends the blocked action at once, counted as blocked, no combat
  (121.99).
- Hierophant's "blocks" a successful block, the blocker short of blood burning
  what it has (121.67). Lesser Boon voids the block as it would succeed: no
  successful block, no further attempt, the action resolved as if unblocked
  (121.85); Powerbase: Zürich's Edge burned first on a block, never on a voided
  one (121.119).
- Hard Case cancels the block's combat, the action blocked, no Mask; [FOR] not
  offered with no weapon or vehicle on the acting minion (121.65). Revelation of
  Despair: the acting minion gone before block resolution leaves the blocker
  unlocked; [SER]'s steal leaves the block standing and the blocker locked, no
  combat between the two now the same Methuselah's (121.128, 121.129).
- Round 32's cards: Frozen Object [tem] damages the actor before block
  resolution; the actor gone, the action ends, the blocker not locked (124.91);
  Ohoyo Hopoksia takes the combat of a block or a rush with the acting minion,
  the blocker still locked (ANK 20200714), she not the blocking minion
  (124.153), her combat not the block's resulting one: every effect bound to it
  lapses, either side's (owner) (124.154); Conscripted Statue [VIS] fights the
  blocker as an ally in the actor's stead, the action still blocked (124.52);
  Phantom Speaker after a successful block only: [chi] cancels its combat; [mel]
  fails it, the blocker unlocked and barred (121.85) (124.170); Assad Salhoum's
  block blood is his own effect's (124.20).
- Round 33's cards: Caiaphas Smith burns any vampire blocking him after the
  combat, with no combat as the action ends, an ally blocker untouched
  (125.45, 125.46); Dr. Marisa Fletcher, CDC burns a small vampire blocked
  hunting among the 'if blocked' effects, with Millicent Smith's (125.71);
  Ghoul Escort burns to cancel the block's own combat, the action still
  blocked (125.84); Psychomachia [pre] ends the blocked action, [dai] fails
  the block (125.169); Justine stays unlocked blocking a vampire of capacity 3
  or less, locks blocking an ally (D30) (125.115).
- Round 36's cards: Blood Brother Ambush, Conscripted Statue [VIS] and Malleable
  Visage start their combat at once, no card played between (RTR 20040501, LSJ
  20010806-2); the ambush's combat not the block's resulting one, its riders
  lapsing (LSJ 20060223), The Deadliest Sin's +2 too (128.3, 128.26, 128.29);
  Cardinal Sin: Failure of Mission marks the blocked untitled Sabbat vampire,
  its player keeping control (128.27).

### Open or contested
- Round 31's cards: Lucubratio discards an Auspex card instead of locking to
  block (122.112); Schuyler blocked lets his controller's prey restack a card
  (122.169); Tears burns a blood when his bleed or political action is blocked
  (122.192).
- A block whose combat a card replaces by a steal of the entrant (Set's Call)
  stays a block: the action still blocked for every reader (Cry Wolf, LSJ
  20090901), the blocker locked (rulebook; advanced rules §3.3.2);
  Venenation's steal likewise (127.13, 127.189).
- Round 35's cards: Canopic Jar cancels the block's combat, the action still
  blocked, the bearer unlocked (advanced rules §3.5.4) (127.57); Atonement's
  bearer stays unlocked after blocking a vampire not older, read as the block
  succeeds (127.41); Malleable Visage's combat replaces the block's, once, its
  block riders lapsing (127.143); Shilmulo Deception's vampire the blocker,
  both locked (127.191); Veil of Silence by the locked blocker before combat
  (127.227); Venenation's steal leaves the action blocked, the blocker locked,
  Crypt's Sons or Momentary Delay continuing it (127.228).


## 10. Action outcomes

Advanced rules §3.4 (resolution, success and effect), §3.5.3 (ended and
failed), §3.6 (continuing as if unblocked), §2.3 (after resolution).
Vocabulary: §3.2.

### 10.1 The would-be-successful window

- 24.2 (§5.2). Spying Mission [OBF]: "the same Methuselah" = the bleed's
  target as the card resolves, after redirects; copies already on the
  vampire burn only when a later bleed of that Methuselah resolves for ≥ 1,
  after the would-be-successful window; a second one played in that window
  leaves the first in place (24.3, ANK 20200609).
- A bleed whose target is ousted before it resolves (by the cost of
  canceling Spying Mission, LSJ 20050607): the oust is handled first (its
  predator paid), then the bleed fizzles — no pool, no Edge,
  after-resolution cards apply (24.1); the oust's decision point (Life
  Boon) comes first, and saved, the target is bled as normal (45.4,
  88.2).
- Yawp Court is used in the political action's would-be-successful window
  (blocks declined, before it resolves): the action card's cost is paid
  first (LSJ 20080201), then the location and the Sabbat vampire lock and
  the combat begins, the acting vampire first; "still ready at the end of
  combat" is read as the combat ends — before a Rötschreck's torpor (LSJ
  20080821), not after a torpor left at once (LSJ 20090325-1); the action
  ending there reached resolution: successful with no effect, NRA, nothing
  more played, Daring the Dawn's damage taken (54.1, 88.1).
- Major Boon: 68.13 (§5.2).

### 10.2 Resolution and fizzle

- Resolution reads everything again (D13, advanced rules §3.4.2): targets,
  costs, conditions. Gone or illegal → a fizzle: successful, no effect
  (3.6, 17.3, 17.4, 26.1, 42.6, ANK 20220218).
- What a fizzle pays (ANK 20210124; owner, 2026-11-11): its target lost
  (every target, where it has several) or its effect prevented, nothing,
  the surcharges on the action neither (17.4, 26.1, 28.7); its cost no
  longer payable, the acting minion pays as much as it can (3.6, 42.6):
  its blood as far as it goes, an ally its life; its Methuselah's pool
  likewise, to 0, the fizzle ousting them (owner, 2026-11-12; 117.1);
  every part still payable is paid (117.2). The first cause is read
  before anything is paid, a card or an Edge the effect needs gone
  counting as the effect prevented (117.3). The surcharges on the action
  are paid first, each as far as it goes (117.4). A political card's cost
  paid ahead of Yawp Court's combat stays paid; terms with no legal
  choice are read before the cost, not paid (117.6, 5.9, 43.1).
- Out of torpor before resolution: a leave-torpor action fizzles (ANK
  20220218, Warsaw Station), not paid; a rescue whose vampire left torpor
  or left play fizzles, nobody paying; a diablerie fizzles with no blood
  hunt (28.7).
- "Enter combat with a minion" from an action card: target another
  Methuselah's ready minion, re-checked at resolution; Fleetness [CEL]'s
  "locked minion" unlocked by then fizzles the action, not paid (ANK
  20210124); the combat is the resolution, the action succeeds after it
  (26.1).
- A political action whose acting vampire is no longer ready at resolution
  ends with no referendum (Yawp Court ruling); the card's cost still paid
  (5.9). One whose terms have no legal choice when they are chosen fizzles:
  successful, no referendum, no effect, not paid (117.6); a rider keyed
  to the referendum failing (Cedrick Calhoun) does not apply (43.1).
- Yoruba Shrine: the referendum fails and polling ends at once (no votes,
  nothing keyed to passing); the political action is not canceled, its card
  spent (35.4).
- A combat begun at resolution is part of it: the action succeeds after
  the combat (17.3, 26.1).
- Gear Up [nec]: the card named at declaration (LSJ 20010627) gone from the
  ash heap as the action resolves — the Anarch still unlocks, nothing is
  fetched; resolve as much as you can (owner, 2026-10-15) (74.3).
- An action card's sect or title requirement is read again as the action
  succeeds: The Red Question made its vampire Anarch, a Camarilla-only
  action fizzles (ANK 20210124); one playing as such still meets it
  (104.7).
- Fizzles: Charge of the Buffalo [for] on a target unlocked, Lord of Serenity
  and Warding the Beast on a target out of torpor, Threading the Path with the
  card gone, Shattering Crescendo with no second copy (113.65, 113.106, 113.154,
  113.149, 113.140).
- Fizzles unpaid: Edged Illusion [CHI] with no ready minion of the chosen
  Methuselah the actor may target, Command the Legion with every pick gone,
  Compel the Spirit with its card gone from the ash heap; Chill of Oblivion
  [NEC] after a fizzle unlocks nothing (121.35, 121.25, 121.27, 121.22).
- Ogwon burns each failed ally or younger blocker as the action resolves, as
  Faceless Night's lock (ANK 20171017), nothing if blocked; a minion failing
  twice burns twice, once for each failed attempt (121.107, 121.108).
- Round 32's cards: Blessed Audience: picks gone illegal spared, all gone a
  fizzle, unpaid (117.1) (124.33); Choir [MEL]/Harmony read the prey at
  resolution (owner) (124.42); Fire on the Mountain: a diablerie fizzles with
  no blood hunt (28.7) (124.83).
- Round 34's cards: Cryptic Mission's fizzle runs no effect, [THA]'s gain
  included; a no-op still gains (D14) (126.59).
- A directed action whose actor can no longer perform directed actions by
  resolution fizzles (Aabbt Kindred with Nefertiti gone, The Guardian,
  Shadowed Eyes; LSJ 20081120, LSJ 20090518, D13); Chain of Command ends a
  command whose vampires cannot perform directed actions (LSJ 20040518-2;
  111.10) (127.25, 127.26).
- Round 35's cards: Haakon Mortensen's action fizzles at a vampire locked by
  resolution (127.107).

### 10.3 Failed, ended, canceled

- A failed action (Archon Investigation, Spying Mission [OBF] failing it at
  resolution, Obedience ending it) loses what keys to success, Hedonism's
  queued combat included, as an action ending early (56.1, LSJ 20090826).
- Ended as blocked (Change of Target, Mirror Walk, a Fury's block): 23.1,
  8.4, 60.21. Canceled before resolution (The Kiss of Ra): 64.4.
- Delaying Tactics / Telepathic Vote Counting's "discard down afterward"
  is immediate, not in the discard phase; the action ends successful (no
  referendum effect), the after-resolution window opens, and the vampire
  has taken its political action this turn (5.5).
- Tangle Atropos' Hand: played on a pending block attempt; the action is
  canceled, not resolved — the same action may be taken again (LSJ 20070709)
  — its card back in hand ([tem]; discard down afterward); [TEM]'s +1
  stealth on the vampire's next action this turn applies as that action is
  declared, a standing bonus not bound by need (77.10).
- Edward Vignes: burns a card printing Dominate from his controller's hand
  to fail an action directed at him, not once a block is attempted or made
  (ANK 20260316, LSJ 20041022); the failed action reached resolution (1.4),
  was not blocked, and keeps its after-resolution window (ANK 20221205); the
  burned card goes to the ash heap and is replaced, as a discard (8.3); in
  torpor too (D25) (78.13).
- An action canceled as announced: performed for Gharston Roland's "any
  minion has already performed an action" (111.45), not for Highway Haven:
  RV's mark, set as the as-announced window closes (111.34) (both amber,
  against 1.4's resolution trigger). Tapestry of Blood's fizzle skips its
  unlock (3.6; 111.42).
- Failing an action: Ensconced (a locked vampire plays it only once woken:
  owner), Hide the Heart [val], Scobax [STR] (failed, not blocked, NRA); Gift of
  Sleep ends it at once (113.84, 113.97, 113.133, 113.91).
- Army of Apparitions [CHI]'s failed action resolved, not blocked, after-action
  cards usable (121.6).
- Round 32's cards: Ahrimane Protectorate: its fail during an action at its
  controller's ally or location, while no block is attempted or made: failed,
  not blocked (113.84) (124.2); Secret Passage burned against a directed
  action at its ready host, never in a block attempt: the action fails as
  resolved (124.200); Bind the Night-Walker ends an action unsuccessfully, no
  cost paid, nothing played after (124.32); Unseen Hibernation fails an action
  directed at its vampire by a not-older minion before any block (124.243);
  Maskini burns 1 blood at the end of an action he attempted unsuccessfully
  (blocked or failed; a fizzle succeeds, a cancel has no outcome) or a block
  attempt of his failed, once per action, none if a later attempt of his
  blocked (124.140; the several-attempts case red, 124.141 item); Yavu Matebo
  burns a blood to fail an ally's or younger vampire's action as announced,
  the action spent, then banishes himself home (124.256).
- Round 33's cards: Bloodstorm of Chorazin ends a blocked action at once, the
  actor locked, its 1 damage on the minion and each retainer (125.42);
  Psychomachia [pre]'s end reaches resolution for NRA, the actor unlocked
  (125.169); Purification fails a [dom]/[pre] action targeting your minion
  (125.170); Consecration Rites fails an action at its location before any
  block (125.54).
- Round 35's cards: Chas Giovanni Tello's action fails, he stays locked (LSJ
  20020111) (127.60); Krassimir ends a blocked action as Change of Target,
  once in each player's turn (127.137); Red Herring ends the blocked action at
  once (127.177).
- Round 36's cards: Brujah Frenzy fails the unblocked action into a combat with
  a chosen minion, not a blocker; only the chosen minion's own cards come before
  it (Obedience leaves it unlocked, LSJ 20090531) (128.49); Alternate
  Personality's tails is Evan Klein's (16.6) (128.59); Mistaken Identity fails a
  Ventrue antitribu's hunt into torpor (128.32); Regeneration fizzles out of
  torpor (128.112).

### 10.4 After resolution

- Every action has an after-resolution window: a blocked action's after
  its combat; an action ended by Change of Target or Mirror Walk (no card
  may be played there, RTR 20180719, but Daring the Dawn's damage is taken
  there); a failed action (ANK 20221205) (23.3, 5.8). Exceptions: §3.2.
- Zephyr: after a blocked or failed action, never a fizzled one; from
  torpor too; [cel]'s unlock at the end of the turn (104.9).
- A plain "after action resolution" opens whether the action succeeded or
  not, a fizzle included, and after a block, after its combat; "after a
  successful action" excludes a block (Gifts From Hereafter: the vampire's 1
  blood paid then, as the ally unlocks; Shroudsight; 55.5, corrected by the
  owner 2026-11-14).
- After-resolution abilities: Aline Gädeke reads the acting minion's sect
  after resolution, usable in torpor, a fizzled action counting (16.4, ANK
  20220218); Alicia Cortez: "directed" as for bleed, rescue or diablerie of
  another's vampire, a burn action on their card; target any younger
  vampire (torpor too) of the Methuselah the action was directed at, a
  locked one included (16.4). Neighborhood Watch Commander: any
  Methuselah's, after the resolution of any Methuselah's blocked or failed
  action whose acting minion is a vampire; ready and unlocked, it locks to
  inflict 1 normal damage out of combat; one Commander each action, any
  controller's (65.2). Infernal Servitor's "after it performs a successful
  action": a fizzle counts; removed as the action ends (70.19). Predator's
  Transformation [ABO]: after the resolution of its directed action that
  burned a minion of its controller's prey out of combat, once per action
  (64.8, ANK 20220507).
- The Guardian's combat begins as he uses the ability in the bleed's
  after-resolution window, the bleeder acting first (ANK 20221102); once it
  ends the after-resolution window opens again for every Methuselah (41.5).
- Big Game "unlocks at the end of the action": as it ends, after all its
  combats, if still ready; a blocked action does not unlock it (71.22).
- Cedrick Calhoun goes to torpor as the action resolves (before the
  after-resolution window) if the referendum failed or was canceled, while
  ready (16.5).
- Go-getter [OBF]: played in the after-resolution window of the blocked
  action (after its combat) by the acting vampire if still ready; the
  action returns to the block step with modifiers and declines standing, as
  Form of Mist's continuation (30.3).
- Freak Drive and other "after resolution" cards: after a successful
  action, a fizzle included (3.6, 24.4, 5.8).
- Epikasta Rigatos: the card bound for the ash heap as her action ends — her
  action's own card, played that action (ANK 20180628), whichever of the
  action card types, blocked too — goes to her library, shuffled, instead
  (76.22).
- The Art Hole's unlock and Aisling's after a successful action, a fizzle too;
  Deadly Secrets' draw if the referendum passed (112.34, 112.41).
- Hay Ride after all combats, successful or not, waiting for its player's next
  action declaration (owner) (113.95).
- Alex Wilkins stolen in the bleed's after-resolution window (116.96); Gwyedd's
  younger failed blockers lock as it opens (116.108); Keller Thiel's burn as the
  bleed resolves (116.114); a wake is offered after combat and after resolution
  (LSJ 20091123) (116.106).
- Truth of a Thousand Lies [SER] after a successful action, a fizzle included
  (121.164); Shroudsight's move to the library's top, after a blocked action's
  combat too (owner) (121.145, 121.146).
- The Crocodile Temple after a fizzled action too, and after an action at a card
  its controller controls; not by a Methuselah the action ousted (121.29).
- Shemti's damage after a successful directed action, a fizzle included, ordered
  among the after-resolution effects, ready and unlocked read as the window
  opens (121.144).
- Round 31's cards: The Damned burns a blood after each successful bleed, of 0
  too (122.44); Danse Macabre unlocks its Sabbat vampire after a successful
  action (122.45); Patterns in the Chaos: after a successful bleed, look at
  their cards, [dem] not with their library empty, neither after the bleed
  ousted them, Hecate's library burn alike (122.139).
- Round 32's cards: Ahrimane Protectorate's unlock at the end of the action
  only after a successful one, a blocked action offering nothing (71.22)
  (124.2); Travelers Obey the Tenets damages after resolution, a fizzle too
  (124.237); Transfusion gives 1 blood or a ghoul 1 life after a successful
  action (124.236); Eze unlocks, mandatory, as the turn's first successful
  non-hunt action ends (a fizzle counts, 16.4; a card hunt is a hunt), the
  once spent even if that action unlocked him (124.79); Zygodat burns two
  cards of the bled library after her successful bleed, Hecate's shape
  (124.260).
- Round 33's cards: Esteem takes the Edge after a successful action directed
  at its holder (125.76); Maureen gains a pool after an action requiring Baali
  or [dai], once a turn (41.12) (125.135).
- An in-play look at a library's top card is not offered with that library
  empty, 122.139 extended (Tiberius, Kurt Densch, Anna Suljic, Myrna Goldman,
  Reverend Adams, Weirding Stone, Sweeper, Courier; Tapestry of Blood's action
  a legal no-op) (125.13, 125.209).
- Round 34's cards: Henry Taylor returns a combat card he played in the
  action's combats to the library's top, a dual card played as an action
  modifier not one (LSJ 20031221) (126.90); The Art of Memory after the action
  and its combats, a card the vampire played this action chosen as it applies,
  nothing when blocked (LSJ 20031112) (126.27).
- Round 35's cards: Tower of London after a successful action requiring
  Necromancy, a granted one too (127.219); Saqqaf's optional pool after a
  [ser] action, a fizzle too, once each turn (127.182); Sargon's Edge
  optional, his controller's, after resolution (the 2023-03-06 change, D34)
  (127.183).

### 10.5 Continuing as if unblocked

- Form of Mist [PRO]: the continuation happens inside the after-combat
  window (occupants order freely, acting Methuselah first; the blocker may
  unlock before or after it); the block loop resumes when the window
  closes, so an unlocked blocker may block again (the maneuver provided
  again on a second block) (4.1); earlier declines stand (3.4).
- "Continue as if unblocked" needs a blocked action; a blocked rush can use
  one, and the continued action then enters combat with its target at
  resolution (17.3).
- Torrent [CEL]: mandatory and free, applied as the after-combat window
  closes — only for a vampire blocked while acting (not after a rush's
  combat, RTR 19970630); lost if the combat goes on to another round
  (Telepathic Tracking, RTR 20020501); the action's modifiers, reactions
  and declines stand (ANK 20190116); an action card's resolution follows
  (LSJ 20070808-1) (63.6).
- Effects scoped to one block: advanced rules §3.6.3; Melange stays (30.5).
- Momentary Delay continues a blocked action after its combats, clearing its
  outcome at once; "lost 3 or more blood" every decrease since the declaration
  (owner); Morphean Blow [VAL] a blocked non-bleed action (113.112, 113.113).
- Ambulance's continuation needs a combat from a block, the acting minion's own
  and ready; none once the actor went to torpor in the action, even brought back
  by Warsaw Station, nor for Go-getter and Shadow Boxing (ANK 20220218); its
  burn at the next block mandatory, first (121.2, 121.57).
- Mirror Image [CHI] continues a blocked non-bleed action; by the blocker it
  only ends combat (121.98).
- Round 32's cards: Chameleon's Colors [SPI] continues a blocked non-bleed
  action; Flow Within the Mountain [VIS] any, a bleed too (124.39, 124.84);
  Toreador's Bane [MEL] continues a blocked action ([mel] not a bleed or
  political), mandatory, Torrent's group (63.6) (124.232); Peacemaker locks
  its blocker and continues the action, -n bleed and strength for all minions,
  [OBE] no weapon for any minion (124.167); Wamukota locks to let another
  Laibon continue a blocked equip, recruit or employ as if unblocked, locking
  the blocker; not from torpor (124.248).

## 11. The kinds of action

Advanced rules §3.7 (bleed, hunt, equip, employ and recruit, referendum,
torpor actions, diablerie). Referendums: §13.

### 11.1 Bleed

- What a bleed is, against whom, success: §3.2, §3.3. One bleed per minion
  per turn, whatever provides it (1.4).
- Amounts: a bleed is successful for ≥ 1 (24.4); the pool actually lost is
  what the bled Methuselah had (Alamut's counters, 34.5); "(limited)" bleed
  bonuses and the others (§3.3, 42.7, 30.5, 44.3, 18.4); "+1 bleed against
  your prey" read live (Tier of Souls, 32.4); Raising the Portcullis, every
  vampire you control, not allies (39.5); Appolonius (advanced): +1 for each
  titled vampire controlled by the target Methuselah, those in torpor
  counted (69.13); Visions of Zapathasura's reduction (23.5). A cap on the
  pool burned is on whoever burns it (Protected Resources, Major Boon's
  payer included; copies do not lower it below 2; "after a minion you
  control successfully bleeds": any minion of its controller's, an ally
  too, every copy burning) (70.8). Army of Rats' "only 1 pool each turn
  with Army of Rats cards": across its controller's copies; the first
  resolved in the unlock phase burns, the others lapse (32.2).
- "If the bleed is successful" effects come after the pool burns, chosen
  then: Break the Bonds [obf]'s lock (optional, any minion of the bled
  Methuselah, locked or torpid included); The Platinum Protocol [pro]'s
  counter (mandatory, any minion that Methuselah controls); with [obf] and
  [pre], printed order (25.6).
- Bleed riders on the target's side: Alonso Petrodon's damage to each
  Anarch vampire of the bled Methuselah (torpor included; an ally is not an
  anarch), inflicted as the bleed resolves with the pool loss, before
  after-resolution effects (57.1); Propaganda [PRE]'s minion, named by the
  card's player as it is played (a ready unlocked minion of the prey), locks
  as the bleed resolves (31.2).
- Abilities before resolution: Larissa Moreira on her own bleed only (15.2,
  ANK 20231124); Victoria Ash (G7) gives an acting Banu Haqim +1 bleed once
  each action, before the bleed resolves, her Methuselah discarding (70.2);
  Marchesa Liliana's +1 is not the limited bonus; her seven cards are her
  Methuselah's picks by name, one at a time as she uses the ability (42.7).
- After a successful bleed: Ilonka looks, then her controller chooses to
  discard at random or not — while ready, after a successful bleed against
  her controller, once each turn; Richard de Worde's use chooses the card
  and burns the blood, the discarded card replaced (16.3). Fever Pitch's
  "you can put this card on this vampire" is an option left open whenever
  the bleed is successful and the vampire has none (53.5). Gostoso, Enkil
  Cog: "a successful bleed against your prey" (61.2, 50.3). The unnamed's 2
  pool: optional, once after each successful bleed (62.16).
- Bleeds and counters: Forward Momentum (53.6, §5.3); Dead Pool's "you can
  add 1 counter": always added; the leaving minion must be a vampire
  (34.4); Illusory Resources' burn of X counters once each bleed against its
  controller (63.14).
- Taxes on bleeding: Donatello Giovanni's "if the chosen vampire attempts
  to bleed before your next unlock phase, they move 1 blood to Donatello" —
  every bleed it announces until then; the chosen vampire any Methuselah's
  but the predator's, his own included (67.3). Aranthebes, The Immortal:
  shuffled into its owner's library; its lock gives -1 stealth to the
  predator's acting minion; the -1 bleed to vampires only (not allies),
  while the card is unlocked (32.8).
- Věnceslava: her prey "burned 1 or more pool" counts any pool her
  controller's prey loses during her action, costs paid included; a
  deflected bleed is not the prey's (52.4).
- Aksinya Daclau: ready and unlocked; once in each Methuselah's turn; the
  master card discarded is the cost, replaced at once; a legal bleed target
  only (59.16).
- Redirecting a bleed (Deflection) changes the target and reopens blocks
  (1.3); the KRCG rulings place it after blocks are declined, before "would
  be successful" plays (LSJ 20061213, LSJ 19980105; advanced rules
  §3.7.1).
- Two Wrongs: the bleed turned to the bleeding minion's controller's prey,
  who may block (a change of target); the next card that would change this
  bleed's target is canceled as it is played, its cost paid (ANK 20260216);
  abilities are not cards and pass it by (76.12).
- Lubomira Hradok: her successful bleed of a Methuselah controlling a ready
  titled vampire (the bled one after redirects; a contested title not
  titled, §3.15), checked as the bleed succeeds: she skips her next normal
  unlock (PIB 20110915-1) (78.16).
- Flurry of Action: a bleed; on success [cel] two cards drawn, as many as
  the library holds (LSJ 20060620), then a discard down to hand size
  ("discard afterward", the pool's wording for it: Learjet, Scrounging, The
  Summoning); [CEL] the vampire unlocks (78.26).
- Burnt Offerings [AUS]: after a bleed by a minion of the reactor's predator
  successfully bled the reactor (a redirected bleed included), as Ilonka's;
  the predator burns 1 pool, an effect (78.29).
- Night Moves: the bleed amount kept, only the pool lost capped at 1 (LSJ
  20030211) (80.23).
- The Horde lends +1 bleed to any Methuselah's acting infernal minion, from
  torpor (113.21).
- Bethany Ray and Freddy Gage: +1 bleed against their controller, stacking
  (116.101); Forgery, The Haunting (116.30); Minor Boon's vampire cannot bleed
  its player (116.58).
- Divine Image [SER]'s bleed not limited; Heart's Desire barred whole once the
  limit is spent (121.30, 121.66).
- Ecstasy reads the bleed's current target; [SER]'s burn only on a bleed that
  resolved for 0, its -1 staying with a redirected bleed; two [SER] burn two
  (121.34). Lost in Translation's redirect only after blocks declined, never to
  the reactor, the new target may block (121.89). Nest of Eagles's capacity read
  live, the reduction never limited (121.104).
- Lizette's, Papa Legba's and Sundervere's +1 bleed for 1 blood: a bleed's only,
  before resolution, once, not the limited bonus (group G00117) (121.86,
  121.112, 121.151); Vasiliy Vasilevich's "your prey" is the bleed's target as
  resolved (121.169).
- Round 31's cards: Courier looks at the bled library top, locks to discard it
  (122.39); Greensleeves gives Humo +1 bleed once in his bleed (122.71); Harold
  Zettler: Giovanni bleeding his controller bleed one more (122.73); Hexaped's
  link counter: +1 stealth, +1 bleed bleeding that Methuselah (122.76); Icarus
  sees the hand of the Methuselah actually bled (122.82); Pentex Loves You! lets
  a chosen Sabbat bleeder burn a blood for +1 bleed (122.140).
- Round 32's cards: Aversion [val] burns X pool, the whole pool offered, for
  2X+1; [VAL] rides the bleeder, -1 bleed against its controller read live
  (124.21); Terra Incognita reduces a non-Laibon predator's bleed by 1
  (124.230); Ganhuru gains a pool after each successful bleed of his prey
  while any Methuselah's Ubende is ready; a deflected bleed not (50.3)
  (124.92); Gentha Shale's bleed bonus reads the bled Methuselah's ready
  Ministry vampire live, a redirect re-reading it (124.93); Otieno bleeds one
  more against a Methuselah controlling a ready Guruhi, the target as the
  bleed resolves (124.158); Prejudice removes an ally or retainer from the
  prey's ash heap for +2 bleed during his own bleed, the removal a cost
  (124.179); Shasa bleeds one more with a Presence action card, a granted
  action not counting (124.208).
- Round 33's cards: Dirty Little Secrets burns a library card per pool the
  bleed's final target loses (125.66); Sins of the Cauchemar's intercept reads
  the bleed's current target (125.194); Concordance [ser] caps a bleed at 1
  (125.53); Count Germaine's +2 bleed reads an effective title on a
  non-Independent, non-Anarch vampire, torpid ones too (125.56); Paul Forrest:
  Toby's shape on his own Methuselah's bleeds (125.156); Rafaele's bleed at
  his predator stays on the predator declared, fizzling if ousted (24.1)
  (125.172).
- Round 34's cards: Bloodwork caps the pool burned at 2, the amount kept, its
  stealth read live on the bleed's target; Cat Burglary [CEL] and Speed of
  Thought cap it at 1 (80.23's shape) (126.33, 126.43, 126.178); Greta Kircher
  reduces a bleed at her controller by a younger vampire or an ally, Kaiser's
  frame (112.17) (126.83); Doctor Streck's random discard from the bled
  Methuselah, replaced at once (126.65); Constanza Vinti and Elisabetta Romano
  read the bled Methuselah after redirects (50.3) (126.54, 126.72); Scrying of
  Secrets after a successful bleed, an action card with a bleed mode discarded
  (126.168); Miguel Santo Domingo's +1 bleed once each bleed to another acting
  Sabbat vampire, from torpor too (126.130); Ranjan Rishi, Rebekka and Sigrid
  Bekker +1 bleed against a ready vampire of the clan named, read at resolution
  (126.155); Spiridonas after the blocks, once each player's turn, X from 0
  (126.179); Vasilis's +1 bleed to every Giovanni against a Methuselah with a
  ready Brujah (126.192); Yong-Sun's bleed per crypt vampire in the target's
  ash heap, read at resolution (126.208).
- Round 35's cards: Céleste +1 bleed at a Methuselah controlling a ready
  Toreador, read as the bleed resolves (127.59); Gillespi +1 bleed at a
  Methuselah controlling a ready Camarilla vampire (109.37's shape) (127.100);
  Banner of Neutrality's sects read as played, the -1 kept after a redirect
  (127.46); Matthias reduces a Baali or Ministry vampire's bleed of his
  controller, 1 to 0 (127.149).
- Round 36's cards: a bar on bleeding a Methuselah also bars redirecting the
  bleed to them (Oath of Loyalty as Minor Boon; Deflection's RTR 19950622)
  (128.64); Innocent Bystander after a successful bleed, the Methuselah bled
  after redirects (128.31); Luther, Peter Blaine and Stravinsky read the bled
  Methuselah as the bleed resolves (128.140, 128.148).

### 11.2 Hunt

- What a hunt is, successful hunts, card hunts: §3.1 (72.1–72.5, 40.2,
  32.13, 63.12, 64.1).
- Adisa "successfully hunts" as 89.26 reads it: a diseased hunt no, a hunt
  at capacity yes (17.3, 89.1, advanced rules §3.7.2.1).
- Abactor: +4 hunt is 5 blood with the hunt bonuses on top (Aaron's Feeding
  Razor, Hospital Food); "successful resolution" is an unblocked action whose
  hunt is successful (LSJ 20090411) — at capacity, its blood hunt called;
  diseased, none; the blood hunt is part of the action, before its
  after-resolution window (Freak Drive, CrimethInc. after it; Heidelberg Castle
  not during it), its rotation from the hunting vampire's controller; no
  diablerie is recorded (Carlton Van Wyk, Rebirth); a special hunt, once per
  minion each turn, open to a vampire that must hunt and to a Ravnos under Week
  of Nightmares (Week's own steal does not combine) (63.2).
- Giovanni del Georgio's +2 hunt is 3 blood (59.1). The Hungry Coyote's +1
  hunt: a hunt taking blood from a target takes 1 more from it (RTR
  20030519); Psychophagia, which eats an ally from the ash heap, gets 1 more
  from the bank (53.8). Aaron's Feeding Razor: +1 to every hunt of its
  bearer, mandatory (63.16).
- Hospital Food: any Methuselah's anarch's hunt (49.5); its lock "when an
  anarch announces a hunting action" is its controller's option, on another
  Methuselah's anarch too; a hunt bonus of that action — a blocked hunt gains
  nothing; one at capacity has nothing to add though successful (63.12, LSJ
  20050720-2).
- Week of Nightmares: a Ravnos that must hunt must take the special hunt;
  with no target it is frozen (takes no action; other minions act); at the
  end a Ravnos pays its nightmare blood if it can, burned only if it cannot;
  "only one … per game" counts a play canceled as played (28.8).
- Loki's Gift [PRO]'s bite is directed at the bitten vampire's Methuselah
  when another's (68.17); Volo hunting with it at 0 stealth (72.1).
- Vampiric Disease: "cannot gain blood by hunting" covers every hunt —
  rulebook, granted or card hunts; a hunt stealing blood still takes it, to
  the blood bank (LSJ 20010809-1), no successful hunt (59.4).
- Ariadne: her "+1 hunt" adds to every hunt of hers, non-standard ones too
  (RTR 20030519) (64.1).
- KRCG (not in rules-qa): a hunt stealing blood must target a vampire, one
  with no blood allowed (LSJ 19970224); stolen blood the vampire cannot hold
  goes to the bank (LSJ 20010809-1).
- Pulled Fangs: "if they must hunt, they go to torpor instead" — in its
  controller's minion phase, a ready unlocked bearer that must hunt (no
  blood, or made to) goes to torpor at once, read live (74.4).
- Festivo dello Estinto: every Methuselah's Sabbat vampires; a successful
  hunt, card hunts too, tops up from the bank, not the hunt's target (RTR
  20030519); a hunt gaining no blood is not successful (LSJ 20050720-2)
  (77.30).
- Azrael moves 1 hunted blood as it lands, at capacity too; Obaluaye's stealth
  on any hunt; Hunger Moon takes 1 from each successful hunt, none from a hunt
  gaining nothing; Ritual Scalpel's bonus on every hunt (113.7, 113.31, 113.100,
  113.129).
- Portia's hunt stealth and blocked damage (116.121); The Ankou's "successfully
  hunts" (116.97).
- Soul Feasting's special hunt once each turn, [NEC]'s +1 on either hunt
  (121.147).
- Foul Blood: a hunt that would gain at least 1 blood, after blocks declined;
  brought to 0 not a successful hunt, a second Foul Blood then barred; 1 less on
  a stealing hunt; its damage after resolution even at 0 (121.52).
- Round 31's cards: Legacy of Caine replaces its vampire's hunt with a theft
  (122.103); Strained Vitae Supply strips the rulebook hunt's stealth (122.185).
- Round 32's cards: Earth-Feeder, a card hunt at +2 stealth, stays on a
  successful hunter, at capacity too (89.26), a bearer's second not put on
  (99.2) (124.71); Ghost-Eater: its X the printed capacity or starting life,
  hunt bonuses added (89.26) (124.94); Vulture's Buffet's hunt removes a named
  ash heap minion at resolution, its unlock on a successful hunt (63.2)
  (124.247); Excellent Thirst at Foul Blood's moment, a card's hunt too
  (124.78); The Guruhi Are the Land's additional blood a hunt bonus, a card's
  hunt too (124.103); Wanderer's Counsel adds 1 blood to a successful hunt at
  Foul Blood's moment, a card hunt's from its target (124.249).
- Round 33's cards: Tainted Vitae when about to successfully hunt, a bleed
  toll after (125.203); Igo's rulebook hunt loses its +1, a card hunt keeps
  its stealth (72.2) (125.104); Jayne Jonestown +1 stealth on every hunt, a
  card's too (125.112); Rabbat's hunt blood may go to the pool (125.171).
- Round 34's cards: Masquerade Endangered played after the hunt: the blood it
  left back to the bank, the hunt still successful, copies by others stacking
  (owner, 2026-11-20); not on a hunt that gained nothing (LSJ 20050720-2)
  (126.122, 126.123).
- Round 35's cards: Succulent Vitae on a vampire about to hunt successfully
  (127.201).

### 11.3 Equip

- Equip from hand or from another minion (one's own: NRA-exempt and
  repeatable, 1.4); from a minion in torpor too; "only one vehicle": a
  second vehicle never offered (from hand, another minion, or two in one
  equip); a blocked equip action leaves the equipment (9.2).
- Searched equipment (Magic of the Smith, Michael Harris — the search is an
  equip action, TOM 19960130): only equipment the vampire can equip and
  whose blood cost it can pay, with the reductions it could take (a search
  may find nothing, PIB 20121028); a pool cost that ousts is allowed (9.3,
  38.5). Vast Wealth ("the first equipment you find"): no choice; if
  requirements are unmet, it cannot be placed or its blood cost is
  unpayable, it is burned without cost (TOM 19950407); a pool cost that
  ousts is paid (RTR 19941109) (9.3); a unique already in play under its
  Methuselah is burned as unplaceable (12.3).
- Concealed Weapon: the weapon named as the card is played, still in hand
  until it resolves (LSJ 20100130); "cannot cost 3 or more pool" reads its
  cost as modified in play, not the reductions announced with it nor
  another source paying it (Ravnos Cache's counters pay a .44 Magnum, never
  let in an AK-47, LSJ 20080125); "inflict (with a regular strike)" reads
  the card's printed strike, the minion's strength aside (Righteous Blade's
  strength+1 is 2); requirements apply (a Salubri's Righteous Blade); not
  the equip action — the minion may still equip that turn (LSJ 20080815) —
  and no action-keyed reduction (Charisma) (63.9).
- Disguised Weapon [OBF]: played as the strike is chosen, the vampire then
  chooses its strike (the weapon's included); a weapon whose cost cannot be
  paid is not offered (58.17).
- British Museum's unlock: once each turn per minion; the minion must have
  successfully performed the equip action with such a card from hand
  (35.3). Hackerspace: "each Anarch you control" counts Anarch vampires in
  torpor too; an Anarch "comes into play under your control" as it is
  moved out of the uncontrolled region; its counters pay any equip an Anarch
  of its controller's makes, no lock, as Ravnos Cache's are spent (58.12).
- Confiscation: the chosen vampire takes the equipment only if it can hold
  it ("a minion can have only one …"); otherwise nothing happens (51.3).
- Stored cards an equipment takes as equipped: §19.4. The equipment's own
  readings: §16.3.
- Dark Web Procurer: an equip action (TOM 19960130), not the same action as
  equipping from hand (ANK 20180817); a non-unique equipment of 1 or fewer
  pool, a blood cost no pool cost (caps read narrowly) (80.28).
- Helen Fairchild takes no equip action and holds no equipment but a location
  equipment Vast Wealth puts on her (113.19).
- Forger's Hammer played once blocks are declined, before the weapon's cost;
  onto the weapon from the ash heap; its +1 follows the weapon, the strike's
  kind (121.51).
- Round 31's cards: Leather Jacket unlocks after any equip action; burns to
  prevent a strike (122.100).
- Round 32's cards: an equip from hand offers each version its vampire's
  Disciplines meet, a found or stored equipment enters at the version its
  player chooses among those (Tinglestripe) (124.11, corrected 2026-11-19,
  Batch 125: 125.17); Gift of Bellona [VAL] equips a blocked weapon before
  combat, not the equip action, idle the first round (124.96).
- Round 33's cards: Bloodstone on another's minion a directed equip, the
  equipper's +2 intercept against its bearer, an ally equipper nothing; its
  recipient gone, it fizzles (125.41); Incriminating Videotape's minion chosen
  as equipped, by a search at resolution (125.106); Powder of Rigidity's equip
  unlocks at the next discard phase (125.166).
- Round 35's cards: Sleight of Hand is no equip action (owner: the 2021 text
  over TOM 19960130, D34) (127.195); Jack Dawson equips a weapon from hand as
  he leaves the uncontrolled region, no equip action (127.123); Joaquina
  Amaya's stealth on equip actions (127.126); Reg Driscoll moves what his
  equip action got, all to one ready minion, a move not an equip (127.178).

### 11.4 Employ and recruit

- An ally or retainer put in play by another card is not recruited or
  employed (D2, §3.7): it may act the turn it enters (40.10, 44.4); Pack
  Alpha's retainer is paid and put in play, not employed — employ-action
  riders (Feral Hound's unlocks) do not apply (22.2); Piper's actor (28.10).
- Recruit and employ reductions: Inyanga (59.5); Charisma's "recruit ally
  actions" needs the normal action (36.5).
- Third Tradition: Progeny: "cannot perform actions this turn" — as a
  recruited ally; the blood moved over its capacity drains (70.18).
- Fleshforge Chamber: a ghoul put on the Chamber from hand is replaced; one
  played from the Chamber is not (it did not leave the hand); once each
  master phase per copy (37.1).
- KRCG (not in rules-qa): "can act the turn it is recruited" does not let
  an ally act in an opponent's turn (ANK 20200930); an ally may use "lock
  this ally" abilities the turn it enters (ANK 20180517).
- Charnas the Imp: put on any minion, an employ action whatever the target
  (ANK 20230408), directed at another Methuselah's minion's controller (+1
  stealth: the employ's own), on the target only when played (else on the
  playing minion, LSJ 20090824); controlled by its employer's controller; 1
  damage in that controller's unlock phase, out of combat; the employer
  about to be burned, its controller may put Charnas on any other minion in
  play, any Methuselah's — declined, it burns; an oust removes it (ANK
  20180408) (76.8).
- Nosferatu Bestial's unlock-phase employ: once each unlock phase, not an
  action nor an employ action (LSJ 20080815), its own Disciplines pick the
  version (LSJ 20080803), requirements not as an action's (LSJ 20100725), no
  action's cost reduction (LSJ 20090115-1), not played by the minion (ANK
  20201229) (80.39); not offered with no employable retainer in hand
  (80.40).
- The Summoning [PRE] recruits as normal, a recruit action, the recruiter's
  surcharges paid (116.76, 119.2); Childling Muse's bleed on a Malkavian
  employer only (116.26).
- Round 31's cards: Lobotomy goes on the recruited ally: -1 bleed, no maneuver
  (122.108).
- Round 32's cards: Children of Stone [vis]/[VIS]'s search is an employ
  action, the retainer employed as it resolves (TOM 19960130) (124.40);
  Muricia's Call employs a retainer found as it resolves, at the version its
  player chooses (124.147, corrected 2026-11-19, Batch 125: 125.17), its
  additional life a starting life as Tainted Spring [ANI]'s (124.147);
  Children of Stone [vis]/[VIS]: an employ action of the retainer found
  (124.40, 107.9); Children of Stone [vis]/[VIS] is an employ action of the
  retainer it finds in library or hand (TOM 19960130) (124.40); Swarm's and
  Ilomba's '+1 stealth Ⓓ' is the employ's own (76.8); blocked, Swarm goes on
  the acting minion (124.227); Jibade sneaks every recruit or employ action, a
  card's (The Summoning [PRE]) and an action the Sterile trait bars too, and
  pays 1 less for each ally or retainer, never below 0 (124.123); Zhenga burns
  X after a successful recruit or employ to hire X more, not played normally,
  Charisma's action reduction not reaching them (124.259).
- Round 33's cards: Patrizia names the ash heap retainer at declaration, the
  version her player's choice (owner) (125.154, 125.155); Petaniqua recruits a
  werewolf as if meeting every requirement (115.3 widened) (125.160).
- A retainer employed by a card or ability fetching it (Jack of Both Sides,
  Pack Alpha, Muricia's Call, Zhenga, Patrizia Giovanni) meets its path icon
  and its sect and title requirements, not only its clan (125.16); a card put
  in play by a search or from storage enters at the version its player chooses
  among those the vampire's Disciplines meet, as from hand (LSJ 20080803;
  owner, 2026-11-19) (125.17).
- Round 34's cards: Szechenyi Jolán unlocks in the discard phase after her
  recruit or employ action, fizzled too; a card put in play by another card is
  not one (126.182).
- Round 35's cards: Shroud Mastery not on The Summoning (127.192); Nettie
  Hale's stealth on recruits and employs, an action card's too (127.158);
  Sutekh's pool after any mummy recruit, a fizzle too (127.204).

### 11.5 Steal actions

- Steals of blood, life or cards: the target as it is at resolution, what
  is there taken (17.4). Apolonia Czarnecki: any younger vampire, torpor or
  no blood included; excess over capacity drains off (17.4). Gregory
  Winter's steal at a vampire with no blood is legal and steals nothing
  (RTR 20010711) (63.16). François Villon (G2): how much he steals, 1 or 2,
  is chosen at resolution, among what the target has left; the excess over
  his capacity drains (62.4). Goratrix: a ranged steal of blood or life, not
  damage (62.17). Stealing an ally's last life burns it (32.4, 71.13:
  Gabrielle di Righetti, any Methuselah's ready minion, undirected on her
  own).
- Stolen equipment changes host (controller follows, owner stays), no
  requirement checked; a locquipment is a location: not stealable as
  equipment nor taken by the equip action, but stealable by cards that
  steal locations; a steal that would give a second vehicle is not offered
  (17.4). Darius Shirazi's "non-weapon" excludes melee weapons; Camera
  Phone and Laptop Computer may join the pool (17.4).
- No steal of a card in play targets one's own: "you cannot steal a card
  from yourself" (rulebook glossary; owner, 90.4, revising 17.4's own
  steals); Chameleon's "take control" excepted by its ruling (LSJ
  20080803-2); blood steals untouched (71.13).
- Graverobbing: the stolen vampire keeps its cards and blood; burned later,
  it goes to its owner's ash heap; master cards on it stay their player's,
  minion cards move with it; [DOM]'s move is offered at resolution only if
  the acting vampire has the 2 blood (31.5).
- Dominate Kine [DOM] stealing Living Manse: the new controller chooses
  the new host as the action resolves among their minions able to hold it,
  a torpid one too (the requirement not rechecked); burned if none can
  (31.4, RTR 19960112; 88.9).
- Taking control of minions: §17.2.
- Vivienne Géroux's steal: only by a vampire of another Methuselah (80.31).
- Vritra's location of a Methuselah with more locations, read as announced and
  at resolution; Cãoera's blood or life, as a vampire's steal (112.29, 112.37).
- Steals: Annazir, Titus Camille (equipment he may hold, of his predator or
  prey), Xeper (another's ally), Josette (a torpid vampire); a stolen card moves
  onto the stealer, else fizzles (Shaal Fragment, Skaald) (113.6, 113.38,
  113.42, 113.22, 113.137).
- Arcane Appraiser's move off a torpid vampire (116.6); Bulscu's Edge read
  through the action (116.102); New Management (116.63).
- Jayakumar steals another Methuselah's equipment only, no second vehicle
  (121.72).
- Round 31's cards: Succubus steals blood or life; burns life for +1 bleed once
  a turn (122.186).
- Round 33's cards: Alexis Sorokin steals another Methuselah's equipment, no
  equip action (125.21); Ethan Locke's steal is directed at the card's
  controller (125.77); Petru Sipos steals a blood from a torpid vampire
  (125.161).
- Round 34's cards: Hannibal's "up to 2" and Etrius's "up to 3" chosen at
  resolution (62.4) (126.86, 126.73); Mesmerize not offered with no equipment
  to take (RTR 19980928) (126.129); Virgil steals a retainer or all its life,
  Ilomba's replacement applying, his blood burned before the gain (owner)
  (126.196, 126.197).
- Round 35's cards: Fleecing the Gaje a move from a younger vampire, no
  requirement (127.93); Kostantin steals another Methuselah's equipment, never
  a second vehicle (127.136).
- Round 37: "steal this card" never by the card's controller's minions (90.4),
  the mask built for every such ability (129.2); a control change an action
  card's effect makes waits for the losing Methuselah's plays once the action
  is back (129.4); Sound of a Breaking Oath replaces a steal by an action,
  temporary too, the minion burned instead, not by the acting minion (red,
  confirmed by the owner) (129.16); The Marrakesh Codex stolen by another
  Methuselah's vampire (129.11).

### 11.6 Leave torpor, rescue

- The cost is paid at resolution; unpayable then, the action fizzles —
  successful, not blocked (Freak Drive playable), no effect, the vampire
  paying as much as it can (3.6). Out of torpor by resolution: 28.7
  (§10.2).
- Rescue: who pays (the acting vampire, the rescued one, or a split) is
  chosen as the action is announced; the blood is paid as it resolves; the
  cost is read again at resolution, the split standing: a share its payer
  can no longer meet fizzles the action, each paying its own share as far
  as it goes (48.8, 117.5).
- Torpid Blood's "actions performed by vampires in torpor": the leave
  torpor action and action cards played by a torpid vampire; +1 blood once
  (40.6).
- Venere Carboni: once in each of his controller's unlock phases (71.27).
- "Cannot perform the same action again": rescuing a different vampire
  stays open (23.2). Directedness: rescue of another Methuselah's vampire
  is directed (16.4).
- Rapid Healing is a leave-torpor action (LSJ 19980126), Movement of the
  Slow Body acts from torpor; neither the rulebook action, no blood (ANK
  20181017); out of torpor by resolution, a fizzle (ANK 20220218) (111.38).
- Card rescues pay no rulebook blood (ANK 20181017): Lord of Serenity [for],
  Warding the Beast [val], Root of Vitality [vic], Healing Touch [OBE], Sense
  Vitality, Resume the Coil [NEC] (113.106, 113.154); each is a rescue to every
  rescue reader (Ritual Goblet, Humanitas, Catacombs, Saulot's Healing Touch,
  Minor Boon, Blade Clot, Boss Callihan), its card's cost taking the rescue
  discounts (owner, 2026-11-19) (124.204).
- Resume the Coil pays no rulebook blood, either mode (ANK 20181017) (121.125).
- Round 31's cards: Recure of the Homeland leaves torpor locked or unlocked, for
  free (122.158).
- Round 32's cards: Healing Touch [OBE] rescues for the card's blood only,
  fizzling off torpor unpaid (ANK 20181017) (124.106); Sense Vitality rescues
  without the rulebook's blood (ANK 20181017) (124.203); Zhara leaves torpor
  for one blood less, her own action only (124.258).
- Round 34's cards: Javier Montoya's rescue discount whoever pays, read by
  every rescue path (PIB 20110918, LSJ 20020304-2) (126.99).
- Round 35's cards: Ankla Hotep rescued 2 fewer, any rescuer, after the torpid
  surcharge, floored at 0; a rescue offered only at a cost the rescuer can
  pay, the rescued vampire's change read (Mitchell, Isanwayen) (127.40);
  Miriam Benyona's rescue discount whoever pays (127.153).

### 11.7 Diablerie and the blood hunt

- A diablerie is a directed action at the torpid vampire's controller when
  another's (16.4, 41.5); a blocked leave-torpor action lets its blocker
  diablerize (16.2: Queen Anne can unlock after a diablerie as the blocker
  of a leave-torpor action too). Gone from torpor by resolution: fizzles,
  no blood hunt (28.7).
- The blood hunt is inside the action; the after-resolution window comes
  after it (5.8); between the diablerie and its blood hunt Slake the
  Thirst has a window of its own (68.2, ANK 20201228).
- "Burn a political action card for 1 vote" is available in a blood hunt
  too, one per Methuselah per referendum (5.2); a blood hunt is a
  referendum for "any referendum" abilities (15.2) but no political action
  (51.2) and not "called by" the vampire it is called on (41.3, 42.4,
  59.7).
- Blood cursed (Alu, Wise Frog; rulebook "Blood Cursed"): the vampire
  commits no diablerie — no diablerie action, no diablerie of a blocked
  leave-torpor vampire, no Mask take-over of a diablerie; Abactor's blood
  hunt and a rescue stay open to it (63.1).
- Ariadne: no blood hunt is ever called on her (64.1). Abactor's blood hunt
  is no diablerie (63.2).
- Carlton Van Wyk: his burn may target any vampire that committed
  diablerie since his controller's last turn ended, his controller's own or
  one in torpor included (44.6).
- A passed blood hunt's burn waits on every living Methuselah, the hunted
  vampire's own included, clockwise, for a card answering it (Redline, the
  cancels of Dogs of War and Gangrel Conspiracy), the referendum ending after;
  Redline takes the vampire for good, Independent held by its card (104.3), its
  rush only at another Methuselah's Camarilla vampire (111.5, 111.7).
- Byzar: a diablerie of him is unsuccessful; Amaranth's diablerie resolving
  inside the combat, his return to torpor is a new going-to-torpor moment, a
  second Amaranth playable there (113.9, 113.10). Harlan Graves calls no blood
  hunt (113.18).
- A blood hunt referendum called by a political action (Veles' Hunt, Bernard) is
  a blood hunt for every reader and still a political action (owner; Abactor's
  precedent) (116.88, 116.87, 116.100); Blood Hunt's rush, Karsh's play of it
  (116.14); Count Zaroff's cancel once the blood hunt passed, before the burn,
  as Dogs of War's (owner) (116.104, 122.38); Mictlantecuhtli's diablerie feeds
  his vampires (116.117); Pedrag Hasek cannot diablerize (116.120).
- Charigger at a diablerie of the prey's vampire: the diablerie is
  unsuccessful, as with Byzar, the victim removed with its cards, no blood
  hunt (owner) (121.20);
  Garrote's burn is no diablerie, nor part of its strike (121.55).
- Tajdid lifts only the diablerie bar; its Banu Haqim stay blood cursed for
  every other reader (121.156).
- Round 31's cards: Codex of the Damned teaches younger vampires after a
  diablerie (122.32); Dogs of War cancels a passed blood hunt before the burn
  (122.53); Gangrel Conspiracy cancels a blood hunt once it has passed (122.68);
  Mugur Sabau bleeds one more for each diablerie he commits (122.130).
- Round 32's cards: Fire on the Mountain: a Diablerie card fizzles on a target
  unlocked or out of torpor by resolution, its whole target filter re-read
  (ANK 20210124) (124.83).
- Round 33's cards: Rebirth after a Red List vampire's diablerie action only,
  no blood hunt (125.176); Trophy: Diablerie bars the Red List victim's blood
  hunt and Abactor's (125.214); Phillipe Rigaud's forced diablerie (125.162);
  The Name Forgotten makes a diablerie unsuccessful (121.20) (125.145).
- Round 34's cards: Absolution of the Diabolist and Ebony Fox Hunt cancel a
  passed blood hunt at Gangrel Conspiracy's moment, after the votes, before the
  burn, own turn too (122.68) (126.19, 126.70); Ritual of the Bitter Rose gives
  the victim's blood before it was taken, in combat the blood on the vampire as
  it burns (0 after an aggravated burn, LSJ 19970410), at the after-diablerie
  window for an in-combat diablerie; two copies both pay (owner) (126.163,
  126.164); Muaziz: no blood hunt referendum on her, the Blood Hunt card still
  lands (TOM 19960604) (126.135).
- Round 35's cards: Crimson Fury asked as Abandoning the Flesh at each
  diablerie site; [ANI] the victim burned once, no hunt, the diablerist's own
  burn asked (127.66); Draught of the Soul after a diablerie before its hunt,
  a combat burn by the acting vampire or the resolution of an action burning a
  vampire, never a referendum's (127.77);
  Soul Stealing reads the burned vampire's capacity as it burned (127.198);
  Samat Ramal-Ra never blood hunted, the Blood Hunt card landing (127.181);
  Husamettin's "burns" Monty Coven's, the contract a Contract card on the
  victim, read as it burns (127.115).
- Round 37's cards: Lay Low played by the hunted anarch, an action modifier in
  its own action, a combat card after an Amaranth, else never (D18) (129.10);
  Rubicon reads a burn history: a diablerie, a combat burn by the opposing
  minion, a played card's burn; no blood hunt's, cost's or after-combat burn
  (129.14); Subdued by the Blood undoes a diablerie of more than twice the
  diablerist's capacity, read before it (129.17).

### 11.8 Entering combat as an action (rushes)

- Target a ready minion of another Methuselah (not in torpor), locked or not
  unless printed (Nathaniel Bordruff: locked; Adisa: younger); directed at
  its controller, who alone may block. Unblocked: combat at resolution, part
  of the action, acting minion first; the combat has its after-combat
  window, then the after-resolution window. Target no longer qualifying at
  resolution: successful, no effect (17.3). From an action card: 26.1.
- Rushes printed or granted: Theo Bell, Barachiel, Dafina Hanganu,
  Nathaniel Bordruff, Adisa (17.3); Deep Song (27.2, 27.5); Mobile HQ
  (38.6); a regent's (52.6); Tupdog (62.14); Renegade Garou (+1 stealth at
  another Methuselah's minion, 63.8); Herald of Topheth (62.33); The Red
  List (67.5); Ossian's at any vampire, any Methuselah's (64.6).
- Reginald Moore: 58.6. Obedience against a rush's combat: 55.7, 56.2;
  against Psyche!'s next one: 88.10.
- Coagulated Entity: the blood moved as the action resolves, before the
  combat; any chosen Blood Brother unable (no blood, gone) and the action is
  canceled: no combat; the +X capacity lasts until the action ends, the
  excess then drains (68.6).
- Taunt the Caged Beast [ANI]: both vampires chosen as it is played, the
  prey's then the predator's; it targets both — directed at them and their
  controllers, both of whom may block; no combat if either is no longer
  ready as it resolves; the 4 blood up to capacity (71.21, owner
  2026-10-14).
- Powerbase: Luanda: the chosen vampire (torpid too, D28) enters combat as
  its action once that turn while the card stays locked (it unlocks in its
  controller's unlock phase); the card stolen or burned, the choice is gone;
  the target is another Methuselah's minion only (17.3) (77.16).
- Sense Death: [ani] a younger vampire, [val] any minion; the press and
  [VAL]'s maneuver in the action's own combat only (80.21). Rumble: a ready
  minion, a locked one too; +1 hand size in its combat only; the pool burned
  if the actor is not ready at the action's end, after its combats, blocked
  or not (80.27).
- Aríete's and Valerie Duval's at a ready vampire of another Methuselah; titled
  vampires of another Methuselah into combat with Torque (112.4, 112.20).
- Baroque, Jozz and Langa rush a ready vampire of another Methuselah (113.8).
- Rushes at another Methuselah's minion: Abomination, Scourge, Shiloh Marie,
  Talbot, Wendell, Muddled Vampire Hunter, Veneficorum's Tremere (116.1, 116.75,
  116.125, 116.126, 116.61, 116.89); never between two sworn by The Oath
  (116.66).
- Haqim's Law: Judgment's rush counts as an action requiring an Anarch, its sect
  list naming Anarch (121.63); Warrant's rush at a bearer no longer ready:
  successful, no effect, unpaid (121.172).
- Round 31's cards: Jacques Molay rushes an ally or younger vampire, +1 strength
  (122.89); Lady Zara Slatikov rushes a Baali (122.98); Margarite is rushed by
  another Methuselah's Tzimisce (122.118); Purity of the Beast rushes a prey's
  ally at +2 strength (122.147); Redbone McCray rushes younger Camarilla
  vampires of other Methuselahs (122.159); Templar grants its Sabbat vampire a
  +1 stealth rush (122.193); War Party lets any other Methuselah's vampire rush
  its bearer (122.207).
- Round 32's cards: High Top's and Stone Dog's rushes take a ready minion of
  another Methuselah (17.3) (124.110, 124.222); Stone Dog's rush requires a
  Gargoyle bearer (124.222); Nangila Were rushes another Methuselah's minion
  (124.148).
- Round 33's cards: Covenant of Blood's rush at a ready Camarilla vampire
  (85.6) (125.57); Roxanne rushes a ready small vampire of her predator or
  prey (125.182); Ebanezer Roush rushes a neighbour's ready vampire of
  capacity 3 or less, fizzling if it grows to 4 (125.73); Wynn's rush at a
  neighbour's ready vampire, never a torpid one (17.3, §4.9.3) (125.243).
- Round 34's cards: Ignazio Giovanni rushes a ready vampire of capacity 6 or
  less of his predator or prey (125.182's filter) (126.92); Radeyah's rush as
  Janni's: another Methuselah's ready Ministry (126.153).
- Round 35's cards: Contract's chosen Banu Haqim rushes the attached minion,
  the clan read live; not offered with no Banu Haqim to choose, Dirty Contract
  alike (127.64); Ferox rushes another Methuselah's ready Nosferatu (127.90);
  Kemintiri rushed by another Methuselah's Ventrue (17.3) (127.130); Tariq
  rushes a vampire, not an ally (127.208).
- Round 36's cards: Amelia, Ellen Fence, Huang's rushers, Salinger, Unacceptable
  Appearance, Cardinal Sin, Imperial Decree and Judgment: Death to the Brujah!
  rush by printed or granted actions, directed at the target's controller
  (128.122, 128.133, 128.134, 128.144, 128.75, 128.27, 128.108, 128.109).
- Round 37's cards: Rogue's combat action by another Methuselah's vampire only
  (17.3), +1 stealth with Auspex (129.13).

### 11.9 Other rulebook actions: become Anarch, merge

- Become Anarch (advanced rules): a rulebook action — a ready untitled
  non-Anarch vampire, +1 stealth, undirected; offered only if its cost is
  payable as announced, the cost paid at resolution (2 blood, 1 if its
  Methuselah controls another ready Anarch, read then). Brunhilde's "costs
  vampires you control 0 blood" reaches her Methuselah's other vampires,
  read at resolution, in torpor too, not while contested (58.1). It is an
  action requiring an Anarch for CrimethInc. (62.21).
- Merging: §14.9.
- Taking control as an action (Puppet Master, Ayelea, Chameleon): §17.2.

## 12. Combat

Advanced rules §4 is the normative source (§4.1 sequence, §4.2 range, §4.3
strikes, §4.4 damage, §4.5 prevention and immunity, §4.6 dodge, §4.7
"combat ends", §4.8 presses, §4.9 end of round and new combats, §4.10
weapons). The round: before range, determine range (maneuvers), choose
strikes, resolve strikes (prevention), additional strikes, press, end of
round (rulebook "Combat").

### 12.1 Structure, sides, who plays

- Impulse in combat: 1.2 (§5.1); the acting minion and the opposing one
  (§3.21), then every other Methuselah clockwise from the acting one
  (98.1), offered what reaches a combat it is not in (98.2); a combat with
  no acting minion (1.2). Deep Song moves the acting side (27.5); Hedonism's
  vampire is its queued combat's acting side (53.3); The Guardian's combat:
  the bleeder acts first (41.5).
- A combatant no longer ready (burned, going to torpor) may play
  end-of-round combat cards unless the card excludes it (Taste of Vitae,
  Disarm), and no other combat window (4.5).
- A stolen combatant's combat ends after the damage still pending resolves
  (27.3, LSJ 20020618). A combatant's Methuselah ousted ends the combat at
  once (45.4). A new round started (Telepathic Tracking) with a combatant
  gone in the same window: the combat ends instead (29.9).
- Minions out of the combat: not offered abilities there (15.2) unless the
  card says so — Martyr's Resilience (29.1), Randall (59.8), Tommaso Sforza
  (41.10), Octopod, Three's a Crowd, Coordinate Attacks ("another one (you
  control) in combat": its player's combatant, the card played by a minion
  out of the combat) (68.4); Mob Connections, its controller in the press
  step while a minion of theirs is in combat (33.6); Roger de Camden (41.9).
- A minion in combat with Egidia Arrú leaving the ready region (burned or
  torpor, by anything during the combat) costs its controller 1 pool, even
  if Egidia falls in the same event (16.5, advanced rules §6.4.4).
- Harold Tanner: the hand of the controller of the minion in combat with
  him is open to every Methuselah for that combat (71.17).
- Caique's random discard as each combat he enters begins (112.6).
- Round 32's cards: Free Fight swaps a locked Blood Brother into the combat once
  a round, as before-range closes or as the combat would end; the newcomer
  starts a fresh side with its own "each combat" bonuses, the old combatant's
  effects lapsing (question 13, 124.88), the side staying reading its
  opponent-dependent bonuses against the newcomer before the first round's
  range (124.88); after a mid-round torpor the newcomer goes on where the old
  combatant left, the press step, a new round only by a press (owner)
  (124.89); the acting minion stays the original; [SAN]'s press banked on each
  swapped-in Brother that round; Amelia burns the last opposing minion (ANK
  20200420-1) (124.87).

### 12.2 Before range

- Show of Force's "can gain +N strength": a choice offered before range in
  round 1 of the block's combat (26.2).
- Weather Control's before-range damage is successfully inflicted, so the
  round's first (29.4); Alpha Glint [ANI][FOR] ends the combat in the
  before-range step of any round, Weather Control's damage of that step
  landing first (LSJ 19971110), the range staying at its default (63.4).
- Powerbase: Savannah: the location locked is another unique location its
  controller controls, unlocked; usable in the before-range step of any
  round of a combat whose acting side is its controller's vampire (44.7).
- Tommaso Sforza: before range, a combat whose combatant on his
  Methuselah's side is a wraith or zombie ally, from out of the combat;
  once each turn (41.10). Zip Gun: before range is determined in any round,
  put on the minion (64.10).
- Vampiric Disease's spread happens at close range as the before-strikes
  step opens, between two vampires, either way (59.4).
- Typhonic Beast: before range; +1 strength this combat; [pot][ser] 1 damage
  prevented each round of it, any damage (Horrid Form's); [POT][SER] a press
  this round (78.24).
- Outside the Hourglass: [obf] a dodge without Temporis (25.2); [TEM] before
  range, the vampire's 2 damage, not environmental (PIB 20120426),
  preventable, staged with the other pre-range damage the combatants inflict
  (ANK 20170930), still dealt if the combat ends early (ANK 20180104); one
  superior play per vampire each round; Weather Control's damage that round
  merges with it in a single damage window, unpreventable, added after the
  prevention (owner correction) (78.32).
- Alcoan's and Nkechi's look before range in the first round (113.5).
- Pre-range damage is staged and mended together (Alejandro Aguirre, Portia; ANK
  20170930) (116.133, 116.121); Elysium: The Arboretum ends a Camarilla combat
  before range (116.35).
- Round 31's cards: Monomancy's target may end combat before range, taking the
  card (122.127); Purchase Pact ends a combat between two Sabbat vampires before
  range (122.146).
- Round 32's cards: Winged Second's flier enters another of its player's
  minions' combat as it begins, a reaction (124.253).
- Round 33's cards: Legacy of Power as combat is entered, the first sub-phase
  (LSJ 19980126) (125.121); Petaniqua's before-range damage (125.160).
- Round 35's cards: Phobia's counters burned before range in any round of its
  bearer's blocked action's combat (127.163).

### 12.3 Range and maneuvers

- A strike card with a maneuver (Slam [POT], Aid from Bats) played in
  determine range gives the maneuver at once and commits the round's
  initial strike (only that strike offered at strike choice); the card goes
  to the ash heap as it resolves; Slam's maneuver only closes from long
  range; not playable at the maneuver while the strike could not be used
  (22.1, LSJ 20021028). Slam [POT] ("as above, with 1 optional maneuver") is
  played only at the maneuver, never as the strike (48.4); Aid from Bats and
  Diversion stay playable as the strike (2.5, 48.4).
- A gun's "1 optional maneuver each combat" (.44 Magnum, AK-47, Assault Rifle)
  commits the round's initial strike to that gun: no other initial strike that
  round, none at all if an effect then bars it (Immortal Grapple), no second
  strike card or weapon maneuver that round; additional strikes free; the
  allowance tracks the gun (10.1, LSJ 20090528-2-2, PIB 20141026, LSJ
  19980302-2). Deer Rifle: two maneuvers each combat per copy, the second
  committing the strike to the same gun again (71.5). Zip Gun's maneuver
  commits the strike (64.10, LSJ 20021028); a committed weapon strike is made
  through any card or ability using that weapon's strike (Strike with
  Conviction at +1, as Target Vitals aims it: 87.42). Lam Into [for] played at
  the maneuver commits the round's strike (the weapon's, if chosen), not
  usable while the strike could not be (57.4).
- Sniper Rifle: offered to the blocker before range in the first round,
  only while no other effect set that round's range, and only if the
  bearer had it when blocking (not equipped afterwards, Concealed Weapon);
  used, it skips determine range (RTR 19970630, ANK 20180720) and commits
  the initial strike to the rifle (10.5).
- Additional maneuvers: Quick Meld [PRO] usable later in the same
  determine-range step (after an opposing maneuver), at either range, once
  this round, 1 blood paid as used (59.2); Dance with the Devil [OBF]/[THA]'s
  extra maneuver only at long range, after the card's own, its blood paid
  as used (54.6); Nose of the Hound [spi]'s "an additional optional
  maneuver" — two in that combat, [SPI] any ready minion (71.20).
- Once-each-combat maneuvers: Abaddon, Saku Pihlajamäki (14.2); Renegade
  Garou (63.8); Make the Misere [cel]'s maneuver is one for the combat
  (31.7); Ruins of Ceoris: one use over the combat, a maneuver (before or as
  range is determined) or a press, a Tremere antitribu bearer only, read
  live (62.27). Roger de Camden's maneuver is given and used as the range is
  determined, for any minion of his Methuselah in combat, himself included;
  once each turn (41.9).
- Mind of the Wilds: the maneuver banked for the first round of the block's
  combat only; the blocker barred from "strike: combat ends" for the rest
  of the action, any round of any combat (64.5, LSJ 20100308).
- "Cannot maneuver" (Ni Dieu ni Maître [ani]): no maneuver at all, granted
  ones included (70.12). Ossian's freeze: a vampire opposing him that played
  a card requiring Auspex in the current action (any action, LSJ 20050201;
  the Discipline the card was played with) uses no maneuver nor strike for
  the rest of the first round — from the combat's start, or from that card
  on mid-round (an Auspex strike played first stands, ANK 20210614); it may
  still play an effect setting the range that is not a maneuver, not a
  Sniper Rifle (a strike commitment, LSJ 20100827), the range set once
  (64.6).
- Thrown Gate: a ranged strike with an optional maneuver, committed at the
  maneuver as Aid from Bats ("an optional maneuver" read as the window
  matrix's maneuver rider); no maneuver without the strike (LSJ 20021028)
  (78.23).
- IR Goggles: a maneuver each combat, any round, any bearer (80.16).
- Federico di Padua's maneuver as range is determined in round 1; Foldable
  Machine Gun none in round 1; Spirit Claws [pro][spi] as range is determined;
  Olid Loa bars a maneuver to close and a press to continue (113.15, 113.89,
  113.143, 113.116).
- High Ground's range set is no maneuver (116.45); Backstep from close only
  (116.9); Beretta's maneuver commits its strike (116.11).
- Amria's maneuver only to long; Mercury's Arrow's and Gemini's Mirror's
  maneuvers commit their strike, never while strikes are barred (121.4, 121.97,
  121.56). Selective Silence [QUI]'s range set for blood, not reset, an earlier
  setter first, never by an ally (121.137); Target Head's next range chosen as
  its damage lands (121.159). Target Leg spares a banked maneuver or press from
  a card requiring Obfuscate, Blood Sorcery or Flight (Hunter's Mark's press),
  each recording its card's Disciplines, and bars the rest (121.160, 121.161).
- Omael Kuman sets the first round's range once, a range set first keeping
  priority (121.109).
- Round 31's cards: Gang Tactics closes every round of the block's combat
  (122.66); Leo Washington's older opponent gets a first-round maneuver
  (122.105); Mowgli never maneuvers to long range, from any source (122.129);
  Saturday-Night Special's maneuver commits its strike, not offered when barred
  (122.168); Shadow of the Beast gives a maneuver each combat, superior a press
  too (122.174); Shadow Step sets the range for 2 blood, never over a set range
  (122.175); Shadow Strike's maneuver commits its strike, not offered when
  barred (122.176); Survivalist locks to give a Brujah antitribu in combat a
  maneuver (122.188); Ysador keeps non-infernal, non-demon opponents from
  maneuvering to close (122.212).
- Round 32's cards: Leapfrog [SPI] carries no maneuver (124.133); Rigor Mortis
  [THN] cancels an opposing maneuver once each round per copy in effect (D7):
  the range as before, the maneuver's committed strike kept, its banked press
  canceled, a Swoop's strength kept (§1.8.4); the minion may maneuver again
  with another source (red) (124.194); Stone Quills: no maneuver
  where its strike is barred; [tha] none (124.223); Swoop closes only, not
  offered at close; +1 strength to the round's initial strike only (124.229);
  Asanbonsam Ghoul: a block's range setters apply in play order, the first
  winning: the acting side's as announced (Gang Tactics, Storm Sewers), then
  the blocker's own (Asanbonsam Ghoul), then Neutral Guard's default (PIB
  20120214) (124.18); Internal Recursion [tem] sets the first round's range,
  an earlier setter first (124.118); Neutral Guard sets every round of every
  combat of the action long, after the block's riders and before in-combat and
  next-round setters (PIB 20120214); a first-round rider keeps round 1 only
  (124.149); Skin of the Chameleon gives a maneuver or press if blocked, as
  Mind Tricks (124.211); Squirrel Balance [cel] sets the block's first round
  long, first of the riders; against Gang Tactics the first played (124.219);
  The Kikiyaon burns 1 blood for a maneuver once each combat, Tharmas's
  (124.129).
- Round 33's cards: Fear of the Void Below [dai] a long default, no set range;
  a set range wins; the Flamethrower backfires at it (85.20) (125.78); Grasp
  of the Python [SER] fixes the next round close and hand-only, both
  combatants even dodged (owner; open for the Rules Director) (125.90,
  125.91); Don Cruez buys one maneuver for a blood over the whole combat
  (125.68); Michael diCarlo's long range in his own action's combat, an
  earlier setter first (84.1) (125.139).
- Round 34's cards: Cailean sets each round's range, an earlier setter
  prevailing (126.39); Song in the Dark's close strike offered at long range, a
  no-op (126.176).
- Round 35's cards: Form of the Serpent's type as played (D18) (127.94);
  Shadow Parasite at long range only (127.190); Nehsi's maneuver once each
  combat (127.157).

### 12.4 Choosing strikes

- A strike must be chosen, default hand strike; "no strike" is rare: a
  committed strike that cannot be performed, or a card letting the minion
  not strike (4.3). Ineffective strikes stay legal (a hand strike at long
  range, a dodge with no opposing strike) (4.3). A strike naming the kind
  it acts on (Entombment's "the opposing ally", Coma's "the opposing
  vampire") is not chosen against the other kind (76.11).
- A dodged strike resolves, without damage: none of it applies to the
  dodging minion or their possessions, what it does to its striker still
  happens; a strike that "has no effect on this vampire" (Eyes of Blades
  [AUS][CEL], Gemini's Mirror [OBF] tails), or made where it does nothing (a
  hand strike at long range), resolved likewise; only one combat ended
  before never resolves (122.214). So dodged, Molotov Cocktail goes on its
  striker and Escaped Mental Patient burns (76.10, 122.62); a "burn after
  use" weapon burns (84.2); combat ended first, neither (ANK 20200203-1).
- Range: close unless the strike says (D23; 21.1). Heroic Might's "strike: burn
  equipment": close range, the equipment named as the strike is chosen, a dodge
  stops it (26.6). Kaymakli Fragment's "an opposing minion can strike: steal
  this equipment" — the strike of the minion in combat with its bearer, at
  close range, dodgeable (71.23). Fast Hands' "steal weapon": the weapon named
  with the strike moves to the striker as it lands (a steal: no requirement or
  cost), not if the striker cannot have it; with first strike, a strike with
  that weapon resolves no more (70.11). Canine Horde [ANI]: the opposing
  minion's equipment named with the strike (Weighted Walking Stick included, a
  location not); with first strike, at either range; not offered against a
  minion with none (RTR 19980928) (62.18). Donnybrook [obf]: the equipment or
  retainer is the opposing minion's, named with the strike; resolved with first
  strike, it burns before the opposing strike resolves (a weapon so burned
  strikes for nothing), a dodge protecting an equipment, not a retainer (44.9;
  corrected 2026-11-20, Batch 126: 126.12). Voracious Vermin [ANI]'s additional
  strike (burn weapon): the superior version only if the opposing minion has a
  weapon; not optional once chosen; none if no weapon is left by then; any
  range; a dodge stops it (22.3).
- Strikes with a price: the unnamed's strike blood paid as it is chosen, not
  refunded if dodged; 2R aggravated, effective at any range (62.16);
  Preternatural Evasion [CEL]'s blood burned as the strike is chosen, so
  not offered to a vampire with none nor to an ally ("this vampire"); a
  burn, not the cost (63.5, ANK 20200703-2). Djeneba: "strike cards" are
  cards played in a strike mode, a dodge included; a combat card played
  otherwise is untouched, and so are her own; the minion in combat with her
  pays, whether she acts or blocks; an ally pays in life, its last one too —
  it burns and the combat ends (ANK 20180928-1); a strike card its player
  cannot pay for is not offered (42.2).
- Printed strikes: Contagion [DAI]'s strike, close range, once over the
  combat; its counter is the striker's controller's; the steal optional once
  their counters equal the minion's capacity or cost (35.2), after the
  strike's resolution, damage pending applied first, the combat ending
  (62.19). Nephandus's strike 1R (62.24). Flávio Gonçalves', Phaibun's
  "once each combat, strike: dodge" is chosen as the strike; Immortal
  Grapple bars it; Phaibun's random discard happens as the strike is
  chosen, then replaced; not offered with an empty hand (14.2).
- Anticipation [aus] "use a melee weapon strike": the weapon's own strike,
  riders included (Righteous Blade's press), at +2 damage (weapon gone by
  resolution: no effect); [AUS] also cancels a strike card played at the
  maneuver (Slam) (29.7).
- Strength: "+1 strength" adds to base 1 or to a set strength (Torn
  Signpost); "in combat with X" reads the opposing minion (13.2). Kasim
  Bayar: political card picked as used, then replaced; +2 strength for every
  round of that combat, adding to a set strength (14.2). Gabriel Tremblay's
  discard for +1 strength: untimed within the combat, once each combat, for
  every round left (57.3). Monstrous Form's "+1 strength this round" at any
  combat impulse before strike resolution (26.7). Make the Misere [pot]'s
  +1 for the whole combat (31.7). Street Cred: "younger" than the vampire
  playing it (the blocker too); the damage compared is the strikes'
  successfully inflicted this round; one each turn per vampire (60.11).
  Bone Spur: untimed — before the strike it should affect resolves, after
  both strikes are chosen too (RTR 19960112); [pro] this round's hand
  damage, [PRO] every later round's as well (64.3). An Anarch Manifesto's
  strength to a titled non-Anarch vampire in combat with the bearer, read
  live (71.14).
- Lam Into: each Discipline is the hand strike or a melee weapon of the
  vampire's at that bonus; "do not replace until after combat" is replaced
  as the combat ends, before the after-combat window (57.4).
- Island of Yiaros: X is the votes the vampire holds — title, printed, borne
  and its clan's (New Carthage) — a priscus's ballots none (RTR 19970630);
  for the controller's own striking vampire, after both strikes are chosen;
  "for that strike" is this round's strength (an additional strike that
  round gets it too); Adhiambo's "actions to enter combat with a minion"
  include the Red List hunt (74.9).
- Mantle of the Bestial Majesty: the vampire's hand strikes are aggravated
  until its controller's next unlock phase, as blocker too, its other
  strikes not; [PRO] +1 strength as long (Gear Up's duration) (78.35).
- Strikes barred or committed: Tanginé only dodges or ends against a Salubri;
  Rock Cat's small opposing vampires none in round 1; Pounce none the rest of
  the round as it lands; Charge of the Buffalo [spi] commits a close hand
  strike; Joumlon's Axe commits its strike (113.37, 113.130, 113.122, 113.65,
  113.102).
- Named with the strike: Morlock's retainer (not offered with none), Absorb the
  Mind [MYT]'s master: Discipline card (taken as it lands), Autonomic Mastery
  [dom]'s kind (113.29, 113.43, 113.48).
- Haymaker commits the initial hand strike (116.43); Stutter-Step [CEL] is a
  hand strike and a dodge (116.84); Brute Force's levels (116.20); Still the
  Mortal Flesh [DOM] against an ally only (116.83).
- Round 32's cards: Earth Swords: ranged strikes 1R–3R (124.70); Winged
  Second: its own strike choice each round after its combatant's, in the
  normal pair, as if at close range: none, a hand strike, a melee weapon it
  bears, or a hand or melee strike card, no aim, its riders unused (124.253).
- Round 33's cards: Grasp of the Python a grapple card (89.8) (125.90);
  Immense Size bars grapples from the play on, a grapple in force standing
  (125.105); Rapid Thought [CEL] swaps who chooses first, once a pair, beside
  a committed strike (125.174).
- Round 34's cards: Shotgun Ritual opens its vampire's round-1 [tha] strike
  cards, Blood to Water (no strike) still barred (126.173).
- Round 35's cards: Blood of the Cobra's hand portion close-range only and no
  hand strike to its readers (127.53); Torment the Soul not in round 1
  (127.217).
- Round 36's cards: Primal Instincts [AUS] cancels the acting vampire's whole
  strike card, its after-combat effects included, the card spent (RTR 20040501)
  (128.20); Machine Blitz and Up Yours! read the named weapon without using it:
  its regular strike at the default strength of 1 (LSJ 20020702), never
  aggravated, or its printed pool cost (128.15, 128.16).

### 12.5 Aims and plays on a chosen strike

- Aims (Target Vitals): the strike is chosen first, then an aim may be
  played on top of it — the striking minion's Methuselah gets one decision
  after its strike choice, an aim or pass, before the strikes resolve; a
  strike committed at the maneuver likewise (62.1, owner 2026-10-11).
- Target Vitals: the aim's +2 damage joins a damaging strike's damage as it
  resolves, of its kind and preventable with it ("additional damage inherits all
  of the properties of the base damage", RTR 19970630); "the opposing minion
  cannot press this round" only when damage lands after prevention (55.1). Under
  Immortal Grapple it can be played on a hand strike; on a committed strike (a
  .44 Magnum's) it is played in the strike phase while that strike can still be
  used; a grapple forbidding it, the committed strike is not usable and Target
  Vitals cannot be used on it (55.8, LSJ 20080409).
- Rötschreck is played any time in the announce-strike step once the
  opposing strike is announced, before or after the vampire's own (LSJ
  19990217), additional pairs included; "an opposing minion attempts to
  inflict aggravated damage" reads the chosen strike (aggravated at its
  source, effective at the range, not aimed at a retainer) (44.8); on any
  Methuselah's vampire facing it, by any Methuselah but the active one
  (94.1).
- Mikael Birkholm: the first aim of his library, played as if from hand, never
  after another aim on that strike (113.28).
- Target Retainer after the strike is chosen, its cost paid when canceled
  (116.85); Dragon's Breath Rounds on the user's gun after strikes are declared
  (116.32).
- Target Hand, Head and Leg: in the strike step on a committed strike, never
  under a grapple, one aim a strike, canceled for discarded combat cards with
  their cost paid (121.158, 121.159, 121.160). Baal's Bloody Talons and Strike
  at the True Flesh on their player's own melee weapon strike, after strikes are
  chosen (121.8, 121.149).
- Round 32's cards: Darkling Trickery [MYT] after a ranged weapon strike is
  chosen: no damage from it, 1R to its striker through a dodge (124.56);
  Gualtiero, out of the combat, raises a Giovanni's chosen [nec] strike by 1
  in its own kind (TOM 19960225), a no-damage strike a legal no-op (124.102).

### 12.6 Strike resolution, first strike

- First strike: the strike resolves alone; the opposing strike waits for
  its damage to be prevented and applied, and is lost if its minion is no
  longer ready (burned, in torpor) or the round is over; a dodge opposing it
  still resolves at once (it protects); both with first strike resolve
  together (58.2). Wise Frog: first strike in a combat with a vampire
  younger than her, read as the strikes resolve (63.16).
- "Strike: combat ends" resolves first, before any first strike (rulebook
  "Combat Ends"), so no damage lands beside it (63.4); Saulot's Guiding
  Wisdom ending a combat: no strike resolves (advanced rules §4.7.2), the
  end-of-round window still opens (advanced rules §4.9) (19.5). Memory Rift [pre]: "strike:
  combat ends" offered in the first round of the combat its block starts
  (62.23).
- A strike's riders keyed to landing need it to land: "put this card on the
  opposing minion" (21.1); a dodge stops strikes that burn or steal (22.3,
  26.6, 44.9, 71.23).
- Quick Jab's cap applies after every addition (121.124); Forearm Block's first
  strike on the next round's initial strike, kept through a dodge (121.50);
  Shadow Feint's first strike this round (121.140); Scorpion's Touch landing
  first weakens the opposing strength strike (121.136).
- Round 31's cards: Backstab's first strike: initial strike only, before
  resolution (122.12); Escaped Mental Patient burns at combat's end only if his
  strike resolved (122.61).
- Round 32's cards: Jack Dawson strikes first against a Werewolf-subtype ally
  (124.121).
- Round 33's cards: Silence of Death: first strike with hand and melee weapon
  strikes (125.193).

### 12.7 Damage

- "+1 damage from each strike or damaging effect against" a minion (Dam the
  Heart's River) reaches every damage it takes in that combat: a strike's,
  a retainer's, environmental, an effect's in combat, and after-combat
  damage played in it; never a non-damaging strike; the extra of the base
  damage's kind (84.6). Two plays of an uncapped extra add up (84.8).
- Mixed normal and aggravated damage: when a prevention covers only part,
  the preventer chooses which points go unprevented (one may want torpor
  with no blood lost); non-aggravated-only prevention (Soak) never touches
  aggravated points (4.2, LSJ 20040812-2).
- Strike damage to a retainer waits with the combatants' damage (prevention
  step) and is applied with it; life stolen from a retainer moves at once
  (29.2).
- The preventing player chooses what they prevent (strike vs other damage,
  environmental); Disarm's "successfully inflicted more damage" counts strike
  damage landing after prevention, all the round's strike pairs (29.3).
- Flesh of Marble applies as damage lands, after every other prevention
  (29.4).
- Damage bonuses: Noluthando's +1 on each of his ranged strikes (weapon or
  card) at either range, not hand or melee; on a gun it is gun-strike damage
  (14.2). Target Vitals' add-on: 55.1. Psychic Assault is normal at its
  source — an aggravating effect (Dawn Operation) leaves its damage normal;
  Black Hand read on the striker as it resolves; unpreventable damage is
  still reduced by Nephandus (LSJ 20100519) (62.26). Dawn Operation
  aggravates every damage on the vampires in the combat, environmental and
  retainer damage too (PIB 20150603-1) (90.1).
- Nephandus's reduction is its own step, before prevention, for each strike of
  the opposing minion — hand, melee weapon, ranged, unpreventable included —
  and a strike's damage after combat (Catatonic Fear); not environmental damage
  (Carrion Crows); an aim's add-on joins the strike's damage, not reduced
  separately (LSJ 20091123-2) (62.24); after the strike's ammo and Joaquin's
  gun bonus, off the loaded strike's whole amount (LSJ 20100519; corrected
  2026-11-20, Batch 126: 126.16), Mateusz Gryzbowsky's likewise (126.125).
- FBI Special Affairs Division: the 2 damage dealt as the combat ends,
  before after-combat effects (40.9). Zip Gun: its bearer takes 1
  environmental damage the first time it strikes with it each combat, none
  if the gun is gone first (LSJ 19970801, LSJ 20100310) (64.10).
- Damage out of combat: Neighborhood Watch Commander's 1 normal damage (the
  vampire burns a blood, else goes to torpor) (65.2); Alonso Petrodon's
  (57.1).
- Advanced rules §4.4 (sources, environmental damage, aggravated, one
  block of damage resolution).
- Dark Steel: [obt][pot] a combo (25.2); its environmental damage is dealt
  in normal strike resolution at close range each round of that combat,
  against a dodge too; none after the combat ended or a combatant went to
  torpor by first strike (RTR 19941109, ANK 20200422) (77.21).
- The Dracon: +1 damage on a ranged strike that deals damage, +1 blood or
  life on one that steals, each where the strike does it, at close range
  too; none on a strike dealing none (RTR 19960221); [vic] the played mode
  (77.22).
- Selena: a werewolf's damage on her is aggravated, its strikes' and
  Samuel Haight's Riposte [cel] after combat (the striker's printed
  aggravation read as it lands), not Weather Control's environmental damage
  (77.23, corrected 2026-11-19, Batch 125: 125.245); Righteous Endeavor's
  "infernal" is the printed trait (77.23).
- Franciscus: burned, not sent to torpor, once more than 3 damage has landed
  on him in one combat — after prevention (29.3), every round and kind
  (78.19).
- Domain of Evernight [tem]: all damage to vampires in the combat its
  blocked action leads to is aggravated, both sides, environmental too, none
  after the combat (Dawn Operation's, LSJ 20020314); [TEM] after a
  successful action, still in it (LSJ 19981028, ANK 20190425); one superior
  play per vampire each turn (78.27).
- Elie Sansaricq's corruption on her strikes' damage landing; Hálito Negro's
  retainers hit with its strike, through a dodge (112.46 corrected 2026-11-20,
  Batch 126: 126.12); Ron Zertnert's unpreventable point at the press step from
  out of the combat (112.12, 112.46, 112.54).
- Environmental each round through a dodge: Blissful Agony [val], Groaning
  Corpse, Razor Bat; Eye of Unforgiving Heaven on both combatants and their
  demon retainers, a dodge sparing the dodger only (owner), the striker's own
  damage bonuses on every recipient (owner); Potio Martyrium's 3 at any range;
  Compress not a hand strike (113.56, 113.93, 113.125, 113.86, 113.87,
  113.121, 113.71).
- Added damage of the strike's kind, none on a strike dealing none: Blessing of
  the Name, Blood Tempering, Sword of the Righteous, Vengeance of Samiel
  (113.54, 113.59, 113.146). Scourge of Alecto's capacity gap, capped at 4,
  every bonus counted, Dam the Heart's River's too (owner) (113.134, 113.135).
- Gotsdam treats aggravated damage as normal at a combat's damage resolution
  (116.95); Bomb's bearer damage (116.16); Repair the Undead Flesh heals
  aggravated damage (116.73).
- Round 31's cards: Body Arsenal makes this round's hand strikes aggravated
  (122.22); Burning Wrath: all the hand strike's damage aggravated, bonus
  included (122.25); Hektor's hand strikes aggravated; Baali bleed his
  controller harder (122.75).
- Round 32's cards: Devil-Channel: Hands aggravates hand damage for the
  combat; Increased Strength's extra aggravated on it (84.19) (124.63);
  Strength of the Bear's copies add up; it, Bear's Skin, Invoking the Beast's
  strength and Vitae Block [ani]: an ally plays them as a vampire, getting
  them (D16, 121.179), none plays them otherwise (122.181) (124.225);
  Elephant Guardian's 2 damage to the acting minion at close range,
  environmental through a dodge (124.74).
- Round 33's cards: Janey Pickman's aggravated hand strikes bought after both
  strikes are chosen (125.110); Janni's +1 on a weapon's damaging strike,
  Bundi's hand strike included (116.21); none on a strike dealing none
  (125.111).
- Going to torpor is read on the damage as it will land, after immunity and
  the aggravated-as-normal conversion: a vampire mending it is not going into
  torpor, so Decapitate is not offered (125.5).
- Round 34's cards: Cauldron of Blood's +2/+4 hand strike inherits aggravated
  hands (TOM 19960225) (126.44); Eldritch Glimmer's X burned as the strike is
  played, kept if dodged or canceled, +X ranged of the strike's kind (126.71);
  Mateusz Gryzbowsky's strikes at long range 1 less, off the loaded strike's
  whole amount (126.125); Reverend Blackwood: a strike requiring [tha] is a
  strike card played using it, a weapon's none (126.160).
- "Damage aggravated against" a kind of minion is read at every damage site in
  the combat, strikes, grapple and pre-range damage, never after-combat damage
  (advanced rules §4.4.3; ANK 20210620): True Faith on an infernal, Akhenaten
  on a Ministry (127.1). A strike's bonus against an ally is read as the
  strike resolves, of the base damage's kind, and reaches the opposing ally's
  retainer it is aimed at (advanced rules §4.2.3) (127.10). Dam the Heart's
  River's +1 reaches the press step's damage, once per side and step (84.6;
  PIB 20150520, ANK 20181128) (127.15).
- Round 35's cards: Akhenaten's damage on a Ministry aggravated in combat,
  never after it (advanced rules §4.4.3) (127.30); Mass Reality adds damage of
  the strike's kind to its controller's minions' weapon strikes, copies
  stacking (127.148); Blood Agony [qui] spent by the next hand or melee weapon
  strike to resolve, dodged too, lapsing with the combat (127.51); Coagulate
  Blood's +1 against an ally, reaching the ally's retainer it is aimed at
  (127.62); Dagon's Call's press-step damage, Dam the Heart's River's +1 on it
  once per step (127.69); Mary the Black has Lady Vadislava's ability
  (127.146); Vascular Explosion's ally bonus unpreventable (127.226);
  Bajazet's hand strikes aggravated for the round, before resolution (127.44);
  Thetmes's hand strikes aggravated (127.212).
- Round 36's cards: "1 less damage from each strike or damaging effect" reaches
  every source, before prevention (Walks-With-Might, 84.6) (128.86); immunity to
  melee weapon damage reads the printed label (Werewolf Pack, 127.236) (128.87);
  Twisting the Knife after the preventions, 3 successfully inflicted (128.23).

### 12.8 Prevention and immunity

- Prevention cards are played only with damage to prevent (advanced rules
  §4.5.1; LSJ 20001114). Rolling with the Punches [FOR] covers the opposing
  minion's additional strikes later in the round too; not environmental or
  retainer damage; playable only with strike damage pending (21.3).
- Kevlar Vest: gun or non-gun branch chosen once each combat; the
  prevention may be split across rounds and exchanges (LSJ 20081210; ANK
  20200318, LSJ 20001114); leftover gun points prevent nothing else; gun
  damage not from its strike is not "damage from gun strikes" (10.3).
- Martyr's Resilience ("an unlocked vampire not involved in the combat",
  any Methuselah's, ANK 20181101): after both combatants' prevention, every
  Methuselah in turn clockwise from the acting one may prevent with such a
  vampire, on either combatant or a retainer on one; a combatant's
  controller may also play it in their own prevention; mixed-damage
  allocation is the Martyr's player's (29.1). Randall: out of the combat
  only, in the step for minions out of the combat, any Methuselah's combat,
  locked or in torpor too, once each turn, only while non-aggravated damage
  is pending on the target (59.8).
- Printed prevention: Opikun usable in torpor (LSJ 20011022) and on
  himself, blood burned as used, only while non-aggravated damage from the
  opposing minion's strike is pending on that vampire in its prevention step
  (LSJ 20040812-2), never on other damage (Carrion Crows'); Rowena 1
  non-aggravated once each round, in her prevention step (14.2); Lodin only
  damage from an opposing minion's strike, aggravated first (no allocation
  asked), to Lodin only, once each combat (59.10); Omaya any damage pending
  on her, once over the combat (62.17); the Great Beast any damage, once
  each combat (60.20).
- Beast Meld [ani][pro]: prevents 1 damage, once, at any point of the
  block's combat (any round) (30.6). Unflinching Persistence [FOR]: the later
  prevention is optional, any damage pending on it this round (aggravated
  included), once, lost as the round ends (58.18).
- Immunity is not prevention: Valerie Diaz's ("immune to all
  non-aggravated damage from a strike or damaging effect") is used at the
  prevention step, for the opposing strike's normal damage or the other
  normal damage pending that round taken as one damaging effect;
  "cannot be prevented" does not stop it; "once each round": one use a
  round, for a single strike or damaging effect (38.3, 38.8; 38.8
  supersedes 38.3's "multiple times").
- Carolina Vález: immune — the damage of allies and retainers, any
  Methuselah's, is inflicted, never successfully: none lands (LSJ 20010627;
  116.138); an ally's weapon damage is the ally's (76.19).
- Mythic Form: played before range in the first round, one each combat; +1
  strength and 1 non-aggravated damage prevented each round, any damage,
  never aggravated (LSJ 20040812-2); [PRO] also a maneuver this round and a
  2R aggravated strike once each round (78.33).
- Stunt Cycle: at long range only; its prevention of the opposing strike's
  damage covers what lands (RTR 20041202), none carried over (ANK 20200318);
  an opponent with Celerity may burn 1 blood to prevent the whole strike, no
  cost (ANK 20210226), never an ally's life (§3.14) (corrected: not any
  minion with Celerity) (78.34).
- "Should go to torpor" (Undead Persistence, Amaranth, Decapitate): the
  first card played averts the torpor, so none after it (RTR 20010711, LSJ
  20030214); the persisting vampire stays ready and wounded, sent to torpor
  after the combat, a new combat carrying it (111.20); its "three rounds of
  combat with no cards played" counted in a row from the next round, any
  card resetting: confirmed by the owner (111.21). Ahriman's Demesne
  [OBT]'s burn instead of torpor (111.25). Amaranth never by an ally, one
  playing cards as a vampire included (RTR 19970630, LSJ 20080717); its
  diablerie resolves inside the combat, and its window (combat cards:
  Slake the Thirst [san]) and blood hunt with the combat suspended, the
  combat then ending as its victim left it, Marie-Pierre's join after;
  Liquefy [VIC]'s strike alike (113.10, 107.30); its blood hunt's burn
  is in combat (Hector Trelane's 4 pool, LSJ 20091210), and Hector
  diablerized by it pays the diablerist's controller (113.10). A vampire
  Liquefy [VIC]'s strike diablerizes is being burned: no Amaranth nor
  Decapitate [POT] by it; the diablerie lands with the round's damage, its
  user sent to torpor beside it; that victim is not going to torpor, so no
  Amaranth nor Decapitate by the user against it (113.155).
- O Encourado: 1 aggravated each combat round (112.22).
- Chaundice both uses on one strike, never aggravated; Draeven Softfoot on any
  Kiasyd, in his own combat too; Penitent Resilience: Flash Grenade no effect on
  the vampire, its opposing bearer stunned (owner); Hexe [STR] unpreventable;
  Blood Tempering's +1 to each prevention, a Kevlar Vest's allowance asked
  (113.12, 113.82, 113.120, 113.96, 113.60).
- Armor of Vitality [FOR] burns the striking melee weapon, Bundi's too (116.7);
  Bundi prevents 1 of each melee weapon strike (116.21); Mictlantecuhtli immune
  to weapon damage, a card's added damage too (116.117).
- Ex Nihilo: immune to non-aggravated damage, aggravated treated as normal too,
  and inflicting none in combat (121.40); Chill of Oblivion's aggravated as
  normal to the end of its combat (121.22); Edged Illusion's damage all at once,
  a Dual Form pair down together (121.35).
- Apparition's allowance fresh each round, two copies adding (121.5); Forearm
  Block's shield set as chosen covers a first-strike hand strike card, at any
  range (121.50); Eyes of Blades [aus][cel]'s prevention only on retainers'
  damage (121.41). Strike at the True Flesh's damage prevented only by equipment
  and a strike's own prevention, never by an earlier allowance such as
  Apparition (owner) (121.150).
- Nightstick's guard: set as its strike is chosen (covers a first strike),
  aggravated damage too, spent only by a hand or melee weapon strike, the
  surplus lost (121.106); Nephren-Ka's once each combat, never aggravated
  (121.103).
- Divine Image's prevention fresh in each combat of the action, any damage
  (121.30).
- Dmitri Borodin prevents all of one opposing strike's damage, once each combat,
  only with strike damage pending (121.31).
- Lizette prevents 1 damage once over the combat (121.86).
- Round 31's cards: Ablative Skin prevents with its counters, never a
  Fortitude-proof strike (122.3); Resilience [FOR] never prevents aggravated
  damage, even treated as normal (122.160); Konrad Fleischer treats 1
  aggravated as normal in his prevention step, once each round, and outside
  his combat once per damaging effect, his player asked (owner) (122.96).
- Round 32's cards: Armor of Terra treats aggravated damage as normal in
  combat and out, a bearer layer (122.96) (124.16); Armor of Caine's Fury's
  allowance each round of the combat, strike damage only, the aggravated
  first, copies adding (124.15); Burning Touch [tha] bars Fortitude prevention
  cards, abilities and allowances that round (124.37); Death of the Drum: only
  cards requiring Fortitude or Visceratika prevent, their allowances included
  (124.59, 124.266); Prevention allowances by the granting card's Discipline:
  an allowance carries its granting card's Discipline: Death of the Drum
  admits a Fortitude or Visceratika card's, a Fortitude-proof strike bars a
  Fortitude card's (122.3 extended) (124.266); Heaven's Gate [nec] prevents a
  damage to an ally, from outside the combat, damage pending only (124.107);
  Infection [for] prevents every opposing strike's damage this round; [thn]
  saves a ghoul from outside the combat, as Bliss (124.115); Poker burns when
  [for] cards prevented every point of its strike, the allocation step's share
  counted (124.171); Aiyana prevents all of a werewolf's strikes on her that
  round, offered only with strike damage pending, once each round, a
  werewolf's other damage (Riposte's after combat, unpreventable) beyond it
  (124.4, 125.245); Ganhuru prevents 1 non-aggravated damage once each
  combat, never aggravated treated as normal (124.92).
- Round 33's cards: Fire Dance: 1 aggravated as normal once each combat, in
  combat only, unlike Konrad (122.96) (125.80, 125.81); Ignore the Searing
  Flames [ser] after the strike resolves, its points aggravated for
  prevention; [DAI] immune to aggravated damage in combat, as-normal too
  (125.102, 125.103); Concordance's effects stay after the vampire stops being
  infernal (125.53); Dead Hand [NEC] Fortitude-proof, a lent [for] card too
  (125.60); Heart of Darkness takes aggravated as normal, [SER] two copies
  preventing twice (125.96); Leathery Hide prevents only non-aggravated strike
  damage (125.120); Skin of the Adder prevents any damage each round, a
  strike's or not (125.195); 'once each combat' abilities work in combat only
  (Merrill Molitor, LSJ 19981105), Konrad's 'once each round' outside too
  (122.96) (125.138).
- Round 34's cards: Abyssal Hunter's damage an ally's, Carolina Vález immune to
  it out of combat too (ANK 20210228); his burn on any ranged aggravated damage
  inflicted, prevented, at close range, Smite's and Dragon's Breath Rounds'
  included (126.20); Personal Scourge bars Fortitude prevention cards and
  equipment prevention abilities for the round, an ally's weapons untouched, a
  Zip Gun's own damage still landing (126.143); Resplendent Protector prevents
  1 of its employer's damage each combat (126.158); Jalan-Aajav as Konrad
  Fleischer (122.96), outside combat once per damaging effect, in combat all
  aggravated damage that round for 1 blood (LSJ 20110102) (126.97).
- Round 35's cards: Masquer immune: non-aggravated damage not inflicted (LSJ
  20010627) (127.147); Blood Sweat and Exuding Blood unpreventable at long
  range, dodgeable (127.54); Elemental Stoicism never prevents aggravated
  damage, even treated as normal (127.80); Far Fatuus [CHI]'s prevention
  stands though dodged, covering the round's additional strikes (127.87); King
  of the Mountain [FOR] reflects each hand strike's damage, prevented or
  immune (116.44) (127.135); Ublo-Satha prevents 1 damage once over the combat
  (127.222); Aabbt Kindred prevents 1 damage once each combat (127.26).
- Round 36's cards: Death Pact and Adaptability [pro] treat an aggravated point
  as normal without changing its type (RTR 20111202) (128.106, 128.4); Bloodform
  [VIC]'s immunity to non-aggravated damage (128.7).

### 12.9 Additional strikes

- Played only after the first strike exchange of the round, both combatants
  still ready — never before strikes nor before the first pair resolves
  (47.2, overriding 4.4; rulebook "Additional Strikes": "announced and
  performed only after the first pair of strikes is completed"); one at a
  time: a combatant with an additional strike still to make gains no other
  until that pair resolves; after each additional pair, a new chance; the
  opponent may still answer in the same window, the acting minion first
  (48.2). The general rule for every card and effect granting additional
  strikes (47.2), Chun Hei's ability likewise.
- The limit: one limited additional strike source per combatant a round.
  AK-47's additional strike comes once the gun's strike resolved, dodged or
  not (not if a "strike: combat ends" resolved first), and is the bearer's
  one limited additional strike that round (none if Blur already used; Blur
  not playable after); in that pair, a gun strike or no strike (10.2). Chun
  Hei's "does not count against the limit": a limited additional strike
  card still fits that round (14.2). Lightning Reflexes [CEL] with X = 0:
  playable; no additional strike, no limited slot consumed (29.8).
- Mandatory additional strikes: Renegade Garou's each round, right after
  the first pair, taking the round's limited slot (63.8, PIB 20121028);
  Octopod's strikes each round after the normal pair (mandatory, limited)
  (68.4).
- Maria Quitéria's and Torque's limited additional strike each combat; Meia
  Lua's two basic strikes and superior dodge with a hand strike (112.20,
  112.50).
- Fractura's X mandatory limited hand strikes each round; Tinglestripe one
  strike a round, either; Decompose bars additional strikes (113.90, 113.150,
  113.78).
- Target Head bars additional strikes and presses that round; Sympathetic Agony
  [superior] bars additional-strike cards (121.159, 121.155).
- Kpist m/45's additional strike is AK-47's: limited, with the Kpist only,
  granted after its strike, dodged or not (121.83).
- Kiradin's additional strike once each round, limited (121.82).
- Round 31's cards: Acrobatics [CEL] dodges, its limited additional strike
  barred by Blight (122.4); Black Spiral Buddy's mandatory additional strike,
  once each combat, after round one's pair (122.17); Lernean buys a limited
  additional strike each round (122.106); Sword of Judgment's additional strike,
  its clan's holder only (122.189).
- Round 32's cards: Devil-Channel: Back's hand-only limited additional strike,
  its canceled play leaving the limit unused (124.61); Rigor Mortis bars the
  opposing additional-strike cards this round, Groundfighting not canceling it
  (124.193); Jack Dawson's limited extra strike is with a weapon he used
  this round and still bears, or none (124.121): struck with, or any other
  use (Bundi's prevention); a vampire that cannot use equipment or weapons
  cannot use Bundi's prevention either (owner) (124.122).
- Round 33's cards: Lorrie Dunsirn's mandatory additional strike (125.125);
  Valerius Maior's limited additional strike after a Blood Sorcery strike,
  dodged too (125.232).
- Round 35's cards: Melisande's additional strike in each combat's first round
  (127.152); Imposing Phantasm [CHI]'s limited additional strike (127.117).

### 12.10 Dodge

- A dodge is a strike card (42.2); with no opposing strike it is a legal no-op
  (4.3). A dodge opposing a first strike resolves at once (58.2). A dodge stops
  a strike's burn, steal or put-on riders on the dodger and its possessions,
  never on a retainer (corrected 2026-11-20, Batch 126: the rulebook's "Dodge";
  113.86, 126.12) (21.1, 22.3, 26.6, 44.9, 70.11, 71.23); Righteous Blade's
  press is kept if the strike is dodged (10.4). Advanced rules §4.6.
- Fata Amria and Shadow Feint [CEL][OBF] undodgeable: the dodge played, no
  effect (121.45, 121.140); Amria [CHI] and The Jones [ser] dodge with a press
  only to end, this round (121.4, 121.76); Flesh Bond (121.49).
- Marcia Felicia Licinia's dodge for 1 blood once over the combat (121.93);
  Pentweret's strike dodged like any (121.114).
- Round 31's cards: Bonecraft goes on its opponent unless dodged, prevented
  included (122.23).
- Round 32's cards: Dust to Dust [THN]'s maneuver commits the dodge, the press
  this round (124.69, 78.23).
- Round 33's cards: Warning Sirens' dodge mode (125.239); Alexis Sorokin's
  dodge once each combat (125.21); Backflip dodges at long range, any
  combatant, an ally too (125.31); Crusher's dodge as Marie Faucigny's
  (125.58); Elihu's melee weapon strikes cannot be dodged, a melee weapon's
  ranged strike and Bundi's hand strike included (LSJ 20091006) (125.74).
- A dodge protects the dodging minion and their possessions, retainers excepted
  (rulebook "Dodge": "Retainers are not protected, however."; TOM 960403;
  owner, 113.86): a strike burning or damaging a retainer lands on it through a
  dodge, an equipment still protected; a strike voided on the dodger (Eyes of
  Blades) spares both: Mask Empathy [pre], Morlock (113.29), Donnybrook [obf]'s
  retainer half (44.9), Hálito Negro (112.46); 122.214's "possessions" are
  retainers excepted (126.12, 126.120).
- Round 34's cards: Creep Show gains on the opposing minion's resolved dodge (a
  dodging strike too) or its combat-ending strike, once each turn (126.57);
  Mask Empathy [pre]'s retainer burns through a dodge (126.120).
- Round 35's cards: Melek's dodge once each combat (127.151); Dagon's Call
  dodged does nothing in the press step (127.69); Veil of Silence [QUI] bars
  the acting minion's dodge in round 1 (127.227).
- Round 36's cards: a dodge does not stop a combat-ends strike but stops its
  after-combat gift to the dodger (Mercy for the Weak, as Unholy Penance)
  (128.17); Fleshcraft goes on the opponent if prevented, not if dodged
  (128.14).

### 12.11 Presses

- Adrino Manauara's mandatory press: at the press step his controller must
  use it to continue before passing, unless a press to continue already
  stands, in which case it waits for a later round (14.1).
- Righteous Blade's press: had once the strike is chosen — kept if the
  strike is dodged or does not resolve; once per combat per Blade (10.4).
- Press riders on strike cards are played at strike declaration (2.5).
- Trap and Conquer the Beast: put in play (on no minion) by the combatant's
  Methuselah; any card played in that combat by anyone resets the counters,
  a canceled one included; each burns a counter as each press step opens,
  both combatants ready — Trap's press to continue is no combatant's and
  applies first, a second Trap's adds nothing (its counter still burns);
  Conquer's is its vampire's for that round (mandatory at [ani], optional
  at [ANI]), and its vampire cannot use equipment for the whole combat;
  burned as the combat ends (59.17).
- Drawing Out the Beast [ANI]'s damage lands as the press step begins,
  before any press (70.16). Mob Connections: one press to continue (33.6).
- "Cannot press this round" (Target Vitals) only when damage lands (55.1).
- Once-each-combat presses: Abaddon, Saku (14.2), Jacob Fermor (64.1),
  Nephandus (62.24), Ruins of Ceoris (62.27).
- The Black Beast's press only at the press step to continue, not while one
  stands; Lead Fist's likewise; Azrael cannot press to end (113.51, 113.83,
  113.7).
- Haymaker's press to the minion inflicting more damage, not dodged, prevented,
  immune or not (owner) (116.44, 116.138); Don Caravelli's press in the press
  step (116.105); Read Intentions [aus] only while a press to continue stands
  (116.72).
- Bloodlust's optional press each combat of a chosen minion while in play, two
  copies two presses (121.14).
- Sympathetic Agony bars the press from the moment damage lands on its vampire
  (121.155).
- Round 31's cards: Dissolution [PRO]'s optional press is this round's only
  (122.52); Konrad Fleischer's optional press each combat (122.95); Nimble Feet
  presses either way; [CEL] a limited additional strike (122.133).
- Round 32's cards: Circle presses either way, its maneuver only if another
  round follows (124.43); Collapse the Arches: the block's combat only
  (122.74), a dodge played to no effect (124.48); Blight [NEC]'s bar on
  presses to continue is its additional-strike ban, no frenzy effect:
  Tranquility Shield does not lift it (124.34); Vampiric Speed [CEL]'s press
  this round only (124.244); Ananasi Vampirephile burns a life for a press,
  setting the next round's range as she uses it, an earlier setter first
  (124.8); Matata's one optional press each combat, Rocia's (124.143);
  Sayshila bars her opponent's presses to continue, a provided press (Frenzy)
  still counting (124.198).
- Round 33's cards: Backflip's press this round only (125.31); Gleam of Red
  Eyes [pro] a press (125.89); Vanish from the Mind's Eye [obf] presses only
  to end combat (125.235); Lazarus merged: the [MERGED] press in the press
  step only, to continue (125.119); Terry's press for Marty Lechtansi
  (125.132); Lorrie Dunsirn's mandatory press (125.125).
- Round 34's cards: Masque of Judas [AUS][OBF]'s random discards not replaced
  until the combat ends; its press this round (126.121); Kazimir Savostin's
  press only in the combat his block began (126.101).
- Round 35's cards: Mark of Damnation: its bearer's opponents' optional press
  once each combat (LSJ 19981113, 121.14) (127.145); Qetu presses only to end
  combat, once a combat (127.172); Pugfar's press to a Tremere antitribu, the
  press step only, as often as paid (127.168); Wolf Valentine's press to
  continue against a Tremere, once each combat (127.232); Save Face's younger
  and same clan read against its player's vampire, one per combat by anyone
  (127.185).

### 12.12 End of round, end of combat, after combat

- The end-of-round window follows the press step in every round, a press
  continuing the combat or not (rulebook 2024 "End of Round"): Taste of
  Vitae after a round a press continued (61.1). It opens after a combat
  ended early too (19.5).
- Hell-for-Leather [obt] ("only usable if this Anarch is ready and the
  opposing minion is not"): in the end-of-round window, the round's damage
  applied — the only point a combat leaves the opposing minion not ready
  (sent to torpor or burned) with combat cards still playable; once per
  combat, per Anarch (44.1, 75.3).
- Against an opposing minion the round burned: a card put on it (Disarm,
  Pulled Fangs) is not offered, no target left (75.1); one reading what the
  round did and targeting elsewhere is (Taste of Vitae, LSJ 20031201-2;
  Street Cred, 75.2), and so is Hell-for-Leather [obt] (44.1).
- Orgy of Blood: X is the ally card's printed pool or blood cost; "each
  vampire you control" in torpor too, up to capacity; played in the
  end-of-round window of the round the ally burned (70.15).
- Of the end-of-round cards after a "combat ends" strike (RTR 20001020),
  Taste of Vitae is offered (for nothing), Disarm never is (it needs damage
  inflicted that round) (63.4).
- Psyche! [CEL]: in the end-of-round window as the combat would end, both
  combatants ready, no combat queued (RTR 20020501) — no "would end"
  replacement after it (Telepathic Tracking, Hunting the Quarry: ANK
  20191219), the end-of-round cards still open before or after it (LSJ
  20021113). The queued combat begins as this one ends, the same two
  minions, still in the action (LSJ 20021213), ending as this one would
  have; this combat's after-combat effects are lost (a continuation as if
  unblocked, Torrent's included; damage or a card after combat), unlocks
  aside, applied as their strikes resolved (LSJ 19980109); cards held "until
  after combat" are replaced before it (LSJ 20001122); no block began it, so
  no block rider nor "when blocking" equipment carries over (Spirit's
  Touch, Sniper Rifle: LSJ 20010813, LSJ 20010814); a hand size the first
  combat lowered is drawn up between them and discarded down again (Raptor,
  LSJ 20030530) (65.1).
- Queued combats: Hedonism [for]/[pre]: a combat is queued (Sabbat V5 rules,
  "Queue a combat") — it starts after resolving the action, still as part
  of its resolution: the action blocked, after the block's combat; the
  action successful, after its effects; only one can be queued; lost if the
  action ends first (LSJ 20090826) or if either vampire is not ready then
  (53.3); the block's combat loses its after-combat effects to it, as to
  Psyche!'s (53.3); a fizzled action still has it, a failed one loses it
  (56.1). The Status Perfectus's second combat begins as the first ends,
  the acting minion first, then back to the after-resolution window (71.7).
  The VEKN thread "Queued combats" (82396, ANK 2025-06-13 to 2025-11-03): an
  action cannot continue while a combat is pending; it continues as if unblocked
  (Form of Mist) only in the final combat; cards "usable after block resolution"
  wait until every chained combat is over, and with no block are not playable;
  the slave rule may be used after Hedonism queues a combat.
- As the combat ends: Morbidity's blood goes back as the combat ends (after
  every round, a press included), then the card burns; the card takes as
  much of the opposing vampire's blood as it has, up to 2 (55.2). FBI's
  damage (40.9). Lam Into's replacement (57.4). Inner Essence's discount
  (68.12) ends; Trap and Conquer the Beast (59.17) burn. Hunting the Beast [AUS]'s Salubri
  is chosen at the end of the combat; "the opposing vampire is not ready" =
  in torpor or burned (31.3).
- "If the opposing vampire is not ready at the end of combat": Pillars
  Fall's "you can put this card on this acting vampire" whenever the acting
  vampire has none, the card entering play from the action (54.3); Ian
  Carfax's unlock only while he is locked, after a combat he was in whose
  opposing minion is not ready (70.22); Abuse of Power's "if only one
  combatant is ready, the controller of the opposing minion burns 1 pool" —
  the opponent of the ready one (54.7). Matasuntha's pool: optional, for her
  controller as the opposing minion leaves the ready region by any route
  (59.6).
- The Path of Lilith: offered as the torpor lands — the opposing vampire
  sent to torpor in combat (not burned), the vampire opposing it
  non-Camarilla and the card's controller's, the card unlocked; its
  controller's unlock phase: each Methuselah controlling a vampire with a
  torture counter (ready or in torpor), its controller included, burns 1
  pool; every torture counter goes once no Path of Lilith is in play (64.7).
- Ossian's life: the blood the opposing vampire used that round to heal
  damage or to prevent destruction (his card's words), at the end of the
  round, after the presses, the round ended early too
  (RTR 20030519), over his starting life (ANK 20171109) (64.6). Predator's
  Transformation [ABO] at the end of the round in which this vampire's
  combat burned a minion of its controller's prey (64.8).
- Anathema: "reduced to 0 in combat" read as each combat step settles: any
  loss to 0 in it (damage, a cost paid in blood); a vampire back above 0 by
  then is not burned; the pool to the Methuselah controlling the opposing
  minion then (70.7).
- After combat: the after-combat window opens once after the last combat of
  the action (2.1); Form of Mist's continuation inside it (4.1).
- Pocket Out of Time: [obt]'s blood is no cost (ANK 20210226); [TEM] after
  each combat of the action, the one just ended included, 1 blood for a new
  combat with the opposing minion, not with a combat queued (RTR 20020501)
  nor either minion not ready (ANK 20220429) (78.40).
- Righteous Aura: in the end-of-round window (Hell-for-Leather's, 44.1);
  burned before its vampire leaves the ready region (ANK 20180511-1,
  untested) (80.20). Fast Reaction: after the combat between the acting
  minion and the player's blocker; a new combat, the acting minion no strike
  in its first round (nor a strike's maneuver, LSJ 20001126); not with a
  combat queued (RTR 20020501); the block combat's continuation lost, as
  Psyche!'s (65.1) (80.36); not after the combat a Fast Reaction queued
  (the owner) (80.37).
- Chave de Braço [POT] on the opponent as the round ends (Disarm's comparison);
  Sydnelson ends any round's combat of two other Methuselahs' vampires before
  range (112.38, 112.26).
- Blissful Agony [VAL]: a new combat with a minion chosen with the strike, the
  striker itself too (owner), lost if the combat continues (113.57). After
  combat: Cedric's unlock, Darkness Within's return (with a new combat asked),
  Loving Agony, Morphean Blow, not if dodged or continued (113.11, 113.76,
  113.77, 113.107, 113.113).
- Undying Tenacity defers a strike's torpor to the combat's end (116.86); Minor
  Boon asked as the combat ends (116.58).
- Baal's Bloody Talons burns its weapon as the round ends, a dodged strike or a
  round ended early too, not a weapon out of play (121.8); Revelation of Wrath
  after the presses, one each round per minion (121.132); Unholy Penance after
  combat ends at any range, lost if dodged or the combat continues (121.167);
  Cobra Fangs' struck ally burned as the action ends (121.24).
- Round 31's cards: Cardinal Sin: Insubordination torpors an untitled Sabbat
  opponent after combat (122.27), of any combat of the action (owner)
  (122.28); Meld with the Land's unlock outlives the combat; a dodge spares it
  (122.124).
- Round 32's cards: Riposte's after-combat damage at close range unless
  dodged, lost if combat continues, Target Vitals and Dam the Heart's River
  adding to it (as Catatonic Fear's and Loving Agony's), its vampire's damage
  (124.195); Vitae Block holds as much opposing blood as it has, up to 2/3, on
  the card until its player's unlock phase, back to the vampire (torpid too),
  gone to the bank, excess drained (124.245); Siren's Lure fails the attempt
  and fights after the action resolution, by card text: the block's
  after-combat effects and a continuation first (124.209).
- Round 33's cards: Follow the Alpha takes over an ending combat, the old
  combat's after-combat effects lost, never with a combat queued (125.82);
  Legacy of Power's torpor lost to a new combat (125.121); Mariel's
  after-combat damage to each combatant and retainer, lost to a continued or
  queued combat (125.131).
- Round 34's cards: Akram's combat after his own, as any combat of his would
  end, queued as Psyche!'s (corrected 2026-11-20, Batch 127: 127.124), the
  first's continuation lost (126.21); Sociopath feeds its vampire as its
  opponent leaves the ready region, once each player's turn (126.174).
- A minion opposing another in combat burned, not sent to torpor, whoever
  burned it, triggers card and printed riders alike (Amam, Aziz, Unre),
  nothing if the rider's bearer burns in the same event (LSJ 20080701;
  advanced rules §6.4.4) (127.2). Akram and Jalal Sayad work as Psyche!:
  offered as any combat of theirs would end, an action's or not, both ready,
  no combat queued, once in each Methuselah's turn (ANK 20170905) (127.23).
- Round 35's cards: Amam may gain a life as an opposing minion burns in
  combat, whoever burned it, nothing if he burns with it (127.32); Smoke
  Grenade burns unless the combat ended before strike resolution (127.196);
  Bond with the Mountain [vis] unlocks before combat ends, a dodging opponent
  not (122.214), the unlocks kept into a continued combat (127.55); Illusions
  of the Kindred's vampire not ready as its combat ends: no Psyche! for it
  (LSJ 20031008) (127.116); Imposing Phantasm's gain counted from the play,
  lost to a new combat (65.1) (127.117); Tortured Confession's torpor lands,
  the combat ending, a queued combat still possible (127.218); Jalal Sayad
  another combat as any combat of his would end, as Psyche! (ANK 20170905)
  (127.124).
- Round 36's cards: "at the end of combat" applies at its printed time, before a
  combat Psyche! queues, for every card: Violet Tremain's -1 capacity as the
  combat ends, once a combat, never below 1 (LSJ 20020915; the 2022 list, ANK
  20220529, narrowed by ANK 20220601, open for the Rules Director) (128.1,
  128.152); Mummify's torpor and card and Mercy for the Weak's blood come after
  combat, lost if it continues, the unlock kept (128.18, 128.17); The Crimson
  Sentinel's soul counter at the round's end (128.36); Masochism [FOR]'s after
  the presses (128.110).

### 12.13 Weapons and equipment in combat

- Guns and their maneuver: 10.1, 64.10, 71.5. Weapons in play: Weighted
  Walking Stick counts as weapon equipment while in play (Blood Rage, Soul
  Burn nullify it; Form of the Bat bars it; Voracious Vermin burns it); in
  hand or ash heap it is just a combat card (22.4); Zip Gun in play is
  weapon equipment and a gun, a target for "equipment" effects (64.10).
- Form of the Bat's "cannot use equipment during the resulting combat":
  all equipment use (18.3).
- Enhanced Coagulant: close range (21.1); a strike nullified for weapons
  (Blood Rage) still puts the card on the vampire; once there it is
  controlled by the controller of the vampire it is on; its burn follows
  any successful hunt of the vampire (38.4).
- Anachronism: on any Methuselah's vampire of capacity 7 or more; "ranged
  weapons" are weapons with a ranged strike (LSJ 20060825), Zip Gun
  included, the Ivory Bow excepted; those on it burn as it enters; it cannot
  equip one (from hand, by an action or another card), move one to it, nor
  use one, nor play Zip Gun (64.2).
- Retainers in combat: strike damage to them (29.2); Stanislava's (49.3).
- Advanced rules §4.10 (using a weapon without striking, weapons leaving).
- Ammo cards: after strikes are declared (RTR 19990105), on the user's own
  gun, one a gun each combat; Magazine's stored ammo used as if from hand,
  staying on it (111.17). Count Germaine bars the weapons' strikes, maneuvers
  and passive effects, their riders not, as Howler (corrected 2026-11-20,
  Batch 127: 127.17) (111.44); Sword of Nuln, Sword of Troile, Meat Hook's
  destroy strike the opponent's only (111.37, 111.41).
- Dagger's ranged strike out of play until the action ends, its second copy
  fetched; Jar of Skin Eaters gated by a blood; Clockwerx moves a circle-mate's
  equipment, another Methuselah's asked (113.75, 113.101, 113.67, 113.68).
- Ghoul Retainer's weapon use: the whole strike text, the employer the bearer,
  with its own 1 strength for "strength+N" (owner) (116.40, 116.41, 116.42);
  Rowan Ring and Wooden Stake, the Stake's tally its damage not dodged,
  prevented or immune to it counting (owner) (116.74); Blade of Enoch
  (116.13); the plain weapons (116.10).
- Garrote's "this strike" the weapon whose strike resolved, dodged or not;
  "remains ready" not going down in that resolution; a Ghoul Retainer's use
  burns no one (121.55). Talith burns only the opposing minion's own weapon,
  with first strike before it strikes (121.157); Meat Hook [POT]'s tear has
  first strike (121.96).
- Durga Syn steals any equipment, named with the strike, not offered with none
  to steal, never a unique copy her player controls (Fast Hands, Spider too),
  one she cannot hold staying; no lock blocking an ally or a small vampire, read
  as the block succeeds (121.33).
- Round 31's cards: Black Gloves hurt their bearer once each combat, dodged too
  (122.16); Brass Knuckles: once each combat per copy (122.24); Mighty Grapple
  [POT]: the weapon's strike at +1 of its kind (122.126); White Phosphorus
  Grenade burns its bearer at close range, dodged or not (122.209).
- Round 32's cards: Darkling Trickery: that weapon's later strikes (question
  11) (124.56); Fractured Armament burns an opposing equipment, [POT] with 1
  damage dodged or prevented with the strike (124.86); Manstopper Rounds: +1
  on each strike of the user's own gun this combat, at either range, of the
  strike's kind (124.137); Projectile strikes with a ranged weapon only, a
  maneuver-committed gun's too, through a dodge, its riders and ammo applying
  (124.180); Duma Rafiki burns a weapon on the opposing minion (its strike
  still resolving) or bites for 1, its controller choosing before the close
  round's strikes resolve; a face-down weapon is none to burn (124.67);
  Kerrie: a face-down weapon, out of play, is held by no one (124.128).
- Round 33's cards: Powder of Rigidity bars [pro]/[vic] plays, joining
  Pseudo-Blindness's bar (125.166); Spiritual Protector bars the block's
  opponent's equipment (125.200); Submachine Gun's gun maneuver not used while
  its strike is barred (125.201); Elihu's melee weapon strikes (125.74);
  Janni's weapon strikes read the strike's source (125.111); Lucian steals
  equipment he may hold (125.128).
- Stolen equipment is unusable by its new bearer until the next round, none of
  its abilities (LSJ 19980206; Spider, Durga Syn, Fast Hands, Lucian); a
  minion that cannot have equipment is offered no strike stealing it (125.14,
  125.128).
- Round 34's cards: Illegal Search and Seizure reads a weapon's regular strike
  against a generic opponent and its cost as modified in play (RTR 19980623,
  ANK 20181215) (126.93); Glaser Rounds from the gun's second use, a maneuver
  or a committed strike a use (124.122), the striker's own gun, one ammo a gun
  (126.80); Grenade burns and hurts its bearer dodged too, kept if the combat
  ends first (126.82); Meat Cleaver strength+1, a melee weapon (126.127);
  Shattering Blow's named equipment, dodged like any strike, [POT] burning a
  gun before it fires (126.172).
- "Cannot use (melee) weapons" bars the weapon's every effect, its strikes,
  maneuvers and passive effects (a stat, a press, a hunt bar, a Discipline),
  its riders not: Howler, Count Germaine, Erosion (LSJ 20040608, PIB 20110928,
  124.252) (127.17).
- Round 35's cards: Blessing of Durga Syn steals any equipment, not offered
  with none (127.50); Horrid Reality's weapon contests nothing, burned if its
  requirements fail, its fate at combat's end wherever it is (127.112);
  Howler's weapons' strikes, abilities and passive layers barred, their riders
  not; a Ghoul Retainer on her uses them (127.113); Erosion bars a melee
  weapon's strike (127.83).
- Round 36's cards: Bastard Sword a melee weapon, Chainsaw none, RPG Launcher no
  gun (127.236) (128.35, 128.81); Gargoyle Slave holds a ranged weapon, uses
  none (128.40).

### 12.14 Frenzy cards

- 28.11 (§3.19). Tranquility Shield vs Terror Frenzy (played on the
  opposing minion): the shielded vampire's opponent cannot play either
  version; a shield played after cancels both versions' effects on the
  shielded vampire (it may maneuver to close, press to continue, use
  equipment; its combat cards cost no more) (29.5); Drawing Out the Beast's
  strength is a frenzy effect it cancels (70.16). Meditative Grove cancels
  by the same reading (28.11).
- Predator's Transformation: the reflex by the vampire the frenzy card is
  played on, locked or not, its cost still paid (ANK 20260216); [abo] +1
  stealth as the action is announced, even if not needed; [ABO] once per
  action (64.8; owner 2026-10-14 confirmed the locked reflex); [ABO] after
  a directed action card burning the prey's minion as it resolves (Smash
  and Grab), the Trophies alike (94.5).
- Drawing Out the Beast against an armed anarch restricts its strikes
  (Groundfighting, 71.6); not played against an ally (70.16).
- Bliss cancels a frenzy card from out of the combat, in torpor too; Scourge of
  Alecto is a frenzy card (113.55, 113.134).
- Round 31's cards: Lord Aaron's frenzy-card toll paid in blood or pool
  (122.111); Sire's Index Finger, Blade of Enoch: no frenzy shield under an
  equipment bar (122.178).
- Round 32's cards: Armor of Caine's Fury: its frenzy bar lasts the combat,
  Tranquility Shield's (29.5) (124.15); Invoking the Beast's reflex cancels a
  frenzy card on its vampire, cost paid; only one each combat binds the
  strength modes only (124.119); Whistling Up the Beast: no close maneuver, no
  press to continue, lifted by Tranquility Shield; not against an ally (70.16)
  (124.250); Battle Frenzy, out of turn, gives an Osebo a mandatory extra
  strike each round and burns 1 blood each press step, none if the combat ends
  first (124.29); Predator's Communion, Predator's Mastery and Unseen
  Hibernation carry Predator's Transformation's [abo] reflex (124.177);
  Predator's Communion, Predator's Mastery and Unseen Hibernation: their [abo]
  reflex is Predator's Transformation's, one shared definition, canceling a
  frenzy card played on their vampire (124.176).
- Round 33's cards: Tranquility cancels a frenzy card from outside the combat;
  [DOM] presses for its target (125.211).

### 12.15 Combat-wide effects and hand size

- Hand size in combat: Rage of Apedemak's +1 lasts the combat, the cards
  then over discarded at once (54.8); a combat-lowered hand size between
  two combats (65.1).
- Infernal Pursuit [CEL]: from its own replacement on, each replacement in
  the combat draws one extra card per copy played, then the hand is
  discarded down; none past the library (LSJ 20060620) or once the combat
  is over; several cards replaced at once (Blood Weakens' held
  replacements; the two cards discarded to cancel Target Vitals) are
  replaced one at a time, each followed by its extra cards and as many
  discarded (ANK 20180925-1: "discarding each time X cards" — even below
  hand size) (63.11).
- Focus the Blood: the card itself goes on the vampire with 1 blood from the
  bank; one play each combat per vampire, copies from earlier combats
  stacking; each copy, burned as its host pays a card played as a combat
  card, takes 1 blood off it, in any later combat too, announced with the
  card (63.7).
- A card granting several strikes (Blur) bars further additional strike
  cards until all of them are made (48.2).
- Uriel's open hand in combat (113.41).
- Relentless Pursuit's hand size, the excess discarded as the combat ends
  (116.72).
- Round 32's cards: The Death of My Conscience burns X hand cards for X
  strength this combat, chosen as played, replaced after combat (124.58).
- Round 33's cards: Fear of the Void Below [DAI]'s random discards each round
  (125.78).
- Round 34's cards: Fists of Death's strength for the combat, copies stacking
  (126.77).

### Open or contested

- Advanced rules §4.3.5 reads a limited additional strike card as playable
  "before or after" the strike it adds to, against 47.2 (§23).
- 29.8 (X = 0 consumes no limited slot) has no ruling; LSJ 20030224 (a
  canceled limited effect does not use the limit) supports it by analogy.
- Round 35's cards: Disease's copies stack, floored at 0 (127.73).

## 13. Referendums and votes

Advanced rules §3.7.5 (referendum procedure), §3.7.6 (votes and ballots).
Vocabulary: rules-qa calls a Methuselah's own votes (the Edge, a burned
political card, a card granting the Methuselah votes) "ballots" (1.1, 41.3,
42.4, 49.2, 51.1); in the rulebook and the advanced rules, ballots are the
prisci's alone (52.9, 70.6) — read "a Methuselah's ballots" in rules-qa as
"a Methuselah's own votes" (§23).

### 13.1 Calling a referendum; terms

- A political action is an action (§8); the referendum is held after it
  succeeds (blocks declined, the would-be-successful window passed: 54.1).
  Numeric and other terms are chosen and announced as the referendum's
  terms after the action succeeds, before votes (3.5: Kine Resources
  Contested's allocation); choosing in terms is never targeting (38.6, D6).
- Terms with no legal choice when chosen: the action fizzles (43.1); the
  play is masked when the terms cannot be met (43.1, LSJ 20100129).
- Per-card terms:
  - Parity Shift shortfall: when the chosen Methuselah has less than 3 pool,
    the caller re-allocates what there is, each recipient capped at its term
    amount (5.6, LSJ 20010606).
  - Revolutionary Council: X may be 0; the acting baron may be chosen if
    unlocked (via CrimethInc.) (39.1); its points go to Methuselahs (caller
    included) and to any location or equipment in play, any Methuselah's; a
    card may take more than 1 point, the extra wasted (39.2).
  - Archon's "choose a Camarilla vampire": any Methuselah's, in torpor
    included (39.3).
  - Disputed Territory: the location may be any Methuselah's, the chosen
    Methuselah may be the caller; a unique location with another copy in play is
    contested (out of play) and cannot be chosen (39.4).
  - Dmitra Ilyanova: the allocation of the 4 blood is the terms of the
    referendum she calls — fixed when the terms are set (picks of ready
    vampires, any Methuselah's, the same one again as often as wished);
    blood over capacity lost to the bank (58.16).
  - My Kin Against the World: X announced with the card; the terms choose
    exactly X younger vampires of the acting vampire's clan (any
    Methuselah's, in torpor too), fewer if fewer qualify; "only one … each
    turn" counts it played (60.16).
  - Free States Rant: X read as the terms are chosen; "ready vampires"
    anyone's, the caller's included; the blood burned in torpor too as it
    passes (71.15). Cold War's title read as the terms are set (52.5).
  - Rumors of Gehenna's chosen Methuselahs (the caller may choose
    themselves) (70.1).
- Reins of Power, Ancient Influence: the Methuselahs choose their ready
  vampire in turn, clockwise from the acting Methuselah, in the open; the
  choice is optional — with none, Ancient Influence gains 0 (the 5 pool still
  burned); for Reins of Power, a predator choosing none makes their prey burn
  0 (49.1); ready, locked or not; the chosen capacity read as the effect
  applies (50.5). Political Stranglehold counts every vampire of capacity ≥
  8 its Methuselah controls, in torpor too (50.5).
- A granted referendum (Anarch Revolt): 6.2 (§8.6); a passed "burn this
  card" referendum burns the copy whose action was taken (to its owner's ash
  heap); if that copy already left play, nothing (6.3).
- Benjamin Rose's referendum is not conditioned on his title; each passed
  one adds 1 hand size, kept after he leaves play (58.15). Juliet Parr: the
  referendum of her own political action (not a blood hunt); each passed
  adds 2 hand size, until her controller's next unlock phase begins (60.2).
- Cryptic Rider: "only usable on a successful referendum" — after the
  resolution of a political action whose referendum passed (Voter
  Captivation's timing), not after a blood hunt; "the next referendum a
  vampire you control calls this turn" — the next political action of any
  of the player's vampires (69.11). Día de los Muertos: "the first referendum
  a Sabbat vampire you control calls on this turn" is the first called after
  it is played this turn; it passes with no polling step, by a margin of 0
  (LSJ 19980107); "only one … in a game" counts every Methuselah's (52.3).
- Public Vilification: the chosen vampire another Methuselah's, younger than
  the acting vampire, ready; the 3 blood allocated among other vampires (the
  acting one included) as the terms; short of blood as it passes, the caller
  picks which receive (LSJ 20010606) (77.15).
- Terms chosen after the action succeeds, untargeted: Fanfare for Elysium's
  older vampires, Lily Prelude's points; Command Performance's burn referendum
  undirected (113.88, 113.104, 113.70).
- Charming Lobby names a hand political action card (or one a card in play
  allows) as it is played, played at success; the next referendum a vampire
  calls passes, never a blood hunt (116.24, 116.25); Montecalme's location in
  the terms (116.119).
- Round 31's cards: Auto-da-fé's terms: any vampire of capacity below 8,
  re-checked (122.8).
- Round 32's cards: Dirty Contract's Samedi chosen in its terms, the player's
  own plays-as Samedi by control; its rush requires a Samedi, read live, at
  another Methuselah's minion (124.65); The Eldest Command Undeath's vampire a
  term, re-checked as it passes, not called with no vampire of the prey
  (124.73); The Secret Must Be Kept's allies and retainers chosen in the
  terms, a card gone by the pass burning nothing (124.199).
- Round 33's cards: Bujo: another heap's political card, not played, not
  offered with no legal terms; Delaying Tactics returns nothing (125.43);
  Gillian Krader calls no referendum, as Bela (76.25) (125.86).
- Round 36's cards: a `ChooseMinions` term after another counts its own picks
  only (Blood Siege's prince) (128.89); a political card's mode layers
  (`BarSectVotesInReferendum`, `GrantForReferendum`,
  `NoActionModifiersRestOfAction`) are read as the referendum opens
  (Investiture, Blood Siege) (128.94, 128.89); Mark of the Damned's X counted as
  it passes (128.96).

### 13.2 Vote sources

- A source is a vampire or a Methuselah. A vampire source is atomic: all its
  votes cast at once, in one commitment, all the same way; then spent for
  that referendum. Sources are independent commitments: a Methuselah may
  cast one source on one rotation and hold others for later rotations.
  Methuselah-sourced votes (the Edge, each discarded or burned card, each
  card granting Methuselah votes) are each independent and may go either
  way. Effects modifying a vampire's votes fold into its source (1.1).
- Votes gained after casting (Bewitching Oration) join the vampire's cast on
  the same side, no new commitment; before casting they fold into the source
  (5.1). Vote grants from cards in play are read live (19.3: Elysium: The
  Palace of Versailles, Power Structure, Toreador Justicar's "+1 vote in
  this referendum" for every ready Toreador, an Anarch's included).
- The calling political action card gives the acting Methuselah 1 vote,
  either way, as an independent ballot, consuming their one
  political-action-card vote (5.4); so they cannot burn another political
  action card for a vote (46.2). The burn ("burn a political action card for
  1 vote", one per Methuselah per referendum) is the other Methuselahs', and
  anyone's in a referendum with no calling card (a blood hunt, 5.2; a
  referendum a card in play grants, 6.2) (46.2).
- Location votes: "you can lock this card" on a location is its controller's
  to use, in any referendum (Power Structure, Elysium, Ventrue
  Headquarters) (46.3); Ventrue Headquarters' "lock … to get +3 votes" are
  the Methuselah's own votes, all on one side as the card locks, like the
  Edge (19.4). Powerbase: Madrid locked in a polling step gives its votes to
  any titled Sabbat vampire, any Methuselah's — that vampire's controller
  casts them (52.7).
- Oxford University, England: X from 1 up to the player's pool, named as it
  locks; paying the last pool ousts them and they cast nothing (33.2, as
  Ferraille, LSJ 20081105). Business Pressure: a round in impulse order
  from its player, each Methuselah in turn burning one pool for its votes
  on a side, burned at once (the last pool ousting), or passing; give and
  take until all pass in a row (RTR 19960530); [PRE]'s +3 votes a pool are
  its player's only (51.5).
- Propaganda of the Deed: the +2 votes are its controller's own, cast for or
  against, in any political action's polling step (71.4). Alamut, Dead
  Pool: a vampire abstaining can still burn counters for votes it cannot
  cast, a legal no-op (73.4).
- The prisci block: each ready priscus casts one ballot, even with no vote
  of its own; the side with more ballots gets the block's 3 votes, a tie
  gives none (52.9); a reduction of titles' or vampires' votes leaves the
  block's 3 (ANK 20180307-1), Free States Rant's "1 less ballot" lessening
  the ballots that decide it (90.8). Eat the Rich: "each priscus gets -1
  ballot" — its ballots in all lessened by 1 (Gratiano, a priscus with "+1
  ballot", keeps one); "each non-priscus titled vampire gets -1 vote" — off
  its total votes in this referendum, never below 0; the Edge cast is worth 2
  votes; "a ready titled vampire" read as it passes (70.6). KRCG: vote
  reductions do not touch the block's 3 votes (ANK 20180307-1).
- Title votes: by title, read live; contested, yielded or off-sect titles
  give none (§18.4). Fee Stake: "non-Anarch titles are worth -1 vote" =
  every title but baron, netted like any reduction: a priscus's title,
  worth no votes, takes one gained later (90.3); its +1 vote to its Anarch
  only when it calls the referendum (32.9).
- Vote penalties reaching votes already cast: Camarilla Conclave's -1 vote
  to each non-Camarilla vampire, a vampire's total stopping at 0 (51.2, ANK
  20251125); Absolute Tyranny [POT][PRE]'s -1 vote to each vampire not
  following the Path of Power and the Inner Voice, likewise; played by the
  acting vampire as an action modifier, by another as a reaction (52.2).
  Netted: a vampire's votes may go net negative, kept against votes it
  gains later, and only the total, tallied, stops at 0 (ANK 20251125, LSJ
  20050221-2): -1, then Awe's +1, is 0 (90.3).
- Tyler McGill: the +1 vote counts once a Methuselah burned the Edge for a
  vote in that referendum, joining a cast he already made (5.1);
  "Nosferatu" is the clan only (74.8).
- Bruce de Guy's bar, used as he announces a political action, keeps
  Camarilla vampires from casting votes and ballots in its referendum, not
  their Methuselahs' votes; Maldavis gives +1 vote to any Methuselah's
  primogen in a referendum he calls (a granted political action too), read
  live; Tabriz Assembly's burn referendum is any vampire's, undirected even
  by another's, its +1 vote its controller's (77.26, 116.35).
- Fiorenza Savona: +1 on her controller's Edge and on each political card
  burned for a vote, in torpor too (80.10). Karsh (ADV): +3 votes in blood
  hunt referendums, untitled (80.5). Fee Stake: Perth: Baron of Perth, no
  clan's calling vote; any vampire calls its burn referendum, non-Anarch
  titles -1 in it (32.9), the Priscus sub-referendum untouched (80.15).
- Carter Vanderweyden's per other primogen in his own referendums; Tubarão's
  crypt reveal for an older vampire's vote (112.8, 112.28).
- Xeper's vote per ready unique infernal vampire, himself included (113.42).
- Agate Talisman in any referendum, before any vote (116.3); Gustav's lock, John
  Dee's discard, once a referendum (116.107, 116.105); National Guard Support's
  counter votes the card's own (116.62).
- Hierophant's +1 vote is the vampire's, not a title (121.67); Urban Jungle's 2
  votes are no Methuselah's, as National Guard Support's (121.168).
- Luna Giovanni: political action cards removed from any ash heap one at a time,
  X her own votes; locked or torpid, once per referendum, never on an automatic
  pass, not offered with none in any heap (121.90).
- Round 31's cards: Bela Kardoza burns X blood for X votes, once a referendum
  (122.15); Fabrizia Contreraz votes only while her prey has a ready Camarilla
  vampire (122.64); Laszlo Mirac silences a younger vampire in his referendum
  (122.99); Political Struggle gives its vampire's votes as it burns or goes to
  torpor (122.143); Vox Senis gives every Methuselah a vote, or three out of
  turn (122.206).
- Round 32's cards: Bastille Opera House: the Methuselah's own votes, one
  side, a political action's polling only, a vote per ready Daughter counted
  at the lock and again to the tally (corrected 2026-11-19, Batch 125: 125.1),
  or +1 burned with none (124.27); Conductor gives every unlocked or acting
  Daughter +1 vote while its host is unlocked or acting and still a Daughter,
  read live (124.51); Overseer gives each Guruhi a vote and ignores a magaji's
  votes in favor, a card's vote the Methuselah's (124.159); Echo of Harmonies
  [mel] by the acting Methuselah's other vampires (124.72); Those Who Endure
  Judge gives +2 votes in any referendum during the action, blood hunts
  included (124.231); Ayo Igoli +1 vote per ready titled vampire his
  controller controls, read live, a bonus vote, no title (124.22); Nkule bars
  every Lasombra's votes and ballots in his referendums, his controller's own
  included, and makes his controller's Edge worth 3 votes in any referendum
  while he is ready (124.151); Sayshila locks to give another titled vampire
  two votes, once a referendum (124.198).
- Round 33's cards: City Gangrel Connections gives its controller a vote in a
  political action's referendum, its blood hunt too, never a diablerie's
  (125.52); Trumped-Up Charges gives the chosen minion's controller 2 votes
  per Red List minion, counted to the tally (125.222, 125.224); Amaravati's
  grant per ready Banu Haqim read live, never in a blood hunt (19.3) (125.23);
  Rastacourere's title worth 1 vote less (125.175).
- Per-count votes (Aisha az-Zahra, Powerbase: Madrid, Bastille Opera House,
  Trumped-Up Charges, Ayo Igoli, Gerald Windham, Carter Vanderweyden, Xeper)
  are counted again until the tally, the count at the tally deciding, floored
  at 0; plain votes, title votes and fixed bonuses stay fixed at the cast
  (owner, 2026-11-19) (125.1; overturns 124.27's count and Aisha's, read as
  they resolve).
- Round 34's cards: Animal Magnetism in any referendum's polling, none in a
  blood hunt (124.261); Surprise Influence in a political action's polling only
  (126.25, 126.181); Ventrue Directorate Assembly's votes in a political
  action's referendum only, none in a blood hunt (advanced rules §3.7.8.2)
  (126.193); Watchtower: Greatest Fall +2 votes per ready Seraph, burned as
  another watchtower enters (126.201).
- Round 35's cards: The Mausoleum, Venice: two votes in political actions
  only, never a blood hunt, unless Ventrue Headquarters, a contested one not
  in play (127.150); Powerbase: Rome's X counters for +X votes (127.166);
  Lithrac's +2 votes in a blood hunt on him, either side (127.139); Stefano
  Giovanni's vote once a referendum, political only, locked too (127.199);
  Aziz's +1 vote per status counter (127.43).
- Round 36's cards: votes by effective title for one referendum
  (`Voters::Title`: Investiture's cardinals) and by clan (Istanbul, Venice)
  (128.94, 128.98); a set vote that copies do not add (Legacy of Pander) beside
  a per-title delta netted with the vampire's votes, in political actions only
  (Beyond Reproach) (128.95, 128.88); no votes in a referendum to call a blood
  hunt on the bearer (The Hunt Club) (128.56); Lyndhurst Estate: X blood for X
  votes once a political action, never a blood hunt (128.79); Vincent Day's Edge
  worth 2 votes (128.151); Conflict of Interests' abstention (128.28).
- Round 37's cards: Imperator's +3 votes in any blood hunt referendum and its
  Blood Hunt from hand or ash heap as a prince are Karsh's advanced text,
  borne (`Modifier::BearerPrints`), beside the 3-vote title (129.8).

### 13.3 Polling

- A card played during polling is a commitment of the rotation: it reopens a
  response opportunity for every other Methuselah before the tally (5.3).
- Before votes: as a political referendum's polling step opens, the other
  Methuselahs get a chance to play the cards usable "before any votes and
  ballots are cast" before the caller casts — Confusion of the Eye [OBF],
  Fakir al Sidi, Closed Session — a pre-vote stage, those cards (and
  abilities) alone, no vote, in normal sequencing: the acting Methuselah
  first, then the prey, the predator and the rest clockwise, a play giving
  the impulse back to the acting Methuselah, no vote cast until all have
  passed (owner 2026-11-11); once it closes, the polling proper rotates
  from the caller, polled still after a fail in it (116.34); not for a blood
  hunt, nor a referendum passing automatically (64.12).
  Confusion of the Eye [OBF]: in a political action's polling step only,
  before any vote; the acting vampire casts nothing; "if the referendum
  requires a titled vampire" reads any title requirement on the calling card
  or granted action (63.3). Fakir al Sidi: before any vote, locked or in
  torpor too, once per referendum; the referendum fails (not canceled)
  (59.18). [obf] Confusion of the Eye against the bleed of an ally or a
  vampire younger than the reacting one (63.3).
- Referendum abilities (Aisha az-Zahra, Alexa Draper, Yewon Ong, Queen Anne):
  once per referendum, usable while locked (advanced rules §1.2.1, ANK
  20220705); those with no condition also in torpor, though a torpid vampire
  casts no votes; "any referendum" includes blood hunts; Aisha counts every
  ready Anarch her controller controls (herself, locked ones) as it resolves
  and again to the tally (corrected 2026-11-19, Batch 125: 125.1); "a card
  requiring Dominate" = any library card whose disciplines include it (15.2).
  Queen Anne: "a referendum called by Anne" = her political action's
  referendum, not a blood hunt; target any younger Camarilla vampire of any
  Methuselah, torpor included, not one already abstaining (15.2). Danielle
  Diron's vote ability is offered in torpor too (58.8).
- Arishat: "a vampire" any vampire, any Methuselah's, herself included, one
  yet to vote as well (it then casts none) (58.8). "Cancel the votes and
  ballots of a vampire" (Demonstration) is that vampire made to abstain, as
  Quentin's text says it: its votes cast and to come, not its Methuselah's
  (77.14). T.J.: during the polling
  step of a referendum called by a vampire whose title, read then, is a
  Camarilla one (contested or off-sect excluded; a blood hunt is called by
  none); lock and 2 blood are the cost (unlocked, 2 blood, in torpor too);
  the political action card is not returned (59.7). Gerald Windham: the
  ready titled vampires of other Methuselahs, contested or off-sect titles
  excluded, "n votes (titled)" included; read when votes are counted;
  nothing while Gerald has a title (59.19).
- Reactions in polling: Diana Iadanza cancels any reaction card played
  during the referendum of a political action she performs (51.8); Perfect
  Clarity in the polling step (71.25); the same reaction once per action,
  the referendum included (46.1).
- Yoruba Shrine fails the referendum at once (35.4). Delaying Tactics:
  5.5, 6.2, 51.6.
- Mustafa: an older Toreador of another Methuselah, in torpor too (D25),
  once each polling step (D7), moves 1 blood to him and chooses the side as
  it uses the ability; a cast of his already made is cast again on that side
  (its side's printed votes and toll; unpayable, it stands), the votes
  gained since kept; the last use decides (LSJ 20090304-2); an uncast
  Mustafa is compelled to cast (owner) (76.5, 122.131).
- Kateline Nadasdy: "non-acting" is not the political action's acting
  vampire; an abstention after the vampire cast cancels its votes and a
  priscus's ballots (LSJ 20100311, LSJ 19971001); usable locked or in
  torpor, once each referendum (76.6).
- Wrong and Crosswise [DEM]: +4 against, the vote forced against, not by a
  vampire voting in favour (LSJ 20031115, LSJ 20031119); [dem] a bleed at
  the reactor -2 (80.22). Malkavian Rider Clause: the next referendum its
  player's vampire calls passes with no polling step, whenever it comes (LSJ
  19980107); nothing if this one fails (80.34).
- A card's grant for the referendum (Rant!, Emissary, Tegyrius (advanced)):
  in play for the referendum, used once a referendum by each minion it
  reaches, any Methuselah's; Emissary's cancel any time in the polling step,
  after the votes are cast too (111.14). Mob Rule's blood decided as it
  resolves, one at a time around the table until all pass, ready vampires
  locked or not (111.15).
- Samira: no votes against an effective prince's referendum, read as she votes
  (112.25).
- Covincraft's and Knotted Cord's polling step, none in a referendum passing
  automatically; Slag sees the replacements drawn during a referendum; Warding
  the Beast [VAL]'s blood hunt open in favor to Baali and Tremere only (113.73,
  113.35, 113.154).
- Round 31's cards: Gravitnir forces a political action's acting vampire to
  abstain (122.70); Kindred Manipulation restricts or turns a younger vampire's
  votes (122.94).
- Round 32's cards: Vox Domini fails a political action's referendum, out of
  turn, once a game a Methuselah (124.246); Akunanse Kholo, Guruhi Kholo,
  Ishtarri Kholo: the Kholos' requirement any referendum (124.5); Bribes, Osebo
  Kholo, Poison Pill: 'Only usable during a referendum' read as any referendum,
  corrected (124.35); Igoli's Loyalty auctions its Methuselahs' votes from the
  prey, clockwise (124.113); Quicksilver Contemplation makes a younger vampire
  abstain in a political action's polling step only (124.183); Wanderer's
  Counsel in any referendum's polling step, by a locked Akunanse too (124.249);
  "during a referendum" reads any referendum (advanced rules §3.7.8.2): the
  Kholos, King's Favor, Igoli's Loyalty, Wanderer's Counsel, Osebo Kholo,
  Bribes, Poison Pill and the other minion cards so printed, yet none is played
  in a blood hunt, whose polling takes no minion card (63.3): no change of play;
  "the polling step of a political action" keeps the political requirement
  (124.261).
- Round 33's cards: Distant Friend changes its vampire's cast in polling
  (125.67); Neferu, as Kindred Manipulation, restricts an uncast vampire,
  never compels it (122.94) (125.147).
- Round 34's cards: Disarming Presence locks each vampire as it first casts, a
  ballot-only priscus too (LSJ 20050607) (126.63); Kindred Coercion [DOM]
  treats each pick its own way, chosen as it applies, mixed allowed (PIB
  20131014); Helena picks freely; a turned cast pays no De Sade toll (77.25)
  (126.9, 126.103); Loyalist's and Wrong and Crosswise's against-only votes
  drop while the cast is turned in favor (LSJ 20031115) (126.115); Pulling
  Strings cancels a cast, keeps an uncast vampire abstaining (126.152); Under
  the Skin's pick younger than the actor, locked at the end on a pass
  (126.190).
- Round 35's cards: Distant Friend's burns offered for nothing once its
  vampire is gone (125.67 corrected) (127.75).
- Round 36's cards: Blood Siege bars action modifiers from its referendum to the
  action's end, never a reaction or a non-modifier (LSJ 20001109); its votes are
  bought once per vampire per referendum, X chosen (D7; owner, 2026-11-28)
  (128.89).

### 13.4 Tally and costs of voting

- Alexander Silverson: each vampire casting votes against a referendum his
  political action called burns 1 blood (himself included; one with no
  blood cannot vote against); a Methuselah's own votes (the Edge, a
  political action card's vote) cost nothing; a blood hunt called on him is
  not called by him (41.3). Mithras: the same for younger vampires (lower
  capacity, read live — never an ally, never Mithras himself) (42.4).
  Hartmut Stover's burn ("once results are tallied") is not a cost to cast:
  a vampire with no blood may vote against his referendum and burns
  nothing; Hartmut burns if he votes against his own referendum (49.2).
  Marcos Belegrad: each Methuselah casting votes against his referendum
  burns 1 pool once, however many sources, all at once at the tally, before
  the referendum's effects (51.1).
- Jason "Son" Newberry: +2 only on votes against a blood hunt; with no title
  votes he still casts 2 against one. Styles Margs: +2 in favor stand as the
  blood hunt is called on him, a vote no one casts (16.5).
- Orlando Oriundus: while he is ready, the votes his controller's vampires
  cast count double at the tally; the Methuselah's own votes (the Edge, a
  card's vote) do not; "other multipliers may not be played on your
  vampires" binds Hall of Hades' Court [TEM] while he is ready (77.5,
  corrected 2026-11-18, Batch 124: inert before round 32, 124.157).
- De Sade: Alexander Silverson's toll (41.3), on a vampire's first cast
  against only (ANK 20221019); a cast turned by another's effect (Mustafa)
  pays no toll — Silverson's and Mithras's tolls read the same (77.25).
- Elder Kindred Network: 1 plus each vote difference against, 1 for a referendum
  forced to fail with more votes for (owner) (116.33, 116.34); Carlak and
  Johannes Castelein (116.103, 116.111).
- Round 31's cards: Cheval de Bataille burns a blood from each vampire voting
  against (122.30); Terrifisto wounds a vampire that voted against his
  referendum (122.194).
- Round 32's cards: Hall of Hades' Court [TEM] doubles the acting vampire's
  votes, not its Methuselah's ballots, one multiplier an action, barred by
  Orlando (124.104); Igoli's Loyalty: its 2 blood at the tally an effect
  (49.2) (124.113); King's Favor enters play on a pass by its Guruhi's votes
  or fewer (124.130); Madrigal [MEL]'s blood by final dispositions, ballots
  moving none (124.136); Aren burns a blood from each vampire voting against
  his referendum at the tally, as Hartmut Stover (49.2) (124.14).
- Round 33's cards: Astrid Thomas moves every casting Tremere to her side at
  the tally, the last change in either order, Protected District's against
  votes silenced (125.7, 125.28, 125.29); Melissa Barton gains blood whenever
  the Edge is burned for a vote (125.136).
- A tally-time side change (Astrid Thomas) is the last change: written into
  the referendum's records, an earlier set or turned side (Kindred
  Manipulation, Distant Friend) giving way in either order, a 'cannot' keeping
  its side, votes gained only against silenced when the record moves in favor
  (LSJ 20090304-2, LSJ 20031115; 122.94) (125.7).
- Round 34's cards: Treachery [PRE] burns every Methuselah in favor but the
  caller's controller, its own player too, at the tally (owner, 2026-11-20)
  (126.188, 126.189).
- A cast whose vampire a corruption counter gained after casting bars from
  votes leaves the tally: the whole cast under Velvet Tongue [SER] (106.16),
  the cast against under Khay'tall (PIB 20141026-2) (127.16).
- Round 35's cards: Khay'tall's corrupted voters' casts against leave the
  tally, a counter gained after casting included (127.134).

### 13.5 After the referendum

- The after-resolution window opens after the referendum (5.8). "Whenever a
  referendum succeeds" (SchreckNET) is any referendum passing in an action,
  a blood hunt included, any Methuselah's; the hand is open to its user
  until that action ends (58.14). Condemnation: Mute: [chi] locks any younger
  vampire, any Methuselah's; [dai] goes on any ready vampire; [DAI]'s blood
  burns after any referendum passes, a blood hunt included (60.14).
- Lutz von Hohenzollern: any Methuselah's political action whose referendum
  passes, after all its effects; nothing if his controller was ousted (or
  pending an oust) by them; "your prey" read then; his own pool burn ousts
  through the normal oust (62.6).
- Justicar Retribution: "all vampires" are every vampire in play, any
  Methuselah's, the caller's included, those in torpor too; the current
  bleed is the base, with printed text, cards borne and layers, against its
  controller's prey, no action modifier; read as the referendum passes;
  burned (59.9, owner correcting "ready vampires").
- Poison Pill: the pool its player lost to the referendum's effect (a gain
  offsetting none, ANK 20180813) is lost by the acting Methuselah in the
  same batch, ousting at once (69.10).
- Kindred Segregation: each Methuselah in turn, clockwise from the caller,
  keeps allies one at a time until they pass; a keep may cost a last pool
  (it ousts); the kept allies' costs are paid, then every other ally burns;
  an ally with no card (a token) costs 0 (71.2).
- Antonio Delgado: "he can unlock during the discard phase" — that turn's
  discard phase, after his referendum passed (69.9).
- Cedrick Calhoun (16.5) and a fizzled political action (43.1): §10.
- Donald Cargill: 1 blood after any referendum his controller's predator
  called passes, after all its effects, still if it ousted that predator
  (LSJ 20090115-2: the acting seat's place kept once ousted mid-action); in
  torpor too (D25) (78.12).
- Hellene Panhard stunned after her referendum is held and fails (owner);
  Information Exchange's chosen one given points, each burning their own
  (112.14, 112.48).
- Benefit Performance feeds the vampires in favor at the tally (113.50).
- Veles' Hunt failed or canceled bars every copy for the game, not when canceled
  as played or fizzled (116.87); a title card's chosen vampire re-checked as it
  passes (116.19); Praxis Seizures (116.70).
- Jericho Founding as Kindred Segregation and Peace Treaty: callable with
  nothing to burn, the pool cost repaid, a location with none kept or burned at
  its player's choice (RTR 20010711) (121.73).
- Round 33's cards: The Final Nights burns a blood from every vampire in play,
  torpor too; failed (not canceled), the actor's (125.79); Sabbat Threat's
  counters (125.184); Sacrifice reads the actor's actual clan (125.186).
- Round 34's cards: Guru's blood after the passed referendum's effects (LSJ
  20090115-2) (126.84); Political Backlash on a political referendum held and
  failed, never a blood hunt or a canceled one, copies adding (126.145).

### Open or contested

- Vote floors: rules-qa's "stop at 0" (51.2, 52.2, 70.6) and ANK 20251125's
  net negative votes (§23).
- Round 31's cards: Armin Brenner gains a pool after all his referendum's
  effects (122.6); Perpetual Care counts every torpid vampire as it passes
  (122.141); Rabble Razing bleeds every small vampire in play (122.148);
  Tithings taxes each Methuselah without an elder vampire (122.195).
- Round 35's cards: "if a referendum fails": any referendum held and failed, a
  forced fail too, never a canceled one: merged Enzo Giovanni (127.6, 127.81).

## 14. Minions and their states

Advanced rules §5 (capacity and merging, locking, torpor, burning, allies,
retainers, traits, titles, trait changes).

### 14.1 Lock, unlock, stun, wakes

- Locking the locked and unlocking the unlocked are legal no-ops (advanced
  rules §5.2.4; 25.5, 57.10, 62.17): Revelation of the Serpent's unlock needs
  no locked vampire; only "lock to" / "unlock to" costs cannot be paid that
  way; under The Sleeping Mind [DOM] it is usable with no effect (25.5).
  Anja Giovanni may unlock an acting Hecata already unlocked (41.12).
  Nightmares upon Nightmares reaches every minion the Methuselah controls,
  torpid or locked included (a locked one may be "locked", ANK 20210322-2);
  the discard is per minion, one card each (40.3).
- Stun (V5 Sabbat terms, 2025-06-12): lock the minion and put a stun counter
  on it; a minion with stun counters does not unlock as normal at the start
  of its controller's unlock phase, and during that phase burns all stun
  counters it had at the start of the turn (several stuns = one skipped
  unlock); Mind Numb stuns (31.1).
- Infernal: does not unlock as normal; its controller may burn 1 pool to
  unlock it, offered in its controller's unlock phase whenever it is locked
  there (again if something locks it again that phase), ordered among that
  phase's effects; paying the last pool ousts (58.4: Arishat; 62.33: Herald
  of Topheth, an infernal ally).
- Cards entering play locked: Rutor's Hand enters play locked and unlocks in
  its controller's unlock phase (26.5).
- Self-unlocks limit themselves: Sybren van Oosten's and Queen Anne's
  unlocks need the vampire locked (16.1). An ability whose only effect
  unlocks its own unlocked minion is not offered (48.7, an engine choice,
  §22).
- Vampiric Disease: every genuine unlock of a locked vampire burns (the
  unlock phase and any card or effect unlocking it) (59.4).
- Wakes: 2.4 (§5.2). A wake lets a locked minion block and react for the
  action (rulebook "Wake").
- Lord Tremere: once in his minion phase — the lock of an unlocked vampire
  or the unlock of a locked one, in torpor too; any Methuselah's ready
  Tremere or Tremere antitribu (60.5, 60.6). Alexandra: any Methuselah's
  other ready Toreador, locked if unlocked, unlocked if locked; once in each
  of her controller's turns, at any impulse but an as-played window, from
  torpor too (62.3). Victoria Ash: any Methuselah's younger ready vampire, a
  locked one a no-op lock (62.17). Scout Youngwood's lock targets a ready
  ally or younger vampire of her prey's (not in torpor), once each unlock
  phase, usable from torpor (58.9). Mylan Horseed's unlock can target an
  unlocked vampire (57.10). Zizi "can lock to unlock another Blood Brother
  of the same circle": no printed timing — any impulse, Viri ready (68.16).
- Abdelsobek: any vampire his controller controls (or mummy: an ally whose
  type line says so, Saatet-ta, 115.1), himself and one in torpor included
  (D28); an unlocked one offered, a legal no-op (17.4); once a turn,
  whatever the target, the same printed action (1.4) (78.2).
- Shalmath: unlocks once in each Methuselah's turn (ANK 20180719-4), in
  torpor too (D25); only a card's Celerity mode is barred to him (LSJ
  20050322-2), equipment and abilities not (78.9).
- Tattoo Signal: requires a Seraph; put on the acting Seraph, one a minion;
  locked by its ready Seraph to unlock another Black Hand vampire of any
  Methuselah (D11); its burn option open while its controller has no ready
  Seraph (LSJ 20091203, LSJ 20070410, 33.8) (78.30).
- Baron Dieudonne's and Joseph DiGiaccomo's unlocks (116.99, 116.112).
- Fantasy World: no normal unlock, its burn for 1 blood or 1 life in its
  controller's unlock phase after the normal unlock (next phase's unlock), an
  infernal's pool unlock kept (121.44); Chill of Oblivion [NEC] unlocks the
  actor as the discard phase begins (121.22).
- Nightmare Curse: two copies each need their own pool unlock, an [AUS][CHI]
  copy holds the minion, an infernal keeps its paid unlock (advanced rules
  §1.15; LSJ 20050114) (121.105); Sheepdog's skipped unlock phase (121.142).
- Fata Amria burns instead of unlocking, two copies one each unlock phase
  (121.45); Eyes of Blades replaced before unlocking (121.41); Cobra Fangs
  [SER]'s torpor and Scorpion's Touch [QUI]'s blood are unlock dues (121.24,
  121.136).
- Burden the Mind: every effect unlocking or waking its minion, or letting it
  block as if unlocked, out of its controller's turn costs its user 1 pool more
  per copy, a group unlock and a printed self-unlock included; never offered
  unpayable, an ability's toll paying the last pool ousting (121.15, 121.16).
- Round 31's cards: Luke Fellows unlocks after a successful bleed (122.113);
  Melinda Galbraith (advanced) locks a small Sabbat vampire each unlock phase
  (122.125); Patronage unlocks a younger Toreador antitribu and its actor, once
  a turn (122.138); Restructure holds an ally locked until its controller pays a
  pool (122.161).
- Round 32's cards: Panacea [OBE] unlocks its ally in this turn's discard
  phase, as Feral Hound (124.161); Internal Recursion: [TEM] skips the actor's
  next unlock (124.118).
- Round 34's cards: Kindred Society Games paid in its controller's unlock
  phase, an unlocked host too (owner, question 10), else moved to a younger
  locked vampire; two copies 2 blood, one paid and one moved unlocking (owner,
  question 8) (126.104, 126.105, 126.106); Precognizant Mobility [AUS] may
  unlock the actor itself (121.10) (126.150); Yitzak's lock on a torpid or
  locked younger vampire still skips its unlock (LSJ 20040321) (126.207).
- Round 35's cards: Gabrin's lock action reaches a younger vampire in torpor
  (112.27; 58.9 an unlock-phase ability) (127.95); Mummy's Tongue stuns any
  vampire, locked or torpid too, a vampire bearer only (LSJ 19990824)
  (127.154).
- Round 37's cards: House of Sorrow unlocks a locked non-ally card its
  controller controls, never itself (48.7), both skipping that controller's
  next normal unlock (129.7); Path of the Void's "must [discard a master card
  or lock]" at its bearer's controller's unlock phase (129.12).

### 14.2 Torpor

- A torpid vampire is controlled, not ready (§3.10): its printed bonuses
  and abilities without "if ready" work (D25, 13.2); it casts no votes
  (15.2); it is a source for "burns 1 blood from a vampire they control"
  (Smiling Jack: never an empty one, LSJ 19971212; one vampire may pay
  several counters, 7.6). Torpid vampires count for "you control" and for
  Recalled to the Founder's 3, and may be the one burned (40.8).
- A contested vampire in torpor stays in torpor through the contest (face
  down, out of play: no rescue or diablerie target); if it wins it returns to
  torpor (3.1).
- Fame ("after this vampire goes to torpor, burn 3 pool") resolves at once
  inside whatever sent the vampire to torpor (6.4).
- Damage on a vampire in torpor: he is wounded (rulebook "Wounded"), so he
  mends normal damage with blood, unmended points doing nothing more, and
  each aggravated point burns 1 blood or him (Daring the Dawn after the
  combat that sent him there). Pulled Fangs' damage lands on a vampire its
  round sent to torpor (74.13).
- Renewed Vigor: [obe] at any Methuselah's torpid vampire, [OBE] at any
  other vampire, torpid included; a target already at full life or capacity
  stays a legal no-op; [for]'s unlock-phase burn only for a bearer in torpor
  (63.15).
- Torpor actions: §11.6, §11.7.
- Decapitate [POT]: before the torpor lands, after the preventions
  (`Window::CombatGoingToTorpor`); not by a vampire itself going down; an
  effect stopping the torpor played first bars it (RTR 20010711) (owner);
  [pot]'s +2 takes the base damage's properties (80.43).
- Minor Boon holds a torpor while other Methuselahs are asked, saved before any
  torpor rider; the torpors declined land together (116.58); Blood of Sandman
  burns as its vampire goes to torpor (116.15).
- Round 31's cards: Jaggedy Andy discards two at random going to torpor
  (122.90).
- Round 32's cards: Ashes to Ashes [thn]'s torpor through the damage step,
  Amaranth and Decapitate first, Undying Tenacity deferring it; [for] by a
  vampire being burned (going down: damage, Decapitate, Amaranth, Liquefy
  [VIC], a cap), never against a blood hunt; the going-to-torpor step opens
  for a side's own going-down vampire (124.19); Basilisk's Touch's torpor
  opens it as a damage torpor does (owner) (124.26);
  Brother's Blood heals 1 normal point or pays a wounded combatant's
  destruction blood for 1 aggravated point, with the donor's blood; never
  torpor-proofing, not damage prevention (Death of the Drum does not bar it)
  (124.36).
- Round 33's cards: Sylvester Simms going to torpor: every Methuselah burns 1
  pool, together (118.2) (125.202); Hasina Kesi's controller burns a pool at
  each torpor entry, mandatory (125.95).
- Round 35's cards: Tortured Confession not by a vampire going to torpor
  (127.218).

### 14.3 Burning minions

- A burned vampire goes to its owner's ash heap, under someone else's
  control too (31.6); its cards: §16.4, §17.1. Advanced rules §5.4 (who
  burned it, triggers, the "would be burned" window).
- Removed from the game is not burned: Permanent Vacation's ally removed
  from the game leaves its card out of the game (not in the ash heap); the
  cards on it are burned, and nothing keyed to a burn fires (50.6). Golconda:
  Inner Peace: capacity read at resolution (Discipline master cards
  included); the vampire is removed from the game, every card on it burned
  (rulebook "Burn"; 33.5).
- "Burns n blood or is burned" (Hermana Hambrienta's 2 blood, Robert Carter's
  employer's 1): the controller's choice, as Society of Leopold's wording; the
  Hermanas as they reach the ready region in their controller's influence
  phase, any way there, never by Undue Influence, after the excess drained
  (LSJ 20051126; RTR 20080809) (68.3, corrected 2026-11-19, Batch 125:
  125.101). Society of Leopold: put on any Methuselah's vampire, in torpor
  too; the choice free while the vampire has the blood, forced (burned)
  without it; its host's controller's unlock phase (59.3). Fear of Mekhet: the
  5 blood all or nothing — a vampire with fewer than 5 is burned without
  paying any; a vampire in torpor still pays; moving the card does not lock
  its new holder, which may be another justicar or Inner Circle member of the
  same Methuselah (torpid included, ANK 20210109) (49.4).
- Burn triggers: Dead Pool (34.4); Cursed Abattoir's "after a zombie you
  control is burned, you can add 1 counter" whenever one of its controller's
  zombie allies or retainers burns (in or out of combat, from damage or a
  card), optional, a zombie retainer counted since round 35 (corrected
  2026-11-20, Batch 127: Zombie, 127.3) (55.6); The Black Throne is offered as
  the contracted minion is about to leave the ready region — including by its
  controller's oust — after the contract's own "burn this card to gain 3 pool"
  (33.7).
- The Capuchin: burned by any means, he goes to his owner's uncontrolled
  region as a new card with no counter (60.8).
- Antediluvian Awakening: the vampire burned may be in torpor; burning it
  burns the card; chosen as the unlock rider resolves; the card gone by
  then, nothing is due (70.9).
- An ally at 0 life is always burned (73.5, 71.10).
- Taking the Skin: Minion: the reflex cancels a frenzy card played on the
  vampire (still played, its cost paid: ANK 20190104, ANK 20260216); the
  skin when the vampire burns a minion by its action or in combat (LSJ
  20090922), not a referendum's or a side effect's burn (RTR 19960124, ANK
  20220916); one skin a minion; its extra bleed past the once-a-turn cap
  (1.4), any bleed; burned in its controller's discard phase; on a
  diablerie, before its blood hunt, not after (RTR 19991206; 78.39, 88.4).
- Removed, not burned: Byzar at his third counter, Grotesque with his location
  gone (113.9, 113.17).
- Charigger, The Axe: any minion of its controller's prey, read at the burn,
  removed before anything keyed to the burn (121.18); Nephren-Ka and Tutu
  shuffled into the library when burned, not when discarded (121.103, 121.166).
- Sundervere burns his controller's pool after any burn while in play, nothing
  while contested (121.151).
- Round 31's cards: Left for Dead saves an ally burned by combat damage
  (122.101); Young Bloods burned in combat or by an action feed that vampire
  (122.211).
- Round 32's cards: Ghost-Eater: 'burned from play' recorded per seat; a
  yield, a representation or a discard is none (Ghost-Eater) (124.94);
  Heaven's Gate saves a burning ally from outside the combat at Left for
  Dead's moment, before Charigger, and sidelines it for the turn (124.107);
  Kamiri's blocking ally that fought him burns as the action ends, if still in
  play, triggered as the combat begins and kept though he leaves play (D33,
  74.2), not Kamiri burning it (124.126); Mr. Noir pays his controller when
  burned while a combatant, whatever the cause, Hector Trelane's scope
  (124.145).
- A yielded contested vampire is no controlled vampire burned from play
  (advanced rules §1.13.3; 124.94's reading): Mina Grotius and Virolax Facility
  gain nothing from a contest yield (126.17); Path of Death and the Soul's burn
  from play of another Methuselah's minion likewise, a contest yield none
  (126.141).
- Round 34's cards: Nakova burned in combat deals 4 unpreventable at once, none
  if the burn is replaced, after the blood hunt of an in-combat diablerie
  (126.137).
- Cursed Abattoir counts a burned zombie retainer too (55.6 corrected):
  Zombie, the pool's first; Ashur-uballit's zombie bonus (125.49) (127.3). One
  record of a minion burned from play, its copy, turn and controller then; a
  vampire burned in combat or by a diablerie burned by the acting vampire, its
  capacity as it burned; a referendum's or a side effect's burn opens no such
  window (LSJ 20090922, RTR 19960124, ANK 20181022) (127.11).
- Round 35's cards: Dismemberment of Osiris no diablerie, its clan's ready
  vampires read before the burn (127.74); Jar the Soul no damage, an ally
  burned the action's burn (127.125); a burn from play recorded with its
  controller then: Augustus Giovanni reads his Methuselah's control at the
  burn, Daemonic Possession another's, Blessed Resilience any (127.42,
  127.11).
- Round 36's cards: Angela Decker's 2 pool on a burn in combat is Mr. Noir's
  reading: burned while a combatant, whatever the cause; her controller as she
  burns (128.123); Vicissitude Poisoning burns at the current combat's or
  action's end (128.76); Kherebutu shuffled into his owner's library, still
  burned (128.78).

### 14.4 Blood, capacity

- Blood above capacity drains to the bank at once: when a Discipline card
  leaves a vampire (burned, player ousted) (28.4); as Wormwood enters play
  and as its counters go down (40.7, LSJ 20100902); after any move over
  capacity (17.4, 57.7, 58.16, 62.4, 70.18). A vampire never holds more than
  its capacity in play; Seraphina's blood stops at capacity (17.1); moves
  of pool to vampires go up to capacity (Gird Minions: a vampire, then an
  amount up to its capacity, again until Pass; torpid ones too; moving the
  last pool counter ousts, 69.4).
- An uncontrolled vampire may hold any amount of blood, over capacity
  (transfers and effects: Wasserschloss Anif, Powerbase: Montreal, Family
  Gathering); the excess drains when it is influenced out (28.3).
  Wasserschloss Anif's "a Tremere you control" is not limited to ready: a
  Tremere in torpor can move its blood (28.6).
- Heidelberg Castle: each use moves from one vampire to the other (blood,
  then any of the equipment and retainers it could have), not both ways; any
  amount, the excess to the bank (57.7, ANK 20170804).
- Capacity: Discipline cards and other increases count (60.18, 33.5,
  59.15); temporary capacity lasts its effect (Coagulated Entity, 68.6);
  "cost" of a vampire is its capacity (71.9, 35.2).
- "Gains blood" (Slake the Thirst): each effect's gain is a gain; a gain
  stays answerable in the window of the first real decision after it; a
  strike's gain as the strikes end; several gains: the one answered chosen
  by its amount (LSJ 20100203); also between a diablerie and its blood hunt
  (68.2); an end-of-round gain (Taste of Vitae) at the round's end (94.2).
- Barrenness [MAL]: Orun's capacity added before the minimum of 1 (113.49);
  Blooding by the Code on a superior Valeren (113.61).
- Blood moved or stolen to a vampire that cannot gain blood (Punish) goes to the
  blood bank: Heidelberg Castle, Theft of Vitae (ANK 20221019-2) (116.135).
- Paolo Sardenzo gains blood as any wraith enters play, optional, in torpor too
  (121.111).
- Round 31's cards: Blood Feast feeds each ready Sabbat vampire of its player
  (122.19); Drain Essence steals what there is, an ally's life (122.56); Media
  Influence [PRE] feeds each unlocked vampire of its player (122.123); Rave
  moves the actor's blood and equipment, one move at a time (122.153); Sermon of
  Caine spreads one vampire's blood among its player's others (122.170).
- Round 32's cards: Regenerative Blood: its Samedi mends 2 normal damage per
  blood at every heal by blood, in and out of combat (124.187); "up to n"
  blood moves offer 0, a legal no-op (D14: Ugadja, Zayyat, The Sandstorm,
  Casino Reeds) (124.267).
- Round 33's cards: Glass Walker Pact moves blood between two vampires
  (125.88); Praxis Seizure's +1 capacity drained when lost (125.167);
  Ambrogino Giovanni's blood capped at his capacity (125.24); blood moved to a
  vampire above capacity drains, every mover (41.8) (125.185); Doyle Fincher
  feeds a vampire below its live capacity (125.69); a negative printed
  capacity (Tariq -4 while controlled, merged Valerius Maior -2), the excess
  draining at once (125.204).
- Round 35's cards: Patshiv feeds every ready unlocked Ravnos at resolution
  (49.5) (127.162); Blood Clots stops every gain, a steal's too (127.52);
  Tongue of the Serpent takes what a poorer minion has (127.216); Tariq drains
  to his controlled capacity before any merge (127.208).
- Round 36's cards: Wrath of the Inner Circle's -1 drains the excess at once
  (28.4) (128.104); Praxis Seizure's clan capacity follows the effective title
  (128.97).

### 14.5 Allies

- Life, not blood: "burn n blood or life" on a host and a vampire's "burns 1
  blood" are one effect — blood for a vampire, life for an ally; an ally at
  zero life is always burned; as an in-play ability's cost, "burn 1 blood"
  stays a blood cost an ally never pays (73.5, advanced rules §5.5.1). An
  ally pays tolls in life where the toll allows (41.4, 42.2, 60.13); Seeds of
  Terror's blood-only toll bars it (53.2).
- Playing as a vampire: D16 (73.6). The rulebook's allies box: life is
  blood, life over the printed life does not drain, aggravated damage costs
  life with no torpor, an effect sending it to torpor burns it (LSJ
  20060409): Vivienne Géroux's Daring the Dawn costs her 2 life (90.2).
  Herald of Topheth plays [dai], [pot] and [pre] cards as a capacity-5
  Independent vampire; infernal (it does not unlock as normal, 1 pool to
  unlock); its rush at another Methuselah's minion; its life back to 5 at
  most, 1 each of its controller's unlock phases (62.33).
- Life moves: Sri Sansa, one move each unlock phase, either way, with a mage
  ally (Nephandus, Veneficti); "not to exceed their starting life" caps the
  ally only — blood moved to Sri above her capacity drains off; no move to
  an ally at its starting life; an ally giving its last life burns (41.8,
  62.31). Over starting life where the card says: Nephandus's torpor burn
  +1 life (62.24), Gregory Winter's torpor burn raises his life over his
  starting life and his unlock-phase life burn can burn him (63.16),
  Ossian's (64.6). Renegade Garou's unlock-phase life gain from the bank at
  2 or fewer life (63.8).
- Allies are not vampires, anarchs or Camarilla for "vampire" texts (57.1,
  39.5, 32.8, 63.4, 71.14); "werewolves you control" are allies of the
  Werewolf subtype — Jacob Fermor's +1 bleed while Jacob is ready (in torpor:
  none), read live (64.1).
- Allies entering play: §11.4. Infernal Servitor: "if you control no
  infernal vampires" — one in torpor counts; read as each step settles;
  "after it performs a successful action" — a fizzled action counts;
  removed as the action ends (70.19). Emerald Legionnaire: "if you control
  fewer copies of Emerald Legionnaire than ready unique Harbinger of Skulls"
  — the ready Harbingers of Skulls you control (crypt vampires), the ally
  ready itself (ANK 20180511-1) (67.2). Jake Washington: "a ready vampire
  with no blood" any Methuselah's; the amount (1–4) chosen as he is burned
  (44.4).
- Unleash Hell's Fury as a minion: 60.21.
- Dr. Morrow: any ally, his controller's too; more counters add nothing (LSJ
  20070306); the -1 stealth is his text's, standing: it applies while he is
  in play (torpor included), gone with him; the counters stay; Black Hand a
  trait (LSJ 20070322) (76.7).
- Ponticulus: +1 intercept on actions at his controller; locks to give any
  Methuselah's Tremere attempting to block the intercept it needs; no
  action, no equipment, still blocks (80.25). Vivienne Géroux: an Anarch
  vampire of capacity 1 for her basic Celerity/Fortitude cards only (ANK
  20230417); her controller's vampires -1 stealth on political actions;
  given away by a Ⓓ action (80.30).
- "This vampire" gives an ally nothing (Cooler, Drum of Xipe Totec,
  Entrenching; D16, 111.29); a Hold's surcharge on "vampires" taxes no ally
  (111.12). Ghouled's ally recruited as a mortal, then a ghoul, not a mortal
  (ANK 20200203-2), Repo Man likewise (111.16); Alia plays one basic
  Discipline as a vampire, never a card needing both of hers (111.26). Harry
  Reese's "non-mortal ally" any ally without the Mortal label, an Animal
  too: confirmed by the owner (111.47).
- Mulher de Branco: three ash cards or burned, then shuffled into the library,
  not burned (112.51).
- Pressing Flesh raises a burned ally, or a burned imbued as its crypt card, as
  a zombie; Reanimated Corpse plays basic Fortitude as a capacity-1 vampire;
  Horseshoes' ally burned by a Ⓓ action (113.123, 113.126, 113.98).
- Compel the Spirit [NEC] raises a new ally (inferior, starting life, able to
  act) or a retainer, never a card that represented another (121.27); Chair of
  Hades by subtype, removed not burned (121.17); Bestow Vigor's borne Fortitude
  grant to a vampire or an ally (121.10).
- Set's Curse's animal ally of cost 0, acting the turn it enters; Khazar's
  Diary's wraith, its card back to its owner's ash heap, not burned from play
  (121.138, 121.80). A represented ally's "capacity or cost" (Revelation of
  Ecstasy at a mummy): a crypt card's capacity, a library card's printed cost
  as an ally card's (121.130, 121.131).
- Nephren-Ka plays basic [nec] as an Independent vampire of capacity 1
  (121.103); Shambling Hordes' strength read as strike resolution begins
  (121.141). Malajit Chandramouli a mortal, Omael Kuman a ghoul (121.91,
  121.109).
- An ally playing a card as a vampire meets that card's "this vampire" and is
  younger-compared by its granted capacity (Herald of Topheth's Inspire
  Greatness); any other reader sees an ally (Powerbase: Zürich) (73.6, 121.179).
- Round 31's cards: Corrupt Construction removes minion cards from hand and ash
  heap for life (122.36); Rafastio Ghoul plays basic Blood Sorcery as a
  capacity-3 vampire (122.150); Song of Serenity's per-vampire limit binds an
  ally playing as one (122.181); Talaq plays basic Quietus and Blood Sorcery as
  a vampire (122.190).
- Round 32's cards: Putrescent Servitude gives an ally 1 life uncapped and
  basic Potence as a capacity-1 Independent vampire (Leech's grant); its
  retainer move a move, not an employ (124.182); Rayzeel's Song's and
  Panacea's blood an effect, not offered without it (ANK 20210226) (124.184);
  Ananasi Vampirephile plays one [ani] card a turn as a vampire, the grant
  spent once the play resolved (124.8); Bima plays as a vampire the Discipline
  of the master Discipline card on it, which gives the ally no level; sent to
  torpor by a card it plays as a vampire (Day Operation), it burns (121.179)
  (124.31); Informant, which neither acts nor blocks, shows its controller's
  hand to the Ishtarri players and passes to the predator at the discard phase
  (124.116); The Grandest Trick: a vampire treated as a mortal ally: no
  starting life, Left for Dead usable (124.100).
- Round 33's cards: Harzomatuili pays his last life for intercept, burns and
  fails (125.94); Orb of Ulain shields its ally from directed actions of five
  Disciplines and taxes those reactions (125.151); Samuel Haight plays basic
  [cel]/[tha] as a capacity-1 vampire, one Discipline of a combo; his
  referendum makes him Red List (125.187); an "X or Y" grant meets one
  Discipline of a combo card, Talaq's and Grey Thorne's too (LSJ 20011217)
  (125.246); Carmine's wraiths enter with +1 life, recorded as starting life
  (125.49).
- Round 34's cards: Blood to Water [tha] burns an opposing ally (sent to
  torpor, an ally burns), [THA] has no object in one (126.31); The Knights and
  The Slashers vanilla (126.109); Marijava Thuggee plays basic [obf] as an
  Independent vampire of capacity 1, one Discipline of a combo, locking when
  outnumbering its controller's Black Hand, torpid ones counted (126.118).
- Round 35's cards: Akhenaten plays basic [nec] as a 3-capacity Independent
  vampire; the mummies Akhenaten, Amam and Qetu shuffle into the library when
  burned, not when discarded (127.30); The Ghouls of Plaza Morería are ghouls,
  not mortals (127.99).
- Round 36's allies: Ghouled Street Thug and Kherebutu play basic Discipline
  cards as Independent vampires (128.41, 128.78); Blood Brother Ambush's ally
  has no Potence of its own (128.26); Mehemet, Order of Hermes Cabal, Outcast
  Mage, Scapelli and Walks-With-Might (128.80, 128.81, 128.86).

### 14.6 The uncontrolled region, banishment

- A card in the uncontrolled region is out of play and no vampire (no
  influence, no effect on cards in play reaches it) (69.6); blood on it is
  counters (28.3, 34.7).
- Banishment: the vampire goes to its permanent controller's uncontrolled
  region, temporary control broken first (ANK 20200408-2; corrected 2026-11-18,
  Batch 124: Count Zaroff and Yavu Matebo through the same funnel, 124.263),
  with its blood as counters; cards on it leave play but stay face down on it
  and come back (face up, unlocked) when it is re-influenced (5.7); a banished
  vampire keeps everything, counters of any kind included (25.1); a banished
  Great Beast too, and one that would go to the crypt burns (Kaymakli
  Nightmares, 93.7). Pit of Contemplation's and Exile [PRE]'s "owner's
  uncontrolled region": the card's owner's, temporary control broken first, a
  vampire taken for good too (corrected 2026-11-18, Batch 124: 124.263); the
  move is Banishment's (27.7). Its leave-ready effects first: Righteous Aura
  burns, not kept on it (94.3).
- Entering from the uncontrolled region: "comes into play" / "put in play
  from your uncontrolled region" = influenced out (58.12, 34.7). Anarch
  Convert: his ability applies as he is moved out (the pool's only way in);
  not offered with no other non-titled vampire to make Anarch; gaining 1
  pool or drawing from the crypt chosen after the vampire is chosen; moved
  out beside a copy in play, he must use it (57.9). Flames of Insurrection:
  the offer goes to the Anarch's controller whoever controls the card (ANK
  20180627-2), optional, the vampire in their uncontrolled region their pick
  (69.15). Mary Anne Blaire's action adds the blood to any vampire in her
  controller's uncontrolled region (59.11). Leandro: the other blood stays
  for the uncontrolled region (71.19).
- Crypt draws to the region: Mesu Bedshet's "if it is younger" — younger
  than the acting vampire; "draw it" to the uncontrolled region, with or
  without the 2 blood; another clan's card shuffled back with the whole
  crypt (71.1). Tupdog's burn moves one crypt card there (62.14). New Blood
  draws a crypt card as he enters (68.1). Petra Resonance: a crypt emptied
  since it was played reveals nothing (71.9).
- Kaymakli Nightmares: a created vampire in an uncontrolled region
  (banished) is burned, its counters still to the pool and not counted for
  the draw; a Web of Knives Recruit in training is no crypt card and stays;
  "only one … per game": anyone's, a canceled play counting (70.10).
- Web of Knives Recruit: the counter burns as a mandatory unlock-phase
  effect ordered among the others; with three or more in training, the two
  are the player's picks; the new vampire enters ready, unlocked, its card
  the vampire (as Childe of the Revolution's) (69.6).
- Paulo de Castille: "after Paulo enters play during your influence phase" —
  as he is moved out of the uncontrolled region in that phase, before any
  contest (as Erlik's distribution) (74.5).
- Kindred Intelligence: the crypt's top card to the uncontrolled region, not
  with an empty crypt, read at resolution too (80.18). Dr. Solomon Grey: 1
  pool as he enters play, before any contest (LSJ 20080526) (80.3).
- Chain of Command's vampires named as played, entering as an influence
  would, the scarce toll paid, back to the crypt's bottom, the cards on them
  burned (111.10); Gather in any Methuselah's influence phase, not into a
  contest; Virolax Facility's search may fail; San Lorenzo's minion and
  amount named as announced (111.18).
- Porto de Santos: each Methuselah's top three crypt cards, one to the
  uncontrolled region (112.31).
- Little Mountain Cemetery and Tend the Flock feed a younger vampire there, by
  its printed capacity, from the bank, uncapped (113.105, 113.147).
- Honor the Elders feeds uncontrolled vampires by printed capacity (116.48);
  Count Zaroff moved as banished, his cards kept (116.104).
- Round 31's cards: The Call feeds a younger uncontrolled Dementation vampire,
  over capacity (122.26); Gang Territory adds blood to an uncontrolled Brujah
  antitribu (122.67); Recruiting Party feeds every Ventrue antitribu in its
  player's uncontrolled region (122.156).
- Round 32's cards: Belonging Grants Protection feeds a younger uncontrolled
  Laibon 2 blood, capped (D30) (124.30); Founders of the Ebony Kingdom on an
  uncontrolled Laibon, burned as it leaves the region in any way (124.85); Ayo
  Igoli's move of 2 blood to an uncontrolled Laibon (printed sect), not
  offered under 2 blood (as Menele, 109.43) (124.22); Banishment, Count
  Zaroff: the vampire goes to its permanent controller's uncontrolled region,
  Pit of Contemplation, Exile [PRE] to its owner's, temporary control broken
  first (removed from the game if that Methuselah was ousted) (ANK
  20200408-2; 124.24); a banished scarce vampire's toll by its apparent clan
  (LSJ 20011015) (124.263); Ugadja moves up to 2 blood to a younger
  uncontrolled Laibon, 0 a legal no-op (124.239).
- Round 33's cards: Bay and Howl drains every ready Gangrel antitribu, locked
  too, never a torpid one, into an uncontrolled one past its capacity
  (125.33); Might of the Camarilla burns an uncontrolled vampire of each
  Methuselah's, not burned from play (125.140); The Peace of Khetamon banishes
  a torpid vampire, re-checked at the passage as Banishment's now is
  (125.157); 'moved to the ready region in your influence phase': any entry
  then, Gather too, never Undue Influence (RTR 20080809) (125.101); Undue
  Influence: no influence, taxed by BCAN; [chi] directed at another region's
  owner (125.229); Sonja Blue removed from the game as she leaves play,
  banished too (125.196).
- A card naming a card of the prey's uncontrolled region names it by position
  as played (D1, LSJ 20040728), directed at the prey (17.2), re-checked by card
  at resolution; a card may sit on another Methuselah's uncontrolled slot,
  burned with the region as its Methuselah is ousted (advanced rules §6.5.3); a
  banished created vampire's slot is its own library card: Brainwash, Cairo
  Int'l Airport, Memory's Fading Glimpse, Harrod (126.1).
- Round 34's cards: Brainwash put on the prey's uncontrolled slot, no transfers
  to or from it, banished too (LSJ 20010211), Solomon Batanea's transfer-paid
  move barred there (126.34); Cairo Int'l Airport burns 1 blood from a prey's
  uncontrolled slot named as announced, an empty slot a legal no-op (126.40);
  Harrod's look at a prey's uncontrolled card, picked by position, private, not
  offered with the region empty (122.139 extended) (126.87); Masquerade
  Enforcement's pool an effect on every uncontrolled-to-controlled vampire
  move, a merge none (LSJ 20030527) (126.124); Memory's Fading Glimpse sends a
  prey's uncontrolled card to its crypt's bottom, a merged one both cards, a
  created vampire burned, fizzling once its prey is ousted (124.42) (126.128);
  Reunion Kamut's blood uncapped in the uncontrolled region (28.3) (126.159);
  Mistrust banishes to the last permanent controller's region (124.263), the
  scarce trait printed (113.3) (126.134).
- Round 35's cards: Gisela Harden and The Trick of the Danya name the prey's
  uncontrolled card as played (126.1) (127.4, 127.101, 127.220); Haakon feeds
  an uncontrolled Gangrel or Gangrel antitribu once each unlock phase
  (127.107); Reality [CHI] sends a vampire to its controller's uncontrolled
  region (127.175); Tomb of Rameses III's vampire "entered during the
  influence phase" (LSJ RT 20080809) (127.215); Jack Dawson's equip as he
  leaves the uncontrolled region, before any contest, not by a merge
  (127.123).

### 14.7 Created and new vampires

- Childe of the Revolution's new vampire enters ready, unlocked, with no
  blood, capacity 1 plus any Discipline card on it; it may act that turn and
  must hunt (even with blood; at once when that is its only option); the
  library is shuffled after the search regardless (28.1). Abombwe put on by
  Childe of the Revolution's search, its requirement ignored (LSJ
  20051116-2) (63.16).
- Embrace-like cards with no sect printed (Waters of Duat: "becomes a …
  Follower of Set"): the new vampire takes the acting vampire's (sire's)
  sect (32.6, rulebook "Sect").
- Created vampires are not unique (41.5). Soul Gem of Etrius: "younger"
  compares the burned vampire's capacity in game to the drawn crypt card's
  printed capacity; the bearer's controller draws; the new vampire enters
  unlocked (it may act this turn); a drawn copy of a vampire its Methuselah
  controls burns and the Gem draws again; an empty crypt: the Gem burns
  (60.18). Call the Great Beast: the 11 counters checked as it is played and
  after each counter action; no play or counter action while its Methuselah
  controls a Great Beast (LSJ 20101130, read for every capacity); the Great
  Beast enters unlocked, three distinct Disciplines chosen from the
  rulebook's list; its prevention once each combat (60.20).
- A master card becoming an ally (Jake Washington) is not recruited: it may
  act the turn it enters (44.4).
- João Bilé: "actions to put vampires in play" are those the Sterile trait
  bars (advanced rules §5.7.6): the actions whose card puts a vampire in
  play (The Embrace, Childe of the Revolution and their kin) (76.18).
- Nosferatu Bestial: a 2-capacity unique Nosferatu of the acting Nosferatu's
  sect, basic Animalism, no blood; hunts only, no votes or ballots, no
  equipment (80.39); it may act the turn it enters (owner) (80.38). Dual
  Form's copy of a clanless vampire (the Great Beast) is clanless (80.45).
- Create Gargoyle's slave and Hatchling (not unique, no slave); Brother in Arms
  of its sire's clan; Blessed Resilience's burned vampire back with no blood;
  Thicker than Blood's circle-mate, able to act (113.74, 113.62, 113.52,
  113.148).
- Abomination, The Becoming (116.1, 116.2, 116.12).
- Round 32's cards: Call the Great Beast's 11th counter needs a non-sterile
  Baali (LSJ 20060815) (124.38).
- Round 33's cards: Tumnimos: a young Ravnos who must hunt, a master
  Discipline card put on it (119.1) (125.225).
- A created vampire sent to a crypt (Embrace, Waters of Duat, Childe of the
  Revolution, Thin-Blooded Seer) is burned, its card to its owner's ash heap,
  the cards on it burned (LSJ 20041201-2, LSJ 20041201, SFC 19960919): Memory's
  Fading Glimpse the first to reach it (126.5).
- Round 36's cards: Shock Troops: Master: Discipline cards from hand become
  clanless Sabbat capacity-1 vampires at 0 blood, not unique, which must hunt
  that turn, at -1 stealth, no bleed or political action (128.71); Père Lachaise
  raises an ash heap vampire at full blood (128.70).

### 14.8 Retainers

- Strike damage and stolen life (29.2); Stanislava's text-loss (49.3);
  Luciano Carvalho's move: the animal retainer and the vampire it moves to
  both chosen as the ability is used, any other vampire his Methuselah
  controls able to hold it, himself and torpid ones included; once each
  discard phase (41.7). Pack Alpha's retainer (22.2).
- Advanced rules §5.6 (the retainer is not the bearer; using a weapon is not
  a strike; retainer damage is environmental).
- Olid Loa: the opposing minion's retainers lose their text, still retainers
  (113.116).
- Ghoul Retainer (116.40, 116.41, 116.42).
- Shell Break's wraith retainer is a retainer for every retainer-wide read while
  in play, immune to non-aggravated damage; in the ash heap an action card again
  (121.143).
- Round 31's cards: Wolf Companion follows Dread Mastiff's retainer rulings
  (122.210).
- Round 32's cards: The Wildebeest's bearer holds no retainer (124.251);
  Summon Spirit Beast [spi] puts named ash heap animal retainers in play,
  inferior, until this minion phase ends ([SPI] the player's next); [ani]
  discards X for X blood, each replaced (124.226); Asanbonsam Ghoul, a ghoul,
  is a monster, no mortal (124.18); Winged Second: targetable as a retainer
  could be (Target Retainer, a ranged strike at long range; its damage out of
  combat), not in combat (124.253); Demdemeh turns an animal retainer into a
  nameless represented animal ally: its life counters kept, its version's
  printed starting life remembered, its text and continuous effects lost (an
  additional starting life too), not an entry, its card to the ash heap if
  burned, not burned from play (121.27) (124.60).
- Round 33's cards: the ghouls D'habi Revenant, Deviki Prasanta, Hellhound are
  no mortals (125.64, 125.63, 125.100); Ilomba's controller orders damage
  dealt to it and its host at once only where the order decides the host's
  fate (125.42); Ghoul Escort a ghoul (125.84); Spiritual Protector immune to
  non-aggravated damage (125.200); Weather Control's points on an Ilomba each
  its host's, Ilomba first in combat (125.240); Carmine's wraiths +1 life as
  they enter, a Shell Break becoming a wraith none (owner; open for the Rules
  Director) (125.49, 125.50).
- An entry life bonus (Carmine Giovanni's wraiths, Ashur-uballit's zombies) is
  starting life, recorded as the card enters, never re-read at a restore
  (124.147) (125.8).
- Round 34's cards: Trainer silences other minions' animal retainers while
  acting or in combat, Midget's (49.3) (126.187); Corpse Balloon's first-round
  maneuver granted at the block, kept if it leaves (126.55).
- Round 35's cards: Ambrosius puts a retainer in play, not employed (its
  inferior version, no requirements, X = 0), its pathos counters waning after
  he left play too (74.2, D33) (127.34); Giuseppe's employer's stealth
  (127.102); Leonardo adds blood to any Methuselah's ready vampire, capped by
  capacity (127.138); Priestess of Sekhmet: +1 bleed at a Methuselah with a
  ready Camarilla vampire, -1 intercept to Camarilla vampires, any employer
  (127.167); Zombie's environmental damage through a dodge (ANK 20180612), +2
  blood to a vampire employer as it burns (127.235).
- Round 36's retainers: Death Pact becomes a wraith retainer once its vampire
  burns (128.106); Fortune Teller, Gargoyle Slave, Jackal, Faithful Servant and
  Shade (128.39, 128.40, 128.45, 128.38, 128.81); Body of Sun reaches both
  combatants' retainers (128.8).

### 14.9 Merging and versions

- Merging (rulebook "Advanced"): in the influence phase for 4 transfers and 1
  pool, the vampire in play ready or in torpor, not already merged. Merged:
  the advanced card on top — its capacity, Disciplines and sect (its [MERGED]
  clause's sect if printed, 125.10; an anarch token gone with another sect,
  advanced rules §5.1.2) —, its [MERGED] title first, else its printed title,
  else the base card's; the base card's text whole (Appolonius's optional
  press and +1 bleed beside the advanced card's). Burned, both cards go to the
  ash heap. Legacy finding no base version is still successful (69.5). The
  counters and cards on the incoming card burn, the vampire in play keeping
  its own (rulebook "Advanced") (90.5).
- Group versions are one vampire for contests, each with its own text:
  Theo Bell G2 and G6 (each merging with the G2 advanced card, 111.19, the
  G6 one as any base, ANK 20220805-2; his ready prince or justicar is
  another vampire of his controller's, read live) (60.1); François Villon
  G2 and G6 (62.4).
- A merged vampire keeps its entry into play (71.3, LSJ 20030519-2; 70.3).
- A merged vampire: both cards' text, the sect its [MERGED] clause prints,
  else the advanced card's (ANK 20180524, ANK 20180523; merged Jeremy MacNeil
  Anarch, corrected 2026-11-19, Batch 125: 125.10); a named Camarilla title
  held as the Laibon titles are (Karsh: Imperator); [MERGED] text inert
  unmerged (111.19). Louis Fortier's and Gengis's levels, Marguerite Foccart's
  strength, Karsh's intercept with his title, Menele's steal-2 strike
  (Goratrix's, not ranged), Tegyrius's G6 base votes and strength (his G2 base
  merging with its own since round 35, corrected 2026-11-20, Batch 127:
  127.209), Nergal's and Reverend Adams's base text (115.5).
- Round 31's cards: Dr. Julius Sutphen merged keeps the base's toll and adds
  [MERGED] (122.55).
- Round 32's cards: Batsheva merged: +1 strength against a Tzimisce (base),
  against a Malkavian (advanced), and the [MERGED] +1 (124.28); Jibade
  el-Bahrawi, Kamiri wa Itherero and Batsheva merge, their base cards in the
  pool (124.268); Maria Stone (ADV): -1 strength (124.138); merged since round
  33, her base card in the pool (corrected 2026-11-19, Batch 125: 125.130).
- Round 33's cards: Ambrogino Giovanni (ADV) (125.24), merged since round 35,
  his base card in the pool (corrected 2026-11-20, Batch 127: 127.33); Count
  Germaine merged Anarch (125.56); merged Dancin' Dana holds +1 hand size
  while a combatant, read live (125.59); Gilbert Duane's G6 text bound to
  group 6, the G1 card textless (125.85); merged Jeremy MacNeil is Anarch
  (125.114); Kemintiri (ADV) (125.116), merged since round 35, her base card
  in the pool (corrected 2026-11-20, Batch 127: 127.130); Lazarus merges
  (125.119); Maria Stone merges, her base card in the pool (125.130); Masika
  merges (125.133); Patrizia's retainer at the version her player chooses
  (125.155); Petaniqua merges (125.160); Tusk merges (125.227); merged
  Valerius Maior: Independent, neither infernal nor Red List, capacity 5; a
  Red List mark moot once off the list (125.234); Zack North merges,
  Crossbreaker's ability under [MERGED] (125.244).
- Round 33's merges: Dancin' Dana, Zack North, Tusk, Valerius Maior, Count
  Germaine, Maria Stone, Masika and Petaniqua, their base cards in the pool; a
  merged vampire's sect is the one its [MERGED] clause prints, else the
  advanced card's (ANK 20180524, ANK 20180523); the traits, title and
  markers a merge loses are told (125.10).
- Round 34's merges: Sébastien Goulet, Yazid Tamari, Yong-Sun, Jan Pieterzoon,
  Javier Montoya, Goratrix and Hannibal, their base cards in the pool since
  this round, merge as 115.5's and 124.268's do: both cards' text, the sect
  their [MERGED] clause prints, else the advanced card's (125.10; ANK
  20180524): Yazid Anarch, Jan Independent, Javier the Anarch Baron of
  Barcelona, Goratrix Camarilla, an anarch token burned (126.18); a trait the
  base card prints (Seraph) is the merged vampire's (126.14).
- Round 34's cards: Goratrix merged Camarilla, an anarch token burned (ANK
  20180524), his [MERGED] +1 bleed Sundervere's (121.151) (126.81); Sébastien
  Goulet's [MERGED] steal only merged (126.169); Yazid Tamari merged Anarch,
  Black Hand, Seraph through his base (126.206).
- Round 35's merges: Al-Ashrad, Ambrogino Giovanni, Ivan Krenyenko, Jack
  Dawson, Tariq, Tegyrius (G2), Nefertiti, Sarrasine, Ferox, Enzo Giovanni and
  Kemintiri, their base cards in the pool since this round, merge as 115.5's
  and 124.268's do; generated titles "[MERGED] <clan> Inner Circle" and
  "[MERGED] N votes (titled)"; Kalinda and Tegyrius bound per group (ANK
  20220805-2) (127.24, 127.31, 127.33, 127.122, 127.123, 127.208, 127.209,
  127.156, 127.184, 127.90, 127.81, 127.130, 127.128). Kemintiri merged a
  justicar for her card only and only where a list names one: others' cards do
  not see her so (Promise of 1528, Versailles) (127.130).
- Round 36's merges: Dominique, Dylan, Lambach and Sela, their base cards in the
  pool since this round, merge as 115.5's and 124.268's do: both cards' text and
  the advanced card's sect and title (ANK 20180524): Dominique the Anarch Baron
  of Paris, Lambach Independent with 2 votes, Sela Archbishop of Rome; a merge
  changing the claimed title enters its contest (128.2, 128.147, 128.130,
  128.132, 128.138).

### 14.10 Traits, sects, clans

- Sect changes: Gilbert Duane's vampire made Anarch is chosen as the ability
  resolves, among the non-titled vampires his Methuselah controls, in
  torpor included; once per influence phase (44.5); Waiting Game's anarch
  with no blood becomes Camarilla, its title kept (71.10); Mozambique Allure
  (69.14); Twilight Camp's sect lasts (34.7); merged sect (69.5); a created
  vampire's sect (32.6). Advanced rules §5.9 (actual change, temporary
  override).
- Field Training, The Red Question: the actual change (LSJ 20100811), the
  card burned on any later change or an override landing; the change ends
  with the card, the earlier sect back once the override leaves (owner,
  104.3); The Red Question no action making its vampire Anarch, read live
  (104.7).
- Paths: 49.7 (§4.4). Circles (Blood Brothers): a vampire with no circle is
  in a circle of one (LSJ 20020609); New Blood: "choose any circle" — a
  circle printed in the crypt (Mexico City, Torrance, Kiev, Chicago,
  Budapest) or his own circle of one, as he enters play; "the unique circle
  of one of any vampire" (ANK 20211113) read where a card reads it (68.1,
  superseding 67.6).
- Infernal: §14.1. Blood cursed: 63.1. Slave: 62.14. Black Hand read on the
  striker (62.26). Red List: 67.5, 71.22; Red List printed (Ossian's too),
  made or a card's, unless lifted (64.6, corrected 2026-11-19, Batch 125:
  125.2, 125.152, 125.168). Flight: generated crypt data and a Discipline
  level, read wherever gained — As the Crow, Dive Bomb, Earthshock (84.37,
  superseding 16.6, 62.14); a Trait, never among "any Discipline" choices
  (120.1). A slave a card creates carries the slave's text (84.9).
- Clans with their V5 names (§1).
- Text naming a trait of the current bearer: D31.
- Derange: either clan plays it (ANK 20190203); on a younger vampire, torpid
  too; its clan and sect set as played, kept as it moves (LSJ 20070707), over
  the underlying ones and a later sect change (LSJ 20100811, ANK 20190619; the
  most recent override wins, LSJ 20021209: Derange and Feral Spirit since round
  32, Clan Impersonation's clan beside them since round 34 (126.3, 126.51);
  owner, 111.54, 124.82), gone with the card (RTR 20201130); a title off its
  new sect suspended (RTR 20201130, LSJ 20060904); its move to another vampire
  of any age, never a Malkavian or Malkavian antitribu; one blood unlocks in
  its unlock phase, a disease's or an infernal's unlock still one (ANK
  20221210-2) (78.44).
- Sect changes by card are actual (LSJ 20100811), kept once the card is
  gone, an old sect's title idle (LSJ 20060904), a sect-bound trait kept
  (Black Hand; 111.32).
- Text-only vampires and printed traits generated (113.3); Al-Muntathir's True
  Brujah and Obaluaye's Salubri counted torpid and himself included (113.4,
  113.31).
- Vidal Jarbeaux's vampire traits: titles, Black Hand and Seraph, Red List,
  flight, Sabbat paths, slave, circle (owner), "non-" requirements (non-titled,
  non-Red List, non-sterile); never "advanced", infernal, capacity, ready or
  unlocked; on alternatives his player chooses which he meets, an either/or
  requirement's too, a nondescript "X votes" meeting "titled" once (owner)
  (116.128, 116.129, 116.130). The round's printed traits (116.94).
- Round 30's printed traits: the text-only vampires' blood curse and Kashan's
  vote (121.177). "Giovanni" on Ganesh the clan so named, not Hecata (121.54);
  Francis Milliner's Toreador and antitribu, Jamal's Camarilla, Hafsa's Banu
  Haqim read live (121.53, 121.71, 121.61).
- Round 30's text-only vampires: Layla bint-Nadr and Sukainah blood cursed
  (121.178).
- Round 31's cards: Little Willie, Louis de Maisonneuve, Lucy Markowitz, Lula
  Burch text-only (122.107).
- Round 32's cards: Feral Spirit: a second clan-and-sect override beside
  Derange: the latest of the two applies, the earlier back as it leaves
  (111.54, 104.3, extended to clan); sterile, +1 Spiritus, no capacity while
  on (124.82); Muricia makes a Gangrel antitribu of her controller's Ahrimane
  and sterile for good, +1 Spiritus level capped at superior, once per unlock
  phase per Muricia, in torpor too; it outlives her (124.146).
- Round 33's cards: The Textbook Damnation makes only a vampire bearer
  infernal (125.207); the Acceptance cards' sect change is actual, offered to
  each vampire of the exact clan not already of the sect by its actual sect,
  at the passage and on entry (125.87); Writ of Acceptance an override over
  the actual sect, the latest override applying (125.242); Revelation of the
  Sire's clan fixed at resolution, held by the card (125.178); textless
  vampires carry only generated traits (125.65, 125.98, 125.144, 125.210);
  standing +1s, not the limited bonus (42.7); a personal title kept through a
  sect change (125.127); merged Valerius Maior loses infernal and Red List
  (125.234).
- Sects, actual and effective: one sect-change path for every 'become <sect>'
  (Out of the Frying Pan, the Acceptance cards), an actual change outliving
  its card (111.32); 'is considered <sect>' an override stacked over it (Writ
  of Acceptance, Derange, Feral Spirit), the latest applying (111.54, 124.82);
  what a card reads as the sect is the effective one, whether a change would
  change anything the actual one (125.3).
- "Black Hand Seraph:" on a crypt card is both traits, Black Hand and Seraph
  (Jalan-Aajav, Teresita, The Godmother) (126.15).
- Round 34's cards: Blooding's Black Hand only while Sabbat, read live (LSJ
  20070322) (126.32); Clan Impersonation a clan-only override on the
  clan-override stack, the latest of it, Derange and Feral Spirit governing,
  sect and slave status kept, a justicar or Inner Circle title idle off its
  clan (RTR 20201130, LSJ 20060904) (126.3, 126.51); Malkavian Dementia's
  Malkavian goes back whatever its clan (ANK 20221208-2) (126.117); Seraph a
  trait while the card is on, non-Sabbat vampires casting nothing in its
  referendum (126.171); the text-only vampires, traits generated, Black Hand
  kept through a sect change (LSJ 20070322, ANK 20180807): Ezekiel and the
  others (126.76), Ana Rita Montaña and the others (126.23), Charice Fontaigne
  and the others (126.47), Ingram Frizer and the others (126.95), Laurent de
  Valois and the others (126.111), Piotr Andreikov and the others (126.144),
  Thelonius, Tock, Wah Chun-Yuen (126.185), Yasmin the Black (126.205).
- A vampire's clan by precedence: a card's clan override (the latest first),
  Derange's, Theron's derangement counters, a lasting clan change (Barbaro,
  Qadir ul-Ghani), the printed clan (owner, 2026-11-20; advanced rules §5.9.1)
  (127.20); Tegyrius's allegiance a considered sect stacked in arrival order
  with the cards' sect overrides, read live on the vampire being Banu Haqim
  (advanced rules §5.9.2) (127.21).
- Round 35's cards: Fidus, Luma, Saxum and Ublo-Satha Tremere slaves (127.92,
  127.140, 127.186); Abd al-Rashid, Anwar, Badr al-Budur blood cursed,
  generated (127.27); Qadir's named clan for good, under a card's override and
  Theron's counters (127.171); Tegyrius's allegiance counters: Camarilla while
  Banu Haqim, after he leaves too (127.209); Theron's derangement counters at
  capacity make a vampire Malkavian antitribu, capacity live; a card's clan
  override governs over them (owner), they over a lasting change (127.210,
  127.211).
- Round 36's cards: Unacceptable Appearance's "considered a Pander" is a clan
  override on the stack (126.3), sect kept (128.75); Treaty of Laibach sets one
  Discipline's level equal to another's, lowered too, read live
  (`ClanDisciplineAs`) (128.73); round 36's textless Sabbat vampires carry only
  their sect and title, names like "Consul" no title (D5) (128.121).

### 14.11 Counters on minions

- Corruption counters belong to the Methuselah who put them; they stay
  through torpor and control changes and survive banishment; lost when the
  minion is burned or removed with its ousted controller; an ousted
  Methuselah's counters on others' minions stay (no longer "yours", but
  Aniel can burn them) (25.1). Aniel's counter burn: on a minion with
  several Methuselahs' counters, the controller chooses whose, at
  resolution; no counter left then: fizzles; the counter and card halves
  are one printed action for NRA (25.4). Enchanting Gaze (25.5).
- Cave of Apples "their capacity or cost": a vampire's capacity, an ally's
  printed pool or blood cost; only the player's own counters count, burned
  all at once (35.2); Contagion's counter (62.19).
- Vampiric Disease's counter is the vampire's state, kept through torpor, a
  change of control and banishment; played on any Methuselah's vampire, in
  torpor too (on a diseased one, a legal no-op) (59.4). Torture counters
  (64.7).
- Diabolic Lure [dai]: after its infernal vampire's block, before block
  resolution; 4 pact counters on the acting minion, kept below the threshold
  and added across Lures; at its capacity or an ally's printed cost, pool or
  blood (a token's 0), burned to make it infernal; [DAI] the pool burned
  whether or not (LSJ 20100205-2, ANK 20221007) (corrected: a blood-cost
  ally's cost counts) (78.45).
- Round 33's cards: Weigh the Heart's corruption counter on a target
  Methuselah's minion chosen after success (125.241); Cagliostro corrupts his
  blocker after the block's combat (125.44).
- Round 34's cards: Makarios's seduction counters stack, one burned per action;
  the block bar read at each attempt (126.116).
- Counters on minions are one kind (status, allegiance, derangement, trap),
  each told as a marker (protocol 2.36.0) (127.19).
- Round 35's cards: Corruption canceled whole by React with Conviction, The
  Diamond Thunderbolt stopping only its steal (127.65); Nefertiti's corruption
  counter on her prey's minion (127.156); Aziz's status counters (127.43);
  Unre's trap counters, one per opposing minion burned, +1 intercept each
  (127.223); Kanimana Belghazi's research counters Nahir's (127.129).

### 14.12 The Imbued

- An imbued is a mortal ally: no clan, sect, capacity, title or votes; its
  creed and virtues are printed as clan and Disciplines and read as its
  own; 1 strength, 1 bleed, its cost its starting life; influenced as a
  vampire, its life from the counters (87.8). "A vampire in your
  uncontrolled region" or ash heap never names one; Lázár and the Soul Gem
  as the appendix rules them (87.13).
- Convictions: one played on each of its player's imbued each unlock
  phase, from hand or ash heap, an incapacitated one too; five at most;
  one gained as an imbued enters play with none, a gain no play (87.9).
  "[n CONVICTION]" burns n of the imbued's, its player choosing (87.10);
  an action "that costs 1 conviction", and a power's [ACTION] cost, named
  as announced, paid at resolution (87.27, 87.22, 87.4).
- Powers: gained by a +1 stealth action requiring the virtue, the imbued
  unlocked on success, no second copy; an iconed ability locks the power;
  a [REACTION] as reactions are used (87.11).
- The incapacitated region: its last life lost, not burned, controlled and not
  ready; leaving for 3 conviction (2 with Jennie, any unlock phase), gaining 1
  life; burned by a Ⓓ action, avenged by ready imbued's convictions; neither
  burn nor torpor for riders; its own zone in the protocol (87.12, 87.21). Its
  text and powers still work (87.1), a life gained included, the imbued
  staying there (Rejuvenate, 87.43); sent to torpor, an imbued is
  incapacitated (87.2).
- The imbued's text: Anna (87.14), Béatrice (87.15), Earl (87.16), Erick
  (87.17), François (87.18), Inez (87.19), Jack, Marion, Pedro, Jennifer
  (87.20), John (87.22), Leaf (87.23), Lupe (87.24), Paul (87.25), Peter
  (87.26), Travis (87.27), Xian (87.7).
- The powers and convictions: Abjure (87.28), Champion (87.29), Donate
  (87.30), Foresee (87.31), Hide (87.32), Illuminate (87.33, 87.3), Project
  (87.34), Rejuvenate and Respire (87.5, 87.35), Shame (87.36), Surge (87.6),
  React with Conviction (87.37), Second Sight (87.38), Strike with Conviction
  (87.39; its weapon strike any weapon's own, 87.41, after that gun's maneuver
  too, 87.42); found by the tests (87.40).
- A played card's "[n CONVICTION]" is its cost: paid with its blood (a
  canceled card's too), an action card's named as announced and burned at
  resolution, gone then a fizzle; a mode's own bracket that mode's cost;
  "[X CONVICTION]" on an equipment announced from 0, paid as it resolves,
  kept on the card (102.1). The creed reads as a clan, for masters too (a
  ready Defender, a ready Visionary), the virtues as Disciplines, an
  icon-less virtue card requiring its virtue (102.2). "Requires a ready
  imbued": a master's or event's player controls one; an ally's recruiter
  is one (102.3).
- The Nights of Reckoning cards: Antithesis (102.6), The Church of
  Vindicated Faith (102.7), Break the Code (102.8), Punish (102.9), Bond
  (102.10), Augur (102.11), Muse of Flame (102.12), Smite (102.13), Imprison
  (102.14), Inflict (102.15), Determine (102.16), The Rose Foundation
  (102.17), Vigil: The Thin Line (102.18), The Crusader Sword (102.19),
  Cleave (102.20), Expiate (102.21), Lock (102.22), Moise Kasavubu
  (102.23), Unity (102.24), Angel of Berlin (102.25), Blood Cult Awareness
  Network (102.26). Reviewed: any one target, a second one too, for Lock
  and Chanjelin Ward (103.1); the Network on Summon History [TEM], not its
  [tem] nor Graverobbing (103.2); Determine on every action card (103.3);
  Punish on every gain, moves included (103.4); Julia Prima not at her
  prey (103.5); Angel of Berlin at any impulse in another's turn, outside
  combat (103.6).
- Leech by an imbued burns its convictions (116.53).
- Ambulance's burn of an incapacitated imbued is its own action, not the
  rulebook's: no equipment taken, no avenge by the other imbued (121.3).
- Round 35's cards: True Faith: a non-infernal mortal ally or any minion for 2
  more pool; infernals cannot block it nor strike against it; its damage on an
  infernal aggravated in combat (127.221).

## 15. Vampires' printed text; other card readings

The principles of printed vampire text; most vampires' readings sit with
the mechanism they use (search the vampire's name). §15.2 holds the card
readings (vampires, allies, library cards) no mechanism section states.

### 15.1 Principles

- Every vampire ends with all its printed text; a vampire may land with part
  of its text, the rest quoted as incomplete (13.1).
- Plain printed bonuses are read live while the vampire is in play, in
  torpor too (LSJ 20011022), not while contested (13.2); "while X is ready"
  (André the Manipulator, Carmelita Neillson, Weirich Waldburg) is lost in
  torpor; an over-size hand is then discarded down at once (13.2, 8.2).
  Hesha Ruhadze counts uncontested unique equipment on him; Neserian counts
  uncontested locations, hunting grounds included (13.2).
- Printed abilities follow the periodicity templates (§4.2), the
  only-when-needed rule (§9.2) and D25 (torpor). A printed passive reaching
  other vampires (Brunhilde) is read live, in torpor too, not while
  contested (58.1).
- A vampire outside a combat is not offered its abilities there (15.2).
- Vampires meeting requirements they lack: §4.4.
- Printed actions: §8, §11 (Sakhar, Dominica, Seraphina, Lenelle, Elen
  Kamjian: 17.1; rushes: 17.3; steals: 17.4).
- A printed title, "n votes (titled)": §18.4.
- Round 31's cards: Nine round-31 text-only vampires: traits generated, no
  definition (122.11); Five round-31 Sabbat text-only vampires: traits generated
  (122.137).
- Round 32's cards: Ismitta, Kamaria, Kamau Jafari, Kenyatta, Lumumba, Meno
  Ngari, Misrak: seven text-only Laibon (Ismitta … Misrak): traits generated,
  no definition (124.120); Six round-32 Laibon text-only vampires: traits
  generated, no definition (124.164).
- Round 33's cards: text-only vampires carry only generated traits, Skryta
  Zyleta's Black Hand off-sect (125.20, 125.39, 125.180).
- Round 34's cards: Gwendolyn's +2 bleed a plain printed bonus (13.2) (126.85).
- Round 35's cards: text-only vampires, traits generated: Béatrice L'Angou …
  Harika Guljan (127.47), Kervos … Max Lowell (127.132), Isabel Giovanni …
  Kanya Akhtar (127.121), Muse … Paul DiCarlo (127.155), Rudolfo Giovanni,
  Sarisha Veliku, Sir Marriot D'Urban (127.180), The Siamese, Silvia Giovanni
  (127.193), Tansu Bekir, Vittorio Giovanni (127.207).

### 15.2 Card readings not stated elsewhere

- Bartholomew, Kassiym Malikhair, Marconius, Julia Prima: read as the turn
  begins; any Methuselah's Pander; cards played with [myt]; another
  Methuselah bled, the +1 once each action (102.4). Faerie Wards: directed at
  its player, [MYT] leaving an infernal its paid unlock, none during a block
  attempt (102.5).
- Round 22's cards: Field Training's Discipline and vampire chosen as played,
  its level no capacity, kept with equipment barred (104.1, 105.2); Thirst's
  burn told with its cause (105.1); Daliah once each combat as it begins, a
  second combat in the action too (104.11, 105.5); Gengis's skipped unlock,
  the title read as he is blocked (104.12); Javier Montoya's younger than him,
  any Methuselah's (104.13); Vulture's unfizzled vehicle equip, once each turn
  (104.19); [MERGED] text inert without the base card (104.20; Louis Fortier,
  Gengis and Marguerite Foccart merge since their base cards came in, 115.5;
  Dancin' Dana and Zack North since round 33, corrected 2026-11-19, Batch 125:
  125.59, 125.244; Javier Montoya since round 34, corrected 2026-11-20, Batch
  126: 126.99; Sarrasine, Ambrogino Giovanni and Jack Dawson since round 35,
  corrected 2026-11-20, Batch 127: 127.184, 127.33, 127.123).
- Round 26's cards: combat Discipline cards' levels and presses (111.24);
  Aura of Invincibility's counter and Bear-Baiting's bound bonus (111.27);
  the Crusades' unlock, Curmudgeon, Ecstatic Agony, Esgrima (111.30);
  Firebrand's legal no-op, Flash Grenade, Force of Will, Frenzy, The Mole
  (111.31); Improvised Tactics' long range (111.35); Jack of Both Sides an
  employ action (111.36); Liberty Club Intrigue, Loner, Loose Cannon,
  Elysium: Sforzesco Castle (111.37); Revelation of Desire kept on a
  redirect, Smoke and Mirrors on an ally blocker, Sowing Dissension, Siphon,
  Sweeper, Paragon (111.40); the sets' vampires (111.43, 111.44, 111.45,
  111.46, 111.48, 111.49, 111.50, 111.51): Amenophobis on any Methuselah's
  action, Christopher Houghton's mark, Hazimel's toll as announced, Lord
  Ashton's master, Matthew Romans's torpid target, Zayyat's amount as
  declared.
- Round 25's cards: Orun's capacity for other Methuselahs' cards played, read
  live by cards already in play as their player reads it, by a vampire's
  ability requirement too as the vampire's player reads it, its votes by
  three (109.1, 109.3, 109.50); Orun and Aye over capacity, the controller
  picking which burns (109.2); Orun burned after a bleed over
  2 or a fight's combat (109.4); Aye's cancel, grant and burn trigger, any
  burn he causes (109.5, 109.6); Bamba and the starving rule (109.7); combat cards of the Laibon:
  environmental damage while a retainer stays, a hand striker's burn,
  aggravated as normal, strikes inheriting (109.8, 109.9, 109.16); X Orun or
  Aye locked as costs (109.10, 109.11, 109.12); Familial Bond's fail or fight
  (109.13); titles, toll and referendum terms (109.14, 109.17); Ilomba's life
  from its host, Impundulu undirected on his own (109.15); Make an Example's
  end (109.18); masters out of turn, range set (109.19); searches, Ishtarri
  actions, the Remnant (109.20); reaction blood and polling (109.21); a strike
  card canceled, chosen again (109.22); flight, Transcendent Laibon's burn
  option (109.23); a theft's damage with the strikes (109.24); Smiling Jack's
  rider on vampires only (109.25); the sets' vampires (109.26, 109.27, 109.28,
  109.29, 109.30, 109.31, 109.32, 109.33, 109.34, 109.35, 109.37, 109.41,
  109.42, 109.43, 109.45, 109.46): Kyoko's hunt, Lucas's block, Lucian's toll,
  Rachel's discards, Tyler's once a turn, Undele's ash cards by name,
  Virstania's Gargoyles (109.36, 109.38, 109.39, 109.40, 109.44, 109.47,
  109.48, 109.49).
- Round 24's cards: sets whole, promos out, round 23's review fixed in it
  (107.1, 107.2). Held replacements read live, the longest delay winning
  (107.3); extra draws by source, keyed to the draw or the play, per card
  (107.8). Younger entrants, Calvin's blood across Methuselahs, Topaz's swap,
  Marie-Pierre after a clanmate (107.4, 107.5, 107.6, 107.7). Equip actions of
  a named card, their terms holding (107.9); bleeds read live (107.10);
  press-step damage (107.11); diablerie by card (107.12); grapples after the
  strike and turn bars (107.13); burn counters and combat swaps (107.14,
  107.15, 107.16); cancels with the cost paid (107.17); Seraph actors
  (107.18); anarch actions (107.19, 107.20, 107.21, 107.22); action tolls,
  Daria's mechanism (107.23); unlock upkeep and burn triggers (107.24, 107.25,
  107.26); titles and tallies (107.27, 107.28); moved cards, strikes,
  stand-ins (107.29, 107.30, 107.31); trophies by the Red List rule (107.32);
  ambers on record (107.33); Blessings of the Loa (107.34).
- Round 23's cards: Hall of Mirrors' blood an effect (106.1); Ophidian Gaze
  after the action succeeded too (106.2); From a Sinking Ship read live,
  once a game (106.3); Funeral Wake by a locked vampire (106.4); Blight for
  the combat, no additional strike card (106.5); In Memory's counters as it
  enters, one use each action (106.6); Gift of Proteus' cards earmarked
  before its replacement (106.7); Nar-Sheptha's hand size and combat order,
  over Deep Song, reverting at once, FBI reading that order (106.8, 106.9,
  106.10, 106.11); Serpent's Numbing Kiss after combat, not dodged (106.12);
  Skaald's votes read live (106.13); Steely Tenacity taken back as its
  action ends (106.14); Suspension of Disbelief's surcharge on any minion
  card changing the bleed (106.15); Velvet Tongue's live bar (106.16);
  Weirding Stone's burn on a master only (106.17); Conniver on any pool lost
  (106.18); the printed vampires (106.19), Lisandro's two clans (106.20),
  the abilities (106.21); Vestgeir's plays from another's ash heap (106.22).
- Alabástrom: once per turn, any other ready Gargoyle (16.6); Flight read
  since 84.37.
- Valkyrie: "unless /Brunhilde/ is ready" — any ready Brunhilde in play, any
  Methuselah's; "Non-unique." — copies neither contest nor self-contest
  (several may be influenced) (58.5).
- The Medic: "during your turn" — once each of his Methuselah's turns; any
  Anarch they control, in torpor too, its blood capped at capacity (58.7,
  owner correcting "as often as he has the Edge").
- Mistress Fanchon: "a minion card" is any library card but a master or an
  event (60.3). The Beast: "action cards" are all the action card types —
  action, political action, ally, equipment and retainer cards (60.4).
- Veneficti: +1 stealth; not the target of a directed action of an ally or
  of a vampire of capacity 6 or less (read as offered); he steals a demon
  ally (Herald of Topheth, added for it), another Methuselah's, and burns
  any demon retainer (Charnas the Imp), his own Methuselah's undirected
  (D12) (115.2); his burn option per his printed clan, Baali — any of the
  pool's Baali is infernal (62.30).
- Marciana Giovanni: "during an action, you can lock her" — any action, her
  Methuselah's or another's; the non-Sabbat vampire chosen any
  Methuselah's, herself included (LSJ 20100527); locking her during her own
  attempt fails it (69.7); the chosen vampire burns once (79.2).
- Maris Streck: no "during": her +1 intercept to any blocking minion as
  often as she pays, locked too (79.3).
- Ambrosio Luis Monçada's tax on directed actions: 69.8 (§8.3).
- Zizi: "if /Viri/ is in your ready region"; Viri: "while /Zizi/ is in your
  ready region" — the controller's ready region; Rurik Rakoczy's "while
  /Ludmijla Rakoczy/ is ready" and Valkyrie's name no region: any
  Methuselah's (73.7).
- Petra Resonance: a vampire's cost is its capacity; the steal takes what
  the lowest has, up to 3 (an oust at 0) (71.9).
- Blood Brothers: Unwholesome Bond [SAN] for New Blood — one chosen
  uncontrolled Blood Brother with no printed circle (LSJ 20050927, ANK
  20211113), a mode of its own; [san]'s X counts any Methuselah's ready
  unlocked Blood Brothers of the circle at resolution (68.7). Sanguine
  Instruction: the target chosen first, then the Discipline — one the actor
  has at superior and the target not; a target with none of them is not
  offered; any Methuselah's vampire of the acting vampire's clan (68.8).
  Gestalt: all or nothing at resolution (a chosen Blood
  Brother unable to burn: no effect); [SAN]: the reacting vampire plays cards
  with the chosen ones' Discipline levels until the action ends (68.15).
  Shell Game: X = 0 a legal no-op; "you may unlock one of those" — offered
  after a successful action, one (two at [SAN]) of the locked ones, its
  player's pick (68.5). Hive Mind [san]'s "another ready Blood Brother of
  the same circle": any Methuselah's (68.14). Jerry and Redistribution:
  68.10 (§16.7).
- Vampires that print no text: Cameron, Hester Reed (63.16); Gunnar,
  Lillian, Robert Price (64.1); Delilah Easton, Isabel de Leon (65.3).
  Tatiana Romanov: +1 bleed (65.3).
- Adelino Da Silva: "an older vampire" is one of higher capacity than his
  (41.14).
- Repulsion: while a vampire bears one, none of its levels is playable by
  him; [pre]'s maneuver only to long range, once in the block's combat, any
  round. Palatial Estate: nothing on an ally host; in torpor too. Gear Up
  [nec]: not offered with an empty ash heap (D14). Divine Sign: the chosen
  minion is the action's target (D1), any minion. Dive into Madness: a third
  [DEM] not offered (74.11).
- Game of Malkav: each pick secret from every other seat until the last
  (kept outside the state; a viewer is told a number was chosen, not which);
  revealed, the gains and burns at once (76.14).
- Thadius Zho: any vampire, a torpid one too (Apolonia's precedent); a
  0-blood target a legal no-op (76.20).
- Winterlich: his changeling discount live with Mylan Horseed (77.32,
  revised by 89.24); his "as if he met the requirements": the pool's
  changelings require only a clan, Iara recruited as if Malkavian, at the
  recruit's clan check alone — no burn option (LSJ 20050225); through The
  Summoning and Piper too (LSJ 20100413), Petaniqua's likewise (115.3,
  125.160).
- Tupdog: a [vis]/[tha] card costs him 1 less blood as [vis] only, the mode
  played (PIB 20150924-2) (115.4).
- The Fourth Cycle burns every conviction card in play, any Methuselah's,
  with the Gehenna events, before the torpor (115.6). Blood Trade burns
  every boon in play ("Boon." on the type line: Life Boon, Major Boon) as
  it enters, and while in play a boon entering play is not played at all —
  Life Boon saves no one; Consanguineous Boon, never in play, still is (LSJ
  20040531-2) (115.7, the owner).
- Read as printed, by the default readings and their KRCG rulings: Aimery,
  Alex Camille (a threshold, 88.7), Bulscu (an action at another's
  equipment or location is directed, D12), Carna (torpor too), Claudio
  Severino, Dan Murdock, Dr. Julius Sutphen (Mithras G6's toll), Gold Pan
  Dan (once each turn after combat), Karif al Numair (any Methuselah's,
  toggled), Lazverinus, Martin Franckel (the bled Methuselah, read live),
  Mélusine d'Anjou (a younger vampire's pending attempt), Nehemiah (his
  [cel] modes only barred, LSJ 20050322-2), Paul Cordwood (stealth or
  intercept when needed), Recruitment Exercise, Spoils of War, Suhailah
  (read live), Taste of Death; twelve more whose text is their sect and
  title (77.33).
- Onaedo: +1 stealth during her diablerie actions while any Methuselah's
  Otieno is ready (D11, 73.7); Otieno in the pool since round 32 (78.5,
  corrected 2026-11-18, Batch 124: 124.156, 124.158).
- Earl, Old Neddacka, Bloodfeud, Denette Stensen, Frank Litzpar, Jephta
  Hester, Lana Butcher, Jackson Asher, Bituin: their sect, title (Bituin's
  Baron of Manila) and traits generated, nothing else to define (78.22).
- Printed stats of Blythe Candeleria, Kite, Rodolfo, Richard Tauber, Yazid
  Tamari (ADV: a standing bonus, not 79.1's once); Round 16's text-only
  vampires (80.2). Okulos: once in each Methuselah's turn, on any impulse,
  in torpor too (80.11).
- Round 17's cards, each read in its rules-qa item: Cold Aura not offered
  once the range is set (84.1); Waxen Poetica burned when dodged, kept when
  combat ends first (84.2); Botched Move against any played card (84.3);
  Alvusia's strength to any slave Gargoyle in any action, its bleed to one
  bleeding (84.4); Angelo's circle for the
  Blood Brother playing (84.5); Gianna (84.7); Raw Recruit, its Gargoyle a
  slave, its second action read live (84.9); Victor Pelletier (84.10);
  Filchware's Pawn Shop (84.11); Baldesar (84.12); Public Enemy and
  Retribution, "since your last turn" (84.13); Kestrelle Hayes, any target
  (84.14); Leadership Vacuum (84.15); Legion's fledgling (84.16);
  Spontaneous Power (84.17); Call the Wild Hunt (84.18); Increased Strength
  (84.19); Promise of 1528 (84.20); Provision of the Silsila (84.21); Hand
  Contract and Shakar (84.22); Guide and Mentor (84.23); Port Authority and
  Prophecies of Gehenna (84.24); the two Paths (84.25); Ruins of Villers
  Abbey (84.26); the combat cards (84.27); locations and costs (84.28);
  bleed modifiers (84.29); Black Sunrise, As the Crow, Dive Bomb (84.30);
  Crematorium, Morgue Hunting Ground, Giulia, Infamous Insurgent (84.31);
  printed vampire stats (84.32), unlocks (84.33), combat and actions
  (84.34); Tremere slaves (84.35); inert and text-only (84.36); Hesha's
  groups (84.38); Coordinate Attacks' filter (84.39); found while testing
  (84.40).
- Round 18's cards, each read in its rules-qa item: Helicopter locked
  however equipped, taken from another minion too (85.1); Julius burned once
  in torpor, its triggers fired (85.2); Antoinette DuChamp (85.3); Chandler,
  Christine, Navar (85.4); Eurayle (85.5); Fergus (85.6); Greensleeves with Humo
  (85.7); Smudge (85.8); text-only (85.9); The Admonitions' control passing
  (85.10); Communal Haven: Cathedral (85.11); Conflagration (85.12);
  Creation Rites (85.13); the Crusades (85.14); Dodge (85.15); Eternal
  Vigilance (85.16); Hatch the Viper (85.17); Helicopter's unlock (85.18);
  Hidden Lurker (85.19); Improvised Flamethrower's backfire (85.20);
  Leverage (85.21); Nosferatu Justicar (85.22); NSA Trio (85.23);
  Sacrificial Lamb (85.24); The Secret Library of Alexandria (85.25); Shanty
  Town Hunting Ground (85.26); Storage Annex (85.27; its card taken in hand
  still its owner's, 96.2); directed at another's minion (85.28); "your next
  discard phase" (85.29); Hatch put in play (85.30); found while testing
  (85.31, 85.33, 85.34).
- Round 20's cards, each read in its rules-qa item: Harvest Rites spent by
  a hunt at capacity too (89.1, 89.13); Quincy's two actions kept across
  turns while both stay in play (89.2); Chanjelin Ward's blood on any target,
  never an ally's (89.3), its burn to fail (89.4); Great Symposium's search
  and bank blood (89.5); Stone Travel [MYT]'s cancel, the action blocked
  (89.6); the blood-for-effect modes (89.7); a grapple card prints
  "Grapple." (89.8); Gremlins' melee weapons (89.9); Goblinism's haven put
  on instead of the hand, before the discard (89.10); Guarded Rubrics'
  Gehenna tax while the bearer is ready (89.11); Humanitas and Catacombs
  for the acting rescuer (89.12); Nocturn (89.14) and its [OBT] repeats at
  +1 blood each (89.15); Ravager's changelings (89.16); Song of Pan
  (89.17); Watchtower: Four Ride Forth (89.18); the Fee Stakes (89.19);
  Isanwayen (89.20); The Arcadian, Omme, Pherydima (89.21); Roderick's
  equip actions (89.22); text-only (89.23); Mylan Horseed a changeling:
  Winterlich's discount and Black Forest Base's burn live (89.24);
  Foresee's cancel offered as a cancel (89.25); "successfully hunts" at
  capacity (89.26).
- Heirs to the Blood readings: Harmony's no-op without a Choir; Visionquest's
  Spiritus level; the Paths of Harmony, Retribution and Service; Psalm of the
  Damned (Unleashing the Bestial Soul no longer bars powers); Capitalist's
  mandatory gain; Lord Ephraim's mill, "the card" any copy of the milled
  card in the ash heap as the action succeeds; Coroner's Contact
  (113.94, 113.153, 113.118, 113.124, 113.63, 113.24, 113.25, 113.72).
- Round 29's cards: Bounty's payouts (116.17); Can't Take it with You (116.23);
  High Museum of Art, Atlanta's +4 again on a contest won back (owner) (116.46,
  116.47); Hostile Takeover's open auction (owner) (116.49, 116.50);
  Instability, King's Rising (116.51); Malkavian Prank's wrong guess pays the
  number held (owner) (116.54, 116.55); Specialization (116.79); Victim of Habit
  (116.90); Soul Scan, Sixth Tradition (116.71); Arms Dealer (116.8); Dark
  Mirror of the Mind (116.30); Tomaine's "you prey" (116.127); Lynn Thompson
  (116.116); Brick Laying (116.18); Mouthpiece (116.60).
- Round 30's cards: Blithe Acceptance's standing stealth and combat-entry burn
  (121.11); Dream World's [PRE] action and live bonus (121.32); Fatuus Mastery's
  counters on Chimerstry costs (121.47); Gramle's name and its destinations,
  replaced as the action ends (121.58).
- Round 30's cards: Haqim's Law: Leadership's oldest ready Banu Haqim, anyone's
  (121.64); Truth of Blood's discard (121.165); Spell of Life's five copies
  picked by its user (121.148).
- Round 30's combat cards: The Khabar: Honor's contract read live, Shakar's
  chosen counting (121.79); Blood Trade's mask on a boon putting itself on a
  minion (121.13).
- Round 30's cards: Svadharma (121.152); the Trophies, no effect until awarded,
  No Questions' counters (121.163).
- Round 31's cards: Dominique Santo Paulo strikes harder against Nosferatu of
  either clan (122.54); Malkavian Game: ties replay for one more pool, unbounded
  (122.117); Nickolai learns a Discipline another ready vampire of his has
  superior (122.132); Pulse of the Canaille shows every other hand until the
  turn ends (122.145).
- Round 32's cards: Choir [MEL] and Harmony: per Choir its player controls,
  another's counting nothing (113.94) (124.41); Agru Kabera and Amavi +1
  bleed, Bupe Kuila and Dela Eden +1 intercept or strength, as printed, read
  live (124.1); Dolie, Hasani, Honorine Ateba: text-only, sect generated
  (124.66); pool claim GU-10: no action requiring Necromancy in the pool
  inflicts damage or burns blood, so Gualtiero Ghiberti's action branch is not
  built (124.269).
- Round 33's cards: Adrianne and Ankh-sen-Sutekh a standing +1 bleed (125.19);
  Angus and Bianca +1 strength, Basilia's aggravated hand strikes (125.27);
  Sebastian Marley +1 strength (125.188); Dylan's +1 strength (125.72); Eliott
  Sinclair +1 strength (125.75); Helena Casimir +1 bleed (125.99); Luccia
  Paciola and kin: standing bonuses (125.127); Rake's and Ransam's strength
  against a clan, antitribu excluded (125.173); Vardar Vardarian -1 strength
  against Ministry (125.236).
- Round 34's cards: Bryan Van Duesen and Calebos as printed (126.36); Marino
  Reymundo Vásquez +1 bleed (126.119).
- Round 35's cards: conditioned strength, read live: Cynthia Ingold and
  Dedefra against a Camarilla vampire (127.67), Chas Giovanni Tello against a
  titled vampire (127.60), Erinyi against a Gangrel antitribu (127.82),
  Marianna against a Giovanni (127.144); Hadrian Garrick's printed +1 strength
  (127.108); Kephamos +1 bleed (127.131).
- Round 36's combat cards: Arms of the Abyss [OBT]'s additional strike the
  round's limited one (128.5); Call the Lamprey a close strike, an ally's life
  as blood (128.9); Channeling the Beast and Growing Fury on a hand or melee
  weapon strike (128.10); Fade from View, Movement of the Mind, Open Grate and
  Quick Exit's ending presses only against a press to continue (128.12); Fire in
  the Blood [POT] growing each round (128.13); Nosferatu Putrescence on a
  Nosferatu combatant, by any Methuselah's minion (128.19); Shadow of the Wolf's
  +1 on its additional strike only (128.22); Weakness burns a Master: Discipline
  card named with the strike (128.24); Well-Aimed Car at long range after the
  first round (128.25); Walk through Arcadia's coin at play (128.33).
- Round 36's master and political cards: Convergence feeds an uncontrolled
  Pander (128.51); Goodnight, Sweet Prince any crypt, never an empty one
  (128.55); Letter from Vienna, Consanguineous Condemnation, Corruption's Purge
  and Snipe Hunt reach every Methuselah's vampires, torpid ones too (59.9)
  (128.58, 128.91, 128.92, 128.120); The Malkavian Seven Miseries (128.61);
  Nosferatu Hosting a look per master phase action (128.63); Out of Control once
  a game across the table (128.66); Code of Milan Suspended's holder fixed with
  the terms (LSJ 19980623) (128.90); Regaining the Upper Hand, Screw the
  Masquerade!, Tradition Upheld and Treaty of Tyre Enforced (128.100, 128.101,
  128.102, 128.103); Passion, Summon the Abyss and Wave of Insanity at the prey
  or an ally's controller, read as they resolve (128.111, 128.115, 128.119);
  Shadow Twin cannot damage Charnas the Imp from its employer (RTR 19941109)
  (128.114).
- Round 36's vampires: Aurora Van Brande's fixed 1R strike (128.125); Basil's +1
  strength to older opponents over the 1997 text (D34) (128.126); Blaise, Corine
  Marcón and Muriel Foucade +1 strength (128.127); Bronwen's dodge strike once a
  combat (128.128); Jacko's first-round additional strike outside the limit
  (128.137); March Halcyon calls no blood hunt at all (LSJ 20020715) (128.141).

## 16. Cards in play

Advanced rules §1.3.1 (locquipments), §1.12 (cards and counters on other
cards), §1.10 (burn and removal), §6.3 (control of a card in play).

### 16.1 Locations

- A location's text not saying "you control" lets any Methuselah's minion
  qualify (28.2, D11). "You can lock this card" is its controller's to use
  (46.3); an unaddressed bonus reaches anyone's minions (49.5).
- Locquipment (Living Manse) is a location in play: not stealable as
  equipment nor taken by the equip action, but stealable by cards that steal
  locations (17.4); moved in an ambiguous fashion, it goes on any minion
  of the new controller able to hold it, a torpid one too; none: burned
  (RTR 19960112; 39.4, 31.4, 88.9). A minion that cannot have equipment
  still takes one (The Beast through Vast Wealth, 94.4).
- Carfax Abbey: 7.4. Gurchon Hall: "the two oldest ready vampires you
  control" — oldest by capacity; a tie for either place its controller's
  pick; one already fed by a hunting ground this turn gains nothing and
  still counts as one of the two (69.1).
- Maabara: locked at any impulse, several cards may be on it; the burn is an
  action directed at its controller; cards on it go to the ash heap with it
  (71.12). The Erciyes Fragments: 60.19 (§7.1).
- Powerbase: Barranquilla: the ready Sabbat vampire chosen as it is played
  (none: not playable), its capacity read as it resolves; the unlock move
  once each unlock phase; the burn: any Methuselah's vampire, +1 stealth
  while the acting vampire is titled, read live; burned once no counter is
  left (62.25), as its controller passes in the unlock phase: Church of the
  Order of St. Blaise may add one first (LSJ 20050105-1; 111.53). Powerbase:
  Savannah (44.7). Powerbase: Madrid (52.7, 73.3). Powerbase: Munich
  (73.6). Powerbase: Los Angeles (28.12).
- Zaire River Ferry: "this Lasombra" — the bearer must be Lasombra for
  either ability (9.1); "a vampire can have only one haven": Secure Haven
  or the Ferry, one of them a minion, Goblinism's put-on too (70.20, 89.10).
- Monastery of Shadows (49.5, 50.4), Yawp Court (54.1), Heidelberg Castle
  (57.7), Wasserschloss Anif (28.6), Twilight Camp (34.7), Cappadocian Crypt
  (34.6), Alamut (34.5), Secure Haven (35.1), Cave of Apples (35.2),
  Fortschritt Library (71.16).
- Arcanum Chapterhouse, Alexandria: its controller's predator and prey each
  burn 1 pool per Hunting Ground they control in their own unlock phase,
  counted then; with two Methuselahs the one rival once (6.8); any minion
  may burn it, its controller's undirected (78.41).
- Gran Madre di Dio, Italy: equipment off play and as played, a location in
  play; a minion its controller's predator or prey puts in play out of the
  unlock phase locked, a vampire younger than its bearer 1 blood (owner)
  (80.41).
- Grotesque's location; Ensconced on a location, burned with it (113.17,
  113.84).
- New Management, Montecalme, Themistocles, Bomb at locations (116.63, 116.119,
  116.16); Kalila (116.113).
- Round 31's cards: Darvag burns any location, directed at its controller
  (122.47); Local 1111's blood action: a Sabbat holder, read live (122.110).
- Round 32's cards: Glutton costs its ash heap copies, locks any time to
  unlock a ready Ishtarri, a bloodless or unlocked one too (124.99); The
  Slaughterhouse on an empty library: offered, a legal no-op, not a search
  (D14) (124.212).
- Round 33's cards: Insurance Scam burns X locations picked as it resolves
  (125.109); Ruins of Charizel banks only the infernal trait's unlock pool
  (125.183).
- Round 34's cards: Unnatural Disaster any location, its own too, a locquipment
  included (126.191); The Spawning Pool's unpreventable damage in round 2 of
  the block's combat (126.177); Dominique gains a location's blood or pool cost
  less the standing reduction now (LSJ 20061207, LSJ 20091124) (126.67).
- Round 35's cards: Grand Temple of Set banks pool once a master phase, steals
  a vampire of the prey for good, torpid too (127.103); Heartblood of the
  Clan: one blood an action at 0 stealth (LSJ 19991004, LSJ 20000929), any
  Methuselah's Banu Haqim directed at its controller (127.110); Haunt [NEC]
  burns a location (127.109).
- Round 36's cards: Dominique (G2) burns a location whose vandal counters equal
  or exceed its cost, blood or pool, less a standing reduction now (Therbold
  Realty; 126.7), or reach 1 with no cost, while a Dominique is in play, torpid
  too; none once she is gone (owner, 2026-11-28) (128.130); Inveraray, Twisted
  Forest, Police Department, Dartmoor and Lyndhurst Estate (128.44, 128.74,
  128.67, 128.37, 128.79); Political Seizure and Powerbase: New York (128.68,
  128.69).
- Round 37's cards: Salt of Thoth on the location whose action it failed, its
  controller's, burned to fail another (129.15).

### 16.2 Hunting grounds

- "Gain blood from only one hunting ground each turn" is per vampire: two
  grounds may feed two vampires; the vampire is chosen as the ability
  resolves (6.5). A pick on a vampire at capacity is legal (no effect) and
  counts as its one hunting ground this turn (7.2). Likewise Blood Doll and
  Vessel may move 1 blood from pool onto a vampire at capacity, the excess
  draining immediately (130.3). Corporate Hunting Ground
  as the others (62.20). Once per phase per copy (6.6).
- Lady Scarlett does not take a hunting ground's blood for a Toreador
  (41.2). Neserian counts hunting grounds as locations (13.2).
- Institution Hunting Ground: the hunting-ground family (6.5) (80.17).
- Circulatory System Outlet feeds only a vampire with no blood (112.39).
- Vassily Taltos burns any Methuselah's hunting ground or Blood Doll, directed
  at its controller (121.170).
- Round 31's cards: Amusement Park Hunting Ground is a hunting ground, clan
  Brujah antitribu (122.5).
- Round 32's cards: Jungle Hunting Ground stores to 3 (the add at 3 a legal
  no-op) or moves all to a ready Laibon, its one hunting ground that turn
  (124.125); Palace Hunting Ground feeds only a Guruhi with blood (124.160);
  Port Hunting Ground: an Ishtarri to play, any vampire fed (124.174).
- Round 33's cards: Campground Hunting Ground as every ground (125.48);
  Kingston Penitentiary feeds another Methuselah's vampire for a pool
  (125.118); Threestar Cab Company's master-phase lock no action (125.208).
- Round 34's cards: Klaus van der Veken cancels each use of a prey's hunting
  ground, the use spent, from torpor too (owner, question 1) (126.107,
  126.108).

### 16.3 Equipment

- Bearer's traits read on the current bearer (D31; 9.1, 12.5).
- "When a minion equips with it, lock it" (Helicopter): the card comes
  locked however it is equipped, a search or a take from another minion
  included; put on rather than equipped (Alastor), not (85.1).
- Shilmulo Tarot: on equip it takes the top 2 cards (fewer if fewer there);
  its unlock-phase move is once per unlock phase per Tarot, whoever bears
  it; unique (11.2); stores its 2 cards when equipped from hand or by a
  search (LSJ 20090506); taken from another minion (moved, not played) it
  stores none (12.2); a non-Ravnos bearer: its Methuselah draws nothing
  from it, the unlock-phase move still applies (12.5).
- Black Market Cache: 0 to 3 non-unique equipment chosen one at a time as it
  resolves; "no cards on it, burn it" checked whenever empty — at once after
  a search finding none, and as its last card is drawn (11.3); replaced
  before its search, so its replacement is never one of the cards put on it
  (12.4).
- Learjet: "a card this minion played as an acting minion" is the action
  card and any card the bearer plays while acting in the action, its combats'
  cards and a card canceled in the action included, not a canceled action
  card; the extra draw offered after the normal replacement is drawn (LSJ
  20050224-4), and with a delayed replacement when that one comes due (PIB
  20110718); a vehicle (63.10); 73.1, 73.2 (§19.2).
- The Signet of King Saul (59.15); Anachronism (64.2); Enhanced Coagulant
  (38.4); weapons (§12.13); Kaymakli Fragment (71.23); Monocle of Clarity:
  its question changes no game state, the equip action alone (68.11).
- Unique equipment: §18.1. Equipping: §11.3.
- Eye of Hazimel: the rush fizzles once the Eye left the actor (RTR
  19960221); superior Potence and Chimerstry and the combat-card discount
  are a vampire's only (D16), Ghede's added; not moved or stolen while its
  bearer is ready (Heidelberg Castle, Redistribution, Confiscation, an equip
  from it); burned, 5 unpreventable environmental damage on its bearer; in
  its controller's unlock phase, 1 pool or the Eye (78.42).
- Seal of Veddartha: equipped by any vampire, its bleed only above capacity
  5 (LSJ 20030607); a counter each unlock phase up to 4, whatever the
  Disciplines (LSJ 20070320-2), each a level (dom, dom, for, for); all
  cleared as another minion takes it (80.32).
- Delivery Truck's equip is the Truck's action under the card's requirements
  (ANK 20180817); Nod's moves chosen for each equipment, then made,
  requirements not re-checked, "only one" read against the cards placed
  (111.23).
- Vial of Zapathasura's Vitae: a Ravnos bearer's only, never moved, its burn
  sending the bearer to torpor (112.56).
- Amulet of Temporal Perception: once each turn per copy, a second copy entering
  after the first a second use (ANK 20230316); Journal of Hrorsh's counters;
  Shaal Fragment's hand size; Foldable Machine Gun (113.46, 113.103, 113.137,
  113.89).
- Agate Talisman's "only one" a vampire's (116.3); Veneficorum Artum Sanguis and
  Winchester Mansion (116.89).
- Mokolé Blood searched on any equip, never when put in play (Alastor: burned at
  once) or moved; only a Ministry bearer plays from it, read live; its cards
  burned with it (121.100). Karavalanisha Vrana's "this Ravnos" the current
  bearer (121.78).
- Round 31's cards: Bauble puts a searched equipment on another minion, idles
  its vampire (122.13); Enchanted Marionette's bleed and stealth: standing, its
  clan's holder only (122.58).
- Round 32's cards: Kiss of Lachesis: put on from any ash heap, inferior,
  another's heap free (LSJ 20100204) (124.131).
- Round 35's cards: Baleful Doll's burn offered for nothing once its chosen
  vampire is gone (LSJ 20011105) (127.45); Darius Styx puts, not equips; one
  he cannot hold burned free to its owner's ash heap (TOM 19950407) (127.71);
  Reg Driscoll never moves the Eye of Hazimel nor a location (127.178).
- Round 36's cards: Arcanum Investigator burns an equipment, never a locquipment
  in play; The Bruisers a location, a locquipment included (LSJ 20080114)
  (128.34); Tara, The Hollow One burns a Ravnos's equipment for its cost in
  blood (128.85); Reliquary: Shango Remains chooses its Banu Haqim as it enters
  play (128.82).

### 16.4 Cards on minions

- A card on a minion leaves play with it: burned with it, burned as it is
  removed from the game, whoever owns it (rulebook "Burn"; 27.4, 33.5) —
  an ally Permanent Vacation removes has all its cards burned, nothing
  keyed to a burn firing (50.6); face down with it in banishment (5.7);
  moved with a stolen minion (minion cards), staying their player's (master
  cards) (31.5). Advanced rules §1.12.1.
- Who controls it: §3.9 (7.5, 38.4).
- Readings of put-on cards: Charisma "put this card on a ready vampire":
  any Methuselah's (33.3); Phantasmagoria: any minion (32.5); Terrifying
  Visage: any ready Cathari vampire, its path icon needing a ready Cathari
  vampire of its player's (53.7); Ephor: any Methuselah's Ventrue of
  capacity ≥ 8 (read at play; it stays if the capacity drops, but the action
  then needs it); its +1 vote is no title (59.13); Society of Leopold (59.3);
  Vampiric Disease (59.4); Contagion: the card itself goes on the vampire,
  remembering its level; each other Methuselah burns 1 pool as a mandatory
  effect of their unlock phase while the vampire is ready (read as it
  resolves) (62.19); Legendary Vampire: "entered your ready region during
  your last influence phase" — entered play between the end of the player's
  last minion phase and the end of their last influence phase (moved out of
  the uncontrolled region, or put in play then) (71.3); Under My Skin
  (60.12); Condemnation: Mute [dai] (60.14).
- Moving a card between minions: Fear of Mekhet (49.4); Society of Leopold's
  move action (59.3); Luciano Carvalho (41.7).
- Corporal Reservoir: on any Methuselah's Black Hand vampire (D11), the card
  its player's (7.5), used by the vampire's controller (ANK 20210309-3):
  locked to prevent 1 damage in combat or to gain a blood, in torpor too
  (D25); it unlocks only for a blood in its vampire's unlock phase (78.36).
- Shadowed Eyes, Decompose, Minor Curse, Greater Curse on a minion, the card its
  host's controller's (113.138, 113.78, 113.111, 113.92).
- Shattered Mirror on the acting minion, Eyes of the Beast on its vampire
  (116.78, 116.36); Anima Gathering's bearer (116.5).
- Fata Amria, Scorpion's Touch and Unholy Penance put themselves on the struck
  minion, a second played but not put on (121.45, 121.136, 121.167).
- Round 31's cards: Blood of the Sabbat: +1 blood after each successful directed
  action (122.20).
- Round 32's cards: Armor of Terra: [vis]/[VIS] on any acting Gargoyle, slave
  or not; [tha] on a slave Gargoyle, torpid too (124.16); Enforcer's +1
  strength to an Osebo bearer read live (124.76); Steal the Mind's intercept
  to the minion that played it against the bearer, standing, copies adding
  (124.221); Creeping Infection goes on the opposing minion as the strike
  lands, prevented too, not dodged (122.214); its block bar for one action;
  [THN]'s bleed read live (124.55); Tracker's Mark: +1 intercept for its
  Salubri antitribu against the bearer, a rush at a Tremere or Baali bearer;
  the bearer burns it as a +1 stealth action (124.234); Withering goes on the
  minion its strike lands on, its -1 until its controller's next discard
  phase; [THN] bars every card played with a Discipline (124.255).
- Round 33's cards: Callirus burns any card on him, never an effect-only
  stand-in (21.1) (125.47); Consignment to Duat drains its bearer each unlock,
  burned as its actor enters combat (125.55); Mind of a Killer [DEM] locks
  after any burn (owner) (125.141, 125.142).
- Round 35's cards: Madman's Quill: Dementation vampires +1 bleed against the
  attached minion's controller, one per prey, a play bar read live (127.142);
  the Condemnations: Betrayed's blood toll bars an ally's bleed (89.3),
  Doomed's pool among the "if blocked" effects, Languid bars both presses
  (127.63).

### 16.5 "Put this card on …"

- The card itself enters play, out of the ash heap it went to as it
  resolved — never an effect-only stand-in; the general rule for every card,
  present and future, whose text puts the card itself on a minion or in
  play (47.1, generalizing 46.4, revising 21.1). Touch of Oblivion [obl] and
  Sculpt the Flesh (on the opposing minion, if the strike lands), Disarm (on
  the opposing vampire), Pass Through Shadow [OBL] (after combat), Dogged
  Pursuit [ANI] (if the vampire does not block), Melange [AUS] (on the
  acting minion, if the vampire blocks), Fever Pitch (53.5), Pillars Fall
  (54.3), Focus the Blood (63.7), Contagion (62.19), Inner Essence (68.12).
  Burned — counters run out, a cost paid with it — it goes back to the ash
  heap; its effects unchanged (47.1). Pass Through Shadow's burn for +1
  stealth sends it back there (46.4).
- A card with an effect lingering after it resolved, not put in play, goes
  to the ash heap as it resolves; the lingering effect applies regardless
  (21.1, as revised: only action cards wait in limbo until successful or
  blocked).
- Patagia: on the acting Nosferatu, one each; a maneuver each combat; flight
  once each combat, its own vampire's (ANK 20221021), read since 84.37
  (80.24). Praxis Seizure: York: on the calling vampire if still in play
  (80.26).
- The card itself put on: The Black Beast, Spirit Claws, Darkness Within,
  Morphean Blow, Safe Passage [OBE], Ensconced (113.51, 113.143, 113.76,
  113.113, 113.131, 113.84).
- Round 31's cards: Darksight goes on a blocked acting minion: -1 bleed against
  you (122.46); Martial Ritus arms a younger Sabbat vampire until an unlock
  phase (122.120); Vendetta marks a minion that bled you for 3 or more
  (122.203).
- Round 33's cards: Permanency [chi] returns the latest [chi] modifier of the
  action; [CHI] on this action's [chi] card, sent to hand instead of burned
  (125.158, 125.159); Mercy for Seth goes on if its strike lands, prevented
  too (125.137).

### 16.6 Master cards on minions

- A master card on a minion stays controlled by the player who played it:
  it contests that player's copies; it is removed when that player is
  ousted (7.5); on a stolen vampire it stays its player's (31.5). A card on a
  removed vampire is burned to its owner's ash heap (7.5). Anathema's ruling
  (PIB 20121028: the card stays when its player is ousted) disagrees (§23).
- A master card's offer to the vampire it is on goes to that vampire's
  controller (ANK 20210309-3; 69.15's Flames of Insurrection, the offer to
  the Anarch's controller).
- Agent of Power: a chosen Discipline at superior and +1 capacity, burned in the
  discard phase; Maleficia and Striga on an infernal vampire, no capacity;
  Obtenebration and Thaumaturgy (113.44, 113.108).
- Chimerstry, Necromancy, Quietus, Serpentis as Obtenebration and Thaumaturgy:
  any Methuselah's vampire, +1 level and +1 capacity (121.23).
- Round 31's cards: Dauntain moves a master Discipline card, never onto a
  superior vampire (122.48); Talons of the Dead aggravates hand strikes and
  tolls directed actions (122.191).
- Round 32's cards: Ancestor Spirit's +1 bleed and +1 vote in its Laibon's own
  referendums, only while the bearer is Laibon (D31) (124.9); Lazarene
  Inquisitor's 'up to 2' chosen at resolution among what the target has, 0 not
  offered (124.132); New in Town: any entry stamped in an influence phase
  since the player's last turn, a put in play too (124.150).
- Round 33's cards: The Treatment reads its prince at each unlock (125.212);
  Basir gains after his own master Discipline card's capacity (125.32); Jayne
  Jonestown's moved Society of Leopold (125.112).
- Trophies: no effect until moved to a vampire, then controlled by its
  bearer's controller (an exception to D5); an unawarded trophy moved onto a
  Red List diablerist is 'placed' (Trophy: Wealth's counters, Trophy:
  Progeny's vampire, Trophy: Clan Respect's clan); Trophy: Hunting Ground
  counts for Poacher's Hunting Ground unawarded; Trophy: Domain, Discipline,
  Retainers, Safe Passage as their text (125.213, 125.214, 125.215, 125.216,
  125.217, 125.218, 125.219, 125.220, 125.221).
- Round 34's cards: Remover's granted action locks any card in play, directed
  at its controller (126.156).
- Round 36's cards: Tragic Love Affair moves once in its Toreador's controller's
  master phase, its new host not locked (49.4) (128.72); Aggressive Tactics,
  Artistically Inept, Bestial Visage, Gangrel Atavism, Detection, Infamous
  Warlock, Malkavian Derangements, Obsession, Oath of Loyalty and Unacceptable
  Appearance on minions (128.46, 128.47, 128.48, 128.53, 128.57, 128.59, 128.60,
  128.65, 128.64, 128.75).

### 16.7 Counters on cards; moving them

- Counters spent as a cost are spent as the cost is paid (36.1); several
  burned at once (35.2). Dreams of the Sphinx's third lock: its effect
  lands, then the card burns at 3 counters (7.7).
- Split the Veil's ally is chosen when the last counter burns, among wraith
  or zombie allies in the player's ash heap; none there: the card burns
  anyway (32.11).
- Camarilla Threat: each copy in play adds its pool; paid as the card is
  discarded, a last pool ousting its Methuselah (70.5).
- Jerry ("move any amount of blood from the Blood Brothers in the Chicago
  Circle to any other Blood Brothers in this circle") and Redistribution
  ("among the Blood Brothers in this circle"): its controller's Blood
  Brothers only; one move at a time — x blood between two of them (the
  source, the destination, then the amount), once for a given source and
  destination, or (Redistribution) any number of equipment, one at a time —
  each move a separate part of the effect: Slake the Thirst answers one move;
  Jerry once each master phase (68.10, owner 2026-10-12).
- Trap and Conquer the Beast (59.17), Waiting Game (71.10), Augury of Doom
  (54.2), Powerbase: Barranquilla (62.25), Illusory Resources (63.14),
  Wormwood (40.7), Twilight Camp (34.7).
- Investment cards (generated label): Alan Sovereign's added counter; his ADV
  payment and [MERGED] move; Wall Street Night's action; an investment emptied
  burns at once by its own text (121.1, 121.171). Swiss Cut's blood its
  counters, its own play adding none (owner) (121.153, 121.154).
- Round 31's cards: Powerbase: Mexico City pays a blood each unlock, raided by
  Sabbat (122.144); Ventrue Investment holds a blood per Ventrue antitribu its
  player controls (122.204).
- Round 34's cards: Powerbase: Washington, D.C. one of two abilities each
  unlock phase, X from 0 (126.148); Protracted and Short-Term Investment pay
  per master phase action (126.151).
- Round 35's cards: Grasp the Ghostly's pathos counters shown (127.104);
  Ambrosius's pathos counters wane in the retainer's controller's unlock phase
  (127.34).
- Round 36's cards: vandal counters are a kind of their own
  (`CardInPlay::vandal`), not a card's counters; Goth Band may move them
  (128.130, 128.42).

### 16.8 The burn option

- The burn option (rulebook, advanced): usable in any Methuselah's unlock
  phase; "a minion who meets the requirements" = a controlled minion of the
  card's clan if named, with one of its Disciplines if any (pool: Sight
  Beyond Sight): ready for an action card, a reaction and every other type
  (LSJ 20091203), in torpor too for an action modifier, playable on his own
  leave-torpor action (LSJ 20091204, ANK 20240610: Council of Seraphim, The
  Red Question, High Orun; Dusk Work, Unholy Radiance) (33.8, owner
  2026-11-11). Veneficti's per his printed clan (62.30).
- One such discard per unlock phase; not usable while one meets the
  requirement, a unique copy in play no bar (LSJ 20100203-2); the
  rulebook's "or is not a legal target" is a torpid minion where the
  requirement is ready, never the card's targets: Chanjelin Ward on each of
  its player's vampires stays in hand (owner, 90.6).
- The burn option reads a card's printed trait requirement (a Seraph, an
  infernal vampire, an unmerged advanced vampire; a master card's ready
  Seraph, 33.8): Legacy, Unleash Hell's Fury, Veneficti, Tattoo Signal and
  Watchtower: Four Ride Forth are burnable only without a ready minion
  meeting it (78.31).
- The Red Question: its non-titled non-Anarch requirement read as a trait;
  a torpid such vampire bars it too, as for any action modifier (LSJ
  20091204) (104.8).
- The burn option with every vampire of the level in torpor (Barrenness, Evil
  Eye, Minor Curse, Strix: no action modifier); unique has no bearing on it
  (Code of Samiel, Command Performance, Draeven) (113.49, 113.69, 113.70).
- Round 32's cards: Riddle Phantastique's lock a substitution of the unlock,
  for half the actor's capacity fixed at resolution (124.192); Lazarene
  Inquisitor, Paris Opera House, Regenerative Blood: burn options, a copy in
  play no bar (LSJ 20100203-2) (124.132); The burn option reads a minion's own
  clan: a plays-as vampire (Lisandro, Lady Scarlett, Abraham Mellon, Gem,
  Philip) never bars it (LSJ 20050225) (124.135); A card requiring a Laibon
  with three or more Aye or Orun is barred only by a Laibon with the count,
  torpid too (ANK 20240610): High Aye, High Orun, Neebi, Unholy Radiance,
  Supernatural Resistance, Dusk Work, Riddle Phantastique (124.68); the burn
  option reads a minion's own clan, never a plays-as clan (Lisandro Giovanni
  and a Samedi master, LSJ 20050225) (124.264); a card requiring "a Laibon
  with three or more Aye" (or Orun) is burnable unless its player controls
  such a Laibon, any other Laibon no bar (ANK 20240610) (124.265).
- Round 34's cards: Deep Cover Agent's burn option only with no ready Seraph,
  torpid ones not counting (LSJ 20091203, ANK 20240610) (126.62).

## 17. Control and ownership

Advanced rules §6.1 (owner and controller), §6.2 (taking control of
minions), §6.3 (of a card in play), §6.4 (leaving and re-entering play).

### 17.1 Owner, controller, where cards go

- §3.9. Burned cards to their owner's ash heap (7.5, 31.5, 31.6); a
  vampire burned under someone else's control (temporary included, Puppet
  Master [DOM]) goes to its owner's ash heap (31.6).
- Cards stored on another Methuselah's card stay their owner's (60.19); the
  holder's controller ousted, another Methuselah's card stored on it goes to
  its owner's ash heap — as another's card on a removed minion does — not
  out of every zone (67.1).
- Advanced rules §6.1.2: control decides what an oust removes.
- Round 35's cards: a card of another's returning to a hand goes to its
  owner's hand: Agaitas's face-up cards (127.28).

### 17.2 Taking control of minions

- Puppet Master [DOM]: its "during your next minion phase, burn this card
  to … take control" is mandatory, any point of that phase, which cannot end
  before it is done (27.1); its target may be one's own (undirected, no-op)
  (27.2). Ayelea: "give you control of a Tremere antitribu until the end of
  your next turn as a Ⓓ action" — another Methuselah's, as it is (locked, in
  torpor); "your next turn" is the one after the turn the action resolves
  in: the vampire returns at its end, as Puppet Master's (69.3). Chameleon:
  "who entered play since your last minion phase" — since the end of the
  player's previous minion phase, entries of the current minion phase
  counting; X is the target's capacity, paid in blood; the target ready or
  in torpor (70.3).
- Stealing mid-action: a stolen blocker's attempt fails without barring it;
  a stolen combatant's combat ends after the damage still pending resolves
  (27.3, LSJ 20020618).
- Return: a temporarily controlled minion that cannot return (its Methuselah
  ousted) is removed from the game (ANK 20181110); every card on it is burned,
  its owner's too (27.4). Advanced rules §6.4.1 was fixed to agree with §6.2.4:
  removed when it should return to an ousted Methuselah; only a return that can
  no longer occur (Parmenides) leaves it with the current controller (28.13).
- Taking control of a unique vampire whose copy one already controls: by
  choice (any take of control, a two-player contested copy too) not offered;
  forced, the incoming copy burns (advanced rules §1.13.1), two Parmenides in
  one turn excepted: the hold breaks, the owner chooses which burns (corrected
  2026-11-20, Batch 127: 127.160) (58.19).
- Graverobbing's steal: 31.5 (§11.5).
- Form of Corruption: "anew" — the prey did not hold the Edge before; the
  counter optional; the steal in its controller's master phase, no master
  phase action, a vampire of the current prey's, in torpor too, with no more
  blood than the counters (0 counters, a 0-blood vampire: literal); for good
  (76.13).
- Juniper: an ally of her controller's predator or prey, chosen as the
  action is announced, directed at its controller, re-checked at resolution
  (D13); a permanent steal, as Xipe Totec's (78.4).
- Malkavian Dementia: a ready Malkavian of another Methuselah until its
  taker's next unlock phase, back as it begins, before any unlock (ANK
  20200629-2), whatever its clan by then (ANK 20221208-2), as it is (LSJ
  20010119); removed if the Methuselah it returns to was ousted (ANK
  20181110), its taker's cards on it burned (owner, 2026-09-06) (78.43).
- A control change waits, as an oust does, for its loser's answer (The
  Diamond Thunderbolt), its costs and bids paid first (LSJ 20040518); a
  temporary control's end is no change; a steal for good goes through it;
  two at once wait in turn, each asked of its own loser (111.5). The
  Thunderbolt played as a vampire is about to enter combat gives the blood
  only, the combat going on: confirmed by the owner (111.6).
- The Ailing Spirit [OBE] takes another Methuselah's minion until the turn ends
  (113.45); Houngan moved to another's Samedi stays its player's (open,
  113.99).
- Alex Wilkins stolen for good (116.96); Miguel Cordovera borrowed (116.118);
  Hostile Takeover (116.49).
- Temptation's temporary steal, from torpor too (121.162); Revelation of
  Ecstasy's steal for good, its requirements ignored (121.130).
- Lorenzo Detuono and Pentweret take the opposing minion for good, after the
  round's damage, the combat over (LSJ 20020618) (121.87, 121.114); an imbued's
  cost its starting life, a token ally's 0 (121.114).
- Round 31's cards: The Art of Love borrows another Methuselah's ally until the
  turn ends (122.7); Drusilla Euphemia takes another Methuselah's ready Ventrue
  until turn's end (122.57); Kai Simmons stolen by another Methuselah's titled
  Sabbat vampire's referendum (122.93); Mary Johnson stolen by an older Presence
  vampire (122.122).
- Round 32's cards: Legend of the Leopard: its steal for good, requirements
  ignored (TOM 19960226-1) (124.134); Reindoctrination takes a younger
  Gargoyle for good, enslaved to the actor's clan, out of torpor without a
  rescue (124.188); Spirit Marionette [OBE]'s minion bleeds before any other
  non-mandatory action of the taker's, its bleed ordered with the must-hunt
  hunts, control back as the next action ends, any minion's (owner)
  (124.218), removed from the game if its Methuselah was ousted (124.216);
  Transfusion's third counter of a player takes the minion for
  good, requirements ignored (124.236).
- Round 33's cards: Benedict Giovanni stolen by an older Giovanni, Feo Ramos's
  shape (78.8) (125.34); Sonja Blue taken by the predator from torpor, into
  their ready region (owner) (125.198); Uriah Winter defects for good
  (125.231).
- Round 34's cards: Olga Triminov taken for good by another Methuselah's Black
  Hand vampire, the pool paid at resolution (126.140).
- A contest taking a minion out of play breaks any temporary control of it,
  face down to its permanent controller (advanced rules §6.4.1, RTR 20000501,
  LSJ 20030305); a two-player or title contest not; a forced self-contest
  still burns the incoming copy (58.19) but for a copy whose Methuselah's
  other copy the taker holds temporarily: that Methuselah chooses which burns
  (owner, 2026-11-20) (127.22).
- Round 35's cards: Puppeteer borrows another's ally or vampire of capacity 4
  or less until the turn ends, torpid too (127.169); Parmenides to the
  predator as he enters, before any contest, back at his owner's unlock
  (127.159); two Parmenides in one turn: the hold breaks, the owner burns one
  (owner, LSJ 2003) (127.160).

### 17.3 Taking control of cards in play

- Requirements are not checked (17.4, 31.4; advanced rules §6.3.1); the
  card's placement: a locquipment on a minion of the new controller able
  to hold it, a torpid one too, else burned (31.4, 39.4, 88.9); equipment changes host,
  controller follows, owner stays (17.4).
- Disputed Territory's location (39.4), Dominate Kine [DOM] (31.4),
  Confiscation (51.3), Fast Hands (70.11).
- Absorb the Mind's and Clockwerx's moved cards follow their new host's
  controller (113.43, 113.68); Threading the Path's "played by another" is the
  card's owner (113.149).
- Tutu the Doubly Evil One's steal of a torpid vampire's equipment is a move,
  checking only "can hold" (121.166).
- Round 32's cards: Shadow of Taint moves another Methuselah's card off the
  player's minion, a move keeping its controller, mode and counters, the
  destination chosen as played (124.205).
- Round 33's cards: a stolen master Discipline card goes under the Methuselah
  of the vampire that took it (advanced rules §6.3.3; Ethan Locke, Absorb the
  Mind [MYT]) (125.18, 125.77); Shepherd's Innocence takes an ally requiring
  Animalism (PIB 20121028) (125.192).
- Round 34's cards: Brothers Grimm taken by another Methuselah for a master
  phase action and a master card discarded, kept by its controller's master
  discard, the counters staying (126.35).
- Round 35's cards: Lure of the Serpent steals a retainer or ally whatever its
  requirements (TOM 19960226-1) (127.141); a card changing hands re-chooses
  what it chose, Tomb of Rameses III in the new controller's region (127.7).
- Round 36's cards: Malkavian Time Auction: the player's card, a vampire with
  its cards, to the highest other bidder, requirements unchecked, the two
  highest paying (128.62); Shackles of Enkidu follow their user's controller,
  then stay with the last one (128.84).

## 18. Contests, uniqueness, titles

Advanced rules §1.13 (contests), §5.8 (titles).

### 18.1 Uniqueness, self-contest

- No self-contest: a unique card cannot be played while a copy is in play
  under the same Methuselah — including while that copy is contested (out of
  play, but still contesting incoming copies). It also bars a search from
  placing such a unique (7.1, 11.2, 12.3). Anarch Convert moved out beside a
  copy in play must use his ability (no voluntary self-contest, 57.9). Not
  titles: one Methuselah's two claimants contest (3.1, §18.3).
- Unique cards on record: Shilmulo Tarot (11.2), Ravnos Cache (36.3),
  Camarilla Conclave (51.2), Enkil Cog (50.1), Zaire River Ferry (70.20). Not
  unique: Ashur Tablets — copies never contest, every copy in play counts;
  "only one … each turn" counts any Methuselah's play, a canceled one
  included; the third copy is checked as a copy enters play (44.10, owner
  correction). Created vampires and "Non-unique." vampires (41.5, 58.5).
- Jimmy Dunn: a second Jimmy entering play (influenced, or by any effect)
  burns every other Jimmy in play, any Methuselah's, before any contest
  (60.9); during an action, a burn by the rule, not by the acting minion
  (94.6).
- Spirit Claws: its "Unique." contests the action version across Methuselahs,
  its combat versions nothing (113.143).
- Arcane Appraiser burns only a copy coming under its controller (owner)
  (116.6).
- The Eternal Mask [SER] and Blessed Resilience never raise a unique vampire
  whose copy their player controls; another's copy is contested (121.38).
- Powerbase: Zürich and every "take this card" ability are not offered to a
  Methuselah controlling another copy (121.119).
- Round 33's cards: Sonja Blue: no self-contest (57.9, owner); contested by
  another, the copy in play removed (125.196, 125.197).
- Round 34's cards: Powerbase: Berlin's steal referendum never into a
  self-contest (121.119) (126.147).
- Round 35's cards: Illusions of the Kindred's vampire contests nothing, Jimmy
  Dunn not burned (127.116).

### 18.2 Contested cards

- A contested card's continuous effects are suspended, not ended (a
  contested Guardian Angel gives no intercept or prevention); they resume if
  the contest resolves in its favor (7.3). A contested vampire's bonuses do
  not apply (13.2, 58.1); a contested torpid vampire stays in torpor (3.1). A
  contested location is out of play and cannot be chosen (39.4). A
  contested Elder Library's hand size ends (8.2). A contested vampire keeps
  its blood above capacity until it returns (108.1).
- The cards on a contested vampire are out of play with it, as a set-aside
  vampire's (advanced rules §1.13.3, §6.4.1): no rider, layer or ability of
  theirs applies (Baltimore Purge, Laptop Computer); a unique one among them
  leaves its own contest until they return, unlocked, with the vampire;
  yielded, it burns with them, none of their burn riders firing (Soul Gem
  of Etrius) (83.1).
- Contest upkeep in the unlock phase is mandatory, ordered freely (7.8).
- Descent into Darkness's vampire out of play: a contested vampire cannot
  act, so never plays it contested (owner); its title's contest and its
  cards' left until it returns (LSJ 20080816), a rival left alone
  uncontested; a copy entering meanwhile is no rival (advanced rules
  §1.13.3), Jimmy Dunn's burn not reaching it; back, it and its cards enter
  their contests again, its remembered title too; still its controller's for
  "controls a copy" (LSJ 20040526); not unlocked in the unlock phase, its
  blood not drained, its cards out of play (owner, confirmed) (78.54).
- Agent of Power contested still gives its trifle; Fanfare for Elysium [MEL]
  contests another's copy (113.44, 113.88).
- Round 32's cards: Clio's Kiss [dom] reads any contested card, a title none;
  [TEM] the rival's yield (124.45); Clio's Kiss [TEM], the vampire turned face
  up unlocked at once; a contested copy contested no title: the yield makes
  none, another vampire in play holding it contests it (owner) (124.46);
  Olugbenga pays a vampire's contest in pool or in blood from the contested
  vampire or himself; contested himself, his text is suspended (7.3) (124.155).
- Round 33's cards: Betrayer is nullified while its in-play vampire is
  contested, its player's yielded copy ending nothing (125.35, 125.37);
  Democritus adds 1 pool to each rival's card contest, never a title's; a
  payment short not offered (125.62).
- Round 35's cards: Horrid Reality's weapon contests nothing either way
  (127.112).
- Round 36's cards: Political Seizure contests one location copy as if the same
  card; on its yield the seizer takes it face up, unlocked, its targets
  re-chosen, an oust included; the Seizure yielded gives nothing (128.68);
  Praxis Solomon chooses one yielder per contested card, a title never one, a
  card with no live rival none (open for the Rules Director) (128.99); Thanks
  for the Donation's prey pays its player's contest cost, a short prey ousted
  and the card yielded (128.116).

### 18.3 Title contests

- Two vampires under one Methuselah do contest a title (the same-controller
  exemption covers cards only) (3.1).
- Saulot's Guiding Wisdom ("Unique archetype. Title."): the unique card
  contests first (paid in pool), so the title does not; while contested its
  vampire has no title from it (face down, neither copy's title claimed). A
  non-unique title card (Toreador Justicar) contests as its title, paid in
  blood (19.1).
- Rafael de Corazon: each title rival of his yields in its controller's
  unlock phase (no pay option); Rafael himself pays or yields as usual
  (62.8). Ephor's action strips a contested title (59.13).
- Round 34's cards: Wilhelm Waldburg's +1 blood on each rival's contest upkeep,
  in torpor too (126.204).
- Round 36's cards: a merge whose title changes into a unique title another
  vampire claims enters its contest; otherwise the title becomes effective at
  once (128.2); Blood Siege's, the Crusades' and the Praxis Seizures' city
  titles contested by any title to the city (128.89, 128.93, 128.97, 128.98).

### 18.4 Titles

- What a title is, "titled": §3.15. A title card replaces a printed title for
  good: a prince given Toreador Justicar loses Cape Town for the rest of the
  game; once the card is gone he is untitled (19.2).
- Valerius's steal: the prince loses the title (its card, if any, is
  burned); Valerius gets the title with no card, losing any title he held; a
  baron of the same city would contest it (19.6).
- Patsy: the Edge no longer its caller's controller's by resolution, nothing
  happens (no title removed, no pool burned); the title of a card
  representing it burns the card (58.11); Inside Dirt's action likewise
  (77.13). Osebo Kholo's move is a standing condition, the oldest ready
  untitled Laibon Osebo taking the card as the game settles, a tie picked by
  its controller (77.1). "n votes (titled)" is a title of
  its own, removable like any (58.3).
- Karl Schrekt meets a justicar requirement (59.14, §4.4).
- Advanced rules §5.8.2 (off-sect and off-clan titles), §5.8.3 (how
  requirements read titles).
- Calebros: the steal is offered to another Methuselah's older Camarilla
  vampire (older: capacity, strictly), read again at resolution against the
  actor; directed at his controller; Calebros cannot block it, his
  controller's other minions can; the stealer's own title is replaced (one
  title); a torpid Calebros may be the target (76.4).
- Tegyrius, Vizier: his "2 votes (titled)" a generated title, kept through a
  sect change (LSJ 20010714); +2 votes while a ready Victoria Ash is in his
  controller's ready region; no votes in torpor (D25) (78.7).
- Praxis Seizure: York: the unique Camarilla title Prince of York (80.26).
- A named Camarilla title (Karsh's Imperator) is a unique title by its name
  (111.19). Jezebelle's "referendum to declare a prince" one whose passing
  grants a prince's title (111.48).
- Addison Payne as a prince for his cards only; Mel's city titles prince, baron,
  archbishop (owner); Respected Representative's primogen, no contest; Thomas
  Arturo's titled target, in torpor too; Backroom Deal's primogens (112.2,
  112.21, 112.53, 112.27, 112.35).
- City titles are prince, baron and archbishop for Papillon too (113.117).
- Brujah, Tremere and Ventrue Justicar (116.19); Persona Non Grata's bar on
  non-Anarch titles (116.67); Praxis Seizures (116.70); Scourge is no title
  (116.75); Will of the Council (116.92).
- Jamal's and Lady Constancia's personal titles, Izhim's Black Hand, kept
  through a sect change (121.71, 121.70).
- Monty Coven's title after he burns a titled vampire: Taking the Skin: Minion's
  moments, the title read as it burned, a burned priscus worth no votes so
  bishop only (90.8), one per burn moment (121.101). Personal titles kept
  through a sect change (Luna Giovanni, Marcia Felicia Licinia, Shemti) (121.90,
  121.93, 121.144).
- Round 31's cards: Bloodbath: +2 blood, +1 vote while its vampire is untitled
  (122.21); A city's Crusade makes its Sabbat caller that city's archbishop
  (122.41); Excommunication strips a ready archbishop's title for good (122.63).
- Round 32's cards: Overseer: magaji is not unique, never contested (rulebook)
  (124.159); Akunanse, Guruhi and Ishtarri Kholo are Osebo Kholo's title for
  their clan, moving as his (124.5).
- Round 33's cards: Gangrel Justicar on an effective Camarilla Gangrel, the
  exact clan (125.83); Praxis Seizure's +1 capacity while the title is held
  effectively (125.167); Inquisition strips a bishop's title after its damage
  (125.108); Rastacourere on a titled vampire (125.175); Lena Rowe takes no
  title, a title card on her not played, a cardless one a legal no-op (116.67)
  (125.122).
- Round 34's cards: Command of the Harpies takes the effective prince title,
  its title card burned (19.6), not played with no ready prince (126.52);
  Crusades Barcelona, Brussels, Miami and Praxis Seizures Boston, Cleveland,
  Dallas, Seattle as Istanbul's and York's, distinct cities not contesting
  (126.58, 126.149); Of Noble Blood on another's vampire directed (ANK
  20190606) (126.139).
- Round 35's cards: votes kept through a sect change: Ezmerelda, Kephamos,
  Ambrogino Giovanni, Amisa, Augustus Giovanni, Aziz, Nehsi, Regina Giovanni,
  Sutekh, Synesios, Thetmes, Ur-Shulgi (LSJ 20010714) (127.86, 127.131,
  127.33, 127.157, 127.179); Kemintiri's own 3 votes, not a justicar's
  (127.130).
- Round 36's cards: a lost title burns its card (Blood Siege's prince, Wrath's
  justicar, 19.6) (128.89, 128.104); a Praxis Seizure's clan capacity follows
  the effective title (128.97).
- Round 37's cards: Crusade: Aragon on any Methuselah's Sabbat Lucita in play
  instead of its caller, her merged title the same (129.6).

### 18.5 The two-player variant

- A game dealt with 2 seats plays VEKN's two-player variant
  (`Format::TwoPlayer`); one brought down to 2 by ousts, and a test
  fixture, keep the rulebook's (91.1).
- A contested unique crypt card (a vampire, an imbued) stays in play and
  is used as normal: it acts, blocks and votes, its text, title and cards
  apply (91.2, 91.5). Its upkeep: 1 pool in each of its controller's
  unlock phases, ordered among the other dues, or yielded and burned with
  its cards and counters; the contest ends once every rival has yielded
  (91.3). A unique library card contests by the rulebook, face down
  (91.4).
- Two contested copies' title is not contested; a different vampire's
  claim of it is, by the rulebook (91.6).
- Transfers: 3 in the first player's first influence phase, 4 in every
  other (91.7).
- Its decks: a library of 40 to 60 cards, each on VEKN's list of allowed
  cards (`data/two-player.json`), a vampire in its V5 printing only;
  VEKN's suggested lists are the decks a 2-seat game is offered (91.8).

## 19. Replacement, hand, draws, searches, stored cards

Advanced rules §1.9 (replacement), §6.8 (hand, draw and discard).

### 19.1 Replacement

- What counts as a replacement: §3.22 (8.3). With an empty library no card is
  replaced (8.3, 9.4). A card leaving the hand is replaced at once — a cost
  discard (Aksinya Daclau's master card, 59.16; Giotto Verducci's card,
  71.18), Richard de Worde's discard (16.3) — unless a card delays it
  (below).
- Delayed replacements: Mirror Walk's "do not replace until your next
  discard phase" played in one's own minion phase is replaced as that turn's
  discard phase begins (8.4); Liquidation likewise; it needs 7 library cards
  as it is played (62.22); The Unmasking as its controller's next turn's
  discard phase begins (62.29); Lam Into until after combat, replaced as the
  combat ends (57.4); Read the Winds after the action (64.9). Blood Weakens:
  the cards held are those played during the action; an action card played
  using a Discipline is not replaced as played either — it waits for the
  action's end (LSJ 20080809, Gear Up); "until a Methuselah's hand is empty":
  when the next held card is played, an empty hand draws it and those held
  before (40.4). The Meddling of Semsith: "does not replace cards during any
  Methuselah's minion phase" — the replacements are held and drawn as that
  minion phase ends (or the turn ends early), counting against the hand size
  meanwhile (ANK 20180318); the card leaving play mid-phase (burned, or its
  player ousted: LSJ 20021008) releases them at once, unless another copy
  still holds them (70.4, 88.8).
- Replacement order around searches and draws: Black Market Cache replaced
  before its search (12.4); Victor Donaldson offered once the canceled card is
  replaced (59.12); Fleshforge Chamber (37.1); Pack Alpha's retainer replaced
  as if played from hand (22.2).
- Skidmark: every card his controller plays while he acts, the action card
  announcing it and his modifiers included, is replaced at the action's end,
  after its combats and after-resolution window (Bum's Rush's delay, LSJ
  20001120); a card with its own delay keeps it (78.18).
- Held replacements: Minor Curse (until the action ends, or the discard phase);
  Development keeps its research option on a held draw; Slag sees every
  replacement, a draw alternative's too (113.111, 113.80, 113.35).
- Lady Constancia's replacement from the ash heap: picked freely after the
  random discard, not offered with none there, chosen against Visit from the
  Capuchin's (121.84).
- Round 31's cards: Cracking the Wall's loser discards the whole hand, replaced
  (122.40); Cull the Herd discards ally and retainer cards, replaced unseen
  (122.43); Lupine Assault: every Methuselah discards five and draws up
  (122.116).
- Round 32's cards: Pandora's Whisper is held from its declaration to its
  player's next unlock phase, replaced before cards unlock; its [myt] others
  draw 2 or none before its player draws 5 (124.162); Roll is taken back by
  its still-ready minion as Steely Tenacity, else drawn for; beside the
  Capuchin its player chooses (106.14) (124.196).
- Round 33's cards: Deal with the Devil discards the hand, then draws up
  (125.61).
- Round 35's cards: a card another's effect takes from a hand is replaced at
  once: Darius Styx, Sleight of Hand's discards (127.71, 127.194); Feline
  Saboteur discards, burns four, then replaces (127.88); Agaitas replaces a
  played card from his prey's library, face up, at once; extra draws his own;
  any delay none (127.28).

### 19.2 Extra draws and draw alternatives

- Draw alternatives (Shilmulo Tarot, Black Market Cache): each card drawn
  from the library (replacement, draw-up, Heart of Nizchetus) may instead be
  taken from the stored cards, a choice per card; with Visit from the
  Capuchin, one treatment per replacement (ANK 20200905); an empty library
  means no draw, so no stored card either (9.4). With the Capuchin and a
  stocked draw alternative, each replacement is the Capuchin counter or a
  stored card — not the library top (12.1, ANK 20200905). Visit from the
  Capuchin: 8.3.
- Heart of Nizchetus: the number (up to 3) picked before drawing, capped by
  the library's size; the cards drawn at once (each a draw-alternative
  choice), no discard-down in between; then that same number goes to the
  bottom (11.1), in the order the player chooses (9.5).
- Blackhorse Tanner: any library draw of his controller's — a replacement, a
  draw-up, a card's draw —, each card drawn offered until the use is spent,
  once in each Methuselah's turn, from torpor too; the card goes under the
  library and the new card drawn is not offered again; not offered with no
  other card in the library (62.12).
- Learjet's extra draw comes with every delayed replacement of a card the
  bearer played as the acting minion, whatever releases it (PIB 20110718
  generalized): at the next unlock phase (Old Friends), at the next discard
  phase (Mirror Walk), as Blood Weakens' held replacements are drawn when the
  hand empties, at the end of the action; a replacement The Meddling of
  Semsith holds again brings its extra draw at the minion phase's end with
  it; the draw is keyed to the replacement, so it is offered even if Learjet
  or its bearer left play meanwhile (73.1). The action card its bearer plays
  brings it too: not canceled, it begins its action at once and is replaced
  in it, before the as-announced window; canceled, no action began and none
  comes (73.2, the Rules Director through the owner, 2026-11-02). Read: a
  Steely Tenacity taken back brings none, nothing drawn (73.2).
- Infernal Pursuit (63.11, §12.15). Constant Revolution (LSJ 20090618): the
  random cards go all at once ("no replace" = not one at a time, capped by
  hand size, the rest from pool), then the hand is drawn back up (7.10).
- Katherine Stoddard: once during her controller's turn, ready (locked
  allowed): a card printing Auspex discarded from hand, then a draw up to
  hand size (78.15).
- Round 31's cards: Count Vladimir draws again after replacing a combat card
  (122.37).
- Round 32's cards: Hourglass of the Mind: [tem] draws what the library holds
  (LSJ 20060620) (124.111); Yseult draws an extra card after a Melpominee
  card's replacement (124.257).
- Round 34's cards: Distraction [cel] draws what the library holds (LSJ
  20060620) (126.64).

### 19.3 Hand size

- When a hand-size bonus ends (Dreams of the Sphinx's +2 at end of turn —
  not during the discard phase, LSJ 20100812; an Elder Library becoming
  contested), the hand is discarded down at once (8.2, rulebook "Drawing
  Cards"); a draw-up after a hand-size increase is not a replacement (8.3).
  Fotini Katsikaris's "+1 hand size until your next discard phase" ends as
  that phase begins, the cards over discarded at once (53.4). Ennoia's
  Theater: the hand-size lock untimed, any Methuselah's turn, "this turn";
  one lock a turn for either use (44.2). Benjamin Rose (58.15), Juliet Parr
  (60.2), Unmada (62.15), Rage of Apedemak (54.8).
- Discards: Delaying Tactics' discard-down is immediate (5.5); Josef von
  Bauren's Methuselah draws back up (71.8).
- A hand over size waits for no pending choice but a draw's own (rulebook
  "Drawing Cards"): Flurry of Action's draw is discarded down before Curse
  of Nitocris's pick (78.51).
- Luana do Lago's +1, Rey's and Tereza Rossi's strength: printed, live (112.30).
- Nitidas' +1 hand size until the turn ends (113.30).
- Round 31's cards: Hand Intervention lowers a chosen Methuselah's hand size
  (122.72); Servius widens each hand by its big ready vampires (122.171).
- Round 32's cards: Hourglass of the Mind [TEM]'s hand size only while its
  vampire is ready, read live (124.111); Wise Spider's +1 hand size while its
  bearer is a ready Akunanse, read live (124.254); Nangila Were: +1 hand size
  while ready (124.148).
- Round 33's cards: Cassandra's +1 hand size while ready (125.51); merged
  Dancin' Dana's hand size while a combatant (125.59).
- Round 34's cards: Chronicle of the Lost Tribe's +1 hand size follows its
  controller, the old one discarding down at once (TOM 19951212) (126.49);
  Henri Lavenant's +1 hand size in combat, Dancin' Dana's (125.59) (126.89);
  Aristotle de Laurent widens every hand while ready (126.26); Christanius
  Lionel's +1 hand size while ready (126.48); Weeping Stone's +1 hand size
  suspended while contested (126.203); Jan Pieterzoon's -1 hand size on every
  Methuselah while ready, merged Independent (126.98).
- Round 35's cards: High Priest Angra Mainyu shrinks his prey's hand while
  ready (127.111); Kanimana Belghazi +1 hand size per research counter while
  ready (127.129).
- Round 36's cards: Aggressive Tactics: -1 per copy on the chosen Methuselah,
  discarded down at once (128.46); Shango Remains: +2 until the end of the turn,
  once each turn per copy (128.82).

### 19.4 Searches and stored cards

- A search finds what qualifies, may find nothing; the library (or crypt) is
  shuffled after, found or not (17.1, 28.1, 59.12, 62.13, 71.16). It is not
  offered with that zone empty, nothing to search (78.20, 80.9): every library
  search, every crypt-to-uncontrolled search (a crypt-top draw is none:
  Clotho's Gift [obf] draws from an empty crypt, LSJ 20060620, 124.47),
  Great Symposium (its blood distributed all the same) and the Mithraeum
  excepted (122.213). Sakhar: any equipment, equippable or not; Dominica: a
  master card labeled archetype; revealed to hand or none found; hand size not
  checked then (17.1). Fortschritt Library: "only one … per game" anyone's
  (71.16).
- Searches that equip: 9.3, 38.5 (§11.3); they do not offer a unique already
  in play under the Methuselah (12.3).
- Stored cards: Shilmulo Tarot (11.2, 12.2, 12.5), Black Market Cache (11.3,
  12.4), Maabara (71.12), The Erciyes Fragments (60.19).
- Open hands: SchreckNET until that action ends (58.14); Harold Tanner for
  the combat (71.17).
- Light Intensifying Goggles: an aim card the bearer used, canceled too,
  stored if its player says so, asked each time (`may_store_aim`) (owner);
  played by the bearer only, as if from hand, then removed from the game; no
  "do not replace" (LSJ 20081126); burned with the goggles (LSJ 20021128)
  (80.42). Nefertiti (ADV): her search finds an Aabbt Kindred, in the pool
  since round 35, or nothing (corrected 2026-11-20, Batch 127: 127.26,
  127.156), the crypt shuffled; not with an empty crypt (78.20) (80.9).
- The Holds store a card of a kind from that Methuselah's ash heap, the
  Hold's player choosing, not played with none there (60.17), Cold Amber's
  named as announced, burned with the Hold (LSJ 20021128) (111.12, 111.13).
  Delivery Truck's stored card face down, shown (111.23); Magazine's ammo
  (111.17).
- St. Patrick's Cathedral: the bottom move chosen after the reorder (112.55).
- Research's area, Development's draw from it, Blessing of the Beast's stored
  cards, Evil Jensen's and Coroner's Contact's crypt searches, Scarlet Lore's
  top card, Lord Ephraim's mill (113.127, 113.80, 113.53, 113.14, 113.72,
  113.132, 113.24).
- Al's Army Apparatus, Arms Dealer, Scrounging and The Summoning (116.4, 116.8,
  116.76).
- Porphyrion's optional search, declined with no shuffle, before any contest;
  Seterpenre's four masters put from hand, ash heap or library, the hand
  replaced at once (121.117, 121.139).
- Round 31's cards: Hukros stashes a card each unlock phase, played only by him
  (122.80); Inconnu Tutelage trades four transfers and a vampire for any card
  (122.83); Recruitment moves a searched vampire to the uncontrolled region, not
  with an empty crypt (122.157); Shadow Court Satyr stores a combat card, uses
  it once each combat (122.173); Sibyl's Tongue costs a blood per copy in the
  ash heap, fetches a named card (122.177); Spirit Summoning Chamber burns a
  Tremere antitribu's blood to search a sorcery card (122.182).
- Round 32's cards: Clotho's Gift [obf] draws from an empty crypt, a draw and
  no search (LSJ 20060620) (124.47); Persistent Echo stores a Melpominee card
  earmarked as declared, picked as it resolves (Gift of Proteus's 106.7),
  played by its controller's vampires as if from hand, basic, cancelable as
  played (124.168); Echo of Harmonies [MEL] stores the political card on its
  vampire, played as if from hand (124.72); Massassi's Honor stores the acting
  Osebo's cards of the action, the action card from the ash heap, played by
  the chosen Osebo as if from hand, burned with it at the action's end
  (124.142).
- Round 33's cards: Deviki Prasanta's card from library or ash heap, the
  library shuffled (125.63).
- A standing look ('while ready, look at the top card of your crypt /
  library': Grendel the Worm-Eaten, Tusk) is no option: the controller sees
  the top card while it holds, read live, never stored, other seats seeing it
  hidden; a newly seen top bars an undo (122.80's precedent) (125.11, 125.92,
  125.227).
- A stored card's use plays no card (122.173 extended): a card an equipment or
  ally lets its bearer use "as if from hand" (Inscription, Shadow Court Satyr)
  opens no as-played window but the used card's own cancel, writes no "played"
  records and no D26 count (LSJ 20031203: "It is not a card play."; ANK
  20180627-1); Inscription's used card then goes to its owner's ash heap
  (126.10, 126.96).
- Round 34's cards: Bindusara puts a library card in play paying its pool cost,
  standing reductions applied, no as-played window, a unique in play not
  offered (126.30); Inscription stores a [tha] card earmarked as declared, paid
  by the actor (126.96).
- Round 35's cards: The Stranger Among Us searches a vampire printing
  "Scarce.", the search may fail (127.200); Summon Soul's 0 to 2 cards picked
  at resolution (127.202); Summon the Serpent: a Serpentis vampire, none found
  a shuffle (127.203); Ivan Krenyenko's unlock-phase equipment search,
  shuffled (127.122); Thomas Steed's melee weapon search, unrevealed
  (127.213); Zahir's Contract search (127.234); Husamettin's Discipline master
  from his library only (127.115); Gaspare Giovanni's ash heap vampire to the
  crypt's top (127.98).
- Round 37's cards: Inceptor's three cards searched from hand, ash heap and
  library as it resolves, three while any; copies played as if with the
  Discipline, one requirement a play, the cards they bring in too (129.9).

## 20. Events and Gehenna

Rulebook "Event Cards"; advanced rules §6.8.2.

- An event takes any discard phase action, ordinary or not (an ordinary one
  spent first keeps Powerbase: Los Angeles's open); one event per discard
  phase whatever the actions left; each event once a game across the table
  (a second copy anywhere is never offered) (40.1).
- Thirst's "did not hunt": §3.1 (40.2, LSJ 20050727). Nightmares upon
  Nightmares (40.3). Blood Weakens (40.4). The Uncoiling's random burn: due in
  its controller's discard phase, mandatory, orderable against the phase's
  other effects (40.5). Torpid Blood (40.6). Wormwood (40.7). Recalled to the
  Founder (40.8). FBI Special Affairs Division (40.9). Absimiliard's Army's
  ghoul is put in play (not recruited) and may act the turn it enters; the
  card stays its controller's (removed from the game from their library)
  (40.10). Rise of the Nephtali: the Liaison action has no stealth of its
  own; "younger" = lower capacity (40.11).
- Dragonbound (57.5), Scourge of the Enochians (57.6), The Meddling of
  Semsith (70.4), Antediluvian Awakening (70.9), Kaymakli Nightmares
  (70.10), Waiting Game: a counter as a non-Anarch vampire's action is
  announced, any Methuselah's — an action card canceled as it is played is no
  action (ANK 20210124); "during your unlock phase" its controller's; "each
  anarch", "each ally" every Methuselah's, each anarch's controller choosing;
  an ally at 0 life burns (71.10).
- Karen Suadela's Gehenna immunity (58.10, §4.6). Lilith's Blessing is
  banned (since 2013) and not in the pool (57.8).
- "If you play a Gehenna card" and "after any Methuselah plays a Gehenna
  event" fire as the card resolves into play, the controller's own card too
  (111.1); a canceled one fires them too (owner, 111.2); a vampire's printed
  rider is its effect, caused by it (Afifa's prey's pool, 125.247). Gehenna
  cards in play counted live (Beckett, Mukhtar Bey's "five" as five or more,
  Emergency Powers, Alia, Becoming of Ennoia's others' total; 111.3). Emergency
  Preparations' cancel and unlock (111.4). Veil of Darkness: a vampire's
  first card requiring a Discipline each turn voided by a revealed master,
  still played, applied before any cancel; not an ally's (111.11).
- Hunger Moon's counters; The Rising withholds a gain without the Edge or a VP,
  waits for the prey ousted; Research (113.100, 113.128, 113.127).
- Round 32's cards: Al-Muntaquim unlocks after any Gehenna event played, a
  canceled one too (111.2) (124.6); Demdemeh, once each unlock phase while a
  Gehenna event is in play; the ally outlives the event (124.60).
- Round 33's cards: Dr. Marisa Fletcher, CDC's counters each unlock (125.71);
  Not to Be cancels an event (125.150).

## 21. Pool, ousting, victory points

Advanced rules §6.5 (pool, the Edge and ousting).

### 21.1 Ousting

- A Methuselah at 0 pool or below is ousted; a cost may oust its payer (D3).
  Paying one's last pool to vote ousts and casts nothing (33.2); to cancel
  a card as it is played, the card is canceled (True Love's Face, Golconda;
  101.3, revising 18.2): polled no more, the game over with one left; to
  give another's minion intercept (KRCG News Radio), ousted with the card
  before it is given (101.3), Life Boon played right before the oust
  (45.1). A torpor ousting the active Methuselah inside a play ousts at
  once, the turn passing (101.2).
- An oust happens as the pool reaches 0, part of the effect that ran it out:
  nothing is played in between but a card with an oust window, right before it:
  Life Boon, Extremis Boon (played by the Methuselah being ousted) (ANK
  20220210; owner, 2026-11-11; corrected 2026-11-20, Batch 126: 126.4, 126.74):
  each holder in turn, clockwise from the active Methuselah, never the active
  one (out-of-turn), nor one ousted by the same effect; one pass over the
  holders; those saved leave the batch and the rest are ousted together, as one
  simultaneous oust; a Methuselah may save any Methuselah of the batch (45.1).
  Life Boon's pool is chosen as it is played (its terms): at least what keeps
  the Methuselah in — what they owe below 0, plus 1 — and at most the Boon
  player's pool less 1: giving never ousts the Boon player (45.2). The pool
  moves as the Boon resolves (a gift, not a cost: no reduction); canceled as
  played, the out-of-turn master phase action is spent and the next holder may
  still save them (45.3).
- The Boon is the first thing asked once a pool has run out, ahead of
  any choice left pending; declined, the oust applies before anything
  else is asked or played — on their own turn, the turn passes then; a
  combatant's Methuselah ousted ends the combat at once (45.4). The engine
  still applies the rest of the effect in flight first, no decision in it
  (118.4). The pool a Methuselah is below 0 by is kept until the oust
  applies: what they owe is what a Boon must make good (45.8, RTR
  19970630).
- Pools running out one after the other (separate triggers, §5.3) are
  ousted one after the other: each oust's victory point and 6 pool paid
  before the next pool is judged, the Boon asked for the first alone
  (118.1). One effect burning several pools at once stays one simultaneous
  oust (118.3, 69.10).
- A bleed whose target is ousted before it resolves: the oust first, then
  the bleed fizzles (24.1, §10.1), the Boon declined before it (88.2).
- A bleed ousting the active Methuselah: the turn passes with the action
  (58.20). Simultaneous pool losses in one batch: Poison Pill (69.10).
- The Black Throne by its controller's oust (33.7). An ousted Methuselah's
  cards: master cards on others' minions removed (7.5); temporarily
  controlled minions removed (27.4, 28.13); corruption counters stay (25.1);
  stored cards to their owners (67.1). Aelswith and Terrifying Visage's
  blocker oust (53.1).
- Brinksmanship: the forced attempt is the rulebook withdrawal, announced
  for the Methuselah; broken at their next unlock phase, they are ousted
  (111.8); any withdrawal kept, a voluntary one too, ousts the card's
  player: confirmed by the owner (111.9).
- Shatter the Gate's counters outlast their giver's oust and may oust (113.139).
- First Tradition short of 2 pool ousts (116.37).
- Round 32's cards: Political Flux's amount replaces the 6 pool of the next
  oust paying a predator (124.172), every predator a simultaneous oust pays
  (owner; LSJ 20010612) (124.173).
- An action's cost paid at resolution and its effect are one event (rulebook
  6.2.3; PIB 2013 vekn-50461): a last pool paid for it (a surcharge: Lorrie
  Dunsirn's, Ambrosio's, Alia's, San Nicolás's; an action card's or ability's
  own pool cost) ousts its payer once the effect is applied, with any
  Methuselah that effect ousts, in one batch (no 6 pool to the payer), a pool
  the effect gains counting first; an effect entering a combat or calling a
  referendum or blood hunt comes after the oust, so not; a political card's
  printed cost ousts before its referendum; a 3/ fizzle's payment ousts at
  once; the held oust is released on every resolution path, never dropped
  with its action, an oust by the action's own pool checks being that one
  (125.12, 125.125; revises 45.1, 69.8).
- Round 34's cards: Extremis Boon, played by the Methuselah being ousted in the
  oust's decision point; an auction clockwise from their left, +1 raises, a
  pass final, the high bidder paying (owner, question 7); no bid ousts (126.74,
  126.75).

### 21.2 Victory points, game end

- A simultaneous oust of every remaining Methuselah is legal. Every
  Methuselah in play at that moment scores the VP for their ousted prey,
  ousted themselves or not; the 6 pool goes only to a non-ousted predator.
  Game win = ≥ 2 VP and strictly more than any other, ousted or not; draws
  are legal (two at 2 VP; four or five all at 1 VP) (6.9; the tournament
  rules' win condition). A withdrawal scores half a VP (tournament rules)
  (90.9).
- Withdrawal: offered in the unlock phase of a Methuselah whose library is
  empty and whose hand (the cards counted against the hand size) was
  under it as the turn began (95.3); kept until their next turn begins —
  no pool lost or spent, a gain never repairing it; no blood a vampire of
  theirs loses or spends; no minion of theirs entering combat — they leave
  the game then, that turn unplayed (95.4). An ally's or imbued's life is
  not blood (95.2); a minion leaving play with blood loses none (95.1). No
  oust: nothing for the predator, no prey-ousted nor "until a Methuselah
  is ousted" effect; the half VP gained as any VP, a Life Boon's included
  (95.5).
- Life Boon's VP: the Boon player gains every VP the Methuselah saved gains
  — a prey's oust, being the last one standing, the half point at the time
  limit (tournament rules) — the oldest Boon first, each until it has given 1
  VP (then burned); "until you are being ousted": the Boon player gains
  nothing from the oust that takes them out — neither the VP for ousting
  them nor the last-one-standing VP, both the saved Methuselah's (45.5). A
  Methuselah saved by a Boon still scores for a prey ousted by the same
  effect (the VP to the Boon player, LSJ 20021029) and gains the 6 pool
  (45.7).
- "If you would get the Edge, it is burned instead" (Leverage): a
  successful bleed then leaves no one the Edge (85.21).
- "Your prey" after an oust is the new prey (32.4, 62.6); "a bleed against
  your prey" that ousted them still was (61.2).
- Lutz von Hohenzollern (62.6), Life Boon's steal (45.6).
- Gambit Accepted's victory point lost an effect, its end-of-game point
  counted toward the game win (amber); a withdrawal gives the predator its
  point too (RTR 20040501) (111.33).
- Round 34's cards: Lextalionis's "received a victory point" a whole point
  since the caller's last turn, halves summed (owner, question 11; 109.11); its
  locks skip the next normal unlock (126.113, 126.114).

### 21.3 The Edge

- The Edge's pool is a normal unlock effect, optional, usable any time in
  the unlock phase (7.7, 7.8). A bleed of 0 or a fizzled bleed takes no Edge
  (24.4, 24.1). Its vote is a Methuselah's own vote (1.1, 19.4); Eat the
  Rich doubles it (70.6). Patsy (58.11), Keith Moody (62.10).
- Curse of Nitocris: put in play under any chosen Methuselah, its player
  included (D11); its controller burns 1 pool each unlock phase; each time a
  Methuselah who did not hold the Edge gets it (LSJ 19971006), its
  controller passes it to any Methuselah, itself included (78.49).
- Off Kilter: the Edge gotten anew, or burned for 1 more pool, under The Rising
  burned first (113.115).
- King's Rising and Instability read the Edge (116.51).
- Enticement: the Edge lost during the action, no pool burned, the bleed bar
  stands (121.36).
- Powerbase: Zürich's "while you have the Edge" read as declared and at
  resolution (121.119).
- Round 31's cards: Isouda de Blaise burns the Edge to unlock (122.88); Urraca
  bleeds one more while her controller has the Edge (122.200); Using the
  Advantage locks for a pool in the unlock phase with the Edge (122.201).
- Round 32's cards: Sennadurek unlocks and looks whenever a Methuselah loses
  the Edge outside his controller's turn, every loss through one funnel
  (124.201); an ousted holder's loss counted (red, 124.202).
- Round 33's cards: Esteem's Edge (125.76); pool 'from the Edge' is the unlock
  phase's Edge pool only, never pool from burning the Edge (LSJ 19980526);
  Heather may bank it on herself, at capacity too, the excess draining
  (125.97); Jazz Wentworth takes an uncontrolled Edge, not offered while one
  holds it (125.113); Tereza Rostas steals the Edge, still got when burned
  mid-action (90.7, now reachable) (125.206).
- Round 34's cards: Soldat and Victoria burn the Edge only while holding it
  (PIB 20130306); Soldat's maneuver to a Black Hand combatant, out of the
  combat too (126.175, 126.195).
- Round 35's cards: Edge Vitiation [SER] gives its player the Edge their
  predator would get, the acting Methuselah ordering it after Leverage
  (advanced rules §2.4) (127.78); Sargon's Edge optional (KRCG's text stale)
  (127.183); High Priest Angra Mainyu burns the Edge for stealth, Enticement's
  bleeds still barred (LSJ 20100527) (127.111).

## 22. Engine modeling (see docs/engine.md)

rules-qa items, or parts of them, that record how the engine models play
rather than a rule; listed so the index reaches them. The rule half of a
mixed item is stated in its section.

- Offer pruning, not rules (each repeat or offer is legal): a failed
  attempt is not offered again while nothing changed, nor swapped back
  after a change of blocker (48.6: "an engine reading, not a rule"), and
  a blocker is not changed while its attempt meets the stealth (114.2); an
  ability whose only effect unlocks its own unlocked minion is not offered
  (48.7, an exception to D14 — advanced rules §5.2.4 holds the unlock
  legal). A block attempt is offered whether or not it can reach the
  stealth (73.8); the host hides one that cannot with the opportunities
  off — an intercept card in hand or drawable (48.5), stealth an ability in
  play can still take off (66.2), counting as reach.
- Vocabulary of the window primitives: block attempt pending vs blocked
  before resolution, the as-played cancel sub-window (2.3); strike riders and
  DESIGN §4.4 (2.5); the window-matrix generator's readings of "when …
  attempts to block", "when this vampire burns a minion", "with an optional
  maneuver each combat", type tags read in a fixed order (64.11).
- Enforcement fixes: "once each turn" on an in-play ability enforced across
  the turn (62.32; the rule is D32); bugs seen while testing (63.17: Baltimore
  Purge's conditional stealth, Focus the Blood's discount, Renewed Vigor's
  overflow); a latent bug surfaced by a fixture reshuffle (67.1, the rule
  stated in §17.1).
- Optional offers an agent may take unasked, never worse than declining:
  Fever Pitch's put-on (53.5), Cursed Abattoir's counter (55.6).
- Scoping: Lilith's Blessing banned and removed (57.8); Monocle of Clarity's
  question changes no state (68.11); New Blood's circle first left unmodeled
  (67.6, superseded by 68.1); bare traits with no card reading them yet (Red
  List on Ossian until Batch 125, 64.6; Flight until 84.37); "no tenant"
  clauses (Elysium, 44.7; no mage ally, 41.8, superseded by 62.31; no zombie
  retainer until round 35, 55.6 (corrected 2026-11-20, Batch 127: Zombie,
  127.235); no ammo card, 64.10); implementation order of a vampire's text
  (13.1).
- Bundles KRCG types "Precon" that are card packs (Secrets of New York, Noites
  Brasileiras) give no precon deck (112.1).
- Hidden data on a card in play: a choice its text keeps from the other
  Methuselahs (Betrayer's chosen vampire) is seen by its player only
  (`Modifier::ChosenHidden`, the legal view cleared for every other seat, the
  host telling no effect naming it); what the rules make public (the
  Methuselah named) stays public and is what every legality reads (125.4,
  125.36).
- Round 37: the deck check reads the rules' sizes, a crypt of 12 or more with
  no maximum, a library of 60 to 90 (rulebook "Deck construction"; tournament
  rules 6.2): its cap of 40 was the engine's (129.18).

## 23. Contradictions between sources

Each disagreement found between rules-qa, the KRCG rulings (ledger), the
advanced rules and the rulebook, with the reading the digest follows.
"Settled" = the owner ruled knowingly; "open" = a question for a new
rules-qa batch.

### 23.1 The owner over a KRCG ruling (settled)

- **K2** CrimethInc.: 62.21 (owner, 2026-10-11) — a recruit, employ or equip
  of a card requiring an Anarch is an action requiring one — over ANK
  20180817, LSJ 20100303, LSJ 20100725 ("requirements apply but do not count
  as requirements for the action") and advanced rules §3.7.4.1, §1.6.3. They
  agree only on a card another card fetches in the action. Confirmed
  (owner, 2026-11-11), with 41.12 (Keegan, "Mother" Anja Giovanni) alike:
  the groups G00131, G00132, G00140 settle the fetched case only.
- **K4** Parijat's toll on a canceled card: 18.1 follows ANK 20260317, which
  supersedes ANK 20260216 (Eagle's Sight example); ledger rows `n/a`. 42.8
  with it: a forced attempt is offered only while its toll is payable.
  Confirmed (owner, 2026-11-11).
- **K45** Camarilla Vitae Slave: 76.24 (owner, 2026-10-16) — the chosen
  Discipline lasts until its controller's next master phase, as printed —
  over LSJ 19970224 ("until his controller's next unlock phase"); the
  ledger row is test-backed by the owner's reading, its "burned or stolen"
  half tested, its timing overridden.
- **K54** Parmenides: two copies influenced in one turn (127.160, owner,
  2026-11-20) — the second copy's entry breaks the predator's hold on the
  first and the owner chooses which burns, keeping the other (LSJ 20030304:
  "Reverses the earlier ruling about contesting-shifting"; LSJ 20030305) —
  over the KRCG ruling (ledger 2536, LSJ 20010623-2: "Parmenides B comes out,
  goes to your predator, and is burned") and advanced rules §1.13.1's example,
  both for the owner to correct.

### 23.2 Within rules-qa

- **K5** 23.3 (every action has an after-resolution window, a failed one
  included, ANK 20221205; advanced rules §3.5.3 agrees) vs 54.1 (Yawp Court's
  combat ends a failed action "with no after-resolution window") vs 64.4
  (The Kiss of Ra's canceled action has none, consistent with ANK
  20220411). Digest: 23.3 the rule, 64.4 the exception for actions canceled
  before resolution, 54.1 card-specific — settled by 88.1 (owner,
  2026-10-22): it ends having reached resolution (successful, no effect;
  NRA; Daring the Dawn's damage), nothing more played.
- **K6** 45.4 first read the oust as waiting, the effect that ran the pool
  out going on as if the Methuselah were still seated, against 24.1 and
  advanced rules §1.7.1, §6.5.2 ("handle the oust before the canceled
  card") — superseded by ANK 20220210, a Rules Director's (owner,
  2026-11-11): the oust is part of the effect reducing the pool to 0,
  nothing slipped in between, Life Boon right before it (45.1, 45.4,
  88.2).
- **K7** Default readings' "an ally pays its last life … its attempt/effect
  then fails" (41.4, 42.2) may be too broad: an ally's last life paid for its own
  action's cost leaves the action resolving (LSJ 20080512, Rotting
  Behemoth); spent on a modifier the action fails, on a strike the combat
  ends first (ANK 20180928-1; advanced rules §5.5.3, §6.5.2). Settled by
  88.3: the action resolves, then the ally burns (D3).
- **K8** Default readings' "choices are made at declaration … only a random
  or searched result is known at resolution" is overstated: choices inside
  the effect or worded on success are made at resolution (advanced rules
  §1.1.1, §3.4.2, PIB 20150418; rules-qa 25.6, 62.4, 68.10, 69.4, 70.18). D1
  states both.
- **K9** "Legal no-ops stay offered" (17.4, 25.5) vs 48.7 (a self-unlock of
  an unlocked minion not offered): an engine choice, §22; advanced rules
  §5.2.4 holds such unlocks legal.
- **K10** Superseded within rules-qa (the digest states the later): 4.4 →
  47.2; 21.1 → 46.4 → 47.1; 33.1 → 60.22; 38.3 → 38.8; 31.4 → 39.4; 67.6 →
  68.1; 41.8 → 62.31; 48.5, 66.2 → 73.8 (the engine's offer; the host's
  filter keeps their reading); 44.11 removed (replaced by Batch 45); 28.13 records
  advanced rules §6.4.1 fixed to agree with §6.2.4.

- **K47** Titles and the self-contest bar: 76.2, 76.3 (its bar), 84.10
  (its mask), 85.32, 100.1, 100.2 and 100.4 read the advanced rules'
  §1.13.1 as barring a contest with oneself over a title — superseded by
  3.1 (owner, 2026-11-11): the rulebook's bar is for cards only, two of one
  Methuselah's vampires claiming the same unique title contest it.

- **K48** Reductions and "only when needed": 1.3 (a third party's strip
  needing the defender's attempt), 66.1 ("during the action" reductions
  waiting for the block attempts) and 15.2 (Gwenllian Arwyn's -1 intercept
  only while stealth is needed) — superseded by LSJ 20020612 (owner,
  2026-11-11): an effect reducing stealth or intercept is played or used
  any time during the action before resolution, no block attempt required;
  additions stay under 3.2.

### 23.3 rules-qa vs the advanced rules

- **K11** "During X" is once per X (6.6, 15.2, 42.3, 58.7; the rulebook's
  wording template "During X, do Y": one Y per X; 79.1) vs advanced rules
  §1.2.1 (no periodicity clause, no limit — its example, Maris Streck, has
  no "during" and agrees, 79.3) and §1.5.4 (abilities
  repeatable within an action unless the text limits them: Corpse Minion,
  TOM 19960109, LSJ 20020814). The advanced rules lack the template; a judge
  reading them alone rules differently — **open** for the advanced rules (a
  pointer or a new template there).
- **K12** Additional strikes only after the first pair (47.2, owner,
  2026-10-02; rulebook "Additional Strikes") vs advanced rules §4.3.5 ("the
  card granting a limited additional strike may be played before or after
  it, e.g. Quickness", LSJ 20001206, ANK 20211124). The ruling reads "before
  or after" the unlimited Quickness strike, as advanced rules §2.4.1 says;
  §4.3.5 looks like a misreading.
- **K13** Thirst's "did not hunt": 40.2 (any hunt action, blocked or not,
  LSJ 20050727 — "the hunt need not be successful") vs advanced rules
  §3.7.2.1 (Thirst still hits a vampire that gained no blood), citing the
  same ruling against its text.
- **K14** A master card on another's minion: 7.5, 31.5 (stays its player's,
  removed when that player is ousted, a stolen master Discipline card
  excepted, its taker's Methuselah's, advanced rules §6.3.3, corrected
  2026-11-19, Batch 125: 125.18; rulebook "Master Cards", advanced rules
  §6.6.3, §6.4.3) vs advanced rules §1.12.2 and PIB 20121028 (a card on a
  minion is controlled by the minion's controller, so Anathema stays when its
  player is ousted; a test-backed ledger row) — settled by 90.10: Anathema is
  a minion card (a political action), 7.5's own rule; §1.12.2's example it,
  §6.6.3 the master cards'.
- **K15** Diablerie: 5.8 (the after-resolution window after the blood hunt)
  vs advanced rules §2.3.4, §3.7.8.1 (ANK 20201228: after-resolution effects
  fit between the diablerie and the blood hunt); 68.2 gives Slake the
  Thirst a window there; settled by 88.4 (owner, 2026-10-22):
  only the cards keyed to the diablerie there (Slake the Thirst, Taking the
  Skin: Minion), Freak Drive after the hunt (5.8 kept). Confirmed (owner,
  2026-11-11); advanced rules §3.7.8.1 now agrees.
- **K16** Anarch Revolt's burn condition: 6.1 (read when the effect
  resolves, ordered freely) vs LSJ 20080106 and advanced rules §5.2.2
  (checked at the end of the unlock phase, even if the Methuselah had a
  ready Anarch earlier). 6.1 lets the burn resolve early while an Anarch is
  present — settled by 88.5: read as the phase ends, the burn
  resolving as the active Methuselah passes.
- **K17** Withdrawing a block attempt: 48.3 (owner, 2026-10-03, confirmed
  2026-11-11, 114.1: change of blocker, the attempt under way failing, never
  two at a time) and 30.1 (Dawn Operation's canceled attempt withdrawn, the
  vampire may attempt again) vs advanced rules §3.3.2 (a declared attempt
  cannot be withdrawn, the only exception resigning under a blood cost, 69.12 —
  generalizing LSJ 20081202 on Faceless Night: "a minion attempting to block
  before it is played cannot back out") and the rulebook's "Detailed course of
  an action" (no other minion attempts until the current attempt is resolved).
  Owner rules; the digest marks them so.
- **K18** Elen Kamjian at 0 blood: 17.1 (the rulebook hunt takes over) vs
  advanced rules §3.9 (a minion with two different mandatory actions — must
  hunt, must bleed — is stuck; its footnote's LSJ 20001127 is, in the
  ledger, a Rötschreck ruling: the reference is unverified). The ledger's
  ANK 20211009-2 on Elen: another bleed (Flurry of Action) does not
  discharge her forced bleed; having bled already she is stuck (as 17.1) — settled by 88.6: her text's "unless she must hunt", the
  hunt; the bleed owed after it.
- **K19** Grants to a class of minions read live (19.3, 39.5, 69.2) vs
  advanced rules §2.5.2, which reads only the members in play as the effect
  resolves (Annabelle Triabell, citing LSJ 20030811, not in the ledger); the
  advanced rules' own notes say the database's Annabelle ruling inverts LSJ
  20030811 (upstream vtes-rulings #11) — **open** at the source.
- **K20** "Ballots": rules-qa calls a Methuselah's own votes ballots (1.1,
  41.3, 42.4, 49.2, 51.1); the rulebook and advanced rules §3.7.6.1 keep
  "ballot" for the prisci (52.9, 70.6). Read as votes (§13); a card reading
  "ballots" (Eat the Rich) means the prisci's.
- **K21** Dreams of the Sphinx's +2 hand size: 8.2 (ends at end of turn, not
  in the discard phase, LSJ 20100812) vs advanced rules §6.8.2 (expires in
  the discard phase, orderable with its effects) and LSJ 20020904-2 (as
  everyone passes at the end of the discard phase, after the discard phase
  actions). Minor; the timings meet at the discard phase's end.
- **K22** Fear of Mekhet's 5 blood all or nothing (49.4) vs advanced rules
  §1.7.5 (pay what you can, the effect fails: Sword of Nuln) — the card's
  wording ("burns 5 blood or is burned") decides.
- **K23** 3.2's "surplus plays are illegal" vs advanced rules §3.2.1 (need is
  a threshold, not a cap: once needed, a play may give more, Angelica). Settled
  by 88.7: a threshold; 3.2's surplus is a play no longer needed (D15,
  §9.2).
- **K24** 1.3's "anyone may play reactions with an unlocked/awoken minion"
  vs the rulebook and advanced rules §2.1.2 (other Methuselahs' minions);
  52.2's "by another as a reaction" is another Methuselah's; Touch of
  Clarity by the acting Methuselah's other vampire is its text (71.26, LSJ
  20090425). §3.8.
- **K25** Dawn Operation: 62.26 (Psychic Assault stays normal) vs advanced
  rules §4.4.3 (Dawn Operation makes environmental and retainer damage
  aggravated too) — settled by 90.1: both hold, by the two cards' wording.
- **K26** The Meddling of Semsith leaving play: 70.4 (replacements not
  released before the phase's end) vs LSJ 20021008 and advanced rules §6.5.3
  (its effect ends when its player is ousted, the cards drawn at once) — settled
  by 88.8 (owner, 2026-10-22): drawn at once, oust or burn.
- **K27** Where a moved locquipment goes: 31.4, 39.4 (a ready minion of the
  new controller) vs RTR 19960112 and advanced rules §6.3.2 (any minion,
  burned only if there is none) — settled by 88.9 (owner, 2026-10-22): any minion, a torpid one too.
- **K28** A gun's maneuver commits the strike (10.1, 64.10, 71.5; advanced
  rules §4.3.1) vs advanced rules §4.10.1 ("never commits … may still strike
  with that gun"): the advanced rules contradict themselves; rules-qa
  follows §4.3.1.
- **K49** Unneeded stealth inside a card that does more: 8.1 (Bonding
  [DOM]) and 25.3 (Revelation of the Serpent's stealth option) only when
  stealth is needed, with TOM 19951109, over rulemonger R-012's "only a
  play whose whole effect is the unneeded one". Confirmed (owner,
  2026-11-11); advanced rules §1.6.5 now agrees (Gathii's random stealth:
  ANK 20231031, §3.2.1).
- **K51** Mask of a Thousand Faces and NRA: 58.13 (the masker takes the
  action's NRA marks) over advanced rules §3.5.2, which extended Malleable
  Visage's rulings (LSJ 20011023, RTR 20020501) to Mask with no Mask
  ruling. Confirmed (owner, 2026-11-11); §3.5.2 now agrees.
### 23.4 rules-qa vs the KRCG ledger

- **K29** Obedience: 56.2 (not against a combat Hedonism queues) vs LSJ
  19991025 (an unlocked older vampire may avoid a combat queued after a
  preceding one, the opponent still the acting vampire); the ledger's `n/a`
  reason ("no V5 card queues a combat with the acting vampire after a
  combat") no longer holds: Hedonism queues one after the block's combat,
  its vampire the acting side (53.3), and Psyche! queues the same two
  minions again (65.1) — settled by 88.10: offered before Psyche!'s combat
  (not Hedonism's: its vampire is not the acting one); Promise of 1528
  alike (88.11).
- **K30** The prisci block: ANK 20180307-1 (vote reductions do not touch
  the prisci block's votes) is `n/a` on the Fee Stake rows ("no Priscus in
  V5") and on Free States Rant ("no Priscus sub-referendum"), against 52.9's
  block and 70.6's prisci; it is in no rules-qa item and bears on 32.9,
  51.2, 52.2, 70.6 — settled by 90.8: the block's 3 votes are no title's,
  the rows tested.
- **K31** Vote floors: 51.2, 52.2, 70.6 ("a vampire's votes stop at 0",
  citing ANK 20251125) vs ANK 20251125 and LSJ 20050221-2 (net negative
  votes, subtracting nothing). They differ when votes come back (a 0-vote
  vampire at -1 then +1: 0 under the ruling, 1 under the floor) — settled
  by 90.3: netted, the total floored (the engine's, a Fee Stake's minus
  aligned).
- **K32** A card played by another card: D2 / 41.13 (still played) vs ANK
  20201229 (Concealed Weapon's weapon "is not played by the minion": Louhi
  cannot cancel it) and RTR 20001020 (Dark Influences, Disguised Weapon,
  Sudden Reversal cancel only cards played from the hand in the normal
  fashion: not Piper's ally, not Disguised Weapon's weapon); reconciled by
  advanced rules §1.8.2 (played, but with no as-played window, so never
  canceled as played); a card played "as if from hand" can be canceled as
  played (LSJ 20060106, Approximation of Loyalty). Settled by the owner
  (2026-11-11; 119.1): a card put in play is played so too.
- **K33** Empty crypt or library draws: LSJ 20060620 (draw as much as you
  can, even from an empty deck) vs RTR 20000501 and LSJ 20070411-2 (a card
  needing a crypt card cannot be played with an empty crypt, Mozambique
  Allure); the ledger applies the specific rulings to Mozambique Allure;
  KRCG left Recruitment Exercise with LSJ 20060620 alone (77.35); related
  60.18, 62.14, 71.9.
- **K34** ANK 20210309-3 (a master card on a vampire offering it an effect:
  the vampire's controller decides, Chanjelin Ward) refines 7.5 and 32.7;
  69.15 follows it; the reference dangles upstream (vtes-rulings).
- **K50** Field Training and The Red Question: 104.3 (the sect change ends
  with the card; Derange taken off, the earlier sect back) over the
  database's extension of LSJ 20100811 ("a change of the actual sect",
  about Go Anarch and Writ of Acceptance) to these "is considered" cards.
  Confirmed (owner, 2026-11-11); advanced rules §5.9.1 now reads "is
  considered" as an override.

### 23.5 rules-qa vs the rulebook

- **K35** Steals from oneself: 17.4 (Darius Shirazi, Saankaláxt stealing
  from their own minion, undirected) and 27.2 (Puppet Master on one's own
  vampire, a no-op) vs the rulebook glossary "Steal (a card)": "you cannot
  steal a card from yourself" — settled by 90.4 (owner): no self-steals of
  a card in play.
- **K36** Saulot's Guiding Wisdom: 19.1 (the unique card contests first,
  paid in pool) vs the glossary "Title" (unique title contests are paid in
  blood) — an exception for a unique title card; settled by 19.1.
- **K37** The burn option: 33.8 omits the rulebook's one discard per unlock
  phase and its "not a legal target" clause, and LSJ 20100203-2 (not usable
  while one meets the requirement) — settled by 90.6 (owner): the
  requirements only (§16.8).
- **K38** Lightning Reflexes at X = 0 consuming no limited slot (29.8) has
  no ruling; the glossary "Limited" allows one card or effect per round; LSJ
  20030224 (a canceled limited effect does not trigger the limit) supports
  29.8 by analogy.
- **K39** The pre-vote stage: 64.12 had it from the caller's left, the
  caller last, against the rulebook's acting-Methuselah-first impulse
  (rulebook "Sequencing", polling step). Corrected (owner, 2026-11-11):
  normal sequencing, the acting Methuselah first; 64.12 now agrees.
- **K40** Card actions and the basic actions: 6.2, 72.2 (a granted or card
  action has only its printed stealth; "the usual +1" is the rulebook
  hunt's) vs the rulebook's "Action Card (or Card in Play)": a card's special
  version of a basic action follows the basic action's rules. The owner
  confirmed rules-qa's reading (72.2).
- **K41** Game end: 6.9's win condition (≥ 2 VP, strictly more than any
  other) and 45.5's half point at the time limit are the tournament rules';
  the rulebook says only that most VP wins, a tie having no winner;
  withdrawal (1 VP in the rulebook, half a VP in the tournament rules) — settled
  by 90.9: the tournament rules'.
- **K42** Allies "as a vampire": 73.6 (the granted capacity) vs the
  rulebook allies box's default capacity 1 when none is printed — no
  conflict for the pool's cards, which print one; the box's other points
  (aggravated damage costs life as normal; an effect sending the ally to
  torpor burns it, LSJ 20060409) are in no rules-qa item — settled by 90.2.
- **K43** Merging: 69.5's title order is a reading; the rulebook also burns
  the cards and counters on the incoming copy, which 69.5 does not state
  — settled by 90.5.

### 23.6 Open at the source

- **K44** Stealing the Edge after its holder burns it mid-action (the advanced
  rules' review notes): RTR 19980623 (Tereza Rostas: "cannot be thwarted by
  burning the Edge") vs TOM 19951214-2 (no steal of an uncontrolled Edge); the
  owner leans to "the steal resolves with no effect" (2026-07-22). Reachable
  since round 33 (Tereza Rostas; corrected 2026-11-19, Batch 125: 125.206;
  test `tereza_rostas_steal_survives_the_edge_burned`) — settled by 90.7
  (owner): the steal still gets it.
- Open for the Rules Director (owner, 2026-11-28): the 2022 after-combat list
  (ANK 20220529, narrowed by its author on 20220601), the printed "at the end of
  combat" kept meanwhile (128.1); Praxis Solomon at a card whose rivals have all
  gone, no contest meanwhile (128.99).

### 23.7 Superseded by a Rules Director ruling (owner, 2026-11-11)

- **K1** Karl Schrekt: 59.14 (owner, 2026-10-09) read him, met as a
  justicar, as a titled Camarilla vampire for the card, calling Camarilla's
  Iron Fist when no longer Camarilla, over ANK 20250410 — superseded by
  that ruling, a Rules Director's (owner, 2026-11-11): only a list naming a
  justicar is met, never "a titled Camarilla vampire"; advanced rules
  §5.8.3 agrees.
- **K3** Business Pressure: 51.5 (owner, 2026-10-07) read each Methuselah
  choosing once, in impulse order, "not paid vote by vote", over the "give
  and take during the resolution" of RTR 19960530 — superseded by that
  ruling, a Rules Director's (owner, 2026-11-11): one pool at a time, each
  burned at once, until all pass in a row; advanced rules §3.7.5.3 agrees.
- **K46** Unleash Hell's Fury: 60.21 (owner, 2026-10-09) read its
  successful block as ending the action at once, nothing played on it
  afterward (Change of Target named), over ANK 20210627's "other effects
  and modifiers can be played after (e.g. Change of Target)" — superseded
  by ANK 20220116, a Rules Director's (owner, 2026-11-11): its damage and
  burn first (93.5), then Change of Target; an Anarch it sent to torpor
  cannot continue the action (ANK 20211207: Crypt's Sons).
- **K52** What a fizzle pays: 17.4, 26.1 and 28.7 read a fizzle for a
  lost target as paid, after the rulings database's "cost, if any, is
  paid" on its fizzle groups (G00078–G00081, Harass, Sleep of Reason) —
  a wrong paraphrase of ANK 20210124, which pays nothing on a lost target
  or a prevented effect and as much as possible on a cost no longer
  payable (owner, 2026-11-11; 117.1). The ledger rows keep the database's
  text; their tests assert the ruling.
- **K53** The burn option under torpor: 33.8 read "a minion who meets the
  requirements" as a ready one for every card, The Red Question a flagged
  exception (104.8) — superseded by LSJ 20091203 and 20091204 and ANK
  20240610, Rules Directors' (owner, 2026-11-11): by card type, a torpid
  minion meeting an action modifier's requirement, never an action card's
  or a reaction's (§16.8).

## 24. Open readings

### 24.1 Implemented readings awaiting the owner

Readings recorded in rules-qa as implemented, with no owner confirmation on
record (the batch header or the item says none); the digest states them as
read, for the owner to confirm or correct:

- 69.1–69.11, 69.13–69.15 and 70.5, 70.13, 70.18, 70.20–70.22 graded green
  (two blind reads agree; 70.9 answered by the owner).
- 74.7–74.12 graded green or amber (both reads agree, or a precedent;
  74.1–74.6 and 74.13 answered by the owner).
- 75.1 (75.2 confirmed, 75.3 settled by 44.1).
- 76.1–76.23, 76.25 graded green or amber (76.24 answered by the owner).
- 77.1–77.27, 77.29–77.35 graded green, amber or corrected (77.28 answered
  by the owner: the counters you burned).
- 80.1–80.3, 80.5–80.34, 80.36, 80.39, 80.40, 80.44, 80.45 graded green,
  amber or corrected (80.9; 80.4, 80.35, 80.37, 80.38, 80.41–80.43
  answered by the owner).
- 84.5–84.40 graded green or amber (84.1–84.4 answered by the owner;
  84.5's active Angelo: his [SAN] circle of one built, 96.5; elsewhere his
  own circle of one).
- 85.3–85.34 graded green or amber (85.1 and 85.2 confirmed by the owner).
- 87.8–87.41 graded green or amber (87.1–87.7, 87.42 and 87.43 red,
  answered by the owner: 87.42 and 87.43 corrected).
- 89.3–89.26 graded green or amber (89.1 and 89.2 red, answered by the
  owner: 89.1 corrected, 89.2 confirmed).
- 90.1–90.3, 90.5, 90.8–90.10 graded green or amber (90.4, 90.6, 90.7
  red, answered by the owner: 90.4 confirmed, 90.6 and 90.7 corrected).
- 92.2, 92.3 graded green or amber (92.1 the owner's playtest ruling).
- 104.1, 104.2, 104.4–104.7, 104.9–104.17, 104.19, 104.20 graded green or
  amber (104.3, 104.8, 104.18 red, answered by the owner: 104.3 corrected,
  104.8 confirmed; 104.18 confirmed, then overturned by the owner,
  2026-10-30).
- 105.1–105.6 graded green or amber.
- 109.1, 109.4, 109.5, 109.7–109.39, 109.41–109.43, 109.45–109.50 graded
  green or amber (109.2, 109.3, 109.6, 109.40, 109.44 red, answered by the
  owner, 2026-11-06: 109.2 and 109.6 corrected, the rest confirmed).
- 111.1, 111.3–111.5, 111.7, 111.8, 111.10–111.20, 111.22–111.46,
  111.48–111.51 graded green or amber (111.2, 111.6, 111.9, 111.21, 111.47,
  111.52 red, answered by the owner, 2026-11-08: 111.2 corrected, 111.6,
  111.9, 111.21, 111.47 and 111.52 confirmed).
- Batch 113 (round 28) graded green or amber but its reds: 113.57, 113.86 and
  113.120 corrected, 113.1, 113.47, 113.60, 113.64, 113.68, 113.69, 113.77,
  113.81, 113.84, 113.95, 113.112, 113.141, 113.142 and 113.151 confirmed by
  the owner (2026-11-10/11); 113.99 open with the owner's lean; 113.10, 113.25,
  113.87, 113.135 and 113.155 answered by the owner (2026-11-11); 113.23
  revised by 130.2 (owner, 2026-11-29).
- Batch 116 (round 29) graded green or amber but its reds, answered by the owner
  (2026-11-12): 116.66, 116.129 and 116.130 corrected; 116.44 confirmed after a
  first answer withdrawn; 116.2, 116.6, 116.29, 116.34, 116.38, 116.41, 116.42,
  116.47, 116.50, 116.55, 116.57, 116.88 and 116.98 confirmed.
- Batch 121 (round 30) graded green or amber but its reds, answered by the owner
  (2026-11-14): 121.3 (Ambulance its own action), 121.19 and 121.20 (Charigger),
  121.108 (Ogwon burns twice), 121.127 (Retain the Quick Blood, two copies),
  121.129 (Revelation of Despair, no combat), 121.131 (Revelation of Ecstasy, a
  mummy's capacity), 121.146 (Shroudsight after a block, 55.5 with it) and
  121.161 (Target Leg) corrected; 121.37, 121.42, 121.59, 121.75, 121.81,
  121.88, 121.133, 121.150, 121.154, 121.175 and 121.180 confirmed; 121.121
  (Precision) confirmed in substance, its naming to become a single parametric
  decision (the engine board).
- 114.1 the owner's answer (2026-11-11: 48.3 and 82.1 stand); 114.2
  graded green (a card's own minion's attempt changes the blocker) and
  amber (the change not offered while the attempt meets the stealth: an
  offer pruning, confirmed by the owner 2026-11-11).
- Batch 117 (what a fizzle pays): ruled by the owner (2026-11-12),
  117.1's pool reading corrected (pool paid to 0, the oust); 117.3's
  list of prevented effects amber.
- 106.1–106.9, 106.11–106.17, 106.19–106.22 graded green or amber
  (106.10 and 106.18 red, confirmed by the owner).
- 93.1–93.10 graded green (settled by KRCG rulings and 60.7, 60.19, 60.21).
- 95.1–95.5 graded green or amber (the tournament withdrawal).
- 96.1, 96.4, 96.5 graded green or amber (96.2 and 96.3 answered by the
  owner).
- 97.1–97.4 graded green or amber (Sabbat paths followed).
- 98.1, 98.2 graded amber (combat polled past the combatants).
- 99.1–99.3 graded green (the owner's playtest: Wall of Filth).
- 100.3 graded green (100.1, 100.2 and 100.4 superseded by 3.1: K47).
- 101.2 graded green (101.1 and 101.3 answered by the owner).
- 102.1–102.8, 102.10, 102.12–102.14, 102.16–102.26 graded green or amber
  (round 21's cards; 102.9, 102.11, 102.15 answered by the owner).
- 103.1, 103.3–103.5 graded green, 103.2 amber (round 21 reviewed; 103.6
  answered by the owner).
- 49.6's several-holders question is moot (50.1: the Cog is unique).

- Batch 118 (an oust as the pool reaches 0): 118.1–118.3 green; 118.4
  amber, the engine's limit, told to the owner (the rest of the effect in
  flight applied before a held Life Boon is asked; exact takes replaying
  the step from a snapshot).
- Batch 119 (a card put in play by another card is played): 119.1 green;
  119.2 green but a Flaming Candle put in play barring a later equip,
  amber; 119.3 (an effect keyed to a Methuselah playing a card does not
  see it either) and 119.4 (the diablerie's Discipline card and
  Absimiliard's Army's ghoul played by no card) amber.
- Batch 122 (round 31) graded green or amber; its 20 reds answered by the
  owner (2026-11-16). Confirmed as built, stated here: 122.9 (Mercy, Knight
  Inquisitor is no Inquisitor by her name), 122.10 (Auto-da-fé offers X pool
  only to a controller holding X), 122.14 (Bauble [vic]'s burn open while the
  bearer is another Methuselah's), 122.69 (A passed Veles' Hunt canceled bars
  every Veles' Hunt), 122.77 (Hexaped's bonus read on the bleed's current
  target, dropped on redirect), 122.78 (Two Hexapeds' link counters on one
  Methuselah add their bonuses), 122.102 (A second Left for Dead is not offered
  on the enters-combat burn), 122.109 (Lobotomy: Dominate or Presence actions
  at the ally offered, void), 122.115 (Lunatic Eruption's bearer stuck when the
  prey has no ready minion), 122.121 (Martial Ritus on another's vampire burns
  at its controller's unlock), 122.167 (San Nicolás's burned incoming copy
  damages its own Lasombra), 122.198 (Toy Chest Test: "has been contested" is
  its card contested since entry); Count Zaroff's cancel and Mustafa compelled,
  confirmed, and the four corrected and rebuilt are stated in their sections.
  Answered no and rebuilt (2026-11-16/17): 122.62 (a dodged strike resolves:
  Escaped Mental Patient burns, Molotov Cocktail goes on its striker,
  122.214, §12.4), 122.155 (Reality Mirror and Spiritual Guidance timed by
  the card they play, offered only with one playable, 122.215, §7.1).
- Round 32 (Batch 124): 27 readings asked of the owner 2026-11-18, answered
  2026-11-19. Confirmed as built: Ayo Igoli's move not offered with 1 blood
  (124.23); Concert Tour's burn mandatory (124.50); Darkling Trickery [MYT] only
  on the strike played on (124.57); Devil-Channel: Back and Hands played on
  their own vampire (124.62); Free Fight's newcomer starts clean (124.88); Glare
  of Lies's count fixed as it resolves (124.98); The Grandest Trick's vampire no
  vampire to any reader (124.101); Igoli's Loyalty leaves the Methuselah's
  ballots free (124.114); Maskini burns once per action (124.141); Pandora's
  Whisper [myt] both draws or none (124.163); Rigor Mortis: a maneuver again
  after a cancel (124.194); Sennadurek: an ousted Edge holder loses it
  (124.202); Shadow of Taint's legality as the card's own (124.206); Spirit
  Marionette [obe]'s lock chosen at resolution (124.217); Uncontrolled Impulse:
  the action under way not performed (124.242); The Wildebeest's equipment bar
  outside combat (124.252). Changed and rebuilt, stated in their sections:
  124.7, 124.26, 124.42 (and 121.120 reversed), 124.46 (verified), 124.89,
  124.122, 124.154, 124.173, 124.204, 124.218, 124.235.

### 24.2 Questions for a new rules-qa batch

From §23: K11 (the "during" template, for the advanced rules), K19 (live
grants).

### 24.3 Principles from the rulings and the advanced rules not in rules-qa

KRCG and advanced-rules principles an implementer must know, stated by
neither rules-qa nor the sections above; each is the source's reading, not
an owner ruling:

- A canceled card's "do not replace until" clause is canceled too; the card
  is replaced normally (LSJ 20080630, LSJ 20011023; advanced rules §1.9.3).
  No replacement draw in the as-played window (LSJ 20061207).
- Burning a card for a vote is not playing it (ANK 20210309-2; advanced
  rules §1.11.1). A canceled limited effect does not use the limit (LSJ
  20030224).
- A card put in play ignoring requirements enters at its basic version, X =
  0, and a minion so put may act that turn (LSJ 20100204, LSJ 20040518-2;
  advanced rules §1.6.3); on-equip clauses do not fire then.
- An effect letting a minion play cards requiring a Discipline does not give
  the Discipline, never stacks into superior, and meets one requirement
  only (LSJ 19980303, ANK 20180111, LSJ 20020218, LSJ 20011217). Meeting a
  title requirement for a political action gives none of that title's votes
  (ANK 20231221). "Requires a baron" counts as requiring an Anarch (LSJ
  20080603); a negative requirement ("non-Camarilla") does not (ANK
  20250320).
- X can be 0, never negative (LSJ 20030502); cost arithmetic: advanced
  rules §1.7.2.
- Equip, employ or recruit outside an action is not that action: the
  vampire may still take it normally; action-keyed reductions do not apply
  (LSJ 20080815, LSJ 20090115-1; 63.9's Concealed Weapon).
- An action targeting an ash heap cannot be played with no target in any
  ash heap (ANK 20200420-3); an equipment-granted action fizzles if the
  equipment is no longer on the actor at resolution (RTR 19960221); the
  acting minion leaving the ready region before block resolution ends the
  action, the blocker not locked (rulebook "Resolve the Action").
- Fail effects cannot be used once a block is attempted or succeeded (ANK
  20260316, LSJ 20041022); a failed action reached resolution (NRA) and is
  not blocked (ANK 20211015, LSJ 20070219). After-resolution plays are inside
  the action: "during an action" includes the after-resolution window (ANK
  20171124).
- Minus stealth and minus intercept may be played any time in the action,
  no attempt needed (LSJ 20020612). A minion that paid blood to attempt can
  resign (LSJ 20031121-2, 69.12). Blocking after waking is optional (TOM
  19951129). Several minions may each play their copy of a modifier in one
  action (ANK 20200515); a locked vampire can play a modifier on its own
  action (RTR 19941109).
- Once set, range cannot be reset (RTR 19970630); an earlier range-setting
  effect has priority (PIB 20120214). A minion that cannot strike cannot use
  strike maneuvers (LSJ 20001126). "Cannot be dodged" leaves the dodge
  playable, to no effect (LSJ 20030902-2). Added damage inherits the base
  damage's properties (RTR 19970630). Environmental damage goes through a
  dodge (RTR 19941109); retainer damage is environmental (ANK 20180612).
  "Prevents n" with fewer pending prevents all (RTR 20041202); leftover
  prevention carries over only if the card says "can" (ANK 20200318).
  Press-step effects do not happen if combat ends early (LSJ 20010312).
  Damage after combat is not combat damage: no combat card prevents it
  (LSJ 20100204-2).
- Blood hunts and automatically passing referendums take no polling-step
  effects (PIB 20150105, LSJ 19980107). Gaining votes "against" forces that
  side (LSJ 20031115).
- A temporarily controlled minion returns from torpor, staying in torpor
  (LSJ 20010119). Crypt cards never go to the library nor library cards to
  the crypt (LSJ 20041201); a created vampire that would go to the crypt is
  burned (LSJ 20041201-2), is no vampire in the ash heap (LSJ 20020115) and
  stays one banished (RTR 19990712). A vampire that burns and returns is a
  new vampire (LSJ 20100213). Cards on a card leaving play burn (LSJ
  20021128). Black Hand is a trait, kept through a sect change (LSJ
  20070322).
- "Once each turn" is once in each player's turn (ANK 20180719-4); "since
  your last turn" runs from the end of your last turn to now (LSJ
  20020429); a card replaced "next turn" is replaced before unlocking (ANK
  20200629-2).
- Advanced rules pointers: a "cannot" naming cards bars playing them even to
  cycle, one naming an outcome leaves the play legal (§1.1.3, LSJ 20050628);
  referents are re-read at resolution (§1.1.4); a limit travels with the
  copy, a canceled use spends none (§1.2.1); "reduced to X" is an event
  (§1.2.2); card-play costs and bans do not reach abilities (§1.5.1); a lock
  or torpor bars no ability unless the text says so (§1.5.2); a card's cost
  and its gain are one step (§1.7.1); cancellation reaches downward only
  (§1.8.4); an oust removes rather than burns (§1.10.1); hosted cards burn
  with the host except into torpor, the uncontrolled region or a contest
  (§1.12.1); entry effects resolve before a contest (§1.13.2); "X" sets,
  "+X" adds (§1.15); effects are atomic (§2.1.3); values a card writes are
  fixed at play (§2.5.2); an action card voided by a standing "no effect"
  bar is no action (§3.4.1); continuing needs the action card still in the
  ash heap (§3.6.1); a provided action is not an action card (§3.8.2); a
  minion burned in combat is burned by its opponent (§5.4.1).

- Batch 107's reds, the owner's, each flipped: Topaz's swap before entry
  (107.6); Final Loosening [aus] on any gain (107.20); Grey Thorne and Blood
  Turnip across Methuselahs (107.25, 107.29); Liquefy [VIC]'s strike a choice
  (107.30; its diablerie inside the combat, 113.10); Trophy: Chosen's Seraph
  while on it (107.32); Blessings of the Loa's prey (107.34).

## 25. Index of rules-qa items

Every rules-qa item, by batch, with the digest sections citing it: the
section stating it and those cross-referring to it (§2 the default
readings, §22 engine modeling, §23 the contradictions, §24 the open
readings). 3118 items, Batches 1–130 (44.11 was removed, replaced by Batch
45). The index is derived from the citations: a bare `N.M` cites rules-qa
item N.M in the section it appears in. A new rules-qa item gets its line in
the section stating it, then its entry here: `python3
scripts/digest_index.py` writes the entries, `--check` fails on a stale
index or an item cited nowhere.

- **1** — 1.1 §13,§13.2,§21.3,§23.3; 1.2 §3.21,§5.1,§9.4,§12.1; 1.3
  §2,§3.8,§9.2,§9.4,§11.1,§23.2,§23.3; 1.4
  §3.2,§3.16,§6.2,§8.5,§10.3,§11.1,§11.3,§14.1,§14.3; 1.5 §6.2; 1.6 §9.2
- **2** — 2.1 §5.2,§12.12; 2.2 §5.1; 2.3 §5.2,§22; 2.4 §5.2,§9.1,§9.2,§14.1;
  2.5 §5.2,§12.3,§12.11,§22
- **3** — 3.1 §3.15,§14.2,§18.1,§18.2,§18.3,§23.2,§24.1; 3.2
  §2,§9.2,§23.2,§23.3; 3.3 §6.2; 3.4 §9.4,§10.5; 3.5 §2,§13.1; 3.6
  §2,§3.2,§3.14,§7.3,§8.3,§10.2,§10.3,§10.4,§11.6; 3.7 §5.1,§6.1
- **4** — 4.1 §10.5,§12.12; 4.2 §12.7; 4.3 §2,§12.4,§12.10; 4.4
  §2,§12.9,§23.2; 4.5 §3.10,§12.1
- **5** — 5.1 §13.2; 5.2 §11.7,§13.2; 5.3 §5.2,§13.3; 5.4 §13.2; 5.5
  §10.3,§13.3,§19.3; 5.6 §13.1; 5.7 §14.6,§16.4; 5.8
  §3.2,§5.2,§10.4,§11.7,§13.5,§23.3; 5.9 §10.2
- **6** — 6.1 §5.3,§6.1,§23.3; 6.2
  §7.2,§8.4,§8.5,§8.6,§13.1,§13.2,§13.3,§22,§23.5; 6.3 §13.1; 6.4
  §5.3,§14.2; 6.5 §16.2; 6.6 §2,§4.2,§6.1,§6.5,§16.2,§23.3; 6.7 §4.1; 6.8
  §3.4,§8.2,§8.4,§8.6,§9.1,§16.1; 6.9 §21.2,§23.5
- **7** — 7.1 §18.1; 7.2 §16.2; 7.3 §18.2; 7.4 §4.2,§16.1; 7.5
  §2,§3.9,§16.4,§16.6,§17.1,§21.1,§23.3,§23.4; 7.6 §14.2; 7.7
  §5.1,§16.7,§21.3; 7.8 §5.3,§6.1,§18.2,§21.3; 7.9 §5.1,§6.2; 7.10
  §5.4,§19.2
- **8** — 8.1 §9.2,§23.3; 8.2 §5.5,§6.6,§15.1,§18.2,§19.3,§23.3; 8.3
  §3.22,§10.3,§19.1,§19.2,§19.3; 8.4 §3.2,§6.5,§9.6,§10.3,§19.1
- **9** — 9.1 §2,§4.4,§16.1,§16.3; 9.2 §3.17,§11.3; 9.3 §11.3,§19.4; 9.4
  §19.1,§19.2; 9.5 §19.2; 9.6 §4.2,§9.2
- **10** — 10.1 §12.3,§12.13,§23.3; 10.2 §12.9; 10.3 §3.20,§12.8; 10.4
  §4.2,§12.10,§12.11; 10.5 §12.3
- **11** — 11.1 §5.4,§19.2; 11.2 §4.2,§16.3,§18.1,§19.4; 11.3 §16.3,§19.4
- **12** — 12.1 §19.2; 12.2 §3.7,§16.3,§19.4; 12.3 §11.3,§18.1,§19.4; 12.4
  §16.3,§19.1,§19.4; 12.5 §2,§4.4,§16.3,§19.4
- **13** — 13.1 §15.1,§22; 13.2
  §2,§3.4,§3.15,§4.3,§5.5,§9.3,§12.4,§14.2,§15.1,§16.2,§18.2
- **14** — 14.1 §12.11; 14.2 §2,§4.2,§12.3,§12.4,§12.7,§12.8,§12.9,§12.11
- **15** — 15.1 §2,§4.2,§9.2; 15.2
  §2,§3.12,§4.2,§5.1,§5.5,§6.2,§6.5,§9.2,§9.3,§11.1,§11.7,§12.1,§13.3,§14.2,§15.1,§23.2,§23.3
- **16** — 16.1 §2,§4.2,§14.1; 16.2 §9.6,§11.7; 16.3 §4.2,§11.1,§19.1; 16.4
  §2,§3.2,§3.4,§4.2,§10.4,§11.6,§11.7; 16.5
  §3.10,§6.5,§9.6,§10.4,§12.1,§13.4,§13.5; 16.6 §4.2,§8.5,§10.3,§14.10,§15.2
- **17** — 17.1 §2,§6.3,§8.1,§8.7,§14.4,§15.1,§19.4,§23.3; 17.2
  §2,§3.4,§5.3,§6.3,§8.7,§14.6; 17.3
  §3.1,§3.2,§3.4,§3.15,§9.1,§10.2,§10.5,§11.2,§11.8,§15.1; 17.4
  §2,§3.2,§3.4,§3.5,§3.7,§3.12,§3.17,§4.4,§7.1,§8.1,§8.3,§10.2,§11.5,§14.1,§14.4,§15.1,§16.1,§17.3,§23.2,§23.5,§23.7
- **18** — 18.1 §7.2,§9.4,§23.1; 18.2 §2,§21.1; 18.3 §4.6,§12.13; 18.4
  §2,§4.3,§11.1
- **19** — 19.1 §18.3,§23.5; 19.2 §3.15,§18.4; 19.3 §2,§4.3,§13.2,§23.3;
  19.4 §13.2,§21.3; 19.5 §12.6,§12.12; 19.6 §18.4
- **20** — 20.1 §2,§3.4
- **21** — 21.1 §2,§5.5,§12.4,§12.6,§12.10,§12.13,§16.4,§16.5,§23.2; 21.2
  §6.1; 21.3 §3.20,§12.8
- **22** — 22.1 §12.3; 22.2 §3.7,§7.1,§11.4,§14.8,§19.1; 22.3
  §12.4,§12.6,§12.10; 22.4 §3.17,§12.13
- **23** — 23.1 §3.2,§9.6,§10.3; 23.2 §3.16,§8.5,§11.6; 23.3
  §3.2,§5.2,§5.3,§5.5,§10.4,§23.2; 23.4 §7.3; 23.5 §2,§4.3,§11.1; 23.6
  §7.3,§8.4
- **24** — 24.1 §10.1,§11.1,§21.1,§21.3,§23.2; 24.2 §5.2,§10.1; 24.3
  §3.3,§10.1; 24.4 §3.2,§10.4,§11.1,§21.3; 24.5 §2,§3.4,§9.2
- **25** — 25.1 §3.9,§14.6,§14.11,§21.1; 25.2 §4.5,§12.2,§12.7; 25.3
  §4.5,§9.2,§23.3; 25.4 §14.11; 25.5 §2,§4.1,§9.2,§14.1,§14.11,§23.2; 25.6
  §2,§4.5,§11.1,§23.2
- **26** — 26.1 §8.1,§10.2,§11.8,§23.7; 26.2 §12.2; 26.3 §8.1; 26.4 §8.1;
  26.5 §2,§6.3,§14.1; 26.6 §2,§12.4,§12.6,§12.10; 26.7 §5.1,§12.4; 26.8
  §3.13,§8.1
- **27** — 27.1 §5.3,§6.1,§17.2; 27.2 §3.4,§8.1,§11.8,§17.2,§23.5; 27.3
  §9.1,§12.1,§17.2; 27.4 §16.4,§17.2,§21.1; 27.5 §3.21,§8.8,§11.8,§12.1;
  27.6 §7.3; 27.7 §3.9,§14.6
- **28** — 28.1 §3.6,§8.7,§14.7,§19.4; 28.2 §2,§4.1,§16.1; 28.3
  §3.6,§14.4,§14.6; 28.4 §14.4; 28.5 §2; 28.6 §2,§14.4,§16.1; 28.7
  §3.2,§10.2,§11.6,§11.7,§23.7; 28.8 §2,§3.1,§8.7,§11.2; 28.9 §5.3,§6.4;
  28.10 §7.1,§11.4; 28.11 §3.19,§12.14; 28.12 §6.5,§16.1; 28.13
  §17.2,§21.1,§23.2
- **29** — 29.1 §12.1,§12.8; 29.2 §12.7,§12.13,§14.8; 29.3 §3.20,§12.7; 29.4
  §3.20,§12.2,§12.7; 29.5 §12.14; 29.6 §7.3; 29.7 §12.4; 29.8
  §12.9,§12.15,§23.5; 29.9 §12.1; 29.10 §5.1; 29.11 §7.2
- **30** — 30.1 §9.4,§23.3; 30.2 §8.3; 30.3 §10.4; 30.4 §9.6; 30.5
  §3.3,§9.6,§10.5,§11.1; 30.6 §12.8
- **31** — 31.1 §14.1; 31.2 §1,§2,§3.5,§11.1; 31.3 §3.10,§12.12; 31.4
  §4.4,§11.5,§16.1,§17.3,§23.2,§23.3; 31.5
  §3.9,§11.5,§16.4,§16.6,§17.1,§17.2,§23.3; 31.6 §3.9,§14.3,§17.1; 31.7
  §5.5,§12.3,§12.4
- **32** — 32.1 §3.16,§8.5; 32.2 §11.1; 32.3 §6.2; 32.4
  §2,§4.3,§11.1,§11.5,§21.2; 32.5 §3.4,§8.1,§16.4; 32.6 §3.6,§14.7,§14.10;
  32.7 §2,§3.11,§4.1,§23.4; 32.8 §11.1,§14.5; 32.9 §3.15,§13.2,§23.4; 32.10
  §6.3; 32.11 §2,§16.7; 32.12 §2,§8.1; 32.13 §2,§3.1,§8.7,§11.2
- **33** — 33.1 §2,§5.3,§6.2,§23.2; 33.2 §2,§13.2,§21.1; 33.3 §2,§4.1,§16.4;
  33.4 §8.1; 33.5 §5.4,§14.3,§14.4,§16.4; 33.6 §12.1,§12.11; 33.7
  §3.10,§14.3,§21.1; 33.8 §6.1,§14.1,§16.8,§23.5,§23.7; 33.9 §3.3,§8.4
- **34** — 34.1 §9.2; 34.2 §9.2; 34.3 §4.5; 34.4 §11.1,§14.3; 34.5
  §11.1,§16.1; 34.6 §3.12,§16.1; 34.7 §3.7,§6.4,§14.6,§14.10,§16.1,§16.7;
  34.8 §8.2
- **35** — 35.1 §2,§3.5,§8.2,§16.1; 35.2
  §5.4,§7.3,§12.4,§14.4,§14.11,§16.1,§16.7; 35.3 §4.2,§11.3; 35.4
  §10.2,§13.3
- **36** — 36.1 §5.2,§7.2,§7.3,§16.7; 36.2 §7.3; 36.3 §2,§4.2,§18.1; 36.4
  §2,§4.2; 36.5 §2,§6.4,§7.3,§11.4
- **37** — 37.1 §4.2,§11.4,§19.1
- **38** — 38.1 §2,§8.1; 38.2 §3.4,§8.1; 38.3 §4.6,§12.8,§23.2; 38.4
  §2,§3.9,§3.12,§7.3,§12.13,§16.3,§16.4; 38.5 §2,§7.3,§11.3,§19.4; 38.6
  §2,§3.5,§8.6,§11.8,§13.1; 38.7 §2,§3.7,§7.1; 38.8 §2,§4.2,§12.8,§23.2
- **39** — 39.1 §13.1; 39.2 §13.1; 39.3 §13.1; 39.4
  §13.1,§16.1,§17.3,§18.2,§23.2,§23.3; 39.5 §2,§4.3,§11.1,§14.5,§23.3
- **40** — 40.1 §2,§6.5,§20; 40.2 §3.1,§6.3,§11.2,§20,§23.3; 40.3 §14.1,§20;
  40.4 §19.1,§20; 40.5 §2,§5.3,§6.5,§20; 40.6 §11.6,§20; 40.7
  §14.4,§16.7,§20; 40.8 §14.2,§20; 40.9 §12.7,§12.12,§20; 40.10
  §2,§3.7,§11.4,§20; 40.11 §2,§3.13,§8.4,§20
- **41** — 41.1 §4.4; 41.2 §4.4,§16.2; 41.3 §11.7,§13,§13.4,§23.3; 41.4
  §2,§3.14,§9.5,§14.5,§23.2; 41.5
  §2,§3.4,§3.6,§8.2,§10.4,§11.7,§12.1,§14.7,§18.1; 41.6 §2,§8.1; 41.7
  §2,§4.2,§14.8,§16.4; 41.8 §2,§3.6,§4.2,§14.4,§14.5,§22,§23.2; 41.9
  §2,§3.12,§4.2,§7.3,§12.1,§12.3; 41.10 §4.2,§5.1,§12.1,§12.2; 41.11
  §5.3,§6.1; 41.12 §3.12,§10.4,§14.1,§23.1; 41.13 §2,§3.6,§7.1,§7.3,§23.4;
  41.14 §2,§3.13,§15.2
- **42** — 42.1 §2,§3.14,§7.3,§8.3; 42.2
  §2,§3.8,§7.3,§12.4,§12.10,§14.5,§23.2; 42.3 §2,§4.2,§23.3; 42.4
  §2,§3.13,§9.5,§11.7,§13,§13.4,§23.3; 42.5 §2,§3.12,§7.3; 42.6
  §3.2,§7.3,§8.3,§10.2; 42.7 §3.3,§3.18,§8.1,§11.1,§14.10; 42.8
  §3.14,§9.1,§9.4,§23.1; 42.9 §2,§4.2
- **43** — 43.1 §3.2,§8.1,§10.2,§13.1,§13.5
- **44** — 44.1 §4.2,§12.12,§24.1; 44.2 §5.1,§19.3; 44.3 §3.3,§9.2,§11.1;
  44.4 §3.7,§11.4,§14.5,§14.7; 44.5 §3.5,§4.2,§6.4,§14.10; 44.6 §9.3,§11.7;
  44.7 §12.2,§16.1,§22; 44.8 §12.5; 44.9 §12.4,§12.6,§12.10; 44.10 §2,§18.1
- **45** — 45.1 §2,§5.4,§21.1,§23.2; 45.2 §21.1; 45.3 §2,§3.14,§6.2,§21.1;
  45.4 §10.1,§12.1,§21.1,§23.2; 45.5 §21.2,§23.5; 45.6 §6.1,§21.2; 45.7
  §21.2; 45.8 §21.1
- **46** — 46.1 §2,§7.1,§7.2,§13.3; 46.2 §8.6,§13.2; 46.3 §13.2,§16.1; 46.4
  §2,§16.5,§23.2
- **47** — 47.1 §2,§16.5,§23.2; 47.2 §2,§12.9,§12.15,§23.2,§23.3
- **48** — 48.1 §2,§9.3; 48.2 §2,§12.9,§12.15; 48.3 §9.4,§9.6,§23.3,§24.1;
  48.4 §5.2,§12.3; 48.5 §9.4,§22,§23.2; 48.6 §9.5,§22; 48.7
  §2,§6.3,§6.5,§14.1,§22,§23.2; 48.8 §2,§8.3,§11.6
- **49** — 49.1 §13.1; 49.2 §13,§13.4,§23.3; 49.3 §4.6,§12.13,§14.8; 49.4
  §14.3,§16.4,§16.6,§23.3; 49.5 §2,§3.11,§4.1,§11.2,§14.4,§16.1; 49.6
  §5.1,§6.3,§24.1; 49.7 §3.12,§4.4,§14.10
- **50** — 50.1 §6.3,§18.1,§24.1; 50.2 §6.3; 50.3 §3.3,§6.3,§11.1; 50.4
  §9.2,§16.1; 50.5 §2,§3.10,§13.1; 50.6 §14.3,§16.4
- **51** — 51.1 §5.4,§13,§13.4,§23.3; 51.2
  §2,§4.2,§11.7,§13.2,§13.5,§18.1,§23.4; 51.3 §3.17,§11.3,§17.3; 51.4
  §5.1,§6.3; 51.5 §13.2,§23.7; 51.6 §7.2,§13.3; 51.7 §2,§6.6,§9.2; 51.8
  §7.2,§13.3
- **52** — 52.1 §4.5; 52.2 §2,§3.8,§13.2,§13.5,§23.3,§23.4; 52.3 §2,§13.1;
  52.4 §3.3,§11.1; 52.5 §4.3,§13.1; 52.6 §3.4,§8.6,§11.8; 52.7 §13.2,§16.1;
  52.8 §4.2,§9.4; 52.9 §13,§13.2,§23.3,§23.4; 52.10 §2,§8.3
- **53** — 53.1 §9.5,§21.1; 53.2 §3.14,§9.1,§14.5; 53.3 §12.1,§12.12,§23.4;
  53.4 §5.5,§19.3; 53.5 §11.1,§16.5,§22; 53.6 §3.2,§5.3,§11.1; 53.7
  §2,§4.1,§16.4; 53.8 §3.1,§11.2
- **54** — 54.1 §5.2,§5.5,§10.1,§13.1,§16.1,§23.2; 54.2 §6.1,§16.7; 54.3
  §12.12,§16.5; 54.4 §2,§8.3; 54.5 §4.3,§6.5; 54.6 §12.3; 54.7 §12.12; 54.8
  §4.6,§5.5,§12.15,§19.3
- **55** — 55.1 §12.5,§12.7,§12.11; 55.2 §12.12; 55.3 §2,§3.14,§8.3; 55.4
  §8.3; 55.5 §10.4,§24.1; 55.6 §14.3,§22; 55.7 §9.6,§11.8; 55.8 §12.5
- **56** — 56.1 §3.2,§10.3,§12.12; 56.2 §3.2,§9.6,§11.8,§23.4
- **57** — 57.1 §11.1,§12.7,§14.5; 57.2 §2,§4.1,§4.2,§9.2; 57.3 §4.2,§12.4;
  57.4 §12.3,§12.4,§12.12,§19.1; 57.5 §2,§5.3,§6.5,§20; 57.6 §2,§6.5,§20;
  57.7 §14.4,§16.1; 57.8 §20,§22; 57.9 §3.7,§14.6,§18.1; 57.10 §2,§9.1,§14.1
- **58** — 58.1 §3.14,§8.3,§8.4,§11.9,§15.1,§18.2; 58.2 §12.6,§12.10; 58.3
  §3.15,§18.4; 58.4 §2,§14.1; 58.5 §2,§15.2,§18.1; 58.6 §4.6,§11.8; 58.7
  §2,§4.2,§15.2,§23.3; 58.8 §2,§13.3; 58.9 §4.2,§7.3,§14.1; 58.10 §4.6,§20;
  58.11 §18.4,§21.3; 58.12 §2,§3.7,§11.3,§14.6; 58.13 §8.5,§8.8,§9.2,§23.3;
  58.14 §3.2,§13.5,§19.4; 58.15 §5.5,§13.1,§19.3; 58.16 §13.1,§14.4; 58.17
  §7.3,§11.3; 58.18 §12.8; 58.19 §17.2; 58.20 §6.3,§21.1
- **59** — 59.1 §3.14,§4.2,§8.1,§11.2; 59.2 §4.2,§12.3; 59.3
  §3.4,§8.6,§14.3,§16.4; 59.4 §3.1,§11.2,§12.2,§14.1,§14.11,§16.4; 59.5
  §3.12,§7.3,§11.4; 59.6 §3.10,§12.12; 59.7 §3.15,§11.7,§13.3; 59.8
  §4.2,§5.1,§12.1,§12.8; 59.9 §3.3,§4.3,§13.5,§15.2; 59.10 §3.20,§4.2,§12.8;
  59.11 §3.15,§14.6; 59.12 §7.2,§19.1,§19.4; 59.13 §3.15,§8.6,§16.4,§18.3;
  59.14 §3.15,§4.4,§18.4,§23.7; 59.15 §9.1,§14.4,§16.3; 59.16
  §4.2,§11.1,§19.1; 59.17 §4.6,§12.11,§12.12,§16.7; 59.18 §4.2,§13.3; 59.19
  §3.15,§4.3,§13.3
- **60** — 60.1 §14.9; 60.2 §5.5,§13.1,§19.3; 60.3 §3.6,§3.18,§7.3,§15.2;
  60.4 §3.8,§3.18,§4.6,§15.2; 60.5 §3.12,§7.3,§14.1; 60.6 §2,§4.2,§14.1;
  60.7 §4.2,§7.3,§24.1; 60.8 §6.4,§14.3; 60.9 §18.1; 60.10 §8.1; 60.11
  §3.13,§4.2,§12.4; 60.12 §9.2,§16.4; 60.13 §2,§3.13,§9.5,§14.5; 60.14
  §13.5,§16.4; 60.15 §3.2,§4.5; 60.16 §2,§13.1; 60.17 §2,§8.1,§19.4; 60.18
  §2,§3.13,§14.4,§14.7,§23.4; 60.19 §3.9,§5.1,§7.1,§16.1,§17.1,§19.4,§24.1;
  60.20 §3.6,§4.2,§12.8,§14.7; 60.21
  §3.2,§3.4,§3.6,§8.2,§9.6,§10.3,§14.5,§23.7,§24.1; 60.22 §2,§5.3,§6.2,§23.2
- **61** — 61.1 §12.12; 61.2 §3.3,§6.3,§11.1,§21.2
- **62** — 62.1 §12.5; 62.2 §2,§3.8,§3.14,§7.3; 62.3 §2,§4.2,§9.1,§14.1;
  62.4 §2,§11.5,§14.4,§14.9,§23.2; 62.5 §6.2; 62.6 §13.5,§21.2; 62.7
  §3.14,§7.3,§8.3; 62.8 §18.3; 62.9 §9.1; 62.10 §4.2,§6.1,§21.3; 62.11
  §4.2,§6.1; 62.12 §4.2,§19.2; 62.13 §2,§6.4,§19.4; 62.14
  §6.3,§8.8,§9.6,§11.8,§14.6,§14.10,§23.4; 62.15 §6.5,§19.3; 62.16
  §7.3,§11.1,§12.4; 62.17 §4.2,§9.3,§11.5,§12.8,§14.1; 62.18 §12.4; 62.19
  §2,§4.2,§5.3,§12.4,§14.11,§16.4,§16.5; 62.20 §16.2; 62.21
  §3.12,§11.9,§23.1; 62.22 §19.1; 62.23 §4.5,§12.6; 62.24
  §3.20,§4.2,§12.4,§12.7,§12.11,§14.5; 62.25 §4.2,§16.1,§16.7; 62.26
  §12.7,§14.10,§23.3; 62.27 §4.2,§12.3,§12.11; 62.28 §9.3; 62.29 §9.3,§19.1;
  62.30 §3.6,§8.2,§15.2,§16.8; 62.31 §3.6,§14.5,§22,§23.2; 62.32 §2,§22;
  62.33 §3.6,§11.8,§14.1,§14.5
- **63** — 63.1 §8.8,§9.6,§11.7,§14.10; 63.2 §3.1,§8.7,§11.2,§11.7; 63.3
  §3.12,§13.3; 63.4 §2,§3.13,§12.2,§12.6,§12.12,§14.5; 63.5
  §2,§3.14,§7.3,§12.4; 63.6 §10.5; 63.7 §4.2,§5.5,§7.3,§12.15,§16.5; 63.8
  §4.2,§11.8,§12.3,§12.9,§14.5; 63.9 §2,§7.1,§11.3,§24.3; 63.10 §3.17,§16.3;
  63.11 §12.15,§19.2; 63.12 §3.1,§11.2; 63.13 §5.4,§8.1; 63.14
  §4.2,§11.1,§16.7; 63.15 §2,§14.2; 63.16
  §3.1,§4.2,§4.4,§9.3,§11.2,§11.5,§12.6,§14.5,§14.7,§15.2; 63.17 §8.1,§22
- **64** — 64.1 §3.1,§3.6,§4.2,§11.2,§11.7,§12.11,§14.5,§15.2; 64.2
  §3.17,§12.13,§16.3; 64.3 §5.1,§12.4; 64.4 §3.2,§8.4,§8.5,§9.6,§10.3,§23.2;
  64.5 §9.2,§12.3; 64.6 §8.6,§11.8,§12.3,§12.12,§14.5,§14.10,§22; 64.7
  §12.12,§14.11; 64.8 §3.8,§4.5,§9.2,§10.4,§12.12,§12.14; 64.9
  §4.5,§9.6,§19.1; 64.10 §3.17,§12.2,§12.3,§12.7,§12.13,§22,§23.3; 64.11
  §4.5,§22; 64.12 §13.3,§23.5
- **65** — 65.1 §12.12,§12.15,§23.4; 65.2 §3.20,§10.4,§12.7; 65.3 §6.1,§15.2
- **66** — 66.1 §2,§5.2,§9.2,§23.2; 66.2 §9.4,§22,§23.2
- **67** — 67.1 §3.9,§7.1,§17.1,§21.1,§22; 67.2 §14.5; 67.3 §11.1; 67.4
  §7.1; 67.5 §3.14,§8.3,§8.6,§11.8,§14.10; 67.6 §14.10,§22,§23.2; 67.7
  §3.14,§3.18,§8.1
- **68** — 68.1 §14.6,§14.10,§22,§23.2; 68.2 §5.2,§11.7,§14.4,§23.3; 68.3
  §14.3; 68.4 §12.1,§12.9; 68.5 §2,§15.2; 68.6 §5.5,§11.8,§14.4; 68.7 §15.2;
  68.8 §15.2; 68.9 §7.2; 68.10 §2,§3.11,§4.1,§4.2,§15.2,§16.7,§23.2; 68.11
  §16.3,§22; 68.12 §5.5,§12.12,§16.5; 68.13 §5.2,§10.1; 68.14 §2,§15.2;
  68.15 §15.2; 68.16 §5.1,§14.1; 68.17 §3.4,§8.1,§11.2
- **69** — 69.1 §16.1,§24.1; 69.2 §2,§3.11,§4.1,§23.3; 69.3 §6.6,§17.2; 69.4
  §2,§14.4,§23.2; 69.5 §6.4,§14.9,§14.10,§23.5; 69.6 §3.6,§5.3,§14.6; 69.7
  §9.1,§15.2; 69.8 §3.14,§8.3,§15.2,§21.1; 69.9 §6.5,§13.5; 69.10
  §5.4,§13.5,§21.1; 69.11 §13.1,§24.1; 69.12 §3.14,§9.5,§23.3,§24.3; 69.13
  §11.1,§24.1; 69.14 §1,§4.4,§14.10; 69.15 §14.6,§16.6,§23.4,§24.1
- **70** — 70.1 §6.2,§13.1; 70.2 §1,§2,§3.11,§4.1,§4.2,§11.1; 70.3
  §3.7,§14.9,§17.2; 70.4 §19.1,§20,§23.3; 70.5 §16.7,§24.1; 70.6
  §13,§13.2,§13.5,§21.3,§23.3,§23.4; 70.7 §12.12; 70.8 §2,§11.1; 70.9
  §14.3,§20,§24.1; 70.10 §2,§14.6,§20; 70.11 §3.7,§12.4,§12.10,§17.3; 70.12
  §4.6,§9.1,§12.3; 70.13 §4.6,§24.1; 70.14 §4.6; 70.15 §12.12; 70.16
  §3.19,§12.11,§12.14; 70.17 §2,§3.8,§3.18,§7.3; 70.18
  §2,§11.4,§14.4,§23.2,§24.1; 70.19 §3.2,§10.4,§14.5; 70.20
  §2,§3.17,§4.4,§16.1,§18.1,§24.1; 70.21 §4.3; 70.22 §12.12,§24.1
- **71** — 71.1 §3.13,§14.6; 71.2 §2,§3.18,§13.5; 71.3 §3.7,§14.9,§16.4;
  71.4 §13.2; 71.5 §12.3,§12.13,§23.3; 71.6 §4.5,§7.2,§12.14; 71.7
  §3.11,§4.1,§4.2,§12.12; 71.8 §2,§6.5,§19.3; 71.9 §14.4,§14.6,§15.2,§23.4;
  71.10 §3.2,§14.3,§14.10,§16.7,§20; 71.11 §1,§9.6; 71.12
  §5.1,§8.6,§16.1,§19.4; 71.13 §2,§3.4,§11.5; 71.14 §2,§3.12,§12.4,§14.5;
  71.15 §13.1; 71.16 §2,§16.1,§19.4; 71.17 §12.1,§19.4; 71.18
  §4.2,§6.5,§9.5,§19.1; 71.19 §6.4,§14.6; 71.20 §12.3; 71.21 §2,§3.4,§11.8;
  71.22 §8.6,§10.4,§14.10; 71.23 §2,§12.4,§12.6,§12.10,§16.3; 71.24
  §2,§3.8,§7.3; 71.25 §3.8,§4.6,§13.3; 71.26 §3.8,§3.18,§7.2,§23.3; 71.27
  §4.2,§11.6
- **72** — 72.1 §2,§3.1,§6.3,§11.2; 72.2 §3.1,§11.2,§23.5; 72.3 §3.1; 72.4
  §3.1; 72.5 §2,§3.1,§11.2
- **73** — 73.1 §16.3,§19.2; 73.2 §16.3,§19.2; 73.3 §2,§8.6,§16.1; 73.4
  §2,§13.2; 73.5 §3.14,§14.3,§14.5; 73.6 §2,§3.6,§14.5,§16.1,§23.5; 73.7
  §2,§3.10,§3.11,§4.1,§15.2; 73.8 §2,§9.4,§22,§23.2
- **74** — 74.1 §3.20,§24.1; 74.2 §2,§14.3,§14.8; 74.3 §10.2; 74.4 §11.2;
  74.5 §14.6; 74.6 §3.20,§24.1; 74.7 §24.1; 74.8 §13.2; 74.9 §12.4; 74.10
  §4.2; 74.11 §15.2; 74.12 §3.15,§24.1; 74.13 §14.2,§24.1
- **75** — 75.1 §12.12,§24.1; 75.2 §12.12,§24.1; 75.3 §12.12,§24.1
- **76** — 76.1 §24.1; 76.2 §3.15,§23.2; 76.3 §3.15,§23.2; 76.4 §18.4; 76.5
  §13.3; 76.6 §13.3; 76.7 §14.5; 76.8 §11.4; 76.9 §3.17; 76.10 §12.4; 76.11
  §12.4; 76.12 §11.1; 76.13 §17.2; 76.14 §15.2; 76.15 §3.17; 76.16 §3.17;
  76.17 §8.8; 76.18 §7.3,§14.7; 76.19 §12.8; 76.20 §15.2; 76.21 §6.5; 76.22
  §10.4; 76.23 §24.1; 76.24 §5.5,§23.1,§24.1; 76.25 §13.1,§24.1
- **77** — 77.1 §18.4,§24.1; 77.2 §4.4; 77.3 §3.7; 77.4 §7.2; 77.5 §13.4;
  77.6 §2; 77.7 §7.2; 77.8 §2; 77.9 §7.2; 77.10 §10.3; 77.11 §7.2; 77.12
  §3.5; 77.13 §18.4; 77.14 §13.3; 77.15 §13.1; 77.16 §11.8; 77.17 §6.1;
  77.18 §9.2; 77.19 §9.2; 77.20 §2,§9.2; 77.21 §12.7; 77.22 §12.7; 77.23
  §12.7; 77.24 §7.3; 77.25 §13.3,§13.4; 77.26 §13.2; 77.27 §24.1; 77.28
  §24.1; 77.29 §24.1; 77.30 §11.2; 77.31 §3.15; 77.32 §15.2; 77.33 §15.2;
  77.34 §4.4; 77.35 §23.4,§24.1
- **78** — 78.1 §3.15; 78.2 §14.1; 78.3 §7.3; 78.4 §17.2; 78.5 §15.2; 78.6
  §6.5; 78.7 §18.4; 78.8 §6.1,§17.2; 78.9 §14.1; 78.10 §6.2; 78.11 §6.3;
  78.12 §13.5; 78.13 §10.3; 78.14 §9.6; 78.15 §19.2; 78.16 §11.1; 78.17
  §7.3; 78.18 §19.1; 78.19 §12.7; 78.20 §2,§19.4; 78.21 §7.3; 78.22 §15.2;
  78.23 §12.3,§12.10; 78.24 §12.2; 78.25 §6.5; 78.26 §11.1; 78.27 §12.7;
  78.28 §3.7; 78.29 §11.1; 78.30 §3.15,§6.5,§14.1; 78.31 §16.8; 78.32 §12.2;
  78.33 §12.8; 78.34 §12.8; 78.35 §12.4; 78.36 §16.4; 78.37 §9.3; 78.38
  §3.2; 78.39 §14.3; 78.40 §12.12; 78.41 §16.1; 78.42 §16.3; 78.43 §17.2;
  78.44 §14.10; 78.45 §14.11; 78.46 §3.6; 78.47 §3.6; 78.48 §6.3; 78.49
  §21.3; 78.50 §3.10; 78.51 §19.3; 78.52 §3.5; 78.53 §9.3; 78.54 §18.2
- **79** — 79.1 §2,§4.2,§9.2,§15.2,§23.3; 79.2 §2,§15.2; 79.3
  §2,§15.2,§23.3; 79.4 §2
- **80** — 80.1 §9.1,§24.1; 80.2 §9.3,§15.2; 80.3 §14.6,§24.1; 80.4
  §9.1,§24.1; 80.5 §9.1,§13.2,§24.1; 80.6 §7.3; 80.7 §7.3; 80.8 §6.3; 80.9
  §19.4,§24.1; 80.10 §13.2; 80.11 §15.2; 80.12 §6.4; 80.13 §9.2; 80.14 §7.2;
  80.15 §13.2; 80.16 §12.3; 80.17 §16.2; 80.18 §14.6; 80.19 §6.4; 80.20
  §12.12; 80.21 §11.8; 80.22 §13.3; 80.23 §11.1; 80.24 §16.5; 80.25 §14.5;
  80.26 §16.5,§18.4; 80.27 §11.8; 80.28 §11.3; 80.29 §8.2; 80.30 §14.5;
  80.31 §11.5; 80.32 §16.3; 80.33 §3.12; 80.34 §13.3,§24.1; 80.35
  §8.2,§24.1; 80.36 §12.12,§24.1; 80.37 §12.12,§24.1; 80.38 §14.7,§24.1;
  80.39 §11.4,§14.7,§24.1; 80.40 §11.4,§24.1; 80.41 §16.1,§24.1; 80.42
  §19.4; 80.43 §14.2,§24.1; 80.44 §3.7,§24.1; 80.45 §14.7,§24.1
- **81** — 81.1 §5.2
- **82** — 82.1 §9.4,§24.1; 82.2 §9.4
- **83** — 83.1 §18.2
- **84** — 84.1 §12.3,§15.2,§24.1; 84.2 §12.4,§15.2; 84.3 §15.2; 84.4
  §15.2,§24.1; 84.5 §15.2,§24.1; 84.6 §12.7; 84.7 §15.2; 84.8 §12.7; 84.9
  §14.10,§15.2; 84.10 §15.2,§23.2; 84.11 §15.2; 84.12 §15.2; 84.13 §15.2;
  84.14 §15.2; 84.15 §15.2; 84.16 §15.2; 84.17 §15.2; 84.18 §15.2; 84.19
  §12.7,§15.2; 84.20 §15.2; 84.21 §15.2; 84.22 §15.2; 84.23 §15.2; 84.24
  §15.2; 84.25 §15.2; 84.26 §15.2; 84.27 §15.2; 84.28 §15.2; 84.29 §15.2;
  84.30 §15.2; 84.31 §15.2; 84.32 §15.2; 84.33 §15.2; 84.34 §15.2; 84.35
  §15.2; 84.36 §15.2; 84.37 §14.10,§15.2,§16.5,§22; 84.38 §15.2; 84.39
  §15.2; 84.40 §15.2,§24.1
- **85** — 85.1 §15.2,§16.3,§24.1; 85.2 §15.2,§24.1; 85.3 §15.2,§24.1; 85.4
  §15.2; 85.5 §15.2; 85.6 §11.8,§15.2; 85.7 §15.2; 85.8 §15.2; 85.9 §15.2;
  85.10 §15.2; 85.11 §15.2; 85.12 §15.2; 85.13 §15.2; 85.14 §15.2; 85.15
  §15.2; 85.16 §15.2; 85.17 §15.2; 85.18 §15.2; 85.19 §15.2; 85.20
  §12.3,§15.2; 85.21 §15.2,§21.2; 85.22 §15.2; 85.23 §15.2; 85.24 §15.2;
  85.25 §15.2; 85.26 §15.2; 85.27 §15.2; 85.28 §15.2; 85.29 §15.2; 85.30
  §15.2; 85.31 §15.2; 85.32 §23.2; 85.33 §15.2; 85.34 §15.2,§24.1
- **86** — 86.1 §5.2
- **87** — 87.1 §14.12,§24.1; 87.2 §14.12; 87.3 §14.12; 87.4 §14.12; 87.5
  §14.12; 87.6 §14.12; 87.7 §14.12,§24.1; 87.8 §3.6,§14.12,§24.1; 87.9
  §14.12; 87.10 §14.12; 87.11 §14.12; 87.12 §14.12; 87.13 §14.12; 87.14
  §14.12; 87.15 §14.12; 87.16 §14.12; 87.17 §14.12; 87.18 §14.12; 87.19
  §14.12; 87.20 §14.12; 87.21 §14.12; 87.22 §14.12; 87.23 §14.12; 87.24
  §14.12; 87.25 §14.12; 87.26 §14.12; 87.27 §14.12; 87.28 §14.12; 87.29
  §14.12; 87.30 §14.12; 87.31 §14.12; 87.32 §14.12; 87.33 §14.12; 87.34
  §14.12; 87.35 §14.12; 87.36 §14.12; 87.37 §14.12; 87.38 §14.12; 87.39
  §8.6,§14.12; 87.40 §14.12; 87.41 §14.12,§24.1; 87.42 §12.3,§14.12,§24.1;
  87.43 §14.12,§24.1
- **88** — 88.1 §3.2,§5.5,§10.1,§23.2; 88.2 §10.1,§21.1,§23.2; 88.3
  §2,§23.2; 88.4 §5.2,§14.3,§23.3; 88.5 §5.3,§23.3; 88.6 §8.7,§23.3; 88.7
  §2,§9.2,§15.2,§23.3; 88.8 §19.1,§23.3; 88.9 §11.5,§16.1,§17.3,§23.3; 88.10
  §3.2,§9.6,§11.8,§23.4; 88.11 §9.6,§23.4
- **89** — 89.1 §3.1,§11.2,§15.2,§24.1; 89.2 §15.2,§24.1; 89.3
  §15.2,§16.4,§24.1; 89.4 §15.2; 89.5 §15.2; 89.6 §15.2; 89.7 §15.2; 89.8
  §12.4,§15.2; 89.9 §15.2; 89.10 §3.17,§15.2,§16.1; 89.11 §15.2; 89.12
  §15.2; 89.13 §15.2; 89.14 §15.2; 89.15 §15.2; 89.16 §15.2; 89.17 §15.2;
  89.18 §15.2; 89.19 §15.2; 89.20 §15.2; 89.21 §15.2; 89.22 §15.2; 89.23
  §15.2; 89.24 §15.2; 89.25 §15.2; 89.26 §3.1,§11.2,§15.2,§24.1
- **90** — 90.1 §12.7,§23.3,§24.1; 90.2 §14.5,§23.5; 90.3 §13.2,§23.4,§24.1;
  90.4 §2,§11.5,§23.5,§24.1; 90.5 §14.9,§23.5,§24.1; 90.6 §16.8,§23.5,§24.1;
  90.7 §21.3,§23.6,§24.1; 90.8 §13.2,§18.4,§23.4,§24.1; 90.9 §21.2,§23.5;
  90.10 §2,§23.3,§24.1
- **91** — 91.1 §18.5; 91.2 §18.5; 91.3 §18.5; 91.4 §18.5; 91.5 §18.5; 91.6
  §18.5; 91.7 §18.5; 91.8 §18.5
- **92** — 92.1 §9.1,§24.1; 92.2 §9.1,§24.1; 92.3 §9.1,§24.1
- **93** — 93.1 §9.6,§24.1; 93.2 §9.6; 93.3 §9.6; 93.4 §9.6; 93.5
  §9.6,§23.7; 93.6 §9.6; 93.7 §14.6; 93.8 §7.2; 93.9 §7.3; 93.10 §7.1,§24.1
- **94** — 94.1 §12.5; 94.2 §14.4; 94.3 §14.6; 94.4 §16.1; 94.5 §12.14; 94.6
  §18.1
- **95** — 95.1 §21.2,§24.1; 95.2 §21.2; 95.3 §21.2; 95.4 §21.2; 95.5
  §21.2,§24.1
- **96** — 96.1 §3.6,§24.1; 96.2 §15.2,§24.1; 96.3 §7.3,§24.1; 96.4
  §5.2,§24.1; 96.5 §24.1
- **97** — 97.1 §3.12,§24.1; 97.2 §3.12; 97.3 §3.12; 97.4 §3.12,§24.1
- **98** — 98.1 §12.1,§24.1; 98.2 §12.1,§24.1
- **99** — 99.1 §3.17,§24.1; 99.2 §3.17,§11.2; 99.3 §3.17,§24.1
- **100** — 100.1 §3.15,§23.2,§24.1; 100.2 §3.15,§23.2,§24.1; 100.3
  §7.3,§24.1; 100.4 §3.15,§23.2,§24.1
- **101** — 101.1 §7.2,§24.1; 101.2 §21.1,§24.1; 101.3 §2,§21.1,§24.1
- **102** — 102.1 §14.12,§24.1; 102.2 §14.12; 102.3 §14.12; 102.4
  §6.1,§15.2; 102.5 §15.2; 102.6 §14.12; 102.7 §14.12; 102.8 §14.12,§24.1;
  102.9 §14.12,§24.1; 102.10 §14.12,§24.1; 102.11 §14.12,§24.1; 102.12
  §14.12,§24.1; 102.13 §14.12; 102.14 §14.12,§24.1; 102.15 §14.12,§24.1;
  102.16 §14.12,§24.1; 102.17 §14.12; 102.18 §14.12; 102.19 §14.12; 102.20
  §14.12; 102.21 §14.12; 102.22 §14.12; 102.23 §14.12; 102.24 §14.12; 102.25
  §14.12; 102.26 §14.12,§24.1
- **103** — 103.1 §14.12,§24.1; 103.2 §14.12,§24.1; 103.3 §14.12,§24.1;
  103.4 §14.12; 103.5 §14.12,§24.1; 103.6 §14.12,§24.1
- **104** — 104.1 §15.2,§24.1; 104.2 §24.1; 104.3 §11.7,§14.10,§23.4,§24.1;
  104.4 §4.5,§24.1; 104.5 §8.4; 104.6 §9.1; 104.7 §10.2,§14.10,§24.1; 104.8
  §16.8,§23.7,§24.1; 104.9 §10.4,§24.1; 104.10 §9.1; 104.11 §15.2; 104.12
  §15.2; 104.13 §15.2; 104.14 §7.3; 104.15 §7.3; 104.16 §4.4; 104.17
  §4.4,§24.1; 104.18 §4.4,§24.1; 104.19 §15.2,§24.1; 104.20 §15.2,§24.1
- **105** — 105.1 §15.2,§24.1; 105.2 §15.2; 105.3 §7.3; 105.4 §9.1; 105.5
  §15.2; 105.6 §7.3,§24.1
- **106** — 106.1 §15.2,§24.1; 106.2 §15.2; 106.3 §15.2; 106.4 §15.2; 106.5
  §15.2; 106.6 §15.2; 106.7 §15.2,§19.4; 106.8 §15.2; 106.9 §15.2,§24.1;
  106.10 §15.2,§24.1; 106.11 §15.2,§24.1; 106.12 §15.2; 106.13 §15.2; 106.14
  §15.2,§19.1; 106.15 §15.2; 106.16 §13.4,§15.2; 106.17 §15.2,§24.1; 106.18
  §15.2,§24.1; 106.19 §15.2,§24.1; 106.20 §4.4,§15.2; 106.21 §15.2; 106.22
  §15.2,§24.1
- **107** — 107.1 §15.2; 107.2 §15.2; 107.3 §15.2; 107.4 §15.2; 107.5 §15.2;
  107.6 §15.2,§24.3; 107.7 §15.2; 107.8 §15.2; 107.9 §11.4,§15.2; 107.10
  §15.2; 107.11 §15.2; 107.12 §15.2; 107.13 §15.2; 107.14 §15.2; 107.15
  §15.2; 107.16 §15.2; 107.17 §15.2; 107.18 §15.2; 107.19 §15.2; 107.20
  §15.2,§24.3; 107.21 §15.2; 107.22 §3.5,§15.2; 107.23 §15.2; 107.24 §15.2;
  107.25 §15.2,§24.3; 107.26 §15.2; 107.27 §15.2; 107.28 §15.2; 107.29
  §15.2,§24.3; 107.30 §12.8,§15.2,§24.3; 107.31 §15.2; 107.32 §15.2,§24.3;
  107.33 §15.2; 107.34 §15.2,§24.3
- **108** — 108.1 §18.2
- **109** — 109.1 §15.2,§24.1; 109.2 §15.2,§24.1; 109.3 §15.2,§24.1; 109.4
  §15.2,§24.1; 109.5 §15.2,§24.1; 109.6 §15.2,§24.1; 109.7 §15.2,§24.1;
  109.8 §15.2; 109.9 §15.2; 109.10 §15.2; 109.11 §3.19,§15.2,§21.2; 109.12
  §15.2; 109.13 §15.2; 109.14 §15.2; 109.15 §15.2; 109.16 §15.2; 109.17
  §15.2; 109.18 §15.2; 109.19 §15.2; 109.20 §15.2; 109.21 §15.2; 109.22
  §15.2; 109.23 §15.2; 109.24 §15.2; 109.25 §15.2; 109.26 §15.2; 109.27
  §15.2; 109.28 §15.2; 109.29 §15.2; 109.30 §15.2; 109.31 §15.2; 109.32
  §15.2; 109.33 §15.2; 109.34 §15.2; 109.35 §15.2; 109.36 §15.2; 109.37
  §11.1,§15.2; 109.38 §15.2; 109.39 §15.2,§24.1; 109.40 §15.2,§24.1; 109.41
  §15.2,§24.1; 109.42 §15.2; 109.43 §14.6,§15.2,§24.1; 109.44 §15.2,§24.1;
  109.45 §15.2,§24.1; 109.46 §15.2; 109.47 §15.2; 109.48 §15.2; 109.49
  §15.2; 109.50 §15.2,§24.1
- **110** — 110.1 §5.2
- **111** — 111.1 §20,§24.1; 111.2 §7.2,§20,§24.1; 111.3 §20,§24.1; 111.4
  §7.2,§20; 111.5 §11.7,§17.2,§24.1; 111.6 §17.2,§24.1; 111.7 §11.7,§24.1;
  111.8 §21.1,§24.1; 111.9 §21.1,§24.1; 111.10 §8.7,§10.2,§14.6,§24.1;
  111.11 §20; 111.12 §14.5,§19.4; 111.13 §6.5,§8.3,§19.4; 111.14 §13.3;
  111.15 §13.3; 111.16 §14.5; 111.17 §12.13,§19.4; 111.18 §14.6; 111.19
  §14.9,§18.4; 111.20 §12.8,§24.1; 111.21 §12.8,§24.1; 111.22 §8.7,§24.1;
  111.23 §16.3,§19.4; 111.24 §15.2; 111.25 §12.8; 111.26 §14.5; 111.27
  §15.2; 111.28 §8.2; 111.29 §14.5; 111.30 §15.2; 111.31 §15.2; 111.32
  §14.10; 111.33 §21.2; 111.34 §10.3; 111.35 §15.2; 111.36 §15.2; 111.37
  §12.13,§15.2; 111.38 §11.6; 111.39 §8.2; 111.40 §15.2; 111.41 §12.13;
  111.42 §10.3; 111.43 §15.2; 111.44 §12.13,§15.2; 111.45 §10.3,§15.2;
  111.46 §15.2,§24.1; 111.47 §14.5,§24.1; 111.48 §15.2,§18.4,§24.1; 111.49
  §15.2; 111.50 §7.2,§15.2; 111.51 §15.2,§24.1; 111.52 §9.2,§24.1; 111.53
  §16.1; 111.54 §14.10
- **112** — 112.1 §22; 112.2 §18.4; 112.3 §4.4; 112.4 §11.8; 112.5 §4.2;
  112.6 §12.1; 112.7 §9.6; 112.8 §13.2; 112.9 §7.3; 112.10 §8.2; 112.11
  §4.2; 112.12 §12.7; 112.13 §9.2; 112.14 §13.5; 112.15 §4.2; 112.16 §6.4;
  112.17 §4.4,§11.1; 112.18 §7.3; 112.19 §8.1; 112.20 §11.8,§12.9; 112.21
  §18.4; 112.22 §12.8; 112.23 §8.2; 112.24 §4.2; 112.25 §13.3; 112.26
  §12.12; 112.27 §14.1,§18.4; 112.28 §13.2; 112.29 §11.5; 112.30 §19.3;
  112.31 §14.6; 112.32 §8.1; 112.33 §4.4; 112.34 §10.4; 112.35 §18.4; 112.36
  §9.6; 112.37 §11.5; 112.38 §12.12; 112.39 §16.2; 112.40 §7.3; 112.41
  §10.4; 112.42 §9.2; 112.43 §6.4; 112.44 §9.2; 112.45 §7.3; 112.46
  §12.7,§12.10; 112.47 §9.6; 112.48 §13.5; 112.49 §9.2; 112.50 §12.9; 112.51
  §14.5; 112.52 §4.2; 112.53 §18.4; 112.54 §12.7; 112.55 §19.4; 112.56 §16.3
- **113** — 113.1 §3.12,§24.1; 113.2 §8.8,§9.6; 113.3 §14.6,§14.10; 113.4
  §14.10; 113.5 §12.2; 113.6 §8.2,§8.5,§11.5; 113.7 §11.2,§12.11; 113.8
  §11.8; 113.9 §11.7,§14.3; 113.10 §11.7,§12.8,§24.1,§24.3; 113.11 §12.12;
  113.12 §12.8; 113.13 §7.3; 113.14 §8.3,§9.5,§19.4; 113.15 §4.2,§12.3;
  113.16 §6.1; 113.17 §14.3,§16.1; 113.18 §9.3,§11.7; 113.19 §11.3; 113.20
  §4.2,§9.3; 113.21 §11.1; 113.22 §8.3,§11.5; 113.23 §3.5,§24.1; 113.24
  §3.18,§15.2,§19.4; 113.25 §15.2,§24.1; 113.26 §4.2; 113.27 §4.2,§6.2,§7.3;
  113.28 §12.5; 113.29 §12.4,§12.10; 113.30 §4.2,§6.1,§19.3; 113.31
  §11.2,§14.10; 113.32 §9.3; 113.33 §4.2; 113.34 §4.2,§6.5; 113.35
  §13.3,§19.1; 113.36 §4.2; 113.37 §8.5,§12.4; 113.38 §11.5; 113.39 §9.1;
  113.40 §6.2; 113.41 §4.2,§12.15; 113.42 §11.5,§13.2; 113.43 §12.4,§17.3;
  113.44 §16.6,§18.2; 113.45 §3.6,§17.2; 113.46 §16.3; 113.47 §7.3,§24.1;
  113.48 §12.4; 113.49 §8.2,§14.4,§16.8; 113.50 §13.5; 113.51 §12.11,§16.5;
  113.52 §14.7; 113.53 §19.4; 113.54 §6.1,§12.7; 113.55 §12.14; 113.56
  §12.7; 113.57 §12.12,§24.1; 113.58 §5.3; 113.59 §3.12,§12.7; 113.60
  §12.8,§24.1; 113.61 §14.4; 113.62 §6.1,§14.7; 113.63 §15.2; 113.64
  §7.3,§24.1; 113.65 §10.2,§12.4; 113.66 §3.2,§9.1; 113.67 §12.13; 113.68
  §12.13,§17.3,§24.1; 113.69 §6.1,§16.8,§24.1; 113.70 §3.4,§13.1,§16.8;
  113.71 §12.7; 113.72 §15.2,§19.4; 113.73 §13.3; 113.74 §14.7; 113.75
  §12.13; 113.76 §5.3,§12.12,§16.5; 113.77 §12.12,§24.1; 113.78
  §7.3,§12.9,§16.4; 113.79 §8.2,§9.3; 113.80 §19.1,§19.4; 113.81
  §9.3,§9.5,§24.1; 113.82 §4.4,§12.8; 113.83 §7.3,§12.11; 113.84
  §10.3,§16.1,§16.5,§24.1; 113.85 §7.2; 113.86 §12.7,§12.10,§24.1; 113.87
  §12.7,§24.1; 113.88 §13.1,§18.2; 113.89 §12.3,§16.3; 113.90 §12.9; 113.91
  §10.3; 113.92 §7.3,§16.4; 113.93 §12.7; 113.94 §15.2; 113.95 §10.4,§24.1;
  113.96 §12.8; 113.97 §10.3; 113.98 §14.5; 113.99 §6.1,§17.2,§24.1; 113.100
  §11.2,§20; 113.101 §12.13; 113.102 §12.4; 113.103 §3.2,§3.7,§16.3; 113.104
  §13.1; 113.105 §14.6; 113.106 §9.1,§10.2,§11.6; 113.107 §12.12; 113.108
  §16.6; 113.109 §9.2; 113.110 §9.1,§9.6; 113.111 §8.2,§16.4,§19.1; 113.112
  §10.5,§24.1; 113.113 §9.1,§10.5,§12.12,§16.5; 113.114 §9.2; 113.115 §21.3;
  113.116 §12.3,§14.8; 113.117 §18.4; 113.118 §15.2; 113.119 §4.4; 113.120
  §4.6,§12.8,§24.1; 113.121 §12.7; 113.122 §12.4; 113.123 §14.5; 113.124
  §15.2; 113.125 §12.7; 113.126 §14.5; 113.127 §19.4,§20; 113.128 §20;
  113.129 §3.6,§11.2; 113.130 §12.4; 113.131 §8.3,§9.3,§16.5; 113.132
  §3.18,§19.4; 113.133 §10.3; 113.134 §12.7,§12.14; 113.135 §12.7,§24.1;
  113.136 §9.2; 113.137 §11.5,§16.3; 113.138 §3.12,§16.4; 113.139
  §8.3,§21.1; 113.140 §10.2; 113.141 §7.3,§24.1; 113.142 §7.3,§24.1; 113.143
  §12.3,§16.5,§18.1; 113.144 §9.2,§9.5; 113.145 §9.2; 113.146 §12.7; 113.147
  §14.6; 113.148 §14.7; 113.149 §3.15,§10.2,§17.3; 113.150 §12.9; 113.151
  §7.2,§24.1; 113.152 §9.2; 113.153 §15.2; 113.154 §10.2,§11.6,§13.3;
  113.155 §12.8,§24.1
- **114** — 114.1 §9.4,§23.3,§24.1; 114.2 §9.4,§22,§24.1
- **115** — 115.1 §14.1; 115.2 §15.2; 115.3 §11.4,§15.2; 115.4 §15.2; 115.5
  §14.9,§15.2; 115.6 §15.2; 115.7 §15.2
- **116** — 116.1 §3.6,§11.8,§14.7; 116.2 §3.6,§14.7,§24.1; 116.3
  §13.2,§16.3; 116.4 §6.3,§19.4; 116.5 §6.1,§16.4; 116.6
  §3.7,§11.5,§18.1,§24.1; 116.7 §12.8; 116.8 §15.2,§19.4; 116.9 §3.20,§12.3;
  116.10 §3.17,§12.13; 116.11 §3.17,§12.3; 116.12 §3.6,§3.7,§14.7; 116.13
  §12.13; 116.14 §11.7; 116.15 §14.2; 116.16 §12.7,§16.1; 116.17 §15.2;
  116.18 §3.17,§15.2; 116.19 §13.5,§18.4; 116.20 §12.4; 116.21 §12.7,§12.8;
  116.22 §3.20; 116.23 §15.2; 116.24 §3.12,§13.1; 116.25 §3.12,§13.1; 116.26
  §11.4; 116.27 §6.2; 116.28 §9.4; 116.29 §9.4,§24.1; 116.30 §11.1,§15.2;
  116.31 §2,§9.1; 116.32 §12.5; 116.33 §13.4; 116.34 §13.3,§13.4,§24.1;
  116.35 §3.4,§12.2,§13.2; 116.36 §6.5,§16.4; 116.37 §6.1,§21.1; 116.38
  §6.1,§24.1; 116.39 §9.1; 116.40 §12.13,§14.8; 116.41
  §3.20,§12.13,§14.8,§24.1; 116.42 §12.13,§14.8,§24.1; 116.43 §12.4; 116.44
  §3.20,§12.8,§12.11,§24.1; 116.45 §12.3; 116.46 §15.2; 116.47 §15.2,§24.1;
  116.48 §14.6; 116.49 §15.2,§17.2; 116.50 §15.2,§24.1; 116.51 §15.2,§21.3;
  116.52 §8.4; 116.53 §14.12; 116.54 §15.2; 116.55 §15.2,§24.1; 116.56
  §3.12; 116.57 §3.12,§24.1; 116.58 §6.2,§11.1,§12.12,§14.2; 116.59 §9.6;
  116.60 §15.2; 116.61 §6.1,§11.8; 116.62 §13.2; 116.63 §7.3,§11.5,§16.1;
  116.64 §6.1; 116.65 §8.6; 116.66 §4.6,§11.8,§24.1; 116.67 §3.15,§18.4;
  116.68 §9.3; 116.69 §6.4; 116.70 §13.5,§18.4; 116.71 §8.4,§15.2; 116.72
  §12.11,§12.15; 116.73 §12.7; 116.74 §3.7,§3.20,§12.13; 116.75
  §8.6,§11.8,§18.4; 116.76 §11.4,§19.4; 116.77 §7.2; 116.78 §9.6,§16.4;
  116.79 §6.4,§15.2; 116.80 §6.2,§9.1; 116.81 §9.6; 116.82 §9.3; 116.83
  §12.4; 116.84 §12.4; 116.85 §12.5; 116.86 §12.12; 116.87 §11.7,§13.5;
  116.88 §11.7,§24.1; 116.89 §6.2,§11.8,§16.3; 116.90 §15.2; 116.91 §6.5;
  116.92 §3.15,§18.4; 116.93 §3.4,§6.2; 116.94 §14.10; 116.95 §4.6,§12.7;
  116.96 §10.4,§17.2; 116.97 §6.3,§11.2; 116.98 §6.3,§24.1; 116.99 §14.1;
  116.100 §11.7; 116.101 §11.1; 116.102 §7.3,§11.5; 116.103 §13.4; 116.104
  §11.7,§14.6; 116.105 §12.11,§13.2; 116.106 §10.4; 116.107 §13.2; 116.108
  §10.4; 116.109 §7.3; 116.110 §9.3; 116.111 §13.4; 116.112 §14.1; 116.113
  §3.4,§9.3,§16.1; 116.114 §10.4; 116.115 §4.6; 116.116 §3.17,§15.2; 116.117
  §3.20,§11.7,§12.8; 116.118 §6.3,§17.2; 116.119 §8.3,§13.1,§16.1; 116.120
  §6.1,§11.7; 116.121 §11.2,§12.2; 116.122 §6.2,§6.5; 116.123 §7.2; 116.124
  §9.6; 116.125 §6.1,§11.8; 116.126 §8.3,§11.8; 116.127 §8.3,§15.2; 116.128
  §14.10; 116.129 §14.10,§24.1; 116.130 §14.10,§24.1; 116.131 §6.5; 116.132
  §7.3; 116.133 §12.2; 116.134 §3.4; 116.135 §14.4; 116.136 §8.3; 116.137
  §8.3; 116.138 §3.20,§7.3,§12.8,§12.11
- **117** — 117.1 §8.3,§10.2,§23.7,§24.1; 117.2 §8.3,§10.2; 117.3
  §8.1,§10.2,§24.1; 117.4 §10.2; 117.5 §11.6; 117.6 §10.2
- **118** — 118.1 §21.1,§24.1; 118.2 §5.3,§5.4,§14.2; 118.3
  §5.4,§21.1,§24.1; 118.4 §21.1,§24.1
- **119** — 119.1 §2,§3.7,§7.1,§14.7,§23.4,§24.1; 119.2
  §2,§3.7,§7.1,§11.4,§24.1; 119.3 §7.1,§24.1; 119.4 §3.7,§7.1,§24.1
- **120** — 120.1 §14.10
- **121** — 121.1 §7.3,§16.7; 121.2 §10.5; 121.3 §14.12,§24.1; 121.4
  §12.3,§12.10; 121.5 §12.8; 121.6 §3.8,§3.13,§10.3; 121.7 §4.6; 121.8
  §12.5,§12.12; 121.9 §8.3; 121.10 §14.1,§14.5; 121.11 §15.2; 121.12
  §4.5,§9.4; 121.13 §15.2; 121.14 §3.4,§3.19,§12.11; 121.15 §14.1; 121.16
  §14.1; 121.17 §3.4,§14.5; 121.18 §14.3; 121.19 §3.22,§24.1; 121.20
  §11.7,§24.1; 121.21 §8.4; 121.22 §3.4,§6.5,§10.2,§12.8,§14.1; 121.23
  §16.6; 121.24 §3.20,§12.12,§14.1; 121.25 §3.4,§10.2; 121.26 §4.4; 121.27
  §3.4,§10.2,§14.5,§14.8; 121.28 §3.4,§4.4; 121.29 §10.4; 121.30
  §4.5,§8.4,§11.1,§12.8; 121.31 §8.4,§12.8; 121.32 §15.2; 121.33 §12.13;
  121.34 §11.1; 121.35 §3.4,§10.2,§12.8; 121.36 §21.3; 121.37 §4.4,§24.1;
  121.38 §18.1; 121.39 §7.1,§7.2; 121.40 §12.8; 121.41 §4.6,§12.8,§14.1;
  121.42 §4.6,§24.1; 121.43 §7.2; 121.44 §3.4,§14.1; 121.45
  §6.1,§12.10,§14.1,§16.4; 121.46 §8.4; 121.47 §15.2; 121.48 §3.13,§9.1;
  121.49 §12.10; 121.50 §12.6,§12.8; 121.51 §11.3; 121.52 §11.2; 121.53
  §14.10; 121.54 §14.10; 121.55 §11.7,§12.13; 121.56 §4.6,§12.3; 121.57
  §10.5; 121.58 §15.2; 121.59 §3.4,§24.1; 121.60 §6.1; 121.61 §9.5,§14.10;
  121.62 §8.4; 121.63 §3.15,§11.8; 121.64 §3.4,§15.2; 121.65 §3.13,§9.6;
  121.66 §9.4,§11.1; 121.67 §9.6,§13.2; 121.68 §9.3; 121.69 §9.3; 121.70
  §7.3,§18.4; 121.71 §14.10,§18.4; 121.72 §8.3,§11.5; 121.73 §13.5; 121.74
  §3.5; 121.75 §3.5,§24.1; 121.76 §7.2,§12.10; 121.77 §9.3; 121.78 §16.3;
  121.79 §3.15,§15.2; 121.80 §3.2,§3.4,§8.1,§14.5; 121.81 §3.6,§24.1; 121.82
  §12.9; 121.83 §12.9; 121.84 §19.1; 121.85 §9.5,§9.6; 121.86 §11.1,§12.8;
  121.87 §3.22,§17.2; 121.88 §3.22,§24.1; 121.89 §3.13,§11.1; 121.90
  §13.2,§18.4; 121.91 §14.5; 121.92 §8.4; 121.93 §12.10,§18.4; 121.94 §7.3;
  121.95 §3.20; 121.96 §12.13; 121.97 §12.3; 121.98 §10.5; 121.99 §9.6;
  121.100 §16.3; 121.101 §18.4; 121.102 §9.1; 121.103 §12.8,§14.3,§14.5;
  121.104 §11.1; 121.105 §3.4,§6.1,§14.1; 121.106 §12.8; 121.107 §10.2;
  121.108 §10.2,§24.1; 121.109 §12.3,§14.5; 121.110 §9.1; 121.111 §14.4;
  121.112 §11.1; 121.113 §7.3; 121.114 §12.10,§17.2; 121.115 §8.4; 121.116
  §3.4; 121.117 §19.4; 121.118 §3.2,§3.6,§8.1; 121.119 §9.6,§18.1,§21.3;
  121.120 §3.2,§8.1,§24.1; 121.121 §8.1,§24.1; 121.122 §6.4; 121.123
  §7.2,§9.1; 121.124 §12.6; 121.125 §3.2,§11.6; 121.126 §7.3; 121.127
  §7.3,§24.1; 121.128 §9.6; 121.129 §9.6,§24.1; 121.130 §14.5,§17.2; 121.131
  §14.5,§24.1; 121.132 §12.12; 121.133 §3.20,§24.1; 121.134 §9.3; 121.135
  §7.3,§9.1; 121.136 §12.6,§14.1,§16.4; 121.137 §12.3; 121.138 §3.4,§14.5;
  121.139 §19.4; 121.140 §12.6,§12.10; 121.141 §14.5; 121.142 §14.1; 121.143
  §3.4,§14.8; 121.144 §10.4,§18.4; 121.145 §4.5,§10.4; 121.146 §10.4,§24.1;
  121.147 §3.2,§11.2; 121.148 §3.6,§15.2; 121.149 §12.5; 121.150
  §12.8,§24.1; 121.151 §11.1,§14.3,§14.9; 121.152 §15.2; 121.153 §7.2,§16.7;
  121.154 §16.7,§24.1; 121.155 §3.20,§12.9,§12.11; 121.156 §11.7; 121.157
  §12.13; 121.158 §3.20,§12.5; 121.159 §12.3,§12.5,§12.9; 121.160
  §12.3,§12.5; 121.161 §12.3,§24.1; 121.162 §3.4,§17.2; 121.163 §15.2;
  121.164 §10.4; 121.165 §15.2; 121.166 §14.3,§17.3; 121.167 §12.12,§16.4;
  121.168 §13.2; 121.169 §11.1; 121.170 §16.2; 121.171 §16.7; 121.172 §11.8;
  121.173 §3.2,§8.1; 121.174 §3.5,§4.5; 121.175 §7.3,§24.1; 121.176 §9.3;
  121.177 §14.10; 121.178 §14.10; 121.179 §2,§12.7,§14.5; 121.180 §7.2,§24.1
- **122** — 122.1 §3.22; 122.2 §3.22; 122.3 §12.8; 122.4 §12.9; 122.5 §16.2;
  122.6 §13.5; 122.7 §17.2; 122.8 §13.1; 122.9 §24.1; 122.10 §24.1; 122.11
  §15.1; 122.12 §12.6; 122.13 §16.3; 122.14 §24.1; 122.15 §13.2; 122.16
  §12.13; 122.17 §12.9; 122.18 §4.6; 122.19 §14.4; 122.20 §16.4; 122.21
  §18.4; 122.22 §12.7; 122.23 §12.10; 122.24 §12.13; 122.25 §12.7; 122.26
  §14.6; 122.27 §12.12; 122.28 §12.12; 122.29 §9.1; 122.30 §13.4; 122.31
  §6.1; 122.32 §11.7; 122.33 §7.3; 122.34 §9.4; 122.35 §7.3; 122.36 §14.5;
  122.37 §19.2; 122.38 §11.7; 122.39 §11.1; 122.40 §19.1; 122.41 §18.4;
  122.42 §6.5; 122.43 §19.1; 122.44 §10.4; 122.45 §10.4; 122.46 §16.5;
  122.47 §16.1; 122.48 §16.6; 122.49 §6.1; 122.50 §9.2; 122.51 §7.2; 122.52
  §12.11; 122.53 §11.7; 122.54 §15.2; 122.55 §14.9; 122.56 §14.4; 122.57
  §17.2; 122.58 §16.3; 122.59 §6.5; 122.60 §8.1; 122.61 §12.6; 122.62
  §12.4,§24.1; 122.63 §18.4; 122.64 §13.2; 122.65 §9.2; 122.66 §12.3; 122.67
  §14.6; 122.68 §11.7; 122.69 §24.1; 122.70 §13.3; 122.71 §11.1; 122.72
  §19.3; 122.73 §11.1; 122.74 §4.5,§12.11; 122.75 §12.7; 122.76 §11.1;
  122.77 §24.1; 122.78 §24.1; 122.79 §8.4; 122.80 §19.4; 122.81 §8.4; 122.82
  §11.1; 122.83 §19.4; 122.84 §3.12,§4.5; 122.85 §3.12,§4.5; 122.86 §4.5;
  122.87 §9.2; 122.88 §21.3; 122.89 §11.8; 122.90 §14.2; 122.91 §7.3; 122.92
  §8.4; 122.93 §17.2; 122.94 §13.3,§13.4; 122.95 §12.11; 122.96 §12.8;
  122.97 §3.20; 122.98 §11.8; 122.99 §13.2; 122.100 §11.3; 122.101 §14.3;
  122.102 §24.1; 122.103 §11.2; 122.104 §9.3; 122.105 §12.3; 122.106 §12.9;
  122.107 §14.10; 122.108 §11.4; 122.109 §24.1; 122.110 §16.1; 122.111
  §12.14; 122.112 §9.6; 122.113 §14.1; 122.114 §8.7; 122.115 §24.1; 122.116
  §19.1; 122.117 §15.2; 122.118 §11.8; 122.119 §8.4; 122.120 §16.5; 122.121
  §24.1; 122.122 §17.2; 122.123 §14.4; 122.124 §12.12; 122.125 §14.1;
  122.126 §12.13; 122.127 §12.2; 122.128 §9.2; 122.129 §12.3; 122.130 §11.7;
  122.131 §13.3; 122.132 §15.2; 122.133 §12.11; 122.134 §3.4; 122.135 §7.3;
  122.136 §7.3; 122.137 §15.1; 122.138 §14.1; 122.139 §10.4,§14.6; 122.140
  §11.1; 122.141 §13.5; 122.142 §9.3; 122.143 §13.2; 122.144 §16.7; 122.145
  §15.2; 122.146 §12.2; 122.147 §11.8; 122.148 §13.5; 122.149 §6.1; 122.150
  §14.5; 122.151 §8.4; 122.152 §6.1; 122.153 §14.4; 122.154 §7.1; 122.155
  §7.1,§24.1; 122.156 §14.6; 122.157 §19.4; 122.158 §11.6; 122.159 §11.8;
  122.160 §12.8; 122.161 §14.1; 122.162 §6.2; 122.163 §9.1; 122.164 §8.6;
  122.165 §9.5; 122.166 §8.3; 122.167 §24.1; 122.168 §12.3; 122.169 §9.6;
  122.170 §14.4; 122.171 §19.3; 122.172 §9.1; 122.173 §19.4; 122.174 §12.3;
  122.175 §12.3; 122.176 §12.3; 122.177 §19.4; 122.178 §12.14; 122.179 §4.6;
  122.180 §4.3; 122.181 §12.7,§14.5; 122.182 §19.4; 122.183 §9.4; 122.184
  §8.4; 122.185 §11.2; 122.186 §11.5; 122.187 §3.20; 122.188 §12.3; 122.189
  §12.9; 122.190 §14.5; 122.191 §16.6; 122.192 §9.6; 122.193 §11.8; 122.194
  §13.4; 122.195 §13.5; 122.196 §4.6; 122.197 §3.7; 122.198 §24.1; 122.199
  §5.4; 122.200 §21.3; 122.201 §21.3; 122.202 §7.3; 122.203 §16.5; 122.204
  §16.7; 122.205 §4.6; 122.206 §13.2; 122.207 §11.8; 122.208 §6.5; 122.209
  §12.13; 122.210 §14.8; 122.211 §14.3; 122.212 §12.3; 122.213 §2,§19.4;
  122.214 §12.4,§12.10,§12.12,§16.4,§24.1; 122.215 §7.1,§24.1
- **123** — 123.1 §3.12
- **124** — 124.1 §15.2; 124.2 §9.2,§10.3,§10.4; 124.3 §4.6,§6.4; 124.4
  §3.6,§12.8; 124.5 §13.3,§18.4; 124.6 §6.1,§20; 124.7 §7.3,§24.1; 124.8
  §12.11,§14.5; 124.9 §16.6; 124.10 §3.8; 124.11 §11.3; 124.12 §9.1; 124.13
  §7.3; 124.14 §13.4; 124.15 §12.8,§12.14; 124.16 §12.8,§16.4; 124.17
  §3.14,§6.2; 124.18 §12.3,§14.8; 124.19 §14.2; 124.20 §9.6; 124.21
  §7.3,§11.1; 124.22 §13.2,§14.6; 124.23 §24.1; 124.24 §14.6; 124.25
  §3.13,§3.20; 124.26 §14.2,§24.1; 124.27 §13.2; 124.28 §14.9; 124.29
  §12.14; 124.30 §3.15,§14.6; 124.31 §2,§14.5; 124.32 §10.3; 124.33
  §8.1,§10.2; 124.34 §12.11; 124.35 §13.3; 124.36 §14.2; 124.37 §12.8;
  124.38 §14.7; 124.39 §10.5; 124.40 §11.4; 124.41 §6.4,§15.2; 124.42
  §3.2,§10.2,§14.6,§24.1; 124.43 §12.11; 124.44 §6.5,§8.2; 124.45
  §8.1,§18.2; 124.46 §18.2,§24.1; 124.47 §19.4; 124.48 §12.11; 124.49 §6.1;
  124.50 §24.1; 124.51 §13.2; 124.52 §3.20,§9.6; 124.53 §3.22; 124.54 §3.20;
  124.55 §16.4; 124.56 §12.5,§12.13; 124.57 §24.1; 124.58 §12.15; 124.59
  §12.8; 124.60 §14.8,§20; 124.61 §12.9; 124.62 §24.1; 124.63 §3.19,§12.7;
  124.64 §9.4; 124.65 §13.1; 124.66 §15.2; 124.67 §12.13; 124.68 §16.8;
  124.69 §12.10; 124.70 §12.4; 124.71 §11.2; 124.72 §13.2,§19.4; 124.73
  §5.5,§13.1; 124.74 §12.7; 124.75 §3.6,§3.18; 124.76 §16.4; 124.77 §7.2;
  124.78 §11.2; 124.79 §10.4; 124.80 §9.1; 124.81 §8.6; 124.82 §14.10;
  124.83 §10.2,§11.7; 124.84 §10.5; 124.85 §14.6; 124.86 §12.13; 124.87
  §12.1; 124.88 §12.1,§24.1; 124.89 §12.1,§24.1; 124.90 §6.2; 124.91
  §3.3,§9.6; 124.92 §11.1,§12.8; 124.93 §11.1; 124.94 §11.2,§14.3; 124.95
  §8.6; 124.96 §11.3; 124.97 §4.5; 124.98 §24.1; 124.99 §16.1; 124.100
  §5.2,§14.5; 124.101 §24.1; 124.102 §3.12,§8.4,§12.5; 124.103 §11.2;
  124.104 §7.2,§13.4; 124.105 §4.4,§6.2,§6.4; 124.106 §11.6; 124.107
  §12.8,§14.3; 124.108 §8.4; 124.109 §5.5,§7.3; 124.110 §11.8; 124.111
  §19.2,§19.3; 124.112 §6.5; 124.113 §13.3,§13.4; 124.114 §24.1; 124.115
  §9.1,§12.8; 124.116 §14.5; 124.117 §8.4; 124.118 §12.3,§14.1; 124.119
  §12.14; 124.120 §15.1; 124.121 §12.6,§12.9; 124.122 §12.9,§12.13,§24.1;
  124.123 §11.4; 124.124 §9.3; 124.125 §16.2; 124.126 §9.5,§14.3; 124.127
  §3.12; 124.128 §3.17,§12.13; 124.129 §12.3; 124.130 §9.1,§13.4; 124.131
  §7.3,§16.3; 124.132 §16.6,§16.8; 124.133 §12.3; 124.134 §3.20,§17.2;
  124.135 §16.8; 124.136 §13.4; 124.137 §12.13; 124.138 §14.9; 124.139 §8.6;
  124.140 §3.2,§10.3; 124.141 §10.3,§24.1; 124.142 §8.7,§19.4; 124.143
  §12.11; 124.144 §9.3; 124.145 §14.3; 124.146 §14.10; 124.147 §11.4,§14.8;
  124.148 §11.8,§19.3; 124.149 §9.1,§9.5,§12.3; 124.150 §3.7,§16.6; 124.151
  §13.2; 124.152 §9.1; 124.153 §9.6; 124.154 §9.6,§24.1; 124.155 §9.3,§18.2;
  124.156 §15.2; 124.157 §13.4; 124.158 §11.1,§15.2; 124.159 §13.2,§18.4;
  124.160 §16.2; 124.161 §14.1; 124.162 §19.1; 124.163 §24.1; 124.164 §15.1;
  124.165 §9.2; 124.166 §4.4; 124.167 §10.5; 124.168 §19.4; 124.169 §4.4;
  124.170 §9.6; 124.171 §12.8; 124.172 §21.1; 124.173 §21.1,§24.1; 124.174
  §16.2; 124.175 §7.3; 124.176 §12.14; 124.177 §9.2,§12.14; 124.178 §9.1;
  124.179 §11.1; 124.180 §12.13; 124.181 §9.3; 124.182 §14.5; 124.183 §13.3;
  124.184 §14.5; 124.185 §4.2; 124.186 §7.3,§9.5; 124.187 §14.4; 124.188
  §17.2; 124.189 §6.1; 124.190 §6.1; 124.191 §3.18; 124.192 §16.8; 124.193
  §12.9; 124.194 §12.3,§24.1; 124.195 §12.12; 124.196 §19.1; 124.197 §7.3;
  124.198 §12.11,§13.2; 124.199 §13.1; 124.200 §10.3; 124.201 §21.3; 124.202
  §21.3,§24.1; 124.203 §11.6; 124.204 §11.6,§24.1; 124.205 §17.3; 124.206
  §24.1; 124.207 §9.2; 124.208 §11.1; 124.209 §12.12; 124.210 §8.1; 124.211
  §12.3; 124.212 §16.1; 124.213 §8.4; 124.214 §4.2; 124.215 §3.20; 124.216
  §17.2; 124.217 §24.1; 124.218 §17.2,§24.1; 124.219 §9.3,§12.3; 124.220
  §3.7; 124.221 §16.4; 124.222 §11.8; 124.223 §12.3; 124.224 §9.1; 124.225
  §12.7; 124.226 §14.8; 124.227 §11.4; 124.228 §8.4; 124.229 §12.3; 124.230
  §7.2,§11.1; 124.231 §9.5,§13.2; 124.232 §10.5; 124.233 §9.2; 124.234
  §16.4; 124.235 §5.2,§24.1; 124.236 §3.20,§10.4,§17.2; 124.237 §10.4;
  124.238 §6.2; 124.239 §14.6; 124.240 §8.1; 124.241 §6.3; 124.242 §24.1;
  124.243 §10.3; 124.244 §12.11; 124.245 §12.12; 124.246 §13.3; 124.247
  §11.2; 124.248 §10.5; 124.249 §11.2,§13.3; 124.250 §12.14; 124.251
  §4.6,§14.8; 124.252 §4.6,§12.13,§24.1; 124.253 §12.2,§12.4,§14.8; 124.254
  §19.3; 124.255 §16.4; 124.256 §10.3; 124.257 §9.1,§19.2; 124.258 §11.6;
  124.259 §11.4; 124.260 §10.4; 124.261 §13.2,§13.3; 124.262 §7.3; 124.263
  §14.6; 124.264 §16.8; 124.265 §16.8; 124.266 §12.8; 124.267 §14.4; 124.268
  §14.9; 124.269 §15.2
- **125** — 125.1 §4.3,§13.2,§13.3; 125.2 §8.6,§14.10; 125.3 §14.10; 125.4
  §22; 125.5 §12.7; 125.6 §9.1; 125.7 §13.4; 125.8 §14.8; 125.9 §3.12;
  125.10 §14.9; 125.11 §19.4; 125.12 §2,§8.3,§21.1; 125.13 §10.4; 125.14
  §12.13; 125.15 §3.4,§8.2; 125.16 §11.4; 125.17 §11.3,§11.4; 125.18
  §2,§3.9,§17.3,§23.3; 125.19 §15.2; 125.20 §15.1; 125.21 §11.5,§12.10;
  125.22 §3.12; 125.23 §13.2; 125.24 §14.4,§14.9; 125.25 §3.12,§3.15; 125.26
  §9.3; 125.27 §15.2; 125.28 §13.4; 125.29 §13.4; 125.30 §7.3; 125.31
  §12.10,§12.11; 125.32 §6.2,§16.6; 125.33 §14.6; 125.34 §17.2; 125.35
  §18.2; 125.36 §22; 125.37 §18.2; 125.38 §7.3; 125.39 §15.1; 125.40 §9.1;
  125.41 §8.2,§11.3; 125.42 §10.3,§14.8; 125.43 §13.1; 125.44 §6.5,§14.11;
  125.45 §6.1,§9.6; 125.46 §9.6; 125.47 §16.4; 125.48 §16.2; 125.49
  §14.3,§14.5,§14.8; 125.50 §14.8; 125.51 §19.3; 125.52 §13.2; 125.53
  §11.1,§12.8; 125.54 §10.3; 125.55 §16.4; 125.56 §3.15,§11.1,§14.9; 125.57
  §11.8; 125.58 §12.10; 125.59 §14.9,§15.2,§19.3; 125.60 §12.8; 125.61
  §19.1; 125.62 §18.2; 125.63 §6.2,§14.8,§19.4; 125.64 §14.8; 125.65 §14.10;
  125.66 §11.1; 125.67 §13.3; 125.68 §12.3; 125.69 §6.5,§14.4; 125.70 §6.1;
  125.71 §9.6,§20; 125.72 §8.4,§15.2; 125.73 §11.8; 125.74 §12.10,§12.13;
  125.75 §15.2; 125.76 §10.4,§21.3; 125.77 §3.9,§11.5,§17.3; 125.78
  §12.3,§12.15; 125.79 §13.5; 125.80 §8.2,§12.8; 125.81 §12.8; 125.82
  §12.12; 125.83 §18.4; 125.84 §9.6,§14.8; 125.85 §14.9; 125.86 §13.1;
  125.87 §14.10; 125.88 §6.1,§14.4; 125.89 §12.11; 125.90 §12.3,§12.4;
  125.91 §12.3; 125.92 §19.4; 125.93 §6.5; 125.94 §9.2,§14.5; 125.95 §14.2;
  125.96 §12.8; 125.97 §21.3; 125.98 §14.10; 125.99 §15.2; 125.100 §14.8;
  125.101 §14.3,§14.6; 125.102 §12.8; 125.103 §12.8; 125.104 §11.2; 125.105
  §12.4; 125.106 §9.1,§11.3; 125.107 §3.4; 125.108 §3.15,§8.1,§18.4; 125.109
  §16.1; 125.110 §12.7; 125.111 §12.7,§12.13; 125.112 §6.1,§11.2,§16.6;
  125.113 §21.3; 125.114 §14.9; 125.115 §9.6; 125.116 §14.9; 125.117 §8.6;
  125.118 §16.2; 125.119 §12.11,§14.9; 125.120 §12.8; 125.121 §12.2,§12.12;
  125.122 §18.4; 125.123 §9.3; 125.124 §3.4; 125.125
  §8.3,§12.9,§12.11,§21.1; 125.126 §7.2; 125.127 §14.10,§15.2; 125.128
  §12.13; 125.129 §7.3; 125.130 §14.9; 125.131 §12.12; 125.132 §12.11;
  125.133 §6.5,§14.9; 125.134 §3.12,§3.15,§4.4; 125.135 §3.12,§10.4; 125.136
  §13.4; 125.137 §16.5; 125.138 §12.8; 125.139 §12.3; 125.140 §14.6; 125.141
  §16.4; 125.142 §16.4; 125.143 §7.3; 125.144 §14.10; 125.145 §11.7; 125.146
  §8.4; 125.147 §13.3; 125.148 §9.3; 125.149 §9.3; 125.150 §7.2,§20; 125.151
  §4.6,§14.5; 125.152 §14.10; 125.153 §6.2,§8.2; 125.154 §11.4; 125.155
  §11.4,§14.9; 125.156 §11.1; 125.157 §14.6; 125.158 §16.5; 125.159 §16.5;
  125.160 §11.4,§12.2,§14.9,§15.2; 125.161 §11.5; 125.162 §8.7,§11.7;
  125.163 §8.7; 125.164 §8.7; 125.165 §3.17,§9.1; 125.166 §11.3,§12.13;
  125.167 §14.4,§18.4; 125.168 §8.6,§14.10; 125.169 §9.6,§10.3; 125.170
  §10.3; 125.171 §8.2,§9.1,§11.2; 125.172 §11.1; 125.173 §15.2; 125.174
  §12.4; 125.175 §13.2,§18.4; 125.176 §11.7; 125.177 §9.1; 125.178 §14.10;
  125.179 §7.3; 125.180 §15.1; 125.181 §3.17; 125.182 §11.8; 125.183 §16.1;
  125.184 §6.1,§13.5; 125.185 §14.4; 125.186 §13.5; 125.187 §14.5; 125.188
  §15.2; 125.189 §9.1; 125.190 §8.1; 125.191 §4.4; 125.192 §17.3; 125.193
  §12.6; 125.194 §9.3,§11.1; 125.195 §12.8; 125.196 §9.1,§14.6,§18.1;
  125.197 §18.1; 125.198 §17.2; 125.199 §7.2; 125.200 §12.13,§14.8; 125.201
  §12.13; 125.202 §14.2; 125.203 §11.2; 125.204 §14.4; 125.205 §4.4; 125.206
  §21.3,§23.6; 125.207 §6.2,§14.10; 125.208 §16.2; 125.209 §6.1,§10.4;
  125.210 §14.10; 125.211 §12.14; 125.212 §16.6; 125.213 §16.6; 125.214
  §11.7,§16.6; 125.215 §16.6; 125.216 §16.6; 125.217 §16.6; 125.218 §16.6;
  125.219 §16.6; 125.220 §16.6; 125.221 §16.6; 125.222 §13.2; 125.223 §8.6;
  125.224 §4.3,§13.2; 125.225 §14.7; 125.226 §9.3; 125.227 §14.9,§19.4;
  125.228 §6.5; 125.229 §14.6; 125.230 §8.7; 125.231 §6.1,§17.2; 125.232
  §12.9; 125.233 §9.1; 125.234 §14.9,§14.10; 125.235 §12.11; 125.236 §15.2;
  125.237 §9.1; 125.238 §9.1; 125.239 §9.3,§12.10; 125.240 §14.8; 125.241
  §14.11; 125.242 §14.10; 125.243 §11.8; 125.244 §14.9,§15.2; 125.245
  §12.7,§12.8; 125.246 §14.5; 125.247 §20
- **126** — 126.1 §14.6; 126.2 §5.1; 126.3 §14.10; 126.4 §21.1; 126.5 §14.7;
  126.6 §3.17; 126.7 §7.3,§16.1; 126.8 §3.15; 126.9 §13.3; 126.10 §19.4;
  126.11 §3.2; 126.12 §12.4,§12.7,§12.10; 126.13 §5.2; 126.14 §14.9; 126.15
  §14.10; 126.16 §12.7; 126.17 §14.3; 126.18 §14.9; 126.19 §11.7; 126.20
  §12.8; 126.21 §12.12; 126.22 §3.1; 126.23 §14.10; 126.24 §6.2; 126.25
  §13.2; 126.26 §19.3; 126.27 §7.1,§10.4; 126.28 §6.2; 126.29 §9.3; 126.30
  §19.4; 126.31 §14.5; 126.32 §14.10; 126.33 §11.1; 126.34 §14.6; 126.35
  §17.3; 126.36 §15.2; 126.37 §7.3; 126.38 §8.3; 126.39 §12.3; 126.40 §14.6;
  126.41 §4.3,§9.5; 126.42 §8.4; 126.43 §11.1; 126.44 §12.7; 126.45 §8.2;
  126.46 §8.6; 126.47 §14.10; 126.48 §19.3; 126.49 §19.3; 126.50 §9.4;
  126.51 §14.10; 126.52 §18.4; 126.53 §9.1; 126.54 §11.1; 126.55 §14.8;
  126.56 §9.4; 126.57 §12.10; 126.58 §18.4; 126.59 §10.2; 126.60 §3.15;
  126.61 §3.15; 126.62 §16.8; 126.63 §13.3; 126.64 §19.2; 126.65 §11.1;
  126.66 §9.5; 126.67 §7.3,§16.1; 126.68 §9.5; 126.69 §3.2; 126.70 §11.7;
  126.71 §12.7; 126.72 §11.1; 126.73 §11.5; 126.74 §21.1; 126.75 §21.1;
  126.76 §14.10; 126.77 §12.15; 126.78 §8.4; 126.79 §3.17; 126.80 §12.13;
  126.81 §14.9; 126.82 §12.13; 126.83 §11.1; 126.84 §13.5; 126.85 §15.1;
  126.86 §11.5; 126.87 §14.6; 126.88 §3.17; 126.89 §19.3; 126.90 §10.4;
  126.91 §4.5; 126.92 §11.8; 126.93 §12.13; 126.94 §8.1; 126.95 §14.10;
  126.96 §19.4; 126.97 §12.8; 126.98 §19.3; 126.99 §11.6,§15.2; 126.100
  §9.1; 126.101 §12.11; 126.102 §6.2; 126.103 §13.3; 126.104 §14.1; 126.105
  §14.1; 126.106 §6.1,§14.1; 126.107 §16.2; 126.108 §16.2; 126.109 §14.5;
  126.110 §5.1,§6.6; 126.111 §14.10; 126.112 §3.20; 126.113 §21.2; 126.114
  §21.2; 126.115 §13.3; 126.116 §14.11; 126.117 §14.10; 126.118 §14.5;
  126.119 §15.2; 126.120 §12.10; 126.121 §12.11; 126.122 §11.2; 126.123
  §11.2; 126.124 §14.6; 126.125 §12.7; 126.126 §4.4; 126.127 §12.13; 126.128
  §14.6; 126.129 §11.5; 126.130 §11.1; 126.131 §7.3; 126.132 §4.6; 126.133
  §9.3; 126.134 §14.6; 126.135 §11.7; 126.136 §6.2; 126.137 §14.3; 126.138
  §8.4; 126.139 §18.4; 126.140 §17.2; 126.141 §14.3; 126.142 §6.2; 126.143
  §12.8; 126.144 §14.10; 126.145 §13.5; 126.146 §8.7; 126.147 §18.1; 126.148
  §16.7; 126.149 §18.4; 126.150 §14.1; 126.151 §16.7; 126.152 §13.3; 126.153
  §11.8; 126.154 §3.8; 126.155 §11.1; 126.156 §16.6; 126.157 §4.6; 126.158
  §12.8; 126.159 §14.6; 126.160 §12.7; 126.161 §5.1; 126.162 §5.1; 126.163
  §11.7; 126.164 §11.7; 126.165 §6.1; 126.166 §6.1; 126.167 §3.17; 126.168
  §11.1; 126.169 §14.9; 126.170 §8.4; 126.171 §14.10; 126.172 §12.13;
  126.173 §12.4; 126.174 §12.12; 126.175 §21.3; 126.176 §12.3; 126.177
  §16.1; 126.178 §9.1,§11.1; 126.179 §11.1; 126.180 §6.2; 126.181 §13.2;
  126.182 §11.4; 126.183 §9.3; 126.184 §3.13; 126.185 §14.10; 126.186 §7.3;
  126.187 §14.8; 126.188 §13.4; 126.189 §13.4; 126.190 §13.3; 126.191 §16.1;
  126.192 §11.1; 126.193 §13.2; 126.194 §5.5; 126.195 §21.3; 126.196 §11.5;
  126.197 §11.5; 126.198 §9.1; 126.199 §8.2; 126.200 §6.2; 126.201 §13.2;
  126.202 §5.2,§7.2; 126.203 §19.3; 126.204 §18.3; 126.205 §14.10; 126.206
  §14.9; 126.207 §14.1; 126.208 §11.1
- **127** — 127.1 §12.7; 127.2 §12.12; 127.3 §14.3; 127.4 §14.6; 127.5 §6.2;
  127.6 §13.5; 127.7 §17.3; 127.8 §3.14; 127.9 §2; 127.10 §12.7; 127.11
  §14.3; 127.12 §3.8; 127.13 §9.6; 127.14 §8.2; 127.15 §12.7; 127.16 §13.4;
  127.17 §12.13; 127.18 §4.3; 127.19 §14.11; 127.20 §14.10; 127.21 §14.10;
  127.22 §17.2; 127.23 §12.12; 127.24 §14.9; 127.25 §10.2; 127.26
  §4.6,§10.2,§12.8,§19.4; 127.27 §14.10; 127.28 §17.1,§19.1; 127.29 §9.3;
  127.30 §12.7,§14.5; 127.31 §3.12,§14.9; 127.32 §8.5,§12.12; 127.33
  §14.9,§15.2,§18.4; 127.34 §14.8,§16.7; 127.35 §3.13; 127.36 §9.3; 127.37
  §3.12; 127.38 §6.4,§9.5; 127.39 §8.2; 127.40 §11.6; 127.41 §9.6; 127.42
  §14.3; 127.43 §13.2,§14.11; 127.44 §12.7; 127.45 §16.3; 127.46 §11.1;
  127.47 §15.1; 127.48 §9.1; 127.49 §3.1; 127.50 §12.13; 127.51 §12.7;
  127.52 §14.4; 127.53 §7.1,§12.4; 127.54 §12.8; 127.55 §12.12; 127.56 §9.5;
  127.57 §9.6; 127.58 §8.1; 127.59 §9.3,§11.1; 127.60 §6.2,§10.3,§15.2;
  127.61 §9.1; 127.62 §12.7; 127.63 §16.4; 127.64 §11.8; 127.65 §14.11;
  127.66 §11.7; 127.67 §15.2; 127.68 §3.9; 127.69 §12.7,§12.10; 127.70
  §3.13; 127.71 §16.3,§19.1; 127.72 §7.2; 127.73 §12.15; 127.74 §14.3;
  127.75 §13.3; 127.76 §8.4; 127.77 §11.7; 127.78 §21.3; 127.79 §6.1; 127.80
  §12.8; 127.81 §9.1,§13.5,§14.9; 127.82 §15.2; 127.83 §4.6,§12.13; 127.84
  §7.3; 127.85 §6.1; 127.86 §6.1,§18.4; 127.87 §12.8; 127.88 §19.1; 127.89
  §8.2; 127.90 §9.5,§11.8,§14.9; 127.91 §6.1; 127.92 §8.4,§14.10; 127.93
  §11.5; 127.94 §12.3; 127.95 §7.3,§14.1; 127.96 §9.3; 127.97 §9.3; 127.98
  §6.2,§19.4; 127.99 §8.6,§14.5; 127.100 §11.1; 127.101 §8.3,§14.6; 127.102
  §8.4,§14.8; 127.103 §6.4,§16.1; 127.104 §3.7,§16.7; 127.105 §8.2; 127.106
  §3.15; 127.107 §10.2,§14.6; 127.108 §15.2; 127.109 §8.2,§16.1; 127.110
  §6.4,§16.1; 127.111 §19.3,§21.3; 127.112 §12.13,§18.2; 127.113
  §4.6,§12.13; 127.114 §6.2; 127.115 §11.7,§19.4; 127.116 §12.12,§18.1;
  127.117 §12.9,§12.12; 127.118 §3.1; 127.119 §6.1; 127.120 §3.8; 127.121
  §15.1; 127.122 §14.9,§19.4; 127.123 §11.3,§14.6,§14.9,§15.2; 127.124
  §12.12; 127.125 §14.3; 127.126 §11.3; 127.127 §3.3; 127.128 §8.3,§14.9;
  127.129 §14.11,§19.3; 127.130 §11.8,§14.9,§18.4; 127.131 §15.2,§18.4;
  127.132 §15.1; 127.133 §3.13; 127.134 §13.4; 127.135 §12.8; 127.136 §11.5;
  127.137 §10.3; 127.138 §14.8; 127.139 §8.4,§13.2; 127.140 §14.10; 127.141
  §17.3; 127.142 §4.5,§16.4; 127.143 §9.6; 127.144 §6.1,§15.2; 127.145
  §12.11; 127.146 §12.7; 127.147 §9.3,§12.8; 127.148 §12.7; 127.149 §11.1;
  127.150 §13.2; 127.151 §12.10; 127.152 §12.9; 127.153 §6.1,§11.6; 127.154
  §14.1; 127.155 §15.1; 127.156 §14.9,§14.11,§19.4; 127.157 §12.3,§18.4;
  127.158 §11.4; 127.159 §17.2; 127.160 §17.2,§23.1; 127.161 §7.3; 127.162
  §14.4; 127.163 §6.2,§12.2; 127.164 §8.1; 127.165 §8.2; 127.166 §8.3,§13.2;
  127.167 §14.8; 127.168 §12.11; 127.169 §17.2; 127.170 §6.1; 127.171
  §14.10; 127.172 §12.11; 127.173 §6.4; 127.174 §8.4; 127.175 §4.6,§14.6;
  127.176 §6.2; 127.177 §8.5,§10.3; 127.178 §11.3,§16.3; 127.179 §7.3,§18.4;
  127.180 §15.1; 127.181 §11.7; 127.182 §10.4; 127.183 §2,§10.4,§21.3;
  127.184 §6.2,§14.9,§15.2; 127.185 §12.11; 127.186 §14.10; 127.187 §6.1;
  127.188 §6.5; 127.189 §9.6; 127.190 §12.3; 127.191 §9.6; 127.192
  §8.4,§11.4; 127.193 §8.4,§15.1; 127.194 §19.1; 127.195 §2,§11.3; 127.196
  §12.12; 127.197 §4.5,§9.3; 127.198 §11.7; 127.199 §13.2; 127.200 §19.4;
  127.201 §7.3,§11.2; 127.202 §7.1,§19.4; 127.203 §19.4; 127.204 §6.1,§11.4;
  127.205 §6.2; 127.206 §7.2; 127.207 §15.1; 127.208 §11.8,§14.4,§14.9;
  127.209 §14.9,§14.10; 127.210 §14.10; 127.211 §14.10; 127.212 §12.7;
  127.213 §19.4; 127.214 §3.15; 127.215 §2,§6.4,§14.6; 127.216 §14.4;
  127.217 §12.4; 127.218 §12.12,§14.2; 127.219 §10.4; 127.220 §14.6; 127.221
  §14.12; 127.222 §3.3,§12.8; 127.223 §14.11; 127.224 §6.1; 127.225 §9.3;
  127.226 §12.7; 127.227 §9.6,§12.10; 127.228 §9.6; 127.229 §9.2; 127.230
  §3.15; 127.231 §2,§7.3; 127.232 §12.11; 127.233 §6.5; 127.234 §19.4;
  127.235 §14.8,§22; 127.236 §3.17,§12.7,§12.13
- **128** — 128.1 §12.12,§23.6; 128.2 §3.15,§14.9,§18.3; 128.3 §9.6; 128.4
  §12.8; 128.5 §15.2; 128.6 §3.20; 128.7 §12.8; 128.8 §3.20,§14.8; 128.9
  §15.2; 128.10 §15.2; 128.11 §9.1; 128.12 §15.2; 128.13 §15.2; 128.14
  §12.10; 128.15 §12.4; 128.16 §12.4; 128.17 §12.10,§12.12; 128.18 §12.12;
  128.19 §15.2; 128.20 §12.4; 128.21 §3.22; 128.22 §15.2; 128.23
  §3.20,§12.7; 128.24 §15.2; 128.25 §15.2; 128.26 §9.6,§14.5; 128.27
  §9.6,§11.8; 128.28 §13.2; 128.29 §9.6; 128.30 §9.1; 128.31 §11.1; 128.32
  §10.3; 128.33 §15.2; 128.34 §16.3; 128.35 §12.13; 128.36 §12.12; 128.37
  §3.12,§16.1; 128.38 §14.8; 128.39 §14.8; 128.40 §12.13,§14.8; 128.41
  §14.5; 128.42 §16.7; 128.43 §3.22; 128.44 §16.1; 128.45 §14.8; 128.46
  §16.6,§19.3; 128.47 §9.1,§16.6; 128.48 §16.6; 128.49 §10.3; 128.50 §6.1;
  128.51 §15.2; 128.52 §6.1; 128.53 §6.1,§16.6; 128.54 §9.5; 128.55 §15.2;
  128.56 §13.2; 128.57 §16.6; 128.58 §15.2; 128.59 §10.3,§16.6; 128.60
  §16.6; 128.61 §15.2; 128.62 §17.3; 128.63 §15.2; 128.64 §11.1,§16.6;
  128.65 §6.1,§16.6; 128.66 §15.2; 128.67 §16.1; 128.68 §16.1,§18.2; 128.69
  §16.1; 128.70 §14.7; 128.71 §8.7,§14.7; 128.72 §16.6; 128.73 §14.10;
  128.74 §16.1; 128.75 §11.8,§14.10,§16.6; 128.76 §14.3; 128.77 §6.1; 128.78
  §14.3,§14.5; 128.79 §13.2,§16.1; 128.80 §14.5; 128.81
  §3.20,§4.4,§12.13,§14.5,§14.8; 128.82 §16.3,§19.3; 128.83 §9.1; 128.84
  §6.1,§17.3; 128.85 §16.3; 128.86 §7.3,§9.3,§12.7,§14.5; 128.87 §12.7;
  128.88 §13.2; 128.89 §13.1,§13.3,§18.3,§18.4; 128.90 §15.2; 128.91 §15.2;
  128.92 §15.2; 128.93 §18.3; 128.94 §13.1,§13.2; 128.95 §13.2; 128.96
  §13.1; 128.97 §14.4,§18.3,§18.4; 128.98 §13.2,§18.3; 128.99 §18.2,§23.6;
  128.100 §15.2; 128.101 §15.2; 128.102 §15.2; 128.103 §15.2; 128.104
  §14.4,§18.4; 128.105 §6.6; 128.106 §12.8,§14.8; 128.107 §9.1; 128.108
  §11.8; 128.109 §11.8; 128.110 §7.3,§12.12; 128.111 §15.2; 128.112 §10.3;
  128.113 §3.12; 128.114 §15.2; 128.115 §15.2; 128.116 §18.2; 128.117 §8.7;
  128.118 §9.1; 128.119 §15.2; 128.120 §15.2; 128.121 §14.10; 128.122 §11.8;
  128.123 §14.3; 128.124 §9.3; 128.125 §15.2; 128.126 §15.2; 128.127 §15.2;
  128.128 §15.2; 128.129 §6.5; 128.130 §14.9,§16.1,§16.7; 128.131 §7.3;
  128.132 §14.9; 128.133 §11.8; 128.134 §11.8; 128.135 §9.3; 128.136 §6.5;
  128.137 §15.2; 128.138 §14.9; 128.139 §7.3; 128.140 §11.1; 128.141 §15.2;
  128.142 §3.12; 128.143 §3.15,§9.4; 128.144 §11.8; 128.145 §9.3; 128.146
  §3.15; 128.147 §3.15,§14.9; 128.148 §11.1; 128.149 §9.3; 128.150 §3.15;
  128.151 §13.2; 128.152 §12.12
- **129** — 129.1 §4.4; 129.2 §11.5; 129.3 §3.4; 129.4 §11.5; 129.5 §9.1;
  129.6 §18.4; 129.7 §14.1; 129.8 §13.2; 129.9 §19.4; 129.10 §11.7; 129.11
  §11.5; 129.12 §14.1; 129.13 §11.8; 129.14 §11.7; 129.15 §16.1; 129.16
  §11.5; 129.17 §11.7; 129.18 §22
- **130** — 130.1 §3.5; 130.2 §3.5,§24.1; 130.3 §16.2
