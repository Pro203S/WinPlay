use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

pub const SIZES: [&str; 3] = ["1280x720", "1920x1080", "2560x1440"];

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    pub name: String,
    pub size: String,
    pub id: String,
    #[serde(default)]
    pub calibration: BTreeMap<String, Mapping>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Mapping {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Default for Mapping {
    fn default() -> Self {
        Self { min: [0.; 2], max: [1.; 2] }
    }
}

impl Mapping {
    pub fn fit(first: [f32; 2], last: [f32; 2]) -> Option<Self> {
        let mut result = Self::default();
        for axis in 0..2 {
            let span = (last[axis] - first[axis]) / 0.76;
            let min = first[axis] - 0.12 * span;
            if span < 0.05 || min < -0.03 || min + span > 1.03 {
                return None;
            }
            result.min[axis] = min;
            result.max[axis] = min + span;
        }
        Some(result)
    }

    pub fn map(&self, point: [f32; 2]) -> [u16; 2] {
        std::array::from_fn(|axis| {
            let value = self.min[axis] + point[axis] * (self.max[axis] - self.min[axis]);
            (value.clamp(0., 1.) * 32767.).round() as u16
        })
    }
}

fn directory() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").or_else(|| env::var_os("USERPROFILE")).unwrap_or_default()).join("WinPlay")
}

pub fn valid_name(name: &str) -> bool {
    (1..=48).contains(&name.trim().len()) && name.chars().all(|c| c.is_alphanumeric() || " _()-".contains(c))
}

impl Settings {
    pub fn load() -> Self {
        if let Ok(bytes) = fs::read(directory().join("settings.json"))
            && let Ok(mut value) = serde_json::from_slice::<Self>(&bytes)
            && valid_name(&value.name) && SIZES.contains(&value.size.as_str())
            && value.id.starts_with("02:") && value.id.len() == 17
            && value.id.split(':').all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            value.name = value.name.trim().to_owned();
            return value;
        }
        let [a, b, c, d, e] = rand::random::<[u8; 5]>();
        let id = format!("02:{a:02X}:{b:02X}:{c:02X}:{d:02X}:{e:02X}");
        let value = Self { name: "Windows".into(), size: SIZES[1].into(), id, calibration: BTreeMap::new() };
        let _ = value.save();
        value
    }

    pub fn save(&self) -> io::Result<()> {
        let dir = directory();
        fs::create_dir_all(&dir)?;
        let tmp = dir.join("settings.json.tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, dir.join("settings.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receiver_limits_are_utf8_bytes() {
        assert!(valid_name(&"가".repeat(16)));
        assert!(!valid_name(&"가".repeat(17)));
        assert!(!valid_name("   "));
        assert!(!valid_name("a\nb"));
    }

    #[test]
    fn calibration_uses_both_anchors() {
        let map = Mapping::fit([0.12, 0.12], [0.88, 0.88]).unwrap();
        assert_eq!(map.map([0., 1.]), [0, 32767]);
        assert!(Mapping::fit([0.9, 0.8], [0.2, 0.1]).is_none());
    }
}
