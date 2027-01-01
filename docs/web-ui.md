# Zero VTES (`zvtes-web`): UI and art direction spec

Standing design specification for Stage 2A.2 ([`roadmap.md`](roadmap.md)): the
first-party World of Darkness web client backed by `engine.krcg.org`
([`protocol.md`](protocol.md), [`human-play.md`](human-play.md)).

## 1. Stack, fonts, and viewport

- **Stack (`web/` + `sdk/card/`)**: **Svelte 5 + Vite + TypeScript** static
  SPA consuming `@krcg/zvtes-client` (`sdk/ts/`) and `@krcg/vtes-card`
  (`sdk/card/`: headless `/core`, native Svelte 5 `/svelte` `CardFace` +
  `SvgIcon`, and standalone `<vtes-card>` Web Component). Svelte 5 provides
  built-in `svelte/animate` FLIP and `crossfade` for zone moves and stack
  splits, zero VDOM diffing overhead on hover-heavy 40-card boards, clean scoped
  CSS/SVG compositing, and a small static bundle with no SSR runtime.
- **Open-licensed web fonts (SIL OFL, self-hosted)**:
  - **Card titles** (`Matrix-ExtraBold` lookalike): `Philosopher` Bold
    (mixed-case chiseled wedge serifs).
  - **Card and tabletop numbers** — capacity, group, blood/pool cost, pool
    pills, counters: `Poppins` Bold / ExtraBold / Black (700/800/900,
    `tabular-nums`, straight-stem `1` with no bottom bar).
  - **Card body and UI** (`Gill Sans Regular / Bold / Italic` lookalike):
    `Cabin` Regular (400) / Bold (700) / Italic.
- **Viewport floor**: desktop-first (`1366x768` floor up to `1920x1080+`),
  defaulting to fullscreen on Start Table (`Play in fullscreen` preference)
  with mouse plus keyboard shortcuts (`Space` Pass / fast-forward pacing / step
  one beat when paused, `P` Pause / Resume bot playback, `Z` Zoom Loupe card,
  `Backspace` Undo, `F` Fullscreen, `Shift+F` Feedback, `Esc` or right-click
  cancel).

## 2. Aesthetic direction and semantic tokens

Theme: **Black Chantry V5 Print Charcoal**.

- **App title**: `Zero VTES`.
- **Anti-clutter rule**: no marketing subtitles, explanatory blurbs, redundant
  panel captions, or heavy player container boxes.
- **Interaction rule**: *"The natural move is the input"*
  ([`human-play.md`](human-play.md)) — clicking or dragging on the board
  narrows engine options in table order; multi-mode choices anchor directly
  above the staged card using real discipline SVGs.
- **Quiet optionality rule** (owner, 2026-12-16): usable optional abilities
  must stay accessible and freely orderable on the table, **not** surfaced
  prominently as Stage reminders, banners, or nagging prompts — the display
  should still let a player forget an optional effect they did not think to
  use. Prefer quiet discoverability (card rim + hover-only Loupe hint of what
  clicking does) over making choices too obvious, consistent with
  [`protocol.md`](protocol.md) §8 (*Guidance vs. Advantage*).

| Role | Value | Usage rule |
|---|---|---|
| Void / rail chrome | `#0a090a` / `#171516` | Outer app shell, fixed right column, dark matte footer |
| Tabletop cloth | `#131112` (subtle radial matte) | One continuous flat Lackey/TTS-style playing surface |
| Out-of-play strip | `rgba(8, 7, 8, 0.44)` | Quiet outer perimeter strip for badges, Uncontrolled, Torpor, Edge |
| Elevated surface | `#211e20` / `#2a2629` | Buttons, popovers, staged mode pills |
| Hairline borders | `#2b272a` / `#463f43` | 1px dividers only — zero gold filigree, zero casino glow |
| Typography ink | `#ede8e0` / `#a89f98` / `#6e6661` | Warm bone and ash hierarchy |
| **Primary UI accent** | **Steel-blue** `#37667d` / `#427894` / border `#5a94b0` | **Primary CTAs (*Start Table*, *Pass*, *Confirm*), active tabs, active toggles** |
| **Semantic crimson** | `#a81c28` / `#cf2a38` | **Strictly reserved for Blood, Pool, Damage, Torpor, Warnings — never primary buttons** |
| Impulse / active | Cold silver `#dce2e8` | Active turn/phase, self seat letter pill |
| Interaction rims | Usable `#6cc7e8` · Low-impact/cycle `#7a8a96` · Block `#e84555` · Staged `#f8dfa6` · Candidate `#f2b950` · Target `#f08a4b` | Card zones keep `>= 4px` inner padding so glow rims never clip |

## 3. Authentic 4-layer VTES card compositor

Never redesign VTES cards into custom UI tiles. Every card is composited from
authentic layers so it looks unmistakably like a real printed VTES card and
stays sharp at any scale:

1. **Layer 0 — Pure cropped art (`static.krcg.org/art/<slug>.webp`)**:
   - Build-generated art-box `.webp` crops (WebP quality 82, matching `/card/`
     slugs and symlinks) produced during `krcg-static build` from
     `static/card/*.jpg` (`358x500`: Crypt `258x324+73+57`, Library
     `258x224+74+57`, with optional per-slug overrides in
     `static/frame/art_fixups.json`). Empty `artBaseUrl` falls back to exact
     geometric window clipping over `card.url`.
2. **Layer 1 — Naked transparent-window frames and card backs
   (`static.krcg.org/frame/`, `static.krcg.org/card/`)**:
   - 65 edge-to-edge transparent-window `.webp` frames (`692x990`, indexed by
     `static.krcg.org/frame/manifest.json`):
     - `vandal1/pyvtesmaker` (`Template/Classic Vampire/Alt*Frame.png` and
       `Template/Classic Minion/Alt*Frame.png`): 15 Crypt frames (14 modern V5
       clans plus Caitiff/generic) and 21 single and twin-type Library frames.
     - `Linnefer/VTES-MSE` (`VTES-fullart.mse-style/2020_Crypt_*.png`, outer
       bleed trimmed): 26 legacy clans and bloodlines (preserving authentic
       Sabbat blood-wax-seal antitribu icons).
     - 3 authentic Imbued frames cleaned from official KRCG scans (optional
       regeneration helper in `../krcg-static/scripts/gen_frames.py`):
       `crypt_imbued.webp` (golden-flame hunter frame with glossy green life
       orb), `lib_conviction.webp` (rust/flame), and `lib_power.webp`
       (ember/flame).
   - 2 authentic VTES card backs (`static.krcg.org/card/cardbackcrypt.webp`,
     `static.krcg.org/card/cardbacklibrary.webp`) for Library, Crypt, and
     face-down Uncontrolled cards.
