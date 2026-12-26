use crate::skin_tokens::token;
use std::sync::OnceLock;

pub fn fast_motion_factor() -> f32 {
    motion_factor("dur-fast")
}

pub fn motion_factor(duration: &str) -> f32 {
    let ms = |name| {
        token(name, false)
            .trim_end_matches("ms")
            .parse::<f32>()
            .expect("ms")
    };
    ms(duration) / ms("dur-base")
}

pub fn ease(progress: f32) -> f32 {
    static CURVE: OnceLock<[f32; 4]> = OnceLock::new();
    bezier(progress, *CURVE.get_or_init(|| read_curve("ease")))
}

pub fn ease_out(progress: f32) -> f32 {
    static CURVE: OnceLock<[f32; 4]> = OnceLock::new();
    bezier(progress, *CURVE.get_or_init(|| read_curve("ease-out")))
}

fn read_curve(name: &str) -> [f32; 4] {
    let values: Vec<_> = token(name, false)
        .trim_start_matches("cubic-bezier(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| value.trim().parse::<f32>().expect("easing coordinate"))
        .collect();
    values.try_into().expect("four easing coordinates")
}

fn bezier(progress: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let sample = |t: f32, p1, p2| 3.0 * (1.0 - t) * t * ((1.0 - t) * p1 + t * p2) + t * t * t;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..14 {
        let t = (low + high) * 0.5;
        if sample(t, x1, x2) < progress {
            low = t;
        } else {
            high = t;
        }
    }
    sample((low + high) * 0.5, y1, y2)
}
