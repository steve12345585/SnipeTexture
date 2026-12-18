use snipetexture_bake::tracing::Tracer;

pub(super) struct NamedTracer;

impl Tracer for NamedTracer {
    fn name(&self) -> String {
        "gpu".into()
    }

    fn scene<'a>(
        &'a self,
        _: &[snipetexture_bake::tracing::TraceMesh<'a>],
    ) -> std::result::Result<Box<dyn snipetexture_bake::tracing::RayScene + 'a>, snipetexture_bake::BakeError> {
        Err(snipetexture_bake::BakeError::Tracer("test tracer".into()))
    }
}
