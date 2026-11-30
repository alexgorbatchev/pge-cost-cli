//! Behavior shared with the Go releases that preceded this implementation.

use pge_cost_cli::{model::DEFAULT_RATES, spreadsheet::*};
use rust_xlsxwriter::Workbook;
use std::{
    path::Path,
    process::{Command, Output},
};

fn run(dir: &Path, agent: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pge-cost"))
        .current_dir(dir)
        .env("AGENT", agent)
        .env("COLUMNS", "0")
        .env("NO_PROXY", "127.0.0.1")
        .env("no_proxy", "127.0.0.1")
        .args(args)
        .output()
        .unwrap()
}

fn workbook() -> Vec<u8> {
    let mut book = Workbook::new();
    let main = book.add_worksheet();
    main.set_name("Res Inclu TOU_260301-Present").unwrap();
    main.write_string(2, 0, "E1, ESR, ES,  ET").unwrap();
    main.write_number(2, 8, 0.32561).unwrap();
    main.write_number(2, 9, 0.40702).unwrap();
    for (row, label) in [(5, "Rate Schedule E-TOU-C"), (10, "Rate Schedule E-TOU-D")] {
        main.write_string(row, 0, label).unwrap();
        for offset in 0..4 {
            main.write_number(row + offset, 9, 0.43877999999999995)
                .unwrap();
        }
    }
    let tech = book.add_worksheet();
    tech.set_name("ElecVehicle&Tech_260301-Present").unwrap();
    for (row, label) in [
        (3, "Rate Schedule EV, Rate B"),
        (11, "Rate Schedule EV2"),
        (19, "Rate Schedule E-ELEC"),
    ] {
        tech.write_string(row, 0, label).unwrap();
        for offset in 0..6 {
            tech.write_number(row + offset, 8, 0.23503999999999997)
                .unwrap();
        }
    }
    book.save_to_buffer().unwrap()
}

