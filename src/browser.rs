use eframe::egui;
use crate::engine::{Dom,Block,layout,render_plan::RenderPlan,forms,html_widgets};
use std::ops::Range;
use crate::engine::js::{FetchRequest,FetchResponse,FetchMethod,fetch_policy,storage};
use std::{collections::HashMap,io::{Read,Cursor},sync::mpsc::{self,Receiver},time::{Duration,Instant}};
use url::Url;
const HOME:&str="<title>Rowser</title><style>h1{color:#2767c5} p{font-size:17px}</style><h1>Rowser 0.32.0</h1><p>Enter a website or search above.</p><p><a href='https://example.com/'>Example Domain</a></p><p><a href='https://ya.ru/'>Yandex</a></p><p><a href='https://en.wikipedia.org/'>Wikipedia</a></p><p>Experimental independent Rust engine. Experimental JavaScript and layout.</p>";
struct Picture{size:[usize;2],rgba:Vec<u8>}
struct Page{url:String,base:String,title:String,blocks:Vec<Block>,plan:RenderPlan,radios:forms::RadioGroups,layout_width:f32,layout_revision:u64,fetch_client:Option<reqwest::blocking::Client>,pictures:HashMap<String,Picture>,dom:Dom,styles:Vec<String>,vm:crate::engine::js::Runtime,net_jobs:Vec<(usize,Receiver<Result<FetchResponse,String>>)>}
impl Page{
    fn home()->Self{let d=Dom::parse(HOME);let blocks=layout(&d,&[]);let plan=RenderPlan::new(&blocks);let radios=forms::RadioGroups::new(&d);Self{url:"about:home".into(),base:"about:home".into(),title:d.title(),blocks,plan,radios,layout_width:400.,layout_revision:d.revision(),fetch_client:None,pictures:HashMap::new(),dom:d,styles:vec![],vm:Default::default(),net_jobs:vec![]}}
}
fn resolve(base:&str,raw:&str)->Option<Url>{
    Url::parse(raw).or_else(|_|Url::parse(base).and_then(|u|u.join(raw))).ok().filter(|u|u.scheme()=="https"&&u.username().is_empty()&&u.password().is_none())
}
// No credentials, cookies, cross-origin access or arbitrary methods.
fn fetch_url(document:&str,base:&str,target:&str)->Result<Url,String>{
    let origin=resolve("",document).ok_or("Fetch requires an HTTPS document")?.origin();
    let mut u=resolve(base,target).ok_or("Only HTTPS Fetch URLs are supported")?;
    if u.origin()!=origin{return Err("Cross-origin Fetch blocked".into())}
    u.set_fragment(None);Ok(u)
}
fn fetch_resource(client:&reqwest::blocking::Client,document:&str,base:&str,request:FetchRequest)->Result<FetchResponse,String>{
    let mut url=fetch_url(document,base,&request.target)?;
    let deadline=Instant::now()+Duration::from_secs(5);
    let mut redirects=0usize;
    loop{
        let timeout=deadline.checked_duration_since(Instant::now()).filter(|v|!v.is_zero()).ok_or("Fetch timed out")?;
        let mut builder=match request.method{FetchMethod::Get=>client.get(url.clone()),FetchMethod::Head=>client.head(url.clone())};
        for (name,value) in &request.headers{
            if !fetch_policy::request_header(name,value){return Err("Fetch header blocked".into())}
            builder=builder.header(name.as_str(),value.as_str());
        }
        let response=builder.timeout(timeout).send().map_err(|_|"Fetch network error")?;
        let status=response.status().as_u16();
        if fetch_policy::redirect_status(status){
            if !request.follow_redirects{return Err("Fetch redirects are disabled".into())}
            if redirects>=fetch_policy::REDIRECT_LIMIT{return Err("Fetch redirect limit".into())}
            let location=response.headers().get(reqwest::header::LOCATION).and_then(|h|h.to_str().ok()).filter(|s|!s.is_empty()&&s.len()<=8192).ok_or("Invalid Fetch redirect")?;
            url=fetch_url(document,url.as_str(),location)?;
            redirects+=1;continue
        }
        let final_url=response.url().to_string();
        let mut headers=HashMap::new();
        for name in ["content-type","content-length","content-language","cache-control","etag","last-modified","expires"]{
            let values=response.headers().get_all(name);
            let mut combined=String::new();let mut valid=true;
            for value in values.iter(){
                let Ok(value)=value.to_str()else{valid=false;break};
                if combined.len()+value.len()+2>1024{valid=false;break}
                if !combined.is_empty(){combined.push_str(", ")}
                combined.push_str(value);
            }
            if valid&&response.headers().contains_key(name){headers.insert(name.into(),combined);}
        }
        fetch_policy::sanitize_response_headers(&mut headers);
        let mut bytes=Vec::new();
        if request.method==FetchMethod::Get{
            response.take((fetch_policy::BODY_LIMIT+1) as u64).read_to_end(&mut bytes).map_err(|_|"Fetch body read error")?;
        }
        if bytes.len()>fetch_policy::BODY_LIMIT{return Err("Fetch response exceeds 16 KiB".into())}
        let body=String::from_utf8_lossy(&bytes).into_owned();
        if body.len()>fetch_policy::BODY_LIMIT{return Err("Fetch decoded response exceeds 16 KiB".into())}
        return Ok(FetchResponse{status,url:final_url,body,headers,redirected:redirects>0})
    }
}
impl Page{
    fn relayout(&mut self,width:f32){self.blocks=crate::engine::layout_for(&self.dom,&self.styles,width);self.plan=RenderPlan::new(&self.blocks);self.radios=forms::RadioGroups::new(&self.dom);self.layout_width=width;self.layout_revision=self.dom.revision();}
    fn refresh_if_dirty(&mut self,width:f32){if self.layout_revision!=self.dom.revision()||(self.layout_width-width).abs()>2.{self.relayout(width);self.title=self.dom.title();}}
    fn poll_fetch(&mut self)->bool{
        let mut changed=false;let mut i=0;
        while i<self.net_jobs.len(){
            let result=match self.net_jobs[i].1.try_recv(){
                Ok(v)=>v,Err(mpsc::TryRecvError::Disconnected)=>Err("Fetch worker stopped".into()),
                Err(mpsc::TryRecvError::Empty)=>{i+=1;continue}
            };
            let (id,_)=self.net_jobs.swap_remove(i);
            changed|=self.vm.complete_fetch(&mut self.dom,id,result);
        }
        for request in self.vm.take_fetch_requests(){
            let id=request.id;let document=self.url.clone();let base=self.base.clone();
            let Some(client)=self.fetch_client.clone()else{changed|=self.vm.complete_fetch(&mut self.dom,id,Err("Fetch client unavailable".into()));continue};
            let (tx,rx)=mpsc::channel();
            match std::thread::Builder::new().name("rowser-fetch".into()).spawn(move||{let _=tx.send(fetch_resource(&client,&document,&base,request));}){
                Ok(_)=>self.net_jobs.push((id,rx)),
                Err(_)=>{changed|=self.vm.complete_fetch(&mut self.dom,id,Err("Fetch worker creation failed".into()));}
            }
        }
        changed
    }
}
fn download(client:&reqwest::blocking::Client,url:Url,max:usize,timeout:Duration)->Result<(String,String,Vec<u8>),String>{
    download_accept(client,url,max,timeout,"*/*")
}
fn download_accept(client:&reqwest::blocking::Client,url:Url,max:usize,timeout:Duration,accept:&str)->Result<(String,String,Vec<u8>),String>{
    let response=client.get(url).header(reqwest::header::ACCEPT,accept).timeout(timeout).send().map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?;
    let final_url=response.url().to_string();
    let ct=response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v|v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let mut bytes=Vec::new();response.take(max as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>max{return Err("Resource exceeds size limit".into())}Ok((final_url,ct,bytes))
}
fn make_client(cookies:bool)->Result<reqwest::blocking::Client,String>{
    reqwest::blocking::Client::builder().cookie_store(cookies).connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::custom(|a|{if a.url().scheme()!="https"||!a.url().username().is_empty()||a.url().password().is_some()||a.previous().len()>=8{a.error("Unsafe or excessive redirect")}else{a.follow()}}))
        .user_agent("Mozilla/5.0 Rowser/0.32.0").build().map_err(|e|e.to_string())
}
fn remaining_timeout(deadline:Instant,cap:Duration)->Option<Duration>{
    deadline.checked_duration_since(Instant::now()).filter(|d|!d.is_zero()).map(|d|d.min(cap))
}
fn mime_type(content_type:&str)->&str{content_type.split(';').next().unwrap_or("").trim()}
fn charset_label(content_type:&str)->Option<&str>{
    content_type.split(';').skip(1).find_map(|part|{
        let (k,v)=part.split_once('=')?;
        if k.trim().eq_ignore_ascii_case("charset"){Some(v.trim().trim_matches(['\'','"']))}else{None}
    })
}
fn document_encoding(bytes:&[u8],content_type:&str,html:bool)->&'static encoding_rs::Encoding{
    use encoding_rs::Encoding;
    if let Some((encoding,_))=Encoding::for_bom(bytes){return encoding}
    if let Some(encoding)=charset_label(content_type).and_then(|s|Encoding::for_label(s.as_bytes())){return encoding}
    if html{
        // Bounded prescan; inspect actual meta tags, not text in comments or scripts.
        let sample=String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
        let prefix=Dom::parse(&sample);
        for (i,n) in prefix.nodes.iter().enumerate(){
            if prefix.tag(i)!="meta"{continue}
            let label=n.attr("charset").or_else(||{
                if n.attr("http-equiv").is_some_and(|v|v.eq_ignore_ascii_case("content-type")){
                    n.attr("content").and_then(charset_label)
                }else{None}
            });
            if let Some(encoding)=label.and_then(|s|Encoding::for_label(s.as_bytes())){
                if encoding==encoding_rs::UTF_16LE||encoding==encoding_rs::UTF_16BE{return encoding_rs::UTF_8}
                return encoding
            }
        }
    }
    encoding_rs::UTF_8
}
fn decode_document(bytes:&[u8],content_type:&str)->Result<(Dom,bool),String>{
    let mime=mime_type(content_type);
    let html=matches!(mime,""|"text/html"|"application/xhtml+xml");
    if !html&&mime!="text/plain"{return Err(format!("Unsupported content type: {mime}"))}
    let (text,_,_)=document_encoding(bytes,content_type,html).decode(bytes);
    Ok((if html{Dom::parse(&text)}else{Dom::plain_text(&text)},html))
}
fn fetch(input:String,scripts:bool,client:reqwest::blocking::Client,viewport:f32,banks:Option<(storage::SharedBank,storage::SharedBank)>)->Result<Page,String>{
    let u=google_web_filter(resolve("",&input).ok_or("Only HTTPS URLs are supported")?);
    let mut current=u;let mut visited=std::collections::HashSet::new();
    let total_deadline=Instant::now()+Duration::from_secs(25);
    let (url,mut d,base,is_html)=loop{
        if visited.len()>=5||!visited.insert(current.to_string()){return Err("Слишком много перенаправлений HTML".into())}
        let timeout=remaining_timeout(total_deadline,Duration::from_secs(12)).ok_or("Navigation deadline exceeded")?;
        let (url,ct,bytes)=download_accept(&client,current,2_000_000,timeout,"text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.1")?;
        let (d,is_html)=decode_document(&bytes,&ct)?;
        let base=d.base_href().and_then(|h|resolve(&url,h)).map(|u|u.to_string()).unwrap_or_else(||url.clone());
        if let Some((delay,dest))=d.refresh(){if let Some(next)=resolve(&base,&dest){if next.as_str()!=url{if delay>0.{let wait=Duration::from_secs_f32(delay);if remaining_timeout(total_deadline,wait)!=Some(wait){return Err("Navigation deadline exceeded".into())}std::thread::sleep(wait);}current=next;continue}}}
        break (url,d,base,is_html)
    };
    let mut vm=crate::engine::js::Runtime::default();let mut fetch_client=None;
    let deadline=total_deadline.min(Instant::now()+Duration::from_secs(15));
    if scripts&&is_html{
        if let Some((local,session))=banks{if let Some(origin)=storage_origin(&url){vm.enable_storage(storage::Context{origin,local,session});}}
        vm.enable_fetch();
        vm.begin_loading();
        let descriptors:Vec<(Option<String>,String)>=d.nodes.iter().enumerate().filter(|(i,n)|d.tag(*i)=="script"&&matches!(n.attr("type").unwrap_or(""),""|"text/javascript"|"application/javascript")).take(12).map(|(i,n)|(n.attr("src").map(str::to_owned),d.text_content(i))).collect();
        let origin=Url::parse(&url).ok().map(|u|u.origin());
        // External scripts are restricted to the document origin and never follow redirects.
        let direct=reqwest::blocking::Client::builder().cookie_store(false).connect_timeout(Duration::from_secs(3)).redirect(reqwest::redirect::Policy::none()).user_agent("Rowser/0.32.0").build().map_err(|e|e.to_string())?;
        for (src,code) in descriptors{
            if Instant::now()>=deadline{vm.note_script_failure("script loading deadline");break}
            if let Some(src)=src{
                let resource=resolve(&base,&src).filter(|u|Some(u.origin())==origin);
                if let Some(u)=resource{
                    if let Some(timeout)=remaining_timeout(deadline,Duration::from_secs(3)){if let Ok((_,ct,bytes))=download(&direct,u,32768,timeout){
                        if ct.contains("javascript")||ct.contains("ecmascript"){
                            if let Ok(s)=std::str::from_utf8(&bytes){vm.execute(&mut d,s);continue;}
                        }
                    }}
                }vm.note_script_failure("external script unavailable, over size limit, unsupported MIME/encoding, or blocked by origin policy");
            }else{vm.execute(&mut d,&code);}
        }
        vm.finish_loading(&mut d);
        fetch_client=Some(direct);
    }
    let resource_client=make_client(false)?;
    let mut styles=vec![];
    let mut style_cache:HashMap<Url,Option<String>>=HashMap::new();
    for h in d.stylesheets(){
        if let Some(mut u)=resolve(&base,&h){
            u.set_fragment(None);
            if let Some(cached)=style_cache.get(&u){
                // Repeated links still participate in the cascade at their own source position.
                if let Some(text)=cached{styles.push(text.clone());}
                continue
            }
            let Some(timeout)=remaining_timeout(deadline,Duration::from_secs(3))else{break};
            let text=download(&resource_client,u.clone(),250_000,timeout).ok().and_then(|(_,ct,b)|{
                if mime_type(&ct)!="text/css"{return None}
                let (text,_,_)=document_encoding(&b,&ct,false).decode(&b);Some(text.into_owned())
            });
            if let Some(css)=&text{styles.push(css.clone());}
            style_cache.insert(u,text);
        }
    }
    let blocks=crate::engine::layout_for(&d,&styles,viewport);let mut pictures=HashMap::new();
    let mut attempted=std::collections::HashSet::new();
    for block in &blocks{
        if attempted.len()>=8||Instant::now()>=deadline{break}
        let Some(raw)=&block.image else{continue};
        if !attempted.insert(raw.clone()){continue}
        if let Some(i)=raw.strip_prefix("rowser-inline-svg:").and_then(|s|s.parse::<usize>().ok()).filter(|i|*i<d.nodes.len()){
            if let Some(r)=crate::engine::svg::render(&d,i){pictures.insert(raw.clone(),Picture{size:[r.width,r.height],rgba:r.rgba});}
            continue
        }
        let Some(u)=resolve(&base,raw) else{continue};
        let Some(timeout)=remaining_timeout(deadline,Duration::from_secs(3))else{break};
        if let Ok((_,ct,bytes))=download(&resource_client,u,2_000_000,timeout){
            if ct.starts_with("image/svg+xml"){
                if bytes.len()<=128_000{if let Ok(s)=std::str::from_utf8(&bytes){let svg=Dom::parse(s);if let Some(i)=(0..svg.nodes.len()).find(|&i|svg.tag(i)=="svg"){if let Some(r)=crate::engine::svg::render(&svg,i){pictures.insert(raw.clone(),Picture{size:[r.width,r.height],rgba:r.rgba});}}}}
                continue
            }
            if !ct.starts_with("image/"){continue}
            if let Ok(mut reader)=image::ImageReader::new(Cursor::new(bytes)).with_guessed_format(){
                let mut limits=image::Limits::default();limits.max_image_width=Some(2048);limits.max_image_height=Some(2048);limits.max_alloc=Some(24*1024*1024);reader.limits(limits);
                if let Ok(img)=reader.decode(){
                    let img=img.thumbnail(1024,1024).to_rgba8();let size=[img.width() as usize,img.height() as usize];
                    pictures.insert(raw.clone(),Picture{size,rgba:img.into_raw()});
                }
            }
        }
    }
    let plan=RenderPlan::new(&blocks);
    let radios=forms::RadioGroups::new(&d);
    Ok(Page{url,base,title:d.title(),blocks,plan,radios,layout_width:viewport,layout_revision:d.revision(),fetch_client,pictures,dom:d,styles,vm,net_jobs:vec![]})
}
fn target(s:&str)->String{
    let s=s.trim();
    if s=="about:home"||s=="about:js"||s.contains("://"){return s.into()}
    if !s.contains(char::is_whitespace)&&s.contains('.') {return format!("https://{s}")}
    search_url(s).to_string()
}
fn is_google(u:&Url)->bool{matches!(u.host_str(),Some("google.com"|"www.google.com"))&&u.scheme()=="https"&&u.port_or_known_default()==Some(443)&&u.username().is_empty()&&u.password().is_none()}
fn google_web_filter(mut u:Url)->Url{
    if is_google(&u)&&u.path()=="/search"&&u.query_pairs().any(|(k,v)|k=="q"&&!v.trim().is_empty())
        &&!u.query_pairs().any(|(k,_)|matches!(k.as_ref(),"udm"|"tbm"|"tbs")){
        u.query_pairs_mut().append_pair("udm","14");
    }
    u
}
fn search_url(query:&str)->Url{
    let mut u=Url::parse("https://www.google.com/search").unwrap();
    u.query_pairs_mut().append_pair("q",query).append_pair("ie","UTF-8").append_pair("oe","UTF-8").append_pair("udm","14");u
}
fn google_blocked(u:&Url)->bool{
    is_google(u)&&(u.path().starts_with("/httpservice/retry/")||u.path()=="/sorry"||u.path().starts_with("/sorry/"))
        ||u.host_str()==Some("consent.google.com")
}
// Decode ordinary Google outbound result links, never non-HTTPS or credentialed URLs.
// Do not apply this to arbitrary websites' redirect endpoints.
fn result_navigation(page_url:&str,base:&str,raw:&str)->Option<Url>{
    let u=resolve(base,raw)?;
    if Url::parse(page_url).ok().is_some_and(|p|is_google(&p))&&is_google(&u)&&u.path()=="/url"{
        if let Some((_,dest))=u.query_pairs().find(|(key,_)|key=="q"||key=="url"){
            if let Some(target)=resolve("",&dest){return Some(target)}
        }
    }
    Some(u)
}
fn google_external_links(page:&Page)->std::collections::HashSet<Url>{
    page.blocks.iter().filter(|b|!b.text.trim().is_empty()).filter_map(|b|b.link.as_deref())
        .filter_map(|raw|result_navigation(&page.url,&page.base,raw))
        .filter(|u|!is_google(u)&&!u.host_str().is_some_and(|h|h=="google.com"||h.ends_with(".google.com")||h=="gstatic.com"||h.ends_with(".gstatic.com")||h=="googleusercontent.com"||h.ends_with(".googleusercontent.com")))
        .map(|mut u|{u.set_fragment(None);u}).collect()
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum EditTarget{Address,Field(usize)}
struct Tab{
    address:String,page:Page,pending:Option<Receiver<Result<Page,String>>>,error:String,history:Vec<String>,index:usize,
    textures:HashMap<String,egui::TextureHandle>,page_id:u64,pending_history:Option<(String,Option<usize>)>,values:HashMap<usize,String>,zoom:f32,keyboard:Option<EditTarget>,russian:bool,shift:bool,symbols:bool,native_keyboard:bool,menu:bool,bookmarks:Vec<(String,String)>,scripts:bool,cookies:bool,client:Option<reqwest::blocking::Client>,last_query:Option<String>,show_history:bool,light_chrome:bool,viewport:f32,storage_enabled:bool,local_bank:storage::SharedBank,session_bank:storage::SharedBank
}
impl Tab{
    pub fn new(local_bank:storage::SharedBank)->Self{Self{address:"".into(),page:Page::home(),pending:None,error:String::new(),history:vec!["about:home".into()],index:0,textures:HashMap::new(),page_id:0,pending_history:None,values:HashMap::new(),zoom:1.0,keyboard:None,russian:true,shift:false,symbols:false,native_keyboard:true,menu:false,bookmarks:vec![],scripts:false,cookies:false,client:None,last_query:None,show_history:false,light_chrome:false,viewport:400.,storage_enabled:false,local_bank,session_bank:Default::default()}}
    fn commit(&mut self,mut p:Page,history:Option<usize>){
        if !self.storage_enabled||!self.scripts{p.vm.disable_storage();}
        if (p.layout_width-self.viewport).abs()>2.{p.relayout(self.viewport);}
        if let Some(i)=history{self.index=i;self.history[i]=p.url.clone()}else{self.history.truncate(self.index+1);self.history.push(p.url.clone());self.index=self.history.len()-1}
        self.address=if p.url=="about:home"{String::new()}else{p.url.clone()};self.page=p;self.keyboard=None;self.values.clear();self.textures.clear();self.page_id=self.page_id.wrapping_add(1);self.error.clear();
    }
    fn open(&mut self,s:String,history:Option<usize>){
        if self.pending.is_some()||s.trim().is_empty(){return}
        let t=target(&s);let t=Url::parse(&t).ok().map(google_web_filter).map(|u|u.to_string()).unwrap_or(t);self.error.clear();self.keyboard=None;self.menu=false;
        if t=="about:home"{self.commit(Page::home(),history);return}
        if t=="about:js"{self.commit(js_demo(),history);return}
        self.pending_history=Some((t.clone(),history));let(tx,rx)=mpsc::channel();self.pending=Some(rx);
        if let Ok(u)=Url::parse(&t){
            if let Some((_,q))=u.query_pairs().find(|(k,_)|k=="q"||k=="text"){self.last_query=Some(q.into_owned());}
            else if !u.host_str().is_some_and(|h|h=="google.com"||h=="www.google.com"){self.last_query=None;}
        }
        if self.client.is_none(){match make_client(self.cookies){Ok(c)=>self.client=Some(c),Err(e)=>{self.pending=None;self.pending_history=None;self.error=e;return}}}
        let client=self.client.as_ref().unwrap().clone();
        let scripts=self.scripts;let viewport=self.viewport;let banks=self.storage_enabled.then(||(self.local_bank.clone(),self.session_bank.clone()));std::thread::spawn(move||{let _=tx.send(fetch(t,scripts,client,viewport,banks));});
    }
}
fn rgb(c:[u8;3])->egui::Color32{egui::Color32::from_rgb(c[0],c[1],c[2])}
impl Tab{
    fn draw(&mut self,ctx:&egui::Context,tab_id:u64){
        let width=ctx.screen_rect().width().max(100.);
        if (self.viewport-width).abs()>2.{self.viewport=width;self.page.relayout(width);}
        if let Some(rx)=&self.pending{
            match rx.try_recv(){
                Ok(result)=>{self.pending=None;let h=self.pending_history.take().and_then(|(_,h)|h);match result{Ok(p)=>self.commit(p,h),Err(e)=>{self.error=e;self.address=if self.page.url=="about:home"{String::new()}else{self.page.url.clone()};}}},
                Err(mpsc::TryRecvError::Disconnected)=>{self.pending=None;self.pending_history=None;self.error="Network worker stopped".into();self.address=self.page.url.clone();},
                Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(Duration::from_millis(100))
            }
        }
        if self.scripts||self.page.url=="about:js"{
            if self.pending.is_none()&&self.page.vm.has_fetch_work(){
                for (&i,v) in &self.values{if i<self.page.dom.nodes.len()&&self.page.dom.tag(i)!="select"&&!forms::is_toggle(&self.page.dom,i){self.page.dom.set_attr(i,"value",v);}}
                if self.page.poll_fetch(){
                    self.page.refresh_if_dirty(self.viewport);
                    for (&i,v) in &mut self.values{if self.page.dom.tag(i)!="select"{if let Some(n)=self.page.dom.nodes.get(i){if !forms::is_toggle(&self.page.dom,i){if let Some(value)=n.attr("value"){*v=value.into();}}}}}
                }
                if self.page.vm.has_fetch_work(){ctx.request_repaint_after(Duration::from_millis(100));}
            }
            if self.page.vm.next_timer().is_some_and(|at|at<=Instant::now()){
                for (&i,v) in &self.values{if i<self.page.dom.nodes.len()&&self.page.dom.tag(i)!="select"&&!forms::is_toggle(&self.page.dom,i){self.page.dom.set_attr(i,"value",v);}}
                if self.page.vm.poll_timer(&mut self.page.dom){self.page.refresh_if_dirty(self.viewport);for (&i,v) in &mut self.values{if self.page.dom.tag(i)!="select"{if let Some(n)=self.page.dom.nodes.get(i){if !forms::is_toggle(&self.page.dom,i){if let Some(value)=n.attr("value"){*v=value.into();}}}}}}
            }
            if let Some(at)=self.page.vm.next_timer(){ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));}
        }
        let chrome=chrome_color(self.light_chrome);
        let mobile=cfg!(target_os="android")||ctx.screen_rect().width()<600.;
        let mut submit=None;let mut run_event=None;
        egui::TopBottomPanel::top("toolbar").frame(egui::Frame::new().fill(chrome).inner_margin(egui::Margin::same(7))).show(ctx,|ui|{
            set_chrome(ui,self.light_chrome);
            ui.spacing_mut().interact_size.y=if mobile{32.}else{27.};
            let idle=self.pending.is_none();
            ui.horizontal(|ui|{
                if nav_icon(ui,"back","Назад",idle&&self.index>0).clicked(){let i=self.index-1;self.open(self.history[i].clone(),Some(i))}
                if nav_icon(ui,"forward","Вперёд",idle&&self.index+1<self.history.len()).clicked(){let i=self.index+1;self.open(self.history[i].clone(),Some(i))}
                if nav_icon(ui,"reload","Обновить",idle).clicked(){self.open(self.page.url.clone(),Some(self.index))}
                if nav_icon(ui,"home","Главная",idle).clicked(){self.open("about:home".into(),None)}
                if nav_icon(ui,"menu","Меню",true).clicked(){self.menu=!self.menu;}
                if self.pending.is_some(){ui.spinner();}
            });
            ui.horizontal(|ui|{
                let w=(ui.available_width()-54.).max(40.);
                let mut enter=false;
                if self.native_keyboard{
                    let edit=ui.add_sized([w,35.],egui::TextEdit::singleline(&mut self.address).id_salt(("addr",tab_id)).hint_text("Адрес или поиск").margin(egui::Margin::symmetric(10,6)));
                    enter=edit.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter));
                    if enter{edit.surrender_focus();}
                }else{
                    let display=if self.address.is_empty(){"Адрес или поиск".into()}else{self.address.chars().take(55).collect::<String>()};
                    if ui.add_sized([w,35.],egui::Button::new(display).fill(egui::Color32::from_rgb(47,62,81)).truncate()).clicked(){self.keyboard=Some(EditTarget::Address);}
                }
                if (ui.add_enabled(idle,egui::Button::new("OK").fill(egui::Color32::from_rgb(44,100,180))) .clicked()||enter)&&idle{self.open(self.address.clone(),None);}
            });
            if self.pending.is_some(){ui.add(egui::ProgressBar::new(0.5).animate(true).desired_width(ui.available_width()));}
            if !self.error.is_empty(){ui.colored_label(egui::Color32::LIGHT_RED,&self.error);}
            if self.menu{
                ui.separator();
                ui.checkbox(&mut self.light_chrome,"Светлая панель браузера");
                if ui.checkbox(&mut self.scripts,"Экспериментальный JS (после обновления страницы)").changed()&&!self.scripts{self.page.vm.disable_storage();}
                if ui.add_enabled(self.pending.is_none(),egui::Checkbox::new(&mut self.storage_enabled,"Web Storage (после обновления страницы)")).changed()&&!self.storage_enabled{self.page.vm.disable_storage();}
                if ui.add_enabled(self.pending.is_none(),egui::Button::new("Очистить хранилища текущего сайта")).clicked(){if let Some(origin)=storage_origin(&self.page.url){if let Ok(mut bank)=self.local_bank.lock(){let _=bank.put(&origin,Default::default());}if let Ok(mut bank)=self.session_bank.lock(){let _=bank.put(&origin,Default::default());}}}
                if ui.checkbox(&mut self.cookies,"Cookies в этой вкладке").changed(){self.client=None;}
                if ui.button("Очистить cookies").clicked(){self.client=None;}
                if ui.button("История").clicked(){self.show_history=!self.show_history;}
                if ui.button("Тест JavaScript").clicked(){self.menu=false;self.open("about:js".into(),None);}
                ui.small(format!("JS: выполнено {}, пропущено {}",self.page.vm.executed,self.page.vm.skipped));
                ui.small(format!("Layout: {} блоков, {} строк, {} текстур",self.page.blocks.len(),self.page.plan.rows.len(),self.textures.len()));
                ui.small(format!("DOM: {} узлов · revision {}",self.page.dom.nodes.len(),self.page.dom.revision()));
                if let Some(e)=&self.page.vm.last_error{ui.small(format!("JS: {e}"));}
                if let Some(log)=self.page.vm.log.last(){ui.small(format!("Console: {log}"));}
                ui.horizontal_wrapped(|ui|{
                    if ui.button("A-").clicked(){self.zoom=(self.zoom-0.1).max(0.7);}
                    if ui.button(format!("{:.0}%",self.zoom*100.)).clicked(){self.zoom=1.;}
                    if ui.button("A+").clicked(){self.zoom=(self.zoom+0.1).min(1.7);}
                    if ui.button(if self.native_keyboard{"Клавиатура Rowser"}else{"Клавиатура Android"}).clicked(){self.native_keyboard=!self.native_keyboard;self.keyboard=None;}
                    if self.page.url.starts_with("https://")&&ui.button("В закладки").clicked()&&!self.bookmarks.iter().any(|(u,_)|u==&self.page.url){if self.bookmarks.len()<200{self.bookmarks.push((self.page.url.clone(),self.page.title.clone()));}}
                });
                let mut dest=None;
                if self.show_history{egui::ScrollArea::vertical().max_height(130.).id_salt(("history",tab_id)).show(ui,|ui|{for u in self.history.iter().rev().take(30){if ui.link(u).clicked(){dest=Some(u.clone());}}});}
                let mut remove=None;
                egui::ScrollArea::vertical().max_height(130.).id_salt(("bookmarks",tab_id)).show(ui,|ui|{for (i,(u,t)) in self.bookmarks.iter().enumerate(){ui.horizontal(|ui|{if ui.small_button("x").clicked(){remove=Some(i);}if ui.link(if t.is_empty(){u}else{t}).clicked(){dest=Some(u.clone());}});}});
                if let Some(i)=remove{self.bookmarks.remove(i);}
                if let Some(u)=dest{self.menu=false;self.open(u,None);}
            }
        });
        if let Some(field)=self.keyboard {
            let mut action=None;let mut done=false;let mut hide=false;
            egui::TopBottomPanel::bottom("custom_keys").frame(egui::Frame::new().fill(egui::Color32::from_rgb(25,34,48)).inner_margin(egui::Margin::same(6))).show(ctx,|ui|{
                *ui.visuals_mut()=egui::Visuals::dark();
                let value=match field{EditTarget::Address=>self.address.as_str(),EditTarget::Field(i)=>self.values.get(&i).map(String::as_str).unwrap_or("")};
                let preview:String=value.chars().rev().take(65).collect::<Vec<_>>().into_iter().rev().collect();
                ui.label(egui::RichText::new(format!("{preview}|")).size(18.).color(egui::Color32::WHITE));
                let rows: &[&str]=if self.symbols{&["1234567890","!@#$%&*()","-_+=:;/?",".,[]{}"]}else if self.russian{&["1234567890","йцукенгшщзх","фывапролджэ","ячсмитьбюёъ"]}else{&["1234567890","qwertyuiop","asdfghjkl","zxcvbnm"]};
                for row in rows{
                    ui.horizontal(|ui|{
                        ui.spacing_mut().item_spacing.x=3.;
                        let n=row.chars().count() as f32;
                        let w=((ui.available_width()-3.*(n-1.))/n).max(10.);
                        for c in row.chars(){
                            let key=if self.shift{c.to_uppercase().collect::<String>()}else{c.to_string()};
                            if ui.add_sized([w,34.],egui::Button::new(&key).fill(egui::Color32::from_rgb(49,64,83))).clicked(){action=Some(key);self.shift=false;}
                        }
                    });
                }
                ui.horizontal_wrapped(|ui|{
                    if ui.button(if self.russian{"RU"}else{"EN"}).clicked(){self.russian=!self.russian;self.symbols=false;}
                    if ui.button(if self.symbols{"ABC"}else{"?123"}).clicked(){self.symbols=!self.symbols;}
                    if ui.selectable_label(self.shift,"Shift").clicked(){self.shift=!self.shift;}
                    if ui.button("Пробел").clicked(){action=Some(" ".into());}
                    if ui.button(".").clicked(){action=Some(".".into());}
                    if ui.button("Del").clicked(){action=Some("\u{8}".into());}
                    if ui.button("C").clicked(){action=Some("\u{7}".into());}
                    if ui.button("Готово").clicked(){done=true;}
                    if ui.button("Скрыть").clicked(){hide=true;}
                });
            });
            if let Some(key)=action{
                let value=match field{EditTarget::Address=>&mut self.address,EditTarget::Field(i)=>self.values.entry(i).or_default()};
                if key=="\u{8}"{value.pop();}else if key=="\u{7}"{value.clear();}else if value.len()+key.len()<=8192{value.push_str(&key);}
            }
            if hide||done{self.keyboard=None;}
            if done{match field{EditTarget::Address=>self.open(self.address.clone(),None),EditTarget::Field(i)=>submit=Some(i)}}
        }
        let mut clicked=None;let mut toggle_details=None;let mut choose_radio=None;
        let page_id=(self.page_id,tab_id);let page=&self.page;let textures=&mut self.textures;let values=&mut self.values;let zoom=self.zoom;let mut edit_field=None;let native=self.native_keyboard;let js_enabled=self.scripts;let last_query=self.last_query.as_deref();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::WHITE).inner_margin(egui::Margin::same(10))).show(ctx,|ui|{
            ui.visuals_mut().widgets.inactive.bg_stroke=egui::Stroke::new(1_f32,egui::Color32::from_gray(180));
            
            if page.url=="about:home"{
                ui.add_space(36.);
                ui.vertical_centered(|ui|{
                    ui.heading(egui::RichText::new("Rowser").size(34.).strong().color(egui::Color32::from_rgb(36,102,205)));
                    ui.label("Независимый браузер на Rust");ui.add_space(24.);
                    ui.horizontal_wrapped(|ui|{for (name,url) in [("Google","https://www.google.com/"),("DuckDuckGo","https://html.duckduckgo.com/html/"),("Yandex","https://ya.ru/"),("Wikipedia","https://www.wikipedia.org/"),("Example","https://example.com/"),("JS Lab","about:js")] {
                        if ui.add_sized([108.,48.],egui::Button::new(name).corner_radius(12).fill(egui::Color32::from_rgb(229,236,247))).clicked(){clicked=Some(url.into());}
                    }});ui.add_space(12.);
                });
                return;
            }
            if let Ok(u)=Url::parse(&page.url){
                if google_blocked(&u){
                    ui.group(|ui|{
                        ui.label("Google не предоставил поисковую выдачу. Это ограничение совместимости Rowser, а не результат поиска.");
                        if let Some(q)=last_query{if ui.button("Повторить запрос в Google — Веб").clicked(){clicked=Some(search_url(q).to_string());}}
                    });ui.add_space(8.);
                }else if is_google(&u)&&u.path()=="/search"{
                    ui.small("Google — результаты из Интернета");
                }
            }
            if !page.plan.has_content{
                ui.add_space(24.);ui.heading("Страница не отобразилась");ui.label("Возможно, сайт требует JavaScript. Rowser поддерживает лишь небольшой поднабор JavaScript.");
                if let Ok(u)=Url::parse(&page.url){if let Some((_,q))=u.query_pairs().find(|(k,_)|k=="q"||k=="text"){if ui.button("Повторить запрос в Google").clicked(){clicked=Some(search_url(&q).to_string());}}}
                if ui.button("На главную").clicked(){clicked=Some("about:home".into());}
            }
            egui::ScrollArea::vertical().id_salt(page_id).show(ui,|ui|{
                draw_boxes(ui,&page.plan.rows,&page.blocks,0,zoom,&mut |ui,row|{
                    let first=&page.blocks[row.start];
                    let top=first.style.margin_top*zoom;let bottom=page.blocks[row.end-1].style.margin_bottom*zoom;
                    if top>0.{ui.add_space(top);}
                    let center=first.style.align.as_deref()==Some("center");let right=matches!(first.style.align.as_deref(),Some("right"|"end"));
                    ui.horizontal_wrapped(|ui|{
                        if (center||right)&&first.cell_width.is_none(){
                            let estimated: f32=row.clone().map(|i|{let b=&page.blocks[i];if b.control.is_some(){220.}else if let Some(k)=&b.image{b.style.width.or_else(||page.pictures.get(k).map(|p|p.size[0] as f32)).unwrap_or(80.)*zoom}else{(b.text.chars().count() as f32*b.style.size*zoom*0.52).min(ui.available_width())}}).sum();
                            let free=(ui.available_width()-estimated-8.).max(0.);ui.add_space(if center{free/2.}else{free});
                        }
                        if !first.cell_tracks.is_empty(){ui.spacing_mut().item_spacing.x=first.cell_gap*zoom;}
                        let available=(ui.available_width()-2.).max(1.);
                        let widths=if first.cell_tracks.is_empty(){Vec::new()}else{crate::engine::geometry::widths(&first.cell_tracks,available,first.cell_gap*zoom,zoom)};
                        for i in row.clone(){
                            let b=&page.blocks[i];
                            let mut draw=|ui:&mut egui::Ui|{
                            if let Some(id)=b.control {
                                let node=&page.dom.nodes[id];let tag=page.dom.tag(id);
                                let typ=node.attr("type").unwrap_or(if tag=="button"{"submit"}else{"text"}).to_ascii_lowercase();
                                if tag=="details"{
                                    let marker=if node.attr("open").is_some(){"▼"}else{"▶"};
                                    if ui.button(format!("{marker} {}",b.text)).clicked(){toggle_details=Some(id);}
                                }else if let Some(indicator)=html_widgets::indicator(&page.dom,id){
                                    match indicator{
                                        html_widgets::Indicator::Determinate(f)=>{
                                            let w=b.style.width.map(|v|v*zoom).or_else(||b.style.width_percent.map(|v|ui.available_width()*v/100.)).unwrap_or(180.*zoom).min(ui.available_width()).max(1.);
                                            ui.add(egui::ProgressBar::new(f).desired_width(w).show_percentage());
                                        },
                                        html_widgets::Indicator::Indeterminate=>{ui.weak("…");}
                                    }
                                }else if tag=="input"&&typ=="radio"{
                                    if ui.radio(page.radios.checked(id),node.attr("aria-label").unwrap_or("")).clicked(){choose_radio=Some(id);}
                                }else if tag=="select"{
                                    let opts=page.dom.select_options(id);
                                    if !opts.is_empty(){let val=values.entry(id).or_insert_with(||opts.iter().rev().find(|x|x.2).unwrap_or(&opts[0]).0.clone());let label=opts.iter().find(|x|&x.0==val).map(|x|x.1.as_str()).unwrap_or("Выбрать");egui::ComboBox::from_id_salt((page_id,id)).selected_text(label).show_ui(ui,|ui|{for (v,t,_) in &opts{ui.selectable_value(val,v.clone(),t);}});}
                                }else if tag=="input"&&typ=="checkbox"{
                                    let val=values.entry(id).or_insert_with(||if node.attr("checked").is_some(){"1".into()}else{"0".into()});let mut checked=val=="1";if ui.checkbox(&mut checked,node.attr("aria-label").unwrap_or("")).changed(){*val=if checked{"1".into()}else{"0".into()};}
                                }else if tag=="textarea"||tag=="input"&&matches!(typ.as_str(),"text"|"search"|"email"|"url"|"tel"|"number"){
                                    let val=values.entry(id).or_insert_with(||if tag=="textarea"{page.dom.text_content(id)}else{node.attr("value").unwrap_or("").to_string()});
                                    let hint=node.attr("placeholder").or(node.attr("name")).unwrap_or("Текст");
                                    let w=b.style.width.map(|v|v*zoom).or_else(||b.style.width_percent.map(|v|ui.available_width()*v/100.)).unwrap_or(360.).min(ui.available_width()).max(24.);
                                    if native{
                                        let edit=if tag=="textarea"{egui::TextEdit::multiline(val).desired_rows(3)}else{egui::TextEdit::singleline(val)};let edit=edit.id_salt((page_id,id)).hint_text(hint).char_limit(4096).margin(egui::Margin::symmetric(8,5));
                                        let r=ui.add_sized([w,b.style.height.map(|v|v*zoom).unwrap_or(if tag=="textarea"{90.}else{36.}).clamp(24.,120.)],edit);
                                        if tag!="textarea"&&r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)){r.surrender_focus();submit=Some(id);}
                                    }else{
                                        let label=if val.is_empty(){hint.to_string()}else{val.chars().take(100).collect()};
                                        if ui.add_sized([w,36.],egui::Button::new(label).fill(egui::Color32::WHITE).stroke(egui::Stroke::new(1_f32,egui::Color32::from_gray(175))).truncate()).clicked(){edit_field=Some(id);}
                                    }
                                }else if b.event.is_some()&&(js_enabled||page.url=="about:js")&&(tag=="button"||tag=="input")&&matches!(typ.as_str(),"button"|"submit"){
                                    let name=if b.text.trim().is_empty(){"OK"}else{&b.text};if ui.button(name).clicked(){run_event=b.event;}
                                }else if (tag=="button"||tag=="input")&&typ=="submit"{
                                    let name=if b.text.trim().is_empty(){"Submit"}else{&b.text};
                                    if ui.button(name).clicked(){submit=Some(id);}
                                }else if typ=="password"{ui.weak("Password field unavailable");}
                                return
                            }
                            if let Some(raw)=&b.image{
                                if let Some(pic)=page.pictures.get(raw){
                                    let w=(b.style.width.unwrap_or(pic.size[0] as f32)*zoom).clamp(1.,ui.available_width().max(1.));
                                    let h=b.style.height.map(|h|h*zoom).unwrap_or(w*pic.size[1] as f32/pic.size[0] as f32).clamp(1.,1000.);
                                    // Preserve the image's space while skipping GPU upload/painting offscreen.
                                    let (rect,response)=ui.allocate_exact_size(egui::vec2(w,h),egui::Sense::click());
                                    if ui.is_rect_visible(rect){
                                        let tex=textures.entry(raw.clone()).or_insert_with(||ctx.load_texture(raw,egui::ColorImage::from_rgba_unmultiplied(pic.size,&pic.rgba),egui::TextureOptions::LINEAR));
                                        ui.painter().image(tex.id(),rect,egui::Rect::from_min_max(egui::pos2(0.,0.),egui::pos2(1.,1.)),egui::Color32::WHITE);
                                    }
                                    if response.clicked(){clicked=b.link.clone();}
                                }else if !b.text.is_empty()&&b.text!="SVG"{ui.weak(&b.text);}
                                return
                            }
                            let mut t=egui::RichText::new(&b.text).size(b.style.size*zoom);
                            if b.style.bold{t=t.strong()}if b.style.italic{t=t.italics()}
                            if let Some(c)=b.style.color{let bg=b.style.background.or_else(||b.boxes.iter().rev().find_map(|x|x.style.background)).unwrap_or([255,255,255]);let lum=|v:[u8;3]| 0.299*v[0] as f32+0.587*v[1] as f32+0.114*v[2] as f32;let c=if (lum(c)-lum(bg)).abs()<55.{if lum(bg)>128.{[30,30,30]}else{[245,245,245]}}else{c};t=t.color(rgb(c));}
                            if let Some(c)=b.style.background{t=t.background_color(rgb(c))}
                            if let Some(l)=&b.link{if ui.link(t).clicked(){clicked=Some(l.clone())}}else if let Some(id)=b.event{if ui.add(egui::Label::new(t).sense(egui::Sense::click())).clicked(){run_event=Some(id);}}else{ui.label(t);}
                            };
                            if let Some(f)=b.cell_width{
                                let gap=b.cell_gap*zoom;
                                let w=widths.get(b.cell_index).copied().unwrap_or(((available+gap)*f-gap).max(1.)).max(1.);
                                ui.allocate_ui_with_layout(egui::vec2(w,0.),egui::Layout::top_down(egui::Align::Min),|ui|{ui.set_width(w);draw(ui);});
                            }else{draw(ui);}
                        }
                    });
                    if bottom>0.{ui.add_space(bottom);}
                });
            });
        });
        if let Some(id)=toggle_details{if html_widgets::toggle_details(&mut self.page.dom,id){self.page.relayout(self.viewport);ctx.request_repaint();}}
        if let Some(id)=choose_radio{if self.page.radios.select(&mut self.page.dom,id){self.page.relayout(self.viewport);ctx.request_repaint();}}
        if let Some(id)=edit_field{self.keyboard=Some(EditTarget::Field(id));}
        if let Some(l)=clicked{if l=="about:home"||l=="about:js"{self.open(l,None);}else if let Some(u)=result_navigation(&self.page.url,&self.page.base,&l){self.open(u.to_string(),None);}}
        if let Some(id)=run_event{
            if self.scripts||self.page.url=="about:js"{
                if let Some(code)=self.page.dom.nodes.get(id).and_then(|n|n.attr("onclick")).map(str::to_owned){
                    for (&i,v) in &self.values{if i<self.page.dom.nodes.len()&&self.page.dom.tag(i)!="select"&&!forms::is_toggle(&self.page.dom,i){self.page.dom.set_attr(i,"value",v);}}
                    match self.page.vm.run(&mut self.page.dom,&code){
                        Ok(())=>{ctx.request_repaint();self.page.refresh_if_dirty(self.viewport);for (&i,v) in &mut self.values{if self.page.dom.tag(i)!="select"{if let Some(n)=self.page.dom.nodes.get(i){if !forms::is_toggle(&self.page.dom,i){if let Some(value)=n.attr("value"){*v=value.into();}}}}}self.error.clear();},
                        Err(e)=>self.error=format!("JS: {e}")
                    }
                }
            }else{self.error="Включите экспериментальный JS в меню".into();}
        }
        self.page.refresh_if_dirty(self.viewport);
        if let Some(id)=submit{
            match form_url(&self.page,id,&self.values){Ok(u)=>self.open(u.to_string(),None),Err(e)=>self.error=e}
        }
    }
}

