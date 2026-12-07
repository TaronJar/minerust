mod definition;
mod id;

pub use definition::{BlockDefinition, BlockRenderType};
pub use id::BlockId;

/// Returns the static definition for a block type.
pub const fn get_definition(block: BlockId) -> &'static BlockDefinition {
    definition::get(block)
}
