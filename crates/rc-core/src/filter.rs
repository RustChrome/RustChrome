//! Shared request filtering, per-site shield and per-site zoom memory.
//!
//! The filter syntax is an EasyList-derived subset: comments (`!`, `#`),
//! `||host^` host anchors, `|` start/end anchors, `*` wildcards, `^`
//! separator wildcards, `@@` exceptions and `$` options (`third-party`,
//! `domain=...`), plus uBlock-style cosmetic rules (`##`, `#@#`) that hide ad
//! elements via injected CSS.
//!
//! The bundled rules are a compact, offline, hand-maintained subset of
//! EasyList, uBlock Origin filters and EasyPrivacy for common ad and tracker
//! hosts. They are not a full filter-list download; users can drop their own
//! EasyList/uBlock-format file in `<data_dir>/filters.txt` (one rule per line,
//! `!` comments).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::features::host_of;

/// Compact EasyList-derived advertising patterns.
pub const EASYLIST_DERIVED: &[&str] = &[
    "||doubleclick.net^",
    "||googlesyndication.com^",
    "||googleadservices.com^",
    "||googleserving.com^",
    "||google-analytics.com^",
    "||adservice.google.com^",
    "||ads.google.com^",
    "||pagead2.googlesyndication.com^",
    "||adnxs.com^",
    "||rubiconproject.com^",
    "||pubmatic.com^",
    "||openx.net^",
    "||casalemedia.com^",
    "||scorecardresearch.com^",
    "||quantserve.com^",
    "||taboola.com^",
    "||outbrain.com^",
    "||criteo.com^",
    "||criteo.net^",
    "||amazon-adsystem.com^",
    "||ads-twitter.com^",
    "||facebook.net^$third-party",
    "||connect.facebook.net^$third-party",
    "||ads.yahoo.com^",
    "||ad.doubleclick.net^",
    "||googletagmanager.com^",
    "||adsrvr.org^",
    "||advertising.com^",
    "||2mdn.net^",
    "||yieldmo.com^",
    "||sharethrough.com^",
    "||indexww.com^",
    "||media.net^",
    "||popads.net^",
    "||propellerclick.com^",
    // uBlock Origin / EasyList commonly hit ad hosts (offline subset).
    "||adsymptotic.com^",
    "||adform.net^",
    "||adcolony.com^",
    "||unityads.net^",
    "||vungle.com^",
    "||inmobi.com^",
    "||tapjoy.com^",
    "||chartboost.com^",
    "||applovin.com^",
    "||bidswitch.net^",
    "||rubiconsystems.com^",
    "||smartadserver.com^",
    "||sovrn.com^",
    "||sonobi.com^",
    "||gumgum.com^",
    "||triplelift.com^",
    "||teads.tv^",
    "||adtheorent.com^",
    "||ads.pubmatic.com^",
    "||securepubads.g.doubleclick.net^",
    "||pagead2.googlesyndication.com^",
    "||googleads.g.doubleclick.net^",
    "||tpc.googlesyndication.com^",
    "||static.doubleclick.net^",
    "||ad.doubleclick.net^",
    "||ad.turn.com^",
    "||media6degrees.com^",
    "||bluekai.com^",
    "||demandbase.com^",
    "||kruxdigital.com^",
    "||aggregateknowledge.com^",
    "||nexus.ensighten.com^",
    "||ads.betfair.com^",
    "||ads.yandex.com^",
    "||ad.mail.ru^",
    "||ads.vk.com^",
    "||banners.rambler.ru^",
    "||reklama.yandex.ru^",
];

