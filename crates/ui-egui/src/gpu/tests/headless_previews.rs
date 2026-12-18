use super::{AtomicUsize, DisplayKind, Headless, Mutex, Ordering, preview_composite_device, wgpu};

/// The preview compositor on the test GPU (asynchronous, as the app's), counting the display
/// maps it composited
pub(crate) struct HeadlessPreviews {
    pub(super) gpu: (wgpu::Device, wgpu::Queue),
    pub(super) compositor: Mutex<snipetexture_render::gpu_preview::PreviewCompositor>,
    pub(crate) composited: AtomicUsize,
    /// Idle unless a test marks the user active
    pub(super) activity: crate::user_activity::UserActivity,
}

impl HeadlessPreviews {
    pub(crate) fn new(gpu: &Headless) -> HeadlessPreviews {
        let compositor = Mutex::new(snipetexture_render::gpu_preview::PreviewCompositor::asynchronous());
        HeadlessPreviews { gpu: (gpu.device.clone(), gpu.queue.clone()), compositor, composited: AtomicUsize::new(0), activity: Default::default() }
    }
}

impl snipetexture_engine::composite_device::CompositeDevice for HeadlessPreviews {
    fn display_maps(
        &self,
        job: &snipetexture_engine::composite_device::CompositeJob,
        kinds: &[DisplayKind],
    ) -> Result<snipetexture_engine::composite_device::DisplayMaps, snipetexture_engine::gpu_failure::GpuFailure> {
        let maps = preview_composite_device::display_maps((&self.compositor, &self.activity), (&self.gpu.0, &self.gpu.1), job, kinds)?;
        self.composited.fetch_add(1, Ordering::Relaxed);
        Ok(maps)
    }

    fn thumbnail(
        &self,
        job: &snipetexture_engine::composite_device::CompositeJob,
        output: snipetexture_engine::compose::ThumbOutput,
    ) -> Result<snipetexture_engine::compose::ThumbImage, snipetexture_engine::gpu_failure::GpuFailure> {
        preview_composite_device::thumbnail((&self.compositor, &self.activity), (&self.gpu.0, &self.gpu.1), job, output)
    }
}
