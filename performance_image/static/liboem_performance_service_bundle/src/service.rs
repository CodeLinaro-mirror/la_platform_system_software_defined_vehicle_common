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

use com_android_sdv_health_health_monitor_registration_service_rpc::Client as HealthMonitorClient;
use futures::StreamExt;
use health_api::{
    health_config::HealthConfiguration,
    health_monitor_registration_service::{
        RegisterConfigurationRequest, UnregisterConfigurationRequest,
    },
    health_topic::ServiceHeartbeat,
};

use anyhow::anyhow;
use futures::Stream;
use log::{debug, error, trace, warn};
use protobuf::text_format;
use protobuf::well_known_types::timestamp::Timestamp;
use sdv_comms::ContextRef;
use sdv_comms::id::ServiceFqin;
use sdv_lifecycle_client::service_bundle::ServiceBundle;
use sdv_mw_clientlib::{PublisherDescriptor, create_observer, create_publisher};
use sdv_mw_rs_com_android_sdv_performance_performance_service_bundle::{
    PublisherDescriptors, SubscriberDescriptors,
};
use sdv_mw_rs_comms::{
    ClientAttributes, ClientOptions, Communicate, Publisher, RpcClient, SubscribeOptions, UnitName,
};
use sdv_mw_rs_sdv_comms::SdvComms;
use sdv_performance_proto::perf_message::Performance as PerformanceMessage;
use sdv_performance_proto::perf_message::Performance;
use sdv_status_rs::{SdvResult, SdvStatus, SdvStatusCode};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::time;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;
use tracing::Level;

/// Sample implementation of the [sdv_lifecycle_client::service_bundle::ServiceBundle] interface.
pub struct PerformanceServiceBundle {
    context: ContextRef,
    cancellation_token: Option<CancellationToken>,
    execution_thread: Option<JoinHandle<anyhow::Result<()>>>,
}

impl ServiceBundle for PerformanceServiceBundle {
    /// Creates new instance of the service bundle.
    fn new(context: ContextRef) -> PerformanceServiceBundle {
        sdv_tracing::init_tracing();

        debug!("New() called");
        PerformanceServiceBundle { context, cancellation_token: None, execution_thread: None }
    }

    fn on_start(&mut self) {
        debug!("on_start() called");
        let cancellation_token = CancellationToken::new();
        self.cancellation_token = Some(cancellation_token.clone());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Should be able to create tokio runtime");
        let context = self.context;
        self.execution_thread = Some(std::thread::spawn(move || {
            runtime.block_on(async move {
                let comms = Arc::new(SdvComms { context });
                let join_set = prepare_and_start_tasks(comms, cancellation_token).await?;
                join_set.join_all().await;
                anyhow::Ok(())
            })
        }));
    }

    fn on_stop(&mut self) {
        debug!("on_stop() called");
        if let Some(cancellation_token) = self.cancellation_token.as_mut() {
            cancellation_token.cancel();
            self.cancellation_token = None;
        } else {
            warn!("Cancellation token must have been created on_start");
        }
        let Some(result) = self.execution_thread.take().map(JoinHandle::join) else {
            warn!("Execution thread must have been created on_start");
            return;
        };
        if let Err(err) = result {
            error!("Execution thread joined with error: {err:?}");
        }
    }
}

async fn prepare_and_start_tasks(
    comms: Arc<SdvComms>,
    cancellation_token: CancellationToken,
) -> anyhow::Result<tokio::task::JoinSet<()>> {
    let mut futures_join_set = tokio::task::JoinSet::new();

    // Prepare mw pubsub, returning early on cancel:
    let (publisher, subscription) = tokio::select! {
        r = get_perf_topic_publisher_and_subscription(&comms) => {r}
        _ = cancellation_token.cancelled() => {return Ok(futures_join_set);}
    }?;

    let publish_perf_task = {
        let comms: Arc<_> = Arc::clone(&comms);
        let cancellation_token = cancellation_token.clone();
        async move {
            publish_perf_topic(publisher, comms, cancellation_token).await;
        }
    };
    let subscribe_perf_task = {
        let cancellation_token = cancellation_token.clone();
        async move {
            collect_perf_topic(subscription, cancellation_token).await;
        }
    };

    let hm_task = {
        let comms = Arc::clone(&comms);
        async move {
            register_and_report_health(comms, cancellation_token)
                .await
                .unwrap_or_else(|err| error!("register_and_report_health returned error: {err:?}"));
        }
    };

    futures_join_set.spawn(publish_perf_task);
    futures_join_set.spawn(subscribe_perf_task);
    futures_join_set.spawn(hm_task);

    Ok(futures_join_set)
}