/// Compact EasyPrivacy-derived tracker patterns.
pub const EASYPRIVACY_DERIVED: &[&str] = &[
    "||doubleclick.net^",
    "||google-analytics.com^",
    "||googletagmanager.com^",
    "||googlesyndication.com^",
    "||scorecardresearch.com^",
    "||quantserve.com^",
    "||connect.facebook.net^$third-party",
    "||pixel.facebook.com^",
    "||bat.bing.com^",
    "||analytics.tiktok.com^",
    "||static.ads-twitter.com^",
    "||analytics.twitter.com^",
    "||tracker.instagram.com^",
    "||sentry.io^$third-party",
    "||hotjar.com^$third-party",
    "||mixpanel.com^$third-party",
    "||segment.io^$third-party",
    "||segment.com^$third-party",
    "||fullstory.com^$third-party",
    "||mouseflow.com^$third-party",
    "||newrelic.com^$third-party",
    "||nr-data.net^$third-party",
    "||cloudflareinsights.com^$third-party",
    "||clarity.ms^$third-party",
    "||matomo.cloud^$third-party",
    "||piwik.pro^$third-party",
    "||branch.io^$third-party",
    "||adjust.com^$third-party",
    "||appsflyer.com^$third-party",
    "||mp.baidu.com^",
    "||hm.baidu.com^",
    "||yandex.ru/metrika^",
    "||mc.yandex.ru^",
    // uBlock filters – Privacy subset.
    "||pixel.quantserve.com^",
    "||sb.scorecardresearch.com^",
    "||ssl.google-analytics.com^",
    "||www.google-analytics.com^",
    "||stats.g.doubleclick.net^",
    "||bat.bing.net^",
    "||px.ads.linkedin.com^",
    "||snap.licdn.com^",
    "||analytics.pinterest.com^",
    "||ct.pinterest.com^",
    "||static.ads-twitter.com^",
    "||ad.doubleclick.net^",
    "||googleads.g.doubleclick.net^",
    "||securepubads.g.doubleclick.net^",
    "||connect.facebook.net^$third-party",
    "||pixel.facebook.com^",
    "||analytics.tiktok.com^",
    "||cdn.segment.com^",
    "||api.segment.io^",
    "||metrika.yandex.ru^",
    "||yandex.st/metrika^",
];

/// Bundled uBlock-style cosmetic rules (`domains##selector`, `#@#` exceptions).
/// Selectors are plain CSS; they hide page elements, not network requests.
pub const UBLOCK_COSMETICS: &[&str] = &[
    "##[id^=\"ad-\"],[id^=\"ads-\"],[class^=\"ad-\"],[class*=\" ad-\"],[class*=\" advert\"],[class*=\" sponsored\"]",
    "##.ad-banner,.ad-container,.ad-wrapper,.ad-slot,.advert,.advertisement,.adsbygoogle,.sponsored",
    "##iframe[src*=\"doubleclick\"],iframe[src*=\"googlesyndication\"],iframe[src*=\"adservice\"]",
    "##ins.adsbygoogle,div[data-ad-client],div[data-ad-slot]",
];

/// A cosmetic hiding rule (`##` or `#@#` exception).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CosmeticRule {
    /// Empty = applies to every site; otherwise site/domain suffixes.
    pub domains: Vec<String>,
    pub selector: String,
    pub exception: bool,
}

