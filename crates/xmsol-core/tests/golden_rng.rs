mod common;
use common::*;
use xmsol_core::Board;
use xmsol_core::rng::{Rng, next_game_seed};

#[test]
fn golden_rng() {
    let v = read_json(golden().join("rng.json"));
    let mut checked = 0;
    for e in v["rand"].as_array().unwrap() {
        let (seed, n) = (
            e["seed"].as_u64().unwrap() as u32,
            e["n"].as_u64().unwrap() as u32,
        );
        let mut r = Rng::new(seed);
        for (i, want) in e["out"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                r.rand(n) as u64,
                want.as_u64().unwrap(),
                "rand seed={seed} n={n} i={i}"
            );
        }
        assert_eq!(r.seed as u64, e["seedAfter"].as_u64().unwrap());
        checked += 1;
    }
    for e in v["newSeed"].as_array().unwrap() {
        let g0 = e["seedGlobal"].as_u64().unwrap() as u32;
        let mut g = g0;
        let mut b = Board::new();
        b.set_seed_global(g0);
        for (i, want) in e["out"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                next_game_seed(&mut g) as u64,
                want.as_u64().unwrap(),
                "newSeed g={g0} i={i}"
            );
            b.new_seed();
            assert_eq!(b.seed() as u64, want.as_u64().unwrap());
        }
        assert_eq!(g as u64, e["seedGlobalAfter"].as_u64().unwrap());
        assert_eq!(b.seed_global(), g);
        checked += 1;
    }
    for e in v["randUndo"].as_array().unwrap() {
        let (seed, n) = (
            e["seed"].as_u64().unwrap() as u32,
            e["n"].as_u64().unwrap() as u32,
        );
        let mut r = Rng::new(seed);
        for want in e["forward"].as_array().unwrap() {
            assert_eq!(r.rand(n) as u64, want.as_u64().unwrap());
        }
        assert_eq!(r.seed as u64, e["seedMid"].as_u64().unwrap());
        for want in e["backward"].as_array().unwrap() {
            assert_eq!(r.rand_undo(n) as u64, want.as_u64().unwrap());
        }
        assert_eq!(r.seed as u64, e["seedEnd"].as_u64().unwrap());
        assert_eq!(r.seed, seed);
        checked += 1;
    }
    assert!(checked > 100);
    println!("rng sequences checked: {checked}");
}
