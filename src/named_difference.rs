// Import the convention types - Purpose: Candidates are other conventions
use crate::convention::{convention_name, convention_to_value, ArgumentOrder, Convention, LogarithmBase, MetricName, SmoothingMethod, CONVENTION_BASE_NAMES, CONVENTION_SMOOTHING_NAMES};
// Import the result type - Purpose: Read declared settings
use crate::output_file::ToolResult;
// Import the formulas - Purpose: Recompute under each candidate
use crate::reference_formula::{reference_formula_compute, Route};
// Import the vector type - Purpose: Inputs and settings
use crate::vector_file::TestVector;

// List the smoothing amounts that are tried - Purpose: A short fixed list keeps each explanation trustworthy
const NAMED_DIFFERENCE_AMOUNTS: [f64; 7] = [0.0000000001, 0.00000001, 0.000001, 0.0001, 0.001, 0.5, 1.0];

// Derive printing - Purpose: Tests show candidates
#[derive(Debug, Clone)]
// Define the record called Candidate - Purpose: One other way to compute a vector
pub struct Candidate {
    // Hold the name shown in reports - Purpose: Say what differs
    pub difference_name: String,
    // Hold the metric to compute - Purpose: Distance and divergence swap
    pub metric_name: MetricName,
    // Hold the settings - Purpose: One changed convention
    pub convention: Convention,
}

// Define a function called named_difference_base_candidates with a vector and the other bases - Purpose: Base mix-ups and the root or square mix-up
fn named_difference_base_candidates(vector: &TestVector, others: &[(&str, LogarithmBase)]) -> Vec<Candidate> {
    // Keep the vector's own settings - Purpose: Each candidate changes little
    let (metric, own) = (vector.metric_name, vector.convention);
    // Name the builder - Purpose: Shorten each entry
    let make = |name: String, metric_name: MetricName, convention: Convention| Candidate { difference_name: name, metric_name, convention };
    // List the plain base changes - Purpose: Same metric, other base
    let mut list: Vec<Candidate> = others.iter().map(|&(name, base)| make(format!("logarithm_base_{name}"), metric, Convention { logarithm_base: base, ..own })).collect();
    // Choose the partner of a Jensen-Shannon metric - Purpose: Other metrics have none
    let (swapped, label) = match metric {
        // Pair the divergence with the distance - Purpose: A tool may return the root
        MetricName::JensenShannonDivergence => (MetricName::JensenShannonDistance, "returns_distance_instead_of_divergence"),
        // Pair the distance with the divergence - Purpose: A tool may return the square
        MetricName::JensenShannonDistance => (MetricName::JensenShannonDivergence, "returns_divergence_instead_of_distance"),
        // Give no partner - Purpose: Not a Jensen-Shannon metric
        _ => return list,
    };
    // Add the plain swap - Purpose: Same base
    list.push(make(label.to_string(), swapped, own));
    // Conditional block: if the vector wants a divergence, then also try the distance in other bases - Purpose: Root and base can differ together
    if metric == MetricName::JensenShannonDivergence {
        // Add the combined candidates - Purpose: A distance in another base
        list.extend(others.iter().map(|&(name, base)| make(format!("{label}_with_logarithm_base_{name}"), swapped, Convention { logarithm_base: base, ..own })));
    }
    // Return the list - Purpose: In a fixed order
    list
}

