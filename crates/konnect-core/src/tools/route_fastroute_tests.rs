//! Tests of the fastroute engine's handler glue (`route_fastroute.rs`). The
//! scheduler, the judge and the process runner have their own tests; here the
//! engine switch, the user config reader, the refusals that come before anything
//! routes, the folder clean-up and the result's shape are checked. Each guard has
//! a refusal test and an honest-case test: that pair is its negative control.

use super::*;
use crate::fastroute::Held;
use crate::route_judge::{Gates, Measures};
use crate::route_search::Lanes;
use crate::router::ToolRouter;
use crate::tools::integration::handle_route_specctra_dsn;
use crate::tools::route_pairs::{PairsPlan, ResolvedPair, UnresolvedPair};
use crate::tools::ServerConfig;
use std::collections::BTreeMap;
use std::time::Duration;

fn ctx() -> Arc<ToolContext> {
    Arc::new(ToolContext::new(
        ServerConfig::default(),
        Arc::new(ToolRouter::new()),
    ))
}

fn body(result: &CallToolResult) -> Value {
    let ToolContent::Text { text } = &result.content[0] else {
        panic!("expected text");
    };
    serde_json::from_str(text).unwrap_or_else(|_| panic!("not JSON: {text}"))
}

fn kind(result: &CallToolResult) -> String {
    body(result)["error"]["kind"]
        .as_str()
        .unwrap_or_else(|| panic!("no error kind in {:?}", result.content))
        .to_string()
}

fn message(result: &CallToolResult) -> String {
    body(result)["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// `{ key: value }`, the key a variable.
fn one(key: &str, value: &Value) -> Value {
    let mut args = json!({});
    args[key] = value.clone();
    args
}

fn refused(args: Value) -> CallToolResult {
    route_engine(&args).expect_err("the call is refused")
}

// ─── route_engine ────────────────────────────────────────────────────────────

#[test]
fn the_default_engine_is_fastroute() {
    assert_eq!(route_engine(&json!({})).ok(), Some(Engine::Fastroute));
    assert_eq!(
        route_engine(&json!({ "engine": null })).ok(),
        Some(Engine::Fastroute)
    );
    assert_eq!(
        route_engine(&json!({ "engine": "fastroute" })).ok(),
        Some(Engine::Fastroute)
    );
}

#[test]
fn freerouting_is_chosen_by_name() {
    assert_eq!(
        route_engine(&json!({ "engine": "freerouting" })).ok(),
        Some(Engine::Freerouting)
    );
}

#[test]
fn an_engine_that_is_not_one_of_the_two_is_refused() {
    for value in [json!("freerouter"), json!("Fastroute"), json!(""), json!(5)] {
        let result = refused(json!({ "engine": value }));
        assert!(result.is_error);
        assert_eq!(kind(&result), "invalid_argument", "{value}");
        assert_eq!(body(&result)["error"]["field"], "engine");
    }
}

#[test]
fn every_freerouting_argument_is_refused_by_name_under_fastroute() {
    let samples = [
        ("jar_path", json!("/x/freerouting.jar")),
        ("java_path", json!("/x/java")),
        ("max_passes", json!(20)),
        ("optimizer_enabled", json!(true)),
        ("job_timeout_seconds", json!(60)),
        ("overall_timeout_seconds", json!(900)),
    ];
    assert_eq!(
        samples.len(),
        FREEROUTING_ONLY.len(),
        "a sample for every Freerouting-only argument"
    );
    for (name, value) in samples {
        assert!(FREEROUTING_ONLY.contains(&name), "{name}");
        // By default, and with the engine named.
        for engine in [None, Some("fastroute")] {
            let mut args = one(name, &value);
            if let Some(engine) = engine {
                args["engine"] = json!(engine);
            }
            let result = refused(args);
            assert_eq!(kind(&result), "invalid_argument", "{name}");
            assert_eq!(body(&result)["error"]["field"], json!(name));
            let text = message(&result);
            assert!(text.contains(name), "{text}");
            assert!(text.contains("engine: \"freerouting\""), "{text}");
        }
        // The honest case: the same argument is what Freerouting reads.
        let mut own = one(name, &value);
        own["engine"] = json!("freerouting");
        assert_eq!(route_engine(&own).ok(), Some(Engine::Freerouting), "{name}");
    }
}

#[test]
fn several_freerouting_arguments_are_all_named() {
    let result = refused(json!({ "jar_path": "/x.jar", "max_passes": 5 }));
    let text = message(&result);
    assert!(
        text.contains("jar_path") && text.contains("max_passes"),
        "{text}"
    );
}

#[test]
fn allow_neckdown_true_is_refused_and_false_is_accepted_under_fastroute() {
    let result = refused(json!({ "allow_neckdown": true }));
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "allow_neckdown");
    assert!(message(&result).contains("allow_neckdown true"));
    assert_eq!(
        route_engine(&json!({ "allow_neckdown": false })).ok(),
        Some(Engine::Fastroute)
    );
    // Freerouting reads it either way.
    assert_eq!(
        route_engine(&json!({ "engine": "freerouting", "allow_neckdown": true })).ok(),
        Some(Engine::Freerouting)
    );
}

#[test]
fn width_policy_retry_is_refused_and_hold_is_accepted_under_fastroute() {
    let result = refused(json!({ "width_policy": "retry" }));
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "width_policy");
    assert!(message(&result).contains("retry"));
    assert_eq!(
        route_engine(&json!({ "width_policy": "hold" })).ok(),
        Some(Engine::Fastroute)
    );
    assert_eq!(
        route_engine(&json!({ "width_policy": "hold", "width_fallback": "none" })).ok(),
        Some(Engine::Fastroute)
    );
    assert_eq!(
        route_engine(&json!({ "engine": "freerouting", "width_policy": "retry" })).ok(),
        Some(Engine::Freerouting)
    );
}

#[test]
fn every_fastroute_argument_is_refused_by_name_under_freerouting() {
    let samples = [
        ("effort", json!("m")),
        ("fastroute_path", json!("/x/fastroute")),
    ];
    assert_eq!(samples.len(), FASTROUTE_ONLY.len());
    for (name, value) in samples {
        assert!(FASTROUTE_ONLY.contains(&name), "{name}");
        let mut foreign = one(name, &value);
        foreign["engine"] = json!("freerouting");
        let result = refused(foreign);
        assert_eq!(kind(&result), "invalid_argument", "{name}");
        assert_eq!(body(&result)["error"]["field"], json!(name));
        let text = message(&result);
        assert!(text.contains(name), "{text}");
        assert!(text.contains("fastroute engine"), "{text}");
        // The honest case: fastroute reads it.
        assert_eq!(
            route_engine(&one(name, &value)).ok(),
            Some(Engine::Fastroute),
            "{name}"
        );
    }
}

// ─── user_routing_config ─────────────────────────────────────────────────────

fn config_file(text: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    if let Some(text) = text {
        std::fs::write(&path, text).unwrap();
    }
    (dir, path)
}

#[test]
fn a_missing_config_file_gives_nothing() {
    let (_dir, path) = config_file(None);
    assert_eq!(routing_config_at(&path).unwrap(), (None, None));
}

#[test]
fn a_config_without_the_routing_keys_gives_nothing() {
    for text in [
        "{}",
        r#"{"design_rules": []}"#,
        r#"{"routing": {}}"#,
        r#"{"routing": null}"#,
        r#"{"routing": {"effort": null, "fastroute_path": null}}"#,
    ] {
        let (_dir, path) = config_file(Some(text));
        assert_eq!(routing_config_at(&path).unwrap(), (None, None), "{text}");
    }
}

#[test]
fn both_routing_keys_are_read() {
    let (_dir, path) = config_file(Some(
        r#"{"routing": {"effort": "h", "fastroute_path": "/opt/fastroute"}}"#,
    ));
    assert_eq!(
        routing_config_at(&path).unwrap(),
        (Some(json!("h")), Some(PathBuf::from("/opt/fastroute")))
    );
    let (_dir, path) = config_file(Some(r#"{"routing": {"effort": "xh"}}"#));
    assert_eq!(routing_config_at(&path).unwrap(), (Some(json!("xh")), None));
}

#[test]
fn an_effort_that_is_no_level_is_passed_on_to_be_refused_there() {
    // The reader gives the value; `resolve_effort` judges it and names the source.
    let (_dir, path) = config_file(Some(r#"{"routing": {"effort": "ludicrous"}}"#));
    assert_eq!(
        routing_config_at(&path).unwrap().0,
        Some(json!("ludicrous"))
    );
}

#[test]
fn a_config_that_cannot_be_used_is_an_error_and_never_the_defaults() {
    for text in [
        "{not json",
        "[1, 2]",
        "\"text\"",
        r#"{"routing": "fast"}"#,
        r#"{"routing": {"fastroute_path": 7}}"#,
        r#"{"routing": {"fastroute_path": ""}}"#,
    ] {
        let (_dir, path) = config_file(Some(text));
        let error = routing_config_at(&path).expect_err(text);
        assert!(
            format!("{error:#}").contains(&path.display().to_string()),
            "{text}: {error:#}"
        );
    }
}

#[test]
fn a_config_path_that_is_a_folder_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(routing_config_at(dir.path()).is_err());
}

// ─── the handler's refusals ──────────────────────────────────────────────────

struct Paths {
    _dir: tempfile::TempDir,
    root: PathBuf,
    dsn: PathBuf,
    ses: PathBuf,
    folder: PathBuf,
}

impl Paths {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let dsn = root.join("board.dsn");
        std::fs::write(&dsn, "(pcb board)").unwrap();
        Paths {
            ses: root.join("out.ses"),
            folder: root.join("out.search"),
            root,
            dsn,
            _dir: dir,
        }
    }

    /// Arguments that reach the search folder's creation and then the locator
    /// (the explicit path is not a file).
    fn args(&self) -> Value {
        json!({
            "dsn_path": self.dsn,
            "ses_output_path": self.ses,
            "effort": "fast",
            "fastroute_path": self.root.join("no-such-fastroute"),
        })
    }

    /// Nothing of the call is left: no output, no search folder, none set aside.
    fn assert_untouched(&self) {
        assert!(!self.ses.exists(), "the output was written");
        assert!(!self.folder.exists(), "the search folder was left");
        let mut aside = self.folder.as_os_str().to_os_string();
        aside.push(".failed-1");
        assert!(
            PathBuf::from(aside).symlink_metadata().is_err(),
            "an empty search folder was set aside"
        );
    }
}

#[tokio::test]
async fn a_bad_effort_is_refused_before_anything_is_made() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["effort"] = json!("ludicrous");
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert!(result.is_error);
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "effort");
    assert!(
        message(&result).contains("ludicrous"),
        "{}",
        message(&result)
    );
    paths.assert_untouched();
}

#[tokio::test]
async fn a_good_effort_goes_on_to_look_for_fastroute() {
    let paths = Paths::new();
    let result = handle_route_specctra_dsn(&paths.args(), ctx())
        .await
        .unwrap();
    assert!(result.is_error);
    // Not the effort: the named binary is missing.
    assert_ne!(kind(&result), "invalid_argument", "{}", message(&result));
    paths.assert_untouched();
}

#[tokio::test]
async fn a_missing_fastroute_is_refused_with_setup_and_nothing_is_left() {
    let paths = Paths::new();
    let result = handle_route_specctra_dsn(&paths.args(), ctx())
        .await
        .unwrap();
    assert!(result.is_error);
    assert!(
        ["file_not_found", "handler_error"].contains(&kind(&result).as_str()),
        "{}",
        message(&result)
    );
    let setup = &body(&result)["setup"];
    assert!(setup["problem"].is_string(), "{setup}");
    let ways = setup["name_a_binary"].to_string();
    assert!(ways.contains("fastroute_path"), "{ways}");
    assert!(ways.contains("KONNECT_FASTROUTE"), "{ways}");
    assert!(ways.contains("routing.fastroute_path"), "{ways}");
    assert!(
        setup["alternative"]
            .as_str()
            .unwrap()
            .contains("engine: \"freerouting\""),
        "{setup}"
    );
    paths.assert_untouched();
}

#[tokio::test]
async fn an_existing_output_is_refused_and_left_alone() {
    let paths = Paths::new();
    std::fs::write(&paths.ses, "keep me").unwrap();
    let result = handle_route_specctra_dsn(&paths.args(), ctx())
        .await
        .unwrap();
    assert_eq!(kind(&result), "conflict");
    assert!(
        message(&result).contains("already exists"),
        "{}",
        message(&result)
    );
    assert_eq!(std::fs::read_to_string(&paths.ses).unwrap(), "keep me");
    assert!(!paths.folder.exists());
}

#[tokio::test]
async fn an_existing_search_folder_is_refused_and_left_alone() {
    let paths = Paths::new();
    std::fs::create_dir(&paths.folder).unwrap();
    std::fs::write(paths.folder.join("earlier.txt"), "keep me").unwrap();
    let result = handle_route_specctra_dsn(&paths.args(), ctx())
        .await
        .unwrap();
    assert_eq!(kind(&result), "conflict");
    assert!(
        message(&result).contains("search folder already exists"),
        "{}",
        message(&result)
    );
    assert_eq!(
        std::fs::read_to_string(paths.folder.join("earlier.txt")).unwrap(),
        "keep me"
    );
    assert!(!paths.ses.exists());
}

#[tokio::test]
async fn an_input_that_is_not_a_dsn_file_is_refused() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["dsn_path"] = json!(paths.root.join("missing.dsn"));
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "dsn_path");
    paths.assert_untouched();
}

#[tokio::test]
async fn an_output_without_the_ses_extension_is_refused() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["ses_output_path"] = json!(paths.root.join("out.txt"));
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "ses_output_path");
    assert!(!paths.root.join("out.search").exists());
}

#[tokio::test]
async fn a_width_fallback_outside_the_two_is_refused_and_none_is_accepted() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["width_fallback"] = json!("sometimes");
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "width_fallback");
    // The honest case gets as far as looking for the binary.
    args["width_fallback"] = json!("none");
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert_ne!(kind(&result), "invalid_argument", "{}", message(&result));
    paths.assert_untouched();
}

#[tokio::test]
async fn a_foreign_argument_is_refused_through_the_handler_before_anything_is_made() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["jar_path"] = json!("/x/freerouting.jar");
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "jar_path");
    paths.assert_untouched();
}

#[tokio::test]
async fn the_freerouting_engine_refuses_the_fastroute_arguments_through_the_handler() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["engine"] = json!("freerouting");
    let result = handle_route_specctra_dsn(&args, ctx()).await.unwrap();
    assert_eq!(kind(&result), "invalid_argument");
    assert_eq!(body(&result)["error"]["field"], "effort");
    paths.assert_untouched();
}

fn fake_binary(root: &Path) -> Binary {
    Binary {
        path: root.join("fastroute"),
        sha256: "00".repeat(32),
        version: "fastroute test".to_string(),
        source: "argument",
    }
}

#[tokio::test]
async fn a_dsn_with_no_manifest_beside_it_is_refused_before_anything_routes() {
    let paths = Paths::new();
    let args = paths.args();
    let call = prepare_call(&args)
        .unwrap()
        .expect("the arguments are good");
    // The search folder exists from here on.
    assert!(call.folder.is_dir());
    let result = route_located(
        &args,
        ctx(),
        call,
        Located::Found(fake_binary(&paths.root)),
        PourPrune::Off,
    )
    .await
    .unwrap();
    assert!(result.is_error);
    assert_eq!(kind(&result), "handler_error");
    let refusal = body(&result);
    assert!(
        refusal["next_step"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "{refusal}"
    );
    assert!(
        message(&result).contains("Nothing was routed"),
        "{}",
        message(&result)
    );
    paths.assert_untouched();
}

#[test]
fn good_arguments_create_the_search_folder_and_name_it() {
    let paths = Paths::new();
    let call = prepare_call(&paths.args())
        .unwrap()
        .expect("good arguments");
    assert_eq!(call.folder, paths.folder);
    assert!(paths.folder.is_dir());
    assert_eq!(call.effort, (Effort::Fast, EffortSource::Argument));
    assert_eq!(call.fallback, WidthFallback::Floor);
    // Asked for again, the same call is refused: the folder is there.
    let again = prepare_call(&paths.args()).unwrap().err().expect("refused");
    assert_eq!(kind(&again), "conflict");
}

#[test]
fn the_output_folder_is_made_when_it_does_not_exist() {
    let paths = Paths::new();
    let mut args = paths.args();
    args["ses_output_path"] = json!(paths.root.join("new").join("deeper").join("out.ses"));
    let call = prepare_call(&args).unwrap().expect("good arguments");
    assert!(call.folder.is_dir());
    assert_eq!(call.folder, paths.root.join("new/deeper/out.search"));
}

// ─── Unavailable binaries ────────────────────────────────────────────────────

#[test]
fn each_way_a_binary_can_be_unavailable_carries_the_setup_steps() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("not-the-candidate");
    std::fs::write(&file, "x").unwrap();
    let cases = [
        (
            Located::NotConfigured {
                default_path: dir.path().join("default/fastroute"),
            },
            "file_not_found",
        ),
        (
            Located::Refused {
                path: dir.path().join("missing"),
                source: "argument",
                reason: "not a file".into(),
            },
            "file_not_found",
        ),
        (
            Located::Refused {
                path: file,
                source: "environment",
                reason: "not the candidate build".into(),
            },
            "handler_error",
        ),
        (
            Located::Unsupported {
                reason: "macOS only".into(),
            },
            "handler_error",
        ),
    ];
    for (located, expected) in cases {
        let result = unavailable_result(&located);
        assert!(result.is_error);
        assert_eq!(kind(&result), expected, "{located:?}");
        let setup = &body(&result)["setup"];
        assert!(setup["problem"].is_string(), "{located:?}");
        assert!(
            setup["alternative"]
                .as_str()
                .unwrap()
                .contains("engine: \"freerouting\""),
            "{located:?}"
        );
        assert!(
            message(&result).contains("Nothing was routed"),
            "{}",
            message(&result)
        );
    }
}

#[test]
fn the_setup_names_the_default_place_the_three_ways_and_the_alternative() {
    let guidance = setup_guidance(&Located::NotConfigured {
        default_path: PathBuf::from("/home/u/.local/share/fastroute/candidate/fastroute"),
    });
    assert_eq!(
        guidance["default_place"],
        "/home/u/.local/share/fastroute/candidate/fastroute"
    );
    let text = guidance.to_string();
    for needle in [
        "fastroute_path",
        "KONNECT_FASTROUTE",
        "routing.fastroute_path",
        "engine: \\\"freerouting\\\"",
        "Nothing is downloaded",
        "C** + BR1 + W8P + GS + ZR3 + TN",
    ] {
        assert!(text.contains(needle), "{needle} is missing from {text}");
    }
}

// ─── Setting a failed folder aside ───────────────────────────────────────────

#[test]
fn a_folder_that_holds_no_file_is_removed_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("out.search");
    std::fs::create_dir_all(folder.join("probe/home")).unwrap();
    std::fs::create_dir_all(folder.join("judge")).unwrap();
    let neighbour = dir.path().join("neighbour");
    std::fs::create_dir(&neighbour).unwrap();
    let note = set_aside(&folder);
    assert!(note.contains("no file"), "{note}");
    assert!(!folder.exists());
    assert!(neighbour.is_dir());
}

#[test]
fn a_folder_that_holds_a_file_is_renamed_never_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("out.search");
    for n in 1..=2 {
        std::fs::create_dir_all(folder.join("judge")).unwrap();
        std::fs::write(folder.join("judge/record.json"), format!("call {n}")).unwrap();
        let note = set_aside(&folder);
        let aside = dir.path().join(format!("out.search.failed-{n}"));
        assert!(!folder.exists(), "{note}");
        assert!(note.contains(&aside.display().to_string()), "{note}");
        assert_eq!(
            std::fs::read_to_string(aside.join("judge/record.json")).unwrap(),
            format!("call {n}")
        );
    }
}

#[cfg(unix)]
#[test]
fn a_name_that_is_taken_is_skipped_even_when_it_is_a_broken_link() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("out.search");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("keep.txt"), "x").unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("nowhere"),
        dir.path().join("out.search.failed-1"),
    )
    .unwrap();
    let note = set_aside(&folder);
    assert!(
        dir.path().join("out.search.failed-2/keep.txt").is_file(),
        "{note}"
    );
}

#[test]
fn a_failed_call_that_holds_files_says_where_they_went() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("out.search");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("log"), "x").unwrap();
    let refusal = CallToolResult::error_kind(
        ToolErrorKind::HandlerError { reason: "r".into() },
        "no run was judged",
    );
    let finished = finish(&folder, Ok(refusal)).unwrap();
    assert!(finished.is_error);
    assert!(
        body(&finished)["search_folder"]
            .as_str()
            .unwrap()
            .contains("out.search.failed-1"),
        "{}",
        body(&finished)
    );
    assert!(dir.path().join("out.search.failed-1/log").is_file());
    // An error is passed on with the note too.
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("log"), "y").unwrap();
    let error = finish(&folder, Err(anyhow::anyhow!("the disk is full"))).unwrap_err();
    let text = format!("{error:#}");
    assert!(
        text.contains("the disk is full") && text.contains("failed-2"),
        "{text}"
    );
}

