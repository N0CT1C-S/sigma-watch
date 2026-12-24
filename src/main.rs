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
}

fn main() {
    let log_path = env::args()
        .nth(1)
        .unwrap_or_else(|| "/var/log/auth.log".to_string());
    let cfg = load_config("rules.toml");
    let cooldown = Duration::from_secs(cfg.cooldown_secs);
    let mut last_seen: HashMap<String, Instant> = HashMap::new();

    let mut file = File::open(&log_path).expect("gagal buka file log");
    let _ = file.seek(SeekFrom::End(0));
    let mut reader = BufReader::new(file);
    let mut buf = String::new();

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
