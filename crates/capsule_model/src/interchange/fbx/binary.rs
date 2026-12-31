use std::io::{Cursor, Seek, Write};

use fbxcel::low::FbxVersion;
use fbxcel::low::v7400::{ArrayAttributeEncoding, AttributeValue};
use fbxcel::tree::v7400::{NodeHandle, Tree};
use fbxcel::writer::v7400::binary::{AttributesWriter, FbxFooter, Result, Writer};

use super::header::FOOTER_MARK;

/// Lists that have at least this many numbers are compressed.
const LONG_LIST: usize = 32;

/// The bytes of a file.
pub(super) fn binary_file(tree: &Tree) -> Result<Vec<u8>> {
    let mut writer = Writer::new(Cursor::new(Vec::new()), FbxVersion::V7_4)?;
    for node in tree.root().children() {
        write_node(&mut writer, &node)?;
    }
    let footer = FbxFooter {
        unknown1: Some(&FOOTER_MARK),
        ..FbxFooter::default()
    };
    Ok(writer.finalize_and_flush(&footer)?.into_inner())
}

fn write_node<W: Write + Seek>(writer: &mut Writer<W>, node: &NodeHandle<'_>) -> Result<()> {
    let mut attributes = writer.new_node(node.name())?;
    for attribute in node.attributes() {
        write_attribute(&mut attributes, attribute)?;
    }
    for child in node.children() {
        write_node(writer, &child)?;
    }
    writer.close_node()
}

fn write_attribute<W: Write + Seek>(
    attributes: &mut AttributesWriter<'_, W>,
    attribute: &AttributeValue,
) -> Result<()> {
    let encoding = |length: usize| (length >= LONG_LIST).then_some(ArrayAttributeEncoding::Zlib);
    match attribute {
        AttributeValue::Bool(value) => attributes.append_bool(*value),
        AttributeValue::I16(value) => attributes.append_i16(*value),
        AttributeValue::I32(value) => attributes.append_i32(*value),
        AttributeValue::I64(value) => attributes.append_i64(*value),
        AttributeValue::F32(value) => attributes.append_f32(*value),
        AttributeValue::F64(value) => attributes.append_f64(*value),
        AttributeValue::ArrBool(list) => {
            attributes.append_arr_bool_from_iter(encoding(list.len()), list.iter().copied())
        }
        AttributeValue::ArrI32(list) => {
            attributes.append_arr_i32_from_iter(encoding(list.len()), list.iter().copied())
        }
        AttributeValue::ArrI64(list) => {
            attributes.append_arr_i64_from_iter(encoding(list.len()), list.iter().copied())
        }
        AttributeValue::ArrF32(list) => {
            attributes.append_arr_f32_from_iter(encoding(list.len()), list.iter().copied())
        }
        AttributeValue::ArrF64(list) => {
            attributes.append_arr_f64_from_iter(encoding(list.len()), list.iter().copied())
        }
        AttributeValue::Binary(content) => attributes.append_binary_direct(content),
        AttributeValue::String(text) => attributes.append_string_direct(text),
    }
}
