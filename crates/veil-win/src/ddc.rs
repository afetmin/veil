//! Optional DDC/CI hardware backlight dimming for Windows monitors (dxva2.dll).

#[cfg(windows)]
use crate::win32::*;
use std::collections::HashMap;

const VCP_LUMINANCE: u8 = 0x10;

pub struct DdcController {
    saved_brightness: HashMap<isize, Vec<u32>>,
}

impl DdcController {
    pub fn new() -> Self {
        Self {
            saved_brightness: HashMap::new(),
        }
    }

    #[cfg(windows)]
    pub fn dim_monitors(&mut self, hmonitors: &[isize]) {
        for &hmon_raw in hmonitors {
            if self.saved_brightness.contains_key(&hmon_raw) {
                continue;
            }
            let hmon = hmon_raw as HMONITOR;
            unsafe {
                let mut count: DWORD = 0;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) == 0 || count == 0 {
                    continue;
                }
                let mut phys: Vec<PHYSICAL_MONITOR> = (0..count)
                    .map(|_| std::mem::zeroed())
                    .collect();
                if GetPhysicalMonitorsFromHMONITOR(hmon, count, phys.as_mut_ptr()) == 0 {
                    continue;
                }

                let mut prev_levels = Vec::with_capacity(count as usize);
                for pm in &phys {
                    let mut vct: DWORD = 0;
                    let mut cur: DWORD = 50;
                    let mut max_val: DWORD = 100;
                    if GetVCPFeatureAndVCPFeatureReply(
                        pm.hPhysicalMonitor,
                        VCP_LUMINANCE,
                        &mut vct,
                        &mut cur,
                        &mut max_val,
                    ) != 0
                    {
                        prev_levels.push(cur);
                        let _ = SetVCPFeature(pm.hPhysicalMonitor, VCP_LUMINANCE, 0);
                    }
                }
                let _ = DestroyPhysicalMonitors(count, phys.as_ptr());

                if !prev_levels.is_empty() {
                    self.saved_brightness.insert(hmon_raw, prev_levels);
                }
            }
        }
    }

    #[cfg(windows)]
    pub fn restore_all(&mut self) {
        let entries: Vec<(isize, Vec<u32>)> = self.saved_brightness.drain().collect();
        for (hmon_raw, levels) in entries {
            let hmon = hmon_raw as HMONITOR;
            unsafe {
                let mut count: DWORD = 0;
                if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) == 0 || count == 0 {
                    continue;
                }
                let mut phys: Vec<PHYSICAL_MONITOR> = (0..count)
                    .map(|_| std::mem::zeroed())
                    .collect();
                if GetPhysicalMonitorsFromHMONITOR(hmon, count, phys.as_mut_ptr()) == 0 {
                    continue;
                }
                for (pm, &level) in phys.iter().zip(levels.iter()) {
                    let _ = SetVCPFeature(pm.hPhysicalMonitor, VCP_LUMINANCE, level);
                }
                let _ = DestroyPhysicalMonitors(count, phys.as_ptr());
            }
        }
    }

    #[cfg(not(windows))]
    pub fn dim_monitors(&mut self, _hmonitors: &[isize]) {}

    #[cfg(not(windows))]
    pub fn restore_all(&mut self) {}
}

impl Drop for DdcController {
    fn drop(&mut self) {
        self.restore_all();
    }
}
