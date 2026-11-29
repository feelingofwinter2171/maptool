//! terrain_xyz — turn a point on a map into world XYZ.

//!

//! Inputs

//!   * a color map   (RGBA bytes, what you *see*)

//!   * a height map  (RGBA bytes, what the elevation is)

//!   * telemetry     (world-space bounds the maps cover: x/y extents + z range)

//!

//! Both maps are addressed with normalized UV coordinates (u: 0 = left,

//! 1 = right; v: 0 = top, 1 = bottom), so the two images may have different

//! resolutions as long as they cover the same ground footprint.

//!

//! World convention: X = east, Y = north, Z = up. The TOP of the image is

//! `y_max` (north-up). Swap y_min / y_max in telemetry if your data is flipped.



use wasm_bindgen::prelude::*;



/// Result of a lookup. All fields are readable from JS (`s.x`, `s.z`, ...).

#[wasm_bindgen]

#[derive(Clone, Copy, Debug, Default, PartialEq)]

pub struct Sample {

    pub x: f64,

    pub y: f64,

    pub z: f64,

    pub u: f64,

    pub v: f64,

    pub r: u8,

    pub g: u8,

    pub b: u8,

    /// false when the query fell outside the map footprint (values are clamped).

    pub valid: bool,

}



struct Raster {

    w: usize,

    h: usize,

    data: Vec<u8>, // RGBA

}



impl Raster {

    fn new(rgba: &[u8], w: u32, h: u32) -> Result<Self, JsError> {

        let (w, h) = (w as usize, h as usize);

        if w == 0 || h == 0 {

            return Err(JsError::new("image has zero width or height"));

        }

        if rgba.len() != w * h * 4 {

            return Err(JsError::new(&format!(

                "expected {} RGBA bytes for {}x{}, got {}",

                w * h * 4,

                w,

                h,

                rgba.len()

            )));

        }

        Ok(Self { w, h, data: rgba.to_vec() })

    }



    #[inline]

    fn texel(&self, x: usize, y: usize) -> [u8; 4] {

        let x = x.min(self.w - 1);

        let y = y.min(self.h - 1);

        let i = (y * self.w + x) * 4;

        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]

    }



    /// Bilinear sample (texel-center aligned) of an arbitrary per-texel function.

    fn bilinear<F: Fn([u8; 4]) -> f64>(&self, u: f64, v: f64, f: F) -> f64 {

        let fx = (u * self.w as f64 - 0.5).clamp(0.0, (self.w - 1) as f64);

        let fy = (v * self.h as f64 - 0.5).clamp(0.0, (self.h - 1) as f64);

        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);

        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);

        let a = f(self.texel(x0, y0));

        let b = f(self.texel(x0 + 1, y0));

        let c = f(self.texel(x0, y0 + 1));

        let d = f(self.texel(x0 + 1, y0 + 1));

        let top = a + (b - a) * tx;

        let bot = c + (d - c) * tx;

        top + (bot - top) * ty

    }

}



/// How elevation is encoded in the heightmap.

#[derive(Clone, Copy, PartialEq, Debug)]

enum HeightEncoding {

    /// 8-bit grayscale (red channel), 0..255 mapped to z_min..z_max.

    Gray8,

    /// 16-bit: R = high byte, G = low byte, 0..65535 mapped to z_min..z_max.

    Gray16,

    /// Mapbox/Terrarium-style Terrain-RGB: meters = -10000 + (R*65536 + G*256 + B) * 0.1.

    /// z_min / z_max are ignored.

    TerrainRgb,

}



#[wasm_bindgen]

pub struct TerrainMap {

    x_min: f64,

    x_max: f64,

    y_min: f64,

    y_max: f64,

    z_min: f64,

    z_max: f64,

    encoding: HeightEncoding,

    height: Option<Raster>,

    color: Option<Raster>,

}



#[wasm_bindgen]

impl TerrainMap {

    /// `telemetry`: world bounds covered by the images.

    #[wasm_bindgen(constructor)]

