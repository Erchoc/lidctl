mod macos;

use macos::{PowerScope, ScreenLockPolicy, SystemStatus, escape_json};
use std::env;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_DISPLAY_SLEEP_MINUTES: u32 = 5;

fn main() -> ExitCode {
    if !cfg!(target_os = "macos") {
        eprintln!("error: lidctl only supports macOS");
        return ExitCode::from(1);
    }

    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    if args.is_empty() {
        return cmd_status(&[]);
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        "-V" | "--version" | "version" => {
            println!("lidctl {VERSION}");
            Ok(ExitCode::SUCCESS)
        }
        "status" | "st" => cmd_status(&args[1..]),
        "state" | "lid" | "is-closed" => cmd_state(&args[1..]),
        "sleep" => cmd_sleep(&args[1..]),
        "keep-awake" | "awake" => cmd_keep_awake(&args[1..]),
        "restore" | "normal" => cmd_restore(&args[1..]),
        "lock" => cmd_lock(&args[1..]),
        "watch" => cmd_watch(&args[1..]),
        other => Err(format!(
            "unknown command '{other}'. Run 'lidctl --help' for usage."
        )),
    }
}

fn cmd_status(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" | "-j" => json = true,
            "-h" | "--help" => {
                println!("Usage: lidctl status [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("unknown option for status: {other}")),
        }
    }

    let status = macos::read_system_status()?;
    if json {
        print_status_json(&status);
    } else {
        print_status_human(&status);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_state(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut quiet = false;
    for arg in args {
        match arg.as_str() {
            "--json" | "-j" => json = true,
            "--quiet" | "-q" => quiet = true,
            "-h" | "--help" => {
                println!(
                    "Usage: lidctl state [--json] [--quiet]\n\nExit codes:\n  0  Lid is closed\n  1  Lid is open\n  2  Error"
                );
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("unknown option for state: {other}")),
        }
    }

    let info = macos::read_clamshell_info()?;
    if !quiet {
        if json {
            let causes = match info.causes_sleep {
                Some(v) => v.to_string(),
                None => "null".to_string(),
            };
            println!(
                "{{\"closed\":{},\"state\":\"{}\",\"causes_sleep\":{}}}",
                info.closed,
                if info.closed { "closed" } else { "open" },
                causes
            );
        } else {
            println!("{}", if info.closed { "closed" } else { "open" });
        }
    }

    if info.closed {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

fn env_non_interactive() -> bool {
    matches!(
        env::var("LIDCTL_NON_INTERACTIVE").ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes" | "YES")
    )
}

fn cmd_sleep(args: &[String]) -> Result<ExitCode, String> {
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        println!(
            "Usage: lidctl sleep <on|off|status> [--scope all|ac|battery] [--non-interactive] [--json]\n\n  on      Restore normal sleep when lid is closed (pmset disablesleep 0)\n  off     Keep running when lid is closed (pmset disablesleep 1)\n  status  Show current clamshell sleep setting"
        );
        return Ok(ExitCode::SUCCESS);
    }

    let action = args[0].as_str();
    let mut scope = PowerScope::All;
    let mut non_interactive = env_non_interactive();
    let mut json = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--scope" | "-s" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or("--scope requires a value (all|ac|battery)")?;
                scope = PowerScope::parse(val)?;
            }
            "--ac" => scope = PowerScope::Ac,
            "--battery" => scope = PowerScope::Battery,
            "--all" => scope = PowerScope::All,
            "--non-interactive" | "-n" => non_interactive = true,
            "--json" | "-j" => json = true,
            other => return Err(format!("unknown option for sleep: {other}")),
        }
        i += 1;
    }

    match action {
        "status" => {
            let power = macos::read_power_info()?;
            if json {
                println!(
                    "{{\"sleep_disabled\":{},\"clamshell_sleep\":\"{}\"}}",
                    power.sleep_disabled,
                    if power.sleep_disabled { "off" } else { "on" }
                );
            } else if power.sleep_disabled {
                println!("off (SleepDisabled = 1, lid close keeps Mac awake)");
            } else {
                println!("on (SleepDisabled = 0, lid close sleeps normally)");
            }
        }
        "off" | "disable" => {
            macos::set_disable_sleep(scope, true, non_interactive)?;
            println!(
                "Clamshell sleep disabled (scope: {}, SleepDisabled = 1).",
                scope.as_str()
            );
            println!("Tip: run 'lidctl restore' when done so your Mac does not overheat in a bag.");
        }
        "on" | "enable" => {
            macos::set_disable_sleep(scope, false, non_interactive)?;
            println!(
                "Clamshell sleep restored (scope: {}, SleepDisabled = 0).",
                scope.as_str()
            );
        }
        other => {
            return Err(format!(
                "invalid sleep action '{other}': expected 'on', 'off', or 'status'"
            ));
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn cmd_keep_awake(args: &[String]) -> Result<ExitCode, String> {
    let mut scope = PowerScope::All;
    let mut display_sleep: Option<u32> = None;
    let mut lock_now = false;
    let mut non_interactive = env_non_interactive();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: lidctl keep-awake [--display-sleep <MIN>] [--scope all|ac|battery] [--lock-now] [--non-interactive]\n\nDisables system sleep on lid close while keeping automatic display sleep enabled.\nIf --display-sleep is omitted and current displaysleep is 0, sets it to {DEFAULT_DISPLAY_SLEEP_MINUTES} minutes."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--display-sleep" | "-d" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or("--display-sleep requires a number of minutes (>= 1)")?;
                let mins: u32 = val
                    .parse()
                    .map_err(|_| format!("invalid minutes '{val}' for --display-sleep"))?;
                if mins == 0 {
                    return Err(
                        "--display-sleep must be >= 1 minute so the display can still auto-sleep/lock"
                            .to_string(),
                    );
                }
                display_sleep = Some(mins);
            }
            "--scope" | "-s" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or("--scope requires a value (all|ac|battery)")?;
                scope = PowerScope::parse(val)?;
            }
            "--ac" => scope = PowerScope::Ac,
            "--battery" => scope = PowerScope::Battery,
            "--all" => scope = PowerScope::All,
            "--lock-now" | "-l" => lock_now = true,
            "--non-interactive" | "-n" => non_interactive = true,
            other => return Err(format!("unknown option for keep-awake: {other}")),
        }
        i += 1;
    }

    let before = macos::read_power_info()?;
    macos::set_disable_sleep(scope, true, non_interactive)?;

    let target_display_sleep = match display_sleep {
        Some(m) => Some(m),
        None => {
            if before.display_sleep_current.unwrap_or(0) == 0 {
                Some(DEFAULT_DISPLAY_SLEEP_MINUTES)
            } else {
                None
            }
        }
    };

    if let Some(mins) = target_display_sleep {
        macos::set_display_sleep(scope, mins, non_interactive)?;
    }

    let after = macos::read_system_status()?;
    println!("Keep-awake mode enabled (scope: {}):", scope.as_str());
    println!("  Clamshell Sleep : disabled (SleepDisabled = 1)");
    println!(
        "  Display Sleep   : {}",
        format_minutes(after.power.display_sleep_current)
    );
    println!("  Screen Lock     : {}", after.screen_lock.summary());

    match after.screen_lock {
        ScreenLockPolicy::Off => {
            println!("\nNote: macOS screen lock after display sleep is currently OFF.");
            println!(
                "  - Enable it in System Settings -> Lock Screen -> 'Require password after screen saver begins or display is turned off'."
            );
            println!(
                "  - Or run 'lidctl watch' to lock the screen immediately whenever you close the lid."
            );
        }
        ScreenLockPolicy::DelaySeconds(sec) if sec > 5 => {
            println!("\nTip: macOS currently waits {sec}s after display sleep before locking.");
            println!(
                "  For instant lock when closing the lid, run 'lidctl watch' (or set Lock Screen delay to Immediately)."
            );
        }
        _ => {}
    }

    if lock_now {
        let method = macos::lock_screen_now()?;
        let _ = macos::display_sleep_now();
        println!("Screen locked immediately ({method}).");
    }

    Ok(ExitCode::SUCCESS)
}