3. **Layer 2 — Official vector icons and V5 cost badges**:
   - **Disciplines, Imbued virtues, and card types**: load
     `static.krcg.org/svg/{disc,icon}/` strictly within the left marble column
     (`1.4%..12.8%`, clear of the `14.5%` vertical silver bar). Tighten
     `viewBox` on `inf` discipline, square card-type, and Burn Option
     (`svg/icon/burn.svg`, white-backed square) SVGs from `-10 0 1010 1000` to
     `84 86 832 832` (`52 50 896 896` for `power.svg`), and tighten the
     Advanced title symbol (`svg/icon/adv.svg`, rendered beside advanced
     vampire names in `.card-title` with bone-white fill and dark vector halo
     across full and miniature sizes so title auto-fit stays intact) to
     `190 -15 620 990`. Render Imbued virtues inside round white circles,
     superior disciplines with generous white diamond borders, no type icon on
     Master cards, stacked Action icons and printed titles (`RECRUIT ACTION`,
     `EQUIP ACTION`, `EMPLOY ACTION`, `POLITICAL ACTION` + `1 Vote`,
     `POWER ACTION`, `MODIFIER`, etc., localized via
     `libraryTypeGroupsForCard(card, lang)` when
     `resolvedCardTextLang(card, lang)` resolves a non-empty localized KRCG
     card text, falling back to English otherwise) directly under the type
     icon, and library discipline icons centered vertically on the left bar.
   - **Clan crests and Paths**: the 26 legacy `VTES-MSE` frames (preserving
     Sabbat blood-wax-seal antitribu icons) and Caitiff carry baked crests; all
     14 modern V5 `pyvtesmaker` clans, Imbued creeds, V5 Sabbat Paths
     (`static.krcg.org/svg/path/{caine,cathari,death,power}.svg`, below the
     clan crest on crypt cards and in the requirement column on library cards),
     and library clan requirements overlay
     `static.krcg.org/svg/{clan,path}/*.svg` in `#0b0a0c` with a heavy vector
     white stroke halo (`paint-order: stroke fill`).
   - **Cost & special-type badges**: pure vector SVGs alongside the preexisting
     icons in `static.krcg.org/svg/icon/`: white-outlined crimson blood teardrop
     (`blood-badge.svg`), white skull-diamond pool badge (`pool-badge.svg`),
     white crescent Event moon (`event-badge.svg`), and white Conviction
     starburst (`conviction-badge.svg`, shared by both Conviction card types and
     Conviction cost badges).
   - **Crypt discipline order**: **Inferior A–Z on top, Superior A–Z below**.
4. **Layer 3 — Vectorized card text (`static.krcg.org/data/v5/vtes.json`)**:
   - **V5 text hierarchy**: card names left-aligned; library requirements first
     line **bold** (no discipline prefix); inferior medium (`500`); superior
     **bold** (`700`); parentheticals *italic*; crypt leading sect/title/trait
     headers up to `:` and printed stat bonuses/traits **bold**; inline
     `[ACTION]`/`[COMBAT]`/`[REACTION]`/`[N CONVICTION]` tokens rendered as
     icons; left-aligned illustrator and right-aligned copyright footer in
     Loupe.
   - **Directed `(D)`, Merged `[MERGED]`, and Flight `[FLIGHT]` symbols**:
     official KRCG SVGs (`svg/icon/directed.svg` with dark ink pinned over its
     white circle backing on both parchment and dark UI surfaces,
     `svg/icon/merged.svg`, `svg/disc/inf/flight.svg`) — never hand-drawn
     replacements.
   - **Inline discipline icons**: crisp white square (`inf`), white circle
     (Imbued virtues), or white diamond (`sup`) backing aligned to cap height.
   - **Auto-fit and adaptive padding**:
     - **Library cards**: centered; generous padding (`~4.8%` X / `~4.2%` Y) on
       short cards, tightening automatically (`~2.2%` X / `~1.0%` Y) when dense
       text (*Dreams of the Sphinx*, *Deflection*) shrinks below 80% of cap,
       with DOM binary-search auto-fit in the Loupe (`>= 150px`).
     - **Crypt cards**: left-aligned, DOM binary-search auto-fit (`2.4–5.6cqw`)
       to maximize legibility without clipping, using a bottom-line-only right
       float clearance (`68%` spacer + `11.5% × 28%` orb cutout) around the
       frame's baked glossy red/green Capacity orb (white `Poppins` ExtraBold
       numeral centered directly inside the baked orb). Footer credits display
       the latest artist (`artists[artists.length - 1]`).
5. **Layer 4 — Proportions, miniatures, created vampires, and lock slots**:
   - **Always Full 5:7 with authentic black rounded border**: every card renders
     inside a proportional black rounded outer frame (`5.0% / 3.6%` outer
     radius, `2.3% 3.2%` black border matching printed VTES stock) across board,
     hand, and Loupe (no portrait-crop LOD).
   - **Miniatures (`< 175px`)**: display enlarged titles (`6.5–8.4cqw`) and
     crisp CSS-scaled tiny rules text so board and hand cards read clearly as
     real cards, while hiding card-type text labels (`ACTION`/`MASTER`) and
     illustrator/copyright footers outside the Loupe.
   - **Created vampires (*The Embrace*, etc.)**: keep the normal authentic
     library card layout, adding a compact live Clan + Sect overlay chip and
     crimson blood counter when in play.
   - **In-place 90° lock clearance**: lockable cards occupy fixed square slots
     (`cardH x cardH`) so locking (`90°`) and unlocking (`0°`) rotate smoothly
     in place without shifting neighbors.

## 4. Symmetric-inward 2-lane flat tabletop

Physical VTES clockwise seating (`crates/api/protocol.ts`): **Prey on LEFT,
Predator on RIGHT**.

```text
+----------------------------------------------------------+--------------+
| TOP LANE: Other 2 or 3 Seats Clockwise (e.g., E · A · B) |              |
|   [Outer Top Strip: Badge + H/L/C/A + Unc/Torpor + Edge] | FLUSH 244-   |
|   [Minions Lane (fixed square lock slots)]               | 320px RAIL   |
|   [Non-Minion Permanents Lane -- closest to center]      | [Loupe]      |
+----------------------------------------------------------+ [A-E Log +   |
| BOTTOM LANE: Prey (Left, e.g. D) · Self (Right, e.g. C)  |  Disc SVGs]  |
|   [Non-Minion Permanents Lane -- closest to center]      | [Stage/Flow] |
|   [Minions Lane (fixed square lock slots)]               | [Undo/Pass]  |
|   [Outer Bottom Strip: Badge + Torpor + Unc + Edge]      | [SmartPass + |
+----------------------------------------------------------+  Feedback/   |
| BOTTOM DOCK: [Flush-Pop Hand Row] | [Self Lib · Cry · Ash]|  Exit]      |
+----------------------------------------------------------+--------------+
```