/// Parse one uBlock/EasyList cosmetic rule. Returns `None` for network rules.
pub fn parse_cosmetic(raw: &str) -> Option<CosmeticRule> {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('!') {
        return None;
    }
    let (left, right, exception) = if let Some((l, r)) = line.split_once("#@#") {
        (l, r, true)
    } else if let Some((l, r)) = line.split_once("##") {
        (l, r, false)
    } else {
        return None;
    };
    let selector = right.trim();
    if selector.is_empty()
        || selector.contains('<')
        || selector.contains('{')
        || selector.contains('}')
    {
        return None;
    }
    let domains = left
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_start_matches('~').to_ascii_lowercase())
        .collect();
    Some(CosmeticRule {
        domains,
        selector: selector.to_string(),
        exception,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterRule {
    pub exception: bool,
    pub start_anchor: bool,
    pub end_anchor: bool,
    pub host_anchor: bool,
    pub third_party_only: bool,
    /// Optional `domain=a.com|b.com` restriction (`~` prefix = negation).
    pub domains: Vec<String>,
    pub pattern: String,
    /// Loaded from the user's `<data_dir>/filters.txt` rather than bundled.
    pub custom: bool,
}

/// Parse one EasyList/uBlock-style network rule. Returns `None` for comments,
/// blank lines and cosmetic rules (use `parse_cosmetic` for those).
pub fn parse_rule(raw: &str) -> Option<FilterRule> {
    let line = raw.trim();
    if line.is_empty()
        || line.starts_with('!')
        || line.starts_with('#')
        || line.contains("##")
        || line.contains("#@#")
    {
        return None;
    }
    let mut rest = line;
    let mut exception = false;
    if let Some(r) = rest.strip_prefix("@@") {
        exception = true;
        rest = r;
    }
    let mut third_party_only = false;
    let mut domains: Vec<String> = Vec::new();
    if let Some((body, opts)) = rest.rsplit_once('$') {
        rest = body;
        for opt in opts.split(',') {
            if opt.eq_ignore_ascii_case("third-party") || opt.eq_ignore_ascii_case("3p") {
                third_party_only = true;
            } else if let Some(val) = opt
                .strip_prefix("domain=")
                .or_else(|| opt.strip_prefix("~domain="))
            {
                let negated = opt.starts_with('~');
                for d in val.split('|').filter(|s| !s.is_empty()) {
                    let mut e = d.to_ascii_lowercase();
                    if negated {
                        e.insert(0, '~');
                    }
                    domains.push(e);
                }
            }
            // Other options (script, image, etc.) are ignored: ignoring an
            // option can only broaden a rule, never silently invent a block.
        }
    }
    if rest.is_empty() {
        return None;
    }
    let start_anchor = rest.starts_with('|') && !rest.starts_with("||");
    let host_anchor = rest.starts_with("||");
    if host_anchor {
        rest = &rest[2..];
    } else if start_anchor {
        rest = &rest[1..];
    }
    let end_anchor = rest.ends_with('|');
    if end_anchor {
        rest = &rest[..rest.len() - 1];
    }
    if rest.is_empty() {
        return None;
    }
    Some(FilterRule {
        exception,
        start_anchor,
        end_anchor,
        host_anchor,
        third_party_only,
        domains,
        pattern: rest.to_ascii_lowercase(),
        custom: false,
    })
}

fn is_separator(c: char) -> bool {
    !c.is_ascii_alphanumeric() && !matches!(c, '-' | '.' | '%')
}

/// Match an EasyList pattern anchored at the start of `text`, returning the
/// number of characters consumed. `*` matches anything; `^` matches one
/// separator or the end of the string.
fn prefix_match_end(pattern: &str, text: &str) -> Option<usize> {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut dp = vec![false; t.len() + 1];
    dp[0] = true;
    for pc in p {
        let mut next = vec![false; t.len() + 1];
        match pc {
            '*' => {
                let mut seen = false;
                for i in 0..=t.len() {
                    seen |= dp[i];
                    next[i] = seen;
                }
            }
            '^' => {
                for i in 0..t.len() {
                    if dp[i] && is_separator(t[i]) {
                        next[i + 1] = true;
                    }
                }
                if dp[t.len()] {
                    next[t.len()] = true;
                }
            }
            c => {
                for i in 0..t.len() {
                    if dp[i] && t[i].eq_ignore_ascii_case(&c) {
                        next[i + 1] = true;
                    }
                }
            }
        }
        dp = next;
        if !dp.iter().any(|&b| b) {
            return None;
        }
    }
    (0..=t.len()).rev().find(|&i| dp[i])
}

fn prefix_match(pattern: &str, text: &str) -> bool {
    prefix_match_end(pattern, text).is_some()
}

impl FilterRule {
    /// `site` is the top-level document host; `url` is the request URL.
    /// `third_party` is `None` when the engine does not report it.
    pub fn matches(&self, url: &str, site: Option<&str>, third_party: Option<bool>) -> bool {
        let lower = url.to_ascii_lowercase();
        if self.host_anchor {
            // `||foo^` may begin at the host start or right after a separator
            // (a subdomain boundary), never in the middle of a label.
            let Some((_, after)) = lower.split_once("://") else {
                return false;
            };
            if !prefix_match(&self.pattern, after)
                && !after.char_indices().any(|(i, c)| {
                    (c == '.' || is_separator(c))
                        && prefix_match(&self.pattern, &after[i + c.len_utf8()..])
                })
            {
                return false;
            }
        } else if self.start_anchor || self.end_anchor {
            let matches_at = |i: usize| -> bool {
                let suffix = &lower[i..];
                match prefix_match_end(&self.pattern, suffix) {
                    Some(used) => !self.end_anchor || used == suffix.chars().count(),
                    None => false,
                }
            };
            if self.start_anchor {
                if !matches_at(0) {
                    return false;
                }
            } else if !lower.char_indices().any(|(i, _)| matches_at(i)) {
                return false;
            }
        } else if !lower
            .char_indices()
            .any(|(i, _)| prefix_match(&self.pattern, &lower[i..]))
        {
            return false;
        }
        if self.third_party_only && third_party != Some(true) {
            return false;
        }
        if !self.domains.is_empty() {
            let Some(site) = site else { return false };
            let site = site.to_ascii_lowercase();
            let mut positive = false;
            let mut excluded = false;
            for d in &self.domains {
                if let Some(inc) = d.strip_prefix('~') {
                    if domain_matches(&site, inc) {
                        excluded = true;
                    }
                } else {
                    positive = true;
                    if domain_matches(&site, d) {
                        return true;
                    }
                }
            }
            if excluded || positive {
                return false;
            }
        }
        true
    }
}

fn domain_matches(site: &str, rule: &str) -> bool {
    site == rule || site.ends_with(&format!(".{rule}"))
}

#[derive(Clone, Debug, Default)]
pub struct FilterList {
    pub rules: Vec<FilterRule>,
    pub cosmetics: Vec<CosmeticRule>,
}

impl FilterList {
    pub fn parse(text: &str) -> Self {
        Self {
            rules: text.lines().filter_map(parse_rule).collect(),
            cosmetics: text.lines().filter_map(parse_cosmetic).collect(),
        }
    }

    pub fn from_static(lines: &[&str]) -> Self {
        Self {
            rules: lines.iter().filter_map(|l| parse_rule(l)).collect(),
            cosmetics: lines.iter().filter_map(|l| parse_cosmetic(l)).collect(),
        }
    }

    pub fn add(&mut self, rule: FilterRule) {
        self.rules.push(rule);
    }

    /// `Some(true)` = blocked by a normal rule, `Some(false)` = forced allow by
    /// an exception, `None` = no matching rule.
    pub fn decision(
        &self,
        url: &str,
        site: Option<&str>,
        third_party: Option<bool>,
    ) -> Option<bool> {
        let mut decision = None;
        for r in &self.rules {
            if r.matches(url, site, third_party) {
                decision = Some(!r.exception);
            }
        }
        decision
    }
}

fn builtin_ads() -> &'static FilterList {
    static LIST: OnceLock<FilterList> = OnceLock::new();
    LIST.get_or_init(|| FilterList::from_static(EASYLIST_DERIVED))
}

fn builtin_trackers() -> &'static FilterList {
    static LIST: OnceLock<FilterList> = OnceLock::new();
    LIST.get_or_init(|| FilterList::from_static(EASYPRIVACY_DERIVED))
}

