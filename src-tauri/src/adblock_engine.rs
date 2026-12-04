use adblock::lists::{FilterFormat, FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

const MAX_RECENT_LOGS: usize = 60;
const BUCKET_COUNT: usize = 56;

const TRACKING_QUERY_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "utm_name",
    "fbclid",
    "gclid",
    "gbraid",
    "wbraid",
    "dclid",
    "msclkid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "igsh",
    "si",
    "spm",
    "_hsenc",
    "_hsmi",
    "vero_id",
    "rb_clickid",
    "wickedid",
    "s_cid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "epik",
    "scid",
    "yadclid",
    "yclid",
];

// Curated high-signal EasyList + EasyPrivacy + Peter Lowe + YouTube + EU/FR Ad & Tracker ruleset
const BUILTIN_FILTER_LIST: &str = r#"
! Atlas Privacy Shield — Core Network & Cosmetic Rules
! === Google / DoubleClick / YouTube Ads & Telemetry ===
||doubleclick.net^
||ad.doubleclick.net^
||googleads.g.doubleclick.net^
||pubads.g.doubleclick.net^
||securepubads.g.doubleclick.net^
||static.doubleclick.net^
||stats.g.doubleclick.net^
||cm.g.doubleclick.net^
||bid.g.doubleclick.net^
||m.doubleclick.net^
||googlesyndication.com^
||pagead2.googlesyndication.com^
||tpc.googlesyndication.com^
||ade.googlesyndication.com^
||googleadservices.com^
||www.googleadservices.com^
||adservice.google.com^
||adservice.google.fr^
||adservice.google.de^
||adservice.google.co.uk^
||adservice.google.es^
||adservice.google.it^
||adservice.google.ca^
||adservice.google.be^
||adservice.google.ch^
||googletagmanager.com^
||www.googletagmanager.com^
||google-analytics.com^
||www.google-analytics.com^
||ssl.google-analytics.com^
||analytics.google.com^
||fundingchoicesmessages.google.com^
||imasdk.googleapis.com^
||s0.2mdn.net^
||2mdn.net^
||googletagservices.com^
||www.googletagservices.com^
||partner.googleadservices.com^
||afs.googlesyndication.com^
||ampproject.org/rtv/*/v0/amp-ad^
||cdn.ampproject.org/v0/amp-ad^
||google.com/pagead/^
||google.fr/pagead/^
||google.com/aclk^
||google.fr/aclk^
||google.com/adsid/^
||play.google.com/log^
||ads.youtube.com^
||youtube.com/api/stats/ads^
||youtube.com/pagead/^
||youtube.com/ptracking^
||youtube.com/get_midroll_info^
||youtube.com/youtubei/v1/player/ad_break^
||youtube.com/pcs/activeview^
||youtube.com/api/stats/atr^
/videoplayback?*&oad=
/videoplayback?*&ctier=L
/pagead/lvz?
/pagead/conversion
/pagead/adview
/pagead/interaction
/api/stats/ads?
/get_midroll_info?

! === Search Engine Sponsored Ad Endpoints ===
||duckduckgo.com/y.js^
||improving.duckduckgo.com^
||links.duckduckgo.com/m.js^
||bing.com/aclick^
||bat.bing.com^
||bat.bing.net^
||r.msn.com^
||c.bing.com/c.gif^
||c.msn.com/c.gif^
||ads.yahoo.com^
||gemini.yahoo.com^
||beap.gemini.yahoo.com^
||adserver.yahoo.com^
||analytics.yahoo.com^
||udc.yahoo.com^
||mc.yandex.ru^
||an.yandex.ru^
||yabs.yandex.ru^

! === Social Networks Trackers & Pixels ===
||connect.facebook.net^$third-party
||pixel.facebook.com^
||an.facebook.com^
||tr.facebook.com^
||graph.facebook.com/*/activities^
||analytics.tiktok.com^
||ads.tiktok.com^
||ads-api.tiktok.com^
||ads-sg.tiktok.com^
||business-api.tiktok.com^
||sc-static.net^$third-party
||tr.snapchat.com^
||ads.linkedin.com^
||px.ads.linkedin.com^
||snap.licdn.com^
||ads-twitter.com^
||ads-api.twitter.com^
||analytics.twitter.com^
||static.ads-twitter.com^
||t.co/i/adsct^
||ads.reddit.com^
||events.reddit.com^
||events.redditmedia.com^
||alb.reddit.com^
||pixel.reddit.com^
||reddit.com/api/v1/send_pixel^
||ads.pinterest.com^
||analytics.pinterest.com^
||trk.pinterest.com^
||ct.pinterest.com^
||ads.twitch.tv^
||spade.twitch.tv^
||pubads.twitch.tv^

