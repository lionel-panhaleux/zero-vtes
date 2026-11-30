//! Statistical uniformity, autocorrelation, and sub-stream isolation tests for
//! the engine's keyed ChaCha8 Fisher-Yates shuffler and Lemire `below()`.

use zvtes::decks::Deck;
use zvtes::game::Engine;
use zvtes::rng::{GameRng, Rng};

const DEALS: usize = 100_000;

fn pearson(xs: &[f64], ys: &[f64]) -> f64 {
    assert_eq!(xs.len(), ys.len());
    let n = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let (mut num, mut dx, mut dy) = (0.0, 0.0, 0.0);
    for (&x, &y) in xs.iter().zip(ys) {
        let ax = x - mx;
        let ay = y - my;
        num += ax * ay;
        dx += ax * ax;
        dy += ay * ay;
    }
    num / (dx * dy).sqrt()
}

/// 100,000 deals of a 60-card library and a 12-card crypt across sequential
/// seeds: every slot's card distribution and opening-hand frequencies pass
/// chi-squared uniformity bounds.
#[test]
fn library_and_crypt_uniformity_over_100k_deals() {
    const LIB: usize = 60;
    const CRYPT: usize = 12;
    const HAND: usize = 7;

    let mut lib_pos = vec![[0u32; LIB]; LIB];
    let mut hand_seen = [0u32; LIB];
    let mut crypt_pos = vec![[0u32; CRYPT]; CRYPT];
    let mut lib_deck: Vec<usize> = (0..LIB).collect();
    let mut crypt_deck: Vec<usize> = (0..CRYPT).collect();

    for seed in 0..DEALS as u128 {
        for (i, c) in lib_deck.iter_mut().enumerate() {
            *c = i;
        }
        let mut r_lib = Rng::from_seed(seed, 1, 0);
        r_lib.shuffle(&mut lib_deck);
        for (pos, &card) in lib_deck.iter().enumerate() {
            lib_pos[pos][card] += 1;
            if pos >= LIB - HAND {
                hand_seen[card] += 1;
            }
        }

        for (i, c) in crypt_deck.iter_mut().enumerate() {
            *c = i;
        }
        let mut r_crypt = Rng::from_seed(seed, 2, 0);
        r_crypt.shuffle(&mut crypt_deck);
        for (pos, &card) in crypt_deck.iter().enumerate() {
            crypt_pos[pos][card] += 1;
        }
    }

    // Per-slot chi-squared against uniform expectation DEALS / N (6-sigma cap:
    // df + 6 * sqrt(2 * df)).
    let check_matrix = |name: &str, mat: &[Vec<u32>]| {
        let n = mat.len();
        let df = (n - 1) as f64;
        let exp = DEALS as f64 / n as f64;
        let max_chi2 = df + 6.0 * (2.0 * df).sqrt();
        for (pos, row) in mat.iter().enumerate() {
            let chi2: f64 = row
                .iter()
                .map(|&obs| {
                    let d = obs as f64 - exp;
                    d * d / exp
                })
                .sum();
            assert!(
                chi2 < max_chi2,
                "{name} slot {pos}: chi2={chi2:.2} >= {max_chi2:.2}"
            );
        }
    };

    let lib_mat: Vec<Vec<u32>> = lib_pos.iter().map(|r| r.to_vec()).collect();
    let crypt_mat: Vec<Vec<u32>> = crypt_pos.iter().map(|r| r.to_vec()).collect();
    check_matrix("library-60", &lib_mat);
    check_matrix("crypt-12", &crypt_mat);

    let hand_exp = DEALS as f64 * HAND as f64 / LIB as f64;
    let hand_se =
        (DEALS as f64 * (HAND as f64 / LIB as f64) * (1.0 - HAND as f64 / LIB as f64)).sqrt();
    for (card, &obs) in hand_seen.iter().enumerate() {
        let z = (obs as f64 - hand_exp).abs() / hand_se;
        assert!(
            z < 6.0,
            "opening hand card {card}: obs={obs}, exp={hand_exp:.1}, z={z:.2}"
        );
    }
}

/// 100,000 deals of a 90-card library: no intra-deal adjacent correlation and
/// no lag-1 autocorrelation across sequential seeds.
#[test]
fn shuffle_autocorrelation_over_100k_deals() {
    const N: usize = 90;
    let mut deck: Vec<usize> = (0..N).collect();
    let mut top = Vec::with_capacity(DEALS);
    let mut next_card = Vec::with_capacity(DEALS);
    let mut bottom = Vec::with_capacity(DEALS);

    for seed in 0..DEALS as u128 {
        for (i, c) in deck.iter_mut().enumerate() {
            *c = i;
        }
        let mut rng = Rng::from_seed(seed, 1, 0);
        rng.shuffle(&mut deck);
        top.push(deck[N - 1] as f64);
        next_card.push(deck[N - 2] as f64);
        bottom.push(deck[0] as f64);
    }

    // Intra-deal correlation between adjacent top cards
    // (expected -1/(N-1) ≈ -0.0112).
    let expected_adj = -1.0 / (N - 1) as f64;
    let r_adj = pearson(&top, &next_card);
    assert!(
        (r_adj - expected_adj).abs() < 0.02,
        "adjacent top-card correlation r={r_adj:.5}, expected {expected_adj:.5}"
    );
    let r_ends = pearson(&top, &bottom);
    assert!(
        (r_ends - expected_adj).abs() < 0.02,
        "top-vs-bottom correlation r={r_ends:.5}, expected {expected_adj:.5}"
    );

    // Cross-seed lag-1 autocorrelation across sequential seeds 0..DEALS.
    let r_lag1 = pearson(&top[..DEALS - 1], &top[1..]);
    assert!(
        r_lag1.abs() < 0.02,
        "cross-seed lag-1 autocorrelation r={r_lag1:.5}"
    );
}

