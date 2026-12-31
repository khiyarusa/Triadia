use ir::matrix::*;
use std::fs;
fn main() {
    let root = std::env::current_dir().unwrap();
    let out = root.join("docs/evidence/stage-55");
    fs::create_dir_all(&out).unwrap();
    let report = matrix_report();
    assert!(verify_matrix_report(&report).is_ok());
    fs::write(
        out.join("matrix.json"),
        serde_json::to_string_pretty(&report).unwrap() + "\n",
    )
    .unwrap();
    let seeded = run_matrix(77, Some("linux-weak-slice-fa"));
    fs::write(
        out.join("seeded-failure-demo.json"),
        serde_json::to_string_pretty(&seeded).unwrap() + "\n",
    )
    .unwrap();
    println!(
        "matrix cells={} pass={} partial={} notAvailable={} knownIssues={}",
        report["summary"]["total"],
        report["summary"]["pass"],
        report["summary"]["partial"],
        report["summary"]["notAvailable"],
        report["knownIssues"].as_array().unwrap().len()
    );
}
