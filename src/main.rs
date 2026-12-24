// Import the command line - Purpose: The program only wires the library to the process
use drift_metric_conformance_suite::command_line::{command_line_run, COMMAND_LINE_USAGE};
// Import the stream writer - Purpose: Print to standard output
use drift_metric_conformance_suite::report_writer::StreamReportWriter;

// Build this version only with a cloud feature - Purpose: Serve every address form
#[cfg(feature = "cloud_storage")]
// Define a function called main_run with the arguments - Purpose: Run with the cloud adapter
fn main_run(arguments: &[String]) -> i32 {
    // Import the adapter - Purpose: Only in this build
    use drift_metric_conformance_suite::cloud_storage::{CloudStorage, EnvironmentStoreFactory};
    // Create the adapter and run - Purpose: Standard credentials for each platform
    match CloudStorage::cloud_storage_new(Box::new(EnvironmentStoreFactory)) {
        // Run the command - Purpose: The same library call
        Ok(storage) => command_line_run(arguments, &storage, &mut StreamReportWriter(std::io::stdout().lock()), &mut std::io::stderr()),
        // Report a start failure - Purpose: Exit code three
        Err(error) => { eprintln!("drift_metric_conformance_suite: {}", error.message); 3 }
    }
}

// Build this version without cloud features - Purpose: The default build is local only
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_run with the arguments - Purpose: Run with the local adapter
fn main_run(arguments: &[String]) -> i32 {
    // Run the command - Purpose: No network code exists here
    command_line_run(arguments, &drift_metric_conformance_suite::storage_adapter::LocalStorage, &mut StreamReportWriter(std::io::stdout().lock()), &mut std::io::stderr())
}

// Define the main function - Purpose: Handle help, run, and turn a crash into exit code four
fn main() {
    // Collect the arguments without the program name - Purpose: A name that is not text must not crash the program
    let arguments: Vec<String> = std::env::args_os().skip(1).map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Choose help, version or a command - Purpose: Help and version need no files
    let code = match arguments.first().map(String::as_str) {
        // Print usage - Purpose: Exit zero
        Some("help" | "--help") => { print!("{COMMAND_LINE_USAGE}"); 0 }
        // Print the version - Purpose: Exit zero
        Some("version" | "--version") => { println!("drift_metric_conformance_suite {}", env!("CARGO_PKG_VERSION")); 0 }
        // Run a command - Purpose: Catch any crash
        _ => {
            // Silence the default crash message - Purpose: No stack trace by default
            std::panic::set_hook(Box::new(|_| {}));
            // Run and catch a crash - Purpose: Exit code four with a short message
            std::panic::catch_unwind(|| main_run(&arguments)).unwrap_or_else(|_| { eprintln!("drift_metric_conformance_suite: internal error: the program stopped unexpectedly"); 4 })
        }
    };
    // Exit with the code - Purpose: Report to the shell
    std::process::exit(code);
}
