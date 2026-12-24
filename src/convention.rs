// Import the error type - Purpose: Faults are schema errors
use crate::error_model::Outcome;
// Import the field reader - Purpose: Read the convention block field by field
use crate::field_reader::field_reader_open;
// Import the value type - Purpose: Read and write JSON
use serde_json::{Map, Value};

// Derive comparison - Purpose: Candidates change the metric
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called MetricName - Purpose: The five metrics of this version
pub enum MetricName {
    // Name the Jensen-Shannon divergence - Purpose: Metric one
    JensenShannonDivergence,
    // Name the Jensen-Shannon distance - Purpose: Its square root
    JensenShannonDistance,
    // Name the Kullback-Leibler divergence - Purpose: The one-way score
    KullbackLeiblerDivergence,
    // Name the population stability index - Purpose: The two-way score
    PopulationStabilityIndex,
    // Name the L-infinity distance - Purpose: The largest share change
    LInfinityDistance,
}

// Derive comparison - Purpose: Settings are compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called LogarithmBase - Purpose: The allowed logarithm settings
pub enum LogarithmBase {
    // Name the natural base - Purpose: Common in software
    Natural,
    // Name base two - Purpose: Bits
    Two,
    // Name base ten - Purpose: Decimal
    Ten,
    // Name no logarithm - Purpose: For the L-infinity distance
    NotUsed,
}

// Derive comparison - Purpose: Settings are compared
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called SmoothingMethod - Purpose: How empty bins are handled
pub enum SmoothingMethod {
    // Name no smoothing - Purpose: Counts are used as they are
    NoSmoothing,
    // Name adding to every count - Purpose: Before proportions
    AddToEveryCount,
    // Name replacing zero shares - Purpose: After proportions
    ReplaceZeroProportion,
}

// Derive comparison - Purpose: The reversed order is a candidate
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list called ArgumentOrder - Purpose: Which side comes first
pub enum ArgumentOrder {
    // Name current first - Purpose: How surprising the current data is
    CurrentAgainstReference,
    // Name reference first - Purpose: The reverse
    ReferenceAgainstCurrent,
}

// Pair every metric with its name - Purpose: One table for reading and writing
pub const CONVENTION_METRIC_NAMES: [(&str, MetricName); 5] = [("jensen_shannon_divergence", MetricName::JensenShannonDivergence), ("jensen_shannon_distance", MetricName::JensenShannonDistance), ("kullback_leibler_divergence", MetricName::KullbackLeiblerDivergence), ("population_stability_index", MetricName::PopulationStabilityIndex), ("l_infinity_distance", MetricName::LInfinityDistance)];
// Pair every base with its name - Purpose: One table for reading and writing
pub const CONVENTION_BASE_NAMES: [(&str, LogarithmBase); 4] = [("natural", LogarithmBase::Natural), ("two", LogarithmBase::Two), ("ten", LogarithmBase::Ten), ("not_used", LogarithmBase::NotUsed)];
// Pair every smoothing method with its name - Purpose: One table for reading and writing
pub const CONVENTION_SMOOTHING_NAMES: [(&str, SmoothingMethod); 3] = [("none", SmoothingMethod::NoSmoothing), ("add_to_every_count", SmoothingMethod::AddToEveryCount), ("replace_zero_proportion", SmoothingMethod::ReplaceZeroProportion)];
// Pair every argument order with its name - Purpose: One table for reading and writing
pub const CONVENTION_ORDER_NAMES: [(&str, ArgumentOrder); 2] = [("current_against_reference", ArgumentOrder::CurrentAgainstReference), ("reference_against_current", ArgumentOrder::ReferenceAgainstCurrent)];
// Name the only bin edge rule - Purpose: Version 0.1.0 defines one rule
pub const CONVENTION_BIN_EDGE_RULE: &str = "lower_edge_included_last_bin_closed";

// Derive comparison - Purpose: Candidates copy and change one field
#[derive(Debug, Clone, Copy, PartialEq)]
// Define the record called Convention - Purpose: Every setting that can change an answer
pub struct Convention {
    // Hold the base - Purpose: Scale of the logarithm
    pub logarithm_base: LogarithmBase,
    // Hold the method - Purpose: Empty bin handling
    pub smoothing_method: SmoothingMethod,
    // Hold the amount - Purpose: Zero exactly when there is no smoothing
    pub smoothing_value: f64,
    // Hold the order - Purpose: Only the Kullback-Leibler divergence has one
    pub argument_order: Option<ArgumentOrder>,
    // Hold whether a bin edge rule applies - Purpose: Only samples are binned
    pub uses_bin_edge_rule: bool,
}

// Define a function called convention_lookup with a table and a text - Purpose: Turn a name into its value
pub fn convention_lookup<T: Copy>(table: &[(&str, T)], text: &str) -> Option<T> {
    // Search the table - Purpose: Unknown names give nothing
    table.iter().find(|(name, _)| *name == text).map(|(_, value)| *value)
}

