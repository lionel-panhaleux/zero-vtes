use crate::ids::SeatId;

const CHACHA_CONST_128: [u32; 4] = [0x6170_7865, 0x3120_646e, 0x7962_2d36, 0x6b20_6574];

const DOMAIN_LIBRARY: u32 = 1;
const DOMAIN_CRYPT: u32 = 2;
const DOMAIN_EFFECT: u32 = 3;

/// Pure-Rust ChaCha8 stream (djb 128-bit key, 64-bit block counter, 64-bit
/// stream id): zero external dependencies and exact Lemire bounded sampling.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct ChaCha8 {
    key: [u32; 4],
    stream: [u32; 2],
    counter: u64,
    buf: [u64; 8],
    idx: u8,
}

impl ChaCha8 {
    pub fn new(seed: u128, domain: u32, seat: u32) -> Self {
        let bytes = seed.to_le_bytes();
        let key = [
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        ];
        Self {
            key,
            stream: [domain, seat],
            counter: 0,
            buf: [0; 8],
            idx: 8,
        }
    }

    #[inline]
    fn quarter_round(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(16);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(12);
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(8);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(7);
    }

    fn refill(&mut self) {
        let state = [
            CHACHA_CONST_128[0],
            CHACHA_CONST_128[1],
            CHACHA_CONST_128[2],
            CHACHA_CONST_128[3],
            self.key[0],
            self.key[1],
            self.key[2],
            self.key[3],
            self.key[0],
            self.key[1],
            self.key[2],
            self.key[3],
            self.counter as u32,
            (self.counter >> 32) as u32,
            self.stream[0],
            self.stream[1],
        ];
        let mut w = state;
        for _ in 0..4 {
            Self::quarter_round(&mut w, 0, 4, 8, 12);
            Self::quarter_round(&mut w, 1, 5, 9, 13);
            Self::quarter_round(&mut w, 2, 6, 10, 14);
            Self::quarter_round(&mut w, 3, 7, 11, 15);
            Self::quarter_round(&mut w, 0, 5, 10, 15);
            Self::quarter_round(&mut w, 1, 6, 11, 12);
            Self::quarter_round(&mut w, 2, 7, 8, 13);
            Self::quarter_round(&mut w, 3, 4, 9, 14);
        }
        for i in 0..16 {
            w[i] = w[i].wrapping_add(state[i]);
        }
        for k in 0..8 {
            self.buf[k] = (w[2 * k] as u64) | ((w[2 * k + 1] as u64) << 32);
        }
        self.counter = self.counter.wrapping_add(1);
        self.idx = 0;
    }

    pub fn next_u64(&mut self) -> u64 {
        if self.idx >= 8 {
            self.refill();
        }
        let out = self.buf[self.idx as usize];
        self.idx += 1;
        out
    }

    /// Exact unbiased uniform integer in [0, n) via Lemire multiply-shift.
    pub fn below(&mut self, n: usize) -> usize {
        let s = n as u64;
        debug_assert!(s > 0);
        let mut x = self.next_u64();
        let mut m = (x as u128) * (s as u128);
        let mut l = m as u64;
        if l < s {
            let t = s.wrapping_neg() % s;
            while l < t {
                x = self.next_u64();
                m = (x as u128) * (s as u128);
                l = m as u64;
            }
        }
        (m >> 64) as usize
    }
}

/// Legacy single-stream SplitMix64 retained for pre-2.42 record replay.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// Deterministic random stream: ChaCha8 by default, or legacy SplitMix64 for
/// pre-2.42 record replay.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Rng {
    ChaCha8(ChaCha8),
    Legacy(SplitMix64),
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self::ChaCha8(ChaCha8::new(seed as u128, 0, 0))
    }

    pub fn from_seed(seed: u128, domain: u32, seat: u32) -> Self {
        Self::ChaCha8(ChaCha8::new(seed, domain, seat))
    }

    pub fn legacy(seed: u64) -> Self {
        Self::Legacy(SplitMix64::new(seed))
    }

    pub fn next_u64(&mut self) -> u64 {
        match self {
            Self::ChaCha8(c) => c.next_u64(),
            Self::Legacy(s) => s.next_u64(),
        }
    }

    pub fn below(&mut self, n: usize) -> usize {
        match self {
            Self::ChaCha8(c) => c.below(n),
            Self::Legacy(s) => s.below(n),
        }
    }

    pub fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = self.below(i + 1);
            xs.swap(i, j);
        }
    }
}

/// Per-(seat, zone) keyed ChaCha8 sub-streams (`library[seat]`, `crypt[seat]`,
/// `effect`), or a single legacy SplitMix64 stream for pre-2.42 records.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum GameRng {
    Streams {
        library: Vec<Rng>,
        crypt: Vec<Rng>,
        effect: Rng,
    },
    Legacy(Rng),
}

impl Default for GameRng {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl GameRng {
    pub fn new(seed: u128, seats: usize) -> Self {
        let library = (0..seats)
            .map(|s| Rng::from_seed(seed, DOMAIN_LIBRARY, s as u32))
            .collect();
        let crypt = (0..seats)
            .map(|s| Rng::from_seed(seed, DOMAIN_CRYPT, s as u32))
            .collect();
        let effect = Rng::from_seed(seed, DOMAIN_EFFECT, 0);
        Self::Streams {
            library,
            crypt,
            effect,
        }
    }

    pub fn legacy(seed: u64) -> Self {
        Self::Legacy(Rng::legacy(seed))
    }

    pub fn library(&mut self, seat: SeatId) -> &mut Rng {
        match self {
            Self::Streams { library, .. } => &mut library[seat.index()],
            Self::Legacy(r) => r,
        }
    }

    pub fn crypt(&mut self, seat: SeatId) -> &mut Rng {
        match self {
            Self::Streams { crypt, .. } => &mut crypt[seat.index()],
            Self::Legacy(r) => r,
        }
    }

    pub fn effect(&mut self) -> &mut Rng {
        match self {
            Self::Streams { effect, .. } => effect,
            Self::Legacy(r) => r,
        }
    }
}
