//! Kommandolinjen: `tjeneste superadmin`, `tjeneste klient`,
//! `tjeneste rettighet`, `tjeneste rolle` og `tjeneste skjema` (lesende).
//!
//! `klient`, `rettighet` og `rolle` brukes av agenten som kobler en Drengr
//! til innloggingen. Alt som endrer noe, krever `--av <drengr>`: Drengr'en
//! agenten arbeider i. Det står i loggen og i Tilgangsstyring.

use std::process::ExitCode;

use crate::{db, hendelse, innlogging::FIRMA, konfig::Konfig, normaliser};

/// `tjeneste superadmin "<navn>" <mobil>`: super admin i KODE15 AS. Lager
/// firmaet hvis det mangler. Finnes nummeret i et annet firma, hører
/// personen etterpå til begge. Utskriften har ID-ene, aldri nummeret.
pub async fn admin(navn: &str, mobil: &str) -> ExitCode {
    let navn = navn.trim();
    if navn.is_empty() {
        eprintln!("Navnet mangler.");
        return ExitCode::from(1);
    }
    let mobil = match normaliser::mobil(mobil) {
        Ok(m) => m,
        Err(f) => {
            eprintln!("{}", f.melding);
            return ExitCode::from(1);
        }
    };
    let konfig = match Konfig::fra_miljo() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let pool = match db::koble(&konfig.database_url).await {
        Ok(p) => p,
        Err(_) => {
            eprintln!("Kunne ikke koble til databasen.");
            return ExitCode::from(1);
        }
    };
    if db::migrer(&pool).await.is_err() {
        eprintln!("Migreringene feilet.");
        return ExitCode::from(1);
    }
    match lag_admin(&pool, navn, &mobil).await {
        Ok(Ok((person, firma))) => {
            println!("Super admin: person {person} i firma {firma} ({FIRMA}).");
            ExitCode::SUCCESS
        }
        Ok(Err(melding)) => {
            eprintln!("{melding}");
            ExitCode::from(1)
        }
        Err(_) => {
            eprintln!("Databasefeil. Ingenting er endret.");
            ExitCode::from(1)
        }
    }
}

/// Gir (person, firma), eller en melding når noe mangler.
pub async fn lag_admin(
    pool: &sqlx::PgPool,
    navn: &str,
    mobil: &str,
) -> Result<Result<(i64, i64), String>, sqlx::Error> {
    let mobil = match normaliser::mobil(mobil) {
        Ok(m) => m,
        Err(f) => return Ok(Err(f.melding)),
    };
    let mobil = mobil.as_str();
    let mut tx = pool.begin().await?;
    let firma: Option<i64> = sqlx::query_scalar("select id from firma where navn = $1 order by id limit 1")
        .bind(FIRMA)
        .fetch_optional(&mut *tx)
        .await?;
    let firma = match firma {
        Some(id) => id,
        None => {
            let id: i64 = sqlx::query_scalar("insert into firma (navn) values ($1) returning id")
                .bind(FIRMA)
                .fetch_one(&mut *tx)
                .await?;
            hendelse::skriv(&mut *tx, None, "firma.opprettet", Some(&format!("firma:{id}")), Some(id), None).await?;
            id
        }
    };
    sqlx::query("update firma set aktiv = true where id = $1")
        .bind(firma)
        .execute(&mut *tx)
        .await?;

    let rolle: Option<i64> = sqlx::query_scalar("select id from rolle where slug = 'super-admin'")
        .fetch_optional(&mut *tx)
        .await?;
    let Some(rolle) = rolle else {
        return Ok(Err("Rollen super-admin finnes ikke. Er migreringene kjørt?".into()));
    };

    let funnet: Option<i64> = sqlx::query_scalar("select id from person where mobil = $1")
        .bind(mobil)
        .fetch_optional(&mut *tx)
        .await?;
    let person = match funnet {
        Some(id) => {
            sqlx::query("update person set aktiv = true, endret = now() where id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            id
        }
        None => {
            sqlx::query_scalar("insert into person (navn, mobil) values ($1, $2) returning id")
                .bind(navn)
                .bind(mobil)
                .fetch_one(&mut *tx)
                .await?
        }
    };
    sqlx::query("insert into tilknytning (person_id, firma_id) values ($1, $2) on conflict do nothing")
        .bind(person)
        .bind(firma)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into tildeling (person_id, firma_id, rolle_id) select $1, $2, $3 \
         where not exists (select 1 from tildeling where person_id = $1 and firma_id = $2 and rolle_id = $3 \
                           and (gyldig_til is null or gyldig_til > now()))",
    )
    .bind(person)
    .bind(firma)
    .bind(rolle)
    .execute(&mut *tx)
    .await?;
    hendelse::skriv(
        &mut *tx,
        None,
        "admin.opprettet",
        Some(&format!("person:{person}")),
        Some(firma),
        Some(serde_json::json!({"firma": firma})),
    )
    .await?;
    tx.commit().await?;
    Ok(Ok((person, firma)))
}

