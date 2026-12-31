//! Builds small archives for the tests of the decoders.

const HEADER_SIZE: usize = 0x20;

/// Builds an archive from its data block, its pointer positions and its entry points.
pub(crate) fn build(data: &[u8], pointers: &[u32], symbols: &[(&str, u32)]) -> Vec<u8> {
    let mut names = Vec::new();
    let mut publics = Vec::new();
    for (name, offset) in symbols {
        publics.extend(offset.to_be_bytes());
        publics.extend((names.len() as u32).to_be_bytes());
        names.extend(name.as_bytes());
        names.push(0);
    }
    let mut file = vec![0; HEADER_SIZE];
    file.extend(data);
    file.extend(pointers.iter().flat_map(|pointer| pointer.to_be_bytes()));
    file.extend(publics);
    file.extend(names);
    let words = [file.len(), data.len(), pointers.len(), symbols.len(), 0];
    for (index, word) in words.into_iter().enumerate() {
        file[index * 4..][..4].copy_from_slice(&(word as u32).to_be_bytes());
    }
    file
}
