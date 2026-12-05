//! Native browser controller. Android WebView handles web standards.
use serde::{Serialize,Deserialize};
use url::Url;
mod adblock;
const HOME:&str="https://www.google.com/";
const EXPRESS:&str="rowser://start";
fn tab_url(raw:&str)->bool{raw==EXPRESS||allowed(raw)}
const MAX_TABS:usize=50;
// Bound persisted session size independently of resident renderer count.
const MAX_SESSION_BYTES:usize=3*1024*1024;
// Total resident WebViews, including the foreground, not extra documents.
// Android's heap class is only a conservative device tier, not renderer RAM.
// Reserve document slots from the same resident budget, not in addition to it.
fn native_history_slots(mode:i32,budget:i32,enabled:bool,foreground:bool)->i32{
    if !enabled||!foreground||mode==1||budget<=1{return 0}
    let ceiling=if mode==2 {2}else{1};
    ceiling.min(budget-1)
}
fn memory_budget(mode:i32,memory_class:i32,low_ram:bool,available_mib:i32,threshold_mib:i32,pss_mib:i32,total_mib:i32,low:bool)->i32 {
    if mode==1 || low {return 1}
    let ceiling=if low_ram || memory_class<192 {4}
        else if memory_class<256 {5}
        else if memory_class<512 {6}
        else {8};
    let ceiling=if mode==2 {ceiling} else {ceiling.min(3)};
    if available_mib<0 {return ceiling.min(3)}
    let reserve=threshold_mib.max(128);
    let headroom=available_mib.saturating_sub(reserve);
    if headroom<96 {return 1}
    let per_view=if low_ram {128} else {96};
    let by_available=1+headroom/per_view;
    let soft_pss=(total_mib.max(1024)/12).clamp(160,384);
    let by_pss=if pss_mib>soft_pss.saturating_mul(2) {2}
        else if pss_mib>soft_pss {3}
        else {ceiling};
    ceiling.min(by_available).min(by_pss).max(1)
}
// Session-only bounded recent GET index. Chromium owns actual response storage.
#[derive(Default)]
struct RecentPages(std::collections::VecDeque<(String,std::time::Instant)>);
impl RecentPages {
    fn prune(&mut self,now:std::time::Instant){
        self.0.retain(|(_,at)|now.saturating_duration_since(*at)<std::time::Duration::from_secs(90));
    }
    fn access(&mut self,op:i32,url:&str,now:std::time::Instant)->bool{
        self.prune(now);
        match op{
            0=>self.0.iter().any(|(key,_)|key==url),
            1 if allowed(url)=>{
                self.0.retain(|(key,_)|key!=url);
                if self.0.len()>=32{self.0.pop_front();}
                self.0.push_back((url.to_owned(),now));true
            },
            2=>{self.0.clear();true},
            3=>{self.0.retain(|(key,_)|key!=url);true},
            _=>false
        }
    }
}
fn validated_url(raw:&str)->Option<Url>{
    if raw.len()>8192{return None}
    Url::parse(raw).ok().filter(|u|
        matches!(u.scheme(),"https"|"http")&&u.has_host()&&u.username().is_empty()&&u.password().is_none())
}
pub fn allowed(raw:&str)->bool{validated_url(raw).is_some()}
fn cache_origin(raw:&str)->Option<String>{
    validated_url(raw).map(|u|u.origin().ascii_serialization())
}
// Site mode 0: automatic, 1: HTTP freshness, 2: recent GET preference.
// An explicit lightning URL is a separate, deliberate user choice.
// Ordinary links are native unless the site's policy explicitly opts in.
fn cache_policy(site:i32,quick:bool,recent:bool,saver:bool,explicit:bool)->i32{
    if quick {return 2}
    if saver || site==1 || !recent {return 0}
    if site==2 || (site==0 && explicit) {1} else {0}
}
// 0: reject; 1: other origin; 2: same origin (scheme, host, effective port).
// No tab-state lock or serialization on the navigation callback.
fn navigation_policy(current:&str,target:&str)->i32{
    let Some(to)=validated_url(target)else{return 0};
    match validated_url(current){
        Some(from) if from.origin()==to.origin()=>2,
        _=>1,
    }
}
pub fn target(raw:&str)->Result<String,&'static str>{target_mode(raw,false)}
fn target_mode(raw:&str,web_only:bool)->Result<String,&'static str>{target_engine(raw,web_only,0,HOME)}
fn target_engine(raw:&str,web_only:bool,engine:i32,home:&str)->Result<String,&'static str>{
    let s=raw.trim();
    if s.is_empty(){return Ok(home.into())}
    if s.len()>8192||s.chars().any(|c|c.is_control()){return Err("Недопустимый адрес")}
    if s.contains("://")||["about:","javascript:","file:","data:","intent:"].iter().any(|p|s.to_ascii_lowercase().starts_with(p)){
        return if allowed(s){Ok(Url::parse(s).map_err(|_|"Неверный адрес")?.to_string())}else{Err("Разрешены только HTTP и HTTPS")};
    }
    let first=s.split('/').next().unwrap_or("");
    if !s.contains(char::is_whitespace)&&(first.contains('.')||first=="localhost"||first.starts_with("localhost:")){
        let candidate=format!("https://{s}");
        if allowed(&candidate){return Ok(Url::parse(&candidate).map_err(|_|"Неверный адрес")?.to_string())}
    }
    let (endpoint,key)=match engine{
        1=>("https://yandex.ru/search/","text"),
        2=>("https://duckduckgo.com/","q"),
        3=>("https://www.bing.com/search","q"),
        _=>("https://www.google.com/search","q")
    };
    let mut u=Url::parse(endpoint).map_err(|_|"Ошибка адреса поиска")?;
    u.query_pairs_mut().append_pair(key,s);
    if engine==0&&web_only{u.query_pairs_mut().append_pair("udm","14");}Ok(u.to_string())
}
#[derive(Clone,Serialize,Deserialize)]
struct Tab{id:i32,url:String,title:String}
#[derive(Serialize)]
struct Reply{active:i32,tabs:Vec<Tab>,load:Option<String>,error:Option<String>,allowed:bool,can_reopen:bool,max_tabs:usize}
#[derive(Deserialize)]
struct Session{tabs:Vec<Tab>,active:i32}
struct Browser{tabs:Vec<Tab>,active:i32,next:i32,closed:Option<Tab>,home:String,engine:i32,web_only:bool}
impl Default for Browser{
    fn default()->Self{Self{tabs:vec![Tab{id:1,url:EXPRESS.into(),title:"Экспресс-панель".into()}],active:1,next:2,closed:None,home:EXPRESS.into(),engine:1,web_only:false}}
}
impl Browser{
    fn reply(&self,load:Option<String>,error:Option<String>,permit:bool)->Reply{
        Reply{active:self.active,tabs:self.tabs.clone(),load,error,allowed:permit,can_reopen:self.closed.is_some(),max_tabs:MAX_TABS}
    }
    fn title_for(url:&str)->String{
        if url==EXPRESS{return "Экспресс-панель".into()}
        Url::parse(url).ok().and_then(|u|u.host_str().map(str::to_owned)).unwrap_or_else(||"Вкладка".into())
    }
    fn reset_tabs(&mut self,url:String){
        let title=Self::title_for(&url);
        self.tabs=vec![Tab{id:1,url,title}];self.active=1;self.next=2;self.closed=None;
    }
    fn restore(&mut self,value:&str)->bool{
        if value.len()>MAX_SESSION_BYTES{return false}
        let Ok(session)=serde_json::from_str::<Session>(value)else{return false};
        if session.tabs.is_empty()||session.tabs.len()>MAX_TABS{return false}
        let mut ids=std::collections::HashSet::new();
        if session.tabs.iter().any(|t|t.id<=0||t.id>=i32::MAX-1||!ids.insert(t.id)||!tab_url(&t.url)||t.title.chars().count()>120)
            ||!ids.contains(&session.active){return false}
        self.next=ids.iter().max().copied().unwrap_or(1)+1;
        self.tabs=session.tabs;self.active=session.active;self.closed=None;true
    }
    // Page callbacks only mutate one field. No tab clone or JSON serialization.
    fn update_tab(&mut self,id:i32,kind:i32,value:&str)->bool{
        if kind==0&&!allowed(value){return false}
        let Some(tab)=self.tabs.iter_mut().find(|t|t.id==id)else{return false};
        match kind{
            0=>{if tab.url!=value{tab.url.clear();tab.url.push_str(value);}},
            1=>{let title:String=value.chars().take(120).collect();if tab.title!=title{tab.title=title;}},
            _=>return false
        }true
    }
    fn command(&mut self,cmd:&str,id:i32,value:&str)->Reply{
        let mut load=None;
        match cmd{
            "reset"=>{self.reset_tabs(self.home.clone());load=Some(self.home.clone());},
            "reset_express"=>{self.reset_tabs(EXPRESS.into());load=Some(EXPRESS.into());},
            "restore"=>{if !self.restore(value){self.reset_tabs(self.home.clone());}},
            "express"=>{if let Some(t)=self.tabs.iter_mut().find(|t|t.id==self.active){t.url=EXPRESS.into();t.title=Self::title_for(EXPRESS);}load=Some(EXPRESS.into());},
            "home_setting"=>{
                if !tab_url(value){return self.reply(None,Some("Неверная стартовая страница".into()),false)}
                self.home=if value==EXPRESS{EXPRESS.into()}else{Url::parse(value).expect("validated URL").to_string()};
            },
            "search_setting"=>{
                if !(0..=3).contains(&id){return self.reply(None,Some("Неизвестный поисковик".into()),false)}
                self.engine=id;self.web_only=value=="web";
            },
            "new"|"open_link"|"open_background"|"reopen"=>{
                if self.tabs.len()>=MAX_TABS{return self.reply(None,Some(format!("Не более {} вкладок",MAX_TABS)),false)}
                let Some(next)=self.next.checked_add(1)else{return self.reply(None,Some("Лимит вкладок".into()),false)};
                let (url,title)=match cmd{
                    "new"=>(self.home.clone(),Self::title_for(&self.home)),
                    "reopen"=>match self.closed.take(){
                        Some(tab)=>(tab.url,tab.title),
                        None=>return self.reply(None,Some("Нет закрытых вкладок".into()),false)
                    },
                    _=>{
                        if !allowed(value){return self.reply(None,Some("Разрешены только HTTP и HTTPS".into()),false)}
                        let Ok(u)=Url::parse(value)else{return self.reply(None,Some("Неверная ссылка".into()),false)};
                        (u.to_string(),u.host_str().unwrap_or("Вкладка").into())
                    }
                };
                let id=self.next;self.next=next;
                self.tabs.push(Tab{id,url:url.clone(),title});
                if cmd!="open_background"{self.active=id;load=Some(url);}
            },
            "select"=>{if self.tabs.iter().any(|t|t.id==id){self.active=id;}},
            "close"=>{
                if let Some(i)=self.tabs.iter().position(|t|t.id==id){
                    if self.tabs.len()==1{return self.reply(None,Some("Нельзя закрыть последнюю вкладку".into()),false)}
                    self.closed=Some(self.tabs.remove(i));
                    if self.active==id{self.active=self.tabs[i.min(self.tabs.len()-1)].id;}
                }
            },
            "navigate"|"navigate_web"|"navigate_reuse"|"home"|"home_reuse"=> {
                let target=if cmd=="home"||cmd=="home_reuse"{Ok(self.home.clone())}
                    else{target_engine(value, self.web_only||cmd=="navigate_web",self.engine,&self.home)};
                match target{
                    Ok(url)=>{
                        let reuse=cmd=="navigate_reuse"||cmd=="home_reuse";
                        let existing=if reuse {self.tabs.iter().find(|t|t.id!=self.active&&t.url==url).map(|t|t.id)}else{None};
                        if let Some(id)=existing{self.active=id;}else{
                            if let Some(t)=self.tabs.iter_mut().find(|t|t.id==self.active){t.url=url.clone();if url==EXPRESS{t.title=Self::title_for(EXPRESS);}}
                            load=Some(url);
                        }
                    },
                    Err(e)=>return self.reply(None,Some(e.into()),false)
                }
            },
            "url"=>{self.update_tab(id,0,value);},
            "title"=>{self.update_tab(id,1,value);},
            "allow"=>return self.reply(None,None,allowed(value)),
            "state"=>{},
            _=>return self.reply(None,Some("Неизвестная команда".into()),false)
        }
        self.reply(load,None,true)
    }
}
#[cfg(target_os="android")]
mod android{
    use super::*;
    use jni::{JNIEnv,objects::{JClass,JString},sys::{jboolean,jint,jstring}};
    use std::{sync::{Mutex,OnceLock},ptr};
    static STATE:OnceLock<Mutex<Browser>>=OnceLock::new();
    static RECENT:OnceLock<Mutex<RecentPages>>=OnceLock::new();
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeAdClassify(
        mut env:JNIEnv<'_>,_:JClass<'_>,host:JString<'_>,path:JString<'_>,strict:jboolean
    )->jint {
        let host:String=match env.get_string(&host){Ok(s)=>s.into(),Err(_)=>return 0};
        let path:String=match env.get_string(&path){Ok(s)=>s.into(),Err(_)=>return 0};
        adblock::classify(&host,&path,strict!=0)
    }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeHistorySlots(
        _:JNIEnv<'_>,_:JClass<'_>,mode:jint,budget:jint,enabled:jboolean,foreground:jboolean
    )->jint {native_history_slots(mode,budget,enabled!=0,foreground!=0)}
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeMemoryBudget(
        _:JNIEnv<'_>,_:JClass<'_>,mode:jint,memory_class:jint,low_ram:jboolean,
        available:jint,threshold:jint,pss:jint,total:jint,low:jboolean
    )->jint { memory_budget(mode,memory_class,low_ram!=0,available,threshold,pss,total,low!=0) }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeRecent(
        mut env:JNIEnv<'_>,_:JClass<'_>,op:jint,url:JString<'_>
    )->jboolean{
        let value:String=match env.get_string(&url){Ok(s)=>s.into(),Err(_)=>return 0};
        match RECENT.get_or_init(||Mutex::new(RecentPages::default())).lock(){
            Ok(mut recent)=>if recent.access(op,&value,std::time::Instant::now()){1}else{0},
            Err(_)=>0
        }
    }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeNavigationPolicy(
        mut env:JNIEnv<'_>,_:JClass<'_>,current:JString<'_>,target:JString<'_>
    )->jint{
        let from:String=match env.get_string(&current){Ok(s)=>s.into(),Err(_)=>return 0};
        let to:String=match env.get_string(&target){Ok(s)=>s.into(),Err(_)=>return 0};
        navigation_policy(&from,&to)
    }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeCacheOrigin(
        mut env:JNIEnv<'_>,_:JClass<'_>,url:JString<'_>
    )->jstring{
        let value:String=match env.get_string(&url){Ok(s)=>s.into(),Err(_)=>return ptr::null_mut()};
        match cache_origin(&value).and_then(|s|env.new_string(s).ok()){Some(s)=>s.into_raw(),None=>ptr::null_mut()}
    }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeCachePolicy(
        _:JNIEnv<'_>,_:JClass<'_>,site:jint,quick:jboolean,recent:jboolean,saver:jboolean,explicit:jboolean
    )->jint {cache_policy(site,quick!=0,recent!=0,saver!=0,explicit!=0)}
    // The hot navigation-policy path does not acquire the tab-state mutex or serialize JSON.
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeAllowed(
        mut env:JNIEnv<'_>,_:JClass<'_>,value:JString<'_>
    )->jboolean{
        match env.get_string(&value){Ok(s)=>{let value:String=s.into();if allowed(&value){1}else{0}},Err(_)=>0}
    }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeUpdateTab(
        mut env:JNIEnv<'_>,_:JClass<'_>,id:jint,kind:jint,value:JString<'_>
    )->jboolean{
        let value:String=match env.get_string(&value){Ok(s)=>s.into(),Err(_)=>return 0};
        match STATE.get_or_init(||Mutex::new(Browser::default())).lock(){
            Ok(mut state)=>if state.update_tab(id,kind,&value){1}else{0},
            Err(_)=>0
        }
    }
    #[no_mangle]
    pub extern "system" fn Java_org_rowser_compat_MainActivity_nativeCommand(
        mut env:JNIEnv<'_>,_:JClass<'_>,cmd:JString<'_>,id:jint,value:JString<'_>
    )->jstring{
        let command:String=match env.get_string(&cmd){Ok(s)=>s.into(),Err(_)=>return ptr::null_mut()};
        let value:String=match env.get_string(&value){Ok(s)=>s.into(),Err(_)=>return ptr::null_mut()};
        let result=match STATE.get_or_init(||Mutex::new(Browser::default())).lock(){
            Ok(mut state)=>serde_json::to_string(&state.command(&command,id,&value)),
            Err(_)=>return ptr::null_mut()
        };
        match result.ok().and_then(|s|env.new_string(s).ok()){Some(s)=>s.into_raw(),None=>ptr::null_mut()}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn cache_origin_is_exact_and_normalized(){
        assert_eq!(cache_origin("https://EXAMPLE.com:443/a?q=1#x").as_deref(),Some("https://example.com"));
        assert_eq!(cache_origin("https://example.com:8443/b").as_deref(),Some("https://example.com:8443"));
        assert_eq!(cache_origin("http://[::1]:8765/a").as_deref(),Some("http://[::1]:8765"));
        assert!(cache_origin("https://user@example.com/").is_none());
        assert!(cache_origin("file:///tmp/x").is_none());
    }
    #[test] fn cache_policy_respects_freshness_and_explicit_choice(){
        assert_eq!(cache_policy(0,false,true,false,true),1);
        assert_eq!(cache_policy(0,false,true,false,false),0);
        assert_eq!(cache_policy(1,false,true,false,true),0);
        assert_eq!(cache_policy(2,false,true,false,false),1);
        assert_eq!(cache_policy(2,false,false,false,true),0);
        assert_eq!(cache_policy(2,false,true,true,true),0);
        assert_eq!(cache_policy(1,true,true,true,false),2);
    }
    #[test] fn same_origin_navigation_policy(){
        let a="https://example.com/a";
        assert_eq!(navigation_policy(a,"https://EXAMPLE.com:443/b?q=1"),2);
        assert_eq!(navigation_policy(a,"https://example.com:444/b"),1);
        assert_eq!(navigation_policy(a,"http://example.com/b"),1);
        assert_eq!(navigation_policy(a,"https://sub.example.com/b"),1);
        assert_eq!(navigation_policy(a,"https://example.com.evil.test/b"),1);
        assert_eq!(navigation_policy(a,"https://user@example.com/b"),0);
        assert_eq!(navigation_policy(a,"javascript:alert(1)"),0);
        assert_eq!(navigation_policy("","https://example.com/b"),1);
        assert_eq!(navigation_policy("http://[::1]:8765/a","http://[::1]:8765/b"),2);
    }
    #[test] fn native_history_shares_memory_budget(){
        for cap in 1..=8{
            assert_eq!(native_history_slots(1,cap,true,true),0);
            assert_eq!(native_history_slots(2,cap,false,true),0);
            assert_eq!(native_history_slots(2,cap,true,false),0);
            assert!(native_history_slots(2,cap,true,true)<cap);
            assert!(native_history_slots(0,cap,true,true)<=1);
        }
        assert_eq!(native_history_slots(2,1,true,true),0);
        assert_eq!(native_history_slots(2,2,true,true),1);
        assert_eq!(native_history_slots(2,8,true,true),2);
    }
    #[test] fn memory_budget_respects_device_tiers(){
        assert_eq!(memory_budget(2,128,false,4096,256,100,8192,false),4);
        assert_eq!(memory_budget(2,512,true,4096,256,100,8192,false),4);
        assert_eq!(memory_budget(2,192,false,4096,256,100,8192,false),5);
        assert_eq!(memory_budget(2,256,false,4096,256,100,8192,false),6);
        assert_eq!(memory_budget(2,512,false,4096,256,100,8192,false),8);
        assert_eq!(memory_budget(0,512,false,4096,256,100,8192,false),3);
        assert_eq!(memory_budget(1,512,false,4096,256,100,8192,false),1);
    }
    #[test] fn memory_budget_pressure_and_recovery(){
        assert_eq!(memory_budget(2,512,false,-1,0,0,8192,false),3);
        assert_eq!(memory_budget(2,512,false,300,256,100,8192,false),1);
        assert_eq!(memory_budget(2,512,false,450,256,100,8192,false),3);
        assert_eq!(memory_budget(2,512,false,4096,256,100,8192,true),1);
        assert_eq!(memory_budget(2,512,false,4096,256,400,4096,false),3);
        assert_eq!(memory_budget(2,512,false,4096,256,900,4096,false),2);
        assert_eq!(memory_budget(2,512,false,4096,256,100,8192,false),8);
        assert_eq!(memory_budget(2,512,false,i32::MIN,i32::MAX,i32::MAX,0,false),3);
    }
    #[test] fn recent_cache_is_bounded_and_does_not_extend_on_read(){
        let mut r=RecentPages::default();let now=std::time::Instant::now();
        let url="https://example.com/a";
        assert!(!r.access(0,url,now));
        assert!(r.access(1,url,now));
        assert!(r.access(0,url,now+std::time::Duration::from_secs(89)));
        assert!(!r.access(0,url,now+std::time::Duration::from_secs(90)));
        for i in 0..33{assert!(r.access(1,&format!("https://example.com/{i}"),now));}
        assert_eq!(r.0.len(),32);
        assert!(!r.access(0,"https://example.com/0",now));
        assert!(r.access(3,"https://example.com/32",now));
        assert!(!r.access(0,"https://example.com/32",now));
        assert!(r.access(2,"",now));assert!(r.0.is_empty());
    }
    #[test] fn google_query_and_url_policy(){
        let u=Url::parse(&target("Википедия & Rust +").unwrap()).unwrap();
        assert_eq!(u.host_str(),Some("www.google.com"));assert_eq!(u.path(),"/search");
        assert_eq!(u.query_pairs().find(|(k,_)|k=="q").unwrap().1,"Википедия & Rust +");
        assert_eq!(target("www.google.com").unwrap(),HOME);
        assert!(target("https://user:pass@example.com/").is_err());
        assert!(!allowed("javascript:alert(1)"));assert!(!allowed("file:///data/local"));
        assert!(!allowed("https://example.com@evil.example/"));
        assert!(allowed("https://example.com/"));assert!(allowed("http://example.com/"));
    }
    #[test] fn lightweight_search_is_still_google(){
        let u=Url::parse(&target_mode("Википедия",true).unwrap()).unwrap();
        assert_eq!(u.host_str(),Some("www.google.com"));
        assert_eq!(u.query_pairs().find(|(k,_)|k=="udm").unwrap().1,"14");
        assert_eq!(u.query_pairs().find(|(k,_)|k=="q").unwrap().1,"Википедия");
        assert_eq!(target_mode("https://example.com/",true).unwrap(),"https://example.com/");
    }
    #[test] fn restore_session_is_bounded_and_validated(){
        let mut b=Browser::default();
        b.command("open_background",0,"https://example.com/");b.command("select",2,"");
        let saved=serde_json::to_string(&b.command("state",0,"")).unwrap();
        let mut restored=Browser::default();
        assert!(restored.restore(&saved));assert_eq!(restored.active,2);assert_eq!(restored.tabs.len(),2);
        assert_eq!(restored.command("new",0,"").active,3);
        for bad in [r#"{"active":1,"tabs":[]}"#,r#"{"active":2,"tabs":[{"id":1,"url":"https://example.com/","title":"x"}]}"#,r#"{"active":1,"tabs":[{"id":1,"url":"file:///data","title":"x"}]}"#,r#"{"active":1,"tabs":[{"id":1,"url":"https://example.com/","title":"x"},{"id":1,"url":"https://example.org/","title":"y"}]}"#]{assert!(!restored.restore(bad));}
        assert_eq!(restored.tabs.len(),3);
    }
    #[test] fn link_tabs_and_reopen(){
        let mut b=Browser::default();
        let start=b.active;let original=b.tabs[0].url.clone();
        let reply=b.command("open_background",0,"https://example.com/a?q=1");
        assert_eq!(reply.active,start);assert!(reply.load.is_none());
        let background=b.tabs.last().unwrap().id;
        assert_eq!(b.tabs[1].url,"https://example.com/a?q=1");
        assert_eq!(b.tabs[0].url,original);
        assert!(b.command("open_link",0,"javascript:alert(1)").error.is_some());
        assert!(b.command("open_background",0,"file:///data/local").error.is_some());
        let reply=b.command("open_link",0,"https://example.org/");
        assert_ne!(reply.active,start);assert_eq!(reply.load.as_deref(),Some("https://example.org/"));
        let foreground=b.active;
        let reply=b.command("close",foreground,"");assert!(reply.can_reopen);
        let reopened=b.command("reopen",0,"");
        assert!(!reopened.can_reopen);assert_ne!(reopened.active,foreground);
        assert_eq!(reopened.load.as_deref(),Some("https://example.org/"));
        assert_eq!(b.command("select",background,"").active,background);
        while b.tabs.len()<MAX_TABS{assert!(b.command("new",0,"").error.is_none());}
        assert_eq!(b.tabs.len(),MAX_TABS);
        assert!(b.command("open_background",0,"https://example.net/").error.is_some());
    }
    #[test] fn metadata_fast_path_does_not_change_other_tabs(){
        let mut b=Browser::default();
        b.command("open_background",0,"https://example.com/");
        assert!(b.update_tab(2,0,"https://example.org/a"));
        assert!(b.update_tab(2,1,&"Я".repeat(200)));
        assert_eq!(b.tabs[1].title.chars().count(),120);
        assert_eq!(b.tabs[0].url,EXPRESS);assert_eq!(b.active,1);
        assert!(!b.update_tab(2,0,"file:///data/local"));
        assert!(!b.update_tab(2,0,"https://user:pass@example.org/"));
        assert!(!b.update_tab(99,1,"missing"));assert!(!b.update_tab(2,9,"invalid"));
        assert_eq!(b.tabs[1].url,"https://example.org/a");
        assert!(b.update_tab(2,0,"https://example.org/a"));
    }
    #[test] fn express_is_internal_only(){
        let mut b=Browser::default();
        assert!(!allowed(EXPRESS));assert!(target(EXPRESS).is_err());
        assert!(b.command("open_link",0,EXPRESS).error.is_some());
        assert!(b.command("home_setting",0,EXPRESS).error.is_none());
        assert_eq!(b.command("reset",0,"").tabs[0].url,EXPRESS);
        assert_eq!(b.command("new",0,"").load.as_deref(),Some(EXPRESS));
        let saved=serde_json::to_string(&b.command("state",0,"")).unwrap();
        assert!(b.restore(&saved));assert_eq!(b.tabs.len(),2);
        b.command("home_setting",0,HOME);
        assert_eq!(b.command("reset_express",0,"").tabs[0].title,"Экспресс-панель");
        assert!(!b.update_tab(1,0,EXPRESS));
        assert_eq!(b.command("reset",0,"").tabs[0].url,HOME);
    }
    #[test] fn release_defaults_and_explicit_settings(){
        let mut b=Browser::default();
        assert_eq!(b.tabs[0].url,EXPRESS);
        assert_eq!(b.command("reset",0,"").load.as_deref(),Some(EXPRESS));
        let query=b.command("navigate",0,"Rusty browser");
        let url=Url::parse(query.load.as_deref().unwrap()).unwrap();
        assert_eq!(url.host_str(),Some("yandex.ru"));
        assert_eq!(url.query_pairs().find(|(k,_)|k=="text").unwrap().1,"Rusty browser");
        assert!(b.command("home_setting",0,HOME).error.is_none());
        assert!(b.command("search_setting",0,"normal").error.is_none());
        assert_eq!(b.command("reset",0,"").tabs[0].url,HOME);
        let query=b.command("navigate",0,"Rusty browser");
        assert_eq!(Url::parse(query.load.as_deref().unwrap()).unwrap().host_str(),Some("www.google.com"));
    }
    #[test] fn configurable_home_and_search_and_reuse(){
        let mut b=Browser::default();
        assert!(b.command("home_setting",0,"file:///data/local").error.is_some());
        assert!(b.command("home_setting",0,"https://www.youtube.com/").error.is_none());
        assert_eq!(b.command("restore",0,"").tabs[0].url,"https://www.youtube.com/");
        for (engine,host,key) in [(0,"www.google.com","q"),(1,"yandex.ru","text"),(2,"duckduckgo.com","q"),(3,"www.bing.com","q")]{
            b.command("search_setting",engine,"web");
            let reply=b.command("navigate",0,"кот & Rust +");
            let url=Url::parse(reply.load.as_deref().unwrap()).unwrap();
            assert_eq!(url.host_str(),Some(host));assert_eq!(url.query_pairs().find(|(k,_)|k==key).unwrap().1,"кот & Rust +");
            assert_eq!(url.query_pairs().any(|(k,_)|k=="udm"),engine==0);
        }
        let first=b.active;
        let new=b.command("new",0,"");assert_eq!(new.load.as_deref(),Some("https://www.youtube.com/"));
        let second=b.active;
        b.command("navigate",0,"https://example.com/");
        b.command("select",first,"");
        let reused=b.command("navigate_reuse",0,"https://example.com/");
        assert_eq!(reused.active,second);assert!(reused.load.is_none());
        assert_eq!(b.tabs.len(),2);
        let fresh=b.command("new",0,"");assert_eq!(fresh.load.as_deref(),Some("https://www.youtube.com/"));
        assert_ne!(fresh.active,second);assert_eq!(b.tabs.len(),3);
    }
    #[test] fn fifty_tabs_restore_without_old_session_limit(){
        let mut b=Browser::default();
        for i in 1..MAX_TABS{
            let url=format!("https://example.com/{}/{}",i,"a".repeat(6000));
            assert!(b.command("open_background",0,&url).error.is_none());
        }
        let last=b.tabs.last().unwrap().id;
        assert_eq!(b.command("select",last,"").active,last);
        let reply=b.command("state",0,"");
        assert_eq!(reply.max_tabs,50);
        let saved=serde_json::to_string(&reply).unwrap();
        assert!(saved.len()>128*1024);
        let mut restored=Browser::default();
        assert!(restored.restore(&saved));
        assert_eq!(restored.tabs.len(),MAX_TABS);
        assert_eq!(restored.active,last);
        assert!(restored.command("new",0,"").error.is_some());
        restored.command("close",last,"");
        assert!(restored.command("reopen",0,"").error.is_none());
        assert_eq!(restored.tabs.len(),MAX_TABS);
    }
    #[test] fn tabs_are_isolated_and_bounded(){
        let mut b=Browser::default();b.command("navigate",0,"rust language");let old=b.tabs[0].url.clone();
        let reply=b.command("new",0,"");assert_eq!(reply.active,2);
        b.command("url",2,"https://example.com/");assert_eq!(b.tabs[0].url,old);
        b.command("select",1,"");assert_eq!(b.active,1);
        while b.tabs.len()<MAX_TABS{assert!(b.command("new",0,"").error.is_none());}
        assert_eq!(b.tabs.len(),MAX_TABS);assert!(b.command("new",0,"").error.is_some());
        b.command("close",b.active,"");assert_eq!(b.tabs.len(),MAX_TABS-1);
        assert!(b.tabs.iter().any(|t|t.id==b.active));
    }
}
