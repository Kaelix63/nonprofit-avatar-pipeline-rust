use std::{env, time::Duration};

use reqwest::{header::RETRY_AFTER, multipart, Method, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};
use thiserror::Error;

#[derive(Debug, Deserialize)]
struct Envelope {
    ok: bool,
    data: Option<Value>,
    error: Option<ApiError>,
    #[allow(dead_code)]
    metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct ApiError {
    pub code: String,
    #[serde(flatten)]
    pub detail: Value,
}

#[derive(Debug, Error)]
pub enum InfraiError {
    #[error("INFRAI_API_KEY is not set")]
    MissingKey,
    #[error("request transport failed: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("Infrai returned invalid JSON: {0}")]
    Decode(serde_json::Error),
    #[error("Infrai rejected the request with {status}: {error:?}")]
    Rejected { status: u16, error: ApiError },
    #[error("Infrai returned HTTP {0}")]
    Http(u16),
    #[error("successful envelope did not contain data")]
    MissingData,
}

#[derive(Clone)]
pub struct InfraiClient {
    http: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl InfraiClient {
    pub fn from_env() -> Result<Self, InfraiError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingKey)?;
        Ok(Self {
            http: reqwest::Client::new(),
            api_key,
            base_url: "https://api.infrai.cc".to_owned(),
        })
    }

    pub async fn upload(&self, filename: String, bytes: Vec<u8>) -> Result<Value, InfraiError> {
        for attempt in 0..=3 {
            let part = multipart::Part::bytes(bytes.clone()).file_name(filename.clone());
            let form = multipart::Form::new()
                .part("file", part)
                .text("filename", filename.clone());
            let response = self
                .http
                .request(Method::POST, format!("{}/v1/image/upload", self.base_url))
                .bearer_auth(&self.api_key)
                .multipart(form)
                .send()
                .await?;
            let retry_after = retry_delay(&response, attempt);
            let (status, envelope) = decode_envelope(response).await?;

            if status == StatusCode::TOO_MANY_REQUESTS && attempt < 3 {
                tokio::time::sleep(retry_after).await;
                continue;
            }
            return finish(status, envelope);
        }
        unreachable!("bounded retry loop always returns")
    }

    pub async fn smart_crop(&self, image: Value, aspect: &str) -> Result<Value, InfraiError> {
        self.post_json(
            "/v1/image/smart_crop",
            json!({ "image": image, "aspect": aspect }),
        )
        .await
    }

    pub async fn resize(
        &self,
        image: Value,
        width: u32,
        height: u32,
    ) -> Result<Value, InfraiError> {
        self.post_json(
            "/v1/image/resize",
            json!({
                "image": image,
                "width": width,
                "height": height,
                "fit": "cover",
                "enlarge": false,
                "format": "webp",
                "store": true
            }),
        )
        .await
    }

    pub async fn update_user(&self, user_id: &str, metadata: Value) -> Result<Value, InfraiError> {
        let path = format!("/v1/auth/user/update/{user_id}");
        self.send_json_with_retry(
            Method::PATCH,
            &path,
            json!({ "user_id": user_id, "metadata": metadata }),
        )
        .await
    }

    async fn post_json(&self, path: &str, body: Value) -> Result<Value, InfraiError> {
        self.send_json_with_retry(Method::POST, path, body).await
    }

    async fn send_json_with_retry(
        &self,
        method: Method,
        path: &str,
        body: Value,
    ) -> Result<Value, InfraiError> {
        for attempt in 0..=3 {
            let response = self
                .http
                .request(method.clone(), format!("{}{}", self.base_url, path))
                .bearer_auth(&self.api_key)
                .json(&body)
                .send()
                .await?;
            let retry_after = retry_delay(&response, attempt);
            let (status, envelope) = decode_envelope(response).await?;

            if status == StatusCode::TOO_MANY_REQUESTS && attempt < 3 {
                tokio::time::sleep(retry_after).await;
                continue;
            }

            return finish(status, envelope);
        }
        unreachable!("bounded retry loop always returns")
    }
}

fn retry_delay(response: &reqwest::Response, attempt: u32) -> Duration {
    response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or_else(|| Duration::from_millis(250 * 2_u64.pow(attempt)))
}

async fn decode_envelope(
    response: reqwest::Response,
) -> Result<(StatusCode, Envelope), InfraiError> {
    let status = response.status();
    let bytes = response.bytes().await?;
    let envelope = serde_json::from_slice(&bytes).map_err(InfraiError::Decode)?;
    Ok((status, envelope))
}

fn finish(status: StatusCode, envelope: Envelope) -> Result<Value, InfraiError> {
    if !envelope.ok {
        return Err(InfraiError::Rejected {
            status: status.as_u16(),
            error: envelope.error.unwrap_or(ApiError {
                code: "UNKNOWN".to_owned(),
                detail: Value::Null,
            }),
        });
    }
    if !status.is_success() {
        return Err(InfraiError::Http(status.as_u16()));
    }
    envelope.data.ok_or(InfraiError::MissingData)
}
