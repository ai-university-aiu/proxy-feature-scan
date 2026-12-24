// Import the serde derives - Purpose: The measure is read and written
use serde::{Deserialize, Serialize};
// Import ordered maps - Purpose: Add in a fixed order so results never differ by a last digit
use std::collections::BTreeMap;

// Define the enumeration called Measure - Purpose: Which score the policy compares
#[derive(Deserialize, Serialize, Clone, Copy, Default, PartialEq, Debug)]
// Write the choices in snake_case - Purpose: Match the file formats
#[serde(rename_all = "snake_case")]
// Define the enumeration called Measure - Purpose: Name the record used by the lines that follow
pub enum Measure {
    // Bias corrected Cramer's V - Purpose: The default
    #[default]
    // Declare the Cramer choice - Purpose: The default score
    CramersV,
    // Chance corrected mutual information over the smaller entropy - Purpose: The other choice
    NormalizedMutualInformation,
}

// Define the structure called Limits - Purpose: When a column is too sparse to judge
pub struct Limits {
    // Field holding the smallest category - Purpose: Smaller ones are pooled
    pub minimum_category_rows: usize,
    // Field holding the pooled share limit - Purpose: Above it there is no score
    pub maximum_pooled_fraction: f64,
}

// Define the structure called Score - Purpose: One measured tie
pub struct Score {
    // Field holding the compared score - Purpose: Zero to one, six places
    pub value: f64,
    // Field holding the raw mutual information - Purpose: Shown for information
    pub mutual_information_bits: f64,
}

// Define a function called association_round with a number - Purpose: Six decimal places everywhere
fn association_round(number: f64) -> f64 {
    // Return the rounded number - Purpose: Adding zero removes a minus sign on zero
    (number * 1e6).round() / 1e6 + 0.0
}

// Define a function called association_pool with group sizes, a limit and a row count - Purpose: Merge rare groups and refuse mostly rare columns
fn association_pool(groups: &[u32], limits: &Limits) -> Option<Vec<u32>> {
    // Count each group - Purpose: Find the rare ones
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    // Loop block: tally rows - Purpose: One per row
    for group in groups { *counts.entry(*group).or_default() += 1; }
    // Count the rows in rare groups - Purpose: The sparseness test
    let pooled: usize = counts.values().filter(|&&c| c < limits.minimum_category_rows).sum();
    // Conditional block: too many rows are rare - Purpose: No honest score exists
    if pooled as f64 > limits.maximum_pooled_fraction * groups.len() as f64 { return None; }
    // Give every rare group one shared code - Purpose: The largest number is never a real code
    Some(groups.iter().map(|g| if counts[g] < limits.minimum_category_rows { u32::MAX } else { *g }).collect())
}

// Define a function called association_score with feature groups, protected groups, a measure and limits - Purpose: Measure how much the feature tells about the protected column
pub fn association_score(feature: &[u32], protected: &[Option<u32>], measure: Measure, limits: &Limits) -> Option<Score> {
    // Keep the rows that have a protected value - Purpose: Others cannot be compared
    let (x, y): (Vec<u32>, Vec<u32>) = feature.iter().zip(protected).filter_map(|(f, p)| p.map(|p| (*f, p))).unzip();
    // Conditional block: fewer than two rows - Purpose: Nothing can be measured
    if x.len() < 2 { return None; }
    // Conditional block: the feature never varies - Purpose: It tells nothing
    if x.iter().all(|g| *g == x[0]) { return Some(Score { value: 0.0, mutual_information_bits: 0.0 }); }
    // Pool both columns - Purpose: Rare groups would look like perfect ties
    let (x, y) = (association_pool(&x, limits)?, association_pool(&y, limits)?);
    // Start the joint and single counts - Purpose: The contingency table
    let (mut joint, mut left, mut top) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    // Loop block: tally every row - Purpose: Fill the counts
    for (a, b) in x.iter().zip(&y) {
        // Add to the joint cell - Purpose: Both values together
        *joint.entry((*a, *b)).or_insert(0u64) += 1;
        // Add to the feature total - Purpose: Row sum
        *left.entry(*a).or_insert(0u64) += 1;
        // Add to the protected total - Purpose: Column sum
        *top.entry(*b).or_insert(0u64) += 1;
    }
    // Take the sizes - Purpose: Rows, feature groups and protected groups
    let (n, r, k) = (x.len() as f64, left.len() as f64, top.len() as f64);
    // Conditional block: a column has one group after pooling - Purpose: The score is undefined
    if r < 2.0 || k < 2.0 { return None; }
    // Start the two sums - Purpose: One pass over the filled cells gives both measures
    let (mut ratio_sum, mut information) = (0.0, 0.0);
    // Loop block: each filled cell - Purpose: Accumulate
    for ((a, b), count) in &joint {
        // Compute observed times total over the two sums - Purpose: One when there is no tie
        let ratio = (*count as f64 * n) / (left[a] as f64 * top[b] as f64);
        // Add the chi squared part - Purpose: The sum of ratio weighted shares
        ratio_sum += *count as f64 / n * ratio;
        // Add the information part - Purpose: In bits
        information += *count as f64 / n * ratio.log2();
    }
    // Keep information from going below zero by rounding - Purpose: It cannot be negative
    let information = information.max(0.0);
    // Conditional block: choose the measure - Purpose: As the policy says
    let value = match measure {
        // Bias corrected Cramer's V - Purpose: Bergsma's correction
        Measure::CramersV => {
            // Correct phi squared, which is the ratio sum minus one - Purpose: Remove the chance share
            let phi = (ratio_sum - 1.0 - (r - 1.0) * (k - 1.0) / (n - 1.0)).max(0.0);
            // Correct both sizes - Purpose: Part of the same correction
            let divisor = (r - (r - 1.0).powi(2) / (n - 1.0) - 1.0).min(k - (k - 1.0).powi(2) / (n - 1.0) - 1.0);
            // Conditional block: no divisor - Purpose: Undefined score
            if divisor <= 1e-12 { return None; }
            // Return the root - Purpose: Cramer's V
            (phi / divisor).sqrt()
        }
        // Normalized mutual information - Purpose: The other choice
        Measure::NormalizedMutualInformation => {
            // Define entropy over group counts - Purpose: Average bits to name a value
            let entropy = |counts: &BTreeMap<u32, u64>| -counts.values().map(|&c| c as f64 / n * (c as f64 / n).log2()).sum::<f64>();
            // Subtract the amount expected by chance - Purpose: Small samples show false information
            let corrected = (information - (r - 1.0) * (k - 1.0) / (2.0 * n * std::f64::consts::LN_2)).max(0.0);
            // Divide by the smaller entropy - Purpose: Scale to one
            corrected / entropy(&left).min(entropy(&top))
        }
    };
    // Return the rounded score capped at one - Purpose: The compared number
    Some(Score { value: association_round(value.min(1.0)), mutual_information_bits: association_round(information) })
}