#[test]
fn a_success_keeps_its_search_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("out.search");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("search.json"), "{}").unwrap();
    let finished = finish(
        &folder,
        Ok(CallToolResult::json(&json!({ "success": true }))),
    )
    .unwrap();
    assert!(!finished.is_error);
    assert!(folder.join("search.json").is_file());
}

#[test]
fn fields_are_added_to_a_structured_body_and_a_plain_text_body_is_left_alone() {
    let structured = with_fields(
        CallToolResult::error_kind(ToolErrorKind::HandlerError { reason: "r".into() }, "m"),
        vec![("setup", json!({ "a": 1 }))],
    );
    let parsed = body(&structured);
    assert_eq!(parsed["setup"]["a"], 1);
    assert_eq!(parsed["message"], "m");
    assert!(structured.is_error);
    let plain = with_fields(
        CallToolResult::error("plain words"),
        vec![("setup", json!(1))],
    );
    let ToolContent::Text { text } = &plain.content[0] else {
        panic!("text")
    };
    assert_eq!(text, "plain words");
}

#[test]
fn width_arguments_are_carried_into_the_reroute_steps_and_nothing_is_invented() {
    let mut result = json!({
        "completion": { "if_still_open": { "fallback": [
            { "manual": "close the board" },
            { "tool": "export_specctra_dsn", "arguments": {} },
            { "tool": "route_specctra_dsn",
              "arguments": { "dsn_path": "x.dsn", "engine": "freerouting" } },
        ] } }
    });
    carry_arguments(
        &mut result,
        &json!({ "width_policy": "hold", "width_fallback": "none" }),
        (Effort::H, EffortSource::Argument),
    );
    let steps = &result["completion"]["if_still_open"]["fallback"];
    assert_eq!(steps[2]["arguments"]["effort"], "h");
    // A fastroute result's step routes with the default engine.
    assert!(steps[2]["arguments"].get("engine").is_none(), "{steps}");
    assert_eq!(steps[2]["arguments"]["dsn_path"], "x.dsn");
    assert_eq!(steps[2]["arguments"]["width_policy"], "hold");
    assert_eq!(steps[2]["arguments"]["width_fallback"], "none");
    assert_eq!(steps[1]["arguments"], json!({}));
    // Arguments the caller did not give are not added.
    carry_arguments(&mut result, &json!({}), (Effort::M, EffortSource::Argument));
    assert_eq!(
        result["completion"]["if_still_open"]["fallback"][2]["arguments"]["width_policy"], "hold",
        "an earlier value is not erased"
    );
    // A result without the fallback is not changed.
    let mut plain = json!({ "completion": { "next_steps": [] } });
    carry_arguments(
        &mut plain,
        &json!({ "width_policy": "hold" }),
        (Effort::M, EffortSource::Argument),
    );
    assert_eq!(plain, json!({ "completion": { "next_steps": [] } }));
}

#[test]
fn an_effort_the_caller_did_not_give_is_not_carried_into_the_reroute_step() {
    for source in [EffortSource::UserConfig, EffortSource::Default] {
        let mut result = json!({
            "completion": { "if_still_open": { "fallback": [
                { "tool": "route_specctra_dsn", "arguments": { "dsn_path": "x.dsn" } },
            ] } }
        });
        carry_arguments(&mut result, &json!({}), (Effort::Xh, source));
        let arguments = &result["completion"]["if_still_open"]["fallback"][0]["arguments"];
        assert!(arguments.get("effort").is_none(), "{source:?}: {arguments}");
    }
}

// ─── A finished search ───────────────────────────────────────────────────────

fn measures() -> Measures {
    Measures {
        unconnected: 0,
        violations: BTreeMap::new(),
        routed_share: Some(1.0),
        audit_complete: Some(true),
        acute: Some(0.0),
        right_angles: Some(0.0),
        copper_quality: Some(90.0),
        nets_undersized: Some(0.0),
        narrow_paths: Some(0.0),
        signal_mm: 100.0,
        power_mm: 20.0,
        pour_track_mm: 0.0,
        vias_off_pour: 3,
        below_floor: 0,
        width_rows: vec![],
        longest_below_mm: BTreeMap::new(),
        stitching_vias: 0,
        route_s: 12.34,
        lengths: None,
        pours: None,
        pours_error: None,
        reference_vias: 0,
        checklist: Default::default(),
    }
}

fn judged(board: PathBuf) -> Judged {
    Judged {
        measures: measures(),
        gates: Gates {
            g1: vec![],
            g2: vec![],
            g3: vec![],
            g4: vec![],
        },
        board,
        rounds: vec![json!({ "round": 1, "open_before": 2, "open_after": 0 })],
        tune: None,
        reference_stitch: None,
        reference_checked: None,
    }
}

fn routed(root: &Path, index: usize, shape: Shape, seed: u64, planes: &[&str]) -> Routed {
    let folder = root.join(run_folder_name(index, shape, seed));
    Routed {
        index,
        shape,
        seed,
        dsn: folder.join("variant.dsn"),
        held: Held {
            ses: folder.join("full/full.ses"),
            unrouted: 0,
            kept: "full",
            passes: vec![
                json!({ "name": "full", "outcome": "kept", "unrouted": 0, "seconds": 12.3 }),
            ],
            seconds: 12.3,
            untuned: None,
            tune: Default::default(),
            group_search: None,
            planes: None,
        },
        planes: planes.iter().map(|net| net.to_string()).collect(),
        folder,
    }
}

fn record(
    index: usize,
    shape: Shape,
    seed: u64,
    outcome: &'static str,
    routed: Option<Routed>,
    judged: Option<Judged>,
) -> RunRecord {
    RunRecord {
        index,
        shape,
        seed,
        launched_s: 0.04,
        routed_s: routed.as_ref().map(|_| 12.34),
        judged_s: judged.as_ref().map(|_| 20.06),
        route_s: routed.as_ref().map(|_| 12.3),
        judge_s: judged.as_ref().map(|_| 7.71),
        outcome,
        reason: (outcome == "route_failed").then(|| "the router crashed".to_string()),
        routed,
        judged,
    }
}

fn plan() -> SearchPlan {
    SearchPlan {
        limits: Effort::M.limits(),
        lanes: Lanes {
            routers: 2,
            judges: 1,
        },
        order: route_search::Order::Fixed(vec![(Shape::AsExported, 1), (Shape::Omitted, 1)]),
        hang_cap: route_search::HANG_CAP,
    }
}

fn outcome(runs: Vec<RunRecord>, winner: Option<usize>) -> SearchOutcome {
    let keys = runs
        .iter()
        .map(|record| record.judged.as_ref().map(|_| [0; 13]))
        .collect();
    let pour_keys = runs
        .iter()
        .map(|record| record.judged.as_ref().map(|_| [0; 17]))
        .collect();
    SearchOutcome {
        runs,
        winner,
        keys,
        pour_keys,
        rank: crate::pour_rank::RankMode::Routing,
        elapsed: Duration::from_millis(61_234),
        budget_overrun: None,
        stopped_launching: Some("the launch rule".to_string()),
        baseline: Ok(Baseline {
            violations: BTreeMap::new(),
            unconnected: 41,
            pour_fills: None,
            pour_fills_error: None,
        }),
        pour_prune: None,
        reference_stitch: None,
    }
}

fn candidate() -> Binary {
    Binary {
        path: PathBuf::from("/x/fastroute"),
        sha256: "ab".repeat(32),
        version: "fastroute 0.1.14".to_string(),
        source: "argument",
    }
}

/// A search folder as a finished search leaves it: run 0 the winner, run 1
/// judged, run 2 a failed route, each with the files `route_held` and the judge
/// make, a plane in run 0's variant.
struct Search {
    _dir: tempfile::TempDir,
    root: PathBuf,
    folder: PathBuf,
    outcome: SearchOutcome,
}

fn finished_search() -> Search {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let folder = root.join("out.search");
    let layout = [
        (0, Shape::AsExported, 1, "judged"),
        (1, Shape::Omitted, 1, "judged"),
        (2, Shape::AsExported, 2, "route_failed"),
    ];
    let mut runs = Vec::new();
    for (index, shape, seed, outcome) in layout {
        let run = folder.join(run_folder_name(index, shape, seed));
        std::fs::create_dir_all(run.join("full")).unwrap();
        std::fs::create_dir_all(run.join("polish")).unwrap();
        let variant = if index == 0 {
            "(pcb board (structure (plane GND (polygon B.Cu 0 0 0 1000 0 1000 1000))))"
        } else {
            "(pcb board)"
        };
        std::fs::write(run.join("variant.dsn"), variant).unwrap();
        std::fs::write(run.join("full/full.ses"), "(session board)").unwrap();
        std::fs::write(run.join("full/fastroute.log"), "log").unwrap();
        std::fs::write(run.join("polish/polish.ses"), "(session board)").unwrap();
        let board = folder.join(format!("judge/run-{index}/r0/board.kicad_pcb"));
        std::fs::create_dir_all(board.parent().unwrap()).unwrap();
        std::fs::write(&board, "(kicad_pcb)").unwrap();
        let planes: &[&str] = if index == 0 { &["GND"] } else { &[] };
        let routed =
            (outcome != "route_failed").then(|| routed(&folder, index, shape, seed, planes));
        let judged = (outcome == "judged").then(|| judged(board));
        runs.push(record(index, shape, seed, outcome, routed, judged));
    }
    std::fs::create_dir_all(folder.join("judge/baseline")).unwrap();
    std::fs::write(folder.join("judge/baseline/board.kicad_pcb"), "(kicad_pcb)").unwrap();
    std::fs::write(folder.join("amps.txt"), "1 VBUS\n").unwrap();
    Search {
        outcome: outcome(runs, Some(0)),
        _dir: dir,
        root,
        folder,
    }
}

#[test]
fn the_winner_is_kept_whole_and_the_others_are_reduced_to_their_record() {
    let search = finished_search();
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let run = |index: usize, shape: Shape, seed: u64| {
        search.folder.join(run_folder_name(index, shape, seed))
    };
    // The winner: everything it had, and its judged board.
    let winner = run(0, Shape::AsExported, 1);
    for file in [
        "variant.dsn",
        "full/full.ses",
        "full/fastroute.log",
        "polish/polish.ses",
        "run.json",
    ] {
        assert!(winner.join(file).is_file(), "winner lost {file}");
    }
    assert!(search
        .folder
        .join("judge/run-0/r0/board.kicad_pcb")
        .is_file());
    // The others: run.json only.
    for (index, shape, seed) in [(1, Shape::Omitted, 1), (2, Shape::AsExported, 2)] {
        let folder = run(index, shape, seed);
        let mut left: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, vec!["run.json".to_string()], "run {index}");
        assert!(
            !search.folder.join(format!("judge/run-{index}")).exists(),
            "run {index}'s judge boards"
        );
    }
    // Nothing else of the search folder was touched.
    assert!(search
        .folder
        .join("judge/baseline/board.kicad_pcb")
        .is_file());
    assert!(search.folder.join("amps.txt").is_file());
}

