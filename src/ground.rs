//! The colors of the ground. Each biome has its own for every season.

use crate::{
    region::{Region, Salt, Water, Zone},
    sky::Band,
    world::Province,
};

/// The color of fresh water.
pub const FRESH: u32 = 0x39_9e_ad;

/// The color of the water of a river or a lake. Salt lakes are pale and milky.
pub const fn water_color(salt: Salt) -> u32 {
    match salt {
        Salt::Fresh => FRESH,
        Salt::Brackish => 0x4c_90_84,
        Salt::Salty => 0x8c_bc_a8,
    }
}

pub const SNOW: u32 = 0xee_f3_f7;

/// The ground of a biome when it grows, in a drought, in the cold, and when the leaves turn.
struct Tones {
    lush: u32,
    dry: u32,
    cold: u32,
    autumn: u32,
}

const fn tones(region: Region) -> Option<Tones> {
    let [lush, dry, cold, autumn] = match region {
        Region::Tundra => [0x98_a8_78, 0xb0_a8_88, 0xa4_98_80, 0xb4_6c_42],
        Region::Taiga => [0x5c_88_70, 0x8e_90_68, 0x7a_7b_68, 0xa4_90_50],
        Region::Conifers(Zone::Temperate) => [0x4a_7c_4a, 0x8c_8a_58, 0x6a_6f_50, 0x84_7c_4a],
        Region::Conifers(Zone::Tropical) => [0x74_a0_54, 0xb6_a2_5c, 0x90_90_5c, 0xa0_94_54],
        Region::Broadleaf => [0x6a_a0_3e, 0xb0_a0_5c, 0x8e_7a_54, 0xc2_84_3c],
        Region::DryBroadleaf => [0x86_9e_38, 0xca_a4_5a, 0xaa_8e_58, 0xc0_8c_48],
        Region::MoistBroadleaf => [0x34_86_3c, 0x7c_94_46, 0x6c_80_48, 0x7c_8a_44],
        Region::Grassland(Zone::Temperate) => [0x9c_cc_60, 0xd2_c0_78, 0xb6_a4_76, 0xc6_b2_68],
        Region::Grassland(Zone::Tropical) => [0x92_c2_46, 0xe0_c0_65, 0xc0_a8_6a, 0xd0_b0_5c],
        Region::Savanna(Zone::Temperate) => [0xae_bc_68, 0xce_b0_70, 0xa8_96_6a, 0xba_9e_58],
        Region::Savanna(Zone::Tropical) => [0xa6_b4_48, 0xde_aa_54, 0xb8_96_60, 0xca_9c_50],
        Region::Shrubland(Zone::Temperate) => [0x8c_a0_74, 0xbc_a8_7e, 0x98_8a_6c, 0xa8_8e_60],
        Region::Shrubland(Zone::Tropical) => [0x94_9a_52, 0xca_9c_65, 0xa4_88_62, 0xb8_90_58],
        Region::Marsh(Zone::Temperate, Salt::Salty) => {
            [0x8e_9c_8a, 0xa8_9e_80, 0x9a_8e_7c, 0xa8_68_5c]
        }
        Region::Marsh(Zone::Temperate, _) => [0x74_98_62, 0xa8_a0_6a, 0x98_88_62, 0xb2_90_4e],
        Region::Marsh(Zone::Tropical, Salt::Salty) => {
            [0x7c_96_70, 0xac_9c_70, 0x94_8a_6c, 0xa4_7c_5a]
        }
        Region::Marsh(Zone::Tropical, _) => [0x60_a0_50, 0xaa_a4_58, 0x8c_8c_5a, 0xa0_94_54],
        Region::Swamp(Zone::Temperate, Salt::Salty) => {
            [0x70_80_66, 0x90_88_66, 0x80_78_62, 0x98_74_52]
        }
        Region::Swamp(Zone::Temperate, _) => [0x60_78_44, 0x8c_86_58, 0x74_6c_50, 0xa0_70_40],
        Region::Swamp(Zone::Tropical, Salt::Salty) => {
            [0x54_7c_60, 0x82_86_5c, 0x70_78_5a, 0x7c_7c_54]
        }
        Region::Swamp(Zone::Tropical, _) => [0x44_70_38, 0x7c_82_48, 0x68_70_48, 0x78_78_44],
        Region::Mangrove => [0x46_66_54, 0x6a_72_54, 0x5e_66_54, 0x66_6c_50],
        // The desert only turns green after the rain, and never for long.
        Region::Wasteland => [0xa6_a6_70, 0xbc_a8_8c, 0xac_a0_8e, 0xb4_a0_80],
        Region::Badlands => [0xb4_96_5c, 0xc6_86_5a, 0xb4_84_65, 0xbe_84_58],
        Region::SandDesert => [0xd4_c8_7c, 0xe6_cc_8c, 0xdc_c8_96, 0xe0_c8_8c],
        Region::Mountain
        | Region::Snow
        | Region::Glacier
        | Region::Beach
        | Region::Lake(..)
        | Region::Ocean(_) => return None,
    };
    Some(Tones {
        lush,
        dry,
        cold,
        autumn,
    })
}

