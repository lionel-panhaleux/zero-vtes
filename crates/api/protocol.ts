/* zvtes protocol 3.1.0 (docs/protocol.md): generated from
 * crates/api/schema.json by scripts/gen_ts.py, do not edit. */
export const PROTOCOL_VERSION = '3.1.0'

/**
 * A command as sent: an optional client id, echoed by an `error` it
 * causes.
 */
export type In = {
    id?: number | null
} & (
    | {
        after?: number | null
        token?: string | null
        type: 'join'
    }
    | {
        card?: number | null
        decision: number
        option: number
        type: 'answer'
    }
    | {
        amounts: number[]
        decision: number
        type: 'allocate'
    }
    | {
        decision: number
        favor: boolean
        type: 'vote_all'
    }
    | {
        decision: number
        type: 'undo'
    }
    | {
        type: 'settings'
    } & SettingsPatch
    | {
        type: 'leave'
    }
    | {
        text: string
        type: 'feedback'
    }
)

/**
 * A message as sent: numbered per seat from 1, so a client rejoining
 * `after` the last it received gets the rest.
 */
export type Out = {
    /** The client id of the command it answers (an `error`). */
    reply_to?: number | null
    seq: number
} & (
    | {
        type: 'joined'
    } & Joined
    | {
        events: Event[]
        type: 'events'
        view?: TableView | null
    }
    | {
        type: 'decision'
    } & Decision
    | {
        type: 'over'
    } & Over
    | {
        type: 'error'
    } & Error
    | {
        decision: number
        type: 'noted'
    }
    | {
        connected: boolean
        seat: number
        type: 'presence'
    }
)

export type GameSpec = {
    /** The client's self-description ("succubus-club 1.4"), recorded. */
    client?: string | null
    /** In seating order: 2 to 5. */
    seats: SeatSpec[]
    /**
     * The deal's 128-bit hex seed (32 lowercase hex digits); the host picks
     * one from OS CSPRNG when absent (and records it). The server always draws
     * its own unless the request carries the admin token (a fixed deal for a
     * playtest). Historical 1.x/2.x integer seeds also deserialize for replay.
     */
    seed?: string | null
    /**
     * Optional broadcast delay in seconds for spectator connections (absent or
     * 0: live public spectators with zero delay).
     */
    spectator_delay?: number | null
    /** In player turns; the engine's default when absent. */
    time_limit?: number | null
}

/**
 * Response to `POST /games`: game id, per-seat one-time claim codes, public
 * spectator token, and any bot decks dealt by the server.
 */
export type CreatedGame = {
    /** Each seat's deck the server dealt, by its catalog name (`null`: sent). */
    dealt: (string | null)[]
    game: string
    seats: SeatClaim[]
    spectator_token: string
}

/** Request body for `POST /games/{game}/claim`. */
export type ClaimRequest = {
    claim: string
}

/** Response to `POST /games/{game}/claim`: private seat token for `join`. */
export type ClaimResponse = {
    game: string
    seat: number
    token: string
}

/** Why a game spec is refused (`POST /games`). */
export type SpecError = {
    error: 'seats'
    n: number
} | {
    cards: string[]
    error: 'unsupported'
    seat: number
} | {
    crypt: number
    error: 'deck_size'
    library: number
    seat: number
} | {
    cards: string[]
    error: 'two_player_deck'
    library: number
    seat: number
} | {
    error: 'unknown_card'
    id: string
    seat: number
} | {
    error: 'profile'
    profile: string
    seat: number
} | {
    error: 'humans'
    n: number
} | {
    error: 'time_limit'
    max: number
} | {
    error: 'seed'
}

export type GameRecord = {
    /** Per bot seat, the profile resolved. */
    bots?: BotRecord[]
    ended?: number | null
    /** The engine's commit. */
    engine: string
    entries: Entry[]
    protocol: string
    result?: GameResult | null
    /**
     * The spec as played: the seed always set, human seats' names
     * replaced by "human".
     */
    spec: GameSpec
    /** Unix milliseconds. */
    started: number
}

/**
 * What a choice is about (`Decision::about`): each field given where
 * the purpose (or the terms) has it (docs/protocol.md §5).
 */
export type About = {
    /** A capacity it depends on (the young vampires Neonate Breach spares). */
    cap?: number | null
    /** A card it names: in play (`copy`) or by name (`id`). */
    card?: CardRef | null
    /** A clan, a circle (snake_case ids). */
    clan?: string | null
    /**
     * What sets it apart within its purpose, a snake_case id
     * (`minion_of`: `lock`, `lock_vampires`, `corrupt`…).
     */
    detail?: string | null
    /**
     * A second amount (the most a Methuselah burns, the damage blood
     * avoids).
     */
    m?: number | null
    /**
     * The minion it concerns: the one blood moves from, a block
     * attempt's, the one entering play.
     */
    minion?: number | null
    /** How many: still to pay, at most, to discard, damage, blood… */
    n?: number | null
    /**
     * The Methuselah it concerns: whose minions, ash heap, hand,
     * uncontrolled region.
     */
    seat?: number | null
    /** A second minion: the one blood moves to. */
    to?: number | null
}

export type ActionKind = 
    | 'bleed'
    | 'hunt'
    | 'leave_torpor'
    | 'rescue'
    | 'diablerie'
    | 'employ'
    | 'recruit'
    | 'political'
    | 'burn_card'
    | 'steal_card'
    | 'equip'
    | 'equip_from'
    | 'equip_found'
    | 'become_anarch'
    | 'card'
    | 'ability'
    | 'red_list_hunt'
    | 'power'
    | 'burn_imbued'
    | 'unknown'

export type ActionOutcome = 'succeeds' | 'blocked' | 'fails' | 'fizzles' | 'ousted' | 'ends' | 'unknown'

/** What an action is: its kind, its card, what grants it. */
export type ActionRef = {
    /** The action card, for a card action. */
    card?: Card | null
    kind: ActionKind
    /** What grants the action: a card in play, or another vampire. */
    source?: Card | null
    /**
     * What it is aimed at, as it stands when told: a Methuselah (a
     * bleed's: the one bled), or the minion or card in play it targets
     * (an uncontrolled vampire not named).
     */
    target?: Target | null
}

/** Where an action stands. */
export type ActionStep = 
    | 'announced'
    | 'would_succeed'
    | 'blocked'
    | 'after_combat'
    | 'resolved'
    | 'open'
    | 'attempt'
    | 'declined'
    | 'diablerie'
    | 'unknown'

