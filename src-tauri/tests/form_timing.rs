//! Test the real input path, in an isolated Xvfb instance only.
#![cfg(target_os = "linux")]
use opendive_lib::{
    coords::{MonitorBounds, MouseSpeed},
    input::{execute_batch, BatchOutcome, EnigoInputDriver},
    schema::AgentAction,
};
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
    time::Instant,
};

#[test]
#[ignore = "Requires xvfb-run and Python Tk. Run using tests/time_form.sh"]
fn time_form() {
    let display = std::env::var("DISPLAY").unwrap();
    assert_eq!(std::env::var("OD_TEST_DISPLAY"), Ok(display.clone()));
    assert!(display.starts_with(':') && std::env::var_os("WAYLAND_DISPLAY").is_none());
    let mut child = Command::new("python3")
        .arg("../tests/form_fixture.py")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reply = BufReader::new(child.stdout.take().unwrap()).lines();
    assert_eq!(reply.next().unwrap().unwrap(), "ready");
    let bounds = MonitorBounds {
        width: 1000,
        height: 1000,
        ..MonitorBounds::default()
    };
    let mut driver = EnigoInputDriver::new(None).unwrap();
    let click = |x, y| AgentAction::Click {
        x,
        y,
        button: None,
        label: None,
    };
    let text = |s: &str| AgentAction::TypeText {
        text: s.into(),
        submit: false,
    };
    let single = [click(250, 750)];
    let form = [
        click(500, 200),
        text("Ada"),
        click(500, 350),
        text("Berlin"),
        click(500, 500),
        text("2026"),
        click(750, 750),
    ];
    for i in 0..=20 {
        let mut modes = [MouseSpeed::Normal, MouseSpeed::Ultra];
        if i % 2 == 0 {
            modes.reverse()
        }
        for speed in modes {
            for (name, batch) in [("next", single.as_slice()), ("form", form.as_slice())] {
                let start = Instant::now();
                let outcome = execute_batch(
                    batch,
                    &bounds,
                    speed,
                    &AtomicBool::new(false),
                    &AtomicBool::new(true),
                    None,
                    &mut driver,
                    &mut |_| {},
                )
                .unwrap();
                assert_eq!(
                    outcome,
                    BatchOutcome::Completed {
                        executed: batch.len()
                    }
                );
                assert_eq!(reply.next().unwrap().unwrap(), name);
                let elapsed = start.elapsed().as_micros();
                if i > 0 {
                    println!("OD_FORM,{i},{speed:?},{name},{elapsed}");
                }
            }
        }
    }
    child.kill().unwrap();
    child.wait().unwrap();
}
