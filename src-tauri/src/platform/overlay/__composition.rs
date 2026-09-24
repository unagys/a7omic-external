use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::core::Interface;

pub(super) struct Composition {
    device: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
}

impl Composition {
    pub(super) fn new(window: &tauri::Window) -> Result<Self, String> {
        let hwnd = window.hwnd().map_err(|error| error.to_string())?;
        // the tauri window belongs to this process and outlives the composition target.
        let result = unsafe {
            (|| -> windows::core::Result<Self> {
                let device: IDCompositionDevice = DCompositionCreateDevice2(None)?;
                let target = device.CreateTargetForHwnd(hwnd, true)?;
                let visual = device.CreateVisual()?;
                target.SetRoot(&visual)?;
                Ok(Self {
                    device,
                    _target: target,
                    visual,
                })
            })()
        };
        result.map_err(|error| error.to_string())
    }

    pub(super) fn surface(
        &self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, String> {
        // wgpu retains a com reference to this live visual until the surface is dropped.
        unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(
                self.visual.as_raw(),
            ))
        }
        .map_err(|error| error.to_string())
    }

    pub(super) fn commit(&self) -> Result<(), String> {
        // this device and its visual tree are owned by the presentation thread.
        unsafe { self.device.Commit() }.map_err(|error| error.to_string())
    }
}