export type ActionView = {
    acting: number
    bleed?: number | null
    /** The Methuselah bled, for a bleed. */
    bleed_target?: number | null
    /** The minion attempting the block, or that blocked, and its intercept. */
    blocker?: number | null
    /** The action card, for a card action. */
    card?: Card | null
    /** The Methuselahs who declined to block. */
    declined?: number[]
    /**
     * The attempt under way is short of the stealth and its Methuselah
     * passed: blocks are not declined yet, and it declines unless the
     * table helps the attempt before the round ends.
     */
    declining?: boolean
    intercept?: number | null
    /**
     * The second vampire of a joint block attempt (Coterie Tactics), or of
     * a joint block the one not picked as the blocker.
     */
    joint_blocker?: number | null
    kind: ActionKind
    /** Its mode (Disciplines, level) and X. */
    mode?: Mode | null
    seat: number
    /** The card in play granting the action (a location's, an equipment's). */
    source?: number | null
    stealth: number
    step: ActionStep
    target?: Target | null
    x?: number | null
}

/** Points allocated to a Methuselah or a card in play. */
export type Allocated = {
    points: number
    to: Target
}

/**
 * An allocation of points under way, answered whole with
 * `Command::Allocate`: all `points` given, at most `cap` to a recipient,
 * at least `min_nonzero` recipients given some.
 */
export type Allocation = {
    min_nonzero: number
    points: number
    /** In the order `amounts` lists them. */
    recipients: Recipient[]
}

/** Why an allocation is refused. */
export type AllocationError = 'none' | 'length' | 'total' | 'cap' | 'min_nonzero' | 'unknown'

export type BotRecord = {
    /** "network" or a scripted style. */
    kind: string
    /**
     * A network's nudges by name, those not zero (records before 1.7.0
     * have none).
     */
    nudges?: Record<string, number>
    profile: string
    seat: number
    /**
     * Its sampling seed (at most 2^53 − 1, `SEED_MAX`):
     * replaying uses the recorded options, the seed re-simulates the bot.
     */
    seed: number
    temperature?: number | null
    /** The weights' SHA-256, for a network. */
    weights?: string | null
}

/** Who answered a decision. */
export type By = 'human' | 'bot' | 'order' | 'auto' | 'external_agent' | 'unknown'

/**
 * A physical card: its copy where the viewer may follow it, its KRCG id
 * where the viewer sees its face. A card in another seat's hand, a
 * library or a crypt has neither (a card back).
 */
export type Card = {
    copy?: number | null
    /** A crypt card (else a library card), hidden or not. */
    crypt?: boolean
    id?: number | null
    /**
     * Its label among the copies of the same card from the same deck the
     * viewer sees (1, 2…: "Embrace #2"): the lowest number no other
     * visible copy holds, given as it comes into sight. With `id` only.
     */
    nth?: number | null
    /**
     * A minion's number among the minions of its name the viewer has
     * met this game, from the second on ("War Ghoul (2)", whatever its
     * deck), kept once given (an undo takes back those given since); none
     * for the first, nor a ghoul token. On a minion in the view and on
     * its entering or leaving play.
     */
    numbered?: number | null
}

/**
 * A card an option names: its KRCG id when the viewer may know it, its
 * copy when it is one physical card (on the table; not a card in hand,
 * where copies alike are one option).
 */
export type CardRef = {
    copy?: number | null
    /**
     * Played from cards stored on this card in play (or minion: Hukros),
     * not from the hand.
     */
    from?: number | null
    id?: number | null
}

/** A deck the engine ships, as `GET /catalog` names it, with what it is. */
export type CatalogDeck = {
    /** The event's day, `YYYY-MM-DD`. */
    date?: string | null
    /** The event it won. */
    event?: string | null
    kind: DeckKind
    /** The decklist, as `GET /catalog` gives it. */
    list: Record<string, number>
    /** Its name in `GET /catalog`. */
    name: string
    /**
     * The deck's own name: `name` without its ` (set)` (a precon's,
     * a starter's) or ` (event, date)` (a tournament winner's).
     */
    title: string
    /** A tournament winner's TWDA id. */
    twda?: string | null
}

/**
 * What made a `pool`, `blood` or `counters` change: a cost paid or an effect, of a
 * card or of the rules.
 */
export type Cause = {
    /** A card played or in play, or a minion (its action, its ability). */
    card?: Card | null
    kind: CauseKind
    /** A rule of the game, with no card. */
    rule?: CauseRule | null
}

export type CauseKind = 'cost' | 'effect' | 'unknown'

export type CauseRule = 
    | 'diablerie'
    | 'strikes'
    | 'transfer'
    | 'oust'
    | 'edge'
    | 'contest'
    | 'disease'
    | 'capacity'
    | 'vote'
    | 'withdrawal'
    | 'unknown'

/**
 * What identifies an option: two options of one decision never share a
 * key (copies alike in hand are one option). A record keeps each answer
 * by its key, with the engine's copy numbers: a later engine finds the
 * same option whatever its index or however it describes it.
 */
export type ChoiceKey = {
    /** Which of a card's abilities, when it has several. */
    ability?: number | null
    /** The action a minion takes (`take_action`). */
    action?: ActionKind | null
    /** The minion playing the card, using the ability, taking the action. */
    actor?: number | null
    /** An amount: blood, pool, votes, X, points. */
    amount?: number | null
    /** The blood an ability moves onto (+) or off (−) the vampire it is on. */
    blood?: number | null
    /** The card played, used, taken, discarded or named. */
    card?: CardRef | null
    /** For or against a referendum. */
    favor?: boolean | null
    kind: OptionKind
    /**
     * The minion the option is about otherwise (blocker, voter, payer,
     * the vampire an ability is on).
     */
    minion?: number | null
    /** The mode a card is played in (`play`). */
    mode?: Mode | null
    /**
     * An uncontrolled vampire the option names, by its place (its card
     * face down to the others: `target` names its copy only to who
     * sees it).
     */
    slot?: SlotRef | null
    target?: Target | null
    /** A clan, a Discipline, a circle chosen: its snake_case id. */
    value?: string | null
    /** Where a card chosen by name comes from (a search). */
    zone?: ZoneRef | null
}

export type CombatSide = {
    maneuvers: number
    minion: number
    presses: number
    /**
     * A minion out of the combat striking beside this one (Winged
     * Second).
     */
    second?: number | null
    /** The second's strike this round, once declared. */
    second_strike?: Strike | null
    /**
     * Its strike once declared (the blocker chooses knowing the acting
     * minion's), kept shown once resolved until the next pair.
     */
    strike?: Strike | null
}

export type CombatView = {
    /** The acting minion first. */
    minions: number[]
    range?: Range | null
    round: number
    /** Each side, the acting minion's first. */
    sides: CombatSide[]
}

export type Decision = {
    /**
     * The particulars of the choice a prompt names, beyond its purpose,
     * source and options: how many, whose, which minion or card.
     */
    about?: About | null
    allocation?: Allocation | null
    decision: number
    /**
     * Why a minion phase offers no `pass`: what it must do before it ends
     * (other minions' actions may wait too). Empty otherwise.
     */
    due?: Due[]
    /**
     * The options shown (the seat's settings may hide some: indices keep
     * the engine's numbering).
     */
    options: OptionView[]
    /**
     * What is chosen, in English ("Camarilla's Iron Fist: choose the
     * Methuselah who gains 1 pool"), when the seat's settings ask for text.
     */
    prompt?: string | null
    /** What an effect asks the choice for, when one does. */
    purpose?: Purpose | null
    seat: number
    /**
     * The card (or minion, by its card) whose terms or effect this
     * decision chooses, when it is one: the options' `effects` say what
     * each choice gets.
     */
    source?: CardRef | null
    /** `Command::Undo` would take back the seat's previous decision. */
    undo: boolean
    view: TableView
    votes?: VoteTotals | null
    window: Window
}

