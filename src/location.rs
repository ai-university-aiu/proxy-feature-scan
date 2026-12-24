// Import the file types - Purpose: Local reading and writing
use std::io::{Read, Write};
// Import the error type - Purpose: Location failures
use crate::error_model::ToolError;

// Define the trait called Storage - Purpose: The seam to the outside world, faked in tests
pub trait Storage {
    // Declare reading with a size limit - Purpose: Whole input as bytes
    fn location_read(&self, location: &str, limit: u64) -> Result<Vec<u8>, ToolError>;
    // Declare writing - Purpose: Whole output as bytes
    fn location_write(&self, location: &str, bytes: &[u8]) -> Result<(), ToolError>;
}

// Define a function called location_is_cloud with a location - Purpose: Tell cloud addresses from local paths
pub fn location_is_cloud(location: &str) -> bool {
    // Return whether it has a scheme - Purpose: Any scheme is not a local path
    location.contains("://")
}

// Define a function called location_same with two locations - Purpose: Detect writing over an input
pub fn location_same(first: &str, second: &str) -> bool {
    // Conditional block: equal text - Purpose: The simple case
    if first == second { return true; }
    // Compare resolved local files - Purpose: Two spellings of one file
    matches!((std::fs::canonicalize(first), std::fs::canonicalize(second)), (Ok(a), Ok(b)) if a == b)
}

// Define the structure called DefaultStorage - Purpose: Local files, and clouds when built in
pub struct DefaultStorage;

// Implement the seam for real storage - Purpose: Choose local or cloud by the address
impl Storage for DefaultStorage {
    // Define reading - Purpose: Refuse anything over the limit
    fn location_read(&self, location: &str, limit: u64) -> Result<Vec<u8>, ToolError> {
        // Conditional block: a cloud address - Purpose: Handled by the adapter
        if location_is_cloud(location) { return location_cloud_read(location, limit); }
        // Name the failure - Purpose: The path is safe to print
        let failed = || ToolError::input(&format!("cannot read {location}"));
        // Open the file - Purpose: Must exist
        let file = std::fs::File::open(location).map_err(|_| failed())?;
        // Conditional block: not a regular file - Purpose: Pipes and devices could never end
        if !file.metadata().map_err(|_| failed())?.is_file() { return Err(failed()); }
        // Start the buffer - Purpose: Filled below
        let mut bytes = Vec::new();
        // Read one byte past the limit at most - Purpose: Detect an oversize file
        file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| failed())?;
        // Conditional block: over the limit - Purpose: Refuse it
        if bytes.len() as u64 > limit { return Err(ToolError::input(&format!("{location} is over the size limit of {limit} bytes"))); }
        // Return the bytes - Purpose: Done
        Ok(bytes)
    }
    // Define writing - Purpose: Never leave half a file
    fn location_write(&self, location: &str, bytes: &[u8]) -> Result<(), ToolError> {
        // Conditional block: a cloud address - Purpose: Handled by the adapter
        if location_is_cloud(location) { return location_cloud_write(location, bytes); }
        // Name the failure - Purpose: The path is safe to print
        let failed = || ToolError::input(&format!("cannot write {location}"));
        // Name a temporary neighbour - Purpose: Same folder so the rename is one step
        let temporary = format!("{location}.{}.temporary", std::process::id());
        // Create it only if absent - Purpose: Never follow a planted link
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|_| failed())?;
        // Write and move into place - Purpose: Readers see old or new, never half
        let done = file.write_all(bytes).and_then(|()| std::fs::rename(&temporary, location));
        // Conditional block: failure - Purpose: Remove the leftover
        if done.is_err() { let _ = std::fs::remove_file(&temporary); }
        // Return the result - Purpose: Report a failure
        done.map_err(|_| failed())
    }
}

// Apply the attribute below to the next item - Purpose: Only in builds with cloud support
#[cfg(feature = "cloud_storage")]
// Define cloud reading - Purpose: Delegate to the adapter with the real environment
fn location_cloud_read(location: &str, limit: u64) -> Result<Vec<u8>, ToolError> {
    // Call the adapter - Purpose: Standard credential search
    crate::cloud_storage::CloudStorage(crate::cloud_storage::EnvironmentStoreFactory).location_read(location, limit)
}

// Apply the attribute below to the next item - Purpose: Only in builds with cloud support
#[cfg(feature = "cloud_storage")]
// Define cloud writing - Purpose: Delegate to the adapter with the real environment
fn location_cloud_write(location: &str, bytes: &[u8]) -> Result<(), ToolError> {
    // Call the adapter - Purpose: Standard credential search
    crate::cloud_storage::CloudStorage(crate::cloud_storage::EnvironmentStoreFactory).location_write(location, bytes)
}

// Apply the attribute below to the next item - Purpose: The default build
#[cfg(not(feature = "cloud_storage"))]
// Define the refusal for reading - Purpose: Say plainly what is missing
fn location_cloud_read(location: &str, _limit: u64) -> Result<Vec<u8>, ToolError> {
    // Return the refusal - Purpose: Unreadable location
    Err(ToolError::input(&format!("{location} needs a build with the feature cloud_storage")))
}

// Apply the attribute below to the next item - Purpose: The default build
#[cfg(not(feature = "cloud_storage"))]
// Define the refusal for writing - Purpose: Say plainly what is missing
fn location_cloud_write(location: &str, _bytes: &[u8]) -> Result<(), ToolError> {
    // Return the refusal - Purpose: Unreachable location
    Err(ToolError::input(&format!("{location} needs a build with the feature cloud_storage")))
}
