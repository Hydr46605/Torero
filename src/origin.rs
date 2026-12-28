use reqwest::Url;

pub(crate) fn official_origin() -> Url {
    Url::parse("https://matador.chat").expect("static Matador origin")
}

pub(crate) fn validate_origin(url: &Url) -> Result<(), &'static str> {
    match url.scheme() {
        "https" => {}
        "http" if matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) => {}
        "http" => return Err("plain http is allowed only for a local mock server"),
        _ => return Err("the scheme must be http or https"),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the URL must not contain credentials");
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err("the URL must be an origin such as https://matador.chat");
    }
    Ok(())
}