/** Where a catalog deck comes from. */
export type DeckKind = 'precon' | 'starter' | 'twda'

export type DisciplineLevel = {
    /** The KRCG abbreviation, lowercase: `dom`, `aus`… */
    discipline: string
    superior: boolean
}

/**
 * What a minion phase waits for (`Decision::due`): the minion that must
 * hunt or take its mandatory action, the card taking control of its host.
 */
export type Due = {
    copy: number
    kind: DueKind
}

/** What a minion phase waits for before it may end (`Decision::due`). */
export type DueKind = 'hunt' | 'action' | 'take_control' | 'bleed' | 'unknown'

/**
 * One thing an option does, to whom (docs/protocol.md §7): a curated
 * vocabulary — a kind, an amount, whom it applies to — not the engine's
 * own effects.
 */
export type Effect = {
    /** An action declared (`action`). */
    action?: ActionKind | null
    /** A card named (to hand, discarded, fetched, put on the target). */
    card?: number | null
    /**
     * Of this clan (a snake_case clan id: the chosen Toreador; on an
     * `on: target` effect, the clan its target must be).
     */
    clan?: string | null
    /** The minion or card in play it applies to, when known. */
    copy?: number | null
    /** A cost paid to take the option, not what it does. */
    cost?: boolean
    /**
     * What sets it apart within its kind, a snake_case id: `this_round`,
     * `guns`, `per_counter`, `then_bottom`… (docs/protocol.md §7).
     */
    detail?: string | null
    /** Votes for (true) or against. */
    favor?: boolean | null
    kind: EffectKind
    /** Signed: gained (+) or lost, spent (−); with `x`, per X. */
    n?: number | null
    /**
     * Whom it applies to, as the option sees it: its target, the card's
     * minion, the acting minion…; the seat's own when absent.
     */
    on?: On | null
    range?: Range | null
    /** What a chosen minion or Methuselah becomes (`role`). */
    role?: Role | null
    /** The Methuselah it applies to (a pool, a hand), when known. */
    seat?: number | null
    /** A strike (`strike`). */
    strike?: Strike | null
    to?: Zone | null
    /** Only if this comes to pass. */
    when?: When | null
    /** The amount is the X chosen (times `n` when given). */
    x?: boolean
}

export type EffectKind = 
    | 'pool'
    | 'blood'
    | 'counters'
    | 'transfers'
    | 'damage'
    | 'strike'
    | 'strength'
    | 'stealth'
    | 'intercept'
    | 'bleed'
    | 'prevent'
    | 'press'
    | 'maneuver'
    | 'range'
    | 'end_combat'
    | 'enter_combat'
    | 'burn'
    | 'lock'
    | 'unlock'
    | 'steal'
    | 'draw'
    | 'discard'
    | 'search'
    | 'votes'
    | 'referendum'
    | 'cancel'
    | 'hand_size'
    | 'corruption'
    | 'life'
    | 'immune'
    | 'move'
    | 'fails'
    | 'action'
    | 'hunt'
    | 'cost'
    | 'keep'
    | 'role'
    | 'end_phase'
    | 'block'
    | 'unknown'

export type EndReason = {
    type: 'last_standing'
} | {
    type: 'time_limit'
} | {
    type: 'humans_ousted'
} | {
    seat: number
    type: 'abandoned'
} | {
    type: 'engine_error'
} | {
    type: 'server_restart'
} | {
    type: 'unknown'
}

export type Entry = {
    /**
     * Milliseconds since the start, when the host received the
     * answer (a human's think time includes the client's pacing).
     */
    at: number
    by: By
    choice: ChoiceKey
    decision: number
    /**
     * The position it was taken on, 16 hex digits (§11; records
     * before 2.4.0 have none).
     */
    digest?: string | null
    /** Every option offered was this choice. */
    forced?: boolean
    option: number
    seat: number
    /** The options the seat was shown, when its settings hid some. */
    shown?: number[] | null
    type: 'decision'
    /** The window it was asked in (records before 2.4.0 have none). */
    window?: Window | null
} | {
    at: number
    seat: number
    to: number
    type: 'undo'
} | {
    at: number
    seat: number
    settings: Settings
    type: 'settings'
} | {
    at: number
    error: Error
    seat: number
    type: 'refused'
} | {
    at: number
    decision: number
    seat: number
    text: string
    type: 'feedback'
} | {
    decision: number
    state: string
    turn: number
    type: 'checkpoint'
} | {
    type: 'unknown'
}

export type Error = {
    error: 'stale'
    expected: number
} | {
    error: 'not_your_turn'
} | {
    error: 'option'
    index: number
} | {
    error: 'card'
    id?: number | null
} | {
    error: 'no_undo'
} | {
    error: 'allocation'
    reason: AllocationError
} | {
    error: 'no_votes'
} | {
    error: 'over'
} | {
    error: 'not_joined'
} | {
    error: 'malformed'
    reason: string
} | {
    error: 'rate_limited'
} | {
    error: 'seat_taken'
} | {
    error: 'unknown'
}

