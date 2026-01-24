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

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

pub fn extract_public_key(package_name: &str, apex_dir: &Path) {
    println!("Generating avb pub key.");
    let avbtool_binary = find_binary("avbtool").unwrap();
    let output = Command::new(avbtool_binary)
        .arg("extract_public_key")
        .arg("--key")
        .arg(format!("{}/{}.pem", apex_dir.to_string_lossy(), package_name))
        .arg("--output")
        .arg(format!("{}/{}.avbpubkey", apex_dir.to_string_lossy(), package_name))
        .output()
        .expect("Unable to generate avb_pubkey. Please make sure 'avbtool' binary exists.");
    if !output.status.success() {
        println!("No success extracting public key:\n{output:?}.");
    } else {
        println!("Successfully extracting public key.");
    }
}

pub fn create_x509(package_name: &str, apex_dir: &Path) {
    println!("Creating x509 pem...");

    let config =
        format!("/C=US/ST=California/L=Mountain View/O=Google Inc./OU=Android/CN={package_name}");

    let output = Command::new("openssl")
        .current_dir(format!("{}", apex_dir.to_string_lossy()))
        .arg("req")
        .arg("-new")
        .arg("-x509")
        .arg("-sha256")
        .arg("-subj")
        .arg(config)
        .arg("-days")
        .arg("999999")
        .arg("-keyout")
        .arg("key.pem")
        .arg("-out")
        .arg(format!("{package_name}.x509.pem"))
        .arg("-nodes")
        .arg("-newkey")
        .arg("rsa:4096")
        .output()
        .expect("Unable to generate x509 pem. Please make sure 'openssl' is available for use.");
    if !output.status.success() {
        println!("No success creating x509 pem:\n{output:?}");
    } else {
        println!("Successfully created x509 pem.");
    }
}

pub fn create_pk8(package_name: &str, apex_dir: &Path) {
    println!("Creating pk8...");

    let output = Command::new("openssl")
        .current_dir(format!("{}", apex_dir.to_string_lossy()))
        .arg("pkcs8")
        .arg("-topk8")
        .arg("-inform")
        .arg("PEM")
        .arg("-outform")
        .arg("DER")
        .arg("-in")
        .arg("key.pem")
        .arg("-out")
        .arg(format!("{package_name}.pk8"))
        .arg("-nocrypt")
        .output()
        .expect("Unable to generate pkcs8. Please make sure 'openssl' is available for use.");
    if !output.status.success() {
        println!("No success creating pk8:\n{output:?}");
    } else {
        println!("Successfully created pk8.");
    }
    fs::remove_file(format!("{}", apex_dir.join("key.pem").to_string_lossy()))
        .expect("Removing temp key.pem file");
}

pub fn create_public_key(package_name: &str, apex_dir: &Path) {
    println!("Creating public key");

    let output = Command::new("openssl")
        .current_dir(format!("{}", apex_dir.to_string_lossy()))
        .arg("genrsa")
        .arg("-out")
        .arg(format!("{package_name}.pem"))
        .arg("4096")
        .output()
        .expect("Unable to generate public key. Please make sure 'openssl' is available for use.");
    if !output.status.success() {
        println!("No success generating the key:\n{output:?}");
    } else {
        println!("Successfully created key.");
    }
}

fn find_binary(name: &str) -> Result<PathBuf, String> {
    let mut current_exe = std::env::current_exe().unwrap();
    current_exe.pop();
    let paths = std::env::var_os("PATH").unwrap();
    for mut path in std::iter::once(current_exe.clone()).chain(std::env::split_paths(&paths)) {
        path.push(name);
        if path.exists() {
            return Ok(path);
        }
    }

    Err(format!(
        "could not find '{}' in the directory of the binary ({}) or in $PATH ({})",
        name,
        current_exe.to_string_lossy(),
        paths.to_string_lossy(),
    ))
}
