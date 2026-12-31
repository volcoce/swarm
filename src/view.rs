use crate::{
    player::Player,
    world::{Cell, EDGE, ROW_HEIGHT, Terrain, Tile, World},
};
use macroquad::prelude::{
    Color, clear_background, draw_circle, draw_hexagon, draw_poly_lines, draw_rectangle, draw_text,
    draw_triangle, screen_height, screen_width, vec2,
};
const INK: Color = Color::from_hex(0x19_2d_31);
const GOLD: Color = Color::from_hex(0xff_da_79);
const WHITE: Color = Color::from_hex(0xff_fc_e5);

pub struct View {
    pub grid: bool,
    pub help: bool,
    pub follow: bool,
    pub zoom: f32,
    pub blocked: f32,
    center: (f32, f32),
}

impl Default for View {
    fn default() -> Self {
        Self {
            grid: true,
            help: false,
            follow: true,
            zoom: 1.0,
            blocked: 0.0,
            center: (0.0, 0.0),
        }
    }
}

fn dpi() -> f32 {
    macroquad::miniquad::window::dpi_scale()
}
fn label(text: &str, x: f32, y: f32, color: Color) {
    let d = dpi();
    draw_text(text, x * d, y * d, 20.0 * d, color);
}

impl View {
    fn scale(&self) -> f32 {
        (screen_width() / 40.0).clamp(24.0 * dpi(), 40.0 * dpi()) * self.zoom
    }

    pub fn pan(&mut self, x: f32, y: f32) {
        self.follow = false;
        let edge = f32::from(EDGE);
        self.center.0 = (self.center.0 + x / self.scale()).clamp(-edge, edge);
        self.center.1 =
            (self.center.1 + y / self.scale()).clamp(-edge * ROW_HEIGHT, edge * ROW_HEIGHT);
    }

    pub fn track(&mut self, player: &Player, dt: f32) {
        self.blocked = (self.blocked - dt).max(0.0);
        if self.follow {
            let (x, y) = player.position();
            let f = 1.0 - (-dt * 12.0).exp();
            self.center.0 = (x - self.center.0).mul_add(f, self.center.0);
            self.center.1 = (y - self.center.1).mul_add(f, self.center.1);
        }
    }

