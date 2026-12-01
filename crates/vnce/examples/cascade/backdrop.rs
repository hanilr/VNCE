//! The cave light behind the well: slow bands of teal light that ripple down the screen,
//! with a warm flash when rows clear. One pixel per cell, so it only colors the cells'
//! backgrounds and the game looks the same in a terminal and in a window.
//!
//! With the `gpu` feature a fragment shader paints it; otherwise (or without a GPU, or
//! after `V`) the CPU runs the same formula.

use vnce::raster::{Canvas, Rgba};

/// The cave's dark colors at the top and the bottom of the screen.
const TOP: [f32; 3] = [8.0, 26.0, 32.0];
const BOTTOM: [f32; 3] = [3.0, 10.0, 14.0];
/// The color of the light bands and of the flash.
const LIGHT: [f32; 3] = [46.0, 120.0, 112.0];
const FLASH: [f32; 3] = [90.0, 80.0, 40.0];

/// Paints the backdrop.
pub struct Backdrop {
    cpu: Canvas,
    #[cfg(feature = "gpu")]
    gpu: Option<gpu::GpuBackdrop>,
    use_gpu: bool,
}

impl Backdrop {
    /// Starts the GPU when `want_gpu` is set, the `gpu` feature is on and a GPU is found.
    pub fn new(want_gpu: bool) -> Self {
        #[cfg(feature = "gpu")]
        {
            let gpu = want_gpu.then(gpu::GpuBackdrop::new).and_then(Result::ok);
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

    /// Which processor paints the backdrop, for the screen.
    pub fn label(&self) -> &'static str {
        match (self.use_gpu && self.gpu_available(), self.gpu_available()) {
            (true, _) => "GPU",
            (false, true) => "CPU (GPU OFF)",
            (false, false) => "CPU",
        }
    }

    /// The backdrop for a screen of `width` × `height` cells at `time` seconds; `flash`
    /// (0..1) lights it up after a clear.
    pub fn picture(&mut self, width: u16, height: u16, time: f32, flash: f32) -> &Canvas {
        let (width, height) = (u32::from(width), u32::from(height));
        #[cfg(feature = "gpu")]
        if self.use_gpu {
            if let Some(gpu) = &mut self.gpu {
                if let Some(canvas) = gpu.picture(width, height, time, flash) {
                    return canvas;
                }
            }
        }
        if (self.cpu.width(), self.cpu.height()) != (width, height) {
            self.cpu = Canvas::new(width, height);
        }
        paint(&mut self.cpu, time, flash);
        &self.cpu
    }
}

/// The CPU version: the same formula as the shader, pixel by pixel.
pub fn paint(canvas: &mut Canvas, time: f32, flash: f32) {
    let (width, height) = (canvas.width(), canvas.height());
    if width == 0 || height == 0 {
        return;
    }
    // Cells are about twice as tall as wide.
    let aspect = width as f32 * 0.5 / height as f32;
    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let [r, g, b] = light(u * aspect, v, time, flash);
            canvas.pixel(x as i32, y as i32, Rgba::rgb(r, g, b));
        }
    }
}

/// The color at `(px, v)`: `px` across (stretched to real proportions), `v` down (0..1).
fn light(px: f32, v: f32, time: f32, flash: f32) -> [u8; 3] {
    let wave = (px * 5.0 + time * 0.5 + (v * 3.0 - time * 0.3).sin() * 1.8).sin();
    let slow = (px * 2.3 - time * 0.35 + v * 4.0).sin();
    let band = (wave * 0.5 + 0.5) * (slow * 0.5 + 0.5);
    let ripple = (v * 14.0 + wave * 2.0 - time * 1.2).sin() * 0.5 + 0.5;
    let glow = band * band * (0.55 + 0.45 * ripple) * (1.0 - 0.6 * v);
    let warm = flash.clamp(0.0, 1.0) * (1.0 - v) * (1.0 - v);
    let mut out = [0; 3];
    for (index, channel) in out.iter_mut().enumerate() {
        let base = TOP[index] + (BOTTOM[index] - TOP[index]) * v;
        let value = base + glow * LIGHT[index] + warm * FLASH[index];
        *channel = value.round().clamp(0.0, 255.0) as u8;
    }
    out
}

#[cfg(feature = "gpu")]
mod gpu {
    use vnce::gpu::{Gpu, GpuOptions, RenderTarget, ShaderQuad};
    use vnce::raster::Canvas;

    use super::{BOTTOM, FLASH, LIGHT, TOP};

