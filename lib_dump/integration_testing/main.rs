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
//! Creates binder connection implementing dump() via libsdv_dump. Used as part of python e2e test
use sdv_dump::{DumpBinderConnection, DumpStateReporter};
use std::sync::Arc;
const BINDER_AND_LOG_TAG: &str = "sdvdump_e2e_test";

fn main() {
    sdv_log::init_logger(BINDER_AND_LOG_TAG).expect("Could not init logger");
    let dm = DumpBinderConnection::initialize(
        "Binder used for libsdv_dump e2e testing",
        BINDER_AND_LOG_TAG,
    );
    let state = Arc::new(DummyStatefulObject { state: true });
    dm.add_reporter("State reporter", &state);
    sdv_dump::ProcessState::join_thread_pool();
}

struct DummyStatefulObject {
    state: bool,
}
impl DumpStateReporter for DummyStatefulObject {
    fn dump(
        &self,
        writer: &mut dyn std::io::Write,
        _: &[&std::ffi::CStr],
    ) -> std::result::Result<(), std::io::Error> {
        writeln!(writer, "My state: {}", self.state)
    }
}
