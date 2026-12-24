// Import the name tables - Purpose: Declared settings use the same names
use crate::convention::{convention_lookup, CONVENTION_BASE_NAMES, CONVENTION_ORDER_NAMES, CONVENTION_SMOOTHING_NAMES};
// Import the error helpers - Purpose: Separate unparsable files from bad content
use crate::error_model::{error_model_configuration, error_model_unreadable, Outcome};
// Import the field reader - Purpose: Name the faulty field
use crate::field_reader::{field_reader_clean_text, field_reader_open};
// Import the storage trait - Purpose: Read through the one door
use crate::storage_adapter::StorageAdapter;
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json_checking::strict_json_checking_parse;
// Import the value type - Purpose: Walk the document
use serde_json::Value;
// Import the map and set types - Purpose: Sorted results and unique columns
use std::collections::{BTreeMap, BTreeSet};

// Name the convention fields a result may declare - Purpose: Also the optional CSV columns
pub const OUTPUT_FILE_CONVENTION_FIELDS: [&str; 5] = ["logarithm_base", "smoothing_method", "smoothing_value", "argument_order", "bin_edge_rule"];

// Derive an empty default - Purpose: Tests build results simply
#[derive(Debug, Clone, Default)]
// Define the record called ToolResult - Purpose: One number another tool wrote
pub struct ToolResult {
    // Hold the value - Purpose: May be infinity or not a number
    pub value: f64,
    // Hold declared settings by field name - Purpose: Their text form
    pub declared: BTreeMap<String, String>,
}

// Derive an empty default - Purpose: CSV starts with no header facts
#[derive(Debug, Clone, Default)]
// Define the record called ToolOutput - Purpose: One loaded results file
pub struct ToolOutput {
    // Hold the tool name - Purpose: A CSV file states none
    pub tool_name: Option<String>,
    // Hold the tool version - Purpose: A CSV file states none
    pub tool_version: Option<String>,
    // Hold results by vector name - Purpose: Sorted and unique
    pub results: BTreeMap<String, ToolResult>,
}

// Define a function called output_file_check_declared with a field and a text - Purpose: Refuse a declared setting that means nothing
fn output_file_check_declared(field: &str, text: &str) -> Outcome<()> {
    // Test by field - Purpose: Closed sets for names, numbers for amounts
    let good = match field {
        // Check the base name - Purpose: Closed set
        "logarithm_base" => convention_lookup(&CONVENTION_BASE_NAMES, text).is_some(),
        // Check the method name - Purpose: Closed set
        "smoothing_method" => convention_lookup(&CONVENTION_SMOOTHING_NAMES, text).is_some(),
        // Check the amount - Purpose: A finite number of zero or more
        "smoothing_value" => text.parse::<f64>().is_ok_and(|number| number.is_finite() && number >= 0.0),
        // Check the order name - Purpose: Closed set
        "argument_order" => convention_lookup(&CONVENTION_ORDER_NAMES, text).is_some(),
        // Accept any clean rule name - Purpose: Other tools use rules this version does not define
        _ => !text.is_empty() && !text.chars().any(char::is_control),
    };
    // Conditional block: if the text is not acceptable, then refuse - Purpose: Name the field and text
    if !good {
        // Return the refusal - Purpose: A schema error
        return Err(error_model_configuration(format!("declared {field} has the unknown value {text:?}")));
    }
    // Return success - Purpose: The setting is readable
    Ok(())
}

// Define a function called output_file_add with the output, a name and a result - Purpose: Refuse a repeated vector name
fn output_file_add(output: &mut ToolOutput, name: String, result: ToolResult) -> Outcome<()> {
    // Conditional block: if the name is already present, then refuse - Purpose: Two answers for one vector are ambiguous
    if output.results.insert(name.clone(), result).is_some() {
        // Return the refusal - Purpose: Name the repeat
        return Err(error_model_configuration(format!("vector_name {name:?} appears twice in the results")));
    }
    // Return success - Purpose: The result was stored
    Ok(())
}

// Define a function called output_file_json_number with a value - Purpose: Accept a number or one of the three spellings JSON cannot write as numbers
fn output_file_json_number(value: &Value) -> Option<f64> {
    // Choose by kind - Purpose: Numbers, or the three words
    match value {
        // Read a number - Purpose: The usual case
        Value::Number(number) => number.as_f64(),
        // Read a special word - Purpose: Infinity and not a number
        Value::String(text) if ["NaN", "Infinity", "-Infinity"].contains(&text.as_str()) => text.parse().ok(),
        // Refuse anything else - Purpose: Not a number
        _ => None,
    }
}

