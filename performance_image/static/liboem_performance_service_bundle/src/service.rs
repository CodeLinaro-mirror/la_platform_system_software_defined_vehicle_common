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

use futures::StreamExt;
use health_api::{health_config::HealthConfiguration, health_topic::ServiceHeartbeat};

use futures::Stream;
use health_api::health_config::ServiceBundleHealthConfiguration;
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
use sdv_mw_rs_comms::{Publisher, SubscribeOptions};
use sdv_mw_rs_sdv_comms::SdvComms;
use sdv_performance_proto::perf_message::Performance as PerformanceMessage;
use sdv_performance_proto::perf_message::Performance;
use sdv_status_rs::SdvStatus;
use std::mem;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::time;
use tokio_util::sync::CancellationToken;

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
            report_aliveness_heartbeat(comms, cancellation_token)
                .await
                .unwrap_or_else(|err| error!("report_aliveness_heartbeat returned error: {err:?}"));
        }
    };

    futures_join_set.spawn(publish_perf_task);
    futures_join_set.spawn(subscribe_perf_task);
    futures_join_set.spawn(hm_task);

    Ok(futures_join_set)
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

    let hc = match health_config_from_file(
        absolute_path.to_str().expect("Failed to read health configuration path"),
        fqin.get_service_instance_name(),
    ) {
        Some(x) => x,
        None => panic!("Unable to parse health config file: {}", absolute_path.display()),
    };

    debug!("Health configuration: {hc:?}");

    hc
}

fn health_config_from_file(path: &str, instance_name: &str) -> Option<HealthConfiguration> {
    let path_contents = Option::Some(path).and_then(|path| std::fs::read_to_string(path).ok());

    if path_contents.is_none() {
        warn!("Failed to read health configuration file: {path}");
    }

    path_contents
        .and_then(|content| {
            text_format::parse_from_str::<ServiceBundleHealthConfiguration>(&content).ok()
        })
        .and_then(|mut c| c.instance_config.remove(instance_name))
        .and_then(|mut c| mem::take(&mut c.health_config).into_option())
        .or_else(|| {
            error!("Could not parse health config");
            None
        })
}

async fn report_aliveness_heartbeat(
    comms: Arc<SdvComms>,
    cancellation_token: CancellationToken,
) -> anyhow::Result<()> {
    let fqin = comms.context.get_self_fqin();
    let health_config = read_health_configuration(&fqin);
    let tick_period = Duration::from_millis(health_config.period_ms);
    let publisher = create_publisher::<PublisherDescriptor<ServiceHeartbeat>>(
        &*comms,
        PublisherDescriptors::<ServiceHeartbeat>::SERVICE_HEARTBEAT,
    )
    .await?;

    tracing::info!(fqin = %fqin, "implicit_health_monitoring_registration");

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

    Ok(())
}

impl Drop for PerformanceServiceBundle {
    fn drop(&mut self) {
        debug!("drop() called");
    }
}
