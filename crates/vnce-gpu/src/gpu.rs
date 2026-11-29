//! Connecting to a GPU: [`Gpu`], [`GpuOptions`] and [`GpuInfo`].

use std::fmt;
use std::sync::Mutex;

use crate::GpuError;

/// The GPU shared by everything in this process (see [`Gpu::new`]).
static SHARED: Mutex<Option<Gpu>> = Mutex::new(None);
/// The device a native window draws with, when it shows this process's textures
/// directly (see [`Gpu::presents`]).
static PRESENTING: Mutex<Option<wgpu::Device>> = Mutex::new(None);

/// Held while a GPU is being created, so threads that ask at the same time wait for it
/// and share it instead of creating several devices at once (which crashed the software
/// Vulkan driver lavapipe once on the CI, with tests running in parallel).
static CREATING: Mutex<()> = Mutex::new(());

/// Which GPU to prefer on machines with more than one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Power {
    /// The fastest GPU (usually a discrete one).
    #[default]
    High,
    /// The most power-efficient GPU (usually an integrated one).
    Low,
}

/// A graphics API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Backend {
    /// Vulkan (Windows, Linux, Android).
    Vulkan,
    /// Direct3D 12 (Windows).
    Dx12,
    /// Metal (macOS, iOS).
    Metal,
    /// OpenGL or OpenGL ES (everywhere, the slowest).
    Gl,
    /// An API vnce has no name for (only reported in [`GpuInfo`], never chosen).
    Other,
}

impl Backend {
    /// The same API in `wgpu`'s terms (none for [`Backend::Other`]).
    fn to_wgpu(self) -> wgpu::Backends {
        match self {
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::Dx12 => wgpu::Backends::DX12,
            Self::Metal => wgpu::Backends::METAL,
            Self::Gl => wgpu::Backends::GL,
            Self::Other => wgpu::Backends::empty(),
        }
    }

    /// The API `wgpu` reports.
    fn from_wgpu(backend: wgpu::Backend) -> Self {
        match backend {
            wgpu::Backend::Vulkan => Self::Vulkan,
            wgpu::Backend::Dx12 => Self::Dx12,
            wgpu::Backend::Metal => Self::Metal,
            wgpu::Backend::Gl => Self::Gl,
            _ => Self::Other,
        }
    }
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Vulkan => "vulkan",
            Self::Dx12 => "dx12",
            Self::Metal => "metal",
            Self::Gl => "gl",
            Self::Other => "other",
        })
    }
}

/// A set of graphics APIs, for [`GpuOptions::backends`].
///
/// ```
/// use vnce_gpu::{Backend, Backends};
///
/// let vulkan_or_gl = Backends::none().with(Backend::Vulkan).with(Backend::Gl);
/// assert!(vulkan_or_gl.contains(Backend::Gl));
/// assert!(!vulkan_or_gl.contains(Backend::Dx12));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Backends(wgpu::Backends);

impl Backends {
    /// Every native graphics API: Vulkan, Direct3D 12, Metal and OpenGL.
    #[must_use]
    pub fn all() -> Self {
        Self(native_backends())
    }

    /// No graphics API.
    #[must_use]
    pub fn none() -> Self {
        Self(wgpu::Backends::empty())
    }

    /// The set with `backend` added.
    #[must_use]
    pub fn with(self, backend: Backend) -> Self {
        Self(self.0 | backend.to_wgpu())
    }

    /// Whether `backend` is in the set.
    #[must_use]
    pub fn contains(self, backend: Backend) -> bool {
        let wanted = backend.to_wgpu();
        !wanted.is_empty() && self.0.contains(wanted)
    }

    /// Whether the set is empty.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl Default for Backends {
    /// Every native graphics API.
    fn default() -> Self {
        Self::all()
    }
}

impl From<Backend> for Backends {
    fn from(backend: Backend) -> Self {
        Self::none().with(backend)
    }
}

/// What kind of device a GPU is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DeviceKind {
    /// A graphics card of its own.
    Discrete,
    /// A GPU built into the processor.
    Integrated,
    /// A GPU of a virtual machine.
    Virtual,
    /// Rendering on the CPU (WARP, llvmpipe, lavapipe).
    Software,
    /// Unknown.
    Other,
}

