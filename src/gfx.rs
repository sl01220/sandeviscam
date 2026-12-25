//! The picture everything is drawn into.
pub const W: i32 = 320;
pub const H: i32 = 170;
pub type Rgb = [u8; 3];
pub const BLACK: Rgb = [0, 0, 0];
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb { std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k.clamp(0.0, 1.0)) as u8) }

pub struct Canvas { pub px: Vec<Rgb> }
impl Canvas {
    pub fn new() -> Canvas { Canvas { px: vec![BLACK; (W * H) as usize] } }
}
pub fn to565(c: Rgb) -> u16 { (c[0] as u16 >> 3) << 11 | (c[1] as u16 >> 2) << 5 | c[2] as u16 >> 3 }
