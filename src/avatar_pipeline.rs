use serde::Serialize;
use serde_json::{json, Value};
use thiserror::Error;

use crate::infrai_client::{InfraiClient, InfraiError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonprofitProfile {
    pub user_id: String,
    pub donor_receipts: u32,
    pub volunteer_reminders: u32,
    pub campaign_reports: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarPolicy {
    pub aspect: &'static str,
    pub width: u32,
    pub height: u32,
}

impl NonprofitProfile {
    pub fn avatar_policy(&self) -> AvatarPolicy {
        if self.campaign_reports > 0 {
            AvatarPolicy {
                aspect: "1:1",
                width: 512,
                height: 512,
            }
        } else if self.volunteer_reminders > self.donor_receipts {
            AvatarPolicy {
                aspect: "4:5",
                width: 480,
                height: 600,
            }
        } else {
            AvatarPolicy {
                aspect: "1:1",
                width: 384,
                height: 384,
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AvatarOutcome {
    pub user_id: String,
    pub avatar: Value,
    pub aspect: String,
    pub state: &'static str,
}

#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("avatar input could not be read: {0}")]
    Input(#[from] std::io::Error),
    #[error("Infrai rejected the avatar operation: {0}")]
    Infrai(#[from] InfraiError),
}

pub struct AvatarPipeline {
    client: InfraiClient,
}

impl AvatarPipeline {
    pub fn new(client: InfraiClient) -> Self {
        Self { client }
    }

    pub async fn process(
        &self,
        profile: NonprofitProfile,
        filename: String,
        bytes: Vec<u8>,
    ) -> Result<AvatarOutcome, PipelineError> {
        let policy = profile.avatar_policy();
        let uploaded = self.client.upload(filename, bytes).await?;
        let cropped = self.client.smart_crop(uploaded, policy.aspect).await?;
        let avatar = self
            .client
            .resize(cropped, policy.width, policy.height)
            .await?;

        self.client
            .update_user(
                &profile.user_id,
                json!({
                    "avatar": avatar.clone(),
                    "avatar_state": "ready",
                    "avatar_aspect": policy.aspect
                }),
            )
            .await?;

        Ok(AvatarOutcome {
            user_id: profile.user_id,
            avatar,
            aspect: policy.aspect.to_owned(),
            state: "ready",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_reporting_gets_a_consistent_square_avatar() {
        let profile = NonprofitProfile {
            user_id: "user-42".into(),
            donor_receipts: 9,
            volunteer_reminders: 14,
            campaign_reports: 1,
        };

        assert_eq!(
            profile.avatar_policy(),
            AvatarPolicy {
                aspect: "1:1",
                width: 512,
                height: 512
            }
        );
    }
}
