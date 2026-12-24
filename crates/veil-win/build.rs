//! Zero-dependency Windows resource generator for `veil-win`.
//! Embeds:
//!   1. Multi-resolution Veil crescent app icon (`RT_ICON` + `RT_GROUP_ICON` ID 1)
//!   2. Application manifest (`RT_MANIFEST` ID 1) enabling ComCtl32 v6 visual styles
//!      (required for native Dark Mode controls) and Per-Monitor V2 DPI awareness.

use std::env;
use std::fs;
use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_MANIFEST: u16 = 24;

const APP_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity
    version="0.1.3.0"
    processorArchitecture="*"
    name="Veil.ScreenVeil"
    type="win32"
  />
  <description>Veil — Instant Screen Blackout &amp; Privacy</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/PM</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let res_path = out_dir.join("veil_app.res");

    let res_bytes = build_win32_res();
    fs::write(&res_path, res_bytes).expect("failed to write veil_app.res");

    if target_env == "msvc" {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    }
}

fn build_win32_res() -> Vec<u8> {
    let mut res = Vec::with_capacity(320 * 1024);

    // 32-bit RES header signature (empty resource entry, 32 bytes)
    push_res_header(&mut res, 0, 0, 0, 0, 0);

    let sizes: &[u32] = &[16, 32, 48, 64, 256];
    let mut group_entries: Vec<(u32, u32, u16)> = Vec::with_capacity(sizes.len());

    for (idx, &size) in sizes.iter().enumerate() {
        let icon_id = (idx + 1) as u16;
        let dib = render_crescent_icon_dib(size);
        push_res_entry(&mut res, RT_ICON, icon_id, 0x0409, &dib);
        group_entries.push((size, dib.len() as u32, icon_id));
    }

    // RT_GROUP_ICON ID 1
    let mut grp = Vec::with_capacity(6 + group_entries.len() * 14);
    grp.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    grp.extend_from_slice(&1u16.to_le_bytes()); // idType = ICON
    grp.extend_from_slice(&(group_entries.len() as u16).to_le_bytes());
    for &(size, byte_len, icon_id) in &group_entries {
        let dim = if size >= 256 { 0u8 } else { size as u8 };
        grp.push(dim); // bWidth
        grp.push(dim); // bHeight
        grp.push(0); // bColorCount
        grp.push(0); // bReserved
        grp.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        grp.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        grp.extend_from_slice(&byte_len.to_le_bytes()); // dwBytesInRes
        grp.extend_from_slice(&icon_id.to_le_bytes()); // nId
    }
    push_res_entry(&mut res, RT_GROUP_ICON, 1, 0x0409, &grp);

    // RT_MANIFEST ID 1 (CREATEPROCESS_MANIFEST_RESOURCE_ID)
    push_res_entry(&mut res, RT_MANIFEST, 1, 0x0409, APP_MANIFEST.as_bytes());

    res
}

fn push_res_header(
    out: &mut Vec<u8>,
    data_size: u32,
    type_id: u16,
    name_id: u16,
    mem_flags: u16,
    lang_id: u16,
) {
    out.extend_from_slice(&data_size.to_le_bytes()); // DataSize
    out.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // Type ordinal marker
    out.extend_from_slice(&type_id.to_le_bytes()); // Type ID
    out.extend_from_slice(&0xFFFFu16.to_le_bytes()); // Name ordinal marker
    out.extend_from_slice(&name_id.to_le_bytes()); // Name ID
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&mem_flags.to_le_bytes()); // MemoryFlags
    out.extend_from_slice(&lang_id.to_le_bytes()); // LanguageId
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
}

fn push_res_entry(out: &mut Vec<u8>, type_id: u16, name_id: u16, lang_id: u16, data: &[u8]) {
    push_res_header(out, data.len() as u32, type_id, name_id, 0x1030, lang_id);
    out.extend_from_slice(data);
    let pad = (4 - (data.len() % 4)) % 4;
    for _ in 0..pad {
        out.push(0);
    }
}