fn cmd_restore(args: &[String]) -> Result<ExitCode, String> {
    let mut scope = PowerScope::All;
    let mut display_sleep: Option<u32> = None;
    let mut non_interactive = env_non_interactive();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: lidctl restore [--display-sleep <MIN>] [--scope all|ac|battery] [--non-interactive]\n\nRestores normal lid-close sleep behavior (pmset disablesleep 0)."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--display-sleep" | "-d" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or("--display-sleep requires a number of minutes")?;
                let mins: u32 = val
                    .parse()
                    .map_err(|_| format!("invalid minutes '{val}' for --display-sleep"))?;
                display_sleep = Some(mins);
            }
            "--scope" | "-s" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or("--scope requires a value (all|ac|battery)")?;
                scope = PowerScope::parse(val)?;
            }
            "--ac" => scope = PowerScope::Ac,
            "--battery" => scope = PowerScope::Battery,
            "--all" => scope = PowerScope::All,
            "--non-interactive" | "-n" => non_interactive = true,
            other => return Err(format!("unknown option for restore: {other}")),
        }
        i += 1;
    }

    macos::set_disable_sleep(scope, false, non_interactive)?;
    if let Some(mins) = display_sleep {
        macos::set_display_sleep(scope, mins, non_interactive)?;
    }

    println!(
        "Normal sleep behavior restored (scope: {}, SleepDisabled = 0).",
        scope.as_str()
    );
    Ok(ExitCode::SUCCESS)
}