// Define a function called named_difference_list_candidates with a vector - Purpose: The fixed, ordered list of other conventions
pub fn named_difference_list_candidates(vector: &TestVector) -> Vec<Candidate> {
    // Keep the vector's own settings - Purpose: Each candidate changes one thing
    let (metric, own) = (vector.metric_name, vector.convention);
    // List the other logarithm bases - Purpose: None when no logarithm is used
    let others: Vec<(&str, LogarithmBase)> = CONVENTION_BASE_NAMES.iter().copied().filter(|&(_, base)| own.logarithm_base != LogarithmBase::NotUsed && base != LogarithmBase::NotUsed && base != own.logarithm_base).collect();
    // Start with the base and root candidates - Purpose: Order is part of the output
    let mut list = named_difference_base_candidates(vector, &others);
    // Name the builder - Purpose: Shorten each addition
    let mut add = |name: String, convention: Convention| list.push(Candidate { difference_name: name, metric_name: metric, convention });
    // Conditional block: if the metric has an order, then try the reverse - Purpose: Arguments are often swapped
    if let Some(order) = own.argument_order {
        // Pick the other order - Purpose: There are two
        let reversed = if order == ArgumentOrder::CurrentAgainstReference { ArgumentOrder::ReferenceAgainstCurrent } else { ArgumentOrder::CurrentAgainstReference };
        // Add the reversed candidate - Purpose: Same everything else
        add("reversed_argument_order".to_string(), Convention { argument_order: Some(reversed), ..own });
    }
    // Add no smoothing - Purpose: The amount zero
    add("smoothing_none".to_string(), Convention { smoothing_method: SmoothingMethod::NoSmoothing, smoothing_value: 0.0, ..own });
    // Loop block: for each smoothing method, add every amount - Purpose: Smoothing is the most common hidden setting
    for method in [SmoothingMethod::AddToEveryCount, SmoothingMethod::ReplaceZeroProportion] {
        // Loop block: for each amount, add one candidate - Purpose: The fixed list
        for amount in NAMED_DIFFERENCE_AMOUNTS {
            // Name and add it - Purpose: Method and amount are both shown
            add(format!("smoothing_{}_{amount}", convention_name(&CONVENTION_SMOOTHING_NAMES, method)), Convention { smoothing_method: method, smoothing_value: amount, ..own });
        }
    }
    // Return the list - Purpose: In a fixed order
    list
}

// Define a function called named_difference_declared with a vector and a result - Purpose: Name every declared setting that differs from the vector
pub fn named_difference_declared(vector: &TestVector, received: &ToolResult) -> Vec<String> {
    // Write the vector's settings in file form - Purpose: Compare like with like
    let own = convention_to_value(&vector.convention);
    // Compare each declared field the vector has - Purpose: A setting that does not apply cannot differ
    received.declared.iter().filter_map(|(field, declared)| {
        // Find the vector's setting - Purpose: Absent means not applicable
        let expected = own.get(field)?;
        // Write the setting as text - Purpose: One form for names and amounts
        let shown = expected.as_str().map_or_else(|| expected.as_f64().unwrap_or_default().to_string(), str::to_string);
        // Compare amounts as numbers and names as text - Purpose: 0.5 and 0.50 are the same
        let same = match expected.as_f64() { Some(number) => declared.parse() == Ok(number), None => shown == *declared };
        // Name a real difference, ignoring the base when none is used - Purpose: Show both settings
        (!same && shown != "not_used").then(|| format!("declared_{field}_{declared}_but_vector_uses_{shown}"))
    // Close the closure and gather the parts - Purpose: Give one result
    }).collect()
}

// Define a function called named_difference_explain with a vector, a result and a tolerance - Purpose: Name the conventions that explain a failing number
pub fn named_difference_explain(vector: &TestVector, received: &ToolResult, tolerance: f64) -> Vec<String> {
    // Start with the declared differences - Purpose: What the tool said about itself
    let mut explanations = named_difference_declared(vector, received);
    // Loop block: for each candidate, recompute and compare - Purpose: Find conventions that give the received number
    for candidate in named_difference_list_candidates(vector) {
        // Compute under the candidate - Purpose: A candidate that cannot be computed is skipped
        let Ok(value) = reference_formula_compute(&vector.inputs, candidate.metric_name, &candidate.convention, Route::First) else { continue };
        // Conditional block: if the candidate changes the answer and matches the number, then name it - Purpose: A setting with no effect explains nothing
        if value.is_finite() && (value - vector.expected_value).abs() > tolerance && (value - received.value).abs() <= tolerance {
            // Keep the name - Purpose: Every match is listed
            explanations.push(candidate.difference_name);
        }
    }
    // Return the explanations - Purpose: Empty when nothing matches
    explanations
}
