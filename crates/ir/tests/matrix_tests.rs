use ir::matrix::*;
use proptest::prelude::*;

#[test]
fn stage55_matrix_completeness_failures_and_known_issues() {
    let report = matrix_report();
    verify_matrix_report(&report).unwrap();
    assert!(report["cells"].as_array().unwrap().len() >= 12);
    assert!(report["manualChecklist"].as_array().unwrap().len() >= 4);
    assert!(report["knownIssues"].as_array().unwrap().len() >= 4);
    // Partial/not_available cells have honest known-issue coverage.
    let known = report["knownIssues"].as_array().unwrap().len();
    assert!(known >= report["summary"]["partial"].as_u64().unwrap() as usize / 2);
    // Every cell has an os, gpu tier, suite list and evidence.
    for cell in report["cells"].as_array().unwrap() {
        assert!(!cell["os"].as_str().unwrap().is_empty());
        assert!(!cell["gpuTier"].as_str().unwrap().is_empty());
        assert!(!cell["suites"].as_array().unwrap().is_empty());
        assert!(!cell["evidence"].as_str().unwrap().is_empty());
    }
    // Seeded failure is reported, not hidden, and appears in known issues.
    let failed = run_matrix(77, Some("linux-weak-slice-fa"));
    verify_matrix_report(&failed).unwrap();
    assert_eq!(failed["summary"]["fail"], 1);
    assert_eq!(failed["failures"][0]["id"], "linux-weak-slice-fa");
    assert!(failed["knownIssues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|k| k["id"] == "seeded-linux-weak-slice-fa"));
    // Rerun same seed reproduces same verdicts.
    assert_eq!(run_matrix(55, None)["cells"], report["cells"]);
    assert_eq!(run_matrix(77, Some("linux-weak-slice-fa")), failed);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn stage55_random_seed_reproduces_verdicts(seed in any::<u64>()) {
        let a = run_matrix(seed, None);
        let b = run_matrix(seed, None);
        prop_assert_eq!(&a, &b);
        prop_assert!(verify_matrix_report(&a).is_ok());
    }
}
