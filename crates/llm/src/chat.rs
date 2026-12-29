use crate::{
    Error, Transport,
    ledger::{CallTag, Slice},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Upper prices across the configured primary and fallback models, in USD per million tokens.
#[derive(Clone, Copy)]
pub struct TokenPrices {
    pub input: f64,
    pub output: f64,
}
#[derive(Clone)]
pub struct ChatClient {
    transport: Transport,
    url: reqwest::Url,
    models: Vec<String>,
    prices: TokenPrices,
    price_cap: bool,
    slice: Option<Slice>,
}
pub struct ChatRequest<'a> {
    pub purpose: &'a str,
    pub schema_name: &'a str,
    pub schema: Value,
    /// Trusted task text. Do not include user identity or another player's text.
    pub instructions: &'a str,
    /// Construct from task-specific data that excludes user labels and identity fields.
    pub input: Value,
    pub max_output_tokens: u32,
}
/// A request in three messages. Requests with the same `system` and `prefix`
/// text start with the same bytes, so the provider can reuse its prompt cache.
/// The part that changes goes last, in `task`.
pub struct CachedChatRequest<'a> {
    pub purpose: &'a str,
    pub schema_name: &'a str,
    pub schema: Value,
    /// Trusted task text.
    pub system: &'a str,
    /// The shared part. Callers must filter any player text first.
    pub prefix: &'a str,
    pub task: &'a str,
    pub max_output_tokens: u32,
    pub tag: CallTag,
}
impl ChatClient {
    pub fn new(
        transport: Transport,
        base_url: &str,
        models: Vec<String>,
        prices: TokenPrices,
    ) -> Result<Self, Error> {
        if models.is_empty()
            || models.len() > 8
            || models.iter().any(|s| s.is_empty() || s.len() > 200)
            || ![prices.input, prices.output]
                .iter()
                .all(|p| p.is_finite() && (0.0..=1000.).contains(p))
        {
            return Err(Error::Config);
        }
        let url = transport.endpoint(&format!(
            "{}/chat/completions",
            base_url.trim_end_matches('/')
        ))?;
        Ok(Self {
            transport,
            url,
            models,
            prices,
            price_cap: false,
            slice: None,
        })
    }
    /// OpenRouter routes only to providers at or under the configured prices,
    /// and the model does not spend output tokens on hidden reasoning.
    pub fn with_price_cap(mut self) -> Self {
        self.price_cap = true;
        self
    }
    /// Every call of this client must also fit in the budget slice.
    pub fn with_slice(mut self, slice: Slice) -> Self {
        self.slice = Some(slice);
        self
    }
    pub async fn complete_cached<T: DeserializeOwned>(
        &self,
        request: CachedChatRequest<'_>,
    ) -> Result<T, Error> {
        let schema = crate::schema::StrictSchema::new(request.schema)?;
        let body = self.wire(
            cached_messages(request.system, request.prefix, request.task),
            request.schema_name,
            request.max_output_tokens,
            &schema,
        )?;
        let tag = CallTag {
            slice: self.slice,
            ..request.tag
        };
        self.send(
            request.purpose,
            request.max_output_tokens,
            tag,
            body,
            schema,
        )
        .await
    }
    fn wire(
        &self,
        messages: Value,
        schema_name: &str,
        max_output_tokens: u32,
        schema: &crate::schema::StrictSchema,
    ) -> Result<Value, Error> {
        if max_output_tokens == 0
            || max_output_tokens > 32_768
            || schema_name.is_empty()
            || schema_name.len() > 64
            || !schema_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(Error::Request);
        }
        let mut body = json!({"model":self.models[0],"messages":messages,
            "max_tokens":max_output_tokens,
            "response_format":{"type":"json_schema","json_schema":{"name":schema_name,"strict":true,"schema":schema.wire()}}});
        if self.url.host_str() == Some("openrouter.ai") {
            openrouter_fields(
                &mut body,
                &self.models,
                self.price_cap.then_some(self.prices),
            );
        }
        Ok(body)
    }
    pub async fn complete<T: DeserializeOwned>(
        &self,
        request: ChatRequest<'_>,
    ) -> Result<T, Error> {
        let schema = crate::schema::StrictSchema::new(request.schema)?;
        let messages = json!([{"role":"system","content":request.instructions},{"role":"user","content":serde_json::to_string(&request.input).map_err(|_|Error::Request)?}]);
        let body = self.wire(
            messages,
            request.schema_name,
            request.max_output_tokens,
            &schema,
        )?;
        let tag = CallTag {
            slice: self.slice,
            code_session: None,
        };
        self.send(
            request.purpose,
            request.max_output_tokens,
            tag,
            body,
            schema,
        )
        .await
    }
    async fn send<T: DeserializeOwned>(
        &self,
        purpose: &str,
        max_output_tokens: u32,
        tag: CallTag,
        body: Value,
        schema: crate::schema::StrictSchema,
    ) -> Result<T, Error> {
        // One input token per UTF-8 byte plus a framing allowance is a conservative bound.
        let input_bound = serde_json::to_vec(&body).map_err(|_| Error::Request)?.len() + 4096;
        let reserve = ((input_bound as f64 * self.prices.input)
            + (max_output_tokens as f64 * self.prices.output))
            .ceil()
            .max(1.) as i64;
        self.transport
            .post(
                &self.url,
                purpose,
                &self.models[0],
                reserve,
                tag,
                self.prices,
                body,
                |response| {
                    let choices = response["choices"]
                        .as_array()
                        .filter(|c| c.len() == 1)
                        .ok_or(Error::Response)?;
                    if choices[0]["finish_reason"] != "stop"
                        || !choices[0]["message"]["refusal"].is_null()
                    {
                        return Err(Error::Response);
                    }
                    let content = choices[0]["message"]["content"]
                        .as_str()
                        .ok_or(Error::Response)?;
                    let value: Value =
                        serde_json::from_str(content).map_err(|_| Error::Response)?;
                    serde_json::from_value(schema.restore(value)?).map_err(|_| Error::Response)
                },
            )
            .await
    }
}

