/// Erlang C from the Erlang B recurrence avoids factorial overflow.
pub fn erlang_c(servers: u32, offered: f64) -> f64 {
    let c = servers.clamp(1, 512);
    let rho = offered / c as f64;
    if rho >= 1.0 {
        return 1.0;
    }
    if offered <= 0.0 {
        return 0.0;
    }
    let mut b = 1.0;
    for n in 1..=c {
        b = offered * b / (n as f64 + offered * b);
    }
    b / (1.0 - rho + rho * b)
}

pub fn queue_wait_ms(arrival: f64, capacity: f64, servers: u32, ca2: f64, cs2: f64) -> f64 {
    if capacity <= 0.0 || arrival >= capacity {
        return 0.0;
    }
    let c = servers.clamp(1, 512);
    let offered = arrival / capacity * c as f64;
    erlang_c(c, offered) / (capacity - arrival) * (ca2 + cs2) * 500.0
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FlowResult {
    pub served: f64,
    pub queue: f64,
    pub dropped: f64,
    pub wait_ms: f64,
}

pub fn serve(
    arrival: f64,
    capacity: f64,
    queued: f64,
    buffer: f64,
    dt: f64,
    servers: u32,
    cs2: f64,
) -> FlowResult {
    let available = (queued + arrival * dt).max(0.0);
    let completed = available.min(capacity.max(0.0) * dt);
    let remainder = (available - completed).max(0.0);
    let queue = remainder.min(buffer.max(0.0));
    let dropped = (remainder - queue) / dt;
    let wait_ms = if available <= 0.0 {
        0.0
    } else if capacity <= 0.0 {
        3_600_000.0
    } else {
        queued / capacity * 1000.0 + queue_wait_ms(arrival, capacity, servers, 1.0, cs2)
    };
    FlowResult {
        served: completed / dt,
        queue,
        dropped,
        wait_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mm1_and_mmc_match_the_closed_form() {
        assert!((queue_wait_ms(80.0, 100.0, 1, 1.0, 1.0) - 40.0).abs() < 1e-9);
        assert!((erlang_c(2, 1.0) - 1.0 / 3.0).abs() < 1e-12);
        assert!((queue_wait_ms(100.0, 200.0, 2, 1.0, 1.0) - 10.0 / 3.0).abs() < 1e-9);
        assert!(erlang_c(512, 500.0).is_finite());
    }
    #[test]
    fn overflow_and_drain_conserve_requests() {
        let overloaded = serve(200.0, 100.0, 10.0, 15.0, 0.1, 1, 1.0);
        assert_eq!(overloaded.queue, 15.0);
        assert_eq!(overloaded.dropped, 50.0);
        let drained = serve(0.0, 100.0, overloaded.queue, 15.0, 0.2, 1, 1.0);
        assert_eq!(drained.queue, 0.0);
        assert_eq!(drained.served, 75.0);
    }

    #[test]
    fn an_empty_idle_queue_has_no_wait() {
        assert_eq!(serve(0.0, 0.0, 0.0, 10.0, 0.1, 1, 1.0).wait_ms, 0.0);
        assert!(serve(1.0, 0.0, 0.0, 10.0, 0.1, 1, 1.0).wait_ms > 0.0);
    }
}
