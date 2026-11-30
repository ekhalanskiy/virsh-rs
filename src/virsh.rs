use std::process::Command;

/// Everything is done through libvirt's system connection: session domains
/// are a different (and nearly empty) world.
pub const URI: &str = "qemu:///system";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vm {
    pub name: String,
    pub id: Option<u32>,
    pub state: VmState,
    pub vcpus: Option<u32>,
    pub max_mem_kib: Option<u64>,
    pub autostart: bool,
    pub uuid: String,
    pub net: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VmState {
    Running,
    Blocked,
    Paused,
    #[default]
    ShutOff,
    Crashed,
    PmSuspended,
    Other(String),
}

impl Vm {
    pub fn is_running(&self) -> bool {
        matches!(self.state, VmState::Running)
    }
    pub fn is_stopped(&self) -> bool {
        matches!(self.state, VmState::ShutOff | VmState::Crashed)
    }
    pub fn memory_mib(&self) -> Option<u64> {
        self.max_mem_kib.map(|k| k / 1024)
    }
}

fn virsh(args: &[&str]) -> Result<String, String> {
    let out = Command::new("virsh")
        .arg("-c")
        .arg(URI)
        .args(args)
        // virsh translates its output; asking for the C locale keeps the
        // state strings ("shut off") parseable no matter the user's locale.
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output()
        .map_err(|e| format!("virsh: {e}"))?;

    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if err.is_empty() {
            Err(format!(
                "virsh {} exited with {}",
                args.first().copied().unwrap_or("?"),
                out.status
            ))
        } else {
            Err(err)
        }
    }
}

fn parse_state(s: &str) -> VmState {
    match s.trim().to_ascii_lowercase().as_str() {
        "running" => VmState::Running,
        "blocked" => VmState::Blocked,
        "paused" => VmState::Paused,
        "shut off" | "shutdown" | "shutoff" => VmState::ShutOff,
        "crashed" | "dying" => VmState::Crashed,
        "pmsuspended" | "suspended" => VmState::PmSuspended,
        other => VmState::Other(other.to_string()),
    }
}

fn parse_list_line(line: &str) -> Option<(Option<u32>, String, VmState)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let mut parts = line.split_whitespace();
    let id = parts.next()?;
    if id != "-" && id.parse::<u32>().is_err() {
        return None; // header ("Id") or separator line
    }
    let name = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() {
        return None;
    }
    Some((
        id.parse::<u32>().ok(),
        name.to_string(),
        parse_state(&rest.join(" ")),
    ))
}

fn apply_info(vm: &mut Vm, info: &str) {
    for line in info.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Id" => vm.id = value.parse::<u32>().ok(),
            "State" => vm.state = parse_state(value),
            "CPU(s)" => vm.vcpus = value.parse::<u32>().ok(),
            "Max memory" => {
                vm.max_mem_kib = value
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
            }
            "Autostart" => vm.autostart = value.starts_with("enable"),
            "UUID" => vm.uuid = value.to_string(),
            _ => {}
        }
    }
}

fn parse_ifaces(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("Interface")
            || line.chars().all(|c| c == '-' || c.is_whitespace())
        {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 3 {
            let (source, kind) = (f[2], f[1]);
            if source == "-" {
                out.push(kind.to_string());
            } else {
                out.push(format!("{source} ({kind})"));
            }
        }
    }
    out
}

pub fn fetch_all() -> Result<Vec<Vm>, String> {
    let listing = virsh(&["list", "--all"])?;
    let mut vms = Vec::new();
    for line in listing.lines() {
        let Some((id, name, state)) = parse_list_line(line) else {
            continue;
        };
        let mut vm = Vm {
            id,
            name,
            state,
            ..Vm::default()
        };
        if let Ok(info) = virsh(&["dominfo", &vm.name]) {
            apply_info(&mut vm, &info);
        }
        if let Ok(net) = virsh(&["domiflist", &vm.name]) {
            vm.net = parse_ifaces(&net);
        }
        vms.push(vm);
    }
    Ok(vms)
}

pub fn start(name: &str) -> Result<String, String> {
    virsh(&["start", name])
}
pub fn shutdown(name: &str) -> Result<String, String> {
    virsh(&["shutdown", name])
}
pub fn destroy(name: &str) -> Result<String, String> {
    virsh(&["destroy", name])
}
pub fn reboot(name: &str) -> Result<String, String> {
    virsh(&["reboot", name])
}
pub fn suspend(name: &str) -> Result<String, String> {
    virsh(&["suspend", name])
}
pub fn resume(name: &str) -> Result<String, String> {
    virsh(&["resume", name])
}
pub fn set_autostart(name: &str, on: bool) -> Result<String, String> {
    if on {
        virsh(&["autostart", name])
    } else {
        virsh(&["autostart", "--disable", name])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_lines() {
        assert_eq!(parse_list_line("Id   Name   State"), None);
        assert_eq!(parse_list_line("---------------------"), None);
        let (id, name, st) = parse_list_line(" 1    ForRDP            running").unwrap();
        assert_eq!(id, Some(1));
        assert_eq!(name, "ForRDP");
        assert_eq!(st, VmState::Running);
        let (id, name, st) = parse_list_line(" -    Telegram-3proxy   shut off").unwrap();
        assert_eq!(id, None);
        assert_eq!(name, "Telegram-3proxy");
        assert_eq!(st, VmState::ShutOff);
    }

    #[test]
    fn info_lines() {
        let mut vm = Vm::default();
        apply_info(
            &mut vm,
            "Id:             1\nUUID:           abc\nState:          running\nCPU(s):         8\nMax memory:     8388608 KiB\nAutostart:      disable\n",
        );
        assert_eq!(vm.id, Some(1));
        assert!(vm.is_running());
        assert_eq!(vm.vcpus, Some(8));
        assert_eq!(vm.memory_mib(), Some(8192));
        assert!(!vm.autostart);
    }

    #[test]
    fn iface_lines() {
        let txt = " Interface   Type     Source   Model    MAC\n-----------\n -           bridge   br0      e1000e   52:54:00:3d:16:04\n";
        assert_eq!(parse_ifaces(txt), vec!["br0 (bridge)".to_string()]);
    }
}