fn builtin_cosmetics() -> &'static [CosmeticRule] {
    static LIST: OnceLock<Vec<CosmeticRule>> = OnceLock::new();
    LIST.get_or_init(|| {
        UBLOCK_COSMETICS
            .iter()
            .filter_map(|l| parse_cosmetic(l))
            .collect()
    })
}

/// User-supplied EasyList/uBlock-format rules, merged with the bundled ones.
pub fn load_filters() -> FilterList {
    let mut list = FilterList::default();
    list.rules.extend(builtin_ads().rules.iter().cloned());
    list.rules.extend(builtin_trackers().rules.iter().cloned());
    list.cosmetics.extend_from_slice(builtin_cosmetics());
    let path = crate::data_dir().join("filters.txt");
    if let Ok(text) = std::fs::read_to_string(path) {
        let parsed = FilterList::parse(&text);
        for mut rule in parsed.rules {
            rule.custom = true;
            list.rules.push(rule);
        }
        list.cosmetics.extend(parsed.cosmetics);
    }
    list
}

// ------------------------------------------------------------ per-site shield

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SiteShield {
    pub host: String,
    /// `false` = shield disabled for this site (everything allowed).
    pub enabled: bool,
}

pub fn shields_path() -> PathBuf {
    crate::data_dir().join("shields.json")
}

