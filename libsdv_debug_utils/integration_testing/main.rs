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
//! Creates binder connection implementing dump() via libsdv_debug_utils. Used as part of python e2e test
use sdv_debug_utils::{DebugBinderConnection, DumpStateReporter, ShellCommandHandler};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
const BINDER_AND_LOG_TAG: &str = "libsdv_debug_e2e_test";

fn main() {
    sdv_log::init_logger(BINDER_AND_LOG_TAG).expect("Could not init logger");
    let dm = DebugBinderConnection::initialize(
        "Binder used for libsdv_debug e2e testing",
        BINDER_AND_LOG_TAG,
    );
    let calculator = Arc::new(Calculator { calculator_state: AtomicI32::new(0) });
    dm.add_reporter("State reporter", Arc::downgrade(&calculator));
    dm.set_shell_command_handler(calculator);
    sdv_debug_utils::ProcessState::join_thread_pool();
}

struct Calculator {
    calculator_state: AtomicI32,
}
impl Calculator {
    fn handle_calculator_command(
        &self,
        arg: &str,
        out_file: &mut dyn std::io::Write,
        err_file: &mut dyn std::io::Write,
    ) -> std::result::Result<(), binder::StatusCode> {
        match arg {
            "add" => {
                let _ = writeln!(out_file, "Adding 1 to the calculator state");
                self.calculator_state.fetch_add(1, Ordering::Relaxed);
                let new_sum = self.calculator_state.load(Ordering::Relaxed);
                let _ = writeln!(out_file, "New sum: {}", new_sum);
                Ok(())
            }
            "sub" => {
                let _ = writeln!(out_file, "Subtracting 1 from the calculator state");
                self.calculator_state.fetch_sub(1, Ordering::Relaxed);
                let new_sum = self.calculator_state.load(Ordering::Relaxed);
                let _ = writeln!(out_file, "New sum: {}", new_sum);
                Ok(())
            }
            "get" => {
                let current_sum = self.calculator_state.load(Ordering::Relaxed);
                let _ = writeln!(out_file, "Current sum: {}", current_sum);
                Ok(())
            }
            "help" => {
                let _ = writeln!(out_file, "add - add 1 to the calculator state");
                let _ = writeln!(out_file, "sub - subtract 1 from the calculator state");
                let _ = writeln!(out_file, "get - get the current sum");
                Ok(())
            }
            _ => {
                let _ = writeln!(err_file, "Unknown command: {}", arg);
                Ok(())
            }
        }
    }
}
impl DumpStateReporter for Calculator {
    fn dump(
        &self,
        writer: &mut dyn std::io::Write,
        _args: &[&std::ffi::CStr],
    ) -> std::result::Result<(), std::io::Error> {
        writeln!(writer, "Current sum: {}", self.calculator_state.load(Ordering::Relaxed))
    }
}

impl ShellCommandHandler for Calculator {
    fn on_shell_command(
        &self,
        in_file: &mut dyn std::io::Read,
        out_file: &mut dyn std::io::Write,
        err_file: &mut dyn std::io::Write,
        args: &[&std::ffi::CStr],
    ) -> std::result::Result<(), binder::StatusCode> {
        if let Some(arg) = args.first() {
            if let Ok(arg_str) = arg.to_str() {
                self.handle_calculator_command(arg_str, out_file, err_file)?;
            }
        }

        use std::io::BufRead;
        let reader = std::io::BufReader::new(in_file);
        for line in reader.lines() {
            match line {
                Ok(l) => {
                    let trimmed = l.trim();
                    if !trimmed.is_empty() {
                        self.handle_calculator_command(trimmed, out_file, err_file)?;
                    }
                }
                Err(_) => break,
            }
        }
        Ok(())
    }
}
