//! Shared API/worker card storage. Image keys are immutable and contain no player identity.
use crate::{Job, JobError, Worker};
use cogore_render::card::CardInput;
use object_store::{
    Attribute, Attributes, ObjectStore, ObjectStoreExt, PutMode, PutOptions, path::Path,
};
use sqlx::Row;

impl Worker {
    /// Hold the real render slots to test the HTTP deadline with local storage.
    #[cfg(feature = "integration-tests")]
    pub async fn hold_card_renderers_for_test(&self) -> tokio::sync::OwnedSemaphorePermit {
        self.card_renders
            .clone()
            .acquire_many_owned(2)
            .await
            .expect("render semaphore is open")
    }

    /// Preview work shares the two render slots and does not queue unbounded readers.
    pub async fn preview_card(&self, card: CardInput) -> Result<String, JobError> {
        let permit = self
            .card_renders
            .clone()
            .try_acquire_owned()
            .map_err(|_| JobError::NotConfigured)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            card.svg()
        })
        .await
        .map_err(|_| JobError::Invalid)?
        .map_err(|_| JobError::Invalid)
    }

    pub async fn store_card(&self, card: CardInput) -> Result<String, JobError> {
        let card = card.checked().map_err(|_| JobError::Invalid)?;
        let store = self.public.as_ref().ok_or(JobError::NotConfigured)?;
        let key = card.key().map_err(|_| JobError::Invalid)?;
        let path = Path::from(key.clone());
        match store.head(&path).await {
            Ok(_) => return Ok(key),
            Err(object_store::Error::NotFound { .. }) => (),
            Err(error) => return Err(error.into()),
        }
        let permit = self
            .card_renders
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| JobError::Invalid)?;
        let bytes = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            card.png()
        })
        .await
        .map_err(|_| JobError::Invalid)?
        .map_err(|_| JobError::Invalid)?;
        let mut attributes = Attributes::new();
        attributes.insert(Attribute::ContentType, "image/png".into());
        attributes.insert(
            Attribute::CacheControl,
            "public, max-age=31536000, immutable".into(),
        );
        match store
            .put_opts(
                &path,
                bytes.into(),
                PutOptions {
                    mode: PutMode::Create,
                    attributes,
                    ..Default::default()
                },
            )
            .await
        {
            Ok(_) | Err(object_store::Error::AlreadyExists { .. }) => Ok(key),
            Err(error) => Err(error.into()),
        }
    }
    pub(crate) async fn render_share_card(&self, job: &Job) -> Result<(), JobError> {
        let share = job
            .payload
            .get("shareId")
            .and_then(serde_json::Value::as_str)
            .filter(|id| id.len() == 12 && id.bytes().all(|c| c.is_ascii_alphanumeric()))
            .ok_or(JobError::Invalid)?;
        let Some(row) = sqlx::query("SELECT snapshot FROM shares WHERE id=$1")
            .bind(share)
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(());
        };
        let snapshot: serde_json::Value = row.get("snapshot");
        let card: CardInput =
            serde_json::from_value(snapshot.get("card").cloned().ok_or(JobError::Invalid)?)
                .map_err(|_| JobError::Invalid)?;
        let key = self.store_card(card).await?;
        let mut tx = self.pool.begin().await?;
        let active: Option<bool> = sqlx::query_scalar("SELECT true FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 FOR UPDATE")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).fetch_optional(&mut *tx).await?;
        if active != Some(true) {
            return Err(JobError::LeaseLost);
        }
        sqlx::query("UPDATE shares SET og_key=$2 WHERE id=$1")
            .bind(share)
            .bind(key)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
