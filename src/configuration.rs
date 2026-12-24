// Import the serde derives - Purpose: Read the two files
use serde::{Deserialize, Serialize};
// Import ordered containers - Purpose: Stable order in reports
use std::collections::{BTreeMap, BTreeSet};
// Import the error type - Purpose: Report schema errors
use crate::error_model::ToolError;
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::strict_json_parse;
// Import the measure and type names - Purpose: Policy choices
use crate::{association::Measure, column_encoding::DeclaredType};

// Define the structure called ProtectedFile - Purpose: The declared protected columns
#[derive(Deserialize)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called ProtectedFile - Purpose: Name the record used by the lines that follow
pub struct ProtectedFile {
    // Field holding the format version - Purpose: Only 1.0 is known
    pub schema_version: String,
    // Field holding the column names - Purpose: Declared by a person
    pub protected_columns: Vec<String>,
}

// Define the structure called Exception - Purpose: One allowed pair with its reason
#[derive(Deserialize, Serialize, Clone)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Exception - Purpose: Name the record used by the lines that follow
pub struct Exception {
    // Field holding the feature name - Purpose: Which column is allowed
    pub feature: String,
    // Field holding the protected name - Purpose: Against which trait
    pub protected_column: String,
    // Field holding the reason - Purpose: A person must say why
    pub reason: String,
}

// Define the structure called ExcludedColumn - Purpose: One column left out with its reason
#[derive(Deserialize, Serialize, Clone)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called ExcludedColumn - Purpose: Name the record used by the lines that follow
pub struct ExcludedColumn {
    // Field holding the column name - Purpose: Which column
    pub column: String,
    // Field holding the reason - Purpose: A person must say why
    pub reason: String,
}

// Define the default bin count - Purpose: Ten groups unless the policy says otherwise
fn configuration_default_bin_count() -> usize { 10 }
// Define the default smallest category - Purpose: Fewer rows than five tell little
fn configuration_default_minimum_category_rows() -> usize { 5 }
// Define the default pooled share - Purpose: Above a fifth the column is too sparse
fn configuration_default_maximum_pooled_fraction() -> f64 { 0.2 }
// Define the default smallest table - Purpose: Below thirty rows scores are noise
fn configuration_default_minimum_row_count() -> usize { 30 }

// Define the structure called Policy - Purpose: The written rules of the gate
#[derive(Deserialize)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Policy - Purpose: Name the record used by the lines that follow
pub struct Policy {
    // Field holding the format version - Purpose: Only 1.0 is known
    pub schema_version: String,
    // Field holding the measure - Purpose: Which score is compared
    #[serde(default)]
    // Set the field measure - Purpose: Which score is compared
    pub measure: Measure,
    // Field holding the maximum - Purpose: A human judgment with no default
    pub maximum_association: f64,
    // Field holding the exceptions - Purpose: Allowed pairs
    #[serde(default)]
    // Set the field exceptions - Purpose: Allowed pairs
    pub exceptions: Vec<Exception>,
    // Field holding the excluded columns - Purpose: Columns not scanned
    #[serde(default)]
    // Set the field excluded_columns - Purpose: Columns left out
    pub excluded_columns: Vec<ExcludedColumn>,
    // Field holding declared types - Purpose: Override the guess
    #[serde(default)]
    // Set the field column_types - Purpose: Declared column kinds
    pub column_types: BTreeMap<String, DeclaredType>,
    // Field holding declared bin edges - Purpose: Fixed ranges chosen by a person
    #[serde(default)]
    // Set the field bin_edges - Purpose: Declared ranges
    pub bin_edges: BTreeMap<String, Vec<f64>>,
    // Field holding the bin count - Purpose: For bins by rank
    #[serde(default = "configuration_default_bin_count")]
    // Set the field bin_count - Purpose: Number of bins by rank
    pub bin_count: usize,
    // Field holding the smallest category - Purpose: Pooling limit
    #[serde(default = "configuration_default_minimum_category_rows")]
    // Set the field minimum_category_rows - Purpose: Smallest unpooled category
    pub minimum_category_rows: usize,
    // Field holding the pooled share limit - Purpose: Sparseness limit
    #[serde(default = "configuration_default_maximum_pooled_fraction")]
    // Set the field maximum_pooled_fraction - Purpose: Sparseness limit
    pub maximum_pooled_fraction: f64,
    // Field holding the smallest table - Purpose: Refuse tiny tables
    #[serde(default = "configuration_default_minimum_row_count")]
    // Set the field minimum_row_count - Purpose: Smallest table accepted
    pub minimum_row_count: usize,
}

