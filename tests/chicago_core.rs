// Include the shared helpers - Purpose: Run commands and make files
mod common;
// Import the helpers - Purpose: Short names
use common::{folder, run, shipped, write, VECTORS};
// Import the comparison - Purpose: Judge loaded suites
use drift_metric_conformance_suite::comparison::comparison_check_suite;
// Import the results types - Purpose: Build results in code
use drift_metric_conformance_suite::output_file::{ToolOutput, ToolResult};
// Import the formulas - Purpose: Compute directly
use drift_metric_conformance_suite::reference_formula::{reference_formula_bin_samples, reference_formula_compute, Route};
// Import the loader - Purpose: Use the real shipped suite
use drift_metric_conformance_suite::vector_file::{vector_file_parse, Suite, TestVector};
// Import the JSON macro - Purpose: Build documents
use serde_json::json;

// Define a function called suite - Purpose: Load the shipped vectors
fn suite() -> Suite { vector_file_parse(&std::fs::read(VECTORS).unwrap()).unwrap() }

// Define a function called named with a suite and a name - Purpose: Find one vector
fn named<'a>(suite: &'a Suite, name: &str) -> &'a TestVector { suite.vectors.iter().find(|vector| vector.vector_name == name).unwrap() }

// Define a function called judge with a vector name, a value and a tolerance - Purpose: Status and reasons for one received number
fn judge(name: &str, value: f64, tolerance: Option<f64>) -> (&'static str, Vec<String>) {
    // Load the suite - Purpose: Real vectors
    let suite = suite();
    // Build a one-result output - Purpose: Only this vector is answered
    let output = ToolOutput { results: [(name.to_string(), ToolResult { value, ..Default::default() })].into(), ..Default::default() };
    // Judge it - Purpose: Real comparison and search
    let report = comparison_check_suite(&suite, &output, tolerance).unwrap();
    // Find the result - Purpose: By name
    let result = report.results.into_iter().find(|result| result.vector_name == name).unwrap();
    // Return both - Purpose: Assert on them
    (result.status, result.explanations)
}

// Define the test - Purpose: Every metric is zero for identical inputs
#[test]
// Define a function called test_identical_inputs_give_zero - Purpose: Hand-derived answers
fn test_identical_inputs_give_zero() {
    // Collect the identical vectors - Purpose: One for each metric
    let suite = suite();
    // Filter by name - Purpose: Five vectors
    let found: Vec<_> = suite.vectors.iter().filter(|vector| vector.vector_name.ends_with("_identical")).collect();
    // Check the count - Purpose: All five metrics
    assert_eq!(found.len(), 5);
    // Loop block: for each vector and route, expect exactly zero - Purpose: No rounding dust
    for vector in found {
        // Loop block: for each route, compute - Purpose: Both must agree
        for route in [Route::First, Route::Second] {
            // Compare with zero - Purpose: Exact
            assert_eq!(reference_formula_compute(&vector.inputs, vector.metric_name, &vector.convention, route), Ok(0.0));
        }
    }
}

// Define the test - Purpose: Fully separate inputs reach the limit
#[test]
// Define a function called test_separate_inputs_reach_the_limit - Purpose: One in base two and ln 2 in natural units
fn test_separate_inputs_reach_the_limit() {
    // Load the suite - Purpose: Real vectors
    let suite = suite();
    // Loop block: for each separate vector, compare the typed answer - Purpose: Values derived by hand
    for (name, value) in [("jensen_shannon_divergence_fully_separate_base_two", 1.0), ("jensen_shannon_distance_fully_separate_base_two", 1.0), ("l_infinity_distance_fully_separate", 1.0), ("jensen_shannon_divergence_fully_separate_natural", std::f64::consts::LN_2)] {
        // Compare - Purpose: Within one trillionth
        assert!((named(&suite, name).expected_value - value).abs() < 1e-12, "{name}");
    }
}

