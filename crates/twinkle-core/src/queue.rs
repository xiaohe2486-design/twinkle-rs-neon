//! Per-monitor isolated, latest-value coalescing (debounced) worker queues.
//!
//! Each physical display owns its own background thread so a slow or disconnected
//! DDC/CI display never stalls WMI internal panels or healthy external monitors.
//! Identical successful writes are deduplicated to prevent unnecessary EEPROM wear.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tracing::{debug, warn};

use crate::error::CoreResult;
use crate::monitor::VcpCode;
use crate::{ddc, display_config, gamma, wmi_brightness};

/// Logical coalescing slot per monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WriteSlot {
    Vcp(VcpCode),
    SdrWhiteLevel,
    Gamma,
}

/// Concrete hardware write payload routed to a monitor worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteTarget {
    DdcCi {
        code: VcpCode,
        raw_value: u32,
    },
    WmiBrightness(u32),
    SdrWhiteLevel {
        adapter_luid_low: u32,
        adapter_luid_high: i32,
        target_id: u32,
        pct: u32,
    },
    Gamma {
        gdi_device_name: String,
        pct: u32,
    },
}

/// Enqueued hardware write command.
#[derive(Debug, Clone)]
pub struct WriteCommand {
    pub slot: WriteSlot,
    pub target: WriteTarget,
    pub force: bool,
}

struct PendingWrite {
    cmd: WriteCommand,
    scheduled_at: Instant,
}

struct WorkerState {
    pending: HashMap<WriteSlot, PendingWrite>,
    clear_dedup: bool,
    shutdown: bool,
}

#[derive(Clone)]
struct MonitorWorkerHandle {
    state: Arc<(Mutex<WorkerState>, Condvar)>,
}

type WriterFn = Arc<dyn Fn(&str, &WriteCommand) -> CoreResult<()> + Send + Sync>;

/// Thread-safe, non-blocking per-monitor dispatcher for brightness, VCP, SDR, and Gamma writes.
#[derive(Clone)]
pub struct DebouncedVcpQueue {
    debounce_ms: Arc<AtomicU64>,
    workers: Arc<Mutex<HashMap<String, MonitorWorkerHandle>>>,
    writer: WriterFn,
}

impl DebouncedVcpQueue {
    /// Creates a queue dispatching directly to Windows hardware backends.
    pub fn new(debounce_ms: u64) -> Self {
        Self::with_writer(debounce_ms, Arc::new(default_hardware_writer))
    }

    /// Creates a queue backed by a custom writer closure (useful for deterministic unit tests).
    pub fn with_writer(debounce_ms: u64, writer: WriterFn) -> Self {
        Self {
            debounce_ms: Arc::new(AtomicU64::new(debounce_ms.clamp(25, 250))),
            workers: Arc::new(Mutex::new(HashMap::new())),
            writer,
        }
    }

    /// Updates the debounce window applied to subsequent writes (`25..=250` ms).
    pub fn set_debounce_ms(&self, ms: u64) {
        self.debounce_ms.store(ms.clamp(25, 250), Ordering::Relaxed);
    }

    /// Enqueues a write for `monitor_id`, lazily spawning its isolated worker thread.
    pub fn enqueue(&self, monitor_id: String, cmd: WriteCommand) {
        let debounce = Duration::from_millis(self.debounce_ms.load(Ordering::Relaxed));
        let worker = self.get_or_spawn_worker(&monitor_id);
        let (lock, cvar) = &*worker.state;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.pending.insert(
            cmd.slot,
            PendingWrite {
                cmd,
                scheduled_at: Instant::now() + debounce,
            },
        );
        cvar.notify_one();
    }

    /// Clears deduplication state across all workers (e.g. after monitor refresh).
    pub fn clear_dedup_cache(&self) {
        let handles: Vec<MonitorWorkerHandle> = self
            .workers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect();
        for w in handles {
            let (lock, cvar) = &*w.state;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.clear_dedup = true;
            cvar.notify_one();
        }
    }

    /// Signals all per-monitor worker threads to exit cleanly.
    pub fn shutdown(&self) {
        let handles: Vec<MonitorWorkerHandle> = self
            .workers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
            .map(|(_, h)| h)
            .collect();
        for w in handles {
            let (lock, cvar) = &*w.state;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.shutdown = true;
            cvar.notify_all();
        }
    }

