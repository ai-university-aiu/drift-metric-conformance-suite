// Import the error helpers - Purpose: Report repeated keys, nulls and bad syntax
use crate::error_model::{error_model_configuration, error_model_unreadable, Outcome};
// Import the serde traits - Purpose: Build a value while watching every object
use serde::de::{Deserialize, Deserializer, Error as DeserializationError, MapAccess, SeqAccess, Visitor};
// Import the value types - Purpose: The result is an ordinary JSON value
use serde_json::{Map, Number, Value};
// Import the formatting type - Purpose: Describe what the visitor expects
use std::fmt;

// Define the record called StrictValue - Purpose: A JSON value that was checked while it was read
struct StrictValue(Value);

// Define the record called StrictVisitor - Purpose: Describe how each kind of item is read
struct StrictVisitor;

// Implement reading for the strict value - Purpose: Let serde drive the walk through nested items
impl<'de> Deserialize<'de> for StrictValue {
    // Define a function called deserialize - Purpose: Ask for whatever item comes next
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<StrictValue, D::Error> {
        // Read the next item - Purpose: The visitor handles each kind
        deserializer.deserialize_any(StrictVisitor)
    }
}

// Implement the visitor - Purpose: Refuse repeated keys and null, and keep everything else
impl<'de> Visitor<'de> for StrictVisitor {
    // Name the produced type - Purpose: A checked value
    type Value = StrictValue;

    // Define a function called expecting - Purpose: Required by serde for messages
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        // Write the description - Purpose: Null is not acceptable
        formatter.write_str("a JSON value other than null")
    }

    // Define a function called visit_bool - Purpose: Keep a boolean
    fn visit_bool<E>(self, value: bool) -> Result<StrictValue, E> {
        // Wrap the boolean - Purpose: Scalars have no keys
        Ok(StrictValue(Value::Bool(value)))
    }

    // Define a function called visit_i64 - Purpose: Keep a signed whole number
    fn visit_i64<E>(self, value: i64) -> Result<StrictValue, E> {
        // Wrap the number - Purpose: Scalars have no keys
        Ok(StrictValue(Value::from(value)))
    }

    // Define a function called visit_u64 - Purpose: Keep an unsigned whole number
    fn visit_u64<E>(self, value: u64) -> Result<StrictValue, E> {
        // Wrap the number - Purpose: Scalars have no keys
        Ok(StrictValue(Value::from(value)))
    }

    // Define a function called visit_f64 - Purpose: Keep a decimal number
    fn visit_f64<E: DeserializationError>(self, value: f64) -> Result<StrictValue, E> {
        // Wrap the number - Purpose: JSON numbers are always finite
        Number::from_f64(value).map(|number| StrictValue(Value::Number(number))).ok_or_else(|| E::custom("a number is not finite"))
    }

    // Define a function called visit_str - Purpose: Keep a text
    fn visit_str<E>(self, value: &str) -> Result<StrictValue, E> {
        // Wrap the text - Purpose: Scalars have no keys
        Ok(StrictValue(Value::String(value.to_string())))
    }

    // Define a function called visit_unit - Purpose: Refuse null, which no published schema allows in an input
    fn visit_unit<E: DeserializationError>(self) -> Result<StrictValue, E> {
        // Return the refusal - Purpose: Leave a field out instead of writing null
        Err(E::custom("null is not allowed, so leave the field out"))
    }

    // Define a function called visit_seq - Purpose: Read a list item by item
    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<StrictValue, A::Error> {
        // Create the list - Purpose: Collect the checked items
        let mut list = Vec::new();
        // Loop block: for each item, keep it - Purpose: Nested objects are checked too
        while let Some(item) = items.next_element::<StrictValue>()? {
            // Add the item - Purpose: Keep the order
            list.push(item.0);
        }
        // Return the list - Purpose: Every item passed
        Ok(StrictValue(Value::Array(list)))
    }

    // Define a function called visit_map - Purpose: Read one object and refuse a repeated key
    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<StrictValue, A::Error> {
        // Create the object - Purpose: Collect the checked entries
        let mut object = Map::new();
        // Loop block: for each key, check it and keep its value - Purpose: A silent overwrite would hide data
        while let Some(key) = entries.next_key::<String>()? {
            // Conditional block: if the key was already seen, then refuse - Purpose: Name the repeated key
            if object.contains_key(&key) {
                // Return the refusal - Purpose: serde_json adds the line and column
                return Err(A::Error::custom(format!("repeated key {key:?}")));
            }
            // Read the value - Purpose: Nested objects have their own keys
            let value = entries.next_value::<StrictValue>()?;
            // Store the entry - Purpose: Keep it for the field reader
            object.insert(key, value.0);
        }
        // Return the object - Purpose: Every key was unique
        Ok(StrictValue(Value::Object(object)))
    }
}

// Define a function called strict_json_checking_parse with bytes and a label - Purpose: Turn a document into a checked value or a classified error
pub fn strict_json_checking_parse(bytes: &[u8], label: &str) -> Outcome<Value> {
    // Decode the text - Purpose: A file that is not UTF-8 cannot be read
    let text = std::str::from_utf8(bytes).map_err(|_| error_model_unreadable(format!("{label} is not valid UTF-8 text")))?;
    // Parse the text - Purpose: Choose the error kind from what serde reports
    serde_json::from_str::<StrictValue>(text).map(|checked| checked.0).map_err(|error| {
        // Conditional block: a data problem is a schema error, anything else is unparsable - Purpose: Exit two or three
        if error.is_data() { error_model_configuration(format!("{label}: {error}")) } else { error_model_unreadable(format!("{label} cannot be parsed as JSON: {error}")) }
    })
}
