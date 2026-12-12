//! HTTP ingress for authenticated GitHub pull-request deliveries.

use std::{net::SocketAddr, path::PathBuf, sync::Arc};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header::HeaderName},
    routing::post,
};

use crate::{
    contribution::github_review_webhook::ingest_pull_request_review,
    contribution::github_webhook::ingest_pull_request,
    maintenance::{DeliveryAdmission, SqliteTaskStore},
};

const MAX_WEBHOOK_BYTES: usize = 1_048_576;
const EVENT: HeaderName = HeaderName::from_static("x-github-event");
const DELIVERY: HeaderName = HeaderName::from_static("x-github-delivery");
const SIGNATURE: HeaderName = HeaderName::from_static("x-hub-signature-256");

#[derive(Clone)]
struct AppState {
    store: SqliteTaskStore,
    secret: Arc<[u8]>,
    allowed_repositories: Arc<[String]>,
    allowed_reviewers: Arc<[String]>,
}

/// Runs the GitHub webhook HTTP endpoint until the listener exits.
///
/// The deployment must expose this listener only behind its TLS-terminating
/// ingress. The endpoint accepts only `POST /github`; request bodies are
/// limited to one MiB and authentication occurs over the original bytes.
///
/// # Errors
/// Returns an I/O error when binding or serving the listener fails.
pub async fn serve_github_webhooks(
    address: SocketAddr,
    database: PathBuf,
    secret: impl Into<Vec<u8>>,
    allowed_repositories: Vec<String>,
    allowed_reviewers: Vec<String>,
) -> std::io::Result<()> {
    let secret = secret.into();
    if secret.is_empty() || allowed_repositories.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "webhook secret and repository allowlist are required",
        ));
    }
    let state = AppState {
        store: SqliteTaskStore::open(database).map_err(std::io::Error::other)?,
        secret: Arc::from(secret),
        allowed_repositories: Arc::from(allowed_repositories),
        allowed_reviewers: Arc::from(allowed_reviewers),
    };
    let app = Router::new()
        .route("/github", post(handle_delivery))
        .layer(DefaultBodyLimit::max(MAX_WEBHOOK_BYTES))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(std::io::Error::other)
}

async fn handle_delivery(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let Some(event) = header(&headers, &EVENT) else {
        return StatusCode::BAD_REQUEST;
    };
    let Some(delivery) = header(&headers, &DELIVERY) else {
        return StatusCode::BAD_REQUEST;
    };
    let Some(signature) = header(&headers, &SIGNATURE) else {
        return StatusCode::UNAUTHORIZED;
    };
    if event == "pull_request" {
        return match ingest_pull_request(
            &state.store,
            &body,
            event,
            signature,
            delivery,
            &state.secret,
            &state.allowed_repositories,
        ) {
            Ok((_, DeliveryAdmission::Admitted | DeliveryAdmission::Duplicate)) => {
                StatusCode::ACCEPTED
            }
            Ok((_, DeliveryAdmission::Conflict)) => StatusCode::CONFLICT,
            Err(crate::contribution::github_webhook::IngestError::Webhook(_)) => {
                StatusCode::UNAUTHORIZED
            }
            Err(crate::contribution::github_webhook::IngestError::Store(_)) => {
                StatusCode::SERVICE_UNAVAILABLE
            }
        };
    }
    if event == "pull_request_review" {
        return match ingest_pull_request_review(
            &state.store,
            &body,
            event,
            signature,
            delivery,
            &state.secret,
            &state.allowed_repositories,
            &state.allowed_reviewers,
        ) {
            Ok((_, DeliveryAdmission::Admitted | DeliveryAdmission::Duplicate)) => {
                StatusCode::ACCEPTED
            }
            Ok((_, DeliveryAdmission::Conflict)) => StatusCode::CONFLICT,
            Err(_) => StatusCode::UNAUTHORIZED,
        };
    }
    StatusCode::BAD_REQUEST
}

fn header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

#[cfg(test)]
mod tests {
    use std::{
        net::{IpAddr, Ipv4Addr, SocketAddr},
        time::Duration,
    };

    use super::serve_github_webhooks;

    #[tokio::test]
    async fn listener_rejects_unauthenticated_delivery_without_leaking_details() {
        let probe = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind probe port");
        let port = probe.local_addr().expect("probe address").port();
        drop(probe);
        let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let database =
            std::env::temp_dir().join(format!("icr-webhook-{}.sqlite", std::process::id()));
        let task = tokio::spawn(serve_github_webhooks(
            address,
            database.clone(),
            b"test-only-secret".to_vec(),
            vec!["example/registry".to_owned()],
            Vec::new(),
        ));
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(2))
            .build()
            .expect("client");
        let url = format!("http://{address}/github");
        let mut response = None;
        for _ in 0..30 {
            match client.post(&url).body("{}".to_owned()).send().await {
                Ok(value) => {
                    response = Some(value);
                    break;
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        }
        let response = response.expect("listener responds");
        assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
        task.abort();
        let _ = std::fs::remove_file(database);
    }
}
