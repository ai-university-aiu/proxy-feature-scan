// Import the argument parser - Purpose: Read the command line
use clap::{Parser, Subcommand};
// Import the writer trait - Purpose: Output can be captured in tests
use std::io::Write;
// Import the configuration readers - Purpose: Two input files
use crate::configuration::{configuration_parse_policy, configuration_parse_protected};
// Import the error type - Purpose: Exit codes
use crate::error_model::ToolError;
// Import the gate - Purpose: The scan
use crate::gate::gate_scan;
// Import the storage seam - Purpose: All input and output
use crate::location::{Storage, location_same};
// Import the report pieces - Purpose: Build and print
use crate::report::*;
// Import the strict parser - Purpose: Read a report back safely
use crate::strict_json::strict_json_parse;
// Import the table reader - Purpose: The data
use crate::table_reader::{TableLimits, table_reader_read};

// Name the limit of the two configuration files - Purpose: One mebibyte
const CONFIGURATION_LIMIT: u64 = 1024 * 1024;
// Name the limit of a report read back - Purpose: Thirty two mebibytes
const REPORT_LIMIT: u64 = 32 * 1024 * 1024;

// Define the program arguments - Purpose: One command per run
#[derive(Parser)]
// Name and describe the program - Purpose: Shown by help
#[command(name = "proxy_feature_scan", version, about = "Fails a data job when a column is too closely tied to a declared protected column.")]
// Define the structure called Arguments - Purpose: Name the record used by the lines that follow
struct Arguments {
    // Field holding the command - Purpose: Which job
    #[command(subcommand)]
    // Declare the field holding the command - Purpose: Exactly one per run
    command: Command,
}

// Define the four commands - Purpose: The documented command line
#[derive(Subcommand)]
// Define the enumeration called Command - Purpose: Name the record used by the lines that follow
enum Command {
    // Check a table against a policy - Purpose: The gate
    #[command(name = "check")]
    // Declare the check command - Purpose: The gate and its four locations
    Check {
        // The table - Purpose: CSV with a header line
        #[arg(long)]
        // Set the field input - Purpose: The table location
        input: String,
        // The protected list - Purpose: JSON
        #[arg(long)]
        // Set the field protected - Purpose: The protected list location
        protected: String,
        // The policy - Purpose: JSON
        #[arg(long)]
        // Set the field policy - Purpose: The policy location
        policy: String,
        // The report - Purpose: JSON written here
        #[arg(long)]
        // Set the field output - Purpose: Where the report goes
        output: String,
    },
    // Print the strongest ties - Purpose: Look before writing a policy
    #[command(name = "rank")]
    // Declare the rank command - Purpose: The table, the list, an optional policy and a count
    Rank {
        // The table - Purpose: CSV
        #[arg(long)]
        // Set the field input - Purpose: The table location
        input: String,
        // The protected list - Purpose: JSON
        #[arg(long)]
        // Set the field protected - Purpose: The protected list location
        protected: String,
        // An optional policy - Purpose: Same settings as the gate
        #[arg(long)]
        // Set the field policy - Purpose: The policy location
        policy: Option<String>,
        // How many lines - Purpose: Default twenty
        #[arg(long, default_value_t = 20)]
        // Set the field top - Purpose: How many lines to print
        top: usize,
    },
    // Print the data fingerprint - Purpose: Compare with a report
    #[command(name = "hash")]
    // Declare the hash command - Purpose: One location
    Hash {
        // The table - Purpose: Any bytes
        #[arg(long)]
        // Set the field input - Purpose: The table location
        input: String,
    },
    // Show one feature of a report - Purpose: Read a result
    #[command(name = "explain")]
    // Declare the explain command - Purpose: A report and a column name
    Explain {
        // The report - Purpose: Written by check
        #[arg(long)]
        // Set the field report - Purpose: The report location
        report: String,
        // The column name - Purpose: Which feature
        #[arg(long)]
        // Set the field feature - Purpose: The column to explain
        feature: String,
    },
}

