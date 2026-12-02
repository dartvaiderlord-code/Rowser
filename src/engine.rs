//! Experimental HTML tokenizer, DOM and text layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind { Element { tag: String, href: Option<String> }, Text(String) }
#[derive(Debug, Clone, PartialEq)]
pub struct Node { pub kind: Kind, pub children: Vec<usize> }
#[derive(Debug, Clone)]
pub struct Dom { pub nodes: Vec<Node> }
fn element(tag: &str, href: Option<String>) -> Node { Node { kind: Kind::Element { tag: tag.into(), href }, children: vec![] } }
fn decode(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&amp;", "&")
}
fn attr(mut s: &str, name: &str) -> Option<String> {
    while !s.trim_start().is_empty() {
        s = s.trim_start();
        let n = s.find(|c: char| c.is_whitespace() || c == '=' || c == '/').unwrap_or(s.len());
        if n == 0 { s = &s[1..]; continue; }
        let key = &s[..n]; s = s[n..].trim_start();
        if !s.starts_with('=') { continue; }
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
                let id = d.add(parent, element(&tag, attr(&raw[n..], "href")));
                if matches!(tag.as_str(), "script" | "style" | "title" | "textarea") {
                    let close = format!("</{}", tag);
                    if let Some(pos) = s.as_bytes().windows(close.len()).position(|w| w.eq_ignore_ascii_case(close.as_bytes())) { d.add(id, Node { kind: Kind::Text(decode(&s[..pos])), children: vec![] }); s = &s[pos..]; }
                    else { s = ""; } continue;
                }
                if !matches!(tag.as_str(), "area"|"base"|"br"|"col"|"embed"|"hr"|"img"|"input"|"link"|"meta"|"param"|"source"|"track"|"wbr") && !raw.ends_with('/') && stack.len() < 128 { stack.push(id); }
            } else {
                let n = s.char_indices().skip(1).find(|(_, c)| *c == '<').map(|(i,_)| i).unwrap_or(s.len());
                d.add(parent, Node { kind: Kind::Text(decode(&s[..n])), children: vec![] }); s = &s[n..];
            }
        }
        d
    }
    pub fn title(&self) -> String {
        self.nodes.iter().find_map(|n| match &n.kind { Kind::Element { tag, .. } if tag == "title" => Some(n.children.iter().filter_map(|i| match &self.nodes[*i].kind { Kind::Text(t) => Some(t.as_str()), _ => None }).collect::<Vec<_>>().join(" ")), _ => None }).unwrap_or_default()
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Block { pub text: String, pub size: f32, pub bold: bool, pub link: Option<String> }
#[derive(Clone)]
struct Style { size: f32, bold: bool, link: Option<String> }
pub fn layout(dom: &Dom) -> Vec<Block> {
    fn walk(d: &Dom, i: usize, mut st: Style, out: &mut Vec<Block>) {
        let n = &d.nodes[i];
        match &n.kind {
            Kind::Text(t) => { let text = t.split_whitespace().collect::<Vec<_>>().join(" "); if !text.is_empty() { out.push(Block { text, size: st.size, bold: st.bold, link: st.link }); } }
            Kind::Element { tag, href } => {
                match tag.as_str() { "head"|"script"|"style"|"title"|"meta"|"link"|"template" => return,
                    "h1" => {st.size=32.;st.bold=true;}, "h2" => {st.size=26.;st.bold=true;}, "h3"|"h4"|"h5"|"h6" => {st.size=21.;st.bold=true;}, "strong"|"b" => st.bold=true,
                    "a" => st.link=href.clone(), "br"|"hr" => {out.push(Block {text:String::new(),size:8.,bold:false,link:None});return;}, _=>{} }
                if tag == "li" { out.push(Block{text:"•".into(),size:st.size,bold:false,link:None}); }
                for child in &n.children { walk(d,*child,st.clone(),out); }
            }
        }
    }
    let mut out=vec![]; walk(dom,0,Style{size:16.,bold:false,link:None},&mut out); out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn simple_document() { let d=Dom::parse("<head><title>Test</title><style>x</style></head><body><h1>Hello &amp; world</h1><a href='/next'>Next</a></body>"); let b=layout(&d); assert_eq!(d.title(),"Test"); assert_eq!(b[0].text,"Hello & world"); assert_eq!(b[0].size,32.); assert_eq!(b[1].link.as_deref(),Some("/next")); }
    #[test] fn unicode_and_quotes() { let d=Dom::parse("<p>Привет</p><a href=\"/x?a=1&amp;b=2\" title='>'>тест</a>"); let b=layout(&d); assert_eq!(b[0].text,"Привет"); assert_eq!(b[1].link.as_deref(),Some("/x?a=1&b=2")); }
    #[test] fn ignores_scripts() { let d=Dom::parse("<script>if (a < b) alert('x')</script><p>ok</p>"); assert_eq!(layout(&d)[0].text,"ok"); }
}