// Define the test - Purpose: The two routes agree on every shipped vector
#[test]
// Define a function called test_two_routes_agree - Purpose: The guard on the reference formulas
fn test_two_routes_agree() {
    // Loop block: for each vector, compare the routes - Purpose: Squared for distances
    for vector in suite().vectors {
        // Compute one route - Purpose: Definition
        let first = reference_formula_compute(&vector.inputs, vector.metric_name, &vector.convention, Route::First).unwrap();
        // Compute the other - Purpose: Identity
        let second = reference_formula_compute(&vector.inputs, vector.metric_name, &vector.convention, Route::Second).unwrap();
        // Compare squares - Purpose: Rounding near zero is magnified by a root
        assert!((first * first - second * second).abs() < 1e-11, "{}", vector.vector_name);
    }
}

// Define the test - Purpose: Nearly equal inputs must not be refused because of rounding
#[test]
// Define a function called test_nearly_equal_inputs_are_accepted - Purpose: The defect that squared comparison and the half difference repair
fn test_nearly_equal_inputs_are_accepted() {
    // Build a distance vector with a tiny true answer, computed by the small difference formula - Purpose: The divergence is about the step squared over two for shares near one half
    let step = 1.0_f64 / 4_000_000.0;
    // Derive the distance by hand - Purpose: Square root of the second order term
    let distance = (step * step / 2.0).sqrt();
    // Build the document - Purpose: Shares one half plus and minus the step
    let document = json!({"schema_version":"1","suite_name":"s","suite_version":"1","default_tolerance":0.0,"vectors":[{"vector_name":"near","metric_name":"jensen_shannon_distance","input_kind":"histogram_counts","category_names":["a","b"],"reference_counts":[2000000,2000000],"current_counts":[2000001,1999999],"convention":{"logarithm_base":"natural","smoothing_method":"none","smoothing_value":0},"expected_value":distance}]});
    // Load it - Purpose: Both routes accept the hand value
    let loaded = vector_file_parse(document.to_string().as_bytes()).unwrap();
    // Check the count - Purpose: It was kept
    assert_eq!(loaded.vectors.len(), 1);
}

// Define the test - Purpose: A typing error in a file is caught
#[test]
// Define a function called test_altered_expected_value_is_refused - Purpose: Recomputed on every load
fn test_altered_expected_value_is_refused() {
    // Alter one answer - Purpose: By a small amount
    let mut document = shipped();
    // Change the value - Purpose: The worked example
    document["vectors"][9]["expected_value"] = json!(0.0120786);
    // Load it - Purpose: Expect the refusal
    let error = vector_file_parse(document.to_string().as_bytes()).unwrap_err();
    // Name the vector - Purpose: The message must help
    assert!(error.message.contains("jensen_shannon_divergence_worked_example"), "{}", error.message);
}

// Define the test - Purpose: Vectors with infinite answers are refused
#[test]
// Define a function called test_infinite_answer_is_refused - Purpose: This version has none
fn test_infinite_answer_is_refused() {
    // Remove the smoothing from an empty bin vector - Purpose: The index becomes infinite
    let mut document = shipped();
    // Change the settings - Purpose: No smoothing
    document["vectors"][15]["convention"] = json!({"logarithm_base":"natural","smoothing_method":"none","smoothing_value":0});
    // Load it - Purpose: Expect the refusal
    assert!(vector_file_parse(document.to_string().as_bytes()).unwrap_err().message.contains("infinite"));
}

// Define the test - Purpose: The published bin rule
#[test]
// Define a function called test_bin_edges - Purpose: Lower edge in, upper edge out, last bin closed
fn test_bin_edges() {
    // Count samples on every edge - Purpose: Boundary cases
    assert_eq!(reference_formula_bin_samples(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0]), Ok(vec![1.0, 2.0]));
    // Refuse outside samples - Purpose: Below and above
    assert!(reference_formula_bin_samples(&[-0.1], &[0.0, 1.0]).is_err() && reference_formula_bin_samples(&[1.1], &[0.0, 1.0]).is_err());
}