pub fn load_shields() -> Vec<SiteShield> {
    std::fs::read_to_string(shields_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<SiteShield>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_shields(shields: &[SiteShield]) -> std::io::Result<()> {
    let tmp = shields_path().with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(shields)?)?;
    std::fs::rename(&tmp, shields_path())
}

/// Toggle the shield for `host`. Returns the new enabled state.
pub fn toggle_shield(host: &str, shields: &mut Vec<SiteShield>) -> bool {
    let host = host.to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    let prefs = crate::store::Prefs::load();
    let default_on = prefs.block_ads || prefs.block_trackers;
    if let Some(entry) = shields.iter_mut().find(|s| s.host == host) {
        entry.enabled = !entry.enabled;
        return entry.enabled;
    }
    let next = !default_on;
    shields.push(SiteShield {
        host,
        enabled: next,
    });
    next
}

/// Resolve the shield for a bare hostname (`url` is not needed here).
pub fn shield_enabled(shields: &[SiteShield], host: &str, default: bool) -> bool {
    if host.is_empty() {
        return default;
    }
    let host = host.to_ascii_lowercase();
    shields
        .iter()
        .filter(|s| host_matches(&s.host, &host))
        .max_by_key(|s| s.host.len())
        .map(|s| s.enabled)
        .unwrap_or(default)
}

fn host_matches(rule: &str, site: &str) -> bool {
    site == rule || site.ends_with(&format!(".{rule}"))
}

/// Decide whether a request should be blocked, honouring the shield and the
/// two opt-in categories. Exceptions in `filters` always win.
pub fn should_block(
    filters: &FilterList,
    shields: &[SiteShield],
    url: &str,
    site: Option<&str>,
    third_party: Option<bool>,
    block_ads: bool,
    block_trackers: bool,
) -> bool {
    if !block_ads && !block_trackers {
        return false;
    }
    let default = block_ads || block_trackers;
    let derived_site = host_of(url);
    let top = site.or(derived_site.as_deref());
    if !shield_enabled(shields, top.unwrap_or(""), default) {
        return false;
    }
    let Some(decision) = filters.decision(url, top, third_party) else {
        return false;
    };
    if !decision {
        return false;
    }
    let in_ads = builtin_ads().decision(url, top, third_party) == Some(true);
    let in_trackers = builtin_trackers().decision(url, top, third_party) == Some(true);
    let custom = FilterList {
        cosmetics: Vec::new(),
        rules: filters
            .rules
            .iter()
            .filter(|r| r.custom && !r.exception)
            .cloned()
            .collect(),
    };
    let in_custom = custom.decision(url, top, third_party) == Some(true);
    (block_ads && (in_ads || in_custom)) || (block_trackers && (in_trackers || in_custom))
}

/// Small script used on engines without a request-level API. It guards the
/// dynamic network APIs; static parser-loaded subresources are not covered.
pub const NETWORK_GUARD_JS: &str = r##"
(() => {
  const RULES = __RULES__;
  const SHIELDS = __SHIELDS__;
  const DEFAULT = __DEFAULT__;
  const site = location.hostname.toLowerCase();
  let shield = DEFAULT;
  let best = -1;
  for (const s of SHIELDS) {
    if (site === s.host || site.endsWith('.' + s.host)) {
      if (s.host.length > best) { best = s.host.length; shield = s.enabled; }
    }
  }
  if (!shield) return;
  const COSMETICS = __COSMETICS__;
  if (COSMETICS.length) {
    const applies = (r) => !r.domains.length || r.domains.some(d => site === d || site.endsWith('.' + d));
    const active = COSMETICS.filter(applies);
    const except = new Set(active.filter(r => r.exception).map(r => r.selector));
    const selectors = active.filter(r => !r.exception && !except.has(r.selector)).map(r => r.selector);
    if (selectors.length) {
      const st = document.createElement('style');
      st.textContent = selectors.join(',') + '{display:none!important}';
      (document.head || document.documentElement).appendChild(st);
    }
  }
  if (!RULES.length) return;
  const host = (u) => { try { return new URL(u, location.href).hostname.toLowerCase(); } catch (e) { return ''; } };
  const blocked = (u) => {
    const h = host(u);
    if (!h || h === site || h.endsWith('.' + site)) return false;
    return RULES.some(r => h === r || h.endsWith('.' + r));
  };
  const origFetch = window.fetch;
  if (origFetch) window.fetch = function (input, init) {
    const u = typeof input === 'string' ? input : (input && input.url) || '';
    if (blocked(u)) return Promise.reject(new TypeError('Blocked by RustChrome shield'));
    return origFetch.apply(this, arguments);
  };
  const ox = XMLHttpRequest.prototype.open;
  if (ox) XMLHttpRequest.prototype.open = function (m, u) {
    if (blocked(String(u))) throw new TypeError('Blocked by RustChrome shield');
    return ox.apply(this, arguments);
  };
  const patchSrc = (proto, prop) => {
    if (!proto) return;
    const d = Object.getOwnPropertyDescriptor(proto, prop);
    if (!d || !d.set || !d.get) return;
    Object.defineProperty(proto, prop, {
      get: d.get,
      set: function (v) { return d.set.call(this, blocked(String(v)) ? 'about:blank' : v); },
      configurable: true, enumerable: d.enumerable
    });
  };
  patchSrc(window.HTMLImageElement && HTMLImageElement.prototype, 'src');
  patchSrc(window.HTMLScriptElement && HTMLScriptElement.prototype, 'src');
  patchSrc(window.HTMLIFrameElement && HTMLIFrameElement.prototype, 'src');
})();
"##;

/// Hosts blocked by the network guard (host-anchored tracker/ad rules only).
pub fn guard_hosts(filters: &FilterList, block_ads: bool, block_trackers: bool) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    let exceptions: Vec<&str> = filters
        .rules
        .iter()
        .filter(|r| r.exception && r.host_anchor)
        .map(|r| r.pattern.as_str())
        .collect();
    for r in &filters.rules {
        if r.exception || !r.host_anchor || r.third_party_only || !r.domains.is_empty() {
            continue;
        }
        let host = r.pattern.trim_end_matches('^').trim_end_matches('/');
        if host.is_empty()
            || host.contains('*')
            || host.contains('^')
            || host.contains('/')
            || !host.contains('.')
        {
            continue;
        }
        let allowed = (block_ads && builtin_ads().rules.contains(r))
            || (block_trackers && builtin_trackers().rules.contains(r))
            || (r.custom && (block_ads || block_trackers));
        if !allowed {
            continue;
        }
        let exempt = exceptions.iter().any(|e| {
            e.strip_prefix(host)
                .map(|rest| rest.starts_with('^'))
                .unwrap_or(false)
        });
        if !exempt {
            out.insert(host.to_string());
        }
    }
    out.into_iter().collect()
}