// Define a function called convention_name with a table and a value - Purpose: Turn a value back into its name
pub fn convention_name<T: PartialEq>(table: &[(&'static str, T)], value: T) -> &'static str {
    // Search the table - Purpose: Every value is listed
    table.iter().find(|(_, found)| *found == value).map_or("", |(name, _)| *name)
}

// Define a function called convention_read with a value, a place, a metric and whether samples are used - Purpose: Read and validate one convention block
pub fn convention_read(value: Value, place: &str, metric: MetricName, samples: bool) -> Outcome<Convention> {
    // Open the object - Purpose: Read it field by field
    let mut fields = field_reader_open(value, place)?;
    // Read the base name - Purpose: Required for every metric
    let base_text = fields.field_reader_text("logarithm_base")?;
    // Look the base up - Purpose: Refuse unknown names
    let base = convention_lookup(&CONVENTION_BASE_NAMES, &base_text).ok_or_else(|| fields.field_reader_fault("logarithm_base", "must be natural, two, ten or not_used"))?;
    // Conditional block: if the base does not suit the metric, then refuse - Purpose: not_used belongs to L-infinity only
    if (metric == MetricName::LInfinityDistance) != (base == LogarithmBase::NotUsed) {
        // Return the refusal - Purpose: Say which value is right
        return Err(fields.field_reader_fault("logarithm_base", "must be not_used for l_infinity_distance and a base for every other metric"));
    }
    // Read the method name - Purpose: Required
    let method_text = fields.field_reader_text("smoothing_method")?;
    // Look the method up - Purpose: Refuse unknown names
    let method = convention_lookup(&CONVENTION_SMOOTHING_NAMES, &method_text).ok_or_else(|| fields.field_reader_fault("smoothing_method", "must be none, add_to_every_count or replace_zero_proportion"))?;
    // Read the amount - Purpose: Required
    let amount = fields.field_reader_number("smoothing_value")?;
    // Conditional block: if the amount does not suit the method, then refuse - Purpose: Zero exactly when there is no smoothing
    if amount < 0.0 || (amount == 0.0) != (method == SmoothingMethod::NoSmoothing) {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("smoothing_value", "must be zero or more, and zero exactly when smoothing_method is none"));
    }
    // Read the order when present - Purpose: Checked against the metric next
    let order = match fields.field_reader_optional_text("argument_order")? {
        // Look the order up - Purpose: Refuse unknown names
        Some(text) => Some(convention_lookup(&CONVENTION_ORDER_NAMES, &text).ok_or_else(|| fields.field_reader_fault("argument_order", "is not a known order"))?),
        // Keep absence - Purpose: Symmetric metrics have none
        None => None,
    };
    // Conditional block: if the order is missing or unwanted, then refuse - Purpose: Only Kullback-Leibler depends on order
    if order.is_some() != (metric == MetricName::KullbackLeiblerDivergence) {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("argument_order", "is required for kullback_leibler_divergence and not allowed for other metrics"));
    }
    // Read the bin edge rule when present - Purpose: Checked against the input kind next
    let rule = fields.field_reader_optional_text("bin_edge_rule")?;
    // Conditional block: if the rule is missing, unwanted or unknown, then refuse - Purpose: Samples need the one defined rule
    if rule.as_deref() != samples.then_some(CONVENTION_BIN_EDGE_RULE) {
        // Return the refusal - Purpose: State the rule
        return Err(fields.field_reader_fault("bin_edge_rule", "must be lower_edge_included_last_bin_closed for samples and absent for histogram counts"));
    }
    // Refuse unknown fields - Purpose: A misspelled setting must not be ignored
    fields.field_reader_finish()?;
    // Return the convention - Purpose: All settings are valid
    Ok(Convention { logarithm_base: base, smoothing_method: method, smoothing_value: amount, argument_order: order, uses_bin_edge_rule: samples })
}

// Define a function called convention_to_value with a convention - Purpose: Write a convention in its file form
pub fn convention_to_value(convention: &Convention) -> Value {
    // Create the object - Purpose: Collect the fields
    let mut object = Map::new();
    // Write the base - Purpose: Always present
    object.insert("logarithm_base".into(), convention_name(&CONVENTION_BASE_NAMES, convention.logarithm_base).into());
    // Write the method - Purpose: Always present
    object.insert("smoothing_method".into(), convention_name(&CONVENTION_SMOOTHING_NAMES, convention.smoothing_method).into());
    // Write the amount - Purpose: Always present
    object.insert("smoothing_value".into(), convention.smoothing_value.into());
    // Conditional block: if there is an order, then write it - Purpose: Kullback-Leibler only
    if let Some(order) = convention.argument_order {
        // Write the order - Purpose: State the direction
        object.insert("argument_order".into(), convention_name(&CONVENTION_ORDER_NAMES, order).into());
    }
    // Conditional block: if samples are binned, then write the rule - Purpose: State how edges are treated
    if convention.uses_bin_edge_rule {
        // Write the rule - Purpose: The one defined rule
        object.insert("bin_edge_rule".into(), CONVENTION_BIN_EDGE_RULE.into());
    }
    // Return the object - Purpose: Ready for JSON
    Value::Object(object)
}
