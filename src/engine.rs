//! Experimental HTML tokenizer, DOM and text layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind { Element { tag: String, href: Option<String> }, Text(String) }
#[derive(Debug, Clone, PartialEq)]
pub struct Node { pub kind: Kind, pub children: Vec<usize>, pub attrs: Vec<(String,String)> }
#[derive(Debug, Clone)]
pub struct Dom { pub nodes: Vec<Node> }
fn element(tag: &str, href: Option<String>) -> Node { Node { kind: Kind::Element { tag: tag.into(), href }, children: vec![], attrs: vec![] } }
fn decode(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&amp;", "&")
}
fn attr(mut s: &str, name: &str) -> Option<String> {
    while !s.trim_start().is_empty() {
        s = s.trim_start();
        let n = s.find(|c: char| c.is_whitespace() || c == '=' || c == '/').unwrap_or(s.len());
        if n == 0 { s = &s[1..]; continue; }
        let key = &s[..n]; s = s[n..].trim_start();
        if !s.starts_with('=') { if key.eq_ignore_ascii_case(name) { return Some(String::new()); } continue; }
        s = s[1..].trim_start();
        let value;
        if s.starts_with('"') || s.starts_with('\'') {
            let q = s.as_bytes()[0] as char; s = &s[1..];
            let end = s.find(q).unwrap_or(s.len()); value = &s[..end];
            s = if end < s.len() { &s[end+1..] } else { "" };
        } else { let end = s.find(char::is_whitespace).unwrap_or(s.len()); value = &s[..end]; s = &s[end..]; }
        if key.eq_ignore_ascii_case(name) { return Some(decode(value)); }
    }
    None
}
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i,c) in s.char_indices().skip(1) { match quote { Some(q) if c == q => quote = None, Some(_) => {}, None if c == '\'' || c == '"' => quote = Some(c), None if c == '>' => return Some(i), _ => {} } }
    None
}
impl Dom {
    fn add(&mut self, parent: usize, node: Node) -> usize { let i = self.nodes.len(); self.nodes.push(node); self.nodes[parent].children.push(i); i }
    pub fn parse(html: &str) -> Self {
        let mut d = Self { nodes: vec![element("#document", None)] }; let mut stack = vec![0]; let mut s = html;
        while !s.is_empty() && d.nodes.len() < 50_000 {
            let parent = *stack.last().unwrap();
            if s.starts_with("<!--") { s = s.find("-->").map(|i| &s[i+3..]).unwrap_or(""); continue; }
            if s.starts_with('<') && s.as_bytes().get(1).is_some_and(|b| b.is_ascii_alphabetic() || *b == b'/' || *b == b'!') {
                let Some(end) = tag_end(s) else { break; };
                let raw = s[1..end].trim(); s = &s[end+1..];
                if raw.starts_with('!') { continue; }
                let closing = raw.starts_with('/'); let raw = raw.trim_start_matches('/').trim_start();
                let n = raw.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(raw.len()); let tag = raw[..n].to_ascii_lowercase();
                if closing { if let Some(i) = stack.iter().rposition(|id| matches!(&d.nodes[*id].kind, Kind::Element { tag: t, .. } if t == &tag)) { if i > 0 { stack.truncate(i); } } continue; }
                let mut node = element(&tag, attr(&raw[n..], "href"));
                for key in ["id","class","style","src","alt","width","height","rel","type","hidden","aria-hidden"] {
                    if let Some(value) = attr(&raw[n..], key) { node.attrs.push((key.into(),value)); }
                }
                let id = d.add(parent,node);
                if matches!(tag.as_str(), "script" | "style" | "title" | "textarea" | "noscript" | "xmp") {
                    let close = format!("</{}", tag);
                    if let Some(pos) = s.as_bytes().windows(close.len()).position(|w| w.eq_ignore_ascii_case(close.as_bytes())) { d.add(id, Node { kind: Kind::Text(decode(&s[..pos])), children: vec![], attrs: vec![] }); s = &s[pos..]; }
                    else { s = ""; } continue;
                }
                if !matches!(tag.as_str(), "area"|"base"|"br"|"col"|"embed"|"hr"|"img"|"input"|"link"|"meta"|"param"|"source"|"track"|"wbr") && !raw.ends_with('/') && stack.len() < 128 { stack.push(id); }
            } else {
                let n = s.char_indices().skip(1).find(|(_, c)| *c == '<').map(|(i,_)| i).unwrap_or(s.len());
                d.add(parent, Node { kind: Kind::Text(decode(&s[..n])), children: vec![], attrs: vec![] }); s = &s[n..];
            }
        }
        d
    }
    pub fn title(&self) -> String {
        self.nodes.iter().find_map(|n| match &n.kind { Kind::Element { tag, .. } if tag == "title" => Some(n.children.iter().filter_map(|i| match &self.nodes[*i].kind { Kind::Text(t) => Some(t.as_str()), _ => None }).collect::<Vec<_>>().join(" ")), _ => None }).unwrap_or_default()
    }
}

