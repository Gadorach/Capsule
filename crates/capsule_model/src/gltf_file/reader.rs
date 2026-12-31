use gltf::buffer::{Data as BufferData, Source as BufferSource};
use gltf::image::Source as ImageSource;
use gltf::{Buffer, Document, Gltf, Image};

use super::checks::checked;
use super::nodes::GltfNodes;
use crate::DecodeError;
use crate::exchange::{ExchangePicture, ExchangeScene, PictureContent};
use crate::source::SourceFile;

/// Start of an address that holds the data itself.
const INSIDE: &str = "data:";
/// Mark some programs write before a text.
const TEXT_MARK: &[u8] = "\u{feff}".as_bytes();

/// A glTF file and the data it refers to.
pub(crate) struct GltfReader {
    pub(super) document: Document,
    pub(super) nodes: GltfNodes,
    buffers: Vec<BufferData>,
}

impl GltfReader {
    /// First bytes of a glTF file in one piece.
    const MAGIC: &'static [u8] = b"glTF";

    /// Whether a file is a glTF one.
    pub(crate) fn recognises(content: &[u8]) -> bool {
        content.starts_with(Self::MAGIC) || json(content).starts_with(b"{")
    }

    /// Reads a file.
    pub(crate) fn new(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let Gltf { document, mut blob } = Gltf::from_slice_without_validation(json(file.content))?;
        let document = checked(document)?;
        let buffers = document
            .buffers()
            .map(|buffer| read_buffer(&buffer, &mut blob, file))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            nodes: GltfNodes::new(&document),
            document,
            buffers,
        })
    }

    /// What the file holds.
    pub(crate) fn scene(self) -> Result<ExchangeScene, DecodeError> {
        let pictures = self.document.images().map(|image| self.picture(&image));
        Ok(ExchangeScene {
            surfaces: self.surfaces()?,
            materials: self.materials(),
            pictures: pictures.collect::<Result<_, _>>()?,
            lights: self.lights(),
            movements: self.movements(),
            nodes: self.nodes.nodes,
        })
    }

    /// Content of a buffer.
    pub(super) fn buffer(&self, buffer: &Buffer) -> Option<&[u8]> {
        self.buffers.get(buffer.index()).map(|data| data.0.as_slice())
    }

    fn picture(&self, image: &Image) -> Result<ExchangePicture, DecodeError> {
        let mut name = image.name().map(str::to_owned);
        let content = match image.source() {
            ImageSource::View { view, .. } => {
                let buffer = self.buffer(&view.buffer()).unwrap_or_default();
                let content = buffer.get(view.offset()..view.offset() + view.length());
                PictureContent::Inside(content.unwrap_or_default().to_owned())
            }
            ImageSource::Uri { uri, .. } if uri.starts_with(INSIDE) => PictureContent::Inside(inside(uri)?),
            ImageSource::Uri { uri, .. } => {
                let file = file_name(uri);
                name = Some(file.clone());
                PictureContent::Beside(vec![file])
            }
        };
        Ok(ExchangePicture {
            name: name.unwrap_or_else(|| image.index().to_string()),
            content,
        })
    }
}

/// The text of a file, without the mark before it.
fn json(content: &[u8]) -> &[u8] {
    let content = content.strip_prefix(TEXT_MARK).unwrap_or(content);
    content.trim_ascii_start()
}

fn read_buffer(
    buffer: &Buffer,
    blob: &mut Option<Vec<u8>>,
    file: &SourceFile<'_>,
) -> Result<BufferData, DecodeError> {
    let content = match buffer.source() {
        BufferSource::Bin => blob.take().ok_or(gltf::Error::MissingBlob)?,
        BufferSource::Uri(uri) if uri.starts_with(INSIDE) => inside(uri)?,
        BufferSource::Uri(uri) => file.neighbour(&[file_name(uri)])?,
    };
    if content.len() < buffer.length() {
        return Err(DecodeError::Gltf(gltf::Error::BufferLength {
            buffer: buffer.index(),
            expected: buffer.length(),
            actual: content.len(),
        }));
    }
    Ok(BufferData(content))
}

/// The data an address holds.
fn inside(uri: &str) -> Result<Vec<u8>, gltf::Error> {
    BufferData::from_source(BufferSource::Uri(uri), None).map(|data| data.0)
}

/// The file an address leads to.
fn file_name(uri: &str) -> String {
    urlencoding::decode(uri).map_or_else(|_| uri.to_owned(), |name| name.into_owned())
}
