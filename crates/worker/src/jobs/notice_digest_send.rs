use super::*;
use cogore_auth::{
    email::UnsubscribeLink,
    notices::{self, Purpose},
};
impl Worker {
    pub(super) async fn send_friend_digest(
        &self,
        job: &Job,
        owner: Uuid,
        week: digest::Week,
    ) -> Result<(), JobError> {
        // The ledger check precedes pack, token, and SMTP work. A live sender
        // owns the account guard, so this waits for that sender before deciding
        // that a remaining Started row is uncertain.
        let mut tx = self.pool.begin().await?;
        notice_history::bounds(&mut tx).await?;
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(owner)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some(old) = digest::load_attempt(&mut tx, owner, week).await? {
            match old.state() {
                digest::State::Started => {
                    digest::finish(&mut tx, owner, week, false, lease(job), &|| {
                        self.clock.now()
                    })
                    .await?;
                    tx.commit().await?;
                    return Err(JobError::DeliveryUncertain);
                }
                digest::State::Complete | digest::State::Skipped | digest::State::Uncertain => {
                    return Ok(());
                }
                digest::State::Pending => {}
            }
        }
        if !active(week, self.clock.now()) {
            digest::skip(&mut tx, owner, week, lease(job), &|| self.clock.now()).await?;
            tx.commit().await?;
            return Ok(());
        }
        tx.commit().await?;
        let authority = Authority::new(self.leaderboard_pack().await?)?;
        let mut preparation_budget = 2;
        if self
            .prepare_digest(job, owner, week, &authority, &mut preparation_budget)
            .await?
            .is_none()
        {
            return Ok(());
        }
        #[cfg(feature = "integration-tests")]
        if let Some((reached, release)) = &self.digest_prepared_gate {
            reached.notify_one();
            release
                .acquire()
                .await
                .map_err(|_| JobError::Invalid)?
                .forget();
        }
        for _ in 0..2 {
            let mut read = self.pool.acquire().await?;
            let Some(attempt) = digest::load_attempt(&mut read, owner, week).await? else {
                return Ok(());
            };
            let hint = digest::load_selection(&mut read, &attempt).await?;
            drop(read);
            let targets = hint
                .members()
                .iter()
                .map(|member| authority.target(member))
                .collect::<Result<Vec<_>, _>>()?;
            let mut guard = self.pool.begin().await?;
            notice_history::bounds(&mut guard).await?;
            let present: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM users WHERE id=ANY($1) ORDER BY id FOR NO KEY UPDATE",
            )
            .bind(hint.accounts())
            .fetch_all(&mut *guard)
            .await?;
            if !present.contains(&owner) {
                return Ok(());
            }
            let Some(current) = digest::load_attempt(&mut guard, owner, week).await? else {
                return Ok(());
            };
            let saved = digest::load_selection(&mut guard, &current).await?;
            if current.state() != digest::State::Pending {
                return Ok(());
            }
            if current != attempt || !digest::same_selection(&hint, &saved) {
                guard.rollback().await?;
                continue;
            }
            self.digest_version(&mut guard, &authority).await?;
            let now = self.clock.now();
            let owner_row=sqlx::query("SELECT u.email::text,u.locale FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND u.email IS NOT NULL AND u.email_verified_at IS NOT NULL AND u.prefs->'friendRecordDigest'='true'::jsonb AND s.friend_digest_generation=$3")
                .bind(owner).bind(now).bind(current.generation()).fetch_optional(&mut *guard).await?;
            if !active(week, now)
                || current.authority() != Some(authority.hash)
                || owner_row.is_none()
                || saved.members().is_empty()
            {
                // This short write does not acquire the account lock again.
                let mut end = self.pool.begin().await?;
                digest::skip(&mut end, owner, week, lease(job), &|| self.clock.now()).await?;
                end.commit().await?;
                guard.rollback().await?;
                return Ok(());
            }
            let daily = digest::daily_matches(&mut guard, &saved).await?;
            let mut decisions = vec![];
            for ((member, target), matches) in saved.members().iter().zip(&targets).zip(daily) {
                decisions.push(if !matches {
                    digest::Decision::Hidden
                } else if let Some(target) = target {
                    match visible::check_ready(
                        &mut guard,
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
                });
            }
            let ready = match digest::retain(&saved, &decisions)? {
                digest::Resolved::Pending => None,
                digest::Resolved::Ready(kept) => Some(kept),
            };
            if ready
                .as_ref()
                .is_none_or(|kept| !digest::same_selection(&saved, kept))
            {
                // Pending and removal both release the long guard. No refresh
                // write can remain on the connection used for SMTP.
                guard.rollback().await?;
                if self
                    .prepare_digest(job, owner, week, &authority, &mut preparation_budget)
                    .await?
                    .is_none()
                {
                    return Ok(());
                }
                continue;
            }
            let selection = saved;
            let row = owner_row.ok_or(JobError::Invalid)?;
            let sender = cogore_auth::email::sender(&self.config)?;
            let keys = self
                .config
                .unsubscribe_keys
                .as_ref()
                .ok_or(cogore_auth::AuthError::NotConfigured)?;
            let mut issuance = self.pool.begin().await?;
            notice_history::bounds(&mut issuance).await?;
            // No account lock is acquired here. The outer connection already
            // holds every account and shared deployment guard needed by send.
            let Some(token) = notices::issue(
                &mut issuance,
                keys,
                owner,
                Purpose::FriendDigest,
                self.clock.now(),
            )
            .await?
            else {
                issuance.rollback().await?;
                guard.rollback().await?;
                self.digest_defer(job, owner, week).await?;
                return Ok(());
            };
            let letter = message::letter(
                &row.get::<String, _>("email"),
                &row.get::<String, _>("locale"),
                &self.config.public_site_url,
                selection.members().len(),
                UnsubscribeLink::new(&self.config, &token)?,
            )?;
            if !digest::start(
                &mut issuance,
                &selection,
                authority.hash,
                lease(job),
                &|| self.clock.now(),
            )
            .await?
            {
                issuance.rollback().await?;
                guard.rollback().await?;
                return Ok(());
            }
            issuance
                .commit()
                .await
                .map_err(|_| JobError::DeliveryUncertain)?;
            #[cfg(feature = "integration-tests")]
            if let Some((reached, release)) = &self.digest_send_gate {
                reached.notify_one();
                release
                    .acquire()
                    .await
                    .map_err(|_| JobError::DeliveryUncertain)?
                    .forget();
            }
            // This is the last awaited operation before starting SMTP. It
            // holds no lease write lock, so the normal heartbeat remains free.
            let until: Option<OffsetDateTime> = sqlx::query_scalar(
                "SELECT locked_until FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running'",
            )
            .bind(job.id)
            .bind(job.lease)
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| JobError::DeliveryUncertain)?;
            let now = self.clock.now();
            if until.is_none_or(|until| until <= now) {
                return Err(JobError::DeliveryUncertain);
            }
            if !active(week, now) {
                let mut end = self
                    .pool
                    .begin()
                    .await
                    .map_err(|_| JobError::DeliveryUncertain)?;
                if !digest::skip(&mut end, owner, week, lease(job), &|| self.clock.now())
                    .await
                    .map_err(|_| JobError::DeliveryUncertain)?
                {
                    return Err(JobError::DeliveryUncertain);
                }
                end.commit()
                    .await
                    .map_err(|_| JobError::DeliveryUncertain)?;
                guard
                    .rollback()
                    .await
                    .map_err(|_| JobError::DeliveryUncertain)?;
                return Ok(());
            }
            match tokio::time::timeout(std::time::Duration::from_secs(10), sender.send(letter))
                .await
            {
                Ok(Ok(())) => {}
                _ => {
                    // Best effort only. A lost lease must leave Started intact;
                    // that row is also an irreversible fence on restart.
                    if let Ok(mut end) = self.pool.begin().await
                        && digest::finish(&mut end, owner, week, false, lease(job), &|| {
                            self.clock.now()
                        })
                        .await
                        .is_ok()
                    {
                        let _ = end.commit().await;
                    }
                    return Err(JobError::DeliveryUncertain);
                }
            }
            let mut completion = self
                .pool
                .begin()
                .await
                .map_err(|_| JobError::DeliveryUncertain)?;
            if !digest::finish(&mut completion, owner, week, true, lease(job), &|| {
                self.clock.now()
            })
            .await
            .map_err(|_| JobError::DeliveryUncertain)?
            {
                return Err(JobError::DeliveryUncertain);
            }
            completion
                .commit()
                .await
                .map_err(|_| JobError::DeliveryUncertain)?;
            guard
                .commit()
                .await
                .map_err(|_| JobError::DeliveryUncertain)?;
            return Ok(());
        }
        self.digest_defer(job, owner, week).await
    }
    #[cfg(feature = "integration-tests")]
    pub fn with_digest_prepare_gate_for_test(
        mut self,
        reached: std::sync::Arc<tokio::sync::Notify>,
        release: std::sync::Arc<tokio::sync::Semaphore>,
    ) -> Self {
        self.digest_prepared_gate = Some((reached, release));
        self
    }
    #[cfg(feature = "integration-tests")]
    pub fn with_digest_gate_for_test(
        mut self,
        reached: std::sync::Arc<tokio::sync::Notify>,
        release: std::sync::Arc<tokio::sync::Semaphore>,
    ) -> Self {
        self.digest_send_gate = Some((reached, release));
        self
    }
}
