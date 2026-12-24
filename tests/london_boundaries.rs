// Bring in the shared helpers - Purpose: Synthetic data
mod common;
// Import the helpers - Purpose: Use them by short names
use common::*;
// Import the command runner - Purpose: Drive it with a fake storage
use proxy_feature_scan::command_line::command_line_run;
// Import the error type - Purpose: The fake returns it
use proxy_feature_scan::error_model::ToolError;
// Import the storage seam - Purpose: The boundary being faked
use proxy_feature_scan::location::Storage;
// Import interior mutability - Purpose: Record calls
use std::cell::RefCell;

// Define the structure called FakeStorage - Purpose: Record every conversation across the boundary
struct FakeStorage {
    // Field holding the calls - Purpose: Asserted afterwards
    calls: RefCell<Vec<String>>,
    // Field holding the table text - Purpose: What a read of the table returns
    table: Option<String>,
}

// Implement the seam - Purpose: Answer from memory
impl Storage for FakeStorage {
    // Define reading - Purpose: Record and answer
    fn location_read(&self, location: &str, _limit: u64) -> Result<Vec<u8>, ToolError> {
        // Record the call - Purpose: Order matters
        self.calls.borrow_mut().push(format!("read {location}"));
        // Conditional block: choose the content - Purpose: By name
        match location {
            // The table may be absent - Purpose: Simulate an unreadable input
            "mem:table" => self.table.clone().map(String::into_bytes).ok_or_else(|| ToolError::input("cannot read")),
            // The protected list - Purpose: Fixed text
            "mem:protected" => Ok(PROTECTED.into()),
            // The policy - Purpose: Fixed text
            _ => Ok(POLICY.into()),
        }
    }
    // Define writing - Purpose: Record only
    fn location_write(&self, location: &str, _bytes: &[u8]) -> Result<(), ToolError> {
        // Record the call - Purpose: Asserted afterwards
        self.calls.borrow_mut().push(format!("write {location}"));
        // Return success - Purpose: The fake never fails a write
        Ok(())
    }
}

// Define a function called drive with a storage and an output - Purpose: Run check against the fake
fn drive(storage: &FakeStorage, output: &str) -> i32 {
    // Build the arguments - Purpose: The documented command
    let arguments: Vec<String> = ["proxy_feature_scan", "check", "--input", "mem:table", "--protected", "mem:protected", "--policy", "mem:policy", "--output", output].iter().map(|s| s.to_string()).collect();
    // Run and return the code - Purpose: Ignore the text
    command_line_run(&arguments, storage, &mut Vec::new(), &mut Vec::new())
}

// Mark a test - Purpose: A finding still writes the report once, after the reads
#[test]
// Define the test called check_reads_three_inputs_then_writes_once - Purpose: Check that check reads three inputs then writes once
fn check_reads_three_inputs_then_writes_once() {
    // Make the fake - Purpose: With a table
    let fake = FakeStorage { calls: RefCell::default(), table: Some(synthetic_table(200)) };
    // Assert the finding - Purpose: Planted proxy
    assert_eq!(drive(&fake, "mem:report"), 1);
    // Assert the conversation - Purpose: Exactly these calls
    assert_eq!(*fake.calls.borrow(), ["read mem:table", "read mem:protected", "read mem:policy", "write mem:report"]);
}

// Mark a test - Purpose: Nothing is written when an input cannot be read
#[test]
// Define the test called unreadable_input_writes_nothing - Purpose: Check that unreadable input writes nothing
fn unreadable_input_writes_nothing() {
    // Make the fake - Purpose: Without a table
    let fake = FakeStorage { calls: RefCell::default(), table: None };
    // Assert the code - Purpose: Unreadable
    assert_eq!(drive(&fake, "mem:report"), 3);
    // Assert no write - Purpose: No partial result
    assert!(fake.calls.borrow().iter().all(|c| !c.starts_with("write")));
}

// Mark a test - Purpose: The overwrite guard acts before any read
#[test]
// Define the test called overwrite_is_refused_before_reading - Purpose: Check that overwrite is refused before reading
fn overwrite_is_refused_before_reading() {
    // Make the fake - Purpose: With a table
    let fake = FakeStorage { calls: RefCell::default(), table: Some(synthetic_table(200)) };
    // Assert the code - Purpose: Configuration error
    assert_eq!(drive(&fake, "mem:table"), 2);
    // Assert silence at the boundary - Purpose: Nothing was touched
    assert!(fake.calls.borrow().is_empty());
}
