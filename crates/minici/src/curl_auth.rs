//! The one way MiniCI sends credentials over HTTP.
//!
//! Auth headers and request bodies go to curl on stdin as a config (`-K -`), never on argv, so
//! other local users cannot read tokens from `ps`. A credential is only attached when the URL is
//! `https://` and its host is that provider's API host; otherwise the call is refused. Requests
//! that carry a credential never follow redirects.

use std::env;
use std::io::{self, Write};
use std::process::{Command, Output, Stdio};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    GitHub,
    GitLab,
    CircleCi,
    Bitbucket,
    Infracost,
    Typesafe,
    MiniciCloud,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Provider::GitHub => "GitHub",
            Provider::GitLab => "GitLab",
            Provider::CircleCi => "CircleCI",
            Provider::Bitbucket => "Bitbucket",
            Provider::Infracost => "Infracost",
            Provider::Typesafe => "Typesafe",
            Provider::MiniciCloud => "MiniCI Cloud",
        }
    }
}

/// One credential header for a provider. Built once; never printed.
pub struct Auth {
    provider: Provider,
    header: String,
}

impl Auth {
    /// `Authorization: Bearer <token>`.
    pub fn bearer(provider: Provider, token: &str) -> Self {
        Self::named(provider, "Authorization", &format!("Bearer {}", token.trim()))
    }

    /// `<name>: <value>`, e.g. `PRIVATE-TOKEN`, `Circle-Token`, `X-Api-Key`.
    pub fn named(provider: Provider, name: &str, value: &str) -> Self {
        Self {
            provider,
            header: format!("{}: {}", name, value.trim()),
        }
    }
}

/// Lowercased host of an `http(s)://` URL, without userinfo, port, or path.
fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?,
        None => host_port.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Hosts a credential for `provider` may be sent to. Self-hosted endpoints come from the env the
/// CI runner or user already sets for that provider.
fn api_hosts(provider: Provider) -> Vec<String> {
    let env_host = |var: &str| env::var(var).ok().and_then(|u| host_of(&u));
    let hosts: Vec<Option<String>> = match provider {
        Provider::GitHub => vec![Some("api.github.com".into()), env_host("GITHUB_API_URL")],
        Provider::GitLab => vec![Some("gitlab.com".into()), env_host("CI_API_V4_URL")],
        Provider::CircleCi => vec![Some("circleci.com".into())],
        Provider::Bitbucket => vec![Some("api.bitbucket.org".into()), env_host("BITBUCKET_API_URL")],
        Provider::Infracost => vec![Some("pricing.api.infracost.io".into())],
        Provider::Typesafe => vec![env_host("TYPESAFE_API_URL")],
        Provider::MiniciCloud => vec![
            Some("minici.dev".into()),
            env_host("MINICI_API_URL"),
            env_host("MINICI_CLOUD_URL"),
        ],
    };
    hosts.into_iter().flatten().collect()
}

/// Refuses unless `url` is `https://` and its host is one of `provider`'s API hosts.
pub fn check_host(provider: Provider, url: &str) -> io::Result<()> {
    let host = url.starts_with("https://").then(|| host_of(url)).flatten();
    match host {
        Some(h) if api_hosts(provider).contains(&h) => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("refusing to send {} credentials to a non-{} API URL", provider.name(), provider.name()),
        )),
    }
}

/// Double-quoted curl config string.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Curl config fed on stdin: the URL, the credential header, `max-redirs = 0` when a credential is
/// attached, and the request body (must not start with `@`, which curl would read as a file name).
fn config(url: &str, auth: Option<&Auth>, body: Option<&str>) -> String {
    let mut conf = format!("url = {}\n", quote(url));
    if let Some(a) = auth {
        conf.push_str("max-redirs = \"0\"\n");
        conf.push_str(&format!("header = {}\n", quote(&a.header)));
    }
    if let Some(b) = body {
        conf.push_str(&format!("data-binary = {}\n", quote(b)));
    }
    conf
}

