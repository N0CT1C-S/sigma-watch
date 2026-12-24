
use std::sync::{Mutex, OnceLock};

fn chart_state() -> &'static Mutex<std::collections::HashMap<String, usize>> {
    static COUNTS: OnceLock<Mutex<std::collections::HashMap<String, usize>>> = OnceLock::new();
    COUNTS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn print_banner() {
    println!("\x1b[36m");
    println!("  ███████");
    println!("   ▀██");
    println!("    ▀██    SIGMA-WATCH");
    println!("   ▄██     realtime log monitor");
    println!("  ███████\x1b[0m\n");
}

fn print_chart(title: &str) {
    let mut map = chart_state().lock().unwrap();
    *map.entry(title.to_string()).or_insert(0) += 1;
    let max_val = *map.values().max().unwrap_or(&1);
    let mut items: Vec<(&String, &usize)> = map.iter().collect();
    items.sort_by(|a, b| b.1.cmp(a.1));
    println!("  Ringkasan Serangan:");
    for (name, count) in items {
        let len = ((*count as f64 / max_val as f64) * 16.0).round() as usize;
        let bar_len = len.max(1);
        let filled = "█".repeat(bar_len);
        let empty = "░".repeat(16usize.saturating_sub(bar_len));
        println!("    {: <26} \x1b[31m{}\x1b[90m{}\x1b[0m {}", name, filled, empty, count);
    }
}

use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Config {
    cooldown_secs: u64,
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    level: String,
    pattern: String,
    title: String,
    reason: String,
    fixes: Vec<String>,
}

fn load_config(path: &str) -> Config {
    let target = if std::path::Path::new(path).exists() {
        std::path::PathBuf::from(path)
    } else if let Ok(home) = std::env::var("HOME") {
        std::path::PathBuf::from(home).join(".config/sigma-watch/rules.toml")
    } else {
        std::path::PathBuf::from(path)
    };
    let raw = fs::read_to_string(&target).expect("gagal baca rules.toml");
    toml::from_str(&raw).expect("format rules.toml salah")
}

fn print_alert(rule: &Rule, line: &str) {
    println!("\n[{}] {}", rule.level, rule.title);
    println!("  Log     : {}", line.trim());
    println!("  Bahaya  : {}", rule.reason);
    println!("  Solusi  :");
    for (i, fix) in rule.fixes.iter().enumerate() {
        println!("    {}. {}", i + 1, fix);
    }
    print_chart(&rule.title);
}

fn main() {
    let cli_args: Vec<String> = std::env::args().collect();
    let log_path = if let Some(arg) = cli_args.get(1) {
        arg.clone()
    } else if std::path::Path::new("test.log").exists() {
        "test.log".to_string()
    } else {
        print_banner();
        println!("Cara pakai: sw <path-file-log>");
        println!("Contoh    : sw /home/sigma/Documents/sigma-watch/test.log");
        return;
    };
    let cfg = load_config("rules.toml");
    let cooldown = Duration::from_secs(cfg.cooldown_secs);
    let mut last_seen: HashMap<String, Instant> = HashMap::new();

    let mut file = File::open(&log_path).expect("gagal buka file log");
    let _ = file.seek(SeekFrom::End(0));
    let mut reader = BufReader::new(file);
    let mut buf = String::new();

    print_banner();
    println!("sigma-watch aktif memantau: {}", log_path);

    loop {
        buf.clear();
        match reader.read_line(&mut buf) {
            Ok(0) => thread::sleep(Duration::from_millis(500)),
            Ok(_) => {
                for rule in &cfg.rules {
                    if buf.contains(&rule.pattern) {
                        let now = Instant::now();
                        let ready = last_seen
                            .get(&rule.id)
                            .map(|t| now.duration_since(*t) >= cooldown)
                            .unwrap_or(true);
                        if ready {
                            print_alert(rule, &buf);
                            last_seen.insert(rule.id.clone(), now);
                        }
                    }
                }
            }
            Err(_) => thread::sleep(Duration::from_millis(500)),
        }
    }
}
