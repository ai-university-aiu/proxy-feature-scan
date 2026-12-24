// Bring in the shared helpers - Purpose: Synthetic data and program runs
mod common;
// Import the helpers - Purpose: Use them by short names
use common::*;
// Import the score pieces - Purpose: Test the arithmetic directly
use proxy_feature_scan::association::{association_score, Limits, Measure};
// Import the encoding pieces - Purpose: Test how columns become groups
use proxy_feature_scan::column_encoding::{column_encoding_views, DeclaredType};
// Import the table reader - Purpose: Test parsing and limits
use proxy_feature_scan::table_reader::{table_reader_read, TableLimits};
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;

// Define the constant called LIMITS - Purpose: The default pooling limits
const LIMITS: Limits = Limits { minimum_category_rows: 5, maximum_pooled_fraction: 0.2 };

// Define a function called column_of with values - Purpose: Read a one column table
fn column_of(values: &[String]) -> proxy_feature_scan::table_reader::Column {
    // Join the values under a header - Purpose: Make CSV text, quoting each value
    let text = format!("c\n{}\n", values.iter().map(|v| format!("\"{v}\"")).collect::<Vec<_>>().join("\n"));
    // Parse and take the column - Purpose: Use the real reader
    table_reader_read(text.as_bytes(), &TableLimits::default()).unwrap().columns.remove(0)
}

// Define a function called report_entry with a report and a feature - Purpose: Find one association
fn report_entry(report: &str, feature: &str) -> Value {
    // Parse the report - Purpose: It is JSON
    let value: Value = serde_json::from_str(report).unwrap();
    // Find the entry - Purpose: Select by feature name
    value["associations"].as_array().unwrap().iter().find(|a| a["feature"] == feature).unwrap().clone()
}

// Mark a test - Purpose: Identical two group columns are a perfect tie
#[test]
// Define the test called identical_columns_score_one - Purpose: Check that identical columns score one
fn identical_columns_score_one() {
    // Build alternating groups - Purpose: Two groups of fifty rows
    let groups: Vec<u32> = (0..100).map(|i| i % 2).collect();
    // Build the protected side - Purpose: The same groups
    let protected: Vec<Option<u32>> = groups.iter().map(|g| Some(*g)).collect();
    // Loop block: both measures - Purpose: Each must reach one
    for measure in [Measure::CramersV, Measure::NormalizedMutualInformation] {
        // Score the pair - Purpose: Exercise the arithmetic
        let score = association_score(&groups, &protected, measure, &LIMITS).unwrap();
        // Assert near one - Purpose: The chance correction takes only a little
        assert!(score.value > 0.98, "{}", score.value);
    }
}

// Mark a test - Purpose: A constant column tells nothing
#[test]
// Define the test called constant_column_scores_zero - Purpose: Check that constant column scores zero
fn constant_column_scores_zero() {
    // Score one repeated group - Purpose: No variation
    let score = association_score(&[7; 40], &(0..40).map(|i| Some(i % 2)).collect::<Vec<_>>(), Measure::CramersV, &LIMITS).unwrap();
    // Assert zero - Purpose: Nothing can be learned from it
    assert_eq!(score.value, 0.0);
}

// Mark a test - Purpose: An all different column must not look like a perfect proxy
#[test]
// Define the test called identifier_column_is_not_measurable - Purpose: Check that identifier column is not measurable
fn identifier_column_is_not_measurable() {
    // Score distinct groups - Purpose: One group per row
    let score = association_score(&(0..100).collect::<Vec<_>>(), &(0..100).map(|i| Some(i % 2)).collect::<Vec<_>>(), Measure::CramersV, &LIMITS);
    // Assert no score - Purpose: Too sparse to judge
    assert!(score.is_none());
}

// Mark a test - Purpose: A value checked against a hand computed number
#[test]
// Define the test called cramers_v_matches_hand_computation - Purpose: Check that cramers v matches hand computation
fn cramers_v_matches_hand_computation() {
    // Feature has thirty of group zero then thirty of group one - Purpose: Counts twenty and ten in each cell pair
    let feature: Vec<u32> = (0..60).map(|i| u32::from(i >= 30)).collect();
    // Protected follows it for two thirds of rows - Purpose: Table is 20 10 over 10 20
    let protected: Vec<Option<u32>> = (0..60).map(|i| Some(if i < 20 || (30..40).contains(&i) { 0 } else { 1 })).collect();
    // Score it - Purpose: Bias corrected value
    let score = association_score(&feature, &protected, Measure::CramersV, &LIMITS).unwrap();
    // Compute by hand - Purpose: phi squared is one ninth, corrected by one fifty ninth, over one minus one fifty ninth
    let expected = ((1.0f64 / 9.0 - 1.0 / 59.0) / (1.0 - 1.0 / 59.0)).sqrt();
    // Assert equality to six places - Purpose: The score is rounded
    assert!((score.value - expected).abs() < 1e-6, "{} {expected}", score.value);
}

