//! # `vnce_gpu`
//!
//! GPU rendering for the Variation CLI Engine with `wgpu` (Vulkan, DX12, Metal or
//! OpenGL):
//!
//! - [`Gpu`]: connects to a GPU, with a software fallback for machines without one
//!   ([`GpuOptions`] chooses the GPU and the graphics API, [`GpuInfo`] tells which one).
//! - [`RenderTarget`]: an offscreen image to render to, read back into a
//!   [`vnce_raster::Canvas`] with [`RenderTarget::read_into`].
//! - [`ShaderQuad`]: a full-screen fragment shader from one WGSL function.
//! - [`MeshRenderer`]: colored 3D meshes with depth testing and anti-aliasing, lit by a
//!   sun and ambient light ([`Light`]) and faded into distance fog ([`Fog`]), with a
//!   small [`Mat4`] type and [`Camera3d`] (with vector helpers in
//!   [`vnce_core::math`]) for transforms and cameras.
//!
//! The canvas is then shown like any other: with `Frame::draw_image` (real pixels through
//! Kitty, Sixel or iTerm2, or cells) or `Canvas::render` (cells). Use
//! `Frame::image_pixel_size` to render at exactly the resolution that will be shown.
//!
//! ```no_run
//! use vnce_gpu::{Gpu, GpuOptions, RenderTarget};
//! use vnce_raster::{Canvas, Rgba};
//!
//! let gpu = Gpu::new(GpuOptions::default())?;
//! let mut target = RenderTarget::new(&gpu, 320, 200);
//! target.clear(&gpu, Rgba::rgb(30, 60, 90));
//! // ... a `ShaderQuad` or a `MeshRenderer` renders into `target` ...
//! let mut canvas = Canvas::new(0, 0);
//! target.read_into(&gpu, &mut canvas)?;
//! # Ok::<(), vnce_gpu::GpuError>(())
//! ```
//!
//! `wgpu` itself is not part of the API: its new versions come with minor vnce releases.
//!
//! Games usually use it through the [`vnce`](https://docs.rs/vnce) crate, as `vnce::gpu`.
//!
//! This crate is part of the **Variation** ecosystem.

pub mod color;
mod error;
mod gpu;
mod math;
mod mesh;
mod shader;
mod target;

pub use error::GpuError;
pub use gpu::{Backend, Backends, DeviceKind, Gpu, GpuInfo, GpuOptions, Power};
pub use math::{Camera3d, Mat4, Vec3};
pub use mesh::{
    Fog, Light, Mesh, MeshDraw, MeshRenderer, MeshRendererOptions, MeshScene, Vertex, flat_shaded,
};
pub use shader::ShaderQuad;
pub use target::{Readback, RenderTarget};