fn form_url(page:&Page,clicked:usize,values:&HashMap<usize,String>)->Result<Url,String>{
    let submission=crate::engine::forms::prepare(&page.dom,clicked,values)?;
    // Empty action always uses the document URL, never the HTML base URL.
    let mut url=if let Some(action)=submission.action{resolve(&page.base,&action)}else{resolve("",&page.url)}.ok_or("Only HTTPS form actions are supported")?;
    url.set_query(None);url.set_fragment(None);
    let mut pairs=submission.fields;
    if url.host_str().is_some_and(|h|h=="google.com"||h=="www.google.com")&&url.path()=="/search"{pairs.retain(|(k,_)|k!="ie"&&k!="oe");pairs.push(("ie".into(),"UTF-8".into()));pairs.push(("oe".into(),"UTF-8".into()));}
    url.query_pairs_mut().extend_pairs(pairs);
    let url=google_web_filter(url);
    if url.as_str().len()>8192{return Err("Form URL too long".into())}
    Ok(url)
}
pub struct Browser{tabs:Vec<Tab>,active:usize,next_id:u64,ids:Vec<u64>,fonts:bool,prefs:Preferences,path:Option<std::path::PathBuf>,save_error:bool,local_bank:storage::SharedBank,storage_path:Option<std::path::PathBuf>,saved_revision:u64,storage_retry_at:Option<Instant>,storage_save_error:bool}
impl Browser{
    pub fn new()->Self{
        let data=std::env::var_os("APPDATA").or_else(||std::env::var_os("XDG_CONFIG_HOME")).map(std::path::PathBuf::from).or_else(||std::env::var_os("HOME").map(|p|std::path::PathBuf::from(p).join(".config"))).map(|p|p.join("rowser"));
        Self::with_data(data)
    }
    pub fn with_data(data:Option<std::path::PathBuf>)->Self{
        let storage_path=data.as_ref().map(|p|p.join("rowser-storage.json"));
        let local_bank=load_storage(storage_path.as_deref());let saved_revision=local_bank.lock().map(|b|b.revision()).unwrap_or(0);
        let path=data.map(|p|p.join("rowser-settings.json"));
        let prefs=path.as_ref().and_then(|p|std::fs::metadata(p).ok().filter(|m|m.len()<=1_000_000).and_then(|_|std::fs::read(p).ok())).and_then(|v|serde_json::from_slice::<Preferences>(&v).ok()).unwrap_or_default();
        Self{tabs:vec![Tab::new(local_bank.clone())],active:0,next_id:1,ids:vec![0],fonts:false,prefs,path,save_error:false,local_bank,storage_path,saved_revision,storage_retry_at:None,storage_save_error:false}
    }
}
impl eframe::App for Browser{
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        if !self.fonts{
            self.fonts=true;
            #[cfg(target_os="android")]
            {
                let mut fonts=egui::FontDefinitions::default();
                for (i,path) in ["/system/fonts/NotoSansCJK-Regular.ttc","/system/fonts/NotoSansArabic-Regular.ttf","/system/fonts/NotoSansDevanagari-Regular.ttf"].iter().enumerate(){
                    if let Ok(bytes)=std::fs::read(path){if bytes.len()>30_000_000{continue}
                        let name=format!("android-fallback-{i}");
                        fonts.font_data.insert(name.clone(),egui::FontData::from_owned(bytes).into());
                        for family in [egui::FontFamily::Proportional,egui::FontFamily::Monospace] {fonts.families.entry(family).or_default().push(name.clone());}
                    }
                }ctx.set_fonts(fonts);
            }
            ctx.set_visuals(egui::Visuals::light());
        }
        let chrome=chrome_color(self.prefs.light_chrome);
        if cfg!(target_os="android"){
            egui::TopBottomPanel::top("status_inset").exact_height(32.).frame(egui::Frame::new().fill(chrome)).show(ctx,|_|{});
            egui::TopBottomPanel::bottom("navigation_inset").exact_height(34.).frame(egui::Frame::new().fill(egui::Color32::from_gray(245))).show(ctx,|_|{});
        }
        let mut add=false;let mut close=false;
        egui::TopBottomPanel::top("tabs").frame(egui::Frame::new().fill(chrome).inner_margin(egui::Margin::same(7))).show(ctx,|ui|{
            set_chrome(ui,self.prefs.light_chrome);
            ui.horizontal(|ui|{
                ui.label(egui::RichText::new("Rowser").strong().color(if self.prefs.light_chrome{egui::Color32::from_rgb(36,102,205)}else{egui::Color32::from_rgb(141,185,255)}));
                if self.save_error||self.storage_save_error{ui.small("!").on_hover_text("Ошибка сохранения данных браузера");}
                ui.menu_button(format!("Вкладки {}",self.tabs.len()),|ui|{
                    for (i,t) in self.tabs.iter().enumerate(){
                        let name:String=if t.page.url=="about:home"{"Новая вкладка".into()}else{t.page.title.chars().take(40).collect()};
                        if ui.selectable_label(i==self.active,if name.is_empty(){"Страница".into()}else{name}).clicked(){self.active=i;ui.close();}
                    }
                });
                if ui.add_enabled(self.tabs.len()<6,egui::Button::new("+")).clicked(){add=true;}
                if ui.add_enabled(self.tabs.len()>1,egui::Button::new("x")).clicked(){close=true;}
            });
        });
        if close{self.tabs.remove(self.active);self.ids.remove(self.active);self.active=self.active.min(self.tabs.len()-1);}
        if add{self.tabs.push(Tab::new(self.local_bank.clone()));self.ids.push(self.next_id);self.next_id=self.next_id.wrapping_add(1);self.active=self.tabs.len()-1;}
        // Tab-specific scroll IDs prevent reuse across pages.
        let id=self.ids[self.active];let tab=&mut self.tabs[self.active];
        let before=self.prefs.clone();
        tab.bookmarks=std::mem::take(&mut self.prefs.bookmarks);tab.light_chrome=self.prefs.light_chrome;
        tab.draw(ctx,id);
        self.prefs.bookmarks=std::mem::take(&mut tab.bookmarks);self.prefs.light_chrome=tab.light_chrome;
        if before!=self.prefs{self.save_error=self.path.as_ref().is_none_or(|p|save_preferences(p,&self.prefs).is_err());}
        if let Some(path)=&self.storage_path{
            if let Some(delay)=self.storage_retry_at.and_then(|at|at.checked_duration_since(Instant::now())){
                ctx.request_repaint_after(delay);
            }else{
                // No deep clone on idle frames, no disk write for reads or sessionStorage.
                let changed=match self.local_bank.try_lock(){
                    Ok(bank)=>(bank.revision()!=self.saved_revision).then(||(bank.revision(),bank.snapshot())),
                    Err(std::sync::TryLockError::WouldBlock)=>{ctx.request_repaint_after(Duration::from_millis(100));None},
                    Err(std::sync::TryLockError::Poisoned(_))=>{self.storage_save_error=true;None}
                };
                if let Some((revision,snapshot))=changed{
                    match save_storage(path,snapshot){
                        Ok(())=>{self.saved_revision=revision;self.storage_save_error=false;self.storage_retry_at=None;},
                        Err(_)=>{self.storage_save_error=true;self.storage_retry_at=Some(Instant::now()+Duration::from_secs(5));ctx.request_repaint_after(Duration::from_secs(5));}
                    }
                }
            }
            if self.tabs.iter().any(|tab|tab.pending.is_some()){ctx.request_repaint_after(Duration::from_millis(250));}
        }
    }
}