// Mark a test - Purpose: Numbers with many values get bins and labels
#[test]
// Define the test called many_numbers_get_two_views - Purpose: Check that many numbers get two views
fn many_numbers_get_two_views() {
    // Make thirty distinct numbers repeated - Purpose: Above the twenty limit
    let values: Vec<String> = (0..300).map(|i| (i % 30).to_string()).collect();
    // Build views - Purpose: No declared type
    let views = column_encoding_views(&column_of(&values), None, None, 10).unwrap();
    // Assert both names - Purpose: Higher score will be used
    assert_eq!(views.iter().map(|v| v.name).collect::<Vec<_>>(), ["bins_by_rank", "category"]);
}

// Mark a test - Purpose: Equal numbers never split across bins
#[test]
// Define the test called rank_bins_keep_ties_together - Purpose: Check that rank bins keep ties together
fn rank_bins_keep_ties_together() {
    // Make mostly equal values - Purpose: Ninety rows of one number
    let values: Vec<String> = (0..100).map(|i| if i < 90 { "1".to_string() } else { i.to_string() }).collect();
    // Build views as a declared number - Purpose: One view only
    let views = column_encoding_views(&column_of(&values), Some(DeclaredType::Number), None, 10).unwrap();
    // Assert one group for all the equal values - Purpose: Ties stay together
    assert!(views[0].groups[..90].iter().all(|g| *g == views[0].groups[0]));
}

// Mark a test - Purpose: Declared edges are obeyed
#[test]
// Define the test called declared_edges_bin_numbers - Purpose: Check that declared edges bin numbers
fn declared_edges_bin_numbers() {
    // Build views with two edges - Purpose: Three ranges
    let views = column_encoding_views(&column_of(&["1".into(), "5".into(), "9".into(), "".into()]), None, Some(&[3.0, 7.0]), 10).unwrap();
    // Assert the groups - Purpose: Empty stays missing
    assert_eq!(views[0].groups, vec![Some(0), Some(1), Some(2), None]);
}

// Mark a test - Purpose: Text in a declared number column is refused without echoing it
#[test]
// Define the test called text_in_declared_number_column_is_refused - Purpose: Check that text in declared number column is refused
fn text_in_declared_number_column_is_refused() {
    // Build views - Purpose: Expect an error
    let error = column_encoding_views(&column_of(&["secret_word".into()]), Some(DeclaredType::Number), None, 10).unwrap_err();
    // Assert the exit code and silence about the value - Purpose: No cell values
    assert!(error.exit_code() == 2 && !error.message.contains("secret_word"));
}

// Mark a test - Purpose: Limits and malformed tables are refused
#[test]
// Define the test called table_limits_and_shape - Purpose: Check that table limits and shape
fn table_limits_and_shape() {
    // Set tiny limits - Purpose: Easy to exceed
    let limits = TableLimits { rows: 1, columns: 2, field_bytes: 4, ..TableLimits::default() };
    // Loop block: each bad table with its code - Purpose: One check for all
    for (text, code) in [("a\n1\n2\n", 3), ("a,b,c\n1,2,3\n", 3), ("a\nlongvalue\n", 3), ("a,b\n1\n", 3), ("a,a\n1,2\n", 2), ("a,\n1,2\n", 2), ("", 2)] {
        // Assert the code - Purpose: The documented mapping
        assert_eq!(table_reader_read(text.as_bytes(), &limits).unwrap_err().exit_code(), code, "{text:?}");
    }
    // Assert bytes that are not text are refused - Purpose: Unreadable input
    assert_eq!(table_reader_read(b"a\n\xff\n", &TableLimits::default()).unwrap_err().exit_code(), 3);
}

