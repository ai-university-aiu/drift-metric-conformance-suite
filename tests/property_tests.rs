// Import the convention types - Purpose: Build settings
use drift_metric_conformance_suite::convention::{ArgumentOrder, Convention, LogarithmBase, MetricName, SmoothingMethod, CONVENTION_METRIC_NAMES};
// Import the formulas - Purpose: The unit under test
use drift_metric_conformance_suite::reference_formula::{reference_formula_compute, Route, VectorInputs};
// Import the parsers - Purpose: They must never crash
use drift_metric_conformance_suite::{output_file::{output_file_parse_csv, output_file_parse_json}, vector_file::vector_file_parse};
// Import the property testing tool - Purpose: Generate inputs
use proptest::prelude::*;

// Define a function called inputs with two count lists - Purpose: Name the categories
fn inputs(reference: &[u32], current: &[u32]) -> VectorInputs {
    // Build the histogram form - Purpose: Counts as decimals
    VectorInputs::HistogramCounts { category_names: (0..reference.len()).map(|index| index.to_string()).collect(), reference_counts: reference.iter().map(|&count| count as f64).collect(), current_counts: current.iter().map(|&count| count as f64).collect() }
}

// Define a function called convention with a metric and a smoothing amount - Purpose: A valid setting for the metric
fn convention(metric: MetricName, amount: f64) -> Convention {
    // Fill by metric - Purpose: Only the one-way divergence has an order
    Convention { logarithm_base: if metric == MetricName::LInfinityDistance { LogarithmBase::NotUsed } else { LogarithmBase::Two }, smoothing_method: if amount == 0.0 { SmoothingMethod::NoSmoothing } else { SmoothingMethod::AddToEveryCount }, smoothing_value: amount, argument_order: (metric == MetricName::KullbackLeiblerDivergence).then_some(ArgumentOrder::CurrentAgainstReference), uses_bin_edge_rule: false }
}

// Define a function called compute with inputs, a metric, an amount and a route - Purpose: Short calls
fn compute(data: &VectorInputs, metric: MetricName, amount: f64, route: Route) -> f64 {
    // Compute or fail the test - Purpose: Totals are positive here
    reference_formula_compute(data, metric, &convention(metric, amount), route).unwrap()
}

// Define a function called pairs - Purpose: Two equally long lists of positive counts
fn pairs() -> impl Strategy<Value = (Vec<u32>, Vec<u32>)> {
    // Draw a list of pairs and split it - Purpose: Equal lengths
    prop::collection::vec((1u32..1_000_000, 1u32..1_000_000), 1..30).prop_map(|list| list.into_iter().unzip())
}

// Run the properties - Purpose: Many generated cases
proptest! {
    // Define the test - Purpose: Symmetric metrics
    #[test]
    // Define a function called test_symmetric_metrics_ignore_swapping - Purpose: Swap the inputs
    fn test_symmetric_metrics_ignore_swapping((reference, current) in pairs()) {
        // Loop block: for each symmetric metric, compare both directions - Purpose: Same answer
        for metric in [MetricName::JensenShannonDivergence, MetricName::JensenShannonDistance, MetricName::PopulationStabilityIndex, MetricName::LInfinityDistance] {
            // Compare - Purpose: Within rounding
            prop_assert!((compute(&inputs(&reference, &current), metric, 0.0, Route::First) - compute(&inputs(&current, &reference), metric, 0.0, Route::First)).abs() < 1e-9);
        }
    }

    // Define the test - Purpose: No metric is negative and the routes agree
    #[test]
    // Define a function called test_metrics_are_not_negative_and_routes_agree - Purpose: All five, with and without smoothing
    fn test_metrics_are_not_negative_and_routes_agree((reference, current) in pairs(), amount in prop_oneof![Just(0.0), 0.000001f64..10.0]) {
        // Loop block: for each metric, check sign and agreement - Purpose: Squares for the distance
        for (_, metric) in CONVENTION_METRIC_NAMES {
            // Compute both routes - Purpose: Same data
            let (first, second) = (compute(&inputs(&reference, &current), metric, amount, Route::First), compute(&inputs(&reference, &current), metric, amount, Route::Second));
            // Check them - Purpose: Sign, finiteness and agreement
            prop_assert!(first >= 0.0 && first.is_finite() && (first * first - second * second).abs() < 1e-9 * (1.0 + first * first));
        }
    }

    // Define the test - Purpose: Scale does not matter without smoothing
    #[test]
    // Define a function called test_scaling_counts_changes_nothing - Purpose: Only shares matter
    fn test_scaling_counts_changes_nothing((reference, current) in pairs(), factor in 2u32..1000) {
        // Scale both lists - Purpose: Same shares
        let scale = |list: &[u32]| list.iter().map(|&count| count * factor).collect::<Vec<_>>();
        // Loop block: for each metric, compare - Purpose: Unchanged
        for (_, metric) in CONVENTION_METRIC_NAMES {
            // Compare - Purpose: Within rounding
            prop_assert!((compute(&inputs(&reference, &current), metric, 0.0, Route::First) - compute(&inputs(&scale(&reference), &scale(&current)), metric, 0.0, Route::First)).abs() < 1e-7);
        }
    }

    // Define the test - Purpose: Hostile bytes
    #[test]
    // Define a function called test_parsers_never_crash - Purpose: Any bytes give a value or an error
    fn test_parsers_never_crash(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
        // Feed every parser - Purpose: Reaching the end is the assertion
        let _ = (vector_file_parse(&bytes), output_file_parse_json(&bytes), output_file_parse_csv(&bytes));
    }
}
