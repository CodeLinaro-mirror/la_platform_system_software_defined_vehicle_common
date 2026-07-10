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
//! A thin wrapper library around binder connection api, allowing to:
//!  - observe agent state for dumpsys reporting without influencing its state or its lifecycle
//!  - handle shell commands (arbitrary agent-specific CLI)
pub use binder::ProcessState;
use google_sdv_agent::aidl::google::sdv::agent::ISdvAgent::{BnSdvAgent, ISdvAgent};
use log::warn;
use std::{
    ffi::CStr,
    fmt::Display,
    io::{Error, Write},
    sync::{Arc, Mutex, Weak},
};

/// Allows adding of an arbitrary number of state reporters to the
/// dump report, without affecting the lifecycle of the state reporters themselves.
/// Uses a Vec structure internally to provide consistent order of reporters in final dump report.
/// Also allows handling of shell commands via a registered callback.
pub struct DebugManager {
    reporters: Mutex<Vec<(&'static str, Weak<dyn DumpStateReporter>)>>,
    fqin: Mutex<Option<String>>,
    name: &'static str,
    status: Mutex<Option<&'static str>>,
    shell_command_handler: Mutex<Option<Arc<dyn ShellCommandHandler>>>,
}

/// Trait allows arbitrary objects to report state as part of a dumpsys report
pub trait DumpStateReporter: Send + Sync {
    /// Called when underlying DebugBinder.dump() method is called, as a result of a dumpsys request
    fn dump(&self, writer: &mut dyn Write, args: &[&CStr]) -> Result<(), Error>;
}

/// Trait for handling shell commands forwarded from binder.
pub trait ShellCommandHandler: Send + Sync {
    /// Handles a shell command.
    fn on_shell_command(
        &self,
        in_file: &mut dyn std::io::Read,
        out_file: &mut dyn std::io::Write,
        err_file: &mut dyn std::io::Write,
        args: &[&std::ffi::CStr],
    ) -> Result<(), binder::StatusCode>;
}

impl DebugManager {
    /// Constructor
    pub fn new(agent_name: &'static str) -> Self {
        DebugManager {
            name: agent_name,
            status: None.into(),
            fqin: None.into(),
            reporters: Mutex::new(Vec::new()),
            shell_command_handler: Mutex::new(None),
        }
    }

    /// Allows agent to optionally report arbitrary state
    pub fn set_agent_state(&self, state: &'static str) {
        *self.status.lock().unwrap() = Some(state);
    }

    /// Allows agent to optionally report their fqin
    pub fn set_self_fqin(&self, fqin: String) {
        *self.fqin.lock().unwrap() = Some(fqin);
    }

    /// Add DumpStateReporter to DebugManager
    pub fn add_reporter(
        &self,
        name_tag: &'static str,
        reporter: &Arc<impl DumpStateReporter + 'static>,
    ) {
        let mut reporters = self.reporters.lock().unwrap();
        let weak_ref_reporter = Arc::downgrade(reporter) as Weak<dyn DumpStateReporter>;
        reporters.push((name_tag, weak_ref_reporter));
    }

    /// Set shell command handler
    pub fn set_shell_command_handler(&self, handler: Arc<dyn ShellCommandHandler>) {
        *self.shell_command_handler.lock().unwrap() = Some(handler);
    }

    /// Handle shell command
    pub fn shell_command(
        &self,
        in_file: &mut dyn std::io::Read,
        out_file: &mut dyn std::io::Write,
        err_file: &mut dyn std::io::Write,
        args: &[&std::ffi::CStr],
    ) -> Result<(), binder::StatusCode> {
        if let Some(handler) = self.shell_command_handler.lock().unwrap().as_ref() {
            handler.on_shell_command(in_file, out_file, err_file, args)
        } else {
            let _ = writeln!(err_file, "Shell commands are not supported by this entity");
            Ok(())
        }
    }