fn chrome_style(ui:&mut egui::Ui){
    let v=ui.visuals_mut();
    v.widgets.inactive.bg_fill=egui::Color32::from_rgb(39,53,72);
    v.widgets.inactive.weak_bg_fill=egui::Color32::from_rgb(39,53,72);
    v.widgets.hovered.bg_fill=egui::Color32::from_rgb(55,75,102);
    v.widgets.hovered.weak_bg_fill=egui::Color32::from_rgb(55,75,102);
    v.widgets.active.bg_fill=egui::Color32::from_rgb(44,100,180);
    v.widgets.inactive.corner_radius=egui::CornerRadius::same(7);
    v.widgets.hovered.corner_radius=egui::CornerRadius::same(7);
    v.widgets.active.corner_radius=egui::CornerRadius::same(7);
    v.extreme_bg_color=egui::Color32::from_rgb(12,23,39);
}
fn js_demo()->Page{
    let html=r##"<title>Rowser JS Lab 26</title><body><h1>JavaScript Lab 26</h1><p>Функции, циклы, массивы, DOM и события.</p><h2 id="counter">0</h2><button id="plus" type="button">+1</button><button type="button" onclick="n=0;document.getElementById('counter').textContent=n;">Сброс</button><p id="result">Ожидание</p><button id="add" type="button">Добавить элемент DOM</button><section id="items"></section><div style="--demo-color:#205fbb;--demo-size:20px;color:var(--demo-color);font-size:var(--demo-size);border:1px solid #ccc;padding:8px"><p>CSS-переменные работают</p></div><p>Fetch: экспериментальные HTTPS GET и HEAD, безопасные заголовки и ограниченные перенаправления на сайте с включённым JS. В локальной лаборатории сеть отключена.</p><h3>Layout Lab</h3><div style="display:grid;grid-template-columns:70px 1fr 2fr;gap:6px 10px"><span style="background:#ddeeff">70px</span><span style="background:#eeffdd">1fr</span><span style="background:#ffeedd">2fr</span><span>Row 2</span></div><div style="width:240px;max-width:85%;margin:8px auto;padding:6px 14px 10px 20px;box-sizing:border-box;background:#eef3fa;border:1px solid #aabbcc;border-radius:8px">Centered box</div><p id="dom-api">DOM API: ожидание</p><p id="aggregate">Promise.all: ожидание</p><p>Memory: освобождение недостижимых объектов после выполнения скрипта.</p><h3>HTML5 Lab</h3><details><summary>Раскрыть раздел</summary><p>HTML5 details работает.</p></details><p>Progress: <progress value="3" max="4"></progress></p><p>Meter: <meter min="0" max="100" value="60"></meter></p><p><input type="radio" name="lab-mode" value="a" checked aria-label="A"><input type="radio" name="lab-mode" value="b" aria-label="B"></p><p id="async-await">Async/await: ожидание</p><p id="class-demo">Classes: ожидание</p><p id="exceptions">Exceptions: ожидание</p><p id="heap">Объекты: ожидание</p><p id="functions">Функции: ожидание</p><p id="promise">Promise: ожидание</p><p id="async">Microtask: ожидание</p><p id="loop-control">Циклы: ожидание</p><p id="move-result">DOM: ожидание</p><p id="json">JSON: ожидание</p><p id="logic">Логика: ожидание</p><p id="compat" data-test="yes">Совместимость: ожидание</p><style>@media (max-width: 600px){#compat{color:blue}} @media (min-width: 601px){#compat{color:green}}</style><select><option>Русский<option>English</select><input type="checkbox" aria-label="Тест checkbox"><textarea placeholder="Многострочное поле"></textarea><div style="background:#e8f1ff;border:2px solid #3475ce;border-radius:12px;padding:12px;margin:10px 0;width:90%"><strong>CSS Box Lab</strong><p>Фон, рамка и внутренние отступы контейнера.</p></div><div style="display:grid;grid-template-columns:repeat(2,1fr);gap:12px"><span>Колонка A</span><span>Колонка B</span><span>Колонка C</span><span>Колонка D</span></div><p id="timer">Таймер: ожидание</p><p id="for">Цикл: ожидание</p><svg width="140" height="80" viewBox="0 0 140 80"><rect x="4" y="4" width="132" height="72" fill="#dbeafe"/><circle cx="40" cy="40" r="24" fill="#2563eb"/><polygon points="78,60 100,15 126,60" fill="#22a060"/></svg><svg width="140" height="80" viewBox="0 0 140 80"><path d="M 0 40 Q 35 -20 70 40 Q 105 100 130 40" fill="none" stroke="#2864c5" stroke-width="4" transform="translate(4,0)"/><path d="M 10 15 L 25 15 L 25 30 Z" fill="green"/></svg><script>
    let n=0;
    function inc(){n=n+1;document.getElementById('counter').textContent=n;}
    function twice(x){return x*2;}
    let a=[2,4,6];let o={label:'Массив + функция + цикл'};let i=0;let sum=0;
    while(i<a.length){sum=sum+twice(a[i]);i=i+1;}
    if(sum===24){document.getElementById('result').textContent=o.label+' = '+sum;document.getElementById('result').style.color='green';}else{document.getElementById('result').textContent='Error';}
    function add(){let p=document.createElement('p');p.textContent='Новый элемент DOM';p.style.color='blue';document.getElementById('items').appendChild(p);}
    let plus=document.getElementById('plus');plus.addEventListener('click',inc);
    let button=document.getElementById('add');button.addEventListener('click',add);
    let total=0;for(let j=0;j<5;j++){total=total+j;}
    document.getElementById('for').textContent='Цикл for = '+total;
    function timerDone(){document.getElementById('timer').textContent='Таймер: готово';document.getElementById('timer').style.color='green';}
    setTimeout(timerDone,1200);
    document.addEventListener('DOMContentLoaded',function(){let a=' HTML,CSS,JS ',b=a.trim().split(',');document.querySelector('p[data-test=yes]').textContent=b.join(' / ');});
    let fallback=null??'OK';let safe=true||notDefined();let resultText=(safe&&fallback==='OK')?'Логика: OK':'Логика: ошибка';
    document.getElementById('logic').textContent=resultText+' / '+typeof notDefined;
    let data=JSON.parse('{"numbers":[2,4,6],"ready":true}');
    let selected=data.numbers.slice(1);
    document.getElementById('json').textContent='JSON: '+JSON.stringify(selected)+' / '+Array.isArray(selected);
    let steps=0;for(let k=0;k<6;k++){if(k===1){continue;}if(k===4){break;}steps+=k;}
    document.getElementById('loop-control').textContent='Циклы: '+steps;
    let outer=document.createElement('div');let inner=document.createElement('span');inner.textContent='DOM move OK';outer.appendChild(inner);document.getElementById('items').appendChild(outer);
    let moved=outer.contains(inner);inner.remove();document.getElementById('move-result').textContent='DOM: '+moved+' / '+inner.isConnected;
    let sequence='A';queueMicrotask(function(){document.getElementById('async').textContent='Microtask: '+sequence+'C';});sequence=sequence+'B';
    Promise.resolve(7).then(function(v){return v*6;}).then(function(v){document.getElementById('promise').textContent='Promise: '+v;});
    let makeAdder=x=>y=>x+y;let plusFive=makeAdder(5);
    let list=[1,2,3,4].map(x=>x*2).filter(x=>x>4);
    let answer=list.reduce((a,b)=>a+b,0)+plusFive(7);
    document.getElementById('functions').textContent='Functions: '+answer;
    let model={items:[1,2]};let alias=model;alias.items.push(3);model.items[0]=4;
    document.getElementById('heap').textContent='Objects: '+JSON.stringify(alias.items)+' / '+(alias===model);
    Promise.all([Promise.resolve(4),5,6]).finally(()=>{}).then(v=>{document.getElementById('aggregate').textContent='Promise.all: '+JSON.stringify(v);});
    let demo=document.createElement('div');let firstText=document.createTextNode('B');demo.appendChild(firstText);demo.insertBefore(document.createTextNode('A'),firstText);
    document.getElementById('items').appendChild(demo);
    document.getElementById('dom-api').textContent='DOM API: '+demo.textContent+' / '+demo.childNodes.length;
    let exceptionText='';try{throw new Error('OK');}catch(error){exceptionText=error.message;}finally{exceptionText=exceptionText+' / finally';}
    document.getElementById('exceptions').textContent='Exceptions: '+exceptionText;
    class LabCounter{constructor(v){this.v=v;}add(n){this.v+=n;return this.v;}}
    let labCounter=new LabCounter(40);let classResult=labCounter.add(2);
    document.getElementById('class-demo').textContent='Classes: '+classResult;
    async function labAsync(){let v=await Promise.resolve(20);return v+22;}
    labAsync().then(v=>{document.getElementById('async-await').textContent='Async/await: '+v;});
    console.log('JS Lab 26 ready');
    </script></body>"##;
    let mut dom=Dom::parse(html);let mut vm=crate::engine::js::Runtime::default();vm.inline_scripts(&mut dom);
    let mut pictures=HashMap::new();for i in 0..dom.nodes.len(){if dom.tag(i)=="svg"{if let Some(r)=crate::engine::svg::render(&dom,i){pictures.insert(format!("rowser-inline-svg:{i}"),Picture{size:[r.width,r.height],rgba:r.rgba});}}}
    let blocks=layout(&dom,&[]);let plan=RenderPlan::new(&blocks);
    let radios=forms::RadioGroups::new(&dom);
    Page{url:"about:js".into(),base:"about:js".into(),title:dom.title(),blocks,plan,radios,layout_width:400.,layout_revision:dom.revision(),fetch_client:None,pictures,dom,styles:vec![],vm,net_jobs:vec![]}
}

