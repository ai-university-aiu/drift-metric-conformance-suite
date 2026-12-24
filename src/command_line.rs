// Import the comparison - Purpose: The check command
use crate::comparison::comparison_check_suite;
// Import the error helpers - Purpose: Exit codes
use crate::error_model::{error_model_configuration, error_model_exit_code, Outcome};
// Import the emitter - Purpose: The emit_inputs command
use crate::input_emitter::input_emitter_emit;
// Import the results reader - Purpose: The check command
use crate::output_file::output_file_load;
// Import the writer trait - Purpose: Printing goes through one seam
use crate::report_writer::{ReportFormat, ReportWriter};
// Import the storage trait - Purpose: Files go through one seam
use crate::storage_adapter::StorageAdapter;
// Import the suite loader - Purpose: Every command needs the suite
use crate::vector_file::vector_file_load;
// Import the map type - Purpose: Options by name
use std::collections::BTreeMap;
// Import the writing trait - Purpose: Errors and confirmations
use std::io::Write;

// Hold the usage text - Purpose: Shown for help and for mistakes
pub const COMMAND_LINE_USAGE: &str = "usage:\n  drift_metric_conformance_suite list_vectors --vectors FILE [--format text|json]\n  drift_metric_conformance_suite check --vectors FILE --output FILE [--tolerance NUMBER] [--format text|json]\n  drift_metric_conformance_suite emit_inputs --vectors FILE --directory DIRECTORY\n  drift_metric_conformance_suite help | version\nexit codes: 0 success, 1 finding, 2 configuration or schema error, 3 unreadable input, 4 internal error\n";

// Derive printing - Purpose: Tests show settings
#[derive(Debug, Clone)]
// Define the record called Settings - Purpose: The command and its options
pub struct Settings {
    // Hold the command - Purpose: Which work to do
    pub command: String,
    // Hold the options - Purpose: By name without dashes
    pub options: BTreeMap<String, String>,
    // Hold the printed form - Purpose: Text unless asked
    pub format: ReportFormat,
    // Hold the tolerance option - Purpose: Overrides vectors
    pub tolerance: Option<f64>,
}

// Define a function called command_line_collect_options with the command, the rest and the allowed names - Purpose: Accept only known, complete, unrepeated options
fn command_line_collect_options(command: &str, rest: &[String], allowed: &[&str]) -> Outcome<BTreeMap<String, String>> {
    // Create the option map - Purpose: Filled pair by pair
    let mut options = BTreeMap::new();
    // Loop block: for each name and value pair, check and keep it - Purpose: Nothing is ignored
    for pair in rest.chunks(2) {
        // Read the name - Purpose: It must be a known option of this command
        let name = pair[0].strip_prefix("--").filter(|name| allowed.contains(name)).ok_or_else(|| error_model_configuration(format!("unknown argument {:?} for {command}", pair[0])))?;
        // Read the value - Purpose: Every option takes one
        let value = pair.get(1).ok_or_else(|| error_model_configuration(format!("--{name} needs a value")))?;
        // Conditional block: if the option repeats, then refuse - Purpose: Two values are ambiguous
        if options.insert(name.to_string(), value.clone()).is_some() {
            // Return the refusal - Purpose: Name the option
            return Err(error_model_configuration(format!("--{name} was given twice")));
        }
    }
    // Return the map - Purpose: Every argument was understood
    Ok(options)
}

