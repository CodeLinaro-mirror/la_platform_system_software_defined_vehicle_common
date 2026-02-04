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
//! Generation for performance

use std::path::PathBuf;

use crate::path_from_perf_image_root;
use crate::write_bytes_to_file;
use crate::ImageContext;
use std::fs;
use std::process::{Command, Stdio};
use tinytemplate::TinyTemplate;

pub fn generate(
    tt: &TinyTemplate,
    output_path: PathBuf,
    image_ctx: &ImageContext,
) -> anyhow::Result<()> {
    fs::create_dir_all(&output_path).expect("Unable to create output directory");

    write_bytes_to_file(
        tt.render("catalog/Android.bp", &image_ctx)?.as_bytes(),
        &output_path.join("Android.bp"),
    )?;
    write_bytes_to_file(
        tt.render("catalog/CATALOG_UPDATE", &image_ctx)?.as_bytes(),
        &output_path.join("CATALOG_UPDATE"),
    )?;
    write_bytes_to_file(
        tt.render("catalog/perf_message.proto", &image_ctx)?.as_bytes(),
        &output_path.join("perf_message.proto"),
    )?;
    write_bytes_to_file(
        tt.render("catalog/performance_service_bundle.vsidl", &image_ctx)?.as_bytes(),
        &output_path.join("performance_service_bundle.vsidl"),
    )?;
    write_bytes_to_file(
        tt.render("catalog/performance_unit_type_owner_service_bundle.vsidl", &image_ctx)?
            .as_bytes(),
        &output_path.join("performance_unit_type_owner_service_bundle.vsidl"),
    )?;

    run_vsidlc();

    Ok(())
}

fn run_vsidlc() {
    let exit_code = Command::new("regenerator")
        .args(["--root", &path_from_perf_image_root("generated").display().to_string()])
        .stdout(Stdio::inherit())
        .spawn()
        .unwrap_or_else(|_| panic!("Failed to execute command: VSIDLC"))
        .wait()
        .unwrap_or_else(|_| panic!("Failed to wait for command: VSIDLC"));

    if !exit_code.success() {
        panic!("Command execution failed: VSIDLC")
    }
}
