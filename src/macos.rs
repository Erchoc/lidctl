use std::ffi::{CString, c_char, c_int, c_void};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerScope {
    All,
    Ac,
    Battery,
}

impl PowerScope {
    pub fn as_pmset_flag(self) -> &'static str {
        match self {
            PowerScope::All => "-a",
            PowerScope::Ac => "-c",
            PowerScope::Battery => "-b",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PowerScope::All => "all",
            PowerScope::Ac => "ac",
            PowerScope::Battery => "battery",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "all" | "a" => Ok(PowerScope::All),
            "ac" | "c" | "charger" | "power" => Ok(PowerScope::Ac),
            "battery" | "batt" | "b" => Ok(PowerScope::Battery),
            _ => Err(format!(
                "invalid scope '{s}': expected one of 'all', 'ac', 'battery'"
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClamshellInfo {
    pub closed: bool,
    pub causes_sleep: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerInfo {
    pub sleep_disabled: bool,
    pub display_sleep_current: Option<u32>,
    pub display_sleep_ac: Option<u32>,
    pub display_sleep_battery: Option<u32>,
    pub system_sleep_current: Option<u32>,
    pub power_source: Option<String>,
    pub battery_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenLockPolicy {
    Immediate,
    DelaySeconds(u32),
    Off,
    Unknown(String),
}

impl ScreenLockPolicy {
    pub fn summary(&self) -> String {
        match self {
            ScreenLockPolicy::Immediate => "immediate (0s)".to_string(),
            ScreenLockPolicy::DelaySeconds(sec) => format!("after {sec}s"),
            ScreenLockPolicy::Off => "off".to_string(),
            ScreenLockPolicy::Unknown(raw) => raw.clone(),
        }
    }

    pub fn json_value(&self) -> String {
        match self {
            ScreenLockPolicy::Immediate => "\"immediate\"".to_string(),
            ScreenLockPolicy::DelaySeconds(sec) => format!("\"delay_{sec}s\""),
            ScreenLockPolicy::Off => "\"off\"".to_string(),
            ScreenLockPolicy::Unknown(raw) => format!("\"{}\"", escape_json(raw)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SystemStatus {
    pub clamshell: ClamshellInfo,
    pub power: PowerInfo,
    pub screen_lock: ScreenLockPolicy,
}

pub fn read_system_status() -> Result<SystemStatus, String> {
    let clamshell = read_clamshell_info()?;
    let power = read_power_info()?;
    let screen_lock = read_screen_lock_policy();
    Ok(SystemStatus {
        clamshell,
        power,
        screen_lock,
    })
}

pub fn read_clamshell_info() -> Result<ClamshellInfo, String> {
    let output = Command::new("/usr/sbin/ioreg")
        .args(["-r", "-k", "AppleClamshellState", "-d", "4"])
        .output()
        .map_err(|e| format!("failed to run ioreg: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ioreg failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_clamshell_output(&stdout)
}

pub fn parse_clamshell_output(stdout: &str) -> Result<ClamshellInfo, String> {
    let mut closed = None;
    let mut causes_sleep = None;

    for line in stdout.lines() {
        if let Some(val) = extract_ioreg_bool(line, "\"AppleClamshellState\"") {
            closed = Some(val);
        } else if let Some(val) = extract_ioreg_bool(line, "\"AppleClamshellCausesSleep\"") {
            causes_sleep = Some(val);
        }
    }

    match closed {
        Some(closed) => Ok(ClamshellInfo {
            closed,
            causes_sleep,
        }),
        None => Err(
            "could not find AppleClamshellState in ioreg output (is this a MacBook?)".to_string(),
        ),
    }
}

fn extract_ioreg_bool(line: &str, key: &str) -> Option<bool> {
    let idx = line.find(key)?;
    let rest = &line[idx + key.len()..];
    let eq_idx = rest.find('=')?;
    let val = rest[eq_idx + 1..].trim();
    match val {
        "Yes" | "true" | "1" => Some(true),
        "No" | "false" | "0" => Some(false),
        _ => None,
    }
}

pub fn read_power_info() -> Result<PowerInfo, String> {
    let pmset_g = run_capture("/usr/bin/pmset", &["-g"])?;
    let pmset_custom = run_capture("/usr/bin/pmset", &["-g", "custom"]).unwrap_or_default();
    let pmset_batt = run_capture("/usr/bin/pmset", &["-g", "batt"]).unwrap_or_default();

    Ok(parse_power_info(&pmset_g, &pmset_custom, &pmset_batt))
}

pub fn parse_power_info(pmset_g: &str, pmset_custom: &str, pmset_batt: &str) -> PowerInfo {
    let mut sleep_disabled = false;
    let mut display_sleep_current = None;
    let mut system_sleep_current = None;

    for line in pmset_g.lines() {
        let trimmed = line.trim();
        if let Some(val) = parse_pmset_kv(trimmed, "SleepDisabled") {
            sleep_disabled = val != 0;
        } else if let Some(val) = parse_pmset_kv(trimmed, "displaysleep") {
            display_sleep_current = Some(val);
        } else if let Some(val) = parse_pmset_kv(trimmed, "sleep") {
            system_sleep_current = Some(val);
        }
    }

    let (display_sleep_battery, display_sleep_ac) = parse_custom_display_sleep(pmset_custom);
    let (power_source, battery_percent) = parse_battery_info(pmset_batt);

    PowerInfo {
        sleep_disabled,
        display_sleep_current,
        display_sleep_ac,
        display_sleep_battery,
        system_sleep_current,
        power_source,
        battery_percent,
    }
}

fn parse_pmset_kv(trimmed_line: &str, key: &str) -> Option<u32> {
    let mut parts = trimmed_line.split_whitespace();
    let first = parts.next()?;
    if first != key {
        return None;
    }
    parts.next()?.parse::<u32>().ok()
}

fn parse_custom_display_sleep(pmset_custom: &str) -> (Option<u32>, Option<u32>) {
    enum Section {
        None,
        Battery,
        Ac,
    }

    let mut section = Section::None;
    let mut batt = None;
    let mut ac = None;

    for line in pmset_custom.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Battery Power:") {
            section = Section::Battery;
            continue;
        }
        if trimmed.starts_with("AC Power:") {
            section = Section::Ac;
            continue;
        }

        if let Some(val) = parse_pmset_kv(trimmed, "displaysleep") {
            match section {
                Section::Battery => batt = Some(val),
                Section::Ac => ac = Some(val),
                Section::None => {}
            }
        }
    }

    (batt, ac)
}

fn parse_battery_info(pmset_batt: &str) -> (Option<String>, Option<u8>) {
    let mut source = None;
    let mut percent = None;

    for line in pmset_batt.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Now drawing from '")
            && let Some(rest) = trimmed.strip_prefix("Now drawing from '")
            && let Some(end) = rest.find('\'')
        {
            source = Some(rest[..end].to_string());
        } else if let Some(pct_idx) = trimmed.find('%') {
            let before = &trimmed[..pct_idx];
            let digits: String = before
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if let Ok(val) = digits.parse::<u8>() {
                percent = Some(val);
            }
        }
    }

    (source, percent)
}

pub fn read_screen_lock_policy() -> ScreenLockPolicy {
    let output = match Command::new("/usr/sbin/sysadminctl")
        .args(["-screenLock", "status"])
        .output()
    {
        Ok(out) => out,
        Err(e) => return ScreenLockPolicy::Unknown(format!("unavailable ({e})")),
    };

    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    parse_screen_lock_output(&combined)
}

pub fn parse_screen_lock_output(output: &str) -> ScreenLockPolicy {
    for line in output.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("screenlock is off") {
            return ScreenLockPolicy::Off;
        }
        if lower.contains("screenlock is immediate") {
            return ScreenLockPolicy::Immediate;
        }
        if let Some(pos) = lower.find("screenlock delay is ") {
            let after = &lower[pos + "screenlock delay is ".len()..];
            if let Some(num_str) = after.split_whitespace().next()
                && let Ok(sec) = num_str.parse::<u32>()
            {
                return if sec == 0 {
                    ScreenLockPolicy::Immediate
                } else {
                    ScreenLockPolicy::DelaySeconds(sec)
                };
            }
        }
    }

    let fallback = output.trim();
    if fallback.is_empty() {
        ScreenLockPolicy::Unknown("unknown".to_string())
    } else {
        ScreenLockPolicy::Unknown(fallback.to_string())
    }
}

pub fn set_disable_sleep(
    scope: PowerScope,
    disable: bool,
    non_interactive: bool,
) -> Result<(), String> {
    let flag = scope.as_pmset_flag();
    let val = if disable { "1" } else { "0" };
    run_pmset_privileged(&[flag, "disablesleep", val], non_interactive)
}

pub fn set_display_sleep(
    scope: PowerScope,
    minutes: u32,
    non_interactive: bool,
) -> Result<(), String> {
    let flag = scope.as_pmset_flag();
    let val = minutes.to_string();
    run_pmset_privileged(&[flag, "displaysleep", &val], non_interactive)
}

pub fn display_sleep_now() -> Result<(), String> {
    let status = Command::new("/usr/bin/pmset")
        .arg("displaysleepnow")
        .status()
        .map_err(|e| format!("failed to run pmset displaysleepnow: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("pmset displaysleepnow exited with {status}"))
    }
}

/// Immediately locks the macOS screen via the built-in login framework's
/// `SACLockScreenImmediate` symbol (no Accessibility permission required).
/// Falls back to `pmset displaysleepnow` if the symbol cannot be loaded.
pub fn lock_screen_now() -> Result<&'static str, String> {
    if try_sac_lock_screen_immediate() {
        return Ok("SACLockScreenImmediate");
    }
    display_sleep_now()?;
    Ok("pmset displaysleepnow (fallback)")
}

const RTLD_LAZY: c_int = 0x1;

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
    fn geteuid() -> u32;
}

fn try_sac_lock_screen_immediate() -> bool {
    let lib_path =
        CString::new("/System/Library/PrivateFrameworks/login.framework/Versions/Current/login")
            .unwrap();
    let sym_name = CString::new("SACLockScreenImmediate").unwrap();

    unsafe {
        let handle = dlopen(lib_path.as_ptr(), RTLD_LAZY);
        if handle.is_null() {
            return false;
        }
        let sym = dlsym(handle, sym_name.as_ptr());
        if sym.is_null() {
            dlclose(handle);
            return false;
        }
        let lock_fn: extern "C" fn() = std::mem::transmute(sym);
        lock_fn();
        dlclose(handle);
        true
    }
}

fn is_root() -> bool {
    unsafe { geteuid() == 0 }
}

fn run_pmset_privileged(args: &[&str], non_interactive: bool) -> Result<(), String> {
    let status = if is_root() {
        Command::new("/usr/bin/pmset")
            .args(args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .map_err(|e| format!("failed to run pmset: {e}"))?
    } else {
        let mut cmd = Command::new("/usr/bin/sudo");
        if non_interactive {
            cmd.arg("-n");
        }
        cmd.arg("/usr/bin/pmset");
        cmd.args(args);
        cmd.stdin(if non_interactive {
            Stdio::null()
        } else {
            Stdio::inherit()
        })
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| format!("failed to run sudo pmset: {e}"))?
    };

    if status.success() {
        Ok(())
    } else if non_interactive && !is_root() {
        Err(format!(
            "pmset {} requires root privileges (sudo -n failed). Run interactively with sudo, or allow passwordless /usr/bin/pmset in /etc/sudoers.d/lidctl.",
            args.join(" ")
        ))
    } else {
        Err(format!(
            "pmset {} failed with status {status}",
            args.join(" ")
        ))
    }
}

fn run_capture(bin: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {bin}: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{bin} failed: {}", stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

pub fn current_local_time_hms() -> String {
    let output = Command::new("/bin/date").arg("+%H:%M:%S").output();
    if let Ok(out) = output
        && out.status.success()
    {
        return String::from_utf8_lossy(&out.stdout).trim().to_string();
    }
    "??:??:??".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_clamshell_closed() {
        let sample = r#"
  |   "AppleClamshellCausesSleep" = No
  |   "AppleClamshellState" = Yes
"#;
        let info = parse_clamshell_output(sample).unwrap();
        assert!(info.closed);
        assert_eq!(info.causes_sleep, Some(false));
    }

    #[test]
    fn test_parse_clamshell_open() {
        let sample = r#"
  |   "AppleClamshellCausesSleep" = Yes
  |   "AppleClamshellState" = No
"#;
        let info = parse_clamshell_output(sample).unwrap();
        assert!(!info.closed);
        assert_eq!(info.causes_sleep, Some(true));
    }

    #[test]
    fn test_parse_power_info() {
        let pmset_g = r#"
System-wide power settings:
 SleepDisabled		1
Currently in use:
 displaysleep         5
 sleep                1 (sleep prevented by powerd)
"#;
        let pmset_custom = r#"
Battery Power:
 displaysleep         3
 sleep                1
AC Power:
 displaysleep         10
 sleep                1
"#;
        let pmset_batt = r#"
Now drawing from 'Battery Power'
 -InternalBattery-0 (id=34472035)	97%; discharging; 9:19 remaining present: true
"#;
        let info = parse_power_info(pmset_g, pmset_custom, pmset_batt);
        assert!(info.sleep_disabled);
        assert_eq!(info.display_sleep_current, Some(5));
        assert_eq!(info.display_sleep_battery, Some(3));
        assert_eq!(info.display_sleep_ac, Some(10));
        assert_eq!(info.system_sleep_current, Some(1));
        assert_eq!(info.power_source.as_deref(), Some("Battery Power"));
        assert_eq!(info.battery_percent, Some(97));
    }

    #[test]
    fn test_parse_screen_lock_policy() {
        assert_eq!(
            parse_screen_lock_output("2026-11-28 sysadminctl[1:2] screenLock delay is 900 seconds"),
            ScreenLockPolicy::DelaySeconds(900)
        );
        assert_eq!(
            parse_screen_lock_output("2026-11-28 sysadminctl[1:2] screenLock is immediate"),
            ScreenLockPolicy::Immediate
        );
        assert_eq!(
            parse_screen_lock_output("2026-11-28 sysadminctl[1:2] screenLock is off"),
            ScreenLockPolicy::Off
        );
    }
}
