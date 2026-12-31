#[cfg(target_os = "macos")]
use std::process::Command;
use std::sync::OnceLock;

/// Installed Apple silicon chip and unified memory, read once per process.
/// Used for diagnostics only; it is not a compatibility gate.
#[derive(Debug, Clone)]
pub struct Hardware {
    pub chip: String,
    pub memory_bytes: u64,
}

impl Hardware {
    pub fn memory_gb(&self) -> u64 {
        (self.memory_bytes + (1 << 29)) >> 30
    }

    /// Apple's Metal tensor operations / GPU Neural Accelerators (matrix units)
    /// start with M5-class chips. M1-M4 use the engine's MPS/FP32 fallback.
    pub fn supports_tensor_ops(&self) -> bool {
        chip_generation(&self.chip).is_some_and(|generation| generation >= 5)
    }

    pub fn label(&self) -> String {
        format!("{} · {} GB unified memory", self.chip, self.memory_gb())
    }
}

fn sysctl(name: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("/usr/sbin/sysctl")
            .args(["-n", name])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value = String::from_utf8(output.stdout).ok()?;
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_owned())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = name;
        None
    }
}

pub fn hardware() -> Option<&'static Hardware> {
    static HARDWARE: OnceLock<Option<Hardware>> = OnceLock::new();
    HARDWARE
        .get_or_init(|| {
            let chip = sysctl("machdep.cpu.brand_string")?;
            let memory_bytes = sysctl("hw.memsize")?.parse().ok()?;
            Some(Hardware { chip, memory_bytes })
        })
        .as_ref()
}

fn chip_generation(chip: &str) -> Option<u32> {
    let rest = chip.strip_prefix("Apple M")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn tensor_ops_are_limited_to_m5_and_later_chips() {
        use super::chip_generation;
        assert_eq!(chip_generation("Apple M1"), Some(1));
        assert_eq!(chip_generation("Apple M1 Pro"), Some(1));
        assert_eq!(chip_generation("Apple M2 Ultra"), Some(2));
        assert_eq!(chip_generation("Apple M4"), Some(4));
        assert_eq!(chip_generation("Apple M5 Pro"), Some(5));
        assert_eq!(chip_generation("Apple M6"), Some(6));
        assert_eq!(chip_generation("Unknown"), None);
        assert!(
            !super::Hardware {
                chip: "Apple M1 Pro".into(),
                memory_bytes: 32 << 30,
            }
            .supports_tensor_ops()
        );
        assert!(
            super::Hardware {
                chip: "Apple M5 Pro".into(),
                memory_bytes: 64 << 30,
            }
            .supports_tensor_ops()
        );
    }

    #[test]
    fn hardware_label_reports_the_running_mac() {
        let Some(h) = super::hardware() else { return };
        assert!(!h.chip.is_empty());
        assert!(h.memory_bytes >= (1 << 30));
        assert!(h.label().contains(&h.chip));
        assert_eq!(h.memory_gb(), (h.memory_bytes + (1 << 29)) >> 30);
    }
}
