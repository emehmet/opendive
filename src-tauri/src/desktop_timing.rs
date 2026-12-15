//! Opt-in native timing checks on a disposable GitHub-hosted Windows desktop.
//! Log durations only. Never upload query results, machine details or window titles.
use crate::{
    agent,
    launch::{Launches, Outcome, Target},
    platform_win,
    schema::AgentAction,
    system_tools::run_system_query,
};
use std::{
    fs,
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

fn report(name: &str, mut us: Vec<u128>) {
    assert!(!us.is_empty());
    let raw = format!("{us:?}");
    us.sort_unstable();
    println!(
        "TIMING {name} n={} p50_us={} p95_us={} samples_us={raw}",
        us.len(),
        us[(us.len() - 1) / 2],
        us[(us.len() * 95).div_ceil(100) - 1]
    );
}

#[tokio::test]
#[ignore = "Requires an isolated Windows runner"]
async fn desktop_timings() {
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    let root = std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap())
        .join(format!("od-timings-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let sample = "opendive".repeat(256);
    for i in 0..20 {
        fs::write(root.join(format!("sample{i:02}.txt")), &sample).unwrap();
    }
    let file = root.join("sample00.txt");
    let token = CancellationToken::new();
    let total = Instant::now();
    for (name, arg) in [
        ("read_file", file.to_str()),
        ("find_files", root.to_str()),
        ("running_apps", None),
        ("installed_apps", None),
        ("system_info", None),
    ] {
        let mut times = vec![];
        for i in 0..=20 {
            let start = Instant::now();
            let result = run_system_query(name, arg, &token)
                .await
                .expect("query failed");
            let us = start.elapsed().as_micros();
            let ok = match name {
                "read_file" => result == sample,
                "find_files" => (0..20).all(|n| result.contains(&format!("sample{n:02}.txt"))),
                "running_apps" => result.contains("(PID ") && result.contains(" MB"),
                "installed_apps" => {
                    result.contains("Total installed programs:") && result.contains("- ")
                }
                "system_info" => ["OS:", "CPU:", "RAM:", "Drive "]
                    .iter()
                    .all(|label| result.contains(label)),
                _ => false,
            };
            assert!(ok, "Unexpected structure for {name}");
            if i > 0 {
                times.push(us)
            }
        }
        report(name, times);
    }
    println!(
        "TIMING query_suite_including_warmups_ms={}",
        total.elapsed().as_millis()
    );
    fs::remove_dir_all(&root).unwrap();
}

#[tokio::test]
#[ignore = "Launches one blank Notepad on a disposable GitHub-hosted Windows runner"]
async fn desktop_timings_window() {
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    let windows = || {
        platform_win::list_visible_windows(&[])
            .into_iter()
            .filter(|w| w.title.ends_with(" - Notepad"))
            .collect::<Vec<_>>()
    };
    assert!(windows().is_empty());
    let mut launches = Launches::new(std::path::PathBuf::new());
    let token = CancellationToken::new();
    let mut restore_times = vec![];
    let mut id = None;
    for i in 0..=20 {
        if i > 0 {
            let w = windows();
            assert_eq!(w.len(), 1);
            platform_win::manage_window(Some(&w[0].title), "minimize", None, &[]).unwrap();
            tokio::time::sleep(Duration::from_millis(350)).await;
            assert!(windows()[0].minimized);
        }
        let start = Instant::now();
        let (app, _) = agent::detect_direct_launch_app("open notepad").unwrap();
        let t = Target::from_action(&AgentAction::LaunchApp { app })
            .unwrap()
            .unwrap();
        let result = launches.ensure(i, t, &token, false).await.unwrap();
        assert!(
            matches!(result, Outcome::Ready(_)),
            "No verified Notepad window"
        );
        let w = windows();
        assert_eq!(w.len(), 1);
        assert!(w[0].is_foreground && !w[0].minimized);
        let us = start.elapsed().as_micros();
        assert_eq!(*id.get_or_insert(w[0].hwnd), w[0].hwnd);
        if i == 0 {
            report("first_notepad", vec![us]);
        } else {
            restore_times.push(us)
        }
    }
    report("restore_notepad", restore_times);
}