// Define a function called command_line_print with a writer and text - Purpose: A closed pipe is a failure, not a crash
fn command_line_print(out: &mut dyn Write, text: &str) -> Result<(), ToolError> {
    // Write the text - Purpose: Report a failed write
    out.write_all(text.as_bytes()).map_err(|_| ToolError::input("cannot write to standard output"))
}

// Define a function called command_line_scan with storage, two or three locations and limits - Purpose: Read the inputs and run the gate
fn command_line_scan(storage: &dyn Storage, input: &str, protected: &str, policy: Option<&str>) -> Result<Report, ToolError> {
    // Name the table limits - Purpose: Used for reading and parsing
    let limits = TableLimits::default();
    // Read the table - Purpose: First input
    let table_bytes = storage.location_read(input, limits.bytes)?;
    // Read the protected list - Purpose: Second input
    let protected_bytes = storage.location_read(protected, CONFIGURATION_LIMIT)?;
    // Read the policy, or use an open one for ranking - Purpose: Rank judges nothing
    let policy_bytes = match policy {
        // A given policy - Purpose: Read it
        Some(location) => storage.location_read(location, CONFIGURATION_LIMIT)?,
        // No policy - Purpose: Default settings
        None => br#"{"schema_version":"1.0","maximum_association":1}"#.to_vec(),
    };
    // Check the protected list - Purpose: Schema errors first
    let protected_file = configuration_parse_protected(&protected_bytes)?;
    // Check the policy - Purpose: Schema errors first
    let policy_file = configuration_parse_policy(&policy_bytes)?;
    // Parse the table - Purpose: Into columns
    let table = table_reader_read(&table_bytes, &limits)?;
    // Score every pair - Purpose: The gate
    let scan = gate_scan(&table, &protected_file, &policy_file)?;
    // Hash the three inputs - Purpose: Tie the report to them
    let hashes = [report_hash(&table_bytes), report_hash(&protected_bytes), report_hash(&policy_bytes)];
    // Return the report - Purpose: Everything about this run
    Ok(report_build(hashes, table.row_count, table.names.len(), protected_file, policy_file, scan))
}

