// Build these tests only with cloud support - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Bring in the shared helpers - Purpose: Synthetic data
mod common;
// Import the helpers - Purpose: Use them by short names
use common::*;
// Import the adapter - Purpose: The code under test
use proxy_feature_scan::cloud_storage::*;
// Import the error type - Purpose: The factory returns it
use proxy_feature_scan::error_model::ToolError;
// Import the storage seam - Purpose: Read and write
use proxy_feature_scan::location::Storage;
// Import the command runner - Purpose: A whole run across the seam
use proxy_feature_scan::command_line::command_line_run;
// Import the in memory store - Purpose: A fake platform
use object_store::{ObjectStore, memory::InMemory};
// Import shared ownership and interior mutability - Purpose: Record what was opened
use std::{cell::RefCell, sync::Arc};

// Define the structure called Fake - Purpose: Hand out one memory store and record the containers
struct Fake {
    // Field holding the store - Purpose: Shared by every open
    store: Arc<InMemory>,
    // Field holding the opened containers - Purpose: Asserted afterwards
    opened: RefCell<Vec<String>>,
}

// Implement the factory - Purpose: Replace the real platform
impl CloudStoreFactory for &Fake {
    // Define opening - Purpose: Record and hand out the memory store
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Result<Arc<dyn ObjectStore>, ToolError> {
        // Record the container - Purpose: Check the address was split correctly
        self.opened.borrow_mut().push(format!("{} {} {}", location.scheme, location.container, location.path));
        // Return the store - Purpose: Use it
        Ok(self.store.clone())
    }
}

// Mark a test - Purpose: A whole check can read and write cloud addresses
#[test]
// Define the test called check_runs_entirely_over_cloud_addresses - Purpose: Check that check runs entirely over cloud addresses
fn check_runs_entirely_over_cloud_addresses() {
    // Make the fake - Purpose: Empty store
    let fake = Fake { store: Arc::new(InMemory::new()), opened: RefCell::default() };
    // Make the adapter - Purpose: Over the fake
    let storage = CloudStorage(&fake);
    // Loop block: seed the inputs - Purpose: Through the adapter itself
    for (name, text) in [("table.csv", synthetic_table(200)), ("protected.json", PROTECTED.to_string()), ("policy.json", POLICY.to_string())] {
        // Write one - Purpose: Seed
        storage.location_write(&format!("s3://bucket/in/{name}"), text.as_bytes()).unwrap();
    }
    // Build the arguments - Purpose: Cloud addresses everywhere
    let arguments: Vec<String> = ["x", "check", "--input", "s3://bucket/in/table.csv", "--protected", "s3://bucket/in/protected.json", "--policy", "s3://bucket/in/policy.json", "--output", "s3://bucket/out/report.json"].map(String::from).to_vec();
    // Assert the finding - Purpose: Same answer as local
    assert_eq!(command_line_run(&arguments, &storage, &mut Vec::new(), &mut Vec::new()), 1);
    // Assert the report landed - Purpose: Read it back
    assert!(String::from_utf8(storage.location_read("s3://bucket/out/report.json", 1 << 20).unwrap()).unwrap().contains("postal_code"));
    // Assert the address split - Purpose: Container and path
    assert!(fake.opened.borrow().contains(&"s3 bucket out/report.json".to_string()));
}

// Mark a test - Purpose: Oversize and missing objects are unreadable
#[test]
// Define the test called oversize_and_missing_objects_exit_three - Purpose: Check that oversize and missing objects exit three
fn oversize_and_missing_objects_exit_three() {
    // Make the fake - Purpose: Empty store
    let fake = Fake { store: Arc::new(InMemory::new()), opened: RefCell::default() };
    // Make the adapter - Purpose: Over the fake
    let storage = CloudStorage(&fake);
    // Seed ten bytes - Purpose: Over a limit of five
    storage.location_write("gs://bucket/a", b"0123456789").unwrap();
    // Assert both refusals - Purpose: Code three
    assert!(storage.location_read("gs://bucket/a", 5).unwrap_err().exit_code() == 3 && storage.location_read("gs://bucket/none", 5).unwrap_err().exit_code() == 3);
}

// Mark a test - Purpose: Addresses are parsed or refused
#[test]
// Define the test called addresses_are_parsed_strictly - Purpose: Check that addresses are parsed strictly
fn addresses_are_parsed_strictly() {
    // Parse the long Azure form - Purpose: Container and account
    let azure = cloud_storage_parse("abfss://box@account.dfs.core.windows.net/a/b.csv").unwrap();
    // Assert the parts - Purpose: All four
    assert!(azure.container == "box" && azure.account.as_deref() == Some("account") && azure.path == "a/b.csv" && azure.scheme == "abfss");
    // Loop block: bad addresses - Purpose: Never guess
    for bad in ["ftp://a/b", "s3://bucket", "s3://bucket/", "s3:///a", "gs://bucket/a/../b", "gs://bucket//a", "abfss://box@other.example/a"] {
        // Assert refusal - Purpose: Unreadable location
        assert_eq!(cloud_storage_parse(bad).err().map(|e| e.exit_code()), Some(3), "{bad}");
    }
}