/// The color of a biome on a map, without its season.
pub fn region_color(region: Region, province: Province, shade: u8) -> u32 {
    if let Some(tones) = tones(region) {
        // A map shows a year, and half of it is dry in the open lands of the tropics.
        let dry = match region {
            Region::Wasteland | Region::Badlands | Region::SandDesert => 1.0,
            Region::Grassland(Zone::Tropical)
            | Region::Savanna(Zone::Tropical)
            | Region::Shrubland(Zone::Tropical) => 0.5,
            _ => 0.0,
        };
        return shaded(mix(tones.lush, tones.dry, dry), shade);
    }
    let base: u32 = match region {
        // Bare ground has the color of the rock below.
        Region::Mountain => match province {
            Province::Belt => 0x8f_9a_a3,
            Province::Lava => 0x74_74_7a,
            Province::Shield => 0xb9_9a_92,
            Province::Basin => 0xb0_a4_92,
        },
        Region::Snow => 0xe2_e8_ec,
        Region::Glacier => 0xd3_e8_f2,
        Region::Lake(_, salt) => return water_color(salt),
        Region::Ocean(Water::Arctic) => return 0x35_5f_80,
        Region::Ocean(Water::Temperate) => return 0x25_66_92,
        Region::Ocean(Water::Tropical) => return 0x1f_7c_a4,
        _ => 0xf0_e4_c0,
    };
    shaded(base, shade)
}

/// The color of the ground of a biome on the present day.
pub fn ground_color(region: Region, province: Province, shade: u8, band: &Band) -> u32 {
    let Some(tones) = tones(region) else {
        return region_color(region, province, shade);
    };
    let chill = band.chill();
    let still = mix(tones.dry, tones.cold, chill);
    // The first grass of the spring is the brightest.
    let lush = mix(tones.lush, 0xb0_dc_5c, band.fresh * 0.3);
    let color = mix(still, lush, band.green.sqrt());
    let turned = band.gold * chill.mul_add(-0.6, 1.0);
    shaded(mix(color, tones.autumn, turned * 0.8), shade)
}

/// The sea where its bottom is close.
pub const fn shallow_color(region: Region) -> u32 {
    match region {
        Region::Ocean(Water::Arctic) => 0x4a_78_96,
        Region::Ocean(Water::Tropical) => 0x3f_a6_b8,
        _ => 0x35_87_ae,
    }
}

pub const fn pick([a, b, c]: [u32; 3], shade: u8) -> u32 {
    match shade {
        0..85 => a,
        85..170 => b,
        _ => c,
    }
}

/// No two tiles next to each other are quite the same.
const fn shaded(base: u32, shade: u8) -> u32 {
    let [_, r, g, b] = base.to_be_bytes();
    let lighter = [
        0,
        r.saturating_add(7),
        g.saturating_add(7),
        b.saturating_add(6),
    ];
    let darker = [
        0,
        r.saturating_sub(7),
        g.saturating_sub(7),
        b.saturating_sub(6),
    ];
    pick(
        [
            base,
            u32::from_be_bytes(lighter),
            u32::from_be_bytes(darker),
        ],
        shade,
    )
}

/// A color between two others.
pub fn mix(from: u32, to: u32, share: f32) -> u32 {
    let [_, red, green, blue] = from.to_be_bytes();
    let [_, more_red, more_green, more_blue] = to.to_be_bytes();
    // The share in parts of 256, by halves.
    let mut part = 0_u16;
    for step in [128_u16, 64, 32, 16, 8, 4, 2, 1] {
        let more = part.saturating_add(step);
        if f32::from(more) <= share.mul_add(256.0, 0.5) {
            part = more;
        }
    }
    let blend = |first: u8, second: u8| {
        let kept = u16::from(first).saturating_mul(256_u16.saturating_sub(part));
        let sum = kept.saturating_add(u16::from(second).saturating_mul(part));
        let [high, _] = sum.saturating_add(127).to_be_bytes();
        high
    };
    u32::from_be_bytes([
        0,
        blend(red, more_red),
        blend(green, more_green),
        blend(blue, more_blue),
    ])
}