- **Symmetric-inward lanes**: Top Lane puts each seat's out-of-play strip on
  the **top edge**; Bottom Lane puts Prey (left) and Self (right) with their
  out-of-play strip on the **bottom edge**. Active cards meet seamlessly toward
  the center without artificial dividers.
- **Two in-play sub-lanes per player**: non-minion permanents (Masters, Events,
  Locations) sit **closer to center**; Minions sit behind them with a positive
  default gap.
- **Maximized readable card sizing**: all in-play cards across Top Lane, Bottom
  Lane, Minions, and Masters share one uniform board card width maximized up to
  `148px` while reserving vertical room for two in-play lines plus 2–3 stacked
  cards; Hand cards size independently (`handCardWidth` up to `136px`) so hand
  readability stays high even on heavily crowded boards. Only Uncontrolled,
  Torpor, and Piles sit smaller.
- **Flat board only (zero scrolling in player areas)**: seat containers never
  scroll vertically. Crowding resolves strictly in order:
  1. **Multiple real title-bar shingled stacks** (identical copies and grouped
     permanents).
  2. **Opponent out-strip compaction and fan overlap** (`normal` → `compact` →
     `tight`, overlapping uncontrolled, torpor, incapacitated, and torpor
     attachment cards with hover z-raise and keeping the newest attachments
     visible — up to 2 cards, or 1 in `tight` mode — while collapsing older
     cards into a rim-aware `+N` popover on both 2-seat and 3-seat lanes) plus
     tight ousted-seat strip reservation (omitting empty `H`/`L`/`C` chips
     while keeping clickable `A#`/`R#`), with a lane-budget cap so an
     opponent's out-of-play strip never overflows the lane width or cliff-drops
     in-play cards.
  3. **Two-row minion wrapping** for seats with many ready minions (splitting
     into balanced rows while keeping fixed square lock slots).
  4. **Elastic horizontal growth** at less-crowded neighbors' expense.
  5. **Uniform board-wide card-width reduction** only as a last resort so the
     full table stays flat and visible at a glance.
- **Global seat lettering (`A`–`E`) and active-turn indicator**: letters are
  identical for all players and spectators (`A` = first player, not always
  "you"). Self carries the cold silver `.is-self` badge highlight wherever
  seated, and the active-turn seat displays a high-contrast `TURN` pill, a
  steel-blue ring on its seat letter, and a subtle active out-strip accent bar
  distinguishable on both opponents and `.is-self`. Seat strips omit
  `PREY`/`PRED` pills (seating order already conveys predator/prey) and pin
  the seat letter and `.pool-pill` inside a non-shrinking `.strip-core` so
  pool totals stay visible even on narrow 3-seat top strips.
- **Physical Edge token**: rendered as a distinct medallion (`Edge`) in the
  holder's outer info / uncontrolled strip — never a bare `"E"` badge that
  collides with Seat `E`.
