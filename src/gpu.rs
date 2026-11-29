use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor {
    Intel,
    Amd,
    Nvidia,
}

impl Vendor {
    pub fn name(self) -> &'static str {
        match self {
            Vendor::Intel => "Intel",
            Vendor::Amd => "AMD",
            Vendor::Nvidia => "NVIDIA",
        }
    }
}

/// GPUs found under `sysfs` (`/sys/bus/pci/devices`): PCI display class 0x03,
/// one entry per vendor, in a stable order. Reads sysfs so no pciutils needed.
pub fn detect(sysfs: &Path) -> Vec<Vendor> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(sysfs) else {
        return found;
    };
    let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for d in dirs {
        let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default();
        if !read("class").trim().starts_with("0x03") {
            continue;
        }
        let v = match read("vendor").trim() {
            "0x8086" => Vendor::Intel,
            "0x1002" => Vendor::Amd,
            "0x10de" => Vendor::Nvidia,
            _ => continue,
        };
        if !found.contains(&v) {
            found.push(v);
        }
    }
    found
}

/// The packages to install for `gpus`. NVIDIA drivers only come with `nvidia`
/// (`-sn`); the proprietary stack is opt-in even when an NVIDIA GPU is found.
pub fn packages(gpus: &[Vendor], nvidia: bool) -> Vec<&'static str> {
    let mut p = vec![
        "steam",
        "vulkan-icd-loader",
        "lib32-vulkan-icd-loader",
        "prismlauncher",
        "gzdoom",
        "freedoom",
    ];
    for g in gpus {
        match g {
            Vendor::Intel => p.extend(["vulkan-intel", "lib32-vulkan-intel", "lib32-mesa"]),
            Vendor::Amd => p.extend(["vulkan-radeon", "lib32-vulkan-radeon", "lib32-mesa"]),
            Vendor::Nvidia => {}
        }
    }
    if nvidia {
        // shortcut: dkms build, so it needs the running kernel's headers; works for
        // any kernel, but the headers package is the user's to have installed.
        p.extend(["nvidia-open-dkms", "nvidia-utils", "lib32-nvidia-utils"]);
    }
    let mut seen = std::collections::HashSet::new();
    p.retain(|x| seen.insert(*x));
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(root: &Path, name: &str, class: &str, vendor: &str) {
        let d = root.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("class"), format!("{class}\n")).unwrap();
        std::fs::write(d.join("vendor"), format!("{vendor}\n")).unwrap();
    }

    #[test]
    fn detects_display_devices_only() {
        let t = tempfile::tempdir().unwrap();
        dev(t.path(), "0000:00:02.0", "0x030000", "0x8086");
        dev(t.path(), "0000:01:00.0", "0x030200", "0x10de"); // 3D controller
        dev(t.path(), "0000:00:1f.3", "0x040300", "0x8086"); // audio, not a GPU
        dev(t.path(), "0000:02:00.0", "0x030000", "0x8086"); // second Intel: deduped
        assert_eq!(detect(t.path()), [Vendor::Intel, Vendor::Nvidia]);
        assert!(detect(&t.path().join("missing")).is_empty());
    }

    #[test]
    fn nvidia_drivers_only_with_flag() {
        let without = packages(&[Vendor::Intel, Vendor::Nvidia], false);
        assert!(without.contains(&"vulkan-intel"));
        assert!(!without.iter().any(|p| p.contains("nvidia")));
        let with = packages(&[Vendor::Amd], true);
        assert!(with.contains(&"nvidia-open-dkms") && with.contains(&"vulkan-radeon"));
        // lib32-mesa from two vendors is listed once.
        let both = packages(&[Vendor::Intel, Vendor::Amd], false);
        assert_eq!(both.iter().filter(|p| **p == "lib32-mesa").count(), 1);
    }
}
