/*
 * Copyright (C) 2026 The Android Open Source Project
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
//! DumpStateReporter implementation of well known objects, to avoid
//! code duplication in lib consumers
use crate::DumpStateReporter;
use std::ffi::CStr;
use std::io::Error;
use std::io::Write;

/// A simple transparent wrapper around `tokio::runtime::Handle` that allows it to participate in dumpsys
pub struct TokioRuntimeReporter(tokio::runtime::Handle);

impl TokioRuntimeReporter {
    /// Creates a new TokioRuntimeReporter
    pub fn new(handle: tokio::runtime::Handle) -> Self {
        Self(handle)
    }
}

impl DumpStateReporter for TokioRuntimeReporter {
    fn dump(&self, writer: &mut dyn Write, _args: &[&CStr]) -> Result<(), Error> {
        let handle = &self.0;
        writeln!(writer, "Runtime ID: {}", handle.id())?;
        if let Some(name) = handle.name() {
            writeln!(writer, "Runtime Name: {name}")?;
        }
        let metrics = handle.metrics();
        writeln!(writer, "Active Tasks: {}", metrics.num_alive_tasks())?;
        writeln!(writer, "Total Workers: {}", metrics.num_workers())?;
        writeln!(writer, "Global Queue Depth: {}", metrics.global_queue_depth())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::thread;

    use crate::DebugManager;

    #[test]
    fn test_tokio_metrics_reporter_outside_tokio_context() {
        let rt =
            tokio::runtime::Builder::new_current_thread().name("Test Runtime").build().unwrap();
        let handle = rt.handle().clone();

        let manager = DebugManager::new("test_agent");
        let reporter = std::sync::Arc::new(TokioRuntimeReporter::new(handle));
        manager.add_reporter("Tokio Runtime Metrics", std::sync::Arc::downgrade(&reporter));

        let output = thread::spawn(move || {
            let mut writer = Vec::new();
            manager.dump(&mut writer, &[]).unwrap();
            String::from_utf8(writer).unwrap()
        })
        .join()
        .unwrap();

        assert!(output.contains("Runtime Name: Test Runtime"));
        assert!(output.contains("Runtime ID:"));
        assert!(output.contains("Active Tasks:"));
        assert!(output.contains("Total Workers:"));
        assert!(output.contains("Global Queue Depth:"));
    }
}
