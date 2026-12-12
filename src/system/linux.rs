//! Linux backend: volume via `wpctl` (PipeWire), WiFi via `nmcli`, Bluetooth via
//! `bluetoothctl`/`rfkill`. All commands go through [`run_capped`].

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{
    run_capped, AudioOutput, BackendCaps, BluetoothInfo, BtDevice, ControlIntent, SystemControl, SystemMonitor,
    NetInfo, SystemReadout, VolumeInfo, Want, WifiInfo,
};

/// argv for `wpctl set-volume` (level 0..=100 → 0.00..=1.00).
pub fn set_volume_argv(level: u8) -> Vec<String> {
    let frac = level.min(100) as f32 / 100.0;
    vec![
        "set-volume".into(),
        "@DEFAULT_AUDIO_SINK@".into(),
        format!("{:.2}", frac),
    ]
}
/// argv for `nmcli radio wifi on|off`.
pub fn wifi_radio_argv(on: bool) -> Vec<String> {
    vec![
        "radio".into(),
        "wifi".into(),
        if on { "on".into() } else { "off".into() },
    ]
}
/// argv for `nmcli dev wifi connect <ssid>` (known network).
pub fn wifi_connect_argv(ssid: &str) -> Vec<String> {
    vec!["dev".into(), "wifi".into(), "connect".into(), ssid.into()]
}

/// A tool looked up on `$PATH`: once found it stays; while missing, a lookup
/// (no process) on each call, so a tool installed after start (the volume
/// popover's "Install sound support", NetworkManager or BlueZ added later) is
/// picked up without a restart.
struct Tool {
    name: &'static str,
    found: std::sync::atomic::AtomicBool,
}

impl Tool {
    fn new(name: &'static str) -> Self {
        Self { name, found: crate::paths::on_path(name).into() }
    }
    fn present(&self) -> bool {
        self.present_with(crate::paths::on_path)
    }
    fn present_with(&self, look: impl Fn(&str) -> bool) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        if !self.found.load(Relaxed) && look(self.name) {
            self.found.store(true, Relaxed);
        }
        self.found.load(Relaxed)
    }
}

pub struct LinuxBackend {
    wpctl: Tool,
    nmcli: Tool,
    bluetoothctl: Tool,
}

/// How long a WiFi reading is kept while the link looks unchanged.
const WIFI_EVERY: Duration = Duration::from_secs(60);
/// How long after a WiFi action every poll reads again (connecting takes a while).
const WIFI_SETTLE: Duration = Duration::from_secs(30);

/// The last `nmcli` WiFi reading. `nmcli` costs far more than looking at the kernel's link
/// state, so it runs when that changes, after a WiFi action, and otherwise once a minute.
/// One for the process: the poller reads through its own backend, the tray acts through another.
static WIFI: WifiCache = WifiCache(Mutex::new(WifiState { seen: None, settle_until: None }));

#[derive(Default)]
struct WifiCache(Mutex<WifiState>);

#[derive(Default)]
struct WifiState {
    seen: Option<(String, Instant, Option<WifiInfo>)>,
    settle_until: Option<Instant>,
}

impl WifiCache {
    fn read(&self, signature: String, now: Instant, run: impl FnOnce() -> Option<WifiInfo>) -> Option<WifiInfo> {
        let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let settling = st.settle_until.is_some_and(|t| now < t);
        if let Some((sig, at, info)) = &st.seen {
            if !settling && *sig == signature && now.duration_since(*at) < WIFI_EVERY && info.is_some() {
                return info.clone();
            }
        }
        let info = run();
        st.seen = Some((signature, now, info.clone()));
        info
    }
    fn forget(&self) {
        let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        st.settle_until = Some(Instant::now() + WIFI_SETTLE);
    }
}

/// What the kernel says about the links, read without starting a process: interface state,
/// rfkill switches, the default route and the WiFi signal in the four steps the bar shows.
fn link_signature() -> String {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default();
    let mut parts = Vec::new();
    for dir in ["/sys/class/net", "/sys/class/rfkill"] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let mut line = e.file_name().to_string_lossy().into_owned();
            for f in ["operstate", "carrier", "soft", "hard"] {
                line.push(' ');
                line.push_str(read(e.path().join(f)).trim());
            }
            parts.push(line);
        }
    }
    parts.sort();
    parts.push(wifi_steps(&read("/proc/net/wireless".into())));
    parts.push(read("/proc/net/route".into()).lines().skip(1).filter_map(|l| {
        let mut f = l.split_whitespace();
        let (iface, dest, gw) = (f.next()?, f.next()?, f.next()?);
        (dest == "00000000").then(|| format!("{iface} {gw}"))
    }).collect::<Vec<_>>().join(";"));
    parts.join("\n")
}

