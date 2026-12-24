// Define the error kinds - Purpose: Each kind has its own exit code
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called ErrorKind - Purpose: Separate the three ways a command can fail
pub enum ErrorKind {
    // Name a bad setting or document - Purpose: Exit code two
    Configuration,
    // Name an input that cannot be read or parsed - Purpose: Exit code three
    Unreadable,
    // Name a fault inside the tool - Purpose: Exit code four
    Internal,
}

// Make errors printable for tests - Purpose: Failed assertions show the message
#[derive(Debug, Clone)]
// Define the record called ToolError - Purpose: Carry a kind and a message to the command line
pub struct ToolError {
    // Hold the kind - Purpose: Choose the exit code
    pub kind: ErrorKind,
    // Hold the message - Purpose: Tell the user what to fix
    pub message: String,
}

// Name the result type - Purpose: Keep signatures short
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_configuration with a message - Purpose: Build a configuration or schema error
pub fn error_model_configuration(message: impl Into<String>) -> ToolError {
    // Build the error - Purpose: Exit code two
    ToolError { kind: ErrorKind::Configuration, message: message.into() }
}

// Define a function called error_model_unreadable with a message - Purpose: Build an unreadable input error
pub fn error_model_unreadable(message: impl Into<String>) -> ToolError {
    // Build the error - Purpose: Exit code three
    ToolError { kind: ErrorKind::Unreadable, message: message.into() }
}

// Define a function called error_model_internal with a message - Purpose: Build an internal error
pub fn error_model_internal(message: impl Into<String>) -> ToolError {
    // Build the error - Purpose: Exit code four
    ToolError { kind: ErrorKind::Internal, message: message.into() }
}

// Define a function called error_model_exit_code with a kind - Purpose: Map each kind to its published exit code
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by the kind - Purpose: The codes are part of the interface
    match kind {
        // Map a configuration error - Purpose: Exit code two
        ErrorKind::Configuration => 2,
        // Map an unreadable input - Purpose: Exit code three
        ErrorKind::Unreadable => 3,
        // Map an internal fault - Purpose: Exit code four
        ErrorKind::Internal => 4,
    }
}
