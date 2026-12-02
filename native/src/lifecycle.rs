use crate::{
    commands::{Backend, METHODS},
    context::Context,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};

struct Worker {
    context: Context,
    backend: Backend,
    runtime: Runtime,
}
pub struct NativePlugin {
    gate: RwLock<()>,
    worker: Mutex<Option<Arc<Worker>>>,
    legacy_data: Option<std::path::PathBuf>,
}

impl Default for NativePlugin {
    fn default() -> Self {
        Self::new(crate::runtime::legacy_data_dir().ok())
    }
}

impl NativePlugin {
    pub fn new(legacy_data: Option<std::path::PathBuf>) -> Self {
        Self {
            gate: RwLock::new(()),
            worker: Mutex::new(None),
            legacy_data,
        }
    }
    pub fn invoke(&self, input: Value) -> Value {
        match self.execute(input) {
            Ok(data) => json!({"ok":true,"data":data}),
            Err(error) => json!({"ok":false,"error":error}),
        }
    }
    fn execute(&self, input: Value) -> Result<Value, String> {
        let method = input
            .get("method")
            .and_then(Value::as_str)
            .ok_or("Invalid native request.")?;
        if method == "__otools_shutdown__" {
            return self.shutdown();
        }
        if method == "poll_events" {
            return Ok(json!({"events":[]}));
        }
        if !METHODS.contains(&method) {
            return Err("Unknown method".into());
        }
        let _gate = self.gate.read().map_err(|_| "Native plugin unavailable.")?;
        let worker = {
            let mut slot = self
                .worker
                .lock()
                .map_err(|_| "Native plugin unavailable.")?;
            if slot.is_none() {
                let context = Context::from_request(&input, self.legacy_data.as_deref())?;
                let runtime = Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("appsign-native")
                    .enable_all()
                    .build()
                    .map_err(|_| "Cannot initialize native signing runtime.")?;
                let backend = Backend::new(context.data.clone(), context.engine());
                *slot = Some(Arc::new(Worker {
                    context,
                    backend,
                    runtime,
                }));
            }
            let worker = slot.as_ref().ok_or("Native plugin unavailable.")?.clone();
            worker.context.validate_request(&input)?;
            worker
        };
        worker.runtime.block_on(worker.backend.dispatch(
            method,
            input.get("payload").cloned().unwrap_or_else(|| json!({})),
        ))
    }
    fn shutdown(&self) -> Result<Value, String> {
        let _gate = self
            .gate
            .write()
            .map_err(|_| "Native plugin unavailable.")?;
        let mut slot = self
            .worker
            .lock()
            .map_err(|_| "Native plugin unavailable.")?;
        if let Some(worker) = slot.as_ref() {
            worker.runtime.block_on(worker.backend.jobs.shutdown())?;
        }
        if let Some(worker) = slot.take() {
            match Arc::try_unwrap(worker) {
                Ok(worker) => worker.runtime.shutdown_timeout(Duration::from_millis(250)),
                Err(worker) => {
                    *slot = Some(worker);
                    return Err("Native signing runtime is still busy.".into());
                }
            }
        }
        Ok(json!({"stopped":true}))
    }
}

impl Drop for NativePlugin {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}
