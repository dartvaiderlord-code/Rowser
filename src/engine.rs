//! Experimental HTML tokenizer, DOM and text layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind { Element { tag: String, href: Option<String> }, Text(String) }
#[derive(Debug, Clone, PartialEq)]
pub struct Node { pub kind: Kind, pub children: Vec<usize>, pub attrs: Vec<(String,String)>, pub parent: Option<usize> }
/// Shared DOM arena. Read-only transactions clone only an Arc; the first
/// mutable access in a transaction copies the arena, preserving rollback.
#[derive(Debug, Clone)]
pub struct NodeList {
    data: std::sync::Arc<Vec<Node>>,
    revision: u64,
}
impl From<Vec<Node>> for NodeList {
    fn from(data:Vec<Node>)->Self{Self{data:std::sync::Arc::new(data),revision:0}}
}
impl std::ops::Deref for NodeList{
    type Target=Vec<Node>;
    fn deref(&self)->&Self::Target{&self.data}
}
impl std::ops::DerefMut for NodeList{
    fn deref_mut(&mut self)->&mut Self::Target{
        self.revision=self.revision.wrapping_add(1);
        std::sync::Arc::make_mut(&mut self.data)
    }
}
impl<'a> IntoIterator for &'a NodeList{
    type Item=&'a Node;
    type IntoIter=std::slice::Iter<'a,Node>;
    fn into_iter(self)->Self::IntoIter{self.data.iter()}
}
#[derive(Debug, Clone)]
pub struct Dom { pub nodes: NodeList }
fn element(tag: &str, href: Option<String>) -> Node { Node { kind: Kind::Element { tag: tag.into(), href }, children: vec![], attrs: vec![], parent:None } }
pub fn decode(mut s: &str) -> String {
    let mut out=String::with_capacity(s.len());
    while let Some(i)=s.find('&'){
        out.push_str(&s[..i]);s=&s[i+1..];
        let end=s.bytes().take(34).position(|b|b==b';');
        let decoded=end.and_then(|j|{
            let e=&s[..j];
            let number=if let Some(h)=e.strip_prefix("#x").or_else(||e.strip_prefix("#X")){u32::from_str_radix(h,16).ok()}else if let Some(d)=e.strip_prefix('#'){d.parse::<u32>().ok()}else{None};
            if e.starts_with('#'){return number.map(|n|char::from_u32(n).filter(|c|*c!='\0').unwrap_or('\u{fffd}'));}
            Some(match e{"amp"=>'&',"lt"=>'<',"gt"=>'>',"quot"=>'"',"apos"=>'\'',"nbsp"=>'\u{a0}',"copy"=>'©',"reg"=>'®',"trade"=>'™',"mdash"=>'—',"ndash"=>'–',"hellip"=>'…',"laquo"=>'«',"raquo"=>'»',"bull"=>'•',"euro"=>'€',"times"=>'×',"middot"=>'·',_=>return None})
        });
        if let (Some(c),Some(j))=(decoded,end){out.push(c);s=&s[j+1..];}else{out.push('&');}
    }out.push_str(s);out
}
fn attributes(mut s:&str)->Vec<(String,String)>{
    let mut out=Vec::new();
    while !s.trim_start().is_empty()&&out.len()<128{
        s=s.trim_start();
        let n=s.find(|c:char|c.is_whitespace()||c=='='||c=='/').unwrap_or(s.len());
        if n==0{s=&s[s.chars().next().unwrap().len_utf8()..];continue}
        let key=s[..n].to_ascii_lowercase();s=s[n..].trim_start();
        let mut value="";
        if s.starts_with('='){
            s=s[1..].trim_start();
            if s.starts_with('"')||s.starts_with('\''){
                let quote=s.as_bytes()[0] as char;s=&s[1..];let end=s.find(quote).unwrap_or(s.len());value=&s[..end];s=if end<s.len(){&s[end+1..]}else{""};
            }else{let end=s.find(char::is_whitespace).unwrap_or(s.len());value=&s[..end];s=&s[end..];}
        }
        if key.len()<=128&&!out.iter().any(|(k,_)|k==&key){out.push((key,decode(value)));}
    }out
}
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i,c) in s.char_indices().skip(1) { match quote { Some(q) if c == q => quote = None, Some(_) => {}, None if c == '\'' || c == '"' => quote = Some(c), None if c == '>' => return Some(i), _ => {} } }
    None
}
impl Dom {
    pub fn revision(&self)->u64{self.nodes.revision}
    pub fn shares_nodes(&self,other:&Self)->bool{std::sync::Arc::ptr_eq(&self.nodes.data,&other.nodes.data)}
    fn add(&mut self, parent: usize, mut node: Node) -> usize { let i = self.nodes.len(); node.parent=Some(parent); self.nodes.push(node); self.nodes[parent].children.push(i); i }
    pub fn parse(html: &str) -> Self {
        let mut d = Self { nodes: vec![element("#document", None)].into() }; let mut stack = vec![0]; let mut s = html;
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
                // Close common optional end tags within the relevant HTML scope.
                let close_tags:&[&str]=match tag.as_str(){"li"=>&["li"],"dt"|"dd"=>&["dt","dd"],"option"=>&["option"],"optgroup"=>&["option","optgroup"],"td"|"th"=>&["td","th"],"tr"=>&["td","th","tr"],"p"|"div"|"section"|"article"|"h1"|"h2"|"h3"|"ul"|"ol"|"table"|"form"=>&["p"],_=>&[]};
                if !close_tags.is_empty(){
                    let boundary:&[&str]=match tag.as_str(){"li"=>&["ul","ol"],"dt"|"dd"=>&["dl"],"option"|"optgroup"=>&["select"],"td"|"th"=>&["tr","table"],"tr"=>&["table"],_=>&["table","button","html"]};
                    let mut hit=None;
                    for pos in (1..stack.len()).rev(){let t=d.tag(stack[pos]);if boundary.contains(&t){break}if close_tags.contains(&t){hit=Some(pos);if !matches!(tag.as_str(),"tr"|"optgroup"){break}}}
                    if let Some(pos)=hit{stack.truncate(pos);}
                }
                let parent=*stack.last().unwrap();
                let attrs=attributes(&raw[n..]);
                let href=attrs.iter().find(|(k,_)|k=="href").map(|(_,v)|v.clone());
                let mut node=element(&tag,href);node.attrs=attrs;
                let id=d.add(parent,node);
                if matches!(tag.as_str(), "script" | "style" | "title" | "textarea" | "xmp") {
                    let close = format!("</{}", tag);
                    if let Some(pos) = s.as_bytes().windows(close.len()).enumerate().find(|(i,w)|w.eq_ignore_ascii_case(close.as_bytes())&&s.as_bytes().get(i+close.len()).is_some_and(|c|c.is_ascii_whitespace()||*c==b'>'||*c==b'/')).map(|(i,_)|i) { d.add(id, Node { kind: Kind::Text(if tag=="style"||tag=="script"{s[..pos].into()}else{decode(&s[..pos])}), children: vec![], attrs: vec![], parent:None }); s = s[pos..].find('>').map(|j|&s[pos+j+1..]).unwrap_or(""); }
                    else { s = ""; } continue;
                }
                if !matches!(tag.as_str(), "area"|"base"|"br"|"col"|"embed"|"hr"|"img"|"input"|"link"|"meta"|"param"|"source"|"track"|"wbr") && !raw.ends_with('/') && stack.len() < 128 { stack.push(id); }
            } else {
                let n = s.char_indices().skip(1).find(|(_, c)| *c == '<').map(|(i,_)| i).unwrap_or(s.len());
                d.add(parent, Node { kind: Kind::Text(decode(&s[..n])), children: vec![], attrs: vec![], parent:None }); s = &s[n..];
            }
        }
        d
    }
    /// Plain-text resources must never be interpreted as HTML or scripts.
    pub fn plain_text(text:&str)->Self{
        let mut d=Self{nodes:vec![element("#document",None)].into()};
        let pre=d.add(0,element("pre",None));
        // Bound widget size while preserving literal text, including markup and entities.
        let mut end=text.len().min(128*1024);
        while !text.is_char_boundary(end){end-=1;}
        let mut remaining=&text[..end];
        while !remaining.is_empty(){
            let mut cut=remaining.len().min(8192);
            while !remaining.is_char_boundary(cut){cut-=1;}
            if cut<remaining.len(){
                if let Some(i)=remaining[..cut].rfind('\n'){if i>0{cut=i+1;}}
            }
            d.add(pre,Node{kind:Kind::Text(remaining[..cut].into()),children:vec![],attrs:vec![],parent:None});
            remaining=&remaining[cut..];
        }
        if end<text.len(){d.add(pre,Node{kind:Kind::Text("\n[Rowser: text display truncated]".into()),children:vec![],attrs:vec![],parent:None});}
        d
    }
    pub fn title(&self) -> String {
        self.document_order().into_iter().filter_map(|i|self.nodes.get(i)).find_map(|n| match &n.kind { Kind::Element { tag, .. } if tag == "title" => Some(n.children.iter().filter_map(|i| match &self.nodes[*i].kind { Kind::Text(t) => Some(t.as_str()), _ => None }).collect::<Vec<_>>().join(" ")), _ => None }).unwrap_or_default()
    }
}