fn draw_boxes<F:FnMut(&mut egui::Ui,&Range<usize>)>(ui:&mut egui::Ui,rows:&[Range<usize>],blocks:&[Block],depth:usize,zoom:f32,draw:&mut F){
    let mut at=0;
    while at<rows.len(){
        let first=&blocks[rows[at].start];
        let Some(spec)=first.boxes.get(depth)else{draw(ui,&rows[at]);at+=1;continue};
        let mut end=at+1;
        while end<rows.len()&&blocks[rows[end].start].boxes.get(depth).is_some_and(|s|s.id==spec.id){end+=1;}
        let s=&spec.style;
        ui.add_space(s.margin_top*zoom);
        let geometry=crate::engine::geometry::box_geometry(ui.available_width(),zoom,s);
        let edges=s.padding_edges.unwrap_or([s.padding;4]).map(|n|(n*zoom).round().clamp(0.,100.) as i8);
        let pad=egui::Margin{top:edges[0],right:edges[1],bottom:edges[2],left:edges[3]};
        let border=(s.border_width*zoom).clamp(0.,8.);
        ui.horizontal(|ui|{
            ui.spacing_mut().item_spacing.x=0.;
            ui.add_space(geometry.offset);
            let fill=s.background.map(rgb).unwrap_or(egui::Color32::TRANSPARENT);
            egui::Frame::new().fill(fill).stroke(egui::Stroke::new(border,s.border_color.map(rgb).unwrap_or(egui::Color32::GRAY))).corner_radius((s.radius*zoom).round().clamp(0.,40.) as u8).inner_margin(pad).show(ui,|ui|{
                let inner=(geometry.width-edges[1] as f32-edges[3] as f32-2.*border).max(1.);
                ui.set_width(inner);
                if let Some(h)=s.height{let padding=if s.border_box{edges[0] as f32+edges[2] as f32+2.*border}else{0.};ui.set_min_height((h*zoom-padding).clamp(0.,1200.));}
                draw_boxes(ui,&rows[at..end],blocks,depth+1,zoom,draw);
            });
        });
        ui.add_space(s.margin_bottom*zoom);at=end;
    }
}

