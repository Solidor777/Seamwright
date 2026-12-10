# The shared depth format

- **The depth format is shared.** `View3dRenderer` needs a `Depth32Float` attachment and one sample. The window's pass has one (`NativeOptions::depth_buffer` 32), so `CanvasRenderer::new` takes the pass's depth format and declares it on every canvas pipeline (compare `Always`, no writes) next to the 3D pipelines. A pass with no depth attachment gives `None`.