#[path="css.rs"]
mod css;
pub use css::Style;
#[path="geometry.rs"]
pub mod geometry;
#[path="render_plan.rs"]
pub mod render_plan;
#[path="forms.rs"]
pub mod forms;
#[path="html_widgets.rs"]
pub mod html_widgets;
#[path="js.rs"]
pub mod js;
#[path="svg.rs"]
pub mod svg;
impl Node {
    pub fn attr(&self, key:&str)->Option<&str> {
        self.attrs.iter().find(|(k,_)|k==key).map(|(_,v)|v.as_str())
    }
}
impl Dom {
    pub fn refresh(&self)->Option<(f32,String)>{
        self.nodes.iter().enumerate().find_map(|(i,n)|{
            if self.tag(i)!="meta"||!n.attr("http-equiv").is_some_and(|s|s.eq_ignore_ascii_case("refresh")){return None}
            let (delay,target)=n.attr("content")?.split_once(';')?;
            let delay=delay.trim().parse::<f32>().ok()?;
            if !delay.is_finite()||delay<0.||delay>1.{return None}
            let (k,v)=target.trim().split_once('=')?;
            if !k.trim().eq_ignore_ascii_case("url"){return None}
            let v=v.trim().trim_matches(['\'','"']);
            if v.is_empty()||v.len()>8192{return None}
            Some((delay,v.into()))
        })
    }
    pub fn stylesheets(&self)->Vec<String>{
        self.nodes.iter().filter_map(|n| match &n.kind {
            Kind::Element{tag,href:Some(h)} if tag=="link" && n.attr("rel").is_some_and(|r|r.split_whitespace().any(|s|s.eq_ignore_ascii_case("stylesheet"))) => Some(h.clone()),
            _=>None
        }).take(4).collect()
    }
    pub fn connected(&self,i:usize)->bool{
        let mut p=Some(i);for _ in 0..130{match p{Some(0)=>return true,Some(j)=>p=self.nodes.get(j).and_then(|n|n.parent),None=>return false}}false
    }
    pub fn text_content(&self,i:usize)->String{
        fn collect(d:&Dom,i:usize,out:&mut String){if out.len()>32768{return}match &d.nodes[i].kind{Kind::Text(s)=>{out.push_str(s);},_=>for c in &d.nodes[i].children{collect(d,*c,out)}}}
        let mut s=String::new();collect(self,i,&mut s);s
    }
    pub fn set_attr(&mut self,i:usize,k:&str,v:&str){
        if self.nodes[i].attr(k)==Some(v){return}
        if k=="href"{if let Kind::Element{href,..}=&mut self.nodes[i].kind{*href=Some(v.into());}}
        if let Some((_,value))=self.nodes[i].attrs.iter_mut().find(|(key,_)|key==k){*value=v.into()}else{self.nodes[i].attrs.push((k.into(),v.into()));}
    }
    pub fn remove_attr(&mut self,i:usize,k:&str){
        if self.nodes[i].attr(k).is_none(){return}
        self.nodes[i].attrs.retain(|(key,_)|key!=k);
        if k=="href"{if let Kind::Element{href,..}=&mut self.nodes[i].kind{*href=None;}}
    }
    pub fn select_options(&self,i:usize)->Vec<(String,String,bool)>{
        let mut out=vec![];let mut stack=self.nodes[i].children.iter().rev().copied().collect::<Vec<_>>();
        while let Some(k)=stack.pop(){if out.len()>=128{break}let n=&self.nodes[k];if n.attr("disabled").is_some(){continue}
            if self.tag(k)=="option"{let label=self.text_content(k).trim().to_owned();let value=n.attr("value").unwrap_or(&label).to_owned();out.push((value,label,n.attr("selected").is_some()));}
            else if self.tag(k)=="optgroup"{stack.extend(n.children.iter().rev().copied());}
        }out
    }
    pub fn selector_matches(&self,i:usize,s:&str)->bool{css::selector_matches(self,i,s)}
    pub fn create_element(&mut self,tag:&str)->Result<usize,String>{
        let tag=tag.to_ascii_lowercase();
        if self.nodes.len()>=50_000||!matches!(tag.as_str(),"div"|"span"|"p"|"h1"|"h2"|"h3"|"ul"|"ol"|"li"|"button"|"strong"|"em"|"section"|"article"){return Err("unsupported tag or DOM limit".into())}
        let i=self.nodes.len();self.nodes.push(element(&tag,None));Ok(i)
    }
    pub fn create_text_node(&mut self,text:&str)->Result<usize,String>{
        if self.nodes.len()>=50_000||text.len()>16384{return Err("DOM limit".into())}
        let id=self.nodes.len();self.nodes.push(Node{kind:Kind::Text(text.into()),children:vec![],attrs:vec![],parent:None});Ok(id)
    }
    pub fn descendants(&self,root:usize)->Vec<usize>{
        let mut out=vec![];
        let Some(node)=self.nodes.get(root)else{return out};
        let mut stack=node.children.iter().rev().copied().collect::<Vec<_>>();
        while let Some(i)=stack.pop(){
            if out.len()>=50_000{break}
            out.push(i);stack.extend(self.nodes[i].children.iter().rev().copied());
        }out
    }
    pub fn sibling(&self,i:usize,forward:bool,elements_only:bool)->Option<usize>{
        let parent=self.nodes.get(i)?.parent?;
        let siblings=&self.nodes[parent].children;
        let pos=siblings.iter().position(|&n|n==i)?;
        let eligible=|n:usize|!elements_only||!self.tag(n).is_empty();
        if forward{siblings[pos+1..].iter().copied().find(|&n|eligible(n))}
        else{siblings[..pos].iter().rev().copied().find(|&n|eligible(n))}
    }
    // Walk the connected tree in document order, including newly moved nodes.
    pub fn document_order(&self)->Vec<usize>{
        let mut out=vec![];let mut stack=vec![0];
        while let Some(i)=stack.pop(){if out.len()>=50_000{break}out.push(i);stack.extend(self.nodes[i].children.iter().rev().copied());}
        out
    }
    pub fn remove_node(&mut self,i:usize)->Result<(),String>{
        if i==0||i>=self.nodes.len(){return Err("invalid node".into())}
        if let Some(parent)=self.nodes[i].parent{
            self.nodes[parent].children.retain(|&child|child!=i);
            self.nodes[i].parent=None;
        }Ok(())
    }
    pub fn append_child(&mut self,parent:usize,child:usize)->Result<(),String>{self.insert_before(parent,child,None)}
    pub fn insert_before(&mut self,parent:usize,child:usize,before:Option<usize>)->Result<(),String>{
        if parent>=self.nodes.len()||child>=self.nodes.len()||child==0||parent==0{return Err("invalid node".into())}
        if self.tag(parent).is_empty()||matches!(self.tag(parent),"area"|"base"|"br"|"col"|"embed"|"hr"|"img"|"input"|"link"|"meta"|"param"|"source"|"track"|"wbr"|"script"|"style"|"title"|"textarea"|"xmp"){return Err("unsupported parent".into())}
        let mut p=Some(parent);let mut depth=0;
        while let Some(i)=p{if i==child||depth>=64{return Err("DOM cycle or depth limit".into())}p=self.nodes[i].parent;depth+=1;}
        let mut stack=vec![(child,depth+1)];let mut count=0;
        while let Some((i,level))=stack.pop(){
            count+=1;if count>4096||level>64{return Err("DOM subtree limit".into())}
            stack.extend(self.nodes[i].children.iter().map(|&c|(c,level+1)));
        }
        // Validate reference and subtree before changing the tree.
        if let Some(reference)=before{
            if !self.nodes[parent].children.contains(&reference){return Err("reference is not a child".into())}
            if child==reference{return Ok(())}
        }
        self.remove_node(child)?;
        let pos=before.and_then(|r|self.nodes[parent].children.iter().position(|&i|i==r)).unwrap_or(self.nodes[parent].children.len());
        self.nodes[child].parent=Some(parent);self.nodes[parent].children.insert(pos,child);Ok(())
    }
    pub fn remove_child(&mut self,parent:usize,child:usize)->Result<(),String>{
        if self.nodes.get(child).and_then(|n|n.parent)!=Some(parent){return Err("not a child of this element".into())}
        self.remove_node(child)
    }
    pub fn set_text(&mut self,i:usize,s:&str)->Result<(),String>{
        if s.len()>16384{return Err("DOM limit".into())}
        if i==0||i>=self.nodes.len(){return Err("invalid text target".into())}
        if matches!(&self.nodes[i].kind,Kind::Text(t) if t==s){return Ok(())}
        if matches!(&self.nodes[i].kind,Kind::Text(_)){if let Kind::Text(t)=&mut self.nodes[i].kind{*t=s.into();}return Ok(())}
        if !s.is_empty()&&self.nodes.len()>=50_000{return Err("DOM limit".into())}
        for c in std::mem::take(&mut self.nodes[i].children){self.nodes[c].parent=None;}
        if !s.is_empty(){self.add(i,Node{kind:Kind::Text(s.into()),children:vec![],attrs:vec![],parent:None});}Ok(())
    }
    pub fn set_title(&mut self,s:&str)->Result<(),String>{
        let i=self.document_order().into_iter().find(|&i|self.tag(i)=="title").ok_or("no title element")?;self.set_text(i,s)
    }
    pub fn tag(&self,i:usize)->&str{ match &self.nodes[i].kind{Kind::Element{tag,..}=>tag, _=>""} }
    pub fn control_disabled(&self,i:usize)->bool{
        let Some(node)=self.nodes.get(i)else{return true};
        if node.attr("disabled").is_some(){return true}
        let mut child=i;let mut parent=node.parent;
        for _ in 0..130{
            let Some(p)=parent else{break};
            if self.tag(p)=="fieldset"&&self.nodes[p].attr("disabled").is_some(){
                let legend=self.nodes[p].children.iter().copied().find(|&n|self.tag(n)=="legend");
                if legend!=Some(child){return true}
            }
            child=p;parent=self.nodes[p].parent;
        }false
    }
    pub fn owner_form(&self,i:usize)->Option<usize>{
        if !self.connected(i){return None}
        if let Some(name)=self.nodes[i].attr("form"){
            return self.document_order().into_iter().find(|&j|self.nodes[j].attr("id")==Some(name)).filter(|&j|self.tag(j)=="form");
        }
        let mut p=self.nodes[i].parent;
        while let Some(j)=p{if self.tag(j)=="form"{return Some(j)}p=self.nodes[j].parent;}
        None
    }
    pub fn base_href(&self)->Option<&str> {
        self.nodes.iter().find_map(|n|match &n.kind { Kind::Element{tag,href:Some(h)} if tag=="base"=>Some(h.as_str()), _=>None })
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct BoxSpec{pub id:usize,pub style:Style}
#[derive(Debug,Clone,PartialEq)]
pub struct Block {
    pub text:String, pub style:Style, pub link:Option<String>, pub image:Option<String>, pub new_line:bool, pub control:Option<usize>, pub event:Option<usize>,pub boxes:Vec<BoxSpec>,pub cell_width:Option<f32>,pub cell_gap:f32,pub cell_tracks:Vec<geometry::Track>,pub cell_index:usize
}
pub fn layout(dom:&Dom, external:&[String])->Vec<Block>{layout_for(dom,external,400.)}
pub fn layout_for(dom:&Dom, external:&[String],viewport:f32)->Vec<Block>{
    let mut rules=Vec::new();
    for sheet in external { css::parse_for(sheet,&mut rules,viewport); }
    for (i,n) in dom.nodes.iter().enumerate() {
        if dom.connected(i)&&matches!(&n.kind, Kind::Element{tag,..} if tag=="style"){
            for c in &n.children { if let Kind::Text(t)=&dom.nodes[*c].kind {css::parse_for(t,&mut rules,viewport);} }
        }
    }
    css::sort_rules(&mut rules);
    fn walk(d:&Dom,i:usize,mut st:Style,link:Option<String>,rules:&[css::Rule],out:&mut Vec<Block>,nl:&mut bool) {
        if out.len()>=5000{return}
        let n=&d.nodes[i];
        match &n.kind {
            Kind::Text(t)=>{
                let text=if st.preserve_space{t.clone()}else{t.split_whitespace().collect::<Vec<_>>().join(" ")};
                if !text.is_empty(){out.push(Block{text,style:st,link,image:None,new_line:*nl,control:None,event:None,boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});*nl=false;}
            }
            Kind::Element{tag,href}=>{
                if matches!(tag.as_str(),"head"|"script"|"style"|"title"|"meta"|"link"|"template"|"xmp"|"iframe"|"object"|"canvas") || n.attr("hidden").is_some(){return}
                let mut block=matches!(tag.as_str(),"body"|"div"|"p"|"section"|"article"|"header"|"footer"|"main"|"nav"|"aside"|"ul"|"ol"|"li"|"h1"|"h2"|"h3"|"h4"|"h5"|"h6"|"blockquote"|"pre"|"table"|"tr"|"form"|"details"|"summary"|"fieldset"|"legend"|"figure"|"figcaption");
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
                st.display=None;st.width=None;st.height=None;st.margin_top=0.;st.margin_bottom=0.;st.padding=0.;st.flex_row=true;st.grid_cols=0;st.border_width=0.;st.border_color=None;st.radius=0.;st.max_width=None;st.width_percent=None;st.margin_left=0.;st.margin_right=0.;st.gap=0.;st.background=None;st.grid_tracks.clear();st.flex_grow=0.;st.row_gap=0.;st.padding_edges=None;st.margin_auto_left=false;st.margin_auto_right=false;st.border_box=false;st.min_width=None;st.max_width_percent=None;
                if tag=="pre"{st.preserve_space=true;}
                css::apply(d,i,rules,&mut st);
                if let Some(a)=n.attr("align"){if matches!(a,"left"|"center"|"right"){st.align=Some(a.into());}}
                if tag=="center"{st.align=Some("center".into());block=true;}

                match st.display.as_deref(){Some("none")=>return,Some("block"|"flex"|"grid")=>block=true,Some("inline"|"inline-block")=>block=false,_=>{}}
                if st.hidden{return}
                if block{*nl=true;}
                let start=out.len();
                let top=st.margin_top;let bottom=st.margin_bottom;
                if tag=="details"{
                    out.push(Block{text:html_widgets::details_label(d,i),style:st.clone(),link:None,image:None,new_line:true,control:Some(i),event:None,boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});
                    *nl=true;
                    if n.attr("open").is_none(){return}
                }
                if matches!(tag.as_str(),"progress"|"meter"){
                    out.push(Block{text:String::new(),style:st,link:None,image:None,new_line:*nl,control:Some(i),event:None,boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});*nl=false;return
                }
                if tag=="input"||tag=="button"||tag=="textarea"||tag=="select" {
                    if d.control_disabled(i){return}
                    let typ=n.attr("type").unwrap_or(if tag=="button"{"submit"}else{"text"}).to_ascii_lowercase();
                    if typ=="hidden"{return}
                    let label=if tag=="button" { n.children.iter().filter_map(|j|if let Kind::Text(t)=&d.nodes[*j].kind{Some(t.as_str())}else{None}).collect::<Vec<_>>().join(" ") } else { n.attr("placeholder").or_else(||n.attr("value")).unwrap_or("").into() };
                    out.push(Block{text:label,style:st,link:None,image:None,new_line:*nl,control:Some(i),event:n.attr("onclick").map(|_|i),boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});*nl=false;return;
                }
                if tag=="svg"{
                    out.push(Block{text:"SVG".into(),style:st,link,image:Some(format!("rowser-inline-svg:{i}")),new_line:*nl,control:None,event:None,boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});*nl=false;return;
                }
                if tag=="img" {
                    if st.width.is_none(){st.width=n.attr("width").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()&&*v>0.);}
                    if st.height.is_none(){st.height=n.attr("height").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()&&*v>0.);}
                    if let Some(src)=n.attr("src"){out.push(Block{text:n.attr("alt").unwrap_or("[Image]").into(),style:st,link,image:Some(src.into()),new_line:*nl,control:None,event:None,boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});*nl=false;}
                    return;
                }
                if tag=="li"&&!st.no_marker{out.push(Block{text:"•".into(),style:st.clone(),link:None,image:None,new_line:*nl,control:None,event:None,boxes:vec![],cell_width:None,cell_gap:0.,cell_tracks:vec![],cell_index:0});*nl=false;}
                let mut children:Vec<(usize,usize)>=vec![];
                let summary=html_widgets::summary_node(d,i);
                for child in &n.children{
                    if Some(*child)==summary{continue}
                    let before=out.len();
                    walk(d,*child,st.clone(),link.clone(),rules,out,nl);
                    if out.len()>before{children.push((before,out.len()));}

                }
                // Only simple, single-block cells use track layout. Nested boxes keep normal flow.
                let grid=st.display.as_deref()==Some("grid")&&!st.grid_tracks.is_empty();
                let flex=st.display.as_deref()==Some("flex")&&st.flex_row;
                let table=tag=="tr";
                if (grid||flex||table)&&!children.is_empty()&&children.iter().all(|(a,b)|b-a==1&&out[*a].boxes.is_empty()&&out[*a].cell_tracks.is_empty()){
                    let cols=if grid{st.grid_tracks.len()}else{children.len().min(6)};
                    let tracks=if grid{st.grid_tracks.clone()}else if flex&&children.len()<=6&&children.iter().any(|(a,_)|out[*a].style.flex_grow>0.){
                        children.iter().map(|(a,_)|geometry::Track::Fr(out[*a].style.flex_grow.max(0.01))).collect()
                    }else{vec![geometry::Track::Fr(1.);cols]};
                    if cols>0{
                        for (j,(a,_)) in children.iter().enumerate(){
                            out[*a].new_line=j%cols==0;out[*a].cell_width=Some(1./cols as f32);out[*a].cell_gap=st.gap;out[*a].cell_tracks=tracks.clone();out[*a].cell_index=j%cols;
                            if j%cols==cols-1&&j+1<children.len(){out[*a].style.margin_bottom=out[*a].style.margin_bottom.max(st.row_gap);}
                        }
                    }
                }else if grid||flex||table{for (a,_) in &children{out[*a].new_line=true;}}
                let decorated=block&&!matches!(tag.as_str(),"body"|"html"|"#document")&&(st.background.is_some()||st.border_width>0.||st.padding>0.||st.padding_edges.is_some_and(|p|p.iter().any(|&n|n>0.))||st.width.is_some()||st.width_percent.is_some()||st.max_width.is_some()||st.max_width_percent.is_some()||st.min_width.is_some()||st.margin_auto_left||st.margin_auto_right||st.margin_left>0.||st.margin_right>0.||st.height.is_some());
                if decorated&&out.len()>start{
                    let spec=BoxSpec{id:i,style:st.clone()};
                    for item in &mut out[start..]{if item.boxes.len()<12{item.boxes.insert(0,spec.clone());}}
                    out[start].new_line=true;
                }
                if n.attr("onclick").is_some(){for b in &mut out[start..]{if b.event.is_none(){b.event=Some(i);}}}
                if !decorated&&out.len()>start&&st.padding>0.{out[start].style.margin_top=out[start].style.margin_top.max(st.padding);let j=out.len()-1;out[j].style.margin_bottom=out[j].style.margin_bottom.max(st.padding);}
                if block&&!decorated&&out.len()>start{out[start].style.margin_top=out[start].style.margin_top.max(top);let end=out.len()-1;out[end].style.margin_bottom=out[end].style.margin_bottom.max(bottom);}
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
    #[test] fn numeric_entities_and_raw_text(){
        assert_eq!(decode("&#1055;&#x440; &copy; &amp;#65;"),"Пр © &#65;");
        let d=Dom::parse("<div><script>hi</script><p>ok</p></div>");assert_eq!(layout(&d,&[])[0].text,"ok");
    }
    #[test] fn forms_and_descendant_css(){
        let d=Dom::parse("<style>form .q{font-size:22px}</style><form action='/search'><input name='q' class='q'><button>Go</button></form>");
        let b=layout(&d,&[]);assert_eq!(b.len(),2);let i=b[0].control.unwrap();assert_eq!(b[0].style.size,22.);assert_eq!(d.tag(d.owner_form(i).unwrap()),"form");assert_eq!(b[1].text,"Go");
    }
    #[test] fn no_script_and_alignment(){
        let d=Dom::parse("<noscript><a href='/next'>Continue</a></noscript><center><p style='margin-top:12px'>Centered</p></center>");
        let b=layout(&d,&[]);assert_eq!(b[0].text,"Continue");assert_eq!(b[1].style.align.as_deref(),Some("center"));assert_eq!(b[1].style.margin_top,12.);
    }
    #[test] fn simple_flex_grid(){
        let d=Dom::parse("<div style='display:flex'><div>A</div><div>B</div></div><div style='display:grid;grid-template-columns:repeat(2,1fr)'><div>C</div><div>D</div><div>E</div></div>");
        let b=layout(&d,&[]);assert_eq!(b.len(),5);assert!(b[0].new_line);assert!(!b[1].new_line);assert!(b[2].new_line);assert!(!b[3].new_line);assert!(b[4].new_line);
    }
    #[test] fn refresh_parsing(){
        let d=Dom::parse("<meta http-equiv='Refresh' content='0; URL=/next?a=1&amp;b=2'>");
        assert_eq!(d.refresh(),Some((0.,"/next?a=1&b=2".into())));
        assert!(Dom::parse("<meta http-equiv='refresh' content='30;url=/next'>").refresh().is_none());
    }
    #[test] fn container_and_grid(){
        let d=Dom::parse("<div style='background:#eee;border:2px solid red;padding:8px;width:80%'><p>A</p><p>B</p></div><div style='display:grid;grid-template-columns:repeat(2,1fr);gap:8px'><span>C</span><span>D</span></div>");
        let b=layout(&d,&[]);assert_eq!(b[0].boxes[0].id,b[1].boxes[0].id);
        assert_eq!(b[0].boxes[0].style.border_width,2.);assert_eq!(b[0].boxes[0].style.width_percent,Some(80.));
        assert_eq!(b[2].cell_width,Some(0.5));assert!(!b[3].new_line);
    }
    #[test] fn weighted_tracks_and_box_styles(){
        let d=Dom::parse("<div style='display:grid;grid-template-columns:80px 1fr 2fr;gap:6px 10px'><span>A</span><span>B</span><span>C</span><span>D</span></div><div style='display:flex'><span style='flex-grow:1'>E</span><span style='flex-grow:3'>F</span></div><div style='width:100px;max-width:80%;padding:2px 4px 6px 8px;margin:10px auto;box-sizing:border-box'>G</div>");
        let b=layout(&d,&[]);assert_eq!(b.len(),7);
        assert_eq!(b[0].cell_tracks,vec![geometry::Track::Px(80.),geometry::Track::Fr(1.),geometry::Track::Fr(2.)]);
        assert_eq!(b[2].cell_index,2);assert_eq!(b[2].style.margin_bottom,6.);assert!(b[3].new_line);
        assert_eq!(b[4].cell_tracks,vec![geometry::Track::Fr(1.),geometry::Track::Fr(3.)]);
        let s=&b[6].boxes[0].style;assert_eq!(s.padding_edges,Some([2.,4.,6.,8.]));assert!(s.margin_auto_left&&s.margin_auto_right&&s.border_box);assert_eq!(s.max_width_percent,Some(80.));
    }
    #[test] fn table_cells(){
        let d=Dom::parse("<table><tr><td>A</td><td>B</td></tr><tr><td>C</td><td>D</td></tr></table>");
        let b=layout(&d,&[]);assert_eq!(b.len(),4);assert!(b[0].new_line&&!b[1].new_line&&b[2].new_line&&!b[3].new_line);assert_eq!(b[0].cell_tracks.len(),2);
    }
    #[test] fn optional_tags_and_attributes(){
        let d=Dom::parse("<ul><li data-x='a'>A<li>B</ul><select><option value=a>A<option value=b selected>B</select><p>one<div>two</div>");
        let items:Vec<_>=d.nodes.iter().enumerate().filter(|(i,_)|d.tag(*i)=="li").collect();assert_eq!(items[0].1.parent,items[1].1.parent);assert_eq!(items[0].1.attr("data-x"),Some("a"));
        let select=(0..d.nodes.len()).find(|&i|d.tag(i)=="select").unwrap();assert_eq!(d.select_options(select)[1],("b".into(),"B".into(),true));
    }
    #[test] fn responsive_and_selectors(){
        let d=Dom::parse("<style>p[data-x='a']:first-child{color:red} p + p{color:blue}@media (max-width: 500px){p[data-x]{font-size:24px}}</style><div><p data-x='a'>A</p><p>B</p></div>");
        let m=layout_for(&d,&[],400.);let w=layout_for(&d,&[],800.);assert_eq!(m[0].style.color,Some([255,0,0]));assert_eq!(m[1].style.color,Some([0,0,255]));assert_eq!(m[0].style.size,24.);assert_eq!(w[0].style.size,16.);
    }
    #[test] fn important(){let d=Dom::parse("<style>p{color:red!important}</style><p style='color:blue'>X</p>");assert_eq!(layout(&d,&[])[0].style.color,Some([255,0,0]));}
    #[test] fn css_variables_and_pre(){
        let d=Dom::parse("<html><style>:root{--Tone:#123456;--size:22px} p{color:var(--Tone);font-size:var(--size)} .fallback{color:var(--missing, red)} .cycle{--a:var(--b);--b:var(--a);color:var(--a, blue)}</style><body><p aria-hidden='true'>A</p><p class='fallback'>B</p><p class='cycle'>C</p><pre>one  two\nthree</pre></body></html>");
        let b=layout(&d,&[]);assert_eq!(b[0].style.color,Some([18,52,86]));assert_eq!(b[0].style.size,22.);assert_eq!(b[1].style.color,Some([255,0,0]));assert_eq!(b[2].style.color,Some([0,0,255]));assert_eq!(b[3].text,"one  two\nthree");
    }
    #[test] fn cascade(){
        let d=Dom::parse("<style>#a{color:blue}p{color:red}</style><p id='a' style='color:green'>hi</p>");
        assert_eq!(layout(&d,&[])[0].style.color,Some([0,128,0]));
    }
}

