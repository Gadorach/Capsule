use rhai::{Engine, FLOAT, INT};

/// Registers a function of two numbers for every mix of whole numbers and floating-point numbers.
pub fn register_for_either_number(engine: &mut Engine, name: &str, function: fn(FLOAT, FLOAT) -> FLOAT) {
    engine
        .register_fn(name, function)
        .register_fn(name, move |first: INT, second: FLOAT| {
            function(first as FLOAT, second)
        })
        .register_fn(name, move |first: FLOAT, second: INT| {
            function(first, second as FLOAT)
        })
        .register_fn(name, move |first: INT, second: INT| {
            function(first as FLOAT, second as FLOAT)
        });
}
