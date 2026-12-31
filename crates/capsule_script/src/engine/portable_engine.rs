use rhai::packages::{
    ArithmeticPackage, BasicArrayPackage, BasicFnPackage, BasicIteratorPackage, BasicMapPackage,
    BasicMathPackage, BasicStringPackage, LanguageCorePackage, LogicPackage, MoreStringPackage, Package,
};
use rhai::{Array, Engine, FLOAT, FuncRegistration, INT, ImmutableString};
use tracing::info;

use super::DescribedFunctions;

/// Longest a script can run, so that a script that never ends does not freeze the game.
const MAXIMUM_OPERATIONS: u64 = 1_000_000;
/// Most expressions inside one another, the same however the game is built.
const MAXIMUM_DEPTH: usize = 128;
/// Most functions called inside one another, the same however the game is built.
const MAXIMUM_CALLS: usize = 32;

const SINE: &str = "The sine of an angle in degrees.";
const COSINE: &str = "The cosine of an angle in degrees.";

/// A function of one number.
type NumberFunction = fn(FLOAT) -> FLOAT;

/// An engine whose scripts give the same results on every machine.
///
/// The scripts cannot reach the clock, the files or any other source of difference.
#[must_use]
pub fn portable_engine() -> Engine {
    let mut engine = Engine::new_raw();
    LanguageCorePackage::new().register_into_engine(&mut engine);
    ArithmeticPackage::new().register_into_engine(&mut engine);
    LogicPackage::new().register_into_engine(&mut engine);
    BasicMathPackage::new().register_into_engine(&mut engine);
    BasicStringPackage::new().register_into_engine(&mut engine);
    MoreStringPackage::new().register_into_engine(&mut engine);
    BasicArrayPackage::new().register_into_engine(&mut engine);
    BasicMapPackage::new().register_into_engine(&mut engine);
    BasicFnPackage::new().register_into_engine(&mut engine);
    BasicIteratorPackage::new().register_into_engine(&mut engine);
    engine
        .set_strict_variables(true)
        .set_fail_on_invalid_map_property(true)
        .set_max_operations(MAXIMUM_OPERATIONS)
        // The threads that run scripts at the same time would wait for each other at every text they make.
        .set_max_strings_interned(0)
        .set_max_call_levels(MAXIMUM_CALLS)
        .set_max_expr_depths(MAXIMUM_DEPTH, MAXIMUM_DEPTH)
        .on_print(|text| info!(target: "script", "{text}"));
    register_portable_mathematics(&mut engine);
    // The package compares the elements one by one through the engine, which is slower than most scripts.
    FuncRegistration::new("contains")
        .with_purity(true)
        .with_params_info(["array: array", "text: string", "bool"])
        .with_comments(["/// Whether a text is among the elements of an array."])
        .register_into_engine(&mut engine, has_name);
    engine
}

/// Whether a text is among the elements of an array, exactly as the operator `==` compares them.
fn has_name(array: &mut Array, name: &str) -> bool {
    array.iter().any(|element| {
        let text = element.read_lock::<ImmutableString>();
        let is_same_character = |character: char| name.chars().eq([character]);
        text.map_or_else(
            || element.as_char().is_ok_and(is_same_character),
            |text| *text == *name,
        )
    })
}

/// Replaces the functions whose results depend on the machine, and adds those that take degrees.
fn register_portable_mathematics(engine: &mut Engine) {
    let functions: [(&str, &str, &str, NumberFunction); 9] = [
        ("sin", "angle", "The sine of an angle in radians.", libm::sinf),
        ("cos", "angle", "The cosine of an angle in radians.", libm::cosf),
        ("tan", "angle", "The tangent of an angle in radians.", libm::tanf),
        ("asin", "sine", "The angle of a sine, in radians.", libm::asinf),
        (
            "acos",
            "cosine",
            "The angle of a cosine, in radians.",
            libm::acosf,
        ),
        (
            "atan",
            "tangent",
            "The angle of a tangent, in radians.",
            libm::atanf,
        ),
        ("exp", "power", "The number e to some power.", libm::expf),
        ("ln", "number", "The natural logarithm of a number.", libm::logf),
        (
            "log",
            "number",
            "The decimal logarithm of a number.",
            libm::log10f,
        ),
    ];
    for (name, parameter, comment, function) in functions {
        engine.describe_fn(name, [parameter], comment, function);
    }
    engine
        .describe_fn(
            "atan",
            ["y", "x"],
            "The angle of a point seen from the origin, in radians.",
            libm::atan2f,
        )
        .describe_fn("sine", ["angle"], SINE, |angle: FLOAT| {
            libm::sinf(angle.to_radians())
        })
        .describe_fn("sine", ["angle"], SINE, |angle: INT| {
            libm::sinf((angle as FLOAT).to_radians())
        })
        .describe_fn("cosine", ["angle"], COSINE, |angle: FLOAT| {
            libm::cosf(angle.to_radians())
        })
        .describe_fn("cosine", ["angle"], COSINE, |angle: INT| {
            libm::cosf((angle as FLOAT).to_radians())
        });
}

#[cfg(test)]
mod tests {
    use rhai::{Dynamic, Scope};

    use super::*;

    #[test]
    fn degrees_can_be_whole_numbers() {
        let engine = portable_engine();
        let sine: FLOAT = engine.eval("sine(90) + cosine(0.0)").expect("a valid script");
        assert!((sine - 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_text_is_found_as_the_operator_compares_it() {
        let elements = "[\"near\", 'n', 7, (), [\"far\"], #{ far: 1 }, 2.5, \"\"]";
        for name in ["near", "n", "7", "far", "", "nea"] {
            let script = format!(
                "let elements = {elements}; let found = false;
                for element in elements {{ if element == \"{name}\" {{ found = true; }} }}
                [found, \"{name}\" in elements, elements.contains(\"{name}\")]"
            );
            let answers: Array = portable_engine().eval(&script).expect("a valid script");
            let answers: Vec<_> = answers.iter().map(|answer| answer.as_bool()).collect();
            assert_eq!(answers[1..], [answers[0], answers[0]], "{name}");
        }
    }

    #[test]
    fn an_array_that_cannot_change_can_be_searched() {
        let mut scope = Scope::new();
        scope.push_constant("names", vec![Dynamic::from("near")]);
        let engine = portable_engine();
        let is_found = engine.eval_with_scope::<bool>(&mut scope, "names.contains(\"near\")");
        assert!(is_found.expect("a valid script"));
    }

    #[test]
    fn an_endless_script_is_stopped() {
        assert!(portable_engine().run("loop {}").is_err());
    }
}
