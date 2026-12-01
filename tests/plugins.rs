//! Plugins through the HTTP API: install, list, switch, serve, store, remove; as a single page and
//! as a package.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use bacnetio::server::{self, AppState};
use serde_json::{Value, json};
use tower::ServiceExt;

const PLUGIN: &str = r#"<!doctype html><title>Test</title>
<script type="application/json" id="bacnetio-plugin">
{"id":"test","name":"Test plugin","version":"1.0.0","api":1,"description":"For the tests"}
</script><p>hello</p>"#;

const MANIFEST: &str = r#"{"id":"pack","name":"Package plugin","version":"2.0.0","api":1,
"description":"In several files"}"#;

fn data_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bacnetio-plugins-{name}-{}", std::process::id()));
    // left over from an aborted run
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn app_in(dir: &Path) -> Router {
    server::router(Arc::new(
        AppState::with_data_dir(dir.to_path_buf()).unwrap(),
    ))
}

fn app(name: &str) -> Router {
    app_in(&data_dir(name))
}

/// A ZIP of these files, as any ZIP program makes it.
fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for (name, content) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// The package plugin with one more file.
fn package_with(name: &str, content: &[u8]) -> Vec<u8> {
    package(&[
        ("manifest.json", MANIFEST.as_bytes()),
        ("index.html", b"<script src=\"page.js\"></script>"),
        (name, content),
    ])
}

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    body: impl Into<Body>,
) -> (StatusCode, Value, Option<String>) {
    let (status, body, headers) = call_with(app, method, path, body, &[]).await;
    (
        status,
        body,
        headers
            .get(header::CONTENT_SECURITY_POLICY)
            .map(|value| value.to_str().unwrap().to_string()),
    )
}

async fn call_with(
    app: &Router,
    method: Method,
    path: &str,
    body: impl Into<Body>,
    headers: &[(&str, &str)],
) -> (StatusCode, Value, axum::http::HeaderMap) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(body.into()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()));
    (status, body, headers)
}

#[tokio::test]
async fn a_plugin_is_installed_switched_and_removed() {
    let app = app("life");
    let (status, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!((status, list), (StatusCode::OK, json!([])));

    let (status, plugin, _) = call(&app, Method::POST, "/api/plugins", PLUGIN).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (plugin["id"].as_str(), plugin["on"].as_bool()),
        (Some("test"), Some(true))
    );
    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(list[0]["name"], "Test plugin");

    // the same id again only when the user agreed to replace it
    let (status, body, _) = call(&app, Method::POST, "/api/plugins", PLUGIN).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body["error"],
        "plugin Test plugin 1.0.0 is installed already"
    );
    let newer = PLUGIN.replace("1.0.0", "1.1.0");
    let (status, body, _) = call(&app, Method::POST, "/api/plugins?replace=true", newer).await;
    assert_eq!(
        (status, body["version"].as_str()),
        (StatusCode::OK, Some("1.1.0"))
    );

    // the page comes in a sandbox that allows its own scripts and nothing else
    let (status, page, policy) = call(&app, Method::GET, "/api/plugins/test/page", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.as_str().unwrap().contains("hello"));
    let policy = policy.unwrap();
    assert!(policy.starts_with("sandbox allow-scripts;"), "{policy}");
    assert!(!policy.contains("allow-same-origin"));

    let (status, body, _) = call(
        &app,
        Method::POST,
        "/api/plugins/test/switch",
        r#"{"on":false}"#,
    )
    .await;
    assert_eq!(
        (status, body["on"].as_bool()),
        (StatusCode::OK, Some(false))
    );
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/test/page", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    call(
        &app,
        Method::POST,
        "/api/plugins/test/switch",
        r#"{"on":true}"#,
    )
    .await;

    // the plugin's own store
    let (_, kept, _) = call(&app, Method::GET, "/api/plugins/test/store", "").await;
    assert_eq!(kept, Value::Null);
    call(
        &app,
        Method::POST,
        "/api/plugins/test/store",
        r#"{"checked":3}"#,
    )
    .await;
    let (_, kept, _) = call(&app, Method::GET, "/api/plugins/test/store", "").await;
    assert_eq!(kept, json!({ "checked": 3 }));

    let (status, _, _) = call(&app, Method::POST, "/api/plugins/test/remove", "").await;
    assert_eq!(status, StatusCode::OK);
    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(list, json!([]));
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/test/store", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn what_is_not_a_plugin_is_refused() {
    let app = app("refused");
    let (status, body, _) = call(&app, Method::POST, "/api/plugins", "<html>a page</html>").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"],
        "not a bacnetio plugin: the description is missing"
    );
    // an id from the address never reaches the file system unchecked
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/..%2Foff/page", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn without_a_data_folder_there_are_no_plugins() {
    let app = server::router(Arc::new(AppState::default()));
    let (status, body, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "plugins need a data folder");
}

