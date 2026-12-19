//! Read the static proxy settings of macOS: the HTTPS, HTTP, and SOCKS proxies.
//!
//! Proxy auto-configuration (PAC) is not supported. The exceptions list is not read: its
//! elements are untyped Core Foundation values that `core-foundation` reads only with unsafe
//! code. The build sites are public hosts, which an exceptions list rarely names.

use system_configuration::core_foundation::base::CFType;
use system_configuration::core_foundation::dictionary::CFDictionary;
use system_configuration::core_foundation::number::CFNumber;
use system_configuration::core_foundation::string::CFString;
use system_configuration::dynamic_store::SCDynamicStoreBuilder;
use ureq::http::Uri;
use ureq::{Proxy, ProxyProtocol};

/// The proxy settings, keyed by the values of the `kSCPropNetProxies*` constants.
type Settings = CFDictionary<CFString, CFType>;

/// The system proxy for `url`, or `None` for a direct connection.
pub(super) fn system_proxy(url: &str) -> Option<Proxy> {
    let settings = SCDynamicStoreBuilder::new("pobrs").build()?.get_proxies()?;
    settings_proxy(&settings, &url.parse().ok()?)
}

/// The proxy that `settings` give for `url`: the proxy of its scheme, else the SOCKS proxy.
fn settings_proxy(settings: &Settings, url: &Uri) -> Option<Proxy> {
    let host = url.host()?;
    if number(settings, "ExcludeSimpleHostnames") == Some(1) && !host.contains('.') {
        return None;
    }
    let scheme = match url.scheme_str()? {
        "https" => "HTTPS",
        "http" => "HTTP",
        _ => return None,
    };
    [
        (scheme, ProxyProtocol::Http),
        ("SOCKS", ProxyProtocol::Socks5),
    ]
    .into_iter()
    .find_map(|(key, protocol)| configured_proxy(settings, key, protocol))
}

/// The proxy of the settings with the key prefix `key`, if it is on.
fn configured_proxy(settings: &Settings, key: &str, protocol: ProxyProtocol) -> Option<Proxy> {
    if number(settings, &format!("{key}Enable")) != Some(1) {
        return None;
    }
    let server = string(settings, &format!("{key}Proxy")).filter(|server| !server.is_empty())?;
    let mut proxy = Proxy::builder(protocol).host(&server);
    if let Some(port) =
        number(settings, &format!("{key}Port")).and_then(|port| port.try_into().ok())
    {
        proxy = proxy.port(port);
    }
    proxy.build().ok()
}

fn number(settings: &Settings, key: &str) -> Option<i64> {
    settings
        .find(CFString::new(key))?
        .downcast::<CFNumber>()?
        .to_i64()
}

fn string(settings: &Settings, key: &str) -> Option<String> {
    Some(
        settings
            .find(CFString::new(key))?
            .downcast::<CFString>()?
            .to_string(),
    )
}

#[cfg(test)]
mod tests;