pub const TABELLER: [&str; 19] = [
    "firma",
    "person",
    "tilknytning",
    "rettighet",
    "rolle",
    "rolle_rettighet",
    "tildeling",
    "invitasjon",
    "varsel",
    "hendelse",
    "engangskode",
    "sesjon",
    "passkey",
    "passkey_utfordring",
    "klient",
    "signeringsnokkel",
    "autorisasjonskode",
    "tilgangstoken",
    "innstilling",
];

/// Skriver tabellene, migreringene som er kjørt, og antall rader per tabell.
/// Ingen innhold, og aldri `DATABASE_URL`.
pub async fn skjema() -> ExitCode {
    let konfig = match Konfig::fra_miljo() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let pool = match db::koble(&konfig.database_url).await {
        Ok(p) => p,
        Err(_) => {
            eprintln!("Kunne ikke koble til databasen.");
            return ExitCode::from(1);
        }
    };

    println!("Tabeller:");
    for tabell in TABELLER {
        let finnes: bool = sqlx::query_scalar(
            "select exists (select 1 from information_schema.tables \
             where table_schema = 'public' and table_name = $1)",
        )
        .bind(tabell)
        .fetch_one(&pool)
        .await
        .unwrap_or(false);
        if !finnes {
            println!("  {tabell}: mangler");
            continue;
        }
        // Tabellnavnene er faste, ikke fra brukeren.
        let rader: i64 = sqlx::query_scalar(&format!("select count(*) from {tabell}"))
            .fetch_one(&pool)
            .await
            .unwrap_or(-1);
        println!("  {tabell}: {rader} rader");
    }

    println!("Migreringer:");
    let migreringer: Result<Vec<(i64, String, bool)>, _> = sqlx::query_as(
        "select version, description, success from _sqlx_migrations order by version",
    )
    .fetch_all(&pool)
    .await;
    match migreringer {
        Ok(rader) if !rader.is_empty() => {
            for (versjon, beskrivelse, ok) in rader {
                let status = if ok { "kjørt" } else { "feilet" };
                println!("  {versjon} {beskrivelse}: {status}");
            }
        }
        _ => println!("  ingen er kjørt"),
    }
    ExitCode::SUCCESS
}

async fn pool() -> Result<sqlx::PgPool, ExitCode> {
    let konfig = Konfig::fra_miljo().map_err(|e| {
        eprintln!("{e}");
        ExitCode::from(1)
    })?;
    let pool = db::koble(&konfig.database_url).await.map_err(|_| {
        eprintln!("Kunne ikke koble til databasen.");
        ExitCode::from(1)
    })?;
    db::migrer(&pool).await.map_err(|_| {
        eprintln!("Migreringene feilet.");
        ExitCode::from(1)
    })?;
    Ok(pool)
}

/// Deler argumentene i de vanlige og verdien etter `--av`. `Err` når
/// `--av` står uten verdi eller flere ganger.
fn del_av(args: &[String]) -> Result<(Vec<String>, Option<String>), ()> {
    let mut rest = Vec::new();
    let mut av = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--av" {
            match args.get(i + 1) {
                Some(v) if av.is_none() && !v.starts_with("--") => av = Some(v.clone()),
                _ => return Err(()),
            }
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    Ok((rest, av))
}

const AV_MANGLER: &str = "Oppgi hvem som registrerer: --av <drengr>, Drengr'en agenten arbeider i \
(for eksempel --av rutr-gateway).";

const KLIENT_BRUK: &str = "Bruk:
  tjeneste klient liste
  tjeneste klient ny <id> \"<navn>\" <adresse tilbake>... [--hemmelighet-fra-stdin | --offentlig] --av <drengr>
  tjeneste klient av <id> --av <drengr>

--av er Drengr'en agenten som registrerer, arbeider i. Den står i loggen og
under Tilgangsstyring, sammen med tidspunktet.

