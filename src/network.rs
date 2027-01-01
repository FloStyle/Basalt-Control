//! Keep the launcher's client local even when a listener accepts LAN clients.
use super::*;
use std::io::{BufRead, BufReader};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

// Match serve.security.api_key_from_file + api_key_of. Never include a key in errors.
fn first_line(reader: impl BufRead) -> Result<String> {
    let invalid = "Première ligne du fichier de clé API vide ou invalide.";
    let line = reader
        .split(b'\n')
        .next()
        .context(invalid)?
        .context(invalid)?;
    let bytes = line.split(|&b| b == b'\r').next().context(invalid)?;
    let text = std::str::from_utf8(bytes).context(invalid)?;
    let key = text.strip_prefix('\u{feff}').unwrap_or(text).trim();
    ensure!(
        !key.is_empty() && reqwest::header::HeaderValue::from_bytes(key.as_bytes()).is_ok(),
        invalid
    );
    Ok(key.to_owned())
}

pub fn api_key(s: &Value) -> Result<Option<String>> {
    let path = Path::new(string(s, "apiKeyFile"));
    if path.as_os_str().is_empty() {
        return Ok(None);
    }
    let missing = "Fichier de clé API introuvable.";
    ensure!(path.is_absolute() && path.is_file(), missing);
    let file = fs::File::open(path).context(missing)?;
    first_line(BufReader::new(file)).map(Some)
}

fn address(server: &Value, key: &str) -> Result<IpAddr> {
    let raw = string(server, key);
    if raw.is_empty() || raw.eq_ignore_ascii_case("localhost") {
        return Ok(Ipv4Addr::LOCALHOST.into());
    }
    let ip = raw
        .parse::<IpAddr>()
        .context("Adresse d’écoute invalide. Utilisez une IP locale ou localhost.")?;
    ensure!(
        !ip.is_multicast() && ip != IpAddr::V4(Ipv4Addr::BROADCAST),
        "Adresse d’écoute invalide. Utilisez une IP locale ou localhost."
    );
    Ok(ip)
}
fn local(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(i) if i.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(i) if i.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        _ => ip,
    }
}
pub fn validate(s: &Value) -> Result<()> {
    let server = &s["extra"]["server"];
    let web = server.get("web-port");
    ensure!(
        web.is_some() || server["web-host"].is_null(),
        "Le port web est requis pour une adresse web distincte."
    );
    ensure!(
        server["no-ui"] != true || (web.is_none() && server["open"] != true),
        "Interface web désactivée. Retirez le port web et l’ouverture automatique."
    );
    if let Some(port) = web {
        ensure!(
            port.as_u64().is_some_and(|p| (1024..=65535).contains(&p)) && *port != s["port"],
            "Choisissez un port web de 1024 à 65535 distinct du port API."
        );
    }
    let authenticated = api_key(s)?.is_some();
    for key in ["host", "web-host"] {
        let ip = address(server, key)?;
        if !ip.is_loopback() {
            ensure!(
                authenticated,
                "Une écoute réseau nécessite un fichier de clé API non vide."
            );
            check_local(ip)?;
        }
    }
    Ok(())
}
fn check_local(ip: IpAddr) -> Result<()> {
    // Binding a temporary UDP endpoint validates the local interface without
    // connecting to the supplied address or opening a TCP listener.
    if !ip.is_loopback() && !ip.is_unspecified() {
        let _probe = UdpSocket::bind((ip, 0)).context("Adresse absente de ce PC.")?;
    }
    Ok(())
}
pub fn endpoint(s: &Value, web: bool) -> Result<SocketAddr> {
    let raw;
    let s = if upstream::active(s) {
        raw = upstream::effective(s)?;
        &raw
    } else {
        s
    };
    let srv = &s["extra"]["server"];
    ensure!(!web || srv["no-ui"] != true, "Interface web désactivée.");
    let split = web && !srv["web-port"].is_null();
    let ip = local(address(srv, if split { "web-host" } else { "host" })?);
    let port = if split { &srv["web-port"] } else { &s["port"] };
    let port = port
        .as_u64()
        .filter(|n| (1024..=65535).contains(n))
        .context("Port invalide.")?;
    Ok(SocketAddr::new(ip, port as u16))
}
pub fn url(s: &Value, web: bool) -> Result<String> {
    let target = endpoint(s, web)?;
    check_local(target.ip())?;
    Ok(format!("http://{target}"))
}
pub fn control_route(path: &str) -> bool {
    matches!(path, "/v1/load" | "/v1/trace" | "/v1/unload")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_uses_only_utf8_first_line() {
        for sample in [
            "\u{feff}  clé \r\nnotes",
            "clé\nnotes",
            "clé\rnotes",
            "\u{feff}clé",
        ] {
            assert_eq!(first_line(sample.as_bytes()).unwrap(), "clé");
        }
        for invalid in [
            "",
            "\u{feff}",
            "\u{feff} \t\r\nnotes",
            "\nnotes",
            "non\0printable",
        ] {
            assert!(first_line(invalid.as_bytes()).is_err());
        }
        assert!(first_line(&b"\xff\n"[..]).is_err());
    }
    #[test]
    fn api_only_has_no_control_surface() {
        let mut s = settings::defaults();
        s["extra"]["server"] = json!({"no-ui":true});
        assert!(url(&s, false).is_ok());
        assert!(url(&s, true).is_err());
        s["upstreamJson"] = json!(r#"{"server":{"no-ui":true}}"#);
        assert!(url(&s, false).is_ok());
        assert!(url(&s, true).is_err());
    }
    #[test]
    fn split_and_local_defaults() {
        let mut s = settings::defaults();
        assert_eq!(url(&s, false).unwrap(), "http://127.0.0.1:8082");
        s["extra"]["server"] = json!({"host":"0.0.0.0","web-port":9090});
        assert!(validate(&s).is_err());
        assert_eq!(url(&s, true).unwrap(), "http://127.0.0.1:9090");
        s["extra"]["server"] = json!({"host":"::1","web-port":9090});
        validate(&s).unwrap();
        assert_eq!(url(&s, false).unwrap(), "http://[::1]:8082");
        assert!(
            control_route("/v1/load") && control_route("/v1/trace") && !control_route("/metrics")
        );
        for bad in [
            json!({"web-port":8082}),
            json!({"web-host":"localhost"}),
            json!({"open":true,"no-ui":true}),
            json!({"host":"example.invalid"}),
            json!({"host":"0.0.0.0"}),
        ] {
            s["extra"]["server"] = bad;
            assert!(validate(&s).is_err());
        }
    }
}
