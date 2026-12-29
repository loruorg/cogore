#[path = "../../../fixtures/support/path_current.rs"]
mod current_fixture;
use super::PathHost;
use serde_json::{Value, json};
use std::path::PathBuf;

struct Fixture {
    authority: String,
    manifest: Vec<u8>,
    index: String,
    payload: Vec<u8>,
    proof: Value,
}
impl Fixture {
    fn load(kind: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(kind);
        let fixture = current_fixture::current_fixture(&root);
        let manifest = fixture.manifest;
        let mut proof = fixture.proof;
        proof["manifest"]["sha256"] = json!(cogore_content::sha256(&manifest));
        let parsed: Value = serde_json::from_slice(&manifest).unwrap();
        let resource: Value =
            serde_json::from_slice(&fixture.files[parsed["path"]["path"].as_str().unwrap()])
                .unwrap();
        let mut rows = vec![&parsed["path"], &parsed["core"]];
        for key in ["physics", "partsExtension", "partMap", "boardPolicies"] {
            rows.push(&resource[key]);
        }
        for key in ["coreJs", "coreWasm", "labsJs", "labsWasm"] {
            rows.push(&proof["modules"][key]);
        }
        let mut payload = Vec::new();
        let mut index = Vec::new();
        for row in rows {
            let name = row["path"].as_str().unwrap();
            let bytes = &fixture.files[name];
            index.push(json!({"path":name,"start":payload.len(),"bytes":bytes.len()}));
            payload.extend_from_slice(bytes);
        }
        // Native facade output is independent of the wrapper forwarding and
        // failure paths under test. Physics stays checked against the old files.
        let deployment = cogore_sim::labs::path::PathDeployment::from_build(
            cogore_content::path::PhysicsHash::new(cogore_content::sha256(&manifest)).unwrap(),
            serde_json::from_value(proof["modules"].clone()).unwrap(),
        )
        .unwrap();
        let pack = deployment
            .load(&manifest, |asset, limit| {
                let bytes = &fixture.files[&asset.path];
                assert!(bytes.len() <= limit);
                Ok(bytes.clone())
            })
            .unwrap();
        let mut session = pack.session(proof["levelId"].as_str().unwrap(), 1).unwrap();
        let request = proof["request"].as_str().unwrap().to_owned();
        let set = proof["pathSetId"].as_str().unwrap().to_owned();
        for (key, detail) in [
            ("full", cogore_sim::labs::path::PathRunDetail::Full),
            ("summary", cogore_sim::labs::path::PathRunDetail::Summary),
        ] {
            let current =
                String::from_utf8(session.run(request.as_bytes(), detail).unwrap()).unwrap();
            assert_eq!(
                current_fixture::semantic_reply(&current),
                current_fixture::semantic_reply(proof[key].as_str().unwrap())
            );
            proof[key] = json!(current);
        }
        let opened = String::from_utf8(session.open(request.as_bytes(), &set).unwrap()).unwrap();
        assert_eq!(
            current_fixture::semantic_reply(&opened),
            current_fixture::semantic_reply(proof["open"].as_str().unwrap())
        );
        proof["open"] = json!(opened);
        for step in proof["steps"].as_array_mut().unwrap() {
            let current = String::from_utf8(
                session
                    .command(br#"{"kind":"step","session":"p1_1","maxEvents":1}"#)
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(
                current_fixture::semantic_reply(&current),
                current_fixture::semantic_reply(step.as_str().unwrap())
            );
            *step = json!(current);
        }
        Self {
            authority:
                json!({"manifestSha256":proof["manifest"]["sha256"],"modules":proof["modules"]})
                    .to_string(),
            manifest,
            index: json!({"schema":1,"assets":index}).to_string(),
            payload,
            proof,
        }
    }
    fn host(&self) -> PathHost {
        PathHost::new(
            &self.authority,
            &self.manifest,
            &self.index,
            &self.payload,
            1,
        )
        .unwrap()
    }
    fn level(&self) -> &str {
        self.proof["levelId"].as_str().unwrap()
    }
    fn request(&self) -> &str {
        self.proof["request"].as_str().unwrap()
    }
    fn set(&self) -> &str {
        self.proof["pathSetId"].as_str().unwrap()
    }
    fn open(&self, host: &mut PathHost) {
        assert_eq!(
            host.open(self.level(), self.request(), self.set()).unwrap(),
            self.proof["open"].as_str().unwrap()
        );
    }
    fn next(&self, host: &mut PathHost) {
        assert_eq!(
            host.command(r#"{"kind":"step","session":"p1_1","maxEvents":1}"#)
                .unwrap(),
            self.proof["steps"][0].as_str().unwrap()
        );
    }
}

#[test]
fn wrong_level_open_and_run_preserve_the_next_exact_reply() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        assert!(host.open("foreign-level", f.request(), f.set()).is_err());
        for detail in ["full", "summary"] {
            assert!(host.run("foreign-level", f.request(), detail).is_err());
            assert_eq!(
                host.run(f.level(), f.request(), detail).unwrap(),
                f.proof[detail].as_str().unwrap()
            );
        }
        f.next(&mut host);
    }
}

#[test]
fn repeated_selection_preserves_the_existing_level_and_pending_run() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        assert!(host.select_level(f.level()).is_err());
        assert!(host.select_level("foreign-level").is_err());
        f.next(&mut host);
    }
}