! === Programmatic SSP / DSP / Native / Video Ad Networks ===
||amazon-adsystem.com^
||aax.amazon-adsystem.com^
||c.amazon-adsystem.com^
||fls-na.amazon-adsystem.com^
||fls-eu.amazon-adsystem.com^
||criteo.com^
||criteo.net^
||bidder.criteo.com^
||gum.criteo.com^
||static.criteo.net^
||outbrain.com^
||outbrainimg.com^
||widgets.outbrain.com^
||taboola.com^
||taboolasyndication.com^
||cdn.taboola.com^
||trc.taboola.com^
||teads.tv^
||teads.net^
||a.teads.tv^
||pubmatic.com^
||ads.pubmatic.com^
||hbopenbid.pubmatic.com^
||rubiconproject.com^
||fastlane.rubiconproject.com^
||pixel.rubiconproject.com^
||openx.net^
||rtb.openx.net^
||adnxs.com^
||adnxs-simple.com^
||ib.adnxs.com^
||secure.adnxs.com^
||appnexus.com^
||xandr.com^$third-party
||casalemedia.com^
||htlb.casalemedia.com^
||indexww.com^
||as-sec.casalemedia.com^
||3lift.com^
||tlx.3lift.com^
||eb2.3lift.com^
||smartadserver.com^
||sascdn.com^
||smartadserver.fr^
||equativ.com^
||adsafeprotected.com^
||pixel.adsafeprotected.com^
||doubleverify.com^
||tps.doubleverify.com^
||moatads.com^
||z.moatads.com^
||scorecardresearch.com^
||sb.scorecardresearch.com^
||quantserve.com^
||pixel.quantserve.com^
||quantcast.com^$third-party
||chartbeat.com^
||static.chartbeat.com^
||mab.chartbeat.com^
||hotjar.com^
||hotjar.io^
||clarity.ms^
||mixpanel.com^
||api-js.mixpanel.com^
||segment.io^
||api.segment.io^
||cdn.segment.com^
||segment.com^$third-party
||amplitude.com^
||api2.amplitude.com^
||fullstory.com^
||rs.fullstory.com^
||logrocket.io^
||mouseflow.com^
||crazyegg.com^
||luckyorange.com^
||optimizely.com^
||cdn.optimizely.com^
||braze.com^
||onesignal.com^$third-party
||adroll.com^
||d.adroll.com^
||bidswitch.net^
||x.bidswitch.net^
||demdex.net^
||dpm.demdex.net^
||omtrdc.net^
||2o7.net^
||krxd.net^
||beacon.krxd.net^
||bluekai.com^
||tags.bluekai.com^
||rlcdn.com^
||liadm.com^
||id5-sync.com^
||uidapi.com^
||yieldmo.com^
||yieldlab.net^
||improvedigital.com^
||adition.com^
||adsrvr.org^
||match.adsrvr.org^
||thetradedesk.com^
||rtbhouse.com^
||creativecdn.com^$third-party
||sharethrough.com^
||btlr.sharethrough.com^
||revcontent.com^
||trends.revcontent.com^
||mgid.com^
||jsc.mgid.com^
||servicer.mgid.com^
||adform.net^
||track.adform.net^
||serving-sys.com^
||bs.serving-sys.com^
||flashtalking.com^
||sizmek.com^
||innovid.com^
||zedo.com^
||skimresources.com^
||viglink.com^
||narrativ.com^
||seedtag.com^
||s.seedtag.com^
||ogury.com^
||ogury.io^
||presage.io^
||gumgum.com^
||kargo.com^
||primis.tech^
||live.primis.tech^
||connatix.com^
||aniview.com^
||brid.tv^
||spotxchange.com^
||spotx.tv^
||springserve.com^
||stickyadstv.com^
||freewheel.tv^
||fwmrm.net^
||exoclick.com^
||a.exoclick.com^
||realsrv.com^
||popads.net^
||c1.popads.net^
||popcash.net^
||propellerads.com^
||hilltopads.net^
||adsterra.com^
||monetag.com^
||clickadu.com^
||zemanta.com^
||33across.com^
||conversantmedia.com^
||dotomi.com^
||sonobi.com^
||undertone.com^
||nativo.com^
||dianomi.com^
||1rx.io^
||optad360.com^
||setupad.com^
||vdo.ai^
||avantisvideo.com^
||anyclip.com^
||adhese.com^
||mediarithmics.com^
||weborama.com^
||weborama.fr^
||media.net^
||contextual.media.net^
||prebid.org^$third-party
||kameleoon.eu^$third-party
||kameleoon.com^$third-party
||abtasty.com^$third-party
||contentsquare.net^
||t.contentsquare.net^