/// `/proc/net/wireless` link quality (out of 70) per interface, in steps of a quarter.
fn wifi_steps(text: &str) -> String {
    text.lines()
        .filter_map(|l| {
            let (iface, rest) = l.split_once(':')?;
            let quality: f32 = rest.split_whitespace().nth(1)?.trim_end_matches('.').parse().ok()?;
            Some(format!("{} {}", iface.trim(), (quality / 17.5) as u8))
        })
        .collect::<Vec<_>>()
        .join(";")
}

impl LinuxBackend {
    pub fn new() -> Self {
        Self { wpctl: Tool::new("wpctl"), nmcli: Tool::new("nmcli"), bluetoothctl: Tool::new("bluetoothctl") }
    }
    fn wpctl(&self) -> bool {
        self.wpctl.present()
    }
    fn has_nmcli(&self) -> bool {
        self.nmcli.present()
    }
    fn has_bt(&self) -> bool {
        self.bluetoothctl.present()
    }
}

impl Default for LinuxBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMonitor for LinuxBackend {
    fn read_parts(&self, want: Want) -> SystemReadout {
        SystemReadout {
            volume: if want.volume && self.wpctl() { read_volume() } else { VolumeInfo::default() },
            wifi: if want.net && self.has_nmcli() { WIFI.read(link_signature(), Instant::now(), read_wifi) } else { None },
            net: if want.net { read_net() } else { None },
            known_networks: if want.known && self.has_nmcli() { read_known() } else { Vec::new() },
            bluetooth: if want.bluetooth && self.has_bt() { read_bt() } else { BluetoothInfo::default() },
        }
    }
    fn caps(&self) -> BackendCaps {
        BackendCaps {
            volume: self.wpctl(),
            wifi: self.has_nmcli(),
            bluetooth: self.has_bt(),
        }
    }
}

impl SystemControl for LinuxBackend {
    fn apply(&self, intent: &ControlIntent) {
        if matches!(intent, ControlIntent::VolumeSet(_) | ControlIntent::VolumeUp | ControlIntent::VolumeDown | ControlIntent::ToggleMute) {
            crate::poller::volume_touched();
        }
        if matches!(intent, ControlIntent::WifiSetEnabled(_) | ControlIntent::WifiConnectKnown(_)) {
            WIFI.forget();
        }
        let wp = |a: &[String]| {
            run_capped("wpctl", &a.iter().map(String::as_str).collect::<Vec<_>>(), 2);
        };
        let nm = |a: &[String]| {
            run_capped("nmcli", &a.iter().map(String::as_str).collect::<Vec<_>>(), 5);
        };
        match intent {
            ControlIntent::VolumeSet(l) => wp(&set_volume_argv(*l)),
            ControlIntent::VolumeUp => {
                let v = read_volume();
                wp(&set_volume_argv(v.level.saturating_add(5)));
            }
            ControlIntent::VolumeDown => {
                let v = read_volume();
                wp(&set_volume_argv(v.level.saturating_sub(5)));
            }
            ControlIntent::BrightnessSet(p) => {
                crate::brightness::set_pct(*p);
                crate::poller::brightness_touched();
            }
            ControlIntent::BrightnessUp | ControlIntent::BrightnessDown => {
                if let Some(p) = crate::brightness::read_pct() {
                    crate::brightness::set_pct(crate::brightness::step(p, *intent == ControlIntent::BrightnessUp));
                    crate::poller::brightness_touched();
                }
            }
            ControlIntent::ToggleMute => {
                run_capped("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"], 2);
            }
            ControlIntent::SetOutput(id) => {
                crate::dbg_log(&format!("sound: wpctl set-default {id}"));
                run_capped("wpctl", &["set-default", &id.to_string()], 2);
            }
            ControlIntent::WifiSetEnabled(on) => nm(&wifi_radio_argv(*on)),
            ControlIntent::WifiConnectKnown(ssid) => nm(&wifi_connect_argv(ssid)),
            ControlIntent::BtSetEnabled(on) => {
                run_capped("bluetoothctl", &["power", if *on { "on" } else { "off" }], 3);
            }
            ControlIntent::BtConnect { addr, connect } => {
                run_capped(
                    "bluetoothctl",
                    &[if *connect { "connect" } else { "disconnect" }, addr],
                    5,
                );
            }
            // UI-only intents (calendar nav, notifications) are handled by the
            // session's tray state, never the OS backend.
            _ => {}
        }
    }
}

