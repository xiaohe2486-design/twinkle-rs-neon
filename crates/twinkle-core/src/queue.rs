//! Per-monitor latest-value coalescing (debounced) worker queue.
//!
//! DDC/CI writes take 40–100ms+ per command. When a user drags a UI slider at 60Hz,
//! a naive FIFO queue causes severe lag ("slow-motion brightness replay").
//! This queue merges rapid updates for the same `(monitor_id, VcpCode)` key,
//! debouncing for `debounce_ms` (default 60ms) and only sending the latest value.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tracing::{debug, warn};

use crate::ddc;
use crate::monitor::{MonitorBackend, VcpCode};
use crate::wmi_brightness;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CommandKey {
    monitor_id: String,
    code: VcpCode,
}

#[derive(Debug, Clone)]
struct PendingWrite {
    backend: MonitorBackend,
    value: u32,
    scheduled_at: Instant,
}

struct QueueState {
    pending: HashMap<CommandKey, PendingWrite>,
    shutdown: bool,
}

/// Thread-safe, non-blocking dispatcher for hardware brightness & VCP updates.
#[derive(Clone)]
pub struct DebouncedVcpQueue {
    inner: Arc<(Mutex<QueueState>, Condvar)>,
    debounce: Duration,
}

impl DebouncedVcpQueue {
    /// Spawns the background hardware writer thread with the given debounce window.
    pub fn new(debounce_ms: u64) -> Self {
        let debounce = Duration::from_millis(debounce_ms.clamp(25, 250));
        let inner = Arc::new((
            Mutex::new(QueueState {
                pending: HashMap::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));

        let worker_inner = Arc::clone(&inner);
        thread::Builder::new()
            .name("twinkle-vcp-writer".to_string())
            .spawn(move || worker_loop(worker_inner, debounce))
            .expect("failed to spawn twinkle-vcp-writer thread");

        Self { inner, debounce }
    }

    /// Enqueues a VCP/brightness write. Returns immediately without blocking UI/IPC.
    /// Any previously queued write for the same `(monitor_id, code)` is overwritten.
    pub fn enqueue(
        &self,
        monitor_id: String,
        backend: MonitorBackend,
        code: VcpCode,
        value: u32,
    ) {
        let (lock, cvar) = &*self.inner;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.pending.insert(
            CommandKey { monitor_id, code },
            PendingWrite {
                backend,
                value,
                scheduled_at: Instant::now() + self.debounce,
            },
        );
        cvar.notify_one();
    }

    /// Signals the background worker to exit cleanly.
    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.inner;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.shutdown = true;
        cvar.notify_all();
    }
}

fn worker_loop(inner: Arc<(Mutex<QueueState>, Condvar)>, _debounce: Duration) {
    let (lock, cvar) = &*inner;
    loop {
        let due_batch: Vec<(CommandKey, PendingWrite)> = {
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if state.shutdown {
                    return;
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

                // Drain all entries whose debounce window has elapsed
                let ready_keys: Vec<CommandKey> = state
                    .pending
                    .iter()
                    .filter(|(_, p)| p.scheduled_at <= now)
                    .map(|(k, _)| k.clone())
                    .collect();

                let mut batch = Vec::with_capacity(ready_keys.len());
                for k in ready_keys {
                    if let Some(v) = state.pending.remove(&k) {
                        batch.push((k, v));
                    }
                }
                break batch;
            }
        };

        for (key, item) in due_batch {
            debug!(
                "Applying {:?} VCP {:?} = {} on {}",
                item.backend, key.code, item.value, key.monitor_id
            );
            let result = match item.backend {
                MonitorBackend::DdcCi => {
                    ddc::set_vcp_feature(&key.monitor_id, key.code, item.value)
                }
                MonitorBackend::Wmi => {
                    if key.code == VcpCode::Brightness {
                        wmi_brightness::set_wmi_brightness(&key.monitor_id, item.value)
                    } else {
                        Ok(())
                    }
                }
            };
            if let Err(e) = result {
                warn!("Hardware VCP write failed for {}: {}", key.monitor_id, e);
            }
        }
    }
}
