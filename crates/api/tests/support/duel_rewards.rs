use super::*;

async fn experience(f: &Fixture, cookie: &str) -> i64 {
    assert_status(
        f.request("GET", "/v1/me", Some(cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await["xp"]
        .as_i64()
        .unwrap()
}

#[tokio::test]
async fn mixed_ghost_and_human_queue_results_use_all_six_ordinals_through_real_services() {
    let f = setup().await;
    let next = f
        .clock
        .now()
        .date()
        .next_day()
        .unwrap()
        .midnight()
        .assume_utc()
        + time::Duration::hours(8);
    f.clock
        .advance(next.unix_timestamp() - f.clock.unix_seconds());
    let a = f.signin("reward-source-a@example.test").await;
    let b = f.signin("reward-source-b@example.test").await;
    let player = f.signin("reward-player@example.test").await;
    let peer = f.signin("reward-peer@example.test").await;
    for cookie in [&a, &b] {
        assert_status(
            f.request("PATCH", "/v1/me", Some(cookie))
                .json(&json!({"publicProfile":true}))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
    }
    // Two real recorded levels let the normal no-repeat rule choose each ghost.
    for _ in 0..2 {
        let (mut x, mut y, one, two) = matched(&f, &a, &b).await;
        f.clock.advance(6);
        let (mut xa, _, _) = solve(&f, &a, &one).await;
        let (mut ya, _, _) = solve(&f, &b, &two).await;
        f.clock.advance(234);
        judge(&f).await;
        let _ = xa.close(None).await;
        let _ = ya.close(None).await;
        let _ = x.close(None).await;
        let _ = y.close(None).await;
    }
    let before_a = experience(&f, &a).await;
    let before_b = experience(&f, &b).await;
    let actor = me(&f, &player).await;
    for index in 0..6 {
        let (mut first, mut second, duel) = if index < 3 {
            let ticket = queue(&f, &player).await;
            let mut socket = socket(&f, &player, &ticket).await;
            f.clock.advance(25);
            let offer = loop {
                let state = event(&mut socket, "state").await;
                if !state["ghostOffer"].is_null() {
                    break state["ghostOffer"].clone();
                }
            };
            socket
                .send(Ws::Text(
                    json!({"type":"accept_ghost","data":{"ghost_id":offer["id"]}})
                        .to_string()
                        .into(),
                ))
                .await
                .unwrap();
            let duel = event(&mut socket, "matched").await;
            assert_eq!(duel["isGhost"], true);
            (socket, None, duel)
        } else {
            let ticket = queue(&f, &player).await;
            let mut a = socket(&f, &player, &ticket).await;
            let ticket = queue(&f, &peer).await;
            let mut b = socket(&f, &peer, &ticket).await;
            f.clock.advance(10);
            let duel = event(&mut a, "matched").await;
            assert_eq!(event(&mut b, "matched").await["id"], duel["id"]);
            (a, Some(b), duel)
        };
        f.clock.advance(240);
        judge(&f).await;
        let id = Uuid::parse_str(duel["id"].as_str().unwrap()).unwrap();
        let row=sqlx::query("SELECT daily_ordinal,xp_delta,reason FROM duel_reward_events WHERE duel_id=$1 AND user_id=$2")
            .bind(id).bind(actor).fetch_one(&f.pool).await.unwrap();
        assert_eq!(row.get::<i64, _>("daily_ordinal"), index + 1);
        let paid = if [2, 5].contains(&index) { 0 } else { 10 };
        assert_eq!(row.get::<i16, _>("xp_delta"), paid);
        let expected = [10, 20, 20, 30, 40, 40][index as usize];
        assert_eq!(experience(&f, &player).await, expected);
        let saved = assert_status(
            f.request("GET", &format!("/v1/duels/{id}"), Some(&player))
                .send()
                .await
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(saved["status"], "finished");
        let _ = first.close(None).await;
        if let Some(socket) = &mut second {
            let _ = socket.close(None).await;
        }
    }
    assert_eq!(experience(&f, &a).await, before_a);
    assert_eq!(experience(&f, &b).await, before_b);
    assert_eq!(experience(&f, &peer).await, 30);
    let games: i32 = sqlx::query_scalar("SELECT games FROM ratings WHERE user_id=$1")
        .bind(actor)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(games, 6);
    f.close().await;
}
