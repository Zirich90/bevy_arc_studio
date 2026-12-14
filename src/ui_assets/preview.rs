//! Small data-driven previews for non-GLB files. No scene is loaded into the editor.
use super::{catalog::Action, *};

const N: usize = 54;

#[derive(Default)]
pub(super) struct Cache {
    textures: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    stamps: std::collections::HashMap<String, Option<std::time::SystemTime>>,
}

impl Cache {
    pub fn refresh(&mut self, index: &AssetIndex, assets: &Path) {
        let mut stamps = std::collections::HashMap::new();
        let mut prefab_changed = false;
        for item in &index.prefabs {
            let stamp = assets
                .join(&item.rel)
                .metadata()
                .and_then(|m| m.modified())
                .ok();
            prefab_changed |= self.stamps.get(&item.rel) != Some(&stamp);
            stamps.insert(item.rel.clone(), stamp);
        }
        for item in &index.scenes {
            let stamp = std::fs::metadata(format!("{}.heights", item.rel))
                .and_then(|m| m.modified())
                .ok();
            stamps.insert(item.rel.clone(), stamp);
        }
        // Variants may inherit a changed or removed base prefab.
        prefab_changed |= self
            .stamps
            .keys()
            .any(|k| k.ends_with(".prefab.json") && !stamps.contains_key(k));
        self.textures.retain(|k, _| {
            stamps.contains_key(k)
                && stamps.get(k) == self.stamps.get(k)
                && !(prefab_changed && k.ends_with(".prefab.json"))
        });
        self.stamps = stamps;
    }
}

fn terrain(bytes: &[u8]) -> Option<egui::ColorImage> {
    let n = (bytes.len() / 4).isqrt();
    if n < 2 || n * n * 4 != bytes.len() {
        return None;
    }
    let sample = |x: usize, y: usize| {
        let i = 4 * ((y * (n - 1) / (N - 1)) * n + x * (n - 1) / (N - 1));
        f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap())
    };
    let mut values = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            values.push(sample(x, y));
        }
    }
    if !values.iter().all(|h| h.is_finite()) {
        return None;
    }
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut image = egui::ColorImage::filled([N, N], CHROME_BG);
    for (i, h) in values.into_iter().enumerate() {
        image.pixels[i] = if min == max {
            if i % N % 9 == 0 || i / N % 9 == 0 {
                TEAL
            } else {
                BORDER
            }
        } else {
            let t = (h - min) / (max - min);
            if t < 0.14 {
                egui::Color32::from_rgb(39, 104, 148)
            } else if t < 0.55 {
                egui::Color32::from_rgb(45, (95. + 160. * t) as u8, 108)
            } else {
                egui::Color32::from_gray((230. * t) as u8)
            }
        };
    }
    Some(image)
}

fn footprint(file: &crate::prefabs::PrefabFile) -> Option<egui::ColorImage> {
    let points: Vec<_> = file
        .entities
        .iter()
        .filter(|e| e.parent.is_none())
        .map(|e| {
            let pos = if let Some(t) = &e.tile {
                Vec2::new(t.grid_pos.x as f32, t.grid_pos.z as f32) * file.cell_size
            } else {
                Vec2::new(e.pos[0], e.pos[2])
            };
            let color = e
                .components
                .get("bevy_arc_studio::materials::MaterialOverride")
                .and_then(|v| v.get("base_color"))
                .and_then(|v| serde_json::from_value::<[f32; 4]>(v.clone()).ok())
                .map(|[r, g, b, _]| {
                    egui::Color32::from_rgb((255. * r) as u8, (255. * g) as u8, (255. * b) as u8)
                })
                .unwrap_or_else(|| {
                    if e.tile.is_some() {
                        AMBER
                    } else {
                        egui::Color32::from_rgb(250, 210, 145)
                    }
                });
            (pos, e.tile.is_some(), color)
        })
        .collect();
    if points.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (points[0].0, points[0].0);
    for &(p, _, _) in &points {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let scale = 40. / (hi - lo).max_element().max(1.);
    let mut image = egui::ColorImage::filled([N, N], egui::Color32::from_rgb(47, 42, 36));
    for (p, tile, color) in points {
        let center = (p - (lo + hi) * 0.5) * scale + Vec2::splat(27.);
        let radius = if tile {
            (file.cell_size * scale * 0.45).clamp(1., 6.)
        } else {
            5.
        };
        for y in 0..N {
            for x in 0..N {
                let delta = (Vec2::new(x as f32, y as f32) - center).abs();
                if (if tile {
                    delta.max_element()
                } else {
                    delta.length()
                }) <= radius
                {
                    image.pixels[y * N + x] = color;
                }
            }
        }
    }
    Some(image)
}

pub(super) fn thumbnail(
    d: &mut UiData,
    item: &catalog::Item,
    ctx: &egui::Context,
) -> Option<egui::TextureId> {
    let path = item.path();
    match &item.action {
        Action::Model(_) | Action::Spawn(_) if !path.is_empty() => d.thumbs.request(path),
        Action::Scene(_) | Action::Prefab(_) => {
            let slot = d
                .assets
                .previews
                .textures
                .entry(path.into())
                .or_insert_with(|| {
                    let image = if matches!(item.action, Action::Scene(_)) {
                        let heights = format!("{path}.heights");
                        if std::fs::metadata(&heights).ok()?.len() > 1025 * 1025 * 4 {
                            return None;
                        }
                        terrain(&std::fs::read(heights).ok()?)?
                    } else {
                        footprint(
                            &crate::prefab_variants::load_resolved(&assets_dir(), path).ok()?,
                        )?
                    };
                    Some(ctx.load_texture(path, image, egui::TextureOptions::LINEAR))
                });
            slot.as_ref().map(|t| t.id())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefab_variant_preview_uses_resolved_material() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let preview =
            |file| footprint(&crate::prefab_variants::load_resolved(&root, file).unwrap()).unwrap();
        let base = preview("prefabs/boulder_pair.prefab.json");
        let variant = preview("prefabs/boulder_pair_blue.prefab.json");
        assert_ne!(base.pixels, variant.pixels);
        assert_eq!(base.size, variant.size);
    }

    #[test]
    fn heightmap_is_content_based_and_rejects_invalid_data() {
        let heights = [0f32, 1., 2., 3.].map(f32::to_le_bytes).concat();
        let image = terrain(&heights).unwrap();
        assert_ne!(image.pixels[0], image.pixels[N * N - 1]);
        assert!(terrain(&heights[..15]).is_none());
        assert!(terrain(&f32::NAN.to_le_bytes().repeat(4)).is_none());
    }
}