/// What a package must not be is refused in words, and nothing of it lands on disk.
#[tokio::test]
async fn a_package_that_is_not_safe_is_refused() {
    let dir = data_dir("unsafe");
    let app = app_in(&dir);
    let refused = |bytes: Vec<u8>| {
        let app = app.clone();
        async move {
            let (status, body, _) = call(&app, Method::POST, "/api/plugins", bytes).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
            body["error"].as_str().unwrap().to_string()
        }
    };
    let outside = "the package holds a path outside itself: ";
    for path in [
        "../evil.js",
        "a/../../evil.js",
        "/etc/evil.js",
        "C:/evil.js",
        "a\\evil.js",
    ] {
        assert_eq!(
            refused(package_with(path, b"x")).await,
            format!("{outside}{path}")
        );
    }
    // a link in the package could point anywhere
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    writer.start_file("manifest.json", options).unwrap();
    writer.write_all(MANIFEST.as_bytes()).unwrap();
    writer.start_file("index.html", options).unwrap();
    writer
        .add_symlink("page.js", "/etc/passwd", options)
        .unwrap();
    assert_eq!(
        refused(writer.finish().unwrap().into_inner()).await,
        format!("{outside}page.js")
    );

    assert_eq!(
        refused(package_with("run.exe", b"MZ")).await,
        "a file of this type is not allowed: run.exe"
    );
    assert_eq!(
        refused(package_with("LICENSE", b"MIT")).await,
        "a file of this type is not allowed: LICENSE"
    );
    // packed small, unpacked beyond 32 MB: the size counts as it comes out, not as the header says
    let zeros = vec![0u8; 33 * 1024 * 1024];
    assert_eq!(
        refused(package_with("big.txt", &zeros)).await,
        "the package is too large: more than 32 MB unpacked"
    );
    let names: Vec<String> = (0..500).map(|n| format!("data/{n}.json")).collect();
    let mut files: Vec<(&str, &[u8])> = vec![("manifest.json", MANIFEST.as_bytes())];
    files.extend(names.iter().map(|name| (name.as_str(), &b"{}"[..])));
    assert_eq!(
        refused(package(&files)).await,
        "the package is too large: more than 500 files"
    );
    assert_eq!(
        refused(vec![b'x'; 8 * 1024 * 1024 + 1]).await,
        "the package is too large: more than 8 MB packed"
    );

    assert_eq!(
        refused(package(&[("index.html", b"<p>hi</p>")])).await,
        "not a bacnetio plugin: manifest.json is missing"
    );
    // a manifest.json in a folder is not at the top
    assert_eq!(
        refused(package(&[
            ("pack/manifest.json", MANIFEST.as_bytes()),
            ("pack/index.html", b"<p>hi</p>"),
        ]))
        .await,
        "not a bacnetio plugin: manifest.json is missing"
    );
    let manifest = |text: &str| package(&[("manifest.json", text.as_bytes()), ("index.html", b"")]);
    assert!(
        refused(manifest("{not json"))
            .await
            .starts_with("the plugin's description cannot be read")
    );
    assert_eq!(
        refused(manifest(
            r#"{"id":"pack","name":"n","version":"1","api":2}"#
        ))
        .await,
        "the plugin needs plugin API version 2; this bacnetio has version 1"
    );
    assert!(
        refused(manifest(
            r#"{"id":"../x","name":"n","version":"1","api":1}"#
        ))
        .await
        .contains("plugin id")
    );
    assert_eq!(
        refused(manifest(
            r#"{"id":"pack","name":"n","version":"1","api":1,"entry":"start.html"}"#
        ))
        .await,
        "the plugin's entry start.html is missing in the package"
    );

    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(list, json!([]));
    assert!(!dir.join("plugins").join("pack").exists());
}

