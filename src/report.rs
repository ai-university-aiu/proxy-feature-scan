// Import the serde derives - Purpose: The report is written and read back
use serde::{Deserialize, Serialize};
// Import ordered maps - Purpose: Stable order
use std::collections::BTreeMap;
// Import the hash - Purpose: Tie the report to the exact input bytes
use sha2::{Digest, Sha256};
// Import the policy records - Purpose: Settings are copied into the report
use crate::{association::Measure, column_encoding::DeclaredType, configuration::*};
// Import the gate results - Purpose: The body of the report
use crate::gate::{Association, Scan, Status};

// Define the constant called LIMITATIONS - Purpose: Every report says what it does not show
pub const LIMITATIONS: [&str; 4] = [
    // State one limitation - Purpose: Never claim more than was checked
    "Association is not proof of unfairness, and a person must judge each finding.",
    // State one limitation - Purpose: Never claim more than was checked
    "A passing scan does not show that the data or any model is fair.",
    // State one limitation - Purpose: Never claim more than was checked
    "Columns are tested one at a time, so a proxy made of several columns together is not found.",
    // State one limitation - Purpose: Never claim more than was checked
    "Only the declared protected columns were checked, and model outputs were not looked at.",
];

// Define the structure called Settings - Purpose: What is needed to repeat the scan
#[derive(Serialize, Deserialize)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Settings - Purpose: Name the record used by the lines that follow
pub struct Settings {
    // Field holding the measure - Purpose: Which score
    pub measure: Measure,
    // Field holding the maximum - Purpose: The gate line
    pub maximum_association: f64,
    // Field holding the bin count - Purpose: Bins by rank
    pub bin_count: usize,
    // Field holding the smallest category - Purpose: Pooling
    pub minimum_category_rows: usize,
    // Field holding the pooled share limit - Purpose: Sparseness
    pub maximum_pooled_fraction: f64,
    // Field holding the smallest table - Purpose: Size rule
    pub minimum_row_count: usize,
    // Field holding declared types - Purpose: Overrides used
    pub column_types: BTreeMap<String, String>,
    // Field holding declared edges - Purpose: These are policy numbers, not data
    pub declared_bin_edges: BTreeMap<String, Vec<f64>>,
    // Field saying whether random sampling was used - Purpose: It never is
    pub random_sampling: bool,
}

// Define the structure called Summary - Purpose: Counts for a quick look
#[derive(Serialize, Deserialize)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Summary - Purpose: Name the record used by the lines that follow
pub struct Summary {
    // Field counting pairs over the maximum - Purpose: Findings
    pub over_policy: usize,
    // Field counting pairs with no score - Purpose: Findings
    pub not_measurable: usize,
    // Field counting excepted pairs - Purpose: Allowed
    pub excepted: usize,
    // Field counting passing pairs - Purpose: Under the line
    pub within_policy: usize,
}

// Define the structure called Report - Purpose: The whole written result, with no cell values
#[derive(Serialize, Deserialize)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Report - Purpose: Name the record used by the lines that follow
pub struct Report {
    // Field holding the format version - Purpose: 1.0
    pub schema_version: String,
    // Field holding the program version - Purpose: Who wrote it
    pub tool_version: String,
    // Field holding pass or fail - Purpose: The gate answer
    pub verdict: String,
    // Field holding the table hash - Purpose: Detect a stale report
    pub table_sha256: String,
    // Field holding the protected file hash - Purpose: Which list
    pub protected_sha256: String,
    // Field holding the policy hash - Purpose: Which rules
    pub policy_sha256: String,
    // Field holding the row count - Purpose: Sample size
    pub row_count: usize,
    // Field holding the column count - Purpose: Table width
    pub column_count: usize,
    // Field holding the settings - Purpose: Reproduction
    pub settings: Settings,
    // Field holding the protected names - Purpose: What was guarded
    pub protected_columns: Vec<String>,
    // Field holding the excluded columns - Purpose: What was not scanned and why
    pub excluded_columns: Vec<ExcludedColumn>,
    // Field holding the ranked pairs - Purpose: The result
    pub associations: Vec<Association>,
    // Field holding unused exceptions - Purpose: Stale entries
    pub unused_exceptions: Vec<Exception>,
    // Field holding the counts - Purpose: Quick look
    pub summary: Summary,
    // Field holding warnings - Purpose: What was judged only in part
    pub warnings: Vec<String>,
    // Field holding the limitations - Purpose: Never claim fairness
    pub limitations: Vec<String>,
}

// Define a function called report_hash with bytes - Purpose: The documented fingerprint text
pub fn report_hash(bytes: &[u8]) -> String {
    // Return the prefixed hexadecimal hash - Purpose: Sixty four digits
    format!("sha256:{}", Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>())
}

