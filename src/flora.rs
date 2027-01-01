//! The plants, and where each one lives. They are plants of the Earth. Their ranges of temperature
//! and of water are rounded from where they grow there.
//!
//! The acidity that each one stands comes from `EcoCrop` (FAO) for about 210 kinds and from the PLANTS
//! database (USDA) for about 40. That of the others is a guess from the soils where they usually
//! grow. What the litter does follows the comparisons of trees by Reich (2005), Augusto (2002) and
//! Hong (2018), and is a guess for the other plants, from their relatives.
//!
//! The days under water come from classes: the drainage that `EcoCrop` gives for about 215 kinds and
//! the tolerance of roots without air in the PLANTS database for about 43. Intolerant trees suffer
//! after one or two weeks of their growing season, and tolerant ones after months (Whitlow and Harris
//! 1979, Ball 2024). That of the others is a guess from where they grow.

use crate::plants::{
    Form::{
        Baobab, Birch, Bush, Candelabra, Cane, Column, Cone, Eucalypt, Fern, Flower, Fronds, Giant,
        Globe, Grain, Heath, Joshua, Moss, Mushroom, Pads, Palm, Pine, Reed, Rosette, Round,
        Stilts, Tuft, Umbrella, Vine, Weeping,
    },
    Home::{
        Alpine, Bank, Beach, Conifer, DryWoods, Dunes, Grass, Leafy, Marsh, Rain, Salt, Savanna,
        Scrub, Stony, Swamp, Taiga, Tide, TropPine, Tundra,
    },
    Seeds, Sheds, Species,
    lands::{AFRICA, ALL, EURASIA, INDIES, NORTH, OCEANIA, SOUTH},
};