- **Clickable zone badges (`H# L# C# A#`) and click-outside dismissal**:
  clicking `A#` (or Self's Ash Heap pile) opens the Ash Heap popover; when
  optional ash-heap plays (such as Convictions during Unlock) are available,
  Self's Ash Heap pile displays a quiet usable rim without auto-opening a
  popup (§2) and playable ash-heap cards highlight and submit or stage on
  click inside `ZonePopover`. Permanents, attachments, and minions holding
  `stored` cards (*Storage Annex*, *Shilmulo Tarot*, *The Erciyes Fragments*,
  *Hukros*) display a quiet clickable count badge opening the `stored`
  `ZonePopover` (respecting face-down visibility) and a compact `STORED`
  summary strip beneath the Loupe. Clicking anywhere else on the board or
  pressing `Esc` closes any popover immediately.
- **Flush peeking bottom Hand dock and Self piles**: hand cards sit in a single
  horizontal row peeking above the bottom rim at rest; hovering or staging
  lifts a card by its exact overhang (`cardH - dockH`) so its bottom edge sits
  flush with the viewport bottom (no awkward gap below). Anchored
  discipline-choice pills use real KRCG SVGs. Self's Library, Crypt, and
  clickable face-up Ash Heap sit beside the Hand.

## 5. Flush exact-Loupe-width right column (`244–320px`)

- **Width = responsive Loupe card width (`244px` floor at `1366x768`, scaling
  up to `320px` on wider/taller desktops while keeping `>= 426px` below the
  Loupe), ordered `Loupe / Log / Stage / Pass`**: flush edge-to-edge Loupe at
  top with zero padding and no accidental hover popups over the board, retaining
  the last hovered card when no resolving/action card is active, with explicit
  on-demand inspect zoom (`~400–420px`, click Loupe or press `Z`, closed by
  click / `Esc` / `Z`) carrying a collapsed-by-default official KRCG rulings
  disclosure (`vtes.json` `rulings` preserved by `slimCard` and parsed with
  inline card/symbol/reference links via `parseRulingText`) whenever the
  inspected face-up card has rulings; a compact 1-line hover action hint strip
  directly below the Loupe whenever hovering a glowing usable or candidate
  board card (minion, attachment, permanent, incapacitated imbued) or hand card
  (never log or ash heap hovers), distinguishing immediate 1-click auto-submit
  (`CLICK`) from multi-step options (`OPTIONS`) while keeping optional triggers
  quiet in Stage (§2) — and displaying a muted `UNPLAYABLE` engine reason
  (wrapping cleanly up to 2 lines so specific condition text never clips) from
  `Decision.unplayable`, `Decision.unplayable_by_actor` (when a minion is
  staged), and `Decision.unplayable_in_play` (for own in-play cards or minions
  with active abilities timed in the current window, including Smart Pass
  filtering) strictly on hover while unavailable cards stay completely quiet
  and un-glowed at rest; scrollable flat SVG Log directly underneath;
  contextual Stage directly above the `Pass` footer.
- **Contextual Stage block**: active Action (Stealth vs. Intercept), Combat
  Duel, Referendum Polling (`Vote All`), Point Allocation (`Command::Allocate`),
  and `name_card` autocomplete live predictably below the Log, directly above
  the `Pass` footer, with factual rulebook timing tooltips directly on the
  existing Action, Combat, and Referendum step pills and live source-attributed
  stat breakdown tooltips (`ActionView.*_breakdown`, `Strike.breakdown`) on the
  existing Bleed, Stealth, Intercept, and combat strike badges (zero added
  icons).
  The `?` Quick Reference drawer adds an in-game `Active Effects` tab (hidden
  on the Front Door) listing public lasting effects, timed modifiers, and
  turn/action/combat restrictions from `TableView.active_effects`, with
  clickable card names that jump straight into `Z` Zoom.
  One-click Library and Ash Heap search overlays the center cloth: deduplicated
  `find_card` options carry `OptionView.count` (`>= 2`), so `SearchOverlay`
  expands duplicate copies into individual cards and hides its filter input
  when fewer than 6 cards are revealed (e.g. top-3 `Reorder`), and keeps
  deduplicated cards with a `×N` copy-count badge and filter input when 6 or
  more cards are revealed. Multi-zone `take_from` searches (*Antonio
  d'Erlette* and siblings) group candidates into labeled Hand / Library / Ash
  Heap sections with color-coded zone badges (and include the zone in option
  labels), and `ashur_picks` displays a header destination badge distinguishing
  `Pick 1 · To Hand` from `Shuffle · To Library`. Optional extra draws
  (`draw_library`, e.g. *Learjet* and siblings) surface a primary `Draw Library`
  button in `StagePanel` alongside `Draw no more` in addition to keeping the
  Library pile clickable.
- **Real shingled minion attachments and smart title-strip z-order**:
  cards attached to a ready minion (and Self's torpor/incapacitated minions)
  render as real shingled `Card` layers behind the minion, keeping the newest
  up to 3 attached cards visible in chronological back-to-front order (most
  recently attached directly behind the minion) while collapsing older
  attachments into a rim-aware `+N` overflow badge opening the attachments
  popover (which renders each attachment's live `LOCKED`, counters, vandal,
  contested, and stored badges). Opponent torpor and incapacitated strips
  likewise keep the newest attachments visible (up to 2, or 1 in `tight` mode)
  with older cards collapsed into a rim-aware `+N` badge. Hovering any exposed
  title strip raises that card to the front (keeping raised attachments
  clickable across their upper half until moving down into the minion's lower
  band), and clicking a host minion with no own actions in the current window
  falls back to its usable attached abilities (such as locking a retainer for
  intercept). Locked attachments tilt out from the stack, desaturate, and
  display a high-contrast `LOCKED` badge on their exposed title strip so locked
  retainers and equipment read at a glance, and live counter badges on tucked
  attachments sit inside the exposed top strip (clear of the `LOCKED` badge
  when both are present) so counters stay readable without hover.
- **Readable Uncontrolled / Torpor regions and direct Influence controls**:
  Self's Uncontrolled and Torpor tray tucks into the bottom-right corner
  (overlapping the empty half of Self's bottom badge strip at `~72%` of board
  card width) so it sits lower and leaves room for ready minions, while
  opponents' strips adaptively compact and overlap uncontrolled, torpor,
  incapacitated, and torpor attachment cards (`OutStripStyle` on both 2-seat
  and 3-seat lanes, raising any hovered card to the front) within the lane
  width budget so Prey's cards never clip or shrink ready minions. Clicking an
  uncontrolled card during Influence opens an anchored control bar directly
  beside it (`-1`, `+1`, `+needed`, `+max` batch transfers, `Influence Out`,
  `Merge`).
- **Manual hand card reordering**: dragging any hand card horizontally within
  `HandDock.svelte` reorders the player's hand client-locally
  (`reconcileHandOrder` / `reorderHandOrder` / `resolveHandRowDropTarget` in
  `web/src/lib/game/interaction.ts`, persisted on `GameController.handOrder`
  per `(game, seat)`), keeping surviving copy/slot order stable across draws
  (appended right), plays, and discards (removed in place). Reordering uses
  `application/x-zvtes-hand-reorder` while drag-to-play onto board targets or
  seats uses `application/x-zvtes-hand-card` on playable cards only, so
  dragging unplayable cards never triggers board drops and dragging playable
  cards upward onto board targets stays unaffected.
- **Card-first and minion-first hand plays, resolving card stage, combat
  clarity, and concise pills**: playing a card from hand works either by
  clicking or dragging the glowing hand card (matching hand plays only, never an
  already-in-play copy's ability) or by clicking a ready minion first, which
  stages its base actions (including `Rescue from Torpor` and `Equip from`) and
  printed card-targeted `use_ability` actions without repeating the minion's
  name and highlights hand cards playable by that minion and direct board
  targets as gold candidates to click next, while other usable cards in play
  stay clickable on their own cards. Rescuable own vampires in torpor also carry
  a quiet usable rim and hover hint at rest (honoring §2 with no Stage banner),
  so clicking a 0-blood vampire in torpor first stages `Rescue from Torpor`
  (disambiguating `Diablerie` before picking an acting rescuer when multiple
  ready vampires can act), while opponent torpor targets stay quiet until a
  rescuer is staged. When narrowing a hand play leaves a single `play` option
  using an inferior discipline on a card that prints a matching superior mode
  and the actor holds it at superior (e.g. *Telepathic Misdirection* / *My
  Enemy's Enemy* / *Eagle's Sight* in `action_block`, *Swallowed by the Night*,
  *Govern the Unaligned*), the hand card stages its anchored inferior mode pill
  instead of 1-click auto-submitting (and reflects `OPTIONS` in the Loupe hover
  hint), while inferior-only actors, superior plays, and single-mode cards stay
  1-click.
  Cards whose only legal options in the current window are marked
  `OptionView.low_impact` (cycle/no-effect plays such as unneeded denials,
  unneeded stealth reductions, or out-of-moment wakes in `all` mode) render a
  subtle muted slate-steel rim (`--rim-low-impact`) while staying
  clickable/draggable, whereas cards with any meaningful option or choice cards
  keep their full cyan/crimson/gold glow. Viewer-controlled permanents
  (`SeatView.in_play`) whose only offered `use_ability` is a pure `burn_card`
  self-burn action (`burn` on self with no positive gain, such as
  *Wasserschloss Anif, Austria* and Paths) likewise render with
  `--rim-low-impact` and stage an anchored confirmation pill instead of 1-click
  auto-submitting while staying legal in both `smart` and `all` modes;
  beneficial self-burns (*Wider View*, *Frozen Object*, *Major Boon*),
  attachments (*Pentex(TM) Subversion*), and opponent-controlled permanents
  (*Creeping Sabotage*) keep their bright usable rim.
  Blockers and block-capable minions glow crimson red (`--rim-block`) distinct
  from cyan usable actions and gold-amber targets. The Combat stage block
  displays the active combat step (`Before Range`, `Determine Range`, `Choose
  Strike`, `Press`, etc.), explicit range (`Undetermined` / `Close` / `Long`),
  per-side maneuver/press chips, live press status (`Press: Continuing` /
  `Press: Canceled`, excluding banked press-granting abilities such as *Mob
  Connections* whose `press` effect carries a `detail` so `use_press` still
  labels `Press to Continue`), and direct combat action buttons (`Hand Strike`,
  `Maneuver`, `Press to Continue` / `Press to End`, `Prevent`, `Combat Ends`,
  `Gain +N strength (<Card>)` for `gain_strength` options such as *Show of
  Force* — also surfaced on the resolving action card with an explicit
  `Before range` hint and Loupe hover — untargeted combatant `use_ability`
  embedded strikes and damage prevention such as *War Ghoul* / *Vozhd of
  Gravesend*, and self-hosted weapon-targeted `combat_strike` abilities such
  as *Strike with Conviction* with card-name and target-weapon labels and
  Loupe hover).
  Referendum Stage panels and floating `VOTE` cards show the political card
  name (`ReferendumView.card`, including ability-driven referendums while
  excluding blood hunts), caller, and polarity-accurate `terms` derived
  directly from `ReferendumView.terms.effects` and `Allocated.effects` (`Gain`
  vs `Lose` / `Burn` / `Card`, with `YOU` highlighted crimson); the referendum
  Stage panel also displays the live tally (`votes_for`/`votes_against`,
  including the 3-vote Prisci block, doubled votes, ignored/corrupted casts,
  and coalition withdrawals) and a `PRISCI` sub-referendum tally row (`+3 FOR`
  / `+3 AGAINST` / `tied (+0)`) whenever Prisci ballots are cast. Allocation
  panels likewise read `Allocation.recipients[].effects` so pool-burn
  allocations (`Camarilla's Iron Fist`) render `-1 pool` / `Allocate N pool
  burned` while pool-transfer allocations (`Parity Shift`) render `+1 pool` /
  `Allocate N pool gained`, capping per-recipient `+` increments so allocating
  points never leaves fewer than `min_nonzero` recipients possible and
  displaying the `min_nonzero` requirement while Confirm is disabled. Vote
  choices and game log entries surface live vote and Priscus ballot counts from
  structured `OptionView.effects` (`For (1 Priscus ballot)`, `For (1 vote + 1
  Priscus ballot)`, `Burn Edge: For (2 votes)`, `Card vote: For (1 vote)`,
  `1 Pool → For (2 votes)`, `Granted: Against (4 votes)`, `Burn <Card>: For (2
  votes)`), `Vote All` buttons show votes + Priscus ballots and remain enabled
  for 0-vote Prisci or untitled vampires with printed ballots, `Pass` relabels
  as secondary `Abstain` while uncast votes or Priscus ballots remain, and
  `favor_auction` (*Igoli's Loyalty*) and `coerced_side` (*Kindred Coercion*)
  prompts label accept/decline/abstain choices directly. All
  option pills, stage prompts, and resolving-card choices render directly from
  structured `OptionView` (`kind`, `effects`, `apart`, `mode`, `amount`,
  `favor`, `value`) and `Decision` (`window`, `source`, `purpose`, `about`,
  `play`, `due`, `allocation`) fields without regex scraping of English
  `opt.text` or `decision.prompt` (keeping the client i18n-ready with no
  per-card UI tables); `ashur_picks` distinguishes the first ash-heap pick
  going to hand from remaining picks shuffled into the library, and `reorder`
  explicitly states top-to-bottom placement (`1st (top, drawn next)`, `2nd from
  top`, etc.). `Choice::Slot` discipline picks (e.g. *The Great Beast*)
  render with KRCG discipline SVG icons and full discipline names in
  Stage/center buttons and the log, and live effective `MinionView.disciplines`
  render on board cards (including non-crypt minions and torpor lock slots) and
  in the Loupe, highlighting gained or upgraded levels. `continue_action`
  (*Form of Mist* and siblings) carries structured blood-cost and stealth-bonus
  `Effect`s from the host, prompts unmistakably in `action_after_resolution`
  (switching the action step chip from `After resolution` to `Continue?`), and
  pairs its explicit continue button (e.g.
  `Burn 1 blood → Continue (+1 stealth)`) with `Let action end` on both card
  and non-card actions. `unlock_for_blood` (*Gifts From Hereafter*, *Forced
  March*, etc.), and `resolution_choice` `resolve_rider`/`resolve_printed`
  interrupts (such as `may_bottom_top` on *St. Patrick's Cathedral, New York*
  and sibling `may_*` riders) surface directly in the Stage / center resolving
  card alongside board highlights with explicit action and substantive pass
  buttons (e.g. `Move to bottom` / `Leave on top`, `Burn 1 blood → Unlock
  <minion>`, or `Unlock <minion>` when free), and on-card contest options use
  concise `Contest: Pay` / `Contest: Yield` labels.
  Gained live sects (when `MinionView.sect` differs from a vampire's printed
  sect, such as `Anarch Convert`) render as compact upper-art badges on board
  cards and in the Loupe (created vampires show their live sect on their overlay
  chip); Loupe badges sit over the upper art (never covering the rules text) and
  show only gained sects/titles/traits and live markers, omitting printed card
  text. Active resolving/played cards — including in-flight cards during
  `card_as_played` cancel/impulse windows (prioritized over any ongoing action
  or earlier limbo card in both Stage and Loupe via `Decision.source` and
  `Decision.play`, falling back to `SeatView.limbo` when `play` is absent;
  auto-focused in the Loupe, rendering the played mode's Discipline badges,
  player-to-target seat badge with crimson viewer alert, announced play terms
  chips such as *Hand Contract*'s chosen Black Hand vampire or *Villein*'s X
  blood, full localized `As played: <card> (...)` Stage prompt, and orange
  `target` highlights on targeted minions, cards in play, seats, and
  uncontrolled slots without leaking face-down identities) — display on the
  center-right cloth with their structured prompt line, seat/target badge,
  played Discipline level badges (KRCG SVG + `INF`/`SUP` on both the tabletop
  stage card and the `ACTION` Stage panel, plus discipline icons on played tray
  cards), and on-card choice buttons (preserving descriptive `set_x` labels and
  substantive `pass` alternatives such as `Burn` from `opt.effects`) until
  resolved, alongside any reactions, modifiers, or combat cards played during
  the active action;
  non-card actions (such as *Hunt*, base *Bleed*, *Rescue from Torpor*, or
  *Diablerie*) render a matching tabletop action plaque (action label, acting
  minion, bleed/stealth/intercept, and step) in the same center-right stage and
  auto-focus the acting minion in the Loupe.
  Whenever a decision cannot be passed (`!hasPass`, covering all 41 protocol
  `Window` variants exhaustively — e.g. `discard_down` with `"Discard from your
  hand down to hand size"`, `action_exchange` ash/hand steps, multi-step
  target/slot selection such as `Toreador Grand Ball`, referendum/play/action/
  rider terms, `rescue_cost`, `distribution`, `combat_prevention_allocation`,
  `combat_strike`, mandatory `combat_press`, `due` actions,
  `action_after_resolution` harm ordering, mandatory contests, and mandatory
  `resolve_rider`/`resolve_printed` cards such as *Fame* during
  `unlock_abilities` or *Dragonbound* during `discard_phase`), a non-blocking
  central mandatory-prompt cue (`DISCARD` / `CHOOSE` / `ALLOCATE` / `STRIKE` /
  `PRESS` / `REQUIRED` badge + source + structured prompt) sits along the
  center seam so no mandatory window falls through to a generic prompt.
  Blood/pool exchanges (`Vessel`, `Blood Doll`, etc.) render as compact
  color-coded `Blood → Pool` / `Pool → Blood` pills matching Influence tones.
  Incoming opponent plays use relevance-aware pacing: at `Normal` (`1×`),
  bot-vs-bot plays hold `750ms` per card/major beat and `250ms` per minor tick
  (`0ms` for self plays), scaling to `Fast` (`1/3×`, `250ms` card / `83ms`
  minor, with deep queue-backlog compression enabled only on `Fast`) and `Slow`
  (`2×`, `1500ms` card / `500ms` minor), while opponent plays, blocks, strikes,
  cancels, or torpor/burn outcomes directly involving the viewer hold for
  `2400ms` at `Normal` (`800ms` Fast / `4800ms` Slow) on the center-right stage
  with a `2px` auto-skip bar and Loupe focus — except when the next impulse
  already pauses on a viewer decision, in which case the hold is skipped (or
  canceled immediately on arrival unless paused or zoomed) so the table only
  holds when it would otherwise fast-forward past the play, while 0-decision
  block/combat outcomes involving the viewer (`declare_block`,
  `action_blocked`, `block_fails`, `combat_begins`, `strikes`, `torpor`, burn)
  preserve a readable beat (`1500ms` Normal / `500ms` Fast / `3000ms` Slow)
  before moving on to a post-action/post-combat decision. Hovering the held
  card, hovering the Loupe, or opening `Z` Zoom pauses **all** paced ticks
  (bot-vs-bot and viewer-relevant alike); during pacing, the inactive `Undo`
  slot becomes a manual `Pause` / `Resume` (`P`) toggle and the right-rail
  primary CTA becomes `Skip ▶▶ [Space]` while playing (fast-forwarding queued
  beats) or `Step ▶ [Space]` while paused (advancing one beat at a time), with
  no separate micro-buttons on the held card or Hand dock. Speed persists in
  `localStorage` (`zvtes.web.playbackSpeed`) via the compact **Speed** selector
  in the right-rail footer.
- **Compact flat smart-merged log**: sits directly beneath the Loupe, stays
  flat (no collapsible trees), drops empty phase headers, merges consecutive
  transfers + pool ticks into one line, attributes pool and non-strike blood
  deltas to their hoverable source card or localized `CauseRule` (`Edge`,
  `Oust`, `Contest`, `Disease`, `Capacity`, `Diablerie`, `Vote`, `Withdrawal`)
  while omitting redundant minion self-echoes on hunts/rescues, collapses
  `influence_out` / `play` + `enters_play` pairs and `use_ability` + granted
  `action_starts` pairs, and logs non-hidden effect-resolution choices
  (`discard`, `use_ability`, `pay_to_cancel`, etc.).
- **Streamlined footer and dock HUD**:
  - Dedicated `Fullscreen` (`F`) button lives on the left edge of the Hand dock;
    the right-rail footer places `Turn · Phase` directly above the prominent
    `Undo` (`Backspace`, switching to `Pause` / `Resume` `[P]` during pacing;
    also surfaced on the game-over overlay whenever `Over.undo` and
    `Over.decision` are present while the solo table remains live in memory)
    and steel-blue **`Pass [Space]`** primary CTA (labeled dynamically via
    `formatPassOption` — `End Turn` in optional `discard_phase` alongside a
    `Discard phase — click a card to discard, or end turn` Stage prompt while
    keeping 1-click discard, `Skip ▶▶` / `Step ▶` during pacing, or concrete
    effects such as `Gain 1 pool` / `Keep him in play` on *Anarch Convert*
    entry), with the quiet **Smart pass** slider toggle (ON by default;
    auto-passes trivial windows — no phase-by-phase stop pips), compact
    **Speed** selector (`Fast` / `Normal` / `Slow`), `?` help menu, locale
    selector, `Feedback` (`Shift+F`, `Command::Feedback`), and `Exit` row tucked
    below.

## 6. v1 front door (bots-only) and future milestones

### v1 front door (`Zero VTES`)

- **Clean header**: `Zero VTES` plus `4 Players` / `5 Players` toggle
  (defaulting to `5 Players` and persisted via `zvtes.web.seatCount`); zero
  subtitles.
- **Your Deck**: **Deckbuilder Link** (saved links from `vdb.im`,
  `amaranth.vtes.co.nz`, `vtesdecks.com`, etc., fetched with `cache: 'no-store'`
  and **auto-refreshed silently on lobby mount, link selection, window focus,
  and before each game** — deduping in-flight fetches and preserving the cached
  list on transient error so `DeckListPreview`, deck name, and card counts
  reflect provider edits before clicking Start Table — plus a compact per-link
  Refresh button beside `×` that pulls and re-validates the latest list on
  demand), **Teach the Bot** (`GET /catalog/taught` filtered to decks below
  `0.10` VP share, weakest-first), and **Precons**. No raw decklist paste box
  and no human TWDA tab (players pull TWDA links via deckbuilders).
- **Opponents (no bot difficulty tiers in v1)**: **Wild mix / Meta** bot deck
  pool toggle (`GameSpec.bot_pool`: `mix` deals precons plus well-played recent
  TWDA `>= 0.15` VP share; `meta` deals only well-played recent TWDA weighted
  toward widespread 18-month archetypes), per-seat supertype (`Any`, `Bleed`,
  `Wall`, `Rush`, `Politics`, `Toolbox`, filtered to match the chosen pool) or
  **Choose Deck** via a **TWDA Vector / Precons / Teach the Bot** modal
  (`DeckPickerModal.svelte`, with Teach the Bot filtered to `< 0.10` VP share)
  where highlighting a deck previews its card list and Loupe before confirming.
- **Interactive decklist preview and card Loupe (`DeckListPreview.svelte`,
  `web/src/lib/game/decks.ts`)**: shared read-only preview embedded in both
  `FrontDoor.svelte` (covering `Precons`, `Teach the Bot`, and cached
  `Deckbuilder Link` lists) and `DeckPickerModal.svelte`, sized for the
  `1366x768+` desktop floor. Crypt cards sort by capacity descending (then copy
  count descending, name ascending) with per-card capacity badges and weighted
  average capacity; Library cards group by canonical VTES card type (normalizing
  multi-type cards as `Type A / Type B`) with group and copy counts, sorted
  alphabetically within each group. A `244px` `Card.svelte` Loupe beside the
  list defaults to the deck's top card, previews any card on hover, and pins or
  unpins a card on click.
- **Primary action and footer**: steel-blue **Start Table** CTA plus a quiet
  Dark Pack and 2-year anonymous recording notice.
- **Anonymous feedback replies (`web/src/lib/game/feedback.ts`)**: submitting
  in-game feedback (`FeedbackModal.svelte`) stores the server's per-report
  128-bit `receipt` token locally (`zvtes.web.feedbackReceipts`, no accounts or
  cross-game user IDs). On Front Door mount, if active receipts exist, the
  client polls `POST /feedback/replies` (tokens in the request body) and
  renders unread operator replies strictly as a compact, dismissible Front Door
  notice strip (zero network calls and zero chrome when none exist, across all
  five locales).
- **New-build update check (`web/src/lib/updateCheck.ts`)**: `web-build`
  stamps a deterministic bundle hash into `index.html`
  (`<meta name="zvtes-build">`) and `version.json`. The client polls
  `/version.json` (`cache: 'no-store'`) on lobby mount, tab focus, and return
  from game to lobby: stale tabs auto-reload cleanly once per build on lobby
  entry (guarded in `sessionStorage` against reload loops) or show a quiet
  `Update available — Reload` pill in the lobby header on tab focus, while
  suppressing all checks and reloads during an active game.

### Scoped post-v1 milestones (Open Beta live since `p22`)

- **Player clarity & explanations (shipped, zero added chrome at rest)**:
  collapsed official KRCG rulings in `Z` Zoom, hoverable pool/blood log causes,
  factual rulebook timing tooltips on existing Stage step pills, engine-backed
  `UnplayableReason` + structured `UnplayableCondition` (strictly
  public/viewer-known facts, including Smart Pass, staged-minion mismatches,
  and blocked own in-play active abilities) on hover in the existing Loupe hint
  strip while unplayable cards stay quiet at rest, live source-attributed
  Bleed/Stealth/Intercept/Strike breakdowns on existing Stage badge hovers, and
  an in-game `Active Effects` tab inside the existing `?` Quick Reference
  drawer (keeping footer controls lean with no extra switches).
- **Official formats — 2-player Open Test & Official V5** (no 3-player tables;
  3 humans add 1 bot for a 4p table): 2p FrontDoor/tabletop wired to VEKN's 2p
  catalog and card list, Official V5 format validation, and curated non-precon
  bot decks for V5 and 2p.
- **Replay, Branching, Turning Points & Tactical Spots**: reuses the real
  2-lane tabletop above a turn/decision scrubber (`Entry::Checkpoint`,
  `imputed`, and top Critic turning-point markers), an `All` vs. `A`–`E`
  perspective toggle, live **what-if branching** from any decision (unrecorded,
  exact deal or reshuffle, selectable seat), shareable turning-point tactical
  puzzles, and a `244–320px` right-column Policy softmax vs. Chosen move +
  VP-share readout.
- **Multi-human tables (table-wide invite links) & Structured Negotiation**:
  mixed 2/4/5 seats behind a single **Copy Invite Link** per table where
  invitees join as Player or Live Spectator (zero delay), live spectators can
  claim an open seat or replace a dropped player (leak-free via
  `public_view()`, blocking seat-switching by a player who already saw another
  seat's hand), structured deal/intent/question signalling (also usable with
  bots and *Monocle of Clarity* queries), plus **Action Clock + Game Clock**.
- **Archon Tournament Mode & Judge Mode**: sign in with an **Archon** account
  to auto-load round seating and locked registered decklists (zero decklist
  tampering), with audit-logged omniscient **Judge Mode** (`judge_token`) plus
  clock pause/resume, seat replacement, and judge-approved rewind.
- **Empirical Deck Evaluation & Matchup Lab** (front-end companion to the
  bot/MCP optimizer): test a deckbuilder link against Meta / V5 / 2p or custom
  archetype pods, inspect card-level dead/drawn telemetry, and open worst-loss
  replays to branch directly.
- **Observability & Community Observatory**: anonymous, cookie-free coarse UI
  feature-usage counters (Prometheus/Grafana — guiding pruning of unused
  FrontDoor/tabletop controls, including any experimental short-loop drills)
  and a public aggregate *Zero vs. Humans / Teach the Bot* stats view (zero
  accounts or ELO).

## 7. Stage 2A implementation and validation

1. **Reusable card compositor (`sdk/card/`, `@krcg/vtes-card`) and
   `static.krcg.org` assets**:
   - All 65 transparent-window WebP frames (`frame/`), `frame/manifest.json`,
     4 blank vector cost/special-type badges
     (`/svg/icon/{blood,pool,event,conviction}-badge.svg`), SIL OFL 1.1 card
     fonts (`/web/fonts/` + `/web/vtes-card-fonts.css`), and build-generated
     cropped art (`/art/<slug>.webp`) live on `static.krcg.org`
     (`../krcg-static`), alongside `static/cards.html` (human guide + live
     `<vtes-card>` demo), `static/web/vtes-card.{js,css}`, and
     `static/llms.txt`.
   - Monorepo `sdk/card/` exports `@krcg/vtes-card/core` (headless TS),
     `@krcg/vtes-card/svelte` (native Svelte 5 `CardFace` + `SvgIcon`), and
     `@krcg/vtes-card` (`<vtes-card>` Web Component + `vtes-card.css`),
     defaulting to `https://static.krcg.org` with `VITE_KRCG_STATIC`,
     `VITE_FRAME_BASE_URL`, `VITE_ICON_BASE_URL`, and `VITE_ART_BASE_URL`
     overrides in `web/src/lib/config.ts` for local/offline dev. All dynamic
     `CardFace` overrides share one consistent warm-amber (`#f2b950`) cue:
     tinted capacity numeral + printed-vs-live tooltip for modified capacity,
     warm-amber halo + gained/upgraded tooltip for dynamic disciplines, and
     Loupe-only (`detail="full"`) active-mode hairline + inactive-line muting
     plus inline dark-amber (`#8a5200`) overridden `strength`/`bleed` for
     multi-mode allies/retainers and modified base stats (zero extra tabletop
     badges). On tabletop minion cards (ready, torpor, and incapacitated),
     counted `MinionView.markers` (`nightmare`, `corruption`, `hostage`,
     `torture`, `pact`, `taint`, `burn_counters`, `seduction_counters`, etc.;
     excluding `effect` and uncounted flags) render as compact dark-charcoal
     amber-bordered pills stacked directly below `.live-blood` (up to two
     grouped badges plus a `+N` overflow pill) with localized hover tooltips
     including per-seat breakdowns.
2. **Svelte 5 + Vite + TypeScript SPA (`web/`)**:
   - Live at `https://zero.krcg.org` (backed by `https://engine.krcg.org`):
     wired to monorepo `@krcg/zvtes-client` (`sdk/ts/`) and `@krcg/vtes-card`
     (`sdk/card/`), self-hosted SIL OFL fonts (`@fontsource/philosopher`,
     `@fontsource/poppins`, `@fontsource/cabin`), `mise.toml` (`card-check`,
     `card-test`, `card-build`, `web-check`, `web-test`, `web-build`,
     `deploy-web`), and `deploy/web.py` (syncing locally built `web/dist/` into
     `/var/www/zero` on `frankfurt` behind `server_setup.nginx_site`).
   - Run locally against a local `zvtes-server` with
     `VITE_ENGINE_SERVER=http://127.0.0.1:8040 npm run dev --prefix web`.
   - **Internationalization (`web/src/lib/i18n/`)**:
     - Ships five complete VTES-authentic locales — `en` (`English`), `fr`
       (`Français`), `es` (`Español`), `pt-BR` (`Português (BR)`), and `it`
       (`Italiano`) — typed against the canonical `en` catalog
       (`locales/en.ts`, exporting `MessageKey` and `Messages`) with standalone
       `locales/{fr,es,pt-BR,it}.ts` files grounded in official VTES
       terminology (`primogen` `vtes_guide(topic="terms")` and KRCG `vtes.json`
       `fr`/`es` card texts) and registered in `LOCALES` (`catalog.ts`).
     - Reactive Svelte 5 locale store (`store.svelte.ts`) defaults to
       `navigator.languages` (BCP-47 exact then base-subtag matching, e.g.
       `fr-CA` → `fr`, `pt`/`pt-PT` → `pt-BR`, fallback `'en'`) with
       `localStorage` persistence (`zvtes.web.locale`) and SSR-safe
       `document.documentElement.lang` sync, paired with `{param}`
       interpolation, `Intl.PluralRules` cardinal/ordinal helpers (`index.ts`),
       and exhaustive `@krcg/zvtes-client` enum maps (`enums.ts`).
     - Compact `LocaleSelector.svelte` sits in both the Front Door header
       (`FrontDoor.svelte`) and the right-rail table footer
       (`RightColumn.svelte`), switching UI, prompts, deck preview, card faces,
       and the live game log reactively mid-game without reload. `Card.svelte`
       forwards `lang` (defaulting to the active locale) to `@krcg/vtes-card`
       `CardFace` and `cardDisplayName` / `getLocalizedCard`; cards without a
       localized KRCG text fall back cleanly to English card faces and English
       side-column card-type labels so cards never mix languages.
     - Verified by `web/tests/i18n.test.ts` (browser-default + `localStorage` +
       `document.documentElement.lang` sync, 100% key coverage, `{param}`
       placeholder parity, `log.*` whitespace parity, VTES terminology &
       English-leakage checks across all five locales, exhaustive
       `@krcg/zvtes-client` enum coverage alongside compile-time `never`
       exhaustiveness on `Purpose`, `EffectKind`, and `Window` in
       `web/src/lib/game/interaction.ts` and `OptionKind` and `Event` in
       `web/src/lib/game/log.ts`, `Card.svelte` `lang` forwarding and
       untranslated-card fallback, and a Svelte template audit catching
       hardcoded English text or static user-facing attributes).
   - **Brand icons, SEO, social card, and AI discovery** (`web/index.html`,
     `web/public/`): ships a V5 Print Charcoal icon set (`favicon.svg`,
     multi-size `favicon.ico` at `16`/`32`/`48`, `180x180`
     `apple-touch-icon.png`, `192x192` `icon-192.png`, `512x512` `icon-512.png`,
     `site.webmanifest`), a `1200x630` `og-image.png` social card with Dark Pack
     attribution, canonical URL (`https://zero.krcg.org/`), meta description,
     `theme-color` (`#0a090a`), Open Graph / Twitter Card tags, JSON-LD
     `WebApplication` metadata, `robots.txt`, `sitemap.xml`, and `llms.txt`,
     verified against built `web/dist/` outputs by `web/tests/brand.test.ts`.
   - **Tutorials, contextual VTES rules guide, and Quick Reference**
     (`web/src/lib/tutorial/`, `web/src/components/tutorial/`): two
     independent, `localStorage`-persisted (`zvtes.web.tutorial.v1`)
     client-side guides live behind a compact `?` menu (`HelpMenu.svelte`,
     fixed-positioned to avoid clipping) in both the Front Door header and the
     right-rail footer, leaving zero extra chrome when off. A quiet,
     dismissible first-visit bar on the Front Door offers the **Interface
     tour** (pre-selected) and **VTES rules guide** (opt-in) plus a 1-click
     **V5 Precon beginner table** preset (`buildV5BeginnerPreset` in
     `decks.ts`). The once-only spotlight **Interface tour** suspends opponent
     pacing (`GameController.suspendPacing`) while active and walks through
     Front Door setup and tabletop seating, seat strips/Edge, lanes, Hand dock
     & rim colors, Loupe/hover hint/`Z` zoom, Log/Stage, and
     `Pass`/`Undo`/`Smart pass`. The opt-in once-per-concept **VTES rules
     guide** (`detectRulesConcept`) triggers purely from live `TableView` /
     `Decision` / `Event` state across nine general VTES concepts
     (Predator/Prey/VP, turn phases, transfers, bleed,
     stealth/intercept/block, combat, torpor, politics, hand/discard) with
     zero move advice or trigger nudges, paired with a `?` **Quick Reference**
     slide-over drawer (`VTES Rules`, `Rim Colors`, `Shortcuts`), localized
     across all five locales and tested in `web/tests/tutorial.test.ts`.
3. **Stress-Fixture Harness (`?fixture=`)**:
   - Interactive `?fixture=` routes (`5p-chaos`, `combat`, `referendum`,
     `voltron`, `card-gallery`) exercise extreme real `TableView` states
     (*5p, 22 minions, 6 swarm Embraces, 10-attachment Voltron star, 12
     Masters, active combat, 5-way referendum*) and side-by-side 4-layer card
     parity against KRCG scans across `1366x768`, `1440x900`, and `1920x1080`.
