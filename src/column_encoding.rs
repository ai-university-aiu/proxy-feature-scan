// Import the serde derives - Purpose: The declared type is read from the policy
use serde::Deserialize;
// Import the map type - Purpose: Group equal numbers
use std::collections::HashMap;
// Import the error type - Purpose: Report a bad declared type
use crate::error_model::ToolError;
// Import the column type - Purpose: The input
use crate::table_reader::Column;

// Name the largest number of distinct values treated only as labels - Purpose: Small codes are labels
const LABEL_LIMIT: usize = 20;

// Define the enumeration called DeclaredType - Purpose: What a person says a column is
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
// Write the choices in snake_case - Purpose: Match the file formats
#[serde(rename_all = "snake_case")]
// Define the enumeration called DeclaredType - Purpose: Name the record used by the lines that follow
pub enum DeclaredType {
    // A column of labels - Purpose: Never binned
    Category,
    // A column of numbers - Purpose: Only binned
    Number,
}

// Define the structure called View - Purpose: One way of grouping a column
#[derive(Debug)]
// Define the structure called View - Purpose: Name the record used by the lines that follow
pub struct View {
    // Field holding the view name - Purpose: Written in the report
    pub name: &'static str,
    // Field holding one group per row - Purpose: None marks an empty cell
    pub groups: Vec<Option<u32>>,
    // Field marking undeclared whole numbers that repeat - Purpose: They may be labels, so bins alone cannot clear them
    pub label_like: bool,
}

// Define a function called column_encoding_views with a column, a declared type, edges and a bin count - Purpose: Turn a column into one or two groupings
pub fn column_encoding_views(column: &Column, declared: Option<DeclaredType>, edges: Option<&[f64]>, bin_count: usize) -> Result<Vec<View>, ToolError> {
    // Read each distinct value as a finite number - Purpose: None marks empty or text
    let numbers: Vec<Option<f64>> = column.dictionary.iter().map(|text| text.parse::<f64>().ok().filter(|n| n.is_finite())).collect();
    // Check that all non-empty values are numbers - Purpose: Decide the column kind
    let all_numbers = column.dictionary.iter().zip(&numbers).all(|(text, number)| text.is_empty() || number.is_some()) && numbers.iter().any(Option::is_some);
    // Conditional block: declared numbers or edges need numbers - Purpose: Refuse without echoing the text
    if (declared == Some(DeclaredType::Number) || edges.is_some()) && !all_numbers {
        // Return the refusal - Purpose: A schema error
        return Err(ToolError::configuration("a column declared as numbers or given bin_edges holds a value that is not a finite number, or holds no number"));
    }
    // Conditional block: a label column - Purpose: One view by exact text
    if declared == Some(DeclaredType::Category) || !all_numbers {
        // Group by dictionary code, empty as none - Purpose: Equal text, equal group
        let groups = column.codes.iter().map(|&code| (!column.dictionary[code as usize].is_empty()).then_some(code)).collect();
        // Return the one view - Purpose: Nothing to bin
        return Ok(vec![View { name: "category", groups, label_like: false }]);
    }
    // Look up the number of every row - Purpose: Work with values
    let rows: Vec<Option<f64>> = column.codes.iter().map(|&code| numbers[code as usize]).collect();
    // Conditional block: declared edges - Purpose: A person fixed the ranges
    if let Some(edges) = edges {
        // Count the edges at or below each value - Purpose: That count is the range number
        let groups = rows.iter().map(|row| row.map(|n| edges.partition_point(|edge| *edge <= n) as u32)).collect();
        // Return the one view - Purpose: Edges replace the guess
        return Ok(vec![View { name: "declared_edges", groups, label_like: false }]);
    }
    // Start the label numbering - Purpose: Equal numbers share a group even when written differently
    let mut labels: HashMap<u64, u32> = HashMap::new();
    // Number each distinct value - Purpose: Adding zero makes minus zero equal zero
    let category: Vec<Option<u32>> = rows.iter().map(|row| row.map(|n| { let next = labels.len() as u32; *labels.entry((n + 0.0).to_bits()).or_insert(next) })).collect();
    // Conditional block: few distinct numbers and no declaration - Purpose: They are labels
    if declared.is_none() && labels.len() <= LABEL_LIMIT {
        // Return the label view - Purpose: No bins needed
        return Ok(vec![View { name: "category", groups: category, label_like: false }]);
    }
    // Count the rows that hold a number - Purpose: Measure how often values repeat
    let present = rows.iter().flatten().count();
    // Decide whether the numbers look like labels - Purpose: Whole numbers seen at least twice on average, such as postal codes
    let label_like = declared.is_none() && present >= 2 * labels.len() && rows.iter().flatten().all(|n| n.fract() == 0.0);
    // Make the binned view - Purpose: Groups of about equal size
    let binned = View { name: "bins_by_rank", groups: column_encoding_bin_by_rank(&rows, bin_count), label_like: false };
    // Conditional block: declared numbers - Purpose: Only the bins
    if declared == Some(DeclaredType::Number) { return Ok(vec![binned]); }
    // Return both views - Purpose: A number may really be a label
    Ok(vec![binned, View { name: "category", groups: category, label_like }])
}

// Define a function called column_encoding_bin_by_rank with row numbers and a bin count - Purpose: Split by rank and keep equal numbers together
fn column_encoding_bin_by_rank(rows: &[Option<f64>], bin_count: usize) -> Vec<Option<u32>> {
    // Collect the rows that have a number - Purpose: Empty cells stay empty
    let mut order: Vec<(f64, usize)> = rows.iter().enumerate().filter_map(|(row, n)| n.map(|n| (n, row))).collect();
    // Sort by value - Purpose: Position is the rank
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Start with every row empty - Purpose: Filled below
    let mut groups = vec![None; rows.len()];
    // Start the first position of the current run - Purpose: Ties take one group
    let mut first = 0;
    // Loop block: walk the sorted rows - Purpose: Assign groups
    for position in 0..order.len() {
        // Conditional block: the value changed - Purpose: A new run starts
        if order[position].0 != order[first].0 { first = position; }
        // Assign the group of the run start - Purpose: Equal values never split
        groups[order[position].1] = Some((first * bin_count / order.len()) as u32);
    }
    // Return the groups - Purpose: One per row
    groups
}