async fn register_health_reporting(
    comms: Arc<SdvComms>,
    fqin: &ServiceFqin,
    health_config: &HealthConfiguration,
    vm_name: &str,
) -> anyhow::Result<HealthMonitorClient> {
    // Find RPC service. Retries for max 10 secs.
    let rpc_client = wait_for_hm_rpc_to_be_available(comms, vm_name)
        .instrument(tracing::span!(Level::INFO, "wait_for_hm_rpc_to_be_available"))
        .await?;

    debug!("Registering health configuration: {health_config:?}");
    rpc_client
        .RegisterConfiguration(&RegisterConfigurationRequest {
            config: Some(health_config.clone()).into(),
            ..Default::default()
        })
        .instrument(tracing::span!(
            Level::INFO,
            "register_for_health_monitoring",
            self_fqin = fqin.to_string(),
            hm_conf_period_ms = health_config.period_ms,
            hm_conf_num_periods = health_config.num_periods
        ))
        .await?;
    Ok(rpc_client)
}

async fn get_perf_topic_publisher_and_subscription(
    comms: &SdvComms,
) -> anyhow::Result<(
    Publisher<Performance>,
    Pin<Box<dyn Stream<Item = Result<Vec<Performance>, SdvStatus>> + Send>>,
)> {
    let publisher = create_publisher::<PublisherDescriptor<Performance>>(
        comms,
        PublisherDescriptors::<Performance>::PERFORMANCE_STRESS_TEST_TOPIC,
    )
    .await?;

    let fqin = comms.context.get_self_fqin();
    let local_vm_name = fqin.get_sdv_vm_name();

    let subscription = create_observer(
        comms,
        SubscriberDescriptors::<Performance>::PERFORMANCE_STRESS_TEST_TOPIC,
        &SubscribeOptions::builder()
            .read_on_subscribe(true)
            .vm_name(local_vm_name)
            .build()
            .expect("Failure in creating subscriber"),
    )
    .await?;
    Ok((publisher, subscription))
}

async fn publish_perf_topic(
    publisher: Publisher<PerformanceMessage>,
    comms: Arc<SdvComms>,
    cancellation_token: CancellationToken,
) {
    let fqin = comms.context.get_self_fqin();
    let mut interval = time::interval(time::Duration::from_secs(10));
    interval.set_missed_tick_behavior(time::MissedTickBehavior::Skip);

    cancellation_token
        .run_until_cancelled(async move {
            loop {
                interval.tick().await;
                // We want to log when publishing to make sure that after a stopped, it's not publishing any longer
                trace!("Publishing");
                // We need to do this to keep the subscription alive and for debugging purposes
                let _ = publisher.publish(&PerformanceMessage {
                    message: format!("Publishing from {:?}", fqin.get_sdv_package_name()).into(),
                    ..Default::default()
                });
            }
        })
        .await;
}

async fn collect_perf_topic(
    mut subscription: Pin<
        Box<dyn Stream<Item = Result<Vec<PerformanceMessage>, SdvStatus>> + Send>,
    >,
    cancellation_token: CancellationToken,
) {
    debug!("Successfully created observer for perf unit type");
    let _ = cancellation_token
        .run_until_cancelled(async move {
            while let Some(Ok(messages)) = subscription.next().await {
                for message in messages {
                    // We want to log when receiving messages to make sure that after a stopped, it's not subscribed anylonger
                    trace!("Received new message: {:?}", message.message);
                }
            }
        })
        .await;
}

