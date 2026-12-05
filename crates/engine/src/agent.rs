//! Agents answering engine decision requests (DESIGN §4.1).

use crate::decision::DecisionRequest;
use crate::game::{Engine, Step};
use crate::rng::Rng;

/// Policy returning an option index, reading only its seat's legal view
/// (DESIGN §5; verified against redacted state in tests).
pub trait Agent: Send {
    fn decide(&mut self, engine: &Engine, req: &DecisionRequest) -> usize;

    /// A copy of the agent as it stands (its randomness and memory), for
    /// an undo against bots to put back with the engine.
    fn fork(&self) -> Box<dyn Agent>;
}

#[derive(Clone)]
pub struct RandomLegal {
    pub rng: Rng,
}

impl RandomLegal {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
        }
    }

    pub fn choose(&mut self, req: &DecisionRequest) -> usize {
        self.rng.below(req.options.len())
    }
}

impl Agent for RandomLegal {
    fn decide(&mut self, _: &Engine, req: &DecisionRequest) -> usize {
        self.choose(req)
    }

    fn fork(&self) -> Box<dyn Agent> {
        Box::new(self.clone())
    }
}

/// Play a game to completion; returns final VPs per seat in half-point units.
pub fn play_out(engine: &mut Engine, agents: &mut [Box<dyn Agent>]) -> Vec<u32> {
    loop {
        match engine.run() {
            Step::Decision(req) => {
                let i = agents[req.seat.index()].decide(engine, &req);
                engine.choose(i);
            }
            Step::Over(vps) => return vps,
        }
    }
}
