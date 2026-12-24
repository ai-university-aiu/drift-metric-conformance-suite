// Import the convention types - Purpose: Every setting arrives as a value
use crate::convention::{ArgumentOrder, Convention, LogarithmBase, MetricName, SmoothingMethod};

// Derive comparison - Purpose: Tests compare inputs
#[derive(Debug, Clone, PartialEq)]
// Define the list called VectorInputs - Purpose: The two kinds of input
pub enum VectorInputs {
    // Hold ready counts - Purpose: One count for each named category
    HistogramCounts { category_names: Vec<String>, reference_counts: Vec<f64>, current_counts: Vec<f64> },
    // Hold raw samples - Purpose: They are binned by the edges
    Samples { reference_samples: Vec<f64>, current_samples: Vec<f64>, bin_edges: Vec<f64> },
}

// Derive comparison - Purpose: Formulas branch on the route
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called Route - Purpose: Two independent ways to reach each answer
pub enum Route {
    // Compute from the definition - Purpose: The reported value
    First,
    // Compute through an identity - Purpose: The cross check
    Second,
}

// Define a function called reference_formula_sum with terms - Purpose: Add with compensated summation, which carries lost rounding forward
pub fn reference_formula_sum(terms: impl IntoIterator<Item = f64>) -> f64 {
    // Start the total and the lost part - Purpose: Both begin at zero
    let (mut total, mut lost) = (0.0_f64, 0.0_f64);
    // Loop block: for each term, add it and keep what rounding dropped - Purpose: The order is bin order
    for term in terms {
        // Add the term - Purpose: The rounded new total
        let next = total + term;
        // Recover the dropped part - Purpose: Subtract from the larger operand first
        lost += if total.abs() >= term.abs() { (total - next) + term } else { (term - next) + total };
        // Keep the new total - Purpose: Continue
        total = next;
    }
    // Return the corrected total - Purpose: An infinite total stays infinite
    if total.is_finite() { total + lost } else { total }
}

// Define a function called reference_formula_bin_samples with samples and edges - Purpose: Count samples in each bin, each bin holding its lower edge and the last holding both
pub fn reference_formula_bin_samples(samples: &[f64], edges: &[f64]) -> Result<Vec<f64>, String> {
    // Count the bins - Purpose: One fewer than the edges
    let bins = edges.len().saturating_sub(1);
    // Create the counts - Purpose: Start at zero
    let mut counts = vec![0.0; bins];
    // Loop block: for each sample, find its bin - Purpose: Binary search over sorted edges
    for &sample in samples {
        // Conditional block: if the sample is outside all bins, then refuse - Purpose: A dropped sample would change the answer silently
        if bins == 0 || sample < edges[0] || sample > edges[bins] {
            // Return the refusal - Purpose: Name the sample
            return Err(format!("the sample {sample} is outside all bins"));
        }
        // Find the bin and count it - Purpose: The top edge belongs to the last bin
        counts[(edges.partition_point(|&edge| edge <= sample) - 1).min(bins - 1)] += 1.0;
    }
    // Return the counts - Purpose: Ready for proportions
    Ok(counts)
}

// Define a function called reference_formula_shares with counts - Purpose: Turn counts into proportions of their total
fn reference_formula_shares(counts: &[f64]) -> Result<Vec<f64>, String> {
    // Add the counts - Purpose: The denominator
    let total = reference_formula_sum(counts.iter().copied());
    // Conditional block: if the total is zero or not finite, then refuse - Purpose: No proportion exists
    if !(total > 0.0 && total.is_finite()) {
        // Return the refusal - Purpose: Say why
        return Err("the counts of one input add to zero or to more than a number can hold".to_string());
    }
    // Divide each count - Purpose: The proportions
    Ok(counts.iter().map(|count| count / total).collect())
}