fn read_health_configuration(fqin: &ServiceFqin) -> HealthConfiguration {
    let health_config_path =
        match sdv_service_bundle_metadata::get_current_apex_service_bundles_metadata(fqin) {
            Ok(metadata) => metadata
                .health_config_path
                .as_ref()
                .expect("Health Configuration path must be set")
                .clone(),
            Err(err) => panic!("Health Monitoring Configuration is missing: {err}"),
        };

    let mut absolute_path = PathBuf::from("/apex");
    absolute_path.push(fqin.get_sdv_package_name());
    absolute_path.push(health_config_path);

    let hc = match proto_from_file(
        absolute_path.to_str().expect("Failed to read health configuration path"),
    ) {
        Some(x) => x,
        None => panic!("Unable to parse health config file: {}", absolute_path.display()),
    };

    debug!("Health configuration: {hc:?}");

    hc
}

fn proto_from_file(path: &str) -> Option<HealthConfiguration> {
    let path_contents = Option::Some(path).and_then(|path| std::fs::read_to_string(path).ok());

    if path_contents.is_none() {
        warn!("Failed to read health configuration file: {path}");
    }

    let proto = path_contents
        .and_then(|content| text_format::parse_from_str::<HealthConfiguration>(&content).ok());

    if proto.is_none() {
        warn!("Failed to parse health configuration file: {path}");
    } else {
        debug!("Successfully parsed health configuration file: {path}");
    }
    proto
}

// Waits for the RPC client to become available on this or cross-VM.
async fn wait_for_hm_rpc_to_be_available(
    comms: Arc<SdvComms>,
    vm_name: &str,
) -> SdvResult<HealthMonitorClient> {
    let sleep_duration = Duration::from_secs(1);
    let mut retries = 10;
    while retries > 0 {
        let server_unit_name = UnitName::builder()
            .vm_name(vm_name)
            .package_name("com.android.sdv.health")
            .bundle_name("HealthMonitorServiceBundle")
            .service_unit_name("health-monitor-registration-service")
            .build()
            .expect("Invalid server UnitName");

        let attributes = ClientAttributes::builder()
            .server_name(server_unit_name)
            .client_options(ClientOptions::default())
            .build()
            .expect("Failed to build ClientAttributes");

        let result = comms.create_client_transport(&attributes).await.map(HealthMonitorClient::new);

        if result.is_ok() {
            return result;
        }
        retries -= 1;
        time::sleep(sleep_duration).await;
    }
    Err(SdvStatus::new(SdvStatusCode::DeadlineExceeded))
}

async fn register_and_report_health(
    comms: Arc<SdvComms>,
    cancellation_token: CancellationToken,
) -> anyhow::Result<()> {
    let fqin = comms.context.get_self_fqin();
    let vm_name = fqin.get_sdv_vm_name();
    let health_config = read_health_configuration(&fqin);
    let tick_period = Duration::from_millis(health_config.period_ms);
    let publisher = create_publisher::<PublisherDescriptor<ServiceHeartbeat>>(
        &*comms,
        PublisherDescriptors::<ServiceHeartbeat>::SERVICE_HEARTBEAT,
    )
    .await?;

    let comms_clone = Arc::clone(&comms);
    let vm_name_clone = vm_name.to_string();
    let rpc_client: HealthMonitorClient = cancellation_token
        .run_until_cancelled(async move {
            register_health_reporting(comms_clone, &fqin, &health_config, &vm_name_clone).await
        })
        .await
        .ok_or(anyhow!("HM reporting task already cancelled on client registration"))??;

    cancellation_token
        .run_until_cancelled(async move {
            loop {
                let mut shb = ServiceHeartbeat::new();
                let shb_ts = Timestamp::now();
                shb.timestamp = Some(shb_ts).into();
                let msg = shb.clone();
                publisher.publish(&msg).unwrap_or_else(|err| {
                    error!("Failed to publish service heartbeat: {err:?}");
                });
                tokio::time::sleep(tick_period).await;
            }
        })
        .await;

    // This will be triggered if the service bundle receives on_stop() as the cancellation token would be set.
    rpc_client
        .UnregisterConfiguration(&UnregisterConfigurationRequest { ..Default::default() })
        .await?;
    Ok(())
}

impl Drop for PerformanceServiceBundle {
    fn drop(&mut self) {
        debug!("drop() called");
    }
}