#[test]
fn top_level_fetch_updates_rates_like_the_grouped_command() {
    let dir = tempfile::tempdir().unwrap();
    let mut outputs = Vec::new();
    for (agent, args) in [
        ("1", &["fetch"][..]),
        ("1", &["rates", "fetch"]),
        ("0", &["fetch"]),
    ] {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/rates.xlsx", server.server_addr());
        let bytes = workbook();
        let task = std::thread::spawn(move || {
            let request = server.recv().unwrap();
            request
                .respond(tiny_http::Response::from_data(bytes))
                .unwrap();
        });
        let mut args = args.to_vec();
        args.extend(["--url", &url]);
        let output = run(dir.path(), agent, &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        task.join().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        if agent == "1" {
            let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(value["source"], url);
            assert_eq!(value["output"], "rates.json");
            value["source"] = serde_json::Value::Null;
            outputs.push(value);
        } else {
            assert!(text.starts_with(&format!("Source: {url}\nSaved rates: rates.json\n")));
        }
    }
    assert_eq!(outputs[0], outputs[1]);
    let help = run(dir.path(), "0", &["fetch", "--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8(help.stdout).unwrap().contains("--url"));
    let invalid = run(dir.path(), "0", &["fetch", "--url", "file:///etc/passwd"]);
    assert_eq!(invalid.status.code(), Some(1));
}

#[test]
fn stored_rates_have_the_published_precision_and_local_date() {
    let base = serde_json::from_str(DEFAULT_RATES).unwrap();
    let before = chrono::Local::now().date_naive();
    let rates = parse_spreadsheet(&workbook(), &base).unwrap();
    let after = chrono::Local::now().date_naive();
    assert_eq!(
        rates.plans["E-TOU-C"].rates.as_ref().unwrap().winter.peak,
        0.43878
    );
    assert_eq!(
        rates.plans["EV-B"].rates.as_ref().unwrap().winter.off_peak,
        0.23504
    );
    assert!([before.to_string(), after.to_string()].contains(&rates.last_updated));
}

#[test]
fn tables_without_a_terminal_keep_rows_whole() {
    let dir = tempfile::tempdir().unwrap();
    let output = run(dir.path(), "0", &["--watts", "150", "--plan", "E-1"]);
    let text = String::from_utf8(output.stdout).unwrap();
    for row in [
        "150.0 W (0.150 kW)",
        "E-1 — Residential Services (Tiered) (Tier 2)",
        "$0.40702/kWh (Weighted 24/7)",
        "Daily (24 hours)",
        "109.50 kWh",
        "$534.82",
    ] {
        assert!(text.contains(row), "{row}: {text}");
    }
}

#[test]
fn malformed_flags_exit_two_and_invalid_values_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    for (status, args) in [
        (2, &["--bogus"][..]),
        (2, &["--watts"]),
        (2, &["--watts", "abc", "--plan", "E-1"]),
        (2, &["--watts", "1", "--plan", "E-1", "--tier", "x"]),
        (2, &["--watts", "1", "--plan", "E-1", "--year", "1.5"]),
        (2, &["fetch", "--bogus"]),
        (1, &[]),
        (1, &["--watts", "1"]),
        (1, &["--watts", "-5", "--plan", "E-1"]),
        (1, &["--watts", "1", "--plan", "nope"]),
        (1, &["--watts", "1", "--plan", "E-1", "--tier", "-1"]),
        (1, &["--watts", "1", "--plan", "EV2", "--year", "0"]),
    ] {
        let output = run(dir.path(), "1", args);
        assert_eq!(output.status.code(), Some(status), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn databases_may_omit_rates_for_periods_their_schedule_never_uses() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rates.json");
    let mut database: serde_json::Value = serde_json::from_str(DEFAULT_RATES).unwrap();
    let plan = &mut database["plans"]["E-TOU-C"];
    plan["schedule"] = serde_json::json!({"everyday": {"off_peak": [{"start": 0, "end": 24}]}});
    for season in ["summer", "winter"] {
        plan["rates"][season] = serde_json::json!({"off_peak": 0.25});
    }
    std::fs::write(&path, database.to_string()).unwrap();
    let output = run(
        dir.path(),
        "1",
        &["--watts", "1000", "--plan", "E-TOU-C", "--db", "rates.json"],
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["effective_rate"], 0.25);
    assert_eq!(value["annual_cost"], 2190.0);
}

#[cfg(unix)]
#[test]
fn a_symlinked_database_keeps_its_link() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real.json");
    std::fs::write(&real, "old").unwrap();
    let link = dir.path().join("rates.json");
    std::os::unix::fs::symlink("real.json", &link).unwrap();
    save_database(&link, &serde_json::from_str(DEFAULT_RATES).unwrap()).unwrap();
    assert!(link.symlink_metadata().unwrap().is_symlink());
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let plain = dir.path().join("plain");
    std::fs::write(&plain, "").unwrap();
    let new = dir.path().join("new.json");
    save_database(&new, &serde_json::from_str(DEFAULT_RATES).unwrap()).unwrap();
    assert_eq!(mode(&new), mode(&plain), "a new file is not private");
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o640)).unwrap();
    save_database(&new, &serde_json::from_str(DEFAULT_RATES).unwrap()).unwrap();
    assert_eq!(mode(&new), 0o640);
    assert_eq!(load_database(&real).unwrap().0.plans.len(), 6);
    let error = save_database(
        Path::new("/dev/null"),
        &serde_json::from_str(DEFAULT_RATES).unwrap(),
    )
    .unwrap_err();
    assert!(error.to_string().ends_with("is not a regular file"));
}

#[test]
fn a_database_below_a_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();
    let error = save_database(
        &file.join("rates.json"),
        &serde_json::from_str(DEFAULT_RATES).unwrap(),
    )
    .unwrap_err();
    assert!(error.to_string().starts_with("creating "), "{error}");
}

#[cfg(unix)]
#[test]
fn unreadable_and_unwritable_locations_are_named_errors() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let error = load_database(dir.path()).unwrap_err().to_string();
    assert!(error.starts_with("reading rates "), "{error}");
    let sealed = dir.path().join("sealed");
    std::fs::create_dir(&sealed).unwrap();
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o555)).unwrap();
    let database = serde_json::from_str(DEFAULT_RATES).unwrap();
    let error = save_database(&sealed.join("rates.json"), &database)
        .unwrap_err()
        .to_string();
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(error.starts_with("staging rates in "), "{error}");
    assert_eq!(std::fs::read_dir(&sealed).unwrap().count(), 0);
}

#[test]
fn a_workbook_without_the_expected_sheets_is_refused() {
    let base = serde_json::from_str(DEFAULT_RATES).unwrap();
    let error = pge_cost_cli::spreadsheet::parse_spreadsheet(b"not a workbook", &base)
        .unwrap_err()
        .to_string();
    assert_eq!(error, "opening rates workbook");
}
