# OpenDive 0.5.0 desktop timings

These measurements cover two parts of a desktop task. One test times a sequence of mouse and keyboard actions in a small app. The other measures individual Windows tools. The suites run on different machines, so their times cannot be combined into an end-to-end estimate.

No speech service, model request, user confirmation or external site was involved. There is no head-to-head result for Skydive, another release or a person doing the same work.

## How much difference does pointer speed make?

| Task | Normal median | Ultra median | Normal p95 | Ultra p95 | Reduction in median time |
| --- | ---: | ---: | ---: | ---: | ---: |
| Move to a button and click it | 150.4 ms | 61.2 ms | 190.0 ms | 64.8 ms | 59.3% |
| Fill three fields and submit | 628.8 ms | 225.5 ms | 705.9 ms | 256.3 ms | 64.1% |

We used the OpenDive input driver in a 1000 × 1000 Xvfb session on Debian 13 x86-64 with Python 3.12, Tk 9.0 and the Rust test profile. This virtual desktop lets us test real input events without touching a personal session. Linux is a test environment for this suite. The packaged app targets Windows and macOS.

Each round clicked **Next** and then entered three fixed values (Ada, Berlin, 2026) into an empty form using four clicks and three text actions. The timer ran from the start of each input batch until the Tk callback acknowledged the click or checked all three values and cleared the form. Coordinates were predetermined. There was one warm-up round, followed by 20 measured rounds alternating which speed ran first. All 80 measured actions or sequences were acknowledged. The full test took 23.15 seconds including warm-up and setup.

The median is the mean of the two middle samples. The 95th percentile is the 19th smallest of 20 samples. Percent changes use unrounded times.

[Raw timings in microseconds](form.csv) · [Rust input test](../../src-tauri/tests/form_timing.rs) · [Form fixture](../../tests/form_fixture.py)

To reproduce on Linux with the project build dependencies, Python 3 with Tk, Xvfb and xauth installed, run this command at the repository root.

```sh
sh tests/time_form.sh
```

## How long did Windows tasks take?

| Verified result | Median | p95 |
| --- | ---: | ---: |
| Read a cached 2 KiB text file and match its contents | 0.58 ms | 0.69 ms |
| Restore a minimized editor and confirm the same window is in front | 12.8 ms | 13.6 ms |
| List a directory containing 20 sample files | 377 ms | 382 ms |
| List running processes by memory usage | 380 ms | 391 ms |
| List installed programs | 873 ms | 900 ms |
| Read OS, CPU, memory and drive information | 1,711 ms | 1,729 ms |

On a GitHub-hosted Windows runner we called the same Rust tools shipped in 0.5.0, using the test profile. Each of the five system queries had one warm-up and 20 measured runs. All 105 calls returned the expected content or structure in 72.623 seconds total, including warm-ups and validation. The file had just been written. The directory listing used a known path. Four queries include PowerShell startup. Individual query timing ends before checking the returned data.

For the window test, the timer started with parsing “open notepad” and ended after checking that one visible Notepad window was in front and restored. The first launch took 144.8 ms in a single observation. We minimized the same window and requested it 20 more times. The handle stayed the same throughout. The 350 ms pause after minimizing is outside the timer. Window readiness here means a verified foreground window, not the time until every pixel is painted.

[Windows samples in microseconds](windows.csv) · [GitHub Actions run](https://github.com/hasanyahsitr/opendive/actions/runs/49645490109) · [Test code](../../src-tauri/src/desktop_timing.rs)

Run **Windows desktop timings** from the Actions tab to repeat the measurement on a disposable runner. The job publishes timings only. Its p50 annotation uses the lower middle observation. The tables here use the average of both middle samples from the raw data.
