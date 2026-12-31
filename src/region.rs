//! The biomes. Their list is the one of Dwarf Fortress. Two more look different on the ground:
//! mountains under snow, and beaches.

use crate::world::Terrain;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    Temperate,
    Tropical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Salt {
    Fresh,
    Brackish,
    Salty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Water {
    Arctic,
    Temperate,
    Tropical,
}

/// What a column looks like on the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    Mountain,
    /// A mountain that keeps its snow.
    Snow,
    Glacier,
    Tundra,
    Taiga,
    Conifers(Zone),
    Broadleaf,
    DryBroadleaf,
    MoistBroadleaf,
    Grassland(Zone),
    Savanna(Zone),
    Shrubland(Zone),
    /// Soaked ground with reeds, next to the sea if it is salty.
    Marsh(Zone, Salt),
    /// Soaked ground with trees.
    Swamp(Zone, Salt),
    Mangrove,
    SandDesert,
    Wasteland,
    Badlands,
    Beach,
    Lake(Zone, Salt),
    Ocean(Water),
}

use Salt::{Brackish, Fresh, Salty};
use Zone::{Temperate, Tropical};

impl Region {
    pub const ALL: [Self; 38] = [
        Self::Mountain,
        Self::Snow,
        Self::Glacier,
        Self::Tundra,
        Self::Taiga,
        Self::Conifers(Temperate),
        Self::Conifers(Tropical),
        Self::Broadleaf,
        Self::DryBroadleaf,
        Self::MoistBroadleaf,
        Self::Grassland(Temperate),
        Self::Grassland(Tropical),
        Self::Savanna(Temperate),
        Self::Savanna(Tropical),
        Self::Shrubland(Temperate),
        Self::Shrubland(Tropical),
        Self::Marsh(Temperate, Fresh),
        Self::Marsh(Temperate, Salty),
        Self::Marsh(Tropical, Fresh),
        Self::Marsh(Tropical, Salty),
        Self::Swamp(Temperate, Fresh),
        Self::Swamp(Temperate, Salty),
        Self::Swamp(Tropical, Fresh),
        Self::Swamp(Tropical, Salty),
        Self::Mangrove,
        Self::SandDesert,
        Self::Wasteland,
        Self::Badlands,
        Self::Beach,
        Self::Lake(Temperate, Fresh),
        Self::Lake(Temperate, Brackish),
        Self::Lake(Temperate, Salty),
        Self::Lake(Tropical, Fresh),
        Self::Lake(Tropical, Brackish),
        Self::Lake(Tropical, Salty),
        Self::Ocean(Water::Arctic),
        Self::Ocean(Water::Temperate),
        Self::Ocean(Water::Tropical),
    ];

    /// The tree that is most common there.
    pub const fn tree(self) -> Terrain {
        match self {
            Self::Broadleaf
            | Self::Grassland(Temperate)
            | Self::Savanna(Temperate)
            | Self::Shrubland(Temperate)
            | Self::Marsh(Temperate, _)
            | Self::Swamp(Temperate, _) => Terrain::Oak,
            Self::DryBroadleaf
            | Self::Grassland(Tropical)
            | Self::Savanna(Tropical)
            | Self::Shrubland(Tropical)
            | Self::Wasteland => Terrain::Acacia,
            Self::MoistBroadleaf
            | Self::Marsh(Tropical, _)
            | Self::Swamp(Tropical, _)
            | Self::Beach => Terrain::Palm,
            Self::Mangrove => Terrain::Mangrove,
            Self::SandDesert | Self::Badlands => Terrain::Cactus,
            _ => Terrain::Pine,
        }
    }

    /// The tree that grows in groups among the others.
    pub const fn other_tree(self) -> Terrain {
        match self {
            Self::Broadleaf => Terrain::Pine,
            Self::DryBroadleaf | Self::MoistBroadleaf | Self::Swamp(Tropical, _) => Terrain::Oak,
            _ => self.tree(),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Mountain => "Mountain",
            Self::Snow => "Snowy mountain",
            Self::Glacier => "Glacier",
            Self::Tundra => "Tundra",
            Self::Taiga => "Taiga",
            Self::Conifers(Temperate) => "Temperate conifer forest",
            Self::Conifers(Tropical) => "Tropical conifer forest",
            Self::Broadleaf => "Temperate broadleaf forest",
            Self::DryBroadleaf => "Tropical dry forest",
            Self::MoistBroadleaf => "Tropical moist forest",
            Self::Grassland(Temperate) => "Temperate grassland",
            Self::Grassland(Tropical) => "Tropical grassland",
            Self::Savanna(Temperate) => "Temperate savanna",
            Self::Savanna(Tropical) => "Tropical savanna",
            Self::Shrubland(Temperate) => "Temperate shrubland",
            Self::Shrubland(Tropical) => "Tropical shrubland",
            Self::Marsh(Temperate, Salty) => "Temperate salt marsh",
            Self::Marsh(Temperate, _) => "Temperate marsh",
            Self::Marsh(Tropical, Salty) => "Tropical salt marsh",
            Self::Marsh(Tropical, _) => "Tropical marsh",
            Self::Swamp(Temperate, Salty) => "Temperate salt swamp",
            Self::Swamp(Temperate, _) => "Temperate swamp",
            Self::Swamp(Tropical, Salty) => "Tropical salt swamp",
            Self::Swamp(Tropical, _) => "Tropical swamp",
            Self::Mangrove => "Mangrove swamp",
            Self::SandDesert => "Sand desert",
            Self::Wasteland => "Rocky wasteland",
            Self::Badlands => "Badlands",
            Self::Beach => "Beach",
            Self::Lake(Temperate, Fresh) => "Temperate lake",
            Self::Lake(Temperate, Brackish) => "Temperate brackish lake",
            Self::Lake(Temperate, Salty) => "Temperate salt lake",
            Self::Lake(Tropical, Fresh) => "Tropical lake",
            Self::Lake(Tropical, Brackish) => "Tropical brackish lake",
            Self::Lake(Tropical, Salty) => "Tropical salt lake",
            Self::Ocean(Water::Arctic) => "Arctic ocean",
            Self::Ocean(Water::Temperate) => "Temperate ocean",
            Self::Ocean(Water::Tropical) => "Tropical ocean",
        }
    }

    pub const fn ocean(self) -> bool {
        matches!(self, Self::Ocean(_))
    }

    pub const fn lake(self) -> bool {
        matches!(self, Self::Lake(..))
    }

    pub const fn wetland(self) -> bool {
        matches!(self, Self::Marsh(..) | Self::Swamp(..) | Self::Mangrove)
    }

    pub const fn woods(self) -> bool {
        matches!(
            self,
            Self::Taiga
                | Self::Conifers(_)
                | Self::Broadleaf
                | Self::DryBroadleaf
                | Self::MoistBroadleaf
        )
    }

    /// Open land with grass or low bushes.
    pub const fn open_land(self) -> bool {
        matches!(
            self,
            Self::Grassland(_) | Self::Savanna(_) | Self::Shrubland(_)
        )
    }

    pub const fn peak(self) -> bool {
        matches!(self, Self::Mountain | Self::Snow)
    }

    /// Whether its standing water cannot be drunk.
    pub const fn salty(self) -> bool {
        matches!(
            self,
            Self::Ocean(_)
                | Self::Mangrove
                | Self::Marsh(_, Salty)
                | Self::Swamp(_, Salty)
                | Self::Lake(_, Brackish | Salty)
        )
    }
}
