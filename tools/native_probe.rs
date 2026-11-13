#![windows_subsystem = "windows"]
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*},
        System::{ProcessStatus::*, Threading::GetCurrentProcess},
    },
    core::Interface,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let start = std::time::Instant::now();
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let adapter: IDXGIAdapter1 =
            factory.EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)?;
        let raw: IDXGIAdapter = adapter.cast()?;
        let info = adapter.GetDesc1()?;
        let mut device = None;
        let mut context = None;
        D3D11CreateDevice(
            &raw,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
            Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let device = device.ok_or("No D3D11 device")?;
        assert!(device.GetFeatureLevel().0 >= D3D_FEATURE_LEVEL_11_0.0);
        device.GetDeviceRemovedReason()?;
        let ready = start.elapsed();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
        memory.cb = std::mem::size_of_val(&memory) as u32;
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            memory.cb,
        )?;
        let name = String::from_utf16_lossy(
            &info.Description[..info
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(info.Description.len())],
        );
        eprintln!(
            "D3D11 device-only probe: adapter={name}; ready_ms={}; private_mib={:.2}; working_mib={:.2}. Excludes scene textures and swapchain.",
            ready.as_millis(),
            memory.PrivateUsage as f64 / 1048576.,
            memory.WorkingSetSize as f64 / 1048576.
        );
        Ok(())
    }
}