    pub fn new(

        x_min: f64,

        x_max: f64,

        y_min: f64,

        y_max: f64,

        z_min: f64,

        z_max: f64,

    ) -> Result<TerrainMap, JsError> {

        let mut m = TerrainMap {

            x_min: 0.0,

            x_max: 1.0,

            y_min: 0.0,

            y_max: 1.0,

            z_min: 0.0,

            z_max: 1.0,

            encoding: HeightEncoding::Gray8,

            height: None,

            color: None,

        };

        m.set_telemetry(x_min, x_max, y_min, y_max, z_min, z_max)?;

        Ok(m)

    }



    pub fn set_telemetry(

        &mut self,

        x_min: f64,

        x_max: f64,

        y_min: f64,

        y_max: f64,

        z_min: f64,

        z_max: f64,

    ) -> Result<(), JsError> {

        let all = [x_min, x_max, y_min, y_max, z_min, z_max];

        if all.iter().any(|v| !v.is_finite()) {

            return Err(JsError::new("telemetry values must be finite numbers"));

        }

        if x_max == x_min || y_max == y_min {

            return Err(JsError::new("telemetry extents must be non-zero"));

        }

        self.x_min = x_min;

        self.x_max = x_max;

        self.y_min = y_min;

        self.y_max = y_max;

        self.z_min = z_min;

        self.z_max = z_max;

        Ok(())

    }



    /// 0 = 8-bit gray, 1 = 16-bit (R<<8 | G), 2 = Terrain-RGB.

    pub fn set_height_encoding(&mut self, encoding: u8) -> Result<(), JsError> {

        self.encoding = match encoding {

            0 => HeightEncoding::Gray8,

            1 => HeightEncoding::Gray16,

            2 => HeightEncoding::TerrainRgb,

            _ => return Err(JsError::new("encoding must be 0, 1 or 2")),

        };

        Ok(())

    }



    /// `rgba` is the raw ImageData bytes (length = width*height*4).

    pub fn load_heightmap(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), JsError> {

        self.height = Some(Raster::new(rgba, width, height)?);

        Ok(())

    }



    pub fn load_colormap(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), JsError> {

        self.color = Some(Raster::new(rgba, width, height)?);

        Ok(())

    }



    pub fn colormap_width(&self) -> u32 {

        self.color.as_ref().map_or(0, |r| r.w as u32)

    }

    pub fn colormap_height(&self) -> u32 {

        self.color.as_ref().map_or(0, |r| r.h as u32)

    }



    // ---------- coordinate conversion ----------



    /// (u,v) in 0..1 -> world (x,y).

    pub fn uv_to_world(&self, u: f64, v: f64) -> Vec<f64> {

        vec![

            self.x_min + u * (self.x_max - self.x_min),

            self.y_max - v * (self.y_max - self.y_min),

        ]

    }



    /// World (x,y) -> [u, v] (may lie outside 0..1).

    pub fn world_to_uv(&self, x: f64, y: f64) -> Vec<f64> {

        vec![

            (x - self.x_min) / (self.x_max - self.x_min),

            (self.y_max - y) / (self.y_max - self.y_min),

        ]

    }



    // ---------- sampling ----------



    /// Elevation at normalized UV (bilinear). Returns z_min if no heightmap is loaded.

    pub fn height_at_uv(&self, u: f64, v: f64) -> f64 {

        let Some(h) = &self.height else { return self.z_min };

        match self.encoding {

            HeightEncoding::Gray8 => {

                let t = h.bilinear(u, v, |p| p[0] as f64 / 255.0);

                self.z_min + t * (self.z_max - self.z_min)

            }

            HeightEncoding::Gray16 => {

                let t = h.bilinear(u, v, |p| (p[0] as f64 * 256.0 + p[1] as f64) / 65535.0);

                self.z_min + t * (self.z_max - self.z_min)

            }

            HeightEncoding::TerrainRgb => h.bilinear(u, v, |p| {

                -10000.0 + (p[0] as f64 * 65536.0 + p[1] as f64 * 256.0 + p[2] as f64) * 0.1

            }),

        }

    }