#[cfg(test)]
mod lab_regression{
    use super::*;
    #[test]
    fn actual_embedded_lab_initializes(){
        let source=include_str!("browser.rs");
        let (_,tail)=source.split_once("fn js_demo()->Page{").unwrap();
        let (_,html)=tail.split_once("r##\"").unwrap();
        let (html,_)=html.split_once("\"##;").unwrap();
        let mut d=Dom::parse(html);
        let mut vm=js::Runtime::default();vm.inline_scripts(&mut d);
        assert_eq!(vm.skipped,0,"{:?}",vm.last_error);
        let id=(0..d.nodes.len()).find(|&i|d.nodes[i].attr("id")==Some("json")).unwrap();
        assert_eq!(d.text_content(id),"JSON: [4,6] / true");
        for (name,expected) in [("async-await","Async/await: 42"),("class-demo","Classes: 42"),("exceptions","Exceptions: OK / finally"),("dom-api","DOM API: AB / 2"),("aggregate","Promise.all: [4,5,6]"),("heap","Objects: [4,2,3] / true"),("functions","Functions: 26"),("promise","Promise: 42"),("async","Microtask: ABC"),("loop-control","Циклы: 5"),("move-result","DOM: true / false")]{let i=(0..d.nodes.len()).find(|&i|d.nodes[i].attr("id")==Some(name)).unwrap();assert_eq!(d.text_content(i),expected);}
        let counter=(0..d.nodes.len()).find(|&i|d.nodes[i].attr("id")==Some("counter")).unwrap();
        vm.run(&mut d,"inc();").unwrap();assert_eq!(d.text_content(counter),"1");
    }
}

