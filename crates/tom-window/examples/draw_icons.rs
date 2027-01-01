//! Draws the icons of the app for every system. Usage: cargo run -p tom-window --example draw_icons

use std::fs;

use tom_window::app_icon;

/// Apple's grid for Mac icons leaves a margin of 100 on a canvas of 1024.
const MAC_MARGIN: f32 = 100.0 / 1024.0;
/// Apple's names for the sizes. Each picture for a sharp screen has an entry of its own.
const SMALL_MAC_SIZES: [(&[u8; 4], u32); 2] = [(b"ic04", 16), (b"ic05", 32)];
const MAC_SIZES: [(&[u8; 4], u32); 8] = [
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];
const WINDOWS_SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const LINUX_SIZE: u32 = 256;

fn main() {
    let resources = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Resources");
    fs::write(format!("{resources}/Tom.icns"), mac_icon()).unwrap();
    fs::write(format!("{resources}/Tom.ico"), windows_icon()).unwrap();
    fs::write(format!("{resources}/Tom.png"), png(LINUX_SIZE, 0.0)).unwrap();
}

fn png(pixels: u32, margin: f32) -> Vec<u8> {
    app_icon(pixels, margin).unwrap().encode_png().unwrap()
}

fn mac_icon() -> Vec<u8> {
    let small = SMALL_MAC_SIZES.iter().flat_map(|&(name, pixels)| mac_entry(*name, &mac_colors(pixels)));
    let others = MAC_SIZES.iter().flat_map(|&(name, pixels)| mac_entry(*name, &png(pixels, MAC_MARGIN)));
    mac_entry(*b"icns", &small.chain(others).collect::<Vec<u8>>())
}

/// macOS wants the smallest pictures as four lists, one for each part of the colours.
fn mac_colors(pixels: u32) -> Vec<u8> {
    let picture = app_icon(pixels, MAC_MARGIN).unwrap();
    let colors = picture.pixels().iter().map(tiny_skia::PremultipliedColorU8::demultiply);
    let colors: Vec<_> = colors.map(|color| [color.alpha(), color.red(), color.green(), color.blue()]).collect();
    let mut content = b"ARGB".to_vec();
    for part in 0..4 {
        for some in colors.chunks(128) {
            content.push(some.len() as u8 - 1);
            content.extend(some.iter().map(|color| color[part]));
        }
    }
    content
}

fn mac_entry(name: [u8; 4], content: &[u8]) -> Vec<u8> {
    let length = (content.len() + 8) as u32;
    [&name[..], &length.to_be_bytes(), content].concat()
}

fn windows_icon() -> Vec<u8> {
    let pictures = WINDOWS_SIZES.map(|pixels| png(pixels, 0.0));
    let mut file = [0_u16, 1, pictures.len() as u16].map(u16::to_le_bytes).concat();
    let mut place = (file.len() + pictures.len() * 16) as u32;
    for (pixels, picture) in WINDOWS_SIZES.iter().zip(&pictures) {
        // The size of 256 is written as 0.
        let side = *pixels as u8;
        file.extend([side, side, 0, 0, 1, 0, 32, 0]);
        file.extend([picture.len() as u32, place].map(u32::to_le_bytes).concat());
        place += picture.len() as u32;
    }
    file.extend(pictures.concat());
    file
}