#[test]
fn invalid_first_selection_allows_later_valid_selection_and_exact_reply() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        for level in ["", "foreign-level", "../private-path"] {
            assert!(host.select_level(level).is_err());
        }
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        f.next(&mut host);
    }
}

#[test]
fn commands_before_selection_fail_then_the_valid_selected_run_recovers() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        assert!(host.open(f.level(), f.request(), f.set()).is_err());
        assert!(host.run(f.level(), f.request(), "full").is_err());
        assert!(host.run(f.level(), f.request(), "summary").is_err());
        for raw in [
            r#"{"kind":"step","session":"p1_1","maxEvents":1}"#,
            r#"{"kind":"scrub","session":"p1_1","cursor":0}"#,
            r#"{"kind":"close","session":"p1_1"}"#,
        ] {
            assert!(host.command(raw).is_err());
        }
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        f.next(&mut host);
    }
}

#[test]
fn bootstrap_rejects_unbound_bytes_and_ranges_then_accepts_fixed_assets() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let attempt = |authority: &str, index: &str, payload: &[u8], generation| {
            PathHost::new(authority, &f.manifest, index, payload, generation)
        };
        assert!(attempt(&f.authority, &f.index, &f.payload, 0).is_err());
        let mut authority: Value = serde_json::from_str(&f.authority).unwrap();
        authority["manifestSha256"] = json!("0".repeat(64));
        assert!(attempt(&authority.to_string(), &f.index, &f.payload, 1).is_err());
        for edit in 0..5 {
            let mut index: Value = serde_json::from_str(&f.index).unwrap();
            match edit {
                0 => {
                    index["assets"].as_array_mut().unwrap().pop();
                }
                1 => index["assets"][1]["start"] = json!(0),
                2 => index["assets"][1]["path"] = index["assets"][0]["path"].clone(),
                3 => index["assets"][0]["bytes"] = json!(0),
                4 => index["assets"][0]["start"] = json!(1),
                _ => unreachable!(),
            }
            assert!(attempt(&f.authority, &index.to_string(), &f.payload, 1).is_err());
        }
        let mut changed = f.payload.clone();
        changed[0] ^= 1;
        assert!(attempt(&f.authority, &f.index, &changed, 1).is_err());
        let mut extra = f.payload.clone();
        extra.push(0);
        assert!(attempt(&f.authority, &f.index, &extra, 1).is_err());
        let mut host = f.host();
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
    }
}

#[test]
fn bounded_utf8_sink_matches_fixed_full_and_summary_and_failure_keeps_the_next_event() {
    use std::io;
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        for detail in ["full", "summary"] {
            let mut retained = String::new();
            let mut writer = crate::chunks::Utf8Chunks::new(|chunk: &str| {
                retained.push_str(chunk);
                Ok(())
            })
            .unwrap();
            host.write_run(f.level(), f.request(), detail, &mut writer)
                .unwrap();
            writer.finish().unwrap();
            assert_eq!(retained, f.proof[detail].as_str().unwrap());
            let mut writer = crate::chunks::Utf8Chunks::new(|_: &str| {
                Err(io::Error::other("Injected output failure."))
            })
            .unwrap();
            let result = host.write_run(f.level(), f.request(), detail, &mut writer);
            assert!(result.is_err() || writer.finish().is_err());
            let mut foreign = Vec::new();
            assert!(
                host.write_run("foreign-level", f.request(), detail, &mut foreign)
                    .is_err()
            );
            assert!(foreign.is_empty());
            assert_eq!(retained, f.proof[detail].as_str().unwrap());
        }
        f.next(&mut host);
    }
}

