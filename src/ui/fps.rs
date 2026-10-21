//! Frame rate measurements: a counter that is refreshed twice a second, and a benchmark that
//! measures the frame times during a fixed duration.

use std::time::{Duration, Instant};

/// Counts the frames and gives the average frame rate over the last half second
pub struct FpsCounter {
    window_start: Instant,
    frames: u32,
    fps: f32,
}

impl FpsCounter {
    const WINDOW: Duration = Duration::from_millis(500);

    pub fn new() -> Self {
        Self {
            window_start: Instant::now(),
            frames: 0,
            fps: 0.0,
        }
    }

    /// To call once per frame. Returns the new frame rate when a measure just finished.
    pub fn tick(&mut self) -> Option<f32> {
        self.frames += 1;
        let elapsed = self.window_start.elapsed();
        if elapsed < Self::WINDOW {
            return None;
        }
        self.fps = self.frames as f32 / elapsed.as_secs_f32();
        self.frames = 0;
        self.window_start = Instant::now();
        Some(self.fps)
    }

    /// The last measured frame rate, 0 until the first measure
    pub fn fps(&self) -> f32 {
        self.fps
    }
}

/// Records the time of every frame for a while, after a warmup that is not counted
/// (the first frames are slow: the driver finishes compiling the shader).
pub struct Benchmark {
    start: Instant,
    warmup: Duration,
    duration: Duration,
    frame_times: Vec<f32>,
}

/// What a [`Benchmark`] measured, frame times are in milliseconds
pub struct BenchmarkResult {
    pub frames: usize,
    pub average_fps: f32,
    pub average_ms: f32,
    /// The frame time that 99% of the frames are faster than
    pub p99_ms: f32,
    pub worst_ms: f32,
}

impl Benchmark {
    pub fn new(warmup: Duration, duration: Duration) -> Self {
        Self {
            start: Instant::now(),
            warmup,
            duration,
            frame_times: Vec::new(),
        }
    }

    /// To call once per frame with the time since the previous one.
    /// Returns the result once the benchmark is over.
    pub fn frame(&mut self, frame_time: Duration) -> Option<BenchmarkResult> {
        let elapsed = self.start.elapsed();
        if elapsed < self.warmup {
            return None;
        }
        self.frame_times.push(frame_time.as_secs_f32() * 1000.0);
        if elapsed < self.warmup + self.duration {
            return None;
        }
        let mut times = std::mem::take(&mut self.frame_times);
        times.sort_by(f32::total_cmp);
        let total: f32 = times.iter().sum();
        let average_ms = total / times.len() as f32;
        Some(BenchmarkResult {
            frames: times.len(),
            average_fps: 1000.0 / average_ms,
            average_ms,
            p99_ms: times[((times.len() as f32 * 0.99) as usize).min(times.len() - 1)],
            worst_ms: *times.last().unwrap(),
        })
    }
}
