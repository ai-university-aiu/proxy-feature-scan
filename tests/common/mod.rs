// Allow unused helpers - Purpose: Each test file uses only some of them
#![allow(dead_code)]
// Import the path type - Purpose: Name files made for a test
use std::path::PathBuf;
// Import the process runner - Purpose: Run the built program as a user would
use std::process::Command;
// Import the atomic counter - Purpose: Give every temporary folder its own number
use std::sync::atomic::{AtomicUsize, Ordering};

// Define a counter - Purpose: Keep folder names unique inside one test program
static NEXT: AtomicUsize = AtomicUsize::new(0);

// Define a function called scratch_folder - Purpose: Make an empty folder for one test
pub fn scratch_folder() -> PathBuf {
    // Build a unique name - Purpose: Tests run at the same time and must not collide
    let folder = std::env::temp_dir().join(format!("proxy_feature_scan_test_{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    // Create the folder - Purpose: Files are written into it
    std::fs::create_dir_all(&folder).unwrap();
    // Return the folder - Purpose: The caller writes its inputs there
    folder
}

// Define a function called synthetic_table with a row count - Purpose: Build an invented hiring table with one planted proxy column
pub fn synthetic_table(rows: usize) -> String {
    // Start with the header line - Purpose: Name the columns
    let mut text = String::from("postal_code,years_experience,applicant_identifier,ethnic_group\n");
    // Start a fixed pseudo random state - Purpose: The same rows are made on every run
    let mut state: u64 = 12345;
    // Loop block: one line per invented applicant - Purpose: Fill the table
    for row in 0..rows {
        // Advance the state - Purpose: Draw the next number
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        // Pick the invented group - Purpose: Two groups of about equal size
        let group = (state >> 33) % 2;
        // Advance the state again - Purpose: Draw an unrelated number
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        // Pick an unrelated experience value - Purpose: This column must not look like a proxy
        let years = (state >> 33) % 10;
        // Pick a postal code that follows the group - Purpose: This is the planted proxy
        let postal = 90000 + group * 100 + (row as u64 % 4);
        // Write the line - Purpose: Add the row
        text.push_str(&format!("{postal},{years},marker_person_{row},marker_group_{group}\n"));
    }
    // Return the text - Purpose: The caller saves or parses it
    text
}

// Define the constant called PROTECTED - Purpose: The protected list used by most tests
pub const PROTECTED: &str = r#"{"schema_version":"1.0","protected_columns":["ethnic_group"]}"#;
// Define the constant called POLICY - Purpose: A policy that leaves the identifier column out
pub const POLICY: &str = r#"{"schema_version":"1.0","maximum_association":0.3,"excluded_columns":[{"column":"applicant_identifier","reason":"row identifier"}]}"#;

// Define the structure called Run - Purpose: Hold what one program run produced
pub struct Run {
    // Field holding the exit code - Purpose: The gate answer
    pub code: i32,
    // Field holding standard output - Purpose: The summary text
    pub out: String,
    // Field holding standard error - Purpose: Messages
    pub err: String,
}

// Define a function called run_program with arguments - Purpose: Run the built program once
pub fn run_program(arguments: &[&str]) -> Run {
    // Run it - Purpose: Capture both streams
    let output = Command::new(env!("CARGO_BIN_EXE_proxy_feature_scan")).args(arguments).output().unwrap();
    // Return the record - Purpose: Tests inspect it
    Run { code: output.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&output.stdout).into_owned(), err: String::from_utf8_lossy(&output.stderr).into_owned() }
}

// Define a function called check_case with table, protected and policy text - Purpose: Save three inputs, run check, and return the run and the report text
pub fn check_case(table: &str, protected: &str, policy: &str) -> (Run, String) {
    // Make a folder - Purpose: Hold the inputs
    let folder = scratch_folder();
    // Name a helper to join paths - Purpose: Shorten the lines below
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    // Save the table - Purpose: Input one
    std::fs::write(path("table.csv"), table).unwrap();
    // Save the protected list - Purpose: Input two
    std::fs::write(path("protected.json"), protected).unwrap();
    // Save the policy - Purpose: Input three
    std::fs::write(path("policy.json"), policy).unwrap();
    // Run the gate - Purpose: The behavior under test
    let run = run_program(&["check", "--input", &path("table.csv"), "--protected", &path("protected.json"), "--policy", &path("policy.json"), "--output", &path("report.json")]);
    // Read the report when there is one - Purpose: Failed runs write none
    let report = std::fs::read_to_string(path("report.json")).unwrap_or_default();
    // Remove the folder - Purpose: Leave nothing behind
    let _ = std::fs::remove_dir_all(&folder);
    // Return both - Purpose: The caller asserts on them
    (run, report)
}