`ny` lager eller bytter tjenesten. Uten --hemmelighet-fra-stdin lages
hemmeligheten her og skrives ut én gang: legg den i Bitvordr. Med flagget
leses den fra stdin (minst 32 tegn), for eksempel fra fila Bitvordr leverer.
Med --offentlig lages en tjeneste uten hemmelighet, for en side i
nettleseren: den logger inn med PKCE, og ingen hemmelighet skrives ut.";

/// `tjeneste klient …`: tjenestene som logger inn gjennom Kontakter (OIDC).
pub async fn klient(args: &[String]) -> ExitCode {
    let Ok((args, av)) = del_av(args) else {
        eprintln!("{AV_MANGLER}\n\n{KLIENT_BRUK}");
        return ExitCode::from(2);
    };
    let args = &args[..];
    let endrer = matches!(args.first().map(String::as_str), Some("ny") | Some("av"));
    if endrer && av.is_none() {
        eprintln!("{AV_MANGLER}\n\n{KLIENT_BRUK}");
        return ExitCode::from(2);
    }
    let av = av.unwrap_or_default();
    let pool = match pool().await {
        Ok(p) => p,
        Err(k) => return k,
    };
    match args.first().map(String::as_str) {
        Some("liste") => {
            let rader: Result<Vec<(String, String, Vec<String>, bool, bool, Option<String>)>, _> = sqlx::query_as(
                "select id, navn, adresser, aktiv, offentlig, endret_agent from klient order by id",
            )
            .fetch_all(&pool)
            .await;
            match rader {
                Ok(r) if r.is_empty() => println!("Ingen tjenester er registrert."),
                Ok(r) => {
                    for (id, navn, adresser, aktiv, offentlig, agent) in r {
                        let status = if aktiv { "aktiv" } else { "av" };
                        let type_ = if offentlig { "offentlig" } else { "med hemmelighet" };
                        let hvem = agent.map(|a| format!(", av agenten i {a}")).unwrap_or_default();
                        println!("{id} ({navn}, {status}, {type_}{hvem}): {}", adresser.join(" "));
                    }
                }
                Err(_) => {
                    eprintln!("Databasefeil.");
                    return ExitCode::from(1);
                }
            }
            ExitCode::SUCCESS
        }
        Some("ny") if args.len() >= 4 => {
            let fra_stdin = args.iter().any(|a| a == "--hemmelighet-fra-stdin");
            let offentlig = args.iter().any(|a| a == "--offentlig");
            if let Some(ukjent) = args[3..]
                .iter()
                .find(|a| a.starts_with("--") && *a != "--hemmelighet-fra-stdin" && *a != "--offentlig")
            {
                eprintln!("Ukjent valg: {ukjent}\n\n{KLIENT_BRUK}");
                return ExitCode::from(2);
            }
            let adresser: Vec<String> =
                args[3..].iter().filter(|a| !a.starts_with("--")).cloned().collect();
            if offentlig {
                if fra_stdin {
                    eprintln!("En offentlig tjeneste har ingen hemmelighet: bruk ikke --hemmelighet-fra-stdin.");
                    return ExitCode::from(2);
                }
                return match crate::oidc::lagre_offentlig_klient(&pool, &args[1], &args[2], &adresser, &av).await {
                    Ok(Ok(())) => {
                        println!("Tjenesten {} er lagret som offentlig (PKCE, uten hemmelighet).", args[1]);
                        ExitCode::SUCCESS
                    }
                    Ok(Err(m)) => {
                        eprintln!("{m}");
                        ExitCode::from(1)
                    }
                    Err(_) => {
                        eprintln!("Databasefeil. Ingenting er endret.");
                        ExitCode::from(1)
                    }
                };
            }
            let hemmelighet = if fra_stdin {
                let mut s = String::new();
                if std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).is_err() {
                    eprintln!("Kunne ikke lese hemmeligheten fra stdin.");
                    return ExitCode::from(1);
                }
                Some(s)
            } else {
                None
            };
            match crate::oidc::lagre_klient(&pool, &args[1], &args[2], &adresser, hemmelighet, &av).await {
                Ok(Ok(h)) => {
                    println!("Tjenesten {} er lagret.", args[1]);
                    if !fra_stdin {
                        println!("Hemmeligheten (vises bare nå, legg den i Bitvordr): {h}");
                    }
                    ExitCode::SUCCESS
                }
                Ok(Err(m)) => {
                    eprintln!("{m}");
                    ExitCode::from(1)
                }
                Err(_) => {
                    eprintln!("Databasefeil. Ingenting er endret.");
                    ExitCode::from(1)
                }
            }
        }
        Some("av") if args.len() == 2 => {
            match crate::oidc::sla_av_klient(&pool, &args[1], &av).await {
                Ok(Ok(true)) => {
                    println!("Tjenesten {} er slått av.", args[1]);
                    ExitCode::SUCCESS
                }
                Ok(Ok(false)) => {
                    eprintln!("Fant ikke tjenesten.");
                    ExitCode::from(1)
                }
                Ok(Err(m)) => {
                    eprintln!("{m}");
                    ExitCode::from(1)
                }
                Err(_) => {
                    eprintln!("Databasefeil.");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("{KLIENT_BRUK}");
            ExitCode::from(2)
        }
    }
}

const RETTIGHET_BRUK: &str = "Bruk:
  tjeneste rettighet liste [<drengr>]
  tjeneste rettighet ny <drengr> <kortnavn> \"<navn>\" --av <drengr>
  tjeneste rettighet slett <drengr>:<kortnavn> --av <drengr>

`ny` registrerer rettigheten <drengr>:<kortnavn>, for eksempel
deploi-dns:godkjenn. Agenten som kobler en Drengr til innloggingen,
registrerer rettighetene Drengr'en spør etter. --av er Drengr'en agenten
arbeider i, og står i loggen og under Tilgangsstyring med tidspunktet.

Rettigheten ligger ikke i noen rolle etter dette. Super admin legger den i
en rolle under Tilgangsstyring, og først da har noen den.

`slett` fjerner en rettighet som ikke ligger i noen rolle, for eksempel en
som ble registrert ved en feil. Ligger den i en rolle, tar super admin den
ut under Tilgangsstyring først.";

const ROLLE_BRUK: &str = "Bruk:
  tjeneste rolle liste
  tjeneste rolle rettighet <rolle> <rettighet> --av <drengr>

`rettighet` legger en rettighet i en rolle, for eksempel
  tjeneste rolle rettighet jorn-impersonated deploi-dns:godkjenn --av rutr-gateway
Alle som har rollen, får rettigheten med det samme. Gjør det bare når super
admin har sagt hvilken rolle. <rolle> er kortnavnet fra `rolle liste`.

Agenten kan bare legge til. Å ta en rettighet ut av en rolle, og å gi
rollene Super admin og Firma-admin en rettighet, gjør super admin under
Tilgangsstyring. Kontakters egne rettigheter er faste.";

/// `tjeneste rolle …`: rollene, og å legge en rettighet i en rolle når super
/// admin har bestemt hvilken.
pub async fn rolle(args: &[String]) -> ExitCode {
    let Ok((args, av)) = del_av(args) else {
        eprintln!("{AV_MANGLER}\n\n{ROLLE_BRUK}");
        return ExitCode::from(2);
    };
    match args.first().map(String::as_str) {
        Some("liste") if args.len() == 1 => {
            let pool = match pool().await {
                Ok(p) => p,
                Err(k) => return k,
            };
            // Antall personer som har rollen nå. Ingen navn skrives ut.
            let rader: Result<Vec<(String, String, Vec<String>, i64)>, _> = sqlx::query_as(
                "select r.slug, r.navn, \
                        coalesce((select array_agg(rr.rettighet order by rr.rettighet) from rolle_rettighet rr \
                                  where rr.rolle_id = r.id), '{}'), \
                        (select count(distinct t.person_id) from tildeling t \
                         where t.rolle_id = r.id \
                           and (t.gyldig_til is null or t.gyldig_til > now())) \
                 from rolle r order by r.slug",
            )
            .fetch_all(&pool)
            .await;
            match rader {
                Ok(r) => {
                    for (slug, navn, rettigheter, personer) in r {
                        let hva = if rettigheter.is_empty() { "ingen rettigheter".to_string() } else { rettigheter.join(" ") };
                        println!("{slug} ({navn}, {personer} personer): {hva}");
                    }
                    ExitCode::SUCCESS
                }
                Err(_) => {
                    eprintln!("Databasefeil.");
                    ExitCode::from(1)
                }
            }
        }
        Some("rettighet") if args.len() == 3 => {
            let Some(av) = av else {
                eprintln!("{AV_MANGLER}\n\n{ROLLE_BRUK}");
                return ExitCode::from(2);
            };
            let pool = match pool().await {
                Ok(p) => p,
                Err(k) => return k,
            };
            match crate::tilgangsstyring::legg_rettighet_i_rolle(&pool, &args[1], &args[2], &av).await {
                Ok(Ok(true)) => {
                    println!("Rettigheten {} er lagt i rollen {} av agenten i {av}.", args[2], args[1]);
                    println!("Alle som har rollen, har rettigheten nå.");
                    ExitCode::SUCCESS
                }
                Ok(Ok(false)) => {
                    println!("Rettigheten {} lå alt i rollen {}. Ingenting er endret.", args[2], args[1]);
                    ExitCode::SUCCESS
                }
                Ok(Err(m)) => {
                    eprintln!("{m}");
                    ExitCode::from(1)
                }
                Err(_) => {
                    eprintln!("Databasefeil. Ingenting er endret.");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("{ROLLE_BRUK}");
            ExitCode::from(2)
        }
    }
}

/// `tjeneste rettighet …`: rettighetene Drengr'ene spør Kontakter om.
pub async fn rettighet(args: &[String]) -> ExitCode {
    let Ok((args, av)) = del_av(args) else {
        eprintln!("{AV_MANGLER}\n\n{RETTIGHET_BRUK}");
        return ExitCode::from(2);
    };
    match args.first().map(String::as_str) {
        Some("liste") if args.len() <= 2 => {
            let pool = match pool().await {
                Ok(p) => p,
                Err(k) => return k,
            };
            let rader: Result<Vec<(String, String, bool, i64, Option<String>, Option<i64>)>, _> = sqlx::query_as(
                "select x.slug, x.navn, x.aktiv, \
                        (select count(*) from rolle_rettighet rr where rr.rettighet = x.slug), \
                        x.endret_agent, x.endret_av \
                 from rettighet x where $1::text is null or x.drengr = $1 order by x.drengr, x.slug",
            )
            .bind(args.get(1))
            .fetch_all(&pool)
            .await;
            match rader {
                Ok(r) if r.is_empty() => println!("Ingen rettigheter er registrert."),
                Ok(r) => {
                    // Personer skrives som ID, aldri med navn.
                    for (slug, navn, aktiv, roller, agent, person) in r {
                        let status = if aktiv { "aktiv" } else { "inaktiv" };
                        let hvem = match (agent, person) {
                            (Some(a), _) => format!(", av agenten i {a}"),
                            (None, Some(p)) => format!(", av person {p}"),
                            (None, None) => String::new(),
                        };
                        println!("{slug} ({navn}, {status}, i {roller} roller{hvem})");
                    }
                }
                Err(_) => {
                    eprintln!("Databasefeil.");
                    return ExitCode::from(1);
                }
            }
            ExitCode::SUCCESS
        }
        Some("ny") if args.len() == 4 => {
            let Some(av) = av else {
                eprintln!("{AV_MANGLER}\n\n{RETTIGHET_BRUK}");
                return ExitCode::from(2);
            };
            let pool = match pool().await {
                Ok(p) => p,
                Err(k) => return k,
            };
            match crate::tilgangsstyring::registrer_rettighet(&pool, &args[1], &args[2], &args[3], &av).await {
                Ok(Ok(full)) => {
                    println!("Rettigheten {full} er registrert av agenten i {av}.");
                    println!("Den ligger ikke i noen rolle ennå. Super admin bestemmer hvilken rolle (se tjeneste rolle).");
                    ExitCode::SUCCESS
                }
                Ok(Err(m)) => {
                    eprintln!("{m}");
                    ExitCode::from(1)
                }
                Err(_) => {
                    eprintln!("Databasefeil. Ingenting er endret.");
                    ExitCode::from(1)
                }
            }
        }
        Some("slett") if args.len() == 2 => {
            let Some(av) = av else {
                eprintln!("{AV_MANGLER}\n\n{RETTIGHET_BRUK}");
                return ExitCode::from(2);
            };
            let pool = match pool().await {
                Ok(p) => p,
                Err(k) => return k,
            };
            match crate::tilgangsstyring::slett_rettighet(&pool, &args[1], &av).await {
                Ok(Ok(navn)) => {
                    println!("Rettigheten {} ({navn}) er slettet av agenten i {av}.", args[1]);
                    ExitCode::SUCCESS
                }
                Ok(Err(m)) => {
                    eprintln!("{m}");
                    ExitCode::from(1)
                }
                Err(_) => {
                    eprintln!("Databasefeil. Ingenting er endret.");
                    ExitCode::from(1)
                }
            }
        }
        _ => {
            eprintln!("{RETTIGHET_BRUK}");
            ExitCode::from(2)
        }
    }
}
