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
//! Sample used to send custom updates to the performance_control mode.

use com_android_sdv_orchestrator_custom_state_service_rpc::Client;
use protobuf::well_known_types::timestamp::Timestamp;
use protobuf::MessageField;
use sdv_comms::id::ServiceFqin;
use sdv_comms::ContextRef;
use sdv_mw_rs_com_android_sdv_performance_unit_type_owner_performance_unit_type_owner_service_bundle::PerformanceUnitTypeOwnerServiceBundle;
use sdv_mw_rs_comms::ClientOptions;
use sdv_mw_rs_comms::RpcClient;
use sdv_mw_rs_comms::UnitName;
use sdv_mw_rs_sdv_comms::SdvComms;
use sdv_orch_api_stable::local_custom_modes::SetCustomStateRequest;
use std::env;
use std::panic;
use std::sync::Arc;

fn create_context() -> ContextRef {
    let fqin = ServiceFqin::builder()
        .sdv_vm_name("vm")
        .sdv_package_name("com.android.sdv.performance.unit_type_owner")
        .service_bundle_name("PerformanceUnitTypeOwnerServiceBundle")
        .service_instance_name("instance")
        .build()
        .unwrap();

    ContextRef::create(fqin)
}

async fn create_client(comms: SdvComms) -> Client {
    let client = PerformanceUnitTypeOwnerServiceBundle::new(Arc::new(comms.clone())).await.unwrap();
    let rpc_client: Result<_, _> = client
        .create_rpc_client::<Client>(
            UnitName::builder()
                .vm_name(comms.context.get_self_fqin().get_sdv_vm_name())
                .package_name("com.android.sdv.orchestrator")
                .bundle_name("OrchestratorServiceBundle")
                .service_unit_name(Client::DEFAULT_UNIT_NAME)
                .build()
                .expect("Invalid server UnitName"),
            ClientOptions::default(),
        )
        .await;
    if let Err(ref err) = rpc_client {
        panic!(
            "Could not create RPC client for sending custom modes to orchestrator with error: {err:?}"
        );
    }
    rpc_client.unwrap()
}

/// Sample can be run by either providing the argument for the custom mode value from command line or afterwards.
///
/// # Examples
///
/// Use case 1:
/// ```
/// adb root && adb shell
/// # performance_custom_mode_dispatcher start
/// ```
///
/// Use case 2:
/// ```
/// adb root && adb shell
/// # performance_custom_mode_dispatcher
/// start
/// ```
///
#[tokio::main]
async fn main() {
    println!("Creating RPC client...");

    let context_ref = create_context();
    let comms = SdvComms { context: context_ref };
    let rpc_client = create_client(comms).await;
    let client = Arc::new(rpc_client);
    let mode = "performance_control".to_string();
    if let Some(value) = parse_cli_input() {
        send_custom_update(mode.clone(), value, client.clone()).await;
    }
    loop {
        if let Some(value) = parse_user_input() {
            send_custom_update(mode.clone(), value, client.clone()).await;
        }
    }
}

async fn send_custom_update(mode: String, value: String, client: Arc<Client>) {
    println!("Sending custom state request to server...");
    let request = SetCustomStateRequest {
        mode,
        value,
        timestamp: MessageField::some(Timestamp::now()),
        ..Default::default()
    };
    let res = client.SetCustomState(&request).await;
    println!("Set custom mode result was: {res:?}");
}

fn parse_cli_input() -> Option<String> {
    let args: Vec<String> = env::args().collect::<Vec<String>>().split_off(1);
    if args.len() == 1 {
        return Some(args[0].trim().to_string());
    } else if !args.is_empty() {
        println!("Error parsing custom mode value: invalid number of arguments provided.");
    }
    None
}

fn parse_user_input() -> Option<String> {
    println!("Enter custom mode value...");
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).unwrap();
    let args: Vec<&str> = input.split_whitespace().collect();
    if args.len() == 1 {
        Some(args[0].trim().to_string())
    } else {
        println!("Error parsing custom mode value: invalid number of arguments provided.");
        None
    }
}
