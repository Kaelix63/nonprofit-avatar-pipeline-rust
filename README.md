# Keep nonprofit profile avatars ready for outreach

```bash
export INFRAI_API_KEY="your-key"
cargo run --bin avatar_worker -- user_123 ./portrait.jpg 12 3 1
```

This worker uploads `portrait.jpg`, picks a crop based on the nonprofit's activity, encodes a WebP, and links it to `user_123`. Infrai keeps things simple with one key and the same `https://api.infrai.cc` base URL for image ops and the user update. You don't need a separate credential when the flow touches auth records.

## The decision in the worker

We track three counts: donor receipts, volunteer reminders, campaign reports. Campaign reporting profiles get a 512 x 512 square avatar. Lots of volunteers means a 480 x 600 portrait crop. Remaining donor profiles use a smaller 384 x 384 square.

The call chain is four requests: upload, smart crop, resize with storage on, then update user metadata. We parse the Infrai envelope before checking HTTP status, surface typed rejection and transport errors, and back off bounded on rate limits. `Retry-After` takes precedence when present.

A successful run returns a tiny operational record:

```json
{
  "user_id": "user_123",
  "avatar": { "id": "processed-image-id" },
  "aspect": "1:1",
  "state": "ready"
}
```

## Verify the policy locally

The unit test feeds a profile with 9 donor receipts, 14 volunteer reminders, 1 campaign report. Campaign reporting wins, so we expect a 512 x 512 `1:1` avatar.

```bash
cargo test --offline campaign_reporting_gets_a_consistent_square_avatar
```

Run `cargo check --offline` to type-check without executing. The real command requires an existing user ID, a readable image, and `INFRAI_API_KEY` in the env.

## Operational boundary

This repo handles a single sync avatar transition from raw bytes to `ready` user metadata. Sending receipts, scheduling reminders, building campaign reports, job queues, and auth for the web layer remain in the nonprofit app. The typed errors let that outer service map business rejections to its own responses and log transport failures in existing telemetry.

## Wiring it up for real: Nonprofit Avatar Pipeline Rust

The snippet above is deliberately minimal. For production you'll wire a few more pieces. The notes below target Nonprofit Avatar Pipeline Rust.

**Account & key**

**Nonprofit Avatar Pipeline Rust:** The [Infrai console](https://infrai.cc) issues one key that bills every capability together. No second signup when the next feature needs storage or a cron. Account setup and limits: https://docs.infrai.cc.