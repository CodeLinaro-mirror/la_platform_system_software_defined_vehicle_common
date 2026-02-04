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
//! This crate is the entry point for 3rd party service bundles developers

/// SDV communication stack
pub mod comms {
    pub use sdv_comms::*;
}

/// SDV diagnostics
pub mod diagnostics {

    /// SDV diagnostics api
    pub mod api {
        pub use diagnostics_v1_api::*;
    }

    pub use sdv_mw_rs_diag::*;
}

/// SDV lifecycle client
pub mod lifecycle {
    pub use sdv_lifecycle_client::*;
}

/// SDV log
pub mod log {
    pub use sdv_log::*;
}

/// SDV middleware
pub mod mw {
    pub use sdv_mw_local_comms::*;
    pub use sdv_mw_rs_comms::*;
    pub use sdv_mw_rs_sdv_comms::*;
    /// SDV middleware clientlib
    pub mod clientlib {
        pub use sdv_mw_clientlib::*;
    }
}

/// SDV status
pub mod status {
    pub use sdv_status_rs::*;
}

/// SDV tracing
pub mod tracing {
    pub use sdv_tracing::*;
}