    fn get_or_spawn_worker(&self, monitor_id: &str) -> MonitorWorkerHandle {
        let mut map = self.workers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = map.get(monitor_id) {
            return existing.clone();
        }

        let state = Arc::new((
            Mutex::new(WorkerState {
                pending: HashMap::new(),
                clear_dedup: false,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let handle = MonitorWorkerHandle {
            state: Arc::clone(&state),
        };
        let worker_id = monitor_id.to_string();
        let writer = Arc::clone(&self.writer);

        if let Err(e) = thread::Builder::new()
            .name("twinkle-mon-worker".to_string())
            .spawn(move || worker_loop(worker_id, state, writer))
        {
            warn!("Failed to spawn twinkle-mon-worker for {monitor_id}: {e}");
        }

        map.insert(monitor_id.to_string(), handle.clone());
        handle
    }
}

fn default_hardware_writer(monitor_id: &str, cmd: &WriteCommand) -> CoreResult<()> {
    match &cmd.target {
        WriteTarget::DdcCi { code, raw_value } => {
            ddc::set_vcp_feature(monitor_id, *code, *raw_value)
        }
        WriteTarget::WmiBrightness(level) => {
            wmi_brightness::set_wmi_brightness(monitor_id, *level)
        }
        WriteTarget::SdrWhiteLevel {
            adapter_luid_low,
            adapter_luid_high,
            target_id,
            pct,
        } => display_config::set_sdr_white_level(
            *adapter_luid_low,
            *adapter_luid_high,
            *target_id,
            *pct,
        ),
        WriteTarget::Gamma {
            gdi_device_name,
            pct,
        } => gamma::set_gamma_brightness(gdi_device_name, *pct),
    }
}

fn worker_loop(
    monitor_id: String,
    inner: Arc<(Mutex<WorkerState>, Condvar)>,
    writer: WriterFn,
) {
    let (lock, cvar) = &*inner;
    let mut last_applied: HashMap<WriteSlot, WriteTarget> = HashMap::new();

    loop {
        let (due_batch, clear_dedup) = {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if state.shutdown {
                    return;
                }
                if state.clear_dedup {
                    state.clear_dedup = false;
                    if state.pending.is_empty() {
                        last_applied.clear();
                        continue;
                    }
                    break (Vec::new(), true);
                }
                if state.pending.is_empty() {
                    state = cvar.wait(state).unwrap_or_else(|e| e.into_inner());
                    continue;
                }

                let now = Instant::now();
                let next_deadline = state
                    .pending
                    .values()
                    .map(|p| p.scheduled_at)
                    .min()
                    .unwrap_or(now);

                if next_deadline > now {
                    let wait_for = next_deadline.saturating_duration_since(now);
                    let (guard, _) = cvar
                        .wait_timeout(state, wait_for)
                        .unwrap_or_else(|e| e.into_inner());
                    state = guard;
                    continue;
                }

                let ready_slots: Vec<WriteSlot> = state
                    .pending
                    .iter()
                    .filter(|(_, p)| p.scheduled_at <= now)
                    .map(|(s, _)| *s)
                    .collect();

                let mut batch = Vec::with_capacity(ready_slots.len());
                for slot in ready_slots {
                    if let Some(item) = state.pending.remove(&slot) {
                        batch.push(item.cmd);
                    }
                }
                break (batch, false);
            }
        };

        if clear_dedup {
            last_applied.clear();
            continue;
        }

        for cmd in due_batch {
            if !cmd.force && last_applied.get(&cmd.slot) == Some(&cmd.target) {
                debug!(
                    "Skipping duplicate write {:?} on {}",
                    cmd.slot, monitor_id
                );
                continue;
            }

            debug!("Applying {:?} on {}", cmd.target, monitor_id);
            match writer(&monitor_id, &cmd) {
                Ok(()) => {
                    last_applied.insert(cmd.slot, cmd.target);
                }
                Err(e) => {
                    warn!("Hardware write failed for {monitor_id}: {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CoreError;
    use std::sync::atomic::AtomicBool;

    fn ddc_cmd(raw_value: u32, force: bool) -> WriteCommand {
        WriteCommand {
            slot: WriteSlot::Vcp(VcpCode::Brightness),
            target: WriteTarget::DdcCi {
                code: VcpCode::Brightness,
                raw_value,
            },
            force,
        }
    }

    #[test]
    fn coalesces_rapid_updates_to_latest_value() {
        let recorded = Arc::new(Mutex::new(Vec::<u32>::new()));
        let rec_clone = Arc::clone(&recorded);
        let queue = DebouncedVcpQueue::with_writer(
            40,
            Arc::new(move |_id, cmd| {
                if let WriteTarget::DdcCi { raw_value, .. } = cmd.target {
                    rec_clone.lock().unwrap().push(raw_value);
                }
                Ok(())
            }),
        );

        for v in [10, 20, 30, 40, 75] {
            queue.enqueue("mon-a".into(), ddc_cmd(v, false));
        }
        thread::sleep(Duration::from_millis(120));
        queue.shutdown();

        assert_eq!(*recorded.lock().unwrap(), vec![75]);
    }

    #[test]
    fn deduplicates_identical_successful_writes_and_retries_after_failure() {
        let calls = Arc::new(Mutex::new(Vec::<u32>::new()));
        let should_fail = Arc::new(AtomicBool::new(false));
        let calls_c = Arc::clone(&calls);
        let fail_c = Arc::clone(&should_fail);

        let queue = DebouncedVcpQueue::with_writer(
            25,
            Arc::new(move |_id, cmd| {
                if let WriteTarget::DdcCi { raw_value, .. } = cmd.target {
                    calls_c.lock().unwrap().push(raw_value);
                }
                if fail_c.load(Ordering::SeqCst) {
                    Err(CoreError::UnsupportedPlatform)
                } else {
                    Ok(())
                }
            }),
        );

        queue.enqueue("mon-a".into(), ddc_cmd(50, false));
        thread::sleep(Duration::from_millis(70));
        // Identical value should be skipped.
        queue.enqueue("mon-a".into(), ddc_cmd(50, false));
        thread::sleep(Duration::from_millis(70));
        assert_eq!(*calls.lock().unwrap(), vec![50]);

        // Failure should NOT populate last_applied, so retry fires.
        should_fail.store(true, Ordering::SeqCst);
        queue.enqueue("mon-a".into(), ddc_cmd(80, false));
        thread::sleep(Duration::from_millis(70));
        should_fail.store(false, Ordering::SeqCst);
        queue.enqueue("mon-a".into(), ddc_cmd(80, false));
        thread::sleep(Duration::from_millis(70));
        // Subsequent identical write after success is skipped again.
        queue.enqueue("mon-a".into(), ddc_cmd(80, false));
        thread::sleep(Duration::from_millis(70));
        // Clear dedup allows re-sending 80.
        queue.clear_dedup_cache();
        queue.enqueue("mon-a".into(), ddc_cmd(80, false));
        thread::sleep(Duration::from_millis(70));
        queue.shutdown();

        assert_eq!(*calls.lock().unwrap(), vec![50, 80, 80, 80]);
    }

    #[test]
    fn isolates_slow_monitor_from_fast_monitor() {
        let fast_elapsed_ms = Arc::new(AtomicU64::new(u64::MAX));
        let start = Instant::now();
        let fast_c = Arc::clone(&fast_elapsed_ms);

        let queue = DebouncedVcpQueue::with_writer(
            25,
            Arc::new(move |id, _cmd| {
                if id == "slow" {
                    thread::sleep(Duration::from_millis(220));
                } else {
                    fast_c.store(start.elapsed().as_millis() as u64, Ordering::SeqCst);
                }
                Ok(())
            }),
        );

        queue.enqueue("slow".into(), ddc_cmd(10, false));
        thread::sleep(Duration::from_millis(35));
        queue.enqueue("fast".into(), ddc_cmd(90, false));
        thread::sleep(Duration::from_millis(100));

        let elapsed = fast_elapsed_ms.load(Ordering::SeqCst);
        queue.shutdown();

        assert!(
            elapsed < 180,
            "fast monitor was blocked by slow monitor ({elapsed}ms)"
        );
    }

    #[test]
    fn shutdown_exits_cleanly() {
        let queue = DebouncedVcpQueue::with_writer(25, Arc::new(|_, _| Ok(())));
        queue.enqueue("mon-1".into(), ddc_cmd(40, false));
        queue.enqueue("mon-2".into(), ddc_cmd(60, false));
        queue.shutdown();
        assert!(queue.workers.lock().unwrap().is_empty());
    }
}
