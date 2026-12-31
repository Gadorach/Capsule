use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

const RANGE_SIZE: u32 = 4;
const POINTER_SIZE: u32 = 4;
/// Size of the first and last piece of a kind.
const KIND_SIZE: u32 = 2;
/// Kinds of decor: what fills something, then what fills nothing.
const SOLID: u32 = 0;
const FLAT: u32 = 1;
/// Groups of volumes of a piece.
const GROUP_COUNT: u32 = 2;
/// Group of what fills nothing.
const NO_GROUP: u8 = 0xff;

/// The pieces of the stages that fill something.
pub(super) struct DecorTable<'a> {
    pub(super) executable: &'a DolExecutable,
    /// First and last piece of each kind of decor of each stage.
    pub(super) pieces: Address,
    /// Where the groups of volumes of the pieces of each stage are.
    pub(super) volumes: Address,
}

impl DecorTable<'_> {
    /// Every piece of the decor of a stage.
    pub(super) fn pieces(&self, stage: u32) -> Result<Vec<usize>, DolExecutableError> {
        let (solid, flat) = (self.range(stage, SOLID)?, self.range(stage, FLAT)?);
        Ok(solid.chain(flat).map(usize::from).collect())
    }

    /// The pieces of a kind, a stage without any starting before the first one.
    fn range(&self, stage: u32, kind: u32) -> Result<impl Iterator<Item = u8> + use<>, DolExecutableError> {
        let range = self.pieces.offset(stage * RANGE_SIZE + kind * KIND_SIZE);
        let (first, last) = (self.executable.i8(range)?, self.executable.i8(range.offset(1))?);
        Ok((first..=last).filter_map(|piece| u8::try_from(piece).ok()))
    }

    /// The pieces of a stage, each with its groups of volumes.
    pub(super) fn read(&self, stage: u32) -> Result<Vec<(usize, Vec<usize>)>, DolExecutableError> {
        let Some(groups) = self
            .executable
            .pointer(self.volumes.offset(stage * POINTER_SIZE))?
        else {
            return Ok(Vec::new());
        };
        self.range(stage, SOLID)?
            .map(|piece| {
                let groups = (0..GROUP_COUNT).map(|group| {
                    let address = groups.offset(u32::from(piece) * GROUP_COUNT + group);
                    self.executable.u8(address)
                });
                let groups = groups.collect::<Result<Vec<_>, _>>()?;
                let groups = groups.into_iter().filter(|&group| group != NO_GROUP);
                Ok((piece.into(), groups.map(usize::from).collect()))
            })
            .collect()
    }
}