// Define a function called reference_formula_proportions with inputs and a convention - Purpose: Bin and smooth, giving reference and current proportions
pub fn reference_formula_proportions(inputs: &VectorInputs, convention: &Convention) -> Result<(Vec<f64>, Vec<f64>), String> {
    // Read or bin the counts - Purpose: Both kinds become counts
    let (mut reference, mut current) = match inputs {
        // Copy ready counts - Purpose: Nothing to bin
        VectorInputs::HistogramCounts { reference_counts, current_counts, .. } => (reference_counts.clone(), current_counts.clone()),
        // Bin the samples - Purpose: The edges decide
        VectorInputs::Samples { reference_samples, current_samples, bin_edges } => (reference_formula_bin_samples(reference_samples, bin_edges)?, reference_formula_bin_samples(current_samples, bin_edges)?),
    };
    // Conditional block: if smoothing adds to counts, then add to every count - Purpose: Before proportions
    if convention.smoothing_method == SmoothingMethod::AddToEveryCount {
        // Add to both inputs - Purpose: Same amount everywhere
        reference.iter_mut().chain(current.iter_mut()).for_each(|count| *count += convention.smoothing_value);
    }
    // Compute both proportion lists - Purpose: Each by its own total
    let (mut reference_shares, mut current_shares) = (reference_formula_shares(&reference)?, reference_formula_shares(&current)?);
    // Conditional block: if smoothing replaces zero shares, then replace and rescale - Purpose: After proportions
    if convention.smoothing_method == SmoothingMethod::ReplaceZeroProportion {
        // Loop block: for each list, replace zeros and divide again - Purpose: The shares must add to one
        for shares in [&mut reference_shares, &mut current_shares] {
            // Replace zeros - Purpose: Use the stated amount
            shares.iter_mut().filter(|share| **share == 0.0).for_each(|share| *share = convention.smoothing_value);
            // Divide by the new total - Purpose: Restore the sum of one
            *shares = reference_formula_shares(shares)?;
        }
    }
    // Return both lists - Purpose: Ready for the metrics
    Ok((reference_shares, current_shares))
}

// Define a function called reference_formula_log_ratio with two positive numbers - Purpose: The natural logarithm of their ratio, accurate when they are close and safe when they are far apart
fn reference_formula_log_ratio(top: f64, bottom: f64) -> f64 {
    // Conditional block: choose the form by closeness - Purpose: log1p keeps accuracy near one, and a difference of logarithms cannot overflow
    if top > 0.5 * bottom && top < 2.0 * bottom { libm::log1p((top - bottom) / bottom) } else { libm::log(top) - libm::log(bottom) }
}

// Define a function called reference_formula_entropy with shares - Purpose: The entropy in natural units
fn reference_formula_entropy(shares: &[f64]) -> f64 {
    // Sum over positive shares - Purpose: Zero shares add nothing
    reference_formula_sum(shares.iter().filter(|&&share| share > 0.0).map(|&share| -share * libm::log(share)))
}

// Define a function called reference_formula_relative_entropy with two share lists and a route - Purpose: The Kullback-Leibler divergence in natural units
fn reference_formula_relative_entropy(first: &[f64], second: &[f64], route: Route) -> f64 {
    // Conditional block: if a share is positive where the other is zero, then the answer is infinite - Purpose: The definition has no finite value
    if first.iter().zip(second).any(|(&top, &bottom)| top > 0.0 && bottom == 0.0) {
        // Return infinity - Purpose: The caller refuses or skips it
        return f64::INFINITY;
    }
    // Keep the bins with a positive first share - Purpose: A zero first share counts as zero
    let pairs = || first.iter().zip(second).filter(|(top, _)| **top > 0.0);
    // Choose by route - Purpose: Definition, or cross entropy minus entropy
    match route {
        // Sum the definition - Purpose: The reported value
        Route::First => reference_formula_sum(pairs().map(|(&top, &bottom)| top * reference_formula_log_ratio(top, bottom))),
        // Subtract entropy from cross entropy - Purpose: The check
        Route::Second => reference_formula_sum(pairs().map(|(&top, &bottom)| -top * libm::log(bottom))) - reference_formula_entropy(first),
    }
}

// Define a function called reference_formula_side_term with a share, its step from the middle and the middle - Purpose: One side's part of a Jensen-Shannon bin
fn reference_formula_side_term(share: f64, step: f64, middle: f64) -> f64 {
    // Conditional block: choose the form by the size of the share - Purpose: Zero counts as zero, and log1p keeps accuracy near the middle
    if share == 0.0 { 0.0 } else if share > 0.5 * middle { share * libm::log1p(step / middle) } else { share * (libm::log(share) - libm::log(middle)) }
}

// Define a function called reference_formula_shannon_divergence with two share lists and a route - Purpose: The Jensen-Shannon divergence in natural units
fn reference_formula_shannon_divergence(reference: &[f64], current: &[f64], route: Route) -> f64 {
    // Choose by route - Purpose: Definition, or entropy of the average
    match route {
        // Sum bin by bin from the half difference - Purpose: The first order parts cancel inside each bin, so nearly equal inputs stay accurate and swapping is exact
        Route::First => reference_formula_sum(reference.iter().zip(current).map(|(&p, &q)| {
            // Take the average and half difference - Purpose: p is middle plus half, q is middle minus half
            let (middle, half) = (0.5 * (p + q), 0.5 * (p - q));
            // Return the half sum of both sides - Purpose: This bin's part of the divergence
            0.5 * (reference_formula_side_term(p, half, middle) + reference_formula_side_term(q, -half, middle))
        })),
        // Take the entropy of the average less the average entropy - Purpose: The check
        Route::Second => {
            // Average the shares - Purpose: The middle distribution
            let middle: Vec<f64> = reference.iter().zip(current).map(|(&p, &q)| 0.5 * (p + q)).collect();
            // Subtract the two entropies - Purpose: The identity
            reference_formula_entropy(&middle) - 0.5 * (reference_formula_entropy(reference) + reference_formula_entropy(current))
        }
    }
}