// Define a function called command_line_parse_arguments with the arguments after the program name - Purpose: Turn arguments into checked settings
pub fn command_line_parse_arguments(arguments: &[String]) -> Outcome<Settings> {
    // Read the command - Purpose: The first argument
    let command = arguments.first().ok_or_else(|| error_model_configuration(format!("no command was given\n{COMMAND_LINE_USAGE}")))?;
    // Pick the required and optional options - Purpose: Each command has its own
    let (required, optional): (&[&str], &[&str]) = match command.as_str() {
        // List the vectors - Purpose: One input
        "list_vectors" => (&["vectors"], &["format"]),
        // Check results - Purpose: Two inputs
        "check" => (&["vectors", "output"], &["tolerance", "format"]),
        // Write inputs - Purpose: One input and one destination
        "emit_inputs" => (&["vectors", "directory"], &[]),
        // Refuse other commands - Purpose: Show usage
        _ => return Err(error_model_configuration(format!("unknown command {command:?}\n{COMMAND_LINE_USAGE}"))),
    };
    // Collect the options - Purpose: Both lists are allowed
    let options = command_line_collect_options(command, &arguments[1..], &[required, optional].concat())?;
    // Conditional block: if a required option is missing, then refuse - Purpose: Name it
    if let Some(name) = required.iter().find(|name| !options.contains_key(**name)) {
        // Return the refusal - Purpose: A configuration error
        return Err(error_model_configuration(format!("{command} needs --{name}")));
    }
    // Choose the printed form - Purpose: Text or JSON
    let format = match options.get("format").map(String::as_str) {
        // Default to text - Purpose: For people
        None | Some("text") => ReportFormat::Text,
        // Select JSON - Purpose: For programs
        Some("json") => ReportFormat::Json,
        // Refuse other forms - Purpose: State the two
        Some(_) => return Err(error_model_configuration("--format must be text or json")),
    };
    // Parse the tolerance - Purpose: Finite and zero or more
    let tolerance = options.get("tolerance").map(|text| text.parse::<f64>().ok().filter(|number| number.is_finite() && *number >= 0.0).ok_or_else(|| error_model_configuration("--tolerance must be a finite number of zero or more"))).transpose()?;
    // Return the settings - Purpose: Ready to run
    Ok(Settings { command: command.clone(), options, format, tolerance })
}

// Define a function called command_line_dispatch with settings, storage, a writer and a stream - Purpose: Run one command and give zero or one
fn command_line_dispatch(settings: &Settings, storage: &dyn StorageAdapter, writer: &mut dyn ReportWriter, notes: &mut dyn Write) -> Outcome<i32> {
    // Name an option reader - Purpose: Required options are already checked
    let option = |name: &str| settings.options.get(name).map(String::as_str).unwrap_or_default();
    // Load and verify the suite - Purpose: Every command starts here
    let suite = vector_file_load(storage, option("vectors"))?;
    // Choose the work - Purpose: Three commands
    match settings.command.as_str() {
        // Print the list - Purpose: list_vectors
        "list_vectors" => writer.report_writer_write_vector_list(&suite, settings.format).map(|()| 0),
        // Write the input files - Purpose: emit_inputs
        "emit_inputs" => {
            // Write the files - Purpose: Safely
            let count = input_emitter_emit(&suite, storage, option("directory"))?;
            // Confirm on the note stream - Purpose: A failed note does not change the result
            let _ = writeln!(notes, "{count} files are in {}", option("directory"));
            // Report success - Purpose: Exit zero
            Ok(0)
        }
        // Check the results - Purpose: check
        _ => {
            // Load the results - Purpose: CSV or JSON
            let output = output_file_load(storage, option("output"))?;
            // Judge them - Purpose: Every vector
            let report = comparison_check_suite(&suite, &output, settings.tolerance)?;
            // Print the report - Purpose: One report
            writer.report_writer_write_report(&report, settings.format)?;
            // Give the finding code - Purpose: One unless everything passed
            Ok(i32::from(report.verdict != "conforms"))
        }
    }
}

// Define a function called command_line_run with arguments, storage, a writer and a note stream - Purpose: Do the work and return the exit code
pub fn command_line_run(arguments: &[String], storage: &dyn StorageAdapter, writer: &mut dyn ReportWriter, notes: &mut dyn Write) -> i32 {
    // Parse then dispatch - Purpose: One error path
    let outcome = command_line_parse_arguments(arguments).and_then(|settings| command_line_dispatch(&settings, storage, writer, notes));
    // Turn an error into its code - Purpose: And print its message
    outcome.unwrap_or_else(|error| {
        // Print the message - Purpose: On the note stream
        let _ = writeln!(notes, "drift_metric_conformance_suite: {}", error.message);
        // Return the code - Purpose: Two, three or four
        error_model_exit_code(error.kind)
    })
}