impl DeviceKind {
    /// The kind `wgpu` reports.
    fn from_wgpu(device_type: wgpu::DeviceType) -> Self {
        match device_type {
            wgpu::DeviceType::DiscreteGpu => Self::Discrete,
            wgpu::DeviceType::IntegratedGpu => Self::Integrated,
            wgpu::DeviceType::VirtualGpu => Self::Virtual,
            wgpu::DeviceType::Cpu => Self::Software,
            wgpu::DeviceType::Other => Self::Other,
        }
    }
}

/// Options for [`Gpu::new`].
///
/// Environment variables override them (see [`GpuOptions::apply_env`]), so users can
/// choose another GPU or graphics API without changing the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct GpuOptions {
    /// Which GPU to prefer.
    pub power: Power,
    /// Allow a software adapter (WARP on Windows, llvmpipe on Linux) when no hardware GPU
    /// is available. Slow, but it works on machines without a GPU.
    pub allow_software: bool,
    /// The graphics APIs that may be used.
    pub backends: Backends,
}

/// Builder methods: `GpuOptions::default().with_...(...)`.
impl GpuOptions {
    /// Sets [`power`](Self::power).
    #[must_use]
    pub fn with_power(mut self, power: Power) -> Self {
        self.power = power;
        self
    }

    /// Sets [`allow_software`](Self::allow_software).
    #[must_use]
    pub fn with_allow_software(mut self, allow_software: bool) -> Self {
        self.allow_software = allow_software;
        self
    }

    /// Sets [`backends`](Self::backends).
    #[must_use]
    pub fn with_backends(mut self, backends: Backends) -> Self {
        self.backends = backends;
        self
    }
}

impl Default for GpuOptions {
    fn default() -> Self {
        Self {
            power: Power::High,
            allow_software: true,
            backends: Backends::all(),
        }
    }
}

/// Every native graphics API (no browser APIs: this is a terminal).
fn native_backends() -> wgpu::Backends {
    wgpu::Backends::VULKAN | wgpu::Backends::METAL | wgpu::Backends::DX12 | wgpu::Backends::GL
}

impl GpuOptions {
    /// Applies the environment variables of the process (see [`GpuOptions::apply_env`]).
    #[must_use]
    pub fn with_env(self) -> Self {
        self.apply_env(|name| std::env::var(name).ok())
    }

    /// Applies environment variables read with `env`:
    ///
    /// - `VNCE_GPU_BACKEND`: comma-separated list of `vulkan`, `dx12`, `metal` and `gl`.
    /// - `VNCE_GPU_POWER`: `high` or `low`.
    ///
    /// Unknown values are ignored.
    #[must_use]
    pub fn apply_env(mut self, env: impl Fn(&str) -> Option<String>) -> Self {
        if let Some(value) = env("VNCE_GPU_BACKEND") {
            let mut backends = Backends::none();
            for name in value.split(',') {
                let backend = match name.trim().to_ascii_lowercase().as_str() {
                    "vulkan" | "vk" => Backend::Vulkan,
                    "dx12" | "d3d12" => Backend::Dx12,
                    "metal" | "mtl" => Backend::Metal,
                    "gl" | "gles" | "opengl" => Backend::Gl,
                    _ => continue,
                };
                backends = backends.with(backend);
            }
            if !backends.is_empty() {
                self.backends = backends;
            }
        }
        if let Some(value) = env("VNCE_GPU_POWER") {
            match value.trim().to_ascii_lowercase().as_str() {
                "high" => self.power = Power::High,
                "low" => self.power = Power::Low,
                _ => {}
            }
        }
        self
    }
}

/// What kind of GPU is used, for status lines and logs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GpuInfo {
    /// The adapter name, for example `NVIDIA GeForce RTX 5070 Laptop GPU`.
    pub name: String,
    /// The graphics API.
    pub backend: Backend,
    /// The kind of device.
    pub kind: DeviceKind,
    /// The driver name and version, when known.
    pub driver: String,
}