#[test]
fn grade_rejects_before_selection_and_keeps_the_live_command_after_bad_answers() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        assert!(host.grade(f.level(), f.request(), "null").is_err());
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        for answer in [
            "{",
            "{\"kind\":\"choose\",\"option\":\"a\",\"level\":{}}",
            "null",
        ] {
            // These old fixed headers deliberately have no valid grade contract.
            assert!(host.grade(f.level(), f.request(), answer).is_err());
        }
        assert!(host.grade("foreign-level", f.request(), "null").is_err());
        assert!(
            host.grade(f.level(), f.request(), &" ".repeat(2 * 1024 * 1024 + 1))
                .is_err()
        );
        f.next(&mut host);
    }
}

#[test]
fn grade_execution_stream_is_exact_and_failure_preserves_the_live_session() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let request = format!("{{\"request\":{},\"choice\":null}}", f.request());
        let mut host = f.host();
        assert!(
            host.write_run_for_grade(f.level(), &request, &mut Vec::new())
                .is_err()
        );
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        let mut retained = Vec::new();
        host.write_run_for_grade(f.level(), &request, &mut retained)
            .unwrap();
        assert_eq!(retained, f.proof["summary"].as_str().unwrap().as_bytes());
        for raw in ["{}", "{", "{\"request\":{},\"choice\":null,\"source\":{}}"] {
            let mut bytes = Vec::new();
            assert!(
                host.write_run_for_grade(f.level(), raw, &mut bytes)
                    .is_err()
            );
            assert!(bytes.is_empty());
        }
        let mut foreign = Vec::new();
        assert!(
            host.write_run_for_grade("foreign-level", &request, &mut foreign)
                .is_err()
        );
        assert!(foreign.is_empty());
        let mut failed = crate::chunks::Utf8Chunks::new(|_: &str| {
            Err(std::io::Error::other("Injected grade output failure."))
        })
        .unwrap();
        let result = host.write_run_for_grade(f.level(), &request, &mut failed);
        assert!(result.is_err() || failed.finish().is_err());
        assert_eq!(retained, f.proof["summary"].as_str().unwrap().as_bytes());
        f.next(&mut host);
    }
}

#[test]
fn choice_open_rejects_foreign_or_non_choice_levels_without_changing_live_state() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        let raw = format!("{{\"request\":{},\"choice\":\"tensor\"}}", f.request());
        assert!(host.open_for_choice(f.level(), &raw, "main").is_err());
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        for level in [f.level(), "foreign-level"] {
            assert!(host.open_for_choice(level, &raw, "main").is_err());
        }
        f.next(&mut host);
    }
}

#[test]
fn scrub_chunks_keep_exact_bytes_reject_bad_input_and_preserve_next_event() {
    for kind in ["frame", "alpha"] {
        let f = Fixture::load(kind);
        let mut host = f.host();
        assert!(host.try_write_scrub("{}", &mut Vec::new()).is_err());
        host.select_level(f.level()).unwrap();
        f.open(&mut host);
        let raw = r#"{"kind":"scrub","session":"p1_1","cursor":0}"#;
        let expected = host.command(raw).unwrap();
        let mut chunks = Vec::new();
        let mut writer = crate::chunks::Utf8Chunks::new(|text: &str| {
            chunks.push(text.to_owned());
            Ok(())
        })
        .unwrap();
        assert!(host.try_write_scrub(raw, &mut writer).unwrap());
        writer.finish().unwrap();
        assert_eq!(chunks.join(""), expected);
        let retained = chunks.join("");
        let mut failed = crate::chunks::Utf8Chunks::new(|_: &str| {
            Err(std::io::Error::other("Injected scrub sink failure."))
        })
        .unwrap();
        let result = host.try_write_scrub(raw, &mut failed);
        assert!(result.is_err() || failed.finish().is_err());
        assert_eq!(host.command(raw).unwrap(), retained);
        for bad in [
            r#"{"kind":"scrub","session":"p1_1","cursor":1}"#,
            r#"{"kind":"scrub","session":"p1_1","cursor":0,"source":{}}"#,
            "null",
        ] {
            let mut bytes = Vec::new();
            assert!(host.try_write_scrub(bad, &mut bytes).is_err());
            assert!(bytes.is_empty());
        }
        for other in [
            r#"{"kind":"step","session":"p1_1","maxEvents":1}"#,
            r#"{"kind":"close","session":"p1_1"}"#,
        ] {
            let mut bytes = Vec::new();
            assert!(!host.try_write_scrub(other, &mut bytes).unwrap());
            assert!(bytes.is_empty());
        }
        f.next(&mut host);
    }
}