// Define a function called configuration_parse_protected with bytes - Purpose: Read and check the protected list
pub fn configuration_parse_protected(bytes: &[u8]) -> Result<ProtectedFile, ToolError> {
    // Parse strictly - Purpose: Shape errors stop here
    let file: ProtectedFile = strict_json_parse(bytes, "the protected file")?;
    // Collect distinct names - Purpose: Detect repeats
    let distinct: BTreeSet<&String> = file.protected_columns.iter().collect();
    // Conditional block: wrong version, empty list or repeats - Purpose: Never scan against nothing
    if file.schema_version != "1.0" || distinct.is_empty() || distinct.len() != file.protected_columns.len() {
        // Return the refusal - Purpose: Say what is required
        return Err(ToolError::configuration("the protected file needs schema_version 1.0 and a non-empty protected_columns list without repeats"));
    }
    // Return the list - Purpose: It is usable
    Ok(file)
}

// Define a function called configuration_parse_policy with bytes - Purpose: Read and check the policy
pub fn configuration_parse_policy(bytes: &[u8]) -> Result<Policy, ToolError> {
    // Parse strictly - Purpose: Shape errors stop here
    let policy: Policy = strict_json_parse(bytes, "the policy file")?;
    // Name a refusal helper - Purpose: Shorten the checks below
    let refuse = |message: &str| Err(ToolError::configuration(&format!("the policy file is not valid: {message}")));
    // Conditional block: wrong version - Purpose: Only one format exists
    if policy.schema_version != "1.0" { return refuse("schema_version must be 1.0"); }
    // Conditional block: maximum out of range - Purpose: Scores run from zero to one
    if !(0.0..=1.0).contains(&policy.maximum_association) { return refuse("maximum_association must be from 0 to 1"); }
    // Conditional block: bin count out of range - Purpose: One bin would hide every tie
    if !(2..=100).contains(&policy.bin_count) { return refuse("bin_count must be from 2 to 100"); }
    // Conditional block: pooling limits out of range - Purpose: Keep the sparseness rule meaningful
    if !(1..=1_000_000).contains(&policy.minimum_category_rows) || !(0.0..=1.0).contains(&policy.maximum_pooled_fraction) { return refuse("the pooling limits are out of range"); }
    // Conditional block: table size limit out of range - Purpose: A correction needs at least two rows
    if !(2..=1_000_000_000).contains(&policy.minimum_row_count) { return refuse("minimum_row_count must be from 2 to 1000000000"); }
    // Conditional block: bin edges not strictly increasing - Purpose: Ranges must not overlap
    if policy.bin_edges.values().any(|edges| edges.is_empty() || edges.len() > 1000 || edges.windows(2).any(|pair| pair[0] >= pair[1])) { return refuse("bin_edges must be strictly increasing lists of 1 to 1000 numbers"); }
    // Conditional block: edges on a column declared a category - Purpose: The two contradict
    if policy.bin_edges.keys().any(|name| policy.column_types.get(name) == Some(&DeclaredType::Category)) { return refuse("a column cannot be a category and have bin_edges"); }
    // Conditional block: an empty reason - Purpose: A person must say why
    if policy.exceptions.iter().any(|e| e.reason.trim().is_empty()) || policy.excluded_columns.iter().any(|e| e.reason.trim().is_empty()) { return refuse("every exception and excluded column needs a reason"); }
    // Collect exception pairs - Purpose: Detect repeats
    let pairs: BTreeSet<(&String, &String)> = policy.exceptions.iter().map(|e| (&e.feature, &e.protected_column)).collect();
    // Collect excluded names - Purpose: Detect repeats
    let excluded: BTreeSet<&String> = policy.excluded_columns.iter().map(|e| &e.column).collect();
    // Conditional block: repeats - Purpose: Two reasons for one thing would be ambiguous
    if pairs.len() != policy.exceptions.len() || excluded.len() != policy.excluded_columns.len() { return refuse("an exception or excluded column is listed twice"); }
    // Return the policy - Purpose: It is usable
    Ok(policy)
}