#[derive(Default,Clone,PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(default)]
struct Preferences{light_chrome:bool,bookmarks:Vec<(String,String)>}
fn storage_origin(raw:&str)->Option<String>{
    let u=resolve("",raw)?;let origin=u.origin().ascii_serialization();(origin.len()<=1024).then_some(origin)
}
fn load_storage(path:Option<&std::path::Path>)->storage::SharedBank{
    let bank=storage::SharedBank::default();
    if let Some(data)=path.and_then(|p|std::fs::metadata(p).ok().filter(|m|m.len()<=8_000_000).and_then(|_|std::fs::read(p).ok())).and_then(|bytes|serde_json::from_slice::<HashMap<String,storage::Entries>>(&bytes).ok()){
        if let Ok(mut target)=bank.lock(){
            for (origin,entries) in data.into_iter().take(storage::ORIGIN_LIMIT){
                if storage_origin(&origin).as_deref()!=Some(origin.as_str()){continue}
                if let Some(area)=storage::Area::from_entries(entries){let _=target.put(&origin,area);}
            }
        }
    }bank
}
fn save_storage(path:&std::path::Path,snapshot:HashMap<String,storage::Area>)->Result<(),Box<dyn std::error::Error>>{
    if let Some(parent)=path.parent(){std::fs::create_dir_all(parent)?;}
    let entries:HashMap<_,_>=snapshot.iter().map(|(k,a)|(k,a.entries())).collect();
    let tmp=path.with_extension("tmp");std::fs::write(&tmp,serde_json::to_vec(&entries)?)?;
    std::fs::rename(tmp,path)?;Ok(())
}
fn save_preferences(path:&std::path::Path,prefs:&Preferences)->Result<(),Box<dyn std::error::Error>>{
    if let Some(parent)=path.parent(){std::fs::create_dir_all(parent)?;}
    let tmp=path.with_extension("tmp");std::fs::write(&tmp,serde_json::to_vec(prefs)?)?;std::fs::rename(tmp,path)?;Ok(())
}
fn chrome_color(light:bool)->egui::Color32{if light{egui::Color32::from_rgb(235,240,247)}else{egui::Color32::from_rgb(25,34,48)}}
fn set_chrome(ui:&mut egui::Ui,light:bool){
    if light{*ui.visuals_mut()=egui::Visuals::light();ui.visuals_mut().widgets.inactive.corner_radius=egui::CornerRadius::same(10);}
    else{*ui.visuals_mut()=egui::Visuals::dark();chrome_style(ui);}
}
fn nav_icon(ui:&mut egui::Ui,kind:&str,hint:&str,enabled:bool)->egui::Response{
    let (r,response)=ui.allocate_exact_size(egui::vec2(38.,32.),if enabled{egui::Sense::click()}else{egui::Sense::hover()});
    let v=ui.visuals();let c=if !enabled{v.weak_text_color()}else{v.text_color()};
    if response.hovered()&&enabled{ui.painter().rect_filled(r,8,v.widgets.hovered.bg_fill);}
    let p=r.center();let line=|a:(f32,f32),b:(f32,f32)|{ui.painter().line_segment([p+egui::vec2(a.0,a.1),p+egui::vec2(b.0,b.1)],egui::Stroke::new(1.8_f32,c));};
    match kind{
        "back"|"forward"=>{let k=if kind=="back"{1.}else{-1.};line((-8.*k,0.),(8.*k,0.));line((-8.*k,0.),(-1.*k,-7.));line((-8.*k,0.),(-1.*k,7.));},
        "home"=>{line((-9.,-1.),(0.,-9.));line((0.,-9.),(9.,-1.));line((-6.,-2.),(-6.,8.));line((-6.,8.),(6.,8.));line((6.,8.),(6.,-2.));},
        "reload"=>{let pts=(0..=20).map(|i|{let a=0.7+i as f32*5.2/20.;p+egui::vec2(a.cos()*8.,a.sin()*8.)}).collect::<Vec<_>>();ui.painter().add(egui::Shape::line(pts,egui::Stroke::new(1.8_f32,c)));line((8.,-3.),(8.,-9.));line((8.,-3.),(2.,-3.));},
        _=>{for y in [-6.,0.,6.]{ui.painter().circle_filled(p+egui::vec2(0.,y),1.7,c);}}
    }response.on_hover_text(hint)
}

