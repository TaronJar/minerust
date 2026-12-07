/// Stable numeric identifiers for block types stored in chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum BlockId {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Sand = 4,
    Water = 5,
    OakLog = 6,
    OakLeaves = 7,
}

impl BlockId {
    /// Number of block types currently defined by MinERust.
    pub const COUNT: usize = 8;
}