! === Analytics, Attribution & Crash Trackers ===
||browser-intake-datadoghq.com^
||rum.browser-intake-datadoghq.com^
||sentry.io^$third-party
||ingest.sentry.io^
||bugsnag.com^
||newrelic.com^
||js-agent.newrelic.com^
||nr-data.net^
||bam.nr-data.net^
||branch.io^
||app.link^$third-party
||adjust.com^
||appsflyer.com^
||kochava.com^
||singular.net^
||hs-analytics.net^
||hs-banner.com^
||hsadspixel.net^
||hubspot.com^$third-party
||pardot.com^$third-party
||marketo.net^
||mktoresp.com^
||xiti.com^
||aticdn.net^
||piano.io^$third-party
||tinypass.com^
||heapanalytics.com^
||pendo.io^$third-party
||intercom.io^$third-party
||drift.com^$third-party

! === Cookie Banners & Consent Trackers (EU / FR / Global) ===
||cookiebot.com^$third-party
||consent.cookiebot.com^
||onetrust.com^$third-party
||cdn.cookielaw.org^
||cookielaw.org^
||cdn-cookieyes.com^
||didomi.io^
||sdk.privacy-center.org^
||privacy-center.org^
||consensu.org^
||quantcast.mgr.consensu.org^
||appconsent.io^
||sfbx.io^
||axept.io^$third-party
||trustarc.com^$third-party
||consent.trustarc.com^
||truste.com^$third-party
||tarteaucitron.io^$third-party
||iubenda.com^$third-party
||usercentrics.eu^
||app.usercentrics.eu^
||sourcepoint.com^
||sp-prod.net^

! === High-Signal Generic Ad Path Tokens ===
/adserver.
/adservice.
/pagead/
/ads/js/
/ads/prebid
/prebid.js
/prebid-
/advertisement.
/popunder.
/telemetry/
/pixel.gif
/beacon.js
/adframe.
/show_ads.
/adsbygoogle.
/pubads_impl
/imasdk/
/sponsored/
/ad-delivery/
/ad_banner

! === Cosmetic Ad Container Selectors ===
##.adsbygoogle
##ins.adsbygoogle
##[id^="google_ads_"]
##[id^="div-gpt-ad"]
##.gpt-ad
##.ad-slot
##.ad-banner
##.ad-container
##.ad-wrapper
##.sponsored-post
##.outbrain-widget
##.taboola-widget
##[id^="taboola-"]
##.OUTBRAIN
##[data-ad-unit]
##[data-ad-slot]
##[aria-label="Advertisement"]
##[aria-label="Publicité"]
##amp-ad
##ytd-ad-slot-renderer
##ytd-in-feed-ad-layout-renderer
##ytd-promoted-sparkles-web-renderer
##ytd-promoted-sparkles-text-search-renderer
##ytd-display-ad-renderer
##ytd-banner-promo-renderer
##ytd-action-companion-ad-renderer
##ytd-companion-slot-renderer
###masthead-ad
###player-ads
##.ytp-ad-overlay-container
##.ytp-ad-message-container
##div#tads
##div#bottomads
##[data-text-ad]
##li.b_ad
##[data-layout="ad"]
##.results--ads
##.result--ad
##[data-component-type="sp-sponsored-result"]
"#;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdBlockEventItem {
    pub id: u64,
    pub domain: String,
    pub url: String,
    pub resource_type: String,
    pub rule: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdBlockStats {
    pub enabled: bool,
    pub cosmetic_enabled: bool,
    pub strip_tracking_params: bool,
    pub fingerprint_shield: bool,
    pub total_blocked: u64,
    pub rules_loaded: usize,
    pub community_lists_active: bool,
    pub last_updated_ts: Option<u64>,
    pub recent_blocked: Vec<AdBlockEventItem>,
    pub daily_buckets: Vec<u32>,
}