/// Audio outputs from `wpctl status` (empty if wpctl is missing or fails).
pub fn read_outputs() -> Vec<AudioOutput> {
    run_capped("wpctl", &["status"], 2).map(|t| parse_wpctl_sinks(&t)).unwrap_or_default()
}

/// Parse the `Sinks:` list of the `Audio` section of `wpctl status`. A row is
/// `│  *   60. Speaker   [vol: 0.46]`: `*` marks the default, then the id, the
/// name, and a bracketed volume. The list ends at the next `├─` / `└─` heading.
/// A device-name prefix shared by every output is cut so rows stay short.
pub fn parse_wpctl_sinks(text: &str) -> Vec<AudioOutput> {
    let mut out = Vec::new();
    let mut in_audio = false;
    let mut in_sinks = false;
    for line in text.lines() {
        // Top-level sections (Audio, Video, Settings) start in column 0.
        if !line.starts_with(' ') && !line.is_empty() {
            in_audio = line.trim() == "Audio";
            in_sinks = false;
            continue;
        }
        if !in_audio {
            continue;
        }
        if line.contains('├') || line.contains('└') {
            in_sinks = line.contains("Sinks:");
            continue;
        }
        if !in_sinks {
            continue;
        }
        let body = line.trim_start_matches([' ', '│']);
        let default = body.starts_with('*');
        let body = body.trim_start_matches('*').trim_start();
        let Some((id, rest)) = body.split_once(". ") else { continue };
        let Ok(id) = id.trim().parse::<u32>() else { continue };
        let name = rest.split(" [vol:").next().unwrap_or(rest).trim().to_string();
        out.push(AudioOutput { id, name, default });
    }
    strip_common_prefix(&mut out);
    out
}

/// Remove the leading words every output name shares (the sound card name),
/// keeping at least one word of each.
fn strip_common_prefix(outs: &mut [AudioOutput]) {
    if outs.len() < 2 {
        return;
    }
    let words: Vec<Vec<&str>> = outs.iter().map(|o| o.name.split(' ').collect()).collect();
    let min = words.iter().map(|w| w.len()).min().unwrap_or(0);
    let mut n = 0;
    while n + 1 < min && words.iter().all(|w| w[n] == words[0][n]) {
        n += 1;
    }
    if n == 0 {
        return;
    }
    let names: Vec<String> = words.iter().map(|w| w[n..].join(" ")).collect();
    for (o, name) in outs.iter_mut().zip(names) {
        o.name = name;
    }
}

fn read_volume() -> VolumeInfo {
    let out = run_capped("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"], 2).unwrap_or_default();
    let muted = out.contains("MUTED");
    let level = out
        .split_whitespace()
        .nth(1)
        .and_then(|f| f.parse::<f32>().ok())
        .map(|f| (f * 100.0).round() as u8)
        .unwrap_or(0);
    VolumeInfo { level: level.min(100), muted }
}

fn read_wifi() -> Option<WifiInfo> {
    let out = run_capped("nmcli", &["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"], 3)?;
    for line in out.lines() {
        let mut f = line.split(':');
        if f.next() == Some("yes") {
            let ssid = f.next().unwrap_or("").to_string();
            let sig: u8 = f.next().unwrap_or("0").parse().unwrap_or(0);
            return Some(WifiInfo { ssid, signal: (sig / 25).min(4), enabled: true });
        }
    }
    Some(WifiInfo { ssid: String::new(), signal: 0, enabled: true })
}

/// The default-route interface and its source IP; WiFi if the interface has a
/// `wireless` directory in sysfs. Read in process (`/proc/net/route` and a connected UDP
/// socket, nothing is sent): this runs every few seconds while the network segment is shown,
/// and `ip route get` was a fork and exec each time. `ip` is used only when `/proc/net/route`
/// cannot be read at all.
fn read_net() -> Option<NetInfo> {
    let (iface, ip) = match std::fs::read_to_string("/proc/net/route") {
        Ok(text) => (super::default_iface_from_proc_route(&text)?, super::source_ip_toward("1.1.1.1:80")?),
        Err(_) => {
            let out = run_capped("ip", &["-4", "route", "get", "1.1.1.1"], 2)?;
            super::parse_ip_route_get(&out)?
        }
    };
    let wifi = std::path::Path::new("/sys/class/net").join(&iface).join("wireless").exists();
    Some(NetInfo { iface, ip, wifi })
}