#[path="css.rs"]
mod css;
pub use css::Style;
impl Node {
    pub fn attr(&self, key:&str)->Option<&str> {
        self.attrs.iter().find(|(k,_)|k==key).map(|(_,v)|v.as_str())
    }
}
impl Dom {
    pub fn stylesheets(&self)->Vec<String>{
        self.nodes.iter().filter_map(|n| match &n.kind {
            Kind::Element{tag,href:Some(h)} if tag=="link" && n.attr("rel").is_some_and(|r|r.split_whitespace().any(|s|s.eq_ignore_ascii_case("stylesheet"))) => Some(h.clone()),
            _=>None
        }).take(4).collect()
    }
    pub fn base_href(&self)->Option<&str> {
        self.nodes.iter().find_map(|n|match &n.kind { Kind::Element{tag,href:Some(h)} if tag=="base"=>Some(h.as_str()), _=>None })
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub text:String, pub style:Style, pub link:Option<String>, pub image:Option<String>, pub new_line:bool
}
pub fn layout(dom:&Dom, external:&[String])->Vec<Block>{
    let mut rules=Vec::new();
    for sheet in external { css::parse(sheet,&mut rules); }
    for n in &dom.nodes {
        if matches!(&n.kind, Kind::Element{tag,..} if tag=="style"){
            for c in &n.children { if let Kind::Text(t)=&dom.nodes[*c].kind {css::parse(t,&mut rules);} }
        }
    }
    fn walk(d:&Dom,i:usize,mut st:Style,link:Option<String>,rules:&[css::Rule],out:&mut Vec<Block>,nl:&mut bool) {
        if out.len()>=5000{return}
        let n=&d.nodes[i];
        match &n.kind {
            Kind::Text(t)=>{
                let text=t.split_whitespace().collect::<Vec<_>>().join(" ");
                if !text.is_empty(){out.push(Block{text,style:st,link,image:None,new_line:*nl});*nl=false;}
            }
            Kind::Element{tag,href}=>{
                if matches!(tag.as_str(),"head"|"script"|"style"|"title"|"meta"|"link"|"template"|"noscript"|"svg"|"textarea"|"xmp"|"iframe"|"object"|"canvas") || n.attr("hidden").is_some() || n.attr("aria-hidden")==Some("true"){return}
                let mut block=matches!(tag.as_str(),"body"|"div"|"p"|"section"|"article"|"header"|"footer"|"main"|"nav"|"aside"|"ul"|"ol"|"li"|"h1"|"h2"|"h3"|"h4"|"h5"|"h6"|"blockquote"|"pre"|"table"|"tr"|"form");
                let mut link=link;
                match tag.as_str() {
                    "h1"=>{st.size=30.;st.bold=true;},
                    "h2"=>{st.size=25.;st.bold=true;},
                    "h3"|"h4"|"h5"|"h6"=>{st.size=21.;st.bold=true;},
                    "b"|"strong"=>st.bold=true,"i"|"em"=>st.italic=true,
                    "small"=>st.size=13.,
                    "a"=>{st.color=Some([40,112,210]);link=href.clone();},
                    "br"|"hr"=>{*nl=true;return;}, _=>{}
                }
                st.display=None;st.width=None;st.height=None;
                css::apply(n,tag,rules,&mut st);
                if n.attr("style").is_some(){css::declarations(n.attr("style").unwrap_or(""),&mut st);}
                match st.display.as_deref(){Some("none")=>return,Some("block"|"flex"|"grid")=>block=true,Some("inline"|"inline-block")=>block=false,_=>{}}
                if st.hidden{return}
                if block{*nl=true;}
                if tag=="img" {
                    if st.width.is_none(){st.width=n.attr("width").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()&&*v>0.);}
                    if st.height.is_none(){st.height=n.attr("height").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()&&*v>0.);}
                    if let Some(src)=n.attr("src"){out.push(Block{text:n.attr("alt").unwrap_or("[Image]").into(),style:st,link,image:Some(src.into()),new_line:*nl});*nl=false;}
                    return;
                }
                if tag=="li"{out.push(Block{text:"•".into(),style:st.clone(),link:None,image:None,new_line:true});*nl=false;}
                for child in &n.children{walk(d,*child,st.clone(),link.clone(),rules,out,nl);}
                if block{*nl=true;}
            }
        }
    }
    let mut out=vec![]; let mut nl=true; walk(dom,0,Style::default(),None,&rules,&mut out,&mut nl);out
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn css_and_html(){
        let d=Dom::parse("<head><title>Test</title><style>.red{color:#f00;font-size:20px} #secret{display:none}</style></head><body><h1>Hello &amp; world</h1><p class='red'>Привет <a href='/next'>Next</a></p><div id='secret'>no</div></body>");
        let b=layout(&d,&[]);assert_eq!(d.title(),"Test");assert_eq!(b[0].text,"Hello & world");assert_eq!(b[1].style.color,Some([255,0,0]));assert_eq!(b[1].style.size,20.);assert_eq!(b[2].link.as_deref(),Some("/next"));assert!(!b[2].new_line);assert_eq!(b.len(),3);
    }
    #[test] fn images_and_hidden(){
        let d=Dom::parse("<p hidden>no</p><script>if(a<b)alert('x')</script><img src='/a.png' alt='кот' width='40'><p>ok</p>");
        let b=layout(&d,&[]);assert_eq!(b[0].image.as_deref(),Some("/a.png"));assert_eq!(b[0].style.width,Some(40.));assert_eq!(b[1].text,"ok");
    }
    #[test] fn cascade(){
        let d=Dom::parse("<style>#a{color:blue}p{color:red}</style><p id='a' style='color:green'>hi</p>");
        assert_eq!(layout(&d,&[])[0].style.color,Some([0,128,0]));
    }
}