export type Event = {
    /** The event told in English, when the seat's settings ask for text. */
    text?: string | null
} & (
    | {
        choice: OptionView
        decision: number
        kind: 'decided'
        /** What an effect asked the choice for, as its `decision` told it. */
        purpose?: Purpose | null
        seat: number
        /**
         * The card (or minion, by its card) whose terms or effect it
         * chose, as its `decision` told it.
         */
        source?: CardRef | null
        window: Window
    }
    | {
        decision: number
        kind: 'auto_passed'
        seat: number
        window: Window
    }
    | {
        kind: 'undone'
        seat: number
        to: number
    }
    | {
        active: number
        kind: 'turn'
        turn: number
    }
    | {
        kind: 'turn_order'
        reversed: boolean
    }
    | {
        kind: 'phase'
        phase: Phase
    }
    | {
        kind: 'transfers'
        left: number
    }
    | {
        crypt: boolean
        kind: 'draw'
        n: number
        seat: number
    }
    | {
        card: Card
        kind: 'revealed'
        seat: number
    }
    | {
        cards: Card[]
        kind: 'looked'
        seat: number
        /**
         * `library`: the top of `seat`'s library, top first — the looking
         * seat's own (Anna "Dictatrix11" Suljic) or the active Methuselah's
         * (Weirding Stone); `crypt`: the top of `seat`'s crypt (Sabbat
         * Inquisitor); `uncontrolled`: a card of `seat`'s uncontrolled
         * region (Harrod); absent, the hand.
         */
        zone?: Zone | null
    }
    | {
        cards: Card[]
        kind: 'hand'
        open: boolean
        seat: number
    }
    | {
        card: Card
        effects?: Effect[]
        kind: 'resolved'
        seat: number
    }
    | {
        card: Card
        kind: 'canceled'
        seat: number
    }
    | {
        cause?: Cause | null
        delta: number
        kind: 'pool'
        pool: number
        seat: number
    }
    | {
        blood: number
        cause?: Cause | null
        delta: number
        kind: 'blood'
        minion: number
    }
    | {
        card: Card
        /**
         * A lasting effect whose card is in the ash heap (a marker on
         * its minion), not a card of its own: no copy.
         */
        effect?: boolean
        kind: 'enters_play'
        /** A minion, of this kind (not a card on the table). */
        minion?: MinionKind | null
        on?: number | null
        /**
         * A minion's owner, when not its controller (a vampire banished to
         * its last controller's region, Banishment): else the seat of the
         * region it came from, as the view's `owner`.
         */
        owner?: number | null
        /** Its controller. */
        seat: number
    }
    | {
        card: Card
        /**
         * Into an uncontrolled region face down, a new vampire there with
         * nothing kept: from play (The Capuchin, Anarch Convert burned), or
         * a banished vampire back face down within it (from 2.41.0:
         * Kaymakli Nightmares); else a card leaving play for it is
         * banished there, face up.
         */
        face_down?: boolean
        from: ZoneRef2
        kind: 'card_moves'
        to: ZoneRef2
    }
    | {
        card: Card
        /**
         * A lasting effect whose card is in the ash heap (a marker on
         * its minion), not a card of its own: no copy.
         */
        effect?: boolean
        kind: 'moves'
        on?: number | null
    }
    | {
        card: Card
        contested?: boolean
        /**
         * A lasting effect whose card is in the ash heap (a marker on
         * its minion), not a card of its own: no copy.
         */
        effect?: boolean
        kind: 'leaves_play'
        minion?: MinionKind | null
        /**
         * Such an effect on no minion (Deploy the Hand's target counter):
         * the Methuselah whose `in_play` it leaves.
         */
        seat?: number | null
        to?: Zone | null
    }
    | {
        copy: number
        kind: 'locked'
        locked: boolean
    }
    | {
        cause?: Cause | null
        copy?: number | null
        counters: number
        delta: number
        kind: 'counters'
        slot?: SlotRef | null
    }
    | {
        cause?: Cause | null
        copy: number
        delta: number
        kind: 'vandal_counters'
        vandal: number
    }
    | {
        copy: number
        kind: 'controller'
        seat: number
    }
    | {
        capacity?: number | null
        kind: 'capacity'
        minion: number
    }
    | {
        kind: 'markers'
        markers: Marker[]
        minion: number
    }
    | {
        kind: 'traits'
        minion: number
        traits: Trait[]
    }
    | {
        kind: 'victory_points'
        seat: number
        vp_halves: number
    }
    | {
        kind: 'title'
        minion: number
        title?: Title | null
    }
    | {
        /** Goes to torpor (true) or leaves it. */
        enters: boolean
        kind: 'torpor'
        minion: number
    }
    | {
        enters: boolean
        kind: 'incapacitated'
        minion: number
    }
    | {
        kind: 'ousted'
        seat: number
    }
    | {
        kind: 'withdrawal_announced'
        seat: number
    }
    | {
        kind: 'withdrawal_broken'
        seat: number
    }
    | {
        kind: 'withdrew'
        seat: number
    }
    | {
        kind: 'edge'
        seat?: number | null
    }
    | {
        kind: 'block_fails'
        minion: number
    }
    | {
        acting: Card
        action: ActionRef
        kind: 'action_starts'
        minion: MinionKind
        seat: number
    }
    | {
        acting: Card
        kind: 'acting_changes'
        minion: MinionKind
        seat: number
    }
    | {
        action: ActionView
        kind: 'action_state'
    }
    | {
        acting: number
        action: ActionRef
        /** The minion that blocked it. */
        blocker?: number | null
        kind: 'action_ends'
        outcome: ActionOutcome
        seat: number
    }
    | {
        /** The political action it was called by. */
        action?: ActionRef | null
        /** A blood hunt's: the diablerist hunted. */
        hunted?: number | null
        kind: 'referendum_ends'
        outcome: ReferendumOutcome
        votes_against: number
        votes_for: number
    }
    | {
        kind: 'referendum_state'
        referendum: ReferendumView
    }
    | {
        kind: 'combat_begins'
        minions: number[]
    }
    | {
        combat: CombatView
        kind: 'combat_state'
    }
    | {
        kind: 'strike_declared'
        minion: number
        strike?: Strike | null
    }
    | {
        kind: 'strikes'
        pair: number
        range: Range
        round: number
        sides: StruckSide[]
    }
    | {
        kind: 'combat_ends'
    }
)

export type GameResult = {
    /**
     * The engine's failure, when it failed: message, location, backtrace;
     * for a game a restart ended, why its record did not read to its end.
     */
    failure?: string | null
    reason: EndReason
    /**
     * The turn the game ended on (for a game a restart ended, the turn
     * its record reads to); absent in records before 1.7.0.
     */
    turns?: number | null
    vp_halves: number[]
    winner?: number | null
}

export type InPlayView = {
    card: Card
    contested?: boolean
    controller: number
    counters?: number
    locked: boolean
    /** Cards stored on it (face down ones hidden to others), top last. */
    stored?: Card[]
    /** Vandal counters (Dominique), apart from its own. */
    vandal?: number
}

/** The answer to `join`. */
export type Joined = {
    /** The engine's version: its commit. */
    engine: string
    game: string
    /** Seconds without a command before the game ends as abandoned. */
    idle_timeout?: number | null
    /** `PROTOCOL_VERSION` of the host. */
    protocol: string
    /** The seat taken (`None` for a public spectator). */
    seat?: number | null
    seats: SeatInfo[]
    settings: Settings
    /** True when joined with the spectator token (read-only public view). */
    spectator?: boolean
    view: TableView
}

/**
 * Public state on a minion beyond blood and cards: counters, marks,
 * effects lasting a while.
 */
export type Marker = {
    /** The card it comes from. */
    card?: number | null
    kind: MarkerKind
    n?: number | null
    /** The Methuselah it belongs to (corruption counters). */
    seat?: number | null
    /** English, when the seat's settings ask for text. */
    text?: string | null
}

/** Public state on a minion beyond blood and cards. */
export type MarkerKind = 
    | 'hostage'
    | 'nightmare'
    | 'torture'
    | 'disease'
    | 'title_contested'
    | 'expelled'
    | 'corruption'
    | 'effect'
    | 'red_list_mark'
    | 'pact'
    | 'taint'
    | 'out_of_play'
    | 'contested'
    | 'burn_counters'
    | 'founder_counters'
    | 'transfusion_counters'
    | 'research_counters'
    | 'seduction_counters'
    | 'status_counters'
    | 'allegiance_counters'
    | 'derangement_counters'
    | 'trap_counters'
    | 'pathos_counters'
    | 'unknown'

