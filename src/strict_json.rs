// Import the serde traits - Purpose: Walk a whole document without keeping its values
use serde::de::{Deserialize, DeserializeOwned, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the set type - Purpose: Remember the keys of one object
use std::collections::BTreeSet;
// Import the formatting type - Purpose: Describe what the visitor expects
use std::fmt;
// Import the error type - Purpose: Report schema errors
use crate::error_model::ToolError;

// Name the start of the repeat message - Purpose: Tell a repeated key from other problems
const REPEATED: &str = "repeated object key";

// Define the structure called Walk - Purpose: A value read and thrown away while objects are checked
struct Walk;

// Implement reading for the walk - Purpose: Let serde drive through nested items
impl<'de> Deserialize<'de> for Walk {
    // Define deserialize - Purpose: Visit whatever comes next
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Walk, D::Error> {
        // Visit any item - Purpose: The visitor handles each kind
        deserializer.deserialize_any(Walk)
    }
}

// Implement the visitor - Purpose: Check every object for repeated keys
impl<'de> Visitor<'de> for Walk {
    // Name the produced type - Purpose: Required by the trait
    type Value = Walk;
    // Define expecting - Purpose: Required by the trait
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        // Write the description - Purpose: Any item is accepted
        formatter.write_str("any item")
    }
    // Accept a true or false item - Purpose: Nothing to check
    fn visit_bool<E>(self, _value: bool) -> Result<Walk, E> { Ok(Walk) }
    // Accept a whole number - Purpose: Nothing to check
    fn visit_i64<E>(self, _value: i64) -> Result<Walk, E> { Ok(Walk) }
    // Accept a positive whole number - Purpose: Nothing to check
    fn visit_u64<E>(self, _value: u64) -> Result<Walk, E> { Ok(Walk) }
    // Accept a fraction - Purpose: Nothing to check
    fn visit_f64<E>(self, _value: f64) -> Result<Walk, E> { Ok(Walk) }
    // Accept text - Purpose: Nothing to check
    fn visit_str<E>(self, _value: &str) -> Result<Walk, E> { Ok(Walk) }
    // Accept null - Purpose: Nothing to check
    fn visit_unit<E>(self) -> Result<Walk, E> { Ok(Walk) }
    // Define list visiting - Purpose: Check the objects inside
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Walk, A::Error> {
        // Loop block: read every item - Purpose: Walk deeper
        while items.next_element::<Walk>()?.is_some() {}
        // Return - Purpose: The list was clean
        Ok(Walk)
    }
    // Define object visiting - Purpose: Refuse a second use of a key
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Walk, A::Error> {
        // Start the set - Purpose: Keys of this object only
        let mut seen = BTreeSet::new();
        // Loop block: read every entry - Purpose: Check each key
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: the key was seen - Purpose: A repeat hides one of two meanings
            if !seen.insert(key) {
                // Return the refusal - Purpose: The key is not echoed
                return Err(A::Error::custom(REPEATED));
            }
            // Walk the value - Purpose: Check nested objects
            entries.next_value::<Walk>()?;
        }
        // Return - Purpose: The object was clean
        Ok(Walk)
    }
}

// Define a function called strict_json_parse with bytes and a document name - Purpose: Refuse repeated keys, then parse, without echoing content
pub fn strict_json_parse<T: DeserializeOwned>(bytes: &[u8], name: &str) -> Result<T, ToolError> {
    // Describe a failure by place only - Purpose: A wrong file may hold personal data
    let refuse = |error: serde_json::Error| {
        // Pick the reason - Purpose: A repeated key is named as such
        let reason = if error.to_string().starts_with(REPEATED) { "has a repeated object key" } else { "is not the expected JSON" };
        // Build the error - Purpose: Line and column help the user find it
        ToolError::configuration(&format!("{name} {reason} at line {} column {}", error.line(), error.column()))
    };
    // Walk for repeated keys - Purpose: The plain parser keeps the last value silently
    serde_json::from_slice::<Walk>(bytes).map_err(refuse)?;
    // Parse into the expected record - Purpose: Unknown members are refused by the record
    serde_json::from_slice(bytes).map_err(refuse)
}
