//! The far wall of the tower. With the `gpu` feature a fragment shader paints it every
//! frame: the same bricks and windows as the CPU, plus moonbeams falling from the
//! windows, dust drifting in them and the warm light of nearby torches on the stones.
//! It is read back pipelined (one frame late) and drawn under the hall. Without the
//! feature, without a GPU, or after `V`, the CPU draws the plain wall.

use vnce::raster::Canvas;

use crate::art::draw_wall;

/// A torch lighting the wall: its flame on screen (pixels) and its flicker seed.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(
    not(feature = "gpu"),
    allow(dead_code, reason = "only the GPU paints torch light")
)]
pub struct TorchLight {
    pub x: f32,
    pub y: f32,
    pub seed: f32,
}

/// How many torches the shader lights.
pub const MAX_TORCHES: usize = 3;

pub struct Visuals {
    cpu: Canvas,
    #[cfg(feature = "gpu")]
    gpu: Option<gpu::GpuWall>,
    use_gpu: bool,
}

impl Visuals {
    /// Starts the GPU when `want_gpu` is set, the `gpu` feature is on and a GPU is found.
    pub fn new(want_gpu: bool) -> Self {
        #[cfg(feature = "gpu")]
        {
            let gpu = want_gpu.then(gpu::GpuWall::new).and_then(Result::ok);
            Self {
                cpu: Canvas::new(0, 0),
                use_gpu: gpu.is_some(),
                gpu,
            }
        }
        #[cfg(not(feature = "gpu"))]
        {
            let _ = want_gpu;
            Self {
                cpu: Canvas::new(0, 0),
                use_gpu: false,
            }
        }
    }

    /// Whether a GPU was found.
    #[cfg_attr(
        not(feature = "gpu"),
        allow(clippy::unused_self, reason = "the GPU version uses `self`")
    )]
    pub fn gpu_available(&self) -> bool {
        #[cfg(feature = "gpu")]
        {
            self.gpu.is_some()
        }
        #[cfg(not(feature = "gpu"))]
        {
            false
        }
    }

    /// Switches between the GPU and the CPU (only to the GPU when there is one).
    pub fn toggle(&mut self) {
        self.use_gpu = !self.use_gpu && self.gpu_available();
    }

    /// Which processor paints the wall, for the screen.
    pub fn label(&self) -> &'static str {
        match (self.use_gpu && self.gpu_available(), self.gpu_available()) {
            (true, _) => "GPU",
            (false, true) => "CPU (GPU off)",
            (false, false) => "CPU",
        }
    }

    /// The far wall for a view of `width` × `height` pixels with the camera at `offset`.
    pub fn wall(
        &mut self,
        width: u32,
        height: u32,
        offset: (i32, i32),
        time: f32,
        torches: &[TorchLight],
    ) -> &Canvas {
        #[cfg(feature = "gpu")]
        if self.use_gpu {
            if let Some(gpu) = &mut self.gpu {
                return gpu.wall(width, height, offset, time, torches);
            }
        }
        let _ = torches;
        if (self.cpu.width(), self.cpu.height()) != (width, height) {
            self.cpu = Canvas::new(width, height);
        }
        draw_wall(&mut self.cpu, offset, time);
        &self.cpu
    }
}

#[cfg(feature = "gpu")]
mod gpu {
    use vnce::gpu::{Gpu, GpuOptions, Readback, RenderTarget, ShaderQuad};
    use vnce::raster::Canvas;

    use super::{MAX_TORCHES, TorchLight};
    use crate::art::{draw_wall, far_offset};

