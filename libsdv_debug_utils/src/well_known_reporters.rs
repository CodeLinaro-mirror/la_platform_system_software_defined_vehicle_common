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

/// newtype pattern for tokio::runtime::Handle
pub struct TokioRuntimeMetricsReporter {
    handle: tokio::runtime::Handle,
}

impl DumpStateReporter for TokioRuntimeMetricsReporter {
    fn dump(&self, writer: &mut dyn Write, _args: &[&CStr]) -> Result<(), Error> {
        let metrics = self.handle.metrics();
        writeln!(writer, "Runtime ID: {}", self.handle.id())?;
        if let Some(name) = self.handle.name() {
            writeln!(writer, "Runtime Name: {name}")?;
        }
        writeln!(writer, "Active Tasks: {}", metrics.num_alive_tasks())?;
        writeln!(writer, "Total Workers: {}", metrics.num_workers())?;
        writeln!(writer, "Global Queue Depth: {}", metrics.global_queue_depth())?;
        Ok(())
    }
}
