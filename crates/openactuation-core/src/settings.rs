//! Versions 1 and 2 had one flat set of actuation settings (1 keyed per-key overrides by
//! the Huntsman V2 Analog's key numbers). Version 3 is per device.

use crate::error::{Error, Result};
use crate::keys::KeyId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const SETTINGS_VERSION: u32 = 3;

/// For keyboards without their own settings, and while none is connected.
pub const DEFAULT_DEVICE: &str = "default";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacModifiers {
    /// Ctrl = Control, Win = Command (the macOS default for PC keyboards).
    #[default]
    Standard,
    /// Ctrl = Command, Win = Control.
    CtrlIsCommand,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceSettings {
    pub actuation_mm: f64,
    /// How far above the actuation point a key must rise to be released.
    pub release_gap_mm: f64,
    /// Travel that raw depth 255 corresponds to.
    pub full_travel_mm: f64,
    pub per_key: BTreeMap<KeyId, f64>,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            actuation_mm: 2.6,
            release_gap_mm: 0.3,
            full_travel_mm: 3.6,
            per_key: BTreeMap::new(),
        }
    }
}

/// In raw depth units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub press: u8,
    pub release: u8,
}

impl DeviceSettings {
    pub fn validate(&self) -> Result<()> {
        let invalid = |msg: String| Err(Error::InvalidSettings(msg));
        let full = self.full_travel_mm;
        if !(1.0..=6.0).contains(&full) {
            return invalid(format!(
                "full travel must be between 1 and 6 mm, got {full}"
            ));
        }
        if !(0.05..=2.0).contains(&self.release_gap_mm) {
            return invalid(format!(
                "release gap must be between 0.05 and 2 mm, got {}",
                self.release_gap_mm
            ));
        }
        let in_range = |mm: f64| (0.2..=full).contains(&mm);
        if !in_range(self.actuation_mm) {
            return invalid(format!(
                "actuation must be between 0.2 and {full} mm, got {}",
                self.actuation_mm
            ));
        }
        if let Some((key, mm)) = self.per_key.iter().find(|(_, mm)| !in_range(**mm)) {
            return invalid(format!(
                "actuation for {} must be between 0.2 and {full} mm, got {mm}",
                key.name()
            ));
        }
        Ok(())
    }

    pub fn thresholds(&self, key: KeyId) -> Thresholds {
        let mm = self.per_key.get(&key).copied().unwrap_or(self.actuation_mm);
        let to_raw = |mm: f64| (mm / self.full_travel_mm * 255.0).round();
        let press = to_raw(mm).clamp(8.0, 254.0);
        let gap = to_raw(self.release_gap_mm).max(4.0);
        Thresholds {
            press: press as u8,
            release: (press - gap).max(4.0) as u8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// macOS only.
    pub mac_modifiers: MacModifiers,
    /// Windows only: start with admin rights so keys reach elevated programs.
    pub run_as_admin: bool,
    pub devices: BTreeMap<String, DeviceSettings>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            mac_modifiers: MacModifiers::Standard,
            run_as_admin: true,
            devices: BTreeMap::new(),
        }
    }
}

pub struct Legacy<'a> {
    /// Device the flat settings of versions 1 and 2 belong to.
    pub device: &'a str,
    pub key: &'a dyn Fn(u16) -> Option<KeyId>,
}

/// Versions 1 and 2. Not `#[serde(flatten)]`, which loses serde_json's numeric map keys.
#[derive(Deserialize)]
#[serde(default)]
struct Flat {
    actuation_mm: f64,
    release_gap_mm: f64,
    full_travel_mm: f64,
    per_key: BTreeMap<KeyId, f64>,
    mac_modifiers: MacModifiers,
    run_as_admin: bool,
}

impl Default for Flat {
    fn default() -> Self {
        let d = DeviceSettings::default();
        Self {
            actuation_mm: d.actuation_mm,
            release_gap_mm: d.release_gap_mm,
            full_travel_mm: d.full_travel_mm,
            per_key: BTreeMap::new(),
            mac_modifiers: MacModifiers::Standard,
            run_as_admin: true,
        }
    }
}