    /// The wall in WGSL. The bricks and windows follow `draw_wall` pixel for pixel; colors
    /// are worked out in sRGB (0..255) and turned into linear light at the end.
    const SHADER: &str = "
const WALL_TOP: vec3<f32> = vec3<f32>(34.0, 30.0, 52.0);
const WALL_BOTTOM: vec3<f32> = vec3<f32>(22.0, 20.0, 34.0);
const MORTAR: vec3<f32> = vec3<f32>(18.0, 15.0, 28.0);
const SKY: vec3<f32> = vec3<f32>(20.0, 28.0, 70.0);
const SKY_LOW: vec3<f32> = vec3<f32>(46.0, 40.0, 96.0);
const SILL: vec3<f32> = vec3<f32>(70.0, 64.0, 96.0);
const MOON: vec3<f32> = vec3<f32>(240.0, 236.0, 200.0);
const MOONLIGHT: vec3<f32> = vec3<f32>(160.0, 172.0, 236.0);
const DUST: vec3<f32> = vec3<f32>(236.0, 236.0, 255.0);
const FIRE: vec3<f32> = vec3<f32>(255.0, 150.0, 60.0);

fn to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let s = clamp(srgb, vec3<f32>(0.0), vec3<f32>(255.0)) / 255.0;
    let low = s / 12.92;
    let high = pow((s + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, s <= vec3<f32>(0.04045));
}

fn wrap(a: f32, n: f32) -> f32 {
    return a - n * floor(a / n);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// One window at (lx, ly) inside its 160 pixel stretch of wall.
fn window(lx: f32, ly: f32, index: f32, time: f32, base: vec3<f32>) -> vec3<f32> {
    var c = base;
    let arch = (ly >= 8.0 && ly < 52.0 && lx < 24.0)
        || (ly >= 3.0 && ly < 8.0 && lx >= 4.0 && lx < 20.0)
        || (ly >= 0.0 && ly < 3.0 && lx >= 8.0 && lx < 16.0);
    if (arch) {
        c = select(SKY, SKY_LOW, ly >= 40.0);
        if (wrap(index, 3.0) == 0.0) {
            let a = vec2<f32>(lx - 15.0, ly - 18.0);
            let b = vec2<f32>(lx - 17.0, ly - 16.0);
            if (dot(a, a) <= 25.0 && dot(b, b) > 16.0) {
                c = MOON;
            }
        }
        let level = 100.0 + floor((sin(time * 1.5 + index) * 0.5 + 0.5) * 120.0);
        if ((lx == 6.0 && ly == 12.0) || (lx == 18.0 && ly == 30.0)) {
            c = vec3<f32>(level, level, 255.0);
        }
    }
    if (lx >= 11.0 && lx < 13.0 && ly >= 2.0 && ly < 52.0) {
        c = SILL;
    }
    if (lx < 24.0 && ly >= 26.0 && ly < 28.0) {
        c = SILL;
    }
    var sx = lx;
    if (sx >= 158.0) {
        sx = sx - 160.0;
    }
    if (sx >= -2.0 && sx < 26.0 && ly >= 52.0 && ly < 55.0) {
        c = SILL;
    }
    return c;
}

// How much moonlight falls on (lx, ly): a shaft from the window down and to the right.
fn beam(lx: f32, ly: f32) -> f32 {
    let depth = ly - 46.0;
    if (depth < 0.0 || depth > 150.0 || (ly < 55.0 && lx < 26.0 && depth < 9.0)) {
        return 0.0;
    }
    let bx = lx - depth * 0.45;
    if (bx < 1.0 || bx > 23.0) {
        return 0.0;
    }
    let edge = clamp(min(bx - 1.0, 23.0 - bx) / 5.0, 0.0, 1.0);
    return edge * (1.0 - depth / 150.0);
}

fn shade(uv: vec2<f32>, time: f32, resolution: vec2<f32>) -> vec4<f32> {
    let pixel = floor(uv * resolution);
    let far = pixel + globals.params[0].xy;

    // The wall and its bricks.
    let t = pixel.y / max(resolution.y, 1.0);
    var c = floor(mix(WALL_TOP, WALL_BOTTOM, t));
    let row = floor(far.y / 12.0);
    let shift = select(12.0, 0.0, wrap(row, 2.0) == 0.0);
    if (wrap(far.y, 12.0) == 0.0 || wrap(far.x + shift, 24.0) == 0.0) {
        c = MORTAR;
    }

    // The windows, one every 160 pixels.
    let index = floor((far.x - 60.0) / 160.0);
    let lx = far.x - 60.0 - index * 160.0;
    let ly = far.y - 34.0;
    c = window(lx, ly, index, time, c);

    // Moonbeams, brighter from the windows with the moon, and dust drifting in them.
    let strength = select(0.65, 1.0, wrap(index, 3.0) == 0.0);
    let light = beam(lx, ly) * strength;
    c = mix(c, MOONLIGHT, light * 0.2);
    let drift = vec2<f32>(sin(time * 0.4 + far.y * 0.05) * 3.0, time * 5.0);
    let q = far + drift;
    let cell = floor(q / 6.0);
    let h = hash(cell);
    let f = q - cell * 6.0;
    if (h > 0.8 && abs(f.x - 3.0) < 0.6 && abs(f.y - 3.0) < 0.6) {
        c = mix(c, DUST, light * (0.6 + 0.4 * sin(time * 2.0 + h * 30.0)));
    }

    // Torch light on the stones.
    for (var k = 1; k <= 3; k = k + 1) {
        let torch = globals.params[k];
        if (torch.z > 0.0) {
            let flicker = sin(time * 11.0 + torch.w) * 0.5 + sin(time * 17.0 + torch.w * 2.0) * 0.5;
            let reach = 70.0 + flicker * 5.0;
            let a = max(0.0, 1.0 - distance(pixel, torch.xy) / reach);
            c = mix(c, FIRE, a * a * 0.3 * torch.z);
        }
    }
    return vec4<f32>(to_linear(c), 1.0);
}
";

    pub struct GpuWall {
        gpu: Gpu,
        quad: ShaderQuad,
        target: Option<RenderTarget>,
        canvas: Canvas,
    }

    impl GpuWall {
        pub fn new() -> Result<Self, String> {
            let gpu = Gpu::new(GpuOptions::default().with_env()).map_err(|e| e.to_string())?;
            let quad = ShaderQuad::new(&gpu, SHADER).map_err(|e| e.to_string())?;
            Ok(Self {
                gpu,
                quad,
                target: None,
                canvas: Canvas::new(0, 0),
            })
        }

        pub fn wall(
            &mut self,
            width: u32,
            height: u32,
            offset: (i32, i32),
            time: f32,
            torches: &[TorchLight],
        ) -> &Canvas {
            let fits = self
                .target
                .as_ref()
                .is_some_and(|target| (target.width(), target.height()) == (width, height));
            if !fits && width > 0 && height > 0 {
                // Pipelined readback: the CPU never waits for the GPU (one frame late).
                self.target = Some(
                    RenderTarget::new(&self.gpu, width, height).with_readback(Readback::Pipelined),
                );
            }
            let far = far_offset(offset);
            let mut params = [[0.0; 4]; 4];
            params[0] = [far.0 as f32, far.1 as f32, 0.0, 0.0];
            for (slot, torch) in params[1..].iter_mut().zip(torches.iter().take(MAX_TORCHES)) {
                *slot = [torch.x, torch.y, 1.0, torch.seed];
            }
            self.quad.set_params(params);
            if let Some(target) = &mut self.target {
                self.quad.render(&self.gpu, target, time, 0);
                // A failed readback keeps the last picture.
                let _ = target.read_into(&self.gpu, &mut self.canvas);
            }
            // The first picture after a resize arrives a frame later: until then, the
            // CPU's.
            if (self.canvas.width(), self.canvas.height()) != (width, height) {
                self.canvas = Canvas::new(width, height);
                draw_wall(&mut self.canvas, offset, time);
            }
            &self.canvas
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// With a GPU (software ones count), the shader's wall matches the CPU's away from
        /// the moonbeams and torches: the same bricks and windows.
        #[test]
        fn the_gpu_wall_has_the_cpu_bricks_and_windows() {
            let Ok(mut gpu) = GpuWall::new() else {
                return;
            };
            let (width, height) = (320, 200);
            let mut cpu = Canvas::new(width, height);
            draw_wall(&mut cpu, (500, 40), 1.0);
            // Twice: the pipelined readback delivers the first picture one frame late.
            let _ = gpu.wall(width, height, (500, 40), 1.0, &[]);
            let picture = gpu.wall(width, height, (500, 40), 1.0, &[]).clone();
            // The top rows hold bricks and window tops, above every moonbeam.
            let rows = 40 * width as usize;
            let close = picture.pixels()[..rows]
                .iter()
                .zip(&cpu.pixels()[..rows])
                .filter(|(a, b)| a.r.abs_diff(b.r) <= 3 && a.b.abs_diff(b.b) <= 3)
                .count();
            assert!(close * 100 >= rows * 97, "{close} of {rows} pixels match");
        }
    }
}
