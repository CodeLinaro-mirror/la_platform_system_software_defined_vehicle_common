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

# Reference image generator

Script for generating build modules for SDV "Performance" Image. To be used in
`aosp_cf_x86_64_sdv_core_perf` and `sdv_core_perf_arm64` targets to make our
performance benchmarks more close to what OEM will experience in production.

# Usage

## Build

```bash
m regenerator performance_image_generator
```

## Run script

```bash
performance_image_generator
```

This will execute generator tool with parameters specified in
.../performance_image/generator/config.textproto.

## Execute manual steps

Some post-run manual steps are required to include generated build modules into
the VM image. Script will provide the required steps in the `README.md` file in
the root of the `output_path` (specified in the configuration).
