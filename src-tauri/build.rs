use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let _ = generate_gateway_icons();
    tauri_build::build();
}

/// Renders the studio-grade GATEWAY emblem at `size x size` RGBA (4x4 supersampled).
/// Design: Deep matte obsidian squircle (#0B0B0C) with subtle top satin rim,
/// sculptural alabaster (#F8F8F7) architectural portal arch, and a single
/// surgical cobalt (#2B45FF) optical focal dot inside the threshold.
fn render_gateway_icon_rgba(size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;

    for py in 0..size {
        for px in 0..size {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            // 4x4 supersampling for razor-sharp taskbar & HiDPI rendering
            for sy in 0..4 {
                for sx in 0..4 {
                    let u = ((px as f32) + (sx as f32 + 0.5) * 0.25) / s;
                    let v = ((py as f32) + (sy as f32 + 0.5) * 0.25) / s;

                    let (r, g, b, a) = sample_icon(u, v);
                    acc_r += r * a;
                    acc_g += g * a;
                    acc_b += b * a;
                    acc_a += a;
                }
            }

            let a = (acc_a / 16.0).clamp(0.0, 1.0);
            let (r, g, b) = if a > 0.0001 {
                (
                    (acc_r / 16.0 / a).clamp(0.0, 1.0),
                    (acc_g / 16.0 / a).clamp(0.0, 1.0),
                    (acc_b / 16.0 / a).clamp(0.0, 1.0),
                )
            } else {
                (0.0, 0.0, 0.0)
            };

            let idx = ((py * size + px) * 4) as usize;
            out[idx] = (r * 255.0).round() as u8;
            out[idx + 1] = (g * 255.0).round() as u8;
            out[idx + 2] = (b * 255.0).round() as u8;
            out[idx + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

fn sd_rounded_box(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = px.abs() - (hx - r);
    let qy = py.abs() - (hy - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn sample_icon(u: f32, v: f32) -> (f32, f32, f32, f32) {
    let cx = u - 0.5;
    let cy = v - 0.5;

    // Outer squircle body (padding 0.055 -> half-extent 0.445, corner radius 0.21)
    let d_bg = sd_rounded_box(cx, cy, 0.445, 0.445, 0.21);
    if d_bg > 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    // Base matte obsidian (#0B0B0D -> #16161A subtle vertical grazing light)
    let sheen = (1.0 - v).powf(1.8) * 0.055;
    let mut r = 0.045 + sheen;
    let mut g = 0.045 + sheen;
    let mut b = 0.052 + sheen * 1.15;

    // Subtle inner rim highlight near squircle edge
    if d_bg > -0.018 {
        let rim = (1.0 - (-d_bg / 0.018)).clamp(0.0, 1.0) * 0.14;
        r += rim;
        g += rim;
        b += rim * 1.05;
    }

    // Subtle cobalt ambient aura behind the portal threshold
    let dx_aura = cx;
    let dy_aura = cy - 0.06;
    let dist_aura = (dx_aura * dx_aura + dy_aura * dy_aura).sqrt();
    if dist_aura < 0.34 {
        let glow = (1.0 - dist_aura / 0.34).powf(2.2) * 0.20;
        r += 0.10 * glow;
        g += 0.20 * glow;
        b += 0.95 * glow;
    }

    // Sculptural Alabaster (#F8F8F7) Architectural Portal Monogram:
    // Outer arch silhouette minus inner threshold doorway, with a clean editorial slit
    let arch_top_cy = -0.05;
    let outer_r = 0.245;
    let inner_r = 0.132;
    let bottom_y = 0.265;

    let in_outer_arch = if cy <= arch_top_cy {
        (cx * cx + (cy - arch_top_cy) * (cy - arch_top_cy)).sqrt() <= outer_r
    } else {
        cx.abs() <= outer_r && cy <= bottom_y
    };

    let in_inner_void = if cy <= arch_top_cy {
        (cx * cx + (cy - arch_top_cy) * (cy - arch_top_cy)).sqrt() < inner_r
    } else {
        cx.abs() < inner_r && cy <= bottom_y + 0.02
    };

    // Asymmetric precision crossbar / G-threshold bar on the right pillar
    let in_gateway_bar = cx >= -0.015 && cx <= outer_r && (cy - 0.065).abs() <= 0.046;
    // Clean break slit right below the G-bar on the right leg for editorial tension
    let in_right_slit = cx > inner_r - 0.01 && cx <= outer_r + 0.01 && cy > 0.111 && cy < 0.158;

    if (in_outer_arch && !in_inner_void && !in_right_slit) || in_gateway_bar {
        r = 0.973;
        g = 0.973;
        b = 0.969;
    }

    // Single surgical Cobalt (#2B45FF -> brightened #3D5AFE for small taskbar legibility) focal dot
    let dot_dx = cx + 0.015;
    let dot_dy = cy - 0.065;
    if (dot_dx * dot_dx + dot_dy * dot_dy).sqrt() <= 0.052 {
        r = 0.22;
        g = 0.35;
        b = 1.0;
    }

    (r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn write_png_chunk(buf: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    buf.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = buf.len();
    buf.extend_from_slice(tag);
    buf.extend_from_slice(payload);
    let crc = crc32(&buf[start..]);
    buf.extend_from_slice(&crc.to_be_bytes());
}

fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut png = Vec::new();
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    write_png_chunk(&mut png, b"IHDR", &ihdr);

    let row_bytes = (width * 4) as usize;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0); // filter type None
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    // Valid zlib stream using uncompressed DEFLATE blocks (RFC 1950 / 1951)
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);
    let chunks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let is_last = i + 1 == chunks.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

/// Encodes a 32-bit BGRA DIB frame for universal Windows `.ico` compatibility.
fn encode_ico_dib_frame(size: u32, rgba: &[u8]) -> Vec<u8> {
    let and_row_stride = ((size + 31) / 32) * 4;
    let xor_bytes = size * size * 4;
    let and_bytes = and_row_stride * size;
    let mut dib = Vec::with_capacity((40 + xor_bytes + and_bytes) as usize);

    // BITMAPINFOHEADER (40 bytes)
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(size as i32).to_le_bytes());
    dib.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // XOR + AND height
    dib.extend_from_slice(&1u16.to_le_bytes()); // planes
    dib.extend_from_slice(&32u16.to_le_bytes()); // bit count
    dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    dib.extend_from_slice(&(xor_bytes + and_bytes).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    // Bottom-up BGRA pixels
    for y in (0..size).rev() {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            dib.push(rgba[idx + 2]); // B
            dib.push(rgba[idx + 1]); // G
            dib.push(rgba[idx]);     // R
            dib.push(rgba[idx + 3]); // A
        }
    }

    // Bottom-up 1-bpp AND mask (1 = transparent where alpha == 0)
    for y in (0..size).rev() {
        let mut row = vec![0u8; and_row_stride as usize];
        for x in 0..size {
            let a = rgba[((y * size + x) * 4 + 3) as usize];
            if a == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        dib.extend_from_slice(&row);
    }
    dib
}

fn encode_multi_ico(sizes: &[u32]) -> Vec<u8> {
    let frames: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&sz| {
            let rgba = render_gateway_icon_rgba(sz);
            let payload = if sz >= 256 {
                encode_png_rgba(sz, sz, &rgba)
            } else {
                encode_ico_dib_frame(sz, &rgba)
            };
            (sz, payload)
        })
        .collect();

    let count = frames.len() as u16;
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (frames.len() as u32) * 16;
    for (sz, data) in &frames {
        let dim_byte = if *sz >= 256 { 0u8 } else { *sz as u8 };
        ico.push(dim_byte);
        ico.push(dim_byte);
        ico.push(0); // palette
        ico.push(0); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in &frames {
        ico.extend_from_slice(data);
    }
    ico
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Ok(existing) = fs::read(path) {
        if existing == bytes {
            return Ok(());
        }
    }
    fs::write(path, bytes)
}

fn generate_gateway_icons() -> std::io::Result<()> {
    let icons_dir = Path::new("icons");
    fs::create_dir_all(icons_dir)?;

    let rgba32 = render_gateway_icon_rgba(32);
    write_if_changed(&icons_dir.join("32x32.png"), &encode_png_rgba(32, 32, &rgba32))?;

    let rgba128 = render_gateway_icon_rgba(128);
    write_if_changed(&icons_dir.join("128x128.png"), &encode_png_rgba(128, 128, &rgba128))?;

    let rgba256 = render_gateway_icon_rgba(256);
    write_if_changed(&icons_dir.join("128x128@2x.png"), &encode_png_rgba(256, 256, &rgba256))?;

    let ico = encode_multi_ico(&[16, 24, 32, 48, 64, 128, 256]);
    write_if_changed(&icons_dir.join("icon.ico"), &ico)?;

    Ok(())
}
