/// A GPU brush that does not start, with `failure`
pub(super) struct NotStarting(pub(super) snipetexture_engine::gpu_failure::GpuFailure);

impl snipetexture_engine::brush_device::BrushDevice for NotStarting {
    fn start(
        &self,
        _: snipetexture_engine::brush_device::BrushSurface,
    ) -> Result<Box<dyn snipetexture_engine::brush_device::DeviceStroke>, snipetexture_engine::gpu_failure::GpuFailure> {
        Err(self.0.clone())
    }
}