    /// Dump the SDV agent stats.
    pub fn dump(&self, writer: &mut dyn Write, args: &[&CStr]) -> Result<(), binder::StatusCode> {
        let delimiter = b"----------------\n";
        let _ = writeln!(writer, "AGENT NAME: {}", self.name);
        let _ = {
            let fqin = self.fqin.lock().unwrap();
            let fqin_report = if let Some(f) = fqin.as_ref() { f } else { "UNTRACKED" };
            writeln!(writer, "AGENT FQIN: {fqin_report}")
        };
        let _ = {
            let status = self.status.lock().unwrap();
            let status_report = if let Some(s) = status.as_ref() { s } else { "UNTRACKED" };
            writeln!(writer, "AGENT STATE: {status_report}")
        };
        let _ = writer.write(delimiter);
        let _ = writer.write(delimiter);
        let _ = writeln!(writer, "INTERNAL STATE REPORTERS:\n");

        self.reporters.lock().unwrap().retain(|(name, reporter)| match reporter.upgrade() {
            Some(reporter) => {
                let _ = writeln!(writer, "*NAME: {name}\n*REPORT:");
                let _ = reporter.dump(writer, args);
                let _ = writer.write(delimiter);
                true
            }
            None => false,
        });
        Ok(())
    }
}

struct DebugBinder {
    manager: Arc<DebugManager>,
}

impl<T: Display + Send + Sync> DumpStateReporter for T {
    fn dump(&self, writer: &mut dyn Write, _args: &[&CStr]) -> Result<(), Error> {
        write!(writer, "{self}")
    }
}

/// Entry point to dumpsys setup
pub struct DebugBinderConnection {}
impl DebugBinderConnection {
    /// Creates binder connection accepting dump() requests.
    /// Binder connection persists until agent's process is destroyed.
    /// Input: dump_report_title, first entry in dump report.
    /// binder_id_suffix: suffix of identifier of the underlying binder ipc. Must match service's SELinux policies
    /// Return: DebugManager, allowing agent to report state via dumpsys mechanism
    /// NOTE: library consumer should binder::start_thread_pool() for dump requests to be served
    pub fn initialize(
        dump_report_title: &'static str,
        binder_id_suffix: &'static str,
    ) -> Arc<DebugManager> {
        let manager = Arc::new(DebugManager::new(dump_report_title));
        let binder = DebugBinder { manager: manager.clone() };
        let defaults = binder::BinderFeatures::default();
        let binder_service = BnSdvAgent::new_binder(binder, defaults);
        let mut binder_id = DEBUG_BINDER_ID_PREFIX.to_owned();
        binder_id.push_str(binder_id_suffix);
        let res = binder::add_service(&binder_id, binder_service.as_binder());
        if let Err(e) = res {
            warn!("DebugBinderConnection binder::add_service Error: {e:#?}");
        }
        manager
    }
}

const DEBUG_BINDER_ID_PREFIX: &str = "com.google.sdv.ISdvAgent/";
impl ISdvAgent for DebugBinder {}
impl binder::Interface for DebugBinder {
    fn dump(&self, writer: &mut dyn Write, args: &[&CStr]) -> Result<(), binder::StatusCode> {
        self.manager.dump(writer, args)
    }

    fn shell_command(
        &self,
        in_file: &mut dyn std::io::Read,
        out_file: &mut dyn std::io::Write,
        err_file: &mut dyn std::io::Write,
        args: &[&std::ffi::CStr],
    ) -> Result<(), binder::StatusCode> {
        self.manager.shell_command(in_file, out_file, err_file, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use binder::Interface;
    struct StringWriter {
        output: String,
    }
    impl Write for StringWriter {
        fn write(&mut self, buf: &[u8]) -> std::result::Result<usize, std::io::Error> {
            self.output.push_str(std::str::from_utf8(buf).unwrap());
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::result::Result<(), std::io::Error> {
            self.output.clear();
            Ok(())
        }
    }

    #[test]
    fn test_state_reporter_reporting() {
        //GIVEN
        let expected_report = "State as text";
        struct SimpleReporter<'a>(&'a str);
        impl DumpStateReporter for SimpleReporter<'_> {
            fn dump(&self, writer: &mut dyn Write, _args: &[&CStr]) -> Result<(), Error> {
                write!(writer, "{}", self.0)
            }
        }
        let reporter = SimpleReporter(expected_report);
        let mut writer = StringWriter { output: String::new() };

        //WHEN
        reporter.dump(&mut writer, &[]).unwrap();

        //THEN
        assert_eq!(writer.output, expected_report);
    }

    #[test]
    fn test_dump_binder_reporting() {
        //GIVEN
        let expected_agent_name = "trendy_agent";
        let expected_report_1 = "FOO";
        let expected_reporter_name_1 = "Foo";
        let expected_report_2 = "BAR";
        let expected_reporter_name_2 = "Bar";
        let expected_agent_state = "In the middle of computing something";
        struct SimpleReporter<'a>(&'a str);
        impl DumpStateReporter for SimpleReporter<'_> {
            fn dump(&self, writer: &mut dyn Write, _args: &[&CStr]) -> Result<(), Error> {
                write!(writer, "{}", self.0)
            }
        }
        let manager = Arc::new(DebugManager::new(expected_agent_name));
        let binder = DebugBinder { manager: Arc::clone(&manager) };