#[cfg(test)]
mod fetch_policy_tests{
    use super::*;
    #[test] fn google_search_navigation_and_encoding(){
        let u=search_url("привет мир & +");
        assert!(is_google(&u));assert_eq!(u.path(),"/search");
        assert!(u.query_pairs().any(|(k,v)|k=="q"&&v=="привет мир & +"));
        assert!(u.query_pairs().any(|(k,v)|k=="udm"&&v=="14"));
        assert_eq!(target("rust programming language"),search_url("rust programming language").as_str());
        let original=Url::parse("https://www.google.com/search?q=x&tbm=isch").unwrap();
        assert_eq!(google_web_filter(original.clone()),original);
        let other=Url::parse("https://google.com.example/search?q=x").unwrap();assert_eq!(google_web_filter(other.clone()),other);
        let base="https://www.google.com/search?q=rust";
        assert_eq!(result_navigation(base,base,"/url?q=https%3A%2F%2Frust-lang.org%2F&sa=U").unwrap().as_str(),"https://rust-lang.org/");
        assert_eq!(result_navigation(base,base,"/url?url=https%3A%2F%2Fexample.com%2F").unwrap().as_str(),"https://example.com/");
        assert!(result_navigation(base,base,"/url?q=http%3A%2F%2Fexample.com").is_some_and(|u|is_google(&u)));
        assert!(google_blocked(&Url::parse("https://www.google.com/httpservice/retry/enablejs").unwrap()));
        assert!(!google_blocked(&u));
    }
    #[test]
    #[ignore = "requires live Google search; CI acceptance gate"]
    fn google_search_acceptance(){
        let client=make_client(false).expect("HTTPS client");
        // A successfully downloaded challenge or consent page is NOT a search result.
        // Two distinct real queries, including Cyrillic, and a real result navigation.
        let cases=[("rust programming language","rust-lang.org"),("Википедия","wikipedia.org")];
        let mut failures=Vec::new();
        for (query,expected_host) in cases{
            let requested=search_url(query);
            match fetch(requested.to_string(),false,client.clone(),400.,None){
                Ok(p)=>{
                    let final_url=Url::parse(&p.url).expect("valid final URL");
                    let links=google_external_links(&p);
                    let expected=links.iter().find(|u|u.host_str().is_some_and(|host|host==expected_host||host.ends_with(&format!(".{expected_host}"))));
                    println!("GOOGLE_ACCEPT query={query:?} final_url={:?} title={:?} visible_external_links={} expected_link={} blocked={}",p.url,p.title,links.len(),expected.is_some(),google_blocked(&final_url));
                    if google_blocked(&final_url)||!is_google(&final_url)||final_url.path()!="/search"||links.len()<2||expected.is_none(){
                        failures.push(format!("{query}: actual result links not found"));continue
                    }
                    let dest=expected.unwrap().clone();
                    match fetch(dest.to_string(),false,client.clone(),400.,None){
                        Ok(result) if result.plan.has_content=>println!("GOOGLE_ACCEPT follow={:?} content=true",result.url),
                        Ok(_)=>failures.push(format!("{query}: result opened without content")),
                        Err(e)=>failures.push(format!("{query}: result navigation failed: {e}"))
                    }
                },
                Err(e)=>{println!("GOOGLE_ACCEPT query={query:?} error={e:?}");failures.push(format!("{query}: {e}"))}
            }
        }
        assert!(failures.is_empty(),"Google acceptance FAILED: {failures:?}");
    }
    #[test] fn document_decoding_and_mime(){
        let (d,html)=decode_document(b"<script>bad()</script>\n&amp;", "text/plain; charset = 'utf-8'").unwrap();
        assert!(!html);assert_eq!(d.text_content(1),"<script>bad()</script>\n&amp;");
        assert!(decode_document(b"<p>test</p>","text/htmlish").is_err());
        let mut cp=b"<meta charset='windows-1251'><p>".to_vec();
        cp.extend([0xcf,0xf0,0xe8,0xe2,0xe5,0xf2]);cp.extend(b"</p>");
        let (d,html)=decode_document(&cp,"text/html").unwrap();
        assert!(html);assert!(layout(&d,&[]).iter().any(|b|b.text=="Привет"));
        let mut bom=vec![0xef,0xbb,0xbf];bom.extend("<p>Привет</p>".as_bytes());
        let (d,_)=decode_document(&bom,"text/html; charset=windows-1251").unwrap();
        assert!(layout(&d,&[]).iter().any(|b|b.text=="Привет"));
        assert_eq!(document_encoding(b"<!-- <meta charset=windows-1251> --><p>x</p>","text/html",true),encoding_rs::UTF_8);
        assert_eq!(document_encoding(&cp,"text/html; charset=utf-8",true),encoding_rs::UTF_8);
    }
    #[test] fn request_deadline_bounds(){
        let now=Instant::now();
        assert!(remaining_timeout(now,Duration::from_secs(3)).is_none());
        assert_eq!(remaining_timeout(now+Duration::from_secs(10),Duration::from_secs(3)),Some(Duration::from_secs(3)));
        assert!(remaining_timeout(now+Duration::from_secs(1),Duration::from_secs(3)).unwrap()<=Duration::from_secs(1));
    }
    // Diagnostic, not an assertion that a third-party website must remain online.
    // Exercise the actual browser navigation path, not curl or a different engine.
    #[test]
    #[ignore = "live HTTPS sites; explicitly run in compatibility CI"]
    fn real_site_smoke(){
        let cases=[
            ("Example", "https://example.com/", "Example Domain",false),
            ("Rust", "https://www.rust-lang.org/", "Rust",false),
            ("Wikipedia", "https://en.wikipedia.org/wiki/Rust_(programming_language)", "Rust",false),
            ("DuckDuckGo HTML", "https://html.duckduckgo.com/html/?q=rust", "Rust",false),
            ("Yandex", "https://ya.ru/", "",false),
            ("Google Web", "https://www.google.com/search?q=rust&udm=14", "Rust",true),
        ];
        let client=make_client(false).expect("HTTPS client");
        for (name,url,marker,scripts) in cases{
            let start=Instant::now();
            match fetch(url.into(),scripts,client.clone(),400.,None){
                Ok(mut p)=>{
                    let has_content=p.plan.has_content;
                    let text=p.blocks.iter().map(|b|b.text.as_str()).collect::<Vec<_>>().join(" ");
                    let marker_found=if marker.is_empty(){None}else{Some(text.to_lowercase().contains(&marker.to_lowercase()))};
                    let mobile=p.blocks.len();
                    let links=p.blocks.iter().filter(|b|b.link.is_some()).count();
                    let controls=p.blocks.iter().filter(|b|b.control.is_some()).count();
                    let image_count=p.pictures.len();
                    let rgba_bytes=p.pictures.values().map(|p|p.rgba.len()).sum::<usize>();
                    p.relayout(1024.);
                    println!("ROWSER_SMOKE {name} content={has_content} marker={marker_found:?} ms={} nodes={} mobile_blocks={mobile} desktop_blocks={} links={links} controls={controls} images={image_count} rgba_bytes={rgba_bytes} js_ok={} js_skipped={} scripts={scripts} final_url={:?} title={:?}",
                        start.elapsed().as_millis(),p.dom.nodes.len(),p.blocks.len(),p.vm.executed,p.vm.skipped,p.url,p.title.chars().take(120).collect::<String>());
                    if scripts{for reason in &p.vm.script_errors{println!("ROWSER_SMOKE {name} script_error={reason:?}");}}
                },
                Err(e)=>println!("ROWSER_SMOKE {name} unavailable ms={} error={:?}",start.elapsed().as_millis(),e.chars().take(240).collect::<String>())
            }
        }
    }
    #[test] fn storage_origin_isolation(){
        assert_eq!(storage_origin("https://EXAMPLE.com:443/a?q=x").as_deref(),Some("https://example.com"));
        assert_eq!(storage_origin("https://example.com:444/a").as_deref(),Some("https://example.com:444"));
        assert!(storage_origin("http://example.com/").is_none());assert!(storage_origin("about:js").is_none());
    }
    #[test] fn origin_and_scheme(){
        let origin="https://example.com/index";
        assert_eq!(fetch_url(origin,origin,"/data#frag").unwrap().as_str(),"https://example.com/data");
        for target in ["http://example.com/x","https://other.example/x","https://example.com:444/x","https://user@example.com/x","//other.example/x","file:///tmp/a"]{
            assert!(fetch_url(origin,origin,target).is_err(),"{target}");
        }
        assert!(fetch_url(origin,"https://other.example/","data").is_err());
        assert!(fetch_url("about:js",origin,"/data").is_err());
        assert_eq!(fetch_url(origin,"https://example.com/dir/first","second").unwrap().as_str(),"https://example.com/dir/second");
        assert!(fetch_url(origin,"https://example.com/dir/first","//other.example/redirect").is_err());
    }
}