/// The order matters: a plant is known by its place in this list.
pub static SPECIES: [Species; 342] = [
    Species::new("Oak", Round, &[Leafy, Grass, Savanna, Swamp], 0x4a_7a_34)
        .climate((-12.0, 7.0), (17.0, 27.0), (1.1, 4.0))
        .common(1.2)
        .grows(28.0, 400, 0.3)
        .sows(Seeds::Fall)
        .soil([4.0, 4.8, 7.0, 8.0])
        .litter(4.9, 0.4)
        .soak(90.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc0_80_30)
        .fruits(9, 10, 0x8a_5a_30),
    Species::new("Beech", Round, &[Leafy], 0x5b_8a_3c)
        .climate((-6.0, 6.0), (15.0, 23.0), (1.7, 6.0))
        .common(1.0)
        .grows(32.0, 280, 0.07)
        .sows(Seeds::Fall)
        .soil([3.6, 4.5, 7.2, 8.2])
        .litter(5.3, 0.45)
        .soak(10.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_7a_3a),
    Species::new("Maple", Round, &[Leafy], 0x5a_8c_3a)
        .climate((-16.0, 4.0), (17.0, 26.0), (1.6, 5.0))
        .common(1.0)
        .grows(26.0, 200, 0.12)
        .sows(Seeds::Wind)
        .soil([5.3, 6.0, 6.5, 7.3])
        .litter(5.6, 0.15)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd0_45_2a),
    Species::new("Birch", Birch, &[Leafy, Taiga, Tundra, Conifer], 0x7d_a2_4c)
        .climate((-32.0, -1.0), (12.0, 22.0), (1.2, 6.0))
        .common(0.9)
        .grows(20.0, 90, 0.55)
        .sows(Seeds::Wind)
        .soil([3.5, 4.3, 6.5, 7.8])
        .litter(5.1, 0.35)
        .soak(150.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xe0_b8_3c),
    Species::new("Aspen", Birch, &[Leafy, Taiga, Conifer], 0x86_a6_56)
        .climate((-30.0, -3.0), (13.0, 22.0), (1.0, 4.0))
        .common(0.7)
        .grows(20.0, 80, 0.55)
        .sows(Seeds::Runners)
        .soil([4.3, 5.5, 7.8, 9.0])
        .litter(5.8, 0.3)
        .soak(25.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xe6_c0_3a),
    Species::new("Ash", Round, &[Leafy, Bank], 0x68_93_4a)
        .climate((-9.0, 6.0), (16.0, 24.0), (1.5, 5.0))
        .common(0.6)
        .grows(32.0, 220, 0.25)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 8.0, 8.5])
        .litter(6.3, 0.05)
        .soak(40.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd2_b8_4a),
    Species::new("Linden", Round, &[Leafy], 0x6c_9a_44)
        .climate((-15.0, 3.0), (16.0, 24.0), (1.4, 4.0))
        .common(0.6)
        .grows(30.0, 400, 0.12)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.0])
        .litter(6.1, 0.2)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd8_c2_4a)
        .blooms(6, 7, 0xe6_e0_a0),
    Species::new("Hornbeam", Round, &[Leafy], 0x55_85_3a)
        .climate((-8.0, 4.0), (17.0, 24.0), (1.4, 4.0))
        .common(0.5)
        .grows(20.0, 150, 0.08)
        .sows(Seeds::Wind)
        .soil([4.0, 5.0, 7.0, 8.0])
        .litter(5.5, 0.35)
        .soak(40.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xcf_ae_40),
    Species::new("Chestnut", Round, &[Leafy], 0x4f_7f_36)
        .climate((-2.0, 8.0), (18.0, 26.0), (1.3, 4.0))
        .common(0.6)
        .grows(30.0, 500, 0.25)
        .sows(Seeds::Fall)
        .soil([4.0, 5.0, 6.0, 7.0])
        .litter(4.8, 0.5)
        .soak(10.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc4_90_38)
        .blooms(6, 7, 0xe2_dc_a0)
        .fruits(9, 10, 0x8a_5a_30),
    Species::new("Walnut", Round, &[Leafy], 0x5f_8c_3c)
        .climate((-8.0, 8.0), (19.0, 28.0), (1.2, 4.0))
        .common(0.4)
        .grows(25.0, 200, 0.45)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.5, 8.3])
        .litter(6.1, 0.15)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xcd_b0_3c),
    Species::new("Hickory", Round, &[Leafy], 0x61_8b_38)
        .climate((-6.0, 9.0), (22.0, 29.0), (1.4, 4.0))
        .common(0.5)
        .grows(32.0, 250, 0.22)
        .sows(Seeds::Fall)
        .soil([4.0, 4.8, 6.5, 7.3])
        .litter(5.6, 0.35)
        .soak(10.0)
        .native(NORTH)
        .sheds(Sheds::Winter)
        .autumn(0xd8_a4_2c),
    Species::new("Magnolia", Round, &[Leafy, Swamp], 0x3c_6e_34)
        .climate((1.0, 14.0), (22.0, 29.0), (1.8, 6.0))
        .common(0.5)
        .grows(22.0, 150, 0.15)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.0, 6.0, 6.5])
        .litter(4.8, 0.6)
        .soak(10.0)
        .native(NORTH | INDIES)
        .blooms(4, 6, 0xf2_e6_ea),
    Species::new("Tulip tree", Round, &[Leafy], 0x6a_9a_40)
        .climate((-5.0, 9.0), (21.0, 28.0), (1.7, 5.0))
        .common(0.5)
        .grows(42.0, 300, 0.45)
        .sows(Seeds::Wind)
        .soil([4.5, 5.0, 6.0, 6.5])
        .litter(5.8, 0.2)
        .soak(10.0)
        .native(NORTH)
        .sheds(Sheds::Winter)
        .autumn(0xdc_b4_3a)
        .blooms(5, 6, 0xe8_c8_60),
    Species::new("Cherry", Round, &[Leafy, Grass], 0x5c_8a_42)
        .climate((-10.0, 6.0), (16.0, 25.0), (1.3, 4.0))
        .common(0.4)
        .grows(20.0, 90, 0.35)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 6.5, 7.0])
        .litter(6.1, 0.15)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_50_34)
        .blooms(4, 4, 0xf4_e2_ea),
    Species::new("Crab apple", Round, &[Leafy, Grass, Scrub], 0x6a_90_48)
        .climate((-14.0, 5.0), (16.0, 25.0), (1.0, 3.0))
        .common(0.3)
        .grows(8.0, 80, 0.4)
        .sows(Seeds::Beasts)
        .soil([4.5, 6.2, 7.0, 8.2])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_9a_40)
        .blooms(4, 5, 0xf2_d4_dc)
        .fruits(9, 10, 0xc8_44_3c),
    Species::new("Elm", Round, &[Leafy, Grass, Bank], 0x5d_8a_40)
        .climate((-18.0, 6.0), (17.0, 27.0), (1.0, 3.0))
        .common(0.4)
        .grows(30.0, 250, 0.2)
        .sows(Seeds::Wind)
        .soil([5.0, 5.8, 7.2, 8.0])
        .litter(6.1, 0.15)
        .soak(40.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd6_b0_40),
    Species::new("Sugi cedar", Cone, &[Conifer, Leafy], 0x2f_66_40)
        .climate((-2.0, 8.0), (20.0, 28.0), (2.2, 9.0))
        .common(0.5)
        .grows(45.0, 800, 0.2)
        .stout(3.6)
        .sows(Seeds::Wind)
        .soil([4.5, 5.0, 6.5, 7.5])
        .litter(4.9, 0.5)
        .soak(14.0)
        .native(EURASIA | INDIES),
    Species::new("Ginkgo", Round, &[Leafy], 0x7a_9e_48)
        .climate((-4.0, 8.0), (22.0, 29.0), (1.6, 5.0))
        .common(0.25)
        .grows(30.0, 900, 0.35)
        .stout(3.0)
        .sows(Seeds::Fall)
        .soil([5.2, 5.8, 6.9, 7.5])
        .litter(5.9, 0.2)
        .soak(10.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xec_c8_33),
    Species::new("Alder", Round, &[Swamp, Bank, Marsh], 0x4c_7a_40)
        .climate((-14.0, 5.0), (15.0, 23.0), (1.3, 6.0))
        .common(1.0)
        .feeds()
        .grows(20.0, 90, 0.45)
        .sows(Seeds::Water)
        .soil([4.4, 5.1, 6.5, 7.2])
        .litter(5.0, 0.1)
        .soak(150.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0x8a_8a_44),
    Species::new("Willow", Weeping, &[Bank, Swamp, Marsh], 0x8f_ae_58)
        .climate((-18.0, 9.0), (15.0, 28.0), (0.8, 6.0))
        .common(1.0)
        .grows(18.0, 80, 0.55)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.0])
        .litter(5.9, 0.2)
        .soak(150.0)
        .native(NORTH | EURASIA | AFRICA)
        .sheds(Sheds::Winter)
        .autumn(0xd8_c4_58),
    Species::new("Poplar", Column, &[Bank, Grass], 0x7a_9c_4c)
        .climate((-20.0, 8.0), (17.0, 30.0), (0.6, 3.0))
        .common(0.6)
        .grows(30.0, 100, 0.6)
        .sows(Seeds::Wind)
        .soil([5.2, 5.8, 7.2, 7.8])
        .litter(6.6, 0.25)
        .soak(60.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xe4_c2_38),
    Species::new("Bald cypress", Cone, &[Swamp], 0x7c_9a_50)
        .climate((1.0, 14.0), (24.0, 30.0), (1.4, 6.0))
        .common(1.4)
        .grows(35.0, 800, 0.35)
        .stout(3.2)
        .sows(Seeds::Water)
        .soil([4.5, 5.5, 7.0, 8.5])
        .litter(5.0, 0.55)
        .soak(150.0)
        .native(NORTH)
        .sheds(Sheds::Winter)
        .autumn(0xb8_68_3a),
    Species::new("Swamp tupelo", Round, &[Swamp], 0x4d_7a_3c)
        .climate((0.0, 13.0), (23.0, 29.0), (1.5, 6.0))
        .common(0.8)
        .grows(28.0, 300, 0.3)
        .sows(Seeds::Water)
        .soil([4.5, 4.8, 5.4, 5.7])
        .litter(4.7, 0.5)
        .soak(200.0)
        .native(NORTH)
        .sheds(Sheds::Winter)
        .autumn(0xc4_44_33),
    Species::new(
        "Holm oak",
        Round,
        &[Leafy, Scrub, Savanna, Conifer],
        0x4c_66_38,
    )
    .climate((2.0, 12.0), (21.0, 30.0), (0.6, 1.7))
    .common(1.2)
    .grows(18.0, 500, 0.15)
    .sows(Seeds::Fall)
    .soil([5.5, 6.0, 7.0, 7.5])
    .litter(5.6, 0.5)
    .soak(7.0)
    .native(EURASIA)
    .fruits(10, 12, 0x8a_5a_30),
    Species::new("Cork oak", Round, &[Savanna, Leafy, Scrub], 0x5d_74_44)
        .climate((4.0, 12.0), (21.0, 30.0), (0.7, 1.7))
        .common(0.7)
        .grows(17.0, 250, 0.35)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 7.0, 8.2])
        .litter(5.1, 0.5)
        .soak(30.0)
        .native(EURASIA),
    Species::new("Olive", Round, &[Scrub, Savanna], 0x8a_9a_72)
        .climate((3.0, 13.0), (22.0, 32.0), (0.4, 1.4))
        .common(0.9)
        .grows(9.0, 800, 0.4)
        .sows(Seeds::Beasts)
        .soil([5.3, 6.0, 7.0, 8.5])
        .litter(6.7, 0.3)
        .soak(10.0)
        .native(EURASIA | AFRICA)
        .fruits(10, 12, 0x4a_3a_4c),
    Species::new(
        "Italian cypress",
        Column,
        &[Scrub, Conifer, Leafy],
        0x36_58_3a,
    )
    .climate((2.0, 12.0), (21.0, 31.0), (0.5, 1.5))
    .common(0.5)
    .grows(25.0, 500, 0.4)
    .sows(Seeds::Wind)
    .soil([5.5, 6.5, 7.8, 8.5])
    .litter(5.9, 0.6)
    .soak(7.0)
    .native(EURASIA),
    Species::new(
        "Stone pine",
        Umbrella,
        &[Conifer, Scrub, Beach, Savanna],
        0x4a_74_40,
    )
    .climate((3.0, 13.0), (21.0, 30.0), (0.5, 1.6))
    .common(0.8)
    .grows(20.0, 200, 0.5)
    .sows(Seeds::Fall)
    .soil([4.5, 5.3, 7.5, 8.3])
    .litter(5.0, 0.75)
    .soak(10.0)
    .native(EURASIA),
    Species::new("Aleppo pine", Cone, &[Conifer, Scrub], 0x62_82_48)
        .climate((3.0, 13.0), (22.0, 32.0), (0.4, 1.4))
        .common(0.8)
        .grows(17.0, 130, 0.6)
        .sows(Seeds::Wind)
        .soil([4.5, 5.5, 7.5, 8.5])
        .litter(5.8, 0.7)
        .soak(10.0)
        .native(EURASIA),
    Species::new("Carob", Round, &[Scrub, Savanna], 0x48_69_3a)
        .climate((6.0, 15.0), (23.0, 33.0), (0.4, 1.2))
        .common(0.4)
        .grows(11.0, 200, 0.25)
        .sows(Seeds::Beasts)
        .soil([5.0, 6.0, 7.5, 9.0])
        .litter(6.7, 0.3)
        .soak(10.0)
        .native(EURASIA),
    Species::new("Scots pine", Pine, &[Conifer, Taiga, Leafy], 0x4a_76_56)
        .climate((-25.0, 3.0), (14.0, 23.0), (1.0, 4.0))
        .common(1.0)
        .grows(28.0, 300, 0.55)
        .sows(Seeds::Wind)
        .soil([3.5, 4.3, 6.8, 8.0])
        .litter(4.0, 0.75)
        .soak(10.0)
        .native(EURASIA),
    Species::new("Norway spruce", Cone, &[Conifer, Taiga], 0x2c_5a_42)
        .climate((-22.0, 0.0), (12.0, 20.0), (1.4, 7.0))
        .common(1.2)
        .grows(40.0, 300, 0.1)
        .sows(Seeds::Wind)
        .soil([3.5, 4.0, 5.8, 7.0])
        .litter(4.2, 0.8)
        .soak(40.0)
        .native(EURASIA),
    Species::new("Silver fir", Cone, &[Conifer], 0x2a_5a_48)
        .climate((-8.0, 3.0), (13.0, 21.0), (1.8, 8.0))
        .common(0.9)
        .grows(45.0, 400, 0.06)
        .sows(Seeds::Wind)
        .soil([4.0, 5.0, 7.0, 7.8])
        .litter(4.7, 0.55)
        .soak(10.0)
        .native(EURASIA),
    Species::new("Black spruce", Cone, &[Taiga, Swamp, Tundra], 0x33_58_4a)
        .climate((-36.0, -12.0), (10.0, 19.0), (1.0, 6.0))
        .common(1.2)
        .grows(12.0, 180, 0.2)
        .sows(Seeds::Wind)
        .soil([3.5, 4.2, 5.8, 6.5])
        .litter(4.0, 0.85)
        .soak(25.0)
        .native(NORTH),
    Species::new("Siberian larch", Cone, &[Taiga], 0x8a_a8_5c)
        .climate((-50.0, -15.0), (11.0, 20.0), (0.8, 4.0))
        .common(1.6)
        .grows(32.0, 400, 0.6)
        .sows(Seeds::Wind)
        .soil([4.0, 4.5, 7.5, 7.8])
        .litter(4.9, 0.5)
        .soak(14.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xe0_b0_40),
    Species::new("Siberian pine", Cone, &[Taiga, Conifer], 0x35_66_50)
        .climate((-38.0, -12.0), (12.0, 20.0), (1.1, 4.0))
        .common(0.7)
        .grows(30.0, 500, 0.15)
        .sows(Seeds::Beasts)
        .soil([3.8, 4.3, 5.8, 7.0])
        .litter(4.3, 0.7)
        .soak(30.0)
        .native(EURASIA),
    Species::new("Balsam fir", Cone, &[Taiga, Conifer], 0x2f_64_50)
        .climate((-24.0, -6.0), (13.0, 20.0), (1.4, 5.0))
        .common(0.7)
        .grows(18.0, 120, 0.07)
        .sows(Seeds::Wind)
        .soil([3.8, 4.5, 6.0, 7.0])
        .litter(4.3, 0.7)
        .soak(40.0)
        .native(NORTH),
    Species::new(
        "Lodgepole pine",
        Pine,
        &[Conifer, Taiga, Alpine],
        0x4c_7a_54,
    )
    .climate((-18.0, 0.0), (11.0, 22.0), (0.8, 3.0))
    .common(0.8)
    .grows(25.0, 200, 0.6)
    .sows(Seeds::Wind)
    .soil([3.8, 4.5, 6.5, 7.5])
    .litter(4.0, 0.75)
    .soak(25.0)
    .native(NORTH),
    Species::new(
        "Ponderosa pine",
        Pine,
        &[Conifer, Savanna, Scrub],
        0x58_7e_50,
    )
    .climate((-8.0, 6.0), (18.0, 28.0), (0.6, 1.6))
    .common(0.9)
    .grows(40.0, 400, 0.5)
    .sows(Seeds::Wind)
    .soil([4.9, 5.5, 7.5, 9.1])
    .litter(5.1, 0.7)
    .soak(10.0)
    .native(NORTH),
    Species::new("Douglas fir", Cone, &[Conifer], 0x2e_64_46)
        .climate((-6.0, 6.0), (14.0, 24.0), (1.4, 6.0))
        .common(1.0)
        .grows(65.0, 700, 0.3)
        .stout(3.0)
        .sows(Seeds::Wind)
        .soil([4.3, 5.0, 6.7, 7.5])
        .litter(4.3, 0.65)
        .soak(25.0)
        .native(NORTH),
    Species::new("Coast redwood", Cone, &[Conifer], 0x34_68_4a)
        .climate((3.0, 11.0), (13.0, 22.0), (1.4, 6.0))
        .common(0.8)
        .grows(85.0, 1400, 0.1)
        .stout(5.5)
        .sows(Seeds::Wind)
        .soil([5.0, 5.5, 6.5, 7.0])
        .litter(5.0, 0.7)
        .soak(10.0)
        .native(NORTH),
    Species::new("Western hemlock", Cone, &[Conifer], 0x34_70_5a)
        .climate((-5.0, 6.0), (12.0, 20.0), (2.0, 9.0))
        .common(0.8)
        .grows(50.0, 500, 0.06)
        .sows(Seeds::Wind)
        .soil([4.5, 4.9, 5.6, 6.0])
        .litter(4.3, 0.7)
        .soak(10.0)
        .native(NORTH),
    Species::new("Cedar", Umbrella, &[Conifer, Alpine], 0x46_6e_5c)
        .climate((-6.0, 6.0), (16.0, 27.0), (0.7, 2.2))
        .common(0.5)
        .grows(32.0, 800, 0.35)
        .stout(3.0)
        .sows(Seeds::Wind)
        .soil([5.0, 5.5, 6.5, 7.5])
        .litter(5.3, 0.6)
        .soak(14.0)
        .native(EURASIA | AFRICA | INDIES),
    Species::new(
        "Juniper",
        Column,
        &[Scrub, Alpine, Conifer, Stony],
        0x56_74_5c,
    )
    .climate((-14.0, 8.0), (14.0, 29.0), (0.4, 1.4))
    .common(0.6)
    .grows(7.0, 300, 0.5)
    .sows(Seeds::Beasts)
    .soil([4.7, 5.5, 7.2, 8.0])
    .litter(6.2, 0.5)
    .soak(25.0)
    .native(NORTH | EURASIA | AFRICA | INDIES),
    Species::new(
        "Pinyon pine",
        Pine,
        &[Scrub, Conifer, Stony, Savanna],
        0x62_7e_54,
    )
    .climate((-8.0, 5.0), (20.0, 29.0), (0.4, 1.1))
    .common(0.8)
    .grows(9.0, 400, 0.45)
    .sows(Seeds::Beasts)
    .soil([6.5, 7.0, 8.0, 8.5])
    .litter(6.3, 0.55)
    .soak(10.0)
    .native(NORTH),
    Species::new("Dwarf mountain pine", Bush, &[Alpine], 0x3a_64_48)
        .climate((-14.0, 0.0), (8.0, 16.0), (1.0, 9.0))
        .common(1.0)
        .grows(2.5, 200, 0.45)
        .sows(Seeds::Wind)
        .soil([4.0, 5.5, 7.5, 8.3])
        .litter(4.9, 0.7)
        .soak(7.0)
        .native(EURASIA),
    Species::new("Kapok", Giant, &[Rain], 0x3c_7a_38)
        .climate((18.0, 30.0), (23.0, 32.0), (1.5, 9.0))
        .common(0.6)
        .grows(55.0, 250, 0.5)
        .stout(3.2)
        .sows(Seeds::Wind)
        .soil([5.0, 5.5, 6.5, 7.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(SOUTH | AFRICA)
        .blooms(1, 2, 0xf0_d8_c8),
    Species::new("Mahogany", Round, &[Rain, DryWoods], 0x3a_6c_34)
        .climate((16.0, 30.0), (23.0, 33.0), (1.3, 6.0))
        .common(0.7)
        .grows(38.0, 300, 0.25)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(SOUTH | AFRICA),
    Species::new("Brazil nut", Giant, &[Rain], 0x38_6e_30)
        .climate((20.0, 30.0), (24.0, 32.0), (1.8, 9.0))
        .common(0.5)
        .grows(48.0, 700, 0.2)
        .stout(3.0)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 7.0, 8.0])
        .litter(5.1, 0.25)
        .soak(14.0)
        .native(SOUTH),
    Species::new("Strangler fig", Round, &[Rain, Swamp], 0x2f_6a_34)
        .climate((15.0, 30.0), (22.0, 32.0), (1.4, 9.0))
        .common(0.8)
        .grows(28.0, 300, 0.1)
        .stout(3.6)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 7.0, 8.5])
        .litter(6.1, 0.2)
        .soak(40.0)
        .native(SOUTH | INDIES | OCEANIA),
    Species::new("Rubber tree", Round, &[Rain], 0x4b_8a_3c)
        .climate((19.0, 30.0), (24.0, 32.0), (1.9, 9.0))
        .common(0.6)
        .grows(30.0, 100, 0.2)
        .sows(Seeds::Fall)
        .soil([3.5, 4.5, 6.0, 8.0])
        .litter(5.1, 0.25)
        .soak(14.0)
        .native(SOUTH),
    Species::new("Cacao tree", Round, &[Rain], 0x44_7a_34)
        .climate((19.0, 30.0), (23.0, 31.0), (1.9, 9.0))
        .common(0.4)
        .grows(7.0, 80, 0.05)
        .sows(Seeds::Beasts)
        .soil([4.0, 5.0, 6.5, 8.0])
        .litter(5.3, 0.35)
        .soak(14.0)
        .native(SOUTH)
        .fruits(1, 12, 0xc8_78_3a),
    Species::new("Banana", Fronds, &[Rain, Bank], 0x7a_b0_4a)
        .climate((15.0, 30.0), (22.0, 33.0), (1.7, 9.0))
        .common(0.6)
        .grows(5.0, 10, 0.35)
        .sows(Seeds::Runners)
        .soil([4.0, 5.5, 7.5, 8.4])
        .litter(5.7, 0.2)
        .soak(14.0)
        .native(INDIES | OCEANIA | AFRICA)
        .fruits(1, 12, 0xe4_c8_3c),
    Species::new("Tree fern", Fronds, &[Rain, Leafy], 0x5a_9a_48)
        .climate((6.0, 24.0), (14.0, 28.0), (2.0, 9.0))
        .common(0.7)
        .grows(8.0, 150, 0.06)
        .sows(Seeds::Wind)
        .soil([4.0, 4.7, 5.8, 6.5])
        .litter(4.6, 0.5)
        .soak(14.0)
        .native(SOUTH | INDIES | OCEANIA),
    Species::new("Giant bamboo", Cane, &[Rain, DryWoods, Leafy], 0x8c_ae_50)
        .climate((3.0, 27.0), (20.0, 33.0), (1.6, 9.0))
        .common(0.6)
        .grows(22.0, 60, 0.25)
        .sows(Seeds::Runners)
        .soil([4.5, 5.5, 6.5, 7.5])
        .litter(5.2, 0.55)
        .soak(150.0)
        .native(INDIES | SOUTH),
    Species::new("Breadfruit", Round, &[Rain, Beach], 0x4e_8e_3e)
        .climate((20.0, 30.0), (24.0, 32.0), (1.8, 9.0))
        .common(0.4)
        .grows(20.0, 80, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.3, 5.5, 6.5, 8.7])
        .litter(6.1, 0.2)
        .soak(14.0)
        .native(OCEANIA)
        .fruits(1, 12, 0xb8_c8_50),
    Species::new("Coconut palm", Palm, &[Beach], 0x4a_8a_40)
        .climate((19.0, 30.0), (23.0, 33.0), (0.7, 9.0))
        .common(1.4)
        .grows(22.0, 90, 0.5)
        .sows(Seeds::Water)
        .soil([4.3, 5.0, 8.0, 8.7])
        .litter(6.3, 0.35)
        .soak(20.0)
        .native(INDIES | OCEANIA | SOUTH | AFRICA)
        .fruits(1, 12, 0x8a_6a_3c),
    Species::new("Oil palm", Palm, &[Rain, Swamp], 0x3c_7a_38)
        .climate((19.0, 30.0), (24.0, 32.0), (1.6, 9.0))
        .common(0.6)
        .grows(18.0, 120, 0.35)
        .sows(Seeds::Beasts)
        .soil([3.2, 4.5, 6.0, 8.0])
        .litter(4.8, 0.35)
        .soak(14.0)
        .native(AFRICA)
        .fruits(1, 12, 0xc0_50_2c),
    Species::new("Acai palm", Palm, &[Rain, Swamp, Bank], 0x46_88_40)
        .climate((20.0, 30.0), (24.0, 32.0), (1.7, 9.0))
        .common(0.6)
        .grows(20.0, 80, 0.2)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.0, 5.5, 6.5])
        .litter(4.8, 0.35)
        .soak(365.0)
        .native(SOUTH)
        .fruits(7, 12, 0x4a_2c_50),
    Species::new("Sago palm", Palm, &[Swamp, Marsh], 0x5c_94_48)
        .climate((19.0, 30.0), (24.0, 32.0), (1.7, 9.0))
        .common(0.9)
        .grows(12.0, 15, 0.3)
        .sows(Seeds::Runners)
        .soil([4.5, 5.5, 6.5, 8.5])
        .litter(5.2, 0.4)
        .soak(250.0)
        .native(INDIES | OCEANIA),
    Species::new("Raffia palm", Palm, &[Swamp], 0x63_9a_4a)
        .climate((19.0, 30.0), (24.0, 32.0), (1.4, 6.0))
        .common(0.7)
        .grows(14.0, 40, 0.3)
        .sows(Seeds::Water)
        .soil([4.5, 5.0, 6.0, 6.5])
        .litter(4.8, 0.35)
        .soak(365.0)
        .native(AFRICA),
    Species::new("Date palm", Palm, &[Bank, Dunes], 0x74_8c_50)
        .climate((7.0, 22.0), (27.0, 40.0), (0.0, 0.5))
        .common(1.4)
        .grows(20.0, 120, 0.55)
        .sows(Seeds::Beasts)
        .soil([6.0, 6.5, 8.0, 8.5])
        .litter(7.3, 0.3)
        .soak(10.0)
        .native(EURASIA | AFRICA)
        .fruits(8, 10, 0xb4_70_2c),
    Species::new("Doum palm", Palm, &[Bank, Savanna, Stony], 0x7c_94_58)
        .climate((14.0, 27.0), (27.0, 40.0), (0.05, 0.7))
        .common(0.6)
        .grows(14.0, 120, 0.55)
        .sows(Seeds::Beasts)
        .soil([6.0, 6.5, 7.5, 8.5])
        .litter(7.3, 0.3)
        .soak(30.0)
        .native(AFRICA),
    Species::new("Fan palm", Palm, &[Savanna, Swamp, Bank], 0x6c_94_48)
        .climate((14.0, 28.0), (24.0, 35.0), (0.5, 2.0))
        .common(0.7)
        .grows(18.0, 120, 0.45)
        .sows(Seeds::Beasts)
        .soil([4.8, 5.7, 7.5, 8.3])
        .litter(6.3, 0.35)
        .soak(60.0)
        .native(NORTH | SOUTH | AFRICA | INDIES | OCEANIA),
    Species::new("Teak", Round, &[DryWoods], 0x6a_94_40)
        .climate((14.0, 27.0), (25.0, 36.0), (1.0, 2.6))
        .common(1.2)
        .grows(35.0, 250, 0.45)
        .sows(Seeds::Wind)
        .soil([4.5, 6.0, 7.5, 8.5])
        .litter(6.4, 0.25)
        .soak(14.0)
        .native(INDIES)
        .sheds(Sheds::Drought)
        .autumn(0xb0_8a_44)
        .blooms(6, 8, 0xec_e6_d4),
    Species::new("Sal", Round, &[DryWoods], 0x55_88_3c)
        .climate((11.0, 25.0), (25.0, 36.0), (1.2, 3.0))
        .common(1.0)
        .grows(32.0, 200, 0.25)
        .sows(Seeds::Wind)
        .soil([4.5, 5.0, 6.7, 7.5])
        .litter(5.0, 0.35)
        .soak(14.0)
        .native(INDIES)
        .sheds(Sheds::Drought)
        .autumn(0xb4_8c_48),
    Species::new("Rosewood", Round, &[DryWoods, Savanna], 0x5c_88_40)
        .climate((14.0, 27.0), (24.0, 35.0), (0.9, 2.4))
        .common(0.5)
        .feeds()
        .grows(22.0, 200, 0.35)
        .sows(Seeds::Wind)
        .soil([4.5, 5.0, 7.5, 8.5])
        .litter(5.7, 0.1)
        .soak(90.0)
        .native(SOUTH | AFRICA | INDIES)
        .sheds(Sheds::Drought)
        .autumn(0xb8_9a_4c),
    Species::new("Flame tree", Umbrella, &[DryWoods, Savanna], 0x6a_9a_48)
        .climate((14.0, 28.0), (24.0, 35.0), (0.8, 2.2))
        .common(0.5)
        .grows(12.0, 70, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.5, 7.5])
        .litter(5.9, 0.15)
        .soak(10.0)
        .native(AFRICA)
        .sheds(Sheds::Drought)
        .blooms(4, 7, 0xe2_48_2c),
    Species::new("Jacaranda", Round, &[DryWoods, Savanna], 0x74_a0_54)
        .climate((10.0, 22.0), (21.0, 31.0), (0.8, 2.2))
        .common(0.5)
        .grows(17.0, 120, 0.45)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.5])
        .litter(5.9, 0.15)
        .soak(10.0)
        .native(SOUTH)
        .sheds(Sheds::Drought)
        .blooms(4, 6, 0x9a_7a_d0),
    Species::new("Tamarind", Round, &[DryWoods, Savanna, Scrub], 0x5c_84_44)
        .climate((16.0, 28.0), (25.0, 36.0), (0.6, 1.8))
        .common(0.5)
        .grows(20.0, 250, 0.35)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 6.5, 8.5])
        .litter(6.3, 0.2)
        .soak(10.0)
        .native(AFRICA | INDIES)
        .fruits(12, 3, 0x9a_6a_3c),
    Species::new("Trumpet tree", Round, &[DryWoods], 0x72_98_4a)
        .climate((15.0, 27.0), (23.0, 33.0), (0.9, 2.6))
        .common(0.6)
        .grows(25.0, 150, 0.45)
        .sows(Seeds::Wind)
        .soil([4.5, 5.5, 7.0, 8.5])
        .litter(5.9, 0.15)
        .soak(40.0)
        .native(SOUTH)
        .sheds(Sheds::Drought)
        .blooms(2, 4, 0xe8_c0_30),
    Species::new(
        "Umbrella thorn",
        Umbrella,
        &[Savanna, Scrub, DryWoods, Grass],
        0x7c_8a_3a,
    )
    .climate((13.0, 27.0), (23.0, 36.0), (0.35, 1.4))
    .common(1.6)
    .feeds()
    .grows(12.0, 150, 0.55)
    .sows(Seeds::Beasts)
    .soil([6.0, 6.5, 7.5, 8.5])
    .litter(6.3, 0.1)
    .soak(10.0)
    .native(AFRICA)
    .sheds(Sheds::Drought),
    Species::new("Baobab", Baobab, &[Savanna, DryWoods, Scrub], 0x74_90_4a)
        .climate((14.0, 27.0), (24.0, 37.0), (0.35, 1.4))
        .common(0.5)
        .grows(20.0, 1500, 0.5)
        .stout(7.0)
        .sows(Seeds::Beasts)
        .soil([4.3, 5.0, 6.5, 7.5])
        .litter(6.5, 0.15)
        .soak(7.0)
        .native(AFRICA | OCEANIA)
        .sheds(Sheds::Drought)
        .fruits(10, 12, 0xa8_90_60),
    Species::new("Marula", Round, &[Savanna], 0x6e_8e_44)
        .climate((12.5, 25.0), (23.0, 34.0), (0.5, 1.5))
        .common(0.6)
        .grows(14.0, 150, 0.5)
        .sows(Seeds::Beasts)
        .soil([5.0, 6.0, 7.0, 8.0])
        .litter(6.3, 0.2)
        .soak(14.0)
        .native(AFRICA)
        .sheds(Sheds::Drought)
        .fruits(7, 9, 0xd8_c8_4c),
    Species::new("Shea tree", Round, &[Savanna], 0x78_92_4c)
        .climate((18.0, 27.0), (27.0, 37.0), (0.6, 1.6))
        .common(0.6)
        .grows(12.0, 200, 0.5)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.0, 7.0, 8.0])
        .litter(6.3, 0.2)
        .soak(10.0)
        .native(AFRICA)
        .sheds(Sheds::Drought),
    Species::new("Quebracho", Round, &[DryWoods, Scrub], 0x64_7e_44)
        .climate((9.0, 20.0), (24.0, 33.0), (0.5, 1.4))
        .common(0.7)
        .grows(20.0, 300, 0.35)
        .sows(Seeds::Wind)
        .soil([5.5, 6.5, 7.8, 8.5])
        .litter(6.6, 0.25)
        .soak(7.0)
        .native(SOUTH),
    Species::new(
        "Mesquite",
        Umbrella,
        &[Scrub, Stony, Savanna, Bank],
        0x8a_9c_5c,
    )
    .climate((3.0, 18.0), (24.0, 36.0), (0.2, 0.9))
    .common(0.8)
    .feeds()
    .grows(8.0, 120, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.5, 6.5, 7.5, 8.5])
    .litter(6.9, 0.1)
    .soak(30.0)
    .native(NORTH | SOUTH)
    .sheds(Sheds::Drought),
    Species::new(
        "Eucalyptus",
        Eucalypt,
        &[Savanna, Conifer, Leafy, Scrub, Grass],
        0x7e_9c_78,
    )
    .climate((3.0, 22.0), (19.0, 33.0), (0.5, 2.2))
    .common(0.8)
    .grows(40.0, 300, 0.5)
    .sows(Seeds::Wind)
    .soil([5.0, 5.5, 6.5, 7.5])
    .litter(4.8, 0.65)
    .soak(14.0)
    .native(OCEANIA),
    Species::new("Ironbark", Eucalypt, &[Savanna, DryWoods], 0x6c_8c_70)
        .climate((8.0, 24.0), (24.0, 35.0), (0.5, 1.5))
        .common(0.5)
        .grows(28.0, 300, 0.5)
        .sows(Seeds::Wind)
        .soil([5.0, 5.8, 7.5, 8.5])
        .litter(5.2, 0.6)
        .soak(10.0)
        .native(OCEANIA),
    Species::new("Caribbean pine", Pine, &[TropPine, Savanna], 0x54_8a_50)
        .climate((14.0, 27.0), (22.0, 32.0), (1.3, 4.0))
        .common(1.4)
        .grows(28.0, 200, 0.55)
        .sows(Seeds::Wind)
        .soil([4.5, 5.0, 5.5, 6.5])
        .litter(4.0, 0.75)
        .soak(10.0)
        .native(NORTH | SOUTH),
    Species::new("Khasi pine", Pine, &[TropPine], 0x4c_84_50)
        .climate((8.0, 24.0), (17.0, 31.0), (1.0, 5.0))
        .common(1.2)
        .grows(32.0, 200, 0.55)
        .sows(Seeds::Wind)
        .soil([3.5, 4.5, 5.5, 6.5])
        .litter(4.0, 0.75)
        .soak(10.0)
        .native(INDIES),
    Species::new("Araucaria", Umbrella, &[TropPine, Conifer], 0x3e_6c_46)
        .climate((2.0, 20.0), (13.0, 27.0), (1.3, 5.0))
        .common(0.7)
        .grows(40.0, 800, 0.3)
        .sows(Seeds::Beasts)
        .soil([5.0, 5.5, 6.5, 7.5])
        .litter(4.9, 0.6)
        .soak(10.0)
        .native(SOUTH | OCEANIA),
    Species::new("Podocarp", Cone, &[TropPine, Rain, Conifer], 0x3c_6e_4e)
        .climate((5.0, 24.0), (13.0, 28.0), (1.4, 7.0))
        .common(0.6)
        .grows(32.0, 600, 0.2)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 6.5, 7.5])
        .litter(4.8, 0.5)
        .soak(10.0)
        .native(AFRICA | OCEANIA | INDIES),
    Species::new("Red mangrove", Stilts, &[Tide], 0x3c_7c_50)
        .climate((14.0, 30.0), (22.0, 34.0), (0.0, 9.0))
        .common(1.4)
        .grows(15.0, 100, 0.35)
        .sows(Seeds::Water)
        .soil([5.3, 6.3, 7.7, 8.5])
        .litter(6.4, 0.4)
        .soak(365.0)
        .native(NORTH | SOUTH | AFRICA),
    Species::new("Black mangrove", Stilts, &[Tide], 0x55_7f_56)
        .climate((12.0, 30.0), (22.0, 35.0), (0.0, 9.0))
        .common(1.0)
        .grows(14.0, 100, 0.35)
        .sows(Seeds::Water)
        .soil([5.5, 6.5, 7.8, 8.5])
        .litter(6.7, 0.25)
        .soak(250.0)
        .native(NORTH | SOUTH | AFRICA | INDIES | OCEANIA),
    Species::new("Nipa palm", Palm, &[Tide], 0x6a_9a_4c)
        .climate((19.0, 30.0), (24.0, 32.0), (1.2, 9.0))
        .common(0.6)
        .grows(7.0, 50, 0.35)
        .sows(Seeds::Water)
        .soil([5.5, 6.5, 7.5, 8.5])
        .litter(6.7, 0.25)
        .soak(365.0)
        .native(INDIES | OCEANIA),
    Species::new("Saguaro", Candelabra, &[Dunes, Stony], 0x5a_8a_56)
        .climate((5.0, 18.0), (27.0, 38.0), (0.04, 0.5))
        .common(1.0)
        .grows(11.0, 170, 0.45)
        .sows(Seeds::Beasts)
        .soil([7.0, 7.5, 8.5, 9.0])
        .litter(7.7, 0.05)
        .soak(10.0)
        .native(NORTH)
        .blooms(5, 6, 0xf2_ec_dc),
    Species::new("Joshua tree", Joshua, &[Stony, Dunes, Scrub], 0x7a_90_60)
        .climate((1.0, 12.0), (24.0, 34.0), (0.05, 0.55))
        .common(0.7)
        .grows(8.0, 200, 0.55)
        .sows(Seeds::Beasts)
        .soil([6.5, 7.3, 8.3, 9.0])
        .litter(7.5, 0.2)
        .soak(7.0)
        .native(NORTH)
        .blooms(3, 4, 0xe8_e4_c4),
    Species::new(
        "Candelabra tree",
        Candelabra,
        &[Scrub, Stony, Savanna],
        0x5c_8c_5c,
    )
    .climate((12.0, 25.0), (22.0, 34.0), (0.15, 0.8))
    .common(0.5)
    .grows(9.0, 100, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.5, 6.5, 7.8, 8.5])
    .litter(7.5, 0.2)
    .soak(7.0)
    .native(AFRICA),
    Species::new("Saxaul", Round, &[Dunes, Stony], 0x8c_94_68)
        .climate((-18.0, 6.0), (24.0, 36.0), (0.02, 0.4))
        .common(0.9)
        .grows(5.0, 60, 0.6)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.5])
        .litter(8.4, 0.2)
        .soak(10.0)
        .native(EURASIA),
    Species::new("Hazel", Bush, &[Leafy, Conifer, Scrub], 0x6f_9a_48)
        .climate((-14.0, 6.0), (15.0, 24.0), (1.2, 5.0))
        .common(1.0)
        .grows(5.0, 70, 0.14)
        .sows(Seeds::Fall)
        .soil([5.5, 6.0, 6.5, 7.5])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd4_b4_50)
        .fruits(9, 10, 0xa8_78_38)
        .food(),
    Species::new("Hawthorn", Bush, &[Leafy, Scrub, Grass], 0x5c_86_44)
        .climate((-10.0, 7.0), (15.0, 25.0), (0.9, 4.0))
        .common(0.8)
        .grows(5.0, 150, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.8, 5.5, 6.8, 7.5])
        .litter(5.9, 0.2)
        .soak(60.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc0_7a_3c)
        .blooms(5, 5, 0xf4_ee_f0)
        .fruits(9, 11, 0xb8_30_30)
        .food(),
    Species::new("Elder", Bush, &[Leafy, Bank], 0x64_92_4c)
        .climate((-12.0, 6.0), (15.0, 25.0), (1.2, 5.0))
        .common(0.6)
        .grows(5.0, 40, 0.3)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.0, 7.5, 8.0])
        .litter(6.3, 0.1)
        .soak(40.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_b4_54)
        .blooms(5, 6, 0xf2_ee_d8)
        .fruits(8, 9, 0x2c_20_38)
        .food(),
    Species::new(
        "Blackberry",
        Bush,
        &[Leafy, Scrub, Conifer, Bank, Swamp, Grass],
        0x4c_7a_3e,
    )
    .climate((-5.0, 10.0), (15.0, 28.0), (1.0, 5.0))
    .common(1.2)
    .grows(1.7, 15, 0.25)
    .sows(Seeds::Runners)
    .soil([4.5, 5.5, 6.5, 7.8])
    .litter(5.6, 0.25)
    .soak(14.0)
    .native(NORTH | EURASIA | SOUTH)
    .autumn(0xa0_4a_3a)
    .blooms(5, 7, 0xf0_df_e6)
    .fruits(7, 9, 0x2a_1a_36)
    .food(),
    Species::new(
        "Raspberry",
        Bush,
        &[Leafy, Conifer, Taiga, Bank],
        0x6a_98_50,
    )
    .climate((-26.0, 2.0), (12.0, 21.0), (1.2, 5.0))
    .common(0.9)
    .grows(1.6, 12, 0.3)
    .sows(Seeds::Runners)
    .soil([4.5, 5.5, 6.5, 7.8])
    .litter(5.6, 0.25)
    .soak(14.0)
    .native(NORTH | EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xc8_96_3c)
    .fruits(7, 8, 0xd8_36_4e)
    .food(),
    Species::new(
        "Black currant",
        Bush,
        &[Leafy, Taiga, Swamp, Bank],
        0x5e_8e_4a,
    )
    .climate((-28.0, 0.0), (12.0, 21.0), (1.2, 5.0))
    .common(0.5)
    .grows(1.5, 20, 0.15)
    .sows(Seeds::Beasts)
    .soil([6.0, 6.5, 7.5, 8.0])
    .litter(6.0, 0.2)
    .soak(30.0)
    .native(EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xc8_94_48)
    .fruits(7, 8, 0x22_1a_2c)
    .food(),
    Species::new(
        "Wild rose",
        Bush,
        &[Leafy, Scrub, Grass, Savanna, Beach],
        0x5a_88_48,
    )
    .climate((-24.0, 8.0), (15.0, 27.0), (0.7, 4.0))
    .common(0.7)
    .grows(2.2, 30, 0.35)
    .sows(Seeds::Beasts)
    .soil([5.0, 5.8, 7.2, 8.0])
    .litter(5.6, 0.25)
    .soak(10.0)
    .native(NORTH | EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xc8_7a_34)
    .blooms(5, 7, 0xee_b0_c4)
    .fruits(9, 11, 0xd4_44_2c)
    .food(),
    Species::new("Rhododendron", Bush, &[Conifer, Leafy, Alpine], 0x3a_6a_42)
        .climate((-10.0, 8.0), (12.0, 25.0), (2.0, 9.0))
        .common(0.7)
        .grows(4.0, 150, 0.1)
        .sows(Seeds::Wind)
        .soil([4.0, 4.4, 5.1, 5.5])
        .litter(4.2, 0.8)
        .soak(25.0)
        .native(NORTH | EURASIA | INDIES)
        .blooms(4, 6, 0xd8_60_a4),
    Species::new("Holly", Bush, &[Leafy], 0x2c_5a_34)
        .climate((-3.0, 9.0), (14.0, 26.0), (1.5, 5.0))
        .common(0.4)
        .grows(6.0, 250, 0.06)
        .sows(Seeds::Beasts)
        .soil([3.7, 4.5, 6.5, 7.6])
        .litter(4.9, 0.5)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .fruits(11, 2, 0xd0_2c_2c),
    Species::new(
        "Blueberry",
        Heath,
        &[Conifer, Taiga, Tundra, Swamp, Alpine],
        0x5c_84_50,
    )
    .climate((-34.0, 3.0), (9.0, 21.0), (1.2, 8.0))
    .common(1.3)
    .grows(0.6, 30, 0.2)
    .sows(Seeds::Beasts)
    .soil([3.3, 4.0, 5.2, 6.0])
    .litter(4.1, 0.7)
    .soak(60.0)
    .native(NORTH | EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xc0_3c_34)
    .fruits(7, 9, 0x44_58_a0)
    .food(),
    Species::new("Lingonberry", Heath, &[Taiga, Conifer, Tundra], 0x3f_6c_42)
        .climate((-38.0, -2.0), (8.0, 19.0), (1.0, 6.0))
        .common(0.9)
        .grows(0.3, 40, 0.2)
        .sows(Seeds::Runners)
        .soil([3.5, 4.1, 5.4, 6.0])
        .litter(4.1, 0.7)
        .soak(25.0)
        .native(NORTH | EURASIA)
        .fruits(8, 10, 0xd4_38_38)
        .food(),
    Species::new("Cranberry", Heath, &[Marsh, Swamp], 0x5a_7a_48)
        .climate((-26.0, 3.0), (12.0, 23.0), (1.2, 6.0))
        .common(1.0)
        .grows(0.2, 40, 0.4)
        .sows(Seeds::Runners)
        .soil([3.0, 3.8, 5.3, 6.0])
        .litter(3.9, 0.7)
        .soak(60.0)
        .native(NORTH | EURASIA)
        .autumn(0xa0_48_38)
        .fruits(9, 11, 0xc0_2c_3c)
        .food(),
    Species::new("Crowberry", Heath, &[Tundra, Alpine], 0x46_68_3e)
        .climate((-40.0, 2.0), (5.0, 14.0), (0.7, 9.0))
        .common(1.2)
        .grows(0.3, 60, 0.4)
        .sows(Seeds::Beasts)
        .soil([3.5, 4.4, 6.1, 7.0])
        .litter(3.9, 0.7)
        .soak(25.0)
        .native(NORTH | EURASIA | SOUTH)
        .fruits(7, 9, 0x1c_1a_24)
        .food(),
    Species::new("Cloudberry", Flower, &[Tundra, Taiga, Marsh], 0x6a_8c_4c)
        .climate((-36.0, -3.0), (7.0, 17.0), (1.0, 9.0))
        .common(0.8)
        .grows(0.2, 20, 0.3)
        .sows(Seeds::Runners)
        .soil([3.5, 3.9, 4.8, 5.2])
        .litter(4.1, 0.4)
        .soak(200.0)
        .native(NORTH | EURASIA)
        .autumn(0xb0_54_34)
        .blooms(6, 6, 0xf4_f4_ec)
        .fruits(7, 8, 0xec_a0_40)
        .food(),
    Species::new("Bearberry", Heath, &[Tundra, Alpine, Taiga], 0x5a_7c_46)
        .climate((-38.0, 0.0), (6.0, 17.0), (0.6, 5.0))
        .common(0.8)
        .grows(0.2, 60, 0.45)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.4, 7.1, 8.0])
        .litter(4.7, 0.6)
        .soak(10.0)
        .native(NORTH | EURASIA)
        .autumn(0xb8_30_28)
        .fruits(8, 10, 0xcc_34_34)
        .food(),
    Species::new("Dwarf birch", Bush, &[Tundra, Taiga, Alpine], 0x74_90_4a)
        .climate((-40.0, -4.0), (6.0, 16.0), (0.6, 6.0))
        .common(1.2)
        .grows(0.8, 80, 0.5)
        .sows(Seeds::Wind)
        .soil([4.0, 4.6, 5.9, 6.5])
        .litter(4.7, 0.45)
        .soak(25.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd0_68_30),
    Species::new("Arctic willow", Heath, &[Tundra], 0x82_9a_5c)
        .climate((-45.0, -6.0), (3.0, 12.0), (0.4, 9.0))
        .common(1.2)
        .grows(0.3, 100, 0.5)
        .sows(Seeds::Wind)
        .soil([4.5, 5.5, 7.5, 8.3])
        .litter(5.9, 0.3)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xdc_b4_40),
    Species::new(
        "Heather",
        Heath,
        &[Scrub, Conifer, Marsh, Alpine, Beach],
        0x66_74_4c,
    )
    .climate((-6.0, 7.0), (11.0, 20.0), (1.4, 8.0))
    .common(1.0)
    .grows(0.6, 35, 0.5)
    .sows(Seeds::Wind)
    .soil([3.0, 3.7, 5.5, 7.0])
    .litter(3.9, 0.7)
    .soak(40.0)
    .native(EURASIA)
    .blooms(7, 9, 0xb4_68_a8),
    Species::new("Gorse", Bush, &[Scrub, Beach], 0x4e_72_40)
        .climate((1.0, 9.0), (13.0, 23.0), (1.1, 4.0))
        .common(0.8)
        .feeds()
        .grows(2.0, 25, 0.5)
        .sows(Seeds::Fall)
        .soil([3.5, 4.2, 5.7, 7.0])
        .litter(4.3, 0.5)
        .soak(7.0)
        .native(EURASIA)
        .blooms(2, 6, 0xf0_c8_28),
    Species::new("Broom", Bush, &[Scrub, Savanna], 0x60_84_48)
        .climate((-3.0, 10.0), (16.0, 27.0), (0.7, 2.0))
        .common(0.8)
        .feeds()
        .grows(2.0, 15, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 5.1, 6.4, 7.0])
        .litter(4.8, 0.3)
        .soak(10.0)
        .native(EURASIA)
        .blooms(4, 6, 0xf2_cc_30),
    Species::new("Rosemary", Bush, &[Scrub, Beach, Conifer], 0x6c_84_70)
        .climate((3.0, 13.0), (21.0, 31.0), (0.4, 1.4))
        .common(1.1)
        .grows(1.5, 30, 0.55)
        .sows(Seeds::Fall)
        .soil([4.5, 6.0, 7.5, 8.7])
        .litter(6.5, 0.35)
        .soak(10.0)
        .native(EURASIA)
        .blooms(2, 5, 0x8c_98_dc),
    Species::new("Lavender", Heath, &[Scrub, Stony], 0x8a_9a_80)
        .climate((0.0, 12.0), (20.0, 31.0), (0.4, 1.4))
        .common(0.9)
        .grows(0.7, 20, 0.55)
        .sows(Seeds::Fall)
        .soil([5.8, 6.5, 7.5, 8.3])
        .litter(6.5, 0.35)
        .soak(7.0)
        .native(EURASIA)
        .blooms(6, 7, 0x94_68_cc),
    Species::new("Rockrose", Bush, &[Scrub, Stony], 0x78_90_5c)
        .climate((3.0, 13.0), (21.0, 31.0), (0.4, 1.4))
        .common(1.0)
        .grows(1.3, 15, 0.55)
        .sows(Seeds::Fall)
        .soil([4.5, 5.3, 6.8, 7.8])
        .litter(5.3, 0.45)
        .soak(7.0)
        .native(EURASIA)
        .blooms(4, 6, 0xec_c4_dc),
    Species::new("Myrtle", Bush, &[Scrub, Leafy], 0x4a_74_40)
        .climate((5.0, 14.0), (21.0, 31.0), (0.6, 1.6))
        .common(0.6)
        .grows(3.0, 100, 0.25)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.0, 7.0, 8.0])
        .litter(5.9, 0.35)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 7, 0xf4_f0_e4)
        .fruits(10, 12, 0x2c_28_48)
        .food(),
    Species::new(
        "Strawberry tree",
        Bush,
        &[Scrub, Leafy, Conifer],
        0x4c_7a_42,
    )
    .climate((3.0, 13.0), (20.0, 30.0), (0.7, 1.8))
    .common(0.6)
    .grows(6.0, 200, 0.2)
    .sows(Seeds::Beasts)
    .soil([4.3, 5.0, 6.8, 7.8])
    .litter(5.3, 0.45)
    .soak(7.0)
    .native(NORTH | EURASIA)
    .fruits(10, 12, 0xe0_48_2c)
    .food(),
    Species::new("Lentisk", Bush, &[Scrub, Savanna, Beach], 0x4c_6c_3c)
        .climate((5.0, 15.0), (22.0, 33.0), (0.35, 1.2))
        .common(0.8)
        .grows(3.0, 120, 0.3)
        .sows(Seeds::Beasts)
        .soil([6.0, 6.5, 8.0, 8.5])
        .litter(6.5, 0.35)
        .soak(10.0)
        .native(EURASIA)
        .fruits(9, 11, 0xa8_2c_30),
    Species::new("Sagebrush", Bush, &[Scrub, Stony, Grass, Dunes], 0x98_a6_90)
        .climate((-16.0, 3.0), (17.0, 28.0), (0.2, 0.95))
        .common(1.6)
        .grows(1.5, 70, 0.55)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.6, 8.2])
        .litter(7.2, 0.3)
        .soak(10.0)
        .native(NORTH),
    Species::new("Rabbitbrush", Bush, &[Scrub, Stony], 0x8c_a0_70)
        .climate((-12.0, 4.0), (18.0, 29.0), (0.15, 0.8))
        .common(0.8)
        .grows(1.2, 20, 0.55)
        .sows(Seeds::Wind)
        .soil([6.3, 7.2, 8.4, 9.0])
        .litter(7.4, 0.25)
        .soak(7.0)
        .native(NORTH)
        .blooms(8, 10, 0xe8_c4_3c),
    Species::new(
        "Serviceberry",
        Bush,
        &[Grass, Scrub, Savanna, Leafy, Conifer],
        0x66_92_4e,
    )
    .climate((-24.0, 3.0), (15.0, 25.0), (0.6, 2.5))
    .common(0.7)
    .grows(4.0, 60, 0.25)
    .sows(Seeds::Beasts)
    .soil([4.8, 5.5, 7.3, 8.0])
    .litter(5.9, 0.2)
    .soak(7.0)
    .native(NORTH | EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xd8_84_3c)
    .blooms(4, 5, 0xf4_f2_ec)
    .fruits(6, 8, 0x58_30_5c)
    .food(),
    Species::new(
        "Buffaloberry",
        Bush,
        &[Grass, Scrub, Savanna, Stony, Bank],
        0x90_a4_88,
    )
    .climate((-26.0, 2.0), (16.0, 26.0), (0.3, 1.4))
    .common(0.7)
    .feeds()
    .grows(2.5, 40, 0.4)
    .sows(Seeds::Beasts)
    .soil([5.3, 6.0, 7.3, 8.0])
    .litter(6.3, 0.15)
    .soak(10.0)
    .native(NORTH)
    .sheds(Sheds::Winter)
    .fruits(7, 9, 0xd8_48_30)
    .food(),
    Species::new(
        "Sea buckthorn",
        Bush,
        &[Scrub, Beach, Stony, Bank, Dunes],
        0x8e_a2_84,
    )
    .climate((-26.0, 5.0), (14.0, 27.0), (0.2, 1.6))
    .common(0.6)
    .feeds()
    .grows(3.0, 40, 0.55)
    .sows(Seeds::Beasts)
    .soil([6.0, 6.5, 7.5, 8.0])
    .litter(6.3, 0.15)
    .soak(30.0)
    .native(EURASIA)
    .sheds(Sheds::Winter)
    .fruits(8, 10, 0xf0_94_28)
    .food(),
    Species::new("Saltbush", Bush, &[Stony, Dunes, Salt, Scrub], 0xa0_a8_90)
        .climate((-8.0, 18.0), (20.0, 36.0), (0.05, 0.6))
        .common(1.0)
        .grows(1.5, 50, 0.55)
        .sows(Seeds::Wind)
        .soil([7.3, 7.6, 7.9, 8.2])
        .litter(8.3, 0.15)
        .soak(30.0)
        .native(NORTH | EURASIA | AFRICA | OCEANIA),
    Species::new("Creosote bush", Bush, &[Dunes, Stony, Scrub], 0x74_88_4a)
        .climate((3.0, 16.0), (26.0, 37.0), (0.05, 0.5))
        .common(1.4)
        .grows(2.0, 300, 0.6)
        .sows(Seeds::Runners)
        .soil([6.8, 7.6, 8.6, 9.2])
        .litter(7.9, 0.15)
        .soak(7.0)
        .native(NORTH | SOUTH)
        .blooms(3, 5, 0xe8_cc_3c),
    Species::new("Ocotillo", Cane, &[Stony, Dunes], 0x7a_8c_58)
        .climate((5.0, 17.0), (27.0, 37.0), (0.05, 0.45))
        .common(0.7)
        .grows(5.0, 80, 0.6)
        .sows(Seeds::Wind)
        .soil([7.0, 7.4, 8.1, 8.5])
        .litter(7.7, 0.05)
        .soak(10.0)
        .native(NORTH)
        .blooms(3, 5, 0xe0_48_30),
    Species::new("Tamarisk", Bush, &[Bank, Salt, Dunes], 0x8c_9c_80)
        .climate((-6.0, 18.0), (24.0, 38.0), (0.0, 0.6))
        .common(1.1)
        .grows(4.0, 80, 0.5)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.5])
        .litter(8.3, 0.35)
        .soak(90.0)
        .native(EURASIA | AFRICA | INDIES)
        .blooms(4, 6, 0xe4_a4_bc),
    Species::new("Camel thorn", Heath, &[Dunes, Stony], 0x90_98_5c)
        .climate((-8.0, 16.0), (26.0, 40.0), (0.0, 0.3))
        .common(1.0)
        .feeds()
        .grows(0.6, 25, 0.55)
        .sows(Seeds::Runners)
        .soil([6.5, 7.3, 8.5, 9.3])
        .litter(7.4, 0.1)
        .soak(7.0)
        .native(EURASIA | AFRICA | INDIES)
        .blooms(5, 7, 0xc8_58_6c),
    Species::new(
        "Jujube",
        Bush,
        &[Bank, Stony, Scrub, Savanna, Dunes],
        0x78_94_4c,
    )
    .climate((5.0, 24.0), (26.0, 40.0), (0.05, 0.9))
    .common(0.8)
    .grows(4.0, 80, 0.45)
    .sows(Seeds::Beasts)
    .soil([5.0, 5.5, 7.5, 8.5])
    .litter(6.8, 0.15)
    .soak(40.0)
    .native(EURASIA | AFRICA | INDIES)
    .sheds(Sheds::Drought)
    .fruits(9, 11, 0xa8_4c_28)
    .food(),
    Species::new(
        "Prickly pear",
        Pads,
        &[Stony, Scrub, Dunes, Savanna],
        0x6a_9a_5c,
    )
    .climate((3.0, 19.0), (23.0, 37.0), (0.1, 0.9))
    .common(0.9)
    .grows(1.6, 30, 0.45)
    .sows(Seeds::Beasts)
    .soil([6.5, 7.0, 7.5, 8.2])
    .litter(7.5, 0.2)
    .soak(7.0)
    .native(NORTH | SOUTH)
    .blooms(4, 6, 0xf0_cc_3c)
    .fruits(7, 10, 0xc0_38_58)
    .food(),
    Species::new("Barrel cactus", Globe, &[Stony, Dunes], 0x5c_8a_54)
        .climate((4.0, 18.0), (26.0, 38.0), (0.03, 0.45))
        .common(0.8)
        .grows(0.8, 100, 0.45)
        .sows(Seeds::Beasts)
        .soil([6.5, 7.2, 8.4, 9.0])
        .litter(7.7, 0.05)
        .soak(7.0)
        .native(NORTH)
        .blooms(4, 6, 0xf0_b8_38),
    Species::new("Agave", Rosette, &[Stony, Scrub, Dunes], 0x84_a4_8c)
        .climate((4.0, 19.0), (22.0, 35.0), (0.1, 0.8))
        .common(0.8)
        .grows(1.5, 25, 0.5)
        .sows(Seeds::Runners)
        .soil([5.5, 6.0, 7.5, 8.0])
        .litter(7.5, 0.2)
        .soak(10.0)
        .native(NORTH | SOUTH),
    Species::new("Aloe", Rosette, &[Stony, Scrub, Savanna], 0x74_a0_78)
        .climate((7.0, 22.0), (21.0, 34.0), (0.12, 0.8))
        .common(0.8)
        .grows(1.0, 40, 0.45)
        .sows(Seeds::Wind)
        .soil([5.0, 6.0, 7.8, 8.5])
        .litter(7.5, 0.2)
        .soak(14.0)
        .native(AFRICA)
        .blooms(11, 2, 0xe8_64_3c),
    Species::new("Yucca", Rosette, &[Stony, Scrub, Dunes, Beach], 0x7c_98_68)
        .climate((0.0, 16.0), (23.0, 36.0), (0.1, 0.9))
        .common(0.6)
        .grows(1.3, 60, 0.5)
        .sows(Seeds::Beasts)
        .soil([5.0, 6.0, 8.0, 8.7])
        .litter(7.5, 0.2)
        .soak(14.0)
        .native(NORTH)
        .blooms(5, 6, 0xf0_ec_d8),
    Species::new("Desert rose", Bush, &[Stony, Dunes], 0x6c_90_54)
        .climate((15.0, 27.0), (27.0, 38.0), (0.05, 0.5))
        .common(0.6)
        .grows(2.5, 150, 0.5)
        .sows(Seeds::Wind)
        .soil([6.0, 6.8, 8.0, 8.7])
        .litter(7.5, 0.2)
        .soak(7.0)
        .native(AFRICA)
        .blooms(3, 5, 0xe8_58_8c),
    Species::new(
        "Whistling thorn",
        Bush,
        &[Savanna, Scrub, Grass],
        0x84_94_4c,
    )
    .climate((13.0, 25.0), (22.0, 35.0), (0.35, 1.2))
    .common(1.0)
    .feeds()
    .grows(3.5, 50, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.5, 6.3, 7.8, 8.5])
    .litter(6.3, 0.1)
    .soak(7.0)
    .native(AFRICA)
    .sheds(Sheds::Drought),
    Species::new(
        "Raisin bush",
        Bush,
        &[Savanna, Scrub, DryWoods, Grass],
        0x76_94_4a,
    )
    .climate((12.0, 27.0), (23.0, 37.0), (0.3, 1.5))
    .common(0.9)
    .grows(3.0, 40, 0.4)
    .sows(Seeds::Beasts)
    .soil([5.0, 6.0, 7.5, 8.4])
    .litter(6.6, 0.25)
    .soak(7.0)
    .native(AFRICA | INDIES)
    .sheds(Sheds::Drought)
    .blooms(4, 6, 0xf0_d8_60)
    .fruits(7, 10, 0xb8_64_2c)
    .food(),
    Species::new(
        "Lantana",
        Bush,
        &[DryWoods, Scrub, Savanna, Grass],
        0x5c_8e_44,
    )
    .climate((12.0, 27.0), (22.0, 34.0), (0.8, 2.6))
    .common(0.7)
    .grows(2.0, 20, 0.35)
    .sows(Seeds::Beasts)
    .soil([4.5, 5.3, 7.2, 8.5])
    .litter(5.6, 0.25)
    .soak(7.0)
    .native(SOUTH)
    .blooms(3, 11, 0xe8_90_40),
    Species::new(
        "Hibiscus",
        Bush,
        &[Rain, DryWoods, Beach, Scrub],
        0x4a_8a_40,
    )
    .climate((14.0, 30.0), (22.0, 33.0), (1.2, 9.0))
    .common(0.7)
    .grows(3.0, 40, 0.3)
    .sows(Seeds::Beasts)
    .soil([4.5, 5.5, 7.0, 8.0])
    .litter(5.6, 0.25)
    .soak(7.0)
    .native(AFRICA | INDIES | OCEANIA)
    .blooms(1, 12, 0xe0_34_4c),
    Species::new(
        "Guava",
        Bush,
        &[DryWoods, Rain, Savanna, TropPine, Bank, Grass, Scrub],
        0x5e_94_48,
    )
    .climate((12.0, 29.0), (22.0, 33.0), (0.9, 5.0))
    .common(0.9)
    .grows(6.0, 40, 0.35)
    .sows(Seeds::Beasts)
    .soil([4.0, 5.5, 7.5, 8.5])
    .litter(5.6, 0.25)
    .soak(40.0)
    .native(SOUTH)
    .blooms(4, 5, 0xf4_f4_ec)
    .fruits(6, 10, 0xdc_d4_54)
    .food(),
    Species::new("Coffee", Bush, &[Rain, TropPine], 0x2f_6c_36)
        .climate((13.0, 27.0), (18.0, 30.0), (1.5, 6.0))
        .common(0.7)
        .grows(3.5, 70, 0.06)
        .sows(Seeds::Beasts)
        .soil([4.3, 5.5, 7.0, 8.4])
        .litter(5.6, 0.25)
        .soak(14.0)
        .native(AFRICA)
        .blooms(2, 4, 0xf6_f6_f0)
        .fruits(9, 12, 0xcc_2c_30)
        .food(),
    Species::new("Wild pepper", Bush, &[Rain, Swamp], 0x3c_7c_3c)
        .climate((18.0, 30.0), (23.0, 32.0), (1.7, 9.0))
        .common(0.6)
        .grows(2.5, 30, 0.06)
        .sows(Seeds::Beasts)
        .soil([5.0, 6.0, 7.0, 7.5])
        .litter(5.6, 0.25)
        .soak(14.0)
        .native(SOUTH | INDIES)
        .fruits(1, 12, 0xc8_40_30)
        .food(),
    Species::new(
        "Cocoplum",
        Bush,
        &[Beach, Swamp, Tide, Marsh, Rain],
        0x5a_94_48,
    )
    .climate((16.0, 30.0), (23.0, 33.0), (0.9, 9.0))
    .common(0.8)
    .grows(4.0, 50, 0.3)
    .sows(Seeds::Beasts)
    .soil([4.5, 5.5, 7.8, 8.5])
    .litter(6.0, 0.35)
    .soak(120.0)
    .native(SOUTH | AFRICA)
    .fruits(5, 10, 0xc8_78_8c)
    .food(),
    Species::new("Sea grape", Bush, &[Beach], 0x6c_9c_50)
        .climate((16.0, 30.0), (23.0, 33.0), (0.6, 5.0))
        .common(0.8)
        .grows(5.0, 70, 0.45)
        .sows(Seeds::Beasts)
        .soil([5.8, 6.5, 7.5, 8.0])
        .litter(6.6, 0.45)
        .soak(30.0)
        .native(NORTH | SOUTH)
        .fruits(7, 10, 0x7c_44_78)
        .food(),
    Species::new(
        "Quandong",
        Bush,
        &[Scrub, Stony, Savanna, Dunes],
        0x80_98_6c,
    )
    .climate((5.0, 17.0), (22.0, 35.0), (0.1, 0.9))
    .common(0.5)
    .grows(4.0, 60, 0.4)
    .sows(Seeds::Beasts)
    .soil([6.5, 7.0, 8.0, 8.5])
    .litter(7.0, 0.3)
    .soak(10.0)
    .native(OCEANIA)
    .fruits(2, 4, 0xd8_30_2c)
    .food(),
    Species::new(
        "Bracken",
        Fern,
        &[Leafy, Conifer, Scrub, TropPine],
        0x6f_9a_3e,
    )
    .climate((-12.0, 14.0), (12.0, 27.0), (1.3, 7.0))
    .common(1.0)
    .grows(1.2, 30, 0.25)
    .sows(Seeds::Runners)
    .soil([3.8, 4.6, 6.2, 7.0])
    .litter(4.3, 0.75)
    .soak(10.0)
    .native(ALL)
    .sheds(Sheds::Winter)
    .autumn(0xa8_64_2c),
    Species::new(
        "Wood fern",
        Fern,
        &[Leafy, Conifer, Taiga, Swamp],
        0x4e_8a_42,
    )
    .climate((-24.0, 8.0), (11.0, 24.0), (1.6, 9.0))
    .common(1.0)
    .grows(0.8, 40, 0.06)
    .sows(Seeds::Wind)
    .soil([3.8, 4.7, 6.5, 7.5])
    .litter(5.0, 0.4)
    .soak(120.0)
    .native(NORTH | EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xb4_8c_44),
    Species::new("Maidenhair fern", Fern, &[Rain, DryWoods], 0x5c_a8_4c)
        .climate((10.0, 30.0), (18.0, 32.0), (1.6, 9.0))
        .common(1.1)
        .grows(0.5, 25, 0.07)
        .sows(Seeds::Wind)
        .soil([4.6, 5.3, 6.8, 7.5])
        .litter(5.9, 0.25)
        .soak(25.0)
        .native(ALL),
    Species::new("Bird's nest fern", Rosette, &[Rain, Swamp], 0x62_b0_4e)
        .climate((16.0, 30.0), (22.0, 32.0), (1.8, 9.0))
        .common(0.8)
        .grows(1.0, 30, 0.05)
        .sows(Seeds::Wind)
        .soil([4.0, 5.0, 6.5, 7.5])
        .litter(5.0, 0.35)
        .soak(120.0)
        .native(INDIES | OCEANIA),
    Species::new("Bluebell", Flower, &[Leafy], 0x5a_8a_44)
        .climate((-3.0, 7.0), (14.0, 21.0), (1.5, 6.0))
        .common(1.2)
        .grows(0.35, 15, 0.08)
        .sows(Seeds::Fall)
        .soil([4.0, 4.8, 6.5, 7.5])
        .litter(5.6, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .blooms(4, 5, 0x60_70_d8),
    Species::new("Wood anemone", Flower, &[Leafy], 0x5c_8c_48)
        .climate((-12.0, 4.0), (14.0, 22.0), (1.4, 6.0))
        .common(0.9)
        .grows(0.2, 30, 0.07)
        .sows(Seeds::Runners)
        .soil([4.0, 4.8, 7.0, 8.0])
        .litter(5.8, 0.1)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .blooms(3, 5, 0xf4_f4_f8),
    Species::new("Wild garlic", Flower, &[Leafy, Bank], 0x5a_98_48)
        .climate((-6.0, 6.0), (14.0, 23.0), (1.6, 6.0))
        .common(0.7)
        .grows(0.35, 8, 0.07)
        .sows(Seeds::Fall)
        .soil([5.3, 6.0, 7.5, 8.2])
        .litter(6.3, 0.05)
        .soak(50.0)
        .native(EURASIA)
        .blooms(4, 6, 0xf6_f6_f2),
    Species::new("Foxglove", Flower, &[Leafy, Conifer], 0x6a_92_50)
        .climate((-6.0, 7.0), (13.0, 21.0), (1.6, 7.0))
        .common(0.5)
        .grows(1.4, 3, 0.3)
        .sows(Seeds::Wind)
        .soil([3.8, 4.5, 6.3, 7.3])
        .litter(5.6, 0.1)
        .soak(7.0)
        .native(EURASIA)
        .blooms(6, 8, 0xc8_58_a4),
    Species::new("Trillium", Flower, &[Leafy, Conifer], 0x4e_84_40)
        .climate((-14.0, 3.0), (16.0, 24.0), (1.6, 5.0))
        .common(0.6)
        .grows(0.35, 25, 0.06)
        .sows(Seeds::Fall)
        .soil([4.5, 5.3, 7.0, 7.6])
        .litter(5.6, 0.1)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .blooms(4, 5, 0xf8_f4_f4),
    Species::new("Boletus", Mushroom, &[Leafy, Conifer, Taiga], 0x8a_5a_34)
        .climate((-22.0, 7.0), (12.0, 24.0), (1.3, 7.0))
        .common(0.5)
        .grows(0.2, 12, 0.06)
        .sows(Seeds::Wind)
        .soil([3.5, 4.2, 6.0, 7.0])
        .litter(4.6, 0.1)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .appears(8, 11),
    Species::new("Fly agaric", Mushroom, &[Conifer, Taiga, Leafy], 0xd0_38_28)
        .climate((-28.0, 3.0), (11.0, 21.0), (1.3, 7.0))
        .common(0.4)
        .grows(0.2, 12, 0.08)
        .sows(Seeds::Wind)
        .soil([3.5, 4.0, 5.7, 6.8])
        .litter(4.6, 0.1)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .appears(8, 11),
    Species::new("Twinflower", Flower, &[Taiga, Conifer], 0x5a_84_50)
        .climate((-38.0, -6.0), (11.0, 19.0), (1.0, 6.0))
        .common(0.8)
        .grows(0.12, 20, 0.08)
        .sows(Seeds::Runners)
        .soil([3.5, 4.0, 5.5, 6.5])
        .litter(4.4, 0.3)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .blooms(6, 7, 0xf0_b8_cc),
    Species::new(
        "Fireweed",
        Flower,
        &[Taiga, Conifer, Tundra, Bank],
        0x68_8c_4c,
    )
    .climate((-34.0, 0.0), (10.0, 20.0), (1.0, 6.0))
    .common(1.0)
    .grows(1.5, 12, 0.5)
    .sows(Seeds::Wind)
    .soil([3.8, 4.8, 6.8, 8.0])
    .litter(5.5, 0.2)
    .soak(50.0)
    .native(NORTH | EURASIA)
    .blooms(7, 8, 0xd4_54_a4),
    Species::new(
        "Peat moss",
        Moss,
        &[Marsh, Swamp, Taiga, Tundra],
        0x8a_a0_4c,
    )
    .climate((-34.0, 6.0), (8.0, 20.0), (1.5, 9.0))
    .common(1.2)
    .grows(0.15, 40, 0.15)
    .sows(Seeds::Wind)
    .soil([2.8, 3.4, 4.8, 6.0])
    .litter(3.8, 0.95)
    .soak(120.0)
    .native(NORTH | EURASIA | SOUTH),
    Species::new("Reindeer moss", Moss, &[Tundra, Taiga], 0xc4_cc_b0)
        .climate((-50.0, -8.0), (3.0, 17.0), (0.4, 5.0))
        .common(1.6)
        .grows(0.1, 60, 0.3)
        .sows(Seeds::Wind)
        .soil([3.2, 3.8, 5.3, 6.5])
        .litter(4.2, 0.5)
        .soak(30.0)
        .native(NORTH | EURASIA),
    Species::new("Cotton grass", Flower, &[Tundra, Marsh], 0x7c_94_58)
        .climate((-38.0, 0.0), (4.0, 17.0), (0.8, 9.0))
        .common(1.2)
        .grows(0.5, 20, 0.5)
        .sows(Seeds::Wind)
        .soil([3.0, 3.6, 5.0, 6.2])
        .litter(4.0, 0.7)
        .soak(120.0)
        .native(NORTH | EURASIA)
        .blooms(6, 8, 0xfa_fa_fa),
    Species::new("Purple saxifrage", Flower, &[Tundra, Alpine], 0x5e_7e_48)
        .climate((-42.0, -2.0), (1.0, 12.0), (0.4, 9.0))
        .common(1.0)
        .grows(0.08, 30, 0.55)
        .sows(Seeds::Wind)
        .soil([5.3, 6.3, 8.0, 8.7])
        .litter(6.6, 0.1)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .blooms(5, 7, 0xc0_50_b8),
    Species::new("Arctic poppy", Flower, &[Tundra], 0x6a_88_50)
        .climate((-45.0, -6.0), (2.0, 12.0), (0.3, 6.0))
        .common(0.9)
        .grows(0.2, 12, 0.6)
        .sows(Seeds::Wind)
        .soil([4.8, 5.8, 7.6, 8.4])
        .litter(5.9, 0.1)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .blooms(6, 7, 0xf4_d8_48),
    Species::new("Mountain avens", Flower, &[Tundra, Alpine], 0x54_78_4a)
        .climate((-36.0, -2.0), (4.0, 14.0), (0.6, 7.0))
        .common(0.8)
        .feeds()
        .grows(0.12, 60, 0.55)
        .sows(Seeds::Wind)
        .soil([6.0, 6.8, 8.2, 9.0])
        .litter(6.9, 0.3)
        .soak(25.0)
        .native(NORTH | EURASIA)
        .blooms(6, 7, 0xfb_f8_ea),
    Species::new("Edelweiss", Flower, &[Alpine], 0xa4_b0_98)
        .climate((-14.0, 2.0), (6.0, 17.0), (0.7, 6.0))
        .common(0.8)
        .grows(0.15, 6, 0.6)
        .sows(Seeds::Wind)
        .soil([5.5, 6.6, 8.0, 8.5])
        .litter(6.7, 0.1)
        .soak(7.0)
        .native(EURASIA)
        .blooms(6, 8, 0xf4_f4_ec),
    Species::new("Gentian", Flower, &[Alpine, Grass], 0x5c_8a_48)
        .climate((-14.0, 2.0), (7.0, 18.0), (1.0, 6.0))
        .common(0.8)
        .grows(0.15, 15, 0.5)
        .sows(Seeds::Wind)
        .soil([5.0, 6.3, 8.0, 8.5])
        .litter(6.7, 0.1)
        .soak(7.0)
        .native(NORTH | EURASIA | SOUTH)
        .blooms(6, 8, 0x2c_48_d0),
    Species::new("Daisy", Flower, &[Grass, Leafy, Scrub], 0x6a_9c_48)
        .climate((-6.0, 8.0), (13.0, 23.0), (1.2, 5.0))
        .common(1.0)
        .grows(0.15, 5, 0.5)
        .sows(Seeds::Wind)
        .soil([4.7, 5.5, 7.5, 8.3])
        .litter(6.1, 0.05)
        .soak(7.0)
        .native(EURASIA)
        .blooms(3, 10, 0xfb_fb_f6),
    Species::new(
        "Buttercup",
        Flower,
        &[Grass, Leafy, Bank, Marsh],
        0x66_98_4a,
    )
    .climate((-16.0, 6.0), (12.0, 22.0), (1.3, 6.0))
    .common(1.0)
    .grows(0.5, 6, 0.4)
    .sows(Seeds::Fall)
    .soil([4.5, 5.3, 7.2, 8.2])
    .litter(6.1, 0.05)
    .soak(120.0)
    .native(NORTH | EURASIA)
    .blooms(4, 7, 0xf4_d4_2c),
    Species::new("Red clover", Flower, &[Grass, Savanna], 0x5c_94_46)
        .climate((-16.0, 7.0), (14.0, 24.0), (1.0, 4.0))
        .common(1.0)
        .feeds()
        .grows(0.3, 4, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 6.0, 7.5, 8.2])
        .litter(5.7, 0.05)
        .soak(150.0)
        .native(EURASIA)
        .blooms(5, 9, 0xc8_64_94),
    Species::new("Cornflower", Flower, &[Grass], 0x7a_9c_68)
        .climate((-10.0, 6.0), (15.0, 25.0), (0.8, 2.0))
        .common(0.7)
        .grows(0.7, 2, 0.55)
        .sows(Seeds::Fall)
        .soil([4.6, 5.5, 7.5, 8.2])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 8, 0x48_60_dc),
    Species::new("Poppy", Flower, &[Grass, Scrub, Savanna], 0x72_98_5c)
        .climate((-6.0, 12.0), (17.0, 30.0), (0.5, 1.8))
        .common(1.0)
        .grows(0.6, 2, 0.6)
        .sows(Seeds::Wind)
        .soil([6.0, 6.5, 7.5, 8.3])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(4, 6, 0xdc_34_24),
    Species::new(
        "Wild tulip",
        Flower,
        &[Grass, Scrub, Savanna, Stony],
        0x74_98_6c,
    )
    .climate((-14.0, 4.0), (20.0, 30.0), (0.3, 1.2))
    .common(1.0)
    .grows(0.3, 12, 0.5)
    .sows(Seeds::Fall)
    .soil([5.5, 6.5, 8.0, 8.6])
    .litter(6.1, 0.05)
    .soak(7.0)
    .native(EURASIA)
    .blooms(3, 5, 0xe4_48_2c),
    Species::new("Peony", Flower, &[Grass, Savanna], 0x4c_80_40)
        .climate((-18.0, 2.0), (18.0, 27.0), (0.8, 1.8))
        .common(0.4)
        .grows(0.8, 40, 0.3)
        .sows(Seeds::Fall)
        .soil([5.3, 6.2, 7.7, 8.3])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .blooms(5, 6, 0xd8_4c_7c),
    Species::new("Coneflower", Flower, &[Grass, Savanna], 0x66_90_4a)
        .climate((-14.0, 6.0), (21.0, 29.0), (0.8, 2.0))
        .common(0.8)
        .grows(0.9, 10, 0.5)
        .sows(Seeds::Fall)
        .soil([5.5, 6.5, 7.5, 8.0])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(NORTH)
        .blooms(6, 9, 0xd0_78_b0),
    Species::new(
        "Wild sunflower",
        Flower,
        &[Grass, Savanna, Scrub],
        0x6c_94_44,
    )
    .climate((-12.0, 9.0), (21.0, 31.0), (0.5, 1.7))
    .common(0.4)
    .grows(1.8, 2, 0.6)
    .sows(Seeds::Beasts)
    .soil([5.3, 6.0, 7.7, 8.3])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(NORTH)
    .blooms(7, 9, 0xf2_c0_28),
    Species::new("Lupine", Flower, &[Grass, Conifer, Scrub], 0x5e_90_58)
        .climate((-10.0, 9.0), (14.0, 25.0), (0.8, 3.0))
        .common(0.6)
        .feeds()
        .grows(0.9, 8, 0.5)
        .sows(Seeds::Fall)
        .soil([4.9, 5.5, 7.0, 8.2])
        .litter(5.3, 0.1)
        .soak(14.0)
        .native(NORTH | SOUTH)
        .blooms(5, 7, 0x70_58_c8),
    Species::new("Goldenrod", Flower, &[Grass, Savanna, Leafy], 0x68_92_4c)
        .climate((-18.0, 6.0), (16.0, 26.0), (0.9, 3.0))
        .common(0.6)
        .grows(1.2, 12, 0.5)
        .sows(Seeds::Wind)
        .soil([4.8, 5.5, 6.8, 7.5])
        .litter(5.7, 0.2)
        .soak(60.0)
        .native(NORTH | EURASIA)
        .blooms(8, 10, 0xec_c0_30),
    Species::new("Asphodel", Flower, &[Scrub, Savanna, Grass], 0x7c_9c_70)
        .climate((4.0, 13.0), (21.0, 32.0), (0.4, 1.4))
        .common(0.9)
        .grows(1.1, 12, 0.5)
        .sows(Seeds::Wind)
        .soil([4.5, 5.5, 7.8, 8.5])
        .litter(6.1, 0.05)
        .soak(7.0)
        .native(EURASIA)
        .blooms(2, 5, 0xf4_ea_ec),
    Species::new("Cyclamen", Flower, &[Scrub, Leafy, Conifer], 0x4c_74_48)
        .climate((2.0, 12.0), (20.0, 30.0), (0.7, 1.8))
        .common(0.6)
        .grows(0.15, 30, 0.08)
        .sows(Seeds::Fall)
        .soil([5.0, 6.0, 7.8, 8.3])
        .litter(5.8, 0.1)
        .soak(7.0)
        .native(EURASIA)
        .blooms(9, 12, 0xe0_78_ac),
    Species::new(
        "Desert marigold",
        Flower,
        &[Stony, Dunes, Scrub],
        0x98_a4_84,
    )
    .climate((2.0, 17.0), (24.0, 38.0), (0.05, 0.5))
    .common(1.0)
    .grows(0.4, 3, 0.6)
    .sows(Seeds::Wind)
    .soil([6.5, 7.2, 8.4, 9.0])
    .litter(7.7, 0.05)
    .soak(7.0)
    .native(NORTH)
    .blooms(3, 5, 0xf4_cc_2c),
    Species::new("Desert lily", Flower, &[Dunes, Stony], 0x88_a0_7c)
        .climate((5.0, 18.0), (26.0, 40.0), (0.02, 0.35))
        .common(0.6)
        .grows(0.7, 20, 0.6)
        .sows(Seeds::Fall)
        .soil([6.8, 7.4, 8.5, 9.0])
        .litter(7.7, 0.05)
        .soak(7.0)
        .native(NORTH)
        .blooms(2, 4, 0xf8_f4_ec),
    Species::new("Living stones", Moss, &[Stony], 0xa8_94_7c)
        .climate((6.0, 16.0), (20.0, 34.0), (0.05, 0.4))
        .common(0.5)
        .grows(0.05, 40, 0.6)
        .sows(Seeds::Fall)
        .soil([5.5, 6.3, 8.0, 8.8])
        .litter(7.7, 0.05)
        .soak(7.0)
        .native(AFRICA),
    Species::new("Iris", Flower, &[Marsh, Bank, Swamp], 0x64_98_5a)
        .climate((-14.0, 10.0), (15.0, 28.0), (1.0, 6.0))
        .common(1.0)
        .grows(0.8, 15, 0.35)
        .sows(Seeds::Runners)
        .soil([4.5, 5.3, 7.2, 8.0])
        .litter(5.8, 0.3)
        .soak(120.0)
        .native(NORTH | EURASIA | AFRICA)
        .blooms(5, 6, 0xe8_cc_38),
    Species::new("Marsh marigold", Flower, &[Marsh, Swamp, Bank], 0x54_90_46)
        .climate((-24.0, 4.0), (11.0, 21.0), (1.3, 7.0))
        .common(0.9)
        .grows(0.4, 15, 0.25)
        .sows(Seeds::Water)
        .soil([4.9, 5.4, 6.3, 6.8])
        .litter(5.8, 0.3)
        .soak(200.0)
        .native(NORTH | EURASIA)
        .blooms(3, 5, 0xf6_cc_20),
    Species::new(
        "Pitcher plant",
        Flower,
        &[Marsh, Swamp, TropPine],
        0x8a_9c_4c,
    )
    .climate((-4.0, 27.0), (18.0, 31.0), (1.4, 9.0))
    .common(0.5)
    .grows(0.5, 20, 0.45)
    .sows(Seeds::Water)
    .soil([3.0, 3.6, 5.0, 6.0])
    .litter(4.0, 0.5)
    .soak(120.0)
    .native(NORTH)
    .blooms(4, 6, 0xb0_40_3c),
    Species::new("Sea lavender", Flower, &[Salt, Beach], 0x7c_94_78)
        .climate((-4.0, 14.0), (15.0, 29.0), (0.3, 5.0))
        .common(1.0)
        .grows(0.4, 12, 0.55)
        .sows(Seeds::Water)
        .soil([6.0, 7.0, 8.4, 9.0])
        .litter(7.7, 0.1)
        .soak(120.0)
        .native(NORTH | EURASIA | AFRICA)
        .blooms(7, 9, 0xa8_88_cc),
    Species::new("Glasswort", Heath, &[Salt], 0x7c_a4_5c)
        .climate((-10.0, 20.0), (14.0, 34.0), (0.0, 5.0))
        .common(1.4)
        .grows(0.3, 3, 0.55)
        .sows(Seeds::Water)
        .soil([6.3, 7.2, 8.6, 9.3])
        .litter(7.7, 0.1)
        .soak(120.0)
        .native(NORTH | EURASIA | AFRICA | OCEANIA)
        .autumn(0xc0_38_3c),
    Species::new("Sea holly", Flower, &[Beach], 0x9c_b0_b0)
        .climate((-2.0, 12.0), (15.0, 29.0), (0.5, 4.0))
        .common(0.6)
        .grows(0.5, 10, 0.55)
        .sows(Seeds::Wind)
        .soil([5.8, 6.8, 8.3, 8.9])
        .litter(7.3, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 8, 0x7c_98_cc),
    Species::new("Beach morning glory", Flower, &[Beach], 0x5c_9a_48)
        .climate((15.0, 30.0), (23.0, 34.0), (0.4, 9.0))
        .common(1.2)
        .grows(0.25, 10, 0.55)
        .sows(Seeds::Water)
        .soil([5.5, 6.5, 8.3, 8.9])
        .litter(7.3, 0.1)
        .soak(14.0)
        .native(NORTH | SOUTH | AFRICA | INDIES | OCEANIA)
        .blooms(1, 12, 0xd8_80_c4),
    Species::new("Orchid", Flower, &[Rain], 0x4c_94_40)
        .climate((15.0, 30.0), (21.0, 32.0), (1.7, 9.0))
        .common(0.8)
        .grows(0.4, 25, 0.06)
        .sows(Seeds::Wind)
        .soil([4.0, 4.7, 6.3, 7.3])
        .litter(5.1, 0.1)
        .soak(14.0)
        .native(SOUTH | INDIES | OCEANIA)
        .blooms(1, 12, 0xe0_8c_d4),
    Species::new("Heliconia", Flower, &[Rain, Swamp], 0x4c_9a_44)
        .climate((17.0, 30.0), (22.0, 32.0), (1.7, 9.0))
        .common(0.9)
        .grows(2.5, 12, 0.12)
        .sows(Seeds::Beasts)
        .soil([4.3, 5.0, 6.5, 7.5])
        .litter(5.4, 0.25)
        .soak(120.0)
        .native(SOUTH | OCEANIA)
        .blooms(1, 12, 0xe8_48_2c),
    Species::new("Torch ginger", Flower, &[Rain], 0x48_94_44)
        .climate((18.0, 30.0), (23.0, 32.0), (1.8, 9.0))
        .common(0.7)
        .grows(3.5, 12, 0.12)
        .sows(Seeds::Runners)
        .soil([4.3, 5.0, 6.5, 7.5])
        .litter(5.4, 0.25)
        .soak(14.0)
        .native(INDIES)
        .blooms(1, 12, 0xe8_4c_78),
    Species::new("Taro", Flower, &[Swamp, Marsh, Rain, Bank], 0x54_a0_4c)
        .climate((15.0, 30.0), (22.0, 33.0), (1.4, 9.0))
        .common(0.8)
        .grows(1.2, 10, 0.15)
        .sows(Seeds::Runners)
        .soil([4.3, 5.5, 6.5, 8.2])
        .litter(5.4, 0.25)
        .soak(150.0)
        .native(INDIES | OCEANIA),
    Species::new("Bromeliad", Rosette, &[Rain, TropPine], 0x68_a8_54)
        .climate((15.0, 29.0), (20.0, 32.0), (1.5, 9.0))
        .common(0.7)
        .grows(0.6, 12, 0.1)
        .sows(Seeds::Wind)
        .soil([4.0, 4.6, 6.2, 7.3])
        .litter(5.0, 0.35)
        .soak(14.0)
        .native(SOUTH)
        .blooms(5, 9, 0xe0_44_54),
    Species::new(
        "Wild ginger",
        Flower,
        &[DryWoods, TropPine, Scrub],
        0x5c_9c_48,
    )
    .climate((12.0, 27.0), (20.0, 33.0), (1.0, 4.0))
    .common(0.8)
    .grows(0.8, 10, 0.06)
    .sows(Seeds::Runners)
    .soil([4.3, 6.0, 7.0, 7.5])
    .litter(5.4, 0.25)
    .soak(10.0)
    .native(INDIES)
    .blooms(6, 9, 0xf0_e0_a4),
    Species::new("Turmeric lily", Flower, &[DryWoods], 0x5c_9c_4c)
        .climate((12.0, 27.0), (24.0, 36.0), (1.0, 3.0))
        .common(0.6)
        .grows(0.8, 10, 0.15)
        .sows(Seeds::Runners)
        .soil([5.5, 6.0, 7.0, 7.5])
        .litter(5.4, 0.25)
        .soak(14.0)
        .native(INDIES)
        .blooms(7, 9, 0xec_a4_c0),
    Species::new("Leopard orchid", Flower, &[Savanna], 0x78_98_50)
        .climate((13.0, 26.0), (22.0, 35.0), (0.5, 1.5))
        .common(0.4)
        .grows(0.9, 25, 0.2)
        .sows(Seeds::Wind)
        .soil([4.5, 5.3, 7.0, 8.0])
        .litter(5.1, 0.1)
        .soak(14.0)
        .native(AFRICA)
        .blooms(3, 5, 0xe8_c4_3c),
    Species::new(
        "Fire lily",
        Flower,
        &[Savanna, DryWoods, Grass, Scrub],
        0x64_98_4c,
    )
    .climate((13.0, 26.0), (22.0, 35.0), (0.6, 1.8))
    .common(0.8)
    .grows(0.4, 20, 0.45)
    .sows(Seeds::Fall)
    .soil([4.7, 5.5, 7.3, 8.2])
    .litter(6.0, 0.1)
    .soak(7.0)
    .native(AFRICA)
    .blooms(4, 7, 0xe8_50_2c),
    Species::new("Lotus", Flower, &[Marsh], 0x4c_94_58)
        .climate((2.0, 28.0), (22.0, 33.0), (1.0, 9.0))
        .common(0.7)
        .grows(1.1, 30, 0.4)
        .sows(Seeds::Water)
        .soil([5.5, 6.0, 6.5, 7.3])
        .litter(5.8, 0.3)
        .soak(150.0)
        .native(EURASIA | INDIES | OCEANIA)
        .blooms(6, 8, 0xf0_a8_c8),
    Species::new("Fescue", Tuft, &[Grass, Alpine, Leafy, Conifer], 0x86_a8_58)
        .climate((-20.0, 6.0), (10.0, 24.0), (0.9, 4.0))
        .common(1.0)
        .grows(0.4, 12, 0.3)
        .sows(Seeds::Wind)
        .soil([4.5, 5.5, 6.5, 7.5])
        .litter(5.7, 0.25)
        .soak(40.0)
        .native(NORTH | EURASIA | SOUTH),
    Species::new("Feather grass", Tuft, &[Grass, Savanna, Scrub], 0xb4_b8_78)
        .climate((-22.0, 4.0), (19.0, 29.0), (0.35, 1.5))
        .common(1.6)
        .grows(0.7, 20, 0.5)
        .sows(Seeds::Wind)
        .soil([6.5, 7.0, 7.5, 8.5])
        .litter(6.9, 0.3)
        .soak(10.0)
        .native(EURASIA)
        .blooms(5, 7, 0xe8_e4_c8),
    Species::new("Big bluestem", Tuft, &[Grass, Savanna], 0x8c_9c_5c)
        .climate((-14.0, 8.0), (21.0, 30.0), (0.8, 1.8))
        .common(1.3)
        .grows(2.0, 25, 0.5)
        .sows(Seeds::Runners)
        .soil([4.5, 5.5, 6.5, 7.6])
        .litter(6.3, 0.3)
        .soak(14.0)
        .native(NORTH)
        .autumn(0xb4_60_3c),
    Species::new("Buffalo grass", Tuft, &[Grass, Scrub], 0xa0_ac_6c)
        .climate((-10.0, 7.0), (21.0, 30.0), (0.4, 1.0))
        .common(1.0)
        .grows(0.25, 25, 0.55)
        .sows(Seeds::Runners)
        .soil([6.5, 7.0, 7.5, 7.8])
        .litter(6.9, 0.2)
        .soak(10.0)
        .native(NORTH),
    Species::new("Pampas grass", Tuft, &[Grass, Savanna], 0x9c_ae_6c)
        .climate((3.0, 13.0), (20.0, 28.0), (0.7, 2.0))
        .common(1.0)
        .grows(2.5, 15, 0.5)
        .sows(Seeds::Wind)
        .soil([4.9, 5.5, 6.8, 7.4])
        .litter(6.0, 0.4)
        .soak(10.0)
        .native(SOUTH)
        .blooms(8, 11, 0xf4_ec_d8),
    Species::new(
        "Tussock grass",
        Tuft,
        &[Grass, Alpine, Tundra, Beach],
        0xb0_a8_60,
    )
    .climate((-10.0, 6.0), (7.0, 17.0), (0.8, 9.0))
    .common(1.0)
    .grows(0.9, 60, 0.45)
    .sows(Seeds::Wind)
    .soil([4.5, 5.2, 6.8, 7.5])
    .litter(5.4, 0.5)
    .soak(25.0)
    .native(SOUTH | OCEANIA),
    Species::new(
        "Elephant grass",
        Tuft,
        &[Savanna, Grass, Bank, Scrub],
        0x8c_aa_48,
    )
    .climate((13.0, 28.0), (22.0, 34.0), (0.8, 3.0))
    .common(1.2)
    .grows(3.2, 15, 0.45)
    .sows(Seeds::Runners)
    .soil([4.5, 5.0, 6.5, 8.2])
    .litter(6.0, 0.25)
    .soak(40.0)
    .native(AFRICA),
    Species::new("Red oat grass", Tuft, &[Savanna, Grass, Scrub], 0xa8_aa_54)
        .climate((11.0, 27.0), (21.0, 35.0), (0.4, 1.5))
        .common(1.5)
        .grows(1.0, 12, 0.5)
        .sows(Seeds::Wind)
        .soil([5.5, 6.5, 7.0, 7.5])
        .litter(6.0, 0.25)
        .soak(40.0)
        .native(AFRICA | INDIES | OCEANIA)
        .blooms(6, 10, 0xc0_6c_40),
    Species::new("Jaragua grass", Tuft, &[Savanna, Grass], 0x94_aa_50)
        .climate((13.0, 27.0), (23.0, 33.0), (0.8, 2.4))
        .common(1.0)
        .grows(1.8, 10, 0.5)
        .sows(Seeds::Wind)
        .soil([4.5, 5.5, 6.5, 8.0])
        .litter(6.0, 0.25)
        .soak(90.0)
        .native(AFRICA | SOUTH)
        .blooms(10, 1, 0xb0_70_48),
    Species::new(
        "Alang grass",
        Tuft,
        &[Grass, Savanna, TropPine, DryWoods],
        0x9c_b4_58,
    )
    .climate((13.0, 28.0), (23.0, 34.0), (0.9, 3.0))
    .common(0.9)
    .grows(1.2, 15, 0.45)
    .sows(Seeds::Runners)
    .soil([4.0, 4.5, 6.0, 7.5])
    .litter(5.1, 0.35)
    .soak(90.0)
    .native(INDIES | AFRICA | OCEANIA)
    .blooms(3, 5, 0xf4_f2_ea),
    Species::new(
        "Spinifex",
        Tuft,
        &[Scrub, Stony, Dunes, Savanna],
        0xb4_b0_70,
    )
    .climate((8.0, 24.0), (27.0, 38.0), (0.1, 0.8))
    .common(1.0)
    .grows(0.7, 50, 0.55)
    .sows(Seeds::Runners)
    .soil([4.8, 5.7, 7.8, 8.8])
    .litter(6.5, 0.35)
    .soak(7.0)
    .native(OCEANIA),
    Species::new("Esparto", Tuft, &[Scrub, Stony], 0xa8_a8_68)
        .climate((3.0, 14.0), (22.0, 33.0), (0.2, 0.9))
        .common(1.0)
        .grows(0.9, 40, 0.5)
        .sows(Seeds::Wind)
        .soil([6.0, 7.0, 7.5, 8.0])
        .litter(7.3, 0.25)
        .soak(7.0)
        .native(EURASIA | AFRICA),
    Species::new("Desert needlegrass", Tuft, &[Stony, Dunes], 0xc4_b8_80)
        .climate((-8.0, 16.0), (24.0, 38.0), (0.03, 0.5))
        .common(1.0)
        .grows(0.5, 12, 0.55)
        .sows(Seeds::Wind)
        .soil([6.0, 6.6, 7.7, 8.3])
        .litter(7.3, 0.25)
        .soak(10.0)
        .native(NORTH | SOUTH),
    Species::new("Marram grass", Tuft, &[Beach, Dunes], 0xa4_b0_80)
        .climate((-8.0, 17.0), (13.0, 28.0), (0.3, 6.0))
        .common(2.0)
        .grows(0.9, 20, 0.55)
        .sows(Seeds::Runners)
        .soil([4.8, 6.0, 8.2, 9.0])
        .litter(7.0, 0.2)
        .soak(7.0)
        .native(EURASIA),
    Species::new("Sea oats", Tuft, &[Beach], 0xac_b0_68)
        .climate((8.0, 28.0), (23.0, 33.0), (0.5, 6.0))
        .common(1.2)
        .grows(1.3, 20, 0.55)
        .sows(Seeds::Runners)
        .soil([6.0, 6.6, 7.7, 8.3])
        .litter(7.0, 0.2)
        .soak(60.0)
        .native(NORTH | SOUTH)
        .blooms(6, 11, 0xd8_bc_7c),
    Species::new("Cord grass", Reed, &[Salt, Tide], 0x8c_a4_5c)
        .climate((-10.0, 28.0), (14.0, 34.0), (0.0, 9.0))
        .common(1.6)
        .grows(1.1, 20, 0.5)
        .sows(Seeds::Runners)
        .soil([5.5, 6.1, 7.4, 8.0])
        .litter(6.8, 0.4)
        .soak(200.0)
        .native(NORTH | EURASIA | SOUTH | AFRICA),
    Species::new(
        "Sedge",
        Tuft,
        &[Tundra, Marsh, Bank, Taiga, Alpine],
        0x8c_9c_54,
    )
    .climate((-45.0, 8.0), (3.0, 23.0), (0.7, 9.0))
    .common(1.3)
    .grows(0.6, 20, 0.3)
    .sows(Seeds::Runners)
    .soil([4.3, 5.1, 6.6, 7.4])
    .litter(5.2, 0.5)
    .soak(200.0)
    .native(ALL)
    .autumn(0xb8_84_44),
    Species::new("Common reed", Reed, &[Marsh, Bank, Swamp], 0x94_a8_50)
        .climate((-26.0, 18.0), (13.0, 33.0), (0.0, 6.0))
        .common(1.2)
        .grows(3.0, 30, 0.45)
        .sows(Seeds::Runners)
        .soil([4.8, 5.5, 6.5, 8.2])
        .litter(5.9, 0.55)
        .soak(365.0)
        .native(ALL)
        .heads(0xc0_a0_78),
    Species::new("Cattail", Reed, &[Marsh, Bank, Swamp], 0x7c_9c_4c)
        .climate((-26.0, 20.0), (14.0, 32.0), (0.3, 6.0))
        .common(1.2)
        .grows(2.2, 20, 0.45)
        .sows(Seeds::Wind)
        .soil([4.0, 4.5, 8.0, 8.5])
        .litter(5.9, 0.55)
        .soak(365.0)
        .native(ALL)
        .heads(0x6e_4a_2e),
    Species::new("Bulrush", Reed, &[Marsh, Bank], 0x6c_94_4c)
        .climate((-20.0, 16.0), (13.0, 29.0), (0.4, 6.0))
        .common(0.7)
        .grows(1.8, 20, 0.45)
        .sows(Seeds::Runners)
        .soil([5.5, 6.0, 7.0, 7.5])
        .litter(5.9, 0.55)
        .soak(365.0)
        .native(ALL)
        .heads(0x8a_6a_40),
    Species::new("Papyrus sedge", Reed, &[Marsh, Bank, Swamp], 0x6c_a0_48)
        .climate((13.0, 30.0), (23.0, 36.0), (0.0, 6.0))
        .common(1.6)
        .grows(3.5, 15, 0.45)
        .sows(Seeds::Runners)
        .soil([4.3, 5.3, 7.3, 8.5])
        .litter(5.6, 0.6)
        .soak(120.0)
        .native(AFRICA)
        .heads(0x98_b8_58),
    Species::new("Wild rice", Reed, &[Marsh, Bank], 0xa0_b4_5c)
        .climate((-20.0, 28.0), (19.0, 33.0), (0.9, 9.0))
        .common(0.6)
        .grows(2.0, 2, 0.5)
        .sows(Seeds::Water)
        .soil([4.5, 5.5, 6.0, 7.0])
        .litter(5.8, 0.3)
        .soak(365.0)
        .native(NORTH | INDIES)
        .heads(0xc8_b0_65),
    Species::new("Giant cane", Reed, &[Bank], 0x88_a4_60)
        .climate((1.0, 18.0), (21.0, 34.0), (0.1, 1.5))
        .common(0.8)
        .grows(5.0, 25, 0.35)
        .sows(Seeds::Runners)
        .soil([4.8, 5.6, 7.2, 8.0])
        .litter(5.9, 0.55)
        .soak(60.0)
        .native(NORTH)
        .heads(0xc4_b0_88),
    // The ancestors of crops, vegetables and fruit trees. Those that only farmers made
    // grow where their wild parents do.
    Species::new("Alfalfa", Flower, &[Grass, Scrub, Savanna], 0x5f_94_4a)
        .climate((-14.0, 6.0), (18.0, 30.0), (0.4, 1.5))
        .common(0.5)
        .feeds()
        .grows(0.8, 12, 0.5)
        .sows(Seeds::Fall)
        .soil([4.3, 6.5, 7.5, 8.7])
        .litter(6.0, 0.05)
        .soak(10.0)
        .native(EURASIA)
        .blooms(6, 8, 0x7a_5a_b8),
    Species::new("Barley", Grain, &[Grass, Scrub, Savanna], 0x9c_ac_5c)
        .climate((-4.0, 11.0), (21.0, 34.0), (0.35, 1.2))
        .common(0.6)
        .grows(0.9, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([6.0, 6.5, 7.5, 8.0])
        .litter(6.2, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .fruits(5, 7, 0xd8_c0_6c),
    Species::new("Bitter vetch", Flower, &[Scrub, Savanna, Grass], 0x72_9a_58)
        .climate((0.0, 11.0), (22.0, 33.0), (0.4, 1.2))
        .common(0.35)
        .feeds()
        .grows(0.4, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([5.6, 7.0, 7.5, 8.2])
        .litter(6.0, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(4, 5, 0xe4_c8_dc),
    Species::new(
        "Blood amaranth",
        Flower,
        &[Savanna, DryWoods, Scrub, Bank],
        0x8a_4a_48,
    )
    .climate((10.0, 22.0), (20.0, 30.0), (0.7, 2.2))
    .common(0.5)
    .grows(1.6, 1, 0.55)
    .sows(Seeds::Wind)
    .soil([4.3, 5.5, 7.0, 7.5])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(NORTH | SOUTH)
    .blooms(7, 10, 0xb0_28_48),
    Species::new(
        "Buckwheat",
        Flower,
        &[Grass, Conifer, Leafy, Scrub],
        0x6c_9c_50,
    )
    .climate((-8.0, 10.0), (14.0, 25.0), (0.9, 3.5))
    .common(0.4)
    .grows(0.8, 1, 0.5)
    .sows(Seeds::Fall)
    .soil([4.4, 5.0, 6.5, 7.5])
    .litter(5.7, 0.1)
    .soak(14.0)
    .native(EURASIA | INDIES)
    .blooms(7, 9, 0xf2_e4_e4),
    Species::new(
        "Cotton",
        Bush,
        &[Scrub, Savanna, DryWoods, Beach],
        0x6a_90_4c,
    )
    .climate((11.0, 26.0), (23.0, 35.0), (0.3, 1.6))
    .common(0.5)
    .grows(1.6, 8, 0.5)
    .sows(Seeds::Wind)
    .soil([5.0, 6.0, 7.5, 9.5])
    .litter(6.0, 0.15)
    .soak(14.0)
    .native(NORTH | SOUTH | AFRICA | INDIES | OCEANIA)
    .blooms(6, 8, 0xf0_e4_90)
    .fruits(10, 2, 0xf4_f4_ee),
    Species::new(
        "Elephant-head amaranth",
        Flower,
        &[DryWoods, Savanna, Bank, Scrub],
        0x9a_48_58,
    )
    .climate((12.0, 26.0), (23.0, 34.0), (0.8, 2.8))
    .common(0.45)
    .grows(1.0, 1, 0.5)
    .sows(Seeds::Wind)
    .soil([4.3, 5.5, 7.5, 8.0])
    .litter(6.1, 0.05)
    .soak(10.0)
    .native(INDIES)
    .blooms(7, 10, 0xc8_34_50),
    Species::new(
        "Finger millet",
        Grain,
        &[Savanna, Grass, DryWoods],
        0x7c_a0_4c,
    )
    .climate((11.0, 23.0), (18.0, 29.0), (0.6, 2.0))
    .common(0.5)
    .grows(1.0, 1, 0.5)
    .sows(Seeds::Fall)
    .soil([5.5, 6.0, 7.0, 8.2])
    .litter(6.0, 0.1)
    .soak(10.0)
    .native(AFRICA)
    .fruits(9, 12, 0x9a_5c_38),
    Species::new("Flax", Flower, &[Grass, Scrub, Leafy], 0x74_9c_68)
        .climate((-6.0, 10.0), (15.0, 28.0), (0.7, 2.5))
        .common(0.45)
        .grows(0.7, 2, 0.5)
        .sows(Seeds::Fall)
        .soil([5.5, 6.0, 6.5, 7.0])
        .litter(6.2, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .blooms(5, 7, 0x7c_a8_e0),
    Species::new("Fonio", Grain, &[Savanna], 0x8c_aa_58)
        .climate((18.0, 27.0), (26.0, 35.0), (0.6, 2.2))
        .common(0.5)
        .grows(0.6, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.5, 7.1])
        .litter(6.0, 0.1)
        .soak(10.0)
        .native(AFRICA)
        .fruits(9, 11, 0xc8_b8_74),
    Species::new(
        "Foxtail millet",
        Grain,
        &[Grass, Savanna, Scrub, Bank],
        0x84_a4_50,
    )
    .climate((-16.0, 6.0), (20.0, 29.0), (0.6, 2.0))
    .common(0.5)
    .grows(1.1, 1, 0.55)
    .sows(Seeds::Fall)
    .soil([5.5, 6.0, 6.8, 8.3])
    .litter(6.2, 0.1)
    .soak(10.0)
    .native(EURASIA)
    .fruits(8, 10, 0xc8_a8_48),
    Species::new("Hard wheat", Grain, &[Scrub, Savanna, Grass], 0x9c_ac_60)
        .climate((2.0, 12.0), (22.0, 33.0), (0.4, 1.2))
        .common(0.45)
        .grows(1.1, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([5.5, 6.0, 7.0, 8.5])
        .litter(6.2, 0.1)
        .soak(10.0)
        .native(EURASIA | AFRICA)
        .fruits(5, 7, 0xdc_bc_60),
    Species::new("Hemp", Flower, &[Grass, Bank, Scrub], 0x5c_8c_44)
        .climate((-18.0, 4.0), (18.0, 28.0), (0.5, 1.8))
        .common(0.45)
        .grows(2.8, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 6.0, 7.0, 8.2])
        .litter(6.2, 0.1)
        .soak(40.0)
        .native(EURASIA)
        .blooms(7, 8, 0xb8_c0_70),
    Species::new("Jute", Flower, &[DryWoods, Bank, Swamp, Marsh], 0x64_9c_48)
        .climate((12.0, 24.0), (26.0, 34.0), (1.3, 4.0))
        .common(0.5)
        .grows(3.0, 1, 0.4)
        .sows(Seeds::Fall)
        .soil([5.0, 6.5, 7.0, 8.6])
        .litter(6.0, 0.15)
        .soak(40.0)
        .native(INDIES)
        .blooms(7, 9, 0xec_d0_4c),
    Species::new("Kaniwa", Flower, &[Alpine, Grass, Stony, Scrub], 0x9a_7c_68)
        .climate((-2.0, 9.0), (6.0, 15.0), (0.5, 2.2))
        .common(0.6)
        .grows(0.4, 1, 0.6)
        .sows(Seeds::Fall)
        .soil([4.8, 6.0, 7.5, 8.5])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(SOUTH)
        .blooms(1, 3, 0xb8_58_60),
    Species::new(
        "Kenaf",
        Flower,
        &[Savanna, Bank, Scrub, DryWoods],
        0x68_98_4c,
    )
    .climate((14.0, 26.0), (24.0, 34.0), (0.6, 2.0))
    .common(0.45)
    .grows(3.0, 1, 0.5)
    .sows(Seeds::Fall)
    .soil([4.3, 6.0, 7.5, 8.2])
    .litter(6.0, 0.15)
    .soak(10.0)
    .native(AFRICA)
    .blooms(8, 10, 0xee_e0_a8),
    Species::new(
        "Maize",
        Grain,
        &[DryWoods, Savanna, Scrub, Grass],
        0x6c_9c_40,
    )
    .climate((9.0, 21.0), (20.0, 30.0), (0.7, 2.2))
    .common(0.5)
    .grows(2.4, 1, 0.6)
    .sows(Seeds::Fall)
    .soil([4.5, 5.0, 7.0, 8.5])
    .litter(6.0, 0.1)
    .soak(7.0)
    .native(NORTH | SOUTH)
    .fruits(9, 11, 0xe4_b8_38),
    Species::new("Oats", Grain, &[Grass, Scrub, Savanna, Leafy], 0x8c_a8_5c)
        .climate((-4.0, 11.0), (15.0, 29.0), (0.6, 2.2))
        .common(0.45)
        .grows(1.1, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 5.0, 6.0, 7.5])
        .litter(5.7, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .fruits(6, 8, 0xd4_c4_84),
    Species::new(
        "Pearl millet",
        Grain,
        &[Savanna, Scrub, Dunes, Stony],
        0x84_a0_50,
    )
    .climate((15.0, 26.0), (28.0, 38.0), (0.1, 0.8))
    .common(0.6)
    .grows(1.8, 1, 0.6)
    .sows(Seeds::Fall)
    .soil([4.5, 5.0, 6.5, 8.3])
    .litter(6.0, 0.1)
    .soak(10.0)
    .native(AFRICA)
    .fruits(8, 10, 0xa8_98_78),
    Species::new(
        "Pendant amaranth",
        Flower,
        &[Scrub, Grass, Savanna, Bank],
        0x88_60_48,
    )
    .climate((6.0, 17.0), (13.0, 23.0), (0.6, 2.2))
    .common(0.5)
    .grows(1.5, 1, 0.55)
    .sows(Seeds::Wind)
    .soil([4.3, 5.5, 7.5, 8.5])
    .litter(6.1, 0.05)
    .soak(10.0)
    .native(SOUTH)
    .blooms(12, 4, 0xb8_30_50),
    Species::new(
        "Purple amaranth",
        Flower,
        &[Scrub, Savanna, Bank, Grass],
        0x7a_58_60,
    )
    .climate((3.0, 13.0), (21.0, 32.0), (0.4, 1.5))
    .common(0.4)
    .grows(0.6, 1, 0.5)
    .sows(Seeds::Wind)
    .soil([4.3, 5.5, 7.0, 7.5])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(EURASIA | AFRICA)
    .blooms(6, 9, 0x8c_50_70),
    Species::new("Quinoa", Flower, &[Grass, Alpine, Scrub, Stony], 0x98_80_54)
        .climate((0.0, 12.0), (9.0, 20.0), (0.4, 1.8))
        .common(0.6)
        .grows(1.4, 1, 0.6)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 8.0, 9.5])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(SOUTH)
        .blooms(1, 3, 0xd0_88_48),
    Species::new("Ramie", Flower, &[Leafy, DryWoods, Rain, Bank], 0x5c_94_58)
        .climate((4.0, 20.0), (24.0, 33.0), (1.5, 5.0))
        .common(0.4)
        .grows(1.7, 15, 0.2)
        .sows(Seeds::Runners)
        .soil([4.8, 5.4, 6.5, 7.5])
        .litter(6.0, 0.15)
        .soak(14.0)
        .native(EURASIA | INDIES)
        .blooms(8, 9, 0xc8_d0_98),
    Species::new(
        "Red spinach",
        Flower,
        &[DryWoods, Savanna, Bank, Rain, Beach],
        0x84_54_44,
    )
    .climate((15.0, 28.0), (23.0, 32.0), (0.9, 4.0))
    .common(0.45)
    .grows(0.9, 1, 0.45)
    .sows(Seeds::Wind)
    .soil([4.3, 5.5, 7.5, 8.0])
    .litter(6.1, 0.05)
    .soak(10.0)
    .native(SOUTH)
    .blooms(1, 12, 0xa8_44_50),
    Species::new("Rice", Grain, &[Marsh, Swamp, Bank], 0x84_b4_50)
        .climate((8.0, 27.0), (24.0, 34.0), (1.1, 7.0))
        .common(0.7)
        .grows(1.3, 3, 0.5)
        .sows(Seeds::Water)
        .soil([4.5, 5.5, 7.0, 9.0])
        .litter(5.6, 0.2)
        .soak(365.0)
        .native(EURASIA | INDIES)
        .fruits(9, 11, 0xd8_c0_60),
    Species::new("Rye", Grain, &[Grass, Scrub, Savanna], 0x88_a8_78)
        .climate((-12.0, 4.0), (17.0, 28.0), (0.5, 1.6))
        .common(0.45)
        .grows(1.4, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.0, 8.2])
        .litter(5.7, 0.1)
        .soak(40.0)
        .native(EURASIA)
        .fruits(6, 8, 0xcc_b4_74),
    Species::new(
        "Single-grain wheat",
        Grain,
        &[Scrub, Savanna, Grass],
        0x94_a8_5c,
    )
    .climate((-3.0, 10.0), (22.0, 33.0), (0.45, 1.3))
    .common(0.4)
    .grows(0.8, 1, 0.55)
    .sows(Seeds::Fall)
    .soil([5.0, 6.0, 7.5, 8.3])
    .litter(6.2, 0.1)
    .soak(7.0)
    .native(EURASIA)
    .fruits(6, 7, 0xd0_a8_54),
    Species::new("Soft wheat", Grain, &[Grass, Savanna, Scrub], 0x98_ac_58)
        .climate((-9.0, 7.0), (19.0, 29.0), (0.5, 1.6))
        .common(0.5)
        .grows(1.1, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([5.5, 6.0, 7.0, 8.5])
        .litter(6.2, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .fruits(6, 8, 0xe0_bc_58),
    Species::new("Sorghum", Grain, &[Savanna, Grass], 0x78_9c_48)
        .climate((14.0, 26.0), (25.0, 36.0), (0.4, 1.5))
        .common(0.6)
        .grows(2.4, 2, 0.55)
        .sows(Seeds::Fall)
        .soil([5.0, 6.0, 7.0, 8.5])
        .litter(6.0, 0.1)
        .soak(40.0)
        .native(AFRICA)
        .fruits(9, 11, 0x98_44_30),
    Species::new("Spelt", Grain, &[Grass, Scrub, Leafy], 0x90_a8_60)
        .climate((-11.0, 4.0), (16.0, 26.0), (0.8, 2.2))
        .common(0.35)
        .grows(1.3, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([5.0, 6.5, 7.5, 8.3])
        .litter(6.2, 0.1)
        .soak(10.0)
        .native(EURASIA)
        .fruits(7, 8, 0xc8_98_58),
    Species::new("Teff", Grain, &[Grass, Savanna, Alpine, Scrub], 0x90_ac_5c)
        .climate((8.0, 19.0), (14.0, 25.0), (0.7, 2.5))
        .common(0.55)
        .grows(0.8, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([5.0, 5.5, 6.5, 8.2])
        .litter(6.0, 0.1)
        .soak(40.0)
        .native(AFRICA)
        .fruits(10, 12, 0xb8_90_70),
    Species::new(
        "Two-grain wheat",
        Grain,
        &[Scrub, Savanna, Grass],
        0x9a_aa_5c,
    )
    .climate((2.0, 12.0), (22.0, 34.0), (0.35, 1.1))
    .common(0.45)
    .grows(1.0, 1, 0.55)
    .sows(Seeds::Fall)
    .soil([5.0, 5.5, 6.8, 8.3])
    .litter(6.2, 0.1)
    .soak(14.0)
    .native(EURASIA)
    .fruits(5, 6, 0xd4_b0_60),
    Species::new(
        "White millet",
        Grain,
        &[Grass, Savanna, Scrub, Stony],
        0x88_a8_54,
    )
    .climate((-18.0, 3.0), (21.0, 31.0), (0.3, 1.2))
    .common(0.5)
    .grows(0.9, 1, 0.6)
    .sows(Seeds::Fall)
    .soil([5.2, 6.0, 6.5, 8.2])
    .litter(6.2, 0.1)
    .soak(10.0)
    .native(EURASIA)
    .fruits(8, 9, 0xe4_d8_a0),
    Species::new("Artichoke", Flower, &[Scrub, Savanna, Grass], 0x94_a8_90)
        .climate((5.0, 14.0), (22.0, 32.0), (0.4, 1.3))
        .common(0.4)
        .grows(1.3, 8, 0.55)
        .sows(Seeds::Wind)
        .soil([5.5, 6.0, 6.5, 8.3])
        .litter(6.5, 0.1)
        .soak(14.0)
        .native(EURASIA | AFRICA)
        .blooms(5, 7, 0x8c_5c_c0),
    Species::new(
        "Asparagus",
        Flower,
        &[Grass, Bank, Beach, Scrub, Savanna],
        0x7c_a4_58,
    )
    .climate((-12.0, 10.0), (17.0, 29.0), (0.6, 2.2))
    .common(0.35)
    .grows(1.2, 20, 0.4)
    .sows(Seeds::Beasts)
    .soil([4.5, 6.0, 6.7, 8.2])
    .litter(6.5, 0.1)
    .soak(14.0)
    .native(EURASIA)
    .blooms(6, 7, 0xd8_dc_a0)
    .fruits(8, 10, 0xc8_3c_30)
    .food(),
    Species::new(
        "Bambara groundnut",
        Flower,
        &[Savanna, DryWoods],
        0x60_94_48,
    )
    .climate((17.0, 26.0), (26.0, 35.0), (0.6, 2.0))
    .common(0.45)
    .feeds()
    .grows(0.3, 1, 0.55)
    .sows(Seeds::Fall)
    .soil([4.3, 5.0, 6.5, 7.0])
    .litter(5.6, 0.05)
    .soak(10.0)
    .native(AFRICA)
    .blooms(7, 9, 0xec_d8_70),
    Species::new("Broad bean", Flower, &[Scrub, Savanna, Grass], 0x78_a0_70)
        .climate((2.0, 12.0), (20.0, 31.0), (0.5, 1.5))
        .common(0.35)
        .feeds()
        .grows(1.0, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 6.0, 7.0, 8.6])
        .litter(6.0, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(3, 5, 0xec_e4_e8)
        .fruits(5, 7, 0x5c_8c_40)
        .food(),
    Species::new("Beet", Rosette, &[Beach, Salt, Scrub], 0x58_88_44)
        .climate((2.0, 14.0), (15.0, 30.0), (0.4, 2.5))
        .common(0.6)
        .grows(0.6, 3, 0.55)
        .sows(Seeds::Water)
        .soil([5.5, 6.0, 7.0, 7.5])
        .litter(6.5, 0.1)
        .soak(14.0)
        .native(EURASIA | AFRICA)
        .food(),
    Species::new(
        "Bilberry",
        Heath,
        &[Conifer, Taiga, Alpine, Tundra],
        0x5a_88_48,
    )
    .climate((-22.0, 3.0), (9.0, 19.0), (1.3, 8.0))
    .common(0.7)
    .grows(0.4, 30, 0.15)
    .sows(Seeds::Beasts)
    .soil([3.2, 3.8, 5.3, 6.5])
    .litter(4.1, 0.7)
    .soak(30.0)
    .native(EURASIA)
    .sheds(Sheds::Winter)
    .autumn(0xb8_48_3c)
    .blooms(5, 6, 0xe0_a8_a8)
    .fruits(7, 9, 0x34_38_68)
    .food(),
    Species::new("Bitter melon", Vine, &[DryWoods, Rain, Savanna], 0x64_a0_48)
        .climate((14.0, 28.0), (24.0, 34.0), (1.0, 5.0))
        .common(0.35)
        .grows(2.0, 2, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.5, 6.0, 6.5, 8.0])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(AFRICA | INDIES)
        .blooms(6, 9, 0xec_d0_48)
        .fruits(8, 11, 0xe0_90_30),
    Species::new("Cabbage", Rosette, &[Beach, Scrub, Grass], 0x7c_a4_90)
        .climate((2.0, 11.0), (14.0, 26.0), (0.7, 3.0))
        .common(0.4)
        .grows(0.7, 4, 0.5)
        .sows(Seeds::Fall)
        .soil([5.5, 6.0, 7.0, 8.5])
        .litter(6.5, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .blooms(5, 7, 0xec_dc_58)
        .food(),
    Species::new("Caper", Bush, &[Scrub, Stony, Beach], 0x70_94_60)
        .climate((6.0, 18.0), (24.0, 36.0), (0.15, 1.0))
        .common(0.6)
        .grows(0.8, 35, 0.55)
        .sows(Seeds::Beasts)
        .soil([6.0, 6.5, 7.5, 8.3])
        .litter(6.8, 0.15)
        .soak(7.0)
        .native(EURASIA | AFRICA)
        .blooms(5, 7, 0xf0_e4_ec)
        .food(),
    Species::new(
        "Cassava",
        Bush,
        &[Savanna, DryWoods, Rain, TropPine],
        0x54_90_50,
    )
    .climate((16.0, 28.0), (23.0, 32.0), (0.8, 4.0))
    .common(0.5)
    .grows(2.8, 8, 0.4)
    .sows(Seeds::Fall)
    .soil([4.0, 5.5, 8.0, 9.0])
    .litter(6.0, 0.15)
    .soak(10.0)
    .native(SOUTH),
    Species::new("Celery", Flower, &[Marsh, Bank, Salt], 0x68_a0_48)
        .climate((-2.0, 13.0), (15.0, 28.0), (0.5, 4.0))
        .common(0.5)
        .grows(0.7, 2, 0.45)
        .sows(Seeds::Water)
        .soil([5.5, 6.0, 6.8, 7.5])
        .litter(6.5, 0.1)
        .soak(150.0)
        .native(EURASIA | AFRICA)
        .blooms(6, 8, 0xe8_ec_d8)
        .food(),
    Species::new("Chickpea", Flower, &[Scrub, Grass, Savanna], 0x78_9c_60)
        .climate((-3.0, 9.0), (22.0, 32.0), (0.4, 1.2))
        .common(0.35)
        .feeds()
        .grows(0.4, 1, 0.55)
        .sows(Seeds::Fall)
        .soil([4.7, 6.0, 8.5, 9.5])
        .litter(6.0, 0.05)
        .soak(10.0)
        .native(EURASIA)
        .blooms(4, 6, 0xb0_70_b0),
    Species::new("Chicory", Flower, &[Grass, Scrub, Savanna], 0x68_94_58)
        .climate((-12.0, 10.0), (16.0, 29.0), (0.6, 2.0))
        .common(0.45)
        .grows(0.9, 6, 0.5)
        .sows(Seeds::Wind)
        .soil([4.5, 6.0, 7.5, 8.3])
        .litter(6.5, 0.1)
        .soak(10.0)
        .native(EURASIA)
        .blooms(6, 9, 0x78_98_e0)
        .food(),
    Species::new("Cowpea", Vine, &[Savanna, DryWoods], 0x60_98_48)
        .climate((14.0, 26.0), (24.0, 35.0), (0.5, 1.8))
        .common(0.5)
        .feeds()
        .grows(0.6, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.0, 5.5, 7.5, 8.8])
        .litter(5.6, 0.05)
        .soak(10.0)
        .native(AFRICA)
        .blooms(7, 9, 0xb0_88_d0)
        .fruits(9, 11, 0xa8_84_50),
    Species::new(
        "Cucumber",
        Vine,
        &[DryWoods, Leafy, Bank, Scrub],
        0x60_98_44,
    )
    .climate((6.0, 20.0), (24.0, 33.0), (1.1, 4.0))
    .common(0.4)
    .grows(0.4, 1, 0.4)
    .sows(Seeds::Beasts)
    .soil([4.5, 6.0, 7.5, 8.7])
    .litter(5.9, 0.15)
    .soak(14.0)
    .native(INDIES)
    .blooms(6, 8, 0xec_d0_40)
    .fruits(8, 10, 0x58_84_30)
    .food(),
    Species::new(
        "Eggplant",
        Bush,
        &[DryWoods, Savanna, Scrub, Grass],
        0x64_8c_58,
    )
    .climate((13.0, 26.0), (24.0, 35.0), (0.6, 2.4))
    .common(0.45)
    .grows(1.1, 4, 0.45)
    .sows(Seeds::Beasts)
    .soil([4.3, 5.5, 6.8, 8.5])
    .litter(6.0, 0.15)
    .soak(14.0)
    .native(AFRICA | INDIES)
    .blooms(5, 8, 0xa0_78_c8)
    .fruits(8, 11, 0x54_30_68),
    Species::new(
        "Garden cress",
        Flower,
        &[Stony, Scrub, Grass, Bank],
        0x70_a4_50,
    )
    .climate((3.0, 17.0), (18.0, 32.0), (0.2, 1.4))
    .common(0.35)
    .grows(0.4, 1, 0.5)
    .sows(Seeds::Fall)
    .soil([5.5, 6.0, 7.0, 7.5])
    .litter(6.5, 0.1)
    .soak(10.0)
    .native(EURASIA | AFRICA)
    .blooms(3, 5, 0xf0_ec_f0)
    .food(),
    Species::new("Garlic", Flower, &[Grass, Stony, Scrub, Alpine], 0x88_a8_80)
        .climate((-16.0, 2.0), (18.0, 29.0), (0.3, 1.3))
        .common(0.4)
        .grows(0.6, 8, 0.5)
        .sows(Seeds::Runners)
        .soil([5.0, 6.0, 6.6, 8.5])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 7, 0xd8_b8_d0)
        .food(),
    Species::new("Grape", Vine, &[Bank, Leafy, Scrub, Conifer], 0x6a_98_44)
        .climate((-7.0, 11.0), (18.0, 30.0), (0.8, 3.0))
        .common(0.6)
        .grows(3.5, 60, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 7.5, 8.5])
        .litter(5.9, 0.15)
        .soak(30.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc0_48_38)
        .fruits(8, 10, 0x58_34_68)
        .food(),
    Species::new(
        "Horned melon",
        Vine,
        &[Savanna, Scrub, Dunes, Stony],
        0x74_9c_50,
    )
    .climate((12.0, 24.0), (24.0, 36.0), (0.15, 1.2))
    .common(0.5)
    .grows(0.4, 1, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.0, 6.0, 7.2, 8.3])
    .litter(5.9, 0.15)
    .soak(7.0)
    .native(AFRICA)
    .blooms(1, 3, 0xe8_cc_40)
    .fruits(3, 7, 0xe8_90_28)
    .food(),
    Species::new("Leek", Flower, &[Scrub, Grass, Savanna, Beach], 0x7c_a4_84)
        .climate((3.0, 14.0), (18.0, 31.0), (0.5, 1.7))
        .common(0.4)
        .grows(1.1, 8, 0.5)
        .sows(Seeds::Runners)
        .soil([4.5, 6.0, 6.5, 7.5])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA | AFRICA)
        .blooms(6, 7, 0xc0_90_c0)
        .food(),
    Species::new(
        "Lentil",
        Flower,
        &[Scrub, Stony, Savanna, Grass],
        0x78_9c_58,
    )
    .climate((-2.0, 11.0), (22.0, 33.0), (0.35, 1.1))
    .common(0.35)
    .feeds()
    .grows(0.3, 1, 0.55)
    .sows(Seeds::Fall)
    .soil([4.5, 5.5, 7.5, 8.2])
    .litter(6.0, 0.05)
    .soak(10.0)
    .native(EURASIA)
    .blooms(4, 5, 0xd0_d0_ec),
    Species::new("Lesser yam", Vine, &[Rain, DryWoods], 0x58_98_40)
        .climate((16.0, 28.0), (24.0, 33.0), (1.3, 6.0))
        .common(0.4)
        .grows(2.5, 8, 0.2)
        .sows(Seeds::Runners)
        .soil([4.5, 5.5, 6.5, 8.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(INDIES),
    Species::new(
        "Lettuce",
        Rosette,
        &[Grass, Scrub, Stony, Savanna],
        0x8c_ac_58,
    )
    .climate((-5.0, 11.0), (19.0, 31.0), (0.4, 1.6))
    .common(0.35)
    .grows(0.8, 2, 0.5)
    .sows(Seeds::Wind)
    .soil([4.2, 6.0, 7.0, 7.5])
    .litter(6.5, 0.1)
    .soak(14.0)
    .native(EURASIA | AFRICA)
    .blooms(6, 8, 0xec_dc_68)
    .food(),
    Species::new("Long yam", Vine, &[Leafy, Bank, Scrub], 0x5c_94_44)
        .climate((-8.0, 8.0), (21.0, 29.0), (1.1, 4.0))
        .common(0.4)
        .grows(2.5, 12, 0.25)
        .sows(Seeds::Runners)
        .soil([5.3, 6.0, 6.7, 8.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd8_b8_40),
    Species::new("Mung bean", Flower, &[DryWoods, Savanna, Scrub], 0x64_98_48)
        .climate((12.0, 25.0), (25.0, 35.0), (0.6, 2.2))
        .common(0.4)
        .feeds()
        .grows(0.7, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.3, 5.5, 6.2, 8.3])
        .litter(5.6, 0.05)
        .soak(10.0)
        .native(INDIES | OCEANIA)
        .blooms(7, 9, 0xdc_cc_50)
        .fruits(9, 11, 0x4c_40_34),
    Species::new(
        "Muskmelon",
        Vine,
        &[Savanna, Scrub, DryWoods, Dunes],
        0x74_a0_54,
    )
    .climate((12.0, 25.0), (26.0, 37.0), (0.2, 1.5))
    .common(0.45)
    .grows(0.4, 1, 0.55)
    .sows(Seeds::Beasts)
    .soil([5.0, 6.0, 7.5, 8.7])
    .litter(5.9, 0.15)
    .soak(14.0)
    .native(AFRICA | INDIES | OCEANIA)
    .blooms(6, 8, 0xec_d0_40)
    .fruits(8, 11, 0xd8_b0_58)
    .food(),
    Species::new("Onion", Flower, &[Stony, Scrub, Grass, Alpine], 0x80_a4_78)
        .climate((-14.0, 4.0), (18.0, 30.0), (0.3, 1.2))
        .common(0.4)
        .grows(0.8, 8, 0.55)
        .sows(Seeds::Fall)
        .soil([4.3, 6.0, 7.0, 8.3])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 7, 0xec_ec_e4)
        .food(),
    Species::new("Parsnip", Flower, &[Grass, Scrub, Leafy, Bank], 0x6c_9c_48)
        .climate((-12.0, 8.0), (15.0, 26.0), (0.8, 2.6))
        .common(0.35)
        .grows(1.2, 2, 0.45)
        .sows(Seeds::Wind)
        .soil([5.8, 6.0, 6.8, 8.3])
        .litter(6.5, 0.1)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 8, 0xe4_cc_48)
        .food(),
    Species::new("Passion fruit", Vine, &[Rain, DryWoods], 0x4c_8c_40)
        .climate((12.0, 26.0), (21.0, 31.0), (1.2, 6.0))
        .common(0.6)
        .grows(4.0, 10, 0.25)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.0, 8.0, 8.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(SOUTH)
        .blooms(1, 12, 0xc8_b0_e0)
        .fruits(1, 12, 0x5c_30_58)
        .food(),
    Species::new("Pea", Vine, &[Scrub, Grass, Savanna], 0x78_a8_68)
        .climate((1.0, 12.0), (20.0, 31.0), (0.5, 1.5))
        .common(0.35)
        .feeds()
        .grows(1.0, 1, 0.45)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 7.0, 8.3])
        .litter(6.0, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(3, 5, 0xb8_60_a0)
        .fruits(5, 7, 0x78_a8_48)
        .food(),
    Species::new("Peanut", Flower, &[Savanna, DryWoods, Grass], 0x64_9c_48)
        .climate((11.0, 23.0), (23.0, 32.0), (0.7, 2.4))
        .common(0.5)
        .feeds()
        .grows(0.4, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.5, 8.5])
        .litter(5.6, 0.05)
        .soak(14.0)
        .native(SOUTH)
        .blooms(12, 3, 0xec_c8_40)
        .food(),
    Species::new(
        "Pepper",
        Bush,
        &[DryWoods, Scrub, Savanna, Bank],
        0x54_8c_40,
    )
    .climate((11.0, 25.0), (22.0, 32.0), (0.7, 2.8))
    .common(0.5)
    .grows(1.0, 5, 0.3)
    .sows(Seeds::Beasts)
    .soil([4.5, 5.5, 6.8, 7.0])
    .litter(6.0, 0.15)
    .soak(14.0)
    .native(NORTH | SOUTH)
    .blooms(5, 9, 0xf0_f0_e8)
    .fruits(7, 12, 0xd4_34_24)
    .food(),
    Species::new(
        "Pineapple",
        Rosette,
        &[Savanna, DryWoods, TropPine, Scrub],
        0x78_a0_80,
    )
    .climate((13.0, 26.0), (22.0, 31.0), (0.9, 3.5))
    .common(0.5)
    .grows(1.0, 8, 0.4)
    .sows(Seeds::Runners)
    .soil([3.5, 4.5, 8.0, 9.0])
    .litter(5.0, 0.3)
    .soak(10.0)
    .native(SOUTH)
    .blooms(11, 1, 0xc0_50_80)
    .food(),
    Species::new("Potato", Flower, &[Alpine, Grass, Scrub, Bank], 0x5c_8c_48)
        .climate((1.0, 12.0), (8.0, 20.0), (0.6, 3.0))
        .common(0.6)
        .grows(0.6, 4, 0.5)
        .sows(Seeds::Runners)
        .soil([4.2, 5.0, 6.2, 8.5])
        .litter(6.1, 0.05)
        .soak(10.0)
        .native(SOUTH)
        .blooms(12, 3, 0xc0_a0_dc),
    Species::new("Purple yam", Vine, &[Rain, DryWoods], 0x54_94_4c)
        .climate((17.0, 29.0), (24.0, 32.0), (1.4, 7.0))
        .common(0.45)
        .grows(3.0, 8, 0.25)
        .sows(Seeds::Runners)
        .soil([4.8, 5.5, 6.5, 8.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(INDIES | OCEANIA),
    Species::new("Radish", Flower, &[Grass, Scrub, Beach, Bank], 0x68_98_48)
        .climate((-4.0, 12.0), (15.0, 29.0), (0.6, 2.4))
        .common(0.35)
        .grows(0.7, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.3, 6.0, 7.0, 8.3])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(4, 6, 0xe8_d8_ec)
        .food(),
    Species::new(
        "Red bean",
        Flower,
        &[Leafy, Bank, Grass, DryWoods],
        0x60_94_44,
    )
    .climate((-4.0, 12.0), (22.0, 31.0), (1.2, 4.0))
    .common(0.35)
    .feeds()
    .grows(0.6, 1, 0.45)
    .sows(Seeds::Fall)
    .soil([5.0, 5.5, 6.5, 7.5])
    .litter(5.6, 0.05)
    .soak(14.0)
    .native(EURASIA | INDIES)
    .blooms(7, 9, 0xe8_d0_48)
    .fruits(9, 10, 0x94_34_30),
    Species::new(
        "Rhubarb",
        Rosette,
        &[Alpine, Grass, Conifer, Bank, Scrub],
        0x58_8c_44,
    )
    .climate((-20.0, 0.0), (9.0, 20.0), (0.6, 3.0))
    .common(0.45)
    .grows(1.6, 20, 0.4)
    .sows(Seeds::Wind)
    .soil([5.3, 6.0, 7.0, 7.8])
    .litter(5.9, 0.15)
    .soak(14.0)
    .native(EURASIA)
    .blooms(6, 7, 0xe0_d8_a8),
    Species::new("Soybean", Flower, &[Bank, Grass, Leafy], 0x68_98_48)
        .climate((-20.0, 4.0), (20.0, 28.0), (0.9, 3.0))
        .common(0.4)
        .feeds()
        .grows(0.7, 1, 0.5)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.5, 8.4])
        .litter(5.6, 0.05)
        .soak(40.0)
        .native(EURASIA)
        .blooms(7, 8, 0xb8_88_c8)
        .fruits(9, 10, 0xa0_88_54),
    Species::new(
        "Spinach",
        Rosette,
        &[Scrub, Grass, Stony, Savanna],
        0x4c_84_40,
    )
    .climate((-8.0, 8.0), (22.0, 33.0), (0.25, 1.1))
    .common(0.4)
    .grows(0.5, 1, 0.5)
    .sows(Seeds::Fall)
    .soil([5.3, 6.0, 7.5, 8.3])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(EURASIA)
    .food(),
    Species::new(
        "Squash",
        Vine,
        &[DryWoods, Savanna, Scrub, Bank, Leafy],
        0x68_98_4c,
    )
    .climate((3.0, 22.0), (22.0, 32.0), (0.6, 2.4))
    .common(0.5)
    .grows(0.5, 1, 0.5)
    .sows(Seeds::Beasts)
    .soil([4.5, 5.5, 7.5, 8.3])
    .litter(5.9, 0.15)
    .soak(14.0)
    .native(NORTH | SOUTH)
    .blooms(6, 9, 0xf0_b8_30)
    .fruits(8, 11, 0xe0_88_2c)
    .food(),
    Species::new(
        "String bean",
        Vine,
        &[DryWoods, Scrub, TropPine, Bank],
        0x64_9c_4c,
    )
    .climate((8.0, 20.0), (18.0, 28.0), (0.8, 2.8))
    .common(0.45)
    .feeds()
    .grows(2.0, 1, 0.35)
    .sows(Seeds::Fall)
    .soil([4.0, 5.5, 7.5, 9.0])
    .litter(5.6, 0.05)
    .soak(14.0)
    .native(NORTH | SOUTH)
    .blooms(7, 9, 0xc8_a8_e0)
    .fruits(9, 11, 0x8c_ac_54),
    Species::new(
        "Sweet potato",
        Vine,
        &[DryWoods, Bank, Beach, Savanna, Scrub],
        0x60_94_50,
    )
    .climate((14.0, 27.0), (22.0, 32.0), (0.8, 3.5))
    .common(0.5)
    .grows(0.4, 6, 0.45)
    .sows(Seeds::Runners)
    .soil([4.0, 5.0, 7.0, 8.7])
    .litter(6.1, 0.05)
    .soak(50.0)
    .native(SOUTH)
    .blooms(9, 1, 0xd8_b0_e0)
    .food(),
    Species::new(
        "Tomatillo",
        Flower,
        &[Scrub, DryWoods, Grass, Savanna],
        0x70_9c_50,
    )
    .climate((8.0, 19.0), (18.0, 28.0), (0.6, 2.0))
    .common(0.45)
    .grows(0.9, 1, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.0, 6.0, 7.0, 8.0])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(NORTH | SOUTH)
    .blooms(6, 9, 0xec_d8_58)
    .fruits(8, 11, 0x98_b8_50)
    .food(),
    Species::new(
        "Tomato",
        Vine,
        &[Scrub, Stony, Bank, Dunes, Savanna],
        0x64_94_48,
    )
    .climate((10.0, 21.0), (16.0, 27.0), (0.15, 1.5))
    .common(0.6)
    .grows(0.9, 3, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.0, 5.5, 6.8, 7.5])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(SOUTH)
    .blooms(1, 12, 0xec_d0_38)
    .fruits(2, 7, 0xd8_38_28)
    .food(),
    Species::new("Turnip", Flower, &[Grass, Scrub, Leafy, Bank], 0x6c_9c_54)
        .climate((-9.0, 8.0), (15.0, 26.0), (0.8, 2.6))
        .common(0.35)
        .grows(0.7, 2, 0.5)
        .sows(Seeds::Fall)
        .soil([5.0, 5.5, 6.5, 7.0])
        .litter(6.1, 0.05)
        .soak(14.0)
        .native(EURASIA)
        .blooms(4, 6, 0xec_d4_40)
        .food(),
    Species::new("Urad bean", Flower, &[DryWoods, Savanna], 0x5c_90_44)
        .climate((13.0, 24.0), (26.0, 36.0), (0.8, 2.6))
        .common(0.4)
        .feeds()
        .grows(0.6, 1, 0.45)
        .sows(Seeds::Fall)
        .soil([4.5, 5.5, 6.5, 7.5])
        .litter(5.6, 0.05)
        .soak(10.0)
        .native(INDIES)
        .blooms(8, 9, 0xec_d0_48)
        .fruits(9, 11, 0x3c_34_30),
    Species::new(
        "Watermelon",
        Vine,
        &[Savanna, Dunes, Scrub, Stony],
        0x80_a0_74,
    )
    .climate((12.0, 24.0), (26.0, 38.0), (0.1, 1.0))
    .common(0.6)
    .grows(0.4, 1, 0.6)
    .sows(Seeds::Beasts)
    .soil([5.5, 6.0, 7.0, 7.5])
    .litter(5.9, 0.15)
    .soak(7.0)
    .native(AFRICA)
    .blooms(7, 9, 0xe8_d4_58)
    .fruits(9, 12, 0x4c_7c_3c)
    .food(),
    Species::new("White yam", Vine, &[DryWoods, Rain, Savanna], 0x58_94_44)
        .climate((19.0, 27.0), (26.0, 33.0), (1.0, 3.5))
        .common(0.5)
        .grows(3.0, 6, 0.3)
        .sows(Seeds::Runners)
        .soil([5.8, 6.4, 6.7, 8.5])
        .litter(5.9, 0.15)
        .soak(40.0)
        .native(AFRICA),
    Species::new(
        "Wild carrot",
        Flower,
        &[Grass, Scrub, Savanna, Beach],
        0x6c_9c_50,
    )
    .climate((-8.0, 11.0), (15.0, 29.0), (0.6, 2.2))
    .common(0.5)
    .grows(0.8, 2, 0.5)
    .sows(Seeds::Wind)
    .soil([4.2, 5.8, 6.8, 8.7])
    .litter(6.5, 0.1)
    .soak(14.0)
    .native(EURASIA | AFRICA)
    .blooms(6, 8, 0xf0_f0_e8)
    .food(),
    Species::new("Winter melon", Vine, &[Rain, DryWoods], 0x68_a0_58)
        .climate((14.0, 27.0), (24.0, 32.0), (1.3, 6.0))
        .common(0.35)
        .grows(0.6, 1, 0.4)
        .sows(Seeds::Beasts)
        .soil([5.0, 5.6, 6.8, 7.5])
        .litter(5.9, 0.15)
        .soak(14.0)
        .native(INDIES | OCEANIA)
        .blooms(6, 9, 0xec_d0_40)
        .fruits(9, 12, 0xa4_bc_98)
        .food(),
    Species::new(
        "Strawberry",
        Flower,
        &[Leafy, Conifer, Grass, Bank],
        0x58_94_44,
    )
    .climate((-18.0, 7.0), (13.0, 23.0), (1.1, 5.0))
    .common(0.6)
    .grows(0.2, 8, 0.25)
    .sows(Seeds::Runners)
    .soil([4.5, 6.0, 6.8, 8.2])
    .litter(6.1, 0.05)
    .soak(14.0)
    .native(NORTH | EURASIA | SOUTH)
    .blooms(4, 6, 0xf6_f4_ec)
    .fruits(6, 7, 0xd4_30_2c)
    .food(),
    Species::new("Abaca", Fronds, &[Rain], 0x68_a8_50)
        .climate((19.0, 28.0), (24.0, 31.0), (1.9, 9.0))
        .common(0.45)
        .grows(5.0, 12, 0.25)
        .sows(Seeds::Runners)
        .soil([4.5, 5.5, 7.0, 8.0])
        .litter(5.7, 0.2)
        .soak(14.0)
        .native(INDIES)
        .fruits(1, 12, 0x88_a0_48),
    Species::new("Almond", Round, &[Scrub, Savanna, Stony, Grass], 0x80_9c_60)
        .climate((-3.0, 10.0), (22.0, 33.0), (0.3, 1.1))
        .common(0.5)
        .grows(7.0, 80, 0.5)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.5, 7.0, 8.0])
        .litter(6.4, 0.2)
        .soak(10.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd0_a8_48)
        .blooms(2, 3, 0xf4_d4_e0)
        .fruits(8, 9, 0xa0_90_60),
    Species::new("Apple", Round, &[Leafy, Conifer, Grass, Bank], 0x68_94_48)
        .climate((-16.0, 3.0), (17.0, 26.0), (0.9, 2.6))
        .common(0.4)
        .grows(11.0, 90, 0.4)
        .sows(Seeds::Beasts)
        .soil([4.5, 6.0, 7.0, 8.0])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xcc_a8_40)
        .blooms(4, 5, 0xf6_e0_e6)
        .fruits(8, 10, 0xc8_38_30),
    Species::new("Apricot", Round, &[Scrub, Grass, Leafy, Stony], 0x74_98_50)
        .climate((-16.0, 3.0), (18.0, 29.0), (0.5, 1.6))
        .common(0.4)
        .grows(9.0, 80, 0.5)
        .sows(Seeds::Beasts)
        .soil([5.0, 6.5, 7.0, 8.0])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd8_90_38)
        .blooms(3, 4, 0xf4_dc_e0)
        .fruits(6, 8, 0xe8_98_38),
    Species::new("Avocado", Round, &[DryWoods, Rain, TropPine], 0x3c_74_38)
        .climate((11.0, 25.0), (18.0, 29.0), (1.1, 5.0))
        .common(0.5)
        .grows(18.0, 100, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.0, 5.8, 7.0])
        .litter(5.7, 0.2)
        .soak(14.0)
        .native(NORTH | SOUTH)
        .fruits(6, 10, 0x38_58_30),
    Species::new("Bayberry", Round, &[Leafy, DryWoods, Conifer], 0x44_78_3c)
        .climate((3.0, 15.0), (23.0, 30.0), (1.7, 6.0))
        .common(0.5)
        .feeds()
        .grows(11.0, 100, 0.25)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.1, 6.4, 7.0])
        .litter(4.9, 0.25)
        .soak(60.0)
        .native(EURASIA)
        .fruits(5, 7, 0xb0_28_40),
    Species::new("Bitter orange", Round, &[DryWoods, Leafy, Rain], 0x3c_74_38)
        .climate((8.0, 20.0), (22.0, 31.0), (1.3, 5.0))
        .common(0.4)
        .grows(8.0, 90, 0.3)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.0, 7.0, 8.3])
        .litter(5.7, 0.25)
        .soak(40.0)
        .native(INDIES)
        .blooms(3, 5, 0xf6_f2_ea)
        .fruits(11, 2, 0xe8_80_28),
    Species::new("Candlenut", Round, &[Rain, DryWoods], 0x8c_ac_80)
        .climate((18.0, 29.0), (23.0, 32.0), (1.4, 7.0))
        .common(0.5)
        .grows(20.0, 80, 0.4)
        .sows(Seeds::Fall)
        .soil([4.3, 5.0, 8.0, 8.5])
        .litter(6.1, 0.2)
        .soak(14.0)
        .native(INDIES | OCEANIA)
        .blooms(4, 6, 0xee_ea_dc)
        .fruits(8, 11, 0x7c_70_48),
    Species::new("Carambola", Round, &[Rain, DryWoods], 0x5c_94_48)
        .climate((17.0, 28.0), (23.0, 32.0), (1.5, 7.0))
        .common(0.4)
        .grows(8.0, 50, 0.25)
        .sows(Seeds::Beasts)
        .soil([5.0, 5.5, 6.5, 8.5])
        .litter(5.7, 0.2)
        .soak(14.0)
        .native(INDIES)
        .blooms(4, 6, 0xc8_80_a8)
        .fruits(6, 12, 0xe4_c4_38),
    Species::new("Cashew", Round, &[Savanna, Beach, DryWoods], 0x64_94_48)
        .climate((17.0, 28.0), (24.0, 33.0), (0.9, 3.5))
        .common(0.6)
        .grows(10.0, 50, 0.5)
        .sows(Seeds::Beasts)
        .soil([3.8, 4.5, 6.5, 8.7])
        .litter(4.9, 0.45)
        .soak(10.0)
        .native(SOUTH)
        .fruits(11, 2, 0xe0_58_30),
    Species::new("Citron", Round, &[DryWoods, Leafy], 0x5c_90_44)
        .climate((9.0, 22.0), (23.0, 33.0), (1.0, 4.0))
        .common(0.35)
        .grows(4.0, 40, 0.35)
        .sows(Seeds::Beasts)
        .soil([5.5, 6.5, 7.0, 8.0])
        .litter(5.7, 0.25)
        .soak(14.0)
        .native(INDIES)
        .blooms(3, 5, 0xec_dc_ec)
        .fruits(10, 1, 0xec_d0_40),
    Species::new(
        "Custard-apple",
        Round,
        &[DryWoods, Savanna, Bank],
        0x60_94_48,
    )
    .climate((14.0, 26.0), (22.0, 33.0), (0.9, 3.0))
    .common(0.45)
    .grows(7.0, 40, 0.4)
    .sows(Seeds::Beasts)
    .soil([4.5, 5.0, 7.5, 8.0])
    .litter(5.7, 0.2)
    .soak(14.0)
    .native(NORTH | SOUTH)
    .sheds(Sheds::Drought)
    .fruits(9, 12, 0xa8_b8_68),
    Species::new(
        "Desert lime",
        Round,
        &[Scrub, Savanna, Stony, DryWoods],
        0x84_98_78,
    )
    .climate((7.0, 18.0), (24.0, 35.0), (0.25, 1.1))
    .common(0.5)
    .grows(4.0, 80, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.5, 6.3, 8.0, 8.7])
    .litter(6.3, 0.25)
    .soak(7.0)
    .native(OCEANIA)
    .blooms(7, 9, 0xf0_f0_e0)
    .fruits(11, 1, 0xc0_cc_58),
    Species::new("Durian", Giant, &[Rain], 0x4c_74_38)
        .climate((21.0, 28.0), (24.0, 31.0), (2.0, 9.0))
        .common(0.5)
        .grows(40.0, 150, 0.25)
        .sows(Seeds::Beasts)
        .soil([4.3, 5.0, 6.5, 7.5])
        .litter(5.1, 0.25)
        .soak(14.0)
        .native(INDIES)
        .blooms(3, 4, 0xec_e0_b8)
        .fruits(6, 9, 0x98_98_48),
    Species::new("Finger lime", Round, &[Rain, Leafy, DryWoods], 0x44_7c_40)
        .climate((8.0, 20.0), (20.0, 29.0), (1.3, 5.0))
        .common(0.45)
        .grows(5.0, 80, 0.1)
        .sows(Seeds::Beasts)
        .soil([4.6, 5.5, 6.8, 7.8])
        .litter(5.7, 0.25)
        .soak(14.0)
        .native(OCEANIA)
        .blooms(6, 9, 0xf2_e4_e8)
        .fruits(2, 6, 0x88_58_48),
    Species::new("Kumquat", Round, &[Leafy, DryWoods, Rain], 0x48_80_3c)
        .climate((6.0, 17.0), (23.0, 31.0), (1.5, 5.0))
        .common(0.35)
        .grows(4.0, 60, 0.3)
        .sows(Seeds::Beasts)
        .soil([6.0, 6.5, 7.5, 8.0])
        .litter(5.7, 0.25)
        .soak(14.0)
        .native(EURASIA)
        .blooms(6, 8, 0xf6_f2_ea)
        .fruits(11, 2, 0xec_98_28),
    Species::new("Lime", Round, &[Rain, DryWoods, Bank], 0x50_88_40)
        .climate((17.0, 28.0), (23.0, 33.0), (1.2, 5.0))
        .common(0.35)
        .grows(5.0, 40, 0.35)
        .sows(Seeds::Beasts)
        .soil([4.8, 6.0, 6.5, 8.3])
        .litter(5.7, 0.25)
        .soak(14.0)
        .native(INDIES)
        .blooms(3, 5, 0xf6_f4_ec)
        .fruits(7, 11, 0x98_b8_40),
    Species::new("Lychee", Round, &[Rain, DryWoods], 0x38_6c_34)
        .climate((10.0, 21.0), (24.0, 31.0), (1.5, 6.0))
        .common(0.4)
        .grows(20.0, 300, 0.2)
        .sows(Seeds::Beasts)
        .soil([5.0, 5.5, 6.5, 8.5])
        .litter(5.1, 0.25)
        .soak(40.0)
        .native(INDIES | EURASIA)
        .blooms(2, 4, 0xd8_d8_90)
        .fruits(5, 7, 0xc8_38_40),
    Species::new("Macadamia", Round, &[Rain, Leafy], 0x40_74_3c)
        .climate((10.0, 20.0), (21.0, 29.0), (1.3, 5.0))
        .common(0.5)
        .grows(15.0, 100, 0.15)
        .sows(Seeds::Fall)
        .soil([4.5, 5.0, 6.0, 7.0])
        .litter(4.9, 0.5)
        .soak(14.0)
        .native(OCEANIA)
        .blooms(8, 10, 0xee_dc_dc)
        .fruits(3, 7, 0x8c_68_40),
    Species::new("Mango tree", Round, &[DryWoods, Rain, Savanna], 0x3c_6c_34)
        .climate((13.0, 27.0), (24.0, 35.0), (1.0, 5.0))
        .common(0.5)
        .grows(32.0, 250, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.3, 5.5, 7.5, 8.5])
        .litter(5.0, 0.35)
        .soak(10.0)
        .native(INDIES)
        .blooms(1, 3, 0xe0_c8_90)
        .fruits(5, 7, 0xe4_98_38),
    Species::new("Orange", Round, &[Leafy, DryWoods, Rain], 0x3c_74_34)
        .climate((7.0, 18.0), (23.0, 31.0), (1.3, 5.0))
        .common(0.35)
        .grows(8.0, 90, 0.35)
        .sows(Seeds::Beasts)
        .soil([4.0, 5.0, 6.0, 8.3])
        .litter(5.7, 0.25)
        .soak(14.0)
        .native(EURASIA | INDIES)
        .blooms(3, 5, 0xf6_f4_ec)
        .fruits(11, 3, 0xee_90_20),
    Species::new("Papaya", Palm, &[DryWoods, Rain, Bank], 0x64_98_48)
        .climate((15.0, 27.0), (22.0, 32.0), (0.9, 4.0))
        .common(0.45)
        .grows(7.0, 15, 0.5)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 7.0, 8.0])
        .litter(5.7, 0.2)
        .soak(10.0)
        .native(NORTH | SOUTH)
        .fruits(1, 12, 0xe0_a0_38),
    Species::new("Paradise nut", Giant, &[Rain], 0x4c_7c_38)
        .climate((20.0, 28.0), (24.0, 31.0), (1.8, 8.0))
        .common(0.45)
        .grows(32.0, 300, 0.25)
        .stout(2.8)
        .sows(Seeds::Beasts)
        .soil([4.0, 4.8, 6.3, 7.5])
        .litter(5.1, 0.25)
        .soak(14.0)
        .native(SOUTH)
        .sheds(Sheds::Drought)
        .blooms(9, 11, 0xb0_78_c0)
        .fruits(5, 8, 0x84_60_40),
    Species::new("Peach", Round, &[Leafy, Scrub, Conifer, Grass], 0x70_98_4c)
        .climate((-10.0, 7.0), (19.0, 29.0), (0.8, 3.0))
        .common(0.35)
        .grows(6.0, 25, 0.5)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 6.3, 7.5])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd8_a0_40)
        .blooms(3, 4, 0xf0_a8_c0)
        .fruits(7, 9, 0xec_98_60),
    Species::new("Pear", Column, &[Leafy, Grass, Scrub], 0x64_8c_44)
        .climate((-8.0, 7.0), (16.0, 27.0), (0.8, 2.6))
        .common(0.35)
        .grows(15.0, 150, 0.45)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 6.5, 8.3])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_60_38)
        .blooms(4, 4, 0xf8_f6_f0)
        .fruits(8, 10, 0xb0_b0_50),
    Species::new("Pecan", Round, &[Bank, Leafy, Swamp], 0x68_94_44)
        .climate((-2.0, 12.0), (24.0, 31.0), (1.0, 3.0))
        .common(0.6)
        .grows(38.0, 250, 0.4)
        .sows(Seeds::Fall)
        .soil([5.0, 5.5, 7.0, 7.5])
        .litter(5.6, 0.35)
        .soak(60.0)
        .native(NORTH)
        .sheds(Sheds::Winter)
        .autumn(0xdc_b0_38)
        .fruits(9, 11, 0x8c_60_3c),
    Species::new("Persimmon", Round, &[Leafy, Savanna, Grass], 0x58_88_3c)
        .climate((-4.0, 11.0), (22.0, 30.0), (1.1, 4.0))
        .common(0.4)
        .grows(16.0, 90, 0.3)
        .sows(Seeds::Beasts)
        .soil([5.8, 6.5, 7.0, 8.0])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xd8_68_30)
        .fruits(9, 12, 0xe8_80_28),
    Species::new("Plum", Round, &[Leafy, Scrub, Grass, Bank], 0x64_90_48)
        .climate((-10.0, 6.0), (16.0, 27.0), (0.9, 2.8))
        .common(0.35)
        .grows(8.0, 50, 0.4)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 6.1, 7.4])
        .litter(5.9, 0.2)
        .soak(14.0)
        .native(NORTH | EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_80_40)
        .blooms(3, 4, 0xf8_f4_f0)
        .fruits(7, 9, 0x60_38_70),
    Species::new(
        "Pomegranate",
        Round,
        &[Scrub, Savanna, Stony, Bank],
        0x68_94_48,
    )
    .climate((1.0, 14.0), (24.0, 35.0), (0.25, 1.1))
    .common(0.5)
    .grows(6.0, 120, 0.5)
    .sows(Seeds::Beasts)
    .soil([5.8, 6.5, 7.5, 8.5])
    .litter(6.8, 0.15)
    .soak(40.0)
    .native(EURASIA | INDIES)
    .sheds(Sheds::Winter)
    .autumn(0xdc_c0_40)
    .blooms(5, 7, 0xe4_48_28)
    .fruits(9, 11, 0xc0_38_34),
    Species::new("Pomelo", Round, &[Rain, DryWoods], 0x48_80_3c)
        .climate((14.0, 27.0), (24.0, 32.0), (1.5, 6.0))
        .common(0.35)
        .grows(12.0, 90, 0.3)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.5, 7.0, 8.0])
        .litter(5.7, 0.25)
        .soak(40.0)
        .native(INDIES)
        .blooms(2, 4, 0xf6_f4_ec)
        .fruits(9, 12, 0xd4_cc_60),
    Species::new("Rambutan", Round, &[Rain], 0x44_7c_38)
        .climate((21.0, 28.0), (24.0, 31.0), (1.9, 9.0))
        .common(0.5)
        .grows(18.0, 80, 0.15)
        .sows(Seeds::Beasts)
        .soil([4.5, 5.0, 6.5, 7.5])
        .litter(5.1, 0.25)
        .soak(40.0)
        .native(INDIES)
        .fruits(6, 9, 0xd4_30_30),
    Species::new("Round lime", Round, &[Rain, Leafy, DryWoods], 0x48_7c_44)
        .climate((10.0, 21.0), (21.0, 29.0), (1.3, 5.0))
        .common(0.4)
        .grows(13.0, 100, 0.15)
        .sows(Seeds::Beasts)
        .soil([4.6, 5.5, 6.8, 7.8])
        .litter(5.7, 0.25)
        .soak(14.0)
        .native(OCEANIA)
        .blooms(9, 11, 0xf6_f2_ec)
        .fruits(2, 5, 0x68_90_3c),
    Species::new("Sand pear", Round, &[Leafy, Bank, Grass], 0x60_90_44)
        .climate((-8.0, 8.0), (21.0, 29.0), (1.2, 4.0))
        .common(0.35)
        .grows(12.0, 150, 0.45)
        .sows(Seeds::Beasts)
        .soil([5.0, 5.5, 6.5, 7.0])
        .litter(5.9, 0.2)
        .soak(40.0)
        .native(EURASIA)
        .sheds(Sheds::Winter)
        .autumn(0xc8_50_30)
        .blooms(4, 4, 0xf8_f6_f2)
        .fruits(8, 9, 0xb8_88_48),
    Species::new("Tea", Round, &[Leafy, Rain, DryWoods, Conifer], 0x3c_70_38)
        .climate((5.0, 19.0), (20.0, 29.0), (1.7, 6.0))
        .common(0.45)
        .grows(6.0, 120, 0.1)
        .sows(Seeds::Fall)
        .soil([4.0, 4.5, 5.5, 6.0])
        .litter(4.1, 0.45)
        .soak(10.0)
        .native(INDIES | EURASIA)
        .blooms(10, 12, 0xf4_f0_e4),
    // The giants of the west of North America.
    Species::new("Sitka spruce", Cone, &[Conifer], 0x35_62_58)
        .climate((-3.0, 7.0), (11.0, 18.0), (2.0, 9.0))
        .common(0.8)
        .grows(75.0, 700, 0.2)
        .stout(4.0)
        .sows(Seeds::Wind)
        .soil([3.9, 4.3, 5.2, 5.7])
        .litter(4.2, 0.8)
        .soak(25.0)
        .native(NORTH),
    Species::new("Giant sequoia", Cone, &[Conifer, Alpine], 0x3e_70_46)
        .climate((-5.0, 5.0), (13.0, 23.0), (1.0, 3.5))
        .common(0.5)
        .grows(85.0, 3000, 0.35)
        .stout(7.0)
        .sows(Seeds::Wind)
        .soil([5.5, 6.0, 7.0, 7.5])
        .litter(5.6, 0.65)
        .soak(10.0)
        .native(NORTH),
];
