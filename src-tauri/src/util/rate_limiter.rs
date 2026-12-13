use std::collections::VecDeque;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    timestamps: Mutex<VecDeque<Instant>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window_ms: u64) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window: Duration::from_millis(window_ms),
            timestamps: Mutex::new(VecDeque::with_capacity(max_requests.max(1))),
        }
    }

    pub async fn acquire(&self) {
        loop {
            let wait_duration = {
                let mut timestamps = self.timestamps.lock();
                let now = Instant::now();

                while let Some(&oldest) = timestamps.front() {
                    if now.duration_since(oldest) >= self.window {
                        timestamps.pop_front();
                    } else {
                        break;
                    }
                }

                if timestamps.len() < self.max_requests {
                    timestamps.push_back(now);
                    return;
                }

                if let Some(&oldest) = timestamps.front() {
                    let elapsed = now.duration_since(oldest);
                    let remaining = self.window.saturating_sub(elapsed) + Duration::from_millis(10);
                    remaining.max(Duration::from_millis(10))
                } else {
                    Duration::from_millis(100)
                }
            };

            tokio::time::sleep(wait_duration).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rate_limiter_allows_burst_and_delays_excess_requests() {
        let limiter = RateLimiter::new(2, 80);
        let start = Instant::now();

        limiter.acquire().await;
        limiter.acquire().await;
        assert!(start.elapsed() < Duration::from_millis(40));

        limiter.acquire().await;
        assert!(start.elapsed() >= Duration::from_millis(80));
    }
}
