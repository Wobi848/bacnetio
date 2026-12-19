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

/// The test plugin's description as a package's manifest.json.
const PLUGIN_MANIFEST: &str =
    r#"{"id":"test","name":"Test plugin","version":"1.0.0","api":1,"description":"For the tests"}"#;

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

/// Where a plugin's files are served, with the token only bacnetio's own page learns.
async fn files_of(app: &Router, id: &str) -> String {
    let (_, list, _) = call(app, Method::GET, "/api/plugins", "").await;
    let plugin = list
        .as_array()
        .unwrap()
        .iter()
        .find(|plugin| plugin["id"] == id)
        .unwrap();
    plugin["files"].as_str().unwrap().to_string()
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
    let files = files_of(&app, "pack").await;
    assert_eq!(plugin["files"], files.as_str());
    let token = files.split('/').nth(5).unwrap();
    assert_eq!(token.len(), 32, "{files}");

    // each file with its own type, in a sandbox that allows its own folder and no requests
    let host = [("host", "127.0.0.1:8081")];
    let (status, body, headers) =
        call_with(&app, Method::GET, &format!("{files}page.js"), "", &host).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, Some("run()")));
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(policy.starts_with("sandbox allow-scripts;"), "{policy}");
    assert!(
        policy.contains(&format!(
            "script-src 'unsafe-inline' http://127.0.0.1:8081{files};"
        )),
        "{policy}"
    );
    assert!(policy.contains("connect-src 'none'"), "{policy}");
    assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    let (_, body, _) = call(&app, Method::GET, &format!("{files}texts/de.json"), "").await;
    assert_eq!(body, json!({ "hello": "Hallo" }));
    // the old route gives the entry, to bacnetio's own page only
    let (status, body, headers) =
        call_with(&app, Method::GET, "/api/plugins/pack/page", "", &[]).await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::OK, Some("<script src=\"page.js\"></script>"))
    );
    assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));

    // without the token, or with another, nothing; not even whether the plugin is there
    for path in [
        "/api/plugins/pack/files/page.js".to_string(),
        "/api/plugins/pack/files/00000000000000000000000000000000/page.js".to_string(),
        files.replace(token, &token[..31]) + "page.js",
        "/api/plugins/other/files/0/page.js".to_string(),
    ] {
        let (status, body, _) = call(&app, Method::GET, &path, "").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert!(!body.to_string().contains(token));
    }

    // nothing outside the folder, nothing that is not there
    for path in [
        "..%2F..%2Foff.json",
        "texts%2F..%2F..%2Foff.json",
        "%2Fetc%2Fpasswd",
    ] {
        let (status, body, _) = call(&app, Method::GET, &format!("{files}{path}"), "").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert!(!body.to_string().contains(token));
    }
    let (status, body, _) = call(&app, Method::GET, &format!("{files}gone.js"), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(!body.to_string().contains(token));
    let other = files.replace("/pack/", "/other/");
    let (status, _, _) = call(&app, Method::GET, &format!("{other}page.js"), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // switched off, its files are not served
    call(
        &app,
        Method::POST,
        "/api/plugins/pack/switch",
        r#"{"on":false}"#,
    )
    .await;
    let (status, _, _) = call(&app, Method::GET, &format!("{files}page.js"), "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    // without the token, off looks like anything else not there
    let (status, _, _) = call(&app, Method::GET, "/api/plugins/pack/files/x/page.js", "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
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
    let (status, _, _) = call(&app, Method::GET, &format!("{files}page.js"), "").await;
    assert_eq!(status, StatusCode::OK);
    let (status, body, _) = call(&app, Method::POST, "/api/plugins?replace=true", newer).await;
    assert_eq!(
        (status, body["version"].as_str()),
        (StatusCode::OK, Some("2.1.0"))
    );
    // the new package replaces the folder whole: the old script is gone
    let (status, _, _) = call(&app, Method::GET, &format!("{files}page.js"), "").await;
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
    let files = files_of(&app, "test").await;
    let (status, body, _) = call(&app, Method::GET, &format!("{files}index.html"), "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.as_str().unwrap().contains("hello"));
}

/// More that a package must not be: names Windows would take for one, an entry that is no page,
/// a description that is no text, and a ZIP that lies about how large its file unpacks.
#[tokio::test]
async fn a_package_that_cannot_be_kept_everywhere_is_refused() {
    let dir = data_dir("names");
    let app = app_in(&dir);
    let refused = |bytes: Vec<u8>| {
        let app = app.clone();
        async move {
            let (status, body, _) = call(&app, Method::POST, "/api/plugins", bytes).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
            body["error"].as_str().unwrap().to_string()
        }
    };
    assert_eq!(
        refused(package_with("INDEX.html", b"<p>big</p>")).await,
        "the package holds a name twice: INDEX.html"
    );
    // a file and a folder of the same name
    assert_eq!(
        refused(package(&[
            ("manifest.json", MANIFEST.as_bytes()),
            ("index.html", b""),
            ("a.js", b""),
            ("a.js/b.js", b""),
        ]))
        .await,
        "the package holds a name twice: a.js/b.js"
    );
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, content) in [
        ("manifest.json", MANIFEST),
        ("index.html", ""),
        ("a.js", ""),
    ] {
        writer.start_file(name, options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    writer.add_directory("A.js/", options).unwrap();
    assert_eq!(
        refused(writer.finish().unwrap().into_inner()).await,
        "the package holds a name twice: A.js"
    );
    assert_eq!(
        refused(package_with("nul.js", b"")).await,
        "the package holds a name Windows keeps for devices: nul.js"
    );
    assert_eq!(
        refused(package(&[
            (
                "manifest.json",
                br#"{"id":"pack","name":"n","version":"1","api":1,"entry":"page.js"}"#
            ),
            ("page.js", b"run()"),
        ]))
        .await,
        "the plugin's entry page.js must be an .html page"
    );
    assert_eq!(
        refused(package(&[
            ("manifest.json", &[0xff, 0xfe, b'{', b'}']),
            ("index.html", b""),
        ]))
        .await,
        "the plugin's description cannot be read: not UTF-8"
    );

    // a ZIP bomb: the headers say 100 bytes, the file unpacks to 33 MB; reading stops at the
    // size claimed, and the count of what came out stops it at 32 MB should a reader not
    let error = refused(understated_package()).await;
    assert!(
        error.starts_with("the package cannot be read: big.txt: File is larger than its declared"),
        "{error}"
    );
    let names: Vec<_> = std::fs::read_dir(dir.join("plugins"))
        .map(|entries| entries.flatten().map(|entry| entry.file_name()).collect())
        .unwrap_or_default();
    assert!(names.is_empty(), "{names:?}");
}

/// A package whose big file claims, in both its headers, to be 100 bytes unpacked.
fn understated_package() -> Vec<u8> {
    let mut bytes = package_with("big.txt", &vec![0u8; 33 * 1024 * 1024]);
    let claim = 100u32.to_le_bytes();
    let name = b"big.txt";
    // the local header (size at 22, name at 30) and the central one (size at 24, name at 46)
    for (signature, size_at, name_at) in [(b"PK\x03\x04", 22, 30), (b"PK\x01\x02", 24, 46)] {
        let start = (0..bytes.len() - name_at - name.len())
            .find(|&at| {
                bytes[at..].starts_with(signature) && bytes[at + name_at..].starts_with(name)
            })
            .unwrap();
        bytes[start + size_at..start + size_at + 4].copy_from_slice(&claim);
    }
    bytes
}

/// Two installs at once (a double click, two tabs) each finish whole: the plugin is one of them.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn installs_at_the_same_time_do_not_mix() {
    let dir = data_dir("race");
    let app = app_in(&dir);
    let version = |n: usize| {
        package(&[
            (
                "manifest.json",
                MANIFEST.replace("2.0.0", &format!("2.0.{n}")).as_bytes(),
            ),
            ("index.html", format!("<p>{n}</p>").as_bytes()),
            ("data/a.json", b"{}"),
            ("data/b.json", b"{}"),
            ("data/c.json", b"{}"),
        ])
    };
    let installs: Vec<_> = (0..32)
        .map(|n| {
            let app = app.clone();
            let body = version(n);
            tokio::spawn(async move {
                call(&app, Method::POST, "/api/plugins?replace=true", body)
                    .await
                    .0
            })
        })
        .collect();
    for install in installs {
        assert_eq!(install.await.unwrap(), StatusCode::OK);
    }
    let folder = dir.join("plugins");
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(folder.join("pack/manifest.json")).unwrap()).unwrap();
    let n = manifest["version"]
        .as_str()
        .unwrap()
        .strip_prefix("2.0.")
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.join("pack/index.html")).unwrap(),
        format!("<p>{n}</p>")
    );
    let names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    assert!(names.iter().all(|name| !name.starts_with('.')), "{names:?}");
}

/// A crash in the middle of an install is set right at the next start: the folder moved aside
/// comes back, what was half unpacked goes.
#[tokio::test]
async fn an_interrupted_install_is_set_right_at_the_start() {
    let dir = data_dir("interrupted");
    let folder = dir.join("plugins");
    for (path, content) in [
        (".pack.old/manifest.json", MANIFEST),
        (".pack.old/index.html", "<p>old</p>"),
        (".pack.new/index.html", "<p>half</p>"),
        (
            "test/manifest.json",
            &PLUGIN_MANIFEST.replace("1.0.0", "2.0.0"),
        ),
        ("test/index.html", "<p>new</p>"),
        (".test.old/index.html", "<p>replaced</p>"),
    ] {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    let app = app_in(&dir);
    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    let versions: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|plugin| {
            (
                plugin["id"].as_str().unwrap(),
                plugin["version"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(versions, [("pack", "2.0.0"), ("test", "2.0.0")]);
    assert_eq!(
        std::fs::read_to_string(folder.join("pack/index.html")).unwrap(),
        "<p>old</p>"
    );
    for gone in [".pack.old", ".pack.new", ".test.old"] {
        assert!(!folder.join(gone).exists(), "{gone}");
    }
}

/// Moving old plugins: one already in its folder is not overwritten, one that cannot be read does
/// not stop the others, and a second start changes nothing.
#[tokio::test]
async fn old_plugins_move_once_and_each_on_its_own() {
    let dir = data_dir("old-many");
    let folder = dir.join("plugins");
    std::fs::create_dir_all(folder.join("test")).unwrap();
    std::fs::write(
        folder.join("test/manifest.json"),
        PLUGIN_MANIFEST.replace("1.0.0", "3.0.0"),
    )
    .unwrap();
    std::fs::write(folder.join("test/index.html"), "<p>newer</p>").unwrap();
    std::fs::write(folder.join("test.bacnetio-plugin.html"), PLUGIN).unwrap();
    // cannot be read as a file
    std::fs::create_dir_all(folder.join("broken.bacnetio-plugin.html")).unwrap();
    let other = PLUGIN.replace("\"test\"", "\"other\"");
    std::fs::write(folder.join("other.bacnetio-plugin.html"), &other).unwrap();

    for _ in 0..2 {
        let app = app_in(&dir);
        let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
        let versions: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|plugin| {
                (
                    plugin["id"].as_str().unwrap(),
                    plugin["version"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(versions, [("other", "1.0.0"), ("test", "3.0.0")]);
        assert_eq!(
            std::fs::read_to_string(folder.join("test/index.html")).unwrap(),
            "<p>newer</p>"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("other/index.html")).unwrap(),
            other
        );
        assert!(!folder.join("test.bacnetio-plugin.html").exists());
        assert!(!folder.join("other.bacnetio-plugin.html").exists());
        assert!(folder.join("broken.bacnetio-plugin.html").exists());
    }
}

/// A plugin's frame has an opaque origin and sends `Origin: null`. It may read its files with the
/// token, nothing without, and nothing else of the API: a page elsewhere can frame the same way.
#[tokio::test]
async fn an_opaque_origin_reads_plugin_files_only_with_the_token() {
    let dir = data_dir("origin");
    let mut state = AppState::with_data_dir(dir.clone()).unwrap();
    state.web_address = Some(([127, 0, 0, 1], 8081).into());
    let app = server::router(Arc::new(state));
    let own = [("host", "127.0.0.1:8081")];
    let opaque = [("host", "127.0.0.1:8081"), ("origin", "null")];
    let (status, _, _) = call_with(
        &app,
        Method::POST,
        "/api/plugins",
        package_with("page.js", b"run()"),
        &own,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, list, _) = call_with(&app, Method::GET, "/api/plugins", "", &own).await;
    let files = list[0]["files"].as_str().unwrap();

    let (status, body, headers) =
        call_with(&app, Method::GET, &format!("{files}page.js"), "", &opaque).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, Some("run()")));
    assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");

    let token = files.split('/').nth(5).unwrap();
    for path in [
        "/api/plugins/pack/files/page.js".to_string(),
        "/api/plugins/pack/files/00000000000000000000000000000000/page.js".to_string(),
        files.replace(token, &token.to_uppercase()) + "page.js",
        "/api/plugins/pack/page".to_string(),
        "/api/plugins/pack/store".to_string(),
        "/api/plugins".to_string(),
        "/api/info".to_string(),
    ] {
        let (status, body, headers) = call_with(&app, Method::GET, &path, "", &opaque).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
        assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
        assert!(!body.to_string().contains(token));
    }
    for path in [
        "/api/plugins",
        "/api/plugins/pack/switch",
        "/api/plugins/pack/remove",
        "/api/plugins/pack/store",
        &format!("{files}page.js"),
    ] {
        let (status, _, _) = call_with(&app, Method::POST, path, "{}", &opaque).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
    }
    assert!(dir.join("plugins/pack/page.js").exists());
}

/// A package whose manifest names an icon, with these files beside the page.
fn package_with_icon(icon: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let manifest = format!(
        r#"{{"id":"pack","name":"Package plugin","version":"2.0.0","api":1,"icon":"{icon}"}}"#
    );
    let mut all: Vec<(&str, &[u8])> = vec![
        ("manifest.json", manifest.as_bytes()),
        ("index.html", b"<p>page</p>"),
    ];
    all.extend_from_slice(files);
    package(&all)
}

#[tokio::test]
async fn a_package_may_bring_an_icon_and_a_bad_one_is_refused_in_words() {
    let app = app("icon");
    let refused = |bytes: Vec<u8>| {
        let app = app.clone();
        async move {
            let (status, body, _) = call(&app, Method::POST, "/api/plugins", bytes).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
            body["error"].as_str().unwrap().to_string()
        }
    };
    assert_eq!(
        refused(package_with_icon("icon.svg", &[])).await,
        "the plugin's icon icon.svg is missing in the package"
    );
    assert_eq!(
        refused(package_with_icon("icon.png", &[("icon.png", b"x")])).await,
        "the plugin's icon icon.png must be an .svg file"
    );
    assert_eq!(
        refused(package_with_icon("../icon.svg", &[])).await,
        "the package holds a path outside itself: ../icon.svg"
    );
    let big = vec![b' '; 32 * 1024 + 1];
    assert_eq!(
        refused(package_with_icon("icon.svg", &[("icon.svg", &big)])).await,
        "the plugin's icon icon.svg is larger than 32 KB"
    );
    // nothing of the refused packages was kept
    let (_, list, _) = call(&app, Method::GET, "/api/plugins", "").await;
    assert_eq!(list.as_array().unwrap().len(), 0);

    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"/>";
    let ok = package_with_icon("img/icon.svg", &[("img/icon.svg", svg)]);
    let (status, plugin, _) = call(&app, Method::POST, "/api/plugins", ok).await;
    assert_eq!(status, StatusCode::OK, "{plugin}");
    assert_eq!(plugin["icon"], "img/icon.svg");

    // served as a picture, also while the plugin is switched off (the settings show it then)
    let files = files_of(&app, "pack").await;
    let (_, _, _) = call(
        &app,
        Method::POST,
        "/api/plugins/pack/switch",
        r#"{"on":false}"#,
    )
    .await;
    let (status, _, headers) =
        call_with(&app, Method::GET, &format!("{files}img/icon.svg"), "", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "image/svg+xml");
    let (status, _, _) = call(&app, Method::GET, &format!("{files}index.html"), "").await;
    assert_eq!(status, StatusCode::CONFLICT);

    // a package without an icon, and a single page, say none
    let (_, plugin, _) = call(
        &app,
        Method::POST,
        "/api/plugins?replace=true",
        package_with("a.js", b"x"),
    )
    .await;
    assert!(plugin.get("icon").is_none(), "{plugin}");
}