        let reporter_1 = Arc::new(SimpleReporter(expected_report_1));
        let reporter_2 = Arc::new(SimpleReporter(expected_report_2));
        manager.add_reporter(expected_reporter_name_1, &reporter_1);
        manager.add_reporter(expected_reporter_name_2, &reporter_2);
        manager.set_agent_state(expected_agent_state);

        let mut writer = StringWriter { output: String::new() };

        //WHEN
        binder.dump(&mut writer, &[]).unwrap();

        //THEN
        assert!(writer.output.contains(expected_agent_name));
        assert!(writer.output.contains(expected_agent_state));
        assert!(writer.output.contains(expected_reporter_name_1));
        assert!(writer.output.contains(expected_report_1));
        assert!(writer.output.contains(expected_reporter_name_2));
        assert!(writer.output.contains(expected_report_2));
    }

    #[test]
    fn test_dropped_reporter() {
        // GIVEN
        struct SimpleReporter(&'static str);
        impl DumpStateReporter for SimpleReporter {
            fn dump(&self, writer: &mut dyn Write, _args: &[&CStr]) -> Result<(), Error> {
                write!(writer, "{}", self.0)
            }
        }

        let expected_agent_name = "test_agent";
        let manager = Arc::new(DebugManager::new(expected_agent_name));
        let binder = DebugBinder { manager: Arc::clone(&manager) };
        let mut writer = StringWriter { output: String::new() };
        let reporter = Arc::new(SimpleReporter("SHOULD_NOT_BE_SHOWN"));
        manager.add_reporter("TemporaryReporter", &reporter);

        // WHEN
        binder.dump(&mut writer, &[]).unwrap();

        // THEN
        assert!(writer.output.contains("TemporaryReporter"));
        assert!(writer.output.contains("SHOULD_NOT_BE_SHOWN"));
        assert!(writer.output.contains(expected_agent_name));

        // Drop the reporter
        writer.output.clear();
        drop(reporter);

        // WHEN
        binder.dump(&mut writer, &[]).unwrap();

        // THEN
        assert!(!writer.output.contains("TemporaryReporter"));
        assert!(!writer.output.contains("SHOULD_NOT_BE_SHOWN"));
        assert!(writer.output.contains(expected_agent_name));
    }

    #[test]
    fn test_shell_command_no_handler() {
        // GIVEN
        let manager = DebugManager::new("test_agent");
        let mut in_file = std::io::Cursor::new(vec![]);
        let mut out_file = std::io::Cursor::new(vec![]);
        let mut err_file = std::io::Cursor::new(vec![]);

        // WHEN
        let result = manager.shell_command(&mut in_file, &mut out_file, &mut err_file, &[]);

        // THEN
        assert!(result.is_ok());
        let err_output = String::from_utf8(err_file.into_inner()).unwrap();
        assert!(err_output.contains("Shell commands are not supported by this entity"));
    }

    struct MockShellCommandHandler {
        called: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }
    impl ShellCommandHandler for MockShellCommandHandler {
        fn on_shell_command(
            &self,
            _in_file: &mut dyn std::io::Read,
            _out_file: &mut dyn std::io::Write,
            _err_file: &mut dyn std::io::Write,
            _args: &[&std::ffi::CStr],
        ) -> Result<(), binder::StatusCode> {
            self.called.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }
    }

    #[test]
    fn test_shell_command_with_handler() {
        // GIVEN
        let manager = DebugManager::new("test_agent");
        let called = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handler = Arc::new(MockShellCommandHandler { called: std::sync::Arc::clone(&called) });
        manager.set_shell_command_handler(handler);

        let mut in_file = std::io::Cursor::new(vec![]);
        let mut out_file = std::io::Cursor::new(vec![]);
        let mut err_file = std::io::Cursor::new(vec![]);

        // WHEN
        let result = manager.shell_command(&mut in_file, &mut out_file, &mut err_file, &[]);

        // THEN
        assert!(result.is_ok());
        assert!(called.load(std::sync::atomic::Ordering::Relaxed));
    }
}
