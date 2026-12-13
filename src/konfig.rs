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
    pub regnskapssjef_url: Option<String>,
    pub regnskapssjef_token: Option<String>,
    /// Domenet passkeyene bindes til (RP-id), for eksempel `kode15.app`.
    pub passkey_rp_id: Option<String>,
    /// Adressen nettleseren bruker. Mangler den, brukes `BASE_URL`.
    pub passkey_origin: Option<String>,
    /// SMS-koden får linja `@vert #kode`. Av til den er prøvd hos
    /// operatørene: SMS med domenenavn kan stoppes.
    pub sms_domene: bool,
}

fn valgfri(navn: &str) -> Option<String> {
    std::env::var(navn)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Bitvordr leverer hemmeligheter som filer. `<NAVN>_FIL` peker på fila;
/// uten den leses `<NAVN>` fra miljøet. En fil som mangler er en feil.
fn hemmelighet(navn: &str) -> Result<Option<String>, String> {
    match valgfri(&format!("{navn}_FIL")) {
        Some(sti) => std::fs::read_to_string(&sti)
            .map(|v| Some(v.trim().to_string()).filter(|v| !v.is_empty()))
            .map_err(|e| format!("{navn}_FIL kan ikke leses ({sti}): {e}")),
        None => Ok(valgfri(navn)),
    }
}

/// Setter passordet inn i en `DATABASE_URL` uten passord.
fn med_passord(url: &str, passord: &str) -> Result<String, String> {
    let (skjema, rest) = url.split_once("://").ok_or("DATABASE_URL mangler «://»")?;
    let (bruker, vert) = rest.split_once('@').ok_or("DATABASE_URL mangler bruker")?;
    if bruker.contains(':') {
        return Err("DATABASE_URL har passord, og DATABASE_PASSORD er også satt".into());
    }
    let kodet: String = passord
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    Ok(format!("{skjema}://{bruker}:{kodet}@{vert}"))
}

impl Konfig {
    pub fn fra_miljo() -> Result<Konfig, String> {
        let database_url =
            valgfri("DATABASE_URL").ok_or_else(|| "DATABASE_URL er ikke satt".to_string())?;
        let database_url = match hemmelighet("DATABASE_PASSORD")? {
            Some(passord) => med_passord(&database_url, &passord)?,
            None => database_url,
        };
        Ok(Konfig {
            database_url,
            base_url: valgfri("BASE_URL"),
            // Mangler variabelen, er cookien Secure.
            cookie_secure: valgfri("COOKIE_SECURE").as_deref() != Some("false"),
            // Mangler variabelen, sendes ingen SMS.
            sms_aktiv: valgfri("SMS_AKTIV").as_deref() == Some("true"),
            gatewayapi_token: hemmelighet("GATEWAYAPI_TOKEN")?,
            sms_sender: valgfri("SMS_SENDER"),
            tjeneste_token: hemmelighet("TJENESTE_TOKEN")?,
            nokkel_url: valgfri("NOKKEL_URL"),
            nokkel_token: valgfri("NOKKEL_TOKEN"),
            regnskapssjef_url: valgfri("REGNSKAPSSJEF_URL"),
            regnskapssjef_token: hemmelighet("REGNSKAPSSJEF_TOKEN")?,
            passkey_rp_id: valgfri("PASSKEY_RP_ID"),
            passkey_origin: valgfri("PASSKEY_ORIGIN"),
            sms_domene: valgfri("SMS_DOMENE").as_deref() == Some("true"),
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
            .field("sms_domene", &self.sms_domene)
            .field("gatewayapi_token_satt", &self.gatewayapi_token.is_some())
            .field("sms_sender_satt", &self.sms_sender.is_some())
            .field("tjeneste_token_satt", &self.tjeneste_token.is_some())
            .field("nokkel_url_satt", &self.nokkel_url.is_some())
            .field("nokkel_token_satt", &self.nokkel_token.is_some())
            .field("regnskapssjef_url_satt", &self.regnskapssjef_url.is_some())
            .field("regnskapssjef_token_satt", &self.regnskapssjef_token.is_some())
            .field("passkey_rp_id", &self.passkey_rp_id)
            .field("passkey_origin", &self.passkey_origin)
            .finish()
    }
}

#[cfg(test)]
mod tester {
    use super::med_passord;

    #[test]
    fn passordet_settes_inn_og_kodes() {
        assert_eq!(
            med_passord("postgres://kontakter@postgres:5432/kontakter", "a b/c@d").unwrap(),
            "postgres://kontakter:a%20b%2Fc%40d@postgres:5432/kontakter"
        );
    }

    #[test]
    fn to_passord_er_en_feil() {
        assert!(med_passord("postgres://k:x@postgres/k", "y").is_err());
    }
}