    fn color_at_uv(&self, u: f64, v: f64) -> (u8, u8, u8) {

        let Some(c) = &self.color else { return (0, 0, 0) };

        let ch = |i: usize| c.bilinear(u, v, |p| p[i] as f64).round().clamp(0.0, 255.0) as u8;

        (ch(0), ch(1), ch(2))

    }



    /// Full lookup from normalized UV.

    pub fn sample_uv(&self, u: f64, v: f64) -> Sample {

        let valid = (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v);

        let (uc, vc) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));

        let w = self.uv_to_world(uc, vc);

        let (r, g, b) = self.color_at_uv(uc, vc);

        Sample { x: w[0], y: w[1], z: self.height_at_uv(uc, vc), u: uc, v: vc, r, g, b, valid }

    }



    /// Lookup from a pixel position on the COLOR map (what the user clicks on).

    /// Fractional pixels are fine. Falls back to the heightmap size if no color map.

    pub fn sample_pixel(&self, px: f64, py: f64) -> Sample {

        let (w, h) = match (&self.color, &self.height) {

            (Some(c), _) => (c.w, c.h),

            (None, Some(hm)) => (hm.w, hm.h),

            _ => (1, 1),

        };

        self.sample_uv(px / w as f64, py / h as f64)

    }



    /// Lookup from world (x, y): the telemetry-driven direction. Z is read from the map.

    pub fn sample_world(&self, x: f64, y: f64) -> Sample {

        let uv = self.world_to_uv(x, y);

        self.sample_uv(uv[0], uv[1])

    }



    // ---------- ray casting ----------



    /// March a ray (e.g. a camera/sensor line of sight from telemetry) until it

    /// first passes below the terrain. Direction need not be normalized.

    /// `step` is in world units (try the map's meters-per-pixel).

    /// Returns `undefined` in JS when nothing is hit.

    pub fn raycast(

        &self,

        ox: f64,

        oy: f64,

        oz: f64,

        dx: f64,

        dy: f64,

        dz: f64,

        max_dist: f64,

        step: f64,

    ) -> Option<Sample> {

        let len = (dx * dx + dy * dy + dz * dz).sqrt();

        if len == 0.0 || step <= 0.0 || !max_dist.is_finite() {

            return None;

        }

        let (dx, dy, dz) = (dx / len, dy / len, dz / len);

        let terrain = |t: f64| -> Option<(f64, f64)> {

            let (x, y, z) = (ox + dx * t, oy + dy * t, oz + dz * t);

            let uv = self.world_to_uv(x, y);

            if !(0.0..=1.0).contains(&uv[0]) || !(0.0..=1.0).contains(&uv[1]) {

                return None;

            }

            Some((z, self.height_at_uv(uv[0], uv[1])))

        };



        let mut prev: Option<(f64, bool)> = None; // (t, was_above)

        let mut t = 0.0;

        while t <= max_dist {

            match terrain(t) {

                Some((z, h)) => {

                    let above = z >= h;

                    if let Some((t0, true)) = prev {

                        if !above {

                            // bisect between t0 (above) and t (below)

                            let (mut lo, mut hi) = (t0, t);

                            for _ in 0..24 {

                                let mid = 0.5 * (lo + hi);

                                match terrain(mid) {

                                    Some((zm, hm)) if zm >= hm => lo = mid,

                                    _ => hi = mid,

                                }

                            }

                            let hit = 0.5 * (lo + hi);

                            let s = self.sample_world(ox + dx * hit, oy + dy * hit);

                            return Some(s);

                        }

                    } else if !above && prev.is_none() && t == 0.0 {

                        // origin already underground: report the surface point below it

                        return Some(self.sample_world(ox, oy));

                    }

                    prev = Some((t, above));

                }

                None => prev = None,

            }

            t += step;

        }

        None

    }

}



#[cfg(test)]

mod tests {

    use super::*;



