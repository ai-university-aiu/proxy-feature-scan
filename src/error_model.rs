// Define the enumeration called ErrorKind - Purpose: Name the three failure families and their exit codes
#[derive(Debug, Clone, Copy, PartialEq)]
// Define the enumeration called ErrorKind - Purpose: Name the record used by the lines that follow
pub enum ErrorKind {
    // A configuration or schema mistake - Purpose: Exit code two
    Configuration,
    // An input or location that cannot be read or written - Purpose: Exit code three
    Input,
    // A fault inside the program - Purpose: Exit code four
    Internal,
}

// Define the structure called ToolError - Purpose: One error type that never holds a cell value
#[derive(Debug)]
// Define the structure called ToolError - Purpose: Name the record used by the lines that follow
pub struct ToolError {
    // Field holding the family - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // Field holding the message - Purpose: Told to the user
    pub message: String,
}

// Implement the constructors - Purpose: Shorten error creation elsewhere
impl ToolError {
    // Define a function called configuration with a message - Purpose: Make an exit code two error
    pub fn configuration(message: &str) -> Self {
        // Return the error - Purpose: Family and text
        Self { kind: ErrorKind::Configuration, message: message.to_string() }
    }
    // Define a function called input with a message - Purpose: Make an exit code three error
    pub fn input(message: &str) -> Self {
        // Return the error - Purpose: Family and text
        Self { kind: ErrorKind::Input, message: message.to_string() }
    }
    // Define a function called internal with a message - Purpose: Make an exit code four error
    pub fn internal(message: &str) -> Self {
        // Return the error - Purpose: Family and text
        Self { kind: ErrorKind::Internal, message: message.to_string() }
    }
    // Define a function called exit_code - Purpose: Map the family to the documented number
    pub fn exit_code(&self) -> i32 {
        // Conditional block: choose by family - Purpose: The documented mapping
        match self.kind {
            // Configuration and schema - Purpose: Two
            ErrorKind::Configuration => 2,
            // Unreadable input - Purpose: Three
            ErrorKind::Input => 3,
            // Internal fault - Purpose: Four
            ErrorKind::Internal => 4,
        }
    }
}
