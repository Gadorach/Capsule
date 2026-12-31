use rhai::{AST, Expr, Position, Stmt, StmtBlock};

/// A script that runs again and again.
#[derive(Debug, Clone)]
pub struct RepeatedScript {
    pub(super) script: AST,
    /// What the script does, unless it has functions of its own, which the engine has to learn before each run.
    pub(super) tree: Option<Expr>,
}

impl RepeatedScript {
    /// Prepares a script.
    #[must_use]
    pub fn new(script: AST) -> Self {
        let has_functions = script.iter_functions().next().is_some();
        let tree = (!has_functions).then(|| match script.statements() {
            [Stmt::Expr(single)] => (**single).clone(),
            [Stmt::FnCall(call, position)] => Expr::FnCall(call.clone(), *position),
            statements => {
                let statements = statements.iter().cloned();
                Expr::Stmt(Box::new(StmtBlock::new(
                    statements,
                    Position::NONE,
                    Position::NONE,
                )))
            }
        });
        Self { script, tree }
    }
}
