use crate::{ChatClient, Error, JevClient, Ledger, Transport, chat::TokenPrices};
use cogore_common::{
    clock::Clock,
    config::{Config, Secret},
};
use std::sync::Arc;

#[derive(Clone)]
pub struct Clients {
    pub generate: Option<ChatClient>,
    pub translate: Option<ChatClient>,
    pub hint: Option<ChatClient>,
    /// Code practice review. The model, price cap and budget slice are fixed in
    /// `code_review`, so the cost bound per session holds.
    pub code_review: Option<ChatClient>,
    pub jev: Option<JevClient>,
}
impl Clients {
    pub fn jev_enabled(config: &Config) -> Result<bool, Error> {
        let url =
            crate::transport::jev_endpoint(&config.jev_base_url, &config.llm_allow_http_hosts)?;
        Ok(url.host_str() != Some("openrouter.ai")
            || config.jev_api_key.is_some()
            || config.openrouter_api_key.is_some())
    }
    pub fn new(
        config: &Config,
        pool: sqlx::PgPool,
        redis: cogore_common::redis_conn::Redis,
        clock: Arc<dyn Clock>,
    ) -> Result<Option<Self>, Error> {
        let jev_url =
            crate::transport::jev_endpoint(&config.jev_base_url, &config.llm_allow_http_hosts)?;
        let jev_key = jev_key(config, &jev_url);
        let jev_enabled = Self::jev_enabled(config)?;
        if config.openrouter_api_key.is_none() && !jev_enabled {
            return Ok(None);
        }
        let ledger = Ledger::new(
            pool,
            redis,
            config.redis_namespace.clone(),
            clock,
            config.llm_daily_budget_usd,
        )?;
        let transport = config
            .openrouter_api_key
            .as_ref()
            .map(|key| {
                Transport::configured(
                    Some(key.expose().to_owned()),
                    ledger.clone(),
                    config.llm_allow_http_hosts.clone(),
                )
            })
            .transpose()?;
        let chat =
            |model: &Option<String>, fallbacks: &[String]| -> Result<Option<ChatClient>, Error> {
                let Some(transport) = &transport else {
                    return Ok(None);
                };
                model
                    .as_ref()
                    .map(|model| {
                        ChatClient::new(
                            transport.clone(),
                            &config.openrouter_base_url,
                            std::iter::once(model.clone())
                                .chain(fallbacks.iter().cloned())
                                .collect(),
                            TokenPrices {
                                input: config.llm_input_price_ceiling,
                                output: config.llm_output_price_ceiling,
                            },
                        )
                    })
                    .transpose()
            };
        Ok(Some(Self {
            generate: chat(
                &config.llm_model_generate,
                &config.llm_fallback_models_generate,
            )?,
            translate: chat(
                &config.llm_model_translate,
                &config.llm_fallback_models_translate,
            )?,
            hint: chat(&config.llm_model_hint, &config.llm_fallback_models_hint)?,
            code_review: transport
                .as_ref()
                .map(|transport| {
                    ChatClient::new(
                        transport.clone(),
                        &config.openrouter_base_url,
                        vec![crate::code_review::MODEL.into()],
                        crate::code_review::PRICES,
                    )
                    .map(|client| {
                        client
                            .with_price_cap()
                            .with_slice(crate::code_review::SLICE)
                    })
                })
                .transpose()?,
            jev: if jev_enabled {
                Some(JevClient::new(
                    Transport::configured(
                        jev_key.map(|key| key.expose().to_owned()),
                        ledger,
                        config.llm_allow_http_hosts.clone(),
                    )?,
                    jev_url.as_str(),
                    config.jev_model.clone(),
                    config.jev_input_price_ceiling,
                )?)
            } else {
                None
            },
        }))
    }
}

fn jev_key<'a>(config: &'a Config, url: &reqwest::Url) -> Option<&'a Secret> {
    config.jev_api_key.as_ref().or_else(|| {
        if url.host_str() == Some("openrouter.ai") {
            config.openrouter_api_key.as_ref()
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_exact_openrouter_host_can_use_the_chat_key() {
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("OPENROUTER_API_KEY".into(), "local-chat-key".into()),
        ])
        .unwrap();
        let trusted = reqwest::Url::parse("https://openrouter.ai/api/alpha/decisions").unwrap();
        assert_eq!(
            jev_key(&config, &trusted).unwrap().expose(),
            "local-chat-key"
        );
        for url in [
            "https://openrouter.ai.other.test/",
            "https://jev.example/",
            "http://localhost:8000/",
        ] {
            assert!(jev_key(&config, &reqwest::Url::parse(url).unwrap()).is_none());
        }
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("OPENROUTER_API_KEY".into(), "local-chat-key".into()),
            ("JEV_API_KEY".into(), "local-jev-key".into()),
        ])
        .unwrap();
        assert_eq!(
            jev_key(&config, &trusted).unwrap().expose(),
            "local-jev-key"
        );
    }
}
