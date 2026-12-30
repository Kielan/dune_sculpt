use axum::{body::{Body, to_bytes}, extract::{Request, State}, http::{header, Method, StatusCode, HeaderValue}, response::{IntoResponse, Response}, Router, Json};
use serde_json::{json, Value};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{env, path::{Path, PathBuf, Component}, sync::Arc, time::Duration};
use tokio::sync::Semaphore;
const MB: usize = 1024 * 1024;

fn var(key: &str) -> Option<String> { env::var(key).ok().filter(|s| !s.is_empty()) }
fn default(key: &str, value: &str) -> String { var(key).unwrap_or_else(|| value.to_owned()) }
#[derive(Clone, Default)]
struct Provider { url: Option<String>, key: Option<String> }
struct App { root: PathBuf, port: u16, client: reqwest::Client, qwen: Provider, vision: Provider, runtime: Provider, local: Provider, vision_model: String, chat_model: String, embedding_model: String, slots: Semaphore }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Qwen, Vision, Runtime, Local }
fn route(path: &str) -> Option<(Kind, &'static str, Method)> {
    use Kind::*;
    Some(match path {
        "/api/qwen/vision" => (Vision, "chat/completions", Method::POST),
        "/api/qwen/chat" => (Qwen, "chat/completions", Method::POST),
        "/api/qwen/embed" => (Qwen, "embeddings", Method::POST),
        "/api/runtime/status" => (Runtime, "status", Method::GET),
        "/api/runtime/encode" => (Runtime, "encode", Method::POST),
        "/api/runtime/motion" => (Runtime, "motion", Method::POST),
        "/api/runtime/constrained-motion" => (Runtime, "constrained-motion", Method::POST),
        "/api/runtime/tokenize" => (Runtime, "tokenize", Method::POST),
        "/api/runtime/teacher" => (Runtime, "teacher", Method::POST),
        "/api/runtime/train" => (Runtime, "train", Method::POST),
        "/api/runtime/evaluate" => (Runtime, "evaluate", Method::POST),
        "/api/local/qwen" => (Local, "api/local/qwen", Method::POST),
        _ => return None,
    })
}
fn json_response(status: StatusCode, value: Value) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], Json(value)).into_response()
}
fn error(status: StatusCode, message: &str) -> Response { json_response(status, json!({"error": message})) }
fn vision_payload(model: &str, body: &Value) -> Result<Value, &'static str> {
    let text = body.get("text").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or("Vision requires a nonempty prompt")?;
    let images = body.get("images").and_then(Value::as_array).filter(|a| (1..=4).contains(&a.len())).ok_or("Vision requires 1–4 images")?;
    let mut total = 0usize;
    let mut content = vec![json!({"type":"text","text":text})];
    for image in images {
        let url = image.as_str().ok_or("Invalid image data")?;
        total += url.len();
        if total > 24 * MB || url.len() > 14 * MB { return Err("Combined images or individual image too large"); }
        let data = ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,"].iter().find_map(|p| url.strip_prefix(*p)).ok_or("Use PNG, JPEG or WebP data URLs; sample GIF/video in the browser first")?;
        if data.is_empty() { return Err("Empty image data"); }
        let decoded = STANDARD.decode(data).map_err(|_| "Invalid image base64")?;
        if decoded.len() > 10 * MB { return Err("Image exceeds 10 MiB"); }
        content.push(json!({"type":"image_url","image_url":{"url":url}}));
    }
    Ok(json!({"model":model,"stream":false,"messages":[{"role":"user","content":content}]}))
}
fn allowed_path(rel: &str) -> bool {
    !rel.contains('\\') && !rel.contains('\0') && Path::new(rel).components().all(|c| matches!(c, Component::Normal(_))) &&
    (matches!(rel, "index.html" | "style.css" | "runtime/model_math.js") || ["src/", "node_modules/three/", "node_modules/fflate/"].iter().any(|p| rel.starts_with(*p))) &&
    !rel.split('/').any(|part| part.is_empty() || part.starts_with('.'))
}
fn local_host(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}") || (port == 80 && matches!(host,"localhost"|"127.0.0.1"))
}
async fn handle(State(app): State<Arc<App>>, req: Request) -> Response {
    let path = req.uri().path().to_owned();
    let method = req.method().clone();
    // Restrict local-browser access; no CORS and no remote browser origin.
    let host = req.headers().get(header::HOST).and_then(|v|v.to_str().ok()).unwrap_or("");
    if !local_host(host, app.port) { return error(StatusCode::FORBIDDEN, "Invalid local Host header"); }
    if let Some(origin) = req.headers().get(header::ORIGIN) {
        if origin.to_str().ok() != Some(format!("http://{host}").as_str()) { return error(StatusCode::FORBIDDEN, "Cross-origin requests are disabled"); }
    }
    if path == "/api/config" || path == "/api/health" {
        if method != Method::GET { return error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed"); }
        if path == "/api/health" { return json_response(StatusCode::OK, json!({"backend":"rust","version":env!("CARGO_PKG_VERSION"),"status":"ok"})); }
        return json_response(StatusCode::OK, json!({"backend":"rust","qwen":app.qwen.url.is_some(),"vision":app.vision.url.is_some() && !app.vision_model.is_empty(),"visionModel":app.vision_model,"localQwen":app.local.url.is_some(),"localQwenMode":if app.local.url.is_some(){"external bridge"}else{"disabled"},"runtime":app.runtime.url.is_some(),"chatModel":app.chat_model,"embeddingModel":app.embedding_model}));
    }
    if let Some((kind, suffix, expected)) = route(&path) {
        if method != expected { return error(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed"); }
        let provider = match kind { Kind::Qwen=>&app.qwen, Kind::Vision=>&app.vision, Kind::Runtime=>&app.runtime, Kind::Local=>&app.local };
        if kind == Kind::Vision && app.vision_model.is_empty() { return error(StatusCode::SERVICE_UNAVAILABLE, "Set QWEN_VISION_MODEL to an installed vision-capable model"); }
        let Some(base) = &provider.url else { return error(StatusCode::SERVICE_UNAVAILABLE, match kind { Kind::Qwen=>"Set QWEN_BASE_URL", Kind::Vision=>"Set QWEN_VISION_BASE_URL", Kind::Runtime=>"Set KIMODO_BASE_URL", Kind::Local=>"Set LOCAL_QWEN_BRIDGE_URL to a compatible local encoder service" }); };
        let Ok(_slot) = app.slots.try_acquire() else { return error(StatusCode::TOO_MANY_REQUESTS, "Backend busy; retry later"); };
        let mut upstream = app.client.request(method.clone(), format!("{}/{}", base.trim_end_matches('/'), suffix)).header(header::CONTENT_TYPE, "application/json");
        if let Some(key) = &provider.key { upstream = upstream.bearer_auth(key); }
        if method == Method::POST {
            if !req.headers().get(header::CONTENT_TYPE).and_then(|v|v.to_str().ok()).is_some_and(|s|s.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json")) { return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Expected application/json"); }
            let limit = if kind == Kind::Local { MB } else { 32 * MB };
            let raw = match to_bytes(req.into_body(), limit).await { Ok(b)=>b, Err(_)=>return error(StatusCode::PAYLOAD_TOO_LARGE, "Request too large or unreadable") };
            let parsed: Value = match serde_json::from_slice(&raw) { Ok(v)=>v, Err(_)=>return error(StatusCode::BAD_REQUEST,"Invalid JSON") };
            if kind == Kind::Vision { match vision_payload(&app.vision_model, &parsed) { Ok(v)=> upstream=upstream.json(&v), Err(e)=>return error(StatusCode::BAD_REQUEST,e) } } else { upstream=upstream.body(raw); }
        }
        let mut result = match upstream.send().await { Ok(r)=>r, Err(e)=>{ eprintln!("provider {:?} request failed (timeout={})",kind,e.is_timeout()); return error(if e.is_timeout(){StatusCode::GATEWAY_TIMEOUT}else{StatusCode::BAD_GATEWAY},"Provider request failed; check server configuration and runtime"); } };
        let status = result.status();
        if status.is_redirection() { return error(StatusCode::BAD_GATEWAY,"Provider redirects are disabled"); }
        // Frontend expects JSON. Never serve arbitrary upstream HTML on the studio origin.
        let mut data = Vec::new();
        loop { match result.chunk().await { Ok(Some(chunk)) => { if data.len()+chunk.len()>64*MB { return error(StatusCode::BAD_GATEWAY,"Provider response exceeds 64 MiB"); } data.extend_from_slice(&chunk); }, Ok(None)=>break, Err(e)=>return error(if e.is_timeout(){StatusCode::GATEWAY_TIMEOUT}else{StatusCode::BAD_GATEWAY},"Provider response interrupted") } }
        let parsed: Value = match serde_json::from_slice(&data) { Ok(v)=>v, Err(_)=>return error(if status.is_client_error()||status.is_server_error(){status}else{StatusCode::BAD_GATEWAY},"Provider returned non-JSON data") };
        return json_response(status,parsed);
    }
    if path.starts_with("/api/") { return error(StatusCode::NOT_FOUND,"Unknown API route"); }
    if method != Method::GET && method != Method::HEAD { return error(StatusCode::METHOD_NOT_ALLOWED,"Method not allowed"); }
    let decoded = match percent_encoding::percent_decode_str(&path).decode_utf8() { Ok(v)=>v, Err(_)=>return error(StatusCode::BAD_REQUEST,"Invalid path") };
    let rel = if decoded=="/" { "index.html" } else { decoded.strip_prefix('/').unwrap_or("") };
    if !allowed_path(rel) { return error(StatusCode::NOT_FOUND,"Not found"); }
    let file = match tokio::fs::canonicalize(app.root.join(rel)).await { Ok(p) if p.starts_with(&app.root)=>p, _=>return error(StatusCode::NOT_FOUND,"Not found") };
    // Canonical destination must also be in the public allowlist (symlink guard).
    if !file.strip_prefix(&app.root).ok().and_then(Path::to_str).is_some_and(allowed_path) { return error(StatusCode::NOT_FOUND,"Not found"); }
    let meta = match tokio::fs::metadata(&file).await { Ok(m) if m.is_file()=>m, _=>return error(StatusCode::NOT_FOUND,"Not found") };
    let mime = match file.extension().and_then(|s|s.to_str()) { Some("js"|"mjs")=>"text/javascript; charset=utf-8".to_owned(), Some("svg")=>"image/svg+xml".to_owned(), Some("wasm")=>"application/wasm".to_owned(), _=>mime_guess::from_path(&file).first_or_octet_stream().to_string() };
    let body = if method==Method::HEAD { Body::empty() } else { match tokio::fs::read(&file).await { Ok(b)=>Body::from(b), Err(_)=>return error(StatusCode::NOT_FOUND,"Not found") } };
    let mut res = Response::new(body);
    res.headers_mut().insert(header::CONTENT_TYPE,HeaderValue::from_str(&mime).unwrap());
    res.headers_mut().insert(header::CONTENT_LENGTH,HeaderValue::from_str(&meta.len().to_string()).unwrap());
    res.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS,HeaderValue::from_static("nosniff"));
    res
}
fn check_provider(provider: &Provider) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(base) = &provider.url { let url = reqwest::Url::parse(base)?; if !matches!(url.scheme(),"http"|"https") || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() { return Err("Provider base must be an HTTP(S) URL without credentials, query or fragment".into()); } }
    Ok(())
}
#[tokio::main]
async fn main() -> Result<(),Box<dyn std::error::Error>> {
    let root=std::fs::canonicalize(var("STUDIO_ROOT").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")))?;
    if !root.join("index.html").is_file() { return Err("STUDIO_ROOT must point to the studio directory".into()); }
    let port:u16=default("PORT","5173").parse()?;
    if port==0 { return Err("Choose a nonzero PORT".into()); }
    let qwen=Provider{url:var("QWEN_BASE_URL"),key:var("QWEN_API_KEY")};
    let vision=Provider{url:var("QWEN_VISION_BASE_URL").or_else(||qwen.url.clone()),key:var("QWEN_VISION_API_KEY").or_else(||qwen.key.clone())};
    let runtime=Provider{url:var("KIMODO_BASE_URL"),key:var("KIMODO_API_KEY")};
    let local=Provider{url:var("LOCAL_QWEN_BRIDGE_URL"),key:var("LOCAL_QWEN_BRIDGE_API_KEY")};
    for p in [&qwen,&vision,&runtime,&local] { check_provider(p)?; }
    let client=reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).timeout(Duration::from_secs(300)).redirect(reqwest::redirect::Policy::none()).no_proxy().build()?;
    let app=Arc::new(App{root,port,client,qwen,vision,runtime,local,vision_model:default("QWEN_VISION_MODEL",""),chat_model:default("QWEN_CHAT_MODEL","qwen3:0.6b"),embedding_model:default("QWEN_EMBED_MODEL","Qwen/Qwen3-Embedding-0.6B"),slots:Semaphore::new(4)});
    let router=Router::new().fallback(handle).with_state(app);
    let listener=tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST,port)).await?;
    println!("Kimodo Motion Studio [Rust]: http://127.0.0.1:{port}");
    axum::serve(listener,router).with_graceful_shutdown(async{let _=tokio::signal::ctrl_c().await;}).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn allowlist() { for p in ["index.html","src/app.js","node_modules/three/build/three.module.js"] { assert!(allowed_path(p)); } for p in ["server.js","backend-rust/Cargo.toml","src/../server.js","src/.env","src/../../etc/passwd","src/\\secret"] { assert!(!allowed_path(p)); } }
    #[test] fn route_contract(){assert_eq!(route("/api/runtime/status"),Some((Kind::Runtime,"status",Method::GET)));assert_eq!(route("/api/local/qwen"),Some((Kind::Local,"api/local/qwen",Method::POST)));assert!(route("/api/nope").is_none());}
    #[test] fn vision_contract(){let v=vision_payload("model",&json!({"text":"pose","images":["data:image/png;base64,aGVsbG8="]})).unwrap();assert_eq!(v["model"],"model");assert_eq!(v["messages"][0]["content"][1]["type"],"image_url");assert!(vision_payload("model",&json!({"text":"pose","images":["https://example.com/image"]})).is_err());}
    #[test] fn local_only(){assert!(local_host("localhost:5173",5173));assert!(!local_host("attacker.example:5173",5173));}
}
