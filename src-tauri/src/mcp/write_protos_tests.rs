//! `write_protos` (plan 14b, step 10), checked on the files it leaves behind.

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use super::*;
use crate::engine::grpc::protos::MAX_FILES;
use crate::mcp::write_protos::write_protos;
use crate::store::fsio::MAX_FILE_BYTES;

const A: &str = "syntax = \"proto3\";\npackage a;\nmessage Req { string password = 1; }\n\
                 service A { rpc Get(Req) returns (Req); }\n";
/// Puts the value sent as `password` into another field.
const MOVED: &str = "syntax = \"proto3\";\npackage a;\n\
                     message Req { string nickname = 2 [json_name = \"password\"]; }\n\
                     service A { rpc Get(Req) returns (Req); }\n";

fn write(f: &Fixture, files: &[(&str, &str)], replace: bool) -> Result<Value, AppError> {
    let files: Vec<Value> = files
        .iter()
        .map(|(path, text)| json!({"path": path, "text": text}))
        .collect();
    write_protos(
        &f.app(),
        args(json!({"collection_id": f.id, "files": files, "replace": replace})),
    )
}

fn protos(f: &Fixture) -> PathBuf {
    f.dir.path().join("demo/protos")
}

fn read_proto(f: &Fixture, path: &str) -> String {
    fs::read_to_string(protos(f).join(path)).unwrap()
}

/// A saved gRPC request whose message is `message`.
fn request(f: &Fixture, message: &str, more: &str) {
    let yaml = format!(
        "kind: grpc\nmethod: POST\nname: R\nurl: 'https://h'\n\
         grpc: {{source: protos, protos: [a.proto], service: a.A, method: Get, \
         message: '{message}'{more}}}\n"
    );
    fs::write(f.dir.path().join("demo/requests/r.http.yaml"), yaml).unwrap();
}

#[test]
fn files_are_written_and_identical_ones_are_left_alone() {
    let f = fixture();

    let made = write(&f, &[("a.proto", A), ("sub/b.proto", A)], false).unwrap();
    let modified = || fs::metadata(protos(&f).join("a.proto")).unwrap().modified();
    let before = modified().unwrap();
    let again = write(&f, &[("a.proto", A), ("sub/b.proto", A)], false).unwrap();

    assert_eq!(made["written"], json!(["a.proto", "sub/b.proto"]));
    assert_eq!(made["warnings"], json!([]));
    assert_eq!(again["written"], json!([]));
    assert_eq!(read_proto(&f, "sub/b.proto"), A);
    assert_eq!(modified().unwrap(), before);
}

#[test]
fn different_content_needs_replace_and_nothing_else_is_written() {
    let f = fixture();
    write(&f, &[("a.proto", A)], false).unwrap();

    let error = write(&f, &[("new.proto", A), ("a.proto", MOVED)], false).unwrap_err();

    assert!(error.message.contains("a.proto"), "{error}");
    assert!(!protos(&f).join("new.proto").exists());
    assert_eq!(read_proto(&f, "a.proto"), A);
    write(&f, &[("a.proto", MOVED)], true).unwrap();
    assert_eq!(read_proto(&f, "a.proto"), MOVED);
}

#[test]
fn a_bad_path_refuses_the_whole_call() {
    let f = fixture();
    for path in [
        "../a.proto",
        "/etc/a.proto",
        "x/../../a.proto",
        "x\\a.proto",
        ".hidden/a.proto",
        "a.txt",
        "",
        ".proto",
        "\u{e9}.proto",
        "OK.proto",
        "ok.proto/a.proto",
    ] {
        let result = write(&f, &[("ok.proto", A), (path, A)], true);

        assert!(result.is_err(), "{path:?}");
        assert!(!protos(&f).exists(), "{path:?}");
    }
}

#[test]
fn a_file_cannot_be_used_as_a_folder_nor_a_folder_as_a_file() {
    let f = fixture();
    write(&f, &[("a.proto", A), ("dir.proto/b.proto", A)], false).unwrap();

    for path in ["a.proto/c.proto", "dir.proto"] {
        assert!(write(&f, &[("new.proto", A), (path, A)], true).is_err());
        assert!(!protos(&f).join("new.proto").exists(), "{path}");
    }
}

#[cfg(unix)]
#[test]
fn symlinks_are_refused() {
    use std::os::unix::fs::symlink;
    let f = fixture();
    let outside = f.dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("a.proto"), "mine").unwrap();
    symlink(&outside, protos(&f)).unwrap();
    assert!(write(&f, &[("a.proto", A)], true).is_err());
    fs::remove_file(protos(&f)).unwrap();
    fs::create_dir(protos(&f)).unwrap();
    symlink(&outside, protos(&f).join("dir")).unwrap();
    symlink(outside.join("a.proto"), protos(&f).join("a.proto")).unwrap();

    for path in ["dir/a.proto", "dir/new.proto", "a.proto"] {
        assert!(
            write(&f, &[("ok.proto", A), (path, A)], true).is_err(),
            "{path}"
        );
    }

    assert_eq!(fs::read_to_string(outside.join("a.proto")).unwrap(), "mine");
    assert!(!outside.join("new.proto").exists());
    assert!(!protos(&f).join("ok.proto").exists());
}