// Define a function called output_file_json_declared with a block and a place - Purpose: Read the declared settings of one result
fn output_file_json_declared(block: Value, place: &str) -> Outcome<BTreeMap<String, String>> {
    // Open the block - Purpose: Read each known field
    let mut settings = field_reader_open(block, place)?;
    // Create the declared map - Purpose: Filled field by field
    let mut declared = BTreeMap::new();
    // Loop block: for each known field, keep its text - Purpose: One text form for JSON and CSV
    for field in OUTPUT_FILE_CONVENTION_FIELDS {
        // Conditional block: if the field is present, then check and keep it - Purpose: Absent fields declare nothing
        if let Some(entry) = settings.field_reader_optional(field) {
            // Turn the entry into text - Purpose: The amount must be a number and the rest text
            let text = match (&entry, field) {
                // Write an amount - Purpose: Shortest form
                (Value::Number(number), "smoothing_value") => number.to_string(),
                // Keep a name - Purpose: As written
                (Value::String(text), name) if name != "smoothing_value" => text.clone(),
                // Refuse other kinds - Purpose: Name the field
                _ => return Err(settings.field_reader_fault(field, "has the wrong kind of value")),
            };
            // Check the meaning - Purpose: Unknown names are refused
            output_file_check_declared(field, &text)?;
            // Keep it - Purpose: For the comparison
            declared.insert(field.to_string(), text);
        }
    }
    // Refuse unknown fields - Purpose: A misspelled setting must not be ignored
    settings.field_reader_finish()?;
    // Return the map - Purpose: Possibly empty
    Ok(declared)
}

// Define a function called output_file_json_result with a value and a place - Purpose: Read one result object
fn output_file_json_result(value: Value, place: &str) -> Outcome<(String, ToolResult)> {
    // Open the object - Purpose: Read it field by field
    let mut fields = field_reader_open(value, place)?;
    // Read the name - Purpose: Required
    let name = fields.field_reader_text("vector_name")?;
    // Read the value - Purpose: Required
    let item = fields.field_reader_required("value")?;
    // Convert the value - Purpose: Text that is not a number is refused
    let number = output_file_json_number(&item).ok_or_else(|| fields.field_reader_fault("value", "must be a number, \"NaN\", \"Infinity\" or \"-Infinity\""))?;
    // Read declared settings when present - Purpose: They explain a difference
    let declared = match fields.field_reader_optional("declared_convention") {
        // Read the block - Purpose: Checked field by field
        Some(block) => output_file_json_declared(block, &fields.field_reader_path("declared_convention"))?,
        // Declare nothing - Purpose: The field is optional
        None => BTreeMap::new(),
    };
    // Refuse unknown fields - Purpose: A misspelling must not be ignored
    fields.field_reader_finish()?;
    // Return the pair - Purpose: Name and result
    Ok((name, ToolResult { value: number, declared }))
}

// Define a function called output_file_parse_json with the bytes - Purpose: Read the JSON form
pub fn output_file_parse_json(bytes: &[u8]) -> Outcome<ToolOutput> {
    // Parse the document - Purpose: Repeated keys are refused
    let mut fields = field_reader_open(strict_json_checking_parse(bytes, "the results file")?, "output_file")?;
    // Conditional block: if the schema version is unknown, then refuse - Purpose: Never guess a newer format
    if fields.field_reader_text("schema_version")? != "1" {
        // Return the refusal - Purpose: State the supported version
        return Err(fields.field_reader_fault("schema_version", "must be \"1\""));
    }
    // Start the output with its header - Purpose: Name and version are required here
    let mut output = ToolOutput { tool_name: Some(fields.field_reader_text("tool_name")?), tool_version: Some(fields.field_reader_text("tool_version")?), results: BTreeMap::new() };
    // Read the list - Purpose: Required, and it may be empty
    let items = fields.field_reader_list("results")?;
    // Refuse unknown fields - Purpose: A misspelling must not be ignored
    fields.field_reader_finish()?;
    // Loop block: for each item, read and store it - Purpose: Names must be unique
    for (index, item) in items.into_iter().enumerate() {
        // Read the result - Purpose: Schema checks
        let (name, result) = output_file_json_result(item, &format!("results[{index}]"))?;
        // Store it - Purpose: Refuse repeats
        output_file_add(&mut output, name, result)?;
    }
    // Return the output - Purpose: Ready to compare
    Ok(output)
}

