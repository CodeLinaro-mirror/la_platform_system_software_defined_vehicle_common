<!--
  Copyright (C) 2026 The Android Open Source Project

  Licensed under the Apache License, Version 2.0 (the "License");
  you may not use this file except in compliance with the License.
  You may obtain a copy of the License at

      http://www.apache.org/licenses/LICENSE-2.0

  Unless required by applicable law or agreed to in writing, software
  distributed under the License is distributed on an "AS IS" BASIS,
  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
  See the License for the specific language governing permissions and
  limitations under the License.
-->

# Performance Custom Mode Dispatcher

Sample used in performance evaluation to send custom mode `performance_control`
updates.

The service bundle is authorized to publish the performance custom mode through
the [orch_vm.textproto](orch_vm.textproto) orch config. This proto is a VM level
configuration and it's loaded by the orchestrator via the system property
`persist.sdv.orchestrator_config_path`.

New custom modes can be authorized to be sent by adding new `custom_mode` fields
to the [orch_vm.textproto](orch_vm.textproto).

## Usage

To run the sample, please make sure to first have an available cvd instance with
root access with:

```bash
cvd create
adb root && adb shell
```

### Usage #1

The sample can be started by running:

```bash
$ performance_custom_mode_dispatcher
```

You will then be prompt to send a new value for the `performance_control` custom
mode. For example: `create`, `destroy`.

### Usage #2

The value can also be provided directly when executing the sample, for example:

```bash
$ performance_custom_mode_dispatcher destroy
```

After that, you will be prompt to send values as desired, as in the
[Usage #1 case](#usage-1).