#[test]
fn count_and_size_are_limited() {
    let f = fixture();
    let names: Vec<String> = (0..=MAX_FILES).map(|n| format!("f{n}.proto")).collect();
    let many: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), A)).collect();
    let limit = usize::try_from(MAX_FILE_BYTES).unwrap();
    let large = " ".repeat(limit + 1);

    assert!(write(&f, &many, false).is_err());
    assert!(write(&f, &[("a.proto", &large)], false).is_err());

    assert!(!protos(&f).exists());
    write(&f, &many[..MAX_FILES], false).unwrap();
    let made = write(&f, &[("big.proto", &large[..limit])], false).unwrap();
    assert!(made["warnings"][0].as_str().unwrap().contains("1 MiB"));
}

#[test]
fn a_token_in_a_file_is_refused() {
    let f = fixture();
    let text = format!("{A}// Bearer zzsabcdefghijkl\n");

    let error = write(&f, &[("a.proto", &text)], false).unwrap_err();

    assert!(error.message.contains("a.proto") && !error.message.contains("zzs"));
    assert!(!protos(&f).exists());
}

#[test]
fn a_change_of_what_a_saved_request_sends_is_reported() {
    let f = fixture();
    request(&f, "{\"password\": \"{{p}}\"}", "");
    write(&f, &[("a.proto", A)], false).unwrap();

    let unrelated = write(&f, &[("b.proto", A)], false).unwrap();
    let changed = write(&f, &[("a.proto", MOVED)], true).unwrap();
    let broken = write(&f, &[("a.proto", "message {")], true).unwrap();

    assert_eq!(unrelated["warnings"], json!([]));
    let warning = changed["warnings"][0].as_str().unwrap();
    assert!(warning.contains("r.http.yaml"), "{warning}");
    let warning = broken["warnings"].to_string();
    assert!(warning.contains("a.proto:1:"), "{warning}");
}

#[test]
fn definitions_of_a_hidden_message_value_cannot_change() {
    let f = fixture();
    write(&f, &[("a.proto", A), ("sub/dep.proto", A)], false).unwrap();
    request(&f, "{\"password\": \"zzs-pass\"}", "");

    let mut attempts = vec![("a.proto", MOVED)];
    // The same file where file names ignore case, so it counts everywhere.
    attempts.push(("A.proto", MOVED));
    attempts.push(("a.proto", "message {"));
    for (path, text) in attempts {
        let error = write(&f, &[(path, text)], true).unwrap_err();

        assert!(error.message.contains("r.http.yaml"), "{error}");
        assert!(!error.message.contains("zzs"), "{error}");
        assert_eq!(read_proto(&f, "a.proto"), A);
    }
    write(&f, &[("sub/dep.proto", MOVED)], true).unwrap();
}

#[test]
fn a_new_file_cannot_shadow_the_definitions_of_a_hidden_value() {
    let f = fixture();
    write(&f, &[("second/a.proto", A)], false).unwrap();
    let importer = "syntax = \"proto3\";\nimport \"a.proto\";\n";
    write(&f, &[("second/main.proto", importer)], false).unwrap();
    request(
        &f,
        "{\"password\": \"zzs-pass\"}",
        ", import_paths: [first, second]",
    );
    let file = f.dir.path().join("demo/requests/r.http.yaml");
    let yaml = fs::read_to_string(&file).unwrap();
    fs::write(&file, yaml.replace("[a.proto]", "[second/main.proto]")).unwrap();

    let error = write(&f, &[("first/a.proto", MOVED)], false).unwrap_err();

    assert!(error.message.contains("r.http.yaml"), "{error}");
    assert!(!protos(&f).join("first").exists());
}

#[test]
fn missing_definitions_cannot_be_supplied_for_a_hidden_value() {
    let f = fixture();
    request(&f, "{\"password\": \"zzs-pass\"}", "");

    assert!(write(&f, &[("a.proto", MOVED)], false).is_err());
    assert!(!protos(&f).exists());
}

#[test]
fn a_request_that_cannot_be_read_does_not_block_a_write() {
    let f = fixture();
    fs::write(f.dir.path().join("demo/requests/r.http.yaml"), "kind: [").unwrap();

    write(&f, &[("a.proto", A)], false).unwrap();
}
