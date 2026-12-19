use system_configuration::core_foundation::base::{CFType, TCFType};
use system_configuration::core_foundation::dictionary::CFDictionary;
use system_configuration::core_foundation::number::CFNumber;
use system_configuration::core_foundation::string::CFString;
use ureq::ProxyProtocol;

use super::{Settings, settings_proxy};

fn settings(pairs: &[(&str, CFType)]) -> Settings {
    let pairs: Vec<_> = pairs
        .iter()
        .map(|(key, value)| (CFString::new(key), value.clone()))
        .collect();
    CFDictionary::from_CFType_pairs(&pairs)
}

fn number(value: i32) -> CFType {
    CFNumber::from(value).as_CFType()
}

fn string(value: &str) -> CFType {
    CFString::new(value).as_CFType()
}

fn proxy(settings: &Settings, url: &str) -> Option<(ProxyProtocol, String, u16)> {
    let proxy = settings_proxy(settings, &url.parse().ok()?)?;
    Some((proxy.protocol(), proxy.host().to_owned(), proxy.port()))
}

#[test]
fn uses_the_proxy_of_the_scheme_before_the_socks_proxy() {
    let all = settings(&[
        ("HTTPSEnable", number(1)),
        ("HTTPSProxy", string("secure.example")),
        ("HTTPSPort", number(8443)),
        ("HTTPEnable", number(1)),
        ("HTTPProxy", string("web.example")),
        ("HTTPPort", number(8080)),
        ("SOCKSEnable", number(1)),
        ("SOCKSProxy", string("socks.example")),
        ("SOCKSPort", number(1080)),
    ]);
    assert_eq!(
        proxy(&all, "https://pobb.in/pob/abc"),
        Some((ProxyProtocol::Http, "secure.example".to_owned(), 8443))
    );
    assert_eq!(
        proxy(&all, "http://pobb.in/pob/abc"),
        Some((ProxyProtocol::Http, "web.example".to_owned(), 8080))
    );

    let socks = settings(&[
        ("HTTPEnable", number(1)),
        ("HTTPProxy", string("web.example")),
        ("SOCKSEnable", number(1)),
        ("SOCKSProxy", string("socks.example")),
        ("SOCKSPort", number(1080)),
    ]);
    assert_eq!(
        proxy(&socks, "https://pobb.in/pob/abc"),
        Some((ProxyProtocol::Socks5, "socks.example".to_owned(), 1080))
    );
}

#[test]
fn connects_directly_without_an_active_proxy() {
    let off = settings(&[
        ("HTTPSEnable", number(0)),
        ("HTTPSProxy", string("secure.example")),
        ("HTTPSPort", number(8443)),
    ]);
    assert_eq!(proxy(&off, "https://pobb.in/pob/abc"), None);
    let empty = settings(&[("HTTPSEnable", number(1)), ("HTTPSProxy", string(""))]);
    assert_eq!(proxy(&empty, "https://pobb.in/pob/abc"), None);
    assert_eq!(proxy(&settings(&[]), "https://pobb.in/pob/abc"), None);
}

#[test]
fn excludes_simple_host_names_when_the_settings_say_so() {
    let simple = settings(&[
        ("ExcludeSimpleHostnames", number(1)),
        ("HTTPSEnable", number(1)),
        ("HTTPSProxy", string("secure.example")),
        ("HTTPSPort", number(8443)),
    ]);
    assert_eq!(proxy(&simple, "https://intranet/pob/abc"), None);
    assert!(proxy(&simple, "https://pobb.in/pob/abc").is_some());
}