export type MinionKind = 'vampire' | 'ally' | 'token' | 'created' | 'imbued' | 'unknown'

/** A minion: named by its card's copy everywhere (options, events). */
export type MinionView = {
    /** Blood (a vampire) or life (an ally). */
    blood: number
    capacity?: number | null
    card: Card
    cards: InPlayView[]
    contested?: boolean
    kind: MinionKind
    locked: boolean
    markers?: Marker[]
    name: string
    /** The Methuselah whose ash heap it goes to, when not its controller. */
    owner?: number | null
    /** Cards stored on it face down (Hukros), hidden to others, top last. */
    stored?: Card[]
    title?: Title | null
    /** Its traits as they stand (Black Hand gained included). */
    traits?: Trait[]
}

/**
 * A card's mode: the printed line it is played from, at which
 * Disciplines and levels, as which card type.
 */
export type Mode = {
    /**
     * What sets it apart from the other modes its printed line splits
     * into (the card's own, offered or not): its effects not all of them
     * have. Empty for a line not split.
     */
    apart?: Effect[]
    /**
     * The card type it is played as, for a card of several types:
     * `action`, `action_modifier`, `reaction`, `combat`, `reflex`…
     */
    card_type?: string | null
    /** Empty for a card without Discipline requirement. */
    disciplines?: DisciplineLevel[]
    index: number
    /**
     * The printed line (one line may split into several modes, told
     * apart by the option's `effects`).
     */
    line: number
}

/** Whom an effect applies to, from the option. */
export type On = 
    | 'target'
    | 'host'
    | 'actor'
    | 'acting'
    | 'chosen'
    | 'card'
    | 'uncontrolled'
    | 'prey'
    | 'unknown'

/** What an option does (the engine's choice kinds). */
export type OptionKind = 
    | 'pass'
    | 'edge_pool'
    | 'pay_contest'
    | 'yield_contest'
    | 'play'
    | 'use_ability'
    | 'resolve_rider'
    | 'resolve_printed'
    | 'burn_in_play'
    | 'burn_pool'
    | 'burn_blood_from'
    | 'set_x'
    | 'discard'
    | 'find_card'
    | 'take_from'
    | 'slot'
    | 'ash_vampire'
    | 'draw_library'
    | 'draw_stored'
    | 'bottom'
    | 'take_equipment'
    | 'take_action'
    | 'declare_block'
    | 'pay_rescue'
    | 'cast_votes'
    | 'cast_edge'
    | 'cast_card_vote'
    | 'burn_for_vote'
    | 'allocate_to'
    | 'choose_seat'
    | 'choose_minion'
    | 'choose_clan'
    | 'choose_circle'
    | 'choose_discipline'
    | 'choose_card'
    | 'allocate_to_card'
    | 'transfer'
    | 'withdraw'
    | 'draw_crypt'
    | 'influence_out'
    | 'merge'
    | 'hand_strike'
    | 'use_maneuver'
    | 'use_press'
    | 'use_prevent'
    | 'pay_block_toll'
    | 'pay_to_cancel'
    | 'strike_combat_ends'
    | 'round_strike'
    | 'take_damage_after_resolution'
    | 'committed_strike'
    | 'burn_weapon_strike'
    | 'employ_from_hand'
    | 'burn_blood_for_intercept'
    | 'unlock_for_blood'
    | 'unlock_infernal'
    | 'continue_action'
    | 'gain_strength'
    | 'burn_blood_to_avoid'
    | 'burn_corruption_to_fail'
    | 'burn_corruption_to_unlock'
    | 'diablerise'
    | 'cancel_combat'
    | 'name_card'
    | 'withdraw_from_game'
    | 'follow_path'
    | 'skip_turn'
    | 'torpor_after_resolution'
    | 'meet_as'
    | 'end_combat'
    | 'cast_granted_votes'
    | 'version'
    | 'unknown'

/**
 * An option offered: its index (what an answer names), what it is, and
 * what it does.
 */
export type OptionView = {
    /** An ability's: how many its source has (`key.ability` says which). */
    abilities?: number | null
    /** Which of a card's abilities, when it has several. */
    ability?: number | null
    /** The action a minion takes (`take_action`). */
    action?: ActionKind | null
    /** The minion playing the card, using the ability, taking the action. */
    actor?: number | null
    /** An amount: blood, pool, votes, X, points. */
    amount?: number | null
    /**
     * An ability's: what sets it apart from its source's other abilities,
     * offered or not (its effects not all of them have, alike on every
     * option of the ability, whatever its actor or target). Empty for a
     * lone ability, or one its effects do not tell apart: then its number.
     */
    apart?: Effect[]
    /** The blood an ability moves onto (+) or off (−) the vampire it is on. */
    blood?: number | null
    /** The card played, used, taken, discarded or named. */
    card?: CardRef | null
    /**
     * What taking it does when its key does not say: a cost, what a
     * chosen Methuselah or minion gets, an ability's effects, what a
     * pass lets happen.
     */
    effects?: Effect[]
    /** For or against a referendum. */
    favor?: boolean | null
    /**
     * The engine's index: stable while the decision is pending, even when
     * the seat's settings hide other options.
     */
    index: number
    kind: OptionKind
    /**
     * The minion the option is about otherwise (blocker, voter, payer,
     * the vampire an ability is on).
     */
    minion?: number | null
    /** The mode a card is played in (`play`). */
    mode?: Mode | null
    /**
     * An uncontrolled vampire the option names, by its place (its card
     * face down to the others: `target` names its copy only to who
     * sees it).
     */
    slot?: SlotRef | null
    target?: Target | null
    /** The option in English, when the seat's settings ask for text. */
    text?: string | null
    /** An ability's: who uses it, a minion or the Methuselah with none. */
    user?: User | null
    /** A clan, a Discipline, a circle chosen: its snake_case id. */
    value?: string | null
    /** Where a card chosen by name comes from (a search). */
    zone?: ZoneRef | null
}

export type Over = {
    reason: EndReason
    view: TableView
    /** Per seat, in halves of a victory point. */
    vp_halves: number[]
    /**
     * The game's winner: the most victory points, at least 2 of them,
     * alone.
     */
    winner?: number | null
}

/** The active Methuselah's phase. */
export type Phase = 'unlock' | 'master' | 'minion' | 'influence' | 'discard' | 'over' | 'unknown'

export type Player = {
    settings?: Settings
    type: 'human'
} | {
    profile: string
    type: 'bot'
} | {
    settings?: Settings
    type: 'external_agent'
}

/**
 * What a choice an effect asks is for (the engine's interrupt): with
 * `source`, what the decision chooses. Open: a later engine adds more.
 */
