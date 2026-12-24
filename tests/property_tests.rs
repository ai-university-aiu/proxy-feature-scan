// Import the property testing tools - Purpose: Generate many inputs
use proptest::prelude::*;
// Import the score pieces - Purpose: The rules are about them
use proxy_feature_scan::association::{association_score, Limits, Measure};

// Define the constant called LIMITS - Purpose: The default limits
const LIMITS: Limits = Limits { minimum_category_rows: 5, maximum_pooled_fraction: 0.2 };

// Define the property block - Purpose: Rules that must hold for every input
proptest! {
    // Mark a test - Purpose: Scores stay in range and do not depend on row order or names
    #[test]
    // Define the test called score_is_bounded_and_ignores_order_and_names - Purpose: Check that score is bounded and ignores order and names
    fn score_is_bounded_and_ignores_order_and_names(rows in prop::collection::vec((0u32..6, prop::option::of(0u32..3)), 30..200)) {
        // Split the rows - Purpose: Two columns
        let (feature, protected): (Vec<u32>, Vec<Option<u32>>) = rows.iter().cloned().unzip();
        // Reverse and rename the feature - Purpose: A different order and different codes
        let renamed: Vec<u32> = feature.iter().rev().map(|g| 100 - g).collect();
        // Reverse the protected side - Purpose: Keep rows paired
        let reversed: Vec<Option<u32>> = protected.iter().rev().cloned().collect();
        // Loop block: both measures - Purpose: Same rules
        for measure in [Measure::CramersV, Measure::NormalizedMutualInformation] {
            // Score both forms - Purpose: Compare them
            let first = association_score(&feature, &protected, measure, &LIMITS).map(|s| s.value);
            // Score the second form - Purpose: Must agree
            let second = association_score(&renamed, &reversed, measure, &LIMITS).map(|s| s.value);
            // Assert agreement - Purpose: Order and names do not matter
            prop_assert_eq!(first, second);
            // Assert the range - Purpose: A score is from zero to one
            prop_assert!(first.is_none_or(|v| (0.0..=1.0).contains(&v)));
        }
    }
}