impl Settings {
    pub fn device(&self, id: &str) -> DeviceSettings {
        self.devices
            .get(id)
            .or_else(|| self.devices.get(DEFAULT_DEVICE))
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_device(&mut self, id: &str, device: DeviceSettings) {
        self.devices.insert(id.to_string(), device);
    }

    pub fn validate(&self) -> Result<()> {
        self.devices.values().try_for_each(DeviceSettings::validate)
    }

    /// Any version. The bool says whether it was converted from an older one.
    pub fn parse(text: &str, legacy: &Legacy) -> Result<(Self, bool)> {
        let bad = |e: serde_json::Error| Error::InvalidSettings(e.to_string());
        let value: serde_json::Value = serde_json::from_str(text).map_err(bad)?;
        let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(1);
        let settings = if version >= u64::from(SETTINGS_VERSION) {
            return Ok((serde_json::from_value(value).map_err(bad)?, false));
        } else {
            let flat: Flat = serde_json::from_value(value).map_err(bad)?;
            let per_key = if version == 1 {
                flat.per_key
                    .into_iter()
                    .filter_map(|(k, mm)| (legacy.key)(k.0).map(|id| (id, mm)))
                    .collect()
            } else {
                flat.per_key
            };
            let device = DeviceSettings {
                actuation_mm: flat.actuation_mm,
                release_gap_mm: flat.release_gap_mm,
                full_travel_mm: flat.full_travel_mm,
                per_key,
            };
            let mut s = Settings {
                mac_modifiers: flat.mac_modifiers,
                run_as_admin: flat.run_as_admin,
                ..Default::default()
            };
            s.set_device(legacy.device, device);
            s
        };
        Ok((settings, true))
    }

    /// Falls back to the defaults if the file is missing or invalid, and writes converted
    /// files back in the current format. An invalid file is kept beside it as
    /// `settings.json.invalid` (see `backup_path`), so the next save doesn't lose it.
    pub fn load(path: &Path, legacy: &Legacy) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                log::warn!(
                    "cannot read {}: {e}; using default settings",
                    path.display()
                );
                return Self::default();
            }
        };
        match Self::parse(&text, legacy)
            .and_then(|(s, migrated)| s.validate().map(|()| (s, migrated)))
        {
            Ok((settings, migrated)) => {
                if migrated {
                    log::info!(
                        "converted {} to settings version {SETTINGS_VERSION}",
                        path.display()
                    );
                    if let Err(e) = settings.save(path) {
                        log::warn!("cannot save converted settings: {e}");
                    }
                }
                settings
            }
            Err(e) => {
                let backup = Self::backup_path(path);
                match std::fs::rename(path, &backup) {
                    Ok(()) => log::warn!(
                        "{}: {e}; using default settings (the file was moved to {})",
                        path.display(),
                        backup.display()
                    ),
                    Err(re) => log::warn!(
                        "{}: {e}; using default settings (cannot keep a copy: {re})",
                        path.display()
                    ),
                }
                Self::default()
            }
        }
    }

    /// Where `load` moves a settings file it can't use.
    pub fn backup_path(path: &Path) -> std::path::PathBuf {
        let mut name = path.as_os_str().to_owned();
        name.push(".invalid");
        name.into()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{A, D, S};

    fn no_legacy() -> Legacy<'static> {
        Legacy {
            device: "old-keyboard",
            key: &|_| None,
        }
    }

    #[test]
    fn default_thresholds() {
        assert_eq!(
            DeviceSettings::default().thresholds(S),
            Thresholds {
                press: 184,
                release: 163
            }
        );
    }

    #[test]
    fn per_key_override() {
        let mut d = DeviceSettings::default();
        d.per_key.insert(S, 2.0);
        assert_eq!(d.thresholds(S).press, 142);
        assert_eq!(d.thresholds(D).press, 184);
    }

    #[test]
    fn thresholds_stay_in_range() {
        let mut d = DeviceSettings {
            actuation_mm: 0.2,
            release_gap_mm: 2.0,
            ..Default::default()
        };
        let t = d.thresholds(A);
        assert!(t.press >= 8 && t.release >= 4 && t.release < t.press);
        d.actuation_mm = 3.6;
        assert_eq!(d.thresholds(A).press, 254);
    }

    #[test]
    fn validation_names_the_problem() {
        assert!(DeviceSettings::default().validate().is_ok());
        let d = DeviceSettings {
            actuation_mm: 5.0,
            ..Default::default()
        };
        assert!(matches!(d.validate(), Err(Error::InvalidSettings(m)) if m.contains("actuation")));
        let mut d = DeviceSettings::default();
        d.per_key.insert(S, 0.0);
        assert!(matches!(d.validate(), Err(Error::InvalidSettings(m)) if m.contains("for S")));
    }

    #[test]
    fn devices_fall_back_to_defaults() {
        let mut s = Settings::default();
        assert_eq!(s.device("x"), DeviceSettings::default());
        let custom = DeviceSettings {
            actuation_mm: 1.5,
            ..Default::default()
        };
        s.set_device(DEFAULT_DEVICE, custom.clone());
        assert_eq!(s.device("new-keyboard"), custom);
        s.set_device("kb", DeviceSettings::default());
        assert_eq!(s.device("kb"), DeviceSettings::default());
    }

    #[test]
    fn converts_version_1() {
        // no version field; per_key keyed by the old keyboard's own numbers (32 = S)
        let text = r#"{"actuation_mm": 2.45, "release_gap_mm": 0.35, "full_travel_mm": 3.6, "per_key": {"32": 2.0}}"#;
        let legacy = Legacy {
            device: "old-keyboard",
            key: &|n| (n == 32).then_some(S),
        };
        let (s, migrated) = Settings::parse(text, &legacy).unwrap();
        assert!(migrated);
        let d = s.device("old-keyboard");
        assert_eq!((d.actuation_mm, d.release_gap_mm), (2.45, 0.35));
        assert_eq!(d.per_key.get(&S), Some(&2.0));
        assert_eq!(s.version, SETTINGS_VERSION);
    }

    #[test]
    fn converts_version_2() {
        let text =
            r#"{"version": 2, "actuation_mm": 2.0, "per_key": {"22": 1.8}, "run_as_admin": false}"#;
        let (s, migrated) = Settings::parse(text, &no_legacy()).unwrap();
        assert!(migrated);
        assert!(!s.run_as_admin);
        assert_eq!(s.device("old-keyboard").per_key.get(&S), Some(&1.8));
    }

    #[test]
    fn version_3_round_trips() {
        let mut s = Settings::default();
        let mut d = DeviceSettings::default();
        d.per_key.insert(S, 2.0);
        s.set_device("kb", d);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(Settings::parse(&text, &no_legacy()).unwrap(), (s, false));
    }

    fn temp_file(test: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("oa-settings-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("settings.json")
    }

    #[test]
    fn an_invalid_file_is_kept_not_overwritten() {
        let path = temp_file("invalid");
        let text = r#"{"version": 3, "devices": {"kb": {"actuation_mm": 99}}}"#;
        std::fs::write(&path, text).unwrap();
        assert_eq!(Settings::load(&path, &no_legacy()), Settings::default());
        assert!(!path.exists());
        let backup = Settings::backup_path(&path);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
        // the next save writes a fresh file and leaves the backup alone
        Settings::default().save(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_missing_file_means_defaults_and_no_backup() {
        let path = temp_file("missing");
        assert_eq!(Settings::load(&path, &no_legacy()), Settings::default());
        assert!(!Settings::backup_path(&path).exists());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_valid_file_loads_and_stays() {
        let path = temp_file("valid");
        let mut s = Settings::default();
        s.set_device(
            "kb",
            DeviceSettings {
                actuation_mm: 1.2,
                ..Default::default()
            },
        );
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path, &no_legacy()), s);
        assert!(path.exists() && !Settings::backup_path(&path).exists());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn rejects_broken_files() {
        assert!(matches!(
            Settings::parse("{not json", &no_legacy()),
            Err(Error::InvalidSettings(_))
        ));
    }
}
