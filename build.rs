use image::{
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::FilterType,
    ExtendedColorType,
};
use std::{env, fs::File, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Use the same two-tone monogram as the navigation bar.
    let portrait = image::RgbaImage::from_fn(512, 512, |x, y| {
        let u = x as f32 / 12.8;
        let v = y as f32 / 12.8;
        let color = if (5.0..14.0).contains(&v) && (11.0..42.0).contains(&(u + v * 0.6))
            || (17.0..35.0).contains(&v) && (24.0..34.0).contains(&(u + v * 0.6))
        {
            [161, 161, 255, 255]
        } else if (17.0..35.0).contains(&v) && (37.0..44.0).contains(&(u + v * 0.6)) {
            [107, 222, 204, 255]
        } else {
            [16, 19, 28, 255]
        };
        image::Rgba(color)
    });
    let portrait = image::DynamicImage::ImageRgba8(portrait);
    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let mut tile = portrait
            .resize_exact(size, size, FilterType::Lanczos3)
            .into_rgba8();
        let half = size as f32 / 2.;
        let radius = half * 0.45;
        for (x, y, pixel) in tile.enumerate_pixels_mut() {
            let edge = |v: u32| ((v as f32 + 0.5 - half).abs() - half + radius).max(0.);
            pixel[3] = ((radius + 0.5 - edge(x).hypot(edge(y))).clamp(0., 1.) * 255.).round() as u8;
        }
        if size == 256 {
            tile.save(out.join("taiga.png"))?;
        }
        frames.push(IcoFrame::as_png(
            &tile,
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    if env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        let ico = out.join("taiga.ico");
        IcoEncoder::new(File::create(&ico)?).encode_images(&frames)?;
        winresource::WindowsResource::new()
            .set_icon(&ico.to_string_lossy().replace('\\', "/"))
            .compile()?;
    }
    Ok(())
}
