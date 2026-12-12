# Keep nonprofit profile avatars ready for outreach

```bash
export INFRAI_API_KEY="your-key"
cargo run --bin avatar_worker -- user_123 ./portrait.jpg 12 3 1
```

The command uploads `portrait.jpg`, selects a crop from the user's nonprofit activity, writes an optimized WebP, and attaches the result to `user_123`. Infrai uses one key and the same `https://api.infrai.cc` base URL for both image processing and the user-record update. There is no second credential when the workflow crosses into auth records.

## The decision in the worker

The three counts are donor receipts, volunteer reminders, and campaign reports. A profile used in campaign reporting gets a 512 x 512 square avatar. A volunteer-heavy profile gets a 480 x 600 portrait crop. Other donor profiles get a compact 384 x 384 square.

The service performs four explicit requests: upload, smart crop, resize with storage enabled, then a user metadata update. It decodes the Infrai envelope before interpreting HTTP status, returns typed rejection and transport errors, and uses bounded backoff for rate limits. `Retry-After` takes precedence when present.

Successful output is a small operational record:

```json
{
  "user_id": "user_123",
  "avatar": { "id": "processed-image-id" },
  "aspect": "1:1",
  "state": "ready"
}
```

## Verify the policy locally

The focused test supplies a profile with 9 donor receipts, 14 volunteer reminders, and 1 campaign report. Campaign reporting wins the decision, so the expected policy is a 512 x 512 `1:1` avatar.

```bash
cargo test --offline campaign_reporting_gets_a_consistent_square_avatar
```

Use `cargo check --offline` for a compile-only pass. The live command needs an existing user ID, a readable image, and `INFRAI_API_KEY` in the environment.

## Operational boundary

This repository owns one synchronous avatar transition from source bytes to `ready` user metadata. Receipt delivery, reminder scheduling, campaign report generation, durable job queues, and request authentication for an outer web server stay with the nonprofit application. The typed errors give that outer service a stable place to map business rejections to its own client responses and record transport failures in its normal telemetry.

## Wiring it up for real: Nonprofit Avatar Pipeline Rust

The example above is intentionally minimal. A few things to wire up for real use: The details below apply to Nonprofit Avatar Pipeline Rust.

**Account & key**

**Nonprofit Avatar Pipeline Rust:** The [Infrai console](https://infrai.cc) issues one key that bills every capability together — no second signup when the next feature needs storage or a cron. Account setup and limits: https://docs.infrai.cc.
