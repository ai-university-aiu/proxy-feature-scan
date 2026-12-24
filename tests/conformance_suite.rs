// Bring in the shared helpers - Purpose: Program runs
mod common;
// Import the helpers - Purpose: Use them by short names
use common::*;

// Mark a test - Purpose: Every recorded case gives the recorded code and bytes
#[test]
// Define the test called recorded_cases_replay_byte_for_byte - Purpose: Check that recorded cases replay byte for byte
fn recorded_cases_replay_byte_for_byte() {
    // Find the cases folder - Purpose: One folder per case
    let root = format!("{}/conformance/cases", env!("CARGO_MANIFEST_DIR"));
    // Collect the case folders - Purpose: In a stable order
    let mut cases: Vec<_> = std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Assert there are cases - Purpose: An empty suite must not pass
    assert!(cases.len() >= 6);
    // Loop block: replay each - Purpose: Compare with the record
    for case in cases {
        // Name a reader - Purpose: Shorten lines
        let read = |name: &str| std::fs::read_to_string(case.join(name)).unwrap_or_default();
        // Run the case - Purpose: Same inputs
        let (run, report) = check_case(&read("table.csv"), &read("protected.json"), &read("policy.json"));
        // Assert the code - Purpose: Recorded answer
        assert_eq!(run.code.to_string(), read("expected_exit_code.txt").trim(), "{case:?}");
        // Assert the bytes - Purpose: Identical report
        assert_eq!(report, read("expected_report.json"), "{case:?}");
    }
}
