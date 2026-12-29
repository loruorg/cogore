use std::{future::Future, pin::Pin};

use cogore_common::config::{Config, Environment};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::MultiPart,
    transport::smtp::authentication::Credentials,
};

use crate::AuthError;

pub struct EmailMessage {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: String,
    pub unsubscribe: Option<UnsubscribeLink>,
}

/// Only a checked server origin and a signed-token syntax can make these fixed
/// headers. Callers cannot supply names or raw header values.
#[derive(Clone)]
pub struct UnsubscribeLink(String);

impl UnsubscribeLink {
    pub fn new(config: &Config, token: &str) -> Result<Self, AuthError> {
        crate::unsubscribe::syntax(token)?;
        let origin =
            reqwest::Url::parse(&config.public_api_url).map_err(|_| AuthError::NotConfigured)?;
        let local = origin
            .host_str()
            .is_some_and(|host| matches!(host, "localhost" | "127.0.0.1" | "[::1]"));
        if config.public_api_url.len() > 2048
            || config.public_api_url.contains(['\r', '\n'])
            || !(origin.scheme() == "https"
                || config.environment == Environment::Dev && origin.scheme() == "http" && local)
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
            || !origin.username().is_empty()
            || origin.password().is_some()
        {
            return Err(AuthError::NotConfigured);
        }
        Ok(Self(format!(
            "{}/v1/unsubscribe/{token}",
            origin.as_str().trim_end_matches('/')
        )))
    }
    pub fn url(&self) -> &str {
        &self.0
    }
    fn apply(&self, builder: lettre::message::MessageBuilder) -> lettre::message::MessageBuilder {
        use lettre::message::header::{HeaderName, HeaderValue};
        builder
            .raw_header(HeaderValue::new(
                HeaderName::new_from_ascii_str("List-Unsubscribe"),
                format!("<{}>", self.0),
            ))
            .raw_header(HeaderValue::new(
                HeaderName::new_from_ascii_str("List-Unsubscribe-Post"),
                "List-Unsubscribe=One-Click".into(),
            ))
    }
}

pub trait EmailSender: Send + Sync {
    fn send(
        &self,
        message: EmailMessage,
    ) -> Pin<Box<dyn Future<Output = Result<(), AuthError>> + Send + '_>>;
}

/// The sender that `EMAIL_PROVIDER` selects: `cloudflare` posts to the email Worker
/// (crate::email_cloudflare), `smtp` is for local development with Mailpit.
pub fn sender(config: &Config) -> Result<Box<dyn EmailSender>, AuthError> {
    match config.email_provider.as_str() {
        "cloudflare" => Ok(Box::new(crate::email_cloudflare::CloudflareSender::new(
            config,
        )?)),
        "smtp" => Ok(Box::new(SmtpSender::new(config)?)),
        _ => Err(AuthError::NotConfigured),
    }
}

pub struct SmtpSender {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: lettre::message::Mailbox,
}

impl SmtpSender {
    pub fn new(config: &Config) -> Result<Self, AuthError> {
        if !config.smtp_tls && config.environment != Environment::Dev {
            return Err(AuthError::NotConfigured);
        }
        let mut builder = if config.smtp_tls {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.smtp_host)
                .map_err(|_| AuthError::NotConfigured)?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.smtp_host)
        }
        .port(config.smtp_port)
        .timeout(Some(std::time::Duration::from_secs(10)));
        if let (Some(username), Some(password)) = (&config.smtp_username, &config.smtp_password) {
            builder = builder.credentials(Credentials::new(
                username.expose().to_owned(),
                password.expose().to_owned(),
            ));
        }
        Ok(Self {
            transport: builder.build(),
            from: config
                .email_from
                .parse()
                .map_err(|_| AuthError::NotConfigured)?,
        })
    }
}

impl EmailSender for SmtpSender {
    fn send(
        &self,
        message: EmailMessage,
    ) -> Pin<Box<dyn Future<Output = Result<(), AuthError>> + Send + '_>> {
        Box::pin(async move {
            let mut builder = Message::builder()
                .from(self.from.clone())
                .to(message.to.parse().map_err(|_| AuthError::EmailInvalid)?)
                .subject(message.subject);
            if let Some(link) = message.unsubscribe {
                builder = link.apply(builder);
            }
            let letter = builder
                .multipart(MultiPart::alternative_plain_html(
                    message.text,
                    message.html,
                ))
                .map_err(|_| AuthError::Internal)?;
            self.transport
                .send(letter)
                .await
                .map_err(|_| AuthError::Unavailable)?;
            Ok(())
        })
    }
}

