// Thanks Opus 5.5
// cargo run --example rerun_live --release
// cargo run --example rerun_live --release -- --step

//! Live plot of a TCLab in the Rerun viewer, plus a CSV file of the same data.
//!
//! Once a second it reads both temperatures and both heater powers, then:
//!   1. sends them to Rerun, which draws them as live line charts, and
//!   2. writes them as one row in `tclab_log.csv`.
//!
//! Run it:            cargo run --release
//! With a step test:  cargo run --release -- --step
//!   (heater 1 goes to 50% after 10 seconds, so you can watch the response)
//!
//! Press Ctrl+C to stop. The heaters are switched off on the way out.

use std::{
    fs::File,
    io::{BufWriter, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tclab_serial::tclab::Tclab;

/// How often we take a reading.
const SAMPLE_PERIOD: Duration = Duration::from_millis(100);

/// Step test settings: after STEP_AT seconds, set heater 1 to STEP_POWER %.
const STEP_AT: f64 = 10.0;
const STEP_POWER: f64 = 50.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Show the library's log messages. Set RUST_LOG=debug for more detail.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Did the user ask for a step test? (`cargo run -- --step`)
    let do_step = std::env::args().any(|a| a == "--step");

    // --- Ctrl+C handling -------------------------------------------------
    // Ctrl+C normally kills the program right away, so `Drop` for Tclab
    // never runs and the heaters stay on. Instead we flip a flag when
    // Ctrl+C is pressed, and the main loop checks it and exits cleanly.
    let running = Arc::new(AtomicBool::new(true));
    {
        let running = running.clone();
        ctrlc::set_handler(move || running.store(false, Ordering::SeqCst))?;
    }

    // --- Connect to the board -------------------------------------------
    let mut lab = Tclab::new()?;

    // --- Start Rerun -----------------------------------------------------
    // `spawn()` opens the Rerun viewer window (or reuses one already open)
    // and connects to it. "tclab" is just a name shown in the viewer.
    let rec = rerun::RecordingStreamBuilder::new("tclab").spawn()?;

    // Rerun draws one chart per "entity" (the name in quotes, like
    // "temperature"). To get T1 and T2 on the SAME chart, we send both
    // numbers to one entity as a pair. Here we name and colour the two
    // lines once; "static" means it applies for the whole recording.
    let red = rerun::Color::from_rgb(230, 80, 60);
    let blue = rerun::Color::from_rgb(60, 130, 230);
    rec.log_static(
        "temperature",
        &rerun::SeriesLines::new()
            .with_names(["T1 (°C)", "T2 (°C)"])
            .with_colors([red, blue]),
    )?;
    rec.log_static(
        "heater",
        &rerun::SeriesLines::new()
            .with_names(["Q1 (%)", "Q2 (%)"])
            .with_colors([red, blue]),
    )?;

    // --- Open the CSV file -------------------------------------------------
    // BufWriter collects writes in memory and saves them in bigger chunks,
    // which is faster than touching the disk on every line.
    let mut csv = BufWriter::new(File::create("tclab_log.csv")?);
    writeln!(csv, "time_s,t1_c,t2_c,q1_pct,q2_pct")?;

    // --- Main loop -------------------------------------------------------
    let start = Instant::now();
    let mut stepped = false;
    log::info!("Logging... press Ctrl+C to stop.");

    lab.set_heater1(50.0)?;
    lab.set_heater2(100.0)?;

    while running.load(Ordering::SeqCst) {
        let loop_started = Instant::now();
        let t = start.elapsed().as_secs_f64();

        // Step test: switch heater 1 on once, after STEP_AT seconds.
        if do_step && !stepped && t >= STEP_AT {
            let applied = lab.set_heater1(STEP_POWER)?;
            log::info!("Step test: heater 1 set to {applied}%");
            stepped = true;
        }

        // Read everything from the board.
        let t1 = lab.t1()?;
        let t2 = lab.t2()?;
        let q1 = lab.heater1()?;
        let q2 = lab.heater2()?;

        // Tell Rerun "the next values happened at time t". The name "time"
        // becomes the timeline (the x-axis) in the viewer.
        rec.set_duration_secs("time", t);

        // Send both readings as a pair: the first goes on the first line
        // (T1 / Q1), the second on the second line (T2 / Q2).
        rec.log("temperature", &rerun::Scalars::new([t1, t2]))?;
        rec.log("heater", &rerun::Scalars::new([q1, q2]))?;

        // Same data into the CSV file.
        writeln!(csv, "{t:.2},{t1:.2},{t2:.2},{q1:.1},{q2:.1}")?;

        // Wait out the rest of the second. Reading the board takes some
        // time itself, so we subtract that to keep a steady 1 sample/second.
        if let Some(rest) = SAMPLE_PERIOD.checked_sub(loop_started.elapsed()) {
            std::thread::sleep(rest);
        }
    }

    // --- Clean up ----------------------------------------------------------
    log::info!("Stopping: heaters off, saving CSV.");
    lab.off()?;
    csv.flush()?;
    Ok(())
}
