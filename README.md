<div align="center">
<a name="readme-top"></a>

![FieldFlow](./cover.png)

<img src="./logo.svg" width="60" height="60" alt="">

# FieldFlow

Turn a subcontractor’s daily notes into a site report. Record completed work, flag changes to the agreed scope and export a draft for review.

[Try it locally](#try-it-locally)  ·  [Team workspace](#save-reports-with-a-team)  ·  [Health check](#check-the-service)

[Visit website](https://fieldflow.ilrksy.com/) · [Portfolio](https://ilrksy.com/)

<kbd>Rust</kbd> <kbd>Axum</kbd> <kbd>SQLite</kbd>

</div>

<!-- tour -->
## Preview

[![FieldFlow](./tour.png)](./sample.mp4)

[Watch the sample video](./sample.mp4) · [Open the full preview](./tour.png)

Local preview with external requests blocked. Remote media and account data may be absent.

### How to use this project

1. Start the Rust server and open the report form in the browser.
2. Enter a sample job, completed work and a change in scope.
3. Generate a draft and check the variation notes before exporting a copy.

<!-- /tour -->

---

[Report form](dist/index.html) · [Workspace](dist/workspace.html)

## Try it locally

With a current stable Rust toolchain, run this from the project root.

```sh
cargo run --locked
```

Open [the report form](http://127.0.0.1:18766/) and enter a project and the work completed. Leave variations blank to record “None recorded.” The public form processes the report in memory.

## Save reports with a team

Create an invite-only workspace in a second terminal using the same database path.

```sh
cargo run --locked -- create-workspace "Example company"
```

Keep the printed key private. Open [the workspace](http://127.0.0.1:18766/workspace) to save projects and move reports through draft, review and submission. Each workspace shares one key. Marking a report submitted records its status locally without sending it to a client.

## Configuration

| Setting | Default | Purpose |
| --- | --- | --- |
| `FIELD_FLOW_ADDRESS` | `127.0.0.1:18766` | HTTP bind address |
| `FIELD_FLOW_DB` | `data/fieldflow.sqlite3` | Private SQLite file for workspace history |

For a hosted instance, use HTTPS and an absolute database path outside the public files. Apply a restrictive file creation mask such as `umask 077` and back up the database separately. The binary embeds the contents of `dist/`. Rebuild after changing those files.

## Check the service

```sh
curl -fsS http://127.0.0.1:18766/healthz
curl -fsS http://127.0.0.1:18766/api/report \
  -H 'Content-Type: application/json' \
  -d '{"project":"Block A","work":"Installed 12 frames","variations":"Review extra doorway"}'
```

Confirm scope, approval and supporting evidence before including any variation in a claim.

<p align="right"><a href="#readme-top">↑ Back to top</a></p>
