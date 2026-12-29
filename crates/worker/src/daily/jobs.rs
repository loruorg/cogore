use super::*;
use crate::{Job, JobError, Worker};
use cogore_llm::configured::Clients;
use object_store::{Attribute, Attributes, ObjectStore, PutOptions, path::Path as ObjectPath};
use sqlx::Row;
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    date: Date,
    #[serde(default)]
    revision: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<GenerationProgress>,
}
impl Worker {
    pub async fn schedule_daily(&self) -> Result<(), JobError> {
        let date = self.clock.now().date();
        for (kind, target, hour) in [
            ("daily.generate", date + time::Duration::days(7), 3),
            ("daily.requeue", date, 4),
            ("daily.publish", date, 0),
            ("daily.publish", date + time::Duration::days(1), 0),
            ("daily.fallback", date + time::Duration::days(1), 22),
        ] {
            let at = (if kind == "daily.publish" {
                target
            } else {
                date
            })
            .with_hms(hour, 0, 0)
            .map_err(|_| JobError::Invalid)?
            .assume_utc();
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,$2,$3,$4,$5) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(kind).bind(json!({"date":target})).bind(at).bind(format!("{kind}:{target}")).execute(&self.pool).await?;
        }
        Ok(())
    }
    pub(crate) async fn dispatch_daily(&self, job: &Job) -> Result<(), JobError> {
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        match job.kind.as_str() {
            "daily.generate" => self.generate_daily(job, payload.date).await,
            "daily.translate" => self.translate_daily(job, payload).await,
            "daily.fallback" => self.fallback_daily(job, payload.date).await,
            "daily.publish" => self.publish_daily(job, payload.date).await,
            "daily.requeue" => self.requeue_dailies(job).await,
            _ => Err(JobError::Unsupported),
        }
    }
    async fn requeue_dailies(&self, job: &Job) -> Result<(), JobError> {
        let today = self.clock.now().date();
        let mut tx = self.daily_lock(job, today).await?;
        let rows=sqlx::query("SELECT date,COALESCE((gen_meta->>'requeues')::integer,0) AS requeues FROM daily_levels WHERE status='failed' AND date>$1 AND date<=$2 AND COALESCE((gen_meta->>'requeues')::integer,0)<3 FOR UPDATE SKIP LOCKED")
            .bind(today).bind(today+time::Duration::days(6)).fetch_all(&mut *tx).await?;
        for row in rows {
            let date: Date = row.get("date");
            let requeues: i32 = row.get::<i32, _>("requeues") + 1;
            sqlx::query("UPDATE daily_levels SET status='draft',gen_meta=jsonb_set(gen_meta,'{requeues}',to_jsonb($2::integer)) WHERE date=$1")
                .bind(date).bind(requeues).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'daily.generate',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(json!({"date":date})).bind(self.clock.now()).bind(format!("daily.requeue.generate:{date}:{requeues}")).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn daily_source(&self) -> Result<std::sync::Arc<Source>, JobError> {
        let config = self.config.clone();
        self.daily_content
            .get_or_try_init(|| async move {
                tokio::task::spawn_blocking(move || {
                    let path = config
                        .content_pack_path
                        .as_ref()
                        .ok_or(JobError::NotConfigured)?;
                    let mut source = Source::load(Path::new(path))?;
                    if let Some(private) = &config.daily_source_path {
                        source.load_private(Path::new(private))?;
                    }
                    Ok(std::sync::Arc::new(source))
                })
                .await
                .map_err(|_| JobError::Invalid)?
            })
            .await
            .cloned()
    }
    async fn daily_clients(&self) -> Result<Option<(ChatClient, ChatClient, JevClient)>, JobError> {
        if self.config.openrouter_api_key.is_none()
            || self.config.llm_model_generate.is_none()
            || self.config.llm_model_translate.is_none()
        {
            return Ok(None);
        }
        let connection = cogore_common::redis_conn::Redis::connect(
            self.redis.as_ref().ok_or(JobError::NotConfigured)?.clone(),
        )
        .await?;
        let Some(clients) = Clients::new(
            &self.config,
            self.pool.clone(),
            connection,
            self.clock.clone(),
        )
        .map_err(DailyError::from)?
        else {
            return Ok(None);
        };
        Ok(match (clients.generate, clients.translate, clients.jev) {
            (Some(generate), Some(translate), Some(jev)) => Some((generate, translate, jev)),
            _ => None,
        })
    }
    async fn daily_lock(
        &self,
        job: &Job,
        date: Date,
    ) -> Result<sqlx::Transaction<'_, sqlx::Postgres>, JobError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(81734,$1)")
            .bind(date.to_julian_day())
            .execute(&mut *tx)
            .await?;
        let live:Option<Uuid>=sqlx::query_scalar("SELECT id FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 FOR UPDATE")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).fetch_optional(&mut *tx).await?;
        if live.is_none() {
            return Err(JobError::LeaseLost);
        }
        Ok(tx)
    }
    async fn past_dailies(&self, date: Date) -> Result<Vec<Past>, JobError> {
        let rows=sqlx::query("SELECT date,level_spec,texts,gen_meta FROM daily_levels WHERE date<$1 AND date>=$2 AND status IN ('ready','published') ORDER BY date DESC")
            .bind(date).bind(date-time::Duration::days(60)).fetch_all(&self.pool).await?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let spec: LevelSpec = serde_json::from_value(row.get("level_spec")).ok()?;
                let texts: Value = row.get("texts");
                let text: LevelText = serde_json::from_value(texts.get("en")?.clone()).ok()?;
                let meta: Value = row.get("gen_meta");
                Some(Past {
                    date: row.get("date"),
                    world: spec.world,
                    theme: meta["slot"]["theme"].as_str().unwrap_or("").to_owned(),
                    title: text.title,
                    brief: text.brief,
                    concepts: spec.concepts,
                })
            })
            .collect())
    }
    async fn mastery_gaps(&self, source: &Source) -> Result<BTreeMap<String, f64>, JobError> {
        let users: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM users WHERE deleted_at IS NULL AND (banned_until IS NULL OR banned_until <= now())",
        )
        .fetch_one(&self.pool)
        .await?;
        let rows=sqlx::query("SELECT level_ref,sum(power(0.5,GREATEST(0,EXTRACT(EPOCH FROM ($1-updated_at))/86400)/30)*stars/3.0)::float8 AS mastery FROM progress WHERE verified AND stars>0 GROUP BY level_ref").bind(self.clock.now()).fetch_all(&self.pool).await?;
        let values: BTreeMap<String, f64> = rows
            .into_iter()
            .map(|row| (row.get("level_ref"), row.get("mastery")))
            .collect();
        let mut worlds: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        for (level, built) in &source.core.levels {
            let world = serde_json::to_value(built.spec.world)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned();
            let value = worlds.entry(world).or_default();
            value.0 += values.get(level).copied().unwrap_or(0.0);
            value.1 += 1;
        }
        Ok(worlds
            .into_iter()
            .map(|(world, (mastery, count))| {
                (world, 1.0 - mastery / (users.max(1) as f64 * count as f64))
            })
            .collect())
    }
    async fn generate_daily(&self, job: &Job, date: Date) -> Result<(), JobError> {
        if date <= self.clock.now().date() {
            return Err(JobError::Invalid);
        }
        let existing: Option<String> =
            sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
                .bind(date)
                .fetch_optional(&self.pool)
                .await?;
        if existing
            .as_deref()
            .is_some_and(|status| matches!(status, "validated" | "ready" | "published"))
        {
            return Ok(());
        }
        let source = self.daily_source().await?;
        let past = self.past_dailies(date).await?;
        let slot = plan(date, &past, &self.mastery_gaps(&source).await?);
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let mut progress = payload.generation.unwrap_or_else(|| GenerationProgress {
            started_at: self.clock.unix_seconds(),
            ..Default::default()
        });
        let result = if self.clock.unix_seconds() >= progress.started_at.saturating_add(7200) {
            Err(DailyError::Invalid("provider retry window ended"))
        } else if let Some((chat, _, jev)) = self.daily_clients().await? {
            generate(&source, &chat, &jev, &slot, &past, &mut progress).await
        } else {
            Err(DailyError::Invalid("provider is not configured"))
        };
        match result {
            Ok(valid) => {
                self.save_validated(job, date, valid, "llm", Some(slot), None)
                    .await
            }
            Err(error) => {
                let mut tx = self.daily_lock(job, date).await?;
                sqlx::query(
                    "UPDATE jobs SET payload=jsonb_set(payload,'{generation}',$2) WHERE id=$1",
                )
                .bind(job.id)
                .bind(json!(progress))
                .execute(&mut *tx)
                .await?;
                if matches!(&error,DailyError::Provider(error) if error.is_transient()) {
                    tx.commit().await?;
                    return Err(error.into());
                }
                sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'failed','{}',$3,'llm') ON CONFLICT(date) DO UPDATE SET status='failed',gen_meta=daily_levels.gen_meta||EXCLUDED.gen_meta WHERE daily_levels.status IN ('draft','failed')")
                    .bind(number(date)?).bind(date).bind(json!({"slot":slot,"failure":error.to_string(),"generation":progress})).execute(&mut *tx).await?;
                tx.commit().await?;
                Ok(())
            }
        }
    }

    pub(crate) async fn retry_daily_generation(
        &self,
        job: &Job,
        minimum_delay: u64,
    ) -> Result<(), JobError> {
        let date: Date =
            serde_json::from_value(job.payload["date"].clone()).map_err(|_| JobError::Invalid)?;
        let mut tx = self.daily_lock(job, date).await?;
        let payload: Value = sqlx::query_scalar("SELECT payload FROM jobs WHERE id=$1")
            .bind(job.id)
            .fetch_one(&mut *tx)
            .await?;
        let mut payload: Payload =
            serde_json::from_value(payload).map_err(|_| JobError::Invalid)?;
        let progress = payload.generation.as_mut().ok_or(JobError::Invalid)?;
        progress.transient_retries = progress.transient_retries.saturating_add(1);
        let delay = crate::retry_delay(progress.transient_retries.min(10) as i32)
            .min(300)
            .max(minimum_delay.min(7200) as i64);
        let terminal = self.clock.unix_seconds().saturating_add(delay)
            >= progress.started_at.saturating_add(7200);
        let run_at = self.clock.now() + time::Duration::seconds(delay);
        if terminal {
            sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,gen_meta,source) VALUES($1,$2,'failed','{}',$3,'llm') ON CONFLICT(date) DO UPDATE SET status='failed',gen_meta=daily_levels.gen_meta||EXCLUDED.gen_meta WHERE daily_levels.status IN ('draft','failed')")
                .bind(number(date)?).bind(date).bind(json!({"failure":"provider retry window ended","generation":progress})).execute(&mut *tx).await?;
        }
        sqlx::query("UPDATE jobs SET status=$2,run_at=$3,last_error=$4,payload=$5,attempts=GREATEST(0,attempts-1),locked_until=NULL,lease_id=NULL WHERE id=$1")
            .bind(job.id).bind(if terminal {"failed"} else {"pending"}).bind(run_at).bind(if terminal {"Daily provider retry window ended"} else {"Daily provider unavailable"}).bind(json!(payload)).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
    async fn save_validated(
        &self,
        job: &Job,
        date: Date,
        valid: Validated,
        source: &str,
        slot: Option<Slot>,
        reserve: Option<&str>,
    ) -> Result<(), JobError> {
        let revision = Uuid::now_v7();
        let content = self.daily_source().await?;
        let mut meta = json!({"validated":valid,"par":valid.built.par,"slot":slot,"revision":revision,"contentVersion":content.core.content_version});
        if let Some(id) = reserve {
            meta["reserveId"] = json!(id);
            if let Some(texts) = content.reserve_texts.get(id) {
                meta["committedTexts"] = json!(texts);
                meta["committedTextsHash"] = json!(cogore_content::sha256(
                    &serde_json::to_vec(texts).map_err(|_| JobError::Invalid)?
                ));
                meta["textSource"] = json!("committed");
                meta["translationQa"] = json!("not_run");
            }
        }
        let mut tx = self.daily_lock(job, date).await?;
        let changed=sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES($1,$2,'validated',$3,$4,$5,$6) ON CONFLICT(date) DO UPDATE SET status='validated',level_spec=EXCLUDED.level_spec,texts=EXCLUDED.texts,gen_meta=EXCLUDED.gen_meta,source=EXCLUDED.source WHERE daily_levels.status NOT IN ('ready','published')")
            .bind(number(date)?).bind(date).bind(json!(valid.built.spec)).bind(json!({"en":valid.text})).bind(meta).bind(source).execute(&mut *tx).await?.rows_affected();
        if changed == 1 {
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'daily.translate',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(Uuid::now_v7()).bind(json!({"date":date,"revision":revision})).bind(self.clock.now()).bind(format!("daily.translate:{date}:{revision}")).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn fallback_daily(&self, job: &Job, date: Date) -> Result<(), JobError> {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT status FROM daily_levels WHERE date=$1")
                .bind(date)
                .fetch_optional(&self.pool)
                .await?;
        if existing
            .as_deref()
            .is_some_and(|status| matches!(status, "ready" | "published"))
        {
            return Ok(());
        }
        let (id, valid) = self.reserve_candidate(date, true).await?;
        self.save_validated(job, date, valid, "reserve", None, Some(&id))
            .await
    }
    async fn reserve_candidate(
        &self,
        date: Date,
        rotate: bool,
    ) -> Result<(String, Validated), JobError> {
        let source = self.daily_source().await?;
        let recent:Vec<String>=sqlx::query_scalar("SELECT gen_meta->>'reserveId' FROM daily_levels WHERE source='reserve' AND date>=$1 AND gen_meta ? 'reserveId'").bind(date-time::Duration::days(30)).fetch_all(&self.pool).await?;
        let entries: Vec<_> = source.core.daily_reserve.iter().collect();
        if entries.is_empty() {
            return Err(DailyError::Invalid("reserve pool is empty").into());
        }
        let offset = if rotate {
            date.to_julian_day().unsigned_abs() as usize % entries.len()
        } else {
            0
        };
        for index in 0..entries.len() {
            let (id, built) = entries[(index + offset) % entries.len()];
            if recent.contains(id) {
                continue;
            }
            let Some(text) = source.english.daily_reserve.get(id) else {
                continue;
            };
            let (Some(reference), Some(naive)) = (
                built.boards.get(&built.spec.reference.board),
                built.boards.get(&built.spec.naive.board),
            ) else {
                continue;
            };
            let candidate = source
                .reserve_candidates
                .get(id)
                .cloned()
                .unwrap_or_else(|| Candidate {
                    level: built.spec.clone(),
                    reference_board: reference.clone(),
                    naive_board: naive.clone(),
                    text: text.clone(),
                    reference_checkpoints: vec![],
                    naive_checkpoints: vec![],
                });
            let cloned = source.clone();
            if let Ok(Ok(valid)) =
                tokio::task::spawn_blocking(move || validate(&cloned, candidate)).await
            {
                return Ok((id.clone(), valid));
            }
        }
        Err(DailyError::Invalid("no unused reserve passes validation").into())
    }
    async fn translate_daily(&self, job: &Job, payload: Payload) -> Result<(), JobError> {
        let row = sqlx::query("SELECT status,gen_meta FROM daily_levels WHERE date=$1")
            .bind(payload.date)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(JobError::Invalid)?;
        if row.get::<String, _>("status") != "validated" {
            return Ok(());
        }
        let mut meta: Value = row.get("gen_meta");
        if meta["revision"] != json!(payload.revision) {
            return Ok(());
        }
        let valid: Validated =
            serde_json::from_value(meta["validated"].clone()).map_err(|_| JobError::Invalid)?;
        let source = self.daily_source().await?;
        let glossaries = self
            .config
            .glossary_path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<BTreeMap<Locale, Value>>(&bytes).ok())
            .unwrap_or_default();
        // Committed reserve texts need a current proof. Authored text is not approval.
        let committed: Option<BTreeMap<Locale, LevelText>> = meta
            .get("committedTexts")
            .map(|value| serde_json::from_value(value.clone()))
            .transpose()
            .map_err(|_| JobError::Invalid)?;
        if let Some(texts) = &committed
            && (texts.len() != Locale::ALL.len()
                || Locale::ALL.iter().any(|locale| !texts.contains_key(locale))
                || meta["committedTextsHash"]
                    != json!(cogore_content::sha256(
                        &serde_json::to_vec(texts).map_err(|_| JobError::Invalid)?
                    )))
        {
            return Err(JobError::Invalid);
        }
        let clients = if committed.is_none() {
            self.daily_clients().await?
        } else {
            None
        };
        let reviewed: BTreeMap<Locale, LevelText> = meta
            .get("manualTexts")
            .map(|value| serde_json::from_value(value.clone()))
            .transpose()
            .map_err(|_| JobError::Invalid)?
            .unwrap_or_default();
        let translated = if committed.is_some() {
            source.reserve_publication(
                meta["reserveId"].as_str().ok_or(JobError::Invalid)?,
                &valid,
                &glossaries,
            )?
        } else {
            translate(
                clients.as_ref().map(|(_, chat, _)| chat),
                clients.as_ref().map(|(_, _, jev)| jev),
                &valid.built.spec,
                &valid.text,
                &glossaries,
                &reviewed,
            )
            .await?
        };
        let assets = self.daily_assets(&source, &valid, &translated).await?;
        meta["packUrls"] = json!(assets);
        meta["reviewLocales"] = json!(translated.review);
        meta["translationProofs"] = json!(translated.proofs);
        meta["translationStop"] = json!(translated.stop_reason);
        if committed.is_some() {
            meta["translationQa"] = json!(if translated.proofs.is_empty() {
                "not_run"
            } else {
                "current_proofs"
            });
        }
        let mut tx = self.daily_lock(job, payload.date).await?;
        sqlx::query("UPDATE daily_levels SET status='ready',texts=$2,gen_meta=$3 WHERE date=$1 AND status='validated' AND gen_meta->'revision'=$4")
            .bind(payload.date).bind(json!(translated.texts)).bind(meta).bind(json!(payload.revision)).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
    async fn daily_assets(
        &self,
        source: &Source,
        valid: &Validated,
        texts: &Translated,
    ) -> Result<BTreeMap<String, String>, JobError> {
        let store = self.public.as_ref().ok_or(JobError::NotConfigured)?;
        let mut core = source.core.clone();
        let mut built = valid.built.clone();
        built.boards.clear();
        core.levels = BTreeMap::from([(built.spec.id.clone(), built)]);
        core.challenges.clear();
        core.daily_reserve.clear();
        core.duel_pool.clear();
        let core_bytes = serde_json::to_vec(&core).map_err(|_| JobError::Invalid)?;
        let mut blobs = BTreeMap::from([("core".to_owned(), ("json", core_bytes))]);
        for (locale, text) in &texts.texts {
            if texts.review.contains(locale) {
                continue;
            }
            let locale_id = serde_json::to_value(locale)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned();
            let pack = LocalePack {
                schema: 1,
                content_version: core.content_version.clone(),
                locale: *locale,
                levels: BTreeMap::from([(valid.built.spec.id.clone(), text.clone())]),
                challenges: BTreeMap::new(),
                bosses: None,
                concepts: BTreeMap::new(),
                comparisons: BTreeMap::new(),
                daily_reserve: BTreeMap::new(),
            };
            blobs.insert(
                locale_id.clone(),
                (
                    "json",
                    serde_json::to_vec(&pack).map_err(|_| JobError::Invalid)?,
                ),
            );
            if *locale != Locale::En {
                let preview =
                    cogore_render::board_svg(&valid.built.spec.given, &core.catalog, &text.title)
                        .map_err(|_| JobError::Invalid)?;
                let og = cogore_render::og_svg_for_locale(
                    &valid.built.spec.given,
                    &core.catalog,
                    &text.title,
                    &valid.built.spec.id,
                    *locale,
                )
                .map_err(|_| JobError::Invalid)?;
                blobs.insert(
                    format!("preview-{locale_id}"),
                    ("svg", preview.into_bytes()),
                );
                blobs.insert(
                    format!("og-{locale_id}"),
                    (
                        "png",
                        cogore_render::png_for_locale(&og, *locale)
                            .map_err(|_| JobError::Invalid)?,
                    ),
                );
            }
        }
        let preview =
            cogore_render::board_svg(&valid.built.spec.given, &core.catalog, &valid.text.title)
                .map_err(|_| JobError::Invalid)?;
        let og = cogore_render::og_svg(
            &valid.built.spec.given,
            &core.catalog,
            &valid.text.title,
            "Daily board",
        )
        .map_err(|_| JobError::Invalid)?;
        blobs.insert("preview".into(), ("svg", preview.into_bytes()));
        blobs.insert(
            "og".into(),
            (
                "png",
                cogore_render::png(&og).map_err(|_| JobError::Invalid)?,
            ),
        );
        let mut urls = BTreeMap::new();
        for (name, (extension, bytes)) in blobs {
            let hash = cogore_content::sha256(&bytes);
            let key = format!("daily/{hash}/{name}.{extension}");
            let mut attributes = Attributes::new();
            attributes.insert(
                Attribute::ContentType,
                match extension {
                    "svg" => "image/svg+xml",
                    "png" => "image/png",
                    _ => "application/json",
                }
                .into(),
            );
            attributes.insert(
                Attribute::CacheControl,
                "public, max-age=31536000, immutable".into(),
            );
            store
                .put_opts(
                    &ObjectPath::from(key.clone()),
                    bytes.into(),
                    PutOptions {
                        attributes,
                        ..Default::default()
                    },
                )
                .await?;
            urls.insert(
                name,
                format!(
                    "{}/{}",
                    self.config.public_cdn_url.trim_end_matches('/'),
                    key
                ),
            );
        }
        Ok(urls)
    }
    async fn emergency_reserve(&self, job: &Job, date: Date) -> Result<(), JobError> {
        let (reserve, valid) = match self.reserve_candidate(date, false).await {
            Ok(candidate) => candidate,
            Err(error) => {
                // Another worker can publish between the first read and reserve selection.
                let ready: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM daily_levels WHERE date=$1 AND status IN ('ready','published'))")
                    .bind(date).fetch_one(&self.pool).await?;
                if ready {
                    return Ok(());
                }
                return Err(error);
            }
        };
        let source = self.daily_source().await?;
        let glossaries = self
            .config
            .glossary_path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<BTreeMap<Locale, Value>>(&bytes).ok())
            .unwrap_or_default();
        let translated = source.reserve_publication(&reserve, &valid, &glossaries)?;
        let assets = self.daily_assets(&source, &valid, &translated).await?;
        let at = self.clock.now();
        let meta = json!({"validated":valid,"par":valid.built.par,"revision":Uuid::now_v7(),
            "contentVersion":source.core.content_version,"reserveId":reserve,"packUrls":assets,
            "textSource":"committed","translationQa":if translated.proofs.is_empty() {"not_run"} else {"current_proofs"},
            "translationProofs":translated.proofs,"reviewLocales":translated.review,
            "emergencyReserve":true,"alert":{"kind":"daily.reserve_published","at":at.to_string(),"reviewRequired":true}});
        let mut tx = self.daily_lock(job, date).await?;
        let changed = sqlx::query("INSERT INTO daily_levels(n,date,status,level_spec,texts,gen_meta,source) VALUES($1,$2,'ready',$3,$4,$5,'reserve') ON CONFLICT(date) DO UPDATE SET status='ready',level_spec=EXCLUDED.level_spec,texts=EXCLUDED.texts,gen_meta=EXCLUDED.gen_meta,source='reserve' WHERE daily_levels.status NOT IN ('ready','published')")
            .bind(number(date)?).bind(date).bind(json!(valid.built.spec)).bind(json!(translated.texts)).bind(meta).execute(&mut *tx).await?.rows_affected();
        tx.commit().await?;
        if changed == 1 {
            tracing::warn!(kind="daily.reserve_published", %date, reserve_id=%reserve, "Daily used an emergency reserve. Operator review is required.");
        }
        Ok(())
    }
    async fn publish_daily(&self, job: &Job, date: Date) -> Result<(), JobError> {
        if date > self.clock.now().date() {
            return Err(JobError::Invalid);
        }
        let ready: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM daily_levels WHERE date=$1 AND status IN ('ready','published'))")
            .bind(date).fetch_one(&self.pool).await?;
        if !ready {
            self.emergency_reserve(job, date).await?;
        }
        let mut tx = self.daily_lock(job, date).await?;
        let row =
            sqlx::query("SELECT n,status,gen_meta FROM daily_levels WHERE date=$1 FOR UPDATE")
                .bind(date)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(DailyError::Invalid("daily is absent"))?;
        let status: String = row.get("status");
        if !matches!(status.as_str(), "ready" | "published") {
            return Err(DailyError::Invalid("daily is not ready").into());
        }
        let meta: Value = row.get("gen_meta");
        if !meta["packUrls"]["core"].is_string() {
            return Err(JobError::Invalid);
        }
        sqlx::query("UPDATE daily_levels SET status='published' WHERE date=$1 AND status='ready'")
            .bind(date)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        if date == self.clock.now().date()
            && let Some(redis) = &self.redis
        {
            let ttl = ((self.clock.now().date() + time::Duration::days(1))
                .midnight()
                .assume_utc()
                - self.clock.now())
            .whole_seconds()
            .max(1);
            let _: () = redis::cmd("SET")
                .arg(format!("{}:daily:today", self.namespace))
                .arg(
                    json!({"n":row.get::<i32,_>("n"),"date":date,"packUrls":meta["packUrls"]})
                        .to_string(),
                )
                .arg("EX")
                .arg(ttl)
                .query_async(&mut redis.get_multiplexed_async_connection().await?)
                .await?;
        }
        Ok(())
    }
}
fn number(date: Date) -> Result<i32, JobError> {
    // A permanent key, stable across deployments and retries. The first public board is 289,
    // so this is not a count of boards: show the date to people.
    let epoch = time::macros::date!(2026 - 01 - 01);
    let n = (date - epoch).whole_days() + 1;
    i32::try_from(n)
        .ok()
        .filter(|n| *n > 0)
        .ok_or(JobError::Invalid)
}
