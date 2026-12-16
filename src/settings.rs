use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

pub const SIZES: [&str; 3] = ["1280x720", "1920x1080", "2560x1440"];

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    pub name: String,
    pub size: String,
    pub id: String,
    #[serde(default)]
    pub tray: bool,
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
        let value = Self { name: "Windows".into(), size: SIZES[1].into(), id, tray: false };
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
    fn older_settings_default_to_normal_close() {
        let old = r#"{"name":"Mac","size":"1920x1080","id":"02:00:00:00:00:01","calibration":{}}"#;
        let mut settings: Settings = serde_json::from_str(old).unwrap();
        assert!(!settings.tray);
        settings.tray = true;
        let saved: Settings = serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert!(saved.tray);
        assert_eq!(saved.id, settings.id);
    }
}