impl GpuInfo {
    /// Returns `true` for software adapters (rendering on the CPU).
    #[must_use]
    pub fn is_software(&self) -> bool {
        self.kind == DeviceKind::Software
    }
}

impl fmt::Display for GpuInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}", self.name, self.backend)?;
        if self.is_software() {
            f.write_str(", software")?;
        }
        f.write_str(")")
    }
}

/// A connection to a GPU: the device and its command queue.
///
/// Create one at start-up and keep it; creating a device is slow. A process has one GPU
/// device: [`Gpu::new`] returns the one created first (by the game or by a native
/// window), so a window can show the game's textures without copying them. Clones share
/// the same device.
///
/// ```no_run
/// use vnce_gpu::{Gpu, GpuOptions};
///
/// match Gpu::new(GpuOptions::default()) {
///     Ok(gpu) => println!("rendering on {}", gpu.info()),
///     Err(error) => println!("no GPU, using the CPU renderer: {error}"),
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: GpuInfo,
}

impl Gpu {
    /// Connects to a GPU, or returns the GPU this process already uses (see
    /// [`Gpu::shared`]; `options` then do not apply).
    ///
    /// A hardware adapter is preferred; without one, a software adapter is used when
    /// [`GpuOptions::allow_software`] is set. The environment overrides `options` (see
    /// [`GpuOptions::apply_env`]).
    ///
    /// # Errors
    ///
    /// Returns [`GpuError::NoAdapter`] when no usable adapter exists (the program can then
    /// fall back to CPU rendering) and [`GpuError::Device`] when the device cannot be
    /// created.
    pub fn new(options: GpuOptions) -> Result<Self, GpuError> {
        if let Some(shared) = Self::shared() {
            return Ok(shared);
        }
        let _creating = CREATING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Another thread may have created it while this one waited.
        if let Some(shared) = Self::shared() {
            return Ok(shared);
        }
        let options = options.with_env();
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = options.backends.0;
        let instance = wgpu::Instance::new(descriptor);
        let adapter = pollster::block_on(find_adapter(&instance, options))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vnce_gpu device"),
            required_features: wgpu::Features::empty(),
            // Everything the adapter offers, so large render targets work where possible.
            required_limits: adapter.limits(),
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(|error| GpuError::Device(error.to_string()))?;
        let gpu = Self::from_wgpu(instance, adapter, device, queue);
        gpu.share();
        Ok(gpu)
    }