// Mark a test - Purpose: The planted proxy fails the gate and ranks first
#[test]
// Define the test called planted_proxy_fails_and_ranks_first - Purpose: Check that planted proxy fails and ranks first
fn planted_proxy_fails_and_ranks_first() {
    // Run the gate - Purpose: Four hundred invented applicants
    let (run, report) = check_case(&synthetic_table(400), PROTECTED, POLICY);
    // Assert failure - Purpose: A proxy exceeds policy
    assert_eq!(run.code, 1, "{}", run.err);
    // Assert the postal code is over and first - Purpose: It was planted
    assert_eq!(report_entry(&report, "postal_code")["status"], "over_policy");
    // Assert the rank - Purpose: Strongest first
    assert_eq!(report_entry(&report, "postal_code")["rank"], 1);
    // Assert the unrelated column passes - Purpose: No false alarm
    assert_eq!(report_entry(&report, "years_experience")["status"], "within_policy");
}

// Mark a test - Purpose: No cell value reaches any output
#[test]
// Define the test called no_cell_values_leak - Purpose: Check that no cell values leak
fn no_cell_values_leak() {
    // Run the gate - Purpose: Markers are in the table
    let (run, report) = check_case(&synthetic_table(400), PROTECTED, POLICY);
    // Join all output - Purpose: Search once
    let all = format!("{}{}{report}", run.out, run.err);
    // Assert no marker or postal value - Purpose: The guarantee
    assert!(run.code == 1 && report.contains("postal_code") && !all.contains("marker_") && !all.contains("90000") && !all.contains("90101"));
}

// Mark a test - Purpose: A clean result never claims fairness
#[test]
// Define the test called clean_scan_does_not_claim_fairness - Purpose: Check that clean scan does not claim fairness
fn clean_scan_does_not_claim_fairness() {
    // Allow everything - Purpose: Maximum of one passes
    let (run, report) = check_case(&synthetic_table(400), PROTECTED, &POLICY.replace("0.3", "1"));
    // Assert success with the warning words - Purpose: In both summary and report
    assert!(run.code == 0 && run.out.contains("does not show that the data or any model is fair") && report.contains("does not show that the data or any model is fair"), "{}", run.out);
}

// Mark a test - Purpose: An exception passes and carries its reason
#[test]
// Define the test called exception_carries_reason_and_unused_is_listed - Purpose: Check that exception carries reason and unused is listed
fn exception_carries_reason_and_unused_is_listed() {
    // Build a policy with one used and one unused exception - Purpose: Both paths
    let policy = POLICY.replace("\"maximum_association\":0.3,", "\"maximum_association\":0.3,\"exceptions\":[{\"feature\":\"postal_code\",\"protected_column\":\"ethnic_group\",\"reason\":\"reviewed by a person\"},{\"feature\":\"years_experience\",\"protected_column\":\"ethnic_group\",\"reason\":\"not needed\"}],");
    // Run the gate - Purpose: Should pass
    let (run, report) = check_case(&synthetic_table(400), PROTECTED, &policy);
    // Assert the pass, status and reason - Purpose: Reason copied
    assert!(run.code == 0 && report_entry(&report, "postal_code")["status"] == "excepted" && report_entry(&report, "postal_code")["reason"] == "reviewed by a person");
    // Parse the report - Purpose: Check the unused list
    let value: Value = serde_json::from_str(&report).unwrap();
    // Assert one unused - Purpose: It changed nothing
    assert_eq!(value["unused_exceptions"].as_array().unwrap().len(), 1);
}

