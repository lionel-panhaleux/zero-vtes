//! The bot profiles a host offers by name (`zvtes_host::Bots`): a network
//! profile is the served weights at a temperature. The server and the tools
//! that play as it does (`examples/humanset.rs`, `examples/decks.rs --file`)
//! read them here.

use std::sync::Arc;

use zvtes::agent::Agent;
use zvtes_api::record::BotRecord;

use crate::{Net, NetAgent};

/// A network bot as a host plays it.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub name: &'static str,
    /// `NetAgent::temperature`.
    pub temperature: f32,
}

/// The served network profile (temperature 0.5, nudge-free).
pub const NETWORK: Profile = Profile {
    name: "network",
    temperature: 0.5,
};

/// The network profiles offered (`network` only; owner decision 2026-12-01:
/// one strongest neural bot, no artificial weaker tiers).
pub const PROFILES: [Profile; 1] = [NETWORK];

impl Profile {
    /// Its agent over `net`, sampling from `seed`.
    pub fn agent(&self, net: Arc<Net>, seed: u64) -> NetAgent {
        NetAgent::new(net, seed).temperature(self.temperature)
    }

    /// How a record names it (`nudges` stays empty on `V7+` nudge-free bots).
    pub fn record(&self, weights: &str, seed: u64) -> BotRecord {
        BotRecord {
            seat: 0,
            profile: self.name.into(),
            kind: "network".into(),
            weights: Some(weights.into()),
            temperature: Some(self.temperature),
            seed,
            nudges: Default::default(),
        }
    }
}

/// The served weights, shared by every game.
pub struct Served {
    pub net: Arc<Net>,
    /// The weights' SHA-256.
    pub hash: String,
}

/// The served weights, or none: then no network profile is offered, the
/// scripted ones only (`zvtes_host::BUILT_IN`).
pub struct Profiles(pub Option<Arc<Served>>);

impl zvtes_host::Bots for Profiles {
    fn profiles(&self) -> Vec<String> {
        match &self.0 {
            Some(_) => PROFILES.iter().map(|p| p.name.to_string()).collect(),
            None => vec![],
        }
    }

    fn make(&self, profile: &str, seed: u64) -> Option<(Box<dyn Agent>, BotRecord)> {
        let served = self.0.as_ref()?;
        let p = PROFILES.iter().find(|p| p.name == profile)?;
        Some((
            Box::new(p.agent(served.net.clone(), seed)),
            p.record(&served.hash, seed),
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use zvtes_host::Bots;

    use super::{Profiles, Served};

    #[test]
    fn a_profile_needs_weights_and_is_recorded_whole() {
        let none = Profiles(None);
        assert!(none.profiles().is_empty());
        assert!(none.make("network", 1).is_none());
        let served = Profiles(Some(Arc::new(Served {
            net: Arc::new(crate::tests::uniform_net()),
            hash: "abc".into(),
        })));
        assert_eq!(served.profiles(), ["network"]);
        assert!(served.make("wall", 7).is_none());
        let (_, r) = served.make("network", 7).expect("the network made");
        assert_eq!(
            (r.profile.as_str(), r.kind.as_str()),
            ("network", "network")
        );
        assert_eq!(
            (r.weights.as_deref(), r.temperature, r.seed),
            (Some("abc"), Some(0.5), 7)
        );
        assert!(r.nudges.is_empty(), "nudge-free net records no nudges");
    }
}