// Define the test - Purpose: Tolerance edges
#[test]
// Define a function called test_tolerance_edges - Purpose: On the edge passes and outside fails
fn test_tolerance_edges() {
    // Use an exact binary tolerance - Purpose: No rounding at the edge
    assert_eq!(judge("l_infinity_distance_fully_separate", 0.75, Some(0.25)).0, "pass");
    // Step just outside - Purpose: It fails
    assert_eq!(judge("l_infinity_distance_fully_separate", 0.749, Some(0.25)).0, "differs");
}

// Define the test - Purpose: Order of tolerance choice
#[test]
// Define a function called test_tolerance_order - Purpose: Option, then vector, then default
fn test_tolerance_order() {
    // Give one vector its own tolerance - Purpose: A wide one
    let mut document = shipped();
    // Set it - Purpose: The identical index vector
    document["vectors"][3]["tolerance"] = json!(0.5);
    // Load - Purpose: Valid
    let suite = vector_file_parse(document.to_string().as_bytes()).unwrap();
    // Answer off by 0.1 - Purpose: Inside the own tolerance only
    let output = ToolOutput { results: [("population_stability_index_identical".to_string(), ToolResult { value: 0.1, ..Default::default() })].into(), ..Default::default() };
    // Read the status under an option - Purpose: Shared by both checks
    let status = |option| comparison_check_suite(&suite, &output, option).unwrap().results.into_iter().find(|result| result.vector_name == "population_stability_index_identical").unwrap().status;
    // The vector's tolerance applies, then the option overrides it - Purpose: The published order
    assert_eq!((status(None), status(Some(0.01))), ("pass", "differs"));
}

// Define the test - Purpose: Silence is not success
#[test]
// Define a function called test_missing_result_is_not_covered - Purpose: An empty file covers nothing
fn test_missing_result_is_not_covered() {
    // Judge an empty output - Purpose: Nothing answered
    let report = comparison_check_suite(&suite(), &ToolOutput::default(), None).unwrap();
    // Every vector is not covered and the verdict fails - Purpose: Exit one follows
    assert!(report.results.iter().all(|result| result.status == "not_covered") && report.verdict == "does_not_conform");
}

// Define the test - Purpose: Another base is named
#[test]
// Define a function called test_named_difference_for_base - Purpose: Base two against natural
fn test_named_difference_for_base() {
    // Send the value in base two - Purpose: Divided by ln 2
    let (status, names) = judge("population_stability_index_worked_example", 0.09808292530117263 / std::f64::consts::LN_2, None);
    // The base is named - Purpose: differs_by_convention
    assert_eq!((status, names), ("differs_by_convention", vec!["logarithm_base_two".to_string()]));
}

// Define the test - Purpose: Root and square mix-ups are named
#[test]
// Define a function called test_named_difference_for_square_root - Purpose: Both directions
fn test_named_difference_for_square_root() {
    // Send the distance for the divergence - Purpose: The common case
    assert_eq!(judge("jensen_shannon_divergence_worked_example", 0.10990281338794586, None).1, vec!["returns_distance_instead_of_divergence"]);
    // Send the divergence for the distance - Purpose: The reverse
    assert_eq!(judge("jensen_shannon_distance_worked_example", 0.012078628390585653, None).1, vec!["returns_divergence_instead_of_distance"]);
}

// Define the test - Purpose: Swapped arguments are named
#[test]
// Define a function called test_named_difference_for_reversed_order - Purpose: The one-way divergence
fn test_named_difference_for_reversed_order() {
    // Send the other direction - Purpose: Swapped
    assert_eq!(judge("kullback_leibler_divergence_worked_example", 0.04575811092471784, None).1, vec!["reversed_argument_order"]);
}

// Define the test - Purpose: Hidden smoothing is named
#[test]
// Define a function called test_named_difference_for_smoothing - Purpose: Another amount
fn test_named_difference_for_smoothing() {
    // Send the one millionth answer to the one half vector - Purpose: Smoothing differs
    assert!(judge("population_stability_index_empty_bin_add_one_half", 3.406877183360179, None).1.contains(&"smoothing_add_to_every_count_0.000001".to_string()));
}

