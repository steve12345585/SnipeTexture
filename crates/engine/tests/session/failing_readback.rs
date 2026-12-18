use super::FailingReadbackStroke;

/// A GPU brush covering every tile, whose stroke readback or stencil readback fails
pub(super) struct FailingReadback {
    pub(super) alpha: bool,
    pub(super) allow_first_projection: bool,
}

impl snipetexture_engine::brush_device::BrushDevice for FailingReadback {
    fn start(
        &self,
        surface: snipetexture_engine::brush_device::BrushSurface,
    ) -> Result<Box<dyn snipetexture_engine::brush_device::DeviceStroke>, snipetexture_engine::gpu_failure::GpuFailure> {
        Ok(Box::new(FailingReadbackStroke {
            alpha: self.alpha,
            allow_first_projection: self.allow_first_projection.into(),
            size: (surface.uv.width, surface.uv.height),
        }))
    }
}
