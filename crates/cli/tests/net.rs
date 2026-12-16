//! Выделенный сервер и клиенты-боты из консоли: `stars serve --port 0` и два `stars join`
//! доигрывают партию, сервер выходит сам, сохранение сервера проходит `stars replay`.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const STARS: &str = env!("CARGO_BIN_EXE_stars");

/// Дождаться выхода процесса не дольше `seconds`; иначе убить и упасть.
fn wait(mut child: Child, seconds: u64, what: &str) -> Output {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if Instant::now() > deadline {
            child.kill().ok();
            let output = child.wait_with_output().unwrap();
            panic!(
                "{what} did not finish: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_dedicated_server_and_two_bot_clients_finish_a_game() {
    let dir = std::env::temp_dir().join(format!("stars-cli-net-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let save = dir.join("server.json");
    let mut server = Command::new(STARS)
        .args([
            "serve",
            "--port",
            "0",
            "--bind",
            "127.0.0.1",
            "--seats",
            "open,open,easy",
        ])
        .args(["--seed", "9", "--bot-pace", "0", "--save"])
        .arg(&save)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let address = line
        .trim()
        .strip_prefix("listening on ")
        .unwrap_or_else(|| panic!("unexpected first line: {line}"))
        .to_owned();
    let join = |name: &str, faction: &str| {
        Command::new(STARS)
            .args([
                "join",
                &address,
                "--name",
                name,
                "--faction",
                faction,
                "--quiet",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = join("Ada", "choir");
    let second = join("Bo", "clans");
    let first = wait(first, 120, "first client");
    let second = wait(second, 120, "second client");
    for output in [&first, &second] {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let result = |output: &Output| {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .find(|line| line.starts_with("finished: "))
            .map(str::to_owned)
            .expect("a result line")
    };
    assert_eq!(result(&first), result(&second));
    let rest = std::thread::spawn(move || {
        let mut text = String::new();
        for line in stdout.lines() {
            text.push_str(&line.unwrap());
            text.push('\n');
        }
        text
    });
    let status = wait(server, 60, "server");
    assert!(status.status.success());
    assert!(rest.join().unwrap().contains("game over"));

    let replay = Command::new(STARS)
        .arg("replay")
        .arg(&save)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&replay.stdout);
    assert!(replay.status.success(), "{text}");
    assert!(text.contains("matches"), "{text}");
    assert!(
        text.contains(&result(&first)),
        "{text} vs {}",
        result(&first)
    );
    std::fs::remove_dir_all(&dir).ok();
}