// Define a function called command_line_execute with a command, storage and output - Purpose: Run one command and give its exit code
fn command_line_execute(command: Command, storage: &dyn Storage, out: &mut dyn Write) -> Result<i32, ToolError> {
    // Conditional block: choose the command - Purpose: One arm each
    match command {
        // The gate - Purpose: Write the report and answer with the code
        Command::Check { input, protected, policy, output } => {
            // Conditional block: the output is an input - Purpose: Never destroy data
            if [&input, &protected, &policy].iter().any(|source| location_same(source, &output)) { return Err(ToolError::configuration("the output must not be one of the inputs")); }
            // Run the scan - Purpose: Reads and scores
            let report = command_line_scan(storage, &input, &protected, Some(&policy))?;
            // Turn the report into text - Purpose: Pretty JSON with a final newline
            let mut text = serde_json::to_string_pretty(&report).map_err(|_| ToolError::internal("the report could not be written as JSON"))?;
            // Add the newline - Purpose: A clean text file
            text.push('\n');
            // Save it - Purpose: For reviewers
            storage.location_write(&output, text.as_bytes())?;
            // Print the summary - Purpose: For the job log
            command_line_print(out, &report_summary(&report))?;
            // Return the gate answer - Purpose: One on any finding
            Ok(i32::from(report.verdict != "pass"))
        }
        // The ranking - Purpose: Information only
        Command::Rank { input, protected, policy, top } => {
            // Run the scan - Purpose: Same arithmetic as the gate
            let report = command_line_scan(storage, &input, &protected, policy.as_deref())?;
            // Loop block: the first lines - Purpose: Strongest first
            for a in report.associations.iter().take(top) { command_line_print(out, &format!("{}\n", report_line(a).trim_end_matches(" within_policy")))?; }
            // Add the warning - Purpose: Never claim fairness
            command_line_print(out, &format!("note: {}\nnote: {}\n", LIMITATIONS[0], LIMITATIONS[1]))?;
            // Return success - Purpose: Ranking does not judge
            Ok(0)
        }
        // The fingerprint - Purpose: One line
        Command::Hash { input } => {
            // Read the table - Purpose: Exact bytes
            let bytes = storage.location_read(&input, TableLimits::default().bytes)?;
            // Print the hash - Purpose: Compare with a report
            command_line_print(out, &format!("{}\n", report_hash(&bytes)))?;
            // Return success - Purpose: Done
            Ok(0)
        }
        // The explanation - Purpose: One feature
        Command::Explain { report, feature } => {
            // Read the report - Purpose: Written earlier
            let bytes = storage.location_read(&report, REPORT_LIMIT)?;
            // Parse it strictly - Purpose: Refuse other files
            let report: Report = strict_json_parse(&bytes, "the report")?;
            // Select the pairs of the feature - Purpose: What was asked
            let pairs: Vec<_> = report.associations.iter().filter(|a| a.feature == feature).collect();
            // Start the text - Purpose: Name the data the report describes
            let mut text = format!("table: {}\n", report.table_sha256);
            // Conditional block: the feature was not scanned - Purpose: Say why when known
            if pairs.is_empty() {
                // Conditional block: excluded or protected - Purpose: These are known names
                if let Some(e) = report.excluded_columns.iter().find(|e| e.column == feature) { text += &format!("{feature} was excluded: {}\n", e.reason); }
                // A protected column - Purpose: It is not a feature
                else if report.protected_columns.contains(&feature) { text += &format!("{feature} is a protected column\n"); }
                // Unknown name - Purpose: A mistake by the caller
                else { return Err(ToolError::configuration("the report has no column of that name")); }
            }
            // Loop block: each pair - Purpose: Score and context
            for a in pairs {
                // Add the line - Purpose: Score and status
                text += &format!("{}\n  maximum: {}, view: {}, rows_used: {}, rows_missing_protected: {}\n", report_line(a), report.settings.maximum_association, a.view.as_deref().unwrap_or("none"), a.rows_used, a.rows_missing_protected);
                // Conditional block: an exception reason - Purpose: Show why it was allowed
                if let Some(reason) = &a.reason { text += &format!("  reason: {reason}\n"); }
            }
            // Loop block: the limitations - Purpose: Never claim fairness
            for limit in &report.limitations { text += &format!("note: {limit}\n"); }
            // Print it - Purpose: For the reader
            command_line_print(out, &text)?;
            // Return success - Purpose: Done
            Ok(0)
        }
    }
}

// Define a function called command_line_run with arguments, storage and two writers - Purpose: The whole program, testable without a process
pub fn command_line_run(arguments: &[String], storage: &dyn Storage, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // Conditional block: parse the arguments - Purpose: Help and version succeed, mistakes exit two
    let parsed = match Arguments::try_parse_from(arguments) {
        // Understood - Purpose: Continue
        Ok(parsed) => parsed,
        // Not understood, or help - Purpose: Print the parser text
        Err(error) => {
            // Choose the stream and code - Purpose: Help goes to standard output
            let (stream, code): (&mut dyn Write, i32) = if error.use_stderr() { (err, 2) } else { (out, 0) };
            // Print the text - Purpose: A failed print changes nothing
            let _ = stream.write_all(error.to_string().as_bytes());
            // Return the code - Purpose: Done
            return code;
        }
    };
    // Conditional block: run the command - Purpose: Turn errors into codes
    match command_line_execute(parsed.command, storage, out) {
        // Success or finding - Purpose: Its code
        Ok(code) => code,
        // Failure - Purpose: Message and code
        Err(error) => {
            // Print the message - Purpose: It holds no cell value
            let _ = writeln!(err, "error: {}", error.message);
            // Return the code - Purpose: Two, three or four
            error.exit_code()
        }
    }
}
