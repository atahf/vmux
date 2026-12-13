use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;
use reqwest::cookie::Jar;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use tauri::webview::cookie::Cookie;

const TIMEOUT: Duration = Duration::from_secs(10);
const LARGEST_PAGE: usize = 512 * 1024;
const LARGEST_IMAGE: usize = 512 * 1024;
const MOST_REDIRECTS_FOLLOWED: usize = 5;
const AGENT_THAT_DOES_NOT_PRETEND_TO_BE_A_BROWSER: &str =
    concat!("vmux/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    PublicAddressesOnly,
    LocalAddressesToo,
}

impl Reach {
    pub fn for_a_platform_at(home: &str) -> Self {
        let home_is_local = Url::parse(home).is_ok_and(|home| is_local_host(&home));
        if home_is_local {
            Self::LocalAddressesToo
        } else {
            Self::PublicAddressesOnly
        }
    }

    fn allows(self, url: &Url) -> bool {
        self == Self::LocalAddressesToo || !is_local_host(url)
    }
}

fn is_in_the_shared_address_space(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    first == 100 && (64..128).contains(&second)
}

fn is_on_this_network(ip: Ipv4Addr) -> bool {
    ip.octets()[0] == 0
}

fn is_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_multicast()
                || is_in_the_shared_address_space(ip)
                || is_on_this_network(ip)
        }
        IpAddr::V6(ip) => match ipv4_carried_in(ip) {
            Some(carried) => is_local_ip(IpAddr::V4(carried)),
            None => {
                ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local()
                    || is_a_local_use_nat64_address(ip)
            }
        },
    }
}

fn ipv4_carried_in(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    const WELL_KNOWN_NAT64_PREFIX: [u16; 6] = [0x64, 0xff9b, 0, 0, 0, 0];
    const SIX_TO_FOUR_PREFIX: u16 = 0x2002;
    let segments = ip.segments();
    let [.., a, b, c, d] = ip.octets();
    if segments[..6] == WELL_KNOWN_NAT64_PREFIX {
        return Some(Ipv4Addr::new(a, b, c, d));
    }
    if segments[0] == SIX_TO_FOUR_PREFIX {
        let [high, low] = [segments[1], segments[2]];
        return Some(Ipv4Addr::from((u32::from(high) << 16) | u32::from(low)));
    }
    ip.to_ipv4()
}

fn is_a_local_use_nat64_address(ip: Ipv6Addr) -> bool {
    matches!(ip.segments(), [0x64, 0xff9b, 1, ..])
}

fn is_local_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return true;
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');
    match unbracketed.parse::<IpAddr>() {
        Ok(ip) => is_local_ip(ip),
        Err(_) => host == "localhost" || host.ends_with(".localhost"),
    }
}

struct PublicAddressesOnly;

