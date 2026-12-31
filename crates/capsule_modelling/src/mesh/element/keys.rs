use slotmap::new_key_type;

new_key_type! {
    /// A vertex, whatever is added or taken away around it.
    pub struct VertexKey;

    /// A face, whatever is added or taken away around it.
    pub struct FaceKey;
}