    /// A `Gpu` from `wgpu` objects made elsewhere (for example by a native window that
    /// needed an adapter for its surface).
    // For the native window only: hidden, and outside the SemVer promise (`wgpu` changes
    // its major version often). The same holds for the other hidden functions below.
    #[doc(hidden)]
    #[must_use]
    pub fn from_wgpu(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Self {
        let raw = adapter.get_info();
        let driver = [raw.driver.as_str(), raw.driver_info.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        let info = GpuInfo {
            name: raw.name,
            backend: Backend::from_wgpu(raw.backend),
            kind: DeviceKind::from_wgpu(raw.device_type),
            driver,
        };
        Self {
            instance,
            adapter,
            device,
            queue,
            info,
        }
    }

    /// The GPU this process uses, if one was created.
    #[must_use]
    pub fn shared() -> Option<Self> {
        SHARED.lock().ok().and_then(|shared| shared.clone())
    }

    /// Makes this the GPU of the process, unless there already is one.
    pub fn share(&self) {
        if let Ok(mut shared) = SHARED.lock() {
            if shared.is_none() {
                *shared = Some(self.clone());
            }
        }
    }

    /// Marks this GPU as the one a native window draws with: its textures can be shown
    /// directly ([`RenderTarget::show`](crate::RenderTarget::show)). Called by the window.
    #[doc(hidden)]
    pub fn set_presenting(&self) {
        if let Ok(mut presenting) = PRESENTING.lock() {
            *presenting = Some(self.device.clone());
        }
    }

    /// Whether a native window draws with this GPU's device, so its textures can be shown
    /// without reading them back.
    #[must_use]
    pub fn presents(&self) -> bool {
        PRESENTING
            .lock()
            .is_ok_and(|presenting| presenting.as_ref() == Some(&self.device))
    }

    /// The `wgpu` instance, for surfaces and advanced use.
    #[doc(hidden)]
    #[must_use]
    pub fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    /// What kind of GPU is used.
    #[must_use]
    pub fn info(&self) -> &GpuInfo {
        &self.info
    }

    /// The `wgpu` adapter, for advanced use (features, limits, formats).
    #[doc(hidden)]
    #[must_use]
    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    /// The `wgpu` device: creates buffers, textures, shaders and pipelines.
    #[doc(hidden)]
    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The `wgpu` queue: submits command buffers and writes buffers and textures.
    #[doc(hidden)]
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// The largest supported multisample count up to `wanted` (1, 2, 4, 8 or 16) for
    /// `format`, for anti-aliasing that works on every adapter.
    #[must_use]
    pub(crate) fn sample_count(&self, format: wgpu::TextureFormat, wanted: u32) -> u32 {
        let features = self.adapter.get_texture_format_features(format);
        [16, 8, 4, 2]
            .into_iter()
            .filter(|&count| count <= wanted)
            .find(|&count| features.flags.sample_count_supported(count))
            .unwrap_or(1)
    }
}

/// A hardware adapter, else (when allowed) a software adapter.
async fn find_adapter(
    instance: &wgpu::Instance,
    options: GpuOptions,
) -> Result<wgpu::Adapter, GpuError> {
    let power_preference = match options.power {
        Power::High => wgpu::PowerPreference::HighPerformance,
        Power::Low => wgpu::PowerPreference::LowPower,
    };
    let request = |force_fallback_adapter| wgpu::RequestAdapterOptions {
        power_preference,
        force_fallback_adapter,
        compatible_surface: None,
        ..wgpu::RequestAdapterOptions::default()
    };
    if let Ok(adapter) = instance.request_adapter(&request(false)).await {
        let software = adapter.get_info().device_type == wgpu::DeviceType::Cpu;
        if !software || options.allow_software {
            return Ok(adapter);
        }
    }
    if options.allow_software {
        if let Ok(adapter) = instance.request_adapter(&request(true)).await {
            return Ok(adapter);
        }
    }
    Err(GpuError::NoAdapter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn defaults_use_every_native_backend() {
        let options = GpuOptions::default();
        assert_eq!(options.power, Power::High);
        assert!(options.allow_software);
        assert!(!options.backends.0.contains(wgpu::Backends::BROWSER_WEBGPU));
        assert!(options.backends.contains(Backend::Vulkan));
        assert!(options.backends.contains(Backend::Gl));
        assert!(!options.backends.contains(Backend::Other));
    }

    #[test]
    fn environment_overrides_options() {
        let options = GpuOptions::default().apply_env(env(&[
            ("VNCE_GPU_BACKEND", "Vulkan, gl"),
            ("VNCE_GPU_POWER", "LOW"),
        ]));
        assert_eq!(
            options.backends,
            Backends::from(Backend::Vulkan).with(Backend::Gl)
        );
        assert_eq!(options.power, Power::Low);
    }

    #[test]
    fn unknown_environment_values_are_ignored() {
        let defaults = GpuOptions::default();
        let options = defaults.apply_env(env(&[
            ("VNCE_GPU_BACKEND", "glide"),
            ("VNCE_GPU_POWER", "turbo"),
        ]));
        assert_eq!(options, defaults);
        assert_eq!(defaults.apply_env(env(&[])), defaults);
    }

    #[test]
    fn info_display() {
        let mut info = GpuInfo {
            name: "Test GPU".to_owned(),
            backend: Backend::Vulkan,
            kind: DeviceKind::Discrete,
            driver: String::new(),
        };
        assert_eq!(info.to_string(), "Test GPU (vulkan)");
        info.kind = DeviceKind::Software;
        assert!(info.is_software());
        assert_eq!(info.to_string(), "Test GPU (vulkan, software)");
    }
}
