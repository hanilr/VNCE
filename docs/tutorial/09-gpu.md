# 9. The GPU

The CPU canvas of chapter 3 is enough for pixel art and 2D worlds. For effects that touch
every pixel every frame (glowing skies, water, raymarched scenes) or for 3D, the `gpu`
feature renders with the graphics card through [`wgpu`](https://wgpu.rs) (Vulkan, Metal,
DirectX 12 or OpenGL):

```toml
[dependencies]
vnce = { version = "0.6", features = ["gpu"] }
```

The GPU draws into a **render target**, an image that lives on the graphics card. In a
terminal the image is read back into a `Canvas` and shown like any other picture (with
Kitty, Sixel, iTerm2 or cells); in a native window (chapter 11) it is shown directly,
without the trip back to the CPU.

## Connecting to the GPU

`Gpu::new` finds a graphics card, or a software renderer on machines without one (WARP on
Windows, llvmpipe on Linux: slow, but it works). It can still fail, for example over SSH
on a server, so keep a CPU way to draw:

```rust,no_run
use vnce::vnce_gpu::{Gpu, GpuOptions};

let gpu = match Gpu::new(GpuOptions::default()) {
    Ok(gpu) => Some(gpu),
    Err(error) => {
        eprintln!("{error}: drawing on the CPU instead");
        None
    }
};
if let Some(gpu) = &gpu {
    println!("{}", gpu.info()); // the card, its driver and the API in use
}
```

The process keeps one GPU: a second `Gpu::new` returns the same one, and a native window
shares it. `VNCE_GPU_BACKEND=vulkan` (or `dx12`, `metal`, `gl`) and `VNCE_GPU_POWER=low`
let players choose another card or API.

## A shader on the whole picture

`ShaderQuad` runs one WGSL function for every pixel of a target, like a Shadertoy. `uv`
goes from `(0, 0)` at the top left to `(1, 1)` at the bottom right; the result is a linear
color:

```rust,no_run
use vnce::vnce_core::Rect;
use vnce::vnce_gpu::{Gpu, GpuOptions, RenderTarget, ShaderQuad};
use vnce::vnce_raster::Canvas;
use vnce::vnce_runtime::{Context, Game, RunConfig};
use vnce::vnce_term::Frame;

const SKY: &str = "
fn shade(uv: vec2<f32>, time: f32, resolution: vec2<f32>) -> vec4<f32> {
    // Keep circles round: x scaled by the picture's real aspect ratio.
    let p = (uv - 0.5) * vec2<f32>(globals.aspect, 1.0);
    let glow = 0.02 / length(p - vec2<f32>(0.3 * sin(time), 0.0));
    let sky = mix(vec3<f32>(0.1, 0.1, 0.3), vec3<f32>(0.8, 0.4, 0.2), uv.y);
    return vec4<f32>(sky + glow, 1.0);
}
";

struct Sky {
    gpu: Gpu,
    shader: ShaderQuad,
    target: RenderTarget,
    /// Where the picture is read back to in a terminal; kept between frames.
    canvas: Canvas,
}

impl Game for Sky {
    fn update(&mut self, _ctx: &mut Context) {}

    fn render(&mut self, ctx: &Context, frame: &mut Frame<'_>) {
        let area = Rect::from(ctx.size());
        // Render at exactly the resolution that will be shown.
        let (width, height) = frame.image_pixel_size(area);
        if width == 0 || height == 0 {
            return;
        }
        self.target.resize(&self.gpu, width, height);
        self.shader.set_pixel_aspect(frame.image_pixel_aspect());
        self.shader
            .render(&self.gpu, &self.target, ctx.elapsed().as_secs_f32(), 0);
        // Shown directly in a window, read back and drawn in a terminal.
        let _ = self.target.show(&self.gpu, frame, area, &mut self.canvas);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let gpu = Gpu::new(GpuOptions::default())?;
    let shader = ShaderQuad::new(&gpu, SKY)?; // compile errors name the line
    let target = RenderTarget::new(&gpu, 1, 1);
    let mut game = Sky { gpu, shader, target, canvas: Canvas::new(0, 0) };
    vnce::run(&mut game, RunConfig::default())?;
    Ok(())
}
```

`frame.image_pixel_size(area)` is the size the picture will have on the screen: real
pixels with a graphics protocol, sub-cell pixels with cells. Rendering exactly that much
keeps the GPU's work small and the picture sharp. Cell pixels are often not square;
`set_pixel_aspect` passes that on, so `globals.aspect` is the picture's real shape.

The shader can read the game's own values: `shader.set_params` fills `globals.params`
with four `vec4<f32>` (a camera position, a color, a score), and `globals.frame` holds the
frame number passed to `render`.

## Your own render passes

`RenderTarget::view()` is an ordinary `wgpu` texture view, and `gpu.device()` and
`gpu.queue()` are `wgpu`'s own objects (the crate re-exports its `wgpu` as
`vnce::vnce_gpu::wgpu`), so any `wgpu` code can draw into a target:

```rust,no_run
use vnce::vnce_gpu::{Gpu, GpuOptions, RenderTarget, wgpu};

let gpu = Gpu::new(GpuOptions::default())?;
let target = RenderTarget::new(&gpu, 320, 180);
let mut encoder = gpu
    .device()
    .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
{
    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target.view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..wgpu::RenderPassDescriptor::default()
    });
    // set_pipeline, set_bind_group, draw ... with your own pipeline.
}
gpu.queue().submit([encoder.finish()]);
# Ok::<(), vnce::vnce_gpu::GpuError>(())
```

## Reading pictures back

In a terminal every frame comes back from the GPU (`target.read_into(&gpu, &mut canvas)`,
which `show` calls for you). That waits for the GPU to finish. With
`target.set_readback(Readback::Pipelined)` the canvas gets the previous frame instead,
so the CPU and the GPU work at the same time; the picture is one frame late, which
nobody notices at 60 FPS. The first frame after a resize has nothing to show yet.

GPU pictures can be mixed with everything else: read the target into a canvas, draw
sprites or text over it with the canvas functions of chapter 3, then show the canvas.

## When to use it

- Full-screen effects and 3D (next chapter): the GPU wins by far.
- Pixel art of a few hundred pixels: the CPU canvas is simpler and fast enough.
- Showing the result costs the same as any picture: in a terminal the display method of
  chapter 8 still decides how fast frames arrive.

The `gpu_shader` example is a raymarched scene with soft shadows (`cargo run --release
--features gpu --example gpu_shader`); `--bench` prints the render and readback times.

Next: [3D](10-3d.md).
