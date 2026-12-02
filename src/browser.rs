use eframe::egui;
use crate::engine::{Dom, Block, layout};
use std::{io::Read, sync::mpsc::{self,Receiver}, time::Duration};
use url::Url;
const HOME: &str = "<title>Rowser</title><h1>Rowser 0.1.1</h1><p>Independent experimental HTML engine.</p><p><a href='https://example.com/'>Open example.com</a></p><p>JavaScript and CSS are not implemented yet.</p>";
struct Page { url: String, title: String, blocks: Vec<Block> }
impl Page { fn new(url:String, html:&str)->Self { let d=Dom::parse(html); Self{url,title:d.title(),blocks:layout(&d)} } }
fn fetch(input:String)->Result<Page,String>{
    let u=Url::parse(&input).map_err(|e|e.to_string())?;
    if u.scheme() != "https" {return Err("Only HTTPS is supported in this preview".into());}
    let client=reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::custom(|attempt| { if attempt.url().scheme() != "https" || attempt.previous().len() >= 8 { attempt.error("Unsafe or excessive redirect") } else { attempt.follow() } })).user_agent("Rowser/0.1.1").build().map_err(|e|e.to_string())?;
    let response=client.get(u).send().map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?;
    let final_url=response.url().to_string();
    if let Some(ct)=response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v|v.to_str().ok()) { if !ct.starts_with("text/html") && !ct.starts_with("text/plain") && !ct.starts_with("application/xhtml+xml") {return Err(format!("Unsupported content type: {ct}"));} }
    let mut bytes=Vec::new(); response.take(2_000_001).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>2_000_000 { return Err("Page exceeds 2 MB limit".into()); }
    Ok(Page::new(final_url,&String::from_utf8_lossy(&bytes)))
}
pub struct Browser { address:String, page:Page, pending:Option<Receiver<Result<Page,String>>>, error:String, history:Vec<String>, index:usize, keyboard:bool }
impl Browser {
    pub fn new()->Self{Self{address:"about:home".into(),page:Page::new("about:home".into(),HOME),pending:None,error:String::new(),history:vec!["about:home".into()],index:0,keyboard:false}}
    fn open(&mut self, target:String, push:bool){
        if self.pending.is_some(){return;}
        let target=target.trim(); if target.is_empty(){return;}
        let target=if target=="about:home"||target.contains("://"){target.to_string()}else{format!("https://{target}")};
        if push {self.history.truncate(self.index+1);self.history.push(target.clone());self.index=self.history.len()-1;}
        self.address=target.clone(); self.error.clear(); self.keyboard=false;
        if target=="about:home"{self.page=Page::new(target,HOME);return;}
        let (tx,rx)=mpsc::channel(); self.pending=Some(rx);
        std::thread::spawn(move||{let _=tx.send(fetch(target));});
    }
}
impl eframe::App for Browser {
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        if let Some(rx)=&self.pending {match rx.try_recv(){Ok(result)=>{self.pending=None;match result{Ok(p)=>{self.address=p.url.clone();self.history[self.index]=p.url.clone();self.page=p;},Err(e)=>self.error=e}},Err(mpsc::TryRecvError::Disconnected)=>{self.pending=None;self.error="Network worker stopped".into();},Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(Duration::from_millis(100))}}
        let mobile = cfg!(target_os="android") || ctx.screen_rect().width() < 600.;
        let nav = if mobile { egui::TopBottomPanel::bottom("navigation") } else { egui::TopBottomPanel::top("navigation") };
        nav.show(ctx, |ui| {
            if mobile { ui.spacing_mut().interact_size.y = 36.; }
            let idle = self.pending.is_none();
            ui.horizontal(|ui| {
                if ui.add_enabled(idle && self.index > 0, egui::Button::new("<")).clicked() { self.index -= 1; self.open(self.history[self.index].clone(), false); }
                if ui.add_enabled(idle && self.index + 1 < self.history.len(), egui::Button::new(">")).clicked() { self.index += 1; self.open(self.history[self.index].clone(), false); }
                if ui.add_enabled(idle, egui::Button::new("Reload")).clicked() { self.open(self.page.url.clone(), false); }
                if ui.add_enabled(idle, egui::Button::new("Home")).clicked() { self.open("about:home".into(), true); }
                if mobile && ui.button("Keys").clicked() { self.keyboard = !self.keyboard; }
            });
            ui.horizontal(|ui| {
                let edit = ui.add_sized([(ui.available_width()-52.).max(40.), if mobile { 38. } else { 26. }], egui::TextEdit::singleline(&mut self.address));
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.add_enabled(idle,egui::Button::new("Go")).clicked() || enter) && idle { self.open(self.address.clone(), true); }
            });
            if self.pending.is_some() { ui.label("Loading..."); }
            if !self.error.is_empty() { ui.colored_label(egui::Color32::LIGHT_RED, &self.error); }
            if mobile && self.keyboard {
                for row in ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm", ".:/-_%?=&+"] {
                    ui.horizontal(|ui| {
                        let width = ((ui.available_width() - (row.len()-1) as f32 * ui.spacing().item_spacing.x) / row.len() as f32).max(10.);
                        for key in row.chars() { if ui.add_sized([width,32.], egui::Button::new(key.to_string())).clicked() { self.address.push(key); } }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button("Clear").clicked() { self.address.clear(); }
                    if ui.button("Delete").clicked() { self.address.pop(); }
                    if ui.button(".com").clicked() { self.address.push_str(".com"); }
                    if ui.button("Hide").clicked() { self.keyboard = false; }
                });
            }
        });
        let mut clicked=None;
        egui::CentralPanel::default().show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{
            ui.label(egui::RichText::new(&self.page.title).weak()); ui.label(egui::RichText::new(&self.page.url).small().weak());ui.separator();
            for b in &self.page.blocks {let mut text=egui::RichText::new(&b.text).size(b.size);if b.bold{text=text.strong();}
                if let Some(link)=&b.link {if ui.link(text).clicked(){clicked=Some(link.clone());}}else{ui.label(text);}
            }
        });});
        if let Some(link)=clicked { if let Ok(u)=Url::parse(&link).or_else(|_|Url::parse(&self.page.url).and_then(|u|u.join(&link))){if u.scheme() == "https"{self.open(u.to_string(),true);}} }
    }
}