fn read_known() -> Vec<String> {
    run_capped("nmcli", &["-t", "-f", "NAME", "connection", "show"], 3)
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn read_bt() -> BluetoothInfo {
    let enabled = run_capped("bluetoothctl", &["show"], 2)
        .map(|s| s.contains("Powered: yes"))
        .unwrap_or(false);
    let devices = run_capped("bluetoothctl", &["devices"], 3)
        .map(|s| {
            s.lines()
                .filter_map(|l| {
                    let mut p = l.splitn(3, ' ');
                    if p.next() != Some("Device") {
                        return None;
                    }
                    let addr = p.next()?.to_string();
                    let name = p.next().unwrap_or("").to_string();
                    Some(BtDevice { name, addr, connected: false })
                })
                .collect()
        })
        .unwrap_or_default();
    BluetoothInfo { enabled, devices }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_tool_installed_later_is_picked_up_and_stays_found() {
        let t = Tool { name: "nmcli", found: false.into() };
        assert!(!t.present_with(|_| false));
        assert!(t.present_with(|n| n == "nmcli"), "found on the next look");
        assert!(t.present_with(|_| false), "once found it stays, no further lookups");
    }

    use super::*;

    /// Trimmed `wpctl status` from a laptop with three HDMI outputs.
    const STATUS: &str = "PipeWire 'pipewire-0' [1.4.2, user@host, cookie:1]
 └─ Clients:
        33. WirePlumber                         [1.4.2, user@host, pid:2027]

Audio
 ├─ Devices:
 │      49. Raptor Lake-P/U/H cAVS              [alsa]
 │  
 ├─ Sinks:
 │      56. Raptor Lake-P/U/H cAVS HDMI / DisplayPort 3 Output [vol: 1.00]
 │      59. Raptor Lake-P/U/H cAVS Headphones   [vol: 1.00]
 │  *   60. Raptor Lake-P/U/H cAVS Speaker      [vol: 0.46]
 │  
 ├─ Sources:
 │  *   62. Raptor Lake-P/U/H cAVS SoundWire microphones [vol: 1.00 MUTED]
 │  
 └─ Streams:

Video
 ├─ Sinks:
 │      90. Not audio                           [vol: 1.00]
";

    #[test]
    fn parses_audio_sinks_only_with_default_and_short_names() {
        let outs = parse_wpctl_sinks(STATUS);
        let got: Vec<(u32, &str, bool)> = outs.iter().map(|o| (o.id, o.name.as_str(), o.default)).collect();
        assert_eq!(got, vec![
            (56, "HDMI / DisplayPort 3 Output", false),
            (59, "Headphones", false),
            (60, "Speaker", true),
        ]);
    }

    #[test]
    fn a_single_output_keeps_its_full_name() {
        let one = "Audio\n ├─ Sinks:\n │  *   47. Built-in Audio Analog Stereo [vol: 0.40]\n ├─ Sources:\n";
        assert_eq!(parse_wpctl_sinks(one)[0].name, "Built-in Audio Analog Stereo");
        assert!(parse_wpctl_sinks("").is_empty());
    }
}

#[cfg(test)]
mod wifi_cache_tests {
    use super::*;

    #[test]
    fn nmcli_runs_only_on_a_change_an_action_or_once_a_minute() {
        let cache = WifiCache::default();
        let runs = std::cell::Cell::new(0);
        let read = |sig: &str, at: Instant| {
            cache.read(sig.into(), at, || {
                runs.set(runs.get() + 1);
                Some(WifiInfo { ssid: "x".into(), signal: 3, enabled: true })
            })
        };
        let t = Instant::now();
        read("a", t);
        read("a", t + Duration::from_secs(10));
        assert_eq!(runs.get(), 1, "unchanged link: kept");
        read("b", t + Duration::from_secs(20));
        assert_eq!(runs.get(), 2, "link changed");
        read("b", t + Duration::from_secs(90));
        assert_eq!(runs.get(), 3, "a minute old");
        cache.forget();
        read("b", Instant::now());
        read("b", Instant::now());
        assert_eq!(runs.get(), 5, "settling after a WiFi action");
    }

    #[test]
    fn signal_is_compared_in_the_steps_the_bar_shows() {
        let line = |q: u8| format!("Inter-| sta\n face | tus\nwlp2s0: 0000   {q}.  -31.  -256 0 0 0\n");
        assert_eq!(wifi_steps(&line(60)), wifi_steps(&line(68)));
        assert_ne!(wifi_steps(&line(60)), wifi_steps(&line(30)));
        assert_eq!(wifi_steps("Inter-| sta\n face | tus\n"), "");
    }
}
