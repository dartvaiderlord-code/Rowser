use eframe::egui;
use crate::engine::{Dom,Block,layout};
use std::{collections::HashMap,io::{Read,Cursor},sync::mpsc::{self,Receiver},time::{Duration,Instant}};
use url::Url;
const HOME:&str="<title>Rowser</title><style>h1{color:#2767c5} p{font-size:17px}</style><h1>Rowser 0.2</h1><p>Enter a website or search above.</p><p><a href='https://example.com/'>Example Domain</a></p><p><a href='https://ya.ru/'>Yandex</a></p><p><a href='https://en.wikipedia.org/'>Wikipedia</a></p><p>Experimental independent Rust engine. No JavaScript yet.</p>";
struct Picture{size:[usize;2],rgba:Vec<u8>}
struct Page{url:String,base:String,title:String,blocks:Vec<Block>,pictures:HashMap<String,Picture>}
impl Page{
    fn home()->Self{let d=Dom::parse(HOME);Self{url:"about:home".into(),base:"about:home".into(),title:d.title(),blocks:layout(&d,&[]),pictures:HashMap::new()}}
}
fn resolve(base:&str,raw:&str)->Option<Url>{
    Url::parse(raw).or_else(|_|Url::parse(base).and_then(|u|u.join(raw))).ok().filter(|u|u.scheme()=="https"&&u.username().is_empty()&&u.password().is_none())
}
fn download(client:&reqwest::blocking::Client,url:Url,max:usize,timeout:Duration)->Result<(String,String,Vec<u8>),String>{
    let response=client.get(url).timeout(timeout).send().map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?;
    let final_url=response.url().to_string();
    let ct=response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v|v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let mut bytes=Vec::new();response.take(max as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>max{return Err("Resource exceeds size limit".into())}Ok((final_url,ct,bytes))
}
fn fetch(input:String)->Result<Page,String>{
    let u=resolve("",&input).ok_or("Only HTTPS URLs are supported")?;
    let client=reqwest::blocking::Client::builder().connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::custom(|a|{if a.url().scheme()!="https"||!a.url().username().is_empty()||a.url().password().is_some()||a.previous().len()>=8{a.error("Unsafe or excessive redirect")}else{a.follow()}}))
        .user_agent("Rowser/0.2.0").build().map_err(|e|e.to_string())?;
    let (url,ct,bytes)=download(&client,u,2_000_000,Duration::from_secs(15))?;
    if !ct.is_empty()&&!ct.starts_with("text/html")&&!ct.starts_with("text/plain")&&!ct.starts_with("application/xhtml+xml"){return Err(format!("Unsupported content type: {ct}"))}
    let d=Dom::parse(&String::from_utf8_lossy(&bytes));
    let base=d.base_href().and_then(|h|resolve(&url,h)).map(|u|u.to_string()).unwrap_or_else(||url.clone());
    let deadline=Instant::now()+Duration::from_secs(15);
    let mut styles=vec![];
    for h in d.stylesheets(){
        if Instant::now()>=deadline{break}
        if let Some(u)=resolve(&base,&h){
            if let Ok((_,ct,b))=download(&client,u,250_000,Duration::from_secs(3)){if ct.starts_with("text/css"){styles.push(String::from_utf8_lossy(&b).into_owned())}}
        }
    }
    let blocks=layout(&d,&styles);let mut pictures=HashMap::new();
    let mut attempted=std::collections::HashSet::new();
    for block in &blocks{
        if attempted.len()>=8||Instant::now()>=deadline{break}
        let Some(raw)=&block.image else{continue};
        let Some(u)=resolve(&base,raw) else{continue};
        if !attempted.insert(raw.clone()){continue}
        if let Ok((_,ct,bytes))=download(&client,u,2_000_000,Duration::from_secs(3)){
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
    Ok(Page{url,base,title:d.title(),blocks,pictures})
}
fn target(s:&str)->String{
    let s=s.trim();
    if s=="about:home"||s.contains("://"){return s.into()}
    if !s.contains(char::is_whitespace)&&s.contains('.') {return format!("https://{s}")}
    let mut u=Url::parse("https://www.google.com/search").unwrap();u.query_pairs_mut().append_pair("q",s);u.to_string()
}
pub struct Browser{
    address:String,page:Page,pending:Option<Receiver<Result<Page,String>>>,error:String,history:Vec<String>,index:usize,
    textures:HashMap<String,egui::TextureHandle>,page_id:u64,pending_history:Option<(String,Option<usize>)>
}
impl Browser{
    pub fn new()->Self{Self{address:"".into(),page:Page::home(),pending:None,error:String::new(),history:vec!["about:home".into()],index:0,textures:HashMap::new(),page_id:0,pending_history:None}}
    fn commit(&mut self,p:Page,history:Option<usize>){
        if let Some(i)=history{self.index=i;self.history[i]=p.url.clone()}else{self.history.truncate(self.index+1);self.history.push(p.url.clone());self.index=self.history.len()-1}
        self.address=if p.url=="about:home"{String::new()}else{p.url.clone()};self.page=p;self.textures.clear();self.page_id=self.page_id.wrapping_add(1);self.error.clear();
    }
    fn open(&mut self,s:String,history:Option<usize>){
        if self.pending.is_some()||s.trim().is_empty(){return}
        let t=target(&s);self.error.clear();
        if t=="about:home"{self.commit(Page::home(),history);return}
        self.pending_history=Some((t.clone(),history));let(tx,rx)=mpsc::channel();self.pending=Some(rx);
        std::thread::spawn(move||{let _=tx.send(fetch(t));});
    }
}
fn rgb(c:[u8;3])->egui::Color32{egui::Color32::from_rgb(c[0],c[1],c[2])}
impl eframe::App for Browser{
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        ctx.set_visuals(egui::Visuals::light());
        if let Some(rx)=&self.pending{
            match rx.try_recv(){
                Ok(result)=>{self.pending=None;let h=self.pending_history.take().and_then(|(_,h)|h);match result{Ok(p)=>self.commit(p,h),Err(e)=>{self.error=e;self.address=if self.page.url=="about:home"{String::new()}else{self.page.url.clone()};}}},
                Err(mpsc::TryRecvError::Disconnected)=>{self.pending=None;self.pending_history=None;self.error="Network worker stopped".into();self.address=self.page.url.clone();},
                Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(Duration::from_millis(100))
            }
        }
        let mobile=cfg!(target_os="android")||ctx.screen_rect().width()<600.;
        if cfg!(target_os="android"){
            egui::TopBottomPanel::top("status_inset").exact_height(32.).show(ctx,|_|{});
            egui::TopBottomPanel::bottom("navigation_inset").exact_height(34.).show(ctx,|_|{});
        }
        egui::TopBottomPanel::top("toolbar").show(ctx,|ui|{
            if mobile{ui.spacing_mut().interact_size.y=34.;}
            let idle=self.pending.is_none();
            ui.horizontal(|ui|{
                if ui.add_enabled(idle&&self.index>0,egui::Button::new("←")).clicked(){let i=self.index-1;self.open(self.history[i].clone(),Some(i))}
                if ui.add_enabled(idle&&self.index+1<self.history.len(),egui::Button::new("→")).clicked(){let i=self.index+1;self.open(self.history[i].clone(),Some(i))}
                if ui.add_enabled(idle,egui::Button::new("⟳")).clicked(){self.open(self.page.url.clone(),Some(self.index))}
                if ui.add_enabled(idle,egui::Button::new("Home")).clicked(){self.open("about:home".into(),None)}
                if self.pending.is_some(){ui.spinner();ui.label("Loading…");}
            });
            ui.horizontal(|ui|{
                let edit=ui.add_sized([(ui.available_width()-56.).max(40.),36.],egui::TextEdit::singleline(&mut self.address).hint_text("Address or search"));
                let enter=edit.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter));
                if (ui.add_enabled(idle,egui::Button::new("Go")).clicked()||enter)&&idle{edit.surrender_focus();self.open(self.address.clone(),None);}
            });
            if let Some((url,_))=&self.pending_history{ui.small(format!("Opening {url}"));}
            if !self.error.is_empty(){ui.colored_label(egui::Color32::DARK_RED,&self.error);}
        });
        let mut clicked=None;
        let mut rows:Vec<Vec<usize>>=vec![];
        for (i,b) in self.page.blocks.iter().enumerate(){if b.new_line||rows.is_empty(){rows.push(vec![])}rows.last_mut().unwrap().push(i);}
        let page=&self.page;let textures=&mut self.textures;let page_id=self.page_id;
        egui::CentralPanel::default().show(ctx,|ui|{
            ui.small(if page.title.is_empty(){&page.url}else{&page.title});ui.separator();
            egui::ScrollArea::vertical().id_salt(page_id).show(ui,|ui|{
                for row in rows{
                    ui.horizontal_wrapped(|ui|{
                        for i in row{
                            let b=&page.blocks[i];
                            if let Some(raw)=&b.image{
                                if let Some(pic)=page.pictures.get(raw){
                                    let tex=textures.entry(raw.clone()).or_insert_with(||ctx.load_texture(raw,egui::ColorImage::from_rgba_unmultiplied(pic.size,&pic.rgba),egui::TextureOptions::LINEAR));
                                    let w=b.style.width.unwrap_or(pic.size[0] as f32).clamp(1.,ui.available_width().max(1.));
                                    let h=b.style.height.unwrap_or(w*pic.size[1] as f32/pic.size[0] as f32).clamp(1.,1000.);
                                    let r=ui.add(egui::Image::new((tex.id(),egui::vec2(w,h))).sense(egui::Sense::click()));
                                    if r.clicked(){clicked=b.link.clone();}
                                }else if !b.text.is_empty(){ui.weak(&b.text);}
                                continue
                            }
                            let mut t=egui::RichText::new(&b.text).size(b.style.size);
                            if b.style.bold{t=t.strong()}if b.style.italic{t=t.italics()}
                            if let Some(c)=b.style.color{t=t.color(rgb(c))}
                            if let Some(c)=b.style.background{t=t.background_color(rgb(c))}
                            if let Some(l)=&b.link{if ui.link(t).clicked(){clicked=Some(l.clone())}}else{ui.label(t);}
                        }
                    });
                }
            });
        });
        if let Some(l)=clicked{if let Some(u)=resolve(&self.page.base,&l){self.open(u.to_string(),None);}}
    }
}
