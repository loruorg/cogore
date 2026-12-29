use super::*;
enum Input {
    Daily(digest::Hint),
    Saved(digest::Attempt, digest::Selection),
}
impl Input {
    fn accounts(&self) -> Vec<Uuid> {
        match self {
            Self::Daily(hint) => hint.accounts(),
            Self::Saved(_, selection) => selection.accounts(),
        }
    }
    fn members(&self) -> Vec<&digest::Member> {
        match self {
            Self::Daily(hint) => hint.members().collect(),
            Self::Saved(_, selection) => selection.members().iter().collect(),
        }
    }
}
impl Worker {
    pub(super) async fn prepare_digest(
        &self,
        job: &Job,
        owner: Uuid,
        week: digest::Week,
        authority: &Authority,
        budget: &mut u8,
    ) -> Result<Option<digest::Selection>, JobError> {
        while *budget > 0 {
            *budget -= 1;
            if !active(week, self.clock.now()) {
                self.digest_defer(job, owner, week).await?;
                return Ok(None);
            }
            let mut read = self.pool.acquire().await?;
            let old = digest::load_attempt(&mut read, owner, week).await?;
            if old
                .as_ref()
                .is_some_and(|old| old.state() != digest::State::Pending)
            {
                return Ok(None);
            }
            let input = match old {
                Some(old) if old.sealed().is_some() => {
                    let saved = digest::load_selection(&mut read, &old).await?;
                    Input::Saved(old, saved)
                }
                _ => Input::Daily(digest::hint(&mut read, owner, week).await?),
            };
            drop(read);
            let targets = input
                .members()
                .into_iter()
                .map(|member| authority.target(member))
                .collect::<Result<Vec<_>, _>>()?;
            let accounts = input.accounts();
            let mut tx = self.pool.begin().await?;
            notice_history::bounds(&mut tx).await?;
            let present: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE",
            )
            .bind(&accounts)
            .fetch_all(&mut *tx)
            .await?;
            if !present.contains(&owner) {
                return Ok(None);
            }
            match &input {
                Input::Daily(hint) => digest::lock_inputs(&mut tx, hint).await?,
                Input::Saved(_, _) => {
                    sqlx::query(
                        "SELECT user_id FROM retention_notice_state WHERE user_id=$1 FOR UPDATE",
                    )
                    .bind(owner)
                    .fetch_optional(&mut *tx)
                    .await?;
                    sqlx::query("SELECT user_id FROM friend_digest_attempts WHERE user_id=$1 AND week_start=$2 FOR UPDATE").bind(owner).bind(week.date()).fetch_optional(&mut *tx).await?;
                }
            }
            let old = digest::load_attempt(&mut tx, owner, week).await?;
            if old
                .as_ref()
                .is_some_and(|old| old.state() != digest::State::Pending)
            {
                return Ok(None);
            }
            let same = match &input {
                Input::Daily(hint) => {
                    old.as_ref().is_none_or(|old| old.sealed().is_none())
                        && digest::same_hint(hint, &digest::hint(&mut tx, owner, week).await?)
                }
                Input::Saved(expected, saved) => {
                    old.as_ref() == Some(expected)
                        && digest::same_selection(
                            saved,
                            &digest::load_selection(&mut tx, expected).await?,
                        )
                }
            };
            if !same {
                tx.rollback().await?;
                continue;
            }
            self.digest_version(&mut tx, authority).await?;
            let now = self.clock.now();
            let generation:Option<i64>=sqlx::query_scalar("SELECT s.friend_digest_generation FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND u.email IS NOT NULL AND u.email_verified_at IS NOT NULL AND u.prefs->'friendRecordDigest'='true'::jsonb")
                .bind(owner).bind(now).fetch_optional(&mut *tx).await?;
            let valid = active(week, now)
                && generation.is_some()
                && old.as_ref().is_none_or(|old| {
                    old.authority() == Some(authority.hash) && Some(old.generation()) == generation
                });
            if !valid {
                if old.is_some() {
                    digest::skip(&mut tx, owner, week, lease(job), &|| self.clock.now()).await?;
                }
                tx.commit().await?;
                return Ok(None);
            }
            let generation = generation.ok_or(JobError::Invalid)?;
            let members = input.members();
            let daily = match &input {
                Input::Daily(_) => vec![true; members.len()],
                Input::Saved(_, selection) => digest::daily_matches(&mut tx, selection).await?,
            };
            let mut decisions = Vec::with_capacity(members.len());
            for ((member, target), daily) in members.iter().zip(&targets).zip(daily) {
                let decision = if member.generation() != generation || !daily {
                    digest::Decision::Hidden
                } else if let Some(target) = target {
                    match visible::check(
                        &mut tx,
                        owner,
                        member.reference(),
                        target,
                        self.clock.now(),
                    )
                    .await?
                    {
                        visible::CurrentStatus::Visible(_) => digest::Decision::Visible,
                        visible::CurrentStatus::Hidden => digest::Decision::Hidden,
                        visible::CurrentStatus::Pending => digest::Decision::Pending,
                    }
                } else {
                    digest::Decision::Hidden
                };
                decisions.push(decision);
            }
            let resolved = match &input {
                Input::Daily(hint) => digest::select(hint, generation, &decisions)?,
                Input::Saved(_, selection) => digest::retain(selection, &decisions)?,
            };
            // All current writes precede the lease lock. A Pending pass can
            // persist these jobs and the pinned empty attempt, but no members.
            let attempt = digest::prepare(
                &mut tx,
                owner,
                week,
                generation,
                authority.hash,
                lease(job),
                &|| self.clock.now(),
            )
            .await?;
            match resolved {
                digest::Resolved::Pending => {
                    if let Input::Daily(hint) = &input {
                        for batch in hint.open_batches(generation) {
                            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'notice.record.seal',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                                .bind(Uuid::now_v7()).bind(serde_json::json!({"type":"digest","owner":owner,"bucket":batch.date.to_string()})).bind(self.clock.now())
                                .bind(format!("notice.record.seal:digest:{owner}:{}:{}",batch.date,week.date())).execute(&mut *tx).await?;
                        }
                    }
                    self.digest_continue(job, owner, week, &mut tx).await?;
                    tx.commit().await?;
                    return Ok(None);
                }
                digest::Resolved::Ready(selection) => {
                    match &input {
                        Input::Daily(hint) => {
                            digest::seal(
                                &mut tx,
                                hint,
                                &selection,
                                authority.hash,
                                lease(job),
                                &|| self.clock.now(),
                            )
                            .await?
                        }
                        Input::Saved(_, saved) => {
                            digest::remove(&mut tx, saved, &selection, lease(job), &|| {
                                self.clock.now()
                            })
                            .await?
                        }
                    }
                    let attempt = digest::load_attempt(&mut tx, owner, week)
                        .await?
                        .unwrap_or(attempt);
                    self.digest_lease(job, &mut tx).await?;
                    if !active(week, self.clock.now()) {
                        digest::skip(&mut tx, owner, week, lease(job), &|| self.clock.now())
                            .await?;
                        tx.commit().await?;
                        return Ok(None);
                    }
                    tx.commit().await?;
                    return Ok((attempt.state() == digest::State::Pending
                        && !selection.members().is_empty())
                    .then_some(selection));
                }
            }
        }
        self.digest_defer(job, owner, week).await?;
        Ok(None)
    }
}