    /// The shader: the same formula as [`super::light`], written in WGSL. Colors are
    /// worked out in sRGB (0..255) like on the CPU and turned into linear light at the
    /// end, which the target stores as sRGB again.
    const SHADER: &str = "
fn to_linear(srgb: vec3<f32>) -> vec3<f32> {
    let s = clamp(round(srgb), vec3<f32>(0.0), vec3<f32>(255.0)) / 255.0;
    let low = s / 12.92;
    let high = pow((s + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, s <= vec3<f32>(0.04045));
}

fn shade(uv: vec2<f32>, time: f32, resolution: vec2<f32>) -> vec4<f32> {
    let aspect = globals.params[0].x;
    let flash = clamp(globals.params[0].y, 0.0, 1.0);
    let px = uv.x * aspect;
    let v = uv.y;
    let wave = sin(px * 5.0 + time * 0.5 + sin(v * 3.0 - time * 0.3) * 1.8);
    let slow = sin(px * 2.3 - time * 0.35 + v * 4.0);
    let band = (wave * 0.5 + 0.5) * (slow * 0.5 + 0.5);
    let ripple = sin(v * 14.0 + wave * 2.0 - time * 1.2) * 0.5 + 0.5;
    let glow = band * band * (0.55 + 0.45 * ripple) * (1.0 - 0.6 * v);
    let warm = flash * (1.0 - v) * (1.0 - v);
    let base = mix(TOP, BOTTOM, v);
    return vec4<f32>(to_linear(base + glow * LIGHT + warm * FLASH), 1.0);
}
";

    pub struct GpuBackdrop {
        gpu: Gpu,
        quad: ShaderQuad,
        target: Option<RenderTarget>,
        canvas: Canvas,
    }

    impl GpuBackdrop {
        pub fn new() -> Result<Self, String> {
            let gpu = Gpu::new(GpuOptions::default().with_env()).map_err(|e| e.to_string())?;
            let constant = |name: &str, [r, g, b]: [f32; 3]| {
                format!("const {name}: vec3<f32> = vec3<f32>({r:.1}, {g:.1}, {b:.1});\n")
            };
            let source = [
                constant("TOP", TOP),
                constant("BOTTOM", BOTTOM),
                constant("LIGHT", LIGHT),
                constant("FLASH", FLASH),
                SHADER.to_owned(),
            ]
            .concat();
            let quad = ShaderQuad::new(&gpu, &source).map_err(|e| e.to_string())?;
            Ok(Self {
                gpu,
                quad,
                target: None,
                canvas: Canvas::new(0, 0),
            })
        }

        /// Renders the backdrop and reads it back at once (it is tiny: one pixel per
        /// cell). `None` when the GPU could not deliver it.
        pub fn picture(
            &mut self,
            width: u32,
            height: u32,
            time: f32,
            flash: f32,
        ) -> Option<&Canvas> {
            if width == 0 || height == 0 {
                return None;
            }
            let fits = self
                .target
                .as_ref()
                .is_some_and(|target| (target.width(), target.height()) == (width, height));
            if !fits {
                self.target = Some(RenderTarget::new(&self.gpu, width, height));
            }
            let target = self.target.as_mut()?;
            let aspect = width as f32 * 0.5 / height as f32;
            self.quad
                .set_params([[aspect, flash, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]]);
            self.quad.render(&self.gpu, target, time, 0);
            match target.read_into(&self.gpu, &mut self.canvas) {
                Ok(true) => Some(&self.canvas),
                _ => None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_backdrop_is_dark_with_light_bands() {
        let mut backdrop = Backdrop::new(false);
        assert_eq!(backdrop.label(), "CPU");
        let picture = backdrop.picture(80, 24, 3.0, 0.0);
        assert_eq!((picture.width(), picture.height()), (80, 24));
        let brightest = picture.pixels().iter().map(|p| p.g).max().unwrap_or(0);
        let darkest = picture.pixels().iter().map(|p| p.g).min().unwrap_or(0);
        assert!(darkest <= 12, "the cave stays dark: {darkest}");
        assert!(brightest > 40, "some light gets in: {brightest}");
    }

    #[test]
    fn a_clear_lights_up_the_top() {
        let mut calm = Canvas::new(40, 20);
        let mut lit = Canvas::new(40, 20);
        paint(&mut calm, 1.0, 0.0);
        paint(&mut lit, 1.0, 1.0);
        let top = |canvas: &Canvas| {
            canvas.pixels()[..40]
                .iter()
                .map(|p| u32::from(p.r))
                .sum::<u32>()
        };
        assert!(top(&lit) > top(&calm) + 40 * 50);
    }

    /// With a GPU (software ones count), the shader paints what the CPU paints.
    #[cfg(feature = "gpu")]
    #[test]
    fn the_gpu_paints_what_the_cpu_paints() {
        let Ok(mut gpu) = gpu::GpuBackdrop::new() else {
            return;
        };
        let mut cpu = Canvas::new(64, 24);
        paint(&mut cpu, 2.5, 0.4);
        let Some(picture) = gpu.picture(64, 24, 2.5, 0.4) else {
            return;
        };
        for (a, b) in picture.pixels().iter().zip(cpu.pixels()) {
            for (x, y) in [(a.r, b.r), (a.g, b.g), (a.b, b.b)] {
                assert!(x.abs_diff(y) <= 3, "GPU {a:?} and CPU {b:?} differ");
            }
        }
    }
}