/// argv for curl: the caller's flags and `-K -`. The URL, credentials and body all travel on stdin.
fn argv(args: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    v.extend(["-K".to_string(), "-".to_string()]);
    v
}

/// Runs `curl <args> <url>` with `auth` and `body` supplied through the curl config on stdin.
/// Returns `Err` (without contacting anything) when a credential is attached to a non-API host.
pub fn request(url: &str, args: &[&str], auth: Option<&Auth>, body: Option<&str>) -> io::Result<Output> {
    if let Some(a) = auth {
        check_host(a.provider, url)?;
    }
    let mut child = Command::new("curl")
        .args(argv(args))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        // curl may exit before reading its config; that shows up as its exit status.
        let _ = stdin.write_all(config(url, auth, body).as_bytes());
    }
    child.wait_with_output()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "tok-SECRET-9f3a";

    fn all_providers() -> [Provider; 7] {
        [
            Provider::GitHub,
            Provider::GitLab,
            Provider::CircleCi,
            Provider::Bitbucket,
            Provider::Infracost,
            Provider::Typesafe,
            Provider::MiniciCloud,
        ]
    }

    #[test]
    fn argv_never_contains_the_token_for_any_provider() {
        let urls = [
            "https://api.github.com/repos/o/r",
            "https://gitlab.com/api/v4/projects/1",
            "https://circleci.com/api/v2/me",
            "https://api.bitbucket.org/2.0/repositories/o/r",
            "https://pricing.api.infracost.io/graphql",
            "https://typesafe.example.com/v1/systemone",
            "https://minici.dev/v1/cloud/me",
        ];
        for (p, url) in all_providers().into_iter().zip(urls) {
            let auths = [
                Auth::bearer(p, TOKEN),
                Auth::named(p, "PRIVATE-TOKEN", TOKEN),
                Auth::named(p, "Circle-Token", TOKEN),
                Auth::named(p, "X-Api-Key", TOKEN),
            ];
            for a in &auths {
                let argv = argv(&["-fsSL", "--connect-timeout", "4"]);
                assert!(argv.iter().all(|arg| !arg.contains(TOKEN) && !arg.contains(url)), "secret leaked into argv for {}", url);
                let conf = config(url, Some(a), Some("{\"body\":1}"));
                assert!(conf.contains(TOKEN), "token must travel in the stdin config");
                assert!(conf.contains("max-redirs = \"0\""));
            }
        }
    }

    #[test]
    fn github_token_refused_for_other_hosts() {
        for url in [
            "https://evil.example.com/repos/o/r",
            "https://api.github.com.evil.example.com/repos/o/r",
            "https://api.github.com@evil.example.com/repos/o/r",
            "https://evil.example.com/?next=api.github.com",
            "http://api.github.com/repos/o/r",
            "api.github.com/repos/o/r",
        ] {
            assert!(check_host(Provider::GitHub, url).is_err(), "should refuse {}", url);
        }
        assert!(check_host(Provider::GitHub, "https://api.github.com/repos/o/r").is_ok());
    }

    #[test]
    fn request_refuses_before_spawning_curl() {
        let auth = Auth::named(Provider::GitLab, "PRIVATE-TOKEN", TOKEN);
        let err = request("https://api.github.com/user", &["-fsS"], Some(&auth), None).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(!err.to_string().contains(TOKEN));
    }

    #[test]
    fn host_parsing_handles_port_userinfo_and_ipv6() {
        assert_eq!(host_of("https://API.GitHub.com:443/x?y"), Some("api.github.com".into()));
        assert_eq!(host_of("https://u:p@api.github.com/x"), Some("api.github.com".into()));
        assert_eq!(host_of("https://[::1]:8080/x"), Some("::1".into()));
        assert_eq!(host_of("https:///x"), None);
    }

    #[test]
    fn quote_escapes_config_metacharacters() {
        assert_eq!(quote("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
