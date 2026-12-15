use std::{env, fs, path::PathBuf};

// Draw a folded curtain in a multiresolution Windows icon at build time.
fn icon() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut directory = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for n in sizes {
        let len = 40 + n * n * 4 + n.div_ceil(32) * 4 * n;
        let offset = (6 + sizes.len() * 16 + data.len()) as u32;
        directory.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend(len.to_le_bytes());
        directory.extend(offset.to_le_bytes());
        for v in [40, n, n * 2, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(v.to_le_bytes());
        }
        for j in (0..n).rev() {
            for i in 0..n {
                let x = (i as f32 + 0.5) / n as f32;
                let y = (j as f32 + 0.5) / n as f32;
                let d = ((x - 0.5).abs() - 0.26)
                    .max(0.)
                    .hypot(((y - 0.5).abs() - 0.26).max(0.));
                let a = ((0.232 - d) * n as f32 + 0.5).clamp(0., 1.);
                let mut rgb = [186, 83, 35];
                for k in 0..3 {
                    let f = k as f32;
                    let left = 0.21 + 0.204 * f;
                    let h = (x - left) * 0.39;
                    if (left..left + 0.158).contains(&x)
                        && (0.265 + 0.03 * f - h..0.796 - 0.03 * f - h).contains(&y)
                    {
                        rgb = [[255, 255, 255], [255, 222, 158], [255, 188, 97]][k];
                    }
                }
                data.extend([rgb[0], rgb[1], rgb[2], (255. * a) as u8]);
            }
        }
        data.resize(offset as usize - 6 - sizes.len() * 16 + len as usize, 0);
    }
    directory.extend(data);
    directory
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/fonts/OFL.txt");
    let license =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/fonts/OFL.txt");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let path = out.join("drape.ico");
    fs::write(&path, icon()).unwrap();
    let rc = out.join("drape.rc");
    fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\nGEIST_LICENSE RCDATA \"{}\"\n",
            path.display().to_string().replace('\\', "/"),
            license.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
