use fbxcel::tree::v7400::NodeId;

/// What parts the name of an object from the one of its class.
const CLASS_SEPARATOR: &str = "\0\u{1}";

/// An object of a file, which the others know by its number.
#[derive(Debug, Clone, Copy)]
pub(super) struct FbxObject {
    /// Its number.
    pub(super) number: i64,
    /// Where it is in the file.
    pub(super) node: NodeId,
}

impl FbxObject {
    /// The name of an object, as the file has it.
    pub(super) fn full_name(name: &str, class: &str) -> String {
        format!("{name}{CLASS_SEPARATOR}{class}")
    }
}
