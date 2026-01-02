{#- Copyright (C) 2026 The Android Open Source Project -#}
{#- -#}
{#- Licensed under the Apache License, Version 2.0 (the "License"); -#}
{#- you may not use this file except in compliance with the License. -#}
{#- You may obtain a copy of the License at -#}
{#- -#}
{#-     http://www.apache.org/licenses/LICENSE-2.0 -#}
{#- -#}
{#- Unless required by applicable law or agreed to in writing, software -#}
{#- distributed under the License is distributed on an "AS IS" BASIS, -#}
{#- WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. -#}
{#- See the License for the specific language governing permissions and -#}
{#- limitations under the License. -#}
// Copyright (C) 2026 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

package \{
    default_applicable_licenses: ["Android-Apache-2.0"],
}

rust_ffi_shared \{
    name: "liboem_performance_multi_service_bundle@static_linked",
    crate_name: "oem_performance_multi_service_bundle",
    srcs: ["lib.rs"],
    rustlibs: [
        "liboem_performance_service_bundle",
        "libsdv_lifecycle_client_rust",
    ],
    apex_available: [
        "//apex_available:platform",
        "//apex_available:anyapex",
    ],
    prefer_rlib: true,
    ld_flags: ["-Wl,--no-as-needed"],
    product_specific: true,
    min_sdk_version: "34",
}

rust_ffi_shared \{
    name: "liboem_performance_multi_service_bundle",
    crate_name: "oem_performance_multi_service_bundle",
    srcs: ["lib.rs"],
    rustlibs: [
        "liboem_performance_service_bundle",
        "libsdv_lifecycle_client_rust",
    ],
    apex_available: [
        "//apex_available:platform",
        "//apex_available:anyapex",
    ],
    prefer_rlib: false,
    ld_flags: ["-Wl,--no-as-needed"],
    product_specific: true,
    min_sdk_version: "34",
}