// Define a function called output_file_check_header with the column names - Purpose: Require the two columns and refuse unknown or repeated ones
fn output_file_check_header(header: &[String]) -> Outcome<()> {
    // Collect the names - Purpose: A set drops repeats
    let unique: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    // Test every name - Purpose: Only the known columns
    let known = unique.iter().all(|name| ["vector_name", "value"].contains(name) || OUTPUT_FILE_CONVENTION_FIELDS.contains(name));
    // Conditional block: if the header is wrong, then refuse - Purpose: A misspelled column must not be ignored
    if unique.len() != header.len() || !known || !unique.contains("vector_name") || !unique.contains("value") {
        // Return the refusal - Purpose: State the rule
        return Err(error_model_configuration("the CSV columns must be vector_name, value and optionally convention field names, each once"));
    }
    // Return success - Purpose: The header is good
    Ok(())
}

// Define a function called output_file_csv_row with the header and a row - Purpose: Read one result from one row
fn output_file_csv_row(header: &[String], row: &csv::StringRecord) -> Outcome<(String, ToolResult)> {
    // Create the name, value and settings - Purpose: Filled column by column
    let (mut name, mut value, mut declared) = (String::new(), None, BTreeMap::new());
    // Loop block: for each cell, store it by column - Purpose: Column order is free
    for (column, cell) in header.iter().zip(row.iter()) {
        // Choose by column - Purpose: Name, value or setting
        match column.as_str() {
            // Keep the name - Purpose: Control characters could forge report lines
            "vector_name" => name = field_reader_clean_text(Value::from(cell), "vector_name")?,
            // Parse the value - Purpose: Text that is not a number is refused below
            "value" => value = cell.parse::<f64>().ok(),
            // Keep a declared setting - Purpose: Empty means not declared
            field if !cell.is_empty() => {
                // Check the meaning - Purpose: Unknown names are refused
                output_file_check_declared(field, cell)?;
                // Keep it - Purpose: For the comparison
                declared.insert(field.to_string(), cell.to_string());
            }
            // Skip an empty setting - Purpose: Nothing was declared
            _ => {}
        }
    }
    // Require a number - Purpose: Name the vector
    let value = value.ok_or_else(|| error_model_configuration(format!("the value of {name:?} is not a number")))?;
    // Return the pair - Purpose: Name and result
    Ok((name, ToolResult { value, declared }))
}

// Define a function called output_file_parse_csv with the bytes - Purpose: Read the CSV form
pub fn output_file_parse_csv(bytes: &[u8]) -> Outcome<ToolOutput> {
    // Decode and drop a byte order mark - Purpose: Spreadsheet programs add one
    let text = std::str::from_utf8(bytes).map_err(|_| error_model_unreadable("the results file is not valid UTF-8 text"))?.trim_start_matches('\u{feff}');
    // Create the reader - Purpose: Every row must have the header's width
    let mut reader = csv::ReaderBuilder::new().trim(csv::Trim::All).from_reader(text.as_bytes());
    // Name the parse failure - Purpose: Exit code three
    let fail = |error: csv::Error| error_model_unreadable(format!("the results file cannot be parsed as CSV: {error}"));
    // Read the header - Purpose: The first row names the columns
    let header: Vec<String> = reader.headers().map_err(fail)?.iter().map(str::to_string).collect();
    // Check the header - Purpose: Before any row
    output_file_check_header(&header)?;
    // Start the output - Purpose: CSV states no tool name
    let mut output = ToolOutput::default();
    // Loop block: for each row, read one result - Purpose: Names must be unique
    for row in reader.records() {
        // Read the result - Purpose: Uneven rows are unparsable
        let (name, result) = output_file_csv_row(&header, &row.map_err(fail)?)?;
        // Store it - Purpose: Refuse repeats
        output_file_add(&mut output, name, result)?;
    }
    // Return the output - Purpose: Ready to compare
    Ok(output)
}

// Define a function called output_file_load with storage and a location - Purpose: Choose the form by the ending
pub fn output_file_load(storage: &dyn StorageAdapter, location: &str) -> Outcome<ToolOutput> {
    // Conditional block: if the ending is unknown, then refuse before reading - Purpose: Never guess the form
    if !location.ends_with(".json") && !location.ends_with(".csv") {
        // Return the refusal - Purpose: State the two endings
        return Err(error_model_configuration("the results file must end with .csv or .json"));
    }
    // Read the bytes - Purpose: Through the adapter
    let bytes = storage.storage_adapter_read_bytes(location)?;
    // Parse by ending - Purpose: CSV or JSON
    if location.ends_with(".json") { output_file_parse_json(&bytes) } else { output_file_parse_csv(&bytes) }
}