// Define a function called report_build with the input hashes, sizes, inputs and scan - Purpose: Assemble the report
pub fn report_build(hashes: [String; 3], row_count: usize, column_count: usize, protected: ProtectedFile, policy: Policy, scan: Scan) -> Report {
    // Define a counter by status - Purpose: Used four times
    let count = |status| scan.associations.iter().filter(|a| a.status == status).count();
    // Build the counts - Purpose: Summary
    let summary = Summary { over_policy: count(Status::OverPolicy), not_measurable: count(Status::NotMeasurable), excepted: count(Status::Excepted), within_policy: count(Status::WithinPolicy) };
    // Decide the verdict - Purpose: Any finding fails
    let verdict = if summary.over_policy + summary.not_measurable == 0 { "pass" } else { "fail" };
    // Warn about passing pairs judged in part - Purpose: A label-like number may hide a proxy in bins
    let warnings = scan.associations.iter().filter(|a| a.status == Status::WithinPolicy && !a.unmeasured_views.is_empty())
        // Turn each partly judged pair into a sentence - Purpose: The reader sees it
        .map(|a| format!("{} against {}: one way of grouping could not be scored, so only {} was judged", a.feature, a.protected_column, a.view.as_deref().unwrap_or("none")))
        // Collect the sentences - Purpose: The warnings list
        .collect();
    // Turn declared types into words - Purpose: For the settings
    let column_types = policy.column_types.iter().map(|(k, v)| (k.clone(), if *v == DeclaredType::Number { "number" } else { "category" }.to_string())).collect();
    // Unpack the hashes - Purpose: Table, protected, policy
    let [table_sha256, protected_sha256, policy_sha256] = hashes;
    // Return the report - Purpose: Everything in one record
    Report {
        // Set the field schema_version - Purpose: The report format version
        schema_version: "1.0".into(),
        // Set the field tool_version - Purpose: The program that wrote it
        tool_version: env!("CARGO_PKG_VERSION").into(),
        // Set the field verdict - Purpose: Pass or fail
        verdict: verdict.into(),
        // Set the field table_sha256 - Purpose: Ties the report to the table
        table_sha256,
        // Set the field protected_sha256 - Purpose: Ties the report to the list
        protected_sha256,
        // Set the field policy_sha256 - Purpose: Ties the report to the rules
        policy_sha256,
        // Set the field row_count - Purpose: Sample size
        row_count,
        // Set the field column_count - Purpose: Table width
        column_count,
        // Set the field settings - Purpose: What is needed to repeat the scan
        settings: Settings { measure: policy.measure, maximum_association: policy.maximum_association, bin_count: policy.bin_count, minimum_category_rows: policy.minimum_category_rows, maximum_pooled_fraction: policy.maximum_pooled_fraction, minimum_row_count: policy.minimum_row_count, column_types, declared_bin_edges: policy.bin_edges, random_sampling: false },
        // Set the field protected_columns - Purpose: What was guarded
        protected_columns: protected.protected_columns,
        // Set the field excluded_columns - Purpose: Columns left out
        excluded_columns: policy.excluded_columns,
        // Set the field associations - Purpose: The ranked pairs
        associations: scan.associations,
        // Set the field unused_exceptions - Purpose: Stale entries
        unused_exceptions: scan.unused_exceptions,
        // Set the field summary - Purpose: Counts by status
        summary,
        // Set the field warnings - Purpose: What was judged only in part
        warnings,
        // Set the field limitations - Purpose: What the report does not show
        limitations: LIMITATIONS.map(String::from).to_vec(),
    }
}

// Define a function called report_line with a pair - Purpose: One printed line per pair
pub fn report_line(a: &Association) -> String {
    // Write the score or a dash word - Purpose: Unmeasured pairs have none
    let value = a.value.map_or("none".to_string(), |v| format!("{v:.6}"));
    // Name the status in words - Purpose: Same words as the report file
    let status = match a.status { Status::WithinPolicy => "within_policy", Status::OverPolicy => "over_policy", Status::NotMeasurable => "not_measurable", Status::Excepted => "excepted" };
    // Return the line - Purpose: Rank, names, score, status
    format!("{}. {} against {}: {} {}", a.rank, a.feature, a.protected_column, value, status)
}

// Define a function called report_summary with a report - Purpose: The text printed after a check
pub fn report_summary(report: &Report) -> String {
    // Start with the verdict and counts - Purpose: The answer first
    let mut text = format!("verdict: {}\nover_policy: {}, not_measurable: {}, excepted: {}, within_policy: {}\n", report.verdict, report.summary.over_policy, report.summary.not_measurable, report.summary.excepted, report.summary.within_policy);
    // Loop block: each failing pair - Purpose: Name what failed
    for a in report.associations.iter().filter(|a| matches!(a.status, Status::OverPolicy | Status::NotMeasurable)) { text += &format!("{}\n", report_line(a)); }
    // Loop block: each warning - Purpose: Show partial judgments
    for warning in &report.warnings { text += &format!("warning: {warning}\n"); }
    // Loop block: each limitation - Purpose: Never claim fairness
    for limit in &report.limitations { text += &format!("note: {limit}\n"); }
    // Return the text - Purpose: Printed by the caller
    text
}
