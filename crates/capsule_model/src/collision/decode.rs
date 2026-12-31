use std::collections::HashMap;

use capsule_disc::bytes::{ByteView, OutOfBounds};
use glam::{Vec2, Vec3};

use super::{CollisionMesh, CollisionTriangle};
use crate::DecodeError;
use crate::exchange::ExchangeScene;
use crate::source::{Decode, SourceFile};

const MAGIC: &[u8] = b"STIH";
const CELL_SIZE: usize = 0x08;
const ROWS: usize = 0x10;
const COLUMNS: usize = 0x14;
const ORIGIN: usize = 0x18;
const CELL_TABLE: usize = 0x20;
const TRIANGLES: usize = 0x24;
/// Offsets in the file are relative to this position.
const OFFSET_BASE: usize = 0x08;
const WORD: usize = 4;
const CELL_END: u32 = u32::MAX;

const TRIANGLE_CORNERS: usize = 0x04;
const TRIANGLE_NORMAL: usize = 0x28;
const VECTOR_SIZE: usize = 12;

impl Decode for CollisionMesh {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        if let Some(scene) = ExchangeScene::read(file)? {
            return scene.collisions();
        }
        let view = ByteView::new(file.content);
        if view.slice(0, MAGIC.len())? != MAGIC {
            return Err(DecodeError::NotACollisionMesh);
        }
        let mut mesh = Self {
            origin: Vec2::new(view.i32(ORIGIN)? as f32, view.i32(ORIGIN + WORD)? as f32),
            cell_size: view.u32(CELL_SIZE)? as f32,
            rows: view.size(ROWS)?,
            columns: view.size(COLUMNS)?,
            triangles: Vec::new(),
            cells: Vec::new(),
        };
        let cell_table = view.size(CELL_TABLE)? + OFFSET_BASE;
        let triangles = view.size(TRIANGLES)? + OFFSET_BASE;
        let mut positions = HashMap::new();
        for cell in 0..mesh.rows.saturating_mul(mesh.columns) {
            let mut list = view.size(cell_table + cell * WORD)? + OFFSET_BASE;
            let mut indices = Vec::new();
            loop {
                let offset = view.u32(list)?;
                if offset == CELL_END {
                    break;
                }
                let index = match positions.get(&offset) {
                    Some(&index) => index,
                    None => {
                        mesh.triangles
                            .push(read_triangle(view, triangles + offset as usize)?);
                        positions.insert(offset, mesh.triangles.len() - 1);
                        mesh.triangles.len() - 1
                    }
                };
                indices.push(index);
                list += WORD;
            }
            mesh.cells.push(indices);
        }
        Ok(mesh)
    }
}

fn read_triangle(view: ByteView, offset: usize) -> Result<CollisionTriangle, OutOfBounds> {
    let vector = |field: usize| view.vector3(offset + field).map(Vec3::from_array);
    Ok(CollisionTriangle {
        corners: [
            vector(TRIANGLE_CORNERS)?,
            vector(TRIANGLE_CORNERS + VECTOR_SIZE)?,
            vector(TRIANGLE_CORNERS + 2 * VECTOR_SIZE)?,
        ],
        normal: vector(TRIANGLE_NORMAL)?,
    })
}
