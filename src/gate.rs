// Import the serde derives - Purpose: Associations are written and read back
use serde::{Deserialize, Serialize};
// Import ordered sets - Purpose: Membership tests
use std::collections::BTreeSet;
// Import the pieces used to score - Purpose: The gate joins them
use crate::association::{Limits, Score, association_score};
// Import the column grouping - Purpose: Views of each column
use crate::column_encoding::{View, column_encoding_views};
// Import the two configuration records - Purpose: What to check and how
use crate::configuration::{Exception, Policy, ProtectedFile};
// Import the error type - Purpose: Schema errors
use crate::error_model::ToolError;
// Import the table - Purpose: The data
use crate::table_reader::Table;

// Define the enumeration called Status - Purpose: The answer for one pair
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
// Write the choices in snake_case - Purpose: Match the file formats
#[serde(rename_all = "snake_case")]
// Define the enumeration called Status - Purpose: Name the record used by the lines that follow
pub enum Status {
    // At or under the maximum - Purpose: Passes
    WithinPolicy,
    // Over the maximum - Purpose: Fails
    OverPolicy,
    // Too sparse to score - Purpose: Fails, never a silent pass
    NotMeasurable,
    // Allowed by a written reason - Purpose: Passes and says why
    Excepted,
}

// Define the structure called Association - Purpose: One feature against one protected column
#[derive(Serialize, Deserialize, Clone)]
// Refuse unknown members - Purpose: A misspelled setting must not be ignored
#[serde(deny_unknown_fields)]
// Define the structure called Association - Purpose: Name the record used by the lines that follow
pub struct Association {
    // Field holding the feature name - Purpose: A header name
    pub feature: String,
    // Field holding the protected name - Purpose: A header name
    pub protected_column: String,
    // Field holding the score - Purpose: Empty when not measurable
    pub value: Option<f64>,
    // Field holding the raw mutual information - Purpose: For information
    pub mutual_information_bits: Option<f64>,
    // Field holding the answer - Purpose: The gate result
    pub status: Status,
    // Field holding the rank - Purpose: One is the most worrying
    pub rank: usize,
    // Field holding the view used - Purpose: How the column was grouped
    pub view: Option<String>,
    // Field holding the views with no score - Purpose: Tell what was not judged
    pub unmeasured_views: Vec<String>,
    // Field holding the rows compared - Purpose: Sample size
    pub rows_used: usize,
    // Field holding the rows left out - Purpose: Empty protected values
    pub rows_missing_protected: usize,
    // Field holding the exception reason - Purpose: Copied from the policy
    pub reason: Option<String>,
}

// Define the structure called Scan - Purpose: Everything the gate found
pub struct Scan {
    // Field holding the ranked pairs - Purpose: The result
    pub associations: Vec<Association>,
    // Field holding exceptions that changed nothing - Purpose: Stale entries are shown
    pub unused_exceptions: Vec<Exception>,
}

// Define a function called gate_groups with a view - Purpose: Give empty cells their own group inside a feature
fn gate_groups(view: &View) -> Vec<u32> {
    // Replace none by a reserved code - Purpose: Emptiness can itself be a proxy
    view.groups.iter().map(|g| g.unwrap_or(u32::MAX - 1)).collect()
}

// Define a function called gate_views with a table, a column index and a policy - Purpose: Encode one column as the policy says
fn gate_views(table: &Table, index: usize, policy: &Policy) -> Result<Vec<View>, ToolError> {
    // Take the name - Purpose: Policy entries are by name
    let name = &table.names[index];
    // Encode and name the column in any error - Purpose: The column name is safe to print
    column_encoding_views(&table.columns[index], policy.column_types.get(name).copied(), policy.bin_edges.get(name).map(Vec::as_slice), policy.bin_count)
        // Add the column name to the message - Purpose: The user can find it
        .map_err(|e| ToolError::configuration(&format!("column {name}: {}", e.message)))
}