// Define the test - Purpose: A setting with no effect explains nothing
#[test]
// Define a function called test_rounding_is_not_explained_by_an_idle_setting - Purpose: No false convention names
fn test_rounding_is_not_explained_by_an_idle_setting() {
    // Miss by a little more than the tolerance where no bin is empty - Purpose: Replacing zeros changes nothing there
    let (status, names) = judge("l_infinity_distance_worked_example", 0.1 + 1.5e-6, None);
    // It is a plain difference - Purpose: Not differs_by_convention
    assert_eq!((status, names), ("differs", vec!["no_known_convention_matches".to_string()]));
}

// Define the test - Purpose: Infinity and not a number
#[test]
// Define a function called test_non_finite_values_differ - Purpose: Never explained by a convention
fn test_non_finite_values_differ() {
    // Loop block: for each special value, expect the reason - Purpose: Both kinds
    for value in [f64::INFINITY, f64::NAN] {
        // Judge it - Purpose: Plain differs
        assert_eq!(judge("l_infinity_distance_worked_example", value, None), ("differs", vec!["not_a_finite_number".to_string()]));
    }
}

// Define the test - Purpose: Declared settings are named
#[test]
// Define a function called test_declared_difference_is_named - Purpose: What the tool said about itself
fn test_declared_difference_is_named() {
    // Make the folder - Purpose: Own files
    let place = folder("declared");
    // Declare another base with a value nothing explains - Purpose: Only the declaration explains it
    let output = write(&place, "out.csv", "vector_name,value,logarithm_base\njensen_shannon_divergence_worked_example,9,two\nl_infinity_distance_worked_example,9,two\n");
    // Check - Purpose: Exit one
    let done = run(&["check", "--vectors", VECTORS, "--output", &output]);
    // The declared field is named, and ignored where no logarithm is used - Purpose: The two statuses differ
    assert!(done.code == 1 && done.out.contains("jensen_shannon_divergence_worked_example differs_by_convention") && done.out.contains("declared_logarithm_base_two_but_vector_uses_natural") && done.out.contains("l_infinity_distance_worked_example differs expected"), "{}", done.out);
}

// Define the test - Purpose: Safe writing
#[test]
// Define a function called test_emit_twice_then_refuse_altered_file - Purpose: Idempotent and never destructive
fn test_emit_twice_then_refuse_altered_file() {
    // Make the folder - Purpose: Own files
    let place = folder("emit").join("inputs");
    // Name it - Purpose: Text form
    let target = place.to_string_lossy().into_owned();
    // Write twice - Purpose: Both succeed
    assert!((0..2).all(|_| run(&["emit_inputs", "--vectors", VECTORS, "--directory", &target]).code == 0));
    // Two files for each of 22 vectors and one manifest - Purpose: All were written
    assert_eq!(std::fs::read_dir(&place).unwrap().count(), 45);
    // No expected values are written - Purpose: The other tool must compute them
    assert!(!std::fs::read_to_string(place.join("inputs_manifest.json")).unwrap().contains("expected"));
    // Remove one file and alter another - Purpose: A conflict plus a gap
    std::fs::remove_file(place.join("l_infinity_distance_identical.current.csv")).unwrap();
    // Alter the content - Purpose: The user's edit
    std::fs::write(place.join("population_stability_index_samples.current.csv"), "mine\n").unwrap();
    // The run is refused - Purpose: Exit two
    assert_eq!(run(&["emit_inputs", "--vectors", VECTORS, "--directory", &target]).code, 2);
    // Nothing was written and the edit survived - Purpose: Check all before writing any
    assert!(!place.join("l_infinity_distance_identical.current.csv").exists() && std::fs::read_to_string(place.join("population_stability_index_samples.current.csv")).unwrap() == "mine\n");
}

