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
//! performance setup generator

mod catalog;
mod gen_key_utils;

use crate::gen_key_utils::create_pk8;
use crate::gen_key_utils::create_public_key;
use crate::gen_key_utils::create_x509;
use crate::gen_key_utils::extract_public_key;
use anyhow::anyhow;
use performance_image_generator_proto::config::Config;
use protobuf::text_format;
use serde_derive::Serialize;
use std::path::Path;
use std::path::PathBuf;
use std::{env, fs};
use tinytemplate::TinyTemplate;

#[derive(Serialize)]
struct ImageContext {
    apexes: Vec<ApexContext>,
}

#[derive(Serialize)]
struct ApexContext {
    package_name: String,
    bundles: Vec<BundleContext>,
    lib_name: String,
}

#[derive(Serialize)]
struct BundleContext {
    name: String,
    package_name: String,
    instances: Vec<String>,
}

fn get_build_root() -> String {
    env::var("ANDROID_BUILD_TOP")
        .expect("${ANDROID_BUILD_TOP} is missing. Was the Android target lunched?")
}

fn path_from_perf_image_root(suffix_path: &str) -> PathBuf {
    Path::new(&get_build_root())
        .join("system/software_defined_vehicle/common/performance_image")
        .join(suffix_path)
}

fn get_image_configuration() -> Config {
    text_format::parse_from_str::<Config>(
        fs::read_to_string(path_from_perf_image_root("generator/config.textproto"))
            .unwrap()
            .as_str(),
    )
    .unwrap_or_else(|_| panic!("Failed to parse catalog config"))
}

fn import_templates(tt: &mut TinyTemplate, templates_dir: PathBuf) -> anyhow::Result<()> {
    walkdir::WalkDir::new(templates_dir.clone())
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "tpl"))
        .try_for_each(|e| -> anyhow::Result<()> {
            let path = e.path();
            let relative_path = path
                .strip_prefix(&templates_dir)
                .map_err(|_| anyhow!("Failed to strip prefix for {:?}", path))?;
            let name = relative_path
                .to_str()
                .ok_or_else(|| anyhow!("Non-UTF8 path {:?}", relative_path))?
                .strip_suffix(".tpl")
                .ok_or_else(|| anyhow!("Missing .tpl suffix for {:?}", relative_path))?
                .to_string()
                .leak::<'static>();

            let content = fs::read_to_string(path)
                .map_err(|err| anyhow!("Failed to read template {:?}: {}", path, err))?
                .leak::<'static>();

            tt.add_template(name, content)
                .map_err(|err| anyhow!("Failed to parse template {:?}: {}", path, err))?;

            Ok(())
        })?;

    Ok(())
}

fn main() -> anyhow::Result<()> {
    let config = get_image_configuration();
    let output_path = path_from_perf_image_root(&config.output_path);

    let mut tt = TinyTemplate::new();
    import_templates(&mut tt, path_from_perf_image_root("generator/templates"))?;

    let image_ctx = ImageContext {
        apexes: (0..config.apex_count)
            .map(|i| format!("com.android.sdv.performance.apex{i}"))
            .map(|package_name| ApexContext {
                package_name: package_name.clone(),
                lib_name: if config.prefer_rlib {
                    "liboem_performance_multi_service_bundle@static_linked".to_string()
                } else {
                    "liboem_performance_multi_service_bundle".to_string()
                },
                bundles: (0..config.bundles_per_apex)
                    .map(|i| format!("ServiceBundle{i}"))
                    .map(|name| BundleContext {
                        name: name.clone(),
                        package_name: package_name.clone(),
                        instances: (0..config.instances_per_bundle)
                            .map(|i| format!("instance{i}"))
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
    };

    write_bytes_to_file(
        tt.render("README.md", &image_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("README.md")),
    )?;

    generate_multi_bundle_lib_src(&tt, output_path.join("multi_bundle"), &image_ctx)?;

    for apex_ctx in &image_ctx.apexes {
        generate_apex(&tt, output_path.join(apex_ctx.package_name.clone()), apex_ctx)?;
    }

    catalog::generate(&tt, output_path.join("catalog"), &image_ctx)?;

    Ok(())
}

fn generate_multi_bundle_lib_src(
    tt: &TinyTemplate,
    output_path: PathBuf,
    image_ctx: &ImageContext,
) -> anyhow::Result<()> {
    //multi_bundle_lib generation assumes each performace apex contains identical number of bundles
    let apex_ctx = &image_ctx.apexes.first().ok_or(anyhow!("No apexes found"))?;

    fs::create_dir_all(&output_path).expect("Unable to create multi_bundle output directory");

    write_bytes_to_file(
        tt.render("multi_bundle/Android.bp", apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("Android.bp")),
    )?;
    write_bytes_to_file(
        tt.render("multi_bundle/lib.rs", apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("lib.rs")),
    )
}

fn generate_apex(
    tt: &TinyTemplate,
    output_path: PathBuf,
    apex_ctx: &ApexContext,
) -> anyhow::Result<()> {
    fs::create_dir_all(&output_path).expect("Unable to create output directory");

    // Avoid regenerating keys if not required.
    if !output_path.join(format!("{0}.avbpubkey", apex_ctx.package_name)).exists() {
        create_public_key(&apex_ctx.package_name, &output_path);
        extract_public_key(&apex_ctx.package_name, &output_path);
        create_x509(&apex_ctx.package_name, &output_path);
        create_pk8(&apex_ctx.package_name, &output_path);
    }

    write_bytes_to_file(
        tt.render("Android.bp", &apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("Android.bp")),
    )?;
    write_bytes_to_file(
        tt.render("sdv_service_bundles_manifest.textproto", &apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("sdv_service_bundles_manifest.textproto")),
    )?;
    write_bytes_to_file(
        tt.render("permissions.textproto", &apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("permissions.textproto")),
    )?;
    write_bytes_to_file(
        tt.render("apex_manifest.json", &apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("apex_manifest.json")),
    )?;
    write_bytes_to_file(
        tt.render("file_contexts", &apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("file_contexts")),
    )?;
    write_bytes_to_file(
        tt.render("linker.config.json", &apex_ctx)?.as_bytes(),
        &PathBuf::from(&output_path.join("linker.config.json")),
    )?;

    for (idx, bundle_ctx) in apex_ctx.bundles.iter().enumerate() {
        write_bytes_to_file(
            tt.render("orchestration.textproto", &bundle_ctx)?.as_bytes(),
            &PathBuf::from(
                &output_path.join(format!("config/{}/orchestration.textproto", bundle_ctx.name)),
            ),
        )?;
        let mut template = "health_configuration1.textproto";
        if idx % 2 == 1 {
            template = "health_configuration2.textproto";
        }
        write_bytes_to_file(
            tt.render(template, &bundle_ctx)?.as_bytes(),
            &PathBuf::from(
                &output_path
                    .join(format!("config/{}/health_configuration.textproto", bundle_ctx.name)),
            ),
        )?;
    }

    Ok(())
}

/// Writes the content to the file with path, if content is different
fn write_bytes_to_file(content: &[u8], path: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(
        path.parent().unwrap_or_else(|| panic!("Parent directory for {} path", path.display())),
    )?;

    // Skips if the same content already exists in the path.
    if let Ok(existing_content) = fs::read(path) {
        if existing_content == content {
            return Ok(());
        }
    }
    Ok(fs::write(path, content)?)
}
