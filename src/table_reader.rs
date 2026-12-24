// Import the map type - Purpose: Number the distinct values of a column
use std::collections::HashMap;
// Import the error type - Purpose: Report bad tables without values
use crate::error_model::ToolError;

// Define the structure called Column - Purpose: A column stored as a dictionary and one code per row
#[derive(Debug)]
// Define the structure called Column - Purpose: Name the record used by the lines that follow
pub struct Column {
    // Field holding the distinct values - Purpose: In order of first appearance
    pub dictionary: Vec<String>,
    // Field holding the codes - Purpose: One per row, indexing the dictionary
    pub codes: Vec<u32>,
}

// Define the structure called Table - Purpose: The parsed table held in memory only
#[derive(Debug)]
// Define the structure called Table - Purpose: Name the record used by the lines that follow
pub struct Table {
    // Field holding the header names - Purpose: Column names are not cell values
    pub names: Vec<String>,
    // Field holding the columns - Purpose: Same order as the names
    pub columns: Vec<Column>,
    // Field holding the row count - Purpose: Data rows without the header
    pub row_count: usize,
}

// Define the structure called TableLimits - Purpose: Bound the memory a table can take
pub struct TableLimits {
    // Field holding the byte limit - Purpose: Whole file
    pub bytes: u64,
    // Field holding the row limit - Purpose: Data rows
    pub rows: usize,
    // Field holding the column limit - Purpose: Header fields
    pub columns: usize,
    // Field holding the field limit - Purpose: One cell
    pub field_bytes: usize,
}

// Implement the defaults - Purpose: The documented limits
impl Default for TableLimits {
    // Define default - Purpose: Return the documented numbers
    fn default() -> Self {
        // Return the limits - Purpose: 256 mebibytes, two million rows
        Self { bytes: 256 * 1024 * 1024, rows: 2_000_000, columns: 2_000, field_bytes: 65_536 }
    }
}

// Define a function called table_reader_read with bytes and limits - Purpose: Parse a CSV table and never echo a cell
pub fn table_reader_read(bytes: &[u8], limits: &TableLimits) -> Result<Table, ToolError> {
    // Conditional block: the file is too large - Purpose: Refuse before parsing
    if bytes.len() as u64 > limits.bytes { return Err(ToolError::input("the table is over the size limit")); }
    // Make the reader - Purpose: Fields are trimmed and every row must match the header
    let mut reader = csv::ReaderBuilder::new().trim(csv::Trim::All).from_reader(bytes);
    // Name the parse failure - Purpose: Only the line number is safe to print
    let broken = |line: u64| ToolError::input(&format!("the table is not readable UTF-8 CSV with matching field counts near line {line}"));
    // Read the header - Purpose: Column names
    let header = reader.headers().map_err(|_| broken(1))?.clone();
    // Copy the names without a byte order mark - Purpose: Spreadsheet exports may start with one
    let names: Vec<String> = header.iter().map(|name| name.trim_start_matches('\u{feff}').to_string()).collect();
    // Conditional block: no header at all - Purpose: A schema error
    if names.is_empty() { return Err(ToolError::configuration("the table has no header line")); }
    // Conditional block: too many columns - Purpose: Bound memory
    if names.len() > limits.columns { return Err(ToolError::input("the table has too many columns")); }
    // Start the name set - Purpose: Detect repeated names
    let mut seen = std::collections::HashSet::new();
    // Conditional block: an empty or repeated name - Purpose: Columns must be addressable
    if let Some(position) = names.iter().position(|name| name.is_empty() || name.len() > limits.field_bytes || name.chars().any(char::is_control) || !seen.insert(name)) {
        // Return the refusal - Purpose: The position is named, not the text
        return Err(ToolError::configuration(&format!("header column number {} is empty, too long, repeated or holds a control character", position + 1)));
    }
    // Start the columns - Purpose: One per name
    let mut columns: Vec<Column> = names.iter().map(|_| Column { dictionary: Vec::new(), codes: Vec::new() }).collect();
    // Start one lookup per column - Purpose: Find codes quickly
    let mut lookups: Vec<HashMap<String, u32>> = names.iter().map(|_| HashMap::new()).collect();
    // Start the record buffer - Purpose: Reuse one allocation
    let mut record = csv::StringRecord::new();
    // Start the row count - Purpose: Enforce the row limit
    let mut row_count = 0;
    // Loop block: read every row - Purpose: Encode each cell
    loop {
        // Remember the line - Purpose: For a safe error message
        let line = reader.position().line();
        // Conditional block: no more rows - Purpose: Leave the loop
        if !reader.read_record(&mut record).map_err(|_| broken(line))? { break; }
        // Count the row - Purpose: Enforce the limit
        row_count += 1;
        // Conditional block: too many rows - Purpose: Bound memory
        if row_count > limits.rows { return Err(ToolError::input("the table has too many rows")); }
        // Loop block: each cell - Purpose: Store its code
        for (index, cell) in record.iter().enumerate() {
            // Conditional block: the cell is too long - Purpose: Bound memory
            if cell.len() > limits.field_bytes { return Err(ToolError::input(&format!("a field near line {line} is over the size limit"))); }
            // Find or make the code - Purpose: Equal text shares one code
            let code = match lookups[index].get(cell) {
                // Known value - Purpose: Reuse its code
                Some(code) => *code,
                // New value - Purpose: Add it to the dictionary
                None => {
                    // Take the next number - Purpose: Codes count from zero
                    let code = columns[index].dictionary.len() as u32;
                    // Store the text - Purpose: Needed to read numbers later
                    columns[index].dictionary.push(cell.to_string());
                    // Remember the code - Purpose: Later rows find it
                    lookups[index].insert(cell.to_string(), code);
                    // Hand back the code - Purpose: Result of this arm
                    code
                }
            };
            // Store the code - Purpose: One per row
            columns[index].codes.push(code);
        }
    }
    // Return the table - Purpose: Parsing succeeded
    Ok(Table { names, columns, row_count })
}
