use ram_cleaner::{
    empty_all, empty_system_working_set, get_memory_stats, run_memory_list_command,
    MEMORY_EMPTY_WORKING_SETS, MEMORY_FLUSH_MODIFIED_LIST,
    MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST, MEMORY_PURGE_STANDBY_LIST,
};
use std::env;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

fn format_gb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

fn print_stats(prefix: &str) {
    let s = get_memory_stats();
    println!(
        "{} RAM: {}% used ({:.2} / {:.2} GB, {:.2} GB available)",
        prefix,
        s.load_pct,
        format_gb(s.used_bytes()),
        format_gb(s.total_bytes),
        format_gb(s.avail_bytes)
    );
}

fn run_all_and_report() -> bool {
    let before = get_memory_stats();
    println!(
        "Before: {}% used ({:.2} GB available)",
        before.load_pct,
        format_gb(before.avail_bytes)
    );

    let steps = empty_all();
    let mut all_ok = true;
    for step in &steps {
        match &step.result {
            Ok(()) => println!("  [OK]   {}", step.name),
            Err(e) => {
                all_ok = false;
                eprintln!("  [FAIL] {}: {}", step.name, e);
            }
        }
    }

    let after = get_memory_stats();
    let delta_mb = (after.avail_bytes as i64 - before.avail_bytes as i64) / (1024 * 1024);
    println!(
        "After:  {}% used ({:.2} GB available, {:+} MB)",
        after.load_pct,
        format_gb(after.avail_bytes),
        delta_mb
    );
    all_ok
}

fn run_single(name: &str, res: Result<(), String>) -> bool {
    let before = get_memory_stats();
    match res {
        Ok(()) => {
            let after = get_memory_stats();
            let delta_mb = (after.avail_bytes as i64 - before.avail_bytes as i64) / (1024 * 1024);
            println!("[OK] {} ({:+} MB available)", name, delta_mb);
            true
        }
        Err(e) => {
            eprintln!("[FAIL] {}: {}", name, e);
            false
        }
    }
}

fn print_help() {
    println!("ram_cleaner_cli - Lightweight 5-in-1 Windows RAM Cleaner");
    println!();
    println!("USAGE:");
    println!("  ram_cleaner_cli              Empty all 5 sections once");
    println!("  ram_cleaner_cli --all        Empty all 5 sections once");
    println!("  ram_cleaner_cli --status     Show current RAM usage");
    println!("  ram_cleaner_cli --watch [N]  Auto-clean when RAM >= N% (default: 80)");
    println!("  ram_cleaner_cli --1          Empty Working Sets");
    println!("  ram_cleaner_cli --2          Empty System Working Set");
    println!("  ram_cleaner_cli --3          Empty Modified Page List");
    println!("  ram_cleaner_cli --4          Empty Standby List");
    println!("  ram_cleaner_cli --5          Empty Priority 0 Standby List");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--all" {
        return if run_all_and_report() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    match args[0].as_str() {
        "-h" | "--help" => {
            print_help();
            ExitCode::SUCCESS
        }
        "--status" => {
            print_stats("Current");
            ExitCode::SUCCESS
        }
        "--watch" => {
            let threshold: u32 = args
                .get(1)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(80)
                .clamp(10, 99);
            println!(
                "Watching RAM usage (auto-clean at >= {}%, 60s cooldown). Press Ctrl+C to stop.",
                threshold
            );
            let mut last_clean = Instant::now() - Duration::from_secs(60);
            loop {
                let s = get_memory_stats();
                if s.load_pct >= threshold && last_clean.elapsed() >= Duration::from_secs(60) {
                    println!("[AUTO] RAM reached {}% (>= {}%), cleaning...", s.load_pct, threshold);
                    run_all_and_report();
                    last_clean = Instant::now();
                }
                thread::sleep(Duration::from_secs(2));
            }
        }
        "--1" => if run_single("Empty Working Sets", run_memory_list_command(MEMORY_EMPTY_WORKING_SETS)) { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        "--2" => if run_single("Empty System Working Set", empty_system_working_set()) { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        "--3" => if run_single("Empty Modified Page List", run_memory_list_command(MEMORY_FLUSH_MODIFIED_LIST)) { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        "--4" => if run_single("Empty Standby List", run_memory_list_command(MEMORY_PURGE_STANDBY_LIST)) { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        "--5" => if run_single("Empty Priority 0 Standby List", run_memory_list_command(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST)) { ExitCode::SUCCESS } else { ExitCode::FAILURE },
        other => {
            eprintln!("Unknown option: {}", other);
            print_help();
            ExitCode::FAILURE
        }
    }
}