/// Renders the unified Veil crescent eclipse icon as a 32-bit BGRA ICO DIB (XOR + AND mask).
fn render_crescent_icon_dib(size: u32) -> Vec<u8> {
    let s = size as usize;
    let xor_bytes = s * s * 4;
    let and_stride = (s.div_ceil(32)) * 4;
    let and_bytes = and_stride * s;

    let mut buf = Vec::with_capacity(40 + xor_bytes + and_bytes);

    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    buf.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    buf.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
    buf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    buf.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    buf.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    buf.extend_from_slice(&(xor_bytes as u32).to_le_bytes()); // biSizeImage
    buf.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    buf.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    let mut rgba_top_down = vec![[0u8; 4]; s * s];
    let sf = size as f32;
    let inset = if size <= 48 { 0.05 } else { 0.06 };
    let half_extent = 0.5 - inset;
    let corner_r = (1.0 - inset * 2.0) * 0.225;
    let stroke_w = (1.15 / sf).max(0.015);

    // 4x4 supersampling for smooth edges at every icon resolution
    for y in 0..s {
        for x in 0..s {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            for sy in 0..4 {
                for sx in 0..4 {
                    let u = (x as f32 + (sx as f32 + 0.5) * 0.25) / sf;
                    let v = (y as f32 + (sy as f32 + 0.5) * 0.25) / sf;

                    // Signed distance to rounded card
                    let qx = (u - 0.5).abs() - (half_extent - corner_r);
                    let qy = (v - 0.5).abs() - (half_extent - corner_r);
                    let sd = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner_r;
                    if sd > 0.0 {
                        continue;
                    }

                    // Vertical navy gradient (#1c2133 -> #0a0d14)
                    let t = ((v - inset) / (1.0 - inset * 2.0)).clamp(0.0, 1.0);
                    let mut r = 28.0 + (10.0 - 28.0) * t;
                    let mut g = 33.0 + (13.0 - 33.0) * t;
                    let mut b = 51.0 + (20.0 - 51.0) * t;

                    // Soft blue radial halo behind crescent
                    let dist_c = (u - 0.5).hypot(v - 0.5);
                    let halo_t = (1.0 - ((dist_c - 0.14) / (0.42 - 0.14)).clamp(0.0, 1.0)) * 0.34;
                    r += (115.0 - r) * halo_t;
                    g += (158.0 - g) * halo_t;
                    b += (250.0 - b) * halo_t;

                    // Outer luminous moon disc
                    if dist_c <= 0.25 {
                        let a_moon = 0.95;
                        r += (235.0 - r) * a_moon;
                        g += (242.0 - g) * a_moon;
                        b += (255.0 - b) * a_moon;
                    }

                    // Eclipse shadow disc shifted up-right (top-down coordinates)
                    let dist_s = (u - 0.575).hypot(v - 0.455);
                    if dist_s <= 0.225 {
                        r = 13.0;
                        g = 15.0;
                        b = 26.0;
                    }

                    // Crisp subtle rim stroke
                    if sd > -stroke_w {
                        let rim_a = 0.18;
                        r += (255.0 - r) * rim_a;
                        g += (255.0 - g) * rim_a;
                        b += (255.0 - b) * rim_a;
                    }

                    acc_r += r;
                    acc_g += g;
                    acc_b += b;
                    acc_a += 1.0;
                }
            }

            if acc_a > 0.0 {
                let r = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                let g = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                let b = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                let a = ((acc_a / 16.0) * 255.0).round().clamp(0.0, 255.0) as u8;
                rgba_top_down[y * s + x] = [r, g, b, a];
            }
        }
    }

    // XOR bitmap: bottom-up BGRA
    for y in (0..s).rev() {
        for x in 0..s {
            let [r, g, b, a] = rgba_top_down[y * s + x];
            buf.push(b);
            buf.push(g);
            buf.push(r);
            buf.push(a);
        }
    }

    // AND mask: bottom-up 1bpp (1 = transparent, 0 = opaque)
    for y in (0..s).rev() {
        let mut row = vec![0u8; and_stride];
        for x in 0..s {
            if rgba_top_down[y * s + x][3] == 0 {
                row[x / 8] |= 0x80 >> (x & 7);
            }
        }
        buf.extend_from_slice(&row);
    }

    buf
}
