//! Leser miljøvariablene. Skriver aldri ut `DATABASE_URL` eller tokenene.

use std::fmt;

#[derive(Clone)]
pub struct Konfig {
    pub database_url: String,
    pub base_url: Option<String>,
    pub cookie_secure: bool,
    pub sms_aktiv: bool,
    pub gatewayapi_token: Option<String>,
    pub sms_sender: Option<String>,
    pub tjeneste_token: Option<String>,
    pub nokkel_url: Option<String>,
    pub nokkel_token: Option<String>,
}

fn valgfri(navn: &str) -> Option<String> {
    std::env::var(navn)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

impl Konfig {
    pub fn fra_miljo() -> Result<Konfig, String> {
        let database_url =
            valgfri("DATABASE_URL").ok_or_else(|| "DATABASE_URL er ikke satt".to_string())?;
        Ok(Konfig {
            database_url,
            base_url: valgfri("BASE_URL"),
            // Mangler variabelen, er cookien Secure.
            cookie_secure: valgfri("COOKIE_SECURE").as_deref() != Some("false"),
            // Mangler variabelen, sendes ingen SMS.
            sms_aktiv: valgfri("SMS_AKTIV").as_deref() == Some("true"),
            gatewayapi_token: valgfri("GATEWAYAPI_TOKEN"),
            sms_sender: valgfri("SMS_SENDER"),
            tjeneste_token: valgfri("TJENESTE_TOKEN"),
            nokkel_url: valgfri("NOKKEL_URL"),
            nokkel_token: valgfri("NOKKEL_TOKEN"),
        })
    }
}

// Debug viser bare om hemmelighetene er satt, aldri verdiene.
impl fmt::Debug for Konfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Konfig")
            .field("database_url", &"<skjult>")
            .field("base_url", &self.base_url)
            .field("cookie_secure", &self.cookie_secure)
            .field("sms_aktiv", &self.sms_aktiv)
            .field("gatewayapi_token_satt", &self.gatewayapi_token.is_some())
            .field("sms_sender_satt", &self.sms_sender.is_some())
            .field("tjeneste_token_satt", &self.tjeneste_token.is_some())
            .field("nokkel_url_satt", &self.nokkel_url.is_some())
            .field("nokkel_token_satt", &self.nokkel_token.is_some())
            .finish()
    }
}