/// Lemire exact multiply-shift `below()` is strictly bounded and uniform for
/// non-power-of-two moduli.
#[test]
fn lemire_below_is_exact_and_unbiased() {
    let mut rng = Rng::from_seed(0x0123_4567_89ab_cdef_fedc_ba98_7654_3210, 3, 0);
    for &n in &[1usize, 2, 3, 7, 12, 60, 90] {
        let mut counts = vec![0u32; n];
        for _ in 0..DEALS {
            let x = rng.below(n);
            assert!(x < n);
            counts[x] += 1;
        }
        if n > 1 {
            let df = (n - 1) as f64;
            let exp = DEALS as f64 / n as f64;
            let chi2: f64 = counts
                .iter()
                .map(|&obs| {
                    let d = obs as f64 - exp;
                    d * d / exp
                })
                .sum();
            let max_chi2 = df + 6.0 * (2.0 * df).sqrt();
            assert!(
                chi2 < max_chi2,
                "below({n}): chi2={chi2:.2} >= {max_chi2:.2}"
            );
        }
    }
}

/// Keyed per-(seat, zone) sub-streams isolate deals and shuffles: changing
/// seat 0's deck size or shuffling seat 2's library never alters another
/// seat's library, crypt, or opening hand.
#[test]
fn substreams_are_isolated_across_seats_and_zones() {
    let p0 = Deck::precon(0);
    let p1 = Deck::precon(1);
    let p2 = Deck::precon(2);
    let p3 = Deck::precon(3);
    // Double seat 0's first library entry in game B so seat 0 draws a
    // different number of random numbers during deal.
    let mut longer_lib = p0.library.to_vec();
    longer_lib[0].1 += 15;
    let seed: u128 = 0xdead_beef_cafe_babe_0123_4567_89ab_cdef;
    let a = Engine::with_lists_128(
        seed,
        &[
            (p0.crypt, p0.library),
            (p1.crypt, p1.library),
            (p2.crypt, p2.library),
            (p3.crypt, p3.library),
        ],
    );
    let b = Engine::with_lists_128(
        seed,
        &[
            (p0.crypt, &longer_lib),
            (p1.crypt, p1.library),
            (p2.crypt, p2.library),
            (p3.crypt, p3.library),
        ],
    );
    // Seat 0's crypt is also isolated from its own library size change.
    assert_eq!(&a.state.seats[0].crypt[..], &b.state.seats[0].crypt[..]);
    assert_eq!(
        a.state.seats[0]
            .uncontrolled
            .iter()
            .map(|u| u.card)
            .collect::<Vec<_>>(),
        b.state.seats[0]
            .uncontrolled
            .iter()
            .map(|u| u.card)
            .collect::<Vec<_>>()
    );
    for s in 1..4 {
        assert_eq!(
            &a.state.seats[s].library[..],
            &b.state.seats[s].library[..],
            "seat {s} library drifted"
        );
        assert_eq!(
            &a.state.seats[s].hand[..],
            &b.state.seats[s].hand[..],
            "seat {s} hand drifted"
        );
        assert_eq!(
            &a.state.seats[s].crypt[..],
            &b.state.seats[s].crypt[..],
            "seat {s} crypt drifted"
        );
    }

    // Independent GameRng streams: advancing seat 2 library and effect leaves
    // seat 0 library and crypt identical.
    let mut r1 = GameRng::new(seed, 4);
    let mut r2 = GameRng::new(seed, 4);
    for _ in 0..500 {
        r2.library(zvtes::ids::SeatId(2)).next_u64();
        r2.crypt(zvtes::ids::SeatId(3)).next_u64();
        r2.effect().next_u64();
    }
    for _ in 0..32 {
        assert_eq!(
            r1.library(zvtes::ids::SeatId(0)).next_u64(),
            r2.library(zvtes::ids::SeatId(0)).next_u64()
        );
        assert_eq!(
            r1.crypt(zvtes::ids::SeatId(0)).next_u64(),
            r2.crypt(zvtes::ids::SeatId(0)).next_u64()
        );
    }

    // High bits of a 128-bit seed change the deal.
    let c = Engine::with_lists_128(
        seed ^ (1u128 << 127),
        &[
            (p0.crypt, p0.library),
            (p1.crypt, p1.library),
            (p2.crypt, p2.library),
            (p3.crypt, p3.library),
        ],
    );
    assert_ne!(&a.state.seats[0].library[..], &c.state.seats[0].library[..]);
}
