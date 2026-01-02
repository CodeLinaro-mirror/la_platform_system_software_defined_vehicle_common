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
# Copyright (C) 2026 The Android Open Source Project
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
# proto-file: //system/software_defined_vehicle/core_services/service_bundles_registry/proto/sdv_service_bundles_manifest.proto
# proto-message: SdvServiceBundleManifestEntry

{{for bundle in bundles}}
sdv_service_bundle_metadata \{
    name: "{bundle.name}"
    version_number: 1
    version_name: "1"
    native_library_path: "lib64/{lib_name}.so"
    orchestration_config_path: "etc/{bundle.name}/orchestration.textproto"
    access_control_list_policy_path: "etc/{bundle.name}/acl.textproto"
    health_config_path: "etc/{bundle.name}/health_configuration.textproto"
}
{{endfor-}}
