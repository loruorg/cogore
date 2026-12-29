//! COL-01: presence (pointer, view, follow) belongs to the signed-in account.
//! The token binds the connection to one account and one document role, and the
//! actor checks room membership again every second. A presence state can only
//! name that account, so one member cannot show a pointer or a view as another.
use serde_json::Value;
use uuid::Uuid;

const LIMIT: f64 = 1e7;

fn number(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_f64)
        .is_some_and(|value| value.is_finite() && value.abs() < LIMIT)
}

/// Accept the empty start state, a removal (`null`), or exactly
/// `{v: 1, user, pointer, view}` where `user` is the connection's account.
pub fn allowed(state: &Value, user: Uuid) -> bool {
    let Some(map) = state.as_object() else {
        return state.is_null();
    };
    if map.is_empty() {
        return true;
    }
    if map.len() != 4
        || map.get("v").and_then(Value::as_u64) != Some(1)
        || map.get("user").and_then(Value::as_str) != Some(user.to_string().as_str())
    {
        return false;
    }
    let pointer = match map.get("pointer") {
        Some(Value::Null) => true,
        Some(Value::Object(point)) => {
            point.len() == 2 && number(point.get("x")) && number(point.get("y"))
        }
        _ => false,
    };
    let view = match map.get("view") {
        Some(Value::Null) => true,
        Some(Value::Object(view)) => {
            view.len() == 4
                && ["cx", "cy", "w", "h"]
                    .iter()
                    .all(|key| number(view.get(*key)))
                && ["w", "h"].iter().all(|key| {
                    view.get(*key)
                        .and_then(Value::as_f64)
                        .is_some_and(|v| v > 0.0)
                })
        }
        _ => false,
    };
    pointer && view
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn presence_names_only_the_connected_account() {
        let me = Uuid::now_v7();
        let other = Uuid::now_v7();
        let state = |user: Uuid| json!({"v":1,"user":user.to_string(),"pointer":{"x":4,"y":-2},"view":{"cx":0,"cy":0,"w":800,"h":600}});
        assert!(allowed(&state(me), me));
        assert!(
            !allowed(&state(other), me),
            "a member cannot act as another"
        );
        assert!(allowed(&json!({}), me));
        assert!(allowed(&Value::Null, me));
        assert!(allowed(
            &json!({"v":1,"user":me.to_string(),"pointer":null,"view":null}),
            me
        ));
        for bad in [
            json!({"v":2,"user":me.to_string(),"pointer":null,"view":null}),
            json!({"v":1,"user":me.to_string(),"pointer":null}),
            json!({"v":1,"user":me.to_string(),"pointer":null,"view":null,"name":"Ana"}),
            json!({"v":1,"user":me.to_string(),"pointer":{"x":1e9,"y":0},"view":null}),
            json!({"v":1,"user":me.to_string(),"pointer":null,"view":{"cx":0,"cy":0,"w":0,"h":1}}),
            json!({"v":1,"user":me.to_string(),"pointer":"here","view":null}),
            json!("text"),
            json!([1]),
        ] {
            assert!(!allowed(&bad, me), "{bad}");
        }
    }
}
