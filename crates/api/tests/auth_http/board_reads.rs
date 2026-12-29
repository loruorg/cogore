use super::*;

async fn account(f: &Fixture, email: &str) -> (String, Uuid) {
    let cookie = f.signin(email).await;
    let user = assert_status(
        f.request("GET", "/v1/me", Some(&cookie))
            .send()
            .await
            .unwrap(),
        200,
    )
    .await;
    (
        cookie,
        Uuid::parse_str(user["id"].as_str().unwrap()).unwrap(),
    )
}

async fn seed_board(f: &Fixture, id: &str, owner: Uuid, kind: &str) {
    sqlx::query("INSERT INTO boards(id,owner_id,title,level_ref,kind,r2_key,size_bytes,updated_at) VALUES($1,$2,'Private board','signal-01',$3,'private/object/key',1234,$4)")
        .bind(id).bind(owner).bind(kind).bind(f.clock.now())
        .execute(&f.pool).await.unwrap();
}

async fn seed_room(f: &Fixture, id: &str, board: &str, owner: Uuid) {
    sqlx::query("INSERT INTO rooms(id,owner_id,board_id,title,invite_code,max_members,created_at) VALUES($1,$2,$3,'Private room',$1,8,$4)")
        .bind(id).bind(owner).bind(board).bind(f.clock.now())
        .execute(&f.pool).await.unwrap();
}

async fn read(f: &Fixture, cookie: Option<&str>, board: &str, status: u16) -> Value {
    let response = f
        .request("GET", &format!("/v1/boards/{board}"), cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_status(response, status).await
}

#[tokio::test]
async fn board_metadata_is_private_and_contains_only_the_public_contract_fields() {
    let f = Fixture::new().await;
    let (owner, owner_id) = account(&f, "board-owner@example.test").await;
    let (stranger, _) = account(&f, "board-stranger@example.test").await;
    for (id, kind) in [
        ("ReadSandbox1", "sandbox"),
        ("ReadLevel001", "level"),
        ("ReadDuel0001", "duel"),
    ] {
        seed_board(&f, id, owner_id, kind).await;
        let body = read(&f, Some(&owner), id, 200).await;
        assert_eq!(
            body,
            json!({
                "id": id, "ownerId": owner_id.to_string(), "title": "Private board",
                "levelRef": "signal-01", "kind": kind, "sizeBytes": 1234,
                "updatedAt": f.clock.now().format(&time::format_description::well_known::Rfc3339).unwrap()
            })
        );
        read(&f, Some(&stranger), id, 404).await;
        read(&f, None, id, 401).await;
    }
    for id in ["Missing00001", "invalid", "bad%27query"] {
        read(&f, Some(&owner), id, 404).await;
    }
    f.close().await;
}

#[tokio::test]
async fn board_metadata_checks_current_room_membership_and_stops_after_close() {
    let f = Fixture::new().await;
    let (owner, owner_id) = account(&f, "room-board-owner@example.test").await;
    let (editor, editor_id) = account(&f, "room-board-editor@example.test").await;
    let (viewer, viewer_id) = account(&f, "room-board-viewer@example.test").await;
    let (stranger, _) = account(&f, "room-board-stranger@example.test").await;
    seed_board(&f, "ReadRoom0001", owner_id, "room").await;
    seed_board(&f, "ReadOther001", owner_id, "room").await;
    seed_room(&f, "ReadRoomId01", "ReadRoom0001", owner_id).await;
    seed_room(&f, "ReadRoomId02", "ReadOther001", owner_id).await;
    for (user, role) in [(editor_id, "editor"), (viewer_id, "viewer")] {
        sqlx::query("INSERT INTO room_members(room_id,user_id,role) VALUES('ReadRoomId01',$1,$2)")
            .bind(user)
            .bind(role)
            .execute(&f.pool)
            .await
            .unwrap();
    }
    for cookie in [&owner, &editor, &viewer] {
        let body = read(&f, Some(cookie), "ReadRoom0001", 200).await;
        assert_eq!(body["ownerId"], owner_id.to_string());
        assert_eq!(body["kind"], "room");
    }
    read(&f, Some(&stranger), "ReadRoom0001", 404).await;
    read(&f, Some(&editor), "ReadOther001", 404).await;
    assert_status(
        f.request(
            "DELETE",
            &format!("/v1/rooms/ReadRoomId01/members/{editor_id}"),
            Some(&owner),
        )
        .send()
        .await
        .unwrap(),
        204,
    )
    .await;
    read(&f, Some(&editor), "ReadRoom0001", 404).await;
    read(&f, Some(&viewer), "ReadRoom0001", 200).await;
    assert_status(
        f.request("DELETE", "/v1/rooms/ReadRoomId01", Some(&owner))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    for cookie in [&owner, &editor, &viewer] {
        read(&f, Some(cookie), "ReadRoom0001", 404).await;
    }
    f.close().await;
}

#[tokio::test]
async fn board_metadata_stops_after_board_deletion_and_session_revocation() {
    let f = Fixture::new().await;
    let (owner, owner_id) = account(&f, "deleted-board-owner@example.test").await;
    seed_board(&f, "ReadDelete01", owner_id, "sandbox").await;
    read(&f, Some(&owner), "ReadDelete01", 200).await;
    assert_status(
        f.request("DELETE", "/v1/boards/ReadDelete01", Some(&owner))
            .send()
            .await
            .unwrap(),
        204,
    )
    .await;
    read(&f, Some(&owner), "ReadDelete01", 404).await;
    seed_board(&f, "ReadRemain01", owner_id, "sandbox").await;
    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
        .bind(owner_id)
        .execute(&f.pool)
        .await
        .unwrap();
    read(&f, Some(&owner), "ReadRemain01", 401).await;
    f.close().await;
}

#[tokio::test]
async fn board_metadata_rejects_banned_deleted_and_expired_accounts() {
    let f = Fixture::new().await;
    let (owner, owner_id) = account(&f, "expired-board-owner@example.test").await;
    seed_board(&f, "ReadExpire01", owner_id, "sandbox").await;
    sqlx::query("UPDATE users SET banned_until=$2 WHERE id=$1")
        .bind(owner_id)
        .bind(f.clock.now() + time::Duration::hours(1))
        .execute(&f.pool)
        .await
        .unwrap();
    read(&f, Some(&owner), "ReadExpire01", 401).await;
    sqlx::query("UPDATE users SET banned_until=NULL,deleted_at=$2 WHERE id=$1")
        .bind(owner_id)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    read(&f, Some(&owner), "ReadExpire01", 404).await;
    sqlx::query("UPDATE users SET deleted_at=NULL WHERE id=$1")
        .bind(owner_id)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE sessions SET idle_expires_at=$2 WHERE user_id=$1")
        .bind(owner_id)
        .bind(f.clock.now())
        .execute(&f.pool)
        .await
        .unwrap();
    read(&f, Some(&owner), "ReadExpire01", 401).await;
    f.close().await;
}
