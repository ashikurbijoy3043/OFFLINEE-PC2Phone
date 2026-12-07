use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JoystickCfg {
    pub center: [f32; 2],
    pub radius: f32,
    pub keys: HashMap<String, [f32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AimCfg {
    pub center: [f32; 2],
    pub radius: f32,
    pub sensitivity: f32,
    #[serde(default = "default_sens_y")]
    pub sensitivity_y: f32,
    #[serde(default = "default_suspend")]
    pub suspend_key: String,
    #[serde(default = "default_fire_drag")]
    pub fire_drag_y: f32,
    #[serde(default)]
    pub accel: bool,
    #[serde(default)]
    pub deadzone: i32,
}

fn default_sens_y() -> f32 { 0.4 }
fn default_suspend() -> String { "x".into() }
fn default_fire_drag() -> f32 { 1.15 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ButtonBind {
    pub key: String,
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_tap")]
    pub mode: String,
    #[serde(default)]
    pub label: String,
}

fn default_tap() -> String { "tap".into() }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroStep {
    pub x: f32,
    pub y: f32,
    pub delay_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroBind {
    pub key: String,
    pub name: String,
    pub enabled: bool,
    pub steps: Vec<MacroStep>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeymapProfile {
    pub name: String,
    pub joystick: JoystickCfg,
    pub aim: AimCfg,
    pub fire: ButtonBind,
    pub buttons: Vec<ButtonBind>,
    #[serde(default)]
    pub macros: Vec<MacroBind>,
}

impl Default for KeymapProfile {
    fn default() -> Self {
        let mut keys = HashMap::new();
        keys.insert("w".into(), [0.0, -1.0]);
        keys.insert("a".into(), [-1.0, 0.0]);
        keys.insert("s".into(), [0.0, 1.0]);
        keys.insert("d".into(), [1.0, 0.0]);
        Self {
            name: "Free Fire".into(),
            joystick: JoystickCfg { center: [0.1677, 0.7551], radius: 0.10, keys },
            aim: AimCfg {
                center: [0.7765, 0.50],
                radius: 0.18,
                sensitivity: 1.0,
                sensitivity_y: 0.4,
                suspend_key: "x".into(),
                fire_drag_y: 1.15,
                accel: false,
                deadzone: 0,
            },
            fire: ButtonBind {
                key: "left".into(),
                x: 0.8179,
                y: 0.7486,
                mode: "hold".into(),
                label: "Fire".into(),
            },
            buttons: vec![
                ButtonBind { key: "space".into(), x: 0.9617, y: 0.6900, mode: "tap".into(), label: "Jump".into() },
                ButtonBind { key: "c".into(), x: 0.9375, y: 0.8925, mode: "tap".into(), label: "Crouch".into() },
                ButtonBind { key: "z".into(), x: 0.8246, y: 0.9247, mode: "tap".into(), label: "Prone".into() },
                ButtonBind { key: "r".into(), x: 0.9123, y: 0.1254, mode: "tap".into(), label: "Reload".into() },
                ButtonBind { key: "shift".into(), x: 0.1673, y: 0.4355, mode: "tap".into(), label: "Sprint".into() },
                ButtonBind { key: "right".into(), x: 0.9621, y: 0.5405, mode: "hold".into(), label: "Scope".into() },
            ],
            macros: vec![MacroBind {
                key: "q".into(),
                name: "Sit-Up Gloo".into(),
                enabled: false,
                steps: vec![
                    MacroStep { x: 0.9375, y: 0.8925, delay_ms: 20 },
                    MacroStep { x: 0.1200, y: 0.8600, delay_ms: 35 },
                    MacroStep { x: 0.8179, y: 0.7486, delay_ms: 20 },
                ],
            }],
        }
    }
}

pub const PROFILE_NAMES: [&str; 4] = ["Free Fire", "PUBG / BGMI", "CODM", "Custom"];

pub fn default_profile_for(name: &str) -> KeymapProfile {
    let mut p = KeymapProfile {
        name: name.into(),
        ..Default::default()
    };
    match name {
        "PUBG / BGMI" => {
            p.joystick.center = [0.16, 0.76];
            p.aim.center = [0.72, 0.48];
            p.fire = ButtonBind { key: "left".into(), x: 0.86, y: 0.76, mode: "hold".into(), label: "Fire".into() };
            p.buttons = vec![
                ButtonBind { key: "space".into(), x: 0.95, y: 0.66, mode: "tap".into(), label: "Jump".into() },
                ButtonBind { key: "c".into(), x: 0.89, y: 0.90, mode: "tap".into(), label: "Crouch".into() },
                ButtonBind { key: "z".into(), x: 0.79, y: 0.90, mode: "tap".into(), label: "Prone".into() },
                ButtonBind { key: "r".into(), x: 0.81, y: 0.88, mode: "tap".into(), label: "Reload".into() },
                ButtonBind { key: "right".into(), x: 0.95, y: 0.48, mode: "hold".into(), label: "ADS".into() },
                ButtonBind { key: "q".into(), x: 0.16, y: 0.56, mode: "hold".into(), label: "Peek L".into() },
                ButtonBind { key: "e".into(), x: 0.24, y: 0.56, mode: "hold".into(), label: "Peek R".into() },
            ];
            p.macros.clear();
        }
        "CODM" => {
            p.joystick.center = [0.16, 0.75];
            p.aim.center = [0.74, 0.48];
            p.fire = ButtonBind { key: "left".into(), x: 0.85, y: 0.73, mode: "hold".into(), label: "Fire".into() };
            p.buttons = vec![
                ButtonBind { key: "space".into(), x: 0.94, y: 0.68, mode: "tap".into(), label: "Jump".into() },
                ButtonBind { key: "c".into(), x: 0.92, y: 0.86, mode: "tap".into(), label: "Slide/Crouch".into() },
                ButtonBind { key: "r".into(), x: 0.78, y: 0.88, mode: "tap".into(), label: "Reload".into() },
                ButtonBind { key: "right".into(), x: 0.94, y: 0.50, mode: "hold".into(), label: "ADS".into() },
            ];
            p.macros.clear();
        }
        _ => {}
    }
    p
}

pub fn keymap_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    Path::new(&base).join("Offline").join("keymaps")
}

pub fn load_profile(name: &str) -> KeymapProfile {
    let path = keymap_dir().join(format!("{name}.json"));
    if let Ok(txt) = fs::read_to_string(&path) {
        if let Ok(p) = serde_json::from_str::<KeymapProfile>(&txt) {
            return p;
        }
    }
    default_profile_for(name)
}

pub fn save_profile(profile: &KeymapProfile) {
    let dir = keymap_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(format!("{}.json", profile.name));
    if let Ok(txt) = serde_json::to_string_pretty(profile) {
        let _ = fs::write(path, txt);
    }
}

pub fn joystick_point(profile: &KeymapProfile, pressed: &HashSet<String>) -> (f32, f32) {
    let mut dx = 0.0f32;
    let mut dy = 0.0f32;
    for k in pressed {
        if let Some(v) = profile.joystick.keys.get(k) {
            dx += v[0];
            dy += v[1];
        }
    }
    let [cx, cy] = profile.joystick.center;
    if dx == 0.0 && dy == 0.0 {
        return (cx, cy);
    }
    let mag = (dx * dx + dy * dy).sqrt();
    let r = profile.joystick.radius;
    (cx + dx / mag * r, cy + dy / mag * r)
}

#[allow(dead_code)]
pub fn import_bluestacks_cfg(path: &Path) -> Result<KeymapProfile, String> {
    let raw_txt = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let val: serde_json::Value = serde_json::from_str(&raw_txt).map_err(|e| e.to_string())?;
    let schemes = val["ControlSchemes"].as_array().ok_or("No ControlSchemes")?;
    let scheme = schemes
        .iter()
        .find(|s| s["Selected"].as_bool() == Some(true))
        .or_else(|| schemes.first())
        .ok_or("Empty ControlSchemes")?;
    let controls = scheme["GameControls"].as_array().ok_or("No GameControls")?;

    let mut prof = KeymapProfile {
        name: path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported")
            .to_string(),
        ..Default::default()
    };
    prof.buttons.clear();

    for c in controls {
        let ctype = c["Type"].as_str().unwrap_or("");
        match ctype {
            "Dpad" => {
                let x = c["X"].as_f64().unwrap_or(17.0) as f32 / 100.0;
                let y = c["Y"].as_f64().unwrap_or(76.0) as f32 / 100.0;
                let r = c["Radius"].as_f64().unwrap_or(10.0) as f32 / 100.0;
                let mut keys = HashMap::new();
                keys.insert(c["KeyUp"].as_str().unwrap_or("W").to_lowercase(), [0.0, -1.0]);
                keys.insert(c["KeyDown"].as_str().unwrap_or("S").to_lowercase(), [0.0, 1.0]);
                keys.insert(c["KeyLeft"].as_str().unwrap_or("A").to_lowercase(), [-1.0, 0.0]);
                keys.insert(c["KeyRight"].as_str().unwrap_or("D").to_lowercase(), [1.0, 0.0]);
                prof.joystick = JoystickCfg { center: [x, y], radius: r, keys };
            }
            "Pan" => {
                let x = c["X"].as_f64().unwrap_or(77.65) as f32 / 100.0;
                let y = c["Y"].as_f64().unwrap_or(50.0) as f32 / 100.0;
                prof.aim.center = [x, y];
                prof.aim.sensitivity = c["Sensitivity"].as_f64().unwrap_or(1.0) as f32;
                prof.aim.sensitivity_y = c["SensitivityRatioY"].as_f64().unwrap_or(0.4) as f32;
                prof.aim.suspend_key = c["KeySuspend"].as_str().unwrap_or("X").to_lowercase();
                if let (Some(lx), Some(ly)) = (c["LButtonX"].as_f64(), c["LButtonY"].as_f64()) {
                    prof.fire.x = lx as f32 / 100.0;
                    prof.fire.y = ly as f32 / 100.0;
                }
            }
            "Tap" => {
                if let Some(raw_k) = c["Key"].as_str() {
                    let k = match raw_k {
                        "MouseLButton" => "left".to_string(),
                        "MouseRButton" => "right".to_string(),
                        other => other.to_lowercase(),
                    };
                    let mode = if k == "right" { "hold" } else { "tap" }.to_string();
                    prof.buttons.push(ButtonBind {
                        key: k,
                        x: c["X"].as_f64().unwrap_or(50.0) as f32 / 100.0,
                        y: c["Y"].as_f64().unwrap_or(50.0) as f32 / 100.0,
                        mode,
                        label: raw_k.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    Ok(prof)
}