// Define a function called reference_formula_stability_index with two share lists and a route - Purpose: The population stability index in natural units
fn reference_formula_stability_index(reference: &[f64], current: &[f64], route: Route) -> f64 {
    // Conditional block: if exactly one share of a bin is zero, then the answer is infinite - Purpose: The definition has no finite value
    if reference.iter().zip(current).any(|(&p, &q)| (p == 0.0) != (q == 0.0)) {
        // Return infinity - Purpose: The caller refuses or skips it
        return f64::INFINITY;
    }
    // Choose by route - Purpose: Definition, or the two divergences
    match route {
        // Sum the definition - Purpose: Bins empty on both sides add nothing
        Route::First => reference_formula_sum(reference.iter().zip(current).filter(|(p, _)| **p > 0.0).map(|(&p, &q)| (q - p) * reference_formula_log_ratio(q, p))),
        // Add the two Kullback-Leibler divergences - Purpose: The check
        Route::Second => reference_formula_relative_entropy(current, reference, route) + reference_formula_relative_entropy(reference, current, route),
    }
}

// Define a function called reference_formula_largest_change with two share lists and a route - Purpose: The L-infinity distance
fn reference_formula_largest_change(reference: &[f64], current: &[f64], route: Route) -> f64 {
    // List the signed changes - Purpose: Current less reference
    let changes = || reference.iter().zip(current).map(|(&p, &q)| q - p);
    // Choose by route - Purpose: Largest size, or larger of rise and fall
    match route {
        // Take the largest size - Purpose: The definition
        Route::First => changes().map(f64::abs).fold(0.0, f64::max),
        // Compare the largest rise with the largest fall - Purpose: The check
        Route::Second => changes().fold(0.0, f64::max).max(-changes().fold(0.0, f64::min)),
    }
}

// Define a function called reference_formula_base_divisor with a base - Purpose: The number that converts natural units
fn reference_formula_base_divisor(base: LogarithmBase) -> f64 {
    // Choose by base - Purpose: One for natural and for no logarithm
    match base {
        // Keep natural units - Purpose: No conversion
        LogarithmBase::Natural | LogarithmBase::NotUsed => 1.0,
        // Divide by the logarithm of two - Purpose: Bits
        LogarithmBase::Two => std::f64::consts::LN_2,
        // Divide by the logarithm of ten - Purpose: Decimal units
        LogarithmBase::Ten => std::f64::consts::LN_10,
    }
}

// Define a function called reference_formula_compute with inputs, a metric, a convention and a route - Purpose: One metric value, possibly infinite
pub fn reference_formula_compute(inputs: &VectorInputs, metric: MetricName, convention: &Convention, route: Route) -> Result<f64, String> {
    // Get the proportions - Purpose: Binning and smoothing happen here
    let (reference, current) = reference_formula_proportions(inputs, convention)?;
    // Compute in natural units - Purpose: One arm for each metric
    let natural = match metric {
        // Measure the largest change - Purpose: No logarithm
        MetricName::LInfinityDistance => return Ok(reference_formula_largest_change(&reference, &current, route)),
        // Measure the stability index - Purpose: Two-way score
        MetricName::PopulationStabilityIndex => reference_formula_stability_index(&reference, &current, route),
        // Measure the one-way divergence in the stated order - Purpose: Order matters
        MetricName::KullbackLeiblerDivergence => match convention.argument_order {
            // Put reference first - Purpose: The reverse order
            Some(ArgumentOrder::ReferenceAgainstCurrent) => reference_formula_relative_entropy(&reference, &current, route),
            // Put current first - Purpose: The usual order
            _ => reference_formula_relative_entropy(&current, &reference, route),
        },
        // Measure the divergence for both Jensen-Shannon metrics - Purpose: The distance is its root
        MetricName::JensenShannonDivergence | MetricName::JensenShannonDistance => reference_formula_shannon_divergence(&reference, &current, route),
    };
    // Convert the base - Purpose: Natural units divided by the logarithm of the base
    let scaled = natural / reference_formula_base_divisor(convention.logarithm_base);
    // Set a tiny negative to zero - Purpose: Only rounding can produce it, and no metric is negative
    let value = if scaled < 0.0 && scaled > -1e-12 { 0.0 } else { scaled };
    // Return the root for the distance - Purpose: Otherwise the value itself
    Ok(if metric == MetricName::JensenShannonDistance { libm::sqrt(value) } else { value })
}