#[test]
fn a_reduced_run_keeps_its_record_measures_and_gates() {
    let search = finished_search();
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let record: Value = serde_json::from_str(
        &std::fs::read_to_string(
            search
                .folder
                .join(run_folder_name(1, Shape::Omitted, 1))
                .join("run.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(record["record"]["outcome"], "judged");
    assert_eq!(record["record"]["shape"], "omitted");
    assert_eq!(record["record"]["seed"], 1);
    assert!(record["judged"]["measures"].is_object(), "{record}");
    assert!(record["judged"]["gates"]["g1"].is_array(), "{record}");
    assert!(record["judged"]["rounds"].is_array(), "{record}");
    assert_eq!(record["kept_pass"], "full");
    assert_eq!(record["board_kept"], false);
    let failed: Value = serde_json::from_str(
        &std::fs::read_to_string(
            search
                .folder
                .join(run_folder_name(2, Shape::AsExported, 2))
                .join("run.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(failed["record"]["outcome"], "route_failed");
    assert_eq!(failed["record"]["reason"], "the router crashed");
    assert!(failed.get("judged").is_none());
}

// ─── Row GS: what the group search did ───────────────────────────────────────

/// A `group_search` object as fastroute x19 writes it (`report.rs`): two passes.
fn group_search_object() -> Value {
    json!({
        "ended_by": "converged",
        "passes": [
            { "level": 0, "tried": 12, "kept": 3, "ends": { "kept": 3, "no_gain": 9 },
              "largest_kept_group": 2, "length_mm": 101.5, "vias": 9, "cost_mm": 119.5 },
            { "level": 1, "tried": 7, "kept": 1, "ends": { "kept": 1, "no_gain": 6 },
              "largest_kept_group": 4, "length_mm": 100.25, "vias": 8, "cost_mm": 116.25 }
        ],
        "start": { "incomplete": 0, "violations": 0, "length_mm": 104.0, "vias": 10, "cost_mm": 124.0 },
        "end": { "incomplete": 0, "violations": 0, "length_mm": 100.25, "vias": 8, "cost_mm": 116.25 },
        "bound_mm": 80.0,
        "via_mm": 2.0,
        "worst": [{ "net": "S1", "length_mm": 30.0, "bound_mm": 20.0, "vias": 2 }]
    })
}

fn summary_of_the_object() -> Value {
    json!({
        "ended_by": "converged",
        "passes": 2,
        "kept_moves": 4,
        "largest_group": 4,
        "start": { "length_mm": 104.0, "vias": 10, "cost_mm": 124.0 },
        "end": { "length_mm": 100.25, "vias": 8, "cost_mm": 116.25 },
    })
}

/// The summary: how it ended, the passes, the moves kept, the largest group kept,
/// and the start and end values; nothing of the rest (`worst` names nets).
#[test]
fn the_group_search_summary_reads_the_reports_object() {
    assert_eq!(
        group_search_summary(&group_search_object()),
        Some(summary_of_the_object())
    );
    // No pass: no move, no group.
    let mut none = group_search_object();
    none["passes"] = json!([]);
    none["ended_by"] = json!("pass_cap");
    let summary = group_search_summary(&none).unwrap();
    assert_eq!(summary["passes"], 0);
    assert_eq!(summary["kept_moves"], 0);
    assert_eq!(summary["largest_group"], 0);
    assert_eq!(summary["ended_by"], "pass_cap");
}

/// Row ZR, stage ZR3: with the engine's pour state (x22 with `--x.zones`), `start` and
/// `end` keep their `pour` and `pour_worse` sums the passes' refused moves; a `pour` that
/// is not an object, or an object without one, adds nothing.
#[test]
fn the_group_search_summary_keeps_the_pour_state_and_counts_pour_worse() {
    let pour = |pieces: u64, lost: u64| json!({ "pieces": pieces, "starved": 0, "spokes_lost": lost, "largest_share": 0.875 });
    let mut object = group_search_object();
    object["start"]["pour"] = pour(3, 0);
    object["end"]["pour"] = pour(2, 1);
    object["passes"][0]["ends"]["pour_worse"] = json!(2);
    object["passes"][1]["ends"]["pour_worse"] = json!(5);
    let summary = group_search_summary(&object).unwrap();
    assert_eq!(summary["start"]["pour"], pour(3, 0));
    assert_eq!(summary["end"]["pour"], pour(2, 1));
    assert_eq!(summary["pour_worse"], 7);
    // a pass that refused nothing on the pour rule has no `pour_worse` end: counted 0
    object["passes"][1]["ends"]
        .as_object_mut()
        .unwrap()
        .remove("pour_worse");
    assert_eq!(group_search_summary(&object).unwrap()["pour_worse"], 2);
    // a pass with no `ends` at all counts 0 too
    object["passes"][0].as_object_mut().unwrap().remove("ends");
    assert_eq!(group_search_summary(&object).unwrap()["pour_worse"], 0);
    // no pour state (x21, or no `--x.zones`): the summary of before, key for key
    let mut plain = group_search_object();
    plain["passes"][0]["ends"]["pour_worse"] = json!(2);
    assert_eq!(group_search_summary(&plain), Some(summary_of_the_object()));
    plain["start"]["pour"] = json!("3 pieces");
    plain["end"]["pour"] = json!(null);
    assert_eq!(group_search_summary(&plain), Some(summary_of_the_object()));
}

/// An object that does not read as one gives no summary, never an error.
#[test]
fn a_group_search_object_that_does_not_read_gives_no_summary() {
    type Edit = Box<dyn Fn(&mut Value)>;
    let broken: Vec<(&str, Edit)> = vec![
        ("not an object", Box::new(|o| *o = json!("converged"))),
        (
            "no ended_by",
            Box::new(|o| {
                o.as_object_mut().unwrap().remove("ended_by");
            }),
        ),
        ("ended_by not text", Box::new(|o| o["ended_by"] = json!(1))),
        ("passes not a list", Box::new(|o| o["passes"] = json!({}))),
        (
            "a pass without kept",
            Box::new(|o| {
                o["passes"][1].as_object_mut().unwrap().remove("kept");
            }),
        ),
        (
            "a negative kept",
            Box::new(|o| o["passes"][0]["kept"] = json!(-1)),
        ),
        (
            "a fractional group",
            Box::new(|o| o["passes"][0]["largest_kept_group"] = json!(1.5)),
        ),
        (
            "a pass without its group",
            Box::new(|o| {
                o["passes"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("largest_kept_group");
            }),
        ),
        (
            "no start",
            Box::new(|o| {
                o.as_object_mut().unwrap().remove("start");
            }),
        ),
        (
            "an end without vias",
            Box::new(|o| {
                o["end"].as_object_mut().unwrap().remove("vias");
            }),
        ),
        (
            "a start length as text",
            Box::new(|o| o["start"]["length_mm"] = json!("104")),
        ),
        (
            "an end cost missing",
            Box::new(|o| {
                o["end"].as_object_mut().unwrap().remove("cost_mm");
            }),
        ),
    ];
    for (what, edit) in broken {
        let mut object = group_search_object();
        edit(&mut object);
        assert_eq!(group_search_summary(&object), None, "{what}");
    }
}

/// `finished_search` with a group search on the winner (run 0) and on run 1.
fn searched() -> Search {
    let mut search = finished_search();
    for position in [0, 1] {
        search.outcome.runs[position]
            .routed
            .as_mut()
            .unwrap()
            .held
            .group_search = Some(group_search_object());
    }
    search
}

/// The winner's part of the result says what its group search did; without the
/// object, or with one that does not read, it has no `group_search`.
#[test]
fn the_winner_carries_its_group_search_summary() {
    let search = searched();
    let winner = winner_json(&search.outcome).unwrap();
    assert_eq!(winner["group_search"], summary_of_the_object());
    let found = search_json(
        &plan(),
        &[Shape::AsExported],
        &search.outcome,
        Listing::Best,
    );
    assert_eq!(found["winner"]["group_search"], summary_of_the_object());
    // Control: no object, no key.
    let plain = finished_search();
    assert!(winner_json(&plain.outcome)
        .unwrap()
        .get("group_search")
        .is_none());
    let mut broken = searched();
    broken.outcome.runs[0]
        .routed
        .as_mut()
        .unwrap()
        .held
        .group_search = Some(json!({}));
    assert!(winner_json(&broken.outcome)
        .unwrap()
        .get("group_search")
        .is_none());
}

/// `run.json` keeps the summary of every judged run, the winner's too, and of no
/// run that was not judged.
#[test]
fn every_judged_runs_record_keeps_its_group_search_summary() {
    let mut search = searched();
    // Run 2 failed its route; give a judged-less record an object anyway.
    search.outcome.runs[2].routed = Some(routed(&search.folder, 2, Shape::AsExported, 2, &[]));
    search.outcome.runs[2]
        .routed
        .as_mut()
        .unwrap()
        .held
        .group_search = Some(group_search_object());
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let record = |index: usize, shape: Shape, seed: u64| -> Value {
        serde_json::from_str(
            &std::fs::read_to_string(
                search
                    .folder
                    .join(run_folder_name(index, shape, seed))
                    .join("run.json"),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(
        record(0, Shape::AsExported, 1)["group_search"],
        summary_of_the_object()
    );
    assert_eq!(
        record(1, Shape::Omitted, 1)["group_search"],
        summary_of_the_object()
    );
    assert!(record(2, Shape::AsExported, 2)
        .get("group_search")
        .is_none());
    // Control: judged runs without the object have none.
    let plain = finished_search();
    reduce_run_folders(&plain.folder, &plain.outcome).unwrap();
    let text = std::fs::read_to_string(
        plain
            .folder
            .join(run_folder_name(1, Shape::Omitted, 1))
            .join("run.json"),
    )
    .unwrap();
    assert!(!text.contains("group_search"), "{text}");
}

/// Row ZR, ZR1: a `planes` object as fastroute writes it into its report.
fn planes_object() -> Value {
    json!({
        "version": 1, "error": null, "cell_mm": 0.05, "nets": ["GND"],
        "connected_pads": ["R1-2", "R2-1"], "open_pads": ["R3-1"], "starved_pads": [],
        "pieces": 2, "closing_routed": 0, "redraws": 1, "redraw_s": 0.25
    })
}

/// Row ZR, ZR1: the engine's `planes` take the path of `group_search`: in a judged
/// run's `run.json` as `engine_planes` (the connected list as its count, the open list
/// kept), beside the variant's own `planes` key, and in `search.winner` with every pad
/// list as a count. Control: no object, no key.
#[test]
fn the_engine_planes_are_kept_beside_the_group_search() {
    let mut search = finished_search();
    for position in [0, 1] {
        search.outcome.runs[position]
            .routed
            .as_mut()
            .unwrap()
            .held
            .planes = Some(planes_object());
    }
    let winner = winner_json(&search.outcome).unwrap();
    assert_eq!(winner["engine_planes"]["connected_pad_count"], 2);
    assert_eq!(winner["engine_planes"]["open_pad_count"], 1);
    assert!(winner["engine_planes"].get("open_pads").is_none());
    assert_eq!(winner["engine_planes"]["redraw_s"], 0.25);
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let record = |index: usize, shape: Shape, seed: u64| -> Value {
        serde_json::from_str(
            &std::fs::read_to_string(
                search
                    .folder
                    .join(run_folder_name(index, shape, seed))
                    .join("run.json"),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let loser = record(1, Shape::Omitted, 1);
    assert_eq!(loser["engine_planes"]["open_pads"], json!(["R3-1"]));
    assert_eq!(loser["engine_planes"]["connected_pad_count"], 2);
    assert!(loser["engine_planes"].get("connected_pads").is_none());
    assert!(
        loser["planes"].is_array(),
        "the variant's plane nets stay: {loser}"
    );
    // Control: without the object neither place has the key.
    let plain = finished_search();
    assert!(winner_json(&plain.outcome)
        .unwrap()
        .get("engine_planes")
        .is_none());
    reduce_run_folders(&plain.folder, &plain.outcome).unwrap();
    let text = std::fs::read_to_string(
        plain
            .folder
            .join(run_folder_name(1, Shape::Omitted, 1))
            .join("run.json"),
    )
    .unwrap();
    assert!(!text.contains("engine_planes"), "{text}");
}

#[test]
fn only_what_the_search_made_is_removed() {
    let search = finished_search();
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    std::fs::write(loser.join("notes.txt"), "someone else's file").unwrap();
    // A judge folder of a run this search never launched.
    std::fs::create_dir_all(search.folder.join("judge/run-9/r0")).unwrap();
    std::fs::write(search.folder.join("judge/run-9/r0/b"), "x").unwrap();
    // A file beside the run folders.
    std::fs::write(search.folder.join("run-001-readme.txt"), "x").unwrap();
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    assert!(loser.join("notes.txt").is_file());
    assert!(search.folder.join("judge/run-9/r0/b").is_file());
    assert!(search.folder.join("run-001-readme.txt").is_file());
    assert!(!loser.join("variant.dsn").exists());
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_never_followed_or_removed() {
    let search = finished_search();
    let outside = search.root.join("outside");
    std::fs::create_dir_all(outside.join("inner")).unwrap();
    std::fs::write(outside.join("precious.txt"), "keep").unwrap();
    std::fs::write(outside.join("inner/also.txt"), "keep").unwrap();
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    // A pass folder that is a link, and a link inside another pass folder.
    std::fs::remove_dir_all(loser.join("polish")).unwrap();
    std::os::unix::fs::symlink(&outside, loser.join("polish")).unwrap();
    std::os::unix::fs::symlink(&outside, loser.join("full/link")).unwrap();
    // A whole run folder that is a link.
    let linked = search.folder.join(run_folder_name(2, Shape::AsExported, 2));
    std::fs::remove_dir_all(&linked).unwrap();
    std::os::unix::fs::symlink(&outside, &linked).unwrap();
    // A judge folder that is a link.
    std::fs::remove_dir_all(search.folder.join("judge/run-1")).unwrap();
    std::os::unix::fs::symlink(&outside, search.folder.join("judge/run-1")).unwrap();

    reduce_run_folders(&search.folder, &search.outcome).unwrap();

    assert_eq!(
        std::fs::read_to_string(outside.join("precious.txt")).unwrap(),
        "keep"
    );
    assert_eq!(
        std::fs::read_to_string(outside.join("inner/also.txt")).unwrap(),
        "keep"
    );
    assert!(
        !outside.join("run.json").exists(),
        "a record was written through a link"
    );
    assert!(loser
        .join("polish")
        .symlink_metadata()
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(loser
        .join("full/link")
        .symlink_metadata()
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(linked.symlink_metadata().unwrap().file_type().is_symlink());
    assert!(search
        .folder
        .join("judge/run-1")
        .symlink_metadata()
        .unwrap()
        .file_type()
        .is_symlink());
    // What was a plain file or folder beside the links is gone.
    assert!(!loser.join("variant.dsn").exists());
    assert!(!loser.join("full/full.ses").exists());
}

#[test]
fn a_search_folder_that_is_not_a_folder_is_an_error_and_nothing_is_touched() {
    let search = finished_search();
    let file = search.root.join("not-a-folder");
    std::fs::write(&file, "x").unwrap();
    assert!(reduce_run_folders(&file, &search.outcome).is_err());
    assert!(reduce_run_folders(&search.root.join("absent"), &search.outcome).is_err());
    assert!(search
        .folder
        .join(run_folder_name(1, Shape::Omitted, 1))
        .join("variant.dsn")
        .is_file());
}

#[test]
fn run_folders_are_named_by_index_shape_and_seed() {
    assert_eq!(
        run_folder_name(7, Shape::Omitted, 12),
        "run-007-omitted-s12"
    );
    assert_eq!(
        run_folder_name(0, Shape::AsExported, 1),
        "run-000-as_exported-s1"
    );
    assert_eq!(
        run_folder_name(1234, Shape::AsExported, 1),
        "run-1234-as_exported-s1"
    );
}

#[test]
fn the_result_has_every_documented_key() {
    let search = finished_search();
    let ses = search.root.join("out.ses");
    std::fs::write(&ses, "(session board)").unwrap();
    let dsn = search.root.join("board.dsn");
    std::fs::write(&dsn, "(pcb board)").unwrap();
    let result = result_json(
        &dsn,
        &ses,
        &search.folder,
        &candidate(),
        (Effort::H, EffortSource::UserConfig),
        &plan(),
        &[Shape::AsExported, Shape::Omitted],
        &search.outcome,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert_eq!(result["success"], true, "{result}");
    assert_eq!(result["method"], "local_fastroute_best_of_n");
    // Today's fields. The winner's variant held a plane, which alone would leave
    // the router's status `unverified`; every gate passed, so it is the judge's.
    assert_eq!(result["status"], "complete", "{result}");
    assert!(
        result["completion"]["next_steps_missing"].is_string()
            || result["completion"]["next_steps"].is_array()
    );
    assert_eq!(result["completion"]["planes"][0]["net"], "GND");
    assert_eq!(result["completion"]["router_unrouted"], 0);
    assert!(result["completion"]["router_unrouted_source"]
        .as_str()
        .unwrap()
        .contains("fastroute"));
    assert!(
        !result["completion"]["reason"]
            .as_str()
            .unwrap()
            .contains("Freerouting"),
        "{}",
        result["completion"]["reason"]
    );
    let judged = &result["completion"]["judged"];
    assert_eq!(judged["unconnected"], 0);
    assert_eq!(judged["all_gates_pass"], true);
    assert!(judged["gates"]["g2"].is_array());
    assert!(judged["judged_board"]
        .as_str()
        .unwrap()
        .ends_with("judge/run-0/r0/board.kicad_pcb"));
    for key in ["intent_widths", "width_exceptions"] {
        assert!(result[key].is_array(), "{key}");
    }
    assert_eq!(result["width_exceptions_total"], 0);
    assert!(result.get("width_unmeasured").is_none());
    // The passes of the winner, as the Freerouting hold path names them.
    assert_eq!(result["result_pass"], "full");
    assert_eq!(result["passes"][0]["name"], "full");
    // The engine.
    let engine = &result["engine"];
    assert_eq!(engine["name"], "fastroute");
    assert_eq!(engine["candidate"], "C** + BR1 + W8P + GS + ZR3 + TN");
    assert_eq!(engine["path"], "/x/fastroute");
    assert_eq!(engine["sha256"], "ab".repeat(32));
    assert_eq!(engine["version"], "fastroute 0.1.14");
    assert_eq!(engine["source"], "argument");
    assert_eq!(engine["threads"], 2);
    assert_eq!(
        engine["switches"],
        json!(crate::fastroute::CANDIDATE_SWITCHES
            .iter()
            .chain(crate::fastroute::SEARCH_SWITCHES)
            .collect::<Vec<_>>()),
        "what a routing pass ran: the candidate switches, then the search switches"
    );
    // The effort.
    assert_eq!(result["effort"]["level"], "h");
    assert_eq!(result["effort"]["source"], "user_config");
    assert_eq!(result["effort"]["budget_s"], 720.0);
    assert!(result["effort"]["runs"].is_null());
    // The search.
    let found = &result["search"];
    assert_eq!(found["lanes"], json!({ "routers": 2, "judges": 1 }));
    assert_eq!(found["shapes"], json!(["as_exported", "omitted"]));
    assert_eq!(found["launched"], 3);
    assert_eq!(found["judged"], 2);
    assert_eq!(found["elapsed_s"], 61.2);
    assert!(found["budget_overrun_s"].is_null());
    assert_eq!(found["stopped_launching"], "the launch rule");
    assert_eq!(found["baseline"]["ok"], true);
    assert_eq!(found["baseline"]["unconnected"], 41);
    let winner = &found["winner"];
    assert_eq!(winner["index"], 0);
    assert_eq!(winner["shape"], "as_exported");
    assert_eq!(winner["seed"], 1);
    assert_eq!(winner["kept"], "full");
    assert!(winner["gates"]["g1"].is_array());
    assert!(winner["measures"]["unconnected"].is_number());
    assert!(winner["passes"].is_array());
    let runs = found["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[0]["outcome"], "judged");
    assert_eq!(runs[2]["outcome"], "route_failed");
    // Seconds are numbers rounded to 0.1.
    assert_eq!(runs[0]["launched_s"], 0.0);
    assert_eq!(runs[0]["routed_s"], 12.3);
    assert_eq!(runs[0]["judged_s"], 20.1);
    assert_eq!(runs[0]["judge_s"], 7.7);
    // The artifacts.
    let artifacts = &result["artifacts"];
    assert_eq!(artifacts["dsn_path"], dsn.display().to_string());
    assert_eq!(artifacts["ses_output_path"], ses.display().to_string());
    assert_eq!(
        artifacts["search_folder"],
        search.folder.display().to_string()
    );
    assert!(artifacts["judged_board"].is_string());
    assert!(artifacts["passes_folder"]
        .as_str()
        .unwrap()
        .ends_with("run-000-as_exported-s1"));
}

/// The result reports the pairs: both lists are there, empty when the call has no
/// pairs, and a note only when the design intent could not be used.
#[test]
fn the_result_reports_the_pairs_as_two_lists_empty_without_pairs() {
    let search = finished_search();
    let ses = search.root.join("out.ses");
    std::fs::write(&ses, "(session board)").unwrap();
    let dsn = search.root.join("board.dsn");
    std::fs::write(&dsn, "(pcb board)").unwrap();
    let result_with = |pairs: &PairsPlan| {
        result_json(
            &dsn,
            &ses,
            &search.folder,
            &candidate(),
            (Effort::H, EffortSource::UserConfig),
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            pairs,
            &LengthPlan::default(),
        )
    };
    let none = result_with(&PairsPlan::default());
    assert_eq!(none["differential_pairs"], json!([]), "{none}");
    assert_eq!(none["differential_pairs_unresolved"], json!([]), "{none}");
    assert!(none.get("differential_pairs_note").is_none());

    let plan_with_pairs = PairsPlan {
        resolved: vec![ResolvedPair {
            positive: "CAN_H".into(),
            negative: "CAN_L".into(),
            dsn_positive: "/CAN_H".into(),
            dsn_negative: "/CAN_L".into(),
            gap_mm: Some(0.2),
            max_skew_mm: None,
        }],
        unresolved: vec![UnresolvedPair {
            positive: "USB_DP".into(),
            negative: "USB_DN".into(),
            reason: "no net of the DSN is named 'USB_DN'".into(),
        }],
        note: Some("the design intent cannot be used".into()),
    };
    let some = result_with(&plan_with_pairs);
    assert_eq!(
        some["differential_pairs"],
        json!([{ "positive": "CAN_H", "negative": "CAN_L", "dsn_positive": "/CAN_H",
                 "dsn_negative": "/CAN_L", "gap_mm": 0.2 }])
    );
    assert_eq!(
        some["differential_pairs_unresolved"][0]["reason"],
        "no net of the DSN is named 'USB_DN'"
    );
    assert_eq!(
        some["differential_pairs_note"],
        "the design intent cannot be used"
    );
    // Nothing else of the result moved.
    let mut without = some.clone();
    for key in [
        "differential_pairs",
        "differential_pairs_unresolved",
        "differential_pairs_note",
    ] {
        without.as_object_mut().unwrap().remove(key);
    }
    let mut plain = none.clone();
    for key in ["differential_pairs", "differential_pairs_unresolved"] {
        plain.as_object_mut().unwrap().remove(key);
    }
    assert_eq!(without, plain);

    // A search with no winner is an error, and it reports the pairs too.
    let call = Call {
        dsn: dsn.clone(),
        ses_output: search.root.join("none.ses"),
        folder: search.folder.clone(),
        effort: (Effort::M, EffortSource::Default),
        fallback: WidthFallback::Floor,
        rank: (RankMode::Routing, RankSource::Fixed),
        stitch: ReferenceStitch::Off,
    };
    let finished = outcome(Vec::new(), None);
    let error = no_winner_result(
        &call,
        &finished,
        json!({ "runs": [] }),
        &plan_with_pairs,
        &LengthPlan::default(),
    );
    assert!(error.is_error);
    assert_eq!(
        body(&error)["differential_pairs"][0]["dsn_positive"],
        "/CAN_H"
    );
    assert_eq!(
        body(&error)["differential_pairs_unresolved"][0]["positive"],
        "USB_DP"
    );
    let error = no_winner_result(
        &call,
        &finished,
        json!({}),
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert_eq!(body(&error)["differential_pairs"], json!([]));
    assert_eq!(body(&error)["differential_pairs_unresolved"], json!([]));
    // The summary form of a result without a winner carries them as well.
    let failed = result_json(
        &dsn,
        &ses,
        &search.folder,
        &candidate(),
        (Effort::M, EffortSource::Default),
        &plan(),
        &[Shape::AsExported],
        &finished,
        &plan_with_pairs,
        &LengthPlan::default(),
    );
    assert_eq!(failed["success"], false);
    assert_eq!(failed["differential_pairs"][0]["gap_mm"], 0.2);
}

/// The end of a call, `conclude`, reports the call's pairs whichever way the search
/// ended: the success result and the no-winner error. (The call path above it is
/// tested in `fastroute_tests.rs`, with a fake fastroute.)
#[test]
fn a_finished_search_reports_the_pairs_in_either_ending() {
    let pairs = PairsPlan {
        resolved: vec![ResolvedPair {
            positive: "CAN_H".into(),
            negative: "CAN_L".into(),
            dsn_positive: "/CAN_H".into(),
            dsn_negative: "/CAN_L".into(),
            gap_mm: Some(0.2),
            max_skew_mm: None,
        }],
        unresolved: vec![UnresolvedPair {
            positive: "USB_DP".into(),
            negative: "USB_DN".into(),
            reason: "no net of the DSN is named 'USB_DN'".into(),
        }],
        note: None,
    };
    let kicad = route_judge::PrivateConfig {
        home: PathBuf::from("/x/kicad-config"),
        skipped_links: Vec::new(),
    };
    let shapes = [Shape::AsExported, Shape::Omitted];
    let ended = |winner: bool, pairs: &PairsPlan| {
        let search = finished_search();
        let dsn = search.root.join("board.dsn");
        std::fs::write(&dsn, "(pcb board)").unwrap();
        let call = Call {
            dsn,
            ses_output: search.root.join("out.ses"),
            folder: search.folder.clone(),
            effort: (Effort::M, EffortSource::Default),
            fallback: WidthFallback::Floor,
            rank: (RankMode::Routing, RankSource::Fixed),
            stitch: ReferenceStitch::Off,
        };
        let Search {
            _dir, mut outcome, ..
        } = search;
        if !winner {
            outcome.winner = None;
        }
        let result = conclude(
            &json!({}),
            &call,
            &candidate(),
            &plan(),
            &shapes,
            &outcome,
            &kicad,
            pairs,
            &LengthPlan::default(),
        )
        .unwrap();
        (result, call, _dir)
    };

    // A winner: the success result, the session written, the search file kept.
    let (result, call, _root) = ended(true, &pairs);
    assert!(!result.is_error);
    let found = body(&result);
    assert_eq!(found["success"], true);
    assert_eq!(found["differential_pairs"][0]["dsn_positive"], "/CAN_H");
    assert_eq!(found["differential_pairs"][0]["gap_mm"], 0.2);
    assert_eq!(
        found["differential_pairs_unresolved"][0]["positive"],
        "USB_DP"
    );
    assert!(call.ses_output.is_file());
    assert!(call.folder.join("search.json").is_file());
    // No winner: the error, nothing written, the same fields.
    let (result, call, _root) = ended(false, &pairs);
    assert!(result.is_error);
    let found = body(&result);
    assert_eq!(found["differential_pairs"][0]["dsn_negative"], "/CAN_L");
    assert_eq!(
        found["differential_pairs_unresolved"][0]["negative"],
        "USB_DN"
    );
    assert!(!call.ses_output.exists());
    // The result without a winner says what was and was not checked, as the other.
    assert_eq!(found["summary"]["lengths"]["checked"], false, "{found:#}");
    assert_eq!(found["summary"]["pours"]["tried"], true);
    assert!(found["summary"]["pours"]["winner_shape"].is_null());
    // Control: without pairs both endings carry empty lists.
    for winner in [true, false] {
        let (result, _call, _root) = ended(winner, &PairsPlan::default());
        let found = body(&result);
        assert_eq!(found["differential_pairs"], json!([]), "winner {winner}");
        assert_eq!(found["differential_pairs_unresolved"], json!([]));
    }
}

#[test]
fn a_fast_result_has_runs_and_no_budget_and_an_overrun_is_reported() {
    let search = finished_search();
    let ses = search.root.join("out.ses");
    std::fs::write(&ses, "(session board)").unwrap();
    let dsn = search.root.join("board.dsn");
    std::fs::write(&dsn, "(pcb board)").unwrap();
    let mut finished = outcome(Vec::new(), None);
    finished.runs = search.outcome.runs;
    finished.winner = Some(1);
    finished.keys = vec![Some([0; 13]), Some([0; 13]), None];
    finished.budget_overrun = Some(Duration::from_millis(33_333));
    let result = result_json(
        &dsn,
        &ses,
        &search.folder,
        &candidate(),
        (Effort::Fast, EffortSource::Default),
        &plan(),
        &[Shape::AsExported],
        &finished,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert_eq!(result["effort"]["level"], "fast");
    assert_eq!(result["effort"]["source"], "default");
    assert!(result["effort"]["budget_s"].is_null());
    assert_eq!(result["effort"]["runs"], 2);
    assert_eq!(result["search"]["budget_overrun_s"], 33.3);
    assert_eq!(result["search"]["winner"]["index"], 1);
    // Run 1 gave the router no plane: the router's own count is `complete`.
    assert_eq!(result["status"], "complete", "{result}");
}

#[test]
fn a_baseline_that_failed_is_reported_beside_the_runs() {
    let search = finished_search();
    let mut finished = outcome(search.outcome.runs, Some(0));
    finished.baseline = Err("kicad-cli exited 3".to_string());
    let json = search_json(&plan(), &[Shape::AsExported], &finished, Listing::Best);
    assert_eq!(
        json["baseline"],
        json!({ "ok": false, "error": "kicad-cli exited 3" })
    );
}

/// Row ZR, ZR5 part 1: the baseline's pour rows, or why there are none, are in the
/// result; neither for a call with no pour net.
#[test]
fn the_baseline_writes_its_pour_rows_or_their_error() {
    let rows = vec![crate::pour_damage::LayerFill {
        net: "GND".into(),
        layer: "B.Cu".into(),
        pieces: 1,
        largest_mm2: 4000.0,
        area_mm2: 4000.0,
        islands: 0,
    }];
    let with = |pour_fills, pour_fills_error| {
        baseline_json(&Ok(Baseline {
            violations: BTreeMap::new(),
            unconnected: 61,
            pour_fills,
            pour_fills_error,
        }))
    };
    assert_eq!(
        with(Some(rows), None),
        json!({
            "ok": true, "violations": {}, "unconnected": 61,
            "pour_fills": [{"net": "GND", "layer": "B.Cu", "pieces": 1, "largest_mm2": 4000.0,
                            "area_mm2": 4000.0, "islands": 0}]
        })
    );
    assert_eq!(
        with(None, Some("the board went away".into())),
        json!({ "ok": true, "violations": {}, "unconnected": 61,
                "pour_fills_error": "the board went away" })
    );
    assert_eq!(
        with(None, None),
        json!({ "ok": true, "violations": {}, "unconnected": 61 })
    );
}

#[test]
fn a_search_with_no_judged_run_has_no_winner_and_says_why_in_its_runs() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("out.search");
    std::fs::create_dir(&folder).unwrap();
    let runs = vec![
        record(0, Shape::AsExported, 1, "route_failed", None, None),
        record(1, Shape::Omitted, 1, "hung", None, None),
    ];
    let mut finished = outcome(runs, None);
    finished.baseline = Err("no baseline".into());
    let call = Call {
        dsn: dir.path().join("board.dsn"),
        ses_output: dir.path().join("out.ses"),
        folder,
        effort: (Effort::M, EffortSource::Default),
        fallback: WidthFallback::Floor,
        rank: (RankMode::Routing, RankSource::Fixed),
        stitch: ReferenceStitch::Off,
    };
    let search = search_json(
        &plan(),
        &[Shape::AsExported, Shape::Omitted],
        &finished,
        Listing::Best,
    );
    assert!(search["winner"].is_null());
    let result = no_winner_result(
        &call,
        &finished,
        search,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert!(result.is_error);
    assert_eq!(kind(&result), "handler_error");
    let text = message(&result);
    assert!(
        text.contains("1 hung") && text.contains("1 route_failed"),
        "{text}"
    );
    assert!(text.contains("baseline"), "{text}");
    assert!(text.contains("engine: \"freerouting\""), "{text}");
    assert!(!call.ses_output.exists());
    let runs = body(&result)["search"]["runs"].clone();
    assert_eq!(runs[0]["reason"], "the router crashed");
    // `result_json` of an outcome with no winner says so and writes no success.
    let none = result_json(
        &call.dsn,
        &call.ses_output,
        &call.folder,
        &candidate(),
        (Effort::M, EffortSource::Default),
        &plan(),
        &[Shape::AsExported],
        &finished,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert_eq!(none["success"], false);
}

#[test]
fn a_failed_search_keeps_its_records_and_not_its_boards() {
    let search = finished_search();
    // No winner: every run, the judged ones too, is reduced.
    let mut failed = outcome(Vec::new(), None);
    failed.runs = search.outcome.runs;
    failed.keys = vec![None, None, None];
    failed.baseline = Err("no baseline".into());
    let call = Call {
        dsn: search.root.join("board.dsn"),
        ses_output: search.root.join("out.ses"),
        folder: search.folder.clone(),
        effort: (Effort::M, EffortSource::Default),
        fallback: WidthFallback::Floor,
        rank: (RankMode::Routing, RankSource::Fixed),
        stitch: ReferenceStitch::Off,
    };
    let summary = search_json(&plan(), &[Shape::AsExported], &failed, Listing::Best);
    let result = no_winner_result(
        &call,
        &failed,
        summary,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert!(result.is_error);
    assert!(body(&result)["search"].get("reduce_error").is_none());
    for (index, shape, seed) in [
        (0, Shape::AsExported, 1),
        (1, Shape::Omitted, 1),
        (2, Shape::AsExported, 2),
    ] {
        let folder = search.folder.join(run_folder_name(index, shape, seed));
        let mut left: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, vec!["run.json".to_string()], "run {index}");
        assert!(
            !search.folder.join(format!("judge/run-{index}")).exists(),
            "run {index}'s judge boards"
        );
    }
    assert!(!call.ses_output.exists());
}

#[test]
fn a_reduce_error_on_a_failed_search_is_reported_and_not_fatal() {
    let search = finished_search();
    let mut failed = outcome(Vec::new(), None);
    failed.runs = search.outcome.runs;
    failed.keys = vec![None, None, None];
    // A search folder that is not there cannot be reduced.
    let call = Call {
        dsn: search.root.join("board.dsn"),
        ses_output: search.root.join("out.ses"),
        folder: search.root.join("absent.search"),
        effort: (Effort::M, EffortSource::Default),
        fallback: WidthFallback::Floor,
        rank: (RankMode::Routing, RankSource::Fixed),
        stitch: ReferenceStitch::Off,
    };
    let summary = search_json(&plan(), &[Shape::AsExported], &failed, Listing::Best);
    let result = no_winner_result(
        &call,
        &failed,
        summary,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert!(result.is_error);
    assert!(
        body(&result)["search"]["reduce_error"].is_string(),
        "{}",
        body(&result)
    );
}

// ─── The whole thing, with real fastroute ────────────────────────────────────

// LEAD: needs the real tools; run it with `cargo test -p konnect-core
// best_of_n_routes_a_public_fixture -- --ignored` and these variables:
//   ROUTE_E2E_DSN  an exported DSN of a public fixture board (`pic_programmer` or
//                  `specctra_pours_routing`), with its manifest beside it as
//                  `<dsn>.konnect.json` and the saved board that manifest names,
//                  unchanged since the export (the judge checks its SHA-256);
//   FASTROUTE      the candidate build's path (C** + BR1 + W8P + GS + ZR3 + TN, build x23-tn);
//   KICAD_CLI      the path of kicad-cli;
//   KICAD_CONFIG_HOME  a scratch folder (never the real KiCad settings).
// It routes at effort `fast` (2 runs at once) into a temp folder and checks that a
// session was written, that every run has a record and that a winner was judged.
#[tokio::test]
#[ignore = "needs fastroute, kicad-cli and an exported public fixture (see LEAD)"]
async fn best_of_n_routes_a_public_fixture_end_to_end() {
    let dsn = PathBuf::from(std::env::var("ROUTE_E2E_DSN").expect("set ROUTE_E2E_DSN"));
    let fastroute = std::env::var("FASTROUTE").expect("set FASTROUTE");
    let kicad_cli = std::env::var("KICAD_CLI").expect("set KICAD_CLI");
    std::env::var("KICAD_CONFIG_HOME").expect("set KICAD_CONFIG_HOME to a scratch folder");
    let dir = tempfile::tempdir().unwrap();
    let ses = dir.path().join("routed.ses");
    let ctx = Arc::new(ToolContext::new(
        ServerConfig {
            kicad_cli,
            ..ServerConfig::default()
        },
        Arc::new(ToolRouter::new()),
    ));
    let args = json!({
        "dsn_path": dsn,
        "ses_output_path": ses,
        "effort": "fast",
        "fastroute_path": fastroute,
        // Row BS: these runs route the saved board, with no KiCad.
        "require_live_board": false,
    });
    let result = handle_route_specctra_dsn(&args, ctx).await.unwrap();
    let parsed = body(&result);
    assert!(!result.is_error, "{parsed}");
    assert_eq!(parsed["success"], true);
    assert!(ses.is_file(), "the winner's session was written");
    assert!(std::fs::metadata(&ses).unwrap().len() > 0);
    let runs = parsed["search"]["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2, "Fast launches exactly 2 runs");
    for run in runs {
        assert!(run["outcome"].is_string(), "{run}");
    }
    assert!(parsed["search"]["winner"].is_object(), "{parsed}");
    assert!(dir.path().join("routed.search/search.json").is_file());
    assert!(parsed["completion"]["judged"]["gates"].is_object());
}

// ─── Row LT: the end-to-end tests (real fastroute and kicad-cli, ignored) ───

/// What the two end-to-end length tests share: a scratch copy of the public pours
/// fixture (six signals `S1` to `S6`, two copper layers) with the interface `bus` of
/// `S1` to `S4` and the given length groups in its design intent, routed at effort
/// `fast` through the real call (the real fastroute under Konnect's sandbox, never
/// `--live`, and the real kicad-cli). Needs the environment of
/// `best_of_n_routes_a_public_fixture_end_to_end`, and `KONNECT_STATE_DIR` set to a
/// scratch folder.
async fn route_pours_with_groups(groups: Value) -> (Value, tempfile::TempDir) {
    let fastroute = std::env::var("FASTROUTE").expect("set FASTROUTE");
    let kicad_cli = std::env::var("KICAD_CLI").expect("set KICAD_CLI");
    std::env::var("KICAD_CONFIG_HOME").expect("set KICAD_CONFIG_HOME to a scratch folder");
    std::env::var("KONNECT_STATE_DIR").expect("set KONNECT_STATE_DIR to a scratch folder");
    let dir = tempfile::tempdir().unwrap();
    // The judge canonicalises the manifest's board path: stage it spelled that way.
    std::fs::create_dir_all(dir.path().join("board/.konnect")).unwrap();
    let board_folder = dir.path().join("board").canonicalize().unwrap();
    for suffix in [".kicad_pcb", ".kicad_pro", ".dsn", ".dsn.konnect.json"] {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(format!("specctra_pours_routing{suffix}"));
        std::fs::copy(
            &from,
            board_folder.join(format!("specctra_pours_routing{suffix}")),
        )
        .unwrap();
    }
    let board = board_folder.join("specctra_pours_routing.kicad_pcb");
    let manifest_path = board_folder.join("specctra_pours_routing.dsn.konnect.json");
    let mut manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest["board_path"] = json!(board.display().to_string());
    std::fs::write(&manifest_path, manifest.to_string()).unwrap();
    std::fs::write(
        board_folder.join(".konnect/design_intent.json"),
        json!({ "schema_version": 1, "rails": [], "currents": [], "interfaces": [{
            "name": "bus", "kind": "bus", "nets": ["S1", "S2", "S3", "S4"],
            "length_groups": groups }] })
        .to_string(),
    )
    .unwrap();
    let ctx = Arc::new(ToolContext::new(
        ServerConfig {
            kicad_cli,
            ..ServerConfig::default()
        },
        Arc::new(ToolRouter::new()),
    ));
    let args = json!({
        "dsn_path": board_folder.join("specctra_pours_routing.dsn"),
        "ses_output_path": board_folder.join("routed.ses"),
        "effort": "fast",
        "fastroute_path": fastroute,
        // Row BS: these runs route the saved board, with no KiCad.
        "require_live_board": false,
    });
    let result = handle_route_specctra_dsn(&args, ctx).await.unwrap();
    let parsed = body(&result);
    assert!(!result.is_error, "{parsed}");
    (parsed, dir)
}

/// KiCad's DRC on a copy of `board`'s folder with `rule` as its only custom rule: the
/// number of `skew_out_of_range` violations. The copy is a scratch folder; the
/// board is never touched.
fn skew_violations_with_rule(board: &Path, rule: &str) -> usize {
    let kicad_cli = std::env::var("KICAD_CLI").expect("set KICAD_CLI");
    let config = std::env::var("KICAD_CONFIG_HOME").expect("set KICAD_CONFIG_HOME");
    let scratch = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(board.parent().unwrap())
        .unwrap()
        .flatten()
    {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), scratch.path().join(entry.file_name())).unwrap();
        }
    }
    let copy = scratch.path().join(board.file_name().unwrap());
    std::fs::write(
        copy.with_extension("kicad_dru"),
        format!("(version 1)\n{rule}\n"),
    )
    .unwrap();
    let report = scratch.path().join("drc.json");
    let status = std::process::Command::new(kicad_cli)
        .env("KICAD_CONFIG_HOME", config)
        .args([
            "pcb", "drc", "--format", "json", "--units", "mm", "--output",
        ])
        .arg(&report)
        .arg(&copy)
        .status()
        .expect("kicad-cli starts");
    assert!(status.success(), "kicad-cli pcb drc failed: {status}");
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
    report["violations"]
        .as_array()
        .expect("violations")
        .iter()
        .filter(|violation| violation["type"] == "skew_out_of_range")
        .count()
}

/// The KiCad rule the result's next steps suggest for the group (L16).
fn suggested_rule(result: &Value) -> String {
    result["completion"]["next_steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|step| step["manual"].as_str())
        .find(|text| text.contains("create_custom_drc_rule"))
        .and_then(|text| {
            // Row RW: the rules come as one `rules` batch, JSON.
            let start = text.find("rules=")? + "rules=".len();
            let end = start + text[start..].find(": dry_run first")?;
            let rules: Value = serde_json::from_str(&text[start..end]).ok()?;
            rules[0]["rule"].as_str().map(str::to_string)
        })
        .unwrap_or_else(|| panic!("no suggested rule in {result}"))
}

/// Row LT, the end to end: a 4-net bus at effort Fast. The winner passes G4, each net
/// is inside the window in KiCad's own measure, and KiCad's DRC with the rule the
/// result suggests reports 0 skew violations. Control: a skew rule far tighter than
/// the tolerance is broken, so the DRC does check the rule it is given.
///
///   FASTROUTE, KICAD_CLI, KICAD_CONFIG_HOME (scratch), KONNECT_STATE_DIR (scratch)
#[tokio::test]
#[ignore = "needs fastroute, kicad-cli and scratch KICAD_CONFIG_HOME and KONNECT_STATE_DIR"]
async fn a_bus_is_tuned_to_its_window_and_kicad_agrees() {
    let started = std::time::Instant::now();
    let (result, _dir) = route_pours_with_groups(json!([
        { "name": "bus", "nets": ["S1", "S2", "S3", "S4"], "tolerance_mm": 0.5 }
    ]))
    .await;
    let seconds = started.elapsed().as_secs_f64();
    let matching = &result["length_matching"];
    let gates = &result["completion"]["judged"]["gates"];
    let runs = result["search"]["runs"].as_array().unwrap();
    let group = &matching["groups"][0];
    eprintln!(
        "E2E bus: {seconds:.1} s, runs {}, G4 {}, status {}, miss {}, tune {}, nets {}",
        runs.len(),
        gates["g4"],
        result["status"],
        runs.iter()
            .map(|run| run["length_miss_mm"].to_string())
            .collect::<Vec<_>>()
            .join("/"),
        matching["tune_pass"]["outcome"],
        group["nets"]
    );
    assert_eq!(gates["g4"], json!([]), "{result}");
    assert_eq!(group["pass"], true, "{group}");
    assert_eq!(matching["tune_pass"]["outcome"], "kept", "{matching}");
    assert_ne!(result["status"], "complete_with_gate_failures");
    for net in group["nets"].as_array().unwrap() {
        assert_eq!(net["miss_mm"], 0.0, "{net}");
    }
    // KiCad's own DRC, with the suggested rule, on the judged board.
    let judged = PathBuf::from(
        result["search"]["winner"]["judged_board"]
            .as_str()
            .expect("the winner's judged board is kept"),
    );
    let rule = suggested_rule(&result);
    let violations = skew_violations_with_rule(&judged, &rule);
    eprintln!("E2E bus: KiCad skew violations with the suggested rule: {violations} ({rule})");
    assert_eq!(violations, 0, "{rule}");
    // Control: the same rule at a thousandth of the tolerance is broken.
    let tight = rule.replace("max 0.5001mm", "max 0.0001mm");
    assert_ne!(tight, rule, "{rule}");
    assert!(skew_violations_with_rule(&judged, &tight) > 0, "{tight}");
}

/// The negative control of the end to end: a target no free space can reach (L12
/// refuses a target that is too short, never one that is too long). Every judged
/// run fails G4, the status is `complete_with_gate_failures`, and the result names
/// each net's miss.
#[tokio::test]
#[ignore = "needs fastroute, kicad-cli and scratch KICAD_CONFIG_HOME and KONNECT_STATE_DIR"]
async fn a_target_no_run_can_reach_fails_g4_on_every_run() {
    let started = std::time::Instant::now();
    let (result, _dir) = route_pours_with_groups(json!([
        { "name": "bus", "nets": ["S1", "S2", "S3", "S4"], "tolerance_mm": 0.5, "target_mm": 1500.0 }
    ]))
    .await;
    let runs = result["search"]["runs"].as_array().unwrap();
    let judged: Vec<&Value> = runs
        .iter()
        .filter(|run| run["outcome"] == "judged")
        .collect();
    eprintln!(
        "E2E impossible target: {:.1} s, runs {}, judged {}, status {}, misses {}",
        started.elapsed().as_secs_f64(),
        runs.len(),
        judged.len(),
        result["status"],
        judged
            .iter()
            .map(|run| run["length_miss_mm"].to_string())
            .collect::<Vec<_>>()
            .join("/"),
    );
    assert!(!judged.is_empty());
    for run in &judged {
        assert_eq!(run["g4_failed"], true, "{run}");
        assert!(run["length_miss_mm"].as_f64().unwrap() > 0.0, "{run}");
    }
    assert_eq!(result["status"], "complete_with_gate_failures", "{result}");
    assert!(
        !result["completion"]["judged"]["gates"]["g4"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{result}"
    );
    assert_eq!(result["length_matching"]["groups"][0]["pass"], false);
    for net in result["length_matching"]["groups"][0]["nets"]
        .as_array()
        .unwrap()
    {
        assert!(net["miss_mm"].as_f64().unwrap() > 0.0, "{net}");
    }
}

/// A winner's status follows the judge (D21). A failed gate decides it; with every
/// gate passed it is the judge's `complete` unless the width report or a stopped run
/// says otherwise, whatever the router counted. Each branch has a case of its own.
#[test]
fn the_status_is_the_judges_when_every_gate_passes() {
    use crate::route_judge::Gates;
    let gates = |g1: &[&str], g2: &[&str], g3: &[&str]| Gates {
        g1: g1.iter().map(|s| s.to_string()).collect(),
        g2: g2.iter().map(|s| s.to_string()).collect(),
        g3: g3.iter().map(|s| s.to_string()).collect(),
        g4: Vec::new(),
    };
    let pass = gates(&[], &[], &[]);
    let full = WidthOutcome::default();
    // Every gate passed: the router's count (`incomplete`, when a pour makes a
    // connection it left) and its plane rule (`unverified`) give way to the judge.
    for router in [
        "complete",
        "complete_with_width_exceptions",
        "unverified",
        "incomplete",
    ] {
        assert_eq!(
            judged_status(router, &pass, &full, 0),
            "complete",
            "{router}"
        );
    }
    // What the judge does not settle stays: the width report, and a stopped run.
    let narrow = WidthOutcome {
        exceptions: 2,
        ..WidthOutcome::default()
    };
    assert_eq!(
        judged_status("incomplete", &pass, &narrow, 0),
        "complete_with_width_exceptions"
    );
    let unread = WidthOutcome {
        unread: true,
        ..WidthOutcome::default()
    };
    assert_eq!(judged_status("incomplete", &pass, &unread, 0), "unverified");
    let unmeasured = WidthOutcome {
        unmeasured: 1,
        ..WidthOutcome::default()
    };
    assert_eq!(
        judged_status("complete", &pass, &unmeasured, 0),
        "unverified"
    );
    assert_eq!(judged_status("stopped", &pass, &full, 0), "stopped");
    let stopped = WidthOutcome {
        stopped_in: Some("full"),
        ..WidthOutcome::default()
    };
    assert_eq!(judged_status("complete", &pass, &stopped, 0), "stopped");
    // Every gate passed, but only with stitching vias the judge added: they are
    // not in the session, so the router's status stands.
    assert_eq!(judged_status("incomplete", &pass, &full, 2), "incomplete");
    assert_eq!(judged_status("unverified", &pass, &full, 1), "unverified");
    assert_eq!(judged_status("stopped", &pass, &full, 1), "stopped");
    assert_eq!(
        judged_status("complete", &gates(&["1 unconnected"], &[], &[]), &full, 3),
        "incomplete",
        "a failed gate outranks the stitching rule"
    );
    // A failed gate outranks everything.
    assert_eq!(
        judged_status("complete", &gates(&["2 unconnected"], &[], &[]), &full, 0),
        "incomplete"
    );
    assert_eq!(
        judged_status(
            "complete",
            &gates(&[], &["clearance: 3, unrouted board 0"], &[]),
            &full,
            0
        ),
        "complete_with_gate_failures"
    );
    assert_eq!(
        judged_status(
            "complete",
            &gates(&[], &[], &["1 track below its floor"]),
            &full,
            0
        ),
        "complete_with_gate_failures"
    );
    assert_eq!(
        judged_status(
            "unverified",
            &gates(&["1 unconnected"], &["clearance"], &[]),
            &full,
            0
        ),
        "incomplete",
        "G1 outranks the other gates"
    );
}

// ─── Row LT: the length plan in the result ──────────────────────────────────

/// A group of two nets in skew mode, as the plan resolves it.
fn length_plan() -> LengthPlan {
    use crate::tools::route_lengths::{GroupNet, ResolvedGroup, Window};
    LengthPlan {
        groups: vec![ResolvedGroup {
            interface: "bus".to_string(),
            name: "g".to_string(),
            file_name: "lt1".to_string(),
            nets: ["S1", "S2"]
                .iter()
                .map(|net| GroupNet {
                    intent: net.to_string(),
                    dsn: net.to_string(),
                })
                .collect(),
            window: Window::Skew { tolerance_mm: 0.5 },
            pairs: Vec::new(),
        }],
        ..LengthPlan::default()
    }
}

/// What the length probe found on a run whose `S2` is `short_by` mm below its window.
fn length_measures(short_by: f64) -> crate::length_probe::LengthMeasures {
    use crate::length_probe::{GroupLengths, LengthMeasures, NetLength};
    let net = |name: &str, length: f64, miss: f64| NetLength {
        net: name.to_string(),
        kicad_mm: Some(length),
        low_mm: 51.5,
        high_mm: 52.0,
        miss_mm: miss,
    };
    LengthMeasures {
        groups: vec![GroupLengths {
            interface: "bus".to_string(),
            name: "g".to_string(),
            longest_mm: Some(52.0),
            nets: vec![net("S1", 52.0, 0.0), net("S2", 51.5 - short_by, short_by)],
        }],
        pairs: Vec::new(),
        unmeasured: Vec::new(),
        paths: Default::default(),
        miss_mm: short_by,
        probe_s: 0.2,
    }
}

/// A finished search whose winner (run 0) was checked for length: its Tune pass kept,
/// its G4 failing when it is short.
fn checked_search(short_by: f64) -> Search {
    let mut search = finished_search();
    let record = &mut search.outcome.runs[0];
    record
        .routed
        .as_mut()
        .unwrap()
        .held
        .passes
        .push(json!({ "name": "tune", "outcome": "kept", "unrouted": 0, "seconds": 0.1 }));
    let judged = record.judged.as_mut().unwrap();
    judged.measures.lengths = Some(length_measures(short_by));
    if short_by > 0.0 {
        judged.gates.g4 = vec![format!(
            "group 'g' (bus): S2 is {:.2} mm, {short_by:.2} mm below its window 51.50 to 52.00 mm",
            51.5 - short_by
        )];
    }
    search
}

fn result_with(search: &Search, lengths: &LengthPlan) -> Value {
    result_json(
        &search.root.join("board.dsn"),
        &search.root.join("out.ses"),
        &search.folder,
        &candidate(),
        (Effort::M, EffortSource::Argument),
        &plan(),
        &[Shape::AsExported, Shape::Omitted],
        &search.outcome,
        &PairsPlan::default(),
        lengths,
    )
}

/// L11: G4 joins D15 and D21. A failed G4 (with G1 passing) is
/// `complete_with_gate_failures`, and the judged `complete` needs all four gates.
#[test]
fn a_failed_length_gate_is_never_complete() {
    let gates = |g1: &[&str], g4: &[&str]| Gates {
        g1: g1.iter().map(|s| s.to_string()).collect(),
        g2: Vec::new(),
        g3: Vec::new(),
        g4: g4.iter().map(|s| s.to_string()).collect(),
    };
    let full = WidthOutcome::default();
    for router in ["complete", "incomplete", "unverified"] {
        assert_eq!(
            judged_status(router, &gates(&[], &["S2 is short"]), &full, 0),
            "complete_with_gate_failures",
            "{router}"
        );
        // Control: the same gates with G4 passing are the judge's `complete`.
        assert_eq!(
            judged_status(router, &gates(&[], &[]), &full, 0),
            "complete"
        );
    }
    // G1 outranks G4, and a failed G4 outranks the stitching rule.
    assert_eq!(
        judged_status(
            "complete",
            &gates(&["1 unconnected"], &["S2 is short"]),
            &full,
            0
        ),
        "incomplete"
    );
    assert_eq!(
        judged_status("complete", &gates(&[], &["S2 is short"]), &full, 3),
        "complete_with_gate_failures"
    );
}

/// L15 and L16: a winner checked for length has `length_matching` (what it measured,
/// the Tune pass's row), rows that carry G4 and the miss, and next steps with the
/// KiCad rule of the group. A winner that misses its window has the status of a
/// failed gate and a step that says what can change it.
#[test]
fn the_result_carries_length_matching_the_tune_row_and_the_rule_steps() {
    let search = checked_search(0.3);
    let result = result_with(&search, &length_plan());
    assert_eq!(result["status"], "complete_with_gate_failures", "{result}");
    assert_eq!(result["completion"]["judged"]["all_gates_pass"], false);
    let matching = &result["length_matching"];
    assert_eq!(matching["tune_pass"]["outcome"], "kept", "{matching}");
    assert_eq!(matching["groups"][0]["file_name"], "lt1");
    assert_eq!(matching["groups"][0]["pass"], false);
    assert_eq!(matching["groups"][0]["nets"][1]["miss_mm"], 0.3);
    assert_eq!(matching["groups"][0]["nets"][0]["kicad_mm"], 52.0);
    assert_eq!(matching["kicad_violations"]["length_out_of_range"], 0);
    let steps = result["completion"]["next_steps"].as_array().unwrap();
    let advice: Vec<&str> = steps
        .iter()
        .filter_map(|step| step["manual"].as_str())
        .collect();
    assert_eq!(advice.len(), 2, "{steps:?}");
    assert!(
        advice[0].contains("A length window was missed"),
        "{}",
        advice[0]
    );
    assert!(
        advice[1].contains("create_custom_drc_rule") && advice[1].contains("1kopper_len_bus_g"),
        "{}",
        advice[1]
    );
    // The steps are numbered after the router's own.
    let numbers: Vec<u64> = steps
        .iter()
        .map(|step| step["step"].as_u64().unwrap())
        .collect();
    assert_eq!(numbers, (1..=steps.len() as u64).collect::<Vec<_>>());
    // The run rows: the checked run says G4 failed and by how much; run 1, which
    // was judged without a length check, says nothing of lengths.
    let rows = result["search"]["runs"].as_array().unwrap();
    let row = |index: u64| rows.iter().find(|row| row["index"] == index).unwrap();
    assert_eq!(row(0)["g4_failed"], true, "{rows:?}");
    assert_eq!(row(0)["length_miss_mm"], 0.3);
    assert!(row(1).get("g4_failed").is_none() && row(1).get("length_miss_mm").is_none());
    assert!(row(2).get("g4_failed").is_none());

    // A winner inside its window: the field, the rule step, no miss step, and the
    // judge's `complete`.
    let search = checked_search(0.0);
    let result = result_with(&search, &length_plan());
    assert_eq!(result["status"], "complete");
    assert_eq!(result["length_matching"]["groups"][0]["pass"], true);
    let advice: Vec<String> = result["completion"]["next_steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|step| step["manual"].as_str().map(str::to_string))
        .collect();
    assert_eq!(advice.len(), 1, "{advice:?}");
    assert!(advice[0].contains("create_custom_drc_rule"));
    let rows = result["search"]["runs"].as_array().unwrap();
    let checked = rows.iter().find(|row| row["index"] == 0).unwrap();
    assert_eq!(checked["g4_failed"], false);
    assert_eq!(checked["length_miss_mm"], 0.0);

    // Row FF: without a manifest naming the board the rule step stays prose only; with
    // one it also carries the call in structured form, the line unchanged.
    let rule_step = |result: &Value| -> Value {
        result["completion"]["next_steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|step| {
                step["manual"]
                    .as_str()
                    .is_some_and(|m| m.contains("create_custom_drc_rule"))
            })
            .cloned()
            .unwrap()
    };
    assert!(rule_step(&result).get("tool").is_none());
    std::fs::write(
        search.root.join("board.dsn.konnect.json"),
        json!({ "board_path": "/b/board.kicad_pcb" }).to_string(),
    )
    .unwrap();
    let structured = rule_step(&result_with(&search, &length_plan()));
    assert_eq!(structured["manual"], rule_step(&result)["manual"]);
    assert_eq!(structured["tool"], "create_custom_drc_rule");
    assert_eq!(structured["arguments"]["board"], "/b/board.kicad_pcb");
    assert_eq!(structured["arguments"]["replace_existing"], true);
    assert!(!structured["arguments"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    std::fs::remove_file(search.root.join("board.dsn.konnect.json")).unwrap();

    // The same finished search read without a length plan (a call without groups):
    // nothing of Row LT in the result.
    let result = result_with(&search, &LengthPlan::default());
    assert!(result.get("length_matching").is_none(), "{result}");
    let steps = result["completion"]["next_steps"].as_array().unwrap();
    assert!(
        steps.iter().all(|step| step.get("manual").is_none()),
        "{steps:?}"
    );
}

/// A search that judged nothing still tells what was asked, with nothing measured.
#[test]
fn a_search_with_no_winner_reports_the_length_plan_unmeasured() {
    let search = finished_search();
    let call = Call {
        dsn: search.root.join("board.dsn"),
        ses_output: search.root.join("out.ses"),
        folder: search.folder.clone(),
        effort: (Effort::M, EffortSource::Default),
        fallback: WidthFallback::Floor,
        rank: (RankMode::Routing, RankSource::Fixed),
        stitch: ReferenceStitch::Off,
    };
    let mut outcome = outcome(Vec::new(), None);
    outcome.baseline = Err("kicad-cli failed".to_string());
    let error = no_winner_result(
        &call,
        &outcome,
        json!({}),
        &PairsPlan::default(),
        &length_plan(),
    );
    let found = body(&error);
    // The field is there (an absent one would read as null below), unmeasured.
    assert_eq!(
        found["length_matching"]["groups"][0]["file_name"], "lt1",
        "{found}"
    );
    assert_eq!(
        found["length_matching"]["groups"][0]["pass"],
        Value::Null,
        "{found}"
    );
    assert_eq!(
        found["length_matching"]["groups"][0]["nets"][0]["kicad_mm"],
        Value::Null
    );
    // The summary form of a search that judged nothing carries the plan as well.
    let summary = result_json(
        &search.root.join("board.dsn"),
        &search.root.join("out.ses"),
        &search.folder,
        &candidate(),
        (Effort::M, EffortSource::Argument),
        &plan(),
        &[Shape::AsExported],
        &outcome,
        &PairsPlan::default(),
        &length_plan(),
    );
    assert_eq!(summary["success"], false);
    assert_eq!(summary["length_matching"]["groups"][0]["file_name"], "lt1");
    // Control: without a plan, no field.
    let error = no_winner_result(
        &call,
        &outcome,
        json!({}),
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert!(body(&error).get("length_matching").is_none());
}

/// What the judge checks and what the routing passes get follow the plan: nothing
/// without a group or a gated pair (L18), heights only with a resolved pair (L7).
#[test]
fn the_judge_checks_the_plan_and_routing_passes_get_heights_only_with_a_pair() {
    use crate::layer_heights::{HeightSource, LayerHeights};
    use crate::tools::route_lengths::GatedPair;
    // Judge: nothing declared, nothing checked.
    assert!(judge_checks(&LengthPlan::default()).is_none());
    let checks = judge_checks(&length_plan()).expect("a group is checked");
    assert_eq!(checks.groups.len(), 1);
    assert_eq!(checks.nets(), vec!["S1".to_string(), "S2".to_string()]);
    // A KiCad rule listed and no group: nothing to probe, but the judge is told the
    // board has rules of its own, so that its DRC copy reports them (G4(c)).
    let listed = LengthPlan {
        kicad_rules: vec![crate::tools::route_lengths::KicadLengthRule {
            name: "len".to_string(),
            constraints: vec!["(constraint length (max 60mm))".to_string()],
            condition: None,
        }],
        ..LengthPlan::default()
    };
    let rules_only = judge_checks(&listed).expect("the board's own rules are checked");
    assert!(rules_only.board_rules && rules_only.is_empty());
    // A gated pair alone is checked.
    let skew_only = LengthPlan {
        pairs: vec![GatedPair {
            positive: "S1".into(),
            negative: "S2".into(),
            dsn_positive: "S1".into(),
            dsn_negative: "S2".into(),
            max_skew_mm: 0.2,
            group: None,
        }],
        ..LengthPlan::default()
    };
    assert_eq!(judge_checks(&skew_only).unwrap().pairs.len(), 1);

    // Heights.
    let with_heights = LengthPlan {
        heights: LayerHeights {
            heights_mm: Some(vec![0.0, 1.58]),
            source: Some(HeightSource::KicadDefault),
            note: None,
        },
        ..length_plan()
    };
    let pair = ResolvedPair {
        positive: "S1".into(),
        negative: "S2".into(),
        dsn_positive: "S1".into(),
        dsn_negative: "S2".into(),
        gap_mm: None,
        max_skew_mm: None,
    };
    let one_pair = PairsPlan {
        resolved: vec![pair],
        ..PairsPlan::default()
    };
    assert_eq!(
        routing_layer_heights(&with_heights, &one_pair).as_deref(),
        Some("0,1.58")
    );
    // Control: a call without a resolved pair keeps DP's command lines, whatever
    // heights the plan holds for the Tune pass.
    assert_eq!(
        routing_layer_heights(&with_heights, &PairsPlan::default()),
        None
    );
    // And a pair with no heights to send sends none.
    assert_eq!(routing_layer_heights(&length_plan(), &one_pair), None);
}

/// The Tune pass's folder is released and reduced like the other passes' (L6).
#[test]
fn the_tune_pass_folder_is_released_and_reduced_like_the_others() {
    let search = finished_search();
    for index in [0, 1] {
        let shape = if index == 0 {
            Shape::AsExported
        } else {
            Shape::Omitted
        };
        let run = search.folder.join(run_folder_name(index, shape, 1));
        for name in ["home/x", "tmp/y"] {
            let path = run.join("tune").join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "z").unwrap();
        }
        std::fs::write(run.join("tune/profile.sb"), "(version 1)").unwrap();
        std::fs::write(run.join("tune/tune.ses"), "(session board)").unwrap();
    }
    let judge = search.folder.join("judge");
    let winner = search.folder.join(run_folder_name(0, Shape::AsExported, 1));
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    release_run(&search.folder, &judge, 1, Shape::Omitted, 1);
    assert!(!loser.join("tune/home").exists());
    assert!(!loser.join("tune/profile.sb").exists());
    assert!(loser.join("tune/tune.ses").is_file(), "the session stays");
    assert!(
        winner.join("tune/home").exists(),
        "another run is untouched"
    );
    // A reduced run keeps only its record; the winner's folder stays whole.
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    assert!(!loser.join("tune").exists());
    assert!(loser.join("run.json").is_file());
    assert!(winner.join("tune/tune.ses").is_file());
}

/// The 1 Kopper smoke's case: the winner's variant held the GND pour as a plane,
/// fastroute counted one connection it left (the one the pour makes), and the judge
/// found nothing open with every gate passing. `status` is the judge's `complete`;
/// the router's count stays in `completion`, and the reason says why they differ.
/// With a stitching via the judge added, the router's status stands (the via is not in
/// the session). The same winner with G1 failing is `incomplete`, and with only G2
/// failing `complete_with_gate_failures`; neither has a note (the controls).
#[test]
fn a_connection_the_router_left_to_a_pour_gives_way_to_the_judge() {
    let mut search = finished_search();
    search.outcome.runs[0]
        .routed
        .as_mut()
        .unwrap()
        .held
        .unrouted = 1;
    let ses = search.root.join("out.ses");
    std::fs::write(&ses, "(session board)").unwrap();
    let dsn = search.root.join("board.dsn");
    std::fs::write(&dsn, "(pcb board)").unwrap();
    let result_for = |search: &Search| {
        result_json(
            &dsn,
            &ses,
            &search.folder,
            &candidate(),
            (Effort::Fast, EffortSource::Default),
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            &PairsPlan::default(),
            &LengthPlan::default(),
        )
    };

    let judged = result_for(&search);
    assert_eq!(judged["status"], "complete", "{judged}");
    assert_eq!(judged["completion"]["router_unrouted"], 1);
    assert_eq!(judged["completion"]["judged"]["unconnected"], 0);
    assert_eq!(judged["completion"]["judged"]["all_gates_pass"], true);
    assert_eq!(judged["completion"]["judged"]["stitching_vias"], 0);
    let reason = judged["completion"]["reason"].as_str().unwrap();
    assert!(reason.contains("1 connection(s)"), "{reason}");
    assert!(reason.ends_with(JUDGED_STATUS_NOTE), "{reason}");
    let complete_when = judged["completion"]["complete_when"].as_str().unwrap();
    assert!(
        complete_when.ends_with(JUDGED_COMPLETE_WHEN_END),
        "{complete_when}"
    );

    // Every gate passed only with a stitching via the judge added: the via is not in
    // the session, so the router's `incomplete` stands, and the reason says why.
    search.outcome.runs[0]
        .judged
        .as_mut()
        .unwrap()
        .measures
        .stitching_vias = 1;
    let stitched = result_for(&search);
    assert_eq!(stitched["status"], "incomplete", "{stitched}");
    assert_eq!(stitched["completion"]["judged"]["stitching_vias"], 1);
    let reason = stitched["completion"]["reason"].as_str().unwrap();
    assert!(reason.ends_with(&judged_stitched_note(1)), "{reason}");
    assert!(!reason.contains(JUDGED_STATUS_NOTE), "{reason}");
    search.outcome.runs[0]
        .judged
        .as_mut()
        .unwrap()
        .measures
        .stitching_vias = 0;

    // Row ZR, ZR6 (S10): a ground via the reference round kept and the session lacks
    // (its delivery failed) counts as a stitching via does: the router's status stands,
    // the note says why, and the steps add it after the import.
    {
        let judged = search.outcome.runs[0].judged.as_mut().unwrap();
        let mut round = crate::pour_stitch::StitchRecord::new(Default::default());
        round.outcome = "kept";
        round.vias = vec![crate::pour_stitch::StitchVia {
            net: "GND".to_string(),
            x_mm: 1.0,
            y_mm: 2.0,
            size_mm: 0.6,
            drill_mm: 0.3,
        }];
        judged.reference_stitch = Some(round);
        judged.measures.reference_vias = 1;
    }
    let referenced = result_for(&search);
    assert_eq!(referenced["status"], "incomplete", "{referenced}");
    assert_eq!(referenced["completion"]["judged"]["reference_vias"], 1);
    let reason = referenced["completion"]["reason"].as_str().unwrap();
    assert!(reason.ends_with(&judged_reference_note(0, 1)), "{reason}");
    let steps = referenced["completion"]["next_steps"].as_array().unwrap();
    if steps
        .iter()
        .any(|step| step["tool"] == "apply_specctra_ses")
    {
        let tools: Vec<&str> = steps[steps.len() - 3..]
            .iter()
            .map(|step| step["tool"].as_str().unwrap())
            .collect();
        assert_eq!(
            tools,
            vec!["plan_route_refinement", "route_batch", "run_drc"]
        );
        assert_eq!(steps[steps.len() - 3]["arguments"]["nets"], json!(["GND"]));
        assert_eq!(steps.last().unwrap()["step"], json!(steps.len()));
    }
    // Delivered (the winner's count back to 0): the judge's status again.
    search.outcome.runs[0]
        .judged
        .as_mut()
        .unwrap()
        .measures
        .reference_vias = 0;
    let delivered = result_for(&search);
    assert_eq!(delivered["status"], "complete", "{delivered}");
    let steps = delivered["completion"]["next_steps"].as_array().unwrap();
    assert!(!steps
        .iter()
        .any(|step| step["tool"] == "plan_route_refinement"));

    search.outcome.runs[0].judged.as_mut().unwrap().gates.g1 =
        vec!["1 unconnected item(s) after the refill and stitching".to_string()];
    let open = result_for(&search);
    assert_eq!(open["status"], "incomplete", "{open}");
    let reason = open["completion"]["reason"].as_str().unwrap();
    assert!(!reason.contains(JUDGED_STATUS_NOTE), "{reason}");

    // A failed DRC gate also changes the router's status (its plane `unverified`),
    // but not every gate passed: no note that says so.
    {
        let winner = &mut search.outcome.runs[0];
        winner.routed.as_mut().unwrap().held.unrouted = 0;
        let gates = &mut winner.judged.as_mut().unwrap().gates;
        gates.g1.clear();
        gates.g2 = vec!["clearance: 3, unrouted board 0".to_string()];
    }
    let drc = result_for(&search);
    assert_eq!(drc["status"], "complete_with_gate_failures", "{drc}");
    let reason = drc["completion"]["reason"].as_str().unwrap();
    assert!(!reason.contains(JUDGED_STATUS_NOTE), "{reason}");

    // A failed gate with stitching vias: the gate decides, and no stitching note.
    search.outcome.runs[0]
        .judged
        .as_mut()
        .unwrap()
        .measures
        .stitching_vias = 2;
    let stitched_drc = result_for(&search);
    assert_eq!(
        stitched_drc["status"], "complete_with_gate_failures",
        "{stitched_drc}"
    );
    let reason = stitched_drc["completion"]["reason"].as_str().unwrap();
    assert!(!reason.contains(&judged_stitched_note(2)), "{reason}");
}

/// The winner's width report sets `status` as it does for Freerouting: a stretch
/// below intent width gives `complete_with_width_exceptions`, a wire that cannot be
/// measured or a session that cannot be read for widths gives `unverified`, and
/// the same session at full width is plainly `complete` (the negative control).
#[test]
fn the_winners_width_report_sets_the_status_as_for_freerouting() {
    const NARROW: &str = "(session board (routes (resolution um 10) (network_out (net VBUS (wire (path F.Cu 10000 0 0 30000 0)) (wire (path F.Cu 2000 30000 0 30000 25000))))))";
    const ODD: &str = "(session board (routes (resolution um 10) (network_out (net VBUS (wire (path F.Cu 10000 0 0 30000 0)) (wire (polygon F.Cu 0 0 0 10 10 0 10))))))";
    let mut search = finished_search();
    // Run 1 wins: its variant gave the router no plane.
    search.outcome.winner = Some(1);
    std::fs::write(
        search
            .folder
            .join(run_folder_name(1, Shape::Omitted, 1))
            .join("variant.dsn"),
        "(pcb board (structure))",
    )
    .unwrap();
    let dsn = search.root.join("board.dsn");
    std::fs::write(&dsn, "(pcb board (structure))").unwrap();
    std::fs::write(
        search.root.join("board.dsn.konnect.json"),
        json!({
            "layers": [{ "dsn_name": "F.Cu", "kicad_name": "F.Cu" }],
            "intent_widths": [
                { "net": "VBUS", "current_a": 2.0, "from_mm": 0.2, "to_mm": 1.0, "status": "widened" }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let result_for = |name: &str, session: &str| {
        let ses = search.root.join(format!("{name}.ses"));
        std::fs::write(&ses, session).unwrap();
        result_json(
            &dsn,
            &ses,
            &search.folder,
            &candidate(),
            (Effort::M, EffortSource::Default),
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            &PairsPlan::default(),
            &LengthPlan::default(),
        )
    };

    let narrow = result_for("narrow", NARROW);
    assert_eq!(
        narrow["status"], "complete_with_width_exceptions",
        "{narrow}"
    );
    assert_eq!(narrow["width_exceptions_total"], 1);

    let odd = result_for("odd", ODD);
    assert_eq!(odd["status"], "unverified", "{odd}");
    assert_eq!(odd["width_unmeasured_total"], 1);

    let unread = result_for("unread", "(session board)");
    assert_eq!(unread["status"], "unverified", "{unread}");
    assert!(unread["width_report_error"].is_string(), "{unread}");

    let wide = result_for("wide", &NARROW.replace("F.Cu 2000", "F.Cu 10000"));
    assert_eq!(wide["status"], "complete", "{wide}");
    assert_eq!(wide["width_exceptions_total"], 0);
}

/// A release removes the run's judge boards, the router's log, the sandbox's home
/// and tmp and the profile, and keeps what a run that may still win needs: its
/// variant, its sessions and its reports. Nothing of another run is touched.
#[test]
fn a_release_removes_the_bulky_files_and_keeps_the_sessions() {
    let search = finished_search();
    let run = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    for name in ["home/x", "tmp/y"] {
        let path = run.join("full").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "z").unwrap();
    }
    std::fs::write(run.join("full/profile.sb"), "(version 1)").unwrap();
    std::fs::write(run.join("full/full.json"), "{}").unwrap();
    let judge = search.folder.join("judge");

    release_run(&search.folder, &judge, 1, Shape::Omitted, 1);

    assert!(!judge.join("run-1").exists(), "the judge's boards");
    for gone in [
        "full/home",
        "full/tmp",
        "full/profile.sb",
        "full/fastroute.log",
    ] {
        assert!(!run.join(gone).exists(), "{gone}");
    }
    for kept in [
        "variant.dsn",
        "full/full.ses",
        "full/full.json",
        "polish/polish.ses",
    ] {
        assert!(run.join(kept).is_file(), "{kept}");
    }
    // The other runs are as they were.
    assert!(judge.join("run-0/r0/board.kicad_pcb").is_file());
    let other = search.folder.join(run_folder_name(0, Shape::AsExported, 1));
    assert!(other.join("full/fastroute.log").is_file());
    // A second release of the same run is harmless.
    release_run(&search.folder, &judge, 1, Shape::Omitted, 1);
}

#[cfg(unix)]
#[test]
fn a_release_follows_no_link() {
    let search = finished_search();
    let outside = search.root.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "mine").unwrap();
    let judge = search.folder.join("judge");
    std::fs::remove_dir_all(judge.join("run-1")).unwrap();
    std::os::unix::fs::symlink(&outside, judge.join("run-1")).unwrap();
    release_run(&search.folder, &judge, 1, Shape::Omitted, 1);
    assert!(outside.join("keep.txt").is_file());
}

/// The production runner's release is `release_run` on its own search folder and
/// judge root: the run's scratch boards and logs go, its session stays.
#[test]
fn the_runner_releases_a_run_in_its_own_search_folder() {
    let search = finished_search();
    let judge_root = search.folder.join("judge");
    let judge = JudgeContext {
        board: search.root.join("board.kicad_pcb"),
        board_text: String::new(),
        manifest: json!({}),
        manifest_text: "{}".to_string(),
        kicad_cli: String::new(),
        pour_nets: Default::default(),
        power_nets: Default::default(),
        floors_mm: Default::default(),
        root: judge_root.clone(),
        kicad_config_home: None,
        lengths: None,
        pad_names: None,
        rank: crate::pour_rank::RankMode::Routing,
        reference_stitch: crate::pour_stitch::ReferenceStitch::Off,
    };
    let runner = FastrouteRunner {
        binary: fake_binary(&search.root),
        dsn_text: Arc::new(String::new()),
        hints: RoutingHints::default(),
        amps: None,
        uncounted: None,
        zones: None,
        pairs: None,
        routing_heights: None,
        tune: None,
        fallback: WidthFallback::Floor,
        folder: search.folder.clone(),
        judge: Arc::new(judge),
        tools: ctx(),
    };
    let run = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    runner.release(1, Shape::Omitted, 1);
    assert!(!judge_root.join("run-1").exists());
    assert!(!run.join("full/fastroute.log").exists());
    assert!(run.join("full/full.ses").is_file());
    // Control: run 0 was not released.
    assert!(judge_root.join("run-0").is_dir());
}

/// `remove_tree` raises what it cannot read or remove: only a missing path, and a
/// folder kept for a link inside it, are not errors.
#[test]
fn remove_tree_raises_a_path_it_cannot_read_or_remove() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let set = |path: &Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
    };
    // A folder whose parent cannot be searched: its metadata cannot be read.
    let closed = dir.path().join("closed");
    std::fs::create_dir_all(closed.join("inside")).unwrap();
    set(&closed, 0o000);
    let unreadable = remove_tree(&closed.join("inside"));
    set(&closed, 0o755);
    assert!(unreadable.is_err());
    assert!(closed.join("inside").is_dir());
    // An empty folder in a parent that cannot be written: it cannot be removed.
    let fixed = dir.path().join("fixed");
    std::fs::create_dir_all(fixed.join("empty")).unwrap();
    set(&fixed, 0o555);
    let unremovable = remove_tree(&fixed.join("empty"));
    set(&fixed, 0o755);
    assert!(unremovable.is_err());
    // Controls: a missing path is no error, and a removable folder goes.
    assert!(remove_tree(&dir.path().join("missing")).is_ok());
    assert!(remove_tree(&fixed.join("empty")).is_ok());
    assert!(!fixed.join("empty").exists());
}

/// A pass folder or a run folder that is a link is not followed: what the link
/// points at keeps its logs and sandbox folders.
#[test]
fn a_release_follows_no_linked_run_or_pass_folder() {
    let search = finished_search();
    let judge = search.folder.join("judge");
    let outside = search.root.join("outside");
    for name in ["pass", "run"] {
        std::fs::create_dir_all(outside.join(name).join("home")).unwrap();
        std::fs::write(outside.join(name).join("fastroute.log"), "mine").unwrap();
    }
    // Run 1's `full` is a link to a folder outside the search.
    let run1 = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    std::fs::remove_dir_all(run1.join("full")).unwrap();
    std::os::unix::fs::symlink(outside.join("pass"), run1.join("full")).unwrap();
    release_run(&search.folder, &judge, 1, Shape::Omitted, 1);
    assert!(outside.join("pass/home").is_dir());
    assert!(outside.join("pass/fastroute.log").is_file());
    // Run 2's folder itself is a link: inside its target `full` is a real folder.
    let run2 = search.folder.join(run_folder_name(2, Shape::AsExported, 2));
    std::fs::create_dir_all(outside.join("run/full")).unwrap();
    std::fs::rename(outside.join("run/home"), outside.join("run/full/home")).unwrap();
    std::fs::rename(
        outside.join("run/fastroute.log"),
        outside.join("run/full/fastroute.log"),
    )
    .unwrap();
    std::fs::remove_dir_all(&run2).unwrap();
    std::os::unix::fs::symlink(outside.join("run"), &run2).unwrap();
    release_run(&search.folder, &judge, 2, Shape::AsExported, 2);
    assert!(outside.join("run/full/home").is_dir());
    assert!(outside.join("run/full/fastroute.log").is_file());
    // Control: run 0's real folders are released.
    let run0 = search.folder.join(run_folder_name(0, Shape::AsExported, 1));
    release_run(&search.folder, &judge, 0, Shape::AsExported, 1);
    assert!(!run0.join("full/fastroute.log").exists());
    assert!(run0.join("full/full.ses").is_file());
}

/// The result lists the 20 best judged runs by the rank key and the first 20 runs
/// that were not judged, with every outcome counted; `search.json` lists all.
#[test]
fn the_result_lists_the_best_runs_and_counts_every_outcome() {
    let dir = tempfile::tempdir().unwrap();
    let mut runs = Vec::new();
    for index in 0..30 {
        runs.push(record(
            index,
            Shape::AsExported,
            index as u64 + 1,
            "judged",
            Some(routed(
                dir.path(),
                index,
                Shape::AsExported,
                index as u64 + 1,
                &[],
            )),
            Some(judged(dir.path().join("board.kicad_pcb"))),
        ));
    }
    for index in 30..55 {
        runs.push(record(
            index,
            Shape::Omitted,
            index as u64,
            "route_failed",
            None,
            None,
        ));
    }
    let mut many = outcome(runs, Some(29));
    // The later the run, the better its key.
    for (index, key) in many.keys.iter_mut().enumerate().take(30) {
        *key = Some([30 - index as i64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    let best = search_json(&plan(), &[Shape::AsExported], &many, Listing::Best);
    let indexes: Vec<u64> = best["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["index"].as_u64().unwrap())
        .collect();
    let mut expected: Vec<u64> = (10..30).rev().collect();
    expected.extend(30..50);
    assert_eq!(indexes, expected);
    assert_eq!(
        best["outcomes"],
        json!({ "judged": 30, "route_failed": 25 })
    );
    assert_eq!(best["launched"], 55);
    assert!(best["runs_listed"].as_str().unwrap().contains("40 of 55"));

    let every = search_json(&plan(), &[Shape::AsExported], &many, Listing::Every);
    assert_eq!(every["runs"].as_array().unwrap().len(), 55);
    assert!(every.get("runs_listed").is_none());
    // A search small enough is listed whole, with no note.
    let small = finished_search();
    let whole = search_json(&plan(), &[Shape::AsExported], &small.outcome, Listing::Best);
    assert_eq!(whole["runs"].as_array().unwrap().len(), 3);
    assert!(whole.get("runs_listed").is_none());
}

/// A winner that was released during the search (it rose to the top only later)
/// has no judged board left: the result says so instead of naming a missing file.
#[test]
fn a_winner_released_during_the_search_has_no_judged_board_and_says_why() {
    let search = finished_search();
    let ses = search.root.join("out.ses");
    std::fs::write(&ses, "(session board)").unwrap();
    let dsn = search.root.join("board.dsn");
    std::fs::write(&dsn, "(pcb board)").unwrap();
    std::fs::remove_dir_all(search.folder.join("judge/run-0")).unwrap();
    let result = result_json(
        &dsn,
        &ses,
        &search.folder,
        &candidate(),
        (Effort::M, EffortSource::Default),
        &plan(),
        &[Shape::AsExported, Shape::Omitted],
        &search.outcome,
        &PairsPlan::default(),
        &LengthPlan::default(),
    );
    assert_eq!(result["success"], true);
    assert!(result["completion"]["judged"]["judged_board"].is_null());
    assert!(result["completion"]["judged"]["judged_board_note"]
        .as_str()
        .unwrap()
        .contains("session"));
    assert!(result["artifacts"]["judged_board"].is_null());
    assert!(result["search"]["winner"]["judged_board"].is_null());
}

// ─── Row LT, L26: the Tune files a reduced run keeps ─────────────────────────

/// A Tune pass row as `tune_attempt` writes it.
fn tune_row_of(variant: &str, round: u64, outcome: &str) -> Value {
    json!({
        "name": "tune", "outcome": outcome, "unrouted": 0, "seconds": 3.0,
        "variant": variant, "round": round
    })
}

/// Writes the files a Tune pass folder holds into `run/<folder>`.
fn write_tune_folder(run: &Path, folder: &str) {
    for file in [
        "fastroute.log",
        "tune.ses",
        "tune.ses.args",
        "tune.json",
        "tune.txt",
        "profile.sb",
        "home/x",
        "tmp/y",
    ] {
        let path = run.join(folder).join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "z").unwrap();
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A search whose runs 0 (the winner) and 1 each made four Tune pass folders; the
/// rows say which passes were discarded, failed or kept.
fn search_with_tune_folders() -> Search {
    let mut search = finished_search();
    let rows = vec![
        tune_row_of("free", 1, "discarded"),
        tune_row_of("free", 2, "kept"),
        tune_row_of("pour_safe", 1, "failed"),
        tune_row_of("pour_safe", 2, "discarded"),
    ];
    for index in [0, 1] {
        let record = &mut search.outcome.runs[index];
        let run = search
            .folder
            .join(run_folder_name(record.index, record.shape, record.seed));
        for folder in ["tune", "tune-r2", "tune-pour-safe", "tune-pour-safe-r2"] {
            write_tune_folder(&run, folder);
        }
        record.routed.as_mut().unwrap().held.tune.rows = rows.clone();
    }
    search
}

#[test]
fn a_reduced_run_keeps_the_log_and_session_of_each_discarded_or_failed_tune_pass() {
    let search = search_with_tune_folders();
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    // The three discarded or failed passes keep exactly their log and session; the
    // kept pass's folder goes whole, like every other pass folder.
    for folder in ["tune", "tune-pour-safe", "tune-pour-safe-r2"] {
        assert_eq!(
            names_in(&loser.join(folder)),
            vec!["fastroute.log".to_string(), "tune.ses".to_string()],
            "{folder}"
        );
    }
    assert!(!loser.join("tune-r2").exists());
    assert_eq!(
        names_in(&loser),
        ["run.json", "tune", "tune-pour-safe", "tune-pour-safe-r2"]
    );
    // The run's record names them, and has every pass row.
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(loser.join("run.json")).unwrap()).unwrap();
    let kept: Vec<&str> = record["tune"]["kept_files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file.as_str().unwrap())
        .collect();
    assert_eq!(
        kept,
        [
            "tune/fastroute.log",
            "tune/tune.ses",
            "tune-pour-safe/fastroute.log",
            "tune-pour-safe/tune.ses",
            "tune-pour-safe-r2/fastroute.log",
            "tune-pour-safe-r2/tune.ses",
        ]
    );
    assert_eq!(record["tune"]["rows"].as_array().unwrap().len(), 4);
    // The winner keeps every folder whole, and its record names nothing as kept.
    let winner = search.folder.join(run_folder_name(0, Shape::AsExported, 1));
    assert!(winner.join("tune-r2/tune.ses.args").is_file());
    assert!(winner.join("tune/home/x").is_file());
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(winner.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["tune"]["kept_files"], json!([]));
}

#[test]
fn a_kept_or_absent_tune_pass_leaves_todays_reduced_folder() {
    // Every Tune pass was kept: the loser's folders go whole, so only the record stays.
    let mut search = search_with_tune_folders();
    for index in [0, 1] {
        search.outcome.runs[index]
            .routed
            .as_mut()
            .unwrap()
            .held
            .tune
            .rows = vec![
            tune_row_of("free", 1, "kept"),
            tune_row_of("free", 2, "kept"),
        ];
    }
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    assert_eq!(names_in(&loser), ["run.json"]);
    // A run with no Tune rows at all (no groups, or none ran) is the same.
    let mut search = search_with_tune_folders();
    for index in [0, 1] {
        search.outcome.runs[index]
            .routed
            .as_mut()
            .unwrap()
            .held
            .tune
            .rows
            .clear();
    }
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    assert_eq!(names_in(&loser), ["run.json"]);
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(loser.join("run.json")).unwrap()).unwrap();
    assert!(record.get("tune").is_none());
}

#[cfg(unix)]
#[test]
fn a_link_in_a_kept_tune_folder_is_never_followed() {
    let search = search_with_tune_folders();
    let outside = search.root.join("outside");
    std::fs::create_dir_all(outside.join("inner")).unwrap();
    std::fs::write(outside.join("inner/precious.txt"), "keep").unwrap();
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    std::os::unix::fs::symlink(&outside, loser.join("tune/link")).unwrap();
    // A Tune pass folder that is itself a link.
    std::fs::remove_dir_all(loser.join("tune-pour-safe")).unwrap();
    std::os::unix::fs::symlink(&outside, loser.join("tune-pour-safe")).unwrap();
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    assert!(outside.join("inner/precious.txt").is_file());
    assert!(!outside.join("run.json").exists());
}

#[test]
fn the_judge_folders_of_every_run_but_the_winners_are_removed() {
    let search = finished_search();
    for index in [0, 1, 2] {
        for suffix in ["", "-untuned", "-pour-safe"] {
            let board = search
                .folder
                .join(format!("judge/run-{index}{suffix}/r0/board.kicad_pcb"));
            std::fs::create_dir_all(board.parent().unwrap()).unwrap();
            std::fs::write(board, "(kicad_pcb)").unwrap();
        }
    }
    // Folders this search never made are left alone, whatever they are called.
    for stranger in [
        "run-1-other",
        "run-1x",
        "run--untuned",
        "run-1-untuned-copy",
    ] {
        let path = search.folder.join("judge").join(stranger);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("keep"), "x").unwrap();
    }
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let judge = search.folder.join("judge");
    // The winner's three folders stay (the judged board may be any of them).
    for suffix in ["", "-untuned", "-pour-safe"] {
        assert!(
            judge
                .join(format!("run-0{suffix}/r0/board.kicad_pcb"))
                .is_file(),
            "run-0{suffix}"
        );
    }
    for index in [1, 2] {
        for suffix in ["", "-untuned", "-pour-safe"] {
            assert!(
                !judge.join(format!("run-{index}{suffix}")).exists(),
                "run-{index}{suffix}"
            );
        }
    }
    for stranger in [
        "run-1-other",
        "run-1x",
        "run--untuned",
        "run-1-untuned-copy",
    ] {
        assert!(judge.join(stranger).join("keep").is_file(), "{stranger}");
    }
}

#[test]
fn a_release_removes_every_judge_folder_of_the_run_and_keeps_the_tune_logs() {
    let search = search_with_tune_folders();
    for suffix in ["", "-untuned", "-pour-safe"] {
        for index in [0, 1] {
            let board = search
                .folder
                .join(format!("judge/run-{index}{suffix}/r0/board.kicad_pcb"));
            std::fs::create_dir_all(board.parent().unwrap()).unwrap();
            std::fs::write(board, "(kicad_pcb)").unwrap();
        }
    }
    let judge = search.folder.join("judge");
    release_run(&search.folder, &judge, 1, Shape::Omitted, 1);
    for suffix in ["", "-untuned", "-pour-safe"] {
        assert!(!judge.join(format!("run-1{suffix}")).exists(), "{suffix}");
        assert!(judge.join(format!("run-0{suffix}")).is_dir(), "{suffix}");
    }
    let loser = search.folder.join(run_folder_name(1, Shape::Omitted, 1));
    // In every Tune pass folder the sandbox and the profile go; the log stays for
    // `reduce_run_folders`, which keeps it for a discarded or failed pass (L26).
    for folder in ["tune", "tune-r2", "tune-pour-safe", "tune-pour-safe-r2"] {
        let folder = loser.join(folder);
        for gone in ["home", "tmp", "profile.sb"] {
            assert!(!folder.join(gone).exists(), "{gone}");
        }
        for kept in ["fastroute.log", "tune.ses", "tune.ses.args", "tune.json"] {
            assert!(folder.join(kept).is_file(), "{kept}");
        }
    }
    // The routing passes' logs go, as before.
    assert!(!loser.join("full/fastroute.log").exists());
    // The other run is untouched.
    let winner = search.folder.join(run_folder_name(0, Shape::AsExported, 1));
    assert!(winner.join("tune/home/x").is_file());
}

// ─── Row LT, L15 and L23: the result of a run whose Tune candidates were judged ──

/// A winner (run 0) with its Tune candidates and the judge's choice among them.
fn tuned_search(chosen: Option<crate::fastroute::TuneVariant>) -> Search {
    use crate::fastroute::{TuneCandidate, TuneVariant};
    let mut search = checked_search(0.0);
    let record = &mut search.outcome.runs[0];
    let routed = record.routed.as_mut().unwrap();
    // `checked_search` pushed a kept Tune row; the candidates replace it.
    routed.held.passes.retain(|row| row["name"] != "tune");
    routed.held.passes.push(tune_row_of("free", 1, "candidate"));
    routed.held.untuned = Some(routed.held.ses.clone());
    for (at, variant) in [TuneVariant::Free, TuneVariant::PourSafe]
        .into_iter()
        .enumerate()
    {
        routed.held.tune.candidates.push(TuneCandidate {
            variant,
            ses: routed
                .folder
                .join(format!("{}/tune.ses", variant.folder_name(1))),
            unrouted: at,
            dropped: vec![(
                format!("/N{at}"),
                "its copper touches itself: 1 crossing".to_string(),
            )],
            passes: 2,
        });
        routed.held.tune.rows.push(tune_row_of(
            if at == 0 { "free" } else { "pour_safe" },
            1,
            "candidate",
        ));
    }
    let judged = record.judged.as_mut().unwrap();
    let rows = if chosen.is_none() {
        vec![
            json!({ "variant": "free", "judged": true, "rejected": ["unconnected items 0 \u{2192} 2"], "chosen": false }),
            json!({ "variant": "pour_safe", "judged": true, "rejected": [], "reason": "ranked no better than the untuned board", "chosen": false }),
        ]
    } else {
        vec![
            json!({ "variant": "free", "judged": true, "rejected": [], "chosen": chosen == Some(TuneVariant::Free) }),
            json!({ "variant": "pour_safe", "judged": true, "rejected": [], "chosen": chosen == Some(TuneVariant::PourSafe) }),
        ]
    };
    let choice = route_judge::TuneChoice {
        chosen,
        rows,
        untuned: judged.measures.clone(),
    };
    choice.apply(&mut routed.held).unwrap();
    judged.tune = Some(choice);
    search
}

#[test]
fn length_matching_names_the_chosen_candidates_dropped_nets_and_every_candidate() {
    use crate::fastroute::TuneVariant;
    let search = tuned_search(Some(TuneVariant::PourSafe));
    let result = result_with(&search, &length_plan());
    let matching = &result["length_matching"];
    // The pour-safe candidate's own dropped net, with its reason.
    assert_eq!(
        matching["untuned_nets"],
        json!([{ "net": "/N1", "reason": "its copper touches itself: 1 crossing" }])
    );
    let candidates = matching["tune_candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[1]["variant"], "pour_safe");
    assert_eq!(candidates[1]["chosen"], true);
    assert_eq!(candidates[0]["chosen"], false);
    // The Tune row is the chosen candidate's; the pass the result reports is `tune`.
    assert_eq!(matching["tune_pass"]["variant"], "pour_safe");
    assert_eq!(result["result_pass"], "tune");
    assert_eq!(result["search"]["winner"]["kept"], "tune");
    // The free candidate chosen names its own nets.
    let result = result_with(&tuned_search(Some(TuneVariant::Free)), &length_plan());
    assert_eq!(result["length_matching"]["untuned_nets"][0]["net"], "/N0");
    assert_eq!(result["length_matching"]["tune_pass"]["variant"], "free");
}

#[test]
fn a_run_that_kept_its_untuned_board_lists_every_tune_net_with_the_judges_reason() {
    let search = tuned_search(None);
    let result = result_with(&search, &length_plan());
    let matching = &result["length_matching"];
    // Every net of the tune file is untuned, with one reason, from the judge's rows.
    let nets: Vec<&str> = matching["untuned_nets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["net"].as_str().unwrap())
        .collect();
    assert_eq!(nets, ["S1", "S2"]);
    for row in matching["untuned_nets"].as_array().unwrap() {
        assert_eq!(
            row["reason"],
            "the judge kept the untuned board: free: unconnected items 0 \u{2192} 2 / pour_safe: ranked no better than the untuned board"
        );
    }
    assert_eq!(matching["tune_candidates"].as_array().unwrap().len(), 2);
    assert!(matching["tune_candidates"]
        .as_array()
        .unwrap()
        .iter()
        .all(|row| row["chosen"] == false));
    // The pass the run reports is the routing's, and the Tune row says it was rejected.
    assert_eq!(result["result_pass"], "full");
    assert_eq!(matching["tune_pass"]["outcome"], "discarded");
    // Control: a call with no Tune pass reports neither field.
    let result = result_with(&checked_search(0.0), &length_plan());
    assert!(result["length_matching"].get("untuned_nets").is_none());
    assert!(result["length_matching"].get("tune_candidates").is_none());
}

#[test]
fn a_run_with_no_surviving_candidate_lists_every_tune_net_with_the_last_passs_reason() {
    let mut search = tuned_search(None);
    {
        let routed = search.outcome.runs[0].routed.as_mut().unwrap();
        routed.held.tune.candidates.clear();
        routed.held.tune.rows = vec![
            json!({ "name": "tune", "outcome": "discarded", "variant": "free", "round": 1, "reason": "opened 2" }),
            json!({ "name": "tune", "outcome": "discarded", "variant": "free", "round": 2, "reason": "changed the copper of GND" }),
            json!({ "name": "tune", "outcome": "skipped", "variant": "pour_safe", "round": 1, "reason": "no room" }),
        ];
        search.outcome.runs[0].judged.as_mut().unwrap().tune = None;
    }
    let result = result_with(&search, &length_plan());
    let matching = &result["length_matching"];
    assert_eq!(
        matching["untuned_nets"],
        json!([
            { "net": "S1", "reason": "changed the copper of GND" },
            { "net": "S2", "reason": "changed the copper of GND" },
        ])
    );
    assert_eq!(matching["tune_candidates"], json!([]));
    // A pass with no reason of its own is named by its outcome.
    let routed = search.outcome.runs[0].routed.as_mut().unwrap();
    routed.held.tune.rows =
        vec![json!({ "name": "tune", "outcome": "failed", "variant": "free", "round": 1 })];
    let result = result_with(&search, &length_plan());
    assert_eq!(
        result["length_matching"]["untuned_nets"][0]["reason"],
        "the last Tune pass was failed"
    );
}

#[test]
fn the_session_the_call_writes_is_the_chosen_boards() {
    use crate::fastroute::TuneVariant;
    let kicad = route_judge::PrivateConfig {
        home: PathBuf::from("/x/kicad-config"),
        skipped_links: Vec::new(),
    };
    for (chosen, expected) in [
        (Some(TuneVariant::PourSafe), "(session pour-safe)"),
        (Some(TuneVariant::Free), "(session free)"),
        (None, "(session untuned)"),
    ] {
        let search = tuned_search(chosen);
        // The untuned session and each candidate's hold their own text.
        let routed = search.outcome.runs[0].routed.as_ref().unwrap();
        for (path, text) in [
            (routed.held.untuned.clone().unwrap(), "(session untuned)"),
            (routed.held.tune.candidates[0].ses.clone(), "(session free)"),
            (
                routed.held.tune.candidates[1].ses.clone(),
                "(session pour-safe)",
            ),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let dsn = search.root.join("board.dsn");
        std::fs::write(&dsn, "(pcb board)").unwrap();
        let call = Call {
            dsn,
            ses_output: search.root.join("out.ses"),
            folder: search.folder.clone(),
            effort: (Effort::M, EffortSource::Default),
            fallback: WidthFallback::Floor,
            rank: (RankMode::Routing, RankSource::Fixed),
            stitch: ReferenceStitch::Off,
        };
        let result = conclude(
            &json!({}),
            &call,
            &candidate(),
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            &kicad,
            &PairsPlan::default(),
            &length_plan(),
        )
        .unwrap();
        assert!(!result.is_error);
        assert_eq!(
            std::fs::read_to_string(&call.ses_output).unwrap(),
            expected,
            "{chosen:?}"
        );
    }
}

/// Row ZR, ZR1: the call's zone plan on the repository's pour fixture: `zones.txt` in
/// the call's folder, the judge given the plan's pad names, and `pours` naming the file.
/// Controls: a DSN whose planes do not match writes no file and gives the judge no
/// names; a project file that exists and cannot be read is `pours.error`.
#[test]
fn the_zone_plan_writes_the_zones_file_only_when_it_models_a_pour() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let dir = tempfile::tempdir().unwrap();
    let board = dir.path().join("board.kicad_pcb");
    std::fs::copy(fixtures.join("specctra_pours_routing.kicad_pcb"), &board).unwrap();
    std::fs::copy(
        fixtures.join("specctra_pours_routing.kicad_pro"),
        board.with_extension("kicad_pro"),
    )
    .unwrap();
    let dsn = std::fs::read_to_string(fixtures.join("specctra_pours_routing.dsn")).unwrap();
    let manifest_text =
        std::fs::read_to_string(fixtures.join("specctra_pours_routing.dsn.konnect.json")).unwrap();
    let context = || JudgeContext {
        board: board.clone(),
        board_text: std::fs::read_to_string(&board).unwrap(),
        manifest: serde_json::from_str(&manifest_text).unwrap(),
        manifest_text: manifest_text.clone(),
        kicad_cli: String::new(),
        pour_nets: Default::default(),
        power_nets: Default::default(),
        floors_mm: Default::default(),
        root: dir.path().join("judge"),
        kicad_config_home: None,
        lengths: None,
        pad_names: None,
        rank: crate::pour_rank::RankMode::Routing,
        reference_stitch: crate::pour_stitch::ReferenceStitch::Off,
    };
    let folder = dir.path().join("call");
    std::fs::create_dir_all(&folder).unwrap();
    let mut judge = context();
    let (zones, pours) = zone_plan_file(&folder, &mut judge, &dsn).unwrap();
    let file = folder.join(crate::zone_fill::ZONES_FILE);
    assert_eq!(zones.as_deref(), Some(file.as_path()));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("zones 1\n"), "{text}");
    assert_eq!(text.matches("\nzone ").count(), 2, "{text}");
    assert!(
        text.contains("edge_clearance_mm 0.3\n"),
        "the project's value: {text}"
    );
    assert_eq!(pours["zones"].as_array().unwrap().len(), 2, "{pours}");
    assert_eq!(pours["zones_file"], json!(file.display().to_string()));
    assert!(judge.pad_names.is_some());
    // Control: the DSN's planes taken out, nothing to model: no file, no names.
    let (stripped, _) = crate::route_search::strip_planes(&dsn).unwrap();
    let other = dir.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let mut judge = context();
    let (zones, pours) = zone_plan_file(&other, &mut judge, &stripped).unwrap();
    assert_eq!(zones, None);
    assert!(!other.join(crate::zone_fill::ZONES_FILE).exists());
    assert_eq!(pours["zones_file"], Value::Null);
    assert_eq!(pours["legacy"].as_array().unwrap().len(), 2, "{pours}");
    assert!(judge.pad_names.is_none());
    // A project that exists and does not read: an error, no file.
    std::fs::remove_file(board.with_extension("kicad_pro")).unwrap();
    std::fs::create_dir(board.with_extension("kicad_pro")).unwrap();
    let third = dir.path().join("third");
    std::fs::create_dir_all(&third).unwrap();
    let mut judge = context();
    let (zones, pours) = zone_plan_file(&third, &mut judge, &dsn).unwrap();
    assert_eq!(zones, None);
    assert!(
        pours["error"].as_str().unwrap().contains("kicad_pro"),
        "{pours}"
    );
}

// ─── Row ZR, ZR0b: the prune's record and folders ───────────────────────────

/// The judge folders the prune makes belong to their run. Control: the two names left
/// out of `judge_folder_index`, `run-3-pruned` and `run-3-prune` give none.
#[test]
fn the_prunes_judge_folders_belong_to_their_run() {
    assert_eq!(judge_folder_index("run-3-pruned"), Some(3));
    assert_eq!(judge_folder_index("run-3-prune"), Some(3));
    for stranger in [
        "run-3-prunedx",
        "run-3-prunes",
        "run-3-pruned-copy",
        "run--pruned",
    ] {
        assert_eq!(judge_folder_index(stranger), None, "{stranger}");
    }
}

/// A record of a prune that was kept, as the result reports it.
fn prune_record() -> crate::pour_prune::PruneRecord {
    crate::pour_prune::PruneRecord {
        outcome: "pruned",
        reason: None,
        nets: vec!["GND".to_string()],
        nets_left_alone: vec!["VCC".to_string()],
        vias_before: 4,
        vias_removed: 2,
        wires_removed: 3,
        track_mm_removed: 1.25,
        vias_kept_with: BTreeMap::from([("rule:track_dangling".to_string(), 2)]),
        vias_kept_alone: BTreeMap::from([("unconnected".to_string(), 2)]),
        chains_before: 3,
        chains_tried: 3,
        chains_removed: 1,
        chains_kept: BTreeMap::from([("unconnected".to_string(), 2)]),
        checks: 9,
        audits: 7,
        ended_by: Some("done"),
        seconds: 12.5,
        before: Some(json!({ "session": "/s/full.ses", "key": null, "judged_board": null })),
    }
}

/// `search.pour_prune` (the result and `search.json`) and the winner's `run.json` carry
/// the record; no other run's record does, and the winner's `-pruned` judge folder stays
/// while another run's goes. With the prune off (`None`) no key is written anywhere.
/// Control: the record left out of `search_json` or `reduce_run_folders`.
#[test]
fn the_prune_record_is_in_search_and_in_the_winners_run_json_only() {
    let mut search = finished_search();
    search.outcome.pour_prune = Some(prune_record());
    let wanted = serde_json::to_value(prune_record()).unwrap();
    for listing in [Listing::Every, Listing::Best] {
        let shown = search_json(
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            listing,
        );
        assert_eq!(shown["pour_prune"], wanted, "{listing:?}");
    }
    for index in [0, 1] {
        let folder = search.folder.join(format!("judge/run-{index}-pruned/r0"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("board.kicad_pcb"), "(kicad_pcb)").unwrap();
    }
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    let record_of = |index: usize, shape: Shape| -> Value {
        let text = std::fs::read_to_string(
            search
                .folder
                .join(run_folder_name(index, shape, 1))
                .join("run.json"),
        )
        .unwrap();
        serde_json::from_str(&text).unwrap()
    };
    assert_eq!(record_of(0, Shape::AsExported)["pour_prune"], wanted);
    assert!(record_of(1, Shape::Omitted).get("pour_prune").is_none());
    // Row ZR, ZR6 (S10): the delivery's record sits beside it, the winner's only.
    let mut delivered = finished_search();
    delivered.outcome.reference_stitch = Some(crate::pour_stitch::DeliveryRecord {
        outcome: "rejected",
        reason: Some("ranked behind".to_string()),
        vias: 2,
        refused_by: vec!["rank".to_string()],
        seconds: 1.5,
    });
    reduce_run_folders(&delivered.folder, &delivered.outcome).unwrap();
    let delivery_of = |index: usize, shape: Shape| -> Value {
        let text = std::fs::read_to_string(
            delivered
                .folder
                .join(run_folder_name(index, shape, 1))
                .join("run.json"),
        )
        .unwrap();
        serde_json::from_str(&text).unwrap()
    };
    assert_eq!(
        delivery_of(0, Shape::AsExported)["reference_stitch"]["refused_by"],
        json!(["rank"])
    );
    assert!(delivery_of(1, Shape::Omitted)
        .get("reference_stitch")
        .is_none());
    assert!(search
        .folder
        .join("judge/run-0-pruned/r0/board.kicad_pcb")
        .is_file());
    assert!(!search.folder.join("judge/run-1-pruned").exists());

    // The prune off: no key in either listing or in any run's record.
    let search = finished_search();
    assert!(search.outcome.pour_prune.is_none());
    for listing in [Listing::Every, Listing::Best] {
        let shown = search_json(
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            listing,
        );
        assert!(shown.get("pour_prune").is_none(), "{listing:?}");
    }
    reduce_run_folders(&search.folder, &search.outcome).unwrap();
    for (index, shape) in [(0, Shape::AsExported), (1, Shape::Omitted)] {
        let text = std::fs::read_to_string(
            search
                .folder
                .join(run_folder_name(index, shape, 1))
                .join("run.json"),
        )
        .unwrap();
        assert!(!text.contains("pour_prune"), "run {index}");
    }
}

/// P12: the placement tools' routing calls never prune. Control: the constant set to
/// `Winner`.
#[test]
fn the_placement_tools_routing_calls_do_not_prune() {
    assert_eq!(crate::place_route::CANDIDATE_PRUNE, PourPrune::Off);
}

// ─── Row ZR, ZR5 part 2: the setting and the two keys ────────────────────────

/// `finished_search` with keys on which the two keys disagree: today's key puts run 0
/// first, the pour key run 1. `mode` is the key that ranked, and the winner is its
/// choice.
fn split_search(mode: RankMode) -> Search {
    let mut search = finished_search();
    let mut today = [0; 13];
    today[7] = 50;
    let mut later = today;
    later[7] = 55;
    search.outcome.keys = vec![Some(today), Some(later), None];
    // The plane-loss step at 8, the signal step at 10 (PK19).
    let mut cut = [0; 17];
    cut[8] = 10;
    cut[10] = 50;
    let mut whole = [0; 17];
    whole[10] = 55;
    search.outcome.pour_keys = vec![Some(cut), Some(whole), None];
    search.outcome.rank = mode;
    search.outcome.winner = Some(match mode {
        RankMode::Routing => 0,
        RankMode::Pours => 1,
    });
    search
}

fn listed_indexes(search: &Search) -> Vec<u64> {
    search_json(
        &plan(),
        &[Shape::AsExported, Shape::Omitted],
        &search.outcome,
        Listing::Best,
    )["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["index"].as_u64().unwrap())
        .collect()
}

/// PK12: the result's listing sorts the judged runs by the key that ranked. Control:
/// the listing left on `keys` under `pours`.
#[test]
fn the_listing_sorts_by_the_key_that_ranked() {
    assert_eq!(
        listed_indexes(&split_search(RankMode::Routing)),
        vec![0, 1, 2]
    );
    assert_eq!(
        listed_indexes(&split_search(RankMode::Pours)),
        vec![1, 0, 2]
    );
}

/// PK10: `run.json` of every run and the winner have both keys whatever the mode.
/// Control: `pour_key` written only under `pours`.
#[test]
fn both_keys_are_written_whatever_the_mode() {
    for mode in [RankMode::Routing, RankMode::Pours] {
        let search = split_search(mode);
        reduce_run_folders(&search.folder, &search.outcome).unwrap();
        for (position, record) in search.outcome.runs.iter().enumerate() {
            let run = search
                .folder
                .join(run_folder_name(record.index, record.shape, record.seed));
            let body: Value =
                serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap())
                    .unwrap();
            assert_eq!(
                body["key"],
                json!(search.outcome.keys[position]),
                "{mode:?} {position}"
            );
            assert_eq!(
                body["pour_key"],
                json!(search.outcome.pour_keys[position]),
                "{mode:?} {position}"
            );
            assert!(body.get("pour_key").is_some(), "{mode:?} {position}");
        }
        let winner = winner_json(&search.outcome).unwrap();
        let at = search.outcome.winner.unwrap();
        assert_eq!(winner["key"], json!(search.outcome.keys[at]), "{mode:?}");
        assert_eq!(
            winner["pour_key"],
            json!(search.outcome.pour_keys[at]),
            "{mode:?}"
        );
    }
}

/// PK10: `search.rank` of the result and of `search.json` says which key ranked, where
/// the mode came from, and which run the other key puts first. Controls: released runs
/// left out of `other_winner`; the other mode's keys read from the ranking key.
#[test]
fn the_result_says_which_key_ranked_and_what_the_other_key_chose() {
    let kicad = route_judge::PrivateConfig {
        home: PathBuf::from("/x/kicad-config"),
        skipped_links: Vec::new(),
    };
    for (mode, source, winner, other) in [
        (RankMode::Routing, RankSource::UserConfig, 0, 1),
        (RankMode::Pours, RankSource::Default, 1, 0),
    ] {
        let search = split_search(mode);
        let dsn = search.root.join("board.dsn");
        std::fs::write(&dsn, "(pcb board)").unwrap();
        let call = Call {
            dsn,
            ses_output: search.root.join("out.ses"),
            folder: search.folder.clone(),
            effort: (Effort::M, EffortSource::Default),
            fallback: WidthFallback::Floor,
            rank: (mode, source),
            stitch: ReferenceStitch::Off,
        };
        let result = conclude(
            &json!({}),
            &call,
            &candidate(),
            &plan(),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            &kicad,
            &PairsPlan::default(),
            &LengthPlan::default(),
        )
        .unwrap();
        assert!(!result.is_error, "{mode:?}");
        let expected = json!({
            "ranked_by": mode.name(),
            "source": source,
            "other_key": mode.other().name(),
            "other_winner": other,
            "same_winner": false,
        });
        assert_eq!(body(&result)["search"]["winner"]["index"], winner);
        assert_eq!(body(&result)["search"]["rank"], expected, "{mode:?}");
        let every: Value = serde_json::from_str(
            &std::fs::read_to_string(call.folder.join("search.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(every["rank"], expected, "{mode:?}");
    }
}

// ─── The setting is read on every call (PK9) ─────────────────────────────────

#[test]
fn the_rank_key_comes_from_the_user_config_whatever_else_it_holds() {
    let read = |text: Option<&str>| {
        let (_dir, path) = config_file(text);
        call_rank_at(RankChoice::UserConfig, &path)
    };
    assert_eq!(read(None).unwrap(), (RankMode::Pours, RankSource::Default));
    assert_eq!(
        read(Some(r#"{"routing": {"effort": "h"}}"#)).unwrap(),
        (RankMode::Pours, RankSource::Default)
    );
    assert_eq!(
        read(Some(r#"{"routing": {"rank_key": null}}"#)).unwrap(),
        (RankMode::Pours, RankSource::Default)
    );
    assert_eq!(
        read(Some(r#"{"routing": {"rank_key": "pours"}}"#)).unwrap(),
        (RankMode::Pours, RankSource::UserConfig)
    );
    assert_eq!(
        read(Some(
            r#"{"routing": {"effort": "h", "fastroute_path": "/opt/fastroute", "rank_key": "pours"}}"#
        ))
        .unwrap(),
        (RankMode::Pours, RankSource::UserConfig)
    );
    assert_eq!(
        read(Some(r#"{"routing": {"rank_key": "routing"}}"#)).unwrap(),
        (RankMode::Routing, RankSource::UserConfig)
    );
    // The effort and path readers read what they read.
    let (_dir, path) = config_file(Some(
        r#"{"routing": {"effort": "h", "fastroute_path": "/opt/fastroute", "rank_key": "pours"}}"#,
    ));
    assert_eq!(
        routing_config_at(&path).unwrap(),
        (Some(json!("h")), Some(PathBuf::from("/opt/fastroute")))
    );
}

/// A setting that is there and cannot be read, or a config that cannot be used, refuses
/// the call: `invalid_configuration`, naming the value and both names. Control: a silent
/// fall to the default.
#[test]
fn a_rank_key_that_names_no_mode_or_a_broken_config_refuses_the_call() {
    for text in [
        r#"{"routing": {"rank_key": "pour"}}"#,
        r#"{"routing": {"rank_key": 3}}"#,
        r#"{"routing": {"rank_key": ""}}"#,
    ] {
        let (_dir, path) = config_file(Some(text));
        let refused = call_rank_at(RankChoice::UserConfig, &path).expect_err(text);
        assert_eq!(kind(&refused), "invalid_configuration", "{text}");
        let said = message(&refused);
        for word in ["routing.rank_key", "routing or pours"] {
            assert!(said.contains(word), "{text}: {said}");
        }
        // The refusal names the file that was read.
        assert_eq!(
            body(&refused)["error"]["path"],
            json!(path.display().to_string()),
            "{text}"
        );
    }
    for text in ["{not json", r#"{"routing": "fast"}"#] {
        let (_dir, path) = config_file(Some(text));
        let refused = call_rank_at(RankChoice::UserConfig, &path).expect_err(text);
        assert_eq!(kind(&refused), "invalid_configuration", "{text}");
        assert!(message(&refused).contains("routed nothing"), "{text}");
        assert_eq!(
            body(&refused)["error"]["path"],
            json!(path.display().to_string()),
            "{text}"
        );
    }
}

/// The rank read refuses only what keeps it from reading `routing.rank_key`: a bad
/// value of another key refuses only the calls that read that key. A call that passes
/// both `effort` and `fastroute_path` reads neither, and is not refused for them.
/// Control: the rank read judging `routing.fastroute_path` too.
#[test]
fn a_bad_value_of_another_key_does_not_refuse_the_rank_read() {
    for (text, mode, source) in [
        (
            r#"{"routing": {"fastroute_path": 7}}"#,
            RankMode::Pours,
            RankSource::Default,
        ),
        (
            r#"{"routing": {"effort": "ludicrous", "fastroute_path": "", "rank_key": "pours"}}"#,
            RankMode::Pours,
            RankSource::UserConfig,
        ),
    ] {
        let (_dir, path) = config_file(Some(text));
        assert_eq!(
            call_rank_at(RankChoice::UserConfig, &path).unwrap(),
            (mode, source),
            "{text}"
        );
        let paths = Paths::new();
        let mut args = paths.args();
        args["effort"] = json!("m");
        args["fastroute_path"] = json!("/x/fastroute");
        let call = prepare_ranked_call(&args, RankChoice::UserConfig, &path)
            .unwrap()
            .expect("not refused for a key the call does not read");
        assert_eq!(call.rank, (mode, source), "{text}");
        // The readers of those keys still refuse them.
        assert!(routing_config_at(&path).is_err(), "{text}");
    }
}

/// The call carries the mode it was given (`route_with_fastroute` goes through
/// `prepare_ranked_call`): `pours` in the config is the call's mode; a fixed mode reads
/// nothing. Control: the mode not set on the call.
#[test]
fn a_ranked_call_carries_its_mode() {
    let (_dir, pours) = config_file(Some(r#"{"routing": {"rank_key": "pours"}}"#));
    let (_dir2, broken) = config_file(Some("{not json"));
    for (choice, path, expected) in [
        (
            RankChoice::UserConfig,
            &pours,
            (RankMode::Pours, RankSource::UserConfig),
        ),
        (
            RankChoice::Fixed(RankMode::Routing),
            &pours,
            (RankMode::Routing, RankSource::Fixed),
        ),
        (
            RankChoice::Fixed(RankMode::Pours),
            &broken,
            (RankMode::Pours, RankSource::Fixed),
        ),
    ] {
        let paths = Paths::new();
        let call = prepare_ranked_call(&paths.args(), choice, path)
            .unwrap()
            .expect("good arguments");
        assert_eq!(call.rank, expected, "{choice:?}");
    }
    // A refused mode makes no search folder.
    let paths = Paths::new();
    let refused = prepare_ranked_call(&paths.args(), RankChoice::UserConfig, &broken)
        .unwrap()
        .err()
        .expect("refused");
    assert_eq!(kind(&refused), "invalid_configuration");
    paths.assert_untouched();
}

/// PK13: a fixed mode reads nothing, so even a config that cannot be used does not
/// refuse it; the placement tools' constant is today's key, fixed. Control: the
/// constant set to `UserConfig`.
#[test]
fn a_fixed_mode_reads_no_config_and_placement_fixes_todays_key() {
    let (_dir, broken) = config_file(Some("{not json"));
    let (_dir2, pours) = config_file(Some(r#"{"routing": {"rank_key": "pours"}}"#));
    for path in [&broken, &pours] {
        assert_eq!(
            call_rank_at(crate::place_route::CANDIDATE_RANK, path).unwrap(),
            (RankMode::Routing, RankSource::Fixed)
        );
        assert_eq!(
            call_rank_at(RankChoice::Fixed(RankMode::Pours), path).unwrap(),
            (RankMode::Pours, RankSource::Fixed)
        );
    }
    assert_eq!(
        crate::place_route::CANDIDATE_RANK,
        RankChoice::Fixed(RankMode::Routing)
    );
}

/// PK11: the engine's input does not depend on the mode. The same call, once under each
/// mode, through its real path (`route_located`) with a fastroute that fails every pass:
/// both write the same `uncounted.txt` (the pour net), and the no-winner result's
/// `search.rank` names the call's mode. Controls: the uncounted file emptied under
/// `pours`; the call's mode not given to the judge context (the search then ranks by
/// another mode than the report names, which a debug assertion stops).
#[cfg(unix)]
#[tokio::test]
async fn the_engine_gets_the_same_uncounted_file_under_both_modes() {
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::PermissionsExt;
    let mut written = Vec::new();
    for mode in [RankMode::Routing, RankMode::Pours] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let board_text = "(kicad_pcb (version 20260206))\n";
        let board = root.join("b.kicad_pcb");
        std::fs::write(&board, board_text).unwrap();
        let dsn = root.join("board.dsn");
        std::fs::write(
            &dsn,
            "(pcb board.kicad_pcb\n  (resolution um 10)\n  (unit um)\n  (structure\n    \
             (layer F.Cu\n      (type signal)\n    )\n    (boundary\n      \
             (path pcb 0 0 0 100 0 100 100 0 100)\n    )\n    (plane GND\n      \
             (polygon F.Cu 0 1 1 9 1 9 9 1 9)\n    )\n    (via konnect_via_0001)\n    \
             (rule\n      (width 200)\n      (clearance 200)\n    )\n  )\n  (placement\n    \
             (component img_C1\n      (place C1 1000 -1000 front 90)\n      \
             (place C2 2000 -1000 front 90)\n    )\n  )\n  (library\n    \
             (image img_C1\n      (pin pad_1 1 0 0)\n    )\n  )\n  (network\n    \
             (net GND\n      (pins C1-1 C2-1)\n    )\n  )\n  (wiring\n  )\n)\n",
        )
        .unwrap();
        std::fs::write(
            root.join("board.dsn.konnect.json"),
            json!({
                "schema_version": 1,
                "board_path": board.display().to_string(),
                "source_sha256": format!("{:x}", Sha256::digest(board_text.as_bytes())),
                "pours": [{ "net": "GND", "layer": "F.Cu" }],
                "nets": [{ "name": "GND" }, { "name": "SIG" }],
            })
            .to_string(),
        )
        .unwrap();
        let executable = |name: &str, text: &str| {
            let path = root.join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let cli = executable("kicad-cli", "#!/bin/sh\nexit 0\n");
        let fastroute = executable("fastroute", "#!/bin/sh\nexit 3\n");
        let ctx = Arc::new(ToolContext::new(
            ServerConfig {
                kicad_cli: cli.display().to_string(),
                ..ServerConfig::default()
            },
            Arc::new(ToolRouter::new()),
        ));
        let args = json!({
            "dsn_path": dsn,
            "ses_output_path": root.join("out.ses"),
            "effort": "fast",
        });
        let mut call = prepare_call(&args).unwrap().expect("good arguments");
        call.rank = (mode, RankSource::Fixed);
        let binary = Binary {
            path: fastroute,
            sha256: "00".repeat(32),
            version: "fastroute test".to_string(),
            source: "argument",
        };
        let result = route_located(&args, ctx, call, Located::Found(binary), PourPrune::Off)
            .await
            .unwrap();
        assert!(result.is_error, "every pass fails: {mode:?}");
        assert_eq!(
            body(&result)["search"]["rank"]["ranked_by"],
            json!(mode.name()),
            "{}",
            message(&result)
        );
        let kept = root.join("out.search.failed-1");
        let uncounted = std::fs::read_to_string(kept.join("uncounted.txt"))
            .unwrap_or_else(|error| panic!("{mode:?}: {error}: {}", message(&result)));
        assert!(uncounted.contains("GND"), "{mode:?}: {uncounted}");
        written.push(uncounted);
    }
    assert_eq!(written[0], written[1]);
}

/// Row ZR, ZR6 (S10): the steps for reference vias a session lacks: the read-only
/// planner on their nets at the judge's radius, the adoption, the DRC.
#[test]
fn the_steps_for_missing_reference_vias_plan_adopt_and_check() {
    let board = Path::new("/boards/b.kicad_pcb");
    let steps = reference_steps(board, &["GND".to_string()], 2);
    let tools: Vec<&str> = steps
        .iter()
        .map(|step| step["tool"].as_str().unwrap())
        .collect();
    assert_eq!(
        tools,
        vec!["plan_route_refinement", "route_batch", "run_drc"]
    );
    assert_eq!(steps[0]["arguments"]["kinds"], json!(["stitching"]));
    assert_eq!(steps[0]["arguments"]["nets"], json!(["GND"]));
    assert_eq!(steps[0]["arguments"]["search_radius_mm"], json!(3.0));
    assert!(steps[0]["why"]
        .as_str()
        .unwrap()
        .contains("2 ground via(s)"));
    assert_eq!(steps[2]["arguments"]["refill_zones"], json!(true));
    let note = judged_reference_note(1, 2);
    assert!(
        note.contains("2 ground via(s)") && note.contains("1 stitching via(s)"),
        "{note}"
    );
    assert!(!judged_reference_note(0, 2).contains("stitching via(s)"));
}

// ─── The result's summary ─────────────────────────────────────────────────────

/// A call with no group says in `summary` and `completion.not_checked` that lengths
/// were not checked, while `status` is the judge's `complete`; with a group it says
/// they were.
#[test]
fn the_summary_says_when_lengths_were_not_checked() {
    let search = checked_search(0.0);
    let result = result_with(&search, &LengthPlan::default());
    assert_eq!(result["status"], "complete");
    assert_eq!(result["summary"]["lengths"]["checked"], false, "{result:#}");
    assert_eq!(result["completion"]["not_checked"], json!(["lengths"]));
    // Row LT's own field stays absent without a group.
    assert!(result.get("length_matching").is_none());

    let checked = result_with(&search, &length_plan());
    assert_eq!(checked["summary"]["lengths"]["checked"], true);
    assert!(checked["completion"].get("not_checked").is_none());
    let line = checked["summary"]["lengths"]["line"].as_str().unwrap();
    assert!(line.contains("inside its window"), "{line}");
    let missed = result_with(&checked_search(0.3), &length_plan());
    assert!(missed["summary"]["lengths"]["line"]
        .as_str()
        .unwrap()
        .contains("outside its window"));
}

/// The likely pairs come from the board the DSN's manifest names, without the
/// intent's own pairs.
#[test]
fn the_summary_reads_likely_pairs_from_the_exported_board() {
    let search = checked_search(0.0);
    let board = search.root.join("real.kicad_pcb");
    std::fs::write(
        &board,
        r#"(kicad_pcb (net 0 "") (net 1 "/CAN_H") (net 2 "/CAN_L") (net 3 "/TX+") (net 4 "/TX-"))"#,
    )
    .unwrap();
    std::fs::write(
        search.root.join("board.dsn.konnect.json"),
        json!({ "board_path": board }).to_string(),
    )
    .unwrap();
    let result = result_with(&search, &LengthPlan::default());
    let likely = result["summary"]["lengths"]["likely_pairs"]
        .as_array()
        .unwrap();
    let names: Vec<&str> = likely
        .iter()
        .map(|pair| pair["positive"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["/CAN_H", "/TX+"], "{likely:?}");

    // A declared pair is left out.
    let declared = PairsPlan {
        unresolved: vec![UnresolvedPair {
            positive: "/TX+".to_string(),
            negative: "/TX-".to_string(),
            reason: "not in the DSN".to_string(),
        }],
        ..PairsPlan::default()
    };
    assert_eq!(
        summary_json(
            &search.root.join("board.dsn"),
            &[Shape::AsExported, Shape::Omitted],
            &search.outcome,
            &declared,
            &LengthPlan::default(),
            Some(true),
        )["lengths"]["likely_pairs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Without a manifest there is nothing to read, and no list.
    std::fs::remove_file(search.root.join("board.dsn.konnect.json")).unwrap();
    let result = result_with(&search, &LengthPlan::default());
    assert!(result["summary"]["lengths"].get("likely_pairs").is_none());
}

/// Both pour shapes tried: the counts per shape and the winner's way. One shape:
/// no pour was given to the router.
#[test]
fn the_summary_says_how_the_pours_were_given_to_the_router() {
    let mut search = finished_search();
    // Run 1 (omitted) fails a gate, so the counts tell the shapes apart.
    search.outcome.runs[1].judged.as_mut().unwrap().gates.g2 = vec!["clearance".to_string()];
    let both = pours_summary(&[Shape::AsExported, Shape::Omitted], &search.outcome, false);
    assert_eq!(both["tried"], true);
    assert_eq!(both["winner_shape"], "as_exported");
    assert_eq!(
        both["shapes"],
        json!([
            { "shape": "as_exported", "launched": 2, "judged": 1, "all_gates_pass": 1 },
            { "shape": "omitted", "launched": 1, "judged": 1, "all_gates_pass": 0 },
        ])
    );
    let line = both["line"].as_str().unwrap();
    assert!(line.starts_with("Pours: tried two ways."), "{line}");
    assert!(line.contains("as planes"), "{line}");

    // The omitted run wins: the line says the router never saw the pours.
    search.outcome.winner = Some(1);
    let omitted = pours_summary(&[Shape::AsExported, Shape::Omitted], &search.outcome, false);
    assert_eq!(omitted["winner_shape"], "omitted");
    assert!(omitted["line"]
        .as_str()
        .unwrap()
        .contains("The router never saw them"));

    // A DSN without a plane: nothing tried, and the step that adds pours.
    let none = pours_summary(&[Shape::AsExported], &search.outcome, false);
    assert_eq!(none["tried"], false);
    let line = none["line"].as_str().unwrap();
    assert!(
        line.starts_with("Pours: none given to the router."),
        "{line}"
    );
    assert!(line.contains("plan_pours") && line.contains("before export_specctra_dsn"));

    // No winner: said, and the result without a winner carries the summary too.
    search.outcome.winner = None;
    assert!(
        pours_summary(&[Shape::AsExported, Shape::Omitted], &search.outcome, false)["line"]
            .as_str()
            .unwrap()
            .ends_with("No run won.")
    );
    let failed = result_with(&search, &LengthPlan::default());
    assert_eq!(failed["success"], false);
    assert_eq!(failed["summary"]["pours"]["tried"], true);
    assert_eq!(failed["summary"]["lengths"]["checked"], false);
}

/// Pours the export left out: one shape, and the line says the board has them and
/// what fills them, never to add them again. A winner on the omitted shape gets the
/// same refill sentence; a winner that was not judged is no winner.
#[test]
fn the_pour_summary_tells_pours_left_out_at_export_from_no_pours() {
    let mut search = finished_search();
    let omitted = pours_summary(&[Shape::AsExported], &search.outcome, true);
    assert_eq!(omitted["tried"], false);
    assert_eq!(omitted["omitted_at_export"], true);
    let line = omitted["line"].as_str().unwrap();
    assert!(line.starts_with("Pours: left out at the export"), "{line}");
    assert!(
        line.contains("refill_zones") && !line.contains("add_zone"),
        "{line}"
    );
    // The negative control: the same search without the manifest's flag.
    let none = pours_summary(&[Shape::AsExported], &search.outcome, false);
    assert!(none["line"].as_str().unwrap().contains("add_zone"));
    // Without a winner there is no `completion.next_steps` to point at.
    let mut lost = finished_search();
    lost.outcome.winner = None;
    let line = pours_summary(&[Shape::AsExported], &lost.outcome, true)["line"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        line.contains("Once a routed session is imported") && !line.contains("next_steps"),
        "{line}"
    );

    // The omitted shape wins: the refill sentence; the planes win: none.
    search.outcome.winner = Some(1);
    let won = pours_summary(&[Shape::AsExported, Shape::Omitted], &search.outcome, false);
    assert!(won["line"].as_str().unwrap().contains("does not fill them"));
    search.outcome.winner = Some(0);
    let planes = pours_summary(&[Shape::AsExported, Shape::Omitted], &search.outcome, false);
    assert!(!planes["line"]
        .as_str()
        .unwrap()
        .contains("does not fill them"));

    // A winner index on a run that was not judged (run 2 failed to route).
    search.outcome.winner = Some(2);
    let unjudged = pours_summary(&[Shape::AsExported, Shape::Omitted], &search.outcome, false);
    assert!(unjudged["winner_shape"].is_null());
    assert!(unjudged["line"].as_str().unwrap().ends_with("No run won."));
}

/// The manifest's `pours_omitted` reaches the summary.
#[test]
fn the_summary_reads_the_export_flag_from_the_manifest() {
    let search = finished_search();
    std::fs::write(
        search.root.join("board.dsn.konnect.json"),
        json!({ "supported_profile": { "pours_omitted": true, "zone_plane_count": 2 } })
            .to_string(),
    )
    .unwrap();
    let read = || {
        summary_json(
            &search.root.join("board.dsn"),
            &[Shape::AsExported],
            &search.outcome,
            &PairsPlan::default(),
            &LengthPlan::default(),
            Some(true),
        )
    };
    assert_eq!(read()["pours"]["omitted_at_export"], true);
    // A board with no pour, exported with pours: omit, has the flag too: no pour
    // was left out.
    std::fs::write(
        search.root.join("board.dsn.konnect.json"),
        json!({ "supported_profile": { "pours_omitted": true, "zone_plane_count": 0 } })
            .to_string(),
    )
    .unwrap();
    assert_eq!(read()["pours"]["omitted_at_export"], false);
    std::fs::remove_file(search.root.join("board.dsn.konnect.json")).unwrap();
    let body = summary_json(
        &search.root.join("board.dsn"),
        &[Shape::AsExported],
        &search.outcome,
        &PairsPlan::default(),
        &LengthPlan::default(),
        Some(true),
    );
    assert_eq!(body["pours"]["omitted_at_export"], false);
}

/// An intent pair named without its sheet path, resolved to `/CAN_H` and `/CAN_L`,
/// is not suggested again, and neither is one the DSN names that way.
#[test]
fn a_declared_pair_on_a_sub_sheet_is_not_suggested_again() {
    let search = finished_search();
    let board = search.root.join("real.kicad_pcb");
    std::fs::write(
        &board,
        r#"(kicad_pcb (net 0 "") (net 1 "/can/CAN_H") (net 2 "/can/CAN_L") (net 3 "/TX+") (net 4 "/TX-"))"#,
    )
    .unwrap();
    let manifest = json!({ "board_path": board });
    let by_name = PairsPlan {
        unresolved: vec![UnresolvedPair {
            positive: "CAN_H".to_string(),
            negative: "CAN_L".to_string(),
            reason: "r".to_string(),
        }],
        ..PairsPlan::default()
    };
    let names = |pairs: &PairsPlan| -> Vec<String> {
        board_likely_pairs(Some(&manifest), pairs)
            .into_iter()
            .map(|pair| pair.positive)
            .collect()
    };
    assert_eq!(names(&by_name), ["/TX+"]);
    let by_dsn = PairsPlan {
        resolved: vec![ResolvedPair {
            positive: "X".to_string(),
            negative: "Y".to_string(),
            dsn_positive: "/can/CAN_H".to_string(),
            dsn_negative: "/can/CAN_L".to_string(),
            gap_mm: None,
            max_skew_mm: None,
        }],
        ..PairsPlan::default()
    };
    assert_eq!(names(&by_dsn), ["/TX+"]);
    // The negative control: no declared pair, both are suggested.
    assert_eq!(names(&PairsPlan::default()), ["/TX+", "/can/CAN_H"]);
}