pub fn guard_js(
    hosts: &[String],
    shields: &[SiteShield],
    default: bool,
    cosmetics: &[CosmeticRule],
) -> String {
    let list = serde_json::to_string(hosts).unwrap_or_else(|_| "[]".into());
    let rules = serde_json::to_string(shields).unwrap_or_else(|_| "[]".into());
    let css = serde_json::to_string(cosmetics).unwrap_or_else(|_| "[]".into());
    NETWORK_GUARD_JS
        .replace("__RULES__", &list)
        .replace("__SHIELDS__", &rules)
        .replace("__COSMETICS__", &css)
        .replace("__DEFAULT__", if default { "true" } else { "false" })
}

// ---------------------------------------------------------- per-site zoom map

pub fn zoom_path() -> PathBuf {
    crate::data_dir().join("zoom.json")
}

pub fn load_zooms() -> BTreeMap<String, f64> {
    std::fs::read_to_string(zoom_path())
        .ok()
        .and_then(|s| serde_json::from_str::<BTreeMap<String, f64>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_zooms(map: &BTreeMap<String, f64>) -> std::io::Result<()> {
    let tmp = zoom_path().with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(map)?)?;
    std::fs::rename(&tmp, zoom_path())
}

pub fn remember_zoom(map: &mut BTreeMap<String, f64>, url: &str, zoom: f64) {
    if let Some(host) = host_of(url) {
        map.insert(host, zoom.clamp(0.25, 5.0));
    }
}

pub fn zoom_for(map: &BTreeMap<String, f64>, url: &str) -> Option<f64> {
    let host = host_of(url)?;
    map.get(&host).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easylist_syntax_parses_and_blocks() {
        let list = FilterList::from_static(&[
            "! comment",
            "example.com##.ad",
            "||ads.example.com^",
            "||tracker.test^$third-party",
            "@@||allowed.ads.example.com^",
        ]);
        assert_eq!(list.rules.len(), 3);
        assert_eq!(
            list.decision("https://ads.example.com/banner.js", Some("site.test"), None),
            Some(true)
        );
        assert_eq!(
            list.decision(
                "https://allowed.ads.example.com/ok.js",
                Some("site.test"),
                None
            ),
            Some(false)
        );
        assert_eq!(
            list.decision("https://tracker.test/p", Some("site.test"), Some(false)),
            None
        );
        assert_eq!(
            list.decision("https://tracker.test/p", Some("site.test"), Some(true)),
            Some(true)
        );
    }

    #[test]
    fn host_anchor_does_not_match_lookalikes() {
        let list = FilterList::from_static(&["||doubleclick.net^"]);
        assert_eq!(
            list.decision("https://notdoubleclick.net/x", None, None),
            None
        );
        assert_eq!(
            list.decision("https://a.doubleclick.net/x", None, None),
            Some(true)
        );
    }

    #[test]
    fn domain_option_limits_rule() {
        let list = FilterList::from_static(&["||cdn.test/a.js$domain=news.test"]);
        assert_eq!(
            list.decision("https://cdn.test/a.js", Some("news.test"), None),
            Some(true)
        );
        assert_eq!(
            list.decision("https://cdn.test/a.js", Some("blog.test"), None),
            None
        );
    }

    #[test]
    fn exceptions_win_over_blocks() {
        let mut list = FilterList::from_static(&["||ads.test^"]);
        list.add(parse_rule("@@||ads.test/allowed").unwrap());
        assert_eq!(
            list.decision("https://ads.test/allowed", None, None),
            Some(false)
        );
    }

    #[test]
    fn shields_and_categories_gate_blocking() {
        let list = FilterList::from_static(&["||doubleclick.net^"]);
        assert!(!should_block(
            &list,
            &[],
            "https://doubleclick.net/x",
            None,
            None,
            false,
            false
        ));
        assert!(should_block(
            &list,
            &[],
            "https://doubleclick.net/x",
            None,
            None,
            true,
            false
        ));
        let shields = vec![SiteShield {
            host: "site.test".into(),
            enabled: false,
        }];
        assert!(!should_block(
            &list,
            &shields,
            "https://doubleclick.net/x",
            Some("site.test"),
            None,
            true,
            false
        ));
    }

    #[test]
    fn zoom_memory_is_per_host() {
        let mut map = BTreeMap::new();
        remember_zoom(&mut map, "https://a.test/page", 1.5);
        remember_zoom(&mut map, "https://b.test/", 0.8);
        assert_eq!(zoom_for(&map, "https://a.test/other"), Some(1.5));
        assert_eq!(zoom_for(&map, "https://b.test/"), Some(0.8));
        assert_eq!(zoom_for(&map, "https://c.test/"), None);
    }

    #[test]
    fn guard_js_is_valid_json_and_host_list() {
        let hosts = guard_hosts(&load_filters(), true, true);
        assert!(hosts.contains(&"doubleclick.net".to_string()));
        let js = guard_js(&hosts, &[], true, builtin_cosmetics());
        assert!(js.contains("doubleclick.net"));
        assert!(!js.contains("__RULES__"));
        assert!(!js.contains("__COSMETICS__"));
        assert!(js.contains("adsbygoogle"));
        let c = parse_cosmetic("example.com##.promo").unwrap();
        assert_eq!(c.domains, vec!["example.com"]);
        assert!(parse_cosmetic("example.com#@#.promo").unwrap().exception);
    }
}
