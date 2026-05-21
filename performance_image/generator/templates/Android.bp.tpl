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

apex \{
    name: "{package_name}",
    manifest: "apex_manifest.json",
    key: "{package_name}.key",
    certificate: ":{package_name}.certificate",
    file_contexts: "file_contexts",
    prebuilts: [
        "{package_name}.manifest",
        "{package_name}.linker-config",
        {{- for bundle in bundles}}
        "{package_name}.{bundle.name}.permissions",
        "{package_name}.{bundle.name}.orch_config",
        "{package_name}.{bundle.name}.health_config",
        {{- endfor}}
    ],
    native_shared_libs: [
        "{lib_name}",
    ],
    product_specific: true,
    updatable: true,
    min_sdk_version: "35",
}

apex_key \{
    name: "{package_name}.key",
    public_key: "{package_name}.avbpubkey",
    private_key: "{package_name}.pem",
}

android_app_certificate \{
    name: "{package_name}.certificate",
    certificate: "{package_name}",
}

prebuilt_etc \{
    name: "{package_name}.manifest",
    src: "sdv_service_bundles_manifest.textproto",
    filename: "sdv_service_bundles_manifest.textproto",
    installable: false,
    visibility: ["//visibility:private"],
}

{{- for bundle in bundles}}

prebuilt_etc \{
    name: "{package_name}.{bundle.name}.orch_config",
    src: "config/{bundle.name}/orchestration.textproto",
    sub_dir: "{bundle.name}",
    filename: "orchestration.textproto",
    installable: false,
}

prebuilt_etc \{
    name: "{package_name}.{bundle.name}.permissions",
    src: "permissions.textproto",
    sub_dir: "{bundle.name}",
    filename: "permissions.textproto",
    installable: false,
}

prebuilt_etc \{
    name: "{package_name}.{bundle.name}.health_config",
    src: "config/{bundle.name}/health_configuration.textproto",
    sub_dir: "{bundle.name}",
    filename: "health_configuration.textproto",
    installable: false,
}

{{- endfor}}

// The linker config to allow libraries for the apex to be linkable.
linker_config \{
    name: "{package_name}.linker-config",
    src: "linker.config.json",
    installable: false,
}
