//! Keys whose keyboard was pulled out while they still waited.
//!
//! The engine never decides about them, so there is no decision to tell a
//! program of, and "it still waits" would be wrong.

use keyrx_journal::{Card, Kind, Recording, What};
use serde_json::{json, Value};

/// Adds the fact `unplugged` to every such key. `facts` has one list for each
/// card, in the same order.
pub fn add_to(facts: &mut [Vec<Value>], cards: &[Card], recording: &Recording) {
    for (facts, card) in facts.iter_mut().zip(cards) {
        if card.kind != Kind::Undecided {
            continue;
        }
        let gone = recording.events.iter().find(|e| {
            let this = |&keyboard: &u16| keyboard == card.keyboard;
            let gone = matches!(&e.what, What::Unplugged { keyboard } if this(keyboard));
            gone && e.at >= card.pressed
        });
        if let Some(gone) = gone {
            facts.push(json!({"at": gone.at, "what": "unplugged"}));
        }
    }
}