impl Resolve for PublicAddressesOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let found = tokio::net::lookup_host((host.as_str(), 0)).await?;
            let public: Vec<SocketAddr> =
                found.filter(|address| !is_local_ip(address.ip())).collect();
            if public.is_empty() {
                return Err(format!("{host} leads only to local addresses").into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

fn redirects_within(reach: Reach) -> Policy {
    Policy::custom(move |attempt| {
        if attempt.previous().len() > MOST_REDIRECTS_FOLLOWED {
            attempt.error("too many redirects")
        } else if !reach.allows(attempt.url()) {
            attempt.error("redirected to a local address")
        } else {
            attempt.follow()
        }
    })
}
#[derive(Clone, Debug)]
pub struct FetchedPage {
    pub url: String,
    pub text: String,
}

pub fn give_tls_a_crypto_provider() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // tauri-plugin-updater uses rustls's ring provider; avoid pulling in a second TLS backend.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

#[derive(Clone)]
pub struct Fetcher {
    client: reqwest::Client,
    reach: Reach,
}

impl Fetcher {
    pub fn carrying(cookies: &[Cookie<'_>], reach: Reach) -> Result<Self, String> {
        give_tls_a_crypto_provider();
        let builder = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .user_agent(AGENT_THAT_DOES_NOT_PRETEND_TO_BE_A_BROWSER)
            .cookie_provider(Arc::new(jar_holding(cookies)))
            .redirect(redirects_within(reach));
        let builder = match reach {
            Reach::PublicAddressesOnly => builder
                .dns_resolver(Arc::new(PublicAddressesOnly))
                .no_proxy(),
            Reach::LocalAddressesToo => builder,
        };
        let client = builder.build().map_err(|error| error.to_string())?;
        Ok(Self { client, reach })
    }

    pub fn without_cookies(reach: Reach) -> Result<Self, String> {
        Self::carrying(&[], reach)
    }

    async fn successful_response(&self, url: &str) -> Result<reqwest::Response, String> {
        let address = web_address(url)?;
        if !self.reach.allows(&address) {
            return Err(format!("{url} is a local address"));
        }
        let response = self
            .client
            .get(address)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if response.status().is_success() {
            Ok(response)
        } else {
            Err(format!("{url} answered {}", response.status()))
        }
    }

    pub async fn text(&self, url: &str) -> Result<FetchedPage, String> {
        let response = self.successful_response(url).await?;
        let landed_on = response.url().to_string();
        let body = body_up_to(response, LARGEST_PAGE).await?;
        Ok(FetchedPage {
            url: landed_on,
            text: String::from_utf8_lossy(&body).into_owned(),
        })
    }

    pub async fn image(&self, url: &str) -> Result<Vec<u8>, String> {
        let response = self.successful_response(url).await?;
        let one_byte_more_tells_it_is_too_large = LARGEST_IMAGE + 1;
        let body = body_up_to(response, one_byte_more_tells_it_is_too_large).await?;
        if body.is_empty() || body.len() > LARGEST_IMAGE {
            return Err(format!("{url} is not an icon vmux keeps"));
        }
        Ok(body)
    }
}

fn jar_holding(cookies: &[Cookie<'_>]) -> Jar {
    let jar = Jar::default();
    for cookie in cookies {
        if let Some(site) = site_of(cookie) {
            jar.add_cookie_str(&cookie.to_string(), &site);
        }
    }
    jar
}

fn site_of(cookie: &Cookie<'_>) -> Option<Url> {
    let domain = cookie.domain()?.trim_start_matches('.');
    Url::parse(&format!("https://{domain}/")).ok()
}

fn web_address(url: &str) -> Result<Url, String> {
    let parsed = Url::parse(url).map_err(|error| error.to_string())?;
    match parsed.scheme() {
        "https" | "http" => Ok(parsed),
        other => Err(format!("{other} addresses are not fetched")),
    }
}

async fn body_up_to(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        let room = limit.saturating_sub(body.len());
        body.extend_from_slice(&chunk[..chunk.len().min(room)]);
        if body.len() >= limit {
            break;
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use reqwest::cookie::CookieStore;

    use super::*;

    #[test]
    fn names_itself_so_bot_protection_lets_it_through() {
        assert_eq!(
            AGENT_THAT_DOES_NOT_PRETEND_TO_BE_A_BROWSER,
            format!("vmux/{}", env!("CARGO_PKG_VERSION"))
        );
        assert!(!AGENT_THAT_DOES_NOT_PRETEND_TO_BE_A_BROWSER.contains("Mozilla"));
    }

    #[test]
    fn fetches_only_web_pages() {
        assert!(web_address("https://example.com/").is_ok());
        assert!(web_address("http://localhost:3000/").is_ok());
        assert!(web_address("file:///C:/Windows/win.ini").is_err());
        assert!(web_address("not a url").is_err());
    }

    fn sent_to(jar: &Jar, url: &str) -> Option<String> {
        let header = jar.cookies(&Url::parse(url).expect("a url"))?;
        Some(header.to_str().expect("text").to_string())
    }

    #[test]
    fn carries_the_platforms_cookies_only_to_their_own_sites() {
        let signed_in = Cookie::parse("SID=abc; Domain=.youtube.com; Path=/; Secure")
            .expect("a cookie")
            .into_owned();
        let without_a_domain = Cookie::new("orphan", "1");
        let jar = jar_holding(&[signed_in, without_a_domain]);
        assert_eq!(
            sent_to(&jar, "https://www.youtube.com/").as_deref(),
            Some("SID=abc")
        );
        assert_eq!(
            sent_to(&jar, "https://youtube.com/feed").as_deref(),
            Some("SID=abc")
        );
        assert_eq!(sent_to(&jar, "http://www.youtube.com/"), None);
        assert_eq!(sent_to(&jar, "https://example.com/"), None);
    }

    fn url(text: &str) -> Url {
        Url::parse(text).expect("a url")
    }

    #[test]
    fn knows_addresses_on_this_device_and_the_local_network() {
        for local in [
            "http://localhost:3000/",
            "http://tauri.localhost/",
            "http://127.0.0.1/",
            "http://10.0.0.1/",
            "http://172.16.5.4/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://100.64.0.1/",
            "http://0.0.0.0/",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://[::127.0.0.1]/",
            "http://[64:ff9b::7f00:1]/",
            "http://[64:ff9b::a9fe:a9fe]/",
            "http://[64:ff9b:1::8.8.8.8]/",
            "http://[2002:c0a8:101::1]/",
            "http://[2002:7f00:1::]/",
        ] {
            assert!(is_local_host(&url(local)), "{local}");
        }
        for public in [
            "https://www.netflix.com/",
            "https://8.8.8.8/",
            "https://[2606:4700::1111]/",
            "https://[64:ff9b::808:808]/",
            "https://[2002:808:808::1]/",
        ] {
            assert!(!is_local_host(&url(public)), "{public}");
        }
    }

    #[test]
    fn reaches_local_addresses_only_for_a_platform_that_lives_on_one() {
        assert_eq!(
            Reach::for_a_platform_at("https://www.netflix.com/"),
            Reach::PublicAddressesOnly
        );
        assert_eq!(
            Reach::for_a_platform_at("http://127.0.0.1:8080/"),
            Reach::LocalAddressesToo
        );
        assert!(!Reach::PublicAddressesOnly.allows(&url("http://192.168.1.1/")));
        assert!(Reach::PublicAddressesOnly.allows(&url("https://www.netflix.com/")));
        assert!(Reach::LocalAddressesToo.allows(&url("http://192.168.1.1/")));
    }

    #[test]
    fn a_public_platform_never_fetches_from_this_device() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = format!(
            "http://{}/icon.png",
            listener.local_addr().expect("an address")
        );
        let by_name = address.replace("127.0.0.1", "localhost");
        let fetcher = Fetcher::carrying(&[], Reach::PublicAddressesOnly).expect("a fetcher");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        for refused in [address, by_name] {
            assert!(
                runtime.block_on(fetcher.image(&refused)).is_err(),
                "{refused}"
            );
        }
        listener.set_nonblocking(true).expect("nonblocking");
        assert!(listener.accept().is_err(), "nothing connected");
    }
}
