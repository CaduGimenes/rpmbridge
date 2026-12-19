//! The parsers get whatever arrives on a UDP port: random bytes must never make them panic, and
//! whatever they return must be usable.

use proptest::prelude::*;
use rpmbridge_core::telemetry::{assetto_corsa, Game};

/// Random packets, biased towards the lengths the parsers look for.
fn packet() -> impl Strategy<Value = Vec<u8>> {
    let lengths = [20, 208, 264, 324, 328, 331, 408, 556];
    prop_oneof![
        prop::collection::vec(any::<u8>(), 0..1500),
        prop::sample::select(lengths.to_vec())
            .prop_flat_map(|n| prop::collection::vec(any::<u8>(), n)),
    ]
}

proptest! {
    #[test]
    fn parsers_never_panic(packet in packet()) {
        for game in Game::ALL {
            if let Some(sample) = game.parse(&packet) {
                prop_assert_eq!(sample.game, game);
                let fraction = sample.rpm_fraction();
                prop_assert!((0.0..=1.0).contains(&fraction));
            }
        }
        let _ = assetto_corsa::car_info(&packet);
        let _ = assetto_corsa::car_name(&packet);
    }
}
