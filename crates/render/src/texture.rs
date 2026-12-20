//! Images on the cloth (v2 ticket 11): RGBA textures with their mip levels, made on the CPU (a
//! box filter weighted by alpha, so a logo's transparent pixels do not darken its edge), the same
//! on WebGPU and WebGL2 (no compute, no `generate_mipmap`).

/// The format of an image texture: the image's sRGB bytes, read as linear by the shader.
pub const IMAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The mip levels of an RGBA image (`width × height × 4` bytes), level 0 first, down to 1 × 1.
pub fn mip_chain(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    assert_eq!(
        rgba.len(),
        (width * height * 4) as usize,
        "RGBA, 4 bytes per pixel"
    );
    let mut levels = vec![(width, height, rgba.to_vec())];
    while let Some(&(w, h, ref data)) = levels.last() {
        if w == 1 && h == 1 {
            break;
        }
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let mut sum = [0f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (x * 2 + dx).min(w - 1);
                    let sy = (y * 2 + dy).min(h - 1);
                    let i = ((sy * w + sx) * 4) as usize;
                    let a = f32::from(data[i + 3]);
                    for c in 0..3 {
                        sum[c] += f32::from(data[i + c]) * a;
                    }
                    sum[3] += a;
                }
                let o = ((y * nw + x) * 4) as usize;
                if sum[3] > 0.0 {
                    for c in 0..3 {
                        next[o + c] = (sum[c] / sum[3]).round() as u8;
                    }
                }
                next[o + 3] = (sum[3] / 4.0).round() as u8;
            }
        }
        levels.push((nw, nh, next));
    }
    levels
}

/// A texture of an image with all its mip levels.
pub fn image_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> wgpu::Texture {
    let levels = mip_chain(width, height, rgba);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: IMAGE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, (w, h, data)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(*h),
            },
            wgpu::Extent3d {
                width: *w,
                height: *h,
                depth_or_array_layers: 1,
            },
        );
    }
    texture
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mip_chain_goes_down_to_one_pixel() {
        let rgba: Vec<u8> = (0..(5 * 3)).flat_map(|_| [200, 100, 50, 255]).collect();
        let levels = mip_chain(5, 3, &rgba);
        let sizes: Vec<_> = levels.iter().map(|(w, h, _)| (*w, *h)).collect();
        assert_eq!(sizes, [(5, 3), (2, 1), (1, 1)]);
        assert_eq!(levels[2].2, [200, 100, 50, 255]);
    }

    #[test]
    fn transparent_pixels_do_not_darken_the_average() {
        // One red opaque pixel and three black transparent ones.
        let rgba = [255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let levels = mip_chain(2, 2, &rgba);
        assert_eq!(levels[1].2, [255, 0, 0, 64]);
    }
}