    pub fn pick<'map>(&self, world: &'map World, mouse: (f32, f32)) -> Option<&'map Tile> {
        let x = screen_width().mul_add(-0.5, mouse.0) / self.scale() + self.center.0;
        let y = screen_height().mul_add(-0.5, mouse.1) / self.scale() + self.center.1;
        world.tiles.iter().find(|tile| {
            let (u, v) = tile.cell.center();
            let dist_x = (x - u).abs();
            let dist_y = (y - v).abs();
            dist_x <= 0.5 && dist_y.mul_add(2.0 * ROW_HEIGHT, dist_x) <= 1.0
        })
    }

    pub fn draw(&self, world: &World, player: &Player, mouse: (f32, f32)) {
        clear_background(Color::from_hex(0x31_8c_a0));
        let scale = self.scale();
        let width = screen_width();
        let height = screen_height();
        let screen = |(u, v): (f32, f32)| {
            (
                (u - self.center.0).mul_add(scale, width * 0.5),
                (v - self.center.1).mul_add(scale, height * 0.5),
            )
        };
        let radius = scale / 1.732_050_8;
        let mut objects = Vec::new();
        for tile in &world.tiles {
            let (x, y) = screen(tile.cell.center());
            if x < -scale || y < -scale || x > width + scale || y > height + scale {
                continue;
            }
            let water = matches!(tile.kind, Terrain::River | Terrain::Bridge);
            let color = match tile.kind {
                Terrain::River | Terrain::Bridge => 0x39_9e_ad,
                Terrain::Pine => 0x88_af_61,
                _ if tile.shade < 85 => 0xa2_bf_68,
                _ if tile.shade < 170 => 0xa9_c7_6e,
                _ => 0xa5_c2_6a,
            };
            let edge = if water { 0x35_8e_9e } else { 0x88_ab_5c };
            let border = if self.grid { 0.85 * dpi() } else { 0.0 };
            draw_hexagon(
                x,
                y,
                radius + 0.35,
                border,
                true,
                Color::from_hex(edge),
                Color::from_hex(color),
            );
            if tile.kind != Terrain::Grass || tile.shade < 48 {
                objects.push((*tile, x, y));
            }
        }
        for (tile, x, y) in objects {
            decoration(tile, x, y, scale);
        }
        let hover = self.pick(world, mouse);
        if let Some(tile) = hover {
            let (x, y) = screen(tile.cell.center());
            let color = if tile.kind.open() {
                WHITE
            } else {
                Color::from_hex(0xf4_81_62)
            };
            draw_poly_lines(x, y, 6, radius, 90.0, 1.8 * dpi(), color);
        }
        for node in &player.path {
            let (x, y) = screen(node.center());
            draw_circle(x, y, (scale * 0.075).max(2.0 * dpi()), GOLD);
        }
        let (x, y) = screen(player.cell.center());
        draw_poly_lines(x, y, 6, radius, 90.0, 3.6 * dpi(), INK);
        draw_poly_lines(x, y, 6, radius, 90.0, 2.0 * dpi(), GOLD);
        let (x, y) = screen(player.position());
        let hop = if player.path.is_empty() {
            0.0
        } else {
            (player.progress * std::f32::consts::PI).sin() * scale * 0.07
        };
        explorer(x, y - hop, (scale / 32.0).max(0.82 * dpi()));
        self.hud(world.seed, player, hover);
    }
    fn hud(&self, seed: u16, player: &Player, hover: Option<&Tile>) {
        let d = dpi();
        let bottom = screen_height() / d - 14.0;
        draw_rectangle(14.0 * d, 14.0 * d, 242.0 * d, 43.0 * d, INK);
        label("SWARM", 27.0, 41.0, GOLD);
        label(
            &format!("Carte {seed:04}   {:.0} %", self.zoom * 100.0),
            105.0,
            41.0,
            WHITE,
        );
        draw_rectangle(14.0 * d, (bottom - 41.0) * d, 315.0 * d, 41.0 * d, INK);
        let Cell(col, row) = player.cell;
        let terrain = hover.map_or("", |t| t.kind.name());
        label(
            &format!(
                "{col}, {row}    ·    {} pas    ·    {terrain}",
                player.steps
            ),
            26.0,
            bottom - 14.0,
            WHITE,
        );
        if screen_width() / d > 680.0 {
            let x = screen_width() / d - 303.0;
            draw_rectangle(x * d, 14.0 * d, 289.0 * d, 43.0 * d, INK);
            label(
                "Flèches ou clic    ·    H  Commandes",
                x + 12.0,
                41.0,
                WHITE,
            );
        }
        if self.blocked > 0.0 {
            label("Passage bloqué", 28.0, bottom - 54.0, INK);
        }
        if self.help {
            let x = (screen_width() / d).mul_add(0.5, -174.0);
            let y = (screen_height() / d).mul_add(0.5, -156.0);
            draw_rectangle(x * d, y * d, 348.0 * d, 312.0 * d, INK);
            let mut line = y + 32.0;
            for text in [
                "COMMANDES    ·    H pour fermer",
                "Flèches    Marcher ou maintenir",
                "Deux flèches    Diagonale",
                "Clic gauche    Choisir un chemin",
                "Clic droit maintenu    Déplacer la vue",
                "Molette ou + / -    Zoom",
                "0    Zoom initial     Espace    Recentrer",
                "G    Grille     Échap    Arrêter",
                "N    Nouvelle carte et remise à zéro",
            ] {
                label(text, x + 17.0, line, WHITE);
                line += 32.0;
            }
        }
    }
}

