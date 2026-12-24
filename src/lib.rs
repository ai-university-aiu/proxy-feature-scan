// Declare the measures - Purpose: The arithmetic
pub mod association;
// Declare the cloud adapter only when asked for - Purpose: The default build is local only
#[cfg(feature = "cloud_storage")]
// Declare the cloud adapter - Purpose: Reach the three clouds
pub mod cloud_storage;
// Declare the column grouping - Purpose: Views of columns
pub mod column_encoding;
// Declare the command line - Purpose: The four commands
pub mod command_line;
// Declare the configuration reading - Purpose: Protected list and policy
pub mod configuration;
// Declare the errors - Purpose: Exit codes
pub mod error_model;
// Declare the gate - Purpose: Scores every pair
pub mod gate;
// Declare the locations - Purpose: Input and output
pub mod location;
// Declare the report - Purpose: The written result
pub mod report;
// Declare strict JSON reading - Purpose: Refuse repeated keys
pub mod strict_json;
// Declare the table reader - Purpose: CSV
pub mod table_reader;
