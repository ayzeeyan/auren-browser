//! What Auren's processes use.

use auren_ui::Process;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::{Interface, Result};

/// The engine's processes and what each is for.
pub fn processes(environment: &ICoreWebView2Environment) -> Result<Vec<(u32, &'static str)>> {
    let mut out = Vec::new();
    // SAFETY: a live environment on its own thread, writing to locals.
    unsafe {
        let list = environment.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
        let mut count = 0;
        list.Count(&mut count)?;
        for index in 0..count {
            let process = list.GetValueAtIndex(index)?;
            let (mut id, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND_BROWSER);
            process.ProcessId(&mut id)?;
            process.Kind(&mut kind)?;
            let role = match kind {
                COREWEBVIEW2_PROCESS_KIND_BROWSER => "Web engine",
                COREWEBVIEW2_PROCESS_KIND_RENDERER => "Website",
                COREWEBVIEW2_PROCESS_KIND_GPU => "Graphics",
                COREWEBVIEW2_PROCESS_KIND_UTILITY => "Service",
                COREWEBVIEW2_PROCESS_KIND_SANDBOX_HELPER => "Sandbox",
                _ => "Other",
            };
            out.extend(u32::try_from(id).ok().map(|id| (id, role)));
        }
    }
    Ok(out)
}

/// The computer's memory: what is free, and all of it.
pub fn memory() -> Option<(u64, u64)> {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: writes to a local that states its own size.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    Some((status.ullAvailPhys, status.ullTotalPhys))
}

/// `None` for a process that has just ended.
pub fn measure(id: u32, role: &'static str) -> Option<Process> {
    let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
    let bytes = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut times = [FILETIME::default(); 4];
    // SAFETY: the handle is closed below, and everything is written to locals of the stated size.
    // The larger counters begin with the smaller, as the call expects.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let [created, ended, kernel, user] = &mut times;
        let read = GetProcessMemoryInfo(process, (&raw mut memory).cast(), bytes)
            .and_then(|()| GetProcessTimes(process, created, ended, kernel, user));
        CloseHandle(process).ok();
        read.ok()?;
    }
    // In units of 100 ns.
    let seconds = |t: FILETIME| ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) as f64 / 1e7;
    Some(Process { id, role, memory: memory.PrivateUsage as u64, cpu: seconds(times[2]) + seconds(times[3]) })
}