fn decoration(tile: Tile, x: f32, y: f32, s: f32) {
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(
            u.mul_add(s, x),
            v.mul_add(s, y),
            w * s,
            h * s,
            Color::from_hex(c),
        );
    };
    match tile.kind {
        Terrain::Pine => {
            let height = 0.7 + f32::from(tile.shade) / 1100.0;
            block(-0.06, 0.0, 0.13, 0.3, 0x76_51_3a);
            for (v, w) in [(0.17_f32, 0.38_f32), (-0.04, 0.31), (-0.24, 0.22)] {
                let base = v.mul_add(s, y);
                let top = vec2(x, (height * s).mul_add(-0.56, base));
                draw_triangle(
                    vec2(w.mul_add(-s, x), base),
                    vec2(x, base),
                    top,
                    Color::from_hex(0x43_84_56),
                );
                draw_triangle(
                    vec2(x, base),
                    vec2(w.mul_add(s, x), base),
                    top,
                    Color::from_hex(0x23_5c_49),
                );
            }
        }
        Terrain::River => block(-0.18, -0.05, 0.37, 0.05, 0x77_c8_cb),
        Terrain::Bridge => {
            block(-0.51, -0.36, 1.02, 0.72, 0x70_46_2c);
            for i in 0_u8..6 {
                block(f32::from(i) / 6.0 - 0.5, -0.27, 0.14, 0.54, 0xd7_a0_59);
            }
        }
        Terrain::Grass => {
            block(-0.21, 0.07, 0.06, 0.11, 0x70_98_4b);
            block(-0.11, 0.03, 0.06, 0.13, 0x70_98_4b);
            if tile.shade < 12 {
                block(-0.13, -0.02, 0.09, 0.09, 0xff_ed_b5);
            }
        }
        kind => {
            let tint = match kind {
                Terrain::Copper => 0xd6_76_43,
                Terrain::Iron => 0x85_a4_ba,
                Terrain::Coal => 0x44_46_4b,
                _ => 0xa2_ab_a3,
            };
            for (u, v, size) in [(-0.08, -0.03, 0.26), (0.19, 0.1, 0.15), (-0.26, 0.15, 0.12)] {
                draw_hexagon(
                    s.mul_add(u, x),
                    s.mul_add(v, y),
                    s * size,
                    s * 0.045,
                    true,
                    Color::from_hex(0x47_53_57),
                    Color::from_hex(tint),
                );
                block(u - 0.07, v - 0.08, 0.1, 0.05, 0xe6_dd_bc);
            }
        }
    }
}

fn explorer(x: f32, y: f32, k: f32) {
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(
            u.mul_add(k, x),
            v.mul_add(k, y),
            w * k,
            h * k,
            Color::from_hex(c),
        );
    };
    block(-6.0, -11.0, 12.0, 16.0, 0x29_2c_35);
    block(-8.0, -10.0, 16.0, 8.0, 0x29_2c_35);
    block(-5.0, -13.0, 10.0, 5.0, 0x29_2c_35);
    block(-6.0, -9.0, 12.0, 6.0, 0xef_58_2c);
    block(-4.0, -12.0, 8.0, 4.0, 0xff_79_30);
    block(-4.0, -8.0, 8.0, 5.0, 0xff_df_a1);
    for a in [-3.0, 1.0] {
        block(a, -7.0, 2.0, 2.0, 0x28_29_38);
    }
    block(-5.0, -2.0, 10.0, 4.0, 0xd7_3b_29);
    block(-1.0, 3.0, 2.0, 2.0, 0x97_b9_65);
    draw_triangle(
        vec2(5.0f32.mul_add(-k, x), 21.0f32.mul_add(-k, y)),
        vec2(5.0f32.mul_add(k, x), 21.0f32.mul_add(-k, y)),
        vec2(x, 15.0f32.mul_add(-k, y)),
        GOLD,
    );
}