// Define a function called gate_scan with a table, the protected list and the policy - Purpose: Score every feature against every protected column
pub fn gate_scan(table: &Table, protected: &ProtectedFile, policy: &Policy) -> Result<Scan, ToolError> {
    // Name a lookup of header names - Purpose: Declared names must exist
    let names: BTreeSet<&str> = table.names.iter().map(String::as_str).collect();
    // List every declared name - Purpose: Check them all the same way
    let declared = protected.protected_columns.iter()
        // Add the next list of declared names - Purpose: Every declared column is checked
        .chain(policy.excluded_columns.iter().map(|e| &e.column))
        // Add the next list of declared names - Purpose: Every declared column is checked
        .chain(policy.exceptions.iter().flat_map(|e| [&e.feature, &e.protected_column]))
        // Add the next list of declared names - Purpose: Every declared column is checked
        .chain(policy.column_types.keys())
        // Add the next list of declared names - Purpose: Every declared column is checked
        .chain(policy.bin_edges.keys());
    // Loop block: each declared name - Purpose: A missing column must never pass silently
    for name in declared {
        // Conditional block: the column is absent - Purpose: Refuse and name it
        if !names.contains(name.as_str()) { return Err(ToolError::configuration(&format!("the column {name} is declared but is not in the table"))); }
    }
    // Collect protected names - Purpose: Membership tests
    let guarded: BTreeSet<&String> = protected.protected_columns.iter().collect();
    // Collect excluded names - Purpose: Membership tests
    let excluded: BTreeSet<&String> = policy.excluded_columns.iter().map(|e| &e.column).collect();
    // Conditional block: a column is both - Purpose: Excluding a protected column is a contradiction
    if !guarded.is_disjoint(&excluded) { return Err(ToolError::configuration("a protected column cannot also be an excluded column")); }
    // Conditional block: an exception points at a pair never scanned - Purpose: It is a mistake
    if policy.exceptions.iter().any(|e| !guarded.contains(&e.protected_column) || guarded.contains(&e.feature) || excluded.contains(&e.feature)) {
        // Return the refusal - Purpose: Say the rule
        return Err(ToolError::configuration("each exception needs a scanned feature and a declared protected column"));
    }
    // Conditional block: the table is too small - Purpose: Scores would be noise
    if table.row_count < policy.minimum_row_count { return Err(ToolError::configuration("the table has fewer rows than minimum_row_count")); }
    // Collect the feature positions - Purpose: Everything not protected or excluded
    let features: Vec<usize> = (0..table.names.len()).filter(|&i| !guarded.contains(&table.names[i]) && !excluded.contains(&table.names[i])).collect();
    // Conditional block: nothing to scan - Purpose: An empty scan must not pass
    if features.is_empty() { return Err(ToolError::configuration("there is no feature column to scan")); }
    // Build the pooling limits - Purpose: From the policy
    let limits = Limits { minimum_category_rows: policy.minimum_category_rows, maximum_pooled_fraction: policy.maximum_pooled_fraction };
    // Encode the protected columns first - Purpose: Each is used many times
    let mut targets = Vec::new();
    // Loop block: each protected column - Purpose: Encode and check it
    for name in &protected.protected_columns {
        // Find its position - Purpose: Presence was checked above
        let index = table.names.iter().position(|n| n == name).ok_or_else(|| ToolError::internal("a checked column vanished"))?;
        // Take the first view - Purpose: Numbers are binned for the protected side
        let view = gate_views(table, index, policy)?.swap_remove(0);
        // Count rows with a value - Purpose: Enough data must exist
        let present = view.groups.iter().filter(|g| g.is_some()).count();
        // Score the column against itself - Purpose: It fails exactly when no pair could be judged
        let own = association_score(&gate_groups(&view), &view.groups, policy.measure, &limits);
        // Conditional block: unusable protected column - Purpose: Never a silent pass
        if present < policy.minimum_row_count || own.is_none_or(|s| s.value == 0.0) {
            // Return the refusal - Purpose: Name the column only
            return Err(ToolError::configuration(&format!("the protected column {name} has too few values or fewer than two usable groups")));
        }
        // Keep the column - Purpose: Used below
        targets.push((name, view, present));
    }
    // Start the results - Purpose: One per pair
    let mut associations = Vec::new();
    // Start the list of exceptions that mattered - Purpose: Find unused ones
    let mut used = BTreeSet::new();
    // Loop block: each feature - Purpose: Score against every protected column
    for index in features {
        // Take the feature name - Purpose: For the record
        let feature = &table.names[index];
        // Encode the feature - Purpose: One or two views
        let views = gate_views(table, index, policy)?;
        // Loop block: each protected column - Purpose: One pair each
        for (name, target, present) in &targets {
            // Start the best score and the unmeasured list - Purpose: Keep the highest view
            let (mut best, mut unmeasured): (Option<(Score, &str)>, Vec<String>) = (None, Vec::new());
            // Start the flag for labels that could not be judged - Purpose: Fail closed on them
            let mut unjudged_labels = false;
            // Loop block: each view - Purpose: Score it
            for view in &views {
                // Conditional block: score or record the failure - Purpose: A tie keeps the first view
                match association_score(&gate_groups(view), &target.groups, policy.measure, &limits) {
                    // A higher score replaces the best - Purpose: The fail safe choice
                    Some(score) => if best.as_ref().is_none_or(|(b, _)| score.value > b.value) { best = Some((score, view.name)) },
                    // No score - Purpose: Tell the reader
                    None => { unjudged_labels |= view.label_like; unmeasured.push(view.name.to_string()) }
                }
            }
            // Find an exception for the pair - Purpose: A written reason allows it
            let exception = policy.exceptions.iter().find(|e| &e.feature == feature && &&e.protected_column == name);
            // Decide the answer without the exception - Purpose: Know whether it matters
            let plain = match &best {
                // No score at all - Purpose: Fail closed
                None => Status::NotMeasurable,
                // Over the maximum - Purpose: Equal passes
                Some((s, _)) if s.value > policy.maximum_association => Status::OverPolicy,
                // Labels that could not be scored - Purpose: A low score on bins does not clear them
                Some(_) if unjudged_labels => Status::NotMeasurable,
                // Otherwise - Purpose: Passes
                Some(_) => Status::WithinPolicy,
            };
            // Conditional block: the exception changes a failure - Purpose: Only then is it used
            if exception.is_some() && plain != Status::WithinPolicy { used.insert((feature.clone(), (*name).clone())); }
            // Store the pair - Purpose: Ranked later
            associations.push(Association {
                // Set the field feature - Purpose: The column to explain
                feature: feature.clone(),
                // Set the field protected_column - Purpose: Which protected column
                protected_column: (*name).clone(),
                // Set the field value - Purpose: The score if any
                value: best.as_ref().map(|(s, _)| s.value),
                // Set the field mutual_information_bits - Purpose: Raw information if any
                mutual_information_bits: best.as_ref().map(|(s, _)| s.mutual_information_bits),
                // Set the field status - Purpose: The gate answer for the pair
                status: if exception.is_some() { Status::Excepted } else { plain },
                // Set the field rank - Purpose: Filled after sorting
                rank: 0,
                // Set the field view - Purpose: Which grouping gave the score
                view: best.as_ref().map(|(_, v)| v.to_string()),
                // Set the field unmeasured_views - Purpose: Groupings with no score
                unmeasured_views: unmeasured,
                // Set the field rows_used - Purpose: Rows compared
                rows_used: *present,
                // Set the field rows_missing_protected - Purpose: Rows left out
                rows_missing_protected: table.row_count - present,
                // Set the field reason - Purpose: Why an exception applies
                reason: exception.map(|e| e.reason.clone()),
            });
        }
    }
    // Order the pairs - Purpose: Unmeasured first, then strongest, then by name
    associations.sort_by(|a, b| {
        // Compare in that order - Purpose: A total and stable order
        (a.status != Status::NotMeasurable).cmp(&(b.status != Status::NotMeasurable))
            // Break ties by the next key - Purpose: A stable order
            .then_with(|| b.value.unwrap_or(0.0).total_cmp(&a.value.unwrap_or(0.0)))
            // Break ties by the next key - Purpose: A stable order
            .then_with(|| (&a.feature, &a.protected_column).cmp(&(&b.feature, &b.protected_column)))
    });
    // Loop block: number the ranks - Purpose: Count from one
    for (position, association) in associations.iter_mut().enumerate() { association.rank = position + 1; }
    // Collect the unused exceptions - Purpose: Show stale entries
    let unused_exceptions = policy.exceptions.iter().filter(|e| !used.contains(&(e.feature.clone(), e.protected_column.clone()))).cloned().collect();
    // Return the scan - Purpose: Done
    Ok(Scan { associations, unused_exceptions })
}
