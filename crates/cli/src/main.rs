//! Консольный запуск ядра без графики.
//!
//! Пока умеет только показать версию и бросить кубики. Дальше здесь появятся
//! прогон партии ботов против ботов и воспроизведение журнала команд.

use std::process::ExitCode;

use stars_core::dice::{DicePool, DieSpec};
use stars_core::rng::Rng;

const USAGE: &str = "usage:\n  stars version\n  stars roll <seed> <count>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["version"] => {
            println!("{}", stars_core::VERSION);
            ExitCode::SUCCESS
        }
        ["roll", seed, count] => match (seed.parse::<u64>(), count.parse::<usize>()) {
            (Ok(seed), Ok(count)) => {
                let spec = DieSpec::provisional();
                let pool = DicePool::roll(count, &spec, &mut Rng::from_seed(seed));
                println!(
                    "{}",
                    serde_json::to_string(pool.dice()).expect("faces always serialize")
                );
                ExitCode::SUCCESS
            }
            _ => {
                eprintln!("seed and count must be non-negative integers\n{USAGE}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}