#[cfg(test)]
mod compatibility_regression{
    use super::*;
    #[test]
    fn offline_site_pipeline(){
        let mut d=Dom::parse(include_str!("../tests/fixtures/compatibility.html"));
        let mut vm=js::Runtime::default();vm.inline_scripts(&mut d);
        assert_eq!(vm.skipped,0,"{:?}",vm.last_error);
        let mobile=layout_for(&d,&[],400.);let desktop=layout_for(&d,&[],900.);
        let result=mobile.iter().find(|b|b.text=="Result: 22").unwrap();
        assert_eq!(result.style.color,Some([32,95,187]));assert_eq!(result.style.size,22.);
        assert_eq!(desktop.iter().find(|b|b.text=="Result: 22").unwrap().style.size,16.);
        let alpha=mobile.iter().find(|b|b.text=="Alpha").unwrap();
        assert_eq!(alpha.cell_tracks,vec![geometry::Track::Px(80.),geometry::Track::Fr(1.),geometry::Track::Fr(2.)]);
        let q=d.document_order().into_iter().find(|&i|d.nodes[i].attr("id")==Some("q")).unwrap();
        let sub=forms::prepare(&d,q,&std::collections::HashMap::new()).unwrap();
        assert_eq!(sub.fields,vec![("q".into(),"Rust browser".into()),("lang".into(),"ru".into()),("submit".into(),"yes".into())]);
    }
}

