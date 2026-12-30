use super::*;
use axum::{
    Router,
    extract::Request,
    response::{IntoResponse, Response},
    routing::get,
};
use rmcp::{Peer, RoleClient, model::CallToolRequestParams};

async fn stub(request: Request) -> Response {
    if request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        != Some("Bearer synthetic")
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let job = json!({"id":"job_2", "status":"transcribed", "language":"en",
        "created_on":"2026-01-02T00:00:00Z", "duration_seconds":42, "metadata":"omit from list"});
    match request.uri().path() {
        "/jobs" => axum::Json(json!([
            {"id":"job_1","status":"queued","created_on":"2026-01-01T00:00:00Z"},
            job, {"id":"job_3","status":"queued","created_on":"2026-01-03T00:00:00Z"}
        ]))
        .into_response(),
        "/jobs/job_2" => axum::Json(job).into_response(),
        "/jobs/job_2/transcript" => match request.headers()[header::ACCEPT].to_str().unwrap() {
            "text/plain" => "Synthetic call".into_response(),
            "application/json" => axum::Json(json!({"monologues":[]})).into_response(),
            _ => StatusCode::NOT_ACCEPTABLE.into_response(),
        },
        _ => (StatusCode::NOT_FOUND, "private upstream details").into_response(),
    }
}

async fn call(client: &Peer<RoleClient>, name: &'static str, args: Value) -> CallToolResult {
    let request =
        CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone());
    client.call_tool(request).await.unwrap()
}

#[tokio::test]
async fn read_only_tools() -> Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let server = Voicegate::new(
        format!("http://{}", listener.local_addr()?).parse()?,
        "synthetic",
    )?;
    let app = Router::new().fallback(get(stub));
    let api = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (tx, rx) = tokio::io::duplex(65536);
    let task = tokio::spawn(async move { server.serve(tx).await.unwrap().waiting().await });
    let client = ().serve(rx).await?;
    let tools = client.list_all_tools().await?;
    let mut names = Vec::new();
    for tool in &tools {
        let hints = tool.annotations.as_ref().unwrap();
        assert_eq!(hints.read_only_hint, Some(true));
        assert_eq!(hints.destructive_hint, Some(false));
        names.push(tool.name.as_ref());
    }
    names.sort();
    assert_eq!(names, ["get_job", "get_transcript", "list_jobs"]);

    let jobs = call(
        &client,
        "list_jobs",
        json!({"limit":1,"since":"2026-01-02T00:00:00Z"}),
    )
    .await;
    let jobs = jobs.structured_content.unwrap();
    assert_eq!(jobs["jobs"].as_array().unwrap().len(), 1);
    assert_eq!(jobs["jobs"][0]["id"], "job_2");
    assert!(jobs["jobs"][0].get("metadata").is_none());

    for id in ["missing", "../account"] {
        let error = call(&client, "get_job", json!({"job_id":id})).await;
        assert_eq!(error.is_error, Some(true));
        assert!(!format!("{error:?}").contains("private upstream details"));
    }
    let job = call(&client, "get_job", json!({"job_id":"job_2"})).await;
    assert_eq!(job.structured_content.unwrap()["duration_seconds"], 42);

    for (format, expected) in [
        ("text", json!("Synthetic call")),
        ("json", json!({"monologues":[]})),
    ] {
        let result = call(
            &client,
            "get_transcript",
            json!({"job_id":"job_2","format":format}),
        )
        .await;
        assert_eq!(
            result.structured_content,
            Some(json!({"redacted":false,"transcript":expected}))
        );
    }
    let error = call(
        &client,
        "get_transcript",
        json!({"job_id":"job_2","format":"text","version":"redacted"}),
    )
    .await;
    assert_eq!(error.is_error, Some(true));
    assert!(!format!("{error:?}").contains("Synthetic call"));
    client.cancel().await?;
    task.await??;
    api.abort();
    Ok(())
}