/// The fixed message order of a cached request: system, shared prefix, task.
pub fn cached_messages(system: &str, prefix: &str, task: &str) -> Value {
    json!([{"role":"system","content":system},{"role":"user","content":prefix},{"role":"user","content":task}])
}

/// Routing fields that only OpenRouter receives. Every request asks for
/// providers that keep no data. A price cap also turns hidden reasoning off,
/// so the output limit holds the answer only.
fn openrouter_fields(body: &mut Value, models: &[String], price_cap: Option<TokenPrices>) {
    body["models"] = json!(models);
    body["provider"] = json!({"data_collection":"deny","require_parameters":true,"zdr":true});
    if let Some(prices) = price_cap {
        body["provider"]["max_price"] = json!({"prompt":prices.input,"completion":prices.output});
        body["reasoning"] = json!({"effort":"none"});
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_cap_adds_max_price_and_turns_reasoning_off() {
        let models = vec!["model/a".to_owned()];
        let mut plain = json!({});
        openrouter_fields(&mut plain, &models, None);
        assert_eq!(plain["provider"]["data_collection"], "deny");
        assert_eq!(plain["provider"]["zdr"], true);
        assert!(plain["provider"].get("max_price").is_none());
        assert!(plain.get("reasoning").is_none());
        let mut capped = json!({});
        openrouter_fields(&mut capped, &models, Some(crate::code_review::PRICES));
        assert_eq!(
            capped["provider"]["max_price"],
            json!({"prompt":0.09,"completion":0.5})
        );
        assert_eq!(capped["provider"]["data_collection"], "deny");
        assert_eq!(capped["reasoning"], json!({"effort":"none"}));
    }
}
