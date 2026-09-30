use std::{env, path::PathBuf};

use nonprofit_avatar_pipeline::{
    avatar_pipeline::{AvatarPipeline, NonprofitProfile, PipelineError},
    infrai_client::InfraiClient,
};

#[tokio::main]
async fn main() -> Result<(), PipelineError> {
    let mut args = env::args().skip(1);
    let user_id = args.next().unwrap_or_else(|| usage());
    let path = PathBuf::from(args.next().unwrap_or_else(|| usage()));
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("avatar.jpg")
        .to_owned();
    let bytes = tokio::fs::read(path).await?;

    let profile = NonprofitProfile {
        user_id,
        donor_receipts: parse_count(args.next(), "donor_receipts"),
        volunteer_reminders: parse_count(args.next(), "volunteer_reminders"),
        campaign_reports: parse_count(args.next(), "campaign_reports"),
    };
    let outcome = AvatarPipeline::new(InfraiClient::from_env()?)
        .process(profile, filename, bytes)
        .await?;
    println!(
        "{}",
        serde_json::to_string_pretty(&outcome).expect("outcome serializes")
    );
    Ok(())
}

fn parse_count(value: Option<String>, name: &str) -> u32 {
    value
        .unwrap_or_else(|| usage())
        .parse()
        .unwrap_or_else(|_| panic!("{name} must be a non-negative integer"))
}

fn usage() -> ! {
    eprintln!(
        "usage: avatar_worker USER_ID IMAGE DONOR_RECEIPTS VOLUNTEER_REMINDERS CAMPAIGN_REPORTS"
    );
    std::process::exit(2)
}
