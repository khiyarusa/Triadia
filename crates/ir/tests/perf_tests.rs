use ir::cache::BoundedCache;
use proptest::prelude::*;
use std::time::Instant;

#[test]
fn stage56_canonical_and_validation_regression_thresholds() {
    let p = ir::slice_project("proj-s56", "کارایی", "Perf");
    let t0 = Instant::now();
    let mut last = String::new();
    for _ in 0..100 {
        last = ir::save_canonical(&p).unwrap();
        let _ = ir::parse_project_bytes(last.as_bytes()).unwrap();
        let _ = ir::validate_project(&p);
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    // Generous CI tolerance (100 iterations well under 8 seconds on slow runners).
    assert!(
        ms < 8000.0,
        "project round-trip benchmark regressed: {ms:.1} ms"
    );
    assert!(last.contains("proj-s56"));
    let t0 = Instant::now();
    let _ = ir::content_hash(&p).unwrap();
    assert!(
        t0.elapsed().as_secs_f64() < 1.0,
        "single content_hash should stay under 1 second"
    );
}

#[test]
fn stage56_bounded_cache_eviction_keeps_memory_under_cap() {
    let mut c: BoundedCache<u32, String> = BoundedCache::new(16);
    for i in 0..1000u32 {
        c.insert(i, format!("value-{i}"));
        assert!(c.len() <= 16, "cache exceeded cap at {i}: {}", c.len());
    }
    assert_eq!(c.len(), 16);
    assert!(!c.contains_key(&0));
    assert!(c.contains_key(&999));
    assert_eq!(c.evictions_needed(), 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage56_cache_eviction_proptest_never_exceeds_cap(cap in 1usize..32, keys in prop::collection::vec(0u32..200, 1..300)) {
        let mut c: BoundedCache<u32, u32> = BoundedCache::new(cap);
        for k in keys { c.insert(k, k * 2); prop_assert!(c.len() <= cap); }
        prop_assert!(c.len() <= cap);
    }
    #[test]
    fn stage56_canonical_json_deterministic_after_optimisation(seed in any::<u64>()) {
        let mut p = ir::slice_project("proj-s56-p", "پ", "P");
        p.meta.creator_corner.insert("seed".into(), seed.to_string());
        let original = ir::save_canonical(&p).unwrap();
        p.scenes[0].nodes.reverse();
        let reversed = ir::save_canonical(&p).unwrap();
        prop_assert_eq!(original, reversed);
    }
}
