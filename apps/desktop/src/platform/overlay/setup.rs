use super::*;

pub(super) fn preferred_present_mode(available: &[wgpu::PresentMode]) -> wgpu::PresentMode {

    // the display clock drives cadence; mailbox only replaces stale queued frames.
    [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate]
        .into_iter()
        .find(|mode| available.contains(mode))
        .unwrap_or(wgpu::PresentMode::Fifo)

}

impl OverlayRenderer {
    pub async fn new(window: Arc<tauri::Window>) -> Result<Self, String> {

        if let Some(backends) = wgpu::Backends::from_env() {
            return Self::with_backend(window, backends).await;
        }
        match Self::with_backend(window.clone(), wgpu::Backends::DX12).await {

            Ok(renderer) => Ok(renderer),
            Err(error) => {

                eprintln!("[overlay] DirectComposition unavailable: {error}; trying Vulkan");
                Self::with_backend(window, wgpu::Backends::VULKAN).await

            }

        }

    }

    async fn with_backend(window: Arc<tauri::Window>, backends: wgpu::Backends) -> Result<Self, String> {

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
        let composition = (backends == wgpu::Backends::DX12).then(|| Composition::new(&window)).transpose()?;
        let surface = if let Some(composition) = &composition {
            composition.surface(&instance)?
        } else {
            instance.create_surface(window.clone()).map_err(|error| error.to_string())?
        };

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
            })
            .await
            .map_err(|error| error.to_string())?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor { label: Some("fatomic overlay device"), ..Default::default() })
            .await
            .map_err(|error| error.to_string())?;

        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(capabilities.formats[0]);
        let alpha_mode = capabilities
            .alpha_modes
            .iter()
            .copied()
            .find(|mode| *mode == wgpu::CompositeAlphaMode::PreMultiplied)
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let present_mode = preferred_present_mode(&capabilities.present_modes);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: 1,
            height: 1,
            present_mode,
            alpha_mode,
            view_formats: vec![],
            // mailbox replaces the pending present while the next frame uses the other buffer.
            desired_maximum_frame_latency: if present_mode == wgpu::PresentMode::Mailbox {
                2
            } else {
                1
            },
        };
        surface.configure(&device, &config);
        if let Some(composition) = &composition {
            composition.commit()?;
        }

        eprintln!(
            "[overlay] adapter={:?} present_mode={:?} maximum_frame_latency={}",
            adapter.get_info(),
            config.present_mode,
            config.desired_maximum_frame_latency
        );
        let context = Context::default();
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            inter_font.to_owned(),
            Arc::new(FontData::from_static(include_bytes!(
                "../../../assets/inter_variable.ttf"
            ))),
        );
        fonts.families.insert(FontFamily::Name(inter_font.into()), vec![inter_font.to_owned()]);
        context.set_fonts(fonts);

        let renderer = Renderer::new(&device, format, None, 1, false);
        let exact_renderer = ExactRenderer::new(&device, format);

        Ok(Self {
            surface,
            composition,
            _window: window,
            device,
            queue,
            config,
            context,
            renderer,
            exact_renderer,
            avatars: HashMap::new(),
            paint_jobs: Vec::new(),
            pixels_per_point: 1.0,
            prepared_generation: None,
            prepared_frame: None,
            buffer_generation: None,
            free_textures: Vec::new(),
            timings: [Duration::ZERO; 5],
        })

    }
}