export type Purpose = 
    | 'move_card_to_titled'
    | 'move_off_burned_bearer'
    | 'secret_number'
    | 'search_equip_for'
    | 'put_in_play_search'
    | 'move_card_to_oldest'
    | 'may_prevent_for_blood'
    | 'shortfall_picks'
    | 'may_unlock'
    | 'give_card_to'
    | 'give_blood'
    | 'move_between'
    | 'diablerie_equipment'
    | 'pay_or_burn'
    | 'lock_or_discard'
    | 'blood_or_burned'
    | 'replacement'
    | 'draw_up'
    | 'draws'
    | 'bottom'
    | 'store_search'
    | 'entry_burn'
    | 'entry_remove_or_burn'
    | 'block_toll'
    | 'cancel_attempt'
    | 'margin_pool'
    | 'margin_blood'
    | 'minion_of'
    | 'corruption_owner'
    | 'avoid_damage'
    | 'discard_from_hand_of'
    | 'reorder'
    | 'discard_chosen'
    | 'remove_from_ash'
    | 'discipline_search'
    | 'may_draw_extra'
    | 'pursuit_draw'
    | 'pursuit_discard'
    | 'purge_pick'
    | 'steal_up_to'
    | 'move_blood_up_to'
    | 'ally_search'
    | 'remove_uncontrolled'
    | 'choose_for_card'
    | 'exchange_anarch'
    | 'pool_for_card'
    | 'lock_for_pool'
    | 'steal_for_corruption'
    | 'make_anarch'
    | 'burn_blood_to_anarch'
    | 'gain_victim_discipline'
    | 'may_join_combat'
    | 'move_clot'
    | 'clot_fate'
    | 'award_trophy'
    | 'take_chosen'
    | 'choose_card_circle'
    | 'burn_or_fail'
    | 'prey_slot_half'
    | 'may_new_combat'
    | 'swap_equip_from_prey'
    | 'ashur_picks'
    | 'becomes_anarch'
    | 'anarch_convert'
    | 'uncontrolled_blood'
    | 'lock_or_pay'
    | 'pool_or_vampire'
    | 'pool_or_no_transfers'
    | 'blood_or_camarilla'
    | 'store_own_ash'
    | 'stored_to_library_top'
    | 'library_to_hand'
    | 'crypt_search'
    | 'crypt_top_pick'
    | 'prey_slot_to_pool'
    | 'distribute_from'
    | 'circle_blood'
    | 'pool_to_vampires'
    | 'base_search'
    | 'choose_circle'
    | 'ally_from_ash'
    | 'may_recycle_canceled'
    | 'name_uncontrolled'
    | 'name_slot_pair'
    | 'beast_disciplines'
    | 'store_prey_ash'
    | 'name_own_ash_card'
    | 'name_ash_vampire'
    | 'name_ash_pair'
    | 'may_put_on'
    | 'may_add_counter'
    | 'may_store_aim'
    | 'may_bottom_top'
    | 'may_torture'
    | 'may_gain_pool'
    | 'may_gain_hand_size'
    | 'ready_titled_left'
    | 'name_master_discipline'
    | 'name_ash_equipment'
    | 'store_own_hand'
    | 'store_up_to'
    | 'buy_title'
    | 'move_for_blood'
    | 'redraw'
    | 'gain_conviction'
    | 'burn_convictions'
    | 'x_convictions'
    | 'avenge_imbued'
    | 'name_conviction'
    | 'power_search'
    | 'may_cancel_combat'
    | 'put_found_on'
    | 'reduction_at_resolution'
    | 'dual_form_kept'
    | 'ash_to_library_top'
    | 'ash_to_library_bottom'
    | 'cut_library'
    | 'retake_from_ash'
    | 'may_lock_for_blood'
    | 'may_burn_looked_master'
    | 'may_move_blood'
    | 'may_fail_action'
    | 'may_lock_to_fight'
    | 'search_onto'
    | 'hand_card_away'
    | 'exchange_looked'
    | 'may_burn_for_block'
    | 'may_bottom_looked'
    | 'may_return_discards'
    | 'burn_over_capacity'
    | 'burn_from_library_top'
    | 'crypt_to_ready'
    | 'steal_from_slot'
    | 'blood_for_votes'
    | 'store_from_ash_of'
    | 'blood_to_card_up_to'
    | 'may_lock_card_for_block'
    | 'blood_or_pool'
    | 'replace_from_research'
    | 'placed_discipline'
    | 'research_search'
    | 'may_burn_edge_for_pool'
    | 'library_to_top'
    | 'second_copy_onto'
    | 'return_before_burn'
    | 'redirect_first'
    | 'drain_before_steals'
    | 'draw_up_to'
    | 'bind_location'
    | 'may_mill_copy'
    | 'burn_order'
    | 'may_skip_turn'
    | 'looked_to_hand'
    | 'masters_from_hand'
    | 'may_take_title'
    | 'may_take_edge'
    | 'torpor_massacre'
    | 'take_counters_up_to'
    | 'guess_number'
    | 'bid'
    | 'named_x'
    | 'may_burn_blood_to_burn_pool'
    | 'name_any_ash_minion'
    | 'represent_picks'
    | 'burn_copies_pick'
    | 'replace_from_ash'
    | 'may_burn_instead_of_unlock'
    | 'may_burn_ally_for_location'
    | 'counter_destination'
    | 'may_burn_weapon'
    | 'may_set_next_range'
    | 'block_would_succeed'
    | 'may_gain_blood'
    | 'keep_spent_blood'
    | 'burn_replacement'
    | 'pool_or_minion_burned'
    | 'rock_paper_scissors'
    | 'may_lock_to_discard_looked'
    | 'entry_remove_for_life'
    | 'blood_or_no_strike'
    | 'name_action_discipline'
    | 'named_onto_or_damage'
    | 'damage_voter_for_blood'
    | 'may_discard_for_block'
    | 'may_take_aggravated_as_normal'
    | 'retainer_burns_weapon_or_damage'
    | 'master_from_hand_or_burn'
    | 'may_burn_blood_to_peek'
    | 'combat_stand_in'
    | 'retainer_search'
    | 'burn_blood_up_to'
    | 'favor_auction'
    | 'contest_payment'
    | 'extra_hires'
    | 'may_join_sect'
    | 'burn_locations_for_pool'
    | 'placed_clan'
    | 'retainer_damage_order'
    | 'may_move_edge_pool'
    | 'name_ash_retainer'
    | 'may_hunt_blood_to_pool'
    | 'found_version'
    | 'may_discard_to_keep'
    | 'boon_auction'
    | 'hide_one_card'
    | 'look_prey_slot'
    | 'may_lock_for_discipline_search'
    | 'coerced_side'
    | 'played_card_to_hand'
    | 'name_target_ash_card'
    | 'may_cancel_hunting_ground'
    | 'may_gain_pool_for_card'
    | 'may_ready_chosen'
    | 'choose_uncontrolled_for_card'
    | 'action_x'
    | 'may_put_discarded_on_actor'
    | 'prey_replacement'
    | 'equip_from_hand_on_entry'
    | 'name_clan'
    | 'time_auction'
    | 'remove_clan_vampire_or_burn'
    | 'unknown'