fn cmd_lock(args: &[String]) -> Result<ExitCode, String> {
    let mut also_display_sleep = false;

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: lidctl lock [--display-sleep]\n\nLocks the screen immediately. With --display-sleep, also turns off the display."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--display-sleep" | "-d" => also_display_sleep = true,
            other => return Err(format!("unknown option for lock: {other}")),
        }
    }

    let method = macos::lock_screen_now()?;
    if also_display_sleep {
        macos::display_sleep_now()?;
    }
    println!("Screen locked ({method}).");
    Ok(ExitCode::SUCCESS)
}

fn cmd_watch(args: &[String]) -> Result<ExitCode, String> {
    let mut interval_ms: u64 = 1000;
    let mut lock_on_close = true;
    let mut display_sleep_on_close = true;
    let mut on_close_cmd: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!(
                    "Usage: lidctl watch [--interval <MS>] [--no-lock] [--no-display-sleep] [--on-close <CMD>]\n\nMonitors lid state changes. By default, closing the lid immediately locks the\nscreen and puts the display to sleep while the Mac keeps running."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--interval" | "-i" => {
                i += 1;
                let val = args.get(i).ok_or("--interval requires milliseconds")?;
                interval_ms = val
                    .parse()
                    .map_err(|_| format!("invalid interval '{val}'"))?;
                if interval_ms < 100 {
                    return Err("--interval must be at least 100 ms".to_string());
                }
            }
            "--no-lock" => lock_on_close = false,
            "--no-display-sleep" => display_sleep_on_close = false,
            "--on-close" => {
                i += 1;
                let val = args.get(i).ok_or("--on-close requires a shell command")?;
                on_close_cmd = Some(val.clone());
            }
            other => return Err(format!("unknown option for watch: {other}")),
        }
        i += 1;
    }

    let mut last_closed = macos::read_clamshell_info()?.closed;
    println!(
        "[{}] Watching lid state (current: {}, interval: {}ms, lock-on-close: {}, display-sleep: {}). Press Ctrl-C to stop.",
        macos::current_local_time_hms(),
        if last_closed { "closed" } else { "open" },
        interval_ms,
        lock_on_close,
        display_sleep_on_close
    );

    loop {
        thread::sleep(Duration::from_millis(interval_ms));
        match macos::read_clamshell_info() {
            Ok(info) => {
                if info.closed != last_closed {
                    let ts = macos::current_local_time_hms();
                    if info.closed {
                        println!("[{ts}] Lid CLOSED");
                        if lock_on_close {
                            match macos::lock_screen_now() {
                                Ok(method) => println!("[{ts}]   -> Locked screen ({method})"),
                                Err(e) => eprintln!("[{ts}]   -> Lock failed: {e}"),
                            }
                        }
                        if display_sleep_on_close {
                            if let Err(e) = macos::display_sleep_now() {
                                eprintln!("[{ts}]   -> Display sleep failed: {e}");
                            } else {
                                println!("[{ts}]   -> Display put to sleep");
                            }
                        }
                        if let Some(ref cmd) = on_close_cmd {
                            match Command::new("/bin/sh").args(["-c", cmd]).status() {
                                Ok(st) => println!("[{ts}]   -> Ran on-close command ({st})"),
                                Err(e) => eprintln!("[{ts}]   -> on-close command failed: {e}"),
                            }
                        }
                    } else {
                        println!("[{ts}] Lid OPENED");
                    }
                    last_closed = info.closed;
                }
            }
            Err(e) => {
                eprintln!("[{}] Read error: {e}", macos::current_local_time_hms());
            }
        }
    }
}