pub fn code_message(email: &str, locale: &str, code: &str, link: Option<&str>) -> EmailMessage {
    let (title, expires, ignore, open) = match locale {
        "fr" => (
            "Votre code Cogore",
            "Ce code expire dans 10 minutes.",
            "Si vous ne l’avez pas demandé, ignorez cet e-mail.",
            "Se connecter",
        ),
        "de" => (
            "Dein Cogore-Code",
            "Dieser Code läuft in 10 Minuten ab.",
            "Wenn du ihn nicht angefordert hast, ignoriere diese E-Mail.",
            "Anmelden",
        ),
        "zh" => (
            "你的 Cogore 验证码",
            "此验证码将在 10 分钟后过期。",
            "如果你没有申请此验证码，请忽略此邮件。",
            "登录",
        ),
        "ja" => (
            "Cogore の確認コード",
            "このコードは10分後に期限切れになります。",
            "心当たりがない場合は、このメールを無視してください。",
            "ログイン",
        ),
        "es" => (
            "Tu código de Cogore",
            "Este código caduca en 10 minutos.",
            "Si no lo has solicitado, ignora este correo.",
            "Iniciar sesión",
        ),
        "pt" => (
            "Seu código Cogore",
            "Este código expira em 10 minutos.",
            "Se você não o solicitou, ignore este e-mail.",
            "Entrar",
        ),
        "ko" => (
            "Cogore 인증 코드",
            "이 코드는 10분 후 만료됩니다.",
            "요청하지 않았다면 이 이메일을 무시하세요.",
            "로그인",
        ),
        "it" => (
            "Il tuo codice Cogore",
            "Questo codice scade tra 10 minuti.",
            "Se non lo hai richiesto, ignora questa email.",
            "Accedi",
        ),
        "ru" => (
            "Ваш код Cogore",
            "Срок действия кода: 10 минут.",
            "Если вы не запрашивали код, проигнорируйте это письмо.",
            "Войти",
        ),
        "tr" => (
            "Cogore kodunuz",
            "Bu kod 10 dakika içinde geçersiz olur.",
            "Bu kodu istemediyseniz bu e-postayı yok sayın.",
            "Giriş yap",
        ),
        _ => (
            "Your Cogore code",
            "This code expires in 10 minutes.",
            "If you did not ask for it, ignore this email.",
            "Sign in",
        ),
    };
    let mut text = format!("{title}: {code}\n\n{expires}\n{ignore}\n");
    let mut html = format!(
        "<!doctype html><html lang=\"{locale}\"><body><p>{title}</p><p style=\"font-size:32px;letter-spacing:6px\">{code}</p><p>{expires}</p><p>{ignore}</p>"
    );
    if let Some(link) = link {
        text.push_str(&format!("\n{open}: {link}\n"));
        html.push_str(&format!("<p><a href=\"{link}\">{open}</a></p>"));
    }
    html.push_str("</body></html>");
    EmailMessage {
        unsubscribe: None,
        to: email.to_owned(),
        subject: format!("{title}: {code}"),
        text,
        html,
    }
}

pub fn normalize_email(email: &str) -> Result<String, AuthError> {
    let trimmed = email.trim();
    if trimmed.len() > 254 || trimmed.contains(['\r', '\n']) {
        return Err(AuthError::EmailInvalid);
    }
    let (local, domain) = trimmed.rsplit_once('@').ok_or(AuthError::EmailInvalid)?;
    let normalized = format!("{local}@{}", domain.to_lowercase());
    normalized
        .parse::<lettre::Address>()
        .map_err(|_| AuthError::EmailInvalid)?;
    Ok(normalized)
}

#[cfg(test)]
mod notice_tests {
    use super::*;
    #[test]
    fn unsubscribe_headers_are_fixed_and_origins_cannot_inject_fields() {
        let nonce = crate::crypto::encode(&[1; 32]);
        let token = format!("v1.k1.{nonce}.{nonce}");
        let config = Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("PUBLIC_API_URL".into(), "https://api.cogore.test".into()),
        ])
        .unwrap();
        let link = UnsubscribeLink::new(&config, &token).unwrap();
        let message = link
            .apply(Message::builder())
            .from("Cogore <test@example.com>".parse().unwrap())
            .to("local@example.com".parse().unwrap())
            .subject("Notice")
            .body("Local test".to_string())
            .unwrap();
        assert_eq!(
            message.headers().get_raw("List-Unsubscribe"),
            Some(format!("<https://api.cogore.test/v1/unsubscribe/{token}>").as_str())
        );
        assert_eq!(
            message.headers().get_raw("List-Unsubscribe-Post"),
            Some("List-Unsubscribe=One-Click")
        );
        let bytes = String::from_utf8(message.formatted()).unwrap();
        assert_eq!(bytes.matches("List-Unsubscribe:").count(), 1);
        assert_eq!(bytes.matches("List-Unsubscribe-Post:").count(), 1);
        for origin in [
            "https://api.example/\r\nBcc: x@example.com",
            "https://x.example/path",
            "https://u:p@x.example",
            "https://x.example/?next=x",
            "https://x.example/#x",
            "http://remote.invalid",
        ] {
            let mut bad = config.clone();
            bad.public_api_url = origin.into();
            assert!(UnsubscribeLink::new(&bad, &token).is_err());
        }
        assert!(UnsubscribeLink::new(&config, &format!("{token}\r\nBcc:x")).is_err());
    }
}