struct InnerShield {
    engine: Engine,
    enabled: bool,
    cosmetic_enabled: bool,
    strip_tracking_params: bool,
    fingerprint_shield: bool,
    total_blocked: u64,
    next_event_id: u64,
    rules_loaded: usize,
    community_lists_active: bool,
    last_updated_ts: Option<u64>,
    recent_blocked: VecDeque<AdBlockEventItem>,
    daily_buckets: Vec<u32>,
}

#[derive(Clone)]
pub struct AdblockState {
    inner: Arc<RwLock<InnerShield>>,
}

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("GatewayBrowser").join("filters")
}

fn cache_file_path() -> PathBuf {
    cache_dir().join("community-lists.txt")
}

fn count_active_rules(raw: &str) -> usize {
    raw.lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('!') && !t.starts_with('[')
        })
        .count()
}

fn build_engine(extra_rules: Option<&str>) -> (Engine, usize, bool) {
    let mut filter_set = FilterSet::new(true);
    filter_set.add_filter_list(
        BUILTIN_FILTER_LIST.to_string(),
        ParseOptions {
            format: FilterFormat::Standard,
            ..ParseOptions::default()
        },
    );
    let mut total_rules = count_active_rules(BUILTIN_FILTER_LIST);
    let mut community_active = false;

    if let Some(extra) = extra_rules {
        let extra_count = count_active_rules(extra);
        if extra_count > 0 {
            filter_set.add_filter_list(
                extra.to_string(),
                ParseOptions {
                    format: FilterFormat::Standard,
                    ..ParseOptions::default()
                },
            );
            total_rules += extra_count;
            community_active = true;
        }
    }

    (
        Engine::new_with_filter_set(filter_set),
        total_rules,
        community_active,
    )
}

