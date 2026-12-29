#[path = "../tests/support/metal01.rs"]
mod metal01;
fn main() {
    let f = metal01::Fixture::load(false);
    let draft = cogore_cli::path_pack::DraftPathPack::prepare(f.input()).unwrap();
    let grader = cogore_cli::path_pack::PathGrader::new(&draft).unwrap();
    let request =
        serde_json::to_vec(&serde_json::json!({"board":f.core.levels["metal-01"].spec.given}))
            .unwrap();
    let answer = cogore_content::PlayerAnswer::Estimate {
        value: 1004.0,
        unit: "us".into(),
    };
    let grade = grader
        .measure_answer("metal-01", &request, Some(&answer))
        .unwrap();
    println!("{}", serde_json::to_string_pretty(grade.report()).unwrap());
    let out = std::env::var_os("METAL01_MEASURE_DIR").unwrap();
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("grade.json"), grade.to_json().unwrap()).unwrap();
    std::fs::write(out.join("result.json"), grade.native_reply()).unwrap();
}