fn print_status_human(s: &SystemStatus) {
    let lid_str = if s.clamshell.closed { "closed" } else { "open" };
    let sleep_str = if s.power.sleep_disabled {
        "disabled (keep-awake on lid close)"
    } else {
        "enabled (normal sleep on lid close)"
    };
    let power_str = match (&s.power.power_source, s.power.battery_percent) {
        (Some(src), Some(pct)) => format!("{src} ({pct}%)"),
        (Some(src), None) => src.clone(),
        (None, Some(pct)) => format!("{pct}%"),
        (None, None) => "unknown".to_string(),
    };

    println!("Lid State        : {lid_str}");
    println!("Clamshell Sleep  : {sleep_str}");
    println!("Power Source     : {power_str}");
    println!(
        "Display Sleep    : {} (AC: {}, Battery: {})",
        format_minutes(s.power.display_sleep_current),
        format_minutes(s.power.display_sleep_ac),
        format_minutes(s.power.display_sleep_battery)
    );
    println!("Screen Lock      : {}", s.screen_lock.summary());
}

fn print_status_json(s: &SystemStatus) {
    let source = match &s.power.power_source {
        Some(v) => format!("\"{}\"", escape_json(v)),
        None => "null".to_string(),
    };
    let batt = match s.power.battery_percent {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    };
    let ds_cur = opt_u32_json(s.power.display_sleep_current);
    let ds_ac = opt_u32_json(s.power.display_sleep_ac);
    let ds_batt = opt_u32_json(s.power.display_sleep_battery);
    let causes = match s.clamshell.causes_sleep {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    };

    println!(
        "{{\"lid_closed\":{},\"lid_state\":\"{}\",\"clamshell_causes_sleep\":{},\"sleep_disabled\":{},\"power_source\":{},\"battery_percent\":{},\"display_sleep_minutes\":{{\"current\":{},\"ac\":{},\"battery\":{}}},\"screen_lock\":{}}}",
        s.clamshell.closed,
        if s.clamshell.closed { "closed" } else { "open" },
        causes,
        s.power.sleep_disabled,
        source,
        batt,
        ds_cur,
        ds_ac,
        ds_batt,
        s.screen_lock.json_value()
    );
}

fn opt_u32_json(v: Option<u32>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    }
}

fn format_minutes(mins: Option<u32>) -> String {
    match mins {
        Some(0) => "never".to_string(),
        Some(1) => "1 min".to_string(),
        Some(n) => format!("{n} mins"),
        None => "unknown".to_string(),
    }
}

fn print_help() {
    println!(
        "\
lidctl {VERSION} - Zero-dependency macOS lid & clamshell sleep controller

USAGE:
    lidctl [COMMAND] [OPTIONS]

COMMANDS:
    status [--json]                     Show lid state, sleep mode, display sleep & lock policy (default)
    state [--json] [--quiet]            Check lid state (exit 0 if closed, 1 if open)
    sleep <on|off|status> [OPTIONS]     View or toggle clamshell sleep (pmset disablesleep)
    keep-awake [OPTIONS]                Keep Mac awake on lid close while keeping display auto-sleep/lock
    restore [OPTIONS]                   Restore normal sleep on lid close (pmset disablesleep 0)
    lock [--display-sleep]              Lock the screen immediately (optional: turn off display)
    watch [OPTIONS]                     Watch lid events and auto-lock + sleep display when closed

COMMON OPTIONS:
    --scope <all|ac|battery>            Power scope for pmset changes (default: all)
    --display-sleep, -d <MIN>           Set display auto-sleep timeout in minutes
    --non-interactive, -n               Fail fast if sudo requires a password (or set LIDCTL_NON_INTERACTIVE=1)
    --json, -j                          Output JSON (status / state / sleep status)
    -h, --help                          Print help
    -V, --version                       Print version

EXAMPLES:
    lidctl                              Show full lid & power status
    lidctl state                        Print 'closed' or 'open' (exit 0 if closed)
    lidctl keep-awake -d 5              Keep awake when lid closed, auto-sleep display after 5m
    lidctl watch                        Auto-lock & turn off display the moment lid closes
    lidctl restore                      Restore normal sleep behavior"
    );
}
