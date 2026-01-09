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
# proto-file: system/software_defined_vehicle/orchestration/src/distributed_config/protos/service_bundle_config.proto
# proto-message: ServiceBundleConfig

service_bundle_name: "{name}"
package_name: "{package_name}"

{{- for instance in instances}}
instance: "{instance}"
{{- endfor}}

state \{
  condition \{
    or \{
      power_state: "POWER_OFF_EXIT"
      power_state: "ON"
      power_state: "SUSPEND_TO_RAM_EXIT"
    }
  }

  instances_states \{
    {{- for instance in instances}}
    started: "{instance}"
    {{- endfor}}
  }
}


state \{
  condition \{
    or \{
      power_state: "SUSPEND_TO_RAM_ENTER"
      power_state: "WAIT_FOR_FINISH"
      power_state: "SUSPEND_TO_RAM_POST_FINISH"
    }
  }

  instances_states \{
    {{- for instance in instances}}
    created: "{instance}"
    {{- endfor}}
  }
}

state \{
  condition \{
    custom_state \{
      mode: "performance_control"
      state: "destroy"
    }
  }

  instances_states \{
    {{- for instance in instances}}
    destroyed: "{instance}"
    {{- endfor}}
  }
}