export type Range = 'close' | 'long' | 'unknown'

export type Recipient = {
    cap?: number | null
    /** What one point does to it ("burns 1 pool": `pool`, `n` −1). */
    effects?: Effect[]
    to: Target
}

export type ReferendumOutcome = 'passes' | 'fails' | 'canceled' | 'unknown'

export type ReferendumStep = 'terms' | 'polling' | 'shortfall' | 'choose' | 'unknown'

export type ReferendumView = {
    caller: number
    /** The calling minion, if any (a blood hunt's has none). */
    calling?: number | null
    /** The political card (or what calls it). */
    card?: number | null
    step: ReferendumStep
    terms: Terms
    /** Every vote cast so far, in order. */
    votes: Vote[]
    votes_against: number
    votes_for: number
}

/** What a chosen minion or Methuselah becomes for the card choosing it. */
export type Role = 
    | 'does_not_unlock'
    | 'unblockable_non_bleed'
    | 'chosen'
    | 'anarch'
    | 'expelled'
    | 'camarilla'
    | 'unknown'

/** One interactive seat's one-time claim code (`POST /games`). */
export type SeatClaim = {
    /**
     * One-time claim code exchanged at `POST /games/{game}/claim` for a
     * private seat token.
     */
    claim: string
    seat: number
}

export type SeatInfo = {
    /** The bot profile; absent for a human or external agent. */
    bot?: string | null
    /** Whether an interactive seat is currently connected; absent for a bot. */
    connected?: boolean | null
    kind: SeatKind
    name: string
}

/** Who controls a seat at the table (`SeatInfo::kind`). */
export type SeatKind = 'human' | 'bot' | 'external_agent' | 'unknown'

export type SeatSpec = {
    /**
     * Left out (or empty) on a bot seat, the server deals one (at two seats a
     * two-player list): no vampire shared with another seat but Anarch Convert
     * and one other at 1–2 copies (protocol §10 `POST /games`).
     */
    deck?: Record<string, number>
    /**
     * Shown to the table; a human seat's is not recorded (records say
     * "human").
     */
    name: string
    player: Player
}

export type SeatView = {
    ash_heap: Card[]
    /** Top last. */
    crypt: Card[]
    edge: boolean
    hand: Card[]
    /** Cards in play the seat controls on no minion. */
    in_play: InPlayView[]
    /**
     * Imbued that lost their last life, controlled, not ready, a life
     * gained there keeping them in it (rulebook "Appendix: Imbued Rules"
     * 5; rules-qa 87.43).
     */
    incapacitated?: MinionView[]
    /** Top last. */
    library: Card[]
    /** Cards the seat is playing, not resolved yet. */
    limbo: Card[]
    name: string
    /** Out of the game: ousted, or withdrawn (`withdrew`). */
    ousted: boolean
    pool: number
    predator: number
    prey: number
    ready: MinionView[]
    removed: Card[]
    /**
     * The research area (Research): face down, the cards seen by the
     * seat only, backs to the others.
     */
    research?: Card[]
    seat: number
    /**
     * A shattered counter: the pool burned each unlock phase (Shatter
     * the Gate); omitted with none.
     */
    shattered?: number
    torpor: MinionView[]
    /**
     * Library cards in the uncontrolled region with training counters
     * (Web of Knives Recruit), out of play: `counters` the training
     * counters.
     */
    training?: InPlayView[]
    uncontrolled: SlotView[]
    /**
     * Victory points, in halves of a point (a survivor at the time limit
     * scores 1 half).
     */
    vp_halves: number
    /** A withdrawal announced and not broken (§1). */
    withdrawing?: boolean
    /** Out of the game by a withdrawal. */
    withdrew?: boolean
}

/**
 * A seat's preferences (fields left out take their default); changed during
 * the game by `Command::Settings` (docs/protocol.md §8).
 */
export type Settings = {
    /**
     * Asked about every opportunity (true), or only in its moment (false): a
     * wake outside an action that concerns the seat, a block denial short of
     * the action's stealth, an any-time ability where nothing else is on offer
     * are passed over; a decision left with a pass alone passes by itself.
     */
    opportunities?: boolean
    /**
     * Per-window stop / auto-pass overrides: absent windows follow
     * `opportunities`.
     */
    stops?: Record<string, StopMode>
    /**
     * English renderings beside the data (`text` on options, events, markers,
     * strikes; a decision's `prompt`): for a client that does not compose its
     * own.
     */
    text?: boolean
    /**
     * Table views sent on every step (bots' included: a client animating each
     * move) or only with the seat's decisions and the game's end.
     */
    views?: Views
}

/**
 * Some settings to change; the others stay. In `stops`, a `null` value clears
 * that window's override back to the default (`opportunities`).
 */
export type SettingsPatch = {
    opportunities?: boolean | null
    stops?: Record<string, StopMode | null> | null
    text?: boolean | null
    views?: Views | null
}

/**
 * A vampire of `seat`'s uncontrolled region, by its position in the
 * view's `uncontrolled`.
 */
export type SlotRef = {
    seat: number
    slot: number
}

export type SlotView = {
    /** A banished vampire, waiting to be influenced out again. */
    banished?: boolean
    card: Card
    /** The cards it carries there, out of play until it returns. */
    cards?: Card[]
    counters: number
}

/**
 * Per-window stop / auto-pass override (`Settings::stops`,
 * docs/protocol.md §8).
 */
export type StopMode = 'stop' | 'auto_pass' | 'unknown'

export type Strike = {
    aggravated?: boolean
    /** The card it comes from (a weapon, a strike card). */
    card?: number | null
    kind: StrikeKind
    /**
     * Damage or blood stolen; in a combat, a damage strike's: what it
     * inflicts now if it lands, before prevention.
     */
    n?: number | null
    ranged?: boolean
    /** Resolved this pair: its damage, before prevention. */
    resolved?: number | null
    /** English, when the seat's settings ask for text. */
    text?: string | null
}

export type StrikeKind = 
    | 'hand'
    | 'melee'
    | 'dodge'
    | 'combat_ends'
    | 'damage'
    | 'steal_blood'
    | 'torpor_or_burn'
    | 'torpor'
    | 'burn_weapon'
    | 'burn_equipment'
    | 'ranged_burn_equipment'
    | 'corrupt'
    | 'card_effect'
    | 'steal_weapon'
    | 'burn_life'
    | 'steal_equipment'
    | 'steal_minion'
    | 'unknown'

export type StruckSide = {
    /**
     * The damage the side inflicts this pair, before prevention: its
     * strike's, its retainers' and environmental damage.
     */
    damage: number
    minion: number
    strike?: Strike | null
    /** The strike's share of `damage`. */
    strike_damage?: number
}