// Define the test - Purpose: A link cannot lead a write outside the directory
#[cfg(unix)]
// Define the test marker - Purpose: Run it
#[test]
// Define a function called test_emit_refuses_a_link - Purpose: Even a dangling link
fn test_emit_refuses_a_link() {
    // Make the folders - Purpose: A target and an outside place
    let place = folder("link");
    // Create the directory - Purpose: Holds the link
    std::fs::create_dir(place.join("inputs")).unwrap();
    // Plant a dangling link with a planned name - Purpose: It points outside
    std::os::unix::fs::symlink(place.join("outside"), place.join("inputs/inputs_manifest.json")).unwrap();
    // The run is refused and nothing appears outside - Purpose: Safe writing
    assert_eq!(run(&["emit_inputs", "--vectors", VECTORS, "--directory", &place.join("inputs").to_string_lossy()]).code, 2);
    // Check the outside place - Purpose: Untouched
    assert!(!place.join("outside").exists());
}

// Define the test - Purpose: Same input, same bytes
#[test]
// Define a function called test_report_bytes_are_stable - Purpose: Result order in the file does not matter
fn test_report_bytes_are_stable() {
    // Make the folder - Purpose: Own files
    let place = folder("stable");
    // Write the same rows in two orders - Purpose: With a byte order mark in one
    let first = write(&place, "a.csv", "vector_name,value\nl_infinity_distance_identical,0\nzzz,1\n");
    // Write the other order - Purpose: Columns swapped too
    let second = write(&place, "b.csv", "\u{feff}value,vector_name\n1,zzz\n0,l_infinity_distance_identical\n");
    // Check both - Purpose: JSON form
    let reports: Vec<String> = [first, second].iter().map(|output| run(&["check", "--vectors", VECTORS, "--output", output, "--format", "json"]).out).collect();
    // The bytes are equal - Purpose: Deterministic
    assert_eq!(reports[0], reports[1]);
}

// Define the test - Purpose: Every refusal has its exit code and names the field
#[test]
// Define a function called test_planted_vector_faults - Purpose: Exit two with a helpful message
fn test_planted_vector_faults() {
    // Make the folder - Purpose: Own files
    let place = folder("faults");
    // List the faults as pointer, value and the word the message must hold - Purpose: One of each kind
    let faults = [("/schema_version", json!("2"), "schema_version"), ("/default_tolerance", json!(-1), "default_tolerance"), ("/vectors", json!([]), "vectors"), ("/vectors/0/vector_name", json!("../x"), "vector_name"), ("/vectors/0/metric_name", json!("hellinger"), "metric_name"), ("/vectors/0/input_kind", json!("text"), "input_kind"), ("/vectors/0/reference_counts", json!([1, 2]), "reference_counts"), ("/vectors/0/current_counts", json!([1, -2, 3]), "current_counts"), ("/vectors/0/reference_counts", json!([0, 0, 0]), "zero"), ("/vectors/0/category_names", json!(["a", "a", "b"]), "category_names"), ("/vectors/0/convention/logarithm_base", json!("not_used"), "logarithm_base"), ("/vectors/0/convention/smoothing_value", json!(1), "smoothing_value"), ("/vectors/0/convention/smoothing_method", json!("laplace"), "smoothing_method"), ("/vectors/0/convention/argument_order", json!("current_against_reference"), "argument_order"), ("/vectors/0/convention/bin_edge_rule", json!("lower_edge_included_last_bin_closed"), "bin_edge_rule"), ("/vectors/0/expected_value", json!("0"), "expected_value"), ("/vectors/0/tolerance", json!(-1), "tolerance"), ("/vectors/0/extra", json!(1), "extra"), ("/vectors/0/tolerance", json!(null), "null"), ("/vectors/20/bin_edges", json!([0, 0, 3]), "bin_edges"), ("/vectors/20/reference_samples", json!([2, 1]), "sorted"), ("/vectors/20/current_samples", json!([9]), "outside"), ("/vectors/1/vector_name", json!("jensen_shannon_divergence_identical"), "twice")];
    // Loop block: for each fault, plant it and run - Purpose: Each must be refused
    for (index, (pointer, value, word)) in faults.into_iter().enumerate() {
        // Copy the shipped file - Purpose: One fault at a time
        let mut document = shipped();
        // Split the pointer - Purpose: Parent and key
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        // Plant the value - Purpose: Add or replace
        document.pointer_mut(parent).unwrap().as_object_mut().unwrap().insert(key.to_string(), value);
        // Run - Purpose: Expect exit two
        let done = run(&["list_vectors", "--vectors", &write(&place, &format!("{index}.json"), document.to_string())]);
        // Check the code and word - Purpose: The message names the fault
        assert!(done.code == 2 && done.notes.contains(word) && done.out.is_empty(), "{pointer} {word}: {} {}", done.code, done.notes);
    }
}

