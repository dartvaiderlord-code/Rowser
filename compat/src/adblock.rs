//! Small curated network filter. No regex, remote lists or mutable request cache.
//! Return 0=allow, 1=advertising, 2=optional tracking. Main-frame checks stay in Android.
static ADS:&[&str]=&[
    "2mdn.net",
    "ad.mail.ru",
    "adcolony.com",
    "adform.net",
    "adfox.ru",
    "adition.com",
    "admanmedia.com",
    "adnxs.com",
    "adpushup.com",
    "adriver.ru",
    "adroll.com",
    "ads.vk.com",
    "ads.yahoo.com",
    "adsafeprotected.com",
    "adsrvr.org",
    "adsystem.com",
    "adtech.de",
    "adtechus.com",
    "adtrafficquality.google",
    "advertising.com",
    "adzerk.net",
    "amazon-adsystem.com",
    "an.yandex.ru",
    "appnexus.com",
    "bidsopt.com",
    "bidswitch.net",
    "casalemedia.com",
    "connatix.com",
    "contextweb.com",
    "criteo.com",
    "criteo.net",
    "dotomi.com",
    "doubleclick.net",
    "emxdgt.com",
    "googleadservices.com",
    "googlesyndication.com",
    "improve-digital.com",
    "indexexchange.com",
    "inmobi.com",
    "lijit.com",
    "mathtag.com",
    "media.net",
    "mediavine.com",
    "mgid.com",
    "nativeads.com",
    "netseer.com",
    "onead.com",
    "openx.com",
    "openx.net",
    "outbrain.com",
    "prebid-server.rubiconproject.com",
    "pubmatic.com",
    "quantserve.com",
    "revcontent.com",
    "rubiconproject.com",
    "scorecardresearch.com",
    "sharethrough.com",
    "smartadserver.com",
    "sovrn.com",
    "spotx.tv",
    "spotxchange.com",
    "taboola.com",
    "teads.tv",
    "triplelift.com",
    "undertone.com",
    "unrulymedia.com",
    "videoamp.com",
    "yieldmo.com",
];
static TRACKERS:&[&str]=&[
    "analytics.google.com",
    "analytics.pinterest.com",
    "analytics.tiktok.com",
    "analytics.twitter.com",
    "analytics.yahoo.com",
    "api.amplitude.com",
    "api.segment.io",
    "api2.amplitude.com",
    "app-measurement.com",
    "bat.bing.com",
    "cdn.segment.com",
    "chartbeat.com",
    "chartbeat.net",
    "clarity.ms",
    "clicktale.net",
    "crazyegg.com",
    "fullstory.com",
    "google-analytics.com",
    "hotjar.com",
    "hotjar.io",
    "log.optimizely.com",
    "mc.yandex.com",
    "mc.yandex.ru",
    "metrika.yandex.ru",
    "mixpanel.com",
    "mouseflow.com",
    "pixel.rubiconproject.com",
    "pixel.wp.com",
    "px.ads.linkedin.com",
    "snap.licdn.com",
    "stats.wp.com",
    "tr.snapchat.com",
    "tracking.tiktok.com",
];
fn suffix_match(host:&str,rules:&[&str])->bool{
    let mut name=host;
    loop{
        if rules.binary_search(&name).is_ok(){return true}
        match name.find('.') {Some(i)=>name=&name[i+1..],None=>return false}
    }
}
fn under(host:&str,domain:&str)->bool{
    host==domain||host.strip_suffix(domain).is_some_and(|p|p.ends_with('.'))
}
fn endpoint(path:&str,base:&str)->bool{
    path==base||path.strip_prefix(base).is_some_and(|p|p.starts_with('/'))
}
pub(crate) fn classify(host:&str,path:&str,strict:bool)->i32{
    // DNS names are bounded; fold ASCII case using a small stack buffer.
    let host=host.strip_suffix('.').unwrap_or(host);
    if host.is_empty()||host.len()>253||!host.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'.'||b==b'-'){return 0}
    let mut buf=[0u8;253];
    for (out,b) in buf.iter_mut().zip(host.bytes()){*out=b.to_ascii_lowercase();}
    let name=match std::str::from_utf8(&buf[..host.len()]){Ok(s)=>s,Err(_)=>return 0};
    if suffix_match(name,ADS){return 1}
    // Only named vendor endpoints, never generic /ads or /analytics on arbitrary sites.
    if path.len()<=4096&&(
        ((under(name,"google.com")||under(name,"youtube.com"))&&endpoint(path,"/pagead"))
        || (under(name,"google.com")&&endpoint(path,"/ads/ga-audiences"))
    ){return 1}
    if strict&&(suffix_match(name,TRACKERS)||
        (path.len()<=4096&&((under(name,"facebook.com")&&endpoint(path,"/tr"))
        ||(under(name,"google.com")&&endpoint(path,"/analytics/collect"))))){
        return 2
    }
    0
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn sorted_unique_rules(){
        assert!(ADS.windows(2).all(|p|p[0]<p[1]));
        assert!(TRACKERS.windows(2).all(|p|p[0]<p[1]));
    }
    #[test]fn domain_boundaries_and_original_rules(){
        for host in ["doubleclick.net","A.B.DOUBLECLICK.NET.","an.yandex.ru","pagead2.googlesyndication.com","a.2mdn.net","ads.vk.com"]{assert_eq!(classify(host,"/",false),1,"{host}");}
        for host in ["google.com","youtube.com","googlevideo.com","ytimg.com","yandex.ru","notdoubleclick.net","doubleclick.net.example.org","localhost","connect.facebook.net",""]{assert_eq!(classify(host,"/",true),0,"{host}");}
        assert_eq!(classify(&"a".repeat(254),"/",true),0);
    }
    #[test]fn precise_vendor_endpoints(){
        assert_eq!(classify("www.google.com","/pagead/conversion/1",false),1);
        assert_eq!(classify("www.youtube.com","/pagead",false),1);
        assert_eq!(classify("google.com","/pageadvice",true),0);
        assert_eq!(classify("google.com.example.org","/pagead",true),0);
        assert_eq!(classify("example.org","/ads/banner",true),0);
        assert_eq!(classify("example.org","/analytics/collect",true),0);
    }
    #[test]fn optional_tracking(){
        for host in ["www.google-analytics.com","mc.yandex.ru","bat.bing.com","clarity.ms","api.segment.io"]{
            assert_eq!(classify(host,"/",false),0);assert_eq!(classify(host,"/",true),2);
        }
        assert_eq!(classify("www.facebook.com","/tr/",true),2);
        assert_eq!(classify("www.facebook.com","/tr/",false),0);
        assert_eq!(classify("www.facebook.com","/trending",true),0);
        assert_eq!(classify("www.facebook.com","/login",true),0);
    }
    #[test]fn mixed_request_benchmark(){
        let cases=[("www.google.com","/search"),("pagead2.googlesyndication.com","/ad"),("cdn.example.org","/script.js"),("www.google-analytics.com","/collect"),("www.youtube.com","/pagead/ad"),("googlevideo.com","/videoplayback")];
        let start=std::time::Instant::now();let mut count=0;
        for i in 0..60_000{let (h,p)=cases[i%cases.len()];count+=classify(std::hint::black_box(h),std::hint::black_box(p),true);}
        assert_eq!(count,40_000);
        eprintln!("ROWSER_ADBLOCK_BENCH requests=60000 elapsed_us={}",start.elapsed().as_micros());
    }
}
