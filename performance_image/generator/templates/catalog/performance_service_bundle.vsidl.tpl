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
# proto-file: //system/software_defined_vehicle/vsidl/language/src/protos/sdv/vsidl/v1/syntax.proto
# proto-message: VsidlEntry

package: "com.android.sdv.performance"

# Defining a service bundle sample which
# - Registers at the local health monitor for service heartbeat monitoring.
# - Publishes service heartbeats locally.
# - Registers a publisher and subscriber to the performance unit type.
service_bundle \{
  name: "PerformanceServiceBundle"

  # Service bundle should register at HM for service heartbeat monitoring.
  client \{
    service: "com.android.sdv.health.HealthMonitorRegistrationService"
    channel: "health-monitor-registration-service"
  }

  # Only local HealthMonitor should be allowed to read service heartbeats.
  publisher \{
    message: "com.android.sdv.health.ServiceHeartbeat"
    topic: "service-heartbeat"
    capacity: 2
  }

  publisher \{
    message: "com.android.sdv.performance.unit_type_owner.Performance"
    topic: "performance-stress-test-topic"
    capacity: 2
  }

  subscriber \{
    message: "com.android.sdv.performance.unit_type_owner.Performance"
    topic: "performance-stress-test-topic"
  }
}