// Define the test - Purpose: Bad inputs of every class
#[test]
// Define a function called test_exit_codes_for_bad_inputs - Purpose: Two for content, three for unreadable
fn test_exit_codes_for_bad_inputs() {
    // Make the folder - Purpose: Own files
    let place = folder("bad");
    // Name the check runner - Purpose: Short lines
    let check = |name: &str, content: &[u8]| run(&["check", "--vectors", VECTORS, "--output", &write(&place, name, content)]).code;
    // Refuse repeated keys, names and columns - Purpose: Exit two
    assert_eq!(check("a.json", br#"{"schema_version":"1","tool_name":"t","tool_version":"1","results":[],"results":[]}"#), 2);
    // Refuse a repeated vector name - Purpose: Exit two
    assert_eq!(check("b.csv", b"vector_name,value\nx,1\nx,2\n"), 2);
    // Refuse a repeated column and an unknown column - Purpose: Exit two
    assert_eq!((check("c.csv", b"vector_name,value,value\n"), check("d.csv", b"vector_name,value,note\n")), (2, 2));
    // Refuse text that is not a number and an unknown declared name - Purpose: Exit two
    assert_eq!((check("e.csv", b"vector_name,value\nx,high\n"), check("f.csv", b"vector_name,value,logarithm_base\nx,1,e\n")), (2, 2));
    // Refuse an unknown ending - Purpose: Exit two
    assert_eq!(check("g.txt", b""), 2);
    // Report unparsable and undecodable files - Purpose: Exit three
    assert_eq!((check("h.json", b"{"), check("i.csv", b"vector_name,value\nx,1,2\n"), check("j.csv", &[0xff, 0xfe])), (3, 3, 3));
    // Report a missing file and a cloud address in any build that cannot reach it - Purpose: Exit three
    assert_eq!(run(&["list_vectors", "--vectors", &place.join("none.json").to_string_lossy()]).code, 3);
    // Refuse an oversized file - Purpose: The size limit
    assert_eq!(check("k.csv", &vec![b' '; 10_000_001]), 2);
}

// Define the test - Purpose: Arguments are strict
#[test]
// Define a function called test_argument_mistakes - Purpose: All exit two
fn test_argument_mistakes() {
    // Loop block: for each mistake, expect exit two - Purpose: Nothing is ignored
    for arguments in [&[][..], &["delete"], &["check", "--vectors", VECTORS], &["list_vectors", "--vectors"], &["list_vectors", "--vectors", VECTORS, "--vectors", VECTORS], &["list_vectors", "--vectors", VECTORS, "--output", "x.csv"], &["list_vectors", "--vectors", VECTORS, "--format", "xml"], &["check", "--vectors", VECTORS, "--output", "x.csv", "--tolerance", "-1"], &["check", "--vectors", VECTORS, "--output", "x.csv", "--tolerance", "NaN"], &["emit_inputs", "--vectors", VECTORS, "--directory", ""], &["list_vectors", "--vectors", "ftp://host/x"]] {
        // Run and compare - Purpose: The configuration code
        assert_eq!(run(arguments).code, 2, "{arguments:?}");
    }
}
