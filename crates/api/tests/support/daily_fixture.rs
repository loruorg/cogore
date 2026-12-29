//! Local QA decisions test the gate. They are not external language approval.
use cogore_content::{LevelText, Locale, sha256};
use cogore_llm::{
    content_translation::{self, TranslationProof},
    jev,
};
use std::collections::BTreeMap;

pub fn proof(
    id: &str,
    locale: Locale,
    english: &LevelText,
    text: &LevelText,
    terms: &BTreeMap<String, String>,
) -> TranslationProof {
    let task = jev::task(content_translation::QA_TASK).unwrap();
    let answers = task
        .questions
        .into_iter()
        .map(|(key, question)| {
            let answer = match question {
                jev::Question::Noul { .. } => jev::Answer::Noul { noul: 0.99 },
                jev::Question::Score { criteria, .. } => jev::Answer::Score {
                    score: (criteria.len() - 1) as f64,
                    confidence: Some(0.99),
                    legend: criteria
                        .iter()
                        .enumerate()
                        .map(|(i, name)| (i.to_string(), name.clone()))
                        .collect(),
                    probabilities: criteria
                        .iter()
                        .enumerate()
                        .map(|(i, _)| {
                            (
                                i.to_string(),
                                if i + 1 == criteria.len() { 1.0 } else { 0.0 },
                            )
                        })
                        .collect(),
                },
                _ => panic!("Unexpected translation QA question"),
            };
            (key, answer)
        })
        .collect();
    TranslationProof {
        level_id: id.into(),
        locale,
        source_hash: sha256(&serde_json::to_vec(english).unwrap()),
        text_hash: sha256(&serde_json::to_vec(text).unwrap()),
        task_hash: content_translation::task_hash().unwrap(),
        glossary_hash: sha256(&serde_json::to_vec(terms).unwrap()),
        decisions: jev::Decisions { answers },
    }
}