#[tokio::test]
async fn a_package_is_installed_served_replaced_and_removed() {
    let dir = data_dir("package");
    let app = app_in(&dir);
    let first = package(&[
        ("manifest.json", MANIFEST.as_bytes()),
        ("index.html", b"<script src=\"page.js\"></script>"),
        ("page.js", b"run()"),
        ("texts/de.json", b"{\"hello\":\"Hallo\"}"),
    ]);
    let (status, plugin, _) = call(&app, Method::POST, "/api/plugins", first).await;
    assert_eq!(status, StatusCode::OK, "{plugin}");
    assert_eq!(
        (plugin["id"].as_str(), plugin["entry"].as_str()),
        (Some("pack"), Some("index.html"))
    );

    // each file with its own type, in a sandbox that allows its own folder and no requests
    let host = [("host", "127.0.0.1:8081")];
    let (status, body, headers) = call_with(
        &app,
        Method::GET,
        "/api/plugins/pack/files/page.js",
        "",
        &host,
    )
    .await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, Some("run()")));
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(policy.starts_with("sandbox allow-scripts;"), "{policy}");
    assert!(
        policy
            .contains("script-src 'unsafe-inline' http://127.0.0.1:8081/api/plugins/pack/files/;"),
        "{policy}"
    );
    assert!(policy.contains("connect-src 'none'"), "{policy}");
    let (_, body, _) = call(
        &app,
        Method::GET,
        "/api/plugins/pack/files/texts/de.json",
        "",
    )
    .await;
    assert_eq!(body, json!({ "hello": "Hallo" }));
    // the old route gives the entry
    let (status, body, _) = call(&app, Method::GET, "/api/plugins/pack/page", "").await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::OK, Some("<script src=\"page.js\"></script>"))
    );

    // nothing outside the folder, nothing that is not there
    for path in [
        "..%2F..%2Foff.json",
        "texts%2F..%2F..%2Foff.json",
        "%2Fetc%2Fpasswd",
    ] {
        let (status, _, _) = call(
            &app,
            Method::GET,
            &format!("/api/plugins/pack/files/{path}"),
            "",
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
    }
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/pack/files/gone.js", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/other/files/page.js", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // switched off, its files are not served
    call(
        &app,
        Method::POST,
        "/api/plugins/pack/switch",
        r#"{"on":false}"#,
    )
    .await;
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/pack/files/page.js", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    call(
        &app,
        Method::POST,
        "/api/plugins/pack/switch",
        r#"{"on":true}"#,
    )
    .await;

    // again only when asked; the refusal names the newcomer for the question
    let newer = package(&[
        (
            "manifest.json",
            MANIFEST.replace("2.0.0", "2.1.0").as_bytes(),
        ),
        ("index.html", b"<p>new</p>"),
    ]);
    let (status, body, _) = call(&app, Method::POST, "/api/plugins", newer.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body["error"],
        "plugin Package plugin 2.0.0 is installed already"
    );
    assert_eq!(body["plugin"]["version"], "2.1.0");
    // a broken update leaves the old one working
    let broken = package_with("evil.exe", b"MZ");
    let (status, _, _) = call(&app, Method::POST, "/api/plugins?replace=true", broken).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/pack/files/page.js", "").await;
    assert_eq!(status, StatusCode::OK);
    let (status, body, _) = call(&app, Method::POST, "/api/plugins?replace=true", newer).await;
    assert_eq!(
        (status, body["version"].as_str()),
        (StatusCode::OK, Some("2.1.0"))
    );
    // the new package replaces the folder whole: the old script is gone
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/pack/files/page.js", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let folder = dir.join("plugins");
    let names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    assert!(names.iter().all(|name| !name.starts_with('.')), "{names:?}");

    call(
        &app,
        Method::POST,
        "/api/plugins/pack/store",
        r#"{"kept":1}"#,
    )
    .await;
    let (status, _, _) = call(&app, Method::POST, "/api/plugins/pack/remove", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(!folder.join("pack").exists());
    assert!(!folder.join("pack.store.json").exists());
    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(list, json!([]));
}

/// A plugin installed as one page by an earlier bacnetio moves into its folder at the start,
/// with its store and its state.
#[tokio::test]
async fn an_old_installed_plugin_moves_into_its_folder() {
    let dir = data_dir("old");
    let folder = dir.join("plugins");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("test.bacnetio-plugin.html"), PLUGIN).unwrap();
    std::fs::write(folder.join("test.store.json"), r#"{"seen":4}"#).unwrap();
    std::fs::write(folder.join("off.json"), r#"["test"]"#).unwrap();

    let app = app_in(&dir);
    assert!(!folder.join("test.bacnetio-plugin.html").exists());
    assert_eq!(
        std::fs::read_to_string(folder.join("test").join("index.html")).unwrap(),
        PLUGIN
    );
    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(
        (list[0]["id"].as_str(), list[0]["on"].as_bool()),
        (Some("test"), Some(false))
    );
    let (_, kept, _) = call(&app, Method::GET, "/api/plugins/test/store", "").await;
    assert_eq!(kept, json!({ "seen": 4 }));
    call(
        &app,
        Method::POST,
        "/api/plugins/test/switch",
        r#"{"on":true}"#,
    )
    .await;
    let (status, body, _) = call(&app, Method::GET, "/api/plugins/test/files/index.html", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.as_str().unwrap().contains("hello"));
}