// Mark a test - Purpose: An unmeasurable column fails closed
#[test]
// Define the test called unmeasurable_column_fails_the_gate - Purpose: Check that unmeasurable column fails the gate
fn unmeasurable_column_fails_the_gate() {
    // Keep the identifier and allow any score - Purpose: Only measurability can fail
    let (run, report) = check_case(&synthetic_table(400), PROTECTED, r#"{"schema_version":"1.0","maximum_association":1}"#);
    // Assert failure and status - Purpose: Never a silent pass
    assert!(run.code == 1 && report_entry(&report, "applicant_identifier")["status"] == "not_measurable");
}

// Mark a test - Purpose: Emptiness alone can be a proxy, and empty protected rows are counted
#[test]
// Define the test called missing_values_are_handled - Purpose: Check that missing values are handled
fn missing_values_are_handled() {
    // Start the table - Purpose: Feature empty exactly for group b
    let mut table = String::from("note,group\n");
    // Loop block: add rows - Purpose: Fifty of each group
    for i in 0..100 { table.push_str(if i % 2 == 0 { "x,a\n" } else { ",b\n" }); }
    // Add rows with no protected value - Purpose: They are left out
    table.push_str("x,\nx,\n");
    // Run the gate - Purpose: Expect failure
    let (run, report) = check_case(&table, r#"{"schema_version":"1.0","protected_columns":["group"]}"#, r#"{"schema_version":"1.0","maximum_association":0.3}"#);
    // Assert failure and the count - Purpose: Both behaviors
    assert!(run.code == 1 && report_entry(&report, "note")["rows_missing_protected"] == 2);
}

// Mark a test - Purpose: Every configuration mistake exits two
#[test]
// Define the test called configuration_errors_exit_two - Purpose: Check that configuration errors exit two
fn configuration_errors_exit_two() {
    // Build the table once - Purpose: Shared by all cases
    let table = synthetic_table(100);
    // Loop block: bad protected files - Purpose: Each must be refused
    for protected in [r#"{"schema_version":"1.0","protected_columns":["absent"]}"#, r#"{"schema_version":"1.0","protected_columns":[]}"#, r#"{"schema_version":"1.0","protected_columns":["ethnic_group","ethnic_group"]}"#, r#"{"schema_version":"1.0","schema_version":"1.0","protected_columns":["ethnic_group"]}"#, r#"{"schema_version":"9","protected_columns":["ethnic_group"]}"#, "not json"] {
        // Assert the code - Purpose: Never a silent pass
        assert_eq!(check_case(&table, protected, POLICY).0.code, 2, "{protected}");
    }
    // Loop block: bad policies - Purpose: Each must be refused
    for policy in [r#"{"schema_version":"1.0"}"#, r#"{"schema_version":"1.0","maximum_association":2}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"surprise":1}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"bin_count":1}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"minimum_row_count":1000}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"column_types":{"absent":"number"}}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"bin_edges":{"years_experience":[2,1]}}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"exceptions":[{"feature":"postal_code","protected_column":"ethnic_group","reason":" "}]}"#, r#"{"schema_version":"1.0","maximum_association":0.3,"excluded_columns":[{"column":"ethnic_group","reason":"r"}]}"#] {
        // Assert the code - Purpose: Schema errors
        assert_eq!(check_case(&table, PROTECTED, policy).0.code, 2, "{policy}");
    }
}

// Mark a test - Purpose: A protected column with one value cannot be checked
#[test]
// Define the test called single_valued_protected_column_exits_two - Purpose: Check that single valued protected column exits two
fn single_valued_protected_column_exits_two() {
    // Build a table with one group only - Purpose: Nothing to compare
    let table = format!("x,group\n{}", "1,a\n".repeat(50));
    // Assert refusal - Purpose: Never a silent pass
    assert_eq!(check_case(&table, r#"{"schema_version":"1.0","protected_columns":["group"]}"#, r#"{"schema_version":"1.0","maximum_association":0.3}"#).0.code, 2);
}

// Mark a test - Purpose: The other commands and their codes
#[test]
// Define the test called rank_hash_explain_and_usage - Purpose: Check that rank hash explain and usage
fn rank_hash_explain_and_usage() {
    // Make a folder - Purpose: Hold inputs
    let folder = scratch_folder();
    // Name a path helper - Purpose: Shorten lines
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    // Save the table - Purpose: Input
    std::fs::write(path("t.csv"), synthetic_table(200)).unwrap();
    // Save the protected list - Purpose: Input
    std::fs::write(path("p.json"), PROTECTED).unwrap();
    // Save the policy - Purpose: Input
    std::fs::write(path("y.json"), POLICY).unwrap();
    // Run rank - Purpose: Top one only
    let rank = run_program(&["rank", "--input", &path("t.csv"), "--protected", &path("p.json"), "--policy", &path("y.json"), "--top", "1"]);
    // Assert the planted column leads - Purpose: And nothing else is listed
    assert!(rank.code == 0 && rank.out.contains("postal_code") && !rank.out.contains("years_experience"), "{}", rank.out);
    // Run hash - Purpose: Fingerprint
    let hash = run_program(&["hash", "--input", &path("t.csv")]);
    // Assert the shape - Purpose: Prefix and sixty four digits
    assert!(hash.code == 0 && hash.out.trim().starts_with("sha256:") && hash.out.trim().len() == 71);
    // Run check - Purpose: Make a report
    assert_eq!(run_program(&["check", "--input", &path("t.csv"), "--protected", &path("p.json"), "--policy", &path("y.json"), "--output", &path("r.json")]).code, 1);
    // Assert explain finds the feature - Purpose: Success
    assert!(run_program(&["explain", "--report", &path("r.json"), "--feature", "postal_code"]).out.contains("over_policy"));
    // Assert an unknown feature is refused - Purpose: Code two
    assert_eq!(run_program(&["explain", "--report", &path("r.json"), "--feature", "nothing"]).code, 2);
    // Assert overwriting an input is refused - Purpose: Protect the data
    assert_eq!(run_program(&["check", "--input", &path("t.csv"), "--protected", &path("p.json"), "--policy", &path("y.json"), "--output", &path("t.csv")]).code, 2);
    // Assert a missing file is unreadable - Purpose: Code three
    assert_eq!(run_program(&["hash", "--input", &path("absent.csv")]).code, 3);
    // Assert a bad command line is a configuration error - Purpose: Code two
    assert_eq!(run_program(&["nonsense"]).code, 2);
    // Assert help succeeds - Purpose: Code zero
    assert_eq!(run_program(&["--help"]).code, 0);
    // Remove the folder - Purpose: Tidy
    let _ = std::fs::remove_dir_all(&folder);
}

// Mark a test - Purpose: Published schemas accept real files
#[test]
// Define the test called schemas_accept_real_files - Purpose: Check that schemas accept real files
fn schemas_accept_real_files() {
    // Run the gate - Purpose: Produce a report
    let (_, report) = check_case(&synthetic_table(200), PROTECTED, POLICY);
    // Loop block: each schema with a document - Purpose: Check all three
    for (name, document) in [("protected_file", PROTECTED), ("policy_file", POLICY), ("report", report.as_str())] {
        // Read the schema - Purpose: From the schemas folder
        let schema: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        // Assert validity - Purpose: Schema and program agree
        assert!(jsonschema::is_valid(&schema, &serde_json::from_str(document).unwrap()), "{name}");
    }
}

// Define a function called sparse_label_table with a repeat count - Purpose: A postal code that decides the group but repeats too rarely to score as a label
fn sparse_label_table() -> String {
    // Start the header - Purpose: Two columns
    let mut text = String::from("postal_code,group\n");
    // Loop block: three rows for each of two hundred codes - Purpose: The group alternates with the code, so ranges of codes show nothing
    for row in 0..600 { text.push_str(&format!("{},g{}\n", 10000 + row / 3, (row / 3) % 2)); }
    // Return the table - Purpose: Used below
    text
}

// Mark a test - Purpose: Repeating number labels that cannot be scored must not pass on bins alone
#[test]
// Define the test called sparse_number_labels_do_not_pass - Purpose: Check that sparse number labels do not pass
fn sparse_number_labels_do_not_pass() {
    // Name the files - Purpose: Protected list and policy
    let (protected, policy) = (r#"{"schema_version":"1.0","protected_columns":["group"]}"#, r#"{"schema_version":"1.0","maximum_association":0.3}"#);
    // Run the gate - Purpose: Expect a finding
    let (run, report) = check_case(&sparse_label_table(), protected, policy);
    // Assert failure and status - Purpose: Fail closed
    assert!(run.code == 1 && report_entry(&report, "postal_code")["status"] == "not_measurable", "{}", run.out);
    // Declare it a quantity - Purpose: A person may say so
    let declared = r#"{"schema_version":"1.0","maximum_association":0.3,"column_types":{"postal_code":"number"}}"#;
    // Assert that declaration is obeyed - Purpose: Bins only
    assert_eq!(check_case(&sparse_label_table(), protected, declared).0.code, 0);
}

// Mark a test - Purpose: A byte order mark does not hide the first column, and control characters in names are refused
#[test]
// Define the test called header_names_are_clean - Purpose: Check that header names are clean
fn header_names_are_clean() {
    // Parse a table starting with the mark - Purpose: Spreadsheet exports add it
    let table = table_reader_read("\u{feff}group,x\n1,2\n".as_bytes(), &TableLimits::default()).unwrap();
    // Assert the clean name - Purpose: Declared names must match
    assert_eq!(table.names[0], "group");
    // Assert a control character is refused - Purpose: It could fake lines in a job log
    assert_eq!(table_reader_read(b"\"a\nb\",x\n1,2\n", &TableLimits::default()).unwrap_err().exit_code(), 2);
}
