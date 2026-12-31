use std::any::type_name;

use rhai::{Engine, FuncRegistration, RhaiNativeFunc, Variant};

/// Name of the value whose field a script reads or changes.
const OWNER: &str = "of";
/// Name of what is written in a field.
const WRITTEN: &str = "value";
/// What the engine writes a comment with.
const COMMENT_MARK: &str = "/// ";

/// Gives the scripts functions with what whoever writes a script has to know about them.
pub trait DescribedFunctions {
    /// Gives a function, with the names of what it is given and what it does.
    fn describe_fn<A: 'static, const N: usize, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        name: &str,
        parameters: [&str; N],
        comment: &str,
        function: impl RhaiNativeFunc<A, N, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self;

    /// Gives a field that is read, with what it holds.
    fn describe_get<A: 'static, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        name: &str,
        comment: &str,
        function: impl RhaiNativeFunc<(A,), 1, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self;

    /// Gives a field that is changed, with what it holds.
    fn describe_set<A: 'static, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        name: &str,
        comment: &str,
        function: impl RhaiNativeFunc<A, 2, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self;

    /// Gives what is read of a value between square brackets, with the names of the value and of what is between them.
    fn describe_index<A: 'static, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        parameters: [&str; 2],
        comment: &str,
        function: impl RhaiNativeFunc<A, 2, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self;
}

impl DescribedFunctions for Engine {
    fn describe_fn<A: 'static, const N: usize, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        name: &str,
        parameters: [&str; N],
        comment: &str,
        function: impl RhaiNativeFunc<A, N, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self {
        register(self, FuncRegistration::new(name), parameters, comment, function)
    }

    fn describe_get<A: 'static, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        name: &str,
        comment: &str,
        function: impl RhaiNativeFunc<(A,), 1, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self {
        register(
            self,
            FuncRegistration::new_getter(name),
            [OWNER],
            comment,
            function,
        )
    }

    fn describe_set<A: 'static, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        name: &str,
        comment: &str,
        function: impl RhaiNativeFunc<A, 2, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self {
        register(
            self,
            FuncRegistration::new_setter(name),
            [OWNER, WRITTEN],
            comment,
            function,
        )
    }

    fn describe_index<A: 'static, const X: bool, R: Variant + Clone, const F: bool>(
        &mut self,
        parameters: [&str; 2],
        comment: &str,
        function: impl RhaiNativeFunc<A, 2, X, R, F> + Send + Sync + 'static,
    ) -> &mut Self {
        register(
            self,
            FuncRegistration::new_index_getter(),
            parameters,
            comment,
            function,
        )
    }
}

fn register<
    'a,
    A: 'static,
    const N: usize,
    const X: bool,
    R: Variant + Clone,
    const F: bool,
    Function: RhaiNativeFunc<A, N, X, R, F> + Send + Sync + 'static,
>(
    engine: &'a mut Engine,
    registration: FuncRegistration,
    parameters: [&str; N],
    comment: &str,
    function: Function,
) -> &'a mut Engine {
    let types = Function::param_names();
    let mut parameters: Vec<_> = parameters
        .iter()
        .zip(types)
        .map(|(name, kind)| format!("{name}: {}", type_of(engine, kind)))
        .collect();
    parameters.push(type_of(engine, type_name::<R>()).to_owned());
    let comments = comment.lines().map(|line| format!("{COMMENT_MARK}{line}"));
    registration
        .with_params_info(parameters)
        .with_comments([comments.collect::<Vec<_>>().join("\n")])
        .register_into_engine(engine, function);
    engine
}

/// The name the scripts know a type by.
fn type_of<'a>(engine: &'a Engine, name: &'a str) -> &'a str {
    engine.map_type_name(name.trim_start_matches("&mut "))
}
