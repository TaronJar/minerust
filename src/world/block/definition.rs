use super::BlockId;

/// Describes how a block should eventually be submitted to the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockRenderType {
    /// Does not produce visible geometry.
    None,
    /// Opaque geometry, such as stone or dirt.
    Opaque,
    /// Transparent geometry, such as water.
    Transparent,
}

/// Static gameplay and rendering properties shared by every block of a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockDefinition {
    pub id: BlockId,
    pub name: &'static str,
    pub is_solid: bool,
    pub is_replaceable: bool,
    pub render_type: BlockRenderType,
}

const DEFINITIONS: [BlockDefinition; BlockId::COUNT] = [
    BlockDefinition {
        id: BlockId::Air,
        name: "Air",
        is_solid: false,
        is_replaceable: true,
        render_type: BlockRenderType::None,
    },
    BlockDefinition {
        id: BlockId::Grass,
        name: "Grass",
        is_solid: true,
        is_replaceable: false,
        render_type: BlockRenderType::Opaque,
    },
    BlockDefinition {
        id: BlockId::Dirt,
        name: "Dirt",
        is_solid: true,
        is_replaceable: false,
        render_type: BlockRenderType::Opaque,
    },
    BlockDefinition {
        id: BlockId::Stone,
        name: "Stone",
        is_solid: true,
        is_replaceable: false,
        render_type: BlockRenderType::Opaque,
    },
    BlockDefinition {
        id: BlockId::Sand,
        name: "Sand",
        is_solid: true,
        is_replaceable: false,
        render_type: BlockRenderType::Opaque,
    },
    BlockDefinition {
        id: BlockId::Water,
        name: "Water",
        is_solid: false,
        is_replaceable: true,
        render_type: BlockRenderType::Transparent,
    },
    BlockDefinition {
        id: BlockId::OakLog,
        name: "Oak Log",
        is_solid: true,
        is_replaceable: false,
        render_type: BlockRenderType::Opaque,
    },
    BlockDefinition {
        id: BlockId::OakLeaves,
        name: "Oak Leaves",
        is_solid: true,
        is_replaceable: false,
        render_type: BlockRenderType::Opaque,
    },
];

pub(super) const fn get(block: BlockId) -> &'static BlockDefinition {
    &DEFINITIONS[block as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_id_resolves_to_its_definition() {
        for (index, definition) in DEFINITIONS.iter().enumerate() {
            assert_eq!(definition.id as usize, index);
            assert_eq!(get(definition.id).name, definition.name);
        }
    }

    #[test]
    fn air_is_non_solid_and_not_rendered() {
        let air = get(BlockId::Air);

        assert!(!air.is_solid);
        assert!(air.is_replaceable);
        assert_eq!(air.render_type, BlockRenderType::None);
    }

    #[test]
    fn water_is_non_solid_and_transparent() {
        let water = get(BlockId::Water);

        assert!(!water.is_solid);
        assert_eq!(water.render_type, BlockRenderType::Transparent);
    }

    #[test]
    fn terrain_blocks_are_solid_and_opaque() {
        for block in [BlockId::Grass, BlockId::Dirt, BlockId::Stone, BlockId::Sand, BlockId::OakLog, BlockId::OakLeaves] {
            let definition = get(block);

            assert!(definition.is_solid);
            assert_eq!(definition.render_type, BlockRenderType::Opaque);
        }
    }
}
