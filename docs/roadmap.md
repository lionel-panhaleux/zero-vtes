# zero-vtes roadmap

The plan: who the work is for, the phase it is in, the objectives, how
to rank work across lines, the open milestones, and what the owner has
put off. Rewritten, never appended (CLAUDE.md "Harness": levels). The
work itself is on four boards, one per line of work (CLAUDE.md "Lines
of work"): [cards](boards/cards.md), [engine](boards/engine.md),
[training](boards/training.md), [platforms](boards/platforms.md).

## Who it is for

VTES players: a bot in a free seat when a player is missing, a full bot
table to test a deck, an opponent worth playing. Online platforms: the
rules enforced by one engine they plug in. The objectives below say how
we would know.

## The phase: a community beta

The owner (2026-10-14): a working VTES bot online; bot + Succubus Club is
good enough to beta test with players of the community. Testers play at
`https://sc-bot.krcg.org`, the fork as its own platform, bots only
(agreed with Thomas, owner 2026-10-21). Players' reports (the protocol's
`feedback`, the fork's GitHub issues) come in through `intake`; the cards
refused decks name (`/admin/unsupported`) steer the cards rounds
(add-cards §1). Not the beta's: the demo video (platforms/sc.md "A fixed
deal"; the owner records it).

Ends when the owner opens the bots to the whole community beyond the
testers (owner, 2026-11-08; planned for about 2026-11-23, ideally with
more cards in by then, owner 2026-11-09): a phase change reorders the
objectives and may change the harness. Until then the humans' games are
mostly the owner's.

## Ranking

Each board's header ranks its own lines. Between lines, and for a line
that could go on two boards:

1. What the community beta's players meet, before anything else.
2. A line another line waits on, before the waiting line's own work.
3. An ask of the owner or of a person outside, early: it waits on someone.
4. The milestones in their order below; a line serving none (a defect,
   maintenance) after them, unless 1 or 2 lifts it.
5. Then the objectives in order: A (a great opponent) and B (every card)
   are the lines' own; C and the architecture move with the platforms'
   and contributors' demand.

## Milestones

At most three open, each named by what someone can do afterwards, with
its done-condition; done is deleted. A board line serving one carries its
token (`[M:<slug>]`, greppable); a defect or a maintenance line carries
none. The current milestone is lined out on the boards; a later one is a
bullet in the objectives until it opens. The line that closes a milestone
is reviewed with the whole milestone (ship §4). Opening one is a scope
decision: the owner's.

- **M:stronger-bot** — beta players face a bot stronger than p14. Done
  when a run is served with a gain on the human-facing measures
  (`humanset` on held-out human wins; the online A/B once the platform
  opens to more players), bot-against-bot not degrading (owner,
  2026-11-09: the head-to-head against p14, flat since p10 and blind to
  the humans' 79%, is the not-degrading check only). The way there
  (owner, 2026-11-15, after p20): training has reached a plateau; the
  next step needs the open beta's human play, far more than the 89
  counted games (about 500 games a weights to tell a 5-point change in
  the humans' 79% at two standard errors). Until then no run and no candidate
  prepared ("we're not training yet, another model will take over on
  that", owner, 2026-11-29); the harvest and promotion go on, p18 stays
  served.

## Objectives

### A. A great opponent

The owner: the bot is already convincing; make it a really great
opponent.

Done means: human win rates against the served bot at or below a bar the
owner sets (a table's fair share, 1 in 4 or 5, is the natural one) over a
sample the report marks as large enough; the owner's waste counters
(`waste`) at the owner's own rates; no recurring weakness in the harvest
without a counter; strong on decks it never trained with. Measured on the
"positions where a human beat the bot" set, never trained on.

### B. Every card

The owner: include all the cards, with a seamless integration loop where
the owner almost never intervenes; easily add new cards as they are
released. So a player can use a bot at their table when missing a
player, or play a full bot table to train and test decks.

Scope (owner, 2026-10-14): the Imbued and their cards are in; the banned
cards are out. Size: the cards board's header.

Done means: every card in scope defined with all its text, its ledger
rows `test:` or `n/a:` (no `blocked:`), its readings graded and only red
ones asked (add-cards §4); a new set taken in by the recipe with the owner
answering only red readings; the round choice a script; the coverage
report at 100%; a player's own deck accepted, a bot in a free seat, a full
bot table to test a deck.

### C. The engine every platform uses

The owner: improve the engine–platform integration — the engine so good
every online platform uses it, even without bots; easy to plug in. The
platform must not help players too much: they may forget effects or miss
opportunities; the frontier between good guidance and an unnatural
advantage is thin.

Done means: a platform plugs in from `docs/protocol.md` and the schema
alone, with a runnable minimal client; no platform infers what the
protocol could say (sc.md's leak list empty); all-human engine tables;
the guidance rule written in protocol §8 and every setting and the fork
checked against it; a second platform considered (JOL, Elysium).

### Architecture

The owner: the engine clearly separated, complete and legal, agnostic of
humans and bots; a convenient API, easy for AI agents and human
developers; an open-source definition of the game's interactions,
effects and windows; bots plug in as an option; high performance for the
training loop; a layer between the engine and the network for
training-only optimizations (elision, critic …); platform changes
agnostic of engine and bot; open to external contributions and use.

Done means: the engine crate holds the rules only (observations, habits
and scripted bots in `zvtes-env`), bots behind `host`'s `Bots` with named
profiles; every rulebook mechanism implemented; every card's definition
exported as documented data; every legal play offered (owner,
2026-10-14), a host or the training layer filtering; performance measured
against DESIGN §9; the repository open with a contributor's guide; the
protocol versioned with a changelog and a schema-diff check.

## Deferred by the owner

Put off by the owner (2026-10-14: "a later step", unless dated otherwise),
not on any board; the owner brings each back:

- Guidance vs advantage written down: protocol §8 gains the rule (the host
  may hide what play leaves out of its moment and help a player act; never
  remind of an effect or a trigger the player forgot), every setting
  checked against it, the border cases to the owner; then the fork's
  engine mode audited against it.
- The redaction audit, the multi-human gate: cards named from hand,
  `limbo`, `ActionView.card`, the "waiting on seat X" tell (hide, delay or
  accept).
- Several humans at one table, bots in the free seats, after the audit;
  spectators (public only, or omniscient with a delay); then all-human
  engine tables, and the same in SC.
- Stops and auto-pass preferences per window or card, within the guidance
  rule.
- Training: strength levels players pick (named server profiles), to
  discuss on the training side.
- Upstream Succubus Club (2026-10-21: the fork goes out on its own, bots
  only, agreed with Thomas): #285 as it stands; the `engine-game`
  re-cut caught up with the fork's fixes after `a7515b1`, its controls
  commit carrying the Opportunities control (sc.md recipe).
- Definitions exported as data (2026-10-24): every card's definition
  (modes, requirements, effects, windows) as documented JSON with a
  schema, generated and `--check`ed. It needs the engine's 51 definition
  types serialized: optional serde and schemars behind a feature off by
  default (online-plan.md's engine has no dependencies), or a converter
  of the derived `{:#?}` dump without a typed schema.

## Later tracks

Named, not planned yet:

- **A judge bot**: improve `../vtes-advanced-rules`, the rules docs and
  the skills toward a "judge" bot, tested against players' rules
  questions on Discord and the official judges' answers. First inputs:
  the advanced-rules corrections (rules-digest §23) and the exported
  definitions (deferred above).
- **Deck evaluation and deck building**: bot simulations to measure a
  deck's strength and weaknesses in a meta, advise, and build strong
  decks (DESIGN "Outlook: deck building": a co-evolved metagame,
  decklist-conditioned pilots, the TWDA as a prior; the precon-tuning
  bridge study first).
- **An MCP server** over these tools, for anyone's agentic AI.
