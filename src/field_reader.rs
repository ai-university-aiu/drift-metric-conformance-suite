// Import the error helper - Purpose: Every fault here is a schema error
use crate::error_model::{error_model_configuration, Outcome, ToolError};
// Import the value types - Purpose: Read checked JSON values
use serde_json::{Map, Value};

// Define the record called FieldReader - Purpose: Read one object field by field and remember where it sits
pub struct FieldReader {
    // Hold the remaining fields - Purpose: Whatever is left at the end is unknown
    fields: Map<String, Value>,
    // Hold the place name - Purpose: Messages name the full field path
    place: String,
}

// Define a function called field_reader_open with a value and a place - Purpose: Require an object
pub fn field_reader_open(value: Value, place: &str) -> Outcome<FieldReader> {
    // Choose by the kind of value - Purpose: Only objects have fields
    match value {
        // Accept an object - Purpose: Start reading it
        Value::Object(fields) => Ok(FieldReader { fields, place: place.to_string() }),
        // Refuse anything else - Purpose: Name the place
        _ => Err(error_model_configuration(format!("{place} must be an object"))),
    }
}

// Define the reading operations - Purpose: One method for each kind of field
impl FieldReader {
    // Define a function called field_reader_path with a name - Purpose: Spell the full path of a field
    pub fn field_reader_path(&self, name: &str) -> String {
        // Join place and name - Purpose: Messages point at one field
        format!("{}.{name}", self.place)
    }

    // Define a function called field_reader_fault with a name and a problem - Purpose: Build a schema error for one field
    pub fn field_reader_fault(&self, name: &str, problem: &str) -> ToolError {
        // Build the message - Purpose: Path first, then the problem
        error_model_configuration(format!("{} {problem}", self.field_reader_path(name)))
    }

    // Define a function called field_reader_optional with a name - Purpose: Take a field that may be absent
    pub fn field_reader_optional(&mut self, name: &str) -> Option<Value> {
        // Remove and return it - Purpose: A taken field is a known field
        self.fields.remove(name)
    }

    // Define a function called field_reader_required with a name - Purpose: Take a field that must exist
    pub fn field_reader_required(&mut self, name: &str) -> Outcome<Value> {
        // Take it or fail - Purpose: Name the missing field
        self.field_reader_optional(name).ok_or_else(|| self.field_reader_fault(name, "is missing"))
    }

    // Define a function called field_reader_text with a name - Purpose: Take a required text without control characters
    pub fn field_reader_text(&mut self, name: &str) -> Outcome<String> {
        // Take the value - Purpose: It must exist
        let value = self.field_reader_required(name)?;
        // Check it is clean text - Purpose: Control characters could forge report lines
        field_reader_clean_text(value, &self.field_reader_path(name))
    }

    // Define a function called field_reader_optional_text with a name - Purpose: Take a text that may be absent
    pub fn field_reader_optional_text(&mut self, name: &str) -> Outcome<Option<String>> {
        // Read it when present - Purpose: Same checks as a required text
        self.field_reader_optional(name).map(|value| field_reader_clean_text(value, &self.field_reader_path(name))).transpose()
    }

    // Define a function called field_reader_number with a name - Purpose: Take a required number
    pub fn field_reader_number(&mut self, name: &str) -> Outcome<f64> {
        // Take the value - Purpose: It must exist
        let value = self.field_reader_required(name)?;
        // Convert it - Purpose: Text or lists are refused
        value.as_f64().ok_or_else(|| self.field_reader_fault(name, "must be a number"))
    }

    // Define a function called field_reader_list with a name - Purpose: Take a required list
    pub fn field_reader_list(&mut self, name: &str) -> Outcome<Vec<Value>> {
        // Choose by the kind of value - Purpose: Only lists are accepted
        match self.field_reader_required(name)? {
            // Accept a list - Purpose: Hand over its items
            Value::Array(items) => Ok(items),
            // Refuse anything else - Purpose: Name the field
            _ => Err(self.field_reader_fault(name, "must be a list")),
        }
    }

    // Define a function called field_reader_numbers with a name - Purpose: Take a required list of numbers
    pub fn field_reader_numbers(&mut self, name: &str) -> Outcome<Vec<f64>> {
        // Take the list - Purpose: It must exist
        let items = self.field_reader_list(name)?;
        // Convert every item - Purpose: One bad item refuses the file
        items.iter().map(|item| item.as_f64().ok_or_else(|| self.field_reader_fault(name, "must hold only numbers"))).collect()
    }

    // Define a function called field_reader_finish - Purpose: Refuse fields nobody asked for
    pub fn field_reader_finish(self) -> Outcome<()> {
        // Conditional block: if a field is left, then refuse it - Purpose: A misspelled setting must not be ignored
        if let Some(name) = self.fields.keys().next() {
            // Return the refusal - Purpose: Name the unknown field
            return Err(self.field_reader_fault(&name.escape_default().to_string(), "is not a known field"));
        }
        // Return success - Purpose: Nothing was left over
        Ok(())
    }
}

// Define a function called field_reader_clean_text with a value and a path - Purpose: Require text that is not empty and holds no control characters
pub fn field_reader_clean_text(value: Value, path: &str) -> Outcome<String> {
    // Choose by the value - Purpose: Only good text passes
    match value {
        // Accept clean text - Purpose: It is safe to print
        Value::String(text) if !text.is_empty() && !text.chars().any(char::is_control) => Ok(text),
        // Refuse anything else - Purpose: Name the field
        _ => Err(error_model_configuration(format!("{path} must be a text that is not empty and has no control characters"))),
    }
}
