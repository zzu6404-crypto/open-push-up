// Repetition counting from joint angles (Rust port of the v1 angle analyser).
// Elbow: push-ups, pull-ups, dips. Knee: squats.

pub const ELBOW_DOWN: f64 = 100.0;
pub const ELBOW_UP: f64 = 140.0;
pub const KNEE_DOWN: f64 = 105.0;
pub const KNEE_UP: f64 = 155.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AngleAnalysis {
    pub reps: i64,
    pub min_angle: f64,
    pub max_angle: f64,
    pub frames: usize,
}

fn median3(values: &[f64]) -> Vec<f64> {
    if values.len() < 3 {
        return values.to_vec();
    }
    (0..values.len())
        .map(|i| {
            let a = values[i.saturating_sub(1)];
            let b = values[i];
            let c = values[(i + 1).min(values.len() - 1)];
            let mut arr = [a, b, c];
            arr.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
            arr[1]
        })
        .collect()
}

/// Counts full down-up cycles with hysteresis:
/// start "up" (>= up threshold) -> drop to <= down threshold -> rise to >= up threshold again = 1 rep.
pub fn analyze_angles(angles: &[f64], down: f64, up: f64) -> AngleAnalysis {
    if angles.is_empty() {
        return AngleAnalysis { reps: 0, min_angle: 0.0, max_angle: 0.0, frames: 0 };
    }
    let smooth = median3(angles);
    #[derive(PartialEq)]
    enum S {
        Unknown,
        Up,
        Down,
    }
    let mut state = S::Unknown;
    let mut reps = 0i64;
    let mut min_angle = 180.0f64;
    let mut max_angle = 0.0f64;
    let mut down_depth = 0.0f64;
    let mut up_peak = 0.0f64;
    for &angle in &smooth {
        if angle < min_angle {
            min_angle = angle;
        }
        if angle > max_angle {
            max_angle = angle;
        }
        match state {
            S::Unknown => {
                if angle >= up {
                    state = S::Up;
                    up_peak = angle;
                } else if angle <= down {
                    state = S::Down;
                    down_depth = angle;
                }
            }
            S::Up => {
                if angle > up_peak {
                    up_peak = angle;
                }
                if angle <= down {
                    state = S::Down;
                    down_depth = angle;
                }
            }
            S::Down => {
                if angle < down_depth {
                    down_depth = angle;
                }
                if angle >= up {
                    reps += 1;
                    state = S::Up;
                    up_peak = angle;
                }
            }
        }
    }
    AngleAnalysis { reps, min_angle, max_angle, frames: angles.len() }
}