#[cfg(test)]
mod arena_tests{
    use super::*;
    #[test] fn snapshots_share_until_mutation(){
        let mut d=Dom::parse("<p id='x'>before</p>");
        let original=d.clone();let revision=d.revision();
        assert!(d.shares_nodes(&original));d.set_attr(1,"id","x");d.remove_attr(1,"missing");
        assert!(d.shares_nodes(&original));assert_eq!(d.revision(),revision);
        d.set_text(1,"after").unwrap();assert!(!d.shares_nodes(&original));assert_ne!(d.revision(),revision);
        assert_eq!(original.text_content(1),"before");assert_eq!(d.text_content(1),"after");
    }
}

#[cfg(test)]
mod plaintext_tests{
    use super::*;
    #[test] fn plain_text_is_not_executable_markup(){
        let d=Dom::plain_text("<script>throw 1;</script>\n&amp; <b>text</b>");
        assert_eq!(d.nodes.len(),3);assert_eq!(d.tag(1),"pre");
        assert_eq!(layout(&d,&[])[0].text,"<script>throw 1;</script>\n&amp; <b>text</b>");
        let mut d=d;let mut vm=js::Runtime::default();vm.inline_scripts(&mut d);
        assert_eq!(vm.executed,0);assert_eq!(vm.skipped,0);
    }
    #[test] fn large_plain_text_is_bounded_at_unicode_boundary(){
        let d=Dom::plain_text(&"Я".repeat(100000));
        assert!(d.nodes.len()<24);
        assert!(d.nodes.iter().any(|n|matches!(&n.kind,Kind::Text(s) if s.contains("truncated"))));
    }
}