impl AdblockState {
    pub fn new() -> Self {
        let cache_path = cache_file_path();
        let cached_extra = std::fs::read_to_string(&cache_path).ok();
        let last_updated_ts = std::fs::metadata(&cache_path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        let (engine, rules_loaded, community_lists_active) =
            build_engine(cached_extra.as_deref());

        Self {
            inner: Arc::new(RwLock::new(InnerShield {
                engine,
                enabled: true,
                cosmetic_enabled: true,
                strip_tracking_params: true,
                fingerprint_shield: true,
                total_blocked: 0,
                next_event_id: 1,
                rules_loaded,
                community_lists_active,
                last_updated_ts: if community_lists_active {
                    last_updated_ts
                } else {
                    None
                },
                recent_blocked: VecDeque::with_capacity(MAX_RECENT_LOGS),
                daily_buckets: vec![0; BUCKET_COUNT],
            })),
        }
    }

    #[allow(dead_code)]
    pub fn is_enabled(&self) -> bool {
        self.inner.read().map(|g| g.enabled).unwrap_or(true)
    }

    pub fn is_cosmetic_enabled(&self) -> bool {
        self.inner
            .read()
            .map(|g| g.enabled && g.cosmetic_enabled)
            .unwrap_or(true)
    }

    pub fn fingerprint_shield_enabled(&self) -> bool {
        self.inner.read().map(|g| g.fingerprint_shield).unwrap_or(true)
    }

    pub fn install_community_lists(&self, combined_rules: String) -> Result<AdBlockStats, String> {
        let count = count_active_rules(&combined_rules);
        if count < 50 {
            return Err("Liste reçue vide ou invalide".to_string());
        }

        let dir = cache_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Création dossier filtres échouée: {e}"))?;
        let path = cache_file_path();
        std::fs::write(&path, &combined_rules)
            .map_err(|e| format!("Écriture cache filtres échouée: {e}"))?;

        let (new_engine, rules_loaded, community_lists_active) =
            build_engine(Some(&combined_rules));
        let now_ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .ok();

        if let Ok(mut guard) = self.inner.write() {
            guard.engine = new_engine;
            guard.rules_loaded = rules_loaded;
            guard.community_lists_active = community_lists_active;
            guard.last_updated_ts = now_ts;
        }
        Ok(self.stats())
    }

    pub fn should_block_request(&self, url: &str, source_url: &str, resource_type: &str) -> bool {
        let Ok(guard) = self.inner.read() else {
            return false;
        };
        if !guard.enabled {
            return false;
        }
        // Never block internal, local relay, or inline data/blob traffic
        if url.starts_with("http://127.0.0.1")
            || url.starts_with("http://localhost")
            || url.starts_with("https://tauri.localhost")
            || url.starts_with("http://tauri.localhost")
            || url.starts_with("data:")
            || url.starts_with("blob:")
            || url.starts_with("about:")
        {
            return false;
        }

        // Empty or about:blank sources still must evaluate third-party/network rules reliably
        let effective_source = if source_url.trim().is_empty()
            || source_url.starts_with("about:")
            || source_url.starts_with("http://tauri.localhost")
            || source_url.starts_with("https://tauri.localhost")
        {
            ""
        } else {
            source_url
        };

        let Ok(req) = Request::new(url, effective_source, resource_type, "get") else {
            return false;
        };
        let result = guard.engine.check_network_request(&req);
        if !result.should_block() {
            return false;
        }

        let rule_str = result
            .filter
            .and_then(|f| f.raw_line)
            .unwrap_or_else(|| "Règle Bouclier GATEWAY".to_string());
        drop(guard);

        self.record_block(url, resource_type, rule_str);
        true
    }

    pub fn should_block_host(&self, host: &str) -> bool {
        let synthetic = format!("https://{host}/");
        self.should_block_request(&synthetic, "https://gateway-origin.invalid/", "other")
    }

    fn record_block(&self, url: &str, resource_type: &str, rule: String) {
        if let Ok(mut guard) = self.inner.write() {
            guard.total_blocked += 1;
            let id = guard.next_event_id;
            guard.next_event_id += 1;
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            let domain = Url::parse(url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_else(|| url.chars().take(40).collect());

            if guard.recent_blocked.len() >= MAX_RECENT_LOGS {
                guard.recent_blocked.pop_back();
            }
            guard.recent_blocked.push_front(AdBlockEventItem {
                id,
                domain,
                url: url.chars().take(160).collect(),
                resource_type: resource_type.to_string(),
                rule,
                timestamp: ts,
            });

            let slot = (ts as usize / 60) % BUCKET_COUNT;
            guard.daily_buckets[slot] = guard.daily_buckets[slot].saturating_add(1);
        }
    }

    pub fn cosmetic_css_for_url(&self, url: &str) -> Option<String> {
        let guard = self.inner.read().ok()?;
        if !guard.enabled || !guard.cosmetic_enabled {
            return None;
        }
        let res = guard.engine.url_cosmetic_resources(url);
        if res.hide_selectors.is_empty() {
            return None;
        }
        let selectors: Vec<String> = res.hide_selectors.into_iter().collect();
        Some(format!(
            "{} {{ display: none !important; visibility: hidden !important; height: 0 !important; min-height: 0 !important; opacity: 0 !important; pointer-events: none !important; }}",
            selectors.join(", ")
        ))
    }

    pub fn sanitize_url(&self, raw: &str) -> String {
        let Ok(guard) = self.inner.read() else {
            return raw.to_string();
        };
        if !guard.strip_tracking_params {
            return raw.to_string();
        }
        let Ok(mut parsed) = Url::parse(raw) else {
            return raw.to_string();
        };
        if parsed.query().is_none() {
            return raw.to_string();
        }
        let kept: Vec<(String, String)> = parsed
            .query_pairs()
            .filter(|(k, _)| {
                let lower = k.to_ascii_lowercase();
                !TRACKING_QUERY_PARAMS.contains(&lower.as_str())
            })
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();

        if kept.is_empty() {
            parsed.set_query(None);
        } else {
            let mut ser = parsed.query_pairs_mut();
            ser.clear();
            for (k, v) in kept {
                ser.append_pair(&k, &v);
            }
        }
        parsed.to_string()
    }

    pub fn stats(&self) -> AdBlockStats {
        let guard = self.inner.read().expect("adblock lock poisoned");
        AdBlockStats {
            enabled: guard.enabled,
            cosmetic_enabled: guard.cosmetic_enabled,
            strip_tracking_params: guard.strip_tracking_params,
            fingerprint_shield: guard.fingerprint_shield,
            total_blocked: guard.total_blocked,
            rules_loaded: guard.rules_loaded,
            community_lists_active: guard.community_lists_active,
            last_updated_ts: guard.last_updated_ts,
            recent_blocked: guard.recent_blocked.iter().cloned().collect(),
            daily_buckets: guard.daily_buckets.clone(),
        }
    }

    pub fn update_settings(
        &self,
        enabled: bool,
        cosmetic_enabled: bool,
        strip_tracking_params: bool,
        fingerprint_shield: bool,
    ) -> AdBlockStats {
        if let Ok(mut guard) = self.inner.write() {
            guard.enabled = enabled;
            guard.cosmetic_enabled = cosmetic_enabled;
            guard.strip_tracking_params = strip_tracking_params;
            guard.fingerprint_shield = fingerprint_shield;
        }
        self.stats()
    }

    pub fn clear_logs(&self) -> AdBlockStats {
        if let Ok(mut guard) = self.inner.write() {
            guard.recent_blocked.clear();
        }
        self.stats()
    }
}

/// Generates the multi-frame DOM/JSON/Video-Ad scriptlet injected across all frames.
pub fn build_adblock_dom_script(enabled: bool, cosmetic_enabled: bool) -> String {
    format!(
        r#"(() => {{
  const ENABLED = {enabled};
  const COSMETIC = {cosmetic};
  window.__gatewayAdblockConfig = {{ enabled: ENABLED, cosmetic: COSMETIC }};
  if (!ENABLED) return;

  const GLOBAL_COSMETIC_CSS = `
    .adsbygoogle, ins.adsbygoogle, [id^="google_ads_iframe"], [id^="div-gpt-ad"],
    .gpt-ad, .ad-slot, .ad-banner, .ad-container, .sponsored-post,
    .outbrain-widget, .taboola-widget, [id^="taboola-"], .OUTBRAIN,
    [data-ad-unit], [data-ad-slot], amp-ad,
    [aria-label="Advertisement"], [aria-label="Publicité"],
    ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer,
    ytd-promoted-sparkles-web-renderer, ytd-promoted-sparkles-text-search-renderer,
    ytd-display-ad-renderer, ytd-banner-promo-renderer,
    ytd-action-companion-ad-renderer, ytd-companion-slot-renderer,
    #masthead-ad, #player-ads, .ytp-ad-overlay-container, .ytp-ad-message-container,
    div#tads, div#bottomads, [data-text-ad],
    li.b_ad, [data-layout="ad"], .results--ads, .result--ad,
    [data-component-type="sp-sponsored-result"] {{
      display: none !important;
      visibility: hidden !important;
      height: 0 !important;
      min-height: 0 !important;
      opacity: 0 !important;
      pointer-events: none !important;
    }}
  `;

  function applyGlobalCss() {{
    if (!COSMETIC) return;
    const root = document.head || document.documentElement;
    if (!root) return;
    let s = document.getElementById('gateway-shield-css');
    if (!s) {{
      s = document.createElement('style');
      s.id = 'gateway-shield-css';
      s.textContent = GLOBAL_COSMETIC_CSS;
      root.appendChild(s);
    }}
  }}

  if (COSMETIC) {{
    if (document.documentElement) applyGlobalCss();
    else document.addEventListener('DOMContentLoaded', applyGlobalCss, {{ once: true }});
  }}

  // Clean YouTube Player & JSON ad payloads before rendering
  function stripAdKeys(obj) {{
    if (!obj || typeof obj !== 'object') return obj;
    try {{
      if ('adPlacements' in obj) obj.adPlacements = [];
      if ('playerAds' in obj) obj.playerAds = [];
      if ('adSlots' in obj) obj.adSlots = [];
      if ('adBreakHeartbeatParams' in obj) delete obj.adBreakHeartbeatParams;
    }} catch (_) {{}}
    return obj;
  }}

  const isYt = /(^|\.)youtube(-nocookie)?\.com$/i.test(location.hostname);
  if (isYt && !window.__gatewayYtPatched) {{
    window.__gatewayYtPatched = true;
    const origParse = JSON.parse;
    JSON.parse = function(text, reviver) {{
      const parsed = origParse.call(this, text, reviver);
      return stripAdKeys(parsed);
    }};
    if (typeof Response !== 'undefined' && Response.prototype && Response.prototype.json) {{
      const origRespJson = Response.prototype.json;
      Response.prototype.json = function() {{
        return origRespJson.call(this).then((data) => stripAdKeys(data));
      }};
    }}
    try {{
      let _ytInit = window.ytInitialPlayerResponse;
      if (_ytInit) stripAdKeys(_ytInit);
      Object.defineProperty(window, 'ytInitialPlayerResponse', {{
        configurable: true,
        get() {{ return _ytInit; }},
        set(val) {{ _ytInit = stripAdKeys(val); }}
      }});
    }} catch (_) {{}}

    // Fallback instant ad-skip + mute if an in-stream ad segment sneaks past
    let savedMute = null;
    const ytAdTick = () => {{
      const player = document.querySelector('.html5-video-player');
      const video = player ? player.querySelector('video.html5-main-video') : null;
      const adShowing = player && (player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting'));
      if (adShowing) {{
        const skipBtn = document.querySelector(
          '.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-container button'
        );
        if (skipBtn && typeof skipBtn.click === 'function') skipBtn.click();
        if (video) {{
          if (savedMute === null) savedMute = video.muted;
          video.muted = true;
          if (isFinite(video.duration) && video.duration > 0.2) {{
            video.currentTime = Math.max(0, video.duration - 0.05);
          }} else {{
            video.playbackRate = 16;
          }}
        }}
      }} else if (savedMute !== null && video) {{
        video.muted = savedMute;
        video.playbackRate = 1;
        savedMute = null;
      }}
    }};
    setInterval(ytAdTick, 250);
  }}

  if (COSMETIC) {{
    let scheduled = false;
    const scrubDynamicAds = () => {{
      scheduled = false;
      applyGlobalCss();
      const dynamicNodes = document.querySelectorAll(
        'ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer, ins.adsbygoogle, [id^="div-gpt-ad"], [data-layout="ad"], div#tads, div#bottomads, li.b_ad'
      );
      for (const el of dynamicNodes) {{
        el.style.setProperty('display', 'none', 'important');
      }}
    }};
    const mo = new MutationObserver(() => {{
      if (!scheduled) {{
        scheduled = true;
        requestAnimationFrame(scrubDynamicAds);
      }}
    }});
    if (document.documentElement) {{
      mo.observe(document.documentElement, {{ childList: true, subtree: true }});
    }}
  }}
}})();"#,
        enabled = if enabled { "true" } else { "false" },
        cosmetic = if cosmetic_enabled { "true" } else { "false" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_trackers_and_allows_legitimate_sites() {
        let shield = AdblockState::new();
        assert!(shield.should_block_request(
            "https://www.google-analytics.com/analytics.js",
            "https://example.com/",
            "script"
        ));
        assert!(shield.should_block_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://example.com/",
            "script"
        ));
        assert!(shield.should_block_request(
            "https://www.youtube.com/api/stats/ads?v=123",
            "https://www.youtube.com/watch?v=123",
            "xmlhttprequest"
        ));
        assert!(shield.should_block_request(
            "https://duckduckgo.com/y.js?ad_domain=foo",
            "https://duckduckgo.com/?q=vpn",
            "script"
        ));
        assert!(shield.should_block_request(
            "https://r1---sn.googlevideo.com/videoplayback?expire=1&oad=1",
            "",
            "media"
        ));
        assert!(shield.should_block_host("doubleclick.net"));
        assert!(!shield.should_block_host("youtube.com"));
        assert!(!shield.should_block_request(
            "https://duckduckgo.com/?q=rust",
            "https://duckduckgo.com/",
            "document"
        ));
    }

    #[test]
    fn strips_tracking_query_params() {
        let shield = AdblockState::new();
        let cleaned = shield.sanitize_url(
            "https://example.org/article?id=42&utm_source=twitter&fbclid=xyz123&ref=ok",
        );
        assert_eq!(cleaned, "https://example.org/article?id=42&ref=ok");

        let empty_after = shield.sanitize_url("https://example.org/?utm_medium=email&gclid=999");
        assert_eq!(empty_after, "https://example.org/");
    }
}