export type TableView = {
    action?: ActionView | null
    active: number
    combat?: CombatView | null
    /** The next decision's number. */
    decision: number
    phase: Phase
    referendum?: ReferendumView | null
    seats: SeatView[]
    /** The active seat's transfers left, during its influence phase. */
    transfers?: number | null
    /** Game turn, from 1. */
    turn: number
    /**
     * Turns go to the right, to each seat's predator (Reversal of
     * Fortunes); the prey is still to the left.
     */
    turns_reversed?: boolean
    /** The viewing seat; absent: every card shown (records, tests). */
    viewer?: number | null
}

/**
 * What an action or an option is aimed at: a Methuselah, or a card on
 * the table (a minion, an uncontrolled vampire, a card in play).
 */
export type Target = {
    kind: 'seat'
    seat: number
} | {
    copy: number
    kind: 'card'
}

/** A deck measured, with its decklist. */
export type TaughtDeck = {
    /** The event's day, `YYYY-MM-DD`. */
    date: string
    /** The event it won. */
    event: string
    /** Games played with it. */
    games: number
    /** The decklist, as `GET /catalog` gives it. */
    list: Record<string, number>
    /** The deck's name in `GET /catalog`. */
    name: string
    /** The deck's own name: `name` without its ` (event, date)`. */
    title: string
    /** Its TWDA id. */
    twda: string
    /** Its victory points a game. */
    vp: number
    /**
     * Its share of the victory points scored at its tables: 0.25 is
     * even at four seats.
     */
    vp_share: number
    /** Games it won. */
    wins: number
}

/** The served weights' measure, weakest deck first. */
export type TaughtDecks = {
    /** By `vp_share`, the lowest first. */
    decks: TaughtDeck[]
    /** The engine commit the games ran on. */
    engine: string
    /**
     * How, in one line: the deck at one seat, the weights on precons at
     * the others, the games a deck.
     */
    measure: string
    /** The day measured, `YYYY-MM-DD`. */
    measured: string
    /** The SHA-256 of the weights measured: `GET /version`'s `weights`. */
    weights: string
}

/** A referendum's terms chosen so far. */
export type Terms = {
    allocated?: Allocated[]
    cards?: number[]
    /** Snake_case clan id. */
    clan?: string | null
    /**
     * The Methuselahs points are still to be allocated to, in order: the
     * first is allocated to now, the last gets the rest.
     */
    pending?: number[]
    seats?: number[]
}

/** A vampire's title. */
export type Title = {
    /**
     * `primogen`, `prince`, `baron`, `justicar`, `inner_circle`,
     * `archbishop`, `bishop`, `cardinal`, `priscus`, `regent`, `magaji`,
     * `independent`, `laibon` or `camarilla` (a unique title named in
     * `of`), `votes` (a title by its votes only).
     */
    id: string
    /**
     * The city (a prince, a baron, an archbishop), the clan (a justicar,
     * the Inner Circle) or an independent, Laibon or Camarilla title's
     * name.
     */
    of?: string | null
    /**
     * Its votes, when the title says them (`independent`, `laibon`,
     * `camarilla`, `votes`).
     */
    votes?: number | null
}

/**
 * A minion's trait (rulebook "Traits"), printed or gained; a trait
 * with a parameter (Slave, a circle) is not one of them.
 */
export type Trait = 
    | 'black_hand'
    | 'infernal'
    | 'red_list'
    | 'blood_cursed'
    | 'scarce'
    | 'sterile'
    | 'seraph'
    | 'path_of_caine'
    | 'path_of_cathari'
    | 'path_of_death_and_the_soul'
    | 'path_of_power_and_the_inner_voice'
    | 'unknown'

/**
 * Who uses an ability: a minion (the option's `actor` when it has one,
 * else the minion the card is on, the ally it is, the vampire whose text
 * it is), or a Methuselah with none (a master's, a location's, a
 * vampire's text its controller's prey uses).
 */
export type User = {
    kind: 'methuselah'
    seat: number
} | {
    copy: number
    kind: 'minion'
}

export type Views = 'decisions' | 'steps'

export type Vote = {
    /** An abstention: not tallied. */
    canceled?: boolean
    /** The minion or card in play casting it. */
    copy?: number | null
    favor: boolean
    n: number
    seat: number
    source: VoteSource
}

/** Where votes come from. */
export type VoteSource = 'edge' | 'vampire' | 'printed' | 'card' | 'in_play' | 'pool' | 'granted' | 'unknown'

/**
 * The votes the seat can cast now each way, all at once with
 * `Command::VoteAll` (its vampires' and its calling card's).
 */
export type VoteTotals = {
    against: number
    favor: number
}

/** What an effect waits on. */
export type When = 'successful' | 'bleed_successful' | 'unknown'

/** The window a decision is asked in. */
export type Window = 
    | 'unlock_abilities'
    | 'master_phase'
    | 'minion_phase'
    | 'action_as_announced'
    | 'action_after_resolution'
    | 'action_would_be_successful'
    | 'action_blocks_declined'
    | 'action_blocked'
    | 'action_after_combat'
    | 'torpor_block'
    | 'rescue_cost'
    | 'entry_effect'
    | 'block_toll'
    | 'distribution'
    | 'blood_hunt_polling'
    | 'referendum_terms'
    | 'referendum_polling'
    | 'discard_down'
    | 'action_terms'
    | 'library_search'
    | 'action_exchange'
    | 'draw'
    | 'bottom_cards'
    | 'influence_transfers'
    | 'discard_phase'
    | 'combat_before_range'
    | 'combat_determine_range'
    | 'combat_before_strikes'
    | 'combat_strike'
    | 'combat_before_resolution'
    | 'combat_prevention'
    | 'combat_prevention_allocation'
    | 'combat_additional_strikes'
    | 'combat_press'
    | 'combat_end_of_round'
    | 'play_terms'
    | 'rider_terms'
    | 'phase_impulse'
    | 'card_as_played'
    | 'action_block'
    | 'resolution_choice'
    | 'unknown'

/** A seat's zone. */
export type Zone = 
    | 'crypt'
    | 'library'
    | 'hand'
    | 'ash_heap'
    | 'removed'
    | 'uncontrolled'
    | 'ready'
    | 'torpor'
    | 'in_play'
    | 'limbo'
    | 'stored'
    | 'training'
    | 'incapacitated'
    | 'research'
    | 'unknown'

export type ZoneRef = {
    seat: number
    zone: Zone
}

/**
 * A seat's zone, and the card or minion a card is on (stored on a card,
 * in play on a minion).
 */
export type ZoneRef2 = {
    /**
     * The card it is stored on (`stored`), the minion it is on
     * (`in_play`).
     */
    on?: number | null
    /**
     * The place's holder as the card moved: a zone's seat, a card's
     * controller, a minion's (the minion's for a card on it).
     */
    seat: number
    /**
     * In an uncontrolled region (`from`: the one it leaves, `to`: the
     * one it goes to): its place there, from the first, the moves told
     * before it applied.
     */
    slot?: number | null
    zone: Zone
}
