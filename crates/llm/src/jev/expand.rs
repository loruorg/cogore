use super::{Question, Questions, Task, task, validate_questions};
use crate::Error;
use std::collections::BTreeMap;

/// Use only the trusted concept catalog. Do not use player profile text.
pub struct ConceptCandidate {
    pub id: String,
    pub name: String,
    pub definition: String,
    pub prerequisite: bool,
}

pub struct ExpandedTask {
    pub questions: Questions,
    pub policy: serde_json::Value,
    pub key_to_id: BTreeMap<String, String>,
}

pub struct TopicCandidate {
    pub id: String,
    pub title: String,
}

pub fn expand_feedback(topics: &[TopicCandidate]) -> Result<ExpandedTask, Error> {
    if topics.len() > 20 {
        return Err(Error::Request);
    }
    let Task {
        mut questions,
        policy,
    } = task("feedback_triage")?;
    let mut key_to_id = BTreeMap::new();
    let Some(Question::Choice { criteria, .. }) = questions.get_mut("same_as") else {
        return Err(Error::Config);
    };
    criteria.remove("<topicId>");
    for topic in topics {
        if topic.id.is_empty()
            || topic.id.len() > 96
            || !topic
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || topic.title.trim().is_empty()
            || topic.title.len() > 220
        {
            return Err(Error::Request);
        }
        let key = format!("t_{}", topic.id);
        if key_to_id.insert(key.clone(), topic.id.clone()).is_some() {
            return Err(Error::Request);
        }
        criteria.insert(key, topic.title.clone());
    }
    if topics.is_empty() {
        questions.remove("same_as");
    }
    validate_questions(&questions)?;
    Ok(ExpandedTask {
        questions,
        policy,
        key_to_id,
    })
}

pub fn expand(name: &str, candidates: &[ConceptCandidate]) -> Result<ExpandedTask, Error> {
    let maximum = match name {
        "level_concepts" => 20,
        "failed_run_concept" => 8,
        _ => return Err(Error::Request),
    };
    if candidates.is_empty() || candidates.len() > maximum {
        return Err(Error::Request);
    }
    if name == "failed_run_concept" {
        let prerequisites = candidates.iter().filter(|c| c.prerequisite).count();
        if prerequisites > 5 || !(1..=3).contains(&(candidates.len() - prerequisites)) {
            return Err(Error::Request);
        }
    }
    let Task {
        mut questions,
        policy,
    } = task(name)?;
    let mut key_to_id = BTreeMap::new();
    for candidate in candidates {
        if candidate.id.is_empty()
            || candidate.id.len() > 96
            || !candidate
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || candidate.name.trim().is_empty()
            || candidate.name.len() > 120
            || candidate.definition.trim().is_empty()
            || candidate.definition.len() > 500
        {
            return Err(Error::Request);
        }
        let key = format!("c_{}", candidate.id.replace(['.', '-'], "_"));
        if key_to_id
            .insert(key.clone(), candidate.id.clone())
            .is_some()
        {
            return Err(Error::Request);
        }
        if name == "level_concepts" {
            questions.insert(
                key,
                Question::Noul {
                    instructions: format!(
                        "Does solving this level require understanding {}: {}?",
                        candidate.name, candidate.definition
                    ),
                    criteria: None,
                },
            );
        } else {
            let Some(Question::Choice { criteria, .. }) = questions.get_mut("missing") else {
                return Err(Error::Config);
            };
            criteria.insert(key, candidate.definition.clone());
        }
    }
    if name == "level_concepts" {
        questions.remove("c_<conceptId>");
    } else if let Some(Question::Choice { criteria, .. }) = questions.get_mut("missing") {
        criteria.remove("<conceptId>");
    }
    validate_questions(&questions)?;
    Ok(ExpandedTask {
        questions,
        policy,
        key_to_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn candidates(count: usize) -> Vec<ConceptCandidate> {
        (0..count)
            .map(|n| ConceptCandidate {
                id: format!("cache.concept-{n}"),
                name: format!("Concept {n}"),
                definition: "An authored test definition.".into(),
                prerequisite: false,
            })
            .collect()
    }
    #[test]
    fn twenty_concepts_expand_with_exact_id_mapping() {
        for name in ["level_concepts", "failed_run_concept"] {
            assert!(validate_questions(&task(name).unwrap().questions).is_err());
        }
        let expanded = expand("level_concepts", &candidates(20)).unwrap();
        assert_eq!(expanded.questions.len(), 21);
        assert_eq!(expanded.key_to_id.len(), 20);
        assert_eq!(expanded.key_to_id["c_cache_concept_19"], "cache.concept-19");
        assert!(matches!(
            expanded.questions["world"],
            Question::Choice { .. }
        ));
        assert!(expand("level_concepts", &candidates(21)).is_err());
        let mut collision = candidates(2);
        collision[1].id = "cache-concept.0".into();
        assert!(expand("level_concepts", &collision).is_err());
        assert!(expand("level_concepts", &[]).is_err());
    }
    #[test]
    fn failed_run_has_only_level_concepts_prerequisites_and_other() {
        let mut candidates = candidates(8);
        for candidate in &mut candidates[3..] {
            candidate.prerequisite = true;
        }
        let expanded = expand("failed_run_concept", &candidates).unwrap();
        let Question::Choice { criteria, .. } = &expanded.questions["missing"] else {
            panic!("choice required")
        };
        assert_eq!(criteria.len(), 9);
        assert!(criteria.contains_key("other"));
        assert_eq!(expanded.key_to_id.len(), 8);
        candidates[2].prerequisite = true;
        assert!(expand("failed_run_concept", &candidates).is_err());
        candidates[2].prerequisite = false;
        candidates[3].prerequisite = false;
        assert!(expand("failed_run_concept", &candidates).is_err());
    }
}