    fn flat_gradient() -> Vec<u8> {

        // 2x1 image: left texel = 0, right texel = 255

        vec![0, 0, 0, 255, 255, 255, 255, 255]

    }



    #[test]

    fn maps_uv_to_world_and_height() {

        let mut m = TerrainMap::new(0.0, 100.0, 0.0, 50.0, 0.0, 1000.0).ok().unwrap();

        m.load_heightmap(&flat_gradient(), 2, 1).ok().unwrap();

        let left = m.sample_uv(0.0, 0.5);

        let right = m.sample_uv(1.0, 0.5);

        assert!((left.x - 0.0).abs() < 1e-9 && (right.x - 100.0).abs() < 1e-9);

        assert!((left.y - 25.0).abs() < 1e-9);

        assert!(left.z.abs() < 1e-6);

        assert!((right.z - 1000.0).abs() < 1e-6);

        assert!(m.sample_uv(1.5, 0.5).valid == false);

    }



    /// 0..100 x 0..100 map whose terrain is flat at z = 50.

    fn flat_plateau() -> TerrainMap {

        let mut m = TerrainMap::new(0.0, 100.0, 0.0, 100.0, 0.0, 50.0).ok().unwrap();

        m.load_heightmap(&[255; 2 * 2 * 4], 2, 2).ok().unwrap();

        m

    }



    #[test]

    fn raycast_straight_down_hits_surface() {

        let m = flat_plateau();

        let s = m.raycast(30.0, 70.0, 200.0, 0.0, 0.0, -1.0, 500.0, 1.0).unwrap();

        assert!((s.x - 30.0).abs() < 1e-6 && (s.y - 70.0).abs() < 1e-6);

        assert!((s.z - 50.0).abs() < 1e-6);

        assert!(s.valid);

    }



    #[test]

    fn raycast_slanted_hit_is_refined_between_steps() {

        let m = flat_plateau();

        // From (10, 50, 100) heading +x and down at 45 degrees: lands at x = 60.

        // A coarse step must still be refined to the exact crossing.

        let s = m.raycast(10.0, 50.0, 100.0, 1.0, 0.0, -1.0, 500.0, 7.0).unwrap();

        assert!((s.x - 60.0).abs() < 1e-3, "x = {}", s.x);

        assert!((s.y - 50.0).abs() < 1e-9);

    }



    #[test]

    fn raycast_misses() {

        let m = flat_plateau();

        // pointing up

        assert!(m.raycast(50.0, 50.0, 100.0, 0.0, 0.0, 1.0, 500.0, 1.0).is_none());

        // too short to reach the ground

        assert!(m.raycast(50.0, 50.0, 100.0, 0.0, 0.0, -1.0, 10.0, 1.0).is_none());

        // leaves the footprint before descending far enough

        assert!(m.raycast(50.0, 50.0, 100.0, 1.0, 0.0, -0.1, 500.0, 1.0).is_none());

        // degenerate inputs

        assert!(m.raycast(50.0, 50.0, 100.0, 0.0, 0.0, 0.0, 500.0, 1.0).is_none());

        assert!(m.raycast(50.0, 50.0, 100.0, 0.0, 0.0, -1.0, 500.0, 0.0).is_none());

    }



    #[test]

    fn raycast_from_underground_reports_surface_below() {

        let m = flat_plateau();

        let s = m.raycast(20.0, 20.0, 10.0, 1.0, 0.0, 0.0, 500.0, 1.0).unwrap();

        assert!((s.x - 20.0).abs() < 1e-9 && (s.z - 50.0).abs() < 1e-6);

    }



    #[test]

    fn world_roundtrip() {

        let m = TerrainMap::new(-10.0, 10.0, -5.0, 5.0, 0.0, 1.0).ok().unwrap();

        let uv = m.world_to_uv(3.0, 2.0);

        let w = m.uv_to_world(uv[0], uv[1]);

        assert!((w[0] - 3.0).abs() < 1e-9 && (w[1] - 2.0).abs() < 1e-9);

    }

}
