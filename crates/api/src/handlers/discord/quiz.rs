use super::{
    db::{self, Quiz},
    interaction::{Call, button, private, row, solution},
};
use cogore_common::{
    discord::{self as server, LETTERS, plain},
    outreach::{self, Question},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const ENDED: &str = "This quiz has ended. Start a new one with /quiz.";

pub(super) async fn start(call: &Call<'_>, questions: &[Question]) -> db::Result<Value> {
    let ids: Vec<i32> = questions.iter().map(|q| i32::from(q.id)).collect();
    db::start_quiz(call.pool, call.id, call.member, &ids).await?;
    match db::quiz(call.pool, call.id).await? {
        Some(quiz) => Ok(json!({"type": 4, "data": view(call, &quiz).await?})),
        None => Ok(private(ENDED)),
    }
}

fn question(quiz: &Quiz) -> Option<Question> {
    let id = quiz.questions.get(usize::try_from(quiz.position).ok()?)?;
    outreach::question(u16::try_from(*id).ok()?)
}

/// The message is a function of the stored quiz, so a repeated press shows the same thing.
async fn view(call: &Call<'_>, quiz: &Quiz) -> db::Result<Value> {
    let Some(question) = question(quiz) else {
        return Ok(json!({"content": ENDED, "components": []}));
    };
    let total = quiz.questions.len();
    let number = quiz.position + 1;
    let action = |name: &str| format!("z:{}:{}:{name}", quiz.id, quiz.position);
    let mut text = format!(
        "Question {number} of {total}, from <@{}>\n\n{}",
        quiz.host,
        server::prompt(&question)
    );
    let mut components = Vec::new();
    if quiz.revealed {
        text.push_str(&format!(
            "\n\nThe answer is {}. {}\n\n{}",
            solution(&question),
            plain(&question.reason),
            scores(quiz, &db::quiz_answers(call.pool, quiz.id).await?)
        ));
        if usize::from(number.unsigned_abs()) < total {
            components.push(row(vec![button("Next question", &action("next"))]));
        }
    } else {
        components.push(server::choices(&format!("z:{}:{}", quiz.id, quiz.position)));
        components.push(row(vec![button("Show the answer", &action("show"))]));
    }
    Ok(json!({"content": text, "components": components, "allowed_mentions": {"parse": []}}))
}

const SHOWN: usize = 10;

fn scores(quiz: &Quiz, answers: &[(i64, i16, i16)]) -> String {
    let mut points: BTreeMap<i64, u32> = BTreeMap::new();
    for (member, position, choice) in answers {
        let right = usize::try_from(*position)
            .ok()
            .and_then(|i| quiz.questions.get(i))
            .and_then(|id| outreach::question(u16::try_from(*id).ok()?))
            .is_some_and(|q| usize::try_from(*choice) == Ok(q.correct));
        *points.entry(*member).or_default() += u32::from(right);
    }
    if points.is_empty() {
        return "Nobody has answered yet.".into();
    }
    let mut table: Vec<_> = points.into_iter().collect();
    table.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    let last = usize::try_from(quiz.position).unwrap_or(0) + 1 == quiz.questions.len();
    let mut lines = vec![if last { "**Final score**" } else { "**Score**" }.to_owned()];
    for (member, score) in table.iter().take(SHOWN) {
        // Equal scores share a place.
        let place = 1 + table.iter().filter(|(_, other)| other > score).count();
        lines.push(format!("{place}. <@{member}> {score}"));
    }
    if table.len() > SHOWN {
        lines.push(format!("and {} more", table.len() - SHOWN));
    }
    lines.join("\n")
}

pub(super) async fn press(
    call: &Call<'_>,
    id: i64,
    position: i16,
    action: &str,
) -> db::Result<Value> {
    let Some(quiz) = db::quiz(call.pool, id).await? else {
        return Ok(private(ENDED));
    };
    if let Ok(choice) = action.parse::<i16>()
        && let Some(letter) = usize::try_from(choice).ok().and_then(|i| LETTERS.get(i))
    {
        return Ok(private(
            if db::answer_quiz(call.pool, id, position, call.member, choice).await? {
                format!("You chose {letter}. You can change it until the answer shows.")
            } else {
                "This question is closed.".to_owned()
            },
        ));
    }
    if call.member != quiz.host {
        return Ok(private(format!(
            "<@{}> started this quiz and moves it on.",
            quiz.host
        )));
    }
    // An old press changes nothing and shows the present state.
    if quiz.position == position {
        match (action, question(&quiz)) {
            ("show", Some(question)) => {
                db::reveal(call.pool, &quiz, question.correct as i16, call.day).await?;
            }
            ("next", _) => db::next_question(call.pool, &quiz).await?,
            _ => {}
        }
    }
    match db::quiz(call.pool, id).await? {
        Some(quiz) => Ok(json!({"type": 7, "data": view(call, &quiz).await?})),
        None => Ok(private(ENDED)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_scores_share_a_place_and_the_last_table_is_final() {
        let right = outreach::question(0).unwrap().correct as i16;
        let mut quiz = Quiz {
            id: 1,
            host: 1,
            questions: vec![0, 0],
            position: 0,
            revealed: true,
        };
        let answers = [(5, 0, right), (6, 0, right), (7, 0, (right + 1) % 3)];
        assert_eq!(
            scores(&quiz, &answers),
            "**Score**\n1. <@5> 1\n1. <@6> 1\n3. <@7> 0"
        );
        quiz.position = 1;
        assert!(scores(&quiz, &answers).starts_with("**Final score**"));
        assert_eq!(scores(&quiz, &[]), "Nobody has answered yet.");
    }

    #[test]
    fn every_question_fits_with_its_answer_and_scores() {
        for id in (0..).take_while(|id| outreach::question(*id).is_some()) {
            let q = outreach::question(id).unwrap();
            let text = server::prompt(&q).chars().count()
                + solution(&q).chars().count()
                + plain(&q.reason).chars().count();
            assert!(text + 550 <= 2000, "question {id}");
        }
    }
}